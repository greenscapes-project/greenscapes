use crate::prelude::*;


#[derive(Component)]
pub(crate) struct BiomassHeatmapMesh;

pub(crate) fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

pub(crate) fn lerp_rgb(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [lerp(a[0], b[0], t), lerp(a[1], b[1], t), lerp(a[2], b[2], t)]
}

pub(crate) fn sample_colormap_stops(t: f32, stops: &[(f32, [f32; 3])]) -> [f32; 3] {
    let t = t.clamp(0.0, 1.0);
    if stops.is_empty() {
        return [0.0, 0.0, 0.0];
    }
    if t <= stops[0].0 {
        return stops[0].1;
    }
    for w in stops.windows(2) {
        let (t0, c0) = w[0];
        let (t1, c1) = w[1];
        if t <= t1 {
            let u = if (t1 - t0).abs() > 1e-9 { (t - t0) / (t1 - t0) } else { 0.0 };
            return lerp_rgb(c0, c1, u.clamp(0.0, 1.0));
        }
    }
    stops[stops.len() - 1].1
}

pub(crate) fn viridis_colormap_rgba(t: f32, alpha: f32) -> [f32; 4] {
    // Approximation of matplotlib "viridis": purple/blue -> green -> yellow.
    // Used for biomass overlay.
    const STOPS: &[(f32, [f32; 3])] = &[
        (0.00, [0.267, 0.005, 0.329]),
        (0.25, [0.230, 0.322, 0.545]),
        (0.50, [0.128, 0.566, 0.551]),
        (0.75, [0.369, 0.788, 0.383]),
        (1.00, [0.993, 0.906, 0.144]),
    ];
    let [r, g, b] = sample_colormap_stops(t, STOPS);
    [r, g, b, alpha.clamp(0.0, 1.0)]
}

pub(crate) fn plasma_colormap_rgba(t: f32, alpha: f32) -> [f32; 4] {
    // Approximation of matplotlib "plasma": dark purple -> magenta -> orange -> yellow.
    // Used for shadow overlay.
    const STOPS: &[(f32, [f32; 3])] = &[
        (0.00, [0.050, 0.030, 0.527]),
        (0.25, [0.494, 0.012, 0.657]),
        (0.50, [0.798, 0.280, 0.470]),
        (0.75, [0.973, 0.586, 0.252]),
        (1.00, [0.940, 0.975, 0.131]),
    ];
    let [r, g, b] = sample_colormap_stops(t, STOPS);
    [r, g, b, alpha.clamp(0.0, 1.0)]
}

#[derive(Component)]
pub(crate) struct ShadowHeatmapMesh;

pub(crate) fn darken_scene_for_shadow_heatmap_once_when_loaded(
    res_args: Res<ResArgs>,
    res_all_gltf_handles: Res<ResAllGltfHandles>,
    asset_server: Res<AssetServer>,
    mut standard_materials: ResMut<Assets<StandardMaterial>>,
    mesh_material_query: Query<&MeshMaterial3d<StandardMaterial>, Without<ShadowHeatmapMesh>>,
    mut did_run: Local<bool>,
) {
    if *did_run {
        return;
    }
    if res_args.arg_what_to_do != "visualize-shadow-heatmap"
        && res_args.arg_what_to_do != "visualize-save-shadow-heatmap"
    {
        return;
    }
    let all_loaded = res_all_gltf_handles
        .all_gltf_handles
        .iter()
        .all(|h| asset_server.is_loaded(h));
    if !all_loaded {
        return;
    }

    // Force the entire scene (except the heatmap overlay mesh) to render as dark/unlit.
    // This ensures "everything other than path" reads as dark grey/black.
    // Slightly lighter than ClearColor so parcel edges are visible.
    let dark = Color::srgb(0.12, 0.12, 0.12);
    for mat in mesh_material_query.iter() {
        if let Some(m) = standard_materials.get_mut(&mat.0) {
            m.base_color = dark;
            m.base_color_texture = None;
            m.emissive = LinearRgba::BLACK;
            m.unlit = true;
            m.alpha_mode = AlphaMode::Opaque;
        }
    }

    *did_run = true;
}


