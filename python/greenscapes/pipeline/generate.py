"""Top-down vegetation layout generation.

Implements the generation half of the paper's VLM stage (Sec. "Top-down
Layout Generation and Instance Extraction"): Gemini performs a strict image
edit on the rendered empty-parcel raster, adding plant canopies of the three
asset classes according to the site-type prompt template and the user's
arrangement rules. A scale-context hint derived from the parcel's bounding
box tells the model how large a canopy is in pixels, so plant sizes stay
plausible across sites of very different extent.

The output is `2_generated_image.png` in the run directory - the input to the
instance-extraction stage (`detect_boxes` / `detect_dots`).
"""

from __future__ import annotations

import logging
import math
from pathlib import Path
from typing import Any

from PIL import Image

from .client import (
    DEFAULT_ASPECT_RATIO,
    DEFAULT_MODEL,
    DEFAULT_RESOLUTION,
    DEFAULT_RETRIES,
    generate_image_with_retry,
    get_safety_settings,
)
from .prompts import template_for_site_type

logger = logging.getLogger(__name__)

GENERATED_IMAGE_NAME = "2_generated_image.png"


def scale_context_hint(parcel: dict[str, Any], resolution: str) -> str:
    """Build the scale-context prompt hint from the parcel bounding box.

    Estimates the parcel extent in meters from the `parcel` polygon (WGS84
    degrees or already-metric local coordinates), converts the expected
    real-world canopy diameters to pixels at the generation resolution, and
    renders them into the `{parcel_context}` placeholder text of the layout
    templates. Returns an empty string when the parcel polygon is missing.

    The hint wording is part of the paper's fixed prompt material and is
    preserved verbatim.
    """
    parcel_context = ""
    parcel_verts = parcel.get("parcel", [])
    if parcel_verts:
        lats = [v["lat"] for v in parcel_verts]
        lons = [v["lon"] for v in parcel_verts]
        dlat = max(lats) - min(lats)
        dlon = max(lons) - min(lons)
        # Heuristic: WGS84 degrees if both deltas < 1; otherwise treat as local meters
        if dlat < 1 and dlon < 1:
            avg_lat_rad = math.radians((max(lats) + min(lats)) / 2)
            width_m = dlon * 111_000 * math.cos(avg_lat_rad)
            height_m = dlat * 111_000
        else:
            width_m = dlon
            height_m = dlat
        # Real-world canopy diameters -> pixels at generation resolution.
        # bigtree ~8m, smalltree ~4m, shrub ~2m.
        px_w = {"1K": 1024, "2K": 2048, "4K": 4096}.get(resolution, 2048)
        bigtree_px = 8.0 / max(width_m, 1) * px_w
        smalltree_px = 4.0 / max(width_m, 1) * px_w
        shrub_px = 2.0 / max(width_m, 1) * px_w
        parcel_context = (
            f"- SCALE CONTEXT (CRITICAL - MUST OBEY): This is a VERY WIDE aerial view. "
            f"The park spans approximately {width_m:.0f}m x {height_m:.0f}m. "
            f"At the output image size (~{px_w}px wide), individual canopies are TINY DOTS: "
            f"bigtree ~{bigtree_px:.0f} px diameter, "
            f"smalltree ~{smalltree_px:.0f} px, "
            f"shrub ~{shrub_px:.0f} px. "
            f"If your canopies look like bushes that cover 5% of the image, they are 10x TOO LARGE. "
            f"Each plant must be barely visible as a single dot, pinhead-sized. "
            f"Because the plants are so small, you MUST place many hundreds of them - a large park at "
            f"this scale naturally contains thousands of individual canopies densely arranged in groves, "
            f"drifts, and scattered across the lawn. Plants may touch or overlap freely."
        )
    return parcel_context


def generate_layout(
    client: Any,
    config: dict[str, Any],
    parcel: dict[str, Any],
    base_image_path: str | Path,
    out_dir: str | Path,
    model: str = DEFAULT_MODEL,
    resolution: str = DEFAULT_RESOLUTION,
    aspect_ratio: str = DEFAULT_ASPECT_RATIO,
    retries: int = DEFAULT_RETRIES,
) -> Path:
    """Generate the top-down vegetation layout image for a site.

    Fills the site-type prompt template (selected by `config["type"]`: park,
    parcel, or aisle) with the site's arrangement rules, the target plant
    count, and the scale-context hint, then asks Gemini to edit the rendered
    empty-parcel raster.

    Args:
        client: Google genai client instance (see `client.make_client`).
        config: Site config dict with keys `type`, `arrangement_rules`, and
            optionally `max_plants` (default 150).
        parcel: Parcel JSON dict (`{parcel: [{lat, lon}, ...], ...}`) used for
            the scale-context hint.
        base_image_path: Rendered empty-parcel raster to edit.
        out_dir: Run directory; the result is saved as `2_generated_image.png`.
        model: Gemini model name.
        resolution: Output resolution preset ("1K", "2K", or "4K").
        aspect_ratio: Output aspect ratio (e.g., "1:1").
        retries: Number of generation retry attempts.

    Returns:
        Path to `2_generated_image.png`. If that file already exists, it is
        returned as-is without calling the API.
    """
    out_dir = Path(out_dir)
    out_dir.mkdir(parents=True, exist_ok=True)
    output_image_path = out_dir / GENERATED_IMAGE_NAME
    if output_image_path.exists():
        logger.info(
            f"Generated layout already exists at {output_image_path}, "
            f"skipping generation."
        )
        return output_image_path

    site_type = config["type"]
    arrangement_rules = config["arrangement_rules"]
    max_plants = config.get("max_plants", 150)
    parcel_context = scale_context_hint(parcel, resolution)

    template = template_for_site_type(site_type)
    if site_type == "park":
        user_prompt = template.format(
            user_query=arrangement_rules,
            max_plants=max_plants,
            parcel_context=parcel_context,
        )
    elif site_type == "parcel":
        user_prompt = template.format(
            user_query=arrangement_rules,
            parcel_context=parcel_context,
        )
    else:
        user_prompt = template.format(user_query=arrangement_rules)

    input_image = Image.open(base_image_path)
    generate_image_with_retry(
        client=client,
        user_prompt=user_prompt,
        input_image=input_image,
        output_path=output_image_path,
        model=model,
        aspect_ratio=aspect_ratio,
        resolution=resolution,
        safety_settings=get_safety_settings(),
        retries=retries,
        log=logger,
    )
    return output_image_path
