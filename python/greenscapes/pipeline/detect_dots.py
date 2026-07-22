"""Dot-annotation instance extraction from generated layout images.

Implements the dot protocol of the paper's instance-extraction stage: instead
of asking Gemini for bounding boxes, Gemini paints one small solid dot per
plant (red = bigtree, blue = smalltree, yellow = shrub) directly onto the
layout image, and classical computer vision reads the dot centers back out
via color thresholding and connected-component labeling (scipy.ndimage).

This is the detector used for the city-scale results (paper Sec. "Results",
city figure); the bounding-box protocol described in the supplementary
material lives in `detect_boxes`. The two-phase prompt flow (an exhaustive
first pass, then a follow-up pass that adds dots only to missed plants)
mitigates under-detection on dense scenes.

Projection of the pixel-space instances into world coordinates is handled by
`project`.
"""

from __future__ import annotations

import logging
import math
from pathlib import Path
from typing import Any

import numpy as np
from PIL import Image

from .client import (
    DEFAULT_ASPECT_RATIO,
    DEFAULT_MODEL,
    DEFAULT_RESOLUTION,
    DEFAULT_RETRIES,
    generate_image_with_retry,
    get_safety_settings,
)
from .prompts import DOT_ANNOTATION_PROMPT, DOT_FOLLOWUP_PROMPT

logger = logging.getLogger(__name__)

# Dot color per asset class, as instructed by the annotation prompts.
DOT_COLORS: dict[str, tuple[int, int, int]] = {
    "bigtree": (255, 0, 0),  # red
    "smalltree": (0, 0, 255),  # blue
    "shrub": (255, 255, 0),  # yellow
}

# Classical-CV extraction knobs (max per-channel distance from the target dot
# color, and the connected-component area window that separates dots from
# noise and from larger same-colored blobs).
DEFAULT_TOLERANCE = 60
DEFAULT_MIN_AREA = 8
DEFAULT_MAX_AREA = 600


def annotate_with_dots(
    client: Any,
    image_path: str | Path,
    out_dir: str | Path,
    model: str = DEFAULT_MODEL,
    resolution: str = DEFAULT_RESOLUTION,
    passes: int = 2,
    retries: int = DEFAULT_RETRIES,
) -> Path:
    """Ask Gemini to paint one colored dot per plant onto the layout image.

    Pass 0 paints dots from scratch (`DOT_ANNOTATION_PROMPT`); every further
    pass feeds the previous pass's output back in with `DOT_FOLLOWUP_PROMPT`,
    which preserves existing dots and adds dots only to plants that were
    missed. Each pass is cached as `dots_pass_{p}.png` in `out_dir` and
    skipped if the file already exists, so an interrupted run resumes where
    it stopped.

    Args:
        client: Google genai client instance (see `client.make_client`).
        image_path: Generated layout image to annotate.
        out_dir: Directory for the per-pass annotated images.
        model: Gemini model name.
        resolution: Gemini output resolution preset; pick the preset closest
            to the input image size.
        passes: Number of annotation passes (>= 1); 2 is the paper's
            two-phase flow.
        retries: Number of retry attempts per pass.

    Returns:
        Path to the final pass's annotated image (`dots_pass_{passes-1}.png`).
    """
    if passes < 1:
        raise ValueError(f"passes must be >= 1, got {passes}")
    out_dir = Path(out_dir)
    out_dir.mkdir(parents=True, exist_ok=True)

    image = Image.open(image_path).convert("RGB")
    logger.info(
        f"Annotating {image_path} ({image.size[0]}x{image.size[1]}) with dots: "
        f"{passes} passes at resolution {resolution}"
    )

    final_path = out_dir / f"dots_pass_{passes - 1}.png"
    current_input = image
    for p in range(passes):
        cache_path = out_dir / f"dots_pass_{p}.png"
        if cache_path.exists():
            logger.info(f"{cache_path.name}: cached, skipping")
        else:
            prompt = DOT_ANNOTATION_PROMPT if p == 0 else DOT_FOLLOWUP_PROMPT
            generate_image_with_retry(
                client=client,
                user_prompt=prompt,
                input_image=current_input,
                output_path=cache_path,
                model=model,
                aspect_ratio=DEFAULT_ASPECT_RATIO,
                resolution=resolution,
                safety_settings=get_safety_settings(),
                retries=retries,
                log=logger.getChild(f"pass_{p}"),
            )
        current_input = Image.open(cache_path)
    return final_path


