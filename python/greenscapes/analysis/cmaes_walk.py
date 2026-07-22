"""Visualize the attribute-space walk of GMM species substitution.

Reproduces the paper's Fig. "CMA-ES walk" (Sec. "CMA-ES Refinement"). During
refinement every plant instance carries a 6D attribute proposal
z = [a, b, c, k_shade, k_bio, k_ac] (paper Eq. 1). The engine assigns each
proposal to the species with the maximum posterior under the species GMM;
proposals outside every admissible Mahalanobis ellipsoid are projected back
onto the closest one. Every saved step logs the winning assignments into
`step_NNNNN/aggregated_metrics.json` under `species_assignments`.

For one plant instance (--plant) this tool:
- projects the per-step proposals and all species kernel means to 2D with a
  PCA fitted on the kernel means (plain numpy SVD, no sklearn),
- draws every species kernel as a 2-sigma ellipse (the diagonal 6D sigma
  vector transformed through the PCA axes),
- draws the walk as an arrowed polyline, coloring each point by the assigned
  species and marking projected proposals with a distinct "X" marker.

Usage:
    python -m greenscapes.analysis.cmaes_walk outputs/my_run --plant 0 \
        --species-db data/species/species.json --out walk.png
"""

from __future__ import annotations

import argparse
import json
import math
import re
import sys
from pathlib import Path

import numpy as np

# Attribute order of the z vector; must match the engine's `SpeciesEntry`.
ATTR_KEYS: tuple[str, ...] = ("a", "b", "c", "k_shade", "k_bio", "k_ac")
N_SIGMA = 2.0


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


def collect_walk(metric_files: list[tuple[int, Path]], plant: int) -> list[dict]:
    """Collect the per-step species assignment of one plant index.

    Each record: {step, species, model, z (ndarray shape (6,)), mahalanobis,
    projected}. Steps whose `species_assignments` is missing or null (runs
    without GMM substitution) are skipped.
    """
    walk: list[dict] = []
    for step, path in metric_files:
        doc = json.loads(path.read_text(encoding="utf-8"))
        assignments = doc.get("species_assignments")
        if not isinstance(assignments, list):
            continue
        for entry in assignments:
            if not isinstance(entry, dict) or entry.get("plant") != plant:
                continue
            z = np.asarray(entry.get("z", []), dtype=float)
            if z.shape != (len(ATTR_KEYS),):
                continue
            walk.append(
                {
                    "step": step,
                    "species": str(entry.get("species", "?")),
                    "model": str(entry.get("model", "?")),
                    "z": z,
                    "mahalanobis": float(entry.get("mahalanobis", float("nan"))),
                    "projected": bool(entry.get("projected", False)),
                }
            )
            break
    return walk


def load_species_kernels(species_db: Path) -> list[dict]:
    """Load the Gaussian kernel of every species from the species database.

    Each record: {name, mu (ndarray shape (6,)), sigma (ndarray shape (6,))}
    with attribute order `ATTR_KEYS`.
    """
    doc = json.loads(species_db.read_text(encoding="utf-8"))
    entries = doc.get("species")
    if not isinstance(entries, list) or not entries:
        raise ValueError(f"{species_db}: missing top-level `species` array")
    kernels: list[dict] = []
    for s in entries:
        kernels.append(
            {
                "name": str(s["name"]),
                "mu": np.asarray([float(s["attributes"][k]) for k in ATTR_KEYS]),
                "sigma": np.asarray([float(s["sigma"][k]) for k in ATTR_KEYS]),
            }
        )
    return kernels


def fit_pca(means: np.ndarray) -> tuple[np.ndarray, np.ndarray, np.ndarray]:
    """Fit a 2-component PCA on the kernel means (n, 6) via numpy SVD.

    Returns (center (6,), components (2, 6) with orthonormal rows,
    explained variance ratio (2,)).
    """
    center = means.mean(axis=0)
    _, s, vt = np.linalg.svd(means - center, full_matrices=False)
    if vt.shape[0] < 2:
        raise ValueError("PCA needs at least two species kernel means")
    var = s**2
    explained = var[:2] / var.sum() if var.sum() > 0.0 else np.zeros(2)
    return center, vt[:2], explained


def project_to_plane(z: np.ndarray, center: np.ndarray, components: np.ndarray) -> np.ndarray:
    """Project 6D attribute vectors ((6,) or (n, 6)) onto the PCA plane -> (n, 2)."""
    return (np.atleast_2d(z) - center) @ components.T


