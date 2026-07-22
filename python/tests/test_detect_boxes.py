"""Parsing robustness for the Gemini box-detection response.

No network: exercises fence stripping and the salvage path for responses
truncated by the model's output-token cap (observed live with dense layouts:
a ~100 KB detection array cut off mid-string).
"""

import json

from greenscapes.pipeline.detect_boxes import (
    parse_json_output,
    salvage_truncated_json_array,
)


def _detections(n: int) -> list[dict]:
    return [
        {"label": "small tree", "box_2d": [i, i + 1, i + 10, i + 11]}
        for i in range(n)
    ]


def test_parse_json_output_strips_markdown_fences():
    payload = json.dumps(_detections(3))
    fenced = f"```json\n{payload}\n```"
    assert json.loads(parse_json_output(fenced)) == _detections(3)


def test_salvage_returns_none_for_hopeless_input():
    assert salvage_truncated_json_array("not json at all") is None
    assert salvage_truncated_json_array('{"label": "an object, not an array"}') is None
    assert salvage_truncated_json_array("[") is None


def test_salvage_recovers_complete_prefix_of_truncated_array():
    full = json.dumps(_detections(200), indent=2)
    # Cut mid-string inside some element near the end, as the token cap does.
    truncated = full[: int(len(full) * 0.83)]
    salvaged = salvage_truncated_json_array(truncated)
    assert salvaged is not None
    assert 0 < len(salvaged) < 200
    # Every salvaged element is intact and in original order.
    assert salvaged == _detections(200)[: len(salvaged)]


def test_salvage_is_noop_safe_on_complete_array():
    full = json.dumps(_detections(5))
    assert salvage_truncated_json_array(full) == _detections(5)
