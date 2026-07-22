use crate::prelude::*;







//////////

pub(crate) fn export_scene(
    input: Res<ButtonInput<KeyCode>>,
    meshes: Res<Assets<Mesh>>,
    query: Query<(&Mesh3d, &GlobalTransform)>,
) {
    if input.just_pressed(KeyCode::KeyE) {

        File::create("scene.obj").expect("Failed to clear old scene.obj");

        let mut obj = String::new();

        let mut vertex_offset = 1; // OBJ indices start at 1

        for (mesh_handle, transform) in query.iter() {
            if let Some(mesh) = meshes.get(mesh_handle) {
                let positions = mesh.attribute(Mesh::ATTRIBUTE_POSITION).unwrap().as_float3().unwrap();
                for pos in positions {
                    let transformed = transform.transform_point(Vec3::from(*pos));
                    obj += &format!("v {} {} {}\n", transformed.x, transformed.y, transformed.z);
                }
                // Optionally, write normals: `vn x y z`
                // Optionally, write UVs:     `vt x y`
                // Write faces:
                if let Some(indices) = mesh.indices() {
                    for triangle in indices.iter().collect::<Vec<_>>().chunks(3) {
                        obj += &format!(
                            "f {} {} {}\n",
                            triangle[0] + vertex_offset,
                            triangle[1] + vertex_offset,
                            triangle[2] + vertex_offset,
                        );
                    }
                }
                vertex_offset += positions.len();
            } else {
                println!("else");
            }
        }
        std::fs::write("scene.obj", obj).expect("Failed to save scene as scene.obj");
        println!("Scene saved as scene.obj");
    }
}


pub(crate) fn change_camera_and_screenshot_on_cooldown(
    mut commands: Commands,
    mut transforms_and_cooldowns: Query<(Entity, &mut Transform, &mut Cooldown, Option<&Projection>)>,
    res_all_gltf_handles: Res<ResAllGltfHandles>,
    asset_server: Res<AssetServer>,
    mut counter: Local<u32>,
    output_path: Res<OutputPath>,
    panorama_output_path: Option<Res<PanoramaOutputPath>>,
    panorama_render_target: Option<Res<PanoramaRenderTarget>>,
    metrics_cfg: Res<MetricsConfig>,
    res_args: Res<ResArgs>,
    opt_cfg: Res<AestheticOptConfig>,
    plants_query: Query<(&GlobalTransform, &PlantInstance)>,
    _primary_window_query: Query<&Window, With<PrimaryWindow>>,
    output_quad_query: Query<Entity, With<OutputQuad>>,
    panorama_quad_material_handle: Option<Res<PanoramaQuadMaterialHandle>>,
    face_camera_query: Query<(&Name, &Camera)>,
) {
    let all_loaded = res_all_gltf_handles.all_gltf_handles.iter()
        .all(|h| asset_server.is_loaded(h));

    if !all_loaded { return; }

    // create "outputs" directory if it does not exist
    let _ = fs::create_dir("outputs");
    
    let plant_palette = if metrics_cfg.skyline_fit_mode.trim().eq_ignore_ascii_case("plant_tops_mse") {
        Some(build_segmask_palette(plants_query.iter().count()))
    } else {
        None
    };

    for (entity, mut transform, cooldown, _projection_opt) in &mut transforms_and_cooldowns {
        if cooldown.timer.just_finished() {
            *counter += 1;

            if *counter == 5 {
                // // take front screenshot
                // commands
                //     .spawn(Screenshot::primary_window())
                //     .observe(save_to_disk(format!("{}/{}_front.png", **output_dir, **image_prefix)));
            }

            if *counter == 6 {
                // Camera positioning is now handled in setup for segmask-save-inside
                if res_args.arg_what_to_do != "segmask-save-inside" {
                    // move camera to top position for bird's eye view
                    transform.translation = Vec3::new(0.0, res_args.max_width_or_height * 1.25, 0.0);
                    transform.look_at(Vec3::ZERO, Vec3::Z);
                }
            }

            if *counter == 7 {

                // take screenshot
                let out_path = output_path.0.clone();
                let mut ec = commands.spawn(Screenshot::primary_window());
                ec.observe(save_to_disk(out_path.clone()));
                if res_args.arg_what_to_do == "segmask-save-inside" {
                    ec.observe(save_svf_metrics_to_disk(out_path, metrics_cfg.clone()));
                }
            }

            if *counter == 8 {
                if res_args.arg_what_to_do == "segmask-save-inside" {
                    if opt_cfg.save_face_views {
                        // Save the 4 individual face views from the existing cameras (Cam_Front/Back/Left/Right)
                        // before switching to panorama.
                        let base_norm = strip_fisheye_suffix_png(&output_path.0);
                        if let Some(img) = find_named_camera_image_target(&face_camera_query, "Cam_Front") {
                            commands
                                .spawn(Screenshot::image(img))
                                .observe(save_to_disk(derive_face_view_path(&base_norm, "front")));
                        }
                        if let Some(img) = find_named_camera_image_target(&face_camera_query, "Cam_Back") {
                            commands
                                .spawn(Screenshot::image(img))
                                .observe(save_to_disk(derive_face_view_path(&base_norm, "back")));
                        }
                        if let Some(img) = find_named_camera_image_target(&face_camera_query, "Cam_Left") {
                            commands
                                .spawn(Screenshot::image(img))
                                .observe(save_to_disk(derive_face_view_path(&base_norm, "left")));
                        }
                        if let Some(img) = find_named_camera_image_target(&face_camera_query, "Cam_Right") {
                            commands
                                .spawn(Screenshot::image(img))
                                .observe(save_to_disk(derive_face_view_path(&base_norm, "right")));
                        }
                    }

                    // Switch the fullscreen quad from fisheye to panorama material.
                    if let (Ok(quad_entity), Some(pano_handle)) = (
                        output_quad_query.single(),
                        panorama_quad_material_handle.as_deref(),
                    ) {
                        commands
                            .entity(quad_entity)
                            .remove::<MeshMaterial3d<FisheyeMaterial>>();
                        commands
                            .entity(quad_entity)
                            .insert(MeshMaterial3d(pano_handle.0.clone()));
                    }
                } else {
                commands.entity(entity).remove::<Cooldown>();
                std::process::exit(0);
                }
            }

            if *counter == 9 {
                if res_args.arg_what_to_do == "segmask-save-inside" {
                    let pano_path = panorama_output_path
                        .as_ref()
                        .map(|p| p.0.clone())
                        .unwrap_or_else(|| derive_panorama_path(&output_path.0));
                    if let Some(pano_target) = panorama_render_target.as_ref() {
                        commands
                            .spawn(Screenshot::image(pano_target.0.clone()))
                            .observe(save_to_disk(pano_path))
                            .observe(save_skyline_metrics_to_disk(
                                output_path.0.clone(),
                                metrics_cfg.clone(),
                                plant_palette.clone(),
                            ));
                    } else {
                        // Fallback: if no panorama render target is configured, capture the window.
                        commands
                            .spawn(Screenshot::primary_window())
                            .observe(save_to_disk(pano_path))
                            .observe(save_skyline_metrics_to_disk(
                                output_path.0.clone(),
                                metrics_cfg.clone(),
                                plant_palette.clone(),
                            ));
                    }
                }
            }

            if *counter == 10 {
                if res_args.arg_what_to_do == "segmask-save-inside" {
                    commands.entity(entity).remove::<Cooldown>();
                    std::process::exit(0);
                }
            }
        }
    }
}


