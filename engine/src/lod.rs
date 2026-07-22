use crate::prelude::*;


pub fn simplify_mesh3d(
    mesh3d: &Mesh3d,
    meshes: &mut Assets<Mesh>,
    name: &str,
) -> Option<Mesh3d> {
    let mesh = meshes.get(&mesh3d.0)?;

    // --- Positions ---
    let positions = match mesh.attribute(Mesh::ATTRIBUTE_POSITION)? {
        VertexAttributeValues::Float32x3(p) => p.clone(),
        _ => return None,
    };

    // --- Indices ---
    let indices: Vec<u32> = match mesh.indices()? {
        Indices::U32(i) => i.clone(),
        Indices::U16(i) => i.iter().map(|&x| x as u32).collect(),
    };

    // Announce the bake before starting: with heavyweight commercial meshes a
    // single simplification can take a long time, and until all pending bakes
    // finish the window shows nothing — without this line that looks like a
    // silent hang and there is no way to tell which mesh is responsible.
    println!("Baking LOD: {} ({} tris)...", name, indices.len() / 3);

    // --- Vertex adapter (NEW API requirement) ---
    let vertex_adapter = VertexDataAdapter::new(
        bytemuck::cast_slice(&positions),
        std::mem::size_of::<[f32; 3]>(),
        0,
    ).unwrap();

    // --- Target ---
    let (target_count, target_error, simplify_options) = match name {
        "shrub_mesh.0" | "shrub_mesh.1" => (50, 0.01, SimplifyOptions::Sparse),
        "bigtree_mesh.0" | "bigtree_mesh.1" => (50, 0.001, SimplifyOptions::Sparse),
        "smalltree_mesh.0" | "smalltree_mesh.1" => (50, 0.01, SimplifyOptions::Sparse),
        "smalltree_5_mesh" | "smalltree_5_mesh.1" => (50, 0.001, SimplifyOptions::None),
        "smalltree_10_mesh.0" | "smalltree_10_mesh.1" => (50, 0.01, SimplifyOptions::Sparse),
        "smalltree_13_mesh.0" | "smalltree_13_mesh.1" | "smalltree_13_mesh.2" => (50, 0.01, SimplifyOptions::Sparse),
        "smalltree_13_mesh.0" | "smalltree_13_mesh.1" | "smalltree_13_mesh.2" => (50, 0.01, SimplifyOptions::Sparse),
        "smalltree_26_mesh.0" | "smalltree_26_mesh.1" | "smalltree_26_mesh.2" | "smalltree_26_mesh.3" => (50, 0.01, SimplifyOptions::Sparse),
        "smalltree_24_mesh.0" | "smalltree_24_mesh.1" | "smalltree_24_mesh.2" => (50, 0.005, SimplifyOptions::Sparse),
        "smalltree_25_mesh.0" | "smalltree_25_mesh.1" | "smalltree_25_mesh.2" => (50, 0.01, SimplifyOptions::Sparse),
        "smalltree_27_mesh.0" | "smalltree_27_mesh.1" | "smalltree_27_mesh.2" => (5000000, 0.01, SimplifyOptions::Sparse),
        "smalltree_28_mesh.0" | "smalltree_28_mesh.1" | "smalltree_28_mesh.2" => (50, 0.01, SimplifyOptions::Sparse),
        "smalltree_30_mesh.0" | "smalltree_30_mesh.1" | "smalltree_30_mesh.2" | "smalltree_30_mesh.3" | "smalltree_30_mesh.4" => (50, 0.01, SimplifyOptions::Sparse),
        _ => (0, 0.0, SimplifyOptions::None),
    };

    if target_count == 0 {
        return Some(mesh3d.clone());
    }

    // --- Simplify ---
    let simplified = simplify(
        &indices,
        &vertex_adapter,
        target_count,
        target_error,
        simplify_options,
        None,
    );

    // --- Build new mesh ---
    let mut new_mesh = Mesh::new(mesh.primitive_topology(), RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD);

    new_mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);

    if let Some(normals) = mesh.attribute(Mesh::ATTRIBUTE_NORMAL) {
        new_mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, normals.clone());
    }

    if let Some(uvs) = mesh.attribute(Mesh::ATTRIBUTE_UV_0) {
        new_mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uvs.clone());
    }

    new_mesh.insert_indices(Indices::U32(simplified));

    let new_handle = meshes.add(new_mesh);

    Some(Mesh3d(new_handle))
}

#[derive(Resource, Default)]
pub struct LodCache {
    pub meshes: HashMap<String, (Mesh3d, Mesh3d)>,
}

#[derive(Component)]
pub(crate) struct LodBaked;

pub(crate) fn bake_lods_when_ready(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut cache: ResMut<LodCache>,

    query: Query<(Entity, &Name, &Mesh3d), Without<LodBaked>>,
) {
    for (entity, name, mesh3d) in &query {

        if !name.as_str().contains("tree") && !name.as_str().contains("shrub") {
            continue;
        }
        
        if cache.meshes.contains_key(name.as_str()) {
            commands.entity(entity).try_insert(LodBaked);
            commands.entity(entity).try_insert(LodLevel::High);
            continue;
        }
        
        if let Some(lod_mesh) = simplify_mesh3d(mesh3d, &mut meshes, name.as_str()) {
            cache.meshes.insert(name.as_str().to_string(),(mesh3d.clone(), lod_mesh.clone()));
            commands.entity(entity).try_insert(LodBaked);
            commands.entity(entity).try_insert(LodLevel::High);
        }

        println!("Lod baked: {}", name.as_str());
    }
}

#[derive(Component, PartialEq, Eq, Clone, Copy, Debug)]
pub(crate) enum LodLevel {
    High,
    Low,
}

#[derive(Resource)]
pub(crate) struct LodTimer(pub(crate) Timer);

pub(crate) fn use_lods(
    mut commands: Commands,
    time: Res<Time>,
    mut timer: ResMut<LodTimer>,
    cache: Res<LodCache>,
    camera_query: Query<&Transform, With<Camera3d>>,
    query: Query<(Entity, &Name, &Mesh3d, &GlobalTransform, &mut LodLevel)>,
) {
    if !timer.0.tick(time.delta()).just_finished() {
        return;
    }

    let camera_transform = camera_query.single().unwrap();

    for (entity, name, _mesh_3d, global_transform, mut lod_level) in query {
        let distance = global_transform.translation().distance(camera_transform.translation);

        // println!("lod_level: {:#?}", *lod_level);

        if distance > 50.0 {
            if *lod_level == LodLevel::High {
                if name.as_str().contains("tree") || name.as_str().contains("shrub") {
                    if let Some((_, lod_mesh)) = cache.meshes.get(name.as_str()) {
                        commands.entity(entity).try_insert(lod_mesh.clone());
                        *lod_level = LodLevel::Low;
                        // println!("{name} replaced with lod_mesh");
                    }
                }
            }
        } else {
            if *lod_level == LodLevel::Low {
                if name.as_str().contains("tree") || name.as_str().contains("shrub") {
                    if let Some((original_mesh, _)) = cache.meshes.get(name.as_str()) {
                        commands.entity(entity).try_insert(original_mesh.clone());
                        *lod_level = LodLevel::High;
                        // println!("{name} replaced with original_mesh");
                    }
                }
            }
        }
    }
}
