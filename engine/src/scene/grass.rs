use crate::prelude::*;


pub(crate) fn spawn_grass_mega_mesh(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    asset_server: Res<AssetServer>,
    plant_colors: ResMut<PlantColors>,
    res_args: &Res<ResArgs>,
    res_parcel_buildings_paths_plants: &Res<ResParcelBuildingsPathsPlants>,
    // grass_mesh_and_material_handle: Res<GrassMeshAndMaterialHandle>,
    // keyboard_input: Res<ButtonInput<KeyCode>>,
) {
    // if keyboard_input.just_pressed(KeyCode::KeyG) {
    if true {
    // get resources

    let parcel = res_parcel_buildings_paths_plants.parcel.clone();
    let buildings = res_parcel_buildings_paths_plants.buildings.clone();
    let paths = res_parcel_buildings_paths_plants.paths.clone();
    let _plants = res_parcel_buildings_paths_plants.plants.clone();

    let _grass_color = plant_colors.grass_color;

    // spawn grass

    let grass_texture: Handle<Image> = asset_server.load("images/grass2-4-grey.png");

    let rectangle_count = 8;
    let clump_spacing = res_args.max_width_or_height / 1000.0;
    let half_width = res_args.width / 2.0;
    let half_height = res_args.height / 2.0;

    let mut rng = rand::rngs::StdRng::seed_from_u64(1);
    let mut mega_positions = Vec::new();
    let mut mega_normals = Vec::new();
    let mut mega_uvs = Vec::new();
    let mut mega_indices = Vec::new();
    let mut mega_colors = Vec::new();
    let mut next_index: u32 = 0;

    let perlin = Perlin::new(0);

    let mut x = -half_width;
    while x < half_width {
        let mut z = -half_height;
        while z < half_height {

            let mut is_valid_grass = true;

            // Check if inside path polygon
            for path_polygon in paths.iter() {
                let mut inside = false;
                let n = path_polygon.len();
                for j in 0..n {
                    let (py1, px1) = path_polygon[j];
                    let (py2, px2) = path_polygon[(j + 1) % n];

                    // Ray casting for inside polygon
                    if ((py1 > z) != (py2 > z)) && (x < (px2 - px1) * (z - py1) / (py2 - py1) + px1) {
                        inside = !inside;
                    }
                }
                if inside {
                    is_valid_grass = false;
                    break;
                }
            }

            // Check if inside any building polygon
            for building in &buildings {
                let mut inside = false;
                let n = building.len();
                for j in 0..n {
                    let (by1, bx1) = building[j];
                    let (by2, bx2) = building[(j + 1) % n];


                    // Ray casting for inside polygon
                    if ((by1 > z) != (by2 > z)) && (x < (bx2 - bx1) * (z - by1) / (by2 - by1) + bx1) {
                        inside = !inside;
                    }
                }
                if inside {
                    is_valid_grass = false;
                    break;
                }
            }

            // Check if inside parcel polygon
            if is_valid_grass {
                let mut inside = false;
                let n = parcel.len();
                for j in 0..n {
                    let (py1, px1) = parcel[j];
                    let (py2, px2) = parcel[(j + 1) % n];

                    // Ray casting for inside polygon
                    if ((py1 > z) != (py2 > z)) && (x < (px2 - px1) * (z - py1) / (py2 - py1) + px1) {
                        inside = !inside;
                    }
                }
                if !inside {
                    is_valid_grass = false;
                }
            }

            if is_valid_grass {
                let translation = Vec3::new(x, 0.0, z) + Vec3::new(rng.random_range(-0.2..0.2),0.0,rng.random_range(-0.2..0.2));
                let rotation = Quat::from_rotation_y(rng.random_range(0.0..std::f32::consts::TAU));

                for i in 0..rectangle_count {
                    let angle = (i as f32) * std::f32::consts::TAU / (rectangle_count as f32);
                    let rot = Quat::from_rotation_y(angle);

                    let noise_value = noisy_bevy::simplex_noise_2d(Vec2::new(x / 1.0, z / 1.0));
                    let _color_noise_value = noisy_bevy::simplex_noise_2d(Vec2::new(x / 20.0, z / 20.0));

                    let color_noise_value = perlin.get([(x / 30.0) as f64, (z / 30.0) as f64]) as f32;
                    
                    let width = 1.0;
                    // let height = 0.25;
                    // let mod_height = height * rng.random_range(1.0..2.0);
                    let mod_height = (noise_value + 1.0) * 0.5;
                    let twist = 0.0;

                    let v0 = rot * rotation * Vec3::new(-width / 2.0, 0.0, 0.0) + translation;
                    let v1 = rot * rotation * Vec3::new(width / 2.0, 0.0, 0.0) + translation;
                    let v2 = rot * rotation * Vec3::new(width / 2.0, mod_height, twist) + translation;
                    let v3 = rot * rotation * Vec3::new(-width / 2.0, mod_height, -twist) + translation;

                    let n = rot * rotation * Vec3::Y;
                    let idx = (i * 4) as u32;
                    mega_positions.extend_from_slice(&[v0.to_array(), v1.to_array(), v2.to_array(), v3.to_array()]);
                    mega_normals.extend_from_slice(&[n.to_array(); 4]);
                    mega_uvs.extend_from_slice(&[[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]]);
                    mega_indices.extend_from_slice(&[
                        idx + next_index, idx + next_index + 1, idx + next_index + 2,
                        idx + next_index, idx + next_index + 2, idx + next_index + 3,
                    ]);

                    // color
                    {
                        // let strength = 0.5;
                        // let color_noise_value = color_noise_value * strength;

                        // let [mut r, mut g, mut b, a] = [
                        //     grass_color.to_srgba().red,
                        //     grass_color.to_srgba().green,
                        //     grass_color.to_srgba().blue,
                        //     1.0
                        // ];

                        // g = (g + color_noise_value).clamp(0.0, 0.9);
                        // r = (r + color_noise_value * 0.5).clamp(0.0, 0.9);
                        // b = (b + color_noise_value * 0.3).clamp(0.0, 0.9);

                        // let color = [r, g, b, a];

                        //

                        // // Typical grass-green: hue around 100-130°, sat 0.7-1.0, lightness 0.4-0.7
                        // let hue = 100.0 + color_noise_value * 20.0;              // 100-120 deg is nice green
                        // let saturation = 0.75 + color_noise_value * 0.15;        // 0.75-0.9 sat
                        // let lightness = (0.55 + color_noise_value * 0.1).clamp(0.45, 0.68); // 0.45 - 0.68 lightness, adjust as needed
                        
                        // // Bevy's Color::hsl uses degrees for hue, floats [0.0, 1.0] for sat/light
                        // let color = Color::hsl(hue, saturation.clamp(0.5, 1.0), lightness).to_srgba().to_f32_array();

                        // let color = GREEN.to_f32_array();

                        // let green = Color::srgb(0.51, 0.78, 0.52);
                        // let yellow = Color::srgb(1.00, 0.92, 0.23);
                        // let green = Color::srgb(209.0 / 255.0, 226.0 / 255.0, 49.0 / 255.0);
                        // let yellow = Color::srgb(250.0 / 255.0, 228.0 / 255.0, 129.0 / 255.0);
                        // let green = Color::srgb(0.47, 0.57, 0.38);
                        // let yellow = Color::srgb(0.98, 0.90, 0.53);
                        // let green = Color::srgb(0.51, 0.78, 0.52);
                        // let green = Color::srgb(0.1, 0.2, 0.0);
                        // let yellow = Color::srgb(1.00, 0.84, 0.00);
                        // let green = Color::srgb(0.26, 0.63, 0.28);
                        // let yellow = Color::srgb(1.00, 0.88, 0.40);

                        // let t = color_noise_value;
                        // let t = (color_noise_value + 1.0) / 2.0;
                        // println!("color_noise_value: {color_noise_value}, t: {t}");

                        // let color = Color::srgb(
                        //     green.to_srgba().red + (yellow.to_srgba().red - green.to_srgba().red) * t,
                        //     green.to_srgba().green + (yellow.to_srgba().green - green.to_srgba().green) * t,
                        //     green.to_srgba().blue + (yellow.to_srgba().blue - green.to_srgba().blue) * t,
                        // ).to_srgba().to_f32_array();




                        let n = color_noise_value * 0.07;

                        let grass_color = Color::srgb(
                            0.05 + n,
                            0.32 + n,
                            0.04 + n * 0.4
                        );

                        let color = grass_color.to_srgba().to_f32_array();

                        for _ in 0..4 {
                            mega_colors.push(color);
                        }
                    }

                    // // instanced spawn
                    // commands.spawn((
                    //     Mesh3d(grass_mesh_and_material_handle.grass_mesh_handle.clone()),
                    //     MeshMaterial3d(grass_mesh_and_material_handle.grass_material_handle.clone()),
                    //     Transform::from_translation(Vec3::new(x, 0.0, z)),
                    //     NotShadowCaster,
                    //     NotShadowReceiver,
                    // ));
                }

                next_index += rectangle_count * 4;
            }

            z += clump_spacing;
        }
        x += clump_spacing;
    }

    let mut megamesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD);
    megamesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, mega_positions);
    megamesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, mega_normals);
    megamesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, mega_uvs);
    megamesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, mega_colors);
    megamesh.insert_indices(Indices::U32(mega_indices));

    commands.spawn((
        Mesh3d(meshes.add(megamesh)),
        MeshMaterial3d(materials.add(StandardMaterial {
            base_color_texture: Some(grass_texture.clone()),
            alpha_mode: AlphaMode::Mask(0.5),
            cull_mode: None,
            // unlit: true,
            ..default()
        })),
        NotShadowCaster,
        // NotShadowReceiver,
        GrassMegaMesh,
    ));
}
}