pub(crate) fn spawn_biomass_heatmap_once_when_loaded(
    mut commands: Commands,
    res_all_gltf_handles: Res<ResAllGltfHandles>,
    asset_server: Res<AssetServer>,
    res_args: Res<ResArgs>,
    children_q: Query<&Children>,
    plants_q: Query<Entity, With<PlantInstance>>,
    mut standard_materials: ResMut<Assets<StandardMaterial>>,
    mut for_voxels: ForVoxelsSystemParams,
    mut did_run: Local<bool>,
) {
    let voxel_size = VoxelSize::Size_1_0;
    
    if *did_run {
        return;
    }
    if res_args.arg_what_to_do != "visualize-biomass-heatmap"
        && res_args.arg_what_to_do != "visualize-save-biomass-heatmap"
    {
        return;
    }

    let all_loaded = res_all_gltf_handles
        .all_gltf_handles
        .iter()
        .all(|h| asset_server.is_loaded(h));
    if !all_loaded {
        return;
    }

    // Assets being loaded is not enough: the plant SceneRoots instantiate
    // their child meshes a few frames later, and voxelizing before that
    // yields an all-zero (uniformly purple) heatmap. Wait until every plant
    // root has children.
    let plant_roots: Vec<Entity> = plants_q.iter().collect();
    let scenes_ready = !plant_roots.is_empty()
        && plant_roots
            .iter()
            .all(|e| children_q.get(*e).map(|c| !c.is_empty()).unwrap_or(false));
    if !scenes_ready {
        return;
    }

    // Compute plant-only occupied voxels (Solid/Top) using the same AABB fill as the optimizer.
    voxelize_plants_solid_top_only(&mut for_voxels, &res_args, &children_q, &plant_roots);

    // Copy parcel polygon out of the SystemParam to avoid borrowing conflicts later
    // when we need mutable access to `for_voxels.meshes`.
    let parcel = for_voxels.res_parcel_buildings_paths_plants.parcel.clone();

    let n = for_voxels.res_voxels.grid_x_and_z.max(1);
    // Higher resolution so paths look smooth. Keep a cap for performance.
    let heat_res: usize = n.min(1024).max(64);
    let mut heat_sum: Vec<f64> = vec![0.0; heat_res * heat_res];
    let mut heat_cnt: Vec<u32> = vec![0; heat_res * heat_res];

    let voxel_size = voxel_size.as_f32() as f64;
    let voxel_vol = voxel_size * voxel_size * voxel_size;
    let y_max = 50usize.min(for_voxels.res_voxels.grid_y.saturating_sub(1));

    for x in 0..n {
        for z in 0..n {
            let mut col_occ = 0u32;
            for y in 0..=y_max {
                match for_voxels.res_voxels.voxel_types[x][z][y] {
                    VoxelType::Solid | VoxelType::Top => col_occ += 1,
                    _ => {}
                }
            }
            if col_occ == 0 {
                continue;
            }
            let hx = (x * heat_res) / n;
            let hz = (z * heat_res) / n;
            let idx = hz * heat_res + hx;
            heat_sum[idx] += (col_occ as f64) * voxel_vol;
            heat_cnt[idx] += 1;
        }
    }

    // Convert sums to averages per aggregated cell.
    let mut heat: Vec<f32> = vec![0.0; heat_res * heat_res];
    for i in 0..heat.len() {
        if heat_cnt[i] > 0 {
            heat[i] = (heat_sum[i] / (heat_cnt[i] as f64)) as f32;
        }
    }

    // Simple 3x3 box blur for smoother visuals.
    let mut blurred = heat.clone();
    for z in 0..heat_res {
        for x in 0..heat_res {
            let mut acc = 0.0f32;
            let mut k = 0.0f32;
            for dz in -1i32..=1 {
                for dx in -1i32..=1 {
                    let nx = x as i32 + dx;
                    let nz = z as i32 + dz;
                    if nx >= 0 && nz >= 0 && (nx as usize) < heat_res && (nz as usize) < heat_res {
                        acc += heat[nz as usize * heat_res + nx as usize];
                        k += 1.0;
                    }
                }
            }
            blurred[z * heat_res + x] = if k > 0.0 { acc / k } else { heat[z * heat_res + x] };
        }
    }
    heat = blurred;

    let max_v = heat.iter().copied().fold(0.0_f32, |a, b| a.max(b));

    // Build a colored heatmap mesh (vertex colors) slightly above ground.
    // The voxel grid is SQUARE: `grid_x_and_z` cells of `voxel_size` on both
    // axes, anchored at the parcel's min corner (-w/2, -h/2) and spanning
    // `max_width_or_height` meters (see voxels.rs). Mapping indices onto the
    // rectangular w x h extent instead compresses the shorter axis and draws
    // the heatmap skewed against the parcel.
    let w = res_args.width;
    let h = res_args.height;
    let m = res_args.max_width_or_height;
    let y = 0.05_f32;

    let mut positions: Vec<[f32; 3]> = Vec::with_capacity((heat_res + 1) * (heat_res + 1));
    let mut normals: Vec<[f32; 3]> = Vec::with_capacity((heat_res + 1) * (heat_res + 1));
    let mut colors: Vec<[f32; 4]> = Vec::with_capacity((heat_res + 1) * (heat_res + 1));
    let mut indices: Vec<u32> = Vec::with_capacity(heat_res * heat_res * 6);

    let overlay_alpha = 0.75_f32;

    for j in 0..=heat_res {
        for i in 0..=heat_res {
            let xw = (i as f32 / heat_res as f32) * m - (w / 2.0);
            let zw = (j as f32 / heat_res as f32) * m - (h / 2.0);
            positions.push([xw, y, zw]);
            normals.push([0.0, 1.0, 0.0]);

            let cx = i.min(heat_res.saturating_sub(1));
            let cz = j.min(heat_res.saturating_sub(1));
            let v = heat[cz * heat_res + cx];
            let t = if max_v > 1e-9 { (v / max_v).clamp(0.0, 1.0) } else { 0.0 };

            // Mask outside the parcel polygon (use cell center to avoid jagged edges).
            let cell_x = ((cx as f32 + 0.5) / heat_res as f32) * m - (w / 2.0);
            let cell_z = ((cz as f32 + 0.5) / heat_res as f32) * m - (h / 2.0);
            let inside = point_in_polygon_zx(cell_x, cell_z, &parcel);
            let a = if inside { overlay_alpha } else { 0.0 };

            colors.push(viridis_colormap_rgba(t, a));
        }
    }

    let row = heat_res + 1;
    for j in 0..heat_res {
        for i in 0..heat_res {
            let a = (j * row + i) as u32;
            let b = (j * row + i + 1) as u32;
            let c = ((j + 1) * row + i) as u32;
            let d = ((j + 1) * row + i + 1) as u32;
            indices.extend_from_slice(&[a, c, b, b, c, d]);
        }
    }

    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD);
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, VertexAttributeValues::from(positions));
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, VertexAttributeValues::from(normals));
    mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, VertexAttributeValues::from(colors));
    mesh.insert_indices(Indices::U32(indices));

    commands.spawn((
        Mesh3d(for_voxels.meshes.add(mesh)),
        MeshMaterial3d(standard_materials.add(StandardMaterial {
            base_color: Color::WHITE,
            alpha_mode: AlphaMode::Blend,
            unlit: true,
            double_sided: true,
            cull_mode: None,
            ..default()
        })),
        BiomassHeatmapMesh,
    ));

    // Heatmap modes should show only the park + heatmap (no plants rendered).
    // We still spawn plants to reuse existing voxelization, then remove them.
    for e in plant_roots {
        commands.entity(e).despawn();
    }

    *did_run = true;
}

