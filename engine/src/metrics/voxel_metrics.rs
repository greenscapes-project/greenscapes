use crate::prelude::*;


#[derive(Clone, Copy, Debug)]
pub(crate) struct VoxelMetrics {
    pub(crate) avg_column_shadow_sum: f64,
    pub(crate) biomass: f64,
}

pub(crate) fn compute_voxel_metrics_for_scene(
    step_i: usize,
    step_total: usize,
    for_voxels: &mut ForVoxelsSystemParams,
    res_args: &ResArgs,
    children_q: &Query<&Children>,
    plant_roots: &[Entity],
) -> VoxelMetrics {
    let voxel_size = VoxelSize::Size_1_0;

    // Reset voxel grids.
    for_voxels.res_voxels.grid_x_and_z =
        (res_args.max_width_or_height as f32 / voxel_size.as_f32()) as usize;
    for_voxels.res_voxels.voxel_types = vec![
        vec![vec![VoxelType::Air; for_voxels.res_voxels.grid_y]; for_voxels.res_voxels.grid_x_and_z];
        for_voxels.res_voxels.grid_x_and_z
    ];
    for_voxels.res_voxels.voxel_shadow_values = vec![
        vec![vec![0.0; for_voxels.res_voxels.grid_y]; for_voxels.res_voxels.grid_x_and_z];
        for_voxels.res_voxels.grid_x_and_z
    ];
    for_voxels.res_voxels.voxel_plant_types = vec![
        vec![vec![PlantType::None; for_voxels.res_voxels.grid_y]; for_voxels.res_voxels.grid_x_and_z];
        for_voxels.res_voxels.grid_x_and_z
    ];
    for_voxels.res_voxels.voxel_mat_ids = vec![
        vec![vec![0u8; for_voxels.res_voxels.grid_y]; for_voxels.res_voxels.grid_x_and_z];
        for_voxels.res_voxels.grid_x_and_z
    ];

    // Per-species metric coefficients (paper Eq. 1): mat_id -> (k_shade, k_bio).
    // Instances without attributes (or without a species database) fall back to
    // the identity coefficients, which reproduces the unweighted metrics.
    let coeffs_for_mat: HashMap<u8, (f32, f32)> = for_voxels
        .species_db
        .as_ref()
        .map(|db| {
            db.species
                .iter()
                .map(|s| (s.mat_id, (s.mu[3] as f32, s.mu[4] as f32)))
                .collect()
        })
        .unwrap_or_default();
    let k_for_mat = |mat: u8| -> (f32, f32) { coeffs_for_mat.get(&mat).copied().unwrap_or((1.0, 1.0)) };

    // Solid voxels (AABB fill). Note: existing code path is tuned for voxel_size=1.0.
    // Only voxelize meshes that belong to plant roots (to avoid counting the ground plane, etc.),
    // and remember which root each mesh belongs to so voxels carry the species material id.
    let mut entity_to_root: HashMap<Entity, Entity> = HashMap::new();
    let mut stack: Vec<(Entity, Entity)> = plant_roots.iter().map(|&r| (r, r)).collect();
    while let Some((e, root)) = stack.pop() {
        if entity_to_root.insert(e, root).is_some() {
            continue;
        }
        if let Ok(children) = children_q.get(e) {
            for c in children.iter() {
                stack.push((c, root));
            }
        }
    }

    for (entity, mesh_handle, global_transform, _name, _mesh_material) in for_voxels.mesh_query.iter() {
        let Some(&root) = entity_to_root.get(&entity) else {
            continue;
        };
        let mat_id = for_voxels
            .plant_attrs_query
            .get(root)
            .map(|a| a.mat_id)
            .unwrap_or(0);
        if let Some(mesh) = for_voxels.meshes.get(mesh_handle) {
            if let Some(aabb) = mesh.compute_aabb() {
                let aabb_center: Vec3 = aabb.center.into();
                let aabb_offsets = [
                    Vec3::new(-aabb.half_extents.x, -aabb.half_extents.y, -aabb.half_extents.z),
                    Vec3::new(-aabb.half_extents.x, -aabb.half_extents.y, aabb.half_extents.z),
                    Vec3::new(-aabb.half_extents.x, aabb.half_extents.y, -aabb.half_extents.z),
                    Vec3::new(-aabb.half_extents.x, aabb.half_extents.y, aabb.half_extents.z),
                    Vec3::new(aabb.half_extents.x, -aabb.half_extents.y, -aabb.half_extents.z),
                    Vec3::new(aabb.half_extents.x, -aabb.half_extents.y, aabb.half_extents.z),
                    Vec3::new(aabb.half_extents.x, aabb.half_extents.y, -aabb.half_extents.z),
                    Vec3::new(aabb.half_extents.x, aabb.half_extents.y, aabb.half_extents.z),
                ];

                let mut aabb_min = global_transform.transform_point(aabb_center + aabb_offsets[0]);
                let mut aabb_max = aabb_min;
                for aabb_offset in &aabb_offsets[1..] {
                    let p = global_transform.transform_point(aabb_center + *aabb_offset);
                    aabb_min = aabb_min.min(p);
                    aabb_max = aabb_max.max(p);
                }

                let grid_min = IVec3::new(
                    -(res_args.width / 2.0) as i32,
                    0,
                    -(res_args.height / 2.0) as i32,
                );
                let grid_max = IVec3::new(
                    (res_args.width / 2.0) as i32,
                    50,
                    (res_args.height / 2.0) as i32,
                );

                let start = aabb_min.floor().as_ivec3().clamp(grid_min, grid_max);
                let end = aabb_max.ceil().as_ivec3().clamp(grid_min, grid_max);

                for x in start.x..=end.x {
                    for y in start.y..=end.y {
                        for z in start.z..=end.z {
                            let gx = (x as f32 + res_args.width / 2.0) as usize;
                            let gz = (z as f32 + res_args.height / 2.0) as usize;
                            let gy = y as usize;
                            if gx < for_voxels.res_voxels.grid_x_and_z
                                && gz < for_voxels.res_voxels.grid_x_and_z
                                && gy < for_voxels.res_voxels.grid_y
                            {
                                for_voxels.res_voxels.voxel_types[gx][gz][gy] = VoxelType::Solid;
                                for_voxels.res_voxels.voxel_mat_ids[gx][gz][gy] = mat_id;
                            }
                        }
                    }
                }
            }
        }
    }

    // Top voxels.
    for x in 0..for_voxels.res_voxels.grid_x_and_z {
        for z in 0..for_voxels.res_voxels.grid_x_and_z {
            let mut found_top = false;
            for y in (0..for_voxels.res_voxels.grid_y).rev() {
                if for_voxels.res_voxels.voxel_types[x][z][y] == VoxelType::Solid && !found_top {
                    for_voxels.res_voxels.voxel_types[x][z][y] = VoxelType::Top;
                    found_top = true;
                }
            }
        }
    }

    // Biomass: summed occupied volume (Solid/Top voxels only), weighted by the
    // per-species biomass coefficient k_bio (identity when unset), following
    // the allometric volume-to-biomass mapping of the paper (Eq. 1).
    let voxel_size = voxel_size.as_f32() as f64;
    let voxel_vol = voxel_size * voxel_size * voxel_size;
    let mut biomass = 0.0_f64;
    for x in 0..for_voxels.res_voxels.grid_x_and_z {
        for z in 0..for_voxels.res_voxels.grid_x_and_z {
            for y in 0..for_voxels.res_voxels.grid_y {
                match for_voxels.res_voxels.voxel_types[x][z][y] {
                    VoxelType::Solid | VoxelType::Top => {
                        let (_k_shade, k_bio) =
                            k_for_mat(for_voxels.res_voxels.voxel_mat_ids[x][z][y]);
                        biomass += voxel_vol * k_bio as f64;
                    }
                    _ => {}
                }
            }
        }
    }

    // Shadow voxels + shadow values.
    let max_shadow_radius = for_voxels.res_voxels.grid_y;
    for x in 0..for_voxels.res_voxels.grid_x_and_z {
        for z in 0..for_voxels.res_voxels.grid_x_and_z {
            for y in (0..for_voxels.res_voxels.grid_y).rev() {
                if for_voxels.res_voxels.voxel_types[x][z][y] == VoxelType::Top {
                    // Shadow strength scales with the casting species' k_shade
                    // coefficient (paper Eq. 1); identity when unset.
                    let (k_shade, _k_bio) =
                        k_for_mat(for_voxels.res_voxels.voxel_mat_ids[x][z][y]);
                    'r: for r in 1..=max_shadow_radius {
                        if y < r {
                            break 'r;
                        }
                        for dx in -(r as isize)..=(r as isize) {
                            for dz in -(r as isize)..=(r as isize) {
                                if dx.abs() + dz.abs() > r as isize {
                                    continue;
                                }
                                let is_in_bounds = x as isize + dx >= 0
                                    && x as isize + dx < for_voxels.res_voxels.grid_x_and_z as isize
                                    && z as isize + dz >= 0
                                    && z as isize + dz < for_voxels.res_voxels.grid_x_and_z as isize;
                                if !is_in_bounds {
                                    continue;
                                }
                                let x_shadow = (x as isize + dx) as usize;
                                let z_shadow = (z as isize + dz) as usize;
                                let y_shadow = y - r;
                                for_voxels.res_voxels.voxel_types[x_shadow][z_shadow][y_shadow] =
                                    VoxelType::Shadow;
                                let add_value = k_shade
                                    / (r as f32 * 10.0 * voxel_size as f32);
                                for_voxels.res_voxels.voxel_shadow_values[x_shadow][z_shadow][y_shadow] +=
                                    add_value;
                            }
                        }
                    }
                }
            }
        }
    }

    // Ground voxels.
    for x in 0..for_voxels.res_voxels.grid_x_and_z {
        for z in 0..for_voxels.res_voxels.grid_x_and_z {
            for_voxels.res_voxels.voxel_types[x][z][0] = VoxelType::Ground;
        }
    }

    // Path voxels.
    for path in for_voxels.res_parcel_buildings_paths_plants.paths.iter() {
        let path_polygon_coords = path
            .iter()
            .map(|&(y, x)| (x as f64, y as f64))
            .collect::<Vec<_>>();
        let path_polygon_linestring = LineString::from(path_polygon_coords);
        let path_polygon = geo::Polygon::new(path_polygon_linestring, vec![]);

        for x in 0..for_voxels.res_voxels.grid_x_and_z {
            for z in 0..for_voxels.res_voxels.grid_x_and_z {
                let x_f64 = (x as f64 * voxel_size as f64)
                    - (res_args.width / 2.0) as f64;
                let z_f64 = (z as f64 * voxel_size as f64)
                    - (res_args.height / 2.0) as f64;
                let point = Point::new(x_f64, z_f64);

                if path_polygon.contains(&point)
                    && for_voxels.res_voxels.voxel_types[x][z][0] != VoxelType::Path
                {
                    for_voxels.res_voxels.voxel_types[x][z][0] = VoxelType::Path;
                }
            }
        }
    }

    // Shadow metric: mean integrated-shadow column over ALL Path cells.
    // For each (x, z) where voxel_types[x][z][0] == Path, sum voxel_shadow_values[x][z][y] over
    // y = 0..min(50, grid_y) to get that path location's total accumulated shadow; then average
    // across every path cell. Replaces the legacy N-column sampling (CLI args 8/9), which made
    // the metric depend on two fixed RNG-sampled spots and varied wildly across initializations.
    // Field name `avg_column_shadow_sum` is kept for output-schema compatibility but it now means
    // "mean per-path-cell shadow column," not "mean of N sampled columns."
    let grid_size = for_voxels.res_voxels.grid_x_and_z;
    let height_cap = 50.min(for_voxels.res_voxels.grid_y);
    let mut path_total_shadow: f64 = 0.0;
    let mut path_cell_count: usize = 0;
    for x in 0..grid_size {
        for z in 0..grid_size {
            if for_voxels.res_voxels.voxel_types[x][z][0] != VoxelType::Path {
                continue;
            }
            let mut col_sum: f32 = 0.0;
            for y in 0..height_cap {
                col_sum += for_voxels.res_voxels.voxel_shadow_values[x][z][y];
            }
            path_total_shadow += col_sum as f64;
            path_cell_count += 1;
        }
    }

    if path_cell_count == 0 {
        warn!(
            "[step {:03}/{:03}] [voxels] No Path voxels found; using avg_column_shadow_sum=0.0",
            step_i, step_total
        );
        return VoxelMetrics { avg_column_shadow_sum: 0.0, biomass };
    }

    let avg_column_shadow_sum = path_total_shadow / (path_cell_count as f64);
    VoxelMetrics { avg_column_shadow_sum, biomass }
}

