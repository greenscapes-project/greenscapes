"""Acoustic solver tests.

`test_tree_belt_attenuation` reproduces the single-belt sanity check from the
supplementary material: a 12 m-wide tree belt separates an omnidirectional
source from receivers at 2 m ear height; the excess attenuation must fall in
the 5-10 dB range reported in the paper (consistent with the 3-8 dB
literature range for tree belts of similar width).
"""

import json

import numpy as np
import pytest

from greenscapes.acoustics.simulate import main as simulate_main


@pytest.fixture
def belt_scene(tmp_path):
    nx, nz, ny = 100, 60, 20
    grid = np.zeros((nx, nz, ny), dtype=np.uint8)
    # 12 m-wide belt of AcerCampestre (mat 110), 12 m tall, spanning the domain.
    grid[50:62, 5:55, 0:12] = 110

    grid_path = tmp_path / "voxels.u8"
    meta_path = tmp_path / "voxels_meta.json"
    grid.tofile(grid_path)
    meta = {
        "dims": [nx, nz, ny],
        "order": "xzy",
        "voxel_size_m": 1.0,
        "source": [20, 30, 2],
        "receivers": [[80, 20, 2], [80, 30, 2], [80, 40, 2]],
        "species_db": None,
    }
    meta_path.write_text(json.dumps(meta))
    return grid_path, meta_path


def test_tree_belt_attenuation(belt_scene, capsys, species_db_path):
    grid_path, meta_path = belt_scene
    rc = simulate_main(
        ["--grid", str(grid_path), "--meta", str(meta_path), "--stats", str(species_db_path)]
    )
    assert rc == 0
    result = json.loads(capsys.readouterr().out.strip().splitlines()[-1])

    assert 5.0 <= result["mean_attenuation_db"] <= 10.0, (
        "tree-belt excess attenuation outside the paper's validated range: "
        f"{result['mean_attenuation_db']:.2f} dB"
    )
    # Receivers behind the belt should agree with each other.
    per = [v for v in result["per_receiver_db"] if v is not None]
    assert len(per) == 3
    assert max(per) - min(per) < 2.0


def test_free_field_is_zero_db(tmp_path, capsys, species_db_path):
    nx, nz, ny = 40, 40, 12
    grid = np.zeros((nx, nz, ny), dtype=np.uint8)
    grid_path = tmp_path / "voxels.u8"
    meta_path = tmp_path / "voxels_meta.json"
    grid.tofile(grid_path)
    meta_path.write_text(
        json.dumps(
            {
                "dims": [nx, nz, ny],
                "order": "xzy",
                "voxel_size_m": 1.0,
                "source": [10, 20, 2],
                "receivers": [[30, 20, 2]],
                "species_db": None,
            }
        )
    )
    rc = simulate_main(
        ["--grid", str(grid_path), "--meta", str(meta_path), "--stats", str(species_db_path)]
    )
    assert rc == 0
    result = json.loads(capsys.readouterr().out.strip().splitlines()[-1])
    # No vegetation: with == free, attenuation is exactly 0 dB.
    assert abs(result["mean_attenuation_db"]) < 1e-6
