"""Heatmap-based camera viewpoint construction.

Implements the viewpoint stage of the pipeline (paper overview stage f):
Gemini annotates the generated layout with pedestrian-node dots (red) and
visual-interest dots (cyan), then draws exclusive red-magenta-cyan connector
pairs; classical CV decodes those annotations into observer-to-target view
vectors.

The resulting `3c_heatmap_vectors.json` (a `[{start, target, dist, angle}]`
list in pixel coordinates) is what the engine's `views_vectors_json` config
key consumes to place cameras for the multi-view skyline metrics.
"""

from __future__ import annotations

import json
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
from .prompts import (
    INTEREST_HEATMAP_PROMPT_TEMPLATE,
    PEDESTRIAN_HEATMAP_PROMPT_TEMPLATE,
    VIEWPOINT_CONNECTOR_PROMPT,
)

logger = logging.getLogger(__name__)

PEDESTRIAN_HEATMAP_NAME = "3a_pedestrian_heatmap.png"
INTEREST_HEATMAP_NAME = "3a_interest_heatmap.png"
CONNECTOR_MAP_NAME = "3b_connector_map.png"
HEATMAP_ANALYSIS_NAME = "3c_heatmap_analysis.png"
HEATMAP_VECTORS_NAME = "3c_heatmap_vectors.json"


def generate_heatmaps(
    client: Any,
    image_path: str | Path,
    out_dir: str | Path,
    model: str = DEFAULT_MODEL,
    aspect_ratio: str = DEFAULT_ASPECT_RATIO,
    resolution: str = DEFAULT_RESOLUTION,
    retries: int = DEFAULT_RETRIES,
) -> tuple[Path, Path]:
    """Generate the pedestrian-node and visual-interest heatmaps with Gemini.

    Each heatmap is an image edit of the generated layout: solid red dots at
    key pedestrian nodes on the path network, and solid cyan dots at the
    site's most significant visual landmarks. Existing outputs are kept and
    the corresponding API call is skipped.

    Args:
        client: Google genai client instance (see `client.make_client`).
        image_path: Generated layout image (`2_generated_image.png`).
        out_dir: Run directory for the heatmap images.
        model: Gemini model name.
        aspect_ratio: Output aspect ratio (e.g., "1:1").
        resolution: Output resolution preset ("1K", "2K", or "4K").
        retries: Number of retry attempts per heatmap.

    Returns:
        Tuple of paths `(3a_pedestrian_heatmap.png, 3a_interest_heatmap.png)`.
    """
    out_dir = Path(out_dir)
    out_dir.mkdir(parents=True, exist_ok=True)

    pedestrian_heatmap_path = out_dir / PEDESTRIAN_HEATMAP_NAME
    if not pedestrian_heatmap_path.exists():
        logger.info("Generating Pedestrian Heatmap...")
        generate_image_with_retry(
            client=client,
            user_prompt=PEDESTRIAN_HEATMAP_PROMPT_TEMPLATE,
            input_image=Image.open(image_path),
            output_path=pedestrian_heatmap_path,
            model=model,
            aspect_ratio=aspect_ratio,
            resolution=resolution,
            safety_settings=get_safety_settings(),
            retries=retries,
            log=logger,
        )
    else:
        logger.info(
            f"Pedestrian heatmap already exists at {pedestrian_heatmap_path}, skipping."
        )

    interest_heatmap_path = out_dir / INTEREST_HEATMAP_NAME
    if not interest_heatmap_path.exists():
        logger.info("Generating Interest Heatmap...")
        generate_image_with_retry(
            client=client,
            user_prompt=INTEREST_HEATMAP_PROMPT_TEMPLATE,
            input_image=Image.open(image_path),
            output_path=interest_heatmap_path,
            model=model,
            aspect_ratio=aspect_ratio,
            resolution=resolution,
            safety_settings=get_safety_settings(),
            retries=retries,
            log=logger,
        )
    else:
        logger.info(
            f"Interest heatmap already exists at {interest_heatmap_path}, skipping."
        )

    return pedestrian_heatmap_path, interest_heatmap_path


