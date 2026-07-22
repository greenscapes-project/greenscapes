"""Bounding-box instance extraction from generated layout images.

Implements the bounding-box protocol of the paper's instance-extraction stage
(Sec. "Top-down Layout Generation and Instance Extraction"; prompt text in
the supplementary material): a second Gemini pass returns one box per plant
canopy as `[{label, box_2d}]` with `box_2d = [y0, x0, y1, x1]` normalized to
0-1000, which is converted to pixel coordinates here. Labels are restricted
to the three asset classes (bigtree, smalltree, shrub).

For the dot-annotation protocol used in the city-scale results see
`detect_dots`. Projection of the pixel-space detections into world
coordinates is handled by `project`.
"""

from __future__ import annotations

import json
import logging
import math
from pathlib import Path
from typing import Any

from PIL import Image

from .client import DEFAULT_MODEL, get_safety_settings
from .prompts import DETECTION_PROMPT, DETECTION_SYSTEM_INSTRUCTION

logger = logging.getLogger(__name__)

VALID_LABELS = frozenset({"bigtree", "smalltree", "shrub"})

DETECTION_OVERLAY_NAME = "3_generated_image_detection.png"
RAW_DETECTIONS_NAME = "4_gemini_raw_detections.json"

# Overlay colors per asset class (gray marks anything unexpected).
CLASS_COLORS = {
    "shrub": "blue",
    "smalltree": "orange",
    "bigtree": "red",
}


def parse_json_output(json_output: str) -> str:
    """Parse JSON output from Gemini, removing markdown code fences if present.

    Args:
        json_output: Raw text output from Gemini that may contain markdown
            fences.

    Returns:
        Clean JSON string without markdown fences.
    """
    lines = json_output.splitlines()
    for i, line in enumerate(lines):
        if line.strip() == "```json" or line.strip() == "```":
            json_output = "\n".join(lines[i + 1:])
            json_output = json_output.split("```")[0]
            break
    return json_output.strip()


def salvage_truncated_json_array(json_str: str) -> list | None:
    """Best-effort recovery of a truncated JSON array of flat objects.

    Dense layouts can push the detection response past the model's
    output-token cap, truncating the JSON mid-element. Cut back to the last
    complete element and close the array; return None if nothing parseable
    remains (callers should then re-raise the original error).
    """
    s = json_str.strip()
    if not s.startswith("["):
        return None
    end = s.rfind("}")
    while end != -1:
        candidate = s[: end + 1] + "]"
        try:
            parsed = json.loads(candidate)
        except json.JSONDecodeError:
            end = s.rfind("}", 0, end)
            continue
        return parsed if isinstance(parsed, list) else None
    return None


