import sys
from pathlib import Path

import pytest

# Make the in-repo package importable without installation.
sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

REPO_ROOT = Path(__file__).resolve().parents[2]


@pytest.fixture
def species_db_path() -> Path:
    return REPO_ROOT / "data" / "species" / "species.json"