def _detect_dots_of_color(
    image_array: np.ndarray,
    color: tuple[int, int, int],
    tolerance: int,
    min_area: int,
    max_area: int,
) -> list[tuple[int, int, float]]:
    """Extract (cx, cy, radius_px) of every dot of one color via thresholding.

    A pixel belongs to the dot mask when its max per-channel distance from
    `color` is at most `tolerance`; connected components outside the
    [min_area, max_area] window are discarded. The radius is estimated from
    the component area assuming a filled circle.
    """
    from scipy import ndimage

    target = np.array(color, dtype=np.int16)
    diff = np.max(np.abs(image_array.astype(np.int16) - target), axis=2)
    mask = diff <= tolerance
    labeled, n = ndimage.label(mask)
    if n == 0:
        return []
    sizes = ndimage.sum(mask, labeled, index=np.arange(1, n + 1))
    centers = ndimage.center_of_mass(mask, labeled, index=np.arange(1, n + 1))
    out: list[tuple[int, int, float]] = []
    for i, (cy, cx) in enumerate(centers):
        if sizes[i] < min_area or sizes[i] > max_area:
            continue
        radius = math.sqrt(sizes[i] / math.pi)
        out.append((int(round(cx)), int(round(cy)), radius))
    return out


def detect_dots(
    annotated_image_path: str | Path,
    original_image_path: str | Path | None = None,
    tolerance: int = DEFAULT_TOLERANCE,
    min_area: int = DEFAULT_MIN_AREA,
    max_area: int = DEFAULT_MAX_AREA,
) -> list[dict[str, Any]]:
    """Read plant instances back out of a dot-annotated image.

    Pure classical CV, no API calls: thresholds each dot color, labels
    connected components, and turns every surviving component into one plant
    instance. When `original_image_path` is given and its size differs from
    the annotated image (Gemini output presets rarely match the input size
    exactly), the annotated image is resampled to the original's size first,
    so the returned pixel coordinates live in the original image's frame.

    Args:
        annotated_image_path: Dot-annotated image from `annotate_with_dots`.
        original_image_path: Layout image the annotation was made from; used
            only to fix the coordinate frame.
        tolerance: Max per-channel distance from the target dot color.
        min_area: Min connected-component area in pixels.
        max_area: Max area (filters blobs bigger than a dot).

    Returns:
        List of instance dicts:
        `{label, center: (cx, cy) px, radius_px, box: (x1, y1, x2, y2) px}`.
        `radius_px` is estimated from the dot's area; the box is the dot's
        circular footprint around the center (dots are painted at a roughly
        fixed 15-20 px size, so unlike `detect_boxes` output it reflects the
        marker, not the canopy extent).
    """
    annotated = Image.open(annotated_image_path).convert("RGB")
    if original_image_path is not None:
        expected_size = Image.open(original_image_path).size
        if annotated.size != expected_size:
            logger.info(
                f"Resizing annotated image {annotated.size} -> {expected_size} "
                f"to match the original"
            )
            annotated = annotated.resize(expected_size, Image.LANCZOS)
    arr = np.array(annotated)

    instances: list[dict[str, Any]] = []
    counts: dict[str, int] = {}
    for cls_name, color in DOT_COLORS.items():
        dots = _detect_dots_of_color(arr, color, tolerance, min_area, max_area)
        for cx, cy, radius in dots:
            instances.append(
                {
                    "label": cls_name,
                    "center": (cx, cy),
                    "radius_px": radius,
                    "box": (
                        int(round(cx - radius)),
                        int(round(cy - radius)),
                        int(round(cx + radius)),
                        int(round(cy + radius)),
                    ),
                }
            )
        counts[cls_name] = len(dots)

    logger.info(
        f"Dot totals: bigtree={counts['bigtree']} smalltree={counts['smalltree']} "
        f"shrub={counts['shrub']}  (total {sum(counts.values())})"
    )
    return instances
