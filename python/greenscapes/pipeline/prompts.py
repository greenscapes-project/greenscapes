"""Fixed prompt templates of the GreenScapes VLM stage.

This module collects every prompt sent to Gemini by the pipeline: the layout
generation templates, the two instance-extraction protocols (bounding boxes
and dot annotation), and the heatmap/viewpoint prompts (paper Sec. "Top-down
Layout Generation and Instance Extraction"; overview stage f for viewpoints).

The prompt text below is quoted verbatim in the paper's supplementary
material ("fixed prompt templates") and is preserved byte-for-byte from the
paper experiments - do not reword it. Placeholders in the generation
templates ({user_query}, {max_plants}, {parcel_context}) are filled by
:func:`greenscapes.pipeline.generate.generate_layout`.
"""

from __future__ import annotations

# Layout generation for park sites (generate.generate_layout, site type "park").
PARK_USER_PROMPT_TEMPLATE = """### ROLE
You are a high-end landscape architecture engine. Your task is to perform a STRICT IMAGE EDIT on the input: keep the park exactly the same and ONLY add plants on the grass. YOU MUST OUTPUT A COMPLETE IMAGE as your response - this is an image generation task, not a text description task.

### INPUT CONTEXT
- The input image is a top-down orthographic view of a large park area.
- Grey strip = The Path (OBSTACLE - DO NOT CHANGE).
- If (and ONLY if) the input image already shows blue areas, those are existing ponds/lakes (OBSTACLE - DO NOT CHANGE).
- Dark Green area = The Grass/Lawn (TARGET AREA FOR VEGETATION).
- This is a park setting with open green spaces and paths.
- Any pure WHITE area outside the park silhouette is BACKGROUND / EMPTY CANVAS (OUT OF SCOPE - DO NOT CHANGE, DO NOT ADD PLANTS THERE, DO NOT REDRAW, DO NOT FILL WITH ANY COLOR OR TEXTURE). Treat white pixels as invisible empty space; they must remain exactly pure white in the output.
{parcel_context}

### VISUAL STYLE & FORMAT
- *Perspective:* Strictly maintain the 2D top-down orthographic view.
- *Render Style:* Photorealistic aerial view. Plants must have realistic texture (leaves/branches).
- *Shadows:* Soft, natural top-down shadows are permitted on the grass only (adds realism/depth).
- *Detection-Friendly Rendering (VERY IMPORTANT):* Plants must be CLEAR, CRISP, and UNAMBIGUOUS: no blur, no haze, no transparency, no painterly smears. Each canopy must have a clean, well-defined outline so it can be detected later.

### ASSET LIBRARY
You are ONLY allowed to use these 3 specific asset classes. ENSURE HIGH COLOR CONTRAST between plants and the grass so they are easily detected:
1. *Big Tree:* Large, DEEP FOREST GREEN, textured canopy (circular shape). Must appear significantly DARKER than the grass.
2. *Small Tree:* Medium, BRIGHT LIME-GREEN or GOLDEN-GREEN, distinct canopy (circular shape). Must appear significantly LIGHTER/BRIGHTER than the grass.
3. *Shrub:* Small, compact, BLUEISH bush (individual circular plant, not a hedge). Must appear BLUE/BLUE-GREEN to be visually DISTINCT from the lawn.

### CRITICAL CONSTRAINTS (STRICT ENFORCEMENT)
1. *STRICT IMAGE EDIT (HIGHEST PRIORITY):* Treat the input as the final ground truth. You MUST keep the image geometry and layout EXACTLY the same.
2. *BOUNDARIES & GEOMETRY LOCK:* The park outline, edges, corners, boundaries, and the path geometry/width/position are FIXED. Do NOT move, warp, rotate, resize, crop, or redraw anything.
3. *CANVAS / SILHOUETTE LOCK (VERY IMPORTANT):* The park has a specific irregular silhouette. Do NOT extend it, square it off, or fill the surrounding canvas. The outside background must remain exactly as in the input (same color/texture).
4. *PIXEL IDENTITY RULE:* Every pixel that is NOT grass (paths, water, edges, boundaries, outside background/canvas, any non-grass features) must remain IDENTICAL to the input image. Do not repaint, recolor, relight, blur, sharpen, or change textures outside the grass.
5. *EDIT SCOPE LIMIT:* The ONLY allowed changes are: (a) adding plant canopies on grass pixels and (b) optional soft top-down shadows cast onto grass pixels. Nothing else.
5a. *NO NEW WATER (CRITICAL):* DO NOT add ponds, lakes, streams, puddles, fountains, rivers, or any other water features. If the input image does not contain blue water areas, the output MUST NOT contain blue water areas either. Inventing water is strictly forbidden.
6. *NO BACKGROUND PAINTING:* Do NOT add grass, trees, shrubs, shadows, haze, vignette, or any marks to the outside background/canvas. Do NOT create a rectangular frame.
7. *INFRASTRUCTURE FREEZE:* The existing path must NOT be extended, changed, widened, narrowed, recolored, or added to. No new paths, fences, curbs, or paved areas.
8. *MATERIAL PURITY:* The grass zone is for VEGETATION ONLY. It is strictly forbidden to place gravel, stone, concrete, mulch, dirt, or any new ground material on the grass.
9. *INDIVIDUAL PLANTS:* Each plant should be a distinct CIRCULAR canopy. Plants are allowed to touch or overlap when forming natural groves, drifts, and dense clusters - grass gaps between canopies are OPTIONAL, not required.
10. *NO HEDGES:* Do NOT create continuous hedges or elongated wall-shaped plantings. Even when creating "lines" or "walls" of plants, they must be composed of separate circular canopies (touching is fine), not a solid bar.
11. *TARGET PLANT COUNT (VERY IMPORTANT):* Aim for approximately {max_plants} individual plants. This is a FLOOR, not a cap. Past generations have delivered 5-20x fewer plants than requested; correct for that by packing as densely as physically possible. Keep adding plants until every grass pixel is either under a canopy, directly adjacent to one, or within a few pixels of one. If you catch yourself leaving large open grass expanses, that is wrong - fill them.
11a. *DENSITY OVER TASTE:* Do NOT optimize for aesthetic breathing room, negative space, or "clean design". This scene must look like a heavily planted, mature, overgrown district - more plants always beats fewer. Prefer cramming over sparseness at every decision point.
15. *FAILSAFE:* If a requested change would require modifying geometry/boundaries/path/outside background or any non-grass pixels, DO NOT do it. Leave that area unchanged and only place plants where it is safe.

### ARRANGEMENT INSTRUCTIONS
Apply the following rules:

"{user_query}"

### OUTPUT COMMAND
YOU MUST OUTPUT A COMPLETE IMAGE. Generate and return the modified image as your response. The output MUST be an image file showing the park with plants added to the grass areas. Preserve the park silhouette/geometry/boundaries exactly as in the input (including the outside background), and ONLY populate the existing grass with plants. Do not return text-only responses - you must generate and output the image."""