def detect_plants(
    client: Any,
    image_path: str | Path,
    model: str = DEFAULT_MODEL,
    temperature: float = 0.5,
) -> list[dict[str, Any]]:
    """Detect individual plants in a generated layout image with Gemini.

    Sends the fixed detection prompt and system instruction, parses the
    returned `[{label, box_2d}]` JSON, and converts each normalized
    `[y0, x0, y1, x1]` box (0-1000) to pixel coordinates. Detections with a
    missing or malformed `box_2d`, a degenerate box, or a label outside the
    three asset classes are dropped with a warning.

    Args:
        client: Google genai client instance (see `client.make_client`).
        image_path: Generated layout image to analyze.
        model: Gemini model name.
        temperature: Sampling temperature for the detection call.

    Returns:
        List of detection dicts:
        `{label, box: (x1, y1, x2, y2) px, center: (cx, cy) px, size}` where
        `size` is the approximate canopy diameter `sqrt(w * h)` in pixels.
    """
    from google.genai import types

    image = Image.open(image_path)
    logger.info(f"Detecting plants using Gemini model: {model}")

    try:
        response = client.models.generate_content(
            model=model,
            contents=[DETECTION_PROMPT, image],
            config=types.GenerateContentConfig(
                system_instruction=DETECTION_SYSTEM_INSTRUCTION,
                temperature=temperature,
                safety_settings=get_safety_settings(),
            ),
        )

        if response.text is None:
            raise RuntimeError(
                "Gemini detection returned no text response (possibly blocked or empty)."
            )
        json_str = parse_json_output(response.text)
        try:
            detections = json.loads(json_str)
        except json.JSONDecodeError as e:
            salvaged = salvage_truncated_json_array(json_str)
            if salvaged is None:
                logger.error(f"Failed to parse JSON response: {e}")
                logger.error(f"Raw JSON string: \n{json_str}")
                raise
            logger.warning(
                "Detection response JSON was truncated (likely the model's "
                f"output-token cap): salvaged {len(salvaged)} complete "
                "detections from the partial response."
            )
            detections = salvaged

        logger.info(f"Gemini detected {len(detections)} objects")

        image_width, image_height = image.size
        detection_dicts: list[dict[str, Any]] = []

        dropped_samples: list[Any] = []
        dropped_count = 0
        for detection in detections:
            if "box_2d" not in detection:
                dropped_count += 1
                if len(dropped_samples) < 3:
                    dropped_samples.append(("no_box_2d", detection))
                continue

            # Gemini format: [y0, x0, y1, x1] normalized 0-1000
            box_normalized = detection["box_2d"]
            if not isinstance(box_normalized, (list, tuple)) or len(box_normalized) != 4:
                dropped_count += 1
                if len(dropped_samples) < 3:
                    dropped_samples.append(("bad_shape", detection))
                continue
            y0_norm, x0_norm, y1_norm, x1_norm = box_normalized

            # Convert to pixel coordinates
            x1 = int(x0_norm / 1000 * image_width)
            y1 = int(y0_norm / 1000 * image_height)
            x2 = int(x1_norm / 1000 * image_width)
            y2 = int(y1_norm / 1000 * image_height)

            # Ensure valid coordinates
            x1, x2 = min(x1, x2), max(x1, x2)
            y1, y2 = min(y1, y2), max(y1, y2)

            if x2 <= x1 or y2 <= y1:
                continue

            label = str(detection.get("label", "unknown")).lower().strip()
            if label not in VALID_LABELS:
                dropped_count += 1
                if len(dropped_samples) < 3:
                    dropped_samples.append(("bad_label", detection))
                continue

            center_x = (x1 + x2) // 2
            center_y = (y1 + y2) // 2
            width = x2 - x1
            height = y2 - y1
            size = math.sqrt(width * height)

            detection_dicts.append(
                {
                    "label": label,
                    "box": (x1, y1, x2, y2),
                    "center": (center_x, center_y),
                    "size": size,
                }
            )

        logger.info(
            f"Successfully parsed {len(detection_dicts)} valid detections from Gemini"
        )
        if dropped_count:
            logger.warning(
                f"Dropped {dropped_count} malformed detections. Samples: {dropped_samples}"
            )
        labels = [d["label"] for d in detection_dicts]
        logger.info(
            f"Classified Gemini detections: "
            f"{labels.count('shrub')} shrubs, "
            f"{labels.count('smalltree')} small trees, "
            f"{labels.count('bigtree')} big trees"
        )
        return detection_dicts

    except Exception as e:
        logger.error(f"Error during Gemini detection: {e}")
        logger.debug(
            f"Response text: {response.text if 'response' in locals() else 'N/A'}"
        )
        raise


def write_detection_overlay(
    image_path: str | Path,
    detections: list[dict[str, Any]],
    out_dir: str | Path,
) -> Path:
    """Render detections over the layout image as `3_generated_image_detection.png`.

    Draws each detection's bounding box and center point, colored by asset
    class (shrub blue, smalltree orange, bigtree red), with a class legend.

    Args:
        image_path: Layout image the detections refer to.
        detections: Detection dicts from `detect_plants` (or `detect_dots`).
        out_dir: Run directory to write the overlay into.

    Returns:
        Path to the written overlay image.
    """
    import matplotlib.patches as patches
    import matplotlib.pyplot as plt

    out_path = Path(out_dir) / DETECTION_OVERLAY_NAME
    image = Image.open(image_path)

    fig = plt.figure(figsize=(12, 8))
    ax = plt.Axes(fig, [0.0, 0.0, 1.0, 1.0])
    ax.set_axis_off()
    fig.add_axes(ax)
    ax.imshow(image)

    plotted_classes: set[str] = set()
    for det in detections:
        color = CLASS_COLORS.get(det["label"], "gray")
        legend_label = det["label"] if det["label"] not in plotted_classes else ""
        plotted_classes.add(det["label"])

        cx, cy = det["center"]
        ax.scatter(cx, cy, color=color, s=20, label=legend_label, zorder=10)

        x1, y1, x2, y2 = det["box"]
        rect = patches.Rectangle(
            (x1, y1),
            x2 - x1,
            y2 - y1,
            linewidth=2,
            edgecolor=color,
            facecolor="none",
            zorder=2,
        )
        ax.add_patch(rect)

    if plotted_classes:
        ax.legend(loc="upper right")

    plt.savefig(out_path, bbox_inches="tight", pad_inches=0)
    plt.close(fig)
    logger.info(f"Wrote detection overlay to {out_path}")
    return out_path


def write_raw_detections(
    detections: list[dict[str, Any]],
    out_dir: str | Path,
) -> Path:
    """Write detections as `4_gemini_raw_detections.json` in the run directory.

    Args:
        detections: Detection dicts from `detect_plants`.
        out_dir: Run directory to write the JSON into.

    Returns:
        Path to the written JSON file.
    """
    out_path = Path(out_dir) / RAW_DETECTIONS_NAME
    with open(out_path, "w") as f:
        json.dump(detections, f, indent=4)
    logger.info(f"Saved raw Gemini detections: {out_path}")
    return out_path
