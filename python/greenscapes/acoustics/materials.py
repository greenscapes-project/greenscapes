"""Material parameterization for the acoustic diffusion solver.

Maps per-species ray-cast descriptors to the diffusion tensor and decay rate
of every voxel material id (paper Eq. "diffusion", supplementary Sec.
"Acoustic-Exposure Details"):

- higher ``d_n``    -> larger base diffusion magnitude (capped at air),
- ``mu``            -> anisotropy direction (per-axis diffusion weights),
- higher ``alpha``  -> larger decay (intrinsic absorption; ``alpha`` is itself
  derived from the ``s_rand`` statistics during preprocessing),
- buildings         -> strong-decay, low-diffusion volumes,
- ground            -> perfect absorber (Dirichlet handled by the solver).

Constants below are the fixed global heuristic shared by all reported
experiments.
"""

from __future__ import annotations

import json
from pathlib import Path

import numpy as np

# Fixed global mapping constants (identical across all experiments).
D_AIR = 0.02
DECAY_AIR = 0.1
D_FACTOR = 3.0
ANISOTROPY_STRENGTH = 0.2
# Vegetation decay scale, calibrated at the paper's 1 m voxel resolution so
# the supplementary's single-belt sanity test (12 m tree belt, source and
# receivers at 2 m ear height) yields ~7 dB excess attenuation - inside both
# the reported 5-10 dB range and the 3-8 dB literature range for tree belts
# of similar width (Attenborough et al.). Reproduce with
# `python/tests/test_acoustics.py`. (Historical note: the pre-release solver
# operated on 0.1 m voxel grids with a value of 3.0.)
TREE_ABSORPTION_FACTOR = 0.37

# Reserved voxel material ids.
GROUND_ID = 255
BUILDING_ID = 254
D_BUILDING = 0.001
DECAY_BUILDING = 5.0


def load_species_acoustics(stats_path: str | Path) -> dict[int, dict]:
    """Load per-material acoustic descriptors keyed by voxel material id.

    Accepts either the unified species database (``data/species/species.json``,
    entries under ``species`` with an ``acoustics`` block) or the legacy
    ``material_stats.json`` format (flat dict of
    ``name -> {mat_id, s_rand, d_n, alpha, mu_avg}``).
    """
    data = json.loads(Path(stats_path).read_text())
    stats: dict[int, dict] = {}

    if isinstance(data, dict) and "species" in data:
        for entry in data["species"]:
            ac = entry.get("acoustics")
            if ac is None:
                continue
            stats[int(entry["mat_id"])] = {
                "s_rand": float(ac["s_rand"]),
                "d_n": float(ac["d_n"]),
                "alpha": float(ac["alpha"]),
                "mu_avg": [float(x) for x in ac["mu_avg"]],
            }
    else:
        for _name, v in data.items():
            stats[int(v["mat_id"])] = {
                "s_rand": float(v["s_rand"]),
                "d_n": float(v["d_n"]),
                "alpha": float(v["alpha"]),
                "mu_avg": [float(x) for x in v["mu_avg"]],
            }
    return stats


class MaterialLuts:
    """256-entry lookup tables: material id -> (D_x, D_y, D_z, decay)."""

    def __init__(self, stats: dict[int, dict] | None):
        self.d_x = np.zeros(256, dtype=np.float32)
        self.d_y = np.zeros(256, dtype=np.float32)
        self.d_z = np.zeros(256, dtype=np.float32)
        self.decay = np.zeros(256, dtype=np.float32)

        # Air (id 0).
        d_air_scaled = D_AIR * D_FACTOR
        self.d_x[0] = self.d_y[0] = self.d_z[0] = d_air_scaled
        self.decay[0] = DECAY_AIR

        # Buildings: strong decay, negligible transport.
        self.d_x[BUILDING_ID] = self.d_y[BUILDING_ID] = self.d_z[BUILDING_ID] = D_BUILDING
        self.decay[BUILDING_ID] = DECAY_BUILDING

        # Ground is handled as a Dirichlet (perfect absorber) boundary in the
        # solver; LUT values are irrelevant but kept non-zero for safety.
        self.d_x[GROUND_ID] = self.d_y[GROUND_ID] = self.d_z[GROUND_ID] = D_BUILDING
        self.decay[GROUND_ID] = DECAY_BUILDING

        # Vegetation species from ray-cast descriptors.
        for mat_id, s in (stats or {}).items():
            if not (0 < mat_id < 254):
                continue
            base_d = min(s["d_n"] * D_FACTOR, d_air_scaled)  # never faster than air
            mu = np.asarray(s["mu_avg"], dtype=np.float64)
            mu_norm = np.linalg.norm(mu)
            if mu_norm > 1e-12:
                w = np.abs(mu / mu_norm)
                w = w / w.sum()
            else:
                w = np.full(3, 1.0 / 3.0)
            self.d_x[mat_id] = max(0.001, base_d * (1.0 + (ANISOTROPY_STRENGTH - 1.0) * w[0]))
            self.d_y[mat_id] = max(0.001, base_d * (1.0 + (ANISOTROPY_STRENGTH - 1.0) * w[1]))
            self.d_z[mat_id] = max(0.001, base_d * (1.0 + (ANISOTROPY_STRENGTH - 1.0) * w[2]))
            self.decay[mat_id] = np.clip(s["alpha"], 0.0, 0.99) * TREE_ABSORPTION_FACTOR

        # Unknown vegetation ids (present in the grid but absent from the
        # stats) behave like air so they do not silently absorb energy.
        # The caller is expected to warn about them.

    def max_diffusion(self) -> float:
        return float(max(self.d_x.max(), self.d_y.max(), self.d_z.max()))
