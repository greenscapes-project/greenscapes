"""Feasibility checks and deterministic instance repair.

Implements Algorithm 1 of the supplementary material ("Projection,
Feasibility Checks, and Repair"): each projected instance is validated
against the planting mask and, when invalid, repaired by a deterministic
two-stage operator before being accepted or discarded.

A placement is invalid if

- its center lies outside the editable planting mask (the parcel minus
  obstacle geometry),
- its footprint disk extends outside the lot,
- it intersects obstacle polygons (buildings, water) or path geometry, or
- it violates vegetation-to-vegetation collision constraints against
  already-accepted instances.

Repair:

1. *Center reprojection* - the center moves to the nearest feasible location
   on the planting mask (Euclidean distance in the metric lot frame).
2. *Local obstacle correction* - the footprint is shifted along the signed-
   distance gradient of the active violation until intersections are removed,
   for at most ``MAX_REPAIR_ITERATIONS = 30`` iterations. Instances that are
   still invalid are discarded and excluded from all downstream counts
   (instance statistics, biomass, optimization variables).

All geometry is evaluated in the local metric frame (meters) defined by
:class:`greenscapes.pipeline.project.WorldFrame`.
"""

from __future__ import annotations

import logging
import math
from dataclasses import dataclass, field
from typing import Any

from shapely.geometry import Point, Polygon
from shapely.ops import nearest_points, unary_union

from .project import WorldFrame

logger = logging.getLogger(__name__)

MAX_REPAIR_ITERATIONS = 30

# Fraction of the instance radius moved per correction step; small enough to
# resolve tangential contacts, large enough to escape overlaps in <= 30 steps.
STEP_FRACTION = 0.5
MIN_STEP_M = 0.25

# Allowed canopy overlap between neighbors, as a fraction of the smaller
# radius (adjacent crowns may touch; deep interpenetration is a collision).
COLLISION_TOLERANCE = 0.25


@dataclass
class RepairStats:
    """Bookkeeping reported alongside the repaired layout (the supplementary
    reports these counts across the 147 park-generation experiments)."""

    total: int = 0
    initially_valid: int = 0
    repaired: int = 0
    discarded: int = 0
    discarded_indices: list[int] = field(default_factory=list)

    def as_dict(self) -> dict[str, Any]:
        return {
            "total": self.total,
            "initially_valid": self.initially_valid,
            "repaired": self.repaired,
            "discarded": self.discarded,
        }


def _polygon_from_latlon(ring: list, frame: WorldFrame) -> Polygon | None:
    pts = []
    for v in ring:
        if isinstance(v, dict):
            lat, lon = v["lat"], v["lon"]
        else:
            lat, lon = v[0], v[1]
        pts.append(frame.to_meters(lat, lon))
    if len(pts) < 3:
        return None
    poly = Polygon(pts)
    if not poly.is_valid:
        poly = poly.buffer(0)
    return poly if not poly.is_empty else None


def build_site_geometry(parcel: dict[str, Any], frame: WorldFrame):
    """Build (lot polygon, obstacle union, planting mask) in meters.

    Obstacles are the parcel JSON's `paths`, `buildings`, and `streets`
    polygon lists; the planting mask is the lot minus all obstacles.
    """
    lot = _polygon_from_latlon(parcel["parcel"], frame)
    if lot is None:
        raise ValueError("parcel polygon is degenerate")

    obstacle_polys = []
    for key in ("paths", "buildings", "streets"):
        for ring in parcel.get(key) or []:
            poly = _polygon_from_latlon(ring, frame)
            if poly is not None:
                obstacle_polys.append(poly)
    obstacles = unary_union(obstacle_polys) if obstacle_polys else Polygon()

    planting_mask = lot.difference(obstacles)
    return lot, obstacles, planting_mask


def _violation_gradient(
    pos: Point,
    radius: float,
    lot: Polygon,
    obstacles,
    accepted: list[tuple[Point, float]],
) -> tuple[float, float] | None:
    """Direction (unit vector) of the strongest active violation's signed-
    distance gradient, or None when the placement is feasible."""
    disk = pos.buffer(radius, quad_segs=12)

    # Footprint extends outside the lot: move toward the lot interior. When
    # the footprint cannot fit anywhere (eroded lot is empty), aim at the lot
    # center; the bounded iteration budget will discard the instance.
    if not lot.contains(disk):
        eroded = lot.buffer(-radius)
        target = eroded.representative_point() if not eroded.is_empty else lot.representative_point()
        dx, dy = target.x - pos.x, target.y - pos.y
        n = math.hypot(dx, dy)
        if n > 1e-9:
            return dx / n, dy / n

    # Obstacle / path intersection: move away from the obstacle.
    if not obstacles.is_empty and disk.intersects(obstacles):
        on_obstacle = nearest_points(obstacles, pos)[0]
        dx, dy = pos.x - on_obstacle.x, pos.y - on_obstacle.y
        n = math.hypot(dx, dy)
        if n > 1e-9:
            return dx / n, dy / n
        # Center exactly on the obstacle: push toward the planting mask.
        target = nearest_points(lot.difference(obstacles), pos)[0]
        dx, dy = target.x - pos.x, target.y - pos.y
        n = math.hypot(dx, dy)
        if n > 1e-9:
            return dx / n, dy / n

    # Vegetation-vegetation collision: separate along the center line.
    for other, other_r in accepted:
        min_dist = (radius + other_r) * (1.0 - COLLISION_TOLERANCE)
        d = pos.distance(other)
        if d < min_dist:
            if d > 1e-9:
                return (pos.x - other.x) / d, (pos.y - other.y) / d
            return 1.0, 0.0

    return None


