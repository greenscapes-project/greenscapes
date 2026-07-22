//! GreenScapes engine: 3D scene assembly, rendering, functional metrics, and
//! CMA-ES refinement for urban vegetation layouts.
//!
//! The binary is driven by a mode name plus named flags (run `--help` for
//! the full list, or see `README.md` for one runnable example per mode):
//!
//! ```text
//! greenscapes-engine <MODE> --plants <plants.json> --parcel <parcel.json> [options]
//! ```
//!
//! Modes fall into three groups:
//! - `visualize*`   - interactive or headless renders of the 3D scene,
//! - `segmask*`     - fisheye + panorama semantic segmentation buffers,
//! - `optimize-inside` - the CMA-ES refinement loop described in the paper
//!   (Sec. "CMA-ES Refinement"), driven entirely by the YAML config.

use std::{
    env,
    fs::{self}, time::Duration,
};

use bevy::{time::common_conditions::on_timer, window::PresentMode};
use bevy::{
    color::palettes::css::GREEN, pbr::DirectionalLightShadowMap, prelude::*, text::FontSmoothing, window::WindowResolution
};
use bevy::window::{Window, WindowPlugin};
use bevy::dev_tools::fps_overlay::{FpsOverlayConfig, FpsOverlayPlugin};
use bevy::log::LogPlugin;


use bevy_panorbit_camera::*;
use geo::*;
use noise::NoiseFn;

use itertools::Itertools;
use rand::seq::IndexedRandom;
mod components;
mod config;
mod heatmaps;
mod lod;
mod materials;
mod metrics {
    pub(crate) mod acoustics;
    pub(crate) mod overlays;
    pub(crate) mod skyline;
    pub(crate) mod svf;
    pub(crate) mod views;
    pub(crate) mod voxel_metrics;
}
mod optimizer {
    pub(crate) mod cmaes;
    pub(crate) mod objective;
    pub(crate) mod runner;
}
mod output;
mod plants;
mod scene {
    pub(crate) mod cameras;
    pub(crate) mod grass;
    pub(crate) mod setup;
}
mod screenshots;
mod species;
mod ui;
mod util;
mod voxels;
mod prelude;

use crate::prelude::*;


