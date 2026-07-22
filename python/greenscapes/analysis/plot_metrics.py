"""Plot the per-generation metric history of a CMA-ES refinement run.

Reproduces the optimization-trace plots of the paper (Sec. "Results and
Validation"): the engine's `optimize-inside` mode writes one
`step_NNNNN/aggregated_metrics.json` per saved generation into its output
directory and copies the run's YAML config next to them as `config.yaml`.
This tool reads those artifacts and renders stacked history plots for every
metric present (objective value, SVF, skyline fit, avg_column_shadow_sum,
biomass, and noise reduction in dB when the acoustic objective was active),
with dashed target lines taken from the config.

Usage:
    python -m greenscapes.analysis.plot_metrics outputs/my_run
    python -m greenscapes.analysis.plot_metrics outputs/my_run --out trace.png
"""

from __future__ import annotations

import argparse
import json
import math
import re
from pathlib import Path


def _parse_step_from_dirname(p: Path) -> int | None:
    m = re.match(r"^step_(\d+)$", p.name)
    return int(m.group(1)) if m else None


def find_step_metrics_files(run_dir: Path) -> list[tuple[int, Path]]:
    """Return sorted (step_idx, metrics_path) pairs for `step_NNNNN/aggregated_metrics.json`."""
    metric_files: list[tuple[int, Path]] = []
    for d in run_dir.iterdir():
        if not d.is_dir():
            continue
        step = _parse_step_from_dirname(d)
        if step is None:
            continue
        agg = d / "aggregated_metrics.json"
        if agg.exists():
            metric_files.append((step, agg))
    metric_files.sort(key=lambda t: t[0])
    return metric_files


def read_targets(config_path: Path) -> dict[str, float | None]:
    """Read optimizer targets from the config the engine copied into the run dir.

    Honors the key aliases the engine accepts: target_fit/target_flatness,
    target_shadow/target_avg_column_shadow_sum, target_biomass/target_volume.
    """
    if not config_path.exists():
        raise FileNotFoundError(f"Config not found: {config_path}")
    if config_path.suffix.lower() not in (".yaml", ".yml"):
        raise ValueError(f"Config must be a YAML file (.yaml/.yml): {config_path}")

    try:
        import yaml
    except Exception as e:
        raise RuntimeError("Missing dependency: PyYAML (install `pyyaml`).") from e

    doc = yaml.safe_load(config_path.read_text(encoding="utf-8")) or {}
    if not isinstance(doc, dict):
        raise ValueError(f"Invalid YAML root object in config: {config_path}")

    def first(*keys: str) -> float | None:
        for key in keys:
            if key in doc:
                return float(doc[key])
        return None

    return {
        "svf": first("target_svf"),
        "fit": first("target_fit", "target_flatness"),
        "shadow": first("target_shadow", "target_avg_column_shadow_sum"),
        "biomass": first("target_biomass", "target_volume"),
        "noise": first("target_noise_reduction"),
    }


def _get_optional_float(doc: dict, key: str) -> float | None:
    if key not in doc:
        return None
    try:
        return float(doc[key])
    except (TypeError, ValueError):
        return None


def _all_nan(values: list[float]) -> bool:
    # Treat empty as "all missing" so the subplot can safely be omitted.
    if not values:
        return True
    return all(math.isnan(v) for v in values)


# Panel name -> key in aggregated_metrics.json.
METRIC_KEYS: dict[str, str] = {
    "best_global_f": "optimizer_best_global_f",
    "svf": "svf",
    "fit": "fit",
    "shadow": "avg_column_shadow_sum",
    "biomass": "biomass",
    "noise": "noise_reduction_db",
}

# Panel name -> (display name, y-axis label). Panels are stacked in this order.
PANEL_SPECS: list[tuple[str, str, str]] = [
    ("best_global_f", "optimizer_best_global_f", "best_global_f"),
    ("svf", "SVF", "SVF"),
    ("fit", "Fit", "fit"),
    ("shadow", "avg_column_shadow_sum", "shadow"),
    ("biomass", "biomass", "biomass"),
    ("noise", "noise reduction (dB)", "dB"),
]


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(
        description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter
    )
    parser.add_argument(
        "run_dir",
        help="Optimizer run output directory (contains step_NNNNN/ and config.yaml)",
    )
    parser.add_argument(
        "--out",
        default=None,
        help="Output PNG path. Default: <run_dir>/metrics_history.png",
    )
    args = parser.parse_args(argv)

    run_dir = Path(args.run_dir).expanduser().resolve()
    if not run_dir.exists():
        raise FileNotFoundError(f"Run dir not found: {run_dir}")

    metric_files = find_step_metrics_files(run_dir)
    if not metric_files:
        raise RuntimeError(f"No step_NNNNN/aggregated_metrics.json found in: {run_dir}")

    steps: list[int] = []
    series: dict[str, list[float]] = {name: [] for name in METRIC_KEYS}
    for step, path in metric_files:
        doc = json.loads(path.read_text(encoding="utf-8"))
        steps.append(int(step))
        for name, key in METRIC_KEYS.items():
            value = _get_optional_float(doc, key)
            series[name].append(value if value is not None else float("nan"))

    targets = read_targets(run_dir / "config.yaml")

    out_path = (
        Path(args.out).expanduser().resolve() if args.out else run_dir / "metrics_history.png"
    )
    out_path.parent.mkdir(parents=True, exist_ok=True)

    import matplotlib

    matplotlib.use("Agg", force=True)
    import matplotlib.pyplot as plt
    from matplotlib.ticker import MaxNLocator

    plots: list[tuple[str, list[float], float | None, str]] = []
    for name, display, y_label in PANEL_SPECS:
        values = series[name]
        if _all_nan(values):
            continue
        target = targets.get(name)
        title = f"{display} (target={target:.3f})" if target is not None else display
        plots.append((title, values, target, y_label))

    if not plots:
        raise RuntimeError("No plottable metrics found in step JSON files.")

    fig_h = max(3.5, 2.5 * len(plots))
    fig, _axes = plt.subplots(len(plots), 1, sharex=True, figsize=(10, fig_h))
    fig.suptitle("Optimization metrics per generation")

    # `plt.subplots` returns either a single Axes or a numpy.ndarray of Axes;
    # `fig.axes` is always a flat list of Axes objects.
    axes_list = list(fig.axes)

    for ax, (title, values, target, y_label) in zip(axes_list, plots):
        ax.set_title(title)
        ax.plot(steps, values, linewidth=2.0)
        if target is not None:
            ax.axhline(float(target), linestyle="--", linewidth=1.5, color="black", alpha=0.7)
        ax.set_ylabel(y_label)
        ax.set_xlabel("generation (step)")
        ax.grid(True, alpha=0.25)

    # Force integer generation ticks (no 0.5, 1.5, etc).
    for ax in axes_list:
        ax.xaxis.set_major_locator(MaxNLocator(integer=True))
        # When sharex=True, matplotlib hides x tick labels for non-bottom subplots
        # by default. Re-enable them so each subplot shows its own x-axis values.
        ax.tick_params(axis="x", which="both", labelbottom=True)

    fig.tight_layout(rect=(0, 0, 1, 0.96))
    fig.savefig(out_path, dpi=170)
    plt.close(fig)

    print(str(out_path))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
