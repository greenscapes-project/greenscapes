"""VLM stage of the Greenscapes pipeline.

Turns a rendered empty-parcel raster into an engine-ready vegetation layout
(paper Sec. "Top-down Layout Generation and Instance Extraction" and overview
stage f for viewpoints):

- :mod:`.client`       - Gemini client construction and the retrying
  image-generation wrapper.
- :mod:`.prompts`      - the paper's fixed prompt templates (verbatim from
  the supplementary material).
- :mod:`.generate`     - top-down layout generation on the parcel raster.
- :mod:`.detect_boxes` - bounding-box instance extraction (supplementary
  protocol).
- :mod:`.detect_dots`  - dot-annotation instance extraction (used for the
  city-scale results).
- :mod:`.viewpoints`   - pedestrian/interest heatmaps, connector map, and
  camera view-vector extraction.

Projection into world coordinates and feasibility repair live in the sibling
modules :mod:`.project` and :mod:`.repair`; import them directly as
`greenscapes.pipeline.project` / `greenscapes.pipeline.repair` (they are not
re-exported here).
"""

from .client import generate_image_with_retry, get_safety_settings, make_client
from .detect_boxes import detect_plants, write_detection_overlay, write_raw_detections
from .detect_dots import annotate_with_dots, detect_dots
from .generate import generate_layout
from .viewpoints import extract_view_vectors, generate_connector_map, generate_heatmaps

__all__ = [
    "annotate_with_dots",
    "detect_dots",
    "detect_plants",
    "extract_view_vectors",
    "generate_connector_map",
    "generate_heatmaps",
    "generate_image_with_retry",
    "generate_layout",
    "get_safety_settings",
    "make_client",
    "write_detection_overlay",
    "write_raw_detections",
]
