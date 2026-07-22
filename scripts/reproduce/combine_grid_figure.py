#!/usr/bin/env python3
"""Combine one image per run directory into an N-column grid figure.

Used to assemble the paper's comparison-grid figures: each pipeline run
directory contributes the image named by --image-name (default:
2_generated_image.png), arranged row-major:

    python scripts/reproduce/combine_grid_figure.py \
        outputs/run_a outputs/run_b outputs/run_c \
        --cols 3 \
        --labels "(a)" "(b)" "(c)" \
        --out outputs/figure_grid.png

Works for any list of run directories; a missing image renders as a gray
"missing" placeholder cell.
"""

from __future__ import annotations

import argparse
import math
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

PADDING = 8
LABEL_MARGIN = 8


def load_and_resize(path: Path, size: int) -> Image.Image:
    """Load an image and resize it to a square cell."""
    return Image.open(path).convert("RGB").resize((size, size), Image.LANCZOS)


def try_load_font(size: int) -> ImageFont.FreeTypeFont | ImageFont.ImageFont:
    """Try common system fonts, fall back to PIL's built-in default."""
    font_paths = [
        "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf",
        "/usr/share/fonts/truetype/liberation/LiberationSans-Bold.ttf",
        "/System/Library/Fonts/Helvetica.ttc",
        "/System/Library/Fonts/SFNSText.ttf",
    ]
    for fp in font_paths:
        try:
            return ImageFont.truetype(fp, size)
        except OSError:
            continue
    return ImageFont.load_default()


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(
        description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter
    )
    parser.add_argument(
        "run_dirs",
        nargs="+",
        type=Path,
        help="Run directories, one grid cell each (row-major order)",
    )
    parser.add_argument(
        "--image-name",
        default="2_generated_image.png",
        help="Image filename taken from each run directory "
        "(default: 2_generated_image.png)",
    )
    parser.add_argument(
        "--cols", type=int, default=3, help="Number of grid columns (default: 3)"
    )
    parser.add_argument(
        "--labels",
        nargs="*",
        default=None,
        help="Optional per-cell labels drawn in the top-left corners; "
        "must match the number of run directories",
    )
    parser.add_argument(
        "--cell-size", type=int, default=512, help="Cell size in pixels (default: 512)"
    )
    parser.add_argument(
        "--out",
        type=Path,
        default=Path("combined_grid.png"),
        help="Output figure path (default: combined_grid.png)",
    )
    args = parser.parse_args(argv)

    if args.cols < 1:
        parser.error("--cols must be >= 1")
    if args.labels is not None and len(args.labels) != len(args.run_dirs):
        parser.error(
            f"--labels expects {len(args.run_dirs)} entries, got {len(args.labels)}"
        )

    cell = args.cell_size
    cols = args.cols
    rows = math.ceil(len(args.run_dirs) / cols)

    canvas_w = PADDING + cols * (cell + PADDING)
    canvas_h = PADDING + rows * (cell + PADDING)
    canvas = Image.new("RGB", (canvas_w, canvas_h), color=(255, 255, 255))
    draw = ImageDraw.Draw(canvas)
    font = try_load_font(28)

    for idx, run_dir in enumerate(args.run_dirs):
        row, col = divmod(idx, cols)
        x_cell = PADDING + col * (cell + PADDING)
        y_cell = PADDING + row * (cell + PADDING)

        img_path = run_dir / args.image_name
        if img_path.exists():
            canvas.paste(load_and_resize(img_path, cell), (x_cell, y_cell))
        else:
            draw.rectangle(
                [x_cell, y_cell, x_cell + cell, y_cell + cell],
                fill=(220, 220, 220),
                outline=(180, 180, 180),
            )
            bbox = draw.textbbox((0, 0), "missing", font=font)
            tw = bbox[2] - bbox[0]
            draw.text(
                (x_cell + cell // 2 - tw // 2, y_cell + cell // 2 - 10),
                "missing",
                fill=(150, 150, 150),
                font=font,
            )
            print(f"warning: {img_path} not found")

        if args.labels is not None:
            label = args.labels[idx]
            bbox = draw.textbbox((0, 0), label, font=font)
            tw = bbox[2] - bbox[0]
            th = bbox[3] - bbox[1]
            # White backing rectangle so the label stays readable on the image.
            draw.rectangle(
                [
                    x_cell + LABEL_MARGIN - 4,
                    y_cell + LABEL_MARGIN - 2,
                    x_cell + LABEL_MARGIN + tw + 4,
                    y_cell + LABEL_MARGIN + th + 4,
                ],
                fill=(255, 255, 255),
            )
            draw.text(
                (x_cell + LABEL_MARGIN, y_cell + LABEL_MARGIN),
                label,
                fill=(0, 0, 0),
                font=font,
            )

    args.out.parent.mkdir(parents=True, exist_ok=True)
    canvas.save(args.out, quality=95)
    print(f"saved figure to {args.out} ({canvas_w}x{canvas_h}px)")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