def generate_connector_map(
    client: Any,
    interest_heatmap_path: str | Path,
    out_dir: str | Path,
    model: str = DEFAULT_MODEL,
    aspect_ratio: str = DEFAULT_ASPECT_RATIO,
    resolution: str = DEFAULT_RESOLUTION,
    retries: int = DEFAULT_RETRIES,
) -> Path:
    """Generate the connector map linking observers to interest points.

    Takes the interest heatmap (cyan dots) as input and asks Gemini to add
    one red observer dot on the path per cyan target, joined by a thick
    magenta line (strict 1-to-1 mapping). The result is decoded by
    `extract_view_vectors`. Skipped if the output already exists.

    Args:
        client: Google genai client instance (see `client.make_client`).
        interest_heatmap_path: Interest heatmap from `generate_heatmaps`.
        out_dir: Run directory for the connector map.
        model: Gemini model name.
        aspect_ratio: Output aspect ratio (e.g., "1:1").
        resolution: Output resolution preset ("1K", "2K", or "4K").
        retries: Number of retry attempts.

    Returns:
        Path to `3b_connector_map.png`.
    """
    out_dir = Path(out_dir)
    out_dir.mkdir(parents=True, exist_ok=True)

    connector_map_path = out_dir / CONNECTOR_MAP_NAME
    if not connector_map_path.exists():
        logger.info("Generating Connector Map (Red+Cyan+Magenta)...")
        generate_image_with_retry(
            client=client,
            user_prompt=VIEWPOINT_CONNECTOR_PROMPT,
            input_image=Image.open(interest_heatmap_path),
            output_path=connector_map_path,
            model=model,
            aspect_ratio=aspect_ratio,
            resolution=resolution,
            safety_settings=get_safety_settings(),
            retries=retries,
            log=logger,
        )
    else:
        logger.info(
            f"Connector map already exists at {connector_map_path}, skipping."
        )
    return connector_map_path


def compute_vector_angle_deg(
    start: tuple[float, float], target: tuple[float, float]
) -> float:
    """Compute a direction angle (degrees) from `start` to `target`.

    Convention:
    - Uses standard Cartesian math angles (counter-clockwise).
    - 0 degrees points to the right (+x)
    - 90 degrees points up (-y in image coordinates)
    - 180 degrees points left (-x)
    - 270 degrees points down (+y in image coordinates)

    Notes:
    - OpenCV / image coordinates increase downward in y, so we negate dy.
    """
    dx = target[0] - start[0]
    dy = target[1] - start[1]
    angle = math.degrees(math.atan2(-dy, dx))
    return (angle + 360) % 360