# Layout generation for building parcels (generate.generate_layout, site type "parcel").
PARCEL_USER_PROMPT_TEMPLATE = """### ROLE
You are a high-end landscape architecture engine. Your task is to render a photorealistic top-down garden design based on specific layout rules.

### INPUT CONTEXT
- The input image is a top-down orthographic view of a property.
- Grey/Blue geometric shape = The Building (OBSTACLE - DO NOT CHANGE).
- Grey strip = The Path (OBSTACLE - DO NOT CHANGE).
- Dark Green area = The Grass (TARGET AREA).
{parcel_context}

### VISUAL STYLE & FORMAT
- *Perspective:* Strictly maintain the 2D top-down orthographic view.
- *Render Style:* Photorealistic aerial view. Plants must have realistic texture (leaves/branches).
- *Shadows:* Soft, natural top-down shadows are permitted on the grass only (adds realism/depth).

### ASSET LIBRARY
You are ONLY allowed to use these 3 specific asset classes. ENSURE HIGH COLOR CONTRAST between plants and the grass so they are easily detected:
1. *Big Tree:* Large, DEEP FOREST GREEN, textured canopy (circular shape). Must appear significantly DARKER than the grass.
2. *Small Tree:* Medium, BRIGHT LIME-GREEN or GOLDEN-GREEN, distinct canopy (circular shape). Must appear significantly LIGHTER/BRIGHTER than the grass.
3. *Shrub:* Small, compact, BLUEISH bush (individual circular plant, not a hedge). Must appear BLUE/BLUE-GREEN to be visually DISTINCT from the lawn.

### CRITICAL CONSTRAINTS (STRICT ENFORCEMENT)
1. *GEOMETRY LOCK:* You MUST preserve the exact input layout. The building shape, path position, and parcel boundaries are FIXED. Do NOT re-imagine, rotate, or distort the property.
2. *INFRASTRUCTURE FREEZE:* The existing path must NOT be extended, changed, or added to. No new paths, fences, or paved areas.
3. *MATERIAL PURITY:* The grass zone is for VEGETATION ONLY. It is strictly forbidden to place gravel, stone, concrete, or dirt paths on the grass.
4. *ASSET ISOLATION (MANDATORY):* Every single plant MUST be an individual, distinct CIRCULAR shape surrounded by a visible ring of grass. *No two plant canopies are allowed to touch or overlap.*
5. *NO HEDGES OR CLUMPS:* Do NOT create continuous hedges, merged clumps, or elongated shapes. Even when creating "lines" or "walls", they must be composed of separate, individual circular dots (e.g., o o o o o), not a solid line (-----).
6. *MINIMUM GAP FOR DETECTION (VERY IMPORTANT):* Keep a visible grass gap between any two plants. Aim for at least ~5 pixels of grass between canopies at 1024x1024 resolution, scaled proportionally for other resolutions. Prefer SMALLER canopies to maintain gaps rather than reducing the number of plants.
7. *CLUSTER SEPARATION:* Even when creating "dense clusters", "groves", or "forests", you MUST keep a visible gap between every single tree. Do not create merged canopies.
8. *NO BUILDING OVERLAP:* Vegetation must stop before touching the building walls.

### ARRANGEMENT INSTRUCTIONS
Apply the following rules:

"{user_query}"

### OUTPUT COMMAND
Generate the modified image. Ensure the path and building remain exactly as is, and plants are separated by distinct grass gaps."""

