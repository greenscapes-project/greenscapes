"""End-to-end tests of the engine binary and the optimizer examples.

These prove the release actually works as documented: headless rendering, the
oversized-world guard, strict CLI parsing, the plain and GMM optimizer paths
(including that GMM species substitution assigns species and improves the
objective), the acoustic objective's Python bridge, and the analysis tools on
real optimizer output.

Prerequisites (both auto-detected; every test in this module is skipped with
an explanatory message when they are missing):

    cd engine && cargo build --release
    python scripts/make_placeholder_assets.py

Notes for reviewers:
- Total runtime is a few minutes; the slowest test is the full Joyce Kilmer
  render (~1-2 min on a GPU).
- The engine has no fully headless mode: each engine test briefly opens an
  application window.
- Set GREENSCAPES_ENGINE to test a binary in a non-default location.
"""

from __future__ import annotations

import json
import shutil
import subprocess
import sys
import os
from pathlib import Path

import pytest
import yaml

REPO_ROOT = Path(__file__).resolve().parents[2]

_EXE_NAME = "greenscapes-engine.exe" if sys.platform == "win32" else "greenscapes-engine"
ENGINE_EXE = Path(
    os.environ.get(
        "GREENSCAPES_ENGINE",
        REPO_ROOT / "engine" / "target" / "release" / _EXE_NAME,
    )
)

_MODELS_DIR = REPO_ROOT / "engine" / "assets" / "models"
HAVE_ASSETS = _MODELS_DIR.is_dir() and any(_MODELS_DIR.rglob("*.gltf"))

pytestmark = [
    pytest.mark.engine,
    pytest.mark.skipif(
        not ENGINE_EXE.is_file(),
        reason="engine binary not found - run `cargo build --release` in engine/ "
        "(or set GREENSCAPES_ENGINE)",
    ),
    pytest.mark.skipif(
        not HAVE_ASSETS,
        reason="engine/assets/models is empty - run `python scripts/make_placeholder_assets.py`",
    ),
]

JK_PLANTS = "data/plants/joyce-kilmer-vlm-prior.json"
JK_PARCEL = "data/parcels/joyce-kilmer-park-parcel-1m.json"
TS_PLANTS = "data/plants/test-site-plants.json"
TS_PARCEL = "data/parcels/test-site.json"
GMM_CONFIG = REPO_ROOT / "configs" / "optimizer" / "example_gmm_test_site.yaml"


def run_engine(args: list[str], timeout: int = 600) -> subprocess.CompletedProcess:
    """Run the engine from the repo root (assets and data paths are relative)."""
    return subprocess.run(
        [str(ENGINE_EXE), *args],
        cwd=REPO_ROOT,
        capture_output=True,
        text=True,
        timeout=timeout,
    )


def _write_variant_config(base: dict, output_dir: str, dest: Path) -> Path:
    cfg = dict(base)
    cfg["output_dir"] = output_dir
    dest.write_text(yaml.safe_dump(cfg, sort_keys=False), encoding="utf-8")
    return dest


def _load_metrics(run_dir: Path, step: str | None = None) -> dict:
    p = run_dir / step / "aggregated_metrics.json" if step else run_dir / "aggregated_metrics.json"
    return json.loads(p.read_text(encoding="utf-8"))


@pytest.fixture(scope="module")
def outputs_scratch():
    """Engine output dirs under the repo's gitignored outputs/ tree.

    The engine resolves `output_dir` relative to its working directory, so
    tests keep their run dirs inside outputs/ and clean them up afterwards.
    """
    scratch = REPO_ROOT / "outputs" / "_pytest_engine"
    shutil.rmtree(scratch, ignore_errors=True)
    scratch.mkdir(parents=True)
    yield scratch
    shutil.rmtree(scratch, ignore_errors=True)


