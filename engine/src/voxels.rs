use crate::prelude::*;


#[derive(Copy, Clone, PartialEq)]
pub(crate) enum VoxelType {
    Air,
    Solid,
    Shadow,
    Top,
    Ground,
    Path,
    Special,
}


pub(crate) fn spawn_voxels_common(
    commands: &mut Commands,
    mesh_query: &mut Query<(Entity, &Mesh3d, &GlobalTransform, &Name, &MeshMaterial3d<StandardMaterial>, &mut Visibility)>,
    res_voxels: &mut ResVoxels,
    res_args: &mut ResArgs,
    meshes: &mut Assets<Mesh>,
    standard_materials: &mut Assets<StandardMaterial>,
    mut _res_parcel_buildings_paths_plants: ResMut<ResParcelBuildingsPathsPlants>,
    export_voxels_json: bool,
) {
    let voxel_size = VoxelSize::Size_1_0;

    // TODO: remove previous voxel mesh first

    // reset values
    res_voxels.grid_x_and_z = (res_args.max_width_or_height as f32 / voxel_size.as_f32()) as usize;
    res_voxels.voxel_types =
        vec![vec![vec![VoxelType::Air; res_voxels.grid_y]; res_voxels.grid_x_and_z]; res_voxels.grid_x_and_z];
    res_voxels.voxel_shadow_values =
        vec![vec![vec![0.0; res_voxels.grid_y]; res_voxels.grid_x_and_z]; res_voxels.grid_x_and_z];
    res_voxels.voxel_plant_types =
        vec![vec![vec![PlantType::None; res_voxels.grid_y]; res_voxels.grid_x_and_z]; res_voxels.grid_x_and_z];

        // reset values

        res_voxels.grid_x_and_z = (res_args.max_width_or_height as f32 / voxel_size.as_f32()) as usize;
        res_voxels.voxel_types = vec![vec![vec![VoxelType::Air; res_voxels.grid_y]; res_voxels.grid_x_and_z]; res_voxels.grid_x_and_z];
        res_voxels.voxel_shadow_values = vec![vec![vec![0.0; res_voxels.grid_y]; res_voxels.grid_x_and_z]; res_voxels.grid_x_and_z];
        res_voxels.voxel_plant_types = vec![vec![vec![PlantType::None; res_voxels.grid_y]; res_voxels.grid_x_and_z]; res_voxels.grid_x_and_z];

        // solid voxels

        for (_entity, mesh_handle, global_transform, name, _mesh_material, _visibility) in mesh_query.iter_mut() {
            // *visibility = Visibility::Hidden;
            if let Some(mesh) = meshes.get(mesh_handle) {
                if let Some(VertexAttributeValues::Float32x3(positions)) = mesh.attribute(Mesh::ATTRIBUTE_POSITION) {
                    for position in positions.iter() {
                        let local = Vec3::from(*position);
                        let world = global_transform.transform_point(local);
                        let x = ((world.x + (res_args.width / 2.0)) / voxel_size.as_f32()) as usize;
                        let y = ((world.y) / voxel_size.as_f32()) as usize;
                        let z = ((world.z + (res_args.height / 2.0)) / voxel_size.as_f32()) as usize;
                        // println!("pos: {x}, {z}, {y}");
                        if x < res_voxels.grid_x_and_z && z < res_voxels.grid_x_and_z && y < res_voxels.grid_y {
                            res_voxels.voxel_types[x][z][y] = VoxelType::Solid;
                            res_voxels.voxel_plant_types[x][z][y] = match name.as_str() {
                                s if s.contains("bigtree") => PlantType::Bigtree,
                                s if s.contains("smalltree") => PlantType::Smalltree,
                                s if s.contains("shrub") => PlantType::Shrub,
                                s if s.contains("groundcover") => PlantType::Groundcover,
                                s if s.contains("flower") => PlantType::Flower,

                                s if s.contains("smalltree_1_") => PlantType::smalltree_1,
                                s if s.contains("smalltree_5_") => PlantType::smalltree_5,
                                s if s.contains("smalltree_10") => PlantType::smalltree_10,
                                s if s.contains("smalltree_12") => PlantType::smalltree_12,
                                s if s.contains("smalltree_13") => PlantType::smalltree_13,
                                s if s.contains("smalltree_14") => PlantType::smalltree_14,
                                s if s.contains("smalltree_17") => PlantType::smalltree_17,
                                s if s.contains("smalltree_18") => PlantType::smalltree_18,
                                s if s.contains("smalltree_19") => PlantType::smalltree_19,
                                s if s.contains("smalltree_20") => PlantType::smalltree_20,
                                s if s.contains("smalltree_21") => PlantType::smalltree_21,
                                s if s.contains("smalltree_23") => PlantType::smalltree_23,
                                s if s.contains("smalltree_24") => PlantType::smalltree_24,
                                s if s.contains("smalltree_25") => PlantType::smalltree_25,
                                s if s.contains("smalltree_26") => PlantType::smalltree_26,
                                s if s.contains("smalltree_27") => PlantType::smalltree_27,
                                s if s.contains("smalltree_28") => PlantType::smalltree_28,
                                s if s.contains("smalltree_29") => PlantType::smalltree_29,
                                s if s.contains("smalltree_30") => PlantType::smalltree_30,
                                
                                _ => PlantType::Different,
                            };
                        }
                    }
                }

                // if let Some(aabb) = mesh.compute_aabb() {

                //     let aabb_center: Vec3 = aabb.center.into();
                //     let aabb_offsets = [
                //         Vec3::new(-aabb.half_extents.x, -aabb.half_extents.y, -aabb.half_extents.z),
                //         Vec3::new(-aabb.half_extents.x, -aabb.half_extents.y,  aabb.half_extents.z),
                //         Vec3::new(-aabb.half_extents.x,  aabb.half_extents.y, -aabb.half_extents.z),
                //         Vec3::new(-aabb.half_extents.x,  aabb.half_extents.y,  aabb.half_extents.z),
                //         Vec3::new( aabb.half_extents.x, -aabb.half_extents.y, -aabb.half_extents.z),
                //         Vec3::new( aabb.half_extents.x, -aabb.half_extents.y,  aabb.half_extents.z),
                //         Vec3::new( aabb.half_extents.x,  aabb.half_extents.y, -aabb.half_extents.z),
                //         Vec3::new( aabb.half_extents.x,  aabb.half_extents.y,  aabb.half_extents.z),
                //     ];

                //     let mut aabb_min = global_transform.transform_point(aabb_center + aabb_offsets[0]);
                //     let mut aabb_max = aabb_min;
                //     for aabb_offset in &aabb_offsets[1..] {
                //         let p = global_transform.transform_point(aabb_center + *aabb_offset);
                //         aabb_min = aabb_min.min(p);
                //         aabb_max = aabb_max.max(p);
                //     }

                //     let grid_min = Vec3::new((-(res_args.width / 2.0) / voxel_size.as_f32()), 0.0, (-(res_args.height / 2.0) / voxel_size.as_f32()));
                //     let grid_max = Vec3::new(((res_args.width / 2.0) / voxel_size.as_f32()), 50.0, ((res_args.height / 2.0) / voxel_size.as_f32()));
                    
                //     let start = aabb_min.floor().clamp(grid_min, grid_max);
                //     let end = aabb_max.ceil().clamp(grid_min, grid_max);

                //     // println!("-------------------");
                //     // println!("aabb: {:?}", aabb);
                //     // println!("aabb_min: {:?}", aabb_min);
                //     // println!("aabb_max: {:?}", aabb_max);
                //     // println!("-------------------");

                //     let mut x = start.x;
                //     while x <= end.x {
                //         let mut y = start.y;
                //         while y <= end.y {
                //             let mut z = start.z;
                //             while z <= end.z {

                //                 let x_idx = (x as f32 + res_args.width / 2.0) / voxel_size.as_f32();
                //                 let z_idx = (z as f32 + res_args.height / 2.0) / voxel_size.as_f32();
                //                 let y_idx = y as f32 / voxel_size.as_f32();

                //                 if x_idx > 0.0 && x_idx < res_voxels.grid_x_and_z as f32 &&
                //                     z_idx > 0.0 && z_idx < res_voxels.grid_x_and_z as f32 &&
                //                     y_idx > 0.0 && y_idx < 50.0 {
                //                         res_voxels.voxel_types[x_idx as usize][z_idx as usize][y_idx as usize] = VoxelType::Solid;
                //                     }
                                
                //                 z += voxel_size.as_f32();
                //             }
                //             y += voxel_size.as_f32();
                //         }
                //         x += voxel_size.as_f32();
                //     }
                // }
            }
        }

        // top voxels

        for x in 0..res_voxels.grid_x_and_z {
            // println!("top voxels row: {x}");
            for z in 0..res_voxels.grid_x_and_z {
                let mut found_top = false;
                for y in (0..res_voxels.grid_y).rev() { 
                    if res_voxels.voxel_types[x][z][y] == VoxelType::Solid {
                        if !found_top {
                            res_voxels.voxel_types[x][z][y] = VoxelType::Top;
                            found_top = true;
                        }
                    }
                }
            }
        }

        // shadow voxels
        
        let max_shadow_radius = res_voxels.grid_y;
        for x in 0..res_voxels.grid_x_and_z {
            // println!("shadow voxels row: {x}");
            for z in 0..res_voxels.grid_x_and_z {
                for y in (0..res_voxels.grid_y).rev() { 
                    if res_voxels.voxel_types[x][z][y] == VoxelType::Top {
                        'r: for r in 1..=max_shadow_radius {
                            if y < r { break 'r; }
                            for dx in -(r as isize)..=(r as isize) {
                                for dz in -(r as isize)..=(r as isize) {
                                    if dx.abs() + dz.abs() > r as isize { continue; } // affects pyramid shape
                                    let is_in_bounds = x as isize + dx >= 0 && 
                                        x as isize + dx < res_voxels.grid_x_and_z as isize && 
                                        z as isize + dz >= 0 && 
                                        z as isize + dz < res_voxels.grid_x_and_z as isize;
                                    if is_in_bounds {
                                        let x_shadow = (x as isize + dx) as usize;
                                        let z_shadow = (z as isize + dz) as usize;
                                        let y_shadow = y - r;
                                        res_voxels.voxel_types[x_shadow][z_shadow][y_shadow] = VoxelType::Shadow;
                                        let add_value = 1.0 / (r as f32 * 10.0 * voxel_size.as_f32());
                                        res_voxels.voxel_shadow_values[x_shadow][z_shadow][y_shadow] += add_value;
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }

        // ground voxels

        for x in 0..res_voxels.grid_x_and_z {
            for z in 0..res_voxels.grid_x_and_z {
                res_voxels.voxel_types[x][z][0] = VoxelType::Ground;
            }
        }

        // path voxels

        let mut n_path_voxels = 0;
        for path in _res_parcel_buildings_paths_plants.paths.iter() {
            let path_polygon_coords = path.iter().map(|&(y, x)| (x as f64, y as f64)).collect::<Vec<_>>();
            let path_polygon_linestring = LineString::from(path_polygon_coords);
            let path_polygon = geo::Polygon::new(path_polygon_linestring, vec![]);

            for x in 0..res_voxels.grid_x_and_z {
                for z in 0..res_voxels.grid_x_and_z {
                    let x_f64 = (x as f64 * voxel_size.as_f32() as f64) - (res_args.width / 2.0) as f64;
                    let z_f64 = (z as f64 * voxel_size.as_f32() as f64) - (res_args.height / 2.0) as f64;
                    let point = Point::new(x_f64, z_f64);

                    if path_polygon.contains(&point) && res_voxels.voxel_types[x][z][0] != VoxelType::Path{
                        res_voxels.voxel_types[x][z][0] = VoxelType::Path;
                        n_path_voxels += 1;
                    }
                }
            }
        }

        // shadow metric

        let n_columns = res_args.arg_voxel_shadow_metric_column_count as usize;
        let column_radius = res_args.arg_voxel_shadow_metric_column_radius as usize;
        let column_diameter = column_radius * 2 + 1;
        let mut rng = rand::rngs::StdRng::seed_from_u64(0);

        let mut column_base_center_candidates = Vec::new();
        for x in column_diameter..res_voxels.grid_x_and_z - column_diameter {
            for z in column_diameter..res_voxels.grid_x_and_z - column_diameter {
                // Only consider positions on path at ground level
                if res_voxels.voxel_types[x][z][0] == VoxelType::Path {
                    // Check if this path point is a "middle" by seeing if at least two neighbors are also Path
                    let mut neighbor_count = 0;
                    let neighbors = [
                        (x - 1, z),
                        (x + 1, z),
                        (x, z - 1),
                        (x, z + 1),
                    ];
                    for &(nx, nz) in neighbors.iter() {
                        if res_voxels.voxel_types[nx][nz][0] == VoxelType::Path {
                            neighbor_count += 1;
                        }
                    }
                    if neighbor_count >= 4 {
                        column_base_center_candidates.push((x, z, 0));
                    }
                }
            }
        }

        let mut column_base_centers: Vec<(usize, usize, usize)> = Vec::new();
        while !column_base_center_candidates.is_empty() && column_base_centers.len() < n_columns {
            // Pick a random point from remaining candidates
            let idx = rng.random_range(0..column_base_center_candidates.len());
            let candidate = column_base_center_candidates.swap_remove(idx);

            // Check distance to all already chosen samples
            let too_close = column_base_centers.iter().any(|&(x2, z2, _)| {
                let dx = candidate.0 as isize - x2 as isize;
                let dz = candidate.1 as isize - z2 as isize;
                (dx*dx + dz*dz) < column_diameter.pow(2) as isize
            });

            if !too_close {
                column_base_centers.push(candidate);
            }
        }

        let mut column_shadow_sums: Vec<_> = column_base_centers.iter().map(|_| 0.0f32).collect();
        for (i, &(x, z, _)) in column_base_centers.iter().enumerate() {
            // res_voxels.voxel_types[x][z][0] = VoxelType::Special;
            for dx in -(column_radius as isize)..=(column_radius as isize) {
                for dz in -(column_radius as isize)..=(column_radius as isize) {
                    let nx = (x as isize + dx) as usize;
                    let nz = (z as isize + dz) as usize;

                    // Make sure this is within grid bounds!
                    if nx < res_voxels.grid_x_and_z && nz < res_voxels.grid_x_and_z {
                        for ny in 0..50 {
                            // res_voxels.voxel_types[nx][nz][ny] = VoxelType::Special;
                            column_shadow_sums[i] += res_voxels.voxel_shadow_values[nx][nz][ny];
                        }
                    }
                }
            }
        }

        // for x in column_diameter..res_voxels.grid_x_and_z - column_diameter {
        //     for z in column_diameter..res_voxels.grid_x_and_z - column_diameter {
        //         if res_voxels.voxel_types[x][z][0] == VoxelType::Path {
        //             res_voxels.voxel_types[x][z][0] = VoxelType::Special;
        //             res_voxels.voxel_shadow_values[x][z][0] = 0.0;

        //             for y in 0..50 {
        //                 res_voxels.voxel_shadow_values[x][z][0] += res_voxels.voxel_shadow_values[x][z][y];
        //             }

        //             res_voxels.voxel_shadow_values[x][z][0] /= (n_path_voxels as f32 / 1000.0);
        //         }
        //     }
        // }

        // println!("column_shadow_sums: {:#?}", column_shadow_sums);
        let avg_column_shadow_sum = column_shadow_sums.iter().copied().sum::<f32>() / column_shadow_sums.len() as f32;
        println!("avg_column_shadow_sum: {:#?}", avg_column_shadow_sum);

        // spawn voxels

        const CUBE_VERTS: [[f32; 3]; 8] = [
            [0.0, 0.0, 0.0], // 0
            [1.0, 0.0, 0.0], // 1
            [1.0, 1.0, 0.0], // 2
            [0.0, 1.0, 0.0], // 3
            [0.0, 0.0, 1.0], // 4
            [1.0, 0.0, 1.0], // 5
            [1.0, 1.0, 1.0], // 6
            [0.0, 1.0, 1.0], // 7
        ];

        const CUBE_FACES: [[usize; 4]; 6] = [
            [0, 1, 2, 3], // back
            [4, 7, 6, 5], // front
            [0, 1, 5, 4], // bottom
            [2, 3, 7, 6], // top
            [0, 3, 7, 4], // left
            [1, 5, 6, 2], // right
        ];

        let offset = Vec3::new(res_args.width / 2.0, 0.0, res_args.height / 2.0);
        let mut positions = Vec::new();
        let mut normals = Vec::new();
        let mut colors = Vec::new();
        let mut indices = Vec::new();

        for (i, row) in res_voxels.voxel_types.iter().enumerate() {
            // println!("spawn voxels row: {i}");
            for (j, col) in row.iter().enumerate() {
                for (k, &voxel_type) in col.iter().enumerate() {

                    if voxel_type != VoxelType::Special {
                        // if voxel_type == VoxelType::Air { continue; } // show every voxel
                        // if voxel_type != VoxelType::Solid { continue; } // show only solid voxels
                        // if voxel_type != VoxelType::Ground { continue; } // show only ground voxels
                        // if voxel_type != VoxelType::Path { continue; } // show only path voxels
                        // if voxel_type != VoxelType::Ground && voxel_type != VoxelType::Path { continue; } // show only ground and path voxels
                        if voxel_type != VoxelType::Shadow && voxel_type != VoxelType::Top { continue; }
                    }

                    let voxel_size = voxel_size.as_f32();
                    let cube_origin = Vec3::new(i as f32 * voxel_size, k as f32 * voxel_size, j as f32 * voxel_size) - offset;
                    let shadow_value = res_voxels.voxel_shadow_values[i][j][k].clamp(0.0, 1.0);

                    let base_color = match voxel_type {
                        VoxelType::Air => [0.0, 0.0, 0.0, 1.0],
                        VoxelType::Solid => [0.0, 0.0, 1.0, 1.0],
                        VoxelType::Shadow => {
                            let value = (1.0 - shadow_value).clamp(0.0, 1.0);
                            [value, value, value, 0.05]
                        },
                        VoxelType::Top => [1.0, 0.0, 0.0, 0.05],
                        VoxelType::Ground => {
                            let value = (1.0 - shadow_value).clamp(0.0, 1.0);
                            [value, value, value, 1.0]
                        },
                        VoxelType::Path => {
                            let value = (1.0 - shadow_value).clamp(0.0, 1.0);
                            [value, value, (value + 0.5).clamp(0.0, 1.0), 1.0]
                            // [0.0, 0.0, 1.0, 1.0]
                        },
                        VoxelType::Special => {
                            let _value = (1.0 - shadow_value).clamp(0.0, 1.0);
                            // [(value + 0.5).clamp(0.0, 1.0), value, (value + 0.5).clamp(0.0, 1.0), 1.0]
                            [1.0, 0.0, 1.0, 1.0]
                        }
                    };

                    // let voxel_plant_type = res_voxels.voxel_plant_types[i][j][k];
                    // let base_color = match voxel_plant_type {
                    //     PlantType::None =>        [0.0, 0.0, 0.0, 0.0],
                    //     PlantType::Bigtree =>     [0.0, 1.0, 0.0, 0.0],
                    //     PlantType::Smalltree =>   [0.0, 1.0, 0.0, 0.0],
                    //     PlantType::Shrub =>       [0.0, 0.0, 1.0, 0.0],
                    //     PlantType::Groundcover => [1.0, 0.0, 0.0, 0.0],
                    //     PlantType::Flower =>      [1.0, 0.0, 0.0, 0.0],
                    // };

                    // For each face of cube:
                    for face in CUBE_FACES {
                        let face_normal = match face {
                            [0, 1, 2, 3] => [0.0, 0.0, -1.0],
                            [4, 7, 6, 5] => [0.0, 0.0, 1.0],
                            [0, 1, 5, 4] => [0.0, -1.0, 0.0],
                            [2, 3, 7, 6] => [0.0, 1.0, 0.0],
                            [0, 3, 7, 4] => [-1.0, 0.0, 0.0],
                            [1, 5, 6, 2] => [1.0, 0.0, 0.0],
                            _ => [0.0, 0.0, 0.0],
                        };

                        let start = positions.len() as u32;

                        for &idx in &face {
                            let v = CUBE_VERTS[idx];
                            positions.push([
                                cube_origin.x + v[0] * voxel_size,
                                cube_origin.y + v[1] * voxel_size,
                                cube_origin.z + v[2] * voxel_size,
                            ]);
                            normals.push(face_normal);
                            colors.push(base_color);
                        }

                        // Add face indices
                        indices.extend_from_slice(&[
                            start, start + 1, start + 2,
                            start, start + 2, start + 3,
                        ]);
                    }
                }
            }
        }

        let mut voxels_mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD);
        voxels_mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, VertexAttributeValues::from(positions));
        voxels_mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, VertexAttributeValues::from(normals));
        voxels_mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, VertexAttributeValues::from(colors));
        voxels_mesh.insert_indices(Indices::U32(indices));

        commands.spawn((
            Mesh3d(meshes.add(voxels_mesh)),
            MeshMaterial3d(standard_materials.add(StandardMaterial {
                alpha_mode: AlphaMode::Blend,
                double_sided: true,
                cull_mode: None,
                ..default()
            })),
            VoxelsMegaMesh,
        ));

        // export voxels
        if export_voxels_json {
            println!("Exporting voxels into voxels.json...");
            let json_numbers: Vec<Vec<Vec<u8>>> = res_voxels
                .voxel_types
                .iter()
                .zip(res_voxels.voxel_plant_types.iter())
                .map(|(slice_vox, slice_plants)| {
                    slice_vox
                        .iter()
                        .zip(slice_plants.iter())
                        .map(|(row_vox, row_plants)| {
                            row_vox
                                .iter()
                                .zip(row_plants.iter())
                                .map(|(v, p)| if *v == VoxelType::Solid { p.get_ordinal() as u8 } else { 0 })
                                .collect()
                        })
                        .collect()
                })
                .collect();

            let json_string = serde_json::to_string(&json_numbers).unwrap();
            let mut json_file = File::create("voxels.json").unwrap();
            let _ = json_file.write_all(json_string.as_bytes());
            println!("Exported voxels into voxels.json");
        }
}

pub(crate) fn spawn_voxels(
    mut commands: Commands,
    keyboard_input: Res<ButtonInput<KeyCode>>,
    mut mesh_query: Query<(Entity, &Mesh3d, &GlobalTransform, &Name, &MeshMaterial3d<StandardMaterial>, &mut Visibility)>,
    mut res_voxels: ResMut<ResVoxels>,
    mut res_args: ResMut<ResArgs>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut standard_materials: ResMut<Assets<StandardMaterial>>,
    mut _res_parcel_buildings_paths_plants: ResMut<ResParcelBuildingsPathsPlants>,
) {
    if keyboard_input.just_pressed(KeyCode::KeyV) {
        spawn_voxels_common(
            &mut commands,
            &mut mesh_query,
            &mut res_voxels,
            &mut res_args,
            &mut meshes,
            &mut standard_materials,
            _res_parcel_buildings_paths_plants,
            true,
        );
    }
}

pub(crate) fn spawn_voxels_once_when_loaded(
    mut commands: Commands,
    res_all_gltf_handles: Res<ResAllGltfHandles>,
    asset_server: Res<AssetServer>,
    mut mesh_query: Query<(Entity, &Mesh3d, &GlobalTransform, &Name, &MeshMaterial3d<StandardMaterial>, &mut Visibility)>,
    mut res_voxels: ResMut<ResVoxels>,
    mut res_args: ResMut<ResArgs>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut standard_materials: ResMut<Assets<StandardMaterial>>,
    mut _res_parcel_buildings_paths_plants: ResMut<ResParcelBuildingsPathsPlants>,
    mut did_run: Local<bool>,
) {
    if *did_run {
        return;
    }
    if res_args.arg_what_to_do != "visualize-save-voxels" {
        return;
    }
    let all_loaded = res_all_gltf_handles
        .all_gltf_handles
        .iter()
        .all(|h| asset_server.is_loaded(h));
    if !all_loaded {
        return;
    }

    spawn_voxels_common(
        &mut commands,
        &mut mesh_query,
        &mut res_voxels,
        &mut res_args,
        &mut meshes,
        &mut standard_materials,
        _res_parcel_buildings_paths_plants,
        false,
    );
    *did_run = true;
}


pub(crate) fn voxelize_plants_solid_top_only(
    for_voxels: &mut ForVoxelsSystemParams,
    res_args: &ResArgs,
    children_q: &Query<&Children>,
    plant_roots: &[Entity],
) {
    let voxel_size = VoxelSize::Size_1_0;

    // Reset voxel grids.
    for_voxels.res_voxels.grid_x_and_z =
        (res_args.max_width_or_height as f32 / voxel_size.as_f32()) as usize;
    for_voxels.res_voxels.voxel_types = vec![
        vec![vec![VoxelType::Air; for_voxels.res_voxels.grid_y]; for_voxels.res_voxels.grid_x_and_z];
        for_voxels.res_voxels.grid_x_and_z
    ];

    // Solid voxels (AABB fill). Note: existing code path is tuned for voxel_size=1.0.
    // Only voxelize meshes that belong to plant roots (to avoid counting the ground plane, etc.).
    use std::collections::HashSet;
    let mut plant_entities: HashSet<Entity> = HashSet::new();
    let mut stack: Vec<Entity> = plant_roots.to_vec();
    while let Some(e) = stack.pop() {
        if !plant_entities.insert(e) {
            continue;
        }
        if let Ok(children) = children_q.get(e) {
            for c in children.iter() {
                stack.push(c);
            }
        }
    }

    for (entity, mesh_handle, global_transform, _name, _mesh_material) in for_voxels.mesh_query.iter() {
        if !plant_entities.contains(&entity) {
            continue;
        }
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
                let grid_max = IVec3::new((res_args.width / 2.0) as i32, 50, (res_args.height / 2.0) as i32);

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
}