# Layout generation for narrow linear aisles (generate.generate_layout, site type "aisle").
AISLE_USER_PROMPT_TEMPLATE = """### ROLE
You are a high-end landscape architecture engine. Your task is to perform a STRICT IMAGE EDIT on the input: keep the aisle layout exactly the same and ONLY add plants on the grass. YOU MUST OUTPUT A COMPLETE IMAGE as your response.

### INPUT CONTEXT
- The input image is a top-down orthographic view of a narrow linear parcel or aisle.
- Grey strip = The Path (OBSTACLE - DO NOT CHANGE).
- Dark Green area = The Grass (TARGET AREA).
- Light Gray area outside the central aisle = BACKGROUND/EMPTY CANVAS (OUT OF SCOPE - DO NOT CHANGE).

### VISUAL STYLE & FORMAT
- *Perspective:* Strictly maintain the 2D top-down orthographic view.
- *Render Style:* Photorealistic aerial view. Plants must have realistic texture (leaves/branches).
- *Shadows:* Soft, natural top-down shadows are permitted on the grass only (adds realism/depth).

### ASSET LIBRARY
You are ONLY allowed to use these 3 specific asset classes. ENSURE HIGH COLOR CONTRAST between plants and the grass so they are easily detected:
1. *Big Tree:* Large, DEEP FOREST GREEN, textured canopy (circular shape). Must appear significantly DARKER than the grass.
2. *Small Tree:* Medium, BRIGHT LIME-GREEN or GOLDEN-GREEN, distinct canopy (circular shape). Must appear significantly LIGHTER/BRIGHTER than the grass.
3. *Shrub:* Small, compact, BLUEISH bush (individual circular plant, not a hedge). Must appear BLUE/BLUE-GREEN to be visually DISTINCT from the lawn.

### CRITICAL CONSTRAINTS (STRICT ENFORCEMENT)
1. *STRICT IMAGE EDIT (HIGHEST PRIORITY):* Treat the input as the final ground truth. You MUST keep the image geometry and layout EXACTLY the same.
2. *GEOMETRY LOCK:* The aisle outline, path position, and boundaries are FIXED. Do NOT move, warp, rotate, resize, crop, or redraw anything.
3. *BACKGROUND LOCK (VERY IMPORTANT):* The light gray area outside the green aisle is OFF-LIMITS. Do NOT place any plants, shadows, or marks there. It must remain exactly as in the input.
4. *PIXEL IDENTITY RULE:* Every pixel that is NOT grass (paths, outside background/canvas, any non-grass features) must remain IDENTICAL to the input image.
5. *INFRASTRUCTURE FREEZE:* The existing path must NOT be extended, changed, or added to. No new paths, fences, or paved areas.
6. *MATERIAL PURITY:* The grass zone is for VEGETATION ONLY. It is strictly forbidden to place gravel, stone, concrete, or dirt paths on the grass.
7. *ASSET ISOLATION (MANDATORY):* Every single plant MUST be an individual, distinct CIRCULAR shape surrounded by a visible ring of grass. *No two plant canopies are allowed to touch or overlap.*
8. *NO HEDGES OR CLUMPS:* Do NOT create continuous hedges, merged clumps, or elongated shapes. Even when creating "lines" or "walls", they must be composed of separate, individual circular dots (e.g., o o o o o), not a solid line (-----).
9. *MINIMUM GAP FOR DETECTION (VERY IMPORTANT):* Keep a clearly visible grass gap between any two plants. The gap must be large enough to be obvious at a glance (prefer fewer plants rather than smaller gaps). Aim for at least ~20 pixels of grass between canopies at 1024x1024 resolution, scaled proportionally for other resolutions.
10. *LINEAR ALIGNMENT:* Ensure plants are well-aligned relative to the path if requested.
11. *SPARSE DESIGN:* Avoid overcrowding. Keep the design clean and simple as fits an aisle.

### ARRANGEMENT INSTRUCTIONS
Apply the following rules:

"{user_query}"

### OUTPUT COMMAND
Generate the modified image. Ensure the path remains exactly as is, and plants are separated by distinct grass gaps. Keep it clean and linear. DO NOT TOUCH THE BACKGROUND."""