// #[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
// pub struct GrassMaterial {
//     #[texture(0)]
//     #[sampler(1)]
//     pub color_texture: Handle<Image>,
// }

// impl Material for GrassMaterial {
//     fn fragment_shader() -> ShaderRef {
//         "shaders/grass.wgsl".into()
//     }
// }

#[derive(Resource)]
pub(crate) struct GrassMeshAndMaterialHandle {
    pub(crate) grass_mesh_handle: Handle<Mesh>,
    pub(crate) grass_material_handle: Handle<StandardMaterial>,
}

pub(crate) fn setup_grass_assets(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut standard_materials: ResMut<Assets<StandardMaterial>>,
    asset_server: Res<AssetServer>,
) {
    let grass_texture = asset_server.load("images/grass2_gray.png");

    // let mut mesh = Mesh::from(Quad::new(Vec2::new(0.3, 0.8)));
    // let mut grass_mesh = Mesh::from(Cuboid::new(1.0, 1.0, 1.0));

    // let width = 0.5;
    // let v0 = Vec3::new(-width / 2.0, 0.0, 0.0);
    // let v1 = Vec3::new(width / 2.0, 0.0, 0.0);
    // let v2 = Vec3::new(width / 2.0, 1.0, 0.0);
    // let v3 = Vec3::new(-width / 2.0, 1.0, 0.0);
    // let n = Vec3::Z;
    // let mut grass_mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD);
    // grass_mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, vec!(v0.to_array(), v1.to_array(), v2.to_array(), v3.to_array()));
    // grass_mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, vec!(n, n, n, n));
    // grass_mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, vec!([0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]));
    // // grass_mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, mega_colors);
    // grass_mesh.insert_indices(Indices::U32(vec!(0, 1, 2, 0, 2, 3)));
    // grass_mesh.rotate_by(Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2));

    let grass_mesh = Mesh::from(Rectangle::new(1.0, 1.0));

    let grass_mesh_handle = meshes.add(grass_mesh);

    let grass_material_handle = standard_materials.add(StandardMaterial {
        base_color_texture: Some(grass_texture),
        alpha_mode: AlphaMode::Mask(0.5),
        double_sided: true,
        cull_mode: None,
        unlit: false,
        ..default()
    });

    commands.insert_resource(GrassMeshAndMaterialHandle{ grass_mesh_handle, grass_material_handle });
}
