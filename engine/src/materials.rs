use crate::prelude::*;

#[derive(Asset, TypePath, AsBindGroup, Clone)]
pub struct LeafMaterial {
    #[uniform(0)]
    pub params: LeafParams,
}

#[derive(ShaderType, Clone, Copy)]
pub struct LeafParams {
    pub color: Vec4,
}


pub(crate) fn assign_new_mesh_materials(
    mut commands: Commands,
    _asset_server: Res<AssetServer>,
    mut standard_materials: ResMut<Assets<StandardMaterial>>,
    _leaf_materials: ResMut<Assets<LeafMaterial>>,
    _camera_query: Query<&Transform, With<Camera3d>>,
    query: Query<(Entity, &Name, &MeshMaterial3d<StandardMaterial>, &GlobalTransform, &Mesh3d), Without<NewMeshMaterialAssigned>>,
    plant_colors: Res<PlantColors>,
) {
    let leaf_material_names = vec![
        "smalltree_1_mesh.3",

        "smalltree_4_mesh.1",

        "smalltree_5_mesh.1",

        "smalltree_8_mesh.1",

        "smalltree_10_mesh.1",

        "smalltree_12_mesh.1",
        
        "smalltree_13_mesh.2",

        "smalltree_14_mesh.1",

        "smalltree_16_mesh.1",

        "smalltree_17_mesh.1",

        "smalltree_18_mesh.1",

        "smalltree_19_mesh.1",

        "smalltree_20_mesh.1",

        "smalltree_21_mesh.1",

        "smalltree_23_mesh.1",
        "smalltree_23_mesh.2",
        "smalltree_23_mesh.3",

        "smalltree_24_mesh.2",

        "smalltree_25_mesh.1",
        "smalltree_25_mesh.2",

        "smalltree_26_mesh.2",
        "smalltree_26_mesh.3",

        "smalltree_27_mesh.2",

        "smalltree_28_mesh.2",

        "smalltree_29_mesh.1",
        "smalltree_29_mesh.2",

        "smalltree_30_mesh.2",
        "smalltree_30_mesh.3",
        "smalltree_30_mesh.4",

        "smalltree_mesh.1",

        "bigtree_mesh.1",

        "shrub_mesh.1",

        "groundcover_mesh.1",

        "flower_mesh.1",
    ];

    let shrub_names = vec![
        "shrub_mesh.1",

        "smalltree_10_mesh.1",
        "smalltree_12_mesh.1",
    ];

    let smalltree_names = vec![
        "smalltree_1_mesh.3",

        "smalltree_mesh.1",
        "smalltree_13_mesh.2",
        "smalltree_14_mesh.1",
        "smalltree_17_mesh.1",
        "smalltree_18_mesh.1",
        "smalltree_19_mesh.1",
        "smalltree_20_mesh.1",
        "smalltree_21_mesh.1",
        "smalltree_25_mesh.1",
        "smalltree_25_mesh.2",
    ];

    let bigtree_names = vec![
        "bigtree_mesh.1",

        "smalltree_5_mesh.1",
    ];
    
    let conifer_names = vec![
        "smalltree_24_mesh.2",

        "smalltree_23_mesh.1",
        "smalltree_23_mesh.2",
        "smalltree_23_mesh.3",
        "smalltree_26_mesh.2",
        "smalltree_27_mesh.2",
        "smalltree_26_mesh.3",
        "smalltree_28_mesh.2",
        "smalltree_29_mesh.1",
        "smalltree_29_mesh.2",
        "smalltree_30_mesh.2",
        "smalltree_30_mesh.3",
        "smalltree_30_mesh.4",
    ];

    let flower_material_names = vec![
        "groundcover_mesh.2",

        "flower_mesh.2",
    ];

    // Number of material color variants derived from the color-variation slider.
    let variant_count = ((plant_colors.col_var_t * 8.0).round() as usize)
        .clamp(1, 8);

    // Cache: material name -> color variants.
    let mut material_cache: HashMap<String, Vec<Handle<StandardMaterial>>> = HashMap::new();

    // Deterministic RNG so variant assignment is stable between runs.
    let mut rng = rand::rngs::StdRng::seed_from_u64(1);

    for (entity, name, mesh_material, _global_transform, _mesh_3d) in query.iter() {
        let name_str = name.as_str();

        if leaf_material_names.contains(&name_str) {
            let original = standard_materials.get(&mesh_material.0).unwrap().clone();

            let variants = material_cache.entry(name_str.to_string()).or_insert_with(|| {
                let mut base_color = Color::WHITE;

                if shrub_names.contains(&name_str) {
                    base_color = plant_colors.shrub_color;
                }
                if smalltree_names.contains(&name_str) {
                    base_color = plant_colors.smalltree_color;
                }
                if bigtree_names.contains(&name_str) {
                    base_color = plant_colors.bigtree_color;
                }
                if conifer_names.contains(&name_str) {
                    base_color = plant_colors.conifer_color;
                }

                let mut mats = Vec::new();

                for i in 0..variant_count {
                    let mut new_material = original.clone();

                    // if !conifer_leaf_material_names.contains(&name_str)
                    {
                        // Distribute variants uniformly around the base color.
                        let t = i as f32 / variant_count as f32;
                        let offset = (t - 0.5) * plant_colors.col_var_t;

                        let c = base_color.to_srgba().to_vec3();
                        let new_c = (c + Vec3::splat(offset))
                            .clamp(Vec3::ZERO, Vec3::splat(1.0));

                        new_material.base_color =
                            Color::srgb(new_c.x, new_c.y, new_c.z);
                    }

                    new_material.reflectance = 0.0;
                    new_material.metallic = 0.0;
                    new_material.perceptual_roughness = 1.0;
                    new_material.alpha_mode = AlphaMode::Mask(0.5);

                    mats.push(standard_materials.add(new_material));
                }

                mats
            });

            let idx = rng.random_range(0..variants.len());
            let handle = variants[idx].clone();

            commands.entity(entity).try_insert(MeshMaterial3d(handle));
            commands.entity(entity).try_insert(NewMeshMaterialAssigned);

        } else if flower_material_names.contains(&name_str) {
            let original = standard_materials.get(&mesh_material.0).unwrap().clone();

            let variants = material_cache.entry(name_str.to_string()).or_insert_with(|| {

                let mut mats = Vec::new();

                for i in 0..variant_count {
                    let mut new_material = original.clone();

                    let t = i as f32 / variant_count as f32;
                    let offset = (t - 0.5) * plant_colors.col_var_t;

                    let base = Vec3::new(1.0, 0.5, 0.5);
                    let new_c = (base + Vec3::splat(offset))
                        .clamp(Vec3::ZERO, Vec3::splat(1.0));

                    new_material.base_color =
                        Color::srgb(new_c.x, new_c.y, new_c.z);

                    mats.push(standard_materials.add(new_material));
                }

                mats
            });

            let idx = rng.random_range(0..variants.len());
            let handle = variants[idx].clone();

            commands.entity(entity).try_insert(MeshMaterial3d(handle));
            commands.entity(entity).try_insert(NewMeshMaterialAssigned);

        // ???
        } else if name_str.contains("smalltree") {
            let original = standard_materials.get(&mesh_material.0).unwrap().clone();

            let variants = material_cache.entry(name_str.to_string()).or_insert_with(|| {

                let mut mats = Vec::new();

                for _ in 0..variant_count {
                    let mut new_material = original.clone();

                    new_material.reflectance = 0.0;
                    new_material.metallic = 0.0;
                    new_material.perceptual_roughness = 1.0;
                    new_material.alpha_mode = AlphaMode::Mask(0.5);

                    mats.push(standard_materials.add(new_material));
                }

                mats
            });

            let idx = rng.random_range(0..variants.len());
            let handle = variants[idx].clone();

            commands.entity(entity).try_insert(MeshMaterial3d(handle));
            commands.entity(entity).try_insert(NewMeshMaterialAssigned);
        }
    }
}