# Viewpoint stage: red pedestrian-node dots on paths (viewpoints.generate_heatmaps).
PEDESTRIAN_HEATMAP_PROMPT_TEMPLATE = """Role: Technical GIS Analyst & Urban Planner.

Task: Analyze the pedestrian infrastructure and create a "Discrete Pedestrian Node Map".

Visual Rules (STRICT):
1.  **Style:** Draw SOLID, HARD-EDGED circles (dots).
2.  **Color:** Pure RED (Hex: #FF0000).
3.  **Size:** Medium-sized dots (distinct markers).
4.  **Separation:** Do NOT draw a continuous line. Draw separate dots representing individual standing points.

Analysis & Placement Logic (DYNAMIC):
1.  **Identify Paths:** Detect all walkable pathways regardless of their color (grey, beige, paved, gravel).
2.  **Identify Decision Points:** Place a solid red dot ONLY at key navigational nodes found in this specific layout:
    * Intersections (where paths cross).
    * Entrances/Exits.
    * Sharp curves or viewing spots along the path.
    * Widened path areas (plazas/gathering spots).
3.  **Constraint:** Markers must be strictly placed ON the path pixels."""

# Viewpoint stage: cyan visual-interest dots on landmarks (viewpoints.generate_heatmaps).
INTEREST_HEATMAP_PROMPT_TEMPLATE = """Role: Augmented Reality (AR) Data Specialist & Landscape Critic.

Task: Analyze the specific visual topology of the PROVIDED image and annotate "Visual Interest Markers".

Visual Rules (CRITICAL):
1.  **Background:** The output MUST be the **ORIGINAL image** with annotations drawn on top. Do NOT replace the background.
2.  **Marker Style:** Draw SOLID, HARD-EDGED circles (dots) (no blur, no glow).
3.  **Marker Color:** Pure NEON CYAN (Hex: #00FFFF). Use this specific color for machine detection.
4.  **Separation Strategy:** Do NOT fill objects. Draw a single distinct DOT at the geometric center or "center of visual mass" of each identified feature.

Analysis & Placement Logic (DYNAMIC):
you must autonomously identify the 3-4 most significant visual features present in *this specific* image. Do not look for features that do not exist.
1.  **Scan for Features:** Look for whatever constitutes a "landmark" in this specific park.
    * *If water exists:* Mark the center of water bodies.
    * *If dense vegetation exists:* Mark the center of tree clusters.
    * *If open space dominates:* Mark the center of the largest open lawns (glads).
    * *If hardscape features exist:* Mark monuments, fountains, or central plazas.
2.  **Select Anchors:** Choose only the most visually dominant elements that a human visitor would naturally look at.
3.  **Execute:** Place a Cyan Dot at the center of each identified anchor. Ensure points are distinct and do not merge."""

