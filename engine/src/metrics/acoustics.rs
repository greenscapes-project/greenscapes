//! Acoustic-exposure objective: voxel-grid export plus a bridge to the Python
//! diffusion solver (`greenscapes.acoustics.simulate`).
//!
//! Implements the scene-level half of the two-stage acoustic surrogate from
//! the paper (Sec. "In-scene Rendering and Metric Computation" and the
//! supplementary "Acoustic-Exposure Details"): the already-voxelized candidate
//! scene (1 m resolution, species material ids) is written to disk together
//! with source/receiver metadata; the Python side evolves sound-energy density
//! with an anisotropic diffusion-with-decay model, runs a matched free-field
//! reference, and reports excess attenuation
//! `dB = -10 log10(E_with / E_free)` averaged over the receivers.
//!
//! Receivers are sampled along the walkable path network (8 by default, as in
//! the paper); the source defaults to a corner of the parcel and can be pinned
//! with `acoustics_source_x` / `acoustics_source_z`.

use crate::prelude::*;

/// Voxel material id used for building voxels in the export
/// (matches `BUILDING_ID` in the Python solver).
const BUILDING_MAT_ID: u8 = 254;

/// Ear height of receivers and source, in voxels above ground.
const EAR_HEIGHT_VOXELS: usize = 2;

pub(crate) struct AcousticsScene<'a> {
    pub(crate) res_voxels: &'a ResVoxels,
    pub(crate) buildings: &'a [Vec<(f32, f32)>],
    pub(crate) res_args: &'a ResArgs,
}

