#!/usr/bin/env python3
"""Generate placeholder 3D assets and textures for the Greenscapes engine.

The vegetation models used for the paper are commercially licensed and cannot
be redistributed, so `engine/assets/models/` and `engine/assets/images/` are
gitignored. This script generates simple stand-in GLTF models (cylinder trunk
+ ellipsoid/cone canopy) and neutral textures with the exact directory
layout, file names, mesh names, and bounding-box dimensions the engine
expects (the MODEL catalog below is the authoritative list), so that every
pipeline stage - rendering, metrics, and CMA-ES optimization - runs out of
the box. Renders produced with placeholder assets are geometrically
equivalent to the paper's (same bounding volumes, same scale normalization)
but look schematic.

Usage:
    python scripts/make_placeholder_assets.py [--out engine/assets]

Dependencies: numpy, pillow.

Installing the commercial library instead
-----------------------------------------
If you have the original vendor archive, copy its `models/` and `images/`
into `engine/assets/`, keep the six generated feature-layer textures (grass,
asphalt, path, sand, water, and the Perlin noise mask - the archive does not
contain them), and recreate the three `_alt` directories, which are later
re-exports that older archives predate, by copying the base versions
(`smalltree_5 -> smalltree_5_alt`, `smalltree_10 -> smalltree_10_alt`,
`smalltree_25 -> smalltree_25_alt`). Delete the placeholder `_alt`
directories first if present: both `cp -r` and PowerShell's `Copy-Item
-Recurse` nest the source inside an existing destination directory instead
of replacing it, which would leave placeholder geometry silently in use.

Using your own models
---------------------
Replace any GLTF while keeping its path, and either keep the bounding-box
dimensions in `data/species/species.json` (attributes `a`, `b` = half
width/depth, `c` = height) or update that database and the per-asset size
table in `engine/src/scene/setup.rs` to match your model's extents. The
leaf-recoloring UI matches mesh names of the form
`<model-dir>_mesh.<primitive-index>` (see `engine/src/materials.rs`); models
with other names render fine but ignore the color sliders.
"""

from __future__ import annotations

import argparse
import base64
import json
import math
import struct
from pathlib import Path

import numpy as np
from PIL import Image

# ---------------------------------------------------------------------------
# Model catalog
#
# (relative gltf path, mesh name, AABB dims (x, y, z) in meters, canopy shape,
#  leaf primitive indices)
#
# Dimensions replicate the "Real asset sizes" table in engine/src/scene.rs so
# that scale normalization behaves exactly as with the commercial assets.
# Leaf primitive indices replicate the entity names expected by the leaf
# recoloring system (e.g. "smalltree_23_mesh.1..3" are leaf primitives).
# ---------------------------------------------------------------------------

SMALLTREE = (2.5798197, 3.9998558, 2.5349846)

