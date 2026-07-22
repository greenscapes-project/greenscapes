"""Tests for the projection + feasibility-repair stage (supplementary Alg. 1)."""

from greenscapes.pipeline.repair import repair_instances

PARCEL = {
    "parcel": [
        {"lat": 0, "lon": 0},
        {"lat": 0, "lon": 100},
        {"lat": 100, "lon": 100},
        {"lat": 100, "lon": 0},
    ],
    "paths": [
        [
            {"lat": 45, "lon": 0},
            {"lat": 45, "lon": 100},
            {"lat": 55, "lon": 100},
            {"lat": 55, "lon": 0},
        ]
    ],
    "buildings": [
        [
            {"lat": 70, "lon": 70},
            {"lat": 70, "lon": 90},
            {"lat": 90, "lon": 90},
            {"lat": 90, "lon": 70},
        ]
    ],
}


def make(lat, lon, radius, cls="smalltree"):
    return {
        "type_name": cls,
        "lat": lat,
        "lon": lon,
        "scale": 1.0,
        "rotation": 0.0,
        "radius_m": radius,
    }


def test_valid_instance_untouched():
    accepted, stats = repair_instances([make(20, 20, 5)], PARCEL)
    assert stats.initially_valid == 1 and stats.repaired == 0
    assert accepted[0]["lat"] == 20 and accepted[0]["lon"] == 20


def test_center_on_path_is_repaired_off_path():
    accepted, stats = repair_instances([make(50, 30, 3)], PARCEL)
    assert stats.repaired == 1 and stats.discarded == 0
    lat = accepted[0]["lat"]
    # Footprint must clear the path strip (lat 45-55).
    assert lat <= 45 - 3 + 1e-6 or lat >= 55 + 3 - 1e-6


def test_center_in_building_is_pushed_out():
    accepted, stats = repair_instances([make(80, 80, 1)], PARCEL)
    assert stats.repaired == 1 and stats.discarded == 0


def test_outside_lot_is_reprojected_inside():
    accepted, stats = repair_instances([make(120, 50, 3)], PARCEL)
    assert stats.repaired == 1
    assert 0 <= accepted[0]["lat"] <= 100


def test_collision_is_separated():
    accepted, stats = repair_instances([make(20, 20, 5), make(21, 21, 5)], PARCEL)
    assert len(accepted) == 2
    a, b = accepted
    dist = ((a["lat"] - b["lat"]) ** 2 + (a["lon"] - b["lon"]) ** 2) ** 0.5
    # Separation up to the tolerated crown overlap.
    assert dist >= (5 + 5) * 0.75 - 1e-6


def test_impossible_footprint_is_discarded():
    accepted, stats = repair_instances([make(50, 80, 200)], PARCEL)
    assert stats.discarded == 1 and not accepted