pub(crate) fn assign_new_transparent_materials(
    mut commands: Commands,
    mut standard_materials: ResMut<Assets<StandardMaterial>>,
    mesh_material_query: Query<(Entity, &Name, &MeshMaterial3d<StandardMaterial>), Without<NewMeshMaterialAssigned>>,
) {
    let leaf_material_names = vec![
        
        "bigtree_mesh.1", //bigtree

        "smalltree_mesh.1", // smalltrree
        "smalltree_1_mesh.3",
        "smalltree_4_mesh.1",
        "smalltree_5_mesh.1",
        "smalltree_8_mesh.1",
        "smalltree_10_mesh.1",
        "smalltree_12_mesh.1",
        "smalltree_13_mesh.2",
        "smalltree_14_mesh.1",
        "smalltree_16_mesh.1",
        "smalltree_17_mesh.1",
        "smalltree_18_mesh.1",
        "smalltree_19_mesh.1",
        "smalltree_20_mesh.1",
        "smalltree_21_mesh.1",
        
        "smalltree_23_mesh.1",
        "smalltree_23_mesh.2",
        "smalltree_23_mesh.3",

        "smalltree_24_mesh.2",

        "smalltree_25_mesh.1",
        "smalltree_25_mesh.2",

        "smalltree_26_mesh.2",
        "smalltree_26_mesh.3",

        "smalltree_27_mesh.2",

        "smalltree_28_mesh.2",

        "smalltree_29_mesh.1",
        "smalltree_29_mesh.2",

        "smalltree_30_mesh.2",
        "smalltree_30_mesh.3",
        "smalltree_30_mesh.4",

        "shrub_mesh.1", // shrub
        "groundcover_mesh.1",// groundcover
        "flower_mesh.1", // flower
    ];
    
    let flower_material_names = vec![
        "groundcover_mesh.2", // groundcover
        "flower_mesh.2", // flower
    ];
    
    for (entity, name, _mesh_material) in mesh_material_query.iter() {
        if leaf_material_names.contains(&&name.as_str()) || flower_material_names.contains(&&name.as_str()) {
            
            let new_material = StandardMaterial {
                base_color: Color::srgba(0.0, 0.0, 0.0, 0.0),
                alpha_mode: AlphaMode::Blend,
                ..default()
            };

            commands.entity(entity).try_insert(MeshMaterial3d(standard_materials.add(new_material)));
            commands.entity(entity).try_insert(NewMeshMaterialAssigned);
        }
    }
}

