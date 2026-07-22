#!/usr/bin/env python3
"""Position-randomize a plants JSON, optionally re-rolling asset variants.

Reproduces the position-randomized control of the paper's prior ablation
(Sec. "Results and Validation": the "random position" baseline evaluated
against the VLM prior). Keeps every plant's scale (scale / scale_radius /
scale_height), rotation, and class-level identity (smalltree / bigtree /
shrub). Replaces:
- (lat, lon) with a random sample inside the parcel polygon and outside
  every path polygon (matching the engine's spawn-time filter);
- type_name with a uniform-random variant of the same class; disable with
  --keep-types if you only want to randomize positions.

--min-spacing rejects positions within the given distance (meters) of any
already-placed plant (Poisson-disk style). Useful for matching the source
layout's nearest-neighbor distribution so biomass voxelization stays
comparable.

Usage (matched biomass to the VLM prior):
    python scripts/reproduce/randomize_plant_positions.py \
        data/plants/joyce-kilmer-park-plants.json \
        data/parcels/joyce-kilmer-park-parcel-1m.json \
        data/plants/joyce-kilmer-random-position.json \
        --seed 42 --keep-types --min-spacing 3.5
"""

from __future__ import annotations

import argparse
import json
import math
import random
import sys
from pathlib import Path

M_PER_DEG_LAT = 111_320.0


# Class -> known GLTF type_name variants (must match the engine's model catalog).
CLASS_VARIANTS: dict[str, list[str]] = {
    "smalltree": [
        "smalltree",
        "smalltree_1", "smalltree_5", "smalltree_10", "smalltree_12",
        "smalltree_13", "smalltree_14", "smalltree_17", "smalltree_18",
        "smalltree_19", "smalltree_20", "smalltree_21", "smalltree_23",
        "smalltree_24", "smalltree_25", "smalltree_26", "smalltree_27",
        "smalltree_28", "smalltree_29", "smalltree_30",
    ],
    "bigtree": ["bigtree"],
    "shrub": ["shrub"],
}


def class_of(type_name: str) -> str | None:
    if type_name.startswith("bigtree"):
        return "bigtree"
    if type_name.startswith("smalltree"):
        return "smalltree"
    if type_name.startswith("shrub"):
        return "shrub"
    return None


def point_in_polygon(x: float, y: float, polygon: list[tuple[float, float]]) -> bool:
    """Ray-cast inside test. `polygon` is a list of (x, y)."""
    n = len(polygon)
    if n < 3:
        return False
    inside = False
    j = n - 1
    for i in range(n):
        xi, yi = polygon[i]
        xj, yj = polygon[j]
        if ((yi > y) != (yj > y)) and (x < (xj - xi) * (y - yi) / (yj - yi) + xi):
            inside = not inside
        j = i
    return inside


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(
        description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter
    )
    parser.add_argument("plants_in", type=Path, help="Source plants JSON")
    parser.add_argument(
        "parcel_json", type=Path, help="Parcel polygon JSON (optionally with 'paths')"
    )
    parser.add_argument("plants_out", type=Path, help="Output plants JSON path")
    parser.add_argument("--seed", type=int, default=42, help="RNG seed (default: 42)")
    parser.add_argument(
        "--keep-types", action="store_true", help="Keep type_name identical to source"
    )
    parser.add_argument(
        "--min-spacing",
        type=float,
        default=0.0,
        metavar="METERS",
        help="Reject positions within METERS of any already-placed plant "
        "(default: 0 = disabled)",
    )
    args = parser.parse_args(argv)

    min_spacing_m = args.min_spacing
    keep_types = args.keep_types

    with open(args.plants_in) as f:
        data_in = json.load(f)
    with open(args.parcel_json) as f:
        parcel_data = json.load(f)

    raw_parcel = parcel_data.get("parcel")
    if not isinstance(raw_parcel, list) or len(raw_parcel) < 3:
        print(f"parcel polygon missing/too short in {args.parcel_json}", file=sys.stderr)
        return 1
    polygon = [(p["lon"], p["lat"]) for p in raw_parcel]
    lons = [p[0] for p in polygon]
    lats = [p[1] for p in polygon]
    min_lon, max_lon = min(lons), max(lons)
    min_lat, max_lat = min(lats), max(lats)

    # Path polygons (optional). Plants that fall inside any of these get
    # re-sampled, matching the engine's spawn-time path filter.
    raw_paths = parcel_data.get("paths") or []
    path_polys: list[list[tuple[float, float]]] = []
    for path in raw_paths:
        if isinstance(path, list) and len(path) >= 3:
            path_polys.append([(pt["lon"], pt["lat"]) for pt in path])

    plants_src = data_in.get("plants", [])
    if not isinstance(plants_src, list):
        print(f"no 'plants' array in {args.plants_in}", file=sys.stderr)
        return 1

    rng = random.Random(args.seed)

    # Placed plants in meter coordinates for the Poisson-disk spacing check.
    cy = (max_lat + min_lat) / 2.0
    m_lon = M_PER_DEG_LAT * math.cos(math.radians(abs(cy)))
    placed_xy: list[tuple[float, float]] = []
    min_sq = min_spacing_m * min_spacing_m

    def sample_inside() -> tuple[float, float]:
        # Rejection-sample (lon, lat): inside parcel, outside paths, and at
        # least min_spacing away from every already-placed plant.
        for _ in range(20_000):
            lon = rng.uniform(min_lon, max_lon)
            lat = rng.uniform(min_lat, max_lat)
            if not point_in_polygon(lon, lat, polygon):
                continue
            if any(point_in_polygon(lon, lat, p) for p in path_polys):
                continue
            if min_spacing_m > 0.0 and placed_xy:
                x_m = lon * m_lon
                y_m = lat * M_PER_DEG_LAT
                if any((x_m - px) ** 2 + (y_m - py) ** 2 < min_sq for px, py in placed_xy):
                    continue
            placed_xy.append((lon * m_lon, lat * M_PER_DEG_LAT))
            return lon, lat
        raise RuntimeError(
            f"could not place plant after 20k attempts "
            f"(parcel may be saturated at min_spacing={min_spacing_m}m)"
        )

    plants_out_list: list[dict] = []
    type_swap_count = 0
    for src in plants_src:
        new = dict(src)
        lon, lat = sample_inside()
        new["lon"] = lon
        new["lat"] = lat
        if not keep_types:
            cls = class_of(str(src.get("type_name", "")))
            variants = CLASS_VARIANTS.get(cls or "", None)
            if variants:
                picked = rng.choice(variants)
                if picked != src.get("type_name"):
                    type_swap_count += 1
                new["type_name"] = picked
        plants_out_list.append(new)

    out_obj = dict(data_in)
    out_obj["plants"] = plants_out_list

    args.plants_out.parent.mkdir(parents=True, exist_ok=True)
    with open(args.plants_out, "w") as f:
        json.dump(out_obj, f, indent=2)
    print(f"wrote {len(plants_out_list)} plants to {args.plants_out} (seed={args.seed})")
    print(f"  source class distribution preserved from {args.plants_in}")
    if keep_types:
        print("  type_name kept identical to source (--keep-types)")
    else:
        print(
            f"  type_name re-rolled within class: {type_swap_count} of "
            f"{len(plants_out_list)} plants got a different variant"
        )
    if min_spacing_m > 0.0:
        print(f"  Poisson-disk min spacing: {min_spacing_m} m")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