def extract_view_vectors(
    connector_image_path: str | Path,
    out_dir: str | Path,
) -> list[dict[str, Any]]:
    """Decode the connector map into unique observer-to-target view vectors.

    Thresholds the red (observer), cyan (target), and magenta (connector)
    annotations in HSV space, associates each connector line with its nearest
    red and cyan dot, and keeps exactly one (the shortest) observer per
    target. Writes a green-arrow visualization to `3c_heatmap_analysis.png`
    and the vector list to `3c_heatmap_vectors.json` - the file consumed by
    the engine's `views_vectors_json` config key.

    Args:
        connector_image_path: Connector map from `generate_connector_map`.
        out_dir: Run directory for the visualization and vectors JSON.

    Returns:
        List of `{start: (x, y), target: (x, y), dist, angle}` dicts in pixel
        coordinates (empty if the connector image cannot be read).
    """
    import cv2
    import numpy as np

    out_dir = Path(out_dir)
    out_dir.mkdir(parents=True, exist_ok=True)
    viz_path = out_dir / HEATMAP_ANALYSIS_NAME
    vectors_path = out_dir / HEATMAP_VECTORS_NAME

    def save_vectors(vectors: list[dict[str, Any]]) -> None:
        with open(vectors_path, "w") as f:
            json.dump(vectors, f, indent=4)
        logger.info(f"Saved heatmap analysis vectors to {vectors_path}")

    img = cv2.imread(str(connector_image_path))
    if img is None:
        logger.error(f"Error: Could not find {connector_image_path}")
        save_vectors([])
        return []

    hsv = cv2.cvtColor(img, cv2.COLOR_BGR2HSV)

    # Color definitions (wide ranges for robustness)
    lower_red1 = np.array([0, 100, 100])
    upper_red1 = np.array([10, 255, 255])
    lower_red2 = np.array([160, 100, 100])
    upper_red2 = np.array([180, 255, 255])
    mask_red = cv2.inRange(hsv, lower_red1, upper_red1) + cv2.inRange(
        hsv, lower_red2, upper_red2
    )

    lower_cyan = np.array([80, 100, 100])
    upper_cyan = np.array([100, 255, 255])
    mask_cyan = cv2.inRange(hsv, lower_cyan, upper_cyan)

    # Magenta (lines) - wide range
    lower_magenta = np.array([125, 40, 40])
    upper_magenta = np.array([175, 255, 255])
    mask_magenta = cv2.inRange(hsv, lower_magenta, upper_magenta)

    # Close gaps in the (possibly broken) connector lines
    kernel = np.ones((5, 5), np.uint8)
    mask_magenta = cv2.morphologyEx(mask_magenta, cv2.MORPH_CLOSE, kernel)
    mask_magenta = cv2.dilate(mask_magenta, kernel, iterations=1)

    def get_blobs(mask: np.ndarray, min_area: int = 20) -> list[dict[str, Any]]:
        blobs = []
        contours, _ = cv2.findContours(mask, cv2.RETR_EXTERNAL, cv2.CHAIN_APPROX_SIMPLE)
        for cnt in contours:
            area = cv2.contourArea(cnt)
            if area < min_area:
                continue
            M = cv2.moments(cnt)
            if M["m00"] == 0:
                continue
            cx = int(M["m10"] / M["m00"])
            cy = int(M["m01"] / M["m00"])
            (_, _), r = cv2.minEnclosingCircle(cnt)
            blobs.append({"center": (cx, cy), "radius": float(r)})
        return blobs

    red_blobs = get_blobs(mask_red, min_area=20)
    cyan_blobs = get_blobs(mask_cyan, min_area=20)
    red_points = [b["center"] for b in red_blobs]
    cyan_points = [b["center"] for b in cyan_blobs]
    red_radius_by_center = {b["center"]: b["radius"] for b in red_blobs}
    cyan_radius_by_center = {b["center"]: b["radius"] for b in cyan_blobs}

    logger.info(f"Found: {len(red_points)} red points, {len(cyan_points)} cyan points.")

    # Connection detection: each connector contour claims its closest red and
    # cyan dot.
    raw_pairs = []
    line_contours, _ = cv2.findContours(
        mask_magenta, cv2.RETR_EXTERNAL, cv2.CHAIN_APPROX_SIMPLE
    )

    def closest_point_to_contour(
        contour: np.ndarray,
        points: list[tuple[int, int]],
        max_abs_dist: float,
    ) -> tuple[int, int] | None:
        best_point = None
        best_abs_dist = float("inf")
        for p in points:
            d = abs(cv2.pointPolygonTest(contour, p, True))
            if d < best_abs_dist:
                best_abs_dist = d
                best_point = p
        if best_point is None or best_abs_dist > max_abs_dist:
            return None
        return best_point

    # Tuning knob: how far a dot center may be from the (thick) connector contour
    max_dot_to_line_dist_px = 60

    for line_cnt in line_contours:
        if cv2.contourArea(line_cnt) < 50:
            continue

        best_r = closest_point_to_contour(line_cnt, red_points, max_dot_to_line_dist_px)
        best_c = closest_point_to_contour(line_cnt, cyan_points, max_dot_to_line_dist_px)

        if best_r is None or best_c is None:
            continue

        raw_pairs.append(
            {
                "start": best_r,
                "target": best_c,
                "dist": math.hypot(best_r[0] - best_c[0], best_r[1] - best_c[1]),
            }
        )

    # 1-to-1 filtration: keep only the shortest connection per cyan target.
    unique_map: dict[tuple[int, int], dict[str, Any]] = {}
    for pair in raw_pairs:
        target_key = pair["target"]
        if target_key not in unique_map:
            unique_map[target_key] = pair
        elif pair["dist"] < unique_map[target_key]["dist"]:
            unique_map[target_key] = pair

    final_pairs = list(unique_map.values())

    # Visualization: green arrows from observer to target, trimmed to the dot
    # edges (the connector is drawn edge-to-edge).
    viz_img = cv2.imread(str(connector_image_path))
    for pair in final_pairs:
        s, t = pair["start"], pair["target"]
        pair["angle"] = compute_vector_angle_deg(s, t)

        sx, sy = s
        tx, ty = t
        vx, vy = (tx - sx), (ty - sy)
        norm = math.hypot(vx, vy)
        if norm > 1e-6:
            ux, uy = vx / norm, vy / norm
            sr = max(0.0, red_radius_by_center.get(s, 0.0) - 2.0)
            tr = max(0.0, cyan_radius_by_center.get(t, 0.0) - 2.0)
            s_draw = (int(round(sx + ux * sr)), int(round(sy + uy * sr)))
            t_draw = (int(round(tx - ux * tr)), int(round(ty - uy * tr)))
        else:
            s_draw, t_draw = s, t

        cv2.arrowedLine(viz_img, s_draw, t_draw, (0, 255, 0), 4, tipLength=0.08)

    cv2.imwrite(str(viz_path), viz_img)
    logger.info(f"Saved result in {viz_path}")

    save_vectors(final_pairs)
    return final_pairs