def plot_walk(
    walk: list[dict],
    kernels: list[dict],
    center: np.ndarray,
    components: np.ndarray,
    explained: np.ndarray,
    plant: int,
    out_path: Path,
) -> None:
    """Render the kernel ellipses and the arrowed walk polyline to a PNG."""
    import matplotlib

    matplotlib.use("Agg", force=True)
    import matplotlib.pyplot as plt
    from matplotlib.colors import to_rgba
    from matplotlib.lines import Line2D
    from matplotlib.patches import Ellipse

    fig, ax = plt.subplots(figsize=(9.5, 8))

    cmap = plt.get_cmap("tab20")
    color_of = {k["name"]: cmap(i % cmap.N) for i, k in enumerate(kernels)}
    fallback_color = (0.35, 0.35, 0.35, 1.0)

    # Track data bounds manually: `add_patch` does not autoscale to ellipses.
    xs: list[float] = []
    ys: list[float] = []

    for k in kernels:
        color = color_of[k["name"]]
        mu2 = project_to_plane(k["mu"], center, components)[0]
        # Marginalize the diagonal 6D kernel onto the PCA plane:
        # cov2 = W diag(sigma^2) W^T with W the (2, 6) component matrix.
        cov2 = components @ np.diag(k["sigma"] ** 2) @ components.T
        vals, vecs = np.linalg.eigh(cov2)  # ascending eigenvalues
        vals = np.clip(vals, 0.0, None)
        angle = math.degrees(math.atan2(vecs[1, 1], vecs[0, 1]))  # major axis
        ax.add_patch(
            Ellipse(
                xy=mu2,
                width=2.0 * N_SIGMA * math.sqrt(vals[1]),
                height=2.0 * N_SIGMA * math.sqrt(vals[0]),
                angle=angle,
                facecolor=to_rgba(color, 0.10),
                edgecolor=to_rgba(color, 0.9),
                linewidth=1.2,
                zorder=1,
            )
        )
        ax.plot(mu2[0], mu2[1], marker="+", color=color, markersize=6, mew=1.2, zorder=2)
        ax.annotate(
            k["name"], mu2, textcoords="offset points", xytext=(4, 4), fontsize=7,
            color=to_rgba(color, 0.9), zorder=2,
        )
        radius = N_SIGMA * math.sqrt(vals[1])
        xs.extend((mu2[0] - radius, mu2[0] + radius))
        ys.extend((mu2[1] - radius, mu2[1] + radius))

    pts = project_to_plane(np.stack([w["z"] for w in walk]), center, components)
    xs.extend(pts[:, 0])
    ys.extend(pts[:, 1])

    ax.plot(pts[:, 0], pts[:, 1], color="0.5", linewidth=1.0, alpha=0.8, zorder=3)
    for i in range(len(pts) - 1):
        ax.annotate(
            "",
            xy=tuple(pts[i + 1]),
            xytext=tuple(pts[i]),
            arrowprops=dict(arrowstyle="-|>", color="0.35", linewidth=0.9, shrinkA=3, shrinkB=3),
            zorder=4,
        )

    for w, (x, y) in zip(walk, pts):
        color = color_of.get(w["species"], fallback_color)
        marker = "X" if w["projected"] else "o"
        ax.scatter(
            [x], [y], c=[color], marker=marker, s=60 if w["projected"] else 40,
            edgecolors="black", linewidths=0.5, zorder=5,
        )

    ax.annotate(
        f"step {walk[0]['step']}", tuple(pts[0]), textcoords="offset points",
        xytext=(6, -12), fontsize=8, fontweight="bold", zorder=6,
    )
    if len(walk) > 1:
        ax.annotate(
            f"step {walk[-1]['step']}", tuple(pts[-1]), textcoords="offset points",
            xytext=(6, 8), fontsize=8, fontweight="bold", zorder=6,
        )

    margin_x = 0.05 * (max(xs) - min(xs) or 1.0)
    margin_y = 0.05 * (max(ys) - min(ys) or 1.0)
    ax.set_xlim(min(xs) - margin_x, max(xs) + margin_x)
    ax.set_ylim(min(ys) - margin_y, max(ys) + margin_y)

    handles = [
        Line2D([], [], marker="o", linestyle="", markerfacecolor="0.7",
               markeredgecolor="black", label="assigned proposal"),
        Line2D([], [], marker="X", linestyle="", markerfacecolor="0.7",
               markeredgecolor="black", label="projected proposal"),
    ]
    ax.legend(handles=handles, loc="best", fontsize=8)
    ax.set_xlabel(f"PC1 ({100.0 * explained[0]:.0f}% variance of kernel means)")
    ax.set_ylabel(f"PC2 ({100.0 * explained[1]:.0f}% variance of kernel means)")
    ax.set_title(f"CMA-ES walk in attribute space - plant {plant}")
    ax.grid(True, alpha=0.25)

    fig.tight_layout()
    fig.savefig(out_path, dpi=170)
    plt.close(fig)


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(
        description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter
    )
    parser.add_argument(
        "run_dir", help="Optimizer run output directory (contains step_NNNNN/)"
    )
    parser.add_argument(
        "--plant", type=int, default=0, help="Plant instance index to visualize (default: 0)"
    )
    parser.add_argument(
        "--species-db",
        default="data/species/species.json",
        help="Species database JSON (default: data/species/species.json)",
    )
    parser.add_argument(
        "--out",
        default=None,
        help="Output PNG path. Default: <run_dir>/cmaes_walk_plant<N>.png",
    )
    args = parser.parse_args(argv)

    run_dir = Path(args.run_dir).expanduser().resolve()
    if not run_dir.exists():
        print(f"run dir not found: {run_dir}", file=sys.stderr)
        return 1

    metric_files = find_step_metrics_files(run_dir)
    if not metric_files:
        print(f"no step_NNNNN/aggregated_metrics.json found in: {run_dir}", file=sys.stderr)
        return 1

    walk = collect_walk(metric_files, args.plant)
    if not walk:
        print(
            f"no species_assignments found for plant {args.plant} in {run_dir}; "
            "the run must use `species_substitution: gmm` with a `species_db` "
            "and save step artifacts",
            file=sys.stderr,
        )
        return 1

    kernels = load_species_kernels(Path(args.species_db))
    center, components, explained = fit_pca(np.stack([k["mu"] for k in kernels]))

    out_path = (
        Path(args.out).expanduser().resolve()
        if args.out
        else run_dir / f"cmaes_walk_plant{args.plant}.png"
    )
    out_path.parent.mkdir(parents=True, exist_ok=True)
    plot_walk(walk, kernels, center, components, explained, args.plant, out_path)
    print(str(out_path))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