fn main() {
    // Resolve the `assets/` directory relative to the crate when the binary is
    // executed directly (Bevy's default only handles `cargo run`). An explicit
    // BEVY_ASSET_ROOT always wins.
    if env::var("BEVY_ASSET_ROOT").is_err() {
        env::set_var("BEVY_ASSET_ROOT", env!("CARGO_MANIFEST_DIR"));
    }

    // ------------------------------------------------------------------
    // Command line: `greenscapes-engine <MODE> --plants ... --parcel ...`
    // Named flags (rather than positionals) so commands are self-describing
    // and copy-paste-safe in every shell; omitted flags use the defaults
    // shown in the help text.
    // ------------------------------------------------------------------
    const MODES: [(&str, &str); 13] = [
        ("visualize", "interactive orbit viewer (see README for the key bindings)"),
        ("visualize-depth", "interactive depth-buffer view"),
        ("visualize-voxels", "interactive voxel inspector (press V to spawn the overlay)"),
        ("visualize-biomass-heatmap", "interactive per-instance biomass coloring"),
        ("visualize-shadow-heatmap", "interactive ground shade field"),
        ("segmask-visualize", "interactive semantic-segmentation view"),
        ("visualize-save", "render the scene to --output"),
        ("visualize-save-biomass-heatmap", "save the biomass heatmap to --output"),
        ("visualize-save-shadow-heatmap", "save the shade-field heatmap to --output"),
        ("visualize-save-voxels", "save the voxelized scene view to --output"),
        ("segmask-save", "save the top-down segmentation mask to --output"),
        ("segmask-save-inside", "save per-viewpoint buffers (--output is the base path; views from --config)"),
        ("optimize-inside", "CMA-ES refinement; artifacts land in the --config output_dir"),
    ];
    fn print_usage() {
        eprintln!("Usage: greenscapes-engine <MODE> --plants <plants.json> --parcel <parcel.json> [options]\n");
        eprintln!("Modes:");
        for (name, what) in MODES {
            eprintln!("  {name:<32}{what}");
        }
        eprintln!(
            "\nOptions:\n\
             \x20 --plants <file>         plant-instance JSON (required)\n\
             \x20 --parcel <file>         parcel JSON (required)\n\
             \x20 --output <path>         output image path (required by the *save* modes)\n\
             \x20 --config <yaml>         optimizer/metric configuration (required by optimize-inside)\n\
             \x20 --hud <text>            overlay text drawn in the window corner\n\
             \x20 --grass                 spawn decorative grass blades\n\
             \x20 --garden-size <meters>  world size; omit to derive it from the parcel's lat/lon\n\
             \x20                         bounds (sites in local metric coordinates need an explicit\n\
             \x20                         value, e.g. --garden-size 100 for the bundled test site)\n\
             \x20 --shadow-columns <n>    shade-metric sample columns (default 2)\n\
             \x20 --shadow-radius <n>     shade-metric column radius (default 5)\n\
             \x20 -h, --help              print this help"
        );
    }
    fn cli_error(msg: &str) -> ! {
        eprintln!("error: {msg}\n");
        print_usage();
        std::process::exit(2);
    }

    let args: Vec<String> = env::args().collect();
    let arg_what_to_do = match args.get(1).map(|s| s.as_str()) {
        None | Some("-h") | Some("--help") => {
            print_usage();
            std::process::exit(if args.len() < 2 { 2 } else { 0 });
        }
        Some(mode) if MODES.iter().any(|(name, _)| *name == mode) => mode.to_string(),
        Some(other) => cli_error(&format!("unknown mode {other:?}")),
    };

    let mut arg_plants_json = String::new();
    let mut arg_parcel_json = String::new();
    let mut arg_output_path = String::new();
    let mut arg_hud_text = String::new();
    let mut arg_spawn_grass = false;
    let mut arg_garden_w_and_h: i32 = -1;
    let mut arg_voxel_shadow_metric_column_count: i32 = 2;
    let mut arg_voxel_shadow_metric_column_radius: i32 = 5;
    let mut metrics_config_path = String::new();

    let mut i = 2;
    while i < args.len() {
        let flag = args[i].as_str();
        let mut value = |name: &str| -> String {
            i += 1;
            args.get(i)
                .unwrap_or_else(|| cli_error(&format!("missing value for {name}")))
                .clone()
        };
        let int_value = |name: &str, raw: String| -> i32 {
            raw.parse()
                .unwrap_or_else(|_| cli_error(&format!("{name} expects an integer, got {raw:?}")))
        };
        match flag {
            "--plants" => arg_plants_json = value("--plants"),
            "--parcel" => arg_parcel_json = value("--parcel"),
            "--output" => arg_output_path = value("--output"),
            "--hud" => arg_hud_text = value("--hud"),
            "--grass" => arg_spawn_grass = true,
            "--garden-size" => arg_garden_w_and_h = int_value("--garden-size", value("--garden-size")),
            "--shadow-columns" => {
                arg_voxel_shadow_metric_column_count = int_value("--shadow-columns", value("--shadow-columns"))
            }
            "--shadow-radius" => {
                arg_voxel_shadow_metric_column_radius = int_value("--shadow-radius", value("--shadow-radius"))
            }
            "--config" => metrics_config_path = value("--config"),
            "-h" | "--help" => {
                print_usage();
                std::process::exit(0);
            }
            other => cli_error(&format!("unknown argument {other:?}")),
        }
        i += 1;
    }

    if arg_plants_json.is_empty() {
        cli_error("--plants is required");
    }
    if arg_parcel_json.is_empty() {
        cli_error("--parcel is required");
    }
    if arg_what_to_do.contains("save") && arg_output_path.is_empty() {
        cli_error(&format!("{arg_what_to_do} writes files: --output is required"));
    }
    if arg_what_to_do == "optimize-inside" && metrics_config_path.is_empty() {
        cli_error("optimize-inside needs --config (see configs/optimizer/)");
    }

    let opt_config = load_aesthetic_opt_config_from_yaml(&metrics_config_path);
    let metrics_config = opt_config.metrics.clone();

    // The species attribute database powers GMM species substitution, the
    // per-species metric coefficients, and the acoustic voxel labels. It is
    // optional: without it, instances use identity coefficients and the
    // aspect-ratio substitution mechanism.
    let species_db = if opt_config.species_db.is_empty() {
        None
    } else {
        match SpeciesDb::load_from_json(&opt_config.species_db) {
            Ok(db) => Some(db),
            Err(e) => panic!("failed to load species_db: {e}"),
        }
    };

    let mut app = App::new();
    let mut app = app
        .insert_resource(ResVoxels::new(arg_garden_w_and_h, 1000))
        .insert_resource(ResLatLonMinMax {
            min_lat: 0.0, max_lat: 0.0, min_lon: 0.0, max_lon: 0.0,
        })
        .insert_resource(metrics_config.clone())
        .insert_resource(ResAllGltfHandles {all_gltf_handles: vec!()})
        .insert_resource(opt_config.clone())
        .insert_resource(ResArgs {
            arg_what_to_do: arg_what_to_do.clone(),
            arg_plants_json: arg_plants_json.clone(),
            arg_parcel_json: arg_parcel_json.clone(),
            arg_output_path: arg_output_path.clone(),
            arg_hud_text: arg_hud_text.clone(),
            arg_spawn_grass: arg_spawn_grass.clone(),
            arg_garden_w_and_h: arg_garden_w_and_h.clone(),
            arg_voxel_shadow_metric_column_count: arg_voxel_shadow_metric_column_count.clone(),
            arg_voxel_shadow_metric_column_radius: arg_voxel_shadow_metric_column_radius.clone(),

            width: arg_garden_w_and_h.clone() as f32,
            height: arg_garden_w_and_h.clone() as f32,
            max_width_or_height: arg_garden_w_and_h.clone() as f32,
        })
        .insert_resource(ResParcelBuildingsPathsPlants {
            parcel: vec!(), buildings: vec!(), paths: vec!(), plants: vec!(),
        })
        .insert_resource(ResLeafAndFlowerAndGrassColors {
            leaf_colors: vec![
                Color::srgb(0.15, 0.23, 0.07),  // Deep forest green
                Color::srgb(0.20, 0.35, 0.10),  // Dark moss green
                Color::srgb(0.25, 0.45, 0.13),  // Leafy green
                Color::srgb(0.32, 0.55, 0.17),  // Natural mid green
                Color::srgb(0.44, 0.70, 0.19),  // Grass green
                Color::srgb(0.54, 0.77, 0.26),  // Light/mint green
                Color::srgb(0.63, 0.84, 0.34),  // Light green
                Color::srgb(0.73, 0.90, 0.43),  // Yellow-green
                Color::srgb(0.80, 0.84, 0.35),  // Olive green
                Color::srgb(0.80, 0.73, 0.28),  // Yellowish-green ("lime gold")
                Color::srgb(0.82, 0.66, 0.17),  // Yellow ochre
                Color::srgb(0.80, 0.60, 0.13),  // Light yellow-brown
                Color::srgb(0.69, 0.50, 0.11),  // Tan (brownish yellow)
            ],
            flower_colors: vec![
                Color::srgb(1.00, 0.31, 0.35), // Poppy Red
                Color::srgb(0.96, 0.47, 0.67), // Pink Rose
                Color::srgb(0.93, 0.79, 0.90), // Lavender
                Color::srgb(0.90, 0.60, 0.81), // Light Magenta (Phlox)
                Color::srgb(0.58, 0.23, 0.72), // Iris Purple
                Color::srgb(0.30, 0.46, 0.75), // Cornflower Blue
                Color::srgb(1.00, 0.89, 0.28), // Daffodil Yellow
                Color::srgb(0.97, 0.93, 0.74), // Pale Yellow/Buttercream (Primrose)
                Color::srgb(1.00, 0.96, 0.98), // White (Apple Blossom)
                Color::srgb(0.99, 0.59, 0.14), // Marigold Orange
                Color::srgb(0.92, 0.52, 0.20), // Lily Orange
                Color::srgb(0.75, 0.35, 0.13), // Rudbeckia Brown-Red
                Color::srgb(0.63, 0.08, 0.42), // Fuchsia
            ],
            grass_colors: vec![
                Color::srgb(0.39, 0.66, 0.20),  // Standard green lawn grass
                Color::srgb(0.48, 0.73, 0.30),  // Spring fresh grass
                Color::srgb(0.34, 0.61, 0.18),  // Meadow green
                Color::srgb(0.55, 0.80, 0.40),  // Sunlit yellow-green lawn
                Color::srgb(0.29, 0.48, 0.19),  // Damp/shaded green grass
                Color::srgb(0.22, 0.36, 0.18),  // Old pasture/rough field grass
                Color::srgb(0.59, 0.82, 0.44),  // Lush, very light young grass
                Color::srgb(0.78, 0.85, 0.48),  // Sun-dried, yellowing grass
                Color::srgb(0.67, 0.74, 0.41),  // Drought-touched olive grass
                Color::srgb(0.58, 0.69, 0.47),  // Mojave blue fescue (silvery grass)
                Color::srgb(0.47, 0.56, 0.39),  // Bluish-green grass
                Color::srgb(0.44, 0.59, 0.28),  // Early morning dew grass
                Color::srgb(0.62, 0.80, 0.22),  // Fine ryegrass (sports turf)
            ]
        })
        .insert_resource(PlantColors {
            grass_t: 0.6,
            grass_color: grass_colormap(0.6),
            bigtree_t: 0.9,
            bigtree_color: leaf_colormap(0.9),
            smalltree_t: 0.8,
            smalltree_color: leaf_colormap(0.8),
            shrub_t: 0.7,
            shrub_color: leaf_colormap(0.7),
            conifer_t: 0.7,
            conifer_color: conifer_colormap(0.7),
            col_var_t: 0.1,
        });
    if let Some(db) = species_db {
        app = app.insert_resource(db);
    }
    let app = app
        // .insert_resource(PlantColors {
        //     grass_t: 0.99,
        //     grass_color: grass_colormap(0.99),
        //     bigtree_t: 0.9,
        //     bigtree_color: leaf_colormap(0.9),
        //     smalltree_t: 0.8,
        //     smalltree_color: leaf_colormap(0.8),
        //     shrub_t: 0.6,
        //     shrub_color: leaf_colormap(0.6),
        //     conifer_t: 0.6,
        //     conifer_color: conifer_colormap(0.6),
        //     col_var_t: 0.1,
        // })
        // .insert_resource(PlantColors {
        //     grass_t: 0.99,
        //     grass_color: grass_colormap(0.99),
        //     bigtree_t: 0.99,
        //     bigtree_color: leaf_colormap(0.99),
        //     smalltree_t: 0.8,
        //     smalltree_color: leaf_colormap(0.8),
        //     shrub_t: 0.5,
        //     shrub_color: leaf_colormap(0.5),
        //     conifer_t: 0.6,
        //     conifer_color: conifer_colormap(0.6),
        //     col_var_t: 0.0,
        // })
        .add_systems(Startup, setup_grass_assets)
        .add_systems(Startup, setup.after(setup_grass_assets))
        .add_systems(Update, camera_system)
        .add_systems(Update, rotate_camera)
        .add_systems(Update, control_light)
        .add_systems(Update, export_scene);

    if arg_what_to_do == "visualize" {
        app.add_plugins(
                DefaultPlugins
                    .set(WindowPlugin {
                        primary_window: Some(Window {
                            resolution: WindowResolution::new(2560.0, 1600.0).with_scale_factor_override(1.0),
                            visible: true,
                            present_mode: PresentMode::Fifo,
                            ..Default::default()
                        }),
                        ..Default::default()
                    })
                    // .set(bevy::log::LogPlugin {
                    //     level: bevy::log::Level::DEBUG,
                    //     filter: "bevy_render=debug".into(),
                    //     ..default()
                    // })
            )
            .add_plugins(PanOrbitCameraPlugin)
            .add_plugins(FpsOverlayPlugin {
                config: FpsOverlayConfig {
                    text_config: TextFont {
                        font_size: 20.0,
                        font: default(),
                        font_smoothing: FontSmoothing::default(),
                        ..default()
                    },
                    text_color: GREEN.into(),
                    refresh_interval: core::time::Duration::from_millis(100),
                    enabled: false,
                },
            })
            .add_plugins(MaterialPlugin::<SegmaskMaterial>::default())
            .add_plugins(MaterialPlugin::<LeafMaterial>::default())
            .add_plugins(MaterialPlugin::<DepthMaterial>::default())
            .insert_resource(DirectionalLightShadowMap { size: 1024 * 16 })
            // .insert_resource(ClearColor(Color::srgb(178.0 / 255.0, 190.0 / 255.0, 181.0 / 255.0)))
            .insert_resource(ClearColor(Color::srgb(1.0, 1.0, 1.0)))
            // .insert_resource(AmbientLight {
            //     color: Color::WHITE,
            //     brightness: 1000.0,
            //     affects_lightmapped_meshes: true,
            // })
            .insert_resource(OutputPath(arg_output_path.to_string()))
            .insert_resource(MeshMaterialTimer(Timer::from_seconds(1.0, TimerMode::Repeating)))
            .insert_resource(LodCache::default())
            .insert_resource(LodTimer(Timer::from_seconds(1.0, TimerMode::Repeating)))
            .insert_resource(CameraPath {
                points: vec!(),
                current_index: 0,
                segment_start_time: 0.0,
                segment_seconds: 500.0,
                active: false,
            })
            .add_systems(Startup, setup_color_sliders_ui)
            .add_systems(Update, reassign_new_mesh_materials)
            .add_systems(Update, color_sliders_system)
            .add_systems(Update, change_ground_color.run_if(on_timer(Duration::from_millis(100))))
            .add_systems(Update, remove_new_mesh_material_assigned)
            .add_systems(Update, toggle_fps_counter)
            .add_systems(Update, toggle_hud_text)
            .add_systems(Update, toggle_color_sliders)
            .add_systems(Update, assign_new_mesh_materials)
            .add_systems(Update, bake_lods_when_ready)
            .add_systems(Update, use_lods)
            .add_systems(Update, (camera_record_move, start_move_camera, move_camera));

    } else if arg_what_to_do == "visualize-depth" {
        app.add_plugins(DefaultPlugins)
            .add_plugins(PanOrbitCameraPlugin)
            .add_plugins(FpsOverlayPlugin {
                config: FpsOverlayConfig {
                    text_config: TextFont {
                        font_size: 20.0,
                        font: default(),
                        font_smoothing: FontSmoothing::default(),
                        ..default()
                    },
                    text_color: GREEN.into(),
                    refresh_interval: core::time::Duration::from_millis(100),
                    enabled: false,
                },
            })
            .insert_resource(OutputPath(arg_output_path.to_string()))
            .add_plugins(MaterialPlugin::<SegmaskMaterial>::default())
            .add_plugins(MaterialPlugin::<LeafMaterial>::default())
            .add_plugins(MaterialPlugin::<DepthMaterial>::default())
            .insert_resource(ClearColor(Color::BLACK))
            .add_systems(Update, toggle_fps_counter)
            .add_systems(Update, toggle_hud_text)
            .add_systems(Update, assign_new_depth_materials);

    } else if arg_what_to_do == "visualize-voxels" {
        app.add_plugins(
                DefaultPlugins
                    .set(WindowPlugin {
                        primary_window: Some(Window {
                            resolution: WindowResolution::new(2560.0, 1600.0).with_scale_factor_override(1.0),
                            visible: true,
                            present_mode: PresentMode::Fifo,
                            ..Default::default()
                        }),
                        ..Default::default()
                    })
            )
            .add_plugins(PanOrbitCameraPlugin)
            .add_plugins(FpsOverlayPlugin {
                config: FpsOverlayConfig {
                    text_config: TextFont {
                        font_size: 20.0,
                        font: default(),
                        font_smoothing: FontSmoothing::default(),
                        ..default()
                    },
                    text_color: GREEN.into(),
                    refresh_interval: core::time::Duration::from_millis(100),
                    enabled: false,
                },
            })
            // .add_systems(Update, voxels_and_screenshot_after_delay)
            .insert_resource(OutputPath(arg_output_path.to_string()))
            .add_plugins(MaterialPlugin::<SegmaskMaterial>::default())
            .add_plugins(MaterialPlugin::<LeafMaterial>::default())
            .add_plugins(MaterialPlugin::<DepthMaterial>::default())
            .insert_resource(ClearColor(Color::srgb(178.0 / 255.0, 190.0 / 255.0, 181.0 / 255.0)))
            .add_systems(Update, toggle_fps_counter)
            .add_systems(Update, toggle_hud_text)
            .add_systems(Update, assign_new_transparent_materials)
            .add_systems(Update, spawn_voxels);

    } else if arg_what_to_do == "visualize-biomass-heatmap" {
        app.add_plugins(DefaultPlugins)
            .add_plugins(PanOrbitCameraPlugin)
            .add_plugins(FpsOverlayPlugin {
                config: FpsOverlayConfig {
                    text_config: TextFont {
                        font_size: 20.0,
                        font: default(),
                        font_smoothing: FontSmoothing::default(),
                        ..default()
                    },
                    text_color: GREEN.into(),
                    refresh_interval: core::time::Duration::from_millis(100),
                    enabled: false,
                },
            })
            .add_plugins(MaterialPlugin::<SegmaskMaterial>::default())
            .add_plugins(MaterialPlugin::<LeafMaterial>::default())
            .add_plugins(MaterialPlugin::<DepthMaterial>::default())
            .insert_resource(DirectionalLightShadowMap { size: 1024 * 16 })
            .insert_resource(ClearColor(Color::srgb(178.0 / 255.0, 190.0 / 255.0, 181.0 / 255.0)))
            .insert_resource(MeshMaterialTimer(Timer::from_seconds(1.0, TimerMode::Repeating)))
            .add_systems(Update, toggle_fps_counter)
            .add_systems(Update, toggle_hud_text)
            .add_systems(Update, assign_new_mesh_materials)
            .add_systems(Update, spawn_biomass_heatmap_once_when_loaded);

    } else if arg_what_to_do == "visualize-shadow-heatmap" {
        app.add_plugins(DefaultPlugins)
            .add_plugins(PanOrbitCameraPlugin)
            .add_plugins(FpsOverlayPlugin {
                config: FpsOverlayConfig {
                    text_config: TextFont {
                        font_size: 20.0,
                        font: default(),
                        font_smoothing: FontSmoothing::default(),
                        ..default()
                    },
                    text_color: GREEN.into(),
                    refresh_interval: core::time::Duration::from_millis(100),
                    enabled: false,
                },
            })
            .add_plugins(MaterialPlugin::<SegmaskMaterial>::default())
            .add_plugins(MaterialPlugin::<LeafMaterial>::default())
            .add_plugins(MaterialPlugin::<DepthMaterial>::default())
            .insert_resource(DirectionalLightShadowMap { size: 1024 * 16 })
            // Keep the same background as other visualize modes.
            .insert_resource(ClearColor(Color::srgb(178.0 / 255.0, 190.0 / 255.0, 181.0 / 255.0)))
            .insert_resource(MeshMaterialTimer(Timer::from_seconds(1.0, TimerMode::Repeating)))
            .add_systems(Update, toggle_fps_counter)
            .add_systems(Update, toggle_hud_text)
            .add_systems(Update, assign_new_mesh_materials)
            .add_systems(Update, darken_scene_for_shadow_heatmap_once_when_loaded)
            .add_systems(Update, spawn_shadow_heatmap_once_when_loaded);

    }
    else if arg_what_to_do == "visualize-save" {
        app.add_plugins(
                DefaultPlugins.set(WindowPlugin {
                    primary_window: Some(Window {
                        resolution: WindowResolution::new(1024.0, 1024.0).with_scale_factor_override(1.0),
                        visible: false,
                        ..Default::default()
                    }),
                    ..Default::default()
                })
            )
            .add_plugins(MaterialPlugin::<SegmaskMaterial>::default())
            .add_plugins(MaterialPlugin::<LeafMaterial>::default())
            .add_plugins(MaterialPlugin::<DepthMaterial>::default())
            .insert_resource(ClearColor(Color::srgb(178.0 / 255.0, 190.0 / 255.0, 181.0 / 255.0)))
            .insert_resource(OutputPath(arg_output_path.to_string()))
            .add_systems(Update, assign_new_mesh_materials)
            .add_systems(Update, tick_cooldowns)
            .add_systems(Update, change_camera_and_screenshot_on_cooldown);
    } else if arg_what_to_do == "visualize-save-biomass-heatmap" {
        app.add_plugins(
                DefaultPlugins.set(WindowPlugin {
                    primary_window: Some(Window {
                        resolution: WindowResolution::new(1024.0, 1024.0).with_scale_factor_override(1.0),
                        visible: false,
                        ..Default::default()
                    }),
                    ..Default::default()
                })
            )
            .add_plugins(MaterialPlugin::<SegmaskMaterial>::default())
            .add_plugins(MaterialPlugin::<LeafMaterial>::default())
            .add_plugins(MaterialPlugin::<DepthMaterial>::default())
            .insert_resource(ClearColor(Color::srgb(178.0 / 255.0, 190.0 / 255.0, 181.0 / 255.0)))
            .insert_resource(OutputPath(arg_output_path.to_string()))
            .add_systems(Update, assign_new_mesh_materials)
            .add_systems(Update, spawn_biomass_heatmap_once_when_loaded)
            .add_systems(Update, tick_cooldowns)
            .add_systems(Update, change_camera_and_screenshot_on_cooldown);
    } else if arg_what_to_do == "visualize-save-shadow-heatmap" {
        app.add_plugins(
                DefaultPlugins.set(WindowPlugin {
                    primary_window: Some(Window {
                        resolution: WindowResolution::new(1024.0, 1024.0).with_scale_factor_override(1.0),
                        visible: false,
                        ..Default::default()
                    }),
                    ..Default::default()
                })
            )
            .add_plugins(MaterialPlugin::<SegmaskMaterial>::default())
            .add_plugins(MaterialPlugin::<LeafMaterial>::default())
            .add_plugins(MaterialPlugin::<DepthMaterial>::default())
            // Keep the same background as other visualize-save modes.
            .insert_resource(ClearColor(Color::srgb(178.0 / 255.0, 190.0 / 255.0, 181.0 / 255.0)))
            .insert_resource(OutputPath(arg_output_path.to_string()))
            .add_systems(Update, assign_new_mesh_materials)
            .add_systems(Update, darken_scene_for_shadow_heatmap_once_when_loaded)
            .add_systems(Update, spawn_shadow_heatmap_once_when_loaded)
            .add_systems(Update, tick_cooldowns)
            .add_systems(Update, change_camera_and_screenshot_on_cooldown);
    } else if arg_what_to_do == "visualize-save-voxels" {
        app.add_plugins(
                DefaultPlugins.set(WindowPlugin {
                    primary_window: Some(Window {
                        resolution: WindowResolution::new(1024.0, 1024.0).with_scale_factor_override(1.0),
                        visible: false,
                        ..Default::default()
                    }),
                    ..Default::default()
                })
            )
            .add_plugins(MaterialPlugin::<SegmaskMaterial>::default())
            .add_plugins(MaterialPlugin::<LeafMaterial>::default())
            .add_plugins(MaterialPlugin::<DepthMaterial>::default())
            .insert_resource(ClearColor(Color::srgb(178.0 / 255.0, 190.0 / 255.0, 181.0 / 255.0)))
            .insert_resource(OutputPath(arg_output_path.to_string()))
            .add_systems(Update, assign_new_transparent_materials)
            .add_systems(Update, spawn_voxels_once_when_loaded)
            .add_systems(Update, tick_cooldowns)
            .add_systems(Update, change_camera_and_screenshot_on_cooldown);

    } else if arg_what_to_do == "segmask-visualize" {
        app.add_plugins(DefaultPlugins)
            .add_plugins(PanOrbitCameraPlugin)
            .add_plugins(MaterialPlugin::<SegmaskMaterial>::default())
            .add_plugins(MaterialPlugin::<LeafMaterial>::default())
            .add_plugins(MaterialPlugin::<DepthMaterial>::default())
            .insert_resource(ClearColor(Color::srgb(178.0 / 255.0, 190.0 / 255.0, 181.0 / 255.0)))
            .add_systems(Update, assign_new_segmask_material);

    } else if arg_what_to_do == "segmask-save"
        || arg_what_to_do == "segmask-save-inside"
        || arg_what_to_do == "optimize-inside"
    {
        // For `segmask-save-inside`, treat CLI output path as a base and save:
        // - fisheye: `<base>_fisheye.png`
        // - panorama: `<base>_pano.png`
        // If caller already passed `*_fisheye.png`, normalize it back to base.
        let is_optimize = arg_what_to_do == "optimize-inside";

        // For `optimize-inside`, ignore CLI output path and take output directory from config.
        let base_out = if is_optimize {
            let out_dir = resolve_output_dir(&opt_config.output_dir);
            let _ = fs::create_dir_all(&out_dir);
            out_dir.join("_tmp.png").to_string_lossy().to_string()
        } else {
            strip_fisheye_suffix_png(&arg_output_path)
        };

        let fisheye_out = if arg_what_to_do == "segmask-save-inside" || is_optimize {
            derive_fisheye_path(&base_out)
        } else {
            arg_output_path.to_string()
        };
        if is_optimize {
            app.add_plugins(
                    DefaultPlugins
                        .set(WindowPlugin {
                        primary_window: Some(Window {
                            resolution: WindowResolution::new(1024.0, 1024.0).with_scale_factor_override(1.0),
                            visible: false,
                            ..Default::default()
                        }),
                        ..Default::default()
                    })
                    .set(LogPlugin {
                        filter: "wgpu=error,naga=warn,bevy_gltf::loader=error".to_string(),
                        ..default()
                    })
                )
                .add_plugins(MaterialPlugin::<LeafMaterial>::default())
                .add_plugins(MaterialPlugin::<DepthMaterial>::default())
                .add_plugins(MaterialPlugin::<SegmaskMaterial>::default())
                .add_plugins(MaterialPlugin::<FisheyeMaterial>::default())
                .insert_resource(ClearColor(Color::BLACK))
                .add_systems(Update, assign_new_segmask_material)
                .add_systems(Update, run_aesthetic_optimizer);
        } else {
            app.add_plugins(
                    DefaultPlugins
                        .set(WindowPlugin {
                        primary_window: Some(Window {
                            resolution: WindowResolution::new(1024.0, 1024.0).with_scale_factor_override(1.0),
                            visible: false,
                            ..Default::default()
                        }),
                        ..Default::default()
                    })
                    .set(LogPlugin {
                        filter: "wgpu=error,naga=warn,bevy_gltf::loader=error".to_string(),
                        ..default()
                    })
                )
                .add_plugins(MaterialPlugin::<LeafMaterial>::default())
                .add_plugins(MaterialPlugin::<DepthMaterial>::default())
                .add_plugins(MaterialPlugin::<SegmaskMaterial>::default())
                .add_plugins(MaterialPlugin::<FisheyeMaterial>::default())
                .add_plugins(MaterialPlugin::<PanoramaMaterial>::default())
                .insert_resource(OutputPath(fisheye_out))
                .insert_resource(PanoramaOutputPath(derive_panorama_path(&base_out)))
                .insert_resource(ClearColor(Color::BLACK))
                .add_systems(Update, assign_new_segmask_material)
                .add_systems(Update, tick_cooldowns)
                .add_systems(Update, change_camera_and_screenshot_on_cooldown);
        }

    } else {
        panic!(r#"Invalid first argument: "{}". Allowed arguments: "visualize", "visualize-depth", "visualize-voxels", "visualize-biomass-heatmap", "visualize-shadow-heatmap", "visualize-save", "visualize-save-biomass-heatmap", "visualize-save-shadow-heatmap", "visualize-save-voxels", "segmask-visualize", "segmask-save", "segmask-save-inside", "optimize-inside"."#, arg_what_to_do);
    }

    app.run();
}
