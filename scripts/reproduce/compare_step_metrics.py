#!/usr/bin/env python3
"""Side-by-side markdown comparison of two aggregated_metrics.json files.

Reproduces the baseline-vs-baseline tables of the paper's prior ablation
(Sec. "Results and Validation"):
- compare two inits' step_00000 baselines BEFORE CMA-ES refinement
- compare two runs' final step metrics AFTER CMA-ES refinement

Compared keys: avg_column_shadow_sum, biomass, and noise_reduction_db when
present in either file.

Usage:
    python scripts/reproduce/compare_step_metrics.py \
        vlm_prior=outputs/vlm_prior/step_00000/aggregated_metrics.json \
        random_position=outputs/random_position/step_00000/aggregated_metrics.json
"""

from __future__ import annotations

import argparse
import json
from pathlib import Path

# (display name, JSON key, format spec). Always compared.
BASE_METRICS: list[tuple[str, str, str]] = [
    ("shadow", "avg_column_shadow_sum", ".4f"),
    ("biomass", "biomass", ".0f"),
]

# Compared only when the key is present in either file.
OPTIONAL_METRICS: list[tuple[str, str, str]] = [
    ("noise (dB)", "noise_reduction_db", ".2f"),
]


def parse_labeled_path(s: str) -> tuple[str, Path]:
    if "=" not in s:
        raise argparse.ArgumentTypeError(f"expected LABEL=PATH, got {s!r}")
    label, path = s.split("=", 1)
    return label.strip(), Path(path.strip())


def load_doc(path: Path) -> dict:
    with open(path) as f:
        return json.load(f)


def fmt(v: float, spec: str) -> str:
    return f"{v:{spec}}"


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(
        description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter
    )
    parser.add_argument(
        "a", type=parse_labeled_path, metavar="LABEL_A=PATH_A",
        help="First run: label and path to its aggregated_metrics.json",
    )
    parser.add_argument(
        "b", type=parse_labeled_path, metavar="LABEL_B=PATH_B",
        help="Second run: label and path to its aggregated_metrics.json",
    )
    args = parser.parse_args(argv)

    label_a, path_a = args.a
    label_b, path_b = args.b
    doc_a = load_doc(path_a)
    doc_b = load_doc(path_b)

    metrics = list(BASE_METRICS)
    for name, key, spec in OPTIONAL_METRICS:
        if key in doc_a or key in doc_b:
            metrics.append((name, key, spec))

    header_cells = ["metric", label_a, label_b, "delta abs", "delta %"]
    rows: list[list[str]] = []
    for name, key, spec in metrics:
        va = float(doc_a.get(key, 0.0))
        vb = float(doc_b.get(key, 0.0))
        delta_abs = vb - va
        if abs(va) > 1e-12:
            delta_pct = (vb - va) / va * 100.0
            pct_str = f"{delta_pct:+.1f}%"
        else:
            pct_str = "n/a"
        rows.append([name, fmt(va, spec), fmt(vb, spec), fmt(delta_abs, spec), pct_str])

    # Width-align each column for clean plain-text rendering.
    widths = [
        max(len(c) for c in (header_cells[i], *(r[i] for r in rows)))
        for i in range(len(header_cells))
    ]

    def line(cells: list[str]) -> str:
        return "| " + " | ".join(
            cell.ljust(widths[i]) if i == 0 else cell.rjust(widths[i])
            for i, cell in enumerate(cells)
        ) + " |"

    sep = "| " + " | ".join(
        "-" * widths[i] if i == 0 else ("-" * (widths[i] - 1) + ":")
        for i in range(len(header_cells))
    ) + " |"

    print(f"# {label_a} vs {label_b} - metric comparison")
    print()
    print(f"- **{label_a}**: `{path_a}`")
    print(f"- **{label_b}**: `{path_b}`")
    print()
    print(line(header_cells))
    print(sep)
    for r in rows:
        print(line(r))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
