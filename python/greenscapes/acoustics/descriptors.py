"""Per-asset acoustic descriptors from single-bounce Monte Carlo ray casting.

For each vegetation asset, rays are traced from a disk of origins toward the
geometry over a cosine-weighted hemisphere of incident directions (16
directions x 20,000 rays for the reported experiments). At the first
intersection the outgoing direction is either the specular reflection or a
cosine-lobe diffuse sample (probability 0.5 each). The outgoing distribution
yields, per asset (supplementary Sec. "Acoustic-Exposure Details"):

- ``s_rand``: random-scattering fraction, ``mean(1 - |energy-weighted mean
  outgoing direction|)`` (ISO-17497-1-inspired),
- ``d_n``: normalized azimuthal spread from a 72-bin histogram
  (ISO-17497-2-inspired),
- ``mu_avg``: energy-weighted mean outgoing direction,
- ``alpha``: heuristic intrinsic absorption,
  ``clip(0.05 + 0.3*mean(s) + 0.1*std(s), 0, 0.99)``.

Requires ``open3d`` (install with the ``acoustics`` extra). Usage:

    python -m greenscapes.acoustics.descriptors mesh.obj --name AcerCampestre \
        --mat-id 110 --out material_stats.json
"""

from __future__ import annotations

import argparse
import json
from pathlib import Path

import numpy as np


def _normalize(v):
    n = np.linalg.norm(v)
    return v if n == 0 else v / n


def sample_cosine_lobe(normal, rng):
    x = rng.random()
    y = rng.random()
    r = np.sqrt(x)
    angle = 2.0 * np.pi * y
    x = r * np.cos(angle)
    y = r * np.sin(angle)
    z = np.sqrt(max(0.0, 1.0 - x))

    n = _normalize(normal)
    tangent = _normalize(np.cross(n, np.array([1.0, 0.0, 0.0])))
    bitangent = np.cross(n, tangent)

    dir_local = np.array([x, y, z])
    d = dir_local[0] * tangent + dir_local[1] * bitangent + dir_local[2] * n
    return _normalize(0.5 * n + 0.5 * d)


def build_raycast_scene(mesh_path: str):
    import open3d as o3d

    tmesh = o3d.t.io.read_triangle_mesh(mesh_path)
    scene = o3d.t.geometry.RaycastingScene()
    scene.add_triangles(tmesh)
    return scene, tmesh


def generate_rays(tmesh, direction, n_rays, rng, offset=5.0):
    direction = _normalize(direction)
    bbox = tmesh.get_axis_aligned_bounding_box()
    bbox_min = bbox.min_bound.numpy()
    bbox_max = bbox.max_bound.numpy()

    center = 0.5 * (bbox_min + bbox_max)
    plane_center = center - direction * offset

    u = _normalize(np.cross(direction, np.array([1.0, 0.0, 0.0])))
    v = np.cross(direction, u)

    extent = bbox_max - bbox_min
    radius = np.linalg.norm(extent) * 0.45

    r = radius * np.sqrt(rng.random(n_rays))
    phi = 2.0 * np.pi * rng.random(n_rays)
    local_pts = np.stack([r * np.cos(phi), r * np.sin(phi)], axis=1)

    origins = plane_center + local_pts[:, 0:1] * u + local_pts[:, 1:2] * v
    directions = np.ones((n_rays, 1), dtype=direction.dtype) * direction
    return np.concatenate([origins, directions], axis=1).astype(np.float32)


def scattering(scene, rays, rng, specular_prob=0.5):
    import open3d as o3d

    rays_o3d = o3d.core.Tensor(rays, dtype=o3d.core.Dtype.Float32)
    ans = scene.cast_rays(rays_o3d)

    t_hit = ans["t_hit"].numpy()
    normals = ans["primitive_normals"].numpy()
    hit_mask = np.isfinite(t_hit)

    outgoing, energies = [], []
    for i in np.where(hit_mask)[0]:
        n = _normalize(normals[i])
        d_in = _normalize(rays[i, 3:6])
        if rng.random() < specular_prob:
            d_out = d_in - 2.0 * np.dot(d_in, n) * n
        else:
            d_out = sample_cosine_lobe(n, rng)
        outgoing.append(_normalize(d_out))
        energies.append(1.0)

    return np.vstack(outgoing), np.asarray(energies)


