use crate::prelude::*;


#[derive(Component)]
pub(crate) struct Cooldown {
    pub(crate) timer: Timer,
}

#[derive(Component)]
pub(crate) struct NewMeshMaterialAssigned;

#[derive(Component)]
pub(crate) struct CompPlant;

#[derive(Component)]
pub(crate) struct GrassMegaMesh;

#[derive(Component)]
pub(crate) struct VoxelsMegaMesh;

#[derive(Component)]
pub(crate) struct OutputQuad;


pub(crate) fn tick_cooldowns(mut cooldowns: Query<(Entity, &mut Cooldown)>, time: Res<Time>) {
    for (_entity, mut cooldown) in &mut cooldowns {
        cooldown.timer.tick(time.delta());
    }
}


#[derive(Resource)]
pub(crate) struct ResAllGltfHandles {
    pub(crate) all_gltf_handles: Vec<Handle<Scene>>,
}

#[derive(SystemParam)]
pub struct ForVoxelsSystemParams<'w, 's> {
    pub res_voxels: ResMut<'w, ResVoxels>,
    pub meshes: ResMut<'w, Assets<Mesh>>,
    pub mesh_query: Query<'w, 's, (Entity, &'static Mesh3d, &'static GlobalTransform, &'static Name, &'static MeshMaterial3d<StandardMaterial>)>,
    pub res_parcel_buildings_paths_plants: Res<'w, ResParcelBuildingsPathsPlants>,
    /// Per-instance metric coefficients (k_shade, k_bio) and acoustic material id.
    pub plant_attrs_query: Query<'w, 's, &'static PlantAttributes>,
    pub species_db: Option<Res<'w, SpeciesDb>>,
}

#[derive(SystemParam)]
pub struct OptRenderTargets<'w, 's> {
    pub output_quad_query: Query<'w, 's, Entity, With<OutputQuad>>,
    pub viewpos_target: Option<Res<'w, ViewPositionRenderTarget>>,
    pub metric_view_target: Option<Res<'w, MetricViewRenderTarget>>,
    pub fisheye_handle: Option<Res<'w, FisheyeQuadMaterialHandle>>,
}

#[derive(SystemParam)]
pub struct PlantSceneSwapParams<'w, 's> {
    pub plant_model_catalog: Res<'w, PlantModelCatalog>,
    pub scene_roots_q: Query<'w, 's, &'static SceneRoot>,
    pub scene_instances_q: Query<'w, 's, &'static SceneInstance>,
    pub scene_spawner: Res<'w, SceneSpawner>,
    pub children: Query<'w, 's, &'static Children>,
    /// Species database used by GMM-based substitution (optional).
    pub species_db: Option<Res<'w, SpeciesDb>>,
}


#[derive(Component)]
pub(crate) struct SegmaskMaterialIndex {
    pub(crate) index: i32,
}

#[derive(Component, Clone)]
pub(crate) struct PlantInstance {
    pub(crate) type_name: String,
    /// 0-based index into the input JSON `plants` array (same order as read from JSON).
    pub(crate) json_index: usize,
}

#[derive(Component, Clone, Copy)]
pub(crate) struct PlantScaleParams {
    pub(crate) original_json_scale_radius: f64,
    pub(crate) original_json_scale_height: f64,
    /// Reference (canonical) base dimensions that define what `scale_radius/scale_height` mean
    /// for this plant (e.g. shrub/smalltree/bigtree class). These stay fixed during optimize-inside.
    pub(crate) ref_width: f64,
    pub(crate) ref_height: f64,
    pub(crate) class: PlantClass,
    pub(crate) model_width: f64,
    pub(crate) model_height: f64,
}


#[derive(Component)]
pub(crate) struct HudText;

#[derive(Component)]
pub(crate) struct ParcelGround;


#[derive(Resource, Clone)]
pub(crate) struct ResLatLonMinMax {
    pub(crate) min_lat: f32,
    pub(crate) max_lat: f32,
    pub(crate) min_lon: f32,
    pub(crate) max_lon: f32,
}

#[derive(Resource, Clone)]
pub(crate) struct OutputPath(pub(crate) String);

#[derive(Resource, Clone)]
pub(crate) struct PanoramaOutputPath(pub(crate) String);

#[derive(Resource, Clone)]
pub(crate) struct PanoramaQuadMaterialHandle(pub(crate) Handle<PanoramaMaterial>);

#[derive(Resource, Clone)]
pub(crate) struct FisheyeQuadMaterialHandle(pub(crate) Handle<FisheyeMaterial>);

#[derive(Resource, Clone)]
pub(crate) struct PanoramaRenderTarget(pub(crate) Handle<Image>);