MODELS = [
    ("models/bigtree/PlatanusXAcerifolia.gltf", "bigtree_mesh", (14.865311, 20.040718, 12.485012), "ellipsoid", [1]),
    ("models/smalltree/Acer_Platanoides.gltf", "smalltree_mesh", SMALLTREE, "ellipsoid", [1]),
    ("models/shrub/Cornus_Alba.gltf", "shrub_mesh", (2.3151407, 1.7140937, 2.356102), "bush", [1]),
    ("models/flower/flower.gltf", "flower_mesh", (0.4, 0.45, 0.4), "flower", [1, 2]),
    ("models/smalltree_1/Acer_Freemani.gltf", "smalltree_1_mesh", SMALLTREE, "ellipsoid", [3]),
    ("models/smalltree_5_alt/PlatanusXAcerifolia.gltf", "smalltree_5_mesh", (6.244012, 6.9855714, 4.7650375), "ellipsoid", [1]),
    ("models/smalltree_10_alt/AcerCampestre.gltf", "smalltree_10_mesh", (8.378016, 11.44456, 9.856644), "ellipsoid", [1]),
    ("models/smalltree_12/AcerCampestre.gltf", "smalltree_12_mesh", (8.378016, 11.44456, 9.856644), "ellipsoid", [1]),
    ("models/smalltree_13/AcerMonspessulanum.gltf", "smalltree_13_mesh", (3.7817087, 5.4628825, 4.000736), "ellipsoid", [2]),
    ("models/smalltree_14/AcerMonspessulanum.gltf", "smalltree_14_mesh", (3.7817087, 5.4628825, 4.000736), "ellipsoid", [1]),
    ("models/smalltree_17/AcerOpalus.gltf", "smalltree_17_mesh", SMALLTREE, "ellipsoid", [1]),
    ("models/smalltree_18/AcerOpalus.gltf", "smalltree_18_mesh", SMALLTREE, "ellipsoid", [1]),
    ("models/smalltree_19/AcerOpalus.gltf", "smalltree_19_mesh", SMALLTREE, "ellipsoid", [1]),
    ("models/smalltree_20/AcerOpalus.gltf", "smalltree_20_mesh", SMALLTREE, "ellipsoid", [1]),
    ("models/smalltree_21/AcerCappadocicum.gltf", "smalltree_21_mesh", SMALLTREE, "ellipsoid", [1]),
    ("models/smalltree_23/FBX_EU55_QuercusPubescens_2.gltf", "smalltree_23_mesh", (5.8304224, 6.9864826, 6.9510612), "ellipsoid", [1, 2, 3]),
    ("models/smalltree_24/FBX_WE19_ThujaPlicata_2.gltf", "smalltree_24_mesh", (3.7809105, 5.8810315, 3.858284), "cone", [2]),
    ("models/smalltree_25_alt/FBX_EU14_QuercusRobur_1.gltf", "smalltree_25_mesh", (6.946273, 5.822054, 6.984539), "ellipsoid", [1, 2]),
    ("models/smalltree_26/FBX_EU22_AbiesNordmanniana_3.gltf", "smalltree_26_mesh", (10.922796, 11.170161, 11.117119), "cone", [2, 3]),
    ("models/smalltree_27/FBX_ML13_PinusPinaster_3.gltf", "smalltree_27_mesh", (12.742742, 7.5470057, 12.529938), "cone", [2]),
    ("models/smalltree_28/FBX_ML12_PinusHalepensis_3.gltf", "smalltree_28_mesh", (5.743386, 6.4679856, 6.1828575), "cone", [2]),
    ("models/smalltree_29/FBX_EU30_LarixDecidua_1.gltf", "smalltree_29_mesh", (5.8304224, 6.9864826, 6.9510612), "cone", [1, 2]),
    ("models/smalltree_30/FBX_EU28_juniperusCommunis_2.gltf", "smalltree_30_mesh", (0.3947773, 0.9704646, 0.39648056), "cone", [2, 3, 4]),
]

TRUNK_COLOR = (0.42, 0.30, 0.20, 1.0)
LEAF_COLORS = {
    "bigtree": (0.13, 0.33, 0.12, 1.0),
    "smalltree": (0.42, 0.58, 0.16, 1.0),
    "shrub": (0.22, 0.42, 0.38, 1.0),
    "conifer": (0.10, 0.28, 0.16, 1.0),
    "flower": (0.85, 0.75, 0.30, 1.0),
}


def leaf_color_for(mesh_name: str, shape: str) -> tuple:
    if shape == "cone":
        return LEAF_COLORS["conifer"]
    if shape == "flower":
        return LEAF_COLORS["flower"]
    if mesh_name.startswith("bigtree"):
        return LEAF_COLORS["bigtree"]
    if mesh_name.startswith("shrub"):
        return LEAF_COLORS["shrub"]
    return LEAF_COLORS["smalltree"]


# ---------------------------------------------------------------------------
# Mesh generation (y-up, base at y = 0, AABB exactly (x, y, z))
# ---------------------------------------------------------------------------


def cylinder(radius: float, y0: float, y1: float, segments: int = 12):
    verts, norms, tris = [], [], []
    for i in range(segments):
        a0 = 2 * math.pi * i / segments
        a1 = 2 * math.pi * (i + 1) / segments
        p = [
            (radius * math.cos(a0), y0, radius * math.sin(a0)),
            (radius * math.cos(a1), y0, radius * math.sin(a1)),
            (radius * math.cos(a1), y1, radius * math.sin(a1)),
            (radius * math.cos(a0), y1, radius * math.sin(a0)),
        ]
        n = [
            (math.cos(a0), 0.0, math.sin(a0)),
            (math.cos(a1), 0.0, math.sin(a1)),
            (math.cos(a1), 0.0, math.sin(a1)),
            (math.cos(a0), 0.0, math.sin(a0)),
        ]
        base = len(verts)
        verts.extend(p)
        norms.extend(n)
        tris.extend([(base, base + 2, base + 1), (base, base + 3, base + 2)])
    return verts, norms, tris