/// Save screenshot to disk (no success logs; only errors).
pub(crate) fn save_to_disk(path: impl AsRef<Path>) -> impl FnMut(Trigger<ScreenshotCaptured>) {
    let path = path.as_ref().to_owned();
    move |trigger| {
        let img = trigger.event().0.clone();
        match img.try_into_dynamic() {
            Ok(dyn_img) => match image::ImageFormat::from_path(&path) {
                Ok(format) => {
                    let rgb = dyn_img.to_rgb8();
                    if let Some(parent) = path.parent() {
                        let _ = fs::create_dir_all(parent);
                    }
                    #[cfg(not(target_arch = "wasm32"))]
                    if let Err(e) = rgb.save_with_format(&path, format) {
                        error!("Cannot save screenshot, IO error: {e}");
                    }
                }
                Err(e) => {
                    error!("Cannot save screenshot, requested format not recognized: {e}");
                }
            },
            Err(e) => {
                error!("Cannot save screenshot, screen format cannot be understood: {e}");
            }
        }
    }
}

/// Save screenshot to disk asynchronously (spawns a thread per capture).
/// This is useful for per-candidate debug outputs to avoid blocking the main/render loop on PNG encoding.
pub(crate) fn save_to_disk_async(path: impl AsRef<Path>) -> impl FnMut(Trigger<ScreenshotCaptured>) {
    let path = path.as_ref().to_owned();
    move |trigger| {
        let img = trigger.event().0.clone();
        let dyn_img = match img.try_into_dynamic() {
            Ok(d) => d,
            Err(e) => {
                error!("Cannot save screenshot, screen format cannot be understood: {e}");
                return;
            }
        };
        let rgb = dyn_img.to_rgb8();
        let format = match image::ImageFormat::from_path(&path) {
            Ok(f) => f,
            Err(e) => {
                error!("Cannot save screenshot, requested format not recognized: {e}");
                return;
            }
        };
        if let Some(parent) = path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            let path = path.clone();
            std::thread::spawn(move || {
                if let Err(e) = rgb.save_with_format(&path, format) {
                    error!("Cannot save screenshot, IO error: {e}");
                }
            });
        }
    }
}