# Viewpoint stage: red observer dots + magenta 1-to-1 connectors (viewpoints.generate_connector_map).
VIEWPOINT_CONNECTOR_PROMPT = """Role: Technical Diagrammer & Logic Engine.

Task: Create EXCLUSIVE 1-to-1 connections between "Interest Markers" (Cyan Dots) and new "Observation Points" (Red Dots).

Input Context:
- **Cyan Dots:** Existing targets (Fixed).
- **Park Layout:** Paths are walkable, Trees are obstacles.

Visual Rules (High Contrast):
1.  **Add Red Dots:** Draw a SOLID RED DOT (#FF0000) on the path for the *single best* viewing spot.
2.  **Add Connector:** Draw a **THICK SOLID MAGENTA LINE (#FF00FF)** connecting the Red Dot to the Cyan Dot.

Logical Constraints (CRITICAL ENFORCEMENT):
1.  **STRICT 1-TO-1 MAPPING:** Every Cyan Dot must be connected to EXACTLY ONE Red Dot.
2.  **NO MULTI-VIEWS:** Do NOT draw multiple Red Dots for a single Cyan target. Pick the **SINGLE BEST** location (closest clear view) and ignore others.
3.  **NO DAISY-CHAINING:** Do not connect Red to Red. Lines must be strictly RED <-> CYAN segments.
4.  **SEPARATION:** Lines should not cross each other if possible.

Output: Return the image with distinct, exclusive Red-Magenta-Cyan pairs."""

# Instance extraction, bounding-box protocol: user prompt (detect_boxes.detect_plants).
DETECTION_PROMPT = (
    "Detect EVERY SINGLE plant (tree, shrub, bush) in this garden image and return "
    "one bounding box per plant. Each bounding box MUST contain exactly ONE plant "
    "canopy - never a group, never a grove, never a drift of plants. "
    "\n\n"
    "EXPECT MANY PLANTS: a typical park image contains 100-800 individual plants. "
    "If you only return a few dozen boxes on a dense image you are almost certainly "
    "collapsing clusters - re-examine the image and split them.\n"
    "\n"
    "ANTI-CLUSTERING RULES (the most important rules):\n"
    "- Plant canopies are small circles. If you are about to draw a box larger than "
    "  roughly 60x60 px at 1024x1024 resolution (scale proportionally), STOP - it "
    "  almost certainly contains multiple plants. Split it into many small boxes, "
    "  one per visible canopy.\n"
    "- Any rectangular/elongated/irregular-shaped box is a mistake. Boxes must be "
    "  roughly square and tightly fit a single circular canopy.\n"
    "- Tiny plants count. Canopies as small as 10-20 px must still each get their "
    "  own box. Do not skip small plants because they are hard to see.\n"
    "- If plants touch or overlap, still give each its own box.\n"
    "\n"
    "SCOPE: Only detect plants INSIDE the park/parcel boundaries (the green grass "
    "areas). Ignore vegetation or background outside the park shape.\n"
    "\n"
    "LABELS: each plant MUST be labeled as exactly one of:\n"
    "- 'bigtree': DEEP FOREST GREEN / DARK GREEN.\n"
    "- 'smalltree': BRIGHT LIME-GREEN / LIGHT GREEN.\n"
    "- 'shrub': BLUE / BLUE-GREEN bush.\n"
    "No other labels, synonyms, or descriptive text."
)

# Instance extraction, bounding-box protocol: system instruction (detect_boxes.detect_plants).
DETECTION_SYSTEM_INSTRUCTION = (
    "You are a per-instance plant detector. Return a JSON array of bounding boxes, "
    "one per INDIVIDUAL plant canopy. Never return masks or code fencing. "
    "Each label MUST be exactly 'bigtree', 'smalltree', or 'shrub'. "
    "Classify by color: bigtree=dark green, smalltree=lime green, shrub=blue/blue-green. "
    "\n\n"
    "ABSOLUTE RULE - NO CLUSTER BOXES: A single box must never enclose more than one "
    "canopy. If a region contains 30 shrubs in a drift, return 30 boxes, not 1. If a "
    "grove contains 20 trees, return 20 boxes, not 1. Boxes enclosing groves, drifts, "
    "or groups are wrong and will be rejected. "
    "\n"
    "Boxes must be approximately square and tightly wrap a single circular canopy. "
    "Reject your own output if any box looks like it contains a group of plants. "
    "\n"
    "Expect hundreds of detections on dense images - do not stop early. "
    "Strictly IGNORE anything outside the main park/parcel area."
)