def ellipsoid(rx: float, ry: float, rz: float, cy: float, rings: int = 8, segments: int = 16):
    # rings even and segments divisible by 4 so the equator and the +-x/+-z
    # directions are sampled exactly and the AABB matches (2rx, 2ry, 2rz).
    verts, norms, tris = [], [], []
    for r in range(rings + 1):
        phi = math.pi * r / rings
        for s in range(segments + 1):
            theta = 2 * math.pi * s / segments
            x = rx * math.sin(phi) * math.cos(theta)
            y = cy + ry * math.cos(phi)
            z = rz * math.sin(phi) * math.sin(theta)
            verts.append((x, y, z))
            # Ellipsoid normal: gradient of the implicit surface.
            nx = math.sin(phi) * math.cos(theta) / max(rx, 1e-6)
            ny = math.cos(phi) / max(ry, 1e-6)
            nz = math.sin(phi) * math.sin(theta) / max(rz, 1e-6)
            l = math.sqrt(nx * nx + ny * ny + nz * nz)
            norms.append((nx / l, ny / l, nz / l))
    for r in range(rings):
        for s in range(segments):
            a = r * (segments + 1) + s
            b = a + segments + 1
            tris.extend([(a, a + 1, b), (a + 1, b + 1, b)])
    return verts, norms, tris


def cone(rx: float, rz: float, y0: float, y1: float, segments: int = 16):
    verts, norms, tris = [], [], []
    apex = (0.0, y1, 0.0)
    h = y1 - y0
    for i in range(segments):
        a0 = 2 * math.pi * i / segments
        a1 = 2 * math.pi * (i + 1) / segments
        p0 = (rx * math.cos(a0), y0, rz * math.sin(a0))
        p1 = (rx * math.cos(a1), y0, rz * math.sin(a1))
        base = len(verts)
        verts.extend([p0, p1, apex])
        for a in (a0, a1, (a0 + a1) / 2):
            r = math.sqrt((rx * math.cos(a)) ** 2 + (rz * math.sin(a)) ** 2)
            nx, ny, nz = math.cos(a) * h, r, math.sin(a) * h
            l = math.sqrt(nx * nx + ny * ny + nz * nz)
            norms.append((nx / l, ny / l, nz / l))
        tris.append((base, base + 2, base + 1))
    return verts, norms, tris


def build_primitives(dims, shape, leaf_indices):
    """Return a list of (verts, norms, tris, is_leaf) - primitive 0 is the trunk."""
    x, y, z = dims
    trunk_r = min(x, z) * 0.06 if shape not in ("bush", "flower") else min(x, z) * 0.10
    canopy_y0 = y * (0.30 if shape not in ("bush", "flower") else 0.02)

    prims = [(*cylinder(trunk_r, 0.0, canopy_y0 + y * 0.05), False)]

    n_leaf = len(leaf_indices)
    max_index = max(leaf_indices)
    # Pad with small brown "branch" primitives so leaf primitives land on the
    # exact indices the recoloring system matches by entity name.
    next_index = 1
    leaf_set = set(leaf_indices)
    for idx in range(1, max_index + 1):
        if idx in leaf_set:
            k = sorted(leaf_set).index(idx)
            if shape == "cone":
                y_top = y - (y - canopy_y0) * 0.55 * k / max(n_leaf, 1)
                y_bot = canopy_y0 + (y * 0.15) * k / max(n_leaf, 1)
                prims.append((*cone(x / 2 * (1 - 0.12 * k), z / 2 * (1 - 0.12 * k), y_bot, y_top), True))
            elif shape == "flower":
                if k == 0:  # stem leaves
                    prims.append((*ellipsoid(x / 2, y * 0.18, z / 2, y * 0.35), True))
                else:  # petals
                    prims.append((*ellipsoid(x / 2, y * 0.12, z / 2, y * 0.88), True))
            else:
                ry = (y - canopy_y0) / 2 * (1 - 0.10 * k)
                cyc = canopy_y0 + (y - canopy_y0) / 2
                prims.append((*ellipsoid(x / 2 * (1 - 0.08 * k), ry, z / 2 * (1 - 0.08 * k), cyc), True))
        else:
            a = 2 * math.pi * idx * 0.618
            r = trunk_r * 0.6
            bx, bz = math.cos(a) * x * 0.1, math.sin(a) * z * 0.1
            v, n, t = cylinder(r, canopy_y0 * 0.5, canopy_y0 + y * 0.1, segments=6)
            v = [(px + bx, py, pz + bz) for (px, py, pz) in v]
            prims.append((v, n, t, False))
        next_index += 1
    return prims