@pytest.fixture(scope="module")
def gmm_run(outputs_scratch, tmp_path_factory):
    """One shared GMM optimizer run on the shipped test-site example config."""
    base = yaml.safe_load(GMM_CONFIG.read_text(encoding="utf-8"))
    out_rel = "outputs/_pytest_engine/gmm"
    cfg = _write_variant_config(
        base, out_rel, tmp_path_factory.mktemp("cfg") / "gmm.yaml"
    )
    proc = run_engine(
        ["optimize-inside", "--plants", TS_PLANTS, "--parcel", TS_PARCEL,
         "--garden-size", "100", "--config", str(cfg)]
    )
    assert proc.returncode == 0, f"gmm optimizer run failed:\n{proc.stderr[-2000:]}"
    return REPO_ROOT / out_rel


# --- fast checks -----------------------------------------------------------


def test_oversized_world_guard_aborts():
    # Joyce Kilmer plants with the metric-coordinate test-site parcel and a
    # derived garden size: must abort immediately with a clear message
    # instead of allocating an 8000 km world.
    proc = run_engine(
        ["visualize-save", "--plants", JK_PLANTS, "--parcel", TS_PARCEL,
         "--output", "outputs/_pytest_never_written.png"],
        timeout=120,
    )
    assert proc.returncode != 0
    assert "Derived world size" in proc.stderr


def test_cli_rejects_unknown_arguments():
    # The CLI must fail loudly (with usage) on typos or stale positional
    # invocations rather than running with silently-wrong defaults.
    proc = run_engine(
        ["visualize-save", JK_PLANTS, JK_PARCEL, "outputs/_pytest_never_written.png"],
        timeout=120,
    )
    assert proc.returncode != 0
    assert "unknown argument" in proc.stderr
    assert "Usage:" in proc.stderr


def test_cli_requires_output_for_save_modes():
    proc = run_engine(
        ["visualize-save", "--plants", JK_PLANTS, "--parcel", JK_PARCEL],
        timeout=120,
    )
    assert proc.returncode != 0
    assert "--output is required" in proc.stderr


def test_missing_input_file_names_the_path():
    proc = run_engine(
        ["visualize-save", "--plants", "data/plants/does-not-exist.json",
         "--parcel", JK_PARCEL, "--output", "outputs/_pytest_never_written.png"],
        timeout=120,
    )
    assert proc.returncode != 0
    assert "does-not-exist.json" in proc.stderr


# --- optimizer paths --------------------------------------------------------


def test_plain_optimizer_improves_objective(outputs_scratch, tmp_path):
    base = yaml.safe_load(GMM_CONFIG.read_text(encoding="utf-8"))
    for key in ("species_substitution", "gmm_mahalanobis_threshold"):
        base.pop(key, None)
    # Skip per-step screenshots for speed; note that per-generation step_NNNNN
    # artifacts are only written when save_step_images is true, so this run
    # produces the baseline step and the final metrics only.
    base["save_step_images"] = False
    out_rel = "outputs/_pytest_engine/plain"
    cfg = _write_variant_config(base, out_rel, tmp_path / "plain.yaml")
    proc = run_engine(
        ["optimize-inside", "--plants", TS_PLANTS, "--parcel", TS_PARCEL,
         "--garden-size", "100", "--config", str(cfg)]
    )
    assert proc.returncode == 0, f"plain optimizer run failed:\n{proc.stderr[-2000:]}"

    run_dir = REPO_ROOT / out_rel
    for artifact in ("config.yaml", "optimized_plants.json", "aggregated_metrics.json"):
        assert (run_dir / artifact).is_file(), f"missing {artifact}"
    assert (run_dir / "step_00000" / "aggregated_metrics.json").is_file(), "missing baseline step"

    baseline = _load_metrics(run_dir, "step_00000")
    final = _load_metrics(run_dir)
    assert baseline["optimizer_best_global_f"] > 0.0
    assert final["optimizer_best_global_f"] <= baseline["optimizer_best_global_f"]
    assert final["biomass"] > 0.0


