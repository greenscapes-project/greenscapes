"""Style-metrics tool regressions (pure NumPy on repository data)."""

from pathlib import Path

from greenscapes.analysis.style_metrics import compute, main as style_main

REPO_ROOT = Path(__file__).resolve().parents[2]
PLANTS = REPO_ROOT / "data" / "plants" / "joyce-kilmer-original.json"


def test_compute_is_deterministic():
    a = compute(PLANTS)
    b = compute(PLANTS)
    assert a == b
    assert a["points"] > 0
    assert a["orientation_entropy"] >= 0.0
    assert 0.0 <= a["linearity_percent"] <= 100.0


def test_scatter_creates_missing_output_dirs(tmp_path):
    # Regression: --scatter used to crash with FileNotFoundError when the
    # output directory did not exist yet (fresh checkout).
    out = tmp_path / "a" / "b" / "styles.png"
    rc = style_main([f"formal:{PLANTS}", "--scatter", str(out)])
    assert rc == 0
    assert out.is_file() and out.stat().st_size > 0