# ---------------------------------------------------------------------------
# GLTF writer
# ---------------------------------------------------------------------------


def write_gltf(path: Path, mesh_name: str, prims, leaf_rgba):
    buffer = bytearray()
    accessors, buffer_views, primitives = [], [], []

    materials = [
        {
            "name": "placeholder_trunk",
            "pbrMetallicRoughness": {"baseColorFactor": list(TRUNK_COLOR), "metallicFactor": 0.0, "roughnessFactor": 0.95},
        },
        {
            "name": "placeholder_leaf",
            "pbrMetallicRoughness": {"baseColorFactor": list(leaf_rgba), "metallicFactor": 0.0, "roughnessFactor": 0.9},
            "doubleSided": True,
        },
    ]

    def add_accessor(data: np.ndarray, target: int, ctype: int, atype: str):
        offset = len(buffer)
        raw = data.tobytes()
        buffer.extend(raw)
        while len(buffer) % 4:
            buffer.append(0)
        buffer_views.append({"buffer": 0, "byteOffset": offset, "byteLength": len(raw), "target": target})
        acc = {
            "bufferView": len(buffer_views) - 1,
            "componentType": ctype,
            "count": len(data),
            "type": atype,
        }
        if atype == "VEC3":
            acc["min"] = [float(v) for v in data.min(axis=0)]
            acc["max"] = [float(v) for v in data.max(axis=0)]
        accessors.append(acc)
        return len(accessors) - 1

    for verts, norms, tris, is_leaf in prims:
        v = np.asarray(verts, dtype=np.float32)
        n = np.asarray(norms, dtype=np.float32)
        i = np.asarray(tris, dtype=np.uint16).reshape(-1)
        pos_acc = add_accessor(v, 34962, 5126, "VEC3")
        nrm_acc = add_accessor(n, 34962, 5126, "VEC3")
        idx_view_offset = len(buffer)
        raw = i.tobytes()
        buffer.extend(raw)
        while len(buffer) % 4:
            buffer.append(0)
        buffer_views.append({"buffer": 0, "byteOffset": idx_view_offset, "byteLength": len(raw), "target": 34963})
        accessors.append({"bufferView": len(buffer_views) - 1, "componentType": 5123, "count": len(i), "type": "SCALAR"})
        primitives.append(
            {
                "attributes": {"POSITION": pos_acc, "NORMAL": nrm_acc},
                "indices": len(accessors) - 1,
                "material": 1 if is_leaf else 0,
            }
        )

    gltf = {
        "asset": {"version": "2.0", "generator": "greenscapes placeholder assets"},
        "scene": 0,
        "scenes": [{"nodes": [0], "name": "Scene"}],
        "nodes": [{"mesh": 0, "name": mesh_name}],
        "meshes": [{"name": mesh_name, "primitives": primitives}],
        "materials": materials,
        "buffers": [
            {
                "byteLength": len(buffer),
                "uri": "data:application/octet-stream;base64," + base64.b64encode(bytes(buffer)).decode("ascii"),
            }
        ],
        "bufferViews": buffer_views,
        "accessors": accessors,
    }
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(gltf))


# ---------------------------------------------------------------------------
# Textures
# ---------------------------------------------------------------------------


