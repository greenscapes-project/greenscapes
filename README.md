# Greenscapes: Optimized Vegetation Configurations in Cities

Official implementation of the SIGGRAPH Asia 2026 paper
**"Greenscapes: Optimized Vegetation Configurations in Cities"**
by Patryk Bartkowiak, Marcin Marlewski, Paweł Wójcik, Jae Joong Lee,
Dominik L. Michels, Bedrich Benes, Sören Pirk, and Wojciech Palubicki.

[Project page](https://greenscapes-project.github.io/)

![Three park designs generated from identical OSM constraints and different style prompts](teaser.jpg)

Greenscapes turns an OpenStreetMap lot polygon and a natural-language style
prompt into an optimized 3D vegetation layout: a vision-language model
(Gemini) proposes a top-down planting layout as a constrained image edit; the
proposal becomes a 3D scene via instance extraction, metric projection, and
feasibility repair; and CMA-ES refines per-instance scales and discrete
species assignments against perceptual metrics (sky view factor, skyline
shape) and functional simulations (path shading, biomass, acoustics).

The method is described in the paper and its supplementary material. The
code is documented where it lives: module docstrings, `engine/src/config.rs`
for every optimizer key, per-config header comments, and `--help`.

## Setup

> **Shells:** commands in this README are written for a bash-like shell with
> `\` line continuations. On Windows, run them from **Git Bash** (installed
> with Git for Windows) and they work verbatim; plain PowerShell does not
> understand `\` continuations (a mis-paste fails loudly with a usage
> message — join the command onto one line if you prefer PowerShell).

Python 3.10+ — Linux/macOS (bash):

```bash
python3 -m venv .venv && source .venv/bin/activate
pip install -e "python/[dev]"        # pipeline + analysis + CPU acoustics + tests
pip install -e "python/[acoustics]"  # optional: CUDA acoustic solver + ray casting
                                     # (descriptor regeneration needs Python <= 3.12
                                     #  - open3d ships no 3.13 wheels yet)
echo "GOOGLE_API_KEY=..." > .env     # Gemini key, only needed for the VLM stage
```

Python 3.10+ — Windows (PowerShell):

```powershell
py -3 -m venv .venv
.venv\Scripts\python.exe -m pip install -e "python/[dev]"
.venv\Scripts\python.exe -m pip install -e "python/[acoustics]"   # optional
Set-Content .env 'GOOGLE_API_KEY=...'
```

(Using the venv interpreter directly avoids `Activate.ps1`, which the default
PowerShell execution policy blocks; activating from Git Bash with
`source .venv/Scripts/activate` also works.)

Rust engine (toolchain 1.85+; on Windows use MSVC with the Visual Studio
Build Tools C++ workload, on Linux install the usual X11/GPU libraries per
the [Bevy setup guide](https://bevyengine.org/learn/quick-start/getting-started/setup/)):

```bash
cargo build --release --manifest-path engine/Cargo.toml
```

Assets — the paper's commercial vegetation models cannot be redistributed;
this generates stand-ins with identical bounding volumes, so every
quantitative result reproduces (the script's docstring covers the layout and
how to install the commercial library instead):

```bash
python scripts/make_placeholder_assets.py
```

## Quickstart

```bash
# 1. VLM stage: generate, extract, and repair a French-formal layout for Joyce Kilmer Park
python -m greenscapes.pipeline \
    --config configs/prompts/park_french.yaml \
    --parcel data/parcels/joyce-kilmer-park-parcel-1m.json \
    --image data/conditioning/joyce-kilmer-park-parcel-1m-empty.png \
    --output outputs/french-jk

# 2. Render it
./engine/target/release/greenscapes-engine visualize-save \
    --plants outputs/french-jk/5_transformed_vegetation.json \
    --parcel data/parcels/joyce-kilmer-park-parcel-1m.json \
    --output outputs/french-jk/render.png

# 3. Refine it with CMA-ES (artifacts land in the config's output_dir)
./engine/target/release/greenscapes-engine optimize-inside \
    --plants outputs/french-jk/5_transformed_vegetation.json \
    --parcel data/parcels/joyce-kilmer-park-parcel-1m.json \
    --config configs/optimizer/biomass_vs_shadow.yaml

# 4. Explore it interactively
./engine/target/release/greenscapes-engine visualize \
    --plants outputs/french-jk/5_transformed_vegetation.json \
    --parcel data/parcels/joyce-kilmer-park-parcel-1m.json
```

No Gemini key? Every engine step also runs on the bundled layouts, e.g.
`--plants data/plants/joyce-kilmer-vlm-prior.json`.

## Engine

All thirteen modes share the same flags (`greenscapes-engine --help` lists
everything). Below is one runnable example per mode, using bundled data.

### Interactive viewers (a window opens)

Controls: orbit left mouse, pan right mouse, zoom wheel — `F` FPS overlay —
`P` HUD text — `S` leaf-color sliders — arrow keys move the sun — `E` export
`scene.obj` — `SPACE` record a camera waypoint and `ENTER` play the recorded
path — `V` spawn the voxel overlay (`visualize-voxels` mode only).

**`visualize`** — the park viewer:

```bash
./engine/target/release/greenscapes-engine visualize \
    --plants data/plants/joyce-kilmer-vlm-prior.json \
    --parcel data/parcels/joyce-kilmer-park-parcel-1m.json
```

**`visualize-depth`** — depth-buffer view:

```bash
./engine/target/release/greenscapes-engine visualize-depth \
    --plants data/plants/joyce-kilmer-vlm-prior.json \
    --parcel data/parcels/joyce-kilmer-park-parcel-1m.json
```

**`visualize-voxels`** — voxel inspector; meshes render transparent, press `V`:

```bash
./engine/target/release/greenscapes-engine visualize-voxels \
    --plants data/plants/joyce-kilmer-vlm-prior.json \
    --parcel data/parcels/joyce-kilmer-park-parcel-1m.json
```

**`visualize-biomass-heatmap`** — per-instance biomass coloring:

```bash
./engine/target/release/greenscapes-engine visualize-biomass-heatmap \
    --plants data/plants/joyce-kilmer-vlm-prior.json \
    --parcel data/parcels/joyce-kilmer-park-parcel-1m.json
```

**`visualize-shadow-heatmap`** — ground shade field:

```bash
./engine/target/release/greenscapes-engine visualize-shadow-heatmap \
    --plants data/plants/joyce-kilmer-vlm-prior.json \
    --parcel data/parcels/joyce-kilmer-park-parcel-1m.json
```

**`segmask-visualize`** — semantic-segmentation view:

```bash
./engine/target/release/greenscapes-engine segmask-visualize \
    --plants data/plants/joyce-kilmer-vlm-prior.json \
    --parcel data/parcels/joyce-kilmer-park-parcel-1m.json
```

### Headless exports (hidden window; writes files)

**`visualize-save`** — render the scene to a PNG:

```bash
./engine/target/release/greenscapes-engine visualize-save \
    --plants data/plants/joyce-kilmer-vlm-prior.json \
    --parcel data/parcels/joyce-kilmer-park-parcel-1m.json \
    --output outputs/render.png
```

**`visualize-save-biomass-heatmap`** — save the biomass heatmap:

```bash
./engine/target/release/greenscapes-engine visualize-save-biomass-heatmap \
    --plants data/plants/joyce-kilmer-vlm-prior.json \
    --parcel data/parcels/joyce-kilmer-park-parcel-1m.json \
    --output outputs/biomass_heatmap.png
```

**`visualize-save-shadow-heatmap`** — save the shade-field heatmap:

```bash
./engine/target/release/greenscapes-engine visualize-save-shadow-heatmap \
    --plants data/plants/joyce-kilmer-vlm-prior.json \
    --parcel data/parcels/joyce-kilmer-park-parcel-1m.json \
    --output outputs/shadow_heatmap.png
```

**`visualize-save-voxels`** — save the voxelized scene view:

```bash
./engine/target/release/greenscapes-engine visualize-save-voxels \
    --plants data/plants/joyce-kilmer-vlm-prior.json \
    --parcel data/parcels/joyce-kilmer-park-parcel-1m.json \
    --output outputs/voxels.png
```

**`segmask-save`** — save the top-down segmentation mask:

```bash
./engine/target/release/greenscapes-engine segmask-save \
    --plants data/plants/joyce-kilmer-vlm-prior.json \
    --parcel data/parcels/joyce-kilmer-park-parcel-1m.json \
    --output outputs/segmask.png
```

**`segmask-save-inside`** — save per-viewpoint buffers (`<base>_fisheye.png`,
`<base>_pano.png`, a pano overlay, and `<base>_metrics.json`); the viewpoints
come from the config's `views_vectors_json`:

```bash
./engine/target/release/greenscapes-engine segmask-save-inside \
    --plants data/plants/simple-line-flat-plants.json \
    --parcel data/parcels/simple-line-parcel.json \
    --output outputs/segmask_inside.png \
    --garden-size 100 \
    --config configs/optimizer/simple_line_sin_config_h.yaml
```

### Optimization

**`optimize-inside`** — CMA-ES refinement; artifacts land in the config's
`output_dir` (this GMM demo takes ~10 s):

```bash
./engine/target/release/greenscapes-engine optimize-inside \
    --plants data/plants/test-site-plants.json \
    --parcel data/parcels/test-site.json \
    --garden-size 100 \
    --config configs/optimizer/example_gmm_test_site.yaml
```

Optimizer configuration lives in `configs/optimizer/`: each file's header
says what it is for, the `example_*.yaml` files are fast demos, and every
key is documented on the config struct in `engine/src/config.rs`.

## Tests

```bash
cd python && python -m pytest tests/
```

Unit tests (seconds) cover the supplementary material's acoustic validation
(a 12 m tree belt must yield 5-10 dB excess attenuation), the
feasibility-repair operator on all violation classes, the style-metrics
tool, and detection-response parsing. When the engine binary and
assets are present, end-to-end tests run too (a few minutes; the engine
renders to hidden windows, so nothing pops up): headless rendering, the CLI
contract, the plain, GMM, and acoustic optimizer examples — including that
GMM species substitution assigns species and improves the objective — and
the analysis tools on real optimizer output. Without a built engine they
skip with instructions. (Windows: call `..\.venv\Scripts\python.exe -m
pytest tests/` directly if PowerShell's execution policy blocks
`Activate.ps1`.)

## Citation

```bibtex
@inproceedings{10.1145/3829340.3842288,
  author    = {Bartkowiak, Patryk and Marlewski, Marcin and W{\'o}jcik, Pawe{\l} and Lee, Jae Joong and Michels, Dominik L. and Bene{\v{s}}, Bed{\v{r}}ich and Pirk, S{\"o}ren and Pa{\l}ubicki, Wojciech},
  title     = {Greenscapes: Optimized Vegetation Configurations in Cities},
  year      = {2026},
  isbn      = {9798400728426},
  publisher = {Association for Computing Machinery},
  address   = {New York, NY, USA},
  url       = {https://doi.org/10.1145/3829340.3842288},
  doi       = {10.1145/3829340.3842288},
  booktitle = {SIGGRAPH Asia 2026 Conference Papers},
  location  = {Kuala Lumpur, Malaysia},
  series    = {SA Conference Papers '26}
}
```

## License

MIT (see `LICENSE`). The commercial 3D vegetation assets are not part of this
repository and are subject to their own licenses. Site geometry in `data/`
(parcels, paths, water) is derived from OpenStreetMap and is
© [OpenStreetMap contributors](https://www.openstreetmap.org/copyright) (ODbL).