pub(crate) fn remove_new_mesh_material_assigned(
    mut commands: Commands,
    keyboard_input: Res<ButtonInput<KeyCode>>,
    query: Query<Entity, With<NewMeshMaterialAssigned>>,
) {
    if keyboard_input.just_pressed(KeyCode::KeyR) {
        for entity in query.iter() {
            commands.entity(entity).remove::<NewMeshMaterialAssigned>();
        }
    }
}


pub(crate) fn grass_colormap(t: f32) -> Color {
    let t = t.clamp(0.0, 1.0);

    // softer, less yellow-green (reduced red)
    let start = Vec3::new(0.65, 0.80, 0.30);

    // sage green (muted, slightly gray)
    let end   = Vec3::new(0.45, 0.60, 0.45);

    let result = start.lerp(end, t);

    Color::srgb(result.x, result.y, result.z)
}

// fn grass_colormap(t: f32) -> Color {
//     let t = t.clamp(0.0, 1.0);

//     // fresh spring green
//     let start = Vec3::new(0.55, 0.78, 0.38);

//     // cooler lush green
//     let end   = Vec3::new(0.30, 0.55, 0.32);

//     let result = start.lerp(end, t);

//     Color::srgb(result.x, result.y, result.z)
// }

pub fn leaf_colormap(t: f32) -> Color {
    let t = t.clamp(0.0, 1.0);

    let red     = Vec3::new(0.85, 0.25, 0.10); // autumn red
    let yellow  = Vec3::new(0.90, 0.85, 0.25); // yellowish
    let green   = Vec3::new(0.05, 0.35, 0.05); // dark green
    let mut result: Vec3 = Vec3::ZERO;

    if t < 0.5 {
        // red → yellow
        let x = t / 0.5;
        result = red.lerp(yellow, x);
    } else {
        // yellow → dark green
        let x = (t - 0.5) / 0.5;
        result = yellow.lerp(green, x);
    }

    return Color::srgb(result.x, result.y, result.z);
}