def test_gmm_substitution_assigns_species(gmm_run):
    final = _load_metrics(gmm_run)
    step2 = _load_metrics(gmm_run, "step_00002")

    assignments = step2["species_assignments"]
    assert isinstance(assignments, list) and len(assignments) == 10, (
        "expected one species assignment per plant; got "
        f"{type(assignments).__name__} of len {len(assignments) if isinstance(assignments, list) else 'n/a'}"
    )
    species = {a["species"] for a in assignments}
    assert len(species) >= 2, f"substitution collapsed to a single species: {species}"
    for a in assignments:
        assert a["model"], "assignment lacks a model mapping"
        assert isinstance(a["projected"], bool)
        assert a["mahalanobis"] >= 0.0

    baseline = _load_metrics(gmm_run, "step_00000")
    assert final["optimizer_best_global_f"] <= baseline["optimizer_best_global_f"], (
        "GMM run must not end worse than its baseline "
        f"({final['optimizer_best_global_f']} vs {baseline['optimizer_best_global_f']})"
    )
    assert (gmm_run / "optimized_plants.json").is_file()


def test_acoustics_objective_bridge(outputs_scratch, tmp_path):
    base = yaml.safe_load(
        (REPO_ROOT / "configs" / "optimizer" / "example_acoustics.yaml").read_text(encoding="utf-8")
    )
    # The engine invokes the Python acoustic solver as a subprocess; pin it to
    # this interpreter so the test does not depend on PATH/venv activation.
    base["acoustics_python"] = sys.executable
    out_rel = "outputs/_pytest_engine/acoustics"
    cfg = _write_variant_config(base, out_rel, tmp_path / "acoustics.yaml")
    proc = run_engine(
        ["optimize-inside", "--plants", TS_PLANTS, "--parcel", TS_PARCEL,
         "--garden-size", "100", "--config", str(cfg)]
    )
    assert proc.returncode == 0, f"acoustics optimizer run failed:\n{proc.stderr[-2000:]}"

    run_dir = REPO_ROOT / out_rel
    assert (run_dir / "acoustics" / "voxels.u8").is_file()
    meta = json.loads((run_dir / "acoustics" / "voxels_meta.json").read_text(encoding="utf-8"))
    assert meta["dims"] and meta["receivers"]
    final = _load_metrics(run_dir)
    assert isinstance(final["noise_reduction_db"], float)
    assert final["noise_reduction_db"] >= 0.0


# --- analysis tools on real optimizer output --------------------------------


def test_cmaes_walk_reads_gmm_assignments(gmm_run, tmp_path):
    out = tmp_path / "walk.png"
    proc = subprocess.run(
        [sys.executable, "-m", "greenscapes.analysis.cmaes_walk", str(gmm_run), "--out", str(out)],
        cwd=REPO_ROOT,
        capture_output=True,
        text=True,
        timeout=300,
    )
    assert proc.returncode == 0, proc.stderr[-2000:]
    assert out.is_file() and out.stat().st_size > 0


def test_plot_metrics_on_run_dir(gmm_run):
    proc = subprocess.run(
        [sys.executable, "-m", "greenscapes.analysis.plot_metrics", str(gmm_run)],
        cwd=REPO_ROOT,
        capture_output=True,
        text=True,
        timeout=300,
    )
    assert proc.returncode == 0, proc.stderr[-2000:]
    assert (gmm_run / "metrics_history.png").is_file()


# --- rendering (slowest last) ------------------------------------------------


def test_visualize_save_renders_png(outputs_scratch):
    out_rel = "outputs/_pytest_engine/render.png"
    proc = run_engine(
        ["visualize-save", "--plants", JK_PLANTS, "--parcel", JK_PARCEL, "--output", out_rel],
        timeout=600,
    )
    assert proc.returncode == 0, f"render failed:\n{proc.stderr[-2000:]}"
    png = REPO_ROOT / out_rel
    assert png.is_file()
    assert png.stat().st_size > 20_000, "render suspiciously small"
    assert png.read_bytes()[:8] == b"\x89PNG\r\n\x1a\n"