/// Export the voxelized candidate scene and run the Python diffusion solver.
/// Returns the mean excess attenuation over the receivers, in dB.
///
/// Must be called after `compute_voxel_metrics_for_scene` has populated the
/// voxel grid for the current candidate.
pub(crate) fn compute_noise_reduction_db_for_scene(
    opt_cfg: &AestheticOptConfig,
    scene: &AcousticsScene,
    out_dir: &Path,
) -> Result<f64, String> {
    let vox = scene.res_voxels;
    let nx = vox.grid_x_and_z;
    let nz = vox.grid_x_and_z;
    if nx == 0 {
        return Err("acoustics: empty voxel grid".to_string());
    }

    // Cap the exported height at the highest occupied voxel (plus headroom for
    // the diffusion field) so export size stays small.
    let mut max_y = 0usize;
    for x in 0..nx {
        for z in 0..nz {
            for y in (0..vox.grid_y).rev() {
                if vox.voxel_types[x][z][y] == VoxelType::Solid
                    || vox.voxel_types[x][z][y] == VoxelType::Top
                {
                    max_y = max_y.max(y);
                    break;
                }
            }
        }
    }
    let building_height =
        (scene.res_args.max_width_or_height / 100.0).ceil().max(1.0) as usize;
    let ny = (max_y.max(building_height) + 8).max(16).min(vox.grid_y);

    // Vegetation voxels carry the species material id; buildings are
    // rasterized from their footprint polygons as strong-decay volumes.
    let mut grid = vec![0u8; nx * nz * ny];
    let idx = |x: usize, z: usize, y: usize| (x * nz + z) * ny + y;
    for x in 0..nx {
        for z in 0..nz {
            for y in 0..ny {
                match vox.voxel_types[x][z][y] {
                    VoxelType::Solid | VoxelType::Top => {
                        let mat = vox.voxel_mat_ids[x][z][y];
                        grid[idx(x, z, y)] = if mat == 0 { 1 } else { mat };
                    }
                    _ => {}
                }
            }
        }
    }
    let half_w = scene.res_args.width / 2.0;
    let half_h = scene.res_args.height / 2.0;
    for building in scene.buildings {
        if building.len() < 3 {
            continue;
        }
        // Building polygons are stored as (z, x) pairs in normalized world
        // units, consistent with the path polygons used by the shadow metric.
        let poly: Vec<(f64, f64)> =
            building.iter().map(|&(z, x)| (x as f64, z as f64)).collect();
        let polygon = geo::Polygon::new(LineString::from(poly), vec![]);
        for x in 0..nx {
            for z in 0..nz {
                let wx = (x as f32) - half_w;
                let wz = (z as f32) - half_h;
                if polygon.contains(&Point::new(wx as f64, wz as f64)) {
                    for y in 0..building_height.min(ny) {
                        grid[idx(x, z, y)] = BUILDING_MAT_ID;
                    }
                }
            }
        }
    }

    // Receivers: evenly strided sample of walkable path cells (paper: eight
    // receiver viewpoints along the path network).
    let mut path_cells: Vec<(usize, usize)> = Vec::new();
    for x in 0..nx {
        for z in 0..nz {
            if vox.voxel_types[x][z][0] == VoxelType::Path {
                path_cells.push((x, z));
            }
        }
    }
    let n_receivers = opt_cfg.acoustics_receiver_count.max(1);
    if path_cells.is_empty() {
        return Err("acoustics: no path voxels to place receivers on".to_string());
    }
    let mut receivers: Vec<[usize; 3]> = Vec::with_capacity(n_receivers);
    for i in 0..n_receivers.min(path_cells.len()) {
        let j = i * path_cells.len() / n_receivers.min(path_cells.len());
        let (x, z) = path_cells[j.min(path_cells.len() - 1)];
        receivers.push([x, z, EAR_HEIGHT_VOXELS.min(ny - 1)]);
    }

    // Source: explicit config position, or a parcel-corner default (the
    // north-east corner inset by 10%, mirroring the paper's tree-belt figure).
    let world_to_grid = |wx: f64, wz: f64| -> (usize, usize) {
        let gx = (wx + half_w as f64).round().clamp(0.0, (nx - 1) as f64) as usize;
        let gz = (wz + half_h as f64).round().clamp(0.0, (nz - 1) as f64) as usize;
        (gx, gz)
    };
    let (sx, sz) = if opt_cfg.acoustics_source_x.is_finite()
        && opt_cfg.acoustics_source_z.is_finite()
    {
        world_to_grid(opt_cfg.acoustics_source_x, opt_cfg.acoustics_source_z)
    } else {
        (
            ((nx as f64) * 0.9) as usize,
            ((nz as f64) * 0.9) as usize,
        )
    };
    let source = [sx, sz, EAR_HEIGHT_VOXELS.min(ny - 1)];

    // Write the export: raw u8 grid + JSON metadata.
    let ac_dir = out_dir.join("acoustics");
    fs::create_dir_all(&ac_dir).map_err(|e| format!("acoustics: mkdir {}: {e}", ac_dir.display()))?;
    let grid_path = ac_dir.join("voxels.u8").to_string_lossy().into_owned();
    let meta_path = ac_dir.join("voxels_meta.json").to_string_lossy().into_owned();
    fs::write(&grid_path, &grid).map_err(|e| format!("acoustics: write {grid_path}: {e}"))?;

    let meta = serde_json::json!({
        "dims": [nx, nz, ny],
        "order": "xzy",
        "voxel_size_m": 1.0,
        "source": source,
        "receivers": receivers,
        "species_db": opt_cfg.species_db,
        "building_mat_id": BUILDING_MAT_ID,
    });
    fs::write(&meta_path, serde_json::to_string_pretty(&meta).unwrap())
        .map_err(|e| format!("acoustics: write {meta_path}: {e}"))?;

    // Run the Python diffusion solver and parse its one-line JSON result.
    let output = Command::new(&opt_cfg.acoustics_python)
        .args(["-m", "greenscapes.acoustics.simulate", "--grid", &grid_path, "--meta", &meta_path])
        .output()
        .map_err(|e| {
            format!(
                "acoustics: failed to launch `{} -m greenscapes.acoustics.simulate`: {e}",
                opt_cfg.acoustics_python
            )
        })?;
    if !output.status.success() {
        return Err(format!(
            "acoustics: solver exited with {}: {}",
            output.status,
            String::from_utf8_lossy(&output.stderr)
        ));
    }
    let stdout = String::from_utf8_lossy(&output.stdout);
    let last_line = stdout
        .lines()
        .rev()
        .find(|l| !l.trim().is_empty())
        .ok_or_else(|| "acoustics: solver produced no output".to_string())?;
    let result: Value = serde_json::from_str(last_line.trim())
        .map_err(|e| format!("acoustics: cannot parse solver output `{last_line}`: {e}"))?;
    result
        .get("mean_attenuation_db")
        .and_then(|v| v.as_f64())
        .ok_or_else(|| format!("acoustics: `mean_attenuation_db` missing in `{last_line}`"))
}