def _is_feasible(
    pos: Point,
    radius: float,
    lot: Polygon,
    obstacles,
    planting_mask,
    accepted: list[tuple[Point, float]],
) -> bool:
    if not planting_mask.covers(pos):
        return False
    disk = pos.buffer(radius, quad_segs=12)
    if not lot.covers(disk):
        return False
    if not obstacles.is_empty and disk.intersects(obstacles):
        return False
    for other, other_r in accepted:
        if pos.distance(other) < (radius + other_r) * (1.0 - COLLISION_TOLERANCE):
            return False
    return True


def repair_instances(
    instances: list[dict[str, Any]],
    parcel: dict[str, Any],
) -> tuple[list[dict[str, Any]], RepairStats]:
    """Validate and repair projected instances (Algorithm 1).

    Args:
        instances: output of `project.project_detections` (must carry
            `radius_m`).
        parcel: parcel JSON dict with the lot polygon and obstacle layers.

    Returns:
        (accepted instances with updated positions, repair statistics).
    """
    frame = WorldFrame(parcel["parcel"])
    lot, obstacles, planting_mask = build_site_geometry(parcel, frame)

    stats = RepairStats(total=len(instances))
    accepted: list[dict[str, Any]] = []
    accepted_geoms: list[tuple[Point, float]] = []

    for idx, inst in enumerate(instances):
        radius = float(inst.get("radius_m", 1.0))
        x, y = frame.to_meters(inst["lat"], inst["lon"])
        pos = Point(x, y)

        if _is_feasible(pos, radius, lot, obstacles, planting_mask, accepted_geoms):
            stats.initially_valid += 1
            accepted.append(inst)
            accepted_geoms.append((pos, radius))
            continue

        # Stage 1: center reprojection to the nearest feasible location on the
        # planting mask. Feasible for the whole footprint means the mask eroded
        # by the instance radius; when the footprint fits nowhere at full
        # radius, fall back to the un-eroded mask and let stage 2 resolve or
        # discard.
        if planting_mask.is_empty:
            stats.discarded += 1
            stats.discarded_indices.append(idx)
            continue
        reproject_target = planting_mask.buffer(-radius)
        if reproject_target.is_empty:
            reproject_target = planting_mask
        if not reproject_target.covers(pos):
            pos = nearest_points(reproject_target, pos)[0]

        # Stage 2: signed-distance corrections, bounded iteration budget.
        step = max(radius * STEP_FRACTION, MIN_STEP_M)
        feasible = False
        for _ in range(MAX_REPAIR_ITERATIONS):
            if _is_feasible(pos, radius, lot, obstacles, planting_mask, accepted_geoms):
                feasible = True
                break
            grad = _violation_gradient(pos, radius, lot, obstacles, accepted_geoms)
            if grad is None:
                # No gradient but still infeasible (e.g. center slipped off the
                # mask): re-project into the eroded mask and continue.
                target = planting_mask.buffer(-radius)
                if target.is_empty:
                    target = planting_mask
                pos = nearest_points(target, pos)[0]
                continue
            pos = Point(pos.x + grad[0] * step, pos.y + grad[1] * step)

        if not feasible:
            stats.discarded += 1
            stats.discarded_indices.append(idx)
            logger.debug("instance %d discarded after %d repair iterations", idx, MAX_REPAIR_ITERATIONS)
            continue

        lat, lon = frame.to_latlon(pos.x, pos.y)
        repaired = dict(inst)
        repaired["lat"] = lat
        repaired["lon"] = lon
        stats.repaired += 1
        accepted.append(repaired)
        accepted_geoms.append((pos, radius))

    logger.info(
        "repair: %d total, %d initially valid, %d repaired, %d discarded",
        stats.total,
        stats.initially_valid,
        stats.repaired,
        stats.discarded,
    )
    return accepted, stats
