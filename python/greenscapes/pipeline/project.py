"""Projection of detected instances into world coordinates.

Implements the image-to-world half of the paper's instance-extraction stage
(Sec. "Top-down Layout Generation and Instance Extraction"): the top-down
rasterization defines a single global similarity transform T from world
coordinates (meters) to pixel coordinates; detected bounding-box centers are
reprojected through T^-1, and the box extent becomes an initial footprint
radius in meters.

Two coordinate conventions occur in the parcel JSONs and are both supported:

- geographic WGS84 degrees (real OSM sites, e.g. the NYC parks), converted to
  a local metric frame with the same meters-per-degree factors the engine
  uses, and
- already-metric local coordinates (synthetic parcels).

Note on axis orientation: the engine's top-down camera renders +lon toward
the image LEFT. Earlier revisions of this pipeline mapped +x to +lon and
required a post-hoc mirror before 3D rendering; the mapping below bakes that
reflection in, so projected layouts align with the conditioning render
without any correction step.
"""

from __future__ import annotations

import json
import logging
import math
import random
from pathlib import Path
from typing import Any

logger = logging.getLogger(__name__)

# Meters per degree (equirectangular local approximation; matches the
# normalization used by the engine's `setup()`).
METERS_PER_DEG_LAT = 110_540.0
METERS_PER_DEG_LON_EQUATOR = 111_320.0

# Class priors: expected canopy diameter in meters at scale = 1.0
# (paper: "the size proxy s_i is converted to an initial footprint radius in
# meters using T").
EXPECTED_DIAMETERS_M = {
    "bigtree": 10.0,
    "smalltree": 5.0,
    "shrub": 2.0,
}
SCALE_TUNING = 0.8
SCALE_RANGE = (0.1, 10.0)

# Border padding of the conditioning render, in pixels at 1024 px width
# (the engine leaves this margin around the parcel).
PADDING_PX_AT_1024 = 17.0


def load_parcel(parcel_path: str | Path) -> dict[str, Any]:
    """Load a parcel JSON ({parcel: [{lat, lon}, ...], paths?, buildings?, streets?})."""
    parcel_path = Path(parcel_path)
    data = json.loads(parcel_path.read_text())
    if not data.get("parcel"):
        raise ValueError(f"{parcel_path}: no `parcel` polygon")
    return data


class WorldFrame:
    """Local metric frame anchored at the parcel's bounding-box center.

    Converts between the parcel JSON's native coordinates (degrees or local
    meters) and meters. Degree inputs are detected by their range (a parcel
    smaller than one degree across is treated as WGS84).
    """

    def __init__(self, parcel_vertices: list[dict[str, float]]):
        lats = [v["lat"] for v in parcel_vertices]
        lons = [v["lon"] for v in parcel_vertices]
        self.min_lat, self.max_lat = min(lats), max(lats)
        self.min_lon, self.max_lon = min(lons), max(lons)
        self.mid_lat = 0.5 * (self.min_lat + self.max_lat)
        self.mid_lon = 0.5 * (self.min_lon + self.max_lon)

        lat_range = self.max_lat - self.min_lat
        lon_range = self.max_lon - self.min_lon
        self.is_geographic = max(abs(lat_range), abs(lon_range)) < 1.0 and (
            abs(self.mid_lat) > 1e-9 or abs(self.mid_lon) > 1e-9
        )
        if self.is_geographic:
            self.m_per_lat = METERS_PER_DEG_LAT
            self.m_per_lon = METERS_PER_DEG_LON_EQUATOR * math.cos(math.radians(self.mid_lat))
        else:
            self.m_per_lat = 1.0
            self.m_per_lon = 1.0

    def to_meters(self, lat: float, lon: float) -> tuple[float, float]:
        """(lat, lon) -> local (x_east, y_north) in meters."""
        return (
            (lon - self.mid_lon) * self.m_per_lon,
            (lat - self.mid_lat) * self.m_per_lat,
        )

    def to_latlon(self, x_east: float, y_north: float) -> tuple[float, float]:
        return (
            self.mid_lat + y_north / self.m_per_lat,
            self.mid_lon + x_east / self.m_per_lon,
        )

    def width_m(self) -> float:
        return (self.max_lon - self.min_lon) * self.m_per_lon

    def height_m(self) -> float:
        return (self.max_lat - self.min_lat) * self.m_per_lat