// pub fn leaf_colormap(t: f32) -> Color {
//     let t = t.clamp(0.0, 1.0);

//     // Spring blossom palette
//     let white  = Vec3::new(0.98, 0.98, 0.95); // soft blossom white
//     let yellow = Vec3::new(1.00, 0.92, 0.45); // warm spring yellow
//     let pink   = Vec3::new(0.96, 0.55, 0.72); // cherry blossom pink

//     let result = if t < 0.5 {
//         // white → yellow
//         let x = t / 0.5;
//         white.lerp(yellow, x)
//     } else {
//         // yellow → pink
//         let x = (t - 0.5) / 0.5;
//         yellow.lerp(pink, x)
//     };

//     Color::srgb(result.x, result.y, result.z)
// }

pub fn conifer_colormap(t: f32) -> Color {
    let t = t.clamp(0.0, 1.0);

    // bright fresh needles
    let light_green = Vec3::new(0.20, 0.45, 0.18);

    // mid pine green
    let mid_green   = Vec3::new(0.05, 0.30, 0.12);

    // deep shadowed evergreen
    let deep_green  = Vec3::new(0.02, 0.12, 0.08);

    let result: Vec3;

    if t < 0.5 {
        // light → mid
        let x = t / 0.5;
        result = light_green.lerp(mid_green, x);
    } else {
        // mid → deep
        let x = (t - 0.5) / 0.5;
        result = mid_green.lerp(deep_green, x);
    }

    Color::srgb(result.x, result.y, result.z)
}


impl Material for LeafMaterial {
    fn fragment_shader() -> ShaderRef {
        "shaders/leaf_material.wgsl".into()
    }
    
    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Opaque
    }
}

#[derive(Asset, TypePath, AsBindGroup, Clone)]
pub struct DepthMaterial {
    #[uniform(0)]
    pub params: DepthParams,
}

#[derive(ShaderType, Clone, Copy)]
pub struct DepthParams {
    pub max_depth: f32,
    pub _pad: Vec3,
}

impl Material for DepthMaterial {
    fn fragment_shader() -> ShaderRef {
        "shaders/depth_material.wgsl".into()
    }
}

#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
pub(crate) struct SegmaskMaterial {
    #[uniform(0)]
    pub(crate) color: LinearRgba,
}

impl Material for SegmaskMaterial {
    fn fragment_shader() -> ShaderRef {
        "shaders/segmask_material.wgsl".into()
    }

    fn alpha_mode(&self) -> AlphaMode {
        // For SVF we want a solid occlusion mask (no blending artifacts).
        AlphaMode::Opaque
    }

    fn specialize(
        _pipeline: &bevy::pbr::MaterialPipeline<Self>,
        descriptor: &mut bevy::render::render_resource::RenderPipelineDescriptor,
        _layout: &bevy::render::mesh::MeshVertexBufferLayoutRef,
        _key: bevy::pbr::MaterialPipelineKey<Self>,
    ) -> Result<(), bevy::render::render_resource::SpecializedMeshPipelineError> {
        // Many vegetation assets use single-sided leaf cards. For a 360° view we must render both sides.
        descriptor.primitive.cull_mode = None;
        Ok(())
    }
}

