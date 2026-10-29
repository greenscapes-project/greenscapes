"""End-to-end VLM pipeline CLI.

Runs the layout-generation half of the Greenscapes pipeline (paper overview
stages a-g): conditioning image + prompt -> Gemini layout proposal ->
instance extraction -> projection into world coordinates -> feasibility
repair -> plants JSON for the engine, plus optional viewpoint construction.

    python -m greenscapes.pipeline \
        --config configs/prompts/park_french.yaml \
        --parcel data/parcels/joyce-kilmer-park-parcel-1m.json \
        --image data/conditioning/joyce-kilmer-park-parcel-1m-empty.png \
        --output outputs/french-joyce-kilmer

Stages write numbered artifacts into the output directory and are skipped
when their artifact already exists (delete a file to force a re-run):

    2_generated_image.png          Gemini layout proposal
    3_generated_image_detection.png  detection overlay
    3a_*.png, 3c_heatmap_vectors.json  viewpoint construction (optional)
    4_gemini_raw_detections.json   raw extraction output
    5_transformed_vegetation.json  projected + repaired plants JSON
    5_repair_stats.json            feasibility/repair statistics
"""

from __future__ import annotations

import argparse
import json
import logging
import random
from pathlib import Path

import yaml
from PIL import Image

from .client import make_client
from .detect_boxes import detect_plants, write_detection_overlay, write_raw_detections
from .detect_dots import annotate_with_dots, detect_dots
from .generate import generate_layout
from .project import load_parcel, project_detections, write_plants_json
from .repair import repair_instances
from .viewpoints import extract_view_vectors, generate_connector_map, generate_heatmaps

logger = logging.getLogger("greenscapes.pipeline")


def main(argv=None) -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--config", required=True, help="Prompt config YAML (configs/prompts/*.yaml)")
    parser.add_argument("--parcel", required=True, help="Parcel JSON (lot polygon + obstacle layers)")
    parser.add_argument("--image", required=True, help="Conditioning render of the empty parcel")
    parser.add_argument("--output", required=True, help="Output directory for the numbered artifacts")
    parser.add_argument("--model", default="gemini-3-pro-image-preview")
    parser.add_argument("--resolution", default="1K")
    parser.add_argument("--aspect-ratio", default="1:1")
    parser.add_argument("--retries", type=int, default=5)
    parser.add_argument(
        "--min-detections",
        type=int,
        default=10,
        help="Fewest extracted instances considered plausible; below this the "
        "dot annotation is retried and the pipeline ultimately fails instead "
        "of writing a near-empty layout (guards against the model re-rendering "
        "the scene instead of overlaying dots). Set to 1 for deliberately "
        "sparse layouts.",
    )
    parser.add_argument(
        "--detector",
        choices=["boxes", "dots"],
        default="boxes",
        help="Instance extraction: 'boxes' = JSON bounding boxes (supplementary protocol); "
        "'dots' = color-dot annotation + classical CV (used for the city-scale results)",
    )
    parser.add_argument("--seed", type=int, default=0, help="Seed for the per-instance random rotations")
    parser.add_argument("--skip-repair", action="store_true", help="Skip the feasibility/repair stage")
    parser.add_argument("--viewpoints", action="store_true", help="Also construct camera viewpoints (stages 3a/3c)")
    args = parser.parse_args(argv)

    logging.basicConfig(level=logging.INFO, format="%(levelname)s %(name)s: %(message)s")

    out_dir = Path(args.output)
    out_dir.mkdir(parents=True, exist_ok=True)

    config = yaml.safe_load(Path(args.config).read_text())
    parcel = load_parcel(args.parcel)
    client = make_client()

    # Stage c-d: prompt-conditioned layout generation.
    generated = generate_layout(
        client,
        config,
        parcel,
        args.image,
        out_dir,
        model=args.model,
        resolution=args.resolution,
        aspect_ratio=args.aspect_ratio,
        retries=args.retries,
    )

    # Stage e: instance extraction.
    if args.detector == "boxes":
        detections = detect_plants(client, generated, model=args.model)
        write_raw_detections(detections, out_dir)
        write_detection_overlay(generated, detections, out_dir)
    else:
        # Dot annotation is stochastic: the model usually overlays dots on
        # the unchanged image, but sometimes re-renders the scene (different
        # geometry/shading), which yields zero extractable dots. A fresh
        # attempt usually succeeds, so retry the annotate+extract stage.
        detections = []
        attempts = max(1, args.retries)
        for attempt in range(1, attempts + 1):
            annotated = annotate_with_dots(client, generated, out_dir, model=args.model)
            detections = detect_dots(annotated, original_image_path=generated)
            if len(detections) >= args.min_detections:
                break
            logger.warning(
                "dot annotation attempt %d/%d yielded %d extractable dots "
                "(below --min-detections=%d; the model likely re-rendered the "
                "scene instead of overlaying flat dots); retrying",
                attempt,
                attempts,
                len(detections),
                args.min_detections,
            )
        (out_dir / "4_gemini_raw_detections.json").write_text(json.dumps(detections, indent=2))

    if len(detections) < args.min_detections:
        # Fail loudly rather than writing a near-empty vegetation layout with
        # exit 0. The dot protocol in particular is model-sensitive: it
        # requires the model to overlay flat dots on the UNCHANGED input
        # image, and attempts where the model re-renders the scene (different
        # geometry/shading) yield zero or a handful of spurious dots.
        raise SystemExit(
            f"Only {len(detections)} plant instances extracted "
            f"(detector={args.detector}, --min-detections={args.min_detections}). "
            "Inspect the artifacts in the output directory. For --detector "
            "dots this means every annotation attempt was re-rendered by the "
            "model instead of overlaid; re-run, raise --retries, lower "
            "--min-detections for deliberately sparse layouts, or use the "
            "default boxes detector, which is robust across models."
        )

    # Stage f (optional): camera viewpoints from the path network.
    if args.viewpoints:
        _, interest = generate_heatmaps(client, generated, out_dir, model=args.model)
        connector = generate_connector_map(client, interest, out_dir, model=args.model)
        extract_view_vectors(connector, out_dir)

    # Stage g: projection + feasibility repair.
    with Image.open(generated) as img:
        image_size = img.size
    instances = project_detections(
        detections, image_size, parcel, rng=random.Random(args.seed)
    )
    if args.skip_repair:
        accepted = instances
    else:
        accepted, stats = repair_instances(instances, parcel)
        (out_dir / "5_repair_stats.json").write_text(json.dumps(stats.as_dict(), indent=2))

    plants_path = write_plants_json(accepted, out_dir / "5_transformed_vegetation.json")
    logger.info("pipeline complete: %s", plants_path)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