def project_detections(
    detections: list[dict[str, Any]],
    image_size: tuple[int, int],
    parcel: dict[str, Any],
    rng: random.Random | None = None,
) -> list[dict[str, Any]]:
    """Project pixel-space detections into the parcel's coordinate system.

    Args:
        detections: [{label, center: (cx, cy) px, box: (x1, y1, x2, y2) px}]
            as produced by `detect_boxes.detect_plants` or `detect_dots.detect_dots`.
        image_size: (width, height) of the image the detections refer to.
        parcel: parcel JSON dict (see `load_parcel`).
        rng: source of the per-instance random rotation (seedable for
            reproducibility).

    Returns:
        A list of instance dicts:
        {type_name, lat, lon, scale, rotation, radius_m}
        where `radius_m` is the initial footprint radius in meters used by the
        feasibility/repair stage (dropped from the final plants JSON).
    """
    rng = rng or random.Random()
    frame = WorldFrame(parcel["parcel"])

    img_w, img_h = image_size
    padding = PADDING_PX_AT_1024 * img_w / 1024.0
    active_w = max(img_w - 2 * padding, 1e-6)
    active_h = max(img_h - 2 * padding, 1e-6)

    def clamp01(v: float) -> float:
        return max(0.0, min(1.0, v))

    def px_to_latlon(cx: float, cy: float) -> tuple[float, float]:
        x_norm = clamp01((cx - padding) / active_w)
        y_norm = clamp01((cy - padding) / active_h)
        # Image y grows downward -> latitude decreases with y.
        lat = frame.max_lat - y_norm * (frame.max_lat - frame.min_lat)
        # Engine top-down camera: +lon toward image LEFT (see module docstring).
        lon = frame.max_lon - x_norm * (frame.max_lon - frame.min_lon)
        return lat, lon

    m_per_px_x = frame.width_m() / active_w
    m_per_px_y = frame.height_m() / active_h

    instances: list[dict[str, Any]] = []
    for det in detections:
        cls = det["label"]
        cx, cy = det["center"]
        x1, y1, x2, y2 = det["box"]

        lat, lon = px_to_latlon(cx, cy)

        box_w_m = abs(x2 - x1) * m_per_px_x
        box_h_m = abs(y2 - y1) * m_per_px_y
        diameter_m = min(box_w_m, box_h_m)

        expected = EXPECTED_DIAMETERS_M.get(cls, 2.0)
        scale = (diameter_m / expected if expected > 0 else 1.0) * SCALE_TUNING
        scale = max(SCALE_RANGE[0], min(SCALE_RANGE[1], scale))

        instances.append(
            {
                "type_name": cls,
                "lat": lat,
                "lon": lon,
                "scale": round(scale, 3),
                "rotation": round(rng.uniform(0.0, 360.0), 1),
                "radius_m": max(diameter_m / 2.0, 0.25),
            }
        )

    logger.info("projected %d detections into world coordinates", len(instances))
    return instances


def write_plants_json(instances: list[dict[str, Any]], out_path: str | Path) -> Path:
    """Write the final plants JSON consumed by the engine (drops repair fields)."""
    out_path = Path(out_path)
    plants = [
        {k: v for k, v in inst.items() if k in ("type_name", "lat", "lon", "scale", "rotation")}
        for inst in instances
    ]
    out_path.write_text(json.dumps({"plants": plants}, indent=2))
    logger.info("wrote %d plants to %s", len(plants), out_path)
    return out_path
