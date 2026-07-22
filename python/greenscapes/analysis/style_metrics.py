"""Layout descriptors that separate park-design strategies.

Implements the two deterministic descriptors of the paper's style validation
(Sec. "Results and Validation", Fig. "Metric space"): each scene is embedded
from its vegetation layout (tree and shrub point locations) in a common
metric frame (EPSG:3857).

- *Orientation entropy*: the Shannon entropy of a 36-bin histogram of
  nearest-neighbor bearing angles modulo 180 degrees. Axis-aligned grids
  concentrate bearings in few bins (low entropy); irregular and curvilinear
  layouts spread them (high entropy).
- *Linearity*: the fraction of points whose two nearest neighbors are
  approximately collinear with the point (within 5 degrees), reported as a
  percentage. Allées and formal rows score high; scattered plantings low.

CLI:

    python -m greenscapes.analysis.style_metrics layout1.json layout2.geojson
    python -m greenscapes.analysis.style_metrics --scatter out.png \
        formal:a.json formal:b.json picturesque:c.json modernist:d.json

Layout inputs may be plants JSONs ({"plants": [{lat, lon, ...}]}) or GeoJSON
FeatureCollections of points.
"""

from __future__ import annotations

import argparse
import json
import math
from pathlib import Path

import numpy as np

N_BINS = 36
COLLINEARITY_TOLERANCE_DEG = 5.0

# WGS84 -> Web Mercator (EPSG:3857).
_R = 6_378_137.0


def _mercator(lat: float, lon: float) -> tuple[float, float]:
    x = _R * math.radians(lon)
    y = _R * math.log(math.tan(math.pi / 4.0 + math.radians(lat) / 2.0))
    return x, y


def load_layout_points(path: str | Path) -> np.ndarray:
    """Load 2D point locations (meters, EPSG:3857 for geographic inputs).

    Accepts plants JSONs and GeoJSON point FeatureCollections. Inputs whose
    coordinate magnitudes are outside valid WGS84 ranges are treated as
    already-metric local frames and used as-is.
    """
    data = json.loads(Path(path).read_text())

    latlon: list[tuple[float, float]] = []
    if "plants" in data:
        for p in data["plants"]:
            latlon.append((float(p["lat"]), float(p["lon"])))
    elif "features" in data:
        for f in data["features"]:
            geom = f.get("geometry") or {}
            if geom.get("type") == "Point":
                lon, lat = geom["coordinates"][:2]
                latlon.append((float(lat), float(lon)))
    else:
        raise ValueError(f"{path}: neither a plants JSON nor a GeoJSON FeatureCollection")

    if not latlon:
        raise ValueError(f"{path}: no point locations found")

    lats = np.array([p[0] for p in latlon])
    lons = np.array([p[1] for p in latlon])
    geographic = np.all(np.abs(lats) <= 90.0) and np.all(np.abs(lons) <= 180.0) and (
        np.ptp(lats) < 1.0 and np.ptp(lons) < 1.0
    )
    if geographic:
        pts = np.array([_mercator(la, lo) for la, lo in latlon])
    else:
        # Local metric frame: lon -> x, lat -> y.
        pts = np.stack([lons, lats], axis=1)
    return pts


def orientation_entropy(points: np.ndarray, n_bins: int = N_BINS) -> float:
    """Shannon entropy (nats) of nearest-neighbor bearings modulo 180 deg."""
    n = len(points)
    if n < 2:
        return 0.0
    d = points[:, None, :] - points[None, :, :]
    dist = np.hypot(d[..., 0], d[..., 1])
    np.fill_diagonal(dist, np.inf)
    nn = np.argmin(dist, axis=1)

    vec = points[nn] - points
    bearing = np.degrees(np.arctan2(vec[:, 1], vec[:, 0])) % 180.0
    hist, _ = np.histogram(bearing, bins=n_bins, range=(0.0, 180.0))
    p = hist.astype(np.float64)
    p = p[p > 0]
    p /= p.sum()
    return float(-(p * np.log(p)).sum())


def linearity(points: np.ndarray, tolerance_deg: float = COLLINEARITY_TOLERANCE_DEG) -> float:
    """Percentage of points whose two nearest neighbors are collinear with it."""
    n = len(points)
    if n < 3:
        return 0.0
    d = points[:, None, :] - points[None, :, :]
    dist = np.hypot(d[..., 0], d[..., 1])
    np.fill_diagonal(dist, np.inf)
    order = np.argsort(dist, axis=1)

    collinear = 0
    for i in range(n):
        a = points[order[i, 0]] - points[i]
        b = points[order[i, 1]] - points[i]
        na, nb = np.linalg.norm(a), np.linalg.norm(b)
        if na < 1e-9 or nb < 1e-9:
            continue
        cos = np.clip(np.dot(a, b) / (na * nb), -1.0, 1.0)
        angle = math.degrees(math.acos(cos))
        # Collinear through the point: the neighbors lie on opposite sides
        # (angle near 180) or the same ray (angle near 0).
        if angle >= 180.0 - tolerance_deg or angle <= tolerance_deg:
            collinear += 1
    return 100.0 * collinear / n


def compute(path: str | Path) -> dict:
    pts = load_layout_points(path)
    return {
        "layout": str(path),
        "points": int(len(pts)),
        "orientation_entropy": round(orientation_entropy(pts), 4),
        "linearity_percent": round(linearity(pts), 2),
    }


STYLE_COLORS = {"formal": "#2b6cb0", "picturesque": "#2f855a", "modernist": "#c53030"}


def scatter(entries: list[tuple[str, dict]], out_path: str):
    """Entropy-linearity scatter in the style of the paper's metric-space figure."""
    import matplotlib

    matplotlib.use("Agg")
    import matplotlib.pyplot as plt

    fig, ax = plt.subplots(figsize=(6, 5))
    seen = set()
    for style, result in entries:
        color = STYLE_COLORS.get(style, "#4a5568")
        label = style if style not in seen else None
        seen.add(style)
        ax.scatter(
            result["orientation_entropy"],
            result["linearity_percent"],
            c=color,
            label=label,
            s=45,
            alpha=0.85,
        )
    ax.set_xlabel("orientation entropy (nats)")
    ax.set_ylabel("linearity (%)")
    ax.legend()
    ax.grid(alpha=0.25)
    fig.tight_layout()
    out = Path(out_path).resolve()
    out.parent.mkdir(parents=True, exist_ok=True)
    fig.savefig(out, dpi=200)


def main(argv=None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "layouts",
        nargs="+",
        help="Layout files; optionally prefixed with a style label as `label:path`",
    )
    parser.add_argument("--scatter", default=None, help="Write an entropy-linearity scatter PNG")
    args = parser.parse_args(argv)

    entries = []
    for item in args.layouts:
        style, _, path = item.rpartition(":") if ":" in item else ("", "", item)
        result = compute(path)
        entries.append((style or "layout", result))
        print(json.dumps({"style": style or None, **result}))

    if args.scatter:
        scatter(entries, args.scatter)
        print(f"scatter written to {args.scatter}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
