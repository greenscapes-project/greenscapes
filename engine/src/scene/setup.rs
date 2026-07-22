use crate::prelude::*;



/// Path of an optional sidecar file derived from the parcel path:
/// `data/parcels/foo.json` + "-lines.geojson" -> `data/parcels/foo-lines.geojson`.
fn sidecar_path(parcel_path: &str, suffix: &str) -> String {
    let stem = parcel_path
        .strip_suffix(".json")
        .or_else(|| parcel_path.strip_suffix(".geojson"))
        .unwrap_or(parcel_path);
    format!("{stem}{suffix}")
}

/// Extra resources bundled to stay within Bevy's system-parameter limit.
#[derive(SystemParam)]
pub(crate) struct SetupExtras<'w> {
    pub(crate) grass_mesh_and_material_handle: Res<'w, GrassMeshAndMaterialHandle>,
    pub(crate) species_db: Option<Res<'w, SpeciesDb>>,
}

pub(crate) fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut standard_materials: ResMut<Assets<StandardMaterial>>,
    // mut depth_materials: ResMut<Assets<DepthMaterial>>,
    mut fisheye_materials: Option<ResMut<Assets<FisheyeMaterial>>>,
    mut panorama_materials: Option<ResMut<Assets<PanoramaMaterial>>>,
    mut segmask_materials: ResMut<Assets<SegmaskMaterial>>,
    mut images: ResMut<Assets<Image>>,
    asset_server: Res<AssetServer>,
    mut res_all_gltf_handles: ResMut<ResAllGltfHandles>,
    mut res_lat_lon_min_max: ResMut<ResLatLonMinMax>,
    mut res_parcel_buildings_paths_plants: ResMut<ResParcelBuildingsPathsPlants>,
    mut res_voxels: ResMut<ResVoxels>,
    plant_colors: ResMut<PlantColors>,
    mut res_args: ResMut<ResArgs>,
    opt_cfg: Res<AestheticOptConfig>,
    extras: SetupExtras,
) {
    // Unpacked here to stay within Bevy's 16-system-parameter limit.
    let SetupExtras { grass_mesh_and_material_handle: _, species_db } = extras;
    // hud
    if res_args.arg_what_to_do == "visualize"
        || res_args.arg_what_to_do == "visualize-depth"
        || res_args.arg_what_to_do == "visualize-voxels"
        || res_args.arg_what_to_do == "visualize-biomass-heatmap"
        || res_args.arg_what_to_do == "visualize-shadow-heatmap"
        || res_args.arg_what_to_do == "visualize-save"
        || res_args.arg_what_to_do == "visualize-save-voxels"
        || res_args.arg_what_to_do == "visualize-save-biomass-heatmap"
        || res_args.arg_what_to_do == "visualize-save-shadow-heatmap"
    {
        commands.spawn((
            HudText,
            Visibility::Visible,
            Text::new(res_args.arg_hud_text.clone()),
            TextFont { font_size: 15.0, ..default() },
            TextLayout::new_with_justify(JustifyText::Center),
            TextColor(Color::srgb(0.0 / 255.0, 79.0 / 255.0, 152.0 / 255.0)),
        ));
    }

    // plant scales

    // const HEDGE_SCALE: f32 = 0.1;
    // const FLOWER_SCALE: f32 = 2.0;
    // const GROUNDCOVER_SCALE: f32 = 0.3;

    // const BIGTREE_SCALE: f32        = 2.00;
    // const SMALLTREE_SCALE: f32      = 1.15;
    const BIGTREE_SCALE: f32        = 1.00;
    const SMALLTREE_SCALE: f32      = 0.80;
    
    const SHRUB_SCALE: f32          = 0.35;
    const SMALLTREE_1_SCALE: f32    = 0.8;
    const SMALLTREE_5_SCALE: f32    = 1.25;
    const SMALLTREE_10_SCALE: f32   = 1.00;
    const SMALLTREE_12_SCALE: f32   = 1.00;
    const SMALLTREE_13_SCALE: f32   = 0.90;
    const SMALLTREE_14_SCALE: f32   = 0.90;
    const SMALLTREE_17_SCALE: f32   = 1.00;
    const SMALLTREE_18_SCALE: f32   = 1.00;
    const SMALLTREE_19_SCALE: f32   = 1.00;
    const SMALLTREE_20_SCALE: f32   = 1.00;
    const SMALLTREE_21_SCALE: f32   = 1.00;
    const SMALLTREE_23_SCALE: f32   = 1.05;
    const SMALLTREE_24_SCALE: f32   = 1.25;
    const SMALLTREE_25_SCALE: f32   = 1.20;
    const SMALLTREE_26_SCALE: f32   = 1.30;
    const SMALLTREE_27_SCALE: f32   = 1.25;
    const SMALLTREE_28_SCALE: f32   = 1.10;
    const SMALLTREE_29_SCALE: f32   = 1.25;
    const SMALLTREE_30_SCALE: f32   = 0.70;

    // Asset scaling:
    // - Each model has a known real bounding size in (X, Y, Z) at Transform scale = 1.
    // - We define a baseline height of 10, then apply the per-type scale multiplier (e.g. SMALLTREE_SCALE=1.15),
    //   and use that to derive reference dimensions for JSON multipliers.
    const BASELINE_HEIGHT: f32 = 10.0;
    fn ref_dims_from_asset_dims(asset_dims_xyz: (f32, f32, f32), type_scale: f32) -> (f32, f32, f32) {
        let (x, y, z) = asset_dims_xyz;
        let s = (BASELINE_HEIGHT / y) * type_scale;
        (x * s, y * s, z * s)
    }
    fn model_dims_from_asset_dims(asset_dims_xyz: (f32, f32, f32)) -> (f32, f32) {
        let (x, y, z) = asset_dims_xyz;
        (x.max(z), y)
    }
    fn model_info_from_asset_dims(
        name: &'static str,
        handle: Handle<Scene>,
        class: PlantClass,
        asset_dims_xyz: (f32, f32, f32),
    ) -> PlantModelInfo {
        let (x, y, z) = asset_dims_xyz;
        let w = x.max(z);
        let h = y;
        let eps = 1e-6_f32;
        PlantModelInfo {
            name,
            handle,
            base_x: x,
            base_y: y,
            base_z: z,
            base_width: w,
            base_height: h,
            aspect_x_over_y: x / y.max(eps),
            aspect_z_over_y: z / y.max(eps),
            aspect_w_over_h: w / h.max(eps),
            class,
        }
    }

    // Real asset sizes (X, Y, Z).
    let bigtree_asset = (14.865311_f32, 20.040718_f32, 12.485012_f32);
    let smalltree_asset = (2.5798197_f32, 3.9998558_f32, 2.5349846_f32);
    let shrub_asset = (2.3151407_f32, 1.7140937_f32, 2.356102_f32);
    let smalltree_1_asset = smalltree_asset;
    let smalltree_5_asset = (6.244012_f32, 6.9855714_f32, 4.7650375_f32);
    let smalltree_10_asset = (8.378016_f32, 11.44456_f32, 9.856644_f32);
    let smalltree_12_asset = smalltree_10_asset;
    let smalltree_13_asset = (3.7817087_f32, 5.4628825_f32, 4.000736_f32);
    let smalltree_14_asset = smalltree_13_asset;
    let smalltree_17_asset = smalltree_asset;
    let smalltree_18_asset = smalltree_asset;
    let smalltree_19_asset = smalltree_asset;
    let smalltree_20_asset = smalltree_asset;
    let smalltree_21_asset = smalltree_asset;
    let smalltree_23_asset = (5.8304224_f32, 6.9864826_f32, 6.9510612_f32);
    let smalltree_24_asset = (3.7809105_f32, 5.8810315_f32, 3.858284_f32);
    let smalltree_25_asset = (6.946273_f32, 5.822054_f32, 6.984539_f32);
    let smalltree_26_asset = (10.922796_f32, 11.170161_f32, 11.117119_f32);
    let smalltree_27_asset = (12.742742_f32, 7.5470057_f32, 12.529938_f32);
    let smalltree_28_asset = (5.743386_f32, 6.4679856_f32, 6.1828575_f32);
    let smalltree_29_asset = smalltree_23_asset;
    let smalltree_30_asset = (0.3947773_f32, 0.9704646_f32, 0.39648056_f32);

    // Reference dimensions used by JSON multipliers (scale_radius/scale_height).
    let (bigtree_ref_x, bigtree_ref_y, bigtree_ref_z) = ref_dims_from_asset_dims(bigtree_asset, BIGTREE_SCALE);
    let (smalltree_ref_x, smalltree_ref_y, smalltree_ref_z) = ref_dims_from_asset_dims(smalltree_asset, SMALLTREE_SCALE);
    let (shrub_ref_x, shrub_ref_y, shrub_ref_z) = ref_dims_from_asset_dims(shrub_asset, SHRUB_SCALE);
    let (smalltree_1_ref_x, smalltree_1_ref_y, smalltree_1_ref_z) = ref_dims_from_asset_dims(smalltree_1_asset, SMALLTREE_1_SCALE);
    let (smalltree_5_ref_x, smalltree_5_ref_y, smalltree_5_ref_z) = ref_dims_from_asset_dims(smalltree_5_asset, SMALLTREE_5_SCALE);
    let (smalltree_10_ref_x, smalltree_10_ref_y, smalltree_10_ref_z) = ref_dims_from_asset_dims(smalltree_10_asset, SMALLTREE_10_SCALE);
    let (smalltree_12_ref_x, smalltree_12_ref_y, smalltree_12_ref_z) = ref_dims_from_asset_dims(smalltree_12_asset, SMALLTREE_12_SCALE);
    let (smalltree_13_ref_x, smalltree_13_ref_y, smalltree_13_ref_z) = ref_dims_from_asset_dims(smalltree_13_asset, SMALLTREE_13_SCALE);
    let (smalltree_14_ref_x, smalltree_14_ref_y, smalltree_14_ref_z) = ref_dims_from_asset_dims(smalltree_14_asset, SMALLTREE_14_SCALE);
    let (smalltree_17_ref_x, smalltree_17_ref_y, smalltree_17_ref_z) = ref_dims_from_asset_dims(smalltree_17_asset, SMALLTREE_17_SCALE);
    let (smalltree_18_ref_x, smalltree_18_ref_y, smalltree_18_ref_z) = ref_dims_from_asset_dims(smalltree_18_asset, SMALLTREE_18_SCALE);
    let (smalltree_19_ref_x, smalltree_19_ref_y, smalltree_19_ref_z) = ref_dims_from_asset_dims(smalltree_19_asset, SMALLTREE_19_SCALE);
    let (smalltree_20_ref_x, smalltree_20_ref_y, smalltree_20_ref_z) = ref_dims_from_asset_dims(smalltree_20_asset, SMALLTREE_20_SCALE);
    let (smalltree_21_ref_x, smalltree_21_ref_y, smalltree_21_ref_z) = ref_dims_from_asset_dims(smalltree_21_asset, SMALLTREE_21_SCALE);
    let (smalltree_23_ref_x, smalltree_23_ref_y, smalltree_23_ref_z) = ref_dims_from_asset_dims(smalltree_23_asset, SMALLTREE_23_SCALE);
    let (smalltree_24_ref_x, smalltree_24_ref_y, smalltree_24_ref_z) = ref_dims_from_asset_dims(smalltree_24_asset, SMALLTREE_24_SCALE);
    let (smalltree_25_ref_x, smalltree_25_ref_y, smalltree_25_ref_z) = ref_dims_from_asset_dims(smalltree_25_asset, SMALLTREE_25_SCALE);
    let (smalltree_26_ref_x, smalltree_26_ref_y, smalltree_26_ref_z) = ref_dims_from_asset_dims(smalltree_26_asset, SMALLTREE_26_SCALE);
    let (smalltree_27_ref_x, smalltree_27_ref_y, smalltree_27_ref_z) = ref_dims_from_asset_dims(smalltree_27_asset, SMALLTREE_27_SCALE);
    let (smalltree_28_ref_x, smalltree_28_ref_y, smalltree_28_ref_z) = ref_dims_from_asset_dims(smalltree_28_asset, SMALLTREE_28_SCALE);
    let (smalltree_29_ref_x, smalltree_29_ref_y, smalltree_29_ref_z) = ref_dims_from_asset_dims(smalltree_29_asset, SMALLTREE_29_SCALE);
    let (smalltree_30_ref_x, smalltree_30_ref_y, smalltree_30_ref_z) = ref_dims_from_asset_dims(smalltree_30_asset, SMALLTREE_30_SCALE);

    // Note: model dimensions (width/height) and aspect ratios are now stored per-asset in `PlantModelInfo`.


    // 3d model assets

    let bigtree_handle: Handle<Scene> = asset_server.load(GltfAssetLabel::Scene(0).from_asset("models/bigtree/PlatanusXAcerifolia.gltf"));
    let smalltree_handle: Handle<Scene> = asset_server.load(GltfAssetLabel::Scene(0).from_asset("models/smalltree/Acer_Platanoides.gltf"));
    let shrub_handle: Handle<Scene> = asset_server.load(GltfAssetLabel::Scene(0).from_asset("models/shrub/Cornus_Alba.gltf"));
    // let hedge_handle: Handle<Scene> = asset_server.load(GltfAssetLabel::Scene(0).from_asset("models/hedge/scene.gltf"));
    // let groundcover_handle: Handle<Scene> = asset_server.load(GltfAssetLabel::Scene(0).from_asset("models/groundcover/scene.gltf"));
    let flower_handle: Handle<Scene> = asset_server.load(GltfAssetLabel::Scene(0).from_asset("models/flower/flower.gltf"));
    
    let smalltree_1_handle: Handle<Scene> = asset_server.load(GltfAssetLabel::Scene(0).from_asset("models/smalltree_1/Acer_Freemani.gltf"));
    // let smalltree_5_handle: Handle<Scene> = asset_server.load(GltfAssetLabel::Scene(0).from_asset("models/smalltree_5/PlatanusXAcerifolia.gltf"));
    let smalltree_5_handle: Handle<Scene> = asset_server.load(GltfAssetLabel::Scene(0).from_asset("models/smalltree_5_alt/PlatanusXAcerifolia.gltf"));
    // let smalltree_10_handle: Handle<Scene> = asset_server.load(GltfAssetLabel::Scene(0).from_asset("models/smalltree_10/AcerCampestre.gltf"));
    let smalltree_10_handle: Handle<Scene> = asset_server.load(GltfAssetLabel::Scene(0).from_asset("models/smalltree_10_alt/AcerCampestre.gltf"));
    let smalltree_12_handle: Handle<Scene> = asset_server.load(GltfAssetLabel::Scene(0).from_asset("models/smalltree_12/AcerCampestre.gltf"));
    let smalltree_13_handle: Handle<Scene> = asset_server.load(GltfAssetLabel::Scene(0).from_asset("models/smalltree_13/AcerMonspessulanum.gltf"));
    let smalltree_14_handle: Handle<Scene> = asset_server.load(GltfAssetLabel::Scene(0).from_asset("models/smalltree_14/AcerMonspessulanum.gltf"));
    let smalltree_17_handle: Handle<Scene> = asset_server.load(GltfAssetLabel::Scene(0).from_asset("models/smalltree_17/AcerOpalus.gltf"));
    let smalltree_18_handle: Handle<Scene> = asset_server.load(GltfAssetLabel::Scene(0).from_asset("models/smalltree_18/AcerOpalus.gltf"));
    let smalltree_19_handle: Handle<Scene> = asset_server.load(GltfAssetLabel::Scene(0).from_asset("models/smalltree_19/AcerOpalus.gltf"));
    let smalltree_20_handle: Handle<Scene> = asset_server.load(GltfAssetLabel::Scene(0).from_asset("models/smalltree_20/AcerOpalus.gltf"));
    let smalltree_21_handle: Handle<Scene> = asset_server.load(GltfAssetLabel::Scene(0).from_asset("models/smalltree_21/AcerCappadocicum.gltf"));

    let smalltree_23_handle: Handle<Scene> = asset_server.load(GltfAssetLabel::Scene(0).from_asset("models/smalltree_23/FBX_EU55_QuercusPubescens_2.gltf"));
    let smalltree_24_handle: Handle<Scene> = asset_server.load(GltfAssetLabel::Scene(0).from_asset("models/smalltree_24/FBX_WE19_ThujaPlicata_2.gltf"));
    // let smalltree_25_handle: Handle<Scene> = asset_server.load(GltfAssetLabel::Scene(0).from_asset("models/smalltree_25/FBX_EU14_QuercusRobur_1.gltf"));
    let smalltree_25_handle: Handle<Scene> = asset_server.load(GltfAssetLabel::Scene(0).from_asset("models/smalltree_25_alt/FBX_EU14_QuercusRobur_1.gltf"));
    let smalltree_26_handle: Handle<Scene> = asset_server.load(GltfAssetLabel::Scene(0).from_asset("models/smalltree_26/FBX_EU22_AbiesNordmanniana_3.gltf"));
    let smalltree_27_handle: Handle<Scene> = asset_server.load(GltfAssetLabel::Scene(0).from_asset("models/smalltree_27/FBX_ML13_PinusPinaster_3.gltf"));
    let smalltree_28_handle: Handle<Scene> = asset_server.load(GltfAssetLabel::Scene(0).from_asset("models/smalltree_28/FBX_ML12_PinusHalepensis_3.gltf"));
    let smalltree_29_handle: Handle<Scene> = asset_server.load(GltfAssetLabel::Scene(0).from_asset("models/smalltree_29/FBX_EU30_LarixDecidua_1.gltf"));
    let smalltree_30_handle: Handle<Scene> = asset_server.load(GltfAssetLabel::Scene(0).from_asset("models/smalltree_30/FBX_EU28_juniperusCommunis_2.gltf"));
    
    res_all_gltf_handles.all_gltf_handles = vec!(
        bigtree_handle.clone(),
        smalltree_handle.clone(),
        shrub_handle.clone(),
        // hedge_handle.clone(),
        // groundcover_handle.clone(),
        flower_handle.clone(),
        
        smalltree_1_handle.clone(),
        smalltree_5_handle.clone(),
        smalltree_10_handle.clone(),
        smalltree_12_handle.clone(),
        smalltree_13_handle.clone(),
        smalltree_14_handle.clone(),
        smalltree_17_handle.clone(),
        smalltree_18_handle.clone(),
        smalltree_19_handle.clone(),
        smalltree_20_handle.clone(),
        smalltree_21_handle.clone(),
        
        smalltree_23_handle.clone(),
        smalltree_24_handle.clone(),
        smalltree_25_handle.clone(),
        smalltree_26_handle.clone(),
        smalltree_27_handle.clone(),
        smalltree_28_handle.clone(),
        smalltree_29_handle.clone(),
        smalltree_30_handle.clone(),
    );

    // min max

    // Bounds
    //
    // IMPORTANT:
    // We compute bounds from the *parcel geometry* (parcel + paths + buildings + streets) only.
    // Do NOT include plants in the min/max, otherwise a single mis-detected plant outside the
    // parcel will rescale/shift the whole scene and create mismatches between:
    // - the empty-parcel render (used as input to the image generator)
    // - the final visualization render (parcel + detected plants)
    //
    // Plants will be normalized using geometry bounds; plants outside the parcel will remain
    // outside (instead of warping the parcel to "fit" them).
    
    let mut min_lat = f32::MAX;
    let mut max_lat = f32::MIN;
    let mut min_lon = f32::MAX;
    let mut max_lon = f32::MIN;

    let mut plants_min_lat = f32::MAX;
    let mut plants_max_lat = f32::MIN;
    let mut plants_min_lon = f32::MAX;
    let mut plants_max_lon = f32::MIN;

    // plants from json

    let mut plants: Vec<(String, f32, f32, f32, f32, f32)> = Vec::new();
    let mut rng = rand::rngs::StdRng::seed_from_u64(1);

    let shrub_choices = [
        "shrub",
        "shrub",

        "smalltree_10", // make a smaller alternative 3d model
        "smalltree_12", // make a smaller alternative 3d model
    ];
    let smalltree_choices = [
        "smalltree_1",
        // "smalltree_1",
        // "smalltree_1",
        // "smalltree_1",
        // "smalltree_1",
        // "smalltree_1",
        // "smalltree_1",
        // "smalltree_1",
        // "smalltree_1",

        "smalltree",
        "smalltree_13",
        "smalltree_14",
        "smalltree_17",
        "smalltree_18",
        "smalltree_19",
        "smalltree_20",
        "smalltree_21",
        "smalltree_25", // make a smaller alternative 3d model
    ];
    let conifer_choices = [
        "smalltree_24",
        // "smalltree_24",
        // "smalltree_24",
        // "smalltree_24",
        // "smalltree_24",

        "smalltree_23",
        "smalltree_26",
        "smalltree_28",
        "smalltree_29",
        "smalltree_30",

        // "smalltree_27",
    ];
    let bigtree_choices = [
        "bigtree",
        "bigtree",
        "bigtree",

        "smalltree_5", // make a smaller alternative 3d model
    ];

    let plants_json_file_path = res_args.arg_plants_json.clone();
    if plants_json_file_path.ends_with(".geojson") {
        // City-scale GeoJSON layout (paper Fig. "City-scale vegetation placement"):
        // a FeatureCollection of point features with `type_name`/`scale`
        // properties, as produced by the VLM pipeline's dot detector for
        // district-sized areas. Generic class names are randomized to species
        // variants and scales receive Perlin-modulated variation, which gives
        // the large-scale renders their natural look. The RNG is seeded, so
        // renders are repeatable.
        let plants_json_file = File::open(&plants_json_file_path).unwrap_or_else(|e| {
            panic!("cannot open plants JSON {plants_json_file_path:?}: {e}")
        });
        let plants_json_reader = BufReader::new(plants_json_file);
        let plants_json_data: Value = serde_json::from_reader(plants_json_reader).unwrap();

        let perlin = Perlin::new(1);

        if let Some(features) = plants_json_data["features"].as_array() {
            for feature in features {
                let props = &feature["properties"];

                let type_name = props.get("type_name").and_then(|v| v.as_str()).unwrap().to_string();
                let type_name = match type_name.as_str() {
                    "shrub" =>      shrub_choices.choose(&mut rng).unwrap().to_string(),
                    "smalltree" =>  smalltree_choices.choose(&mut rng).unwrap().to_string(),
                    "bigtree" =>    bigtree_choices.choose(&mut rng).unwrap().to_string(),
                    "conifer" =>    conifer_choices.choose(&mut rng).unwrap().to_string(),
                    _ =>            type_name,
                };
                let mut scale = props.get("scale").and_then(|v| v.as_f64()).unwrap() as f32 * 2.0;
                let rotation: f32 = rng.random_range(1.0..360.0);

                let coords = &feature["geometry"]["coordinates"];
                let lon = (coords[0].as_f64().unwrap() as f32).abs();
                let lat = (coords[1].as_f64().unwrap() as f32).abs();

                if lat < min_lat { min_lat = lat; }
                if lat > max_lat { max_lat = lat; }
                if lon < min_lon { min_lon = lon; }
                if lon > max_lon { max_lon = lon; }

                // Perlin-modulated scale variation over the district.
                let frequency = 1000.0;
                let noise_value = perlin.get([lon as f64 * frequency, lat as f64 * frequency]);
                if noise_value > 0.0 {
                    if type_name == "bigtree" {
                        scale *= (noise_value + 2.0) as f32;
                    } else {
                        scale *= (noise_value + 1.0) as f32;
                    }
                } else {
                    scale *= rng.random_range(0.80..1.20);
                }

                plants.push((type_name, lat, lon, scale, scale, rotation));
            }
        }
    } else if !plants_json_file_path.is_empty() {
        // Standard plant-instance JSON ({"plants": [{type_name, lat, lon,
        // scale | scale_radius/scale_height, rotation}, ...]}). Loading is
        // fully deterministic - required for reproducible optimizer runs.
        let plants_json_file = File::open(&plants_json_file_path).unwrap_or_else(|e| {
            panic!("cannot open plants JSON {plants_json_file_path:?}: {e}")
        });
        let plants_json_reader = BufReader::new(plants_json_file);
        let plants_json_data: Value = serde_json::from_reader(plants_json_reader).unwrap();

        let plants_data = plants_json_data.get("plants").and_then(|v| v.as_array()).unwrap();

        for plant_data in plants_data {
            let type_name = plant_data.get("type_name").and_then(|v| v.as_str()).unwrap().to_string();
            let lat = (plant_data.get("lat").and_then(|v| v.as_f64()).unwrap() as f32).abs();
            let lon = (plant_data.get("lon").and_then(|v| v.as_f64()).unwrap() as f32).abs();
            let scale = plant_data.get("scale").and_then(|v| v.as_f64());
            let scale_radius = plant_data.get("scale_radius").and_then(|v| v.as_f64()).or(scale);
            let scale_height = plant_data.get("scale_height").and_then(|v| v.as_f64()).or(scale);
            let scale_radius = scale_radius.unwrap() as f32;
            let scale_height = scale_height.unwrap() as f32;
            let rotation = plant_data.get("rotation").and_then(|v| v.as_f64()).unwrap() as f32;

            plants.push((type_name, lat, lon, scale_radius, scale_height, rotation));

            // Track plant bounds for diagnostics only: scene bounds and the
            // world transform are derived from the parcel geometry alone, so
            // stray detections cannot shift the coordinate frame.
            if lat < plants_min_lat { plants_min_lat = lat; }
            if lat > plants_max_lat { plants_max_lat = lat; }
            if lon < plants_min_lon { plants_min_lon = lon; }
            if lon > plants_max_lon { plants_max_lon = lon; }
        }
    }

    // parcel from json

    let parcel_json_file_path = res_args.arg_parcel_json.clone();
    let parcel_json_file = File::open(&parcel_json_file_path).unwrap_or_else(|e| {
        panic!("cannot open parcel JSON {parcel_json_file_path:?}: {e}")
    });
    let parcel_json_reader = BufReader::new(parcel_json_file);
    let parcel_json_data: Value = serde_json::from_reader(parcel_json_reader).unwrap();

    let mut parcel: Vec<(f32, f32)> = Vec::new();
    let parcel_data = parcel_json_data.get("parcel").and_then(|v| v.as_array()).unwrap();
    for parcel_point in parcel_data {
        let lat = (parcel_point.get("lat").and_then(|v| v.as_f64()).unwrap() as f32).abs();
        let lon = (parcel_point.get("lon").and_then(|v| v.as_f64()).unwrap() as f32).abs();

        parcel.push((lat, lon));

        if lat < min_lat { min_lat = lat; }
        if lat > max_lat { max_lat = lat; }
        if lon < min_lon { min_lon = lon; }
        if lon > max_lon { max_lon = lon; }
    }

    // paths from json

    let mut paths: Vec<Vec<(f32, f32)>> = Vec::new();
    if let Some(paths_data) = parcel_json_data.get("paths").and_then(|v| v.as_array()) {
        for path_data in paths_data {
            let mut path: Vec<(f32, f32)> = Vec::new();
            let Some(points) = path_data.as_array() else { continue };
            for path_point in points.iter() {
                let (Some(lat), Some(lon)) = (
                    path_point.get("lat").and_then(|v| v.as_f64()),
                    path_point.get("lon").and_then(|v| v.as_f64()),
                ) else {
                    continue;
                };
                let lat = (lat as f32).abs();
                let lon = (lon as f32).abs();

                path.push((lat, lon));

                if lat < min_lat { min_lat = lat; }
                if lat > max_lat { max_lat = lat; }
                if lon < min_lon { min_lon = lon; }
                if lon > max_lon { max_lon = lon; }
            }
            if !path.is_empty() {
                paths.push(path);
            }
        }
    }

    // buildings from json

    let mut buildings: Vec<Vec<(f32, f32)>> = Vec::new();
    if let Some(buildings_data) = parcel_json_data.get("buildings").and_then(|v| v.as_array()) {
        for building_data in buildings_data {
            let mut building: Vec<(f32, f32)> = Vec::new();
            let Some(points) = building_data.as_array() else { continue };
            for building_point in points.iter() {
                let (Some(lat), Some(lon)) = (
                    building_point.get("lat").and_then(|v| v.as_f64()),
                    building_point.get("lon").and_then(|v| v.as_f64()),
                ) else {
                    continue;
                };
                let lat = (lat as f32).abs();
                let lon = (lon as f32).abs();

                building.push((lat, lon));

                if lat < min_lat { min_lat = lat; }
                if lat > max_lat { max_lat = lat; }
                if lon < min_lon { min_lon = lon; }
                if lon > max_lon { max_lon = lon; }
            }
            if !building.is_empty() {
                buildings.push(building);
            }
        }
    }

    // streets from json

    // let mut streets: Vec<Vec<(f32, f32)>> = Vec::new();
    // let mut parse_f32 = |v: &Value| -> Option<f32> {
    //     if let Some(n) = v.as_f64() {
    //         return Some(n as f32);
    //     }
    //     if let Some(s) = v.as_str() {
    //         return s.trim().parse::<f32>().ok();
    //     }
    //     None
    // };

    // if let Some(streets_data) = parcel_json_data.get("streets").and_then(|v| v.as_array()) {
    //     for street_data in streets_data {
    //         let mut street: Vec<(f32, f32)> = Vec::new();
    //         let Some(points) = street_data.as_array() else { continue };
    //         for street_point in points.iter() {
    //             let (Some(lat), Some(lon)) = (
    //                 street_point.get("lat").and_then(|v| parse_f32(v)),
    //                 street_point.get("lon").and_then(|v| parse_f32(v)),
    //             ) else {
    //                 continue;
    //             };

    //             let lat = lat.abs();
    //             let lon = lon.abs();

    //             street.push((lat, lon));

    //             if lat < min_lat { min_lat = lat; }
    //             if lat > max_lat { max_lat = lat; }
    //             if lon < min_lon { min_lon = lon; }
    //             if lon > max_lon { max_lon = lon; }
    //         }
    //         if !street.is_empty() {
    //             streets.push(street);
    //         }
    //     }
    // }

    // lines from json

    let mut lines: Vec<(String, String, String, String, String, String, String, String, Vec<(f32, f32)>)> = Vec::new();

    // Optional city-context sidecar: OSM line features (roads, waterways,
    // barriers, rails) rendered around the parcel for the city-scale figures.
    // Looked up as `<parcel-stem>-lines.geojson` next to the parcel JSON and
    // skipped when absent.
    let lines_json_file_path = sidecar_path(&res_args.arg_parcel_json, "-lines.geojson");
    let lines_json_data: Value = match File::open(&lines_json_file_path) {
        Ok(f) => serde_json::from_reader(BufReader::new(f)).unwrap_or(Value::Null),
        Err(_) => Value::Null,
    };

    {
        if let Some(features) = lines_json_data["features"].as_array() {
            for feature in features {
                let properties: &Value = &feature["properties"];

                let osm_id = properties["osm_id"].as_str().unwrap_or("").to_string();
                let name = properties["name"].as_str().unwrap_or("").to_string();
                let highway = properties["highway"].as_str().unwrap_or("").to_string();
                let waterway = properties["waterway"].as_str().unwrap_or("").to_string();
                let aerialway = properties["aerialway"].as_str().unwrap_or("").to_string();
                let barrier = properties["barrier"].as_str().unwrap_or("").to_string();
                let man_made = properties["man_made"].as_str().unwrap_or("").to_string();
                let railway = properties["railway"].as_str().unwrap_or("").to_string();

                let mut coordinates_vec: Vec<(f32, f32)> = Vec::new();
                let geometry = &feature["geometry"];

                if let Some(coordinates) = geometry["coordinates"].as_array() {
                    for coordinate in coordinates {
                        let lon = coordinate[0].as_f64().unwrap();
                        let lat = coordinate[1].as_f64().unwrap();

                        let lat = (lat as f32).abs();
                        let lon = (lon as f32).abs();

                        if lat < min_lat {
                            min_lat = lat;
                        }
                        if lat > max_lat {
                            max_lat = lat;
                        }
                        if lon < min_lon {
                            min_lon = lon;
                        }
                        if lon > max_lon {
                            max_lon = lon;
                        }

                        coordinates_vec.push((lat, lon));
                    }
                }

                lines.push((
                    osm_id,
                    name,
                    highway,
                    waterway,
                    aerialway,
                    barrier,
                    man_made,
                    railway,
                    coordinates_vec,
                ));
            }
        }
    }

    // water from json

    let mut waters: Vec<Vec<(f32, f32)>> = Vec::new();

    // Optional city-context sidecar: water polygons (`<parcel-stem>-water.geojson`).
    let water_json_file_path = sidecar_path(&res_args.arg_parcel_json, "-water.geojson");
    let water_json_data: Value = match File::open(&water_json_file_path) {
        Ok(f) => serde_json::from_reader(BufReader::new(f)).unwrap_or(Value::Null),
        Err(_) => Value::Null,
    };

    {
        if let Some(features) = water_json_data["features"].as_array() {
            for feature in features {
                let mut water = Vec::<(f32, f32)>::new();

                let coords = &feature["geometry"]["coordinates"];

                for polygon in coords.as_array().unwrap() {
                    for ring in polygon.as_array().unwrap() {
                        for point in ring.as_array().unwrap() {
                            let lon = point[0].as_f64().unwrap();
                            let lat = point[1].as_f64().unwrap();

                            let lat = (lat as f32).abs();
                            let lon = (lon as f32).abs();

                            if lat < min_lat { min_lat = lat; }
                            if lat > max_lat { max_lat = lat; }
                            if lon < min_lon { min_lon = lon; }
                            if lon > max_lon { max_lon = lon; }

                            water.push((lat, lon));
                        }
                    }
                }

                waters.push(water);
            }
        }
    }

    // println!("water: {:#?}", water);

    println!("--------------------");
    println!("geometry min/max (parcel + paths + buildings + streets)");
    println!("--------------------");
    println!("min_lat: {min_lat}");
    println!("max_lat: {max_lat}");
    println!("min_lon: {min_lon}");
    println!("max_lon: {max_lon}");
    println!("--------------------");

    res_lat_lon_min_max.min_lat = min_lat;
    res_lat_lon_min_max.max_lat = max_lat;
    res_lat_lon_min_max.min_lon = min_lon;
    res_lat_lon_min_max.max_lon = max_lon;

    if res_args.max_width_or_height == -1.0 {
        let meters_per_deg_lat = 111_320.0;

        let delta_lat = max_lat - min_lat;
        let delta_lon = max_lon - min_lon;

        let avg_lat = (min_lat + max_lat) / 2.0;
        let avg_lat_rad = avg_lat.to_radians();

        let meters_per_deg_lon = meters_per_deg_lat * avg_lat_rad.cos();

        let ns_distance = delta_lat.abs() * meters_per_deg_lat;
        let ew_distance = delta_lon.abs() * meters_per_deg_lon;

        // println!("delta_lon: {}, ew_distance: {}", delta_lon, ew_distance);

        let max_width_or_height = ns_distance.max(ew_distance).trunc();

        // Guard against parcels in local metric coordinates: interpreting
        // meters as degrees yields a "world" thousands of kilometers wide and
        // the voxel-grid allocation would exhaust system memory. Sites larger
        // than this bound must pass an explicit --garden-size.
        const MAX_DERIVED_WORLD_M: f64 = 10_000.0;
        if max_width_or_height as f64 > MAX_DERIVED_WORLD_M {
            panic!(
                "Derived world size {:.0} m exceeds {} m. The parcel is probably in local \
                 metric coordinates, not WGS84 degrees; pass an explicit world size with \
                 --garden-size <meters>.",
                max_width_or_height, MAX_DERIVED_WORLD_M
            );
        }

        res_args.width = ew_distance;
        res_args.height = ns_distance;
        res_args.max_width_or_height = max_width_or_height;
        res_voxels.grid_x_and_z = max_width_or_height as usize;

        println!("res_args.width: {}", res_args.width);
        println!("res_args.height: {}", res_args.height);
    }

    // plants normalized

    let plants_normalized: Vec<_> = plants
    .iter()
    .map(
        |(
            type_name,
            lat,
            lon,
            scale_radius,
            scale_height,
            rotation,
        )| (
            type_name.clone(),
            ((*lat - min_lat) / (max_lat - min_lat)) * res_args.height
                - res_args.height / 2.0,
            ((*lon - min_lon) / (max_lon - min_lon)) * res_args.width
                - res_args.width / 2.0,
            *scale_radius,
            *scale_height,
            *rotation,
        ),
    )
    .collect();

    // println!("--------------------");
    // println!("plants_normalized");
    // println!("--------------------");
    // for (_, lat, lon, _, _) in plants_normalized.iter() {
    //     println!("\"lat\": {}, \"lon\": {}", lat, lon);
    // }
    // println!("--------------------");

    // parcel normalized

    let parcel_normalized: Vec<_> = parcel
        .iter()
        .map(
            |(lat, lon)|
            (
                ((*lat - min_lat) / (max_lat - min_lat)) * res_args.height - res_args.height / 2.0, 
                ((*lon - min_lon) / (max_lon - min_lon)) * res_args.width - res_args.width / 2.0, 
            )
        )
        .collect();

    // println!("--------------------");
    // println!("parcel_normalized");
    // println!("--------------------");
    // for (lat, lon) in parcel_normalized.iter() {
    //     println!("\"lat\": {}, \"lon\": {}", lat, lon);
    // }
    // println!("--------------------");

    // buildings normalized

    let buildings_normalized: Vec<_> = buildings
        .iter()
        .map(|building|
            building.iter().map(
                |(lat, lon)|
                (
                    ((*lat - min_lat) / (max_lat - min_lat)) * res_args.height - res_args.height / 2.0, 
                    ((*lon - min_lon) / (max_lon - min_lon)) * res_args.width - res_args.width / 2.0, 
                )
            )
            .collect::<Vec<_>>()
        )
        .collect();

    // path normalized

    let paths_normalized: Vec<_> = paths
        .iter()
        .map(|path|
            path.iter().map(
                |(lat, lon)|
                (
                    ((*lat - min_lat) / (max_lat - min_lat)) * res_args.height - res_args.height / 2.0, 
                    ((*lon - min_lon) / (max_lon - min_lon)) * res_args.width - res_args.width / 2.0, 
                )
            )
            .collect::<Vec<_>>()
        )
        .collect();

    // println!("--------------------");
    // println!("path_normalized");
    // println!("--------------------");
    // for (lat, lon) in path_normalized.iter() {
    //     println!("\"lat\": {}, \"lon\": {}", lat, lon);
    // }
    // println!("--------------------");

    // path normalized

    // let mut streets_normalized: Vec<_> = streets
    //     .iter()
    //     .map(|path|
    //         path.iter().map(
    //             |(lat, lon)|
    //             (
    //                 ((*lat - min_lat) / (max_lat - min_lat)) * res_args.height - res_args.height / 2.0, 
    //                 ((*lon - min_lon) / (max_lon - min_lon)) * res_args.width - res_args.width / 2.0, 
    //             )
    //         )
    //         .collect::<Vec<_>>()
    //     )
    //     .collect();

    // lines normalized

    let lines_normalized: Vec<_> = lines
    .iter()
    .map(|(a, b, c, d, e, f, g, h, path)| {
        (
            a.clone(),
            b.clone(),
            c.clone(),
            d.clone(),
            e.clone(),
            f.clone(),
            g.clone(),
            h.clone(),
            path.iter()
                .map(|(lat, lon)| {
                    (
                        ((*lat - min_lat) / (max_lat - min_lat)) * res_args.height - res_args.height / 2.0,
                        ((*lon - min_lon) / (max_lon - min_lon)) * res_args.width - res_args.width / 2.0,
                    )
                })
                .collect::<Vec<_>>(),
        )
    })
    .collect();

    // println!("--------------------");
    // println!("lines_normalized");
    // println!("--------------------");
    // for (_, _, _, _, _, _, _, _, line) in lines_normalized.iter() {
    //     for (lat, lon) in line.iter() {
    //         println!("\"lat\": {}, \"lon\": {}", lat, lon);
    //     }
    // }
    // println!("--------------------");

    // water normalised

    let waters_normalized: Vec<_> = waters
        .iter()
        .map(|water| {
            water.iter()
            .map(|(lat, lon)|
                (
                    ((*lat - min_lat) / (max_lat - min_lat)) * res_args.height - res_args.height / 2.0, 
                    ((*lon - min_lon) / (max_lon - min_lon)) * res_args.width - res_args.width / 2.0, 
                )
            )
            .collect::<Vec<_>>()
        })
        .collect();

    // insert resources

    res_parcel_buildings_paths_plants.parcel = parcel_normalized.clone();
    res_parcel_buildings_paths_plants.buildings = buildings_normalized.clone();
    res_parcel_buildings_paths_plants.paths = paths_normalized.clone();
    res_parcel_buildings_paths_plants.plants = plants_normalized.clone();

    // spawn floor

    if res_args.arg_what_to_do != "visualize"
        && res_args.arg_what_to_do != "visualize-depth"
        && res_args.arg_what_to_do != "visualize-voxels"
        && res_args.arg_what_to_do != "visualize-biomass-heatmap"
        && res_args.arg_what_to_do != "visualize-shadow-heatmap"
        && res_args.arg_what_to_do != "visualize-save"
        && res_args.arg_what_to_do != "visualize-save-voxels"
        && res_args.arg_what_to_do != "visualize-save-biomass-heatmap"
        && res_args.arg_what_to_do != "visualize-save-shadow-heatmap"
    {
        commands.spawn((
            Mesh3d(
                meshes.add(
                    Plane3d::default()
                        .mesh()
                        .size(res_args.width, res_args.height)
                        .subdivisions(10),
                ),
            ),
            MeshMaterial3d(standard_materials.add(bevy::prelude::Color::Srgba(color::palettes::css::DARK_GRAY))),
        ));
    }

    // spawn models
    let plant_model_catalog = PlantModelCatalog {
        shrub_models: vec![
            model_info_from_asset_dims("shrub", shrub_handle.clone(), PlantClass::Shrub, shrub_asset),
        ],
        smalltree_models: vec![
            model_info_from_asset_dims("smalltree", smalltree_handle.clone(), PlantClass::SmallTree, smalltree_asset),
            model_info_from_asset_dims("smalltree_1", smalltree_1_handle.clone(), PlantClass::SmallTree, smalltree_1_asset),
            model_info_from_asset_dims("smalltree_5", smalltree_5_handle.clone(), PlantClass::SmallTree, smalltree_5_asset),
            model_info_from_asset_dims("smalltree_10", smalltree_10_handle.clone(), PlantClass::SmallTree, smalltree_10_asset),
            model_info_from_asset_dims("smalltree_12", smalltree_12_handle.clone(), PlantClass::SmallTree, smalltree_12_asset),
            model_info_from_asset_dims("smalltree_13", smalltree_13_handle.clone(), PlantClass::SmallTree, smalltree_13_asset),
            model_info_from_asset_dims("smalltree_14", smalltree_14_handle.clone(), PlantClass::SmallTree, smalltree_14_asset),
            model_info_from_asset_dims("smalltree_17", smalltree_17_handle.clone(), PlantClass::SmallTree, smalltree_17_asset),
            model_info_from_asset_dims("smalltree_18", smalltree_18_handle.clone(), PlantClass::SmallTree, smalltree_18_asset),
            model_info_from_asset_dims("smalltree_19", smalltree_19_handle.clone(), PlantClass::SmallTree, smalltree_19_asset),
            model_info_from_asset_dims("smalltree_20", smalltree_20_handle.clone(), PlantClass::SmallTree, smalltree_20_asset),
            model_info_from_asset_dims("smalltree_21", smalltree_21_handle.clone(), PlantClass::SmallTree, smalltree_21_asset),
            model_info_from_asset_dims("smalltree_23", smalltree_23_handle.clone(), PlantClass::SmallTree, smalltree_23_asset),
            model_info_from_asset_dims("smalltree_24", smalltree_24_handle.clone(), PlantClass::SmallTree, smalltree_24_asset),
            model_info_from_asset_dims("smalltree_25", smalltree_25_handle.clone(), PlantClass::SmallTree, smalltree_25_asset),
            model_info_from_asset_dims("smalltree_26", smalltree_26_handle.clone(), PlantClass::SmallTree, smalltree_26_asset),
            model_info_from_asset_dims("smalltree_27", smalltree_27_handle.clone(), PlantClass::SmallTree, smalltree_27_asset),
            model_info_from_asset_dims("smalltree_28", smalltree_28_handle.clone(), PlantClass::SmallTree, smalltree_28_asset),
            model_info_from_asset_dims("smalltree_29", smalltree_29_handle.clone(), PlantClass::SmallTree, smalltree_29_asset),
            model_info_from_asset_dims("smalltree_30", smalltree_30_handle.clone(), PlantClass::SmallTree, smalltree_30_asset),
        ],
        bigtree_models: vec![
            model_info_from_asset_dims("bigtree", bigtree_handle.clone(), PlantClass::BigTree, bigtree_asset),
        ],
    };
    commands.insert_resource(plant_model_catalog.clone());

    for (i, plant) in plants_normalized.iter().enumerate() {
        let (type_name, lat, lon, scale_radius, scale_height, rotation) = plant;

        // Skip plants that are outside the parcel or inside the path.
        // Note: (lat, lon) is used as (z, x) in world space.
        let _plant_x = *lon;
        let _plant_z = *lat;
        let _is_inside_polygon = |x: f32, z: f32, polygon: &Vec<(f32, f32)>| -> bool {
            let mut inside = false;
            let n = polygon.len();
            if n < 3 {
                return false;
            }
            for j in 0..n {
                let (py1, px1) = polygon[j];
                let (py2, px2) = polygon[(j + 1) % n];
                // Ray casting for inside polygon
                if ((py1 > z) != (py2 > z)) && (x < (px2 - px1) * (z - py1) / (py2 - py1) + px1)
                {
                    inside = !inside;
                }
            }
            inside
        };
        // let is_inside_parcel = is_inside_polygon(plant_x, plant_z, &parcel_normalized);
        // if !is_inside_parcel {
        //     continue;
        // }
        // let is_inside_any_path = paths_normalized
        //     .iter()
        //     .any(|path_polygon| is_inside_polygon(plant_x, plant_z, path_polygon));
        // if is_inside_any_path {
        //     continue;
        // }

        // Reference dimensions: define the semantics of `scale_radius/scale_height` for this plant.
        // These are in WORLD units at JSON multipliers = 1.0 (baseline=10 and per-type scale applied).
        let (ref_width, ref_height, class): (f32, f32, PlantClass) = match type_name.as_str() {
            "shrub" => (shrub_ref_x.max(shrub_ref_z), shrub_ref_y, PlantClass::Shrub),
            "bigtree" => (bigtree_ref_x.max(bigtree_ref_z), bigtree_ref_y, PlantClass::BigTree),
            "smalltree" => (smalltree_ref_x.max(smalltree_ref_z), smalltree_ref_y, PlantClass::SmallTree),
            // Explicit types (kept for compatibility).
            "smalltree_1" => (smalltree_1_ref_x.max(smalltree_1_ref_z), smalltree_1_ref_y, PlantClass::SmallTree),
            "smalltree_5" => (smalltree_5_ref_x.max(smalltree_5_ref_z), smalltree_5_ref_y, PlantClass::SmallTree),
            "smalltree_10" => (smalltree_10_ref_x.max(smalltree_10_ref_z), smalltree_10_ref_y, PlantClass::SmallTree),
            "smalltree_12" => (smalltree_12_ref_x.max(smalltree_12_ref_z), smalltree_12_ref_y, PlantClass::SmallTree),
            "smalltree_13" => (smalltree_13_ref_x.max(smalltree_13_ref_z), smalltree_13_ref_y, PlantClass::SmallTree),
            "smalltree_14" => (smalltree_14_ref_x.max(smalltree_14_ref_z), smalltree_14_ref_y, PlantClass::SmallTree),
            "smalltree_17" => (smalltree_17_ref_x.max(smalltree_17_ref_z), smalltree_17_ref_y, PlantClass::SmallTree),
            "smalltree_18" => (smalltree_18_ref_x.max(smalltree_18_ref_z), smalltree_18_ref_y, PlantClass::SmallTree),
            "smalltree_19" => (smalltree_19_ref_x.max(smalltree_19_ref_z), smalltree_19_ref_y, PlantClass::SmallTree),
            "smalltree_20" => (smalltree_20_ref_x.max(smalltree_20_ref_z), smalltree_20_ref_y, PlantClass::SmallTree),
            "smalltree_21" => (smalltree_21_ref_x.max(smalltree_21_ref_z), smalltree_21_ref_y, PlantClass::SmallTree),
            "smalltree_23" => (smalltree_23_ref_x.max(smalltree_23_ref_z), smalltree_23_ref_y, PlantClass::SmallTree),
            "smalltree_24" => (smalltree_24_ref_x.max(smalltree_24_ref_z), smalltree_24_ref_y, PlantClass::SmallTree),
            "smalltree_25" => (smalltree_25_ref_x.max(smalltree_25_ref_z), smalltree_25_ref_y, PlantClass::SmallTree),
            "smalltree_26" => (smalltree_26_ref_x.max(smalltree_26_ref_z), smalltree_26_ref_y, PlantClass::SmallTree),
            "smalltree_27" => (smalltree_27_ref_x.max(smalltree_27_ref_z), smalltree_27_ref_y, PlantClass::SmallTree),
            "smalltree_28" => (smalltree_28_ref_x.max(smalltree_28_ref_z), smalltree_28_ref_y, PlantClass::SmallTree),
            "smalltree_29" => (smalltree_29_ref_x.max(smalltree_29_ref_z), smalltree_29_ref_y, PlantClass::SmallTree),
            "smalltree_30" => (smalltree_30_ref_x.max(smalltree_30_ref_z), smalltree_30_ref_y, PlantClass::SmallTree),
            _ => continue,
        };

        // Target dimensions from JSON multipliers in reference space.
        let target_width = *scale_radius * ref_width;
        let target_height = *scale_height * ref_height;

        let candidates = match class {
            PlantClass::Shrub => &plant_model_catalog.shrub_models,
            PlantClass::SmallTree => &plant_model_catalog.smalltree_models,
            PlantClass::BigTree => &plant_model_catalog.bigtree_models,
        };
        let chosen = pick_best_model(candidates, target_width, target_height).0;

        // Renormalize: keep target dimensions stable after swapping the underlying asset.
        let model_width = chosen.base_width;
        let model_height = chosen.base_height;
        let spawn_scale_radius = if model_width.abs() > 1e-9 { target_width / model_width } else { *scale_radius };
        let spawn_scale_height = if model_height.abs() > 1e-9 { target_height / model_height } else { *scale_height };

        // println!("spawn_scale_radius: {spawn_scale_radius}, spawn_scale_height: {spawn_scale_height}");

        // Per-instance attribute coefficients from the species database
        // (identity defaults when no database is configured).
        let plant_attributes = species_db
            .as_ref()
            .and_then(|db| db.find_by_model(chosen.name))
            .map(|(_, sp)| PlantAttributes {
                mat_id: sp.mat_id,
                k_shade: sp.mu[3] as f32,
                k_bio: sp.mu[4] as f32,
                k_ac: sp.mu[5] as f32,
            })
            .unwrap_or_default();

        commands.spawn((
            SceneRoot(chosen.handle.clone()),
            Transform::from_xyz(*lon, 0.0, *lat)
                .with_scale(Vec3::new(
                    spawn_scale_radius,
                    spawn_scale_height,
                    spawn_scale_radius,
                ))
                .with_rotation(Quat::from_rotation_y(rotation.to_radians())),
            plant_attributes,
            SegmaskMaterialIndex {
                index: i as i32 + 1,
            },
            PlantInstance {
                type_name: type_name.to_string(),
                json_index: i,
            },
            PlantScaleParams {
                original_json_scale_radius: *scale_radius as f64,
                original_json_scale_height: *scale_height as f64,
                ref_width: ref_width as f64,
                ref_height: ref_height as f64,
                class,
                model_width: model_width as f64,
                model_height: model_height as f64,
            },
            CompPlant,
        ));
    }

    // TODO: change that
    let res_args_clone = res_args.clone();

    if res_args.arg_what_to_do == "visualize"
        || res_args.arg_what_to_do == "visualize-voxels"
        || res_args.arg_what_to_do == "visualize-depth"
        || res_args.arg_what_to_do == "visualize-biomass-heatmap"
        || res_args.arg_what_to_do == "visualize-shadow-heatmap"
        || res_args.arg_what_to_do == "visualize-save"
        || res_args.arg_what_to_do == "visualize-save-voxels"
        || res_args.arg_what_to_do == "visualize-save-biomass-heatmap"
        || res_args.arg_what_to_do == "visualize-save-shadow-heatmap"
    {
        // spawn parcel polygon

        let parcel_polygon_points: Vec<Vec3> = parcel_normalized
            .iter()
            .map(|(x, y)| Vec3::new(*y,  0.000,  *x))
            .collect();
        let noise_parcel_polygon_points: Vec<Vec3> = parcel_normalized
            .iter()
            .map(|(x, y)| Vec3::new(*y,  0.001,  *x))
            .collect();
        let flower_patel_parcel_polygon_points: Vec<Vec3> = parcel_normalized
            .iter()
            .map(|(x, y)| Vec3::new(*y,  0.002,  *x))
            .collect();

        let parcel_polygon: Vec<f64> = parcel_polygon_points.iter()
            .flat_map(|v| vec![v.x as f64, v.z as f64])
            .collect();
        let parcel_num_vertices = parcel_polygon_points.len();

        let parcel_indices = earcut(&parcel_polygon, &Vec::new(), 2).unwrap();
        let mut parcel_indices: Vec<u32> = parcel_indices.into_iter().map(|i| i as u32).collect();
        for i in (0..parcel_indices.len()).step_by(3) {
            parcel_indices.swap(i + 1, i + 2);
        }
        let parcel_positions: Vec<[f32; 3]> = parcel_polygon_points
            .iter()
            .map(|v| [v.x, v.y, v.z])
            .collect();
        let noise_parcel_positions: Vec<[f32; 3]> = noise_parcel_polygon_points
            .iter()
            .map(|v| [v.x, v.y, v.z])
            .collect();
        let flower_patel_parcel_positions: Vec<[f32; 3]> = flower_patel_parcel_polygon_points
            .iter()
            .map(|v| [v.x, v.y, v.z])
            .collect();

        // let parcel_uvs: Vec<[f32; 2]> = parcel_polygon_points.iter().map(|v| {
        //     let u = (v.x + (res_args.width / 2.0)) / res_args.width;
        //     let v = (v.z + (res_args.height / 2.0)) / res_args.height;
        //     [u, v]
        // }).collect();

        let parcel_uvs: Vec<[f32; 2]> = parcel_polygon_points.iter().map(|v| {
            let u = v.x  / 10.0;
            let v = v.z / 10.0;
            [u, v]
            }).collect();

        let noise_parcel_uvs: Vec<[f32; 2]> = noise_parcel_polygon_points.iter().map(|v| {
            let u = v.x  / 150.0;
            let v = v.z / 150.0;
            [u, v]
            }).collect();

        let flower_patel_parcel_uvs: Vec<[f32; 2]> = flower_patel_parcel_polygon_points.iter().map(|v| {
            let u = v.x  / 20.0;
            let v = v.z / 20.0;
            [u, v]
            }).collect();

        let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD);
        mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, parcel_positions);
        mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0, 1.0, 0.0]; parcel_num_vertices]);
        mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, parcel_uvs);
        mesh.insert_indices(Indices::U32(parcel_indices.clone().into_iter().map(|i| i as u32).collect()));
        mesh.generate_tangents().unwrap();

        let mut noise_mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD);
        noise_mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, noise_parcel_positions);
        noise_mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0, 1.0, 0.0]; parcel_num_vertices]);
        noise_mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, noise_parcel_uvs);
        noise_mesh.insert_indices(Indices::U32(parcel_indices.clone().into_iter().map(|i| i as u32).collect()));
        noise_mesh.generate_tangents().unwrap();

        let mut flower_patel_mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD);
        flower_patel_mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, flower_patel_parcel_positions);
        flower_patel_mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0, 1.0, 0.0]; parcel_num_vertices]);
        flower_patel_mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, flower_patel_parcel_uvs);
        flower_patel_mesh.insert_indices(Indices::U32(parcel_indices.clone().into_iter().map(|i| i as u32).collect()));
        flower_patel_mesh.generate_tangents().unwrap();

        // // // //

        // --------------------------------------------------
        // ORIGINAL PARCEL POLYGON (THE HOLE)
        // --------------------------------------------------

        let hole_parcel_polygon_points: Vec<Vec3> = parcel_normalized
            .iter()
            .map(|(x, y)| Vec3::new(*y, 0.04, *x))
            .collect();

        // --------------------------------------------------
        // LARGE OUTER POLYGON
        // --------------------------------------------------

        let outer_boundary_size = 5000.0;

        let outer_boundary_polygon_points: Vec<Vec3> = vec![
            Vec3::new(-outer_boundary_size, 0.04, -outer_boundary_size),
            Vec3::new( outer_boundary_size, 0.04, -outer_boundary_size),
            Vec3::new( outer_boundary_size, 0.04,  outer_boundary_size),
            Vec3::new(-outer_boundary_size, 0.04,  outer_boundary_size),
        ];

        // --------------------------------------------------
        // EARCUT WANTS OPPOSITE WINDING
        // --------------------------------------------------

        let mut hole_reversed_polygon_points = hole_parcel_polygon_points.clone();
        hole_reversed_polygon_points.reverse();

        // --------------------------------------------------
        // COMBINED POLYGON DATA
        // --------------------------------------------------

        let mut cutout_combined_polygon: Vec<f64> = Vec::new();

        // outer polygon first
        for v in &outer_boundary_polygon_points {
            cutout_combined_polygon.push(v.x as f64);
            cutout_combined_polygon.push(v.z as f64);
        }

        // hole polygon second
        for v in &hole_reversed_polygon_points {
            cutout_combined_polygon.push(v.x as f64);
            cutout_combined_polygon.push(v.z as f64);
        }

        // hole starts after outer polygon vertices
        let cutout_hole_indices = vec![outer_boundary_polygon_points.len()];

        // triangulate
        let cutout_triangle_indices_raw = earcut(
            &cutout_combined_polygon,
            &cutout_hole_indices,
            2,
        )
        .unwrap();

        let mut cutout_triangle_indices: Vec<u32> = cutout_triangle_indices_raw
            .into_iter()
            .map(|i| i as u32)
            .collect();

        // flip winding for Bevy
        for i in (0..cutout_triangle_indices.len()).step_by(3) {
            cutout_triangle_indices.swap(i + 1, i + 2);
        }

        // --------------------------------------------------
        // COMBINED VERTEX LIST
        // --------------------------------------------------

        let mut cutout_all_polygon_points: Vec<Vec3> = Vec::new();

        cutout_all_polygon_points.extend(
            outer_boundary_polygon_points.iter().cloned()
        );

        cutout_all_polygon_points.extend(
            hole_reversed_polygon_points.iter().cloned()
        );

        // --------------------------------------------------
        // MESH ATTRIBUTES
        // --------------------------------------------------

        let cutout_mesh_positions: Vec<[f32; 3]> = cutout_all_polygon_points
            .iter()
            .map(|v| [v.x, v.y, v.z])
            .collect();

        let cutout_mesh_normals =
            vec![[0.0, 1.0, 0.0]; cutout_mesh_positions.len()];

        let cutout_mesh_uvs: Vec<[f32; 2]> = cutout_all_polygon_points
            .iter()
            .map(|v| {
                [
                    v.x / 100.0,
                    v.z / 100.0,
                ]
            })
            .collect();

        // --------------------------------------------------
        // BUILD MESH
        // --------------------------------------------------

        let mut cutout_ground_mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD);
        cutout_ground_mesh.insert_attribute( Mesh::ATTRIBUTE_POSITION,cutout_mesh_positions);
        cutout_ground_mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, cutout_mesh_normals);
        cutout_ground_mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, cutout_mesh_uvs);
        cutout_ground_mesh.insert_indices(Indices::U32(cutout_triangle_indices));
        cutout_ground_mesh.generate_tangents().unwrap();

        // // // //

        if res_args.arg_what_to_do == "visualize"
            || res_args.arg_what_to_do == "visualize-voxels"
            || res_args.arg_what_to_do == "visualize-biomass-heatmap"
            || res_args.arg_what_to_do == "visualize-shadow-heatmap"
            || res_args.arg_what_to_do == "visualize-save"
            || res_args.arg_what_to_do == "visualize-save-voxels"
            || res_args.arg_what_to_do == "visualize-save-biomass-heatmap"
            || res_args.arg_what_to_do == "visualize-save-shadow-heatmap"
        {
            let is_shadow_heatmap = res_args.arg_what_to_do == "visualize-shadow-heatmap"
                || res_args.arg_what_to_do == "visualize-save-shadow-heatmap";

            if is_shadow_heatmap {
                commands.spawn((
                    Mesh3d(meshes.add(mesh)),
                    MeshMaterial3d(standard_materials.add(StandardMaterial {
                        base_color: if is_shadow_heatmap { Color::BLACK } else { Color::srgb(0.1, 0.2, 0.0) },
                        alpha_mode: AlphaMode::Opaque,
                        unlit: is_shadow_heatmap,
                        ..Default::default()
                    })),
                    ParcelGround,
                ));
            }
            else {
                commands.spawn((
                    Mesh3d(meshes.add(mesh)),
                    MeshMaterial3d(standard_materials.add(StandardMaterial {
                        base_color_texture: Some(asset_server.load_with_settings(
                            "images/grass.png",
                            |s: &mut _| {
                                *s = ImageLoaderSettings {
                                    sampler: ImageSampler::Descriptor(ImageSamplerDescriptor {
                                        address_mode_u: ImageAddressMode::Repeat,
                                        address_mode_v: ImageAddressMode::Repeat,
                                        ..default()
                                    }),
                                    ..default()
                                }
                            },
                        )),
                        base_color: plant_colors.grass_color,
                        reflectance: 0.0,
                        metallic: 0.0,
                        perceptual_roughness: 1.0,
                        alpha_mode: AlphaMode::Mask(0.5),
                        ..Default::default()
                    })),
                    ParcelGround,
                ));
                commands.spawn((
                    Mesh3d(meshes.add(noise_mesh)),
                    MeshMaterial3d(standard_materials.add(StandardMaterial {
                        base_color_texture: Some(asset_server.load_with_settings(
                            "images/Perlin 1 - 512x512.png",
                            |s: &mut _| {
                                *s = ImageLoaderSettings {
                                    sampler: ImageSampler::Descriptor(ImageSamplerDescriptor {
                                        address_mode_u: ImageAddressMode::Repeat,
                                        address_mode_v: ImageAddressMode::Repeat,
                                        ..default()
                                    }),
                                    ..default()
                                }
                            },
                        )),
                        reflectance: 0.0,
                        metallic: 0.0,
                        perceptual_roughness: 1.0,
                        alpha_mode: AlphaMode::Blend,
                        ..default()
                    })),
                ));
                // commands.spawn((
                //     Mesh3d(meshes.add(flower_patel_mesh)),
                //     MeshMaterial3d(standard_materials.add(StandardMaterial {
                //         base_color_texture: Some(asset_server.load_with_settings(
                //             "images/flower_petals.png",
                //             |s: &mut _| {
                //                 *s = ImageLoaderSettings {
                //                     sampler: ImageSampler::Descriptor(ImageSamplerDescriptor {
                //                         address_mode_u: ImageAddressMode::Repeat,
                //                         address_mode_v: ImageAddressMode::Repeat,
                //                         ..default()
                //                     }),
                //                     ..default()
                //                 }
                //             },
                //         )),
                //         reflectance: 0.0,
                //         metallic: 0.0,
                //         perceptual_roughness: 1.0,
                //         alpha_mode: AlphaMode::Blend,
                //         ..default()
                //     })),
                // ));
                commands.spawn((
                    Mesh3d(meshes.add(cutout_ground_mesh)),
                    MeshMaterial3d(segmask_materials.add(SegmaskMaterial {
                        color: LinearRgba::WHITE,
                    })),
                ));
            }
        } else if res_args.arg_what_to_do == "visualize-depth" {
            let _depth_material = DepthMaterial {
                params: DepthParams {
                    max_depth: res_args.max_width_or_height,
                    _pad: Vec3::ZERO,
                },
            };

            commands.spawn((
                Mesh3d(meshes.add(mesh)),
                // MeshMaterial3d(depth_materials.add(depth_material)),
                ParcelGround,
            ));
        }

        // spawn lines

        if true {
            fn build_line_mesh(
                points: Vec<Vec3>,
                line_width: f32,
                y_offset: f32,
                tile_scale: f32,
                _w: f32,
                _h: f32,
            ) -> Mesh {
                let mut positions = Vec::<[f32; 3]>::new();
                let _uvs = Vec::<[f32; 2]>::new();
                let mut indices = Vec::<u32>::new();

                let mut points = points.clone();
                points.dedup_by(|a, b| (*a - *b).length_squared() < 0.000001);

                let half_line_width = line_width * 0.5;

                if points.len() >= 2 {
                    // =========================
                    // RECTANGLE SEGMENTS
                    // =========================
                    for i in 0..points.len() - 1 {
                        let p0 = points[i];
                        let p1 = points[i + 1];

                        let dir = (p1 - p0).normalize();
                        let normal = Vec3::new(-dir.z, 0.0, dir.x) * half_line_width;

                        let v0 = p0 + normal;
                        let v1 = p0 - normal;
                        let v2 = p1 + normal;
                        let v3 = p1 - normal;

                        let base = positions.len() as u32;

                        positions.push(v0.to_array());
                        positions.push(v1.to_array());
                        positions.push(v2.to_array());
                        positions.push(v3.to_array());

                        indices.extend_from_slice(&[
                            base, base + 2, base + 1,
                            base + 1, base + 2, base + 3,
                        ]);
                    }

                    // =========================
                    // JOINT CIRCLES
                    // =========================
                    let circle_segments = 16;

                    for i in 0..points.len() {
                        let p = points[i];

                        let center_index = positions.len() as u32;

                        // center vertex
                        positions.push(p.to_array());

                        // ring vertices
                        for s in 0..=circle_segments {
                            let angle = (s as f32 / circle_segments as f32) * std::f32::consts::TAU;

                            let offset = Vec3::new(angle.cos() * half_line_width, 0.0, angle.sin() * half_line_width);
                            positions.push((p + offset).to_array());
                        }

                        // triangles
                        for s in 1..=circle_segments {
                            indices.extend_from_slice(&[
                                center_index + s,
                                center_index,
                                center_index + s + 1,
                            ]);
                        }
                    }
                }

                // =========================
                // UVs
                // =========================
                let uvs: Vec<[f32; 2]> = positions.iter().map(|vec| {
                    let u = vec[0] / tile_scale;
                    let v = vec[2] / tile_scale;
                    [u, v]
                }).collect();

                for pos in &mut positions {
                    pos[1] = y_offset;
                }

                let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD);
                mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
                mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0, 1.0, 0.0]; mesh.count_vertices()]);
                mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uvs);
                mesh.insert_indices(Indices::U32(indices));
                mesh.generate_tangents().ok();

                mesh
            }

            let asphalt_material = MeshMaterial3d(standard_materials.add(StandardMaterial {
                base_color_texture: Some(asset_server.load_with_settings(
                    "images/asphalt.png",
                    |s: &mut _| {
                        *s = ImageLoaderSettings {
                            sampler: ImageSampler::Descriptor(ImageSamplerDescriptor {
                                address_mode_u: ImageAddressMode::Repeat,
                                address_mode_v: ImageAddressMode::Repeat,
                                ..default()
                            }),
                            ..default()
                        }
                    },
                )),
                base_color: Color::srgb(0.5, 0.5, 0.5),
                perceptual_roughness: 1.0,
                reflectance: 0.0,
                metallic: 0.0,
                unlit: false,
                ..default()
            }));

            let asphalt_2_material = MeshMaterial3d(standard_materials.add(StandardMaterial {
                base_color_texture: Some(asset_server.load_with_settings(
                    "images/asphalt.png",
                    |s: &mut _| {
                        *s = ImageLoaderSettings {
                            sampler: ImageSampler::Descriptor(ImageSamplerDescriptor {
                                address_mode_u: ImageAddressMode::Repeat,
                                address_mode_v: ImageAddressMode::Repeat,
                                ..default()
                            }),
                            ..default()
                        }
                    },
                )),
                base_color: Color::srgb(0.5, 0.5, 0.5),
                perceptual_roughness: 1.0,
                reflectance: 0.0,
                metallic: 0.0,
                unlit: false,
                ..default()
            }));

            let asphalt_3_material = MeshMaterial3d(standard_materials.add(StandardMaterial {
                base_color_texture: Some(asset_server.load_with_settings(
                    "images/asphalt.png",
                    |s: &mut _| {
                        *s = ImageLoaderSettings {
                            sampler: ImageSampler::Descriptor(ImageSamplerDescriptor {
                                address_mode_u: ImageAddressMode::Repeat,
                                address_mode_v: ImageAddressMode::Repeat,
                                ..default()
                            }),
                            ..default()
                        }
                    },
                )),
                base_color: Color::srgb(0.5, 0.5, 0.5),
                perceptual_roughness: 1.0,
                reflectance: 0.0,
                metallic: 0.0,
                unlit: false,
                ..default()
            }));

            let path_material = MeshMaterial3d(standard_materials.add(StandardMaterial {
                base_color_texture: Some(asset_server.load_with_settings(
                    "images/path.png",
                    |s: &mut _| {
                        *s = ImageLoaderSettings {
                            sampler: ImageSampler::Descriptor(ImageSamplerDescriptor {
                                address_mode_u: ImageAddressMode::Repeat,
                                address_mode_v: ImageAddressMode::Repeat,
                                ..default()
                            }),
                            ..default()
                        }
                    },
                )),
                base_color: Color::srgb(0.5, 0.5, 0.5),
                // base_color: Color::srgb(1.0, 1.0, 1.0),
                perceptual_roughness: 1.0,
                reflectance: 0.0,
                metallic: 0.0,
                unlit: false,
                ..default()
            }));

            let _bridge_material = MeshMaterial3d(standard_materials.add(StandardMaterial {
                base_color_texture: Some(asset_server.load_with_settings(
                    "images/path.png",
                    |s: &mut _| {
                        *s = ImageLoaderSettings {
                            sampler: ImageSampler::Descriptor(ImageSamplerDescriptor {
                                address_mode_u: ImageAddressMode::Repeat,
                                address_mode_v: ImageAddressMode::Repeat,
                                ..default()
                            }),
                            ..default()
                        }
                    },
                )),
                base_color: Color::srgb(0.3, 0.9, 0.3),
                perceptual_roughness: 1.0,
                reflectance: 0.0,
                metallic: 0.0,
                unlit: false,
                ..default()
            }));

            let _sand_material = MeshMaterial3d(standard_materials.add(StandardMaterial {
                base_color_texture: Some(asset_server.load_with_settings(
                    "images/sand.png",
                    |s: &mut _| {
                        *s = ImageLoaderSettings {
                            sampler: ImageSampler::Descriptor(ImageSamplerDescriptor {
                                address_mode_u: ImageAddressMode::Repeat,
                                address_mode_v: ImageAddressMode::Repeat,
                                ..default()
                            }),
                            ..default()
                        }
                    },
                )),
                base_color: Color::srgb(0.5, 0.5, 0.5),
                perceptual_roughness: 1.0,
                reflectance: 0.0,
                metallic: 0.0,
                unlit: false,
                ..default()
            }));

            let river_material = MeshMaterial3d(standard_materials.add(StandardMaterial {
                base_color_texture: Some(asset_server.load_with_settings(
                    "images/water.png",
                    |s: &mut _| {
                        *s = ImageLoaderSettings {
                            sampler: ImageSampler::Descriptor(ImageSamplerDescriptor {
                                address_mode_u: ImageAddressMode::Repeat,
                                address_mode_v: ImageAddressMode::Repeat,
                                ..default()
                            }),
                            ..default()
                        }
                    },
                )),
                base_color: Color::srgb(0.5, 0.5, 0.5),
                // perceptual_roughness: 1.0,
                reflectance: 1.0,
                metallic: 1.0,
                // unlit: false,
                ..default()
            }));

            for (_osm_id, _name, highway, waterway, _aerialway, _barrier, _man_made, _railway, line) in lines_normalized.iter() {
                // println!(
                //     "osm_id: {:#?}, name: {:#?}, highway: {:#?}, waterway: {:#?}, aerialway: {:#?}, barrier: {:#?}, man_made: {:#?}, railway: {:#?}",
                //     osm_id, name, highway, waterway, aerialway, barrier, man_made, railway
                // );

                let mut material = MeshMaterial3d(standard_materials.add(StandardMaterial{base_color: Color::WHITE, ..default()}));
                let mut line_width = 1.0;
                let mut y_offset = 0.01;
                let mut tile_scale = 100.0;

                if vec!("motorway", "trunk", "primary", "secondary", "tertiary", "unclassified", "residential").contains(&highway.as_str()) {
                    material = asphalt_material.clone();
                    line_width = 8.0;
                    y_offset = 0.009;
                    tile_scale = 20.0;
                }
                else if vec!("motorway_link", "trunk_link", "primary_link", "secondary_link", "tertiary_link").contains(&highway.as_str()) {
                    material = asphalt_2_material.clone();
                    line_width = 4.0;
                    y_offset = 0.008;
                    tile_scale = 20.0;
                }
                else if vec!("living_street", "service", "pedestrian", "track", "bus_guideway", "escape", "raceway", "road", "busway").contains(&highway.as_str()) {
                    material = asphalt_3_material.clone();
                    line_width = 4.0;
                    y_offset = 0.007;
                    tile_scale = 20.0;
                }
                else if vec!("footway", "bridleway", "steps", "corridor", "path", "via_ferrata", "cycleway").contains(&highway.as_str()) {
                    material = path_material.clone();
                    line_width = 2.0;
                    // line_width = 1.0;
                    y_offset = 0.006;
                    tile_scale = 100.0;
                }
                else if vec!("river").contains(&waterway.as_str()) {
                    material = river_material.clone();
                    line_width = 40.0;
                    y_offset = 0.005;
                    tile_scale = 50.0;
                }
                else {
                    continue;
                }

                let points: Vec<Vec3> = line.iter().map(|(x, y)| Vec3::new(*y, 0.0, *x)).collect();

                commands.spawn((
                    Mesh3d(meshes.add(build_line_mesh(points.clone(), line_width, y_offset, tile_scale, res_args.width, res_args.height))),
                    material,
                ));
            }
        }

        // spawn water

        if true {
            let water_material = MeshMaterial3d(standard_materials.add(StandardMaterial {
                base_color_texture: Some(asset_server.load_with_settings(
                    "images/water.png",
                    |s: &mut _| {
                        *s = ImageLoaderSettings {
                            sampler: ImageSampler::Descriptor(ImageSamplerDescriptor {
                                address_mode_u: ImageAddressMode::Repeat,
                                address_mode_v: ImageAddressMode::Repeat,
                                ..default()
                            }),
                            ..default()
                        }
                    },
                )),
                base_color: Color::srgb(0.5, 0.5, 0.5),
                // perceptual_roughness: 1.0,
                reflectance: 1.0,
                metallic: 1.0,
                // unlit: false,
                ..default()
            }));

            for water in waters_normalized.iter() {
                let water_points: Vec<Vec3> = water
                    .iter()
                    .map(|(x, y)| Vec3::new(*y, 0.0, *x))
                    .collect();

                let water_polygon: Vec<f64> = water_points
                    .iter()
                    .flat_map(|v| vec![v.x as f64, v.z as f64])
                    .collect();

                let water_num_vertices = water_points.len();

                let water_indices = earcut(&water_polygon, &Vec::new(), 2).unwrap();
                let mut water_indices: Vec<u32> = water_indices.into_iter().map(|i| i as u32).collect();

                for i in (0..water_indices.len()).step_by(3) {
                    water_indices.swap(i + 1, i + 2);
                }

                let water_positions: Vec<[f32; 3]> = water_points
                    .iter()
                    .map(|v| [v.x, 0.003, v.z])
                    .collect();

                let _width = res_args.width;
                let _height = res_args.height;

                let water_uvs: Vec<[f32; 2]> = water_points.iter().map(|v| {
                    let u = v.x / 50.0;
                    let v = v.z / 50.0;
                    [u, v]
                }).collect();

                let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD);
                mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, water_positions);
                mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0, 1.0, 0.0]; water_num_vertices]);
                mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, water_uvs);
                mesh.insert_indices(Indices::U32(water_indices));
                mesh.generate_tangents().unwrap();

                commands.spawn((
                    Mesh3d(meshes.add(mesh)),
                    water_material.clone(),
                ));
            }
        }

        // spawn path polygons

        let path_material = MeshMaterial3d(standard_materials.add(StandardMaterial {
            // base_color: Color::srgb(93.0 / 255.0, 138.0 / 255.0, 168.0 / 255.0),
            // base_color_texture: Some(asset_server.load("images/dirt_tiled.png")),
            base_color_texture: Some(asset_server.load("images/RammedEarth018_COL_2K_METALNESS.png")),
            // normal_map_texture: Some(asset_server.load("images/RammedEarth018_NRM_2K_METALNESS.png")),
            metallic_roughness_texture: Some(asset_server.load("images/RammedEarth018_METALNESS_2K_METALNESS.png")),
            alpha_mode: AlphaMode::Opaque,
            ..Default::default()
        }));

        for path_polygon in paths_normalized.clone() {
            let path_polygon_points: Vec<Vec3> = path_polygon
                .iter()
                .map(|(x, y)| Vec3::new(*y,  0.1,  *x))
                .collect();
            let path_polygon: Vec<f64> = path_polygon_points.iter()
                .flat_map(|v| vec![v.x as f64, v.z as f64])
                .collect();
            let path_num_vertices = path_polygon_points.len();

            let path_indices = earcut(&path_polygon, &Vec::new(), 2).unwrap();
            let mut path_indices: Vec<u32> = path_indices.into_iter().map(|i| i as u32).collect();
            for i in (0..path_indices.len()).step_by(3) {
                path_indices.swap(i + 1, i + 2);
            }
            let path_positions: Vec<[f32; 3]> = path_polygon_points
                .iter()
                .map(|v| [v.x, v.y, v.z])
                .collect();

            let width = res_args.width;
            let height = res_args.height;
            let path_uvs: Vec<[f32; 2]> = path_polygon_points.iter().map(|v| {
                let u = (v.x + (width / 2.0)) / width;
                let v = (v.z + (height / 2.0)) / height;
                [u, v]
            }).collect();

            // println!("path_uvs: {:#?}", path_uvs);

            let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD);
            mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, path_positions);
            mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0, 1.0, 0.0]; path_num_vertices]);
            mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, path_uvs);
            mesh.insert_indices(Indices::U32(path_indices.into_iter().map(|i| i as u32).collect()));
            mesh.generate_tangents().unwrap();

            if res_args.arg_what_to_do == "visualize"
                || res_args.arg_what_to_do == "visualize-biomass-heatmap"
                || res_args.arg_what_to_do == "visualize-save"
                || res_args.arg_what_to_do == "visualize-save-voxels"
                || res_args.arg_what_to_do == "visualize-save-biomass-heatmap"
            {
                commands.spawn((
                    Mesh3d(meshes.add(mesh)),
                    path_material.clone(),
                ));
            } else if res_args.arg_what_to_do == "visualize-depth" {
                let _depth_material = DepthMaterial {
                    params: DepthParams {
                        max_depth: res_args.max_width_or_height,
                        _pad: Vec3::ZERO,
                    },
                };

                commands.spawn((
                    Mesh3d(meshes.add(mesh)),
                    // MeshMaterial3d(depth_materials.add(depth_material)),
                ));
            }
        }

        // spawn borders

        // let border_material = MeshMaterial3d(standard_materials.add(StandardMaterial {
        //     base_color: Color::srgb(0.6, 0.6, 0.6),
        //     ..default()
        // }));

        // for street_polyline in streets_normalized.clone() {
        //     let street_polygon_points: Vec<Vec3> = street_polyline
        //         .iter()
        //         .map(|(x, y)| Vec3::new(*y,  0.1,  *x))
        //         .collect();

        //     let border_thickness: f32 = 50.0 / res_args.max_width_or_height;
        //     // let border_thickness: f32 = 1000.0 / res_args.max_width_or_height;
        //     let border_height: f32 = 0.1;
        //     let border_height_offset: f32 = 0.05;

        //     for i in 0..street_polygon_points.len() - 1 {
        //         let a = street_polygon_points[i];
        //         let b = street_polygon_points[i + 1];

        //         let mid = (a + b) * 0.5;
        //         let length = (b - a).length();

        //         // Rotation aligning cuboid with the segment in XZ plane
        //         let dir = (b - a).normalize();
        //         let angle = dir.x.atan2(dir.z);

        //         commands.spawn((
        //             Mesh3d(meshes.add(Cuboid::new(border_thickness, border_height, length))),
        //             Transform::from_translation(Vec3::new(mid.x, mid.y + border_height_offset, mid.z))
        //                 .with_rotation(Quat::from_rotation_y(angle)),
        //             border_material.clone(),
        //         ));
        //     }

        //     let joint_radius: f32 = (50.0 / res_args.max_width_or_height) / 2.0;
        //     // let joint_radius: f32 = (1000.0 / res_args.max_width_or_height) / 2.0;
        //     let joint_height: f32 = 0.1;
        //     let joint_height_offset: f32 = 0.05;

        //     for p in &street_polygon_points {
        //         commands.spawn((
        //             Mesh3d(meshes.add(Cylinder::new(joint_radius, joint_height))),
        //             Transform::from_translation(Vec3::new(p.x, p.y + joint_height_offset, p.z)),
        //             border_material.clone(),
        //         ));
        //     }
        // }

        // spawn building prisms

        let building_material = MeshMaterial3d(standard_materials.add(StandardMaterial {
            // base_color: Color::srgb(164.0 / 255.0, 221.0 / 255.0, 237.0 / 255.0),
            alpha_mode: AlphaMode::Mask(0.5),
            perceptual_roughness: 1.0,
            reflectance: 0.0,
            metallic: 0.0,
            ..Default::default()
        }));

        for building_polygon in buildings_normalized.clone() {
            let building_polygon_points: Vec<Vec3> = building_polygon
                .iter()
                .map(|(x, y)| Vec3::new(*y, 0.0, *x))
                .collect();

            let height = res_args.max_width_or_height / 100.0;

            let n = building_polygon_points.len();

            let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD);

            // vertices
            let mut positions = Vec::new();
            for v in &building_polygon_points {
                positions.push([v.x, v.y + 0.1, v.z]); // bottom
            }
            for v in &building_polygon_points {
                positions.push([v.x, v.y+ 0.1 + height, v.z]); // top
            }

            // normals
            let mut normals = Vec::new();
            normals.extend(vec![[0.0, 1.0, 0.0]; n]); // bottom
            normals.extend(vec![[0.0, 1.0, 0.0]; n]); // top

            // UVs
            let mut uvs = vec![[0.0, 0.0]; n]; // bottom
            uvs.extend(vec![[0.0, 1.0]; n]); // top

            // indices
            let mut indices = Vec::new();

            // ---- Bottom Face (use earcutr) ----
            let polygon_flat: Vec<f64> = building_polygon_points
                .iter()
                .flat_map(|v| vec![v.x as f64, v.z as f64]) // X,Z (flat 2D)
                .collect();
            let bottom_indices = earcut(&polygon_flat, &Vec::new(), 2).unwrap();
            let mut bottom_indices: Vec<u32> = bottom_indices.into_iter().map(|i| i as u32).collect();
            // Reverse winding order
            for i in (0..bottom_indices.len()).step_by(3) {
                bottom_indices.swap(i + 1, i + 2);
            }
            indices.extend(bottom_indices);

            // ---- Side Faces (quads as two triangles) ----
            for i in 0..n {
                let next = (i + 1) % n;
                let bottom0 = i as u32;
                let bottom1 = next as u32;
                let top0 = (n + i) as u32;
                let top1 = (n + next) as u32;
                
                // First triangle
                
                indices.push(bottom0);
                indices.push(bottom1);
                indices.push(top0);
                
                // indices.push(bottom1);
                // indices.push(bottom0);
                // indices.push(top0);

                // Second triangle

                indices.push(bottom1);
                indices.push(top1);
                indices.push(top0);
                
                // indices.push(top1);
                // indices.push(bottom1);
                // indices.push(top0);

                // normals

                // let next = (i + 1) % n;

                // let a = building_polygon_points[i];
                // let b = building_polygon_points[next];

                // let edge = (b - a).normalize();
                // let normal = [edge.z, 0.0, -edge.x];

                // normals.push(normal);
                // normals.push(normal);
                // normals.push(normal);
                // normals.push(normal);
            }

            // ---- Top Face (use earcutr; adjust indices) ----
            // All top vertices are offset by n, so add n to each earcutr index
            let top_indices = earcut(&polygon_flat, &Vec::new(), 2).unwrap();
            let mut top_indices: Vec<u32> = top_indices
                .into_iter()
                .map(|i| i as u32 + n as u32)
                .collect();
            // Reverse winding order
            for i in (0..top_indices.len()).step_by(3) {
                top_indices.swap(i + 1, i + 2);
            }
            indices.extend(top_indices);

            let _palette: Vec<[f32; 4]> = vec![
                [0.65, 0.80, 0.95, 1.0],
                [0.70, 0.85, 0.98, 1.0],
                [0.60, 0.78, 0.92, 1.0],
                [0.75, 0.88, 0.99, 1.0],
                [0.68, 0.82, 0.96, 1.0],
            ];
            let _palette: Vec<[f32; 4]> = vec![
                [0.35, 0.50, 0.68, 1.0],
                [0.32, 0.46, 0.64, 1.0],
                [0.38, 0.52, 0.72, 1.0],
                [0.30, 0.44, 0.62, 1.0],
                [0.36, 0.48, 0.66, 1.0],
                [0.28, 0.42, 0.60, 1.0],
            ];
            let _palette: Vec<[f32; 4]> = vec![
                [0.25, 0.38, 0.55, 1.0],
                [0.22, 0.35, 0.52, 1.0],
                [0.28, 0.40, 0.58, 1.0],
                [0.20, 0.33, 0.50, 1.0],
            ];
            let _palette: Vec<[f32; 4]> = vec![
                [0.22, 0.36, 0.55, 1.0], // deep muted blue
                [0.28, 0.44, 0.62, 1.0], // slightly brighter steel blue
                [0.18, 0.30, 0.48, 1.0], // darker desaturated navy-blue
                [0.30, 0.50, 0.70, 1.0], // lighter airy blue
                [0.25, 0.40, 0.58, 1.0], // balanced mid tone
                [0.20, 0.38, 0.60, 1.0], // saturated cool blue
                [0.27, 0.34, 0.52, 1.0], // muted gray-blue
                [0.33, 0.48, 0.68, 1.0], // brighter pastel blue accent
            ];
            let palette: Vec<[f32; 4]> = vec![
                // deep navy
                [0.12, 0.18, 0.32, 1.0],

                // steel blue
                [0.20, 0.35, 0.55, 1.0],

                // desaturated gray-blue
                [0.28, 0.30, 0.38, 1.0],

                // bright sky blue
                [0.40, 0.65, 0.90, 1.0],

                // teal-leaning blue
                [0.18, 0.55, 0.60, 1.0],

                // dusty muted blue
                [0.32, 0.38, 0.50, 1.0],

                // cold cyan-blue
                [0.22, 0.60, 0.85, 1.0],

                // pale washed blue
                [0.55, 0.75, 0.95, 1.0],
            ];
            let building_color = vec![
                palette[rng.random_range(0..palette.len())];
                positions.len()
            ];

            mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
            mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, normals);
            mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uvs);
            mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, building_color);
            mesh.insert_indices(Indices::U32(indices));

            if res_args.arg_what_to_do == "visualize"
                || res_args.arg_what_to_do == "visualize-voxels"
                || res_args.arg_what_to_do == "visualize-biomass-heatmap"
                || res_args.arg_what_to_do == "visualize-save"
                || res_args.arg_what_to_do == "visualize-save-voxels"
                || res_args.arg_what_to_do == "visualize-save-biomass-heatmap"
            {
                commands.spawn((
                    Mesh3d(meshes.add(mesh)),
                    building_material.clone(),
                ));
            } else if res_args.arg_what_to_do == "visualize-depth" {
                let _depth_material = DepthMaterial {
                    params: DepthParams {
                        max_depth: res_args.max_width_or_height,
                        _pad: Vec3::ZERO,
                    },
                };

                commands.spawn((
                    Mesh3d(meshes.add(mesh)),
                    // MeshMaterial3d(depth_materials.add(depth_material)),
                ));
            }
        }
        
    } else if res_args.arg_what_to_do == "segmask-visualize"
        || res_args.arg_what_to_do == "segmask-save"
        || res_args.arg_what_to_do == "segmask-save-inside"
        || res_args.arg_what_to_do == "optimize-inside"
    {
        // spawn parcel polygon

        for i in 0..parcel.len() {
            let (lat_a, lon_a) = parcel[i];
            let (lat_b, lon_b) = parcel[(i + 1) % parcel.len()];

            let x_a = ((lon_a - min_lon) / (max_lon - min_lon)) * res_args.width;
            let y_a = ((lat_a - min_lat) / (max_lat - min_lat)) * res_args.height;
            let x_b = ((lon_b - min_lon) / (max_lon - min_lon)) * res_args.width;
            let y_b = ((lat_b - min_lat) / (max_lat - min_lat)) * res_args.height;

            let point_a = Vec3::new(x_a, 0.0, y_a);
            let point_b = Vec3::new(x_b, 0.0, y_b);

            let midpoint = (point_a + point_b) / 2.0;
            let direction = point_b - point_a;
            let length = direction.length();

            let rotation = Quat::from_rotation_arc(Vec3::X, direction.normalize());
            let translation = Vec3::new(
                midpoint.x - res_args.width / 2.0, 
                0.01, 
                midpoint.z - res_args.height / 2.0
            );

            commands.spawn((
                Mesh3d(meshes.add( Plane3d::default().mesh().size(length, 1.0))),
                MeshMaterial3d(standard_materials.add(bevy::prelude::Color::Srgba(color::palettes::css::RED))),
                Transform::from_translation(translation).with_rotation(rotation),
            ));
        }

        // spawn path polygons

        for path in paths {
            for i in 0..path.len() {
                let (lat_a, lon_a) = path[i];
                let (lat_b, lon_b) = path[(i + 1) % path.len()];

                let x_a = ((lon_a - min_lon) / (max_lon - min_lon)) * res_args.width;
                let y_a = ((lat_a - min_lat) / (max_lat - min_lat)) * res_args.height;
                let x_b = ((lon_b - min_lon) / (max_lon - min_lon)) * res_args.width;
                let y_b = ((lat_b - min_lat) / (max_lat - min_lat)) * res_args.height;

                let point_a = Vec3::new(x_a, 0.0, y_a);
                let point_b = Vec3::new(x_b, 0.0, y_b);

                let midpoint = (point_a + point_b) / 2.0;
                let direction = point_b - point_a;
                let length = direction.length();

                let rotation = Quat::from_rotation_arc(Vec3::X, direction.normalize());
                let translation = Vec3::new(
                    midpoint.x - res_args.width / 2.0, 
                    0.01, 
                    midpoint.z - res_args.height / 2.0
                );

                commands.spawn((
                    Mesh3d(meshes.add( Plane3d::default().mesh().size(length, 1.0))),
                    MeshMaterial3d(standard_materials.add(bevy::prelude::Color::Srgba(color::palettes::css::ORANGE))),
                    Transform::from_translation(translation).with_rotation(rotation),
                ));
            }
        }

        // spawn building polygons

        for building in buildings {
            for i in 0..building.len() {
                let (lat_a, lon_a) = building[i];
                let (lat_b, lon_b) = building[(i + 1) % building.len()];

                let x_a = ((lon_a - min_lon) / (max_lon - min_lon)) * res_args.width;
                let y_a = ((lat_a - min_lat) / (max_lat - min_lat)) * res_args.height;
                let x_b = ((lon_b - min_lon) / (max_lon - min_lon)) * res_args.width;
                let y_b = ((lat_b - min_lat) / (max_lat - min_lat)) * res_args.height;

                let point_a = Vec3::new(x_a, 0.0, y_a);
                let point_b = Vec3::new(x_b, 0.0, y_b);

                let midpoint = (point_a + point_b) / 2.0;
                let direction = point_b - point_a;
                let length = direction.length();

                let rotation = Quat::from_rotation_arc(Vec3::X, direction.normalize());
                let translation = Vec3::new(
                    midpoint.x - res_args.width / 2.0, 
                    0.01, 
                    midpoint.z - res_args.height / 2.0
                );

                commands.spawn((
                    Mesh3d(meshes.add( Plane3d::default().mesh().size(length, 1.0))),
                    MeshMaterial3d(standard_materials.add(bevy::prelude::Color::Srgba(color::palettes::css::GREEN))),
                    Transform::from_translation(translation).with_rotation(rotation),
                ));
            }
        }

        // spawn street polylines

    //     for street in streets {
    //         for i in 0..street.len()-1 {
    //             let (lat_a, lon_a) = street[i];
    //             let (lat_b, lon_b) = street[i + 1];

    //             let x_a = ((lon_a - min_lon) / (max_lon - min_lon)) * res_args.width;
    //             let y_a = ((lat_a - min_lat) / (max_lat - min_lat)) * res_args.height;
    //             let x_b = ((lon_b - min_lon) / (max_lon - min_lon)) * res_args.width;
    //             let y_b = ((lat_b - min_lat) / (max_lat - min_lat)) * res_args.height;

    //             let point_a = Vec3::new(x_a, 0.0, y_a);
    //             let point_b = Vec3::new(x_b, 0.0, y_b);

    //             let midpoint = (point_a + point_b) / 2.0;
    //             let direction = point_b - point_a;
    //             let length = direction.length();

    //             let rotation = Quat::from_rotation_arc(Vec3::X, direction.normalize());
    //             let translation = Vec3::new(
    //                 midpoint.x - res_args.width / 2.0, 
    //                 0.01, 
    //                 midpoint.z - res_args.height / 2.0
    //             );

    //             commands.spawn((
    //                 Mesh3d(meshes.add( Plane3d::default().mesh().size(length, 1.0))),
    //                 MeshMaterial3d(standard_materials.add(bevy::prelude::Color::Srgba(color::palettes::css::BLUE))),
    //                 Transform::from_translation(translation).with_rotation(rotation),
    //             ));
    //         }
    //     }
    }

    // spawn light and camera

    // TODO: tidy up
    if res_args.arg_what_to_do == "visualize"
    {
        commands.spawn((
            DirectionalLight {
                shadows_enabled: true,
                illuminance: 50_000.0,
                ..default()
            },
            CascadeShadowConfigBuilder {
                num_cascades: 2,
                // maximum_distance: 2000.0,
                maximum_distance: 2500.0,
                first_cascade_far_bound: 200.0,
                ..Default::default()
            }.build(),
            Transform::from_xyz(-10.0, 10.0, -10.0).looking_at(Vec3::ZERO, Vec3::Y),
            // Transform::from_xyz(-11.289329, 10.0, -8.517692).looking_at(Vec3::ZERO, Vec3::Y),
        ));
        // Start the orbit camera at a distance derived from the scene size
        // (like the save modes' 2x rule) and extend the far plane to match:
        // a fixed dev-scene radius (the old "solacz" pose, 1395 m) put every
        // bundled dataset beyond Bevy's default 1000 m far plane — the window
        // rendered only clear color until the user happened to zoom in.
        let start_radius = res_args.max_width_or_height * 2.0;
        commands.spawn((
            Projection::from(PerspectiveProjection {
                far: (res_args.max_width_or_height * 6.0).max(2000.0),
                ..default()
            }),
            PanOrbitCamera {
                zoom_sensitivity: 0.5,

                pitch: Some(0.38935998),
                yaw: Some(3.2715313),
                radius: Some(start_radius),
                target_pitch: 0.38935998,
                target_yaw: 3.2715313,
                target_radius: start_radius,

                // // mausoleum and sydney rotate start
                // target_pitch: 0.34770128,
                // target_yaw: 13.284478,
                // target_radius: 1600.164,

                // // st marys
                // target_focus: Vec3::new(0.0, 0.0, 0.0),
                // target_pitch: 0.4016884,
                // target_yaw: -2.805343,
                // target_radius: 300.0,

                ..default()
            },
            // Camera {
            //     hdr: true,
            //     ..default()
            // },
            // Tonemapping::TonyMcMapface,

            // Msaa::Off,
            Msaa::Sample8,

            Fxaa::default(),

            // TemporalAntiAliasing::default(),

            // solacz rotate start
            Transform::from_translation(Vec3::new( -163.58565, 473.2951, -1295.6232 )),

            // // mausoleum rotate start
            // Transform::from_translation(Vec3::new( 989.84125, 545.23596, 1132.8975 )),

            // // st marys rotate start
            // Transform::from_translation(Vec3::new( -91.10579, 117.29187, -260.65753 )),

            // Transform::from_translation(
            //     // Vec3::new(
            //     //     50.0 * (res_args.max_width_or_height / 100.0),
            //     //     30.0 * (res_args.max_width_or_height / 100.0),
            //     //     -100.0 * (res_args.max_width_or_height / 100.0)
            //     // )
            //     Vec3::new(
            //         0.0 * (res_args.max_width_or_height / 100.0),
            //         150.0 * (res_args.max_width_or_height / 100.0),
            //         0.0 * (res_args.max_width_or_height / 100.0)
            //     )
            // ),
        ));
    } else if   res_args.arg_what_to_do == "visualize-depth"
        || res_args.arg_what_to_do == "visualize-biomass-heatmap"
        || res_args.arg_what_to_do == "visualize-shadow-heatmap"
    {
        commands.spawn((
            DirectionalLight {
                shadows_enabled: true,
                ..default()
            },
            CascadeShadowConfigBuilder {
                // num_cascades: 1,
                // maximum_distance: 5000.0,
                num_cascades: 2,
                maximum_distance: 2000.0,
                first_cascade_far_bound: 200.0,
                ..Default::default()
            }.build(),
            Transform::from_xyz(-10.0, 10.0, -10.0).looking_at(Vec3::ZERO, Vec3::Y),
        ));
        commands.spawn((
            // PanOrbitCamera {
            //     // entity 3678v1#4294970974: focus: Vec3(-11.787005, -18.414095, -6.763353), pitch: Some(0.5195891), yaw: Some(3.5075233)
            //     // focus: Vec3::new(-11.787005, -18.414095, -6.763353),
            //     // target_focus: Vec3::new(-11.787005, -18.414095, -6.763353),
            //     // pitch: Some(0.5195891),
            //     // yaw: Some(3.4731617),
            //     ..default()
            // },
            PanOrbitCamera {
                // pitch: Some(0.51451285),
                // yaw: Some(12.4731617),
                ..default()
            },
            // Msaa::Sample8,
            // Fxaa::default(),
            Transform::from_translation(
                Vec3::new(
                    50.0 * (res_args.max_width_or_height / 100.0),
                    30.0 * (res_args.max_width_or_height / 100.0),
                    -100.0 * (res_args.max_width_or_height / 100.0)
                )
            ),
        ));
    } else if res_args.arg_what_to_do == "visualize-voxels" {
        commands.spawn((
            DirectionalLight {
                shadows_enabled: false,
                ..default()
            },
            CascadeShadowConfig::from(
                CascadeShadowConfigBuilder {
                    // num_cascades: 1,
                    // maximum_distance: 5000.0,
                    num_cascades: 2,
                    maximum_distance: 2000.0,
                    first_cascade_far_bound: 200.0,
                    ..default()
                }
            ),
            Transform::from_xyz(0.0, 10.0, 0.0).looking_at(Vec3::ZERO, Vec3::Y),
        ));
        commands.spawn((
            PanOrbitCamera {
                ..default()
            },
            Transform::from_translation(
                Vec3::new(
                    50.0 * (res_args.max_width_or_height / 100.0),
                    30.0 * (res_args.max_width_or_height / 100.0),
                    -100.0 * (res_args.max_width_or_height / 100.0)
                )
            ),
        ));
    } else if res_args.arg_what_to_do == "segmask-visualize" {
        commands.spawn((
            DirectionalLight {
                shadows_enabled: false,
                ..default()
            },
            CascadeShadowConfig::from(
                CascadeShadowConfigBuilder {
                    // num_cascades: 1,
                    // maximum_distance: 5000.0,
                    num_cascades: 2,
                    maximum_distance: 2000.0,
                    first_cascade_far_bound: 200.0,
                    ..default()
                }
            ),
            Transform::from_xyz(0.0, 10.0, 0.0).looking_at(Vec3::ZERO, Vec3::Y),
        ));
        commands.spawn((
            PanOrbitCamera {
                ..default()
            },
            Transform::from_translation(
                Vec3::new(
                    50.0 * (res_args.max_width_or_height / 100.0),
                    30.0 * (res_args.max_width_or_height / 100.0),
                    -100.0 * (res_args.max_width_or_height / 100.0)
                )
            ),
        ));
    } else if res_args.arg_what_to_do == "visualize-save"
    {
        commands.spawn((
            DirectionalLight {
                shadows_enabled: true,
                illuminance: 20_000.0,
                ..default()
            },
            CascadeShadowConfig::from(
                CascadeShadowConfigBuilder {
                    // num_cascades: 1,
                    // maximum_distance: 5000.0,
                    num_cascades: 2,
                    maximum_distance: 2000.0,
                    first_cascade_far_bound: 200.0,
                    ..default()
                }
            ),
            Transform::from_xyz(-20.0, 50.0, -20.0).looking_at(Vec3::ZERO, Vec3::Y),
        ));
        commands.spawn((
            Camera3d::default(),
            Transform::from_translation(Vec3::new(0.0, 5.0, -res_args.max_width_or_height * 2.0))
                .looking_at(Vec3::ZERO, Vec3::Y),
            Cooldown {
                timer: Timer::from_seconds(10.0, TimerMode::Repeating),
            },
        ));
    } else if res_args.arg_what_to_do == "visualize-save-voxels"
        || res_args.arg_what_to_do == "visualize-save-biomass-heatmap"
        || res_args.arg_what_to_do == "visualize-save-shadow-heatmap"
    {
        commands.spawn((
            DirectionalLight {
                shadows_enabled: false,
                ..default()
            },
            CascadeShadowConfig::from(
                CascadeShadowConfigBuilder {
                    // num_cascades: 1,
                    // maximum_distance: 5000.0,
                    num_cascades: 2,
                    maximum_distance: 2000.0,
                    first_cascade_far_bound: 200.0,
                    ..default()
                }
            ),
            Transform::from_xyz(-20.0, 10.0, -20.0).looking_at(Vec3::ZERO, Vec3::Y),
        ));
        commands.spawn((
            Camera3d::default(),
            Transform::from_translation(Vec3::new(0.0, 5.0, -res_args.max_width_or_height * 2.0))
                .looking_at(Vec3::ZERO, Vec3::Y),
            Cooldown {
                timer: Timer::from_seconds(10.0, TimerMode::Repeating),
            },
        ));
    } else if res_args.arg_what_to_do == "segmask-save" {
        commands.spawn((
            DirectionalLight {
                ..default()
            },
            Transform::from_xyz(0.0, 10.0, 0.0)
                .looking_at(Vec3::ZERO, Vec3::NEG_Y),
        ));
        commands.spawn((
            Camera3d::default(),
            Transform::from_translation(Vec3::new(0.0, 5.0, -res_args.max_width_or_height * 2.0))
                .looking_at(Vec3::ZERO, Vec3::Y),
            Cooldown {
                timer: Timer::from_seconds(5.0, TimerMode::Repeating),
            },
        ));
    } else if res_args.arg_what_to_do == "segmask-save-inside" || res_args.arg_what_to_do == "optimize-inside" {
        let wants_panorama = res_args.arg_what_to_do == "segmask-save-inside";
        let mut fisheye_materials = fisheye_materials
            .take()
            .expect("FisheyeMaterial assets missing: did you forget MaterialPlugin::<FisheyeMaterial>?");
        let mut panorama_materials = if wants_panorama {
            Some(
                panorama_materials
                    .take()
                    .expect("PanoramaMaterial assets missing: did you forget MaterialPlugin::<PanoramaMaterial>?"),
            )
        } else {
            None
        };
        // Fisheye 360 Setup
        
        // Create 5 Render Targets
        let size = Extent3d {
            width: 1024,
            height: 1024,
            ..default()
        };

        let mut create_image = || {
            let mut image = Image {
                texture_descriptor: TextureDescriptor {
                    label: None,
                    size,
                    dimension: TextureDimension::D2,
                    format: TextureFormat::Bgra8UnormSrgb,
                    mip_level_count: 1,
                    sample_count: 1,
                    usage: TextureUsages::TEXTURE_BINDING
                        | TextureUsages::COPY_DST
                        | TextureUsages::RENDER_ATTACHMENT,
                    view_formats: &[],
                },
                ..default()
            };
            image.resize(size);
            images.add(image)
        };

        let image_front = create_image();
        let image_back = create_image();
        let image_left = create_image();
        let image_right = create_image();
        let image_up = create_image();

        let garden = res_args_clone.max_width_or_height as f64;
        // Defaults (if not set in JSON):
        // - x: 0.0 (center lon)
        // - y: 1.6 (eye level)
        // - z: -0.45 * garden (historical default)
        let cam_x = if opt_cfg.camera_x.is_finite() { opt_cfg.camera_x } else { 0.0 };
        let cam_y = if opt_cfg.camera_y.is_finite() { opt_cfg.camera_y } else { 1.6 };
        let cam_z = if opt_cfg.camera_z.is_finite() { opt_cfg.camera_z } else { -0.45 * garden };
        let camera_pos = Vec3::new(cam_x as f32, cam_y as f32, cam_z as f32);
        
        let layer_scene = RenderLayers::layer(0);

        // Helper to spawn camera
        let spawn_cam = |commands: &mut Commands, image: Handle<Image>, target: Vec3, up: Vec3, name: &str| {
            commands.spawn((
                Camera3d::default(),
                Camera {
                    target: RenderTarget::Image(image.into()),
                    ..default()
                },
                Transform::from_translation(camera_pos).looking_at(camera_pos + target, up),
                Projection::Perspective(PerspectiveProjection {
                    fov: 90.0_f32.to_radians(),
                    aspect_ratio: 1.0,
                    ..default()
                }),
                layer_scene.clone(),
                Name::new(name.to_string()),
            ));
        };

        spawn_cam(&mut commands, image_front.clone(), Vec3::NEG_Z, Vec3::Y, "Cam_Front");
        spawn_cam(&mut commands, image_back.clone(), Vec3::Z, Vec3::Y, "Cam_Back");
        spawn_cam(&mut commands, image_left.clone(), Vec3::NEG_X, Vec3::Y, "Cam_Left");
        spawn_cam(&mut commands, image_right.clone(), Vec3::X, Vec3::Y, "Cam_Right");
        spawn_cam(&mut commands, image_up.clone(), Vec3::Y, Vec3::NEG_Z, "Cam_Up"); // Up Cam looking Y+, Top of head towards Z- (Front)

        let layer_ui = RenderLayers::layer(1);
        
        let fisheye_handle = fisheye_materials.add(FisheyeMaterial {
            texture_front: image_front.clone(),
            texture_back: image_back.clone(),
            texture_left: image_left.clone(),
            texture_right: image_right.clone(),
            texture_up: image_up.clone(),
        });

        let panorama_handle = if wants_panorama {
            let mats = panorama_materials
                .as_mut()
                .expect("PanoramaMaterial assets missing: did you forget MaterialPlugin::<PanoramaMaterial>?");
            Some(mats.add(PanoramaMaterial {
                texture_front: image_front,
                texture_back: image_back,
                texture_left: image_left,
                texture_right: image_right,
                texture_up: image_up,
            }))
        } else {
            None
        };

        if let Some(panorama_handle) = panorama_handle {
            commands.insert_resource(PanoramaQuadMaterialHandle(panorama_handle));
        }
        commands.insert_resource(FisheyeQuadMaterialHandle(fisheye_handle.clone()));

        // Create a 4:1 panorama output render target.
        // This avoids the primary window's fixed 1:1 resolution.
        let pano_image = if wants_panorama {
            let pano_size = Extent3d {
                width: 4096,
                height: 1024,
                ..default()
            };
            let mut image = Image {
                texture_descriptor: TextureDescriptor {
                    label: None,
                    size: pano_size,
                    dimension: TextureDimension::D2,
                    format: TextureFormat::Bgra8UnormSrgb,
                    mip_level_count: 1,
                    sample_count: 1,
                    usage: TextureUsages::TEXTURE_BINDING
                        | TextureUsages::COPY_DST
                        | TextureUsages::RENDER_ATTACHMENT,
                    view_formats: &[],
                },
                ..default()
            };
            image.resize(pano_size);
            Some(images.add(image))
        } else {
            None
        };
        if let Some(pano_image) = pano_image.clone() {
            commands.insert_resource(PanoramaRenderTarget(pano_image));
        }

        // Additional top-down view render target (like `segmask-save`) used to generate `view_position.png`.
        let viewpos_size = Extent3d {
            width: 1024,
            height: 1024,
            ..default()
        };
        let viewpos_image = {
            let mut image = Image {
                texture_descriptor: TextureDescriptor {
                    label: None,
                    size: viewpos_size,
                    dimension: TextureDimension::D2,
                    format: TextureFormat::Bgra8UnormSrgb,
                    mip_level_count: 1,
                    sample_count: 1,
                    usage: TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST | TextureUsages::RENDER_ATTACHMENT,
                    view_formats: &[],
                },
                ..default()
            };
            image.resize(viewpos_size);
            images.add(image)
        };
        commands.insert_resource(ViewPositionRenderTarget(viewpos_image.clone()));

        // Metric-view render target (used by optimize-inside when `views_vectors_json` is set).
        // This is a single movable camera; the optimizer iterates over multiple view transforms.
        let metric_w = opt_cfg.views_image_width.max(1);
        let metric_h = opt_cfg.views_image_height.max(1);
        let metric_size = Extent3d {
            width: metric_w,
            height: metric_h,
            ..default()
        };
        let metric_view_image = {
            let mut image = Image {
                texture_descriptor: TextureDescriptor {
                    label: None,
                    size: metric_size,
                    dimension: TextureDimension::D2,
                    format: TextureFormat::Bgra8UnormSrgb,
                    mip_level_count: 1,
                    sample_count: 1,
                    usage: TextureUsages::TEXTURE_BINDING
                        | TextureUsages::COPY_DST
                        | TextureUsages::RENDER_ATTACHMENT,
                    view_formats: &[],
                },
                ..default()
            };
            image.resize(metric_size);
            images.add(image)
        };
        commands.insert_resource(MetricViewRenderTarget(metric_view_image.clone()));

        // Fullscreen Quad (starts as fisheye; later swapped to panorama for a second screenshot)
        commands.spawn((
            OutputQuad,
            Mesh3d(meshes.add(Mesh::from(Rectangle::new(2.0, 2.0)))),
            MeshMaterial3d(fisheye_handle),
            Transform::from_xyz(0.0, 0.0, 0.0),
            layer_ui.clone(),
        ));

        // Output Camera
        commands.spawn((
            Camera3d::default(),
            Projection::Orthographic(OrthographicProjection {
                scaling_mode: bevy::render::camera::ScalingMode::Fixed { width: 2.0, height: 2.0 },
                ..OrthographicProjection::default_3d()
            }),
            Transform::from_xyz(0.0, 0.0, 5.0).looking_at(Vec3::ZERO, Vec3::Y),
            layer_ui.clone(),
            Cooldown {
                timer: Timer::from_seconds(5.0, TimerMode::Repeating),
            },
        ));

        if let Some(pano_image) = pano_image {
            // Panorama output camera (renders to `pano_image` at 2:1 aspect ratio).
            // It shares the same UI layer; the quad material swap determines what it outputs.
            commands.spawn((
                Camera3d::default(),
                Camera {
                    target: RenderTarget::Image(pano_image.into()),
                    ..default()
                },
                Projection::Orthographic(OrthographicProjection {
                    scaling_mode: bevy::render::camera::ScalingMode::Fixed { width: 2.0, height: 2.0 },
                    ..OrthographicProjection::default_3d()
                }),
                Transform::from_xyz(0.0, 0.0, 5.0).looking_at(Vec3::ZERO, Vec3::Y),
                layer_ui.clone(),
            ));
        }

        // Bird's-eye view camera rendering the 3D scene to `viewpos_image`.
        // This is purely diagnostic and is captured once as `view_position.png`.
        let g = res_args_clone.max_width_or_height.max(1.0);
        let top_y = g * 1.25;
        commands.spawn((
            Camera3d::default(),
            Camera {
                target: RenderTarget::Image(viewpos_image.into()),
                ..default()
            },
            Projection::Orthographic(OrthographicProjection {
                scaling_mode: bevy::render::camera::ScalingMode::Fixed { width: g, height: g },
                ..OrthographicProjection::default_3d()
            }),
            Transform::from_translation(Vec3::new(0.0, top_y, 0.0)).looking_at(Vec3::ZERO, Vec3::Z),
            layer_scene.clone(),
            Name::new("Cam_ViewPosition".to_string()),
        ));

        // Movable metric-view camera (scene layer -> `metric_view_image`).
        // The optimizer updates its Transform per view vector.
        let metric_aspect = (metric_w as f32) / (metric_h as f32);
        commands.spawn((
            Camera3d::default(),
            Camera {
                target: RenderTarget::Image(metric_view_image.into()),
                ..default()
            },
            Transform::from_translation(camera_pos).looking_at(Vec3::ZERO, Vec3::Y),
            Projection::Perspective(PerspectiveProjection {
                aspect_ratio: metric_aspect,
                fov: vfov_from_hfov_deg(opt_cfg.views_fov_deg, metric_aspect),
                ..default()
            }),
            layer_scene.clone(),
            Name::new("Cam_MetricView".to_string()),
        ));
        
        // Light (same as before)
        commands.spawn((
            DirectionalLight {
                ..default()
            },
            Transform::from_xyz(0.0, 10.0, 0.0)
                .looking_at(Vec3::ZERO, Vec3::NEG_Y),
        ));
    }

    // spawn grass

    if (res_args.arg_what_to_do == "visualize"
        || res_args.arg_what_to_do == "visualize-save"
        || res_args.arg_what_to_do == "visualize-save-voxels")
        && res_args.arg_spawn_grass
    {
        spawn_grass_mega_mesh(
            &mut commands,
            &mut meshes,
            &mut standard_materials,
            asset_server,
            plant_colors,
            &res_args.into(),
            &res_parcel_buildings_paths_plants.into(),
        );
    }
}