pub(crate) fn spawn_shadow_heatmap_once_when_loaded(
    mut commands: Commands,
    res_all_gltf_handles: Res<ResAllGltfHandles>,
    asset_server: Res<AssetServer>,
    res_args: Res<ResArgs>,
    children_q: Query<&Children>,
    plants_q: Query<Entity, With<PlantInstance>>,
    mut standard_materials: ResMut<Assets<StandardMaterial>>,
    mut for_voxels: ForVoxelsSystemParams,
    mut did_run: Local<bool>,
) {
    if *did_run {
        return;
    }
    if res_args.arg_what_to_do != "visualize-shadow-heatmap"
        && res_args.arg_what_to_do != "visualize-save-shadow-heatmap"
    {
        return;
    }

    let all_loaded = res_all_gltf_handles
        .all_gltf_handles
        .iter()
        .all(|h| asset_server.is_loaded(h));
    if !all_loaded {
        return;
    }

    // Wait for the plant scene instances (not just their assets) — see the
    // matching guard in the biomass spawner.
    let plant_roots: Vec<Entity> = plants_q.iter().collect();
    let scenes_ready = !plant_roots.is_empty()
        && plant_roots
            .iter()
            .all(|e| children_q.get(*e).map(|c| !c.is_empty()).unwrap_or(false));
    if !scenes_ready {
        return;
    }

    // Reuse the same voxel shadow computation used by the optimizer loop.
    // This populates:
    // - voxel_types (Solid/Top/Shadow/Ground/Path)
    // - voxel_shadow_values (shadow intensity per voxel)
    let _ = compute_voxel_metrics_for_scene(
        1,
        1,
        &mut for_voxels,
        &res_args,
        &children_q,
        &plant_roots,
    );

    let n = for_voxels.res_voxels.grid_x_and_z.max(1);
    let heat_res: usize = n.min(256).max(8);

    // Aggregate per-(x,z) path shadow into a lower-res grid.
    // For each path cell, value = sum of shadow values along y in [0..50].
    let mut sum: Vec<f64> = vec![0.0; heat_res * heat_res];
    let mut cnt: Vec<u32> = vec![0; heat_res * heat_res];
    let mut has_path: Vec<bool> = vec![false; heat_res * heat_res];

    let y_max = 50usize.min(for_voxels.res_voxels.grid_y.saturating_sub(1));
    for x in 0..n {
        for z in 0..n {
            if for_voxels.res_voxels.voxel_types[x][z][0] != VoxelType::Path {
                continue;
            }
            let mut col_sum = 0.0f64;
            for y in 0..=y_max {
                col_sum += for_voxels.res_voxels.voxel_shadow_values[x][z][y] as f64;
            }
            let hx = (x * heat_res) / n;
            let hz = (z * heat_res) / n;
            let idx = hz * heat_res + hx;
            sum[idx] += col_sum;
            cnt[idx] += 1;
            has_path[idx] = true;
        }
    }

    let mut heat: Vec<f32> = vec![0.0; heat_res * heat_res];
    for i in 0..heat.len() {
        if cnt[i] > 0 {
            heat[i] = (sum[i] / (cnt[i] as f64)) as f32;
        }
    }

    // Blur only over cells that have any path contribution, to keep edges tighter.
    let mut blurred = heat.clone();
    for z in 0..heat_res {
        for x in 0..heat_res {
            let idx0 = z * heat_res + x;
            if !has_path[idx0] {
                continue;
            }
            let mut acc = 0.0f32;
            let mut k = 0.0f32;
            for dz in -1i32..=1 {
                for dx in -1i32..=1 {
                    let nx = x as i32 + dx;
                    let nz = z as i32 + dz;
                    if nx >= 0 && nz >= 0 && (nx as usize) < heat_res && (nz as usize) < heat_res {
                        let idx = nz as usize * heat_res + nx as usize;
                        if has_path[idx] {
                            acc += heat[idx];
                            k += 1.0;
                        }
                    }
                }
            }
            blurred[idx0] = if k > 0.0 { acc / k } else { heat[idx0] };
        }
    }
    heat = blurred;

    let max_v = heat.iter().copied().fold(0.0_f32, |a, b| a.max(b));

    // Build overlay mesh (vertex colors), slightly above ground. Same square
    // grid-extent mapping as the biomass overlay: `max_width_or_height`
    // meters per axis anchored at (-w/2, -h/2), NOT w x h (see voxels.rs).
    let w = res_args.width;
    let h = res_args.height;
    let m = res_args.max_width_or_height;
    let y = 0.06_f32;
    let overlay_alpha = 0.85_f32;

    // Build per-cell quads with unique vertices so the heatmap is strictly on paths
    // (no shared-vertex interpolation bleeding into non-path cells).
    let mut positions: Vec<[f32; 3]> = Vec::with_capacity(heat_res * heat_res * 4);
    let mut normals: Vec<[f32; 3]> = Vec::with_capacity(heat_res * heat_res * 4);
    let mut colors: Vec<[f32; 4]> = Vec::with_capacity(heat_res * heat_res * 4);
    let mut indices: Vec<u32> = Vec::with_capacity(heat_res * heat_res * 6);

    for j in 0..heat_res {
        for i in 0..heat_res {
            let idx_cell = j * heat_res + i;
            if !has_path[idx_cell] {
                continue;
            }
            let v = heat[idx_cell];
            let t = if max_v > 1e-9 { (v / max_v).clamp(0.0, 1.0) } else { 0.0 };
            let col = plasma_colormap_rgba(t, overlay_alpha);

            let x0 = (i as f32 / heat_res as f32) * m - (w / 2.0);
            let x1 = ((i + 1) as f32 / heat_res as f32) * m - (w / 2.0);
            let z0 = (j as f32 / heat_res as f32) * m - (h / 2.0);
            let z1 = ((j + 1) as f32 / heat_res as f32) * m - (h / 2.0);

            let base = positions.len() as u32;
            positions.extend_from_slice(&[[x0, y, z0], [x1, y, z0], [x0, y, z1], [x1, y, z1]]);
            normals.extend_from_slice(&[[0.0, 1.0, 0.0]; 4]);
            colors.extend_from_slice(&[col, col, col, col]);
            indices.extend_from_slice(&[base, base + 2, base + 1, base + 1, base + 2, base + 3]);
        }
    }

    let mut mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD,
    );
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, VertexAttributeValues::from(positions));
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, VertexAttributeValues::from(normals));
    mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, VertexAttributeValues::from(colors));
    mesh.insert_indices(Indices::U32(indices));

    commands.spawn((
        Mesh3d(for_voxels.meshes.add(mesh)),
        MeshMaterial3d(standard_materials.add(StandardMaterial {
            base_color: Color::WHITE,
            alpha_mode: AlphaMode::Blend,
            unlit: true,
            double_sided: true,
            cull_mode: None,
            ..default()
        })),
        ShadowHeatmapMesh,
    ));

    // Heatmap modes should show only the park + heatmap (no plants rendered).
    for e in plant_roots {
        commands.entity(e).despawn();
    }

    *did_run = true;
}
