#!/usr/bin/env python3
"""Generate a random feasible initial plants JSON for a parcel.

Reproduces the random-initialization baseline of the paper's prior ablation
(Sec. "Results and Validation": VLM prior vs. random initialization). Each
plant gets:
- random (lat, lon) sampled uniformly inside the parcel polygon
  (rejection sampling)
- random type_name from {smalltree, bigtree, shrub} with weighted
  probabilities
- random scale in [0.5, 1.5]
- random rotation in [0, 360)

The output JSON has the shape consumed by the engine:
  {"plants": [{"type_name": ..., "lat": ..., "lon": ..., "scale": ...,
               "rotation": ...}, ...]}

Usage:
    python scripts/reproduce/make_random_plants.py \
        data/parcels/joyce-kilmer-park-parcel-1m.json \
        data/plants/joyce-kilmer-random-init.json --n-plants 200 --seed 42
"""

from __future__ import annotations

import argparse
import json
import random
import sys
from pathlib import Path

# Weighted plant-type mix for random initialization. Matches the rough
# composition of the paper's Joyce Kilmer runs.
TYPE_WEIGHTS: list[tuple[str, float]] = [
    ("smalltree", 0.60),
    ("bigtree", 0.15),
    ("shrub", 0.25),
]

SCALE_MIN = 0.5
SCALE_MAX = 1.5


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
    parser.add_argument(
        "parcel_json", type=Path, help="Parcel polygon JSON ({'parcel': [{lat, lon}, ...]})"
    )
    parser.add_argument("out_plants_json", type=Path, help="Output plants JSON path")
    parser.add_argument(
        "--n-plants", type=int, default=200, help="Number of plants to place (default: 200)"
    )
    parser.add_argument("--seed", type=int, default=42, help="RNG seed (default: 42)")
    args = parser.parse_args(argv)

    with open(args.parcel_json) as f:
        parcel_data = json.load(f)
    raw = parcel_data.get("parcel")
    if not isinstance(raw, list) or len(raw) < 3:
        print(f"parcel polygon missing or too short in {args.parcel_json}", file=sys.stderr)
        return 1
    polygon = [(p["lon"], p["lat"]) for p in raw]
    lons = [p[0] for p in polygon]
    lats = [p[1] for p in polygon]
    min_lon, max_lon = min(lons), max(lons)
    min_lat, max_lat = min(lats), max(lats)

    rng = random.Random(args.seed)
    types = [t for t, _ in TYPE_WEIGHTS]
    weights = [w for _, w in TYPE_WEIGHTS]

    plants: list[dict] = []
    attempts = 0
    max_attempts = args.n_plants * 200
    while len(plants) < args.n_plants and attempts < max_attempts:
        attempts += 1
        lon = rng.uniform(min_lon, max_lon)
        lat = rng.uniform(min_lat, max_lat)
        if not point_in_polygon(lon, lat, polygon):
            continue
        plants.append(
            {
                "type_name": rng.choices(types, weights=weights, k=1)[0],
                "lat": lat,
                "lon": lon,
                "scale": rng.uniform(SCALE_MIN, SCALE_MAX),
                "rotation": rng.uniform(0.0, 360.0),
            }
        )

    if len(plants) < args.n_plants:
        print(
            f"WARN: placed only {len(plants)}/{args.n_plants} plants after {attempts} samples "
            f"(parcel may be very thin or non-convex)",
            file=sys.stderr,
        )

    args.out_plants_json.parent.mkdir(parents=True, exist_ok=True)
    with open(args.out_plants_json, "w") as f:
        json.dump({"plants": plants}, f, indent=2)
    print(f"wrote {len(plants)} plants to {args.out_plants_json} (seed={args.seed})")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
