#!/usr/bin/env python3
"""Compute proportional CMA-ES targets so a new run reshapes its baseline by
the same % change as a reference run.

Reproduces the cross-initialization target matching of the paper's prior
ablation (Sec. "Results and Validation"): a run started from a different
initialization (e.g. random init) should aim for the same relative reshaping
as the reference run, not the same absolute values.

Reads:
- reference YAML (e.g. configs/optimizer/nice_park_all.yaml) for
  target_{svf,fit,shadow,biomass}
- reference step_00000/aggregated_metrics.json for the reference baseline
- new run's step_00000/aggregated_metrics.json (the new init's first step)

Prints the YAML fragment with corrected targets to paste into the new config.

target_fit is treated as an absolute target (it is pushed toward 0 by `all`),
so it is copied verbatim from the reference rather than scaled.

Usage:
    python scripts/reproduce/proportional_targets.py \
        configs/optimizer/nice_park_all.yaml \
        outputs/all/step_00000/aggregated_metrics.json \
        outputs/random_init_all/step_00000/aggregated_metrics.json
"""

from __future__ import annotations

import argparse
import json
import re
from pathlib import Path


def read_yaml_targets(yaml_path: Path) -> dict[str, float]:
    """Pull out target_{svf,fit,shadow,biomass} via line-scan (avoids a YAML dep)."""
    pattern = re.compile(
        r"^\s*(target_svf|target_fit|target_shadow|target_biomass)\s*:\s*"
        r"([-+]?\d*\.?\d+(?:[eE][-+]?\d+)?)\s*(?:#.*)?$"
    )
    out: dict[str, float] = {}
    with open(yaml_path) as f:
        for line in f:
            m = pattern.match(line)
            if m:
                out[m.group(1)] = float(m.group(2))
    return out


def read_baseline(metrics_path: Path) -> dict[str, float]:
    with open(metrics_path) as f:
        d = json.load(f)
    return {
        "svf": float(d.get("svf", 0.0)),
        "fit": float(d.get("fit", 0.0)),
        "shadow": float(d.get("avg_column_shadow_sum", 0.0)),
        "biomass": float(d.get("biomass", 0.0)),
    }


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(
        description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter
    )
    parser.add_argument("ref_yaml", type=Path, help="Reference optimizer YAML config")
    parser.add_argument(
        "ref_metrics", type=Path, help="Reference run's step_00000/aggregated_metrics.json"
    )
    parser.add_argument(
        "new_metrics", type=Path, help="New run's step_00000/aggregated_metrics.json"
    )
    args = parser.parse_args(argv)

    targets = read_yaml_targets(args.ref_yaml)
    ref = read_baseline(args.ref_metrics)
    new = read_baseline(args.new_metrics)

    print(f"Reference YAML:     {args.ref_yaml}")
    print(f"Reference baseline: {args.ref_metrics}")
    print(f"New baseline:       {args.new_metrics}")
    print()
    print(
        f"{'metric':<10} {'ref_baseline':>14} {'ref_target':>12} {'ratio':>8} "
        f"{'new_baseline':>14} {'new_target':>14}"
    )
    print(f"{'-'*10} {'-'*14} {'-'*12} {'-'*8} {'-'*14} {'-'*14}")

    new_targets: dict[str, float] = {}
    notes: list[str] = []
    for key in ("svf", "fit", "shadow", "biomass"):
        ref_b = ref[key]
        ref_t = targets.get(f"target_{key}", 0.0)
        new_b = new[key]

        if key == "fit":
            # fit's target is absolute (= 0 means "perfectly flat skyline"),
            # not proportional.
            new_t = ref_t
            ratio_str = "(abs)"
        elif abs(ref_b) < 1e-12:
            new_t = ref_t
            ratio_str = "-"
        else:
            ratio = ref_t / ref_b
            new_t = new_b * ratio
            ratio_str = f"{ratio:.3f}"

        # SVF is bounded in [0, 1]. If the multiplicative push exceeds 1.0,
        # fall back to an additive delta (same absolute delta-SVF as the
        # reference run); clamp to [0, 0.999].
        if key == "svf" and (new_t > 1.0 or new_t < 0.0):
            delta = ref_t - ref_b
            additive_t = max(0.0, min(0.999, new_b + delta))
            notes.append(
                f"  note: multiplicative target_svf={new_t:.4f} out of [0,1]; "
                f"using additive delta (baseline {new_b:.4f} + {delta:+.4f}) "
                f"-> {additive_t:.4f}"
            )
            new_t = additive_t
            ratio_str = "(add)"

        new_targets[key] = new_t
        print(
            f"{key:<10} {ref_b:>14.4f} {ref_t:>12.4f} {ratio_str:>8} "
            f"{new_b:>14.4f} {new_t:>14.4f}"
        )

    for n in notes:
        print(n)

    print()
    print("YAML fragment for new optimizer config:")
    print(f"  target_svf:     {new_targets['svf']:.4f}")
    print(f"  target_fit:     {new_targets['fit']:.4f}")
    print(f"  target_shadow:  {new_targets['shadow']:.2f}")
    print(f"  target_biomass: {new_targets['biomass']:.0f}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