# Instance extraction, dot protocol: first pass, paint one dot per plant (detect_dots.annotate_with_dots).
DOT_ANNOTATION_PROMPT = """### TASK
Edit this top-down garden image by painting a small solid colored dot (filled
circle) at the EXACT center of every individual plant canopy. This is an
EXHAUSTIVE LABELING TASK: every single visible plant must get a dot, no
exceptions.

### DENSE FOREST IS THE #1 FAILURE MODE (READ CAREFULLY)
Large dark-green patches ARE NOT single objects. A "forest patch" the size of
a city block typically contains 100-500 individual big trees, each with its
own roughly circular canopy. You MUST decompose every forest into its
constituent trees and place one red dot per tree. The same applies to any
dense cluster: a grove that looks like a solid blob of green is 30-80
individual trees. Count the individual canopy bumps and dot each one.

If you see a large dark-green region with fewer than 20 red dots on it, you
are wrong. Zoom in mentally and keep adding dots until every distinguishable
canopy bump has one. Same for light-green forests (blue dots) and
blue/blue-green shrub masses (yellow dots).

### DOT COLOR PER PLANT CLASS
- BIG TREE (deep forest green / dark green canopy) -> RED dot.
  Use pure red (255, 0, 0). No other color.
- SMALL TREE (bright lime-green / light green canopy) -> BLUE dot.
  Use pure blue (0, 0, 255). No other color.
- SHRUB (blue / blue-green bush) -> YELLOW dot.
  Use pure yellow (255, 255, 0). No other color.

### EXHAUSTIVENESS (THE MOST IMPORTANT RULE)
Missing plants is the #1 failure mode. Assume the image contains FAR MORE
plants than you initially notice. Before finishing, systematically sweep the
image:
- Scan left-to-right, top-to-bottom in rows.
- Zoom your attention to every region with any green/blue foliage color.
- Check INSIDE dense groves: clustered canopies often contain 10-30 trees
  each. Place one dot per individual tree crown in the cluster, not one per
  cluster.
- Check tree shadows / overlapping canopies: two trees touching still need
  two dots.
- Check edges of the image and edges of the district.
- Check tiny plants (even 10-15 px canopies): they still need a dot.
- Check plants adjacent to buildings or streets.

### HEDGES / ELONGATED STRIPS (VERY COMMON FAILURE)
NO HEDGES EXIST in this image. Any elongated, hedge-like, row-like, or
wall-like foliage strip is actually a row of individual plants placed close
together. These strips form the perimeters of residential blocks and line
streets; they are the SINGLE BIGGEST SOURCE of missed dots.

Procedure when you see an elongated foliage strip:
1. Identify the strip's color: dark green -> red, light/lime green -> blue,
   blue/blue-green -> yellow.
2. Trace its center axis along the length of the strip.
3. Place dots at REGULAR INTERVALS along that axis, one dot every ~20 pixels
   of strip length. Do this even if you cannot visually separate individual
   canopies - the individual plants are there, you must just place dots at
   regular spacing.
4. A 200-px-long strip -> ~10 dots. A 500-px-long strip -> ~25 dots. A
   full-block perimeter strip of ~1000 px -> ~50 dots.
5. Width of the strip also matters: if the strip is wider than ~40 px it's
   a double row - place two parallel rows of dots, not one.

This regular-spacing rule ALSO applies to dense forest patches: divide the
patch into a rough grid and place one dot per ~20x20 px cell, using the
dominant canopy color.
- If you are about to return fewer than several hundred dots on a dense
  image, you are almost certainly missing plants - go back and find them.

### DOT FORMAT
- Each dot is a SMALL, SOLID FILLED CIRCLE, about 15-20 pixels in diameter,
  placed at the geometric center of the plant's canopy.
- Use PURE, SATURATED primary colors. No gradients, no outlines, no
  anti-aliased edges, no transparency. Each dot pixel is either the pure
  color or not a dot at all. Dots must be visually identical primary-color
  circles.
- ONE dot per plant. Do not merge adjacent plants into a single dot. Do not
  draw one large dot over a cluster.

### PRESERVATION (STRICT - NO NEW CONTENT)
- Your task is EXCLUSIVELY to paint dots. You must NOT add, remove, move,
  resize, recolor, restyle, or modify any existing element of the image.
- DO NOT generate new plants, new trees, new shrubs, or new grass patches.
- DO NOT change the shape, color, texture, or position of any existing
  plant canopy.
- DO NOT modify grass color, building rooftops, water, streets, paths,
  shadows, or the pure white background outside the district.
- The ONLY pixels in the output that differ from the input are the pixels
  inside a dot. Everything else must be bit-for-bit identical.
- If you are tempted to "improve" or "clean up" the image, resist. Your
  single job is adding dots on top of plants that are already there.
- Do NOT place dots on buildings, water, streets, paths, or outside the
  district. Only on plant canopies that already exist in the input.

### SELF-CHECK BEFORE RETURNING
After drawing, re-examine the image one more time. For every dense grove or
cluster you find, count the individual canopies and verify you have placed
one dot per canopy. For every corner/edge region, verify you haven't skipped
any small plants. Add missing dots.

### OUTPUT
Return the edited image with dots painted on top of plants. The image must
otherwise look identical to the input. Err hard on the side of MORE dots,
never fewer."""