def noise_tile(size, base_rgb, variation, seed):
    rng = np.random.default_rng(seed)
    img = np.tile(np.asarray(base_rgb, dtype=np.float32), (size, size, 1))
    img += rng.normal(0.0, variation, (size, size, 1))
    return np.clip(img * 255, 0, 255).astype(np.uint8)


def make_textures(out: Path):
    images = out / "images"
    images.mkdir(parents=True, exist_ok=True)

    Image.fromarray(noise_tile(512, (0.29, 0.42, 0.19), 0.02, 1)).save(images / "grass2_gray.png")

    # Grass blade sprite with alpha (used by the billboard grass mega-mesh).
    blade = np.zeros((128, 128, 4), dtype=np.uint8)
    rng = np.random.default_rng(2)
    for _ in range(24):
        x = int(rng.uniform(8, 120))
        w = int(rng.uniform(2, 4))
        h = int(rng.uniform(60, 120))
        shade = int(rng.uniform(140, 220))
        blade[128 - h : 128, x : x + w, 0:3] = shade
        blade[128 - h : 128, x : x + w, 3] = 255
    Image.fromarray(blade).save(images / "grass2-4-grey.png")

    Image.fromarray(noise_tile(512, (0.45, 0.33, 0.22), 0.03, 3)).save(images / "dirt_tiled.png")
    Image.fromarray(noise_tile(512, (0.62, 0.50, 0.38), 0.02, 4)).save(images / "RammedEarth018_COL_2K_METALNESS.png")

    normal = np.zeros((512, 512, 3), dtype=np.uint8)
    normal[:, :] = (128, 128, 255)
    Image.fromarray(normal).save(images / "RammedEarth018_NRM_2K_METALNESS.png")

    Image.fromarray(np.zeros((512, 512, 3), dtype=np.uint8)).save(images / "RammedEarth018_METALNESS_2K_METALNESS.png")

    # Generic surface textures for parcel feature layers (streets, paths,
    # sand, water) plus the grass-placement noise mask. The engine references
    # these for parcels that carry the corresponding layers; the commercial
    # archive does not include them either, so without these stand-ins every
    # run logs six "Path not found" asset errors (materials fall back to flat
    # colors). Keep them when installing the commercial models.
    # grass.png multiplies the ground's grass tint (AlphaMode::Mask), so keep
    # it near-white; Perlin is alpha-BLENDED over the whole parcel as a subtle
    # variation overlay, so give it a barely-visible alpha — an opaque tile
    # would blanket the ground in noise.
    Image.fromarray(noise_tile(512, (0.94, 0.94, 0.94), 0.01, 5)).save(images / "grass.png")
    Image.fromarray(noise_tile(512, (0.23, 0.23, 0.24), 0.02, 6)).save(images / "asphalt.png")
    Image.fromarray(noise_tile(512, (0.72, 0.62, 0.50), 0.02, 7)).save(images / "path.png")
    Image.fromarray(noise_tile(512, (0.76, 0.68, 0.50), 0.02, 8)).save(images / "sand.png")
    Image.fromarray(noise_tile(512, (0.25, 0.40, 0.55), 0.02, 9)).save(images / "water.png")
    perlin = np.dstack(
        [
            noise_tile(512, (0.10, 0.16, 0.06), 0.03, 10),
            (np.random.default_rng(11).uniform(0, 24, (512, 512))).astype(np.uint8)[..., None],
        ]
    )
    Image.fromarray(perlin, mode="RGBA").save(images / "Perlin 1 - 512x512.png")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--out", default="engine/assets", help="Asset directory to populate (default: engine/assets)")
    args = parser.parse_args()
    out = Path(args.out)

    for rel_path, mesh_name, dims, shape, leaf_indices in MODELS:
        shape_eff = "bush" if mesh_name.startswith("shrub") else shape
        prims = build_primitives(dims, shape_eff, leaf_indices)
        write_gltf(out / rel_path, mesh_name, prims, leaf_color_for(mesh_name, shape_eff))
        print(f"wrote {out / rel_path}")

    make_textures(out)
    print(f"wrote textures to {out / 'images'}")
    print(
        "\nPlaceholder assets ready. For paper-quality renders with the "
        "commercial library, see this script's docstring."
    )


if __name__ == "__main__":
    main()
