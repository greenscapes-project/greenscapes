#!/usr/bin/env python3
"""Apply percent-deltas to a step_00000 baseline and emit a YAML target block.

Reproduces the target construction of the paper's steering experiments
(Sec. "Results and Validation", e.g. shade +20% / biomass -20%): read the
baseline metrics from a run's first optimizer step and print the `target_*`
YAML block that steers a refinement run by the requested percentage.

DELTA forms:
  +20     increase by 20%   (target = baseline * 1.20)
  -20     decrease by 20%   (target = baseline * 0.80)
  hold    no change         (target = baseline)         [default if omitted]
  abs(X)  absolute literal  (target = X)

Metric names: svf, fit, shadow, biomass.

Usage (increase shadow by 20%, decrease biomass by 20%, leave svf/fit alone):
    python scripts/reproduce/delta_targets.py \
        outputs/random_init/step_00000/aggregated_metrics.json \
        shadow=+20 biomass=-20
"""

from __future__ import annotations

import argparse
import json
import sys

METRIC_TO_JSON: dict[str, str] = {
    "svf": "svf",
    "fit": "fit",
    "shadow": "avg_column_shadow_sum",
    "biomass": "biomass",
}


def parse_delta(s: str) -> tuple[str, float]:
    """Parse one DELTA form into ("mult"|"abs", value)."""
    s = s.strip()
    if s == "hold":
        return ("mult", 1.0)
    if s.startswith("abs(") and s.endswith(")"):
        return ("abs", float(s[4:-1]))
    if s.startswith("+") or s.startswith("-"):
        return ("mult", 1.0 + float(s) / 100.0)
    raise ValueError(f"unrecognized delta: {s!r}")


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(
        description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter
    )
    parser.add_argument(
        "metrics_json", help="Baseline step_00000/aggregated_metrics.json of a run"
    )
    parser.add_argument(
        "deltas",
        nargs="*",
        metavar="METRIC=DELTA",
        help="Per-metric delta, e.g. shadow=+20 biomass=-20 svf=hold fit=abs(0.1)",
    )
    args = parser.parse_args(argv)

    deltas: dict[str, tuple[str, float]] = {}
    for arg in args.deltas:
        if "=" not in arg:
            print(f"ignoring malformed arg: {arg!r}", file=sys.stderr)
            continue
        k, v = arg.split("=", 1)
        if k not in METRIC_TO_JSON:
            print(f"unknown metric: {k!r}; valid: {list(METRIC_TO_JSON)}", file=sys.stderr)
            return 1
        deltas[k] = parse_delta(v)

    with open(args.metrics_json) as f:
        d = json.load(f)

    baselines = {m: float(d.get(jk, 0.0)) for m, jk in METRIC_TO_JSON.items()}

    print(f"# Baselines from {args.metrics_json}")
    for m in ("svf", "fit", "shadow", "biomass"):
        print(f"#   {m}: {baselines[m]:.4f}")
    print()
    print("# YAML target block (paste into configs/optimizer/<your>.yaml):")
    for m in ("svf", "fit", "shadow", "biomass"):
        kind, val = deltas.get(m, ("mult", 1.0))
        if kind == "abs":
            t = val
            note = f"absolute {val}"
        else:
            t = baselines[m] * val
            pct = (val - 1.0) * 100.0
            note = (
                "hold (baseline)"
                if abs(pct) < 1e-9
                else f"{pct:+.1f}% vs baseline {baselines[m]:.4f}"
            )
        # Use a precision that suits the metric magnitude.
        if abs(t) < 1.0:
            print(f"target_{m}: {t:.4f}    # {note}")
        elif abs(t) < 1000.0:
            print(f"target_{m}: {t:.2f}      # {note}")
        else:
            print(f"target_{m}: {t:.0f}        # {note}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