#[derive(Resource, Clone)]
pub(crate) struct ViewPositionRenderTarget(pub(crate) Handle<Image>);

#[derive(Resource, Clone)]
pub(crate) struct MetricViewRenderTarget(pub(crate) Handle<Image>);


#[derive(Resource, Clone)]
pub(crate) struct PlantColors {
    pub(crate) grass_t: f32,
    pub(crate) grass_color: Color,
    pub(crate) bigtree_t: f32,
    pub(crate) bigtree_color: Color,
    pub(crate) smalltree_t: f32,
    pub(crate) smalltree_color: Color,
    pub(crate) shrub_t: f32,
    pub(crate) shrub_color: Color,
    pub(crate) conifer_t: f32,
    pub(crate) conifer_color: Color,
    pub(crate) col_var_t: f32,
}

#[derive(Resource, Clone)]
pub(crate) struct ResParcelBuildingsPathsPlants {
    pub(crate) parcel: Vec<(f32, f32)>,
    pub(crate) buildings: Vec<Vec<(f32, f32)>>,
    pub(crate) paths: Vec<Vec<(f32, f32)>>,
    pub(crate) plants: Vec<(String, f32, f32, f32, f32, f32)>,
}

// Variant names encode voxel edge lengths (e.g. Size_1_0 = 1.0 m).
#[allow(non_camel_case_types)]
#[derive(Copy, Clone, PartialEq)]
pub(crate) enum VoxelSize {
    Size_1_0,
    Size_2_0,
    Size_0_5,
    Size_0_25,
    Size_0_2,
    Size_0_1,
}

impl VoxelSize {
    pub fn as_f32(&self) -> f32 {
        match self {
            VoxelSize::Size_1_0 => 1.0,
            VoxelSize::Size_2_0 => 2.0,
            VoxelSize::Size_0_5 => 0.5,
            VoxelSize::Size_0_25 => 0.25,
            VoxelSize::Size_0_2 => 0.2,
            VoxelSize::Size_0_1 => 0.1,
        }
    }
}

#[derive(Resource, Clone)]
pub(crate) struct ResVoxels {
    pub(crate) grid_x_and_z: usize,
    pub(crate) grid_y: usize,
    pub(crate) voxel_types: Vec<Vec<Vec<VoxelType>>>,
    pub(crate) voxel_shadow_values: Vec<Vec<Vec<f32>>>,
    pub(crate) voxel_plant_types: Vec<Vec<Vec<PlantType>>>,
    /// Species material id per voxel (0 = none); consumed by the acoustic
    /// simulation export. Filled alongside `voxel_types` during metric
    /// voxelization.
    pub(crate) voxel_mat_ids: Vec<Vec<Vec<u8>>>,
}

impl ResVoxels {
    pub fn new(garden_h_and_w: i32, grid_y: usize) -> ResVoxels {
        let grid_x_and_z = (garden_h_and_w as f32 / VoxelSize::Size_0_1.as_f32()) as usize;
        return ResVoxels {
            grid_x_and_z: grid_x_and_z,
            grid_y: grid_y,
            voxel_types: vec![vec![vec![VoxelType::Air; grid_y]; grid_x_and_z]; grid_x_and_z],
            voxel_shadow_values: vec![vec![vec![0.0; grid_y]; grid_x_and_z]; grid_x_and_z],
            voxel_plant_types: vec![vec![vec![PlantType::None; grid_y]; grid_x_and_z]; grid_x_and_z],
            voxel_mat_ids: vec![],
        };
    }
}

#[derive(Resource, Clone)]
pub(crate) struct ResLeafAndFlowerAndGrassColors {
    pub(crate) leaf_colors: Vec<Color>,
    pub(crate) flower_colors: Vec<Color>,
    pub(crate) grass_colors: Vec<Color>,
}

#[derive(Resource, Clone)]
pub(crate) struct ResArgs {
    pub(crate) arg_what_to_do: String,
    pub(crate) arg_plants_json: String,
    pub(crate) arg_parcel_json: String,
    pub(crate) arg_output_path: String,
    pub(crate) arg_hud_text: String,
    pub(crate) arg_spawn_grass: bool,
    pub(crate) arg_garden_w_and_h: i32,
    pub(crate) arg_voxel_shadow_metric_column_count: i32,
    pub(crate) arg_voxel_shadow_metric_column_radius: i32,

    // moved from ResGardenHeightAndWidth
    // (stupid reason, bevy system functions can have only 16 args)
    pub(crate) width: f32,
    pub(crate) height: f32,
    pub(crate) max_width_or_height: f32,
}
