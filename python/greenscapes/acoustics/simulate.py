"""Scene-level acoustic-exposure simulation (CLI).

Invoked by the engine's `optimize-inside` mode for every candidate when the
acoustic objective is enabled, and usable standalone:

    python -m greenscapes.acoustics.simulate --grid voxels.u8 --meta voxels_meta.json

Inputs are produced by the engine (`engine/src/metrics/acoustics.rs`): a raw
``uint8`` voxel grid (material ids; 0 = air, 1-253 = vegetation species,
254 = building, ground added here) and a JSON metadata file with dimensions,
axis order, voxel size, the source voxel, and the receiver voxels sampled
along the path network.

Two matched simulations run - the candidate scene and a free-field reference
in which vegetation voxels are replaced by air (buildings and ground are kept
identical) - and the excess attenuation

    dB = -10 * log10(E_with / E_free)

is reported per receiver (time-integrated energies) and as the mean, printed
as a single JSON line on stdout.
"""

from __future__ import annotations

import argparse
import json
import sys
from pathlib import Path

import numpy as np

from .materials import BUILDING_ID, GROUND_ID, MaterialLuts, load_species_acoustics
from .solver import DiffusionSolver

# Impulse amplitude and the relative total-energy threshold that ends the
# simulation (the ratio-based objective is insensitive to the absolute scale).
SOUND_STRENGTH = 9e15
ENERGY_STOP_RELATIVE = 1e-14
DEFAULT_MAX_STEPS = 60_000
CFL_SAFETY = 0.4


def load_grid(grid_path: Path, meta: dict) -> np.ndarray:
    nx, nz, ny = meta["dims"]
    if meta.get("order", "xzy") != "xzy":
        raise ValueError(f"unsupported grid order {meta.get('order')!r}")
    raw = np.fromfile(grid_path, dtype=np.uint8)
    if raw.size != nx * nz * ny:
        raise ValueError(f"grid size {raw.size} does not match dims {meta['dims']}")
    # Engine order [x][z-horizontal][y-vertical] maps directly onto the
    # solver's [x][y-horizontal][z-vertical] layout.
    return raw.reshape(nx, nz, ny)


def main(argv=None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--grid", required=True, help="Raw uint8 voxel grid (voxels.u8)")
    parser.add_argument("--meta", required=True, help="Grid metadata JSON (voxels_meta.json)")
    parser.add_argument(
        "--stats",
        default=None,
        help="Species acoustic descriptors (species.json or legacy material_stats.json). "
        "Defaults to the `species_db` path recorded in the metadata.",
    )
    parser.add_argument("--max-steps", type=int, default=DEFAULT_MAX_STEPS)
    parser.add_argument("--strength", type=float, default=SOUND_STRENGTH)
    args = parser.parse_args(argv)

    meta = json.loads(Path(args.meta).read_text())
    grid = load_grid(Path(args.grid), meta)
    voxel_size = float(meta.get("voxel_size_m", 1.0))

    stats_path = args.stats or meta.get("species_db") or ""
    stats = None
    if stats_path:
        try:
            stats = load_species_acoustics(stats_path)
        except Exception as e:  # noqa: BLE001
            print(f"warning: cannot load species stats from {stats_path}: {e}", file=sys.stderr)
    if not stats:
        print(
            "warning: no species acoustic descriptors; vegetation voxels will use "
            "generic broadleaf defaults",
            file=sys.stderr,
        )
        stats = {
            1: {"s_rand": 0.7, "d_n": 0.75, "alpha": 0.27, "mu_avg": [0.1, 0.9, 0.1]},
        }
    luts = MaterialLuts(stats)

    veg_ids = np.unique(grid)
    unknown = [
        int(v)
        for v in veg_ids
        if 0 < v < BUILDING_ID and v not in stats
    ]
    if unknown:
        # Unknown ids fall back to the first known species' parameters.
        first = next(iter(stats))
        for v in unknown:
            luts.d_x[v] = luts.d_x[first]
            luts.d_y[v] = luts.d_y[first]
            luts.d_z[v] = luts.d_z[first]
            luts.decay[v] = luts.decay[first]
        print(f"warning: material ids {unknown} missing from stats; using id {first}", file=sys.stderr)

    # Pad one air voxel on every side (open Dirichlet border), then make the
    # bottom layer a perfectly absorbing ground plane.
    grid = np.pad(grid, 1, mode="constant", constant_values=0)
    grid[:, :, 0] = GROUND_ID

    # Free-field reference: vegetation replaced by air; buildings and ground
    # identical in both runs (isolates the vegetation effect).
    grid_free = grid.copy()
    vegetation_mask = (grid_free > 0) & (grid_free != GROUND_ID) & (grid_free != BUILDING_ID)
    grid_free[vegetation_mask] = 0

    # Timestep from the CFL stability bound (paper: explicit forward Euler
    # with a CFL-chosen timestep), with a safety factor.
    d_max = luts.max_diffusion()
    dt_cfl = voxel_size * voxel_size / (6.0 * d_max)
    dt = CFL_SAFETY * dt_cfl
    if dt >= dt_cfl:
        raise RuntimeError(f"CFL violated: dt={dt} >= {dt_cfl}")

    # +1 on every axis for the padding.
    source = [tuple(c + 1 for c in meta["source"])]
    receivers = [tuple(c + 1 for c in r) for r in meta["receivers"]]

    s_with = DiffusionSolver(grid, luts, dt, voxel_size, GROUND_ID)
    s_free = DiffusionSolver(grid_free, luts, dt, voxel_size, GROUND_ID)
    s_with.inject(source, args.strength)
    s_free.inject(source, args.strength)

    energy_stop = args.strength * ENERGY_STOP_RELATIVE
    e_with = np.zeros(len(receivers), dtype=np.float64)
    e_free = np.zeros(len(receivers), dtype=np.float64)

    steps = 0
    for steps in range(1, args.max_steps + 1):
        s_with.step()
        s_free.step()
        e_with += np.asarray(s_with.sample(receivers))
        e_free += np.asarray(s_free.sample(receivers))
        # Check the stop criterion sparsely; total-energy reduction is a sync.
        if steps % 50 == 0 and s_free.total_energy() < energy_stop:
            break

    per_receiver = []
    for i in range(len(receivers)):
        if e_free[i] <= 0.0 or e_with[i] <= 0.0:
            per_receiver.append(None)
            continue
        per_receiver.append(float(-10.0 * np.log10(e_with[i] / e_free[i])))
    valid = [v for v in per_receiver if v is not None]
    mean_db = float(np.mean(valid)) if valid else 0.0

    print(
        json.dumps(
            {
                "mean_attenuation_db": mean_db,
                "per_receiver_db": per_receiver,
                "steps": steps,
                "dt": dt,
                "backend": s_with.backend,
            }
        )
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