pub(crate) fn color_index_to_color(index: i32) -> Srgba {
    // Golden angle approximation for distinct hues
    let golden_angle = 137.508;
    let hue = (index as f32 * golden_angle) % 360.0;
    // High saturation and lightness to avoid black/white/grey
    // Lightness 0.6 ensures it's not black (0.0) and not white (1.0)
    let saturation = 0.8;
    let lightness = 0.6; 
    
    // Convert HSL to RGB
    let color = Hsla::new(hue, saturation, lightness, 1.0);
    return Srgba::from(color);
}

#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
pub(crate) struct FisheyeMaterial {
    #[texture(0)]
    #[sampler(1)]
    pub(crate) texture_front: Handle<Image>,
    #[texture(2)]
    #[sampler(3)]
    pub(crate) texture_back: Handle<Image>,
    #[texture(4)]
    #[sampler(5)]
    pub(crate) texture_left: Handle<Image>,
    #[texture(6)]
    #[sampler(7)]
    pub(crate) texture_right: Handle<Image>,
    #[texture(8)]
    #[sampler(9)]
    pub(crate) texture_up: Handle<Image>,
}

impl Material for FisheyeMaterial {
    fn fragment_shader() -> ShaderRef {
        "shaders/fisheye_material.wgsl".into()
    }
}

#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
pub(crate) struct PanoramaMaterial {
    #[texture(0)]
    #[sampler(1)]
    pub(crate) texture_front: Handle<Image>,
    #[texture(2)]
    #[sampler(3)]
    pub(crate) texture_back: Handle<Image>,
    #[texture(4)]
    #[sampler(5)]
    pub(crate) texture_left: Handle<Image>,
    #[texture(6)]
    #[sampler(7)]
    pub(crate) texture_right: Handle<Image>,
    #[texture(8)]
    #[sampler(9)]
    pub(crate) texture_up: Handle<Image>,
}

impl Material for PanoramaMaterial {
    fn fragment_shader() -> ShaderRef {
        "shaders/panorama_material.wgsl".into()
    }
}


pub(crate) fn assign_new_segmask_material(
    scene_instances: Query<(Entity, &SceneInstance), With<SegmaskMaterialIndex>>,
    segmask_material_indexes: Query<(Entity, &SegmaskMaterialIndex), With<SegmaskMaterialIndex>>,
    scene_manager: Res<SceneSpawner>,
    children: Query<&Children>,
    mut segmask_materials: ResMut<Assets<SegmaskMaterial>>,
    mut commands: Commands,
) {
    for (entity, instance) in scene_instances.iter() {
        if scene_manager.instance_is_ready(**instance) {
            let (_, segmask_material_index) = segmask_material_indexes.get(entity).unwrap();
            commands
                .entity(entity)
                .remove::<MeshMaterial3d<StandardMaterial>>();
            for descendant in children.iter_descendants(entity) {
                let segmask_material = SegmaskMaterial {
                    color: color_index_to_color(segmask_material_index.index).into(),
                };
                commands
                    .entity(descendant)
                    .insert(MeshMaterial3d(segmask_materials.add(segmask_material)));
            }
            commands.entity(entity).remove::<SegmaskMaterialIndex>();
        }
    }
}

#[derive(Component)]
pub(crate) struct NewDepthMaterialAssigned;

pub(crate) fn assign_new_depth_materials(
    mut commands: Commands,
    mut depth_materials: ResMut<Assets<DepthMaterial>>,
    standard_material_query: Query<(Entity, &Name, &MeshMaterial3d<StandardMaterial>), Without<NewDepthMaterialAssigned>>,
    res_args: Res<ResArgs>,
) {
    let depth_material = DepthMaterial {
        params: DepthParams {
            max_depth: res_args.max_width_or_height,
            _pad: Vec3::ZERO,
        },
    };

    for (entity, _name, _mesh_material) in standard_material_query.iter() {
        commands.entity(entity).remove::<MeshMaterial3d<StandardMaterial>>();
        commands.entity(entity).try_insert(MeshMaterial3d(depth_materials.add(depth_material.clone())));
        commands.entity(entity).try_insert(NewDepthMaterialAssigned);
    }
}