def coherence_magnitude(out_dirs, energies):
    w_sum = energies.sum()
    mean_dir = (energies[:, None] * out_dirs).sum(axis=0) / w_sum
    return np.linalg.norm(mean_dir)


def anisotropic_diffusion(e_bins):
    e = e_bins
    n = e.size
    num = (e.sum() ** 2) - (e**2).sum()
    den = (n - 1) * (e**2).sum()
    return float(np.clip(np.real(num / den), 0.0, 1.0))


def directional_mean(out_dirs, energies):
    w_sum = energies.sum()
    mu = (energies[:, None] * out_dirs).sum(axis=0) / w_sum
    return mu / np.linalg.norm(mu)


def angular_histogram(out_dirs, energies, n_bins=72):
    az = np.arctan2(out_dirs[:, 1], out_dirs[:, 0])
    az[az < 0] += 2.0 * np.pi
    bins = np.linspace(0.0, 2.0 * np.pi, n_bins + 1)
    e_hist, _ = np.histogram(az, bins=bins, weights=energies)
    return e_hist


def normalized_dn(e_test):
    # Reference: all energy in the strongest (specular) bin.
    e_free = np.zeros_like(e_test)
    e_free[np.argmax(e_test)] = e_test.sum()
    d_test = anisotropic_diffusion(e_test)
    d_free = anisotropic_diffusion(e_free)
    den = 1.0 - d_free
    d_norm = max(0.0, d_test - d_free) if den <= 0.0 else (d_test - d_free) / den
    return float(np.clip(d_norm, 0.0, 1.0))


def compute_descriptors(mesh_path: str, n_dirs=16, n_rays=20_000, n_bins=72, seed=12) -> dict:
    """Full descriptor computation for one asset (paper settings by default)."""
    rng = np.random.default_rng(seed)
    scene, tmesh = build_raycast_scene(mesh_path)

    # Cosine-weighted hemisphere of incident directions.
    dirs = []
    for _ in range(n_dirs):
        u1, u2 = rng.random(), rng.random()
        r = np.sqrt(u1)
        angle = 2.0 * np.pi * u2
        dirs.append(_normalize([np.sqrt(max(0.0, 1.0 - u1)), r * np.cos(angle), r * np.sin(angle)]))

    s_angles, d_dirs, mu_list = [], [], []
    for direction in dirs:
        rays = generate_rays(tmesh, np.asarray(direction), n_rays, rng)
        out_dirs, energies = scattering(scene, rays, rng)
        s_angles.append(1.0 - coherence_magnitude(out_dirs, energies))
        d_dirs.append(normalized_dn(angular_histogram(out_dirs, energies, n_bins)))
        mu_list.append(directional_mean(out_dirs, energies))

    s_angles = np.asarray(s_angles)
    alpha = float(np.clip(0.05 + 0.3 * s_angles.mean() + 0.1 * s_angles.std(), 0.0, 0.99))
    return {
        "s_rand": float(s_angles.mean()),
        "d_n": float(np.mean(d_dirs)),
        "alpha": alpha,
        "mu_avg": [float(x) for x in np.mean(mu_list, axis=0)],
    }


def main(argv=None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("mesh", help="Triangle mesh of the asset (.obj/.ply/.gltf)")
    parser.add_argument("--name", required=True, help="Species/material name")
    parser.add_argument("--mat-id", type=int, required=True, help="Voxel material id (1-253)")
    parser.add_argument("--out", default="material_stats.json", help="Stats JSON to create/update")
    parser.add_argument("--rays", type=int, default=20_000)
    parser.add_argument("--dirs", type=int, default=16)
    parser.add_argument("--seed", type=int, default=12)
    args = parser.parse_args(argv)

    stats = compute_descriptors(args.mesh, n_dirs=args.dirs, n_rays=args.rays, seed=args.seed)

    out = Path(args.out)
    existing = json.loads(out.read_text()) if out.exists() else {}
    existing[args.name] = {"mat_id": args.mat_id, **stats}
    out.write_text(json.dumps(existing, indent=2))
    print(f"{args.name} (mat_id {args.mat_id}): {json.dumps(stats)}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