# Instance extraction, dot protocol: follow-up pass, dot only the missed plants (detect_dots.annotate_with_dots).
DOT_FOLLOWUP_PROMPT = """### TASK
This image ALREADY contains some colored dots marking plant centers (red =
bigtree, blue = smalltree, yellow = shrub). Many plants are MISSING a dot.
Your job: find every plant that DOES NOT already have a dot of the correct
color on it, and paint one.

### HARD CONSTRAINTS
1. PRESERVE every existing dot exactly. Do not move, recolor, resize, or
   delete any dot that is already there.
2. ONLY ADD NEW DOTS to plants that currently have no dot of any color on
   their canopy.
3. Each new dot must follow the color rule:
   - BIG TREE (dark/forest green canopy) -> pure red (255, 0, 0)
   - SMALL TREE (lime/light green canopy) -> pure blue (0, 0, 255)
   - SHRUB (blue/blue-green bush) -> pure yellow (255, 255, 0)
4. Each new dot is a SOLID FILLED CIRCLE 15-20 px in diameter at the
   canopy's geometric center. Pure saturated color, no gradient/outline.
5. DO NOT generate new plants, new trees, new shrubs, or new grass. DO NOT
   modify any existing plant's shape, color, or position. DO NOT change
   grass, buildings, water, streets, paths, or the pure white background.
   The ONLY pixels that may differ from the input are the pixels of the
   newly-added dots. Everything else is bit-for-bit identical to the
   input.

### WHERE TO LOOK FIRST
- Elongated hedge-like strips with few or no dots: these bound residential
  blocks and line streets. Place dots at regular ~20 px intervals along the
  strip's length (color: red for dark green, blue for light green, yellow
  for blue/blue-green). A 500 px strip needs ~25 dots; a full block
  perimeter can need 50+ dots. This is the SINGLE BIGGEST SOURCE of misses.
- Large dark-green forest blocks with few or no red dots. Divide the patch
  mentally into a ~20x20 px grid and place one red dot per cell.
- Dense groves / clusters that received only a handful of dots despite
  containing dozens of canopies - decompose into individual canopies and
  dot each one, or fall back to regular-spacing if you cannot separate.
- Edges, corners, and regions adjacent to buildings or streets.

### OUTPUT
Return the image with all previously-existing dots intact AND new dots
added to every plant that was missed. Err hard on the side of MORE dots,
never fewer."""


_SITE_TYPE_TEMPLATES = {
    "park": PARK_USER_PROMPT_TEMPLATE,
    "parcel": PARCEL_USER_PROMPT_TEMPLATE,
    "aisle": AISLE_USER_PROMPT_TEMPLATE,
}


def template_for_site_type(site_type: str) -> str:
    """Return the layout-generation template for a site type.

    Args:
        site_type: one of "park", "parcel", or "aisle" (the `type` key of the
            site config).

    Returns:
        The matching user prompt template, ready for `str.format`.

    Raises:
        ValueError: if `site_type` is not a known site type.
    """
    try:
        return _SITE_TYPE_TEMPLATES[site_type]
    except KeyError:
        raise ValueError(
            f"Invalid site type: {site_type!r} (expected 'park', 'parcel', or 'aisle')"
        ) from None
