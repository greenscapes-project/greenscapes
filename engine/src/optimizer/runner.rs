use crate::prelude::*;


#[derive(Debug)]
pub(crate) enum OptStage {
    Warmup(u32),
    /// Additional time-based warmup before baseline capture. This matches the real-time waiting
    /// used by `segmask-save-inside` (which effectively waits ~35s before the first capture).
    WarmupLoadAssets,
    Voxels,
    /// Save a one-time top-down view (like `segmask-save`) with a marker at the standing/capture position.
    SaveViewPosition { settle_left: u32 },
    WaitSaveViewPosition,
    StartGen,
    ApplyCandidate { settle_left: u32 },
    /// In views-mode, compute SVF across all metric views by moving the fisheye face cameras
    /// to each view position and capturing a fisheye screenshot per view.
    SwapToFisheyeView { settle_left: u32, view_idx: usize },
    WaitFisheyeView { view_idx: usize },
    SwapToMetricView { settle_left: u32, view_idx: usize },
    WaitMetricView { view_idx: usize },
    WaitMetrics,
    GenUpdate,
    /// Save a step snapshot (best-so-far) as step_{step_idx:05}_* artifacts.
    SaveStep { settle_left: u32, step_idx: usize, after: AfterStep },
    /// In views-mode, save fisheye images per view for this step (and compute SVF per view).
    SaveStepFisheyeView { settle_left: u32, step_idx: usize, after: AfterStep, view_idx: usize },
    WaitSaveStepFisheyeView { step_idx: usize, after: AfterStep, view_idx: usize },
    WaitSaveFisheye { step_idx: usize, after: AfterStep },
    SaveMetricView { settle_left: u32, step_idx: usize, after: AfterStep, view_idx: usize },
    WaitSaveMetricView { step_idx: usize, after: AfterStep, view_idx: usize },
    SaveFinalMetricView { settle_left: u32, view_idx: usize },
    WaitSaveFinalMetricView { view_idx: usize },
    FinalSave { settle_left: u32 },
    /// In views-mode, save final fisheye images per view (and compute SVF per view).
    SaveFinalFisheyeView { settle_left: u32, view_idx: usize },
    WaitSaveFinalFisheyeView { view_idx: usize },
    WaitFinalFisheye,
    WriteOutputsAndExit,
    Done,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum AfterStep {
    StartGen,
    FinalSave,
}

pub(crate) struct OptState {
    pub(crate) plants: Vec<OptPlantEntry>,
    pub(crate) orig_scales: Vec<f64>,
    pub(crate) cma: CmaEsDiag,
    /// Current parameterization mode (uniform vs per-axis).
    pub(crate) scale_uniform: bool,
    pub(crate) rng: rand::rngs::StdRng,
    pub(crate) spare: Option<f64>,
    pub(crate) tx: mpsc::Sender<OptMsg>,
    pub(crate) rx: mpsc::Receiver<OptMsg>,
    pub(crate) stage: OptStage,
    pub(crate) gen: usize,
    pub(crate) cand_idx: usize,
    pub(crate) eval_id: u64,
    pub(crate) population: Vec<CandidateEval>,
    pub(crate) current_u: Vec<f64>,
    pub(crate) partial_svf: Option<f64>,
    pub(crate) partial_fit: Option<f64>,
    pub(crate) partial_shadow: Option<f64>,
    pub(crate) partial_biomass: Option<f64>,
    pub(crate) partial_noise: Option<f64>,
    /// GMM attribute search space (None when species_substitution = "aspect").
    pub(crate) gmm: Option<GmmSearchSpace>,
    /// Species assignments of the candidate currently being evaluated.
    pub(crate) current_species_log: Vec<SpeciesAssignmentLog>,
    /// Species assignments of the best configuration found so far.
    pub(crate) best_species_log: Vec<SpeciesAssignmentLog>,
    pub(crate) metric_views: Vec<MetricView>,
    pub(crate) metric_views_svf: Vec<Option<f64>>,
    pub(crate) metric_views_fit: Vec<Option<f64>>,
    pub(crate) segmask_palette: SegmaskPalette,
    pub(crate) best_global_svf_views: Vec<Option<f64>>,
    pub(crate) best_global_fit_views: Vec<Option<f64>>,
    pub(crate) best_global_u: Vec<f64>,
    pub(crate) best_global_f: f64,
    pub(crate) best_global_metrics: (f64, f64, f64, f64, f64),
    pub(crate) best_gen_u: Vec<f64>,
    pub(crate) best_gen_f: f64,
    pub(crate) best_gen_metrics: (f64, f64, f64, f64),
    /// Entities whose `SceneRoot` was swapped for the current candidate/step and may still be loading.
    pub(crate) pending_swap_entities: Vec<Entity>,
    /// Extra wait budget (in frames) used by SaveStep/FinalSave to wait for swapped assets to finish loading
    /// before capturing screenshots. Prevents "best" overlays from flickering when best_global doesn't change.
    pub(crate) save_swap_wait_left: u32,
    pub(crate) save_fisheye_done: bool,
    pub(crate) save_fisheye_view_done: bool,
    pub(crate) save_viewpos_done: bool,
    pub(crate) save_metric_view_done: bool,
    pub(crate) last_assets_wait_log_s: f64,
    pub(crate) output_dir: PathBuf,
}

#[derive(Debug, Clone)]
pub(crate) struct MetricView {
    pub(crate) start_px: (i32, i32),
    pub(crate) target_px: (i32, i32),
    pub(crate) cam_x: f64,
    pub(crate) cam_z: f64,
    pub(crate) look_x: f64,
    pub(crate) look_z: f64,
}



/// Whitening of the six GMM attribute search dimensions: the optimizer works
/// in normalized offsets `w`, decoded as `z_k = mean_k + w_k * std_k` so all
/// attribute dimensions are searched at comparable scales.
#[derive(Debug, Clone)]
pub(crate) struct GmmSearchSpace {
    pub(crate) attr_mean: [f64; ATTR_DIM],
    pub(crate) attr_std: [f64; ATTR_DIM],
}

impl GmmSearchSpace {
    pub(crate) fn decode(&self, u: &[f64], attr_base: usize, plant_idx: usize) -> [f64; ATTR_DIM] {
        let mut z = [0.0; ATTR_DIM];
        for k in 0..ATTR_DIM {
            z[k] = self.attr_mean[k] + u[attr_base + plant_idx * ATTR_DIM + k] * self.attr_std[k];
        }
        z
    }
}

/// Species assignment made for one instance while applying a candidate.
/// The per-step log of these records makes the attribute-space walk
/// (paper Fig. "CMA-ES walk") reproducible offline.
#[derive(Debug, Clone, Serialize)]
pub(crate) struct SpeciesAssignmentLog {
    pub(crate) plant: usize,
    pub(crate) species: String,
    pub(crate) model: String,
    pub(crate) z: [f64; ATTR_DIM],
    pub(crate) mahalanobis: f64,
    pub(crate) projected: bool,
}

/// Apply one parameter vector to the scene: per-instance scales plus discrete
/// asset substitution. Shared by candidate evaluation and best-so-far replays.
///
/// Substitution follows `opt_cfg.species_substitution`:
/// - "aspect": scale the current model to the desired canonical size, then
///   swap to the asset with the closest intrinsic aspect ratio (hysteresis).
/// - "gmm": decode the candidate's attribute proposal z' and assign the
///   maximum-posterior species under the species GMM (paper Sec. "CMA-ES
///   Refinement"); out-of-threshold proposals are projected back and override
///   crown size and metric coefficients.
#[allow(clippy::too_many_arguments)]
fn apply_candidate_to_scene(
    opt_cfg: &AestheticOptConfig,
    plants: &[OptPlantEntry],
    scale_uniform: bool,
    current_u: &[f64],
    gmm: Option<&GmmSearchSpace>,
    commands: &mut Commands,
    swap: &PlantSceneSwapParams,
    transforms_q: &mut Query<&mut Transform>,
    pending_swap_entities: &mut Vec<Entity>,
) -> Vec<SpeciesAssignmentLog> {
    let mut assignment_log: Vec<SpeciesAssignmentLog> = Vec::new();
    let attr_base = scale_param_count(scale_uniform, plants.len());
    let eps = 1e-6_f32;

    for (j, p) in plants.iter().enumerate() {
        let (new_radius, new_height, _eff_radius, _eff_height) =
            scaled_values_for_plant(opt_cfg, p, scale_uniform, current_u, j);

        // Desired canonical world dimensions from the continuous scale parameters.
        let mut desired_world_w = (new_radius * p.ref_width) as f32;
        let desired_world_h = (new_height * p.ref_height) as f32;

        let models = match p.class {
            PlantClass::Shrub => &swap.plant_model_catalog.shrub_models,
            PlantClass::SmallTree => &swap.plant_model_catalog.smalltree_models,
            PlantClass::BigTree => &swap.plant_model_catalog.bigtree_models,
        };
        let current_handle = swap.scene_roots_q.get(p.entity).ok().map(|r| &r.0);
        let cur_model = current_handle
            .and_then(|h| find_model_by_handle_any_class(&swap.plant_model_catalog, h))
            .unwrap_or(&models[0]);

        // Discrete substitution: choose the asset and its world-space extents.
        let (chosen, world_xyz) = match (gmm, swap.species_db.as_deref()) {
            (Some(gmm), Some(db)) => {
                let z = gmm.decode(current_u, attr_base, j);
                let assignment = db.assign(&z, opt_cfg.gmm_mahalanobis_threshold);
                let sp = &db.species[assignment.species_idx];
                let z_eff = assignment.projected.unwrap_or(z);
                if assignment.projected.is_some() {
                    // Projected proposals set the crown radii (a', b'), i.e. the
                    // mean crown diameter in world units (paper Sec. "CMA-ES Refinement").
                    desired_world_w = (z_eff[0] + z_eff[1]) as f32;
                }
                // The instance's metric coefficients follow the (possibly
                // projected) attribute proposal.
                commands.entity(p.entity).insert(PlantAttributes {
                    mat_id: sp.mat_id,
                    k_shade: z_eff[3] as f32,
                    k_bio: z_eff[4] as f32,
                    k_ac: z_eff[5] as f32,
                });
                assignment_log.push(SpeciesAssignmentLog {
                    plant: j,
                    species: sp.name.clone(),
                    model: sp.model.clone(),
                    z: z_eff,
                    mahalanobis: assignment.mahalanobis_sq.sqrt(),
                    projected: assignment.projected.is_some(),
                });
                let chosen = find_model_by_name_any_class(&swap.plant_model_catalog, &sp.model)
                    .unwrap_or(cur_model);
                // The new species assumes its own proportions at the desired
                // canonical width/height (uniform in XZ).
                let sx = desired_world_w / chosen.base_width.abs().max(eps);
                let sy = desired_world_h / chosen.base_height.abs().max(eps);
                let world_xyz =
                    Vec3::new(sx * chosen.base_x, sy * chosen.base_y, sx * chosen.base_z);
                (chosen.clone(), world_xyz)
            }
            _ => {
                // Scale the current model to the desired canonical W/H (uniform
                // in XZ), then compute its world XYZ and pick the asset whose
                // intrinsic aspect ratios match best.
                let sx0 = desired_world_w / cur_model.base_width.abs().max(eps);
                let sy0 = desired_world_h / cur_model.base_height.abs().max(eps);
                let current_world_xyz = Vec3::new(
                    sx0 * cur_model.base_x,
                    sy0 * cur_model.base_y,
                    sx0 * cur_model.base_z,
                );
                let chosen = pick_model_by_aspect_with_hysteresis(
                    models,
                    current_world_xyz,
                    current_handle,
                    opt_cfg.asset_switch_hysteresis,
                );
                (chosen, current_world_xyz)
            }
        };

        // Swap scene if needed. We must clear descendants, otherwise swapping can accumulate.
        let mut need_swap = true;
        if let Ok(root) = swap.scene_roots_q.get(p.entity) {
            if root.0 == chosen.handle {
                need_swap = false;
            }
        }
        if need_swap {
            // Only despawn direct children recursively (avoid double-despawning the same subtree).
            if let Ok(children) = swap.children.get(p.entity) {
                for child in children.iter() {
                    commands.entity(child).despawn();
                }
            }
            commands.entity(p.entity).remove::<SceneInstance>();
            commands.entity(p.entity).insert(SceneRoot(chosen.handle.clone()));
            commands.entity(p.entity).insert(SegmaskMaterialIndex {
                index: p.json_index as i32 + 1,
            });
            pending_swap_entities.push(p.entity);
        }

        // Preserve exact world XYZ sizes when swapping:
        // new_scale = world_xyz / model_base_xyz (per-axis).
        if let Ok(mut tr) = transforms_q.get_mut(p.entity) {
            let sx = world_xyz.x / chosen.base_x.abs().max(eps);
            let sy = world_xyz.y / chosen.base_y.abs().max(eps);
            let sz = world_xyz.z / chosen.base_z.abs().max(eps);
            tr.scale = Vec3::new(sx, sy, sz);
        }
    }

    assignment_log
}

pub(crate) fn run_aesthetic_optimizer(
    mut commands: Commands,
    mut state: Local<Option<OptState>>,
    opt_cfg: Res<AestheticOptConfig>,
    res_args: Res<ResArgs>,
    asset_server: Res<AssetServer>,
    res_all_gltf_handles: Res<ResAllGltfHandles>,
    mut for_voxels: ForVoxelsSystemParams,
    time: Res<Time>,
    _mesh_q: Query<(&Mesh3d, &GlobalTransform)>,
    plants_q: Query<(Entity, &PlantInstance, &PlantScaleParams)>,
    mut transforms_q: Query<&mut Transform>,
    render: OptRenderTargets,
    mut cameras: ParamSet<(
        Query<(&Name, &Camera)>,
        Query<(Entity, &Name), With<Camera>>,
    )>,
    swap: PlantSceneSwapParams,
    mut exit: EventWriter<AppExit>,
) {
    // Only run in optimize mode.
    if res_args.arg_what_to_do != "optimize-inside" {
        return;
    }
    if opt_cfg.views_max != 0 && opt_cfg.views_vectors_json.trim().is_empty() {
        error!("optimize-inside requires views_vectors_json unless views_max=0 (views disabled).");
        exit.send(AppExit::Success);
        return;
    }
    let Some(fisheye_handle) = render.fisheye_handle else {
        return;
    };
    let Some(metric_view_target) = render.metric_view_target else {
        return;
    };

    if state.is_none() {
        // Build plant list in stable json_index order.
        let mut plants: Vec<OptPlantEntry> = plants_q
            .iter()
            .map(|(e, inst, sp)| OptPlantEntry {
                json_index: inst.json_index,
                entity: e,
                original_json_scale_radius: sp.original_json_scale_radius,
                original_json_scale_height: sp.original_json_scale_height,
                ref_width: sp.ref_width,
                ref_height: sp.ref_height,
                class: sp.class,
                canon_width_per_sx: 0.0,
                canon_height_per_sy: 0.0,
            })
            .collect();
        plants.sort_by_key(|p| p.json_index);
        let mut orig_scales: Vec<f64> = Vec::with_capacity(plants.len() * 2);
        for p in &plants {
            orig_scales.push(p.original_json_scale_radius);
            orig_scales.push(p.original_json_scale_height);
        }
        let segmask_palette = build_segmask_palette(plants.len());

        let n_plants = plants.len().max(1);
        // Optional two-stage optimization (uniform -> per-axis) for smoother convergence.
        // GMM substitution defines its own parameter layout and ignores the
        // two-stage uniform-then-per-axis schedule.
        let two_stage_enabled = !opt_cfg.scale_uniform
            && opt_cfg.two_stage_uniform_iters > 0
            && opt_cfg.species_substitution != "gmm";
        let start_uniform = if two_stage_enabled { true } else { opt_cfg.scale_uniform };

        // GMM species substitution (paper Sec. "CMA-ES Refinement"): the
        // parameter vector gains six whitened attribute dimensions per plant,
        // appended after the scale block.
        let gmm = if opt_cfg.species_substitution == "gmm" {
            let db = swap
                .species_db
                .as_ref()
                .expect("species_substitution: gmm requires a loaded species_db");
            let (attr_mean, attr_std) = db.attribute_stats();
            Some(GmmSearchSpace { attr_mean, attr_std })
        } else {
            None
        };
        let n_params = scale_param_count(start_uniform, n_plants)
            + if gmm.is_some() { n_plants * ATTR_DIM } else { 0 };
        let (tx, rx) = mpsc::channel::<OptMsg>();

        // Start at multiplier=1.0 in u-space by choosing u such that multiplier(u)=1.
        let min_mult_radius = opt_cfg.scale_radius_min_mult;
        let max_mult_radius = opt_cfg.scale_radius_max_mult;
        let denom_radius = (max_mult_radius - min_mult_radius).max(1e-9);
        let t0_radius = ((1.0 - min_mult_radius) / denom_radius).clamp(1e-6, 1.0 - 1e-6);
        let u0_radius = (t0_radius / (1.0 - t0_radius)).ln();
        let mut x0 = Vec::with_capacity(n_params);
        if start_uniform {
            for _ in 0..n_plants {
                x0.push(u0_radius);
            }
        } else {
            let min_mult_height = opt_cfg.scale_height_min_mult;
            let max_mult_height = opt_cfg.scale_height_max_mult;
            let denom_height = (max_mult_height - min_mult_height).max(1e-9);
            let t0_height = ((1.0 - min_mult_height) / denom_height).clamp(1e-6, 1.0 - 1e-6);
            let u0_height = (t0_height / (1.0 - t0_height)).ln();
            for _ in 0..n_plants {
                x0.push(u0_radius);
                x0.push(u0_height);
            }
        }
        if let Some(g) = &gmm {
            // Initialize each plant's attribute proposal at its spawned
            // species' kernel mean, so the walk starts inside that kernel
            // (Fig. "CMA-ES walk").
            let db = swap.species_db.as_ref().unwrap();
            for p in &plants {
                let initial_species = swap
                    .scene_roots_q
                    .get(p.entity)
                    .ok()
                    .and_then(|r| find_model_by_handle_any_class(&swap.plant_model_catalog, &r.0))
                    .and_then(|m| db.find_by_model(m.name))
                    .map(|(_, sp)| sp);
                for k in 0..ATTR_DIM {
                    let mu_k = initial_species.map(|sp| sp.mu[k]).unwrap_or(g.attr_mean[k]);
                    x0.push((mu_k - g.attr_mean[k]) / g.attr_std[k]);
                }
            }
        }
        let cma = CmaEsDiag::new(x0.clone(), opt_cfg.sigma0);

        // For optimize-inside: ignore CLI output path and use config output directory.
        let out_dir = resolve_output_dir(&opt_cfg.output_dir);
        let _ = fs::create_dir_all(&out_dir);

        // Copy metrics config into the output directory so offline tools (e.g. plot_metrics.py)
        // can find it as `<output_dir>/config.yaml`.
        let cfg_path = opt_cfg.config_path.trim();
        if !cfg_path.is_empty() {
            let dst = out_dir.join("config.yaml");
            match fs::copy(cfg_path, &dst) {
                Ok(_) => info!("Copied metrics config to {}", dst.display()),
                Err(e) => warn!(
                    "Failed to copy metrics config from '{}' to '{}': {}",
                    cfg_path,
                    dst.display(),
                    e
                ),
            }
        }

        // Parse metric views (optional when views_max=0).
        let mut metric_views: Vec<MetricView> = Vec::new();
        let path = opt_cfg.views_vectors_json.trim();
        if !path.is_empty() {
            match fs::read_to_string(path) {
                Ok(s) => match serde_json::from_str::<serde_json::Value>(&s) {
                    Ok(v) => {
                        if let Some(arr) = v.as_array() {
                            // Interpret vectors in their original pixel-space calibration.
                            let w = if opt_cfg.views_vectors_image_width > 0 {
                                opt_cfg.views_vectors_image_width
                            } else {
                                opt_cfg.views_image_width.max(1)
                            };
                            let h = if opt_cfg.views_vectors_image_height > 0 {
                                opt_cfg.views_vectors_image_height
                            } else {
                                opt_cfg.views_image_height.max(1)
                            };
                            let pad = if opt_cfg.views_vectors_padding_px.is_finite() {
                                opt_cfg.views_vectors_padding_px
                            } else if opt_cfg.views_padding_px.is_finite() {
                                opt_cfg.views_padding_px
                            } else {
                                100.0 * (w as f64) / 1024.0
                            };
                            let garden = res_args.max_width_or_height as f64;
                            let max_take: usize = if opt_cfg.views_max < 0 {
                                arr.len()
                            } else if opt_cfg.views_max == 0 {
                                0
                            } else {
                                (opt_cfg.views_max as usize).min(arr.len())
                            };
                            for item in arr.iter().take(max_take) {
                                let sxy = item.get("start").and_then(|v| v.as_array());
                                let txy = item.get("target").and_then(|v| v.as_array());
                                let (Some(sxy), Some(txy)) = (sxy, txy) else { continue };
                                if sxy.len() < 2 || txy.len() < 2 {
                                    continue;
                                }
                                let sx = sxy[0].as_i64().unwrap_or(0) as i32;
                                let sy = sxy[1].as_i64().unwrap_or(0) as i32;
                                let txp = txy[0].as_i64().unwrap_or(0) as i32;
                                let typ = txy[1].as_i64().unwrap_or(0) as i32;

                                let (s_lat, s_lon) = pixel_to_lat_lon_normalized_100(sx, sy, w, h, pad);
                                let (t_lat, t_lon) = pixel_to_lat_lon_normalized_100(txp, typ, w, h, pad);
                                let (s_x, s_z) = lat_lon_to_world_xy(s_lat, s_lon, garden);
                                let (t_x, t_z) = lat_lon_to_world_xy(t_lat, t_lon, garden);

                                metric_views.push(MetricView {
                                    start_px: (sx, sy),
                                    target_px: (txp, typ),
                                    cam_x: s_x,
                                    cam_z: s_z,
                                    look_x: t_x,
                                    look_z: t_z,
                                });
                            }
                        }
                    }
                    Err(e) => {
                        error!("Cannot parse views_vectors_json ({}): {}", path, e);
                    }
                },
                Err(e) => {
                    error!("Cannot read views_vectors_json ({}): {}", path, e);
                }
            }
        }
        info!("Loaded {} metric views from views_vectors_json.", metric_views.len());
        if metric_views.is_empty() && opt_cfg.views_max != 0 {
            error!("No metric views loaded; optimize-inside requires views_vectors_json entries unless views_max=0.");
            exit.send(AppExit::Success);
            return;
        }
        if opt_cfg.views_max == 0 {
            info!("Views disabled (views_max=0): skipping view-based SVF/skyline metrics.");
        }

        info!(
            "Starting CMA-ES optimize-inside: n={} max_iters={} sigma0={:.3} targets(svf={:.3}, fit={:.3}, shadow={:.3}, biomass={:.3})",
            n_params,
            opt_cfg.max_iters,
            opt_cfg.sigma0,
            opt_cfg.target_svf,
            opt_cfg.target_fit,
            opt_cfg.target_shadow,
            opt_cfg.target_biomass
        );

        let metric_views_len = metric_views.len();
        *state = Some(OptState {
            plants,
            orig_scales,
            cma,
            scale_uniform: start_uniform,
            rng: rand::rngs::StdRng::seed_from_u64(opt_cfg.seed),
            spare: None,
            tx,
            rx,
            stage: OptStage::Warmup(opt_cfg.warmup_frames),
            gen: 0,
            cand_idx: 0,
            eval_id: 0,
            population: Vec::new(),
            current_u: x0.clone(),
            partial_svf: None,
            partial_fit: None,
            partial_shadow: None,
            partial_biomass: None,
            partial_noise: None,
            gmm,
            current_species_log: Vec::new(),
            best_species_log: Vec::new(),
            metric_views_svf: vec![None; metric_views_len],
            metric_views_fit: vec![None; metric_views_len],
            metric_views,
            segmask_palette,
            best_global_svf_views: vec![None; metric_views_len],
            best_global_fit_views: vec![None; metric_views_len],
            best_global_u: x0.clone(),
            best_global_f: f64::INFINITY,
            best_global_metrics: (0.0, 0.0, 0.0, 0.0, 0.0),
            best_gen_u: x0.clone(),
            best_gen_f: f64::INFINITY,
            best_gen_metrics: (0.0, 0.0, 0.0, 0.0),
            pending_swap_entities: Vec::new(),
            save_swap_wait_left: 0,
            save_fisheye_done: false,
            save_fisheye_view_done: false,
            save_viewpos_done: false,
            save_metric_view_done: false,
            last_assets_wait_log_s: f64::NEG_INFINITY,
            output_dir: out_dir,
        });
    }

    let st = state.as_mut().unwrap();

    // Drain messages (at most a few per frame).
    while let Ok(msg) = st.rx.try_recv() {
        if msg.eval_id != st.eval_id {
            continue;
        }
        match msg.kind {
            OptMsgKind::FisheyeMetrics => {
                if let Some(i) = msg.view_idx {
                    if i < st.metric_views_svf.len() {
                        st.metric_views_svf[i] = msg.svf;
                    }
                } else {
                    st.partial_svf = msg.svf;
                }
            }
            OptMsgKind::ViewMetrics => {
                if let Some(i) = msg.view_idx {
                    if i < st.metric_views_fit.len() {
                        st.metric_views_fit[i] = msg.fit;
                    }
                }
            }
            OptMsgKind::SavedFisheyeView => {
                st.save_fisheye_view_done = true;
            }
            OptMsgKind::SavedFisheye => {
                st.save_fisheye_done = true;
            }
            OptMsgKind::SavedViewPosition => {
                st.save_viewpos_done = true;
            }
            OptMsgKind::SavedMetricView => {
                st.save_metric_view_done = true;
                if let Some(_i) = msg.view_idx {
                    // info!(
                    //     "Saved metric view screenshot callback received (eval_id={} view_idx={}).",
                    //     msg.eval_id, i
                    // );
                } else {
                    info!("Saved metric view screenshot callback received (eval_id={}).", msg.eval_id);
                }
            }
        }
    }

    // println!("st.stage: {:?}", st.stage);

    match st.stage {
        OptStage::Warmup(mut left) => {
            if left > 0 {
                left -= 1;
                st.stage = OptStage::Warmup(left);
                return;
            }
            // wait for assets to be loaded
            st.stage = OptStage::WarmupLoadAssets;
        }
        OptStage::WarmupLoadAssets => {
            let all_loaded = res_all_gltf_handles.all_gltf_handles.iter()
                .all(|h| asset_server.is_loaded(h));

            if all_loaded {
                info!("All gltf assets loaded");

                st.stage = OptStage::SaveViewPosition { settle_left: opt_cfg.settle_frames };
            } else {
                let now_s = time.elapsed_secs_f64();
                if now_s - st.last_assets_wait_log_s >= 10.0 {
                    info!("Waiting for gltf assets to be loaded...");
                    st.last_assets_wait_log_s = now_s;
                }
            }
        },
        OptStage::Voxels => {
            let (step_i, step_total) = fmt_step(st.gen, opt_cfg.max_iters);

            let voxel_size = VoxelSize::Size_1_0;

            // reset values

            for_voxels.res_voxels.grid_x_and_z = (res_args.max_width_or_height as f32 / voxel_size.as_f32()) as usize;
            for_voxels.res_voxels.voxel_types = vec![vec![vec![VoxelType::Air; for_voxels.res_voxels.grid_y]; for_voxels.res_voxels.grid_x_and_z]; for_voxels.res_voxels.grid_x_and_z];
            for_voxels.res_voxels.voxel_shadow_values = vec![vec![vec![0.0; for_voxels.res_voxels.grid_y]; for_voxels.res_voxels.grid_x_and_z]; for_voxels.res_voxels.grid_x_and_z];
            for_voxels.res_voxels.voxel_plant_types = vec![vec![vec![PlantType::None; for_voxels.res_voxels.grid_y]; for_voxels.res_voxels.grid_x_and_z]; for_voxels.res_voxels.grid_x_and_z];

            // solid voxels
            info!(
                "[step {:03}/{:03}] [voxels] Calculating SOLID voxels",
                step_i,
                step_total,
            );

            for (_entity, mesh_handle, global_transform, _name, _mesh_material ) in for_voxels.mesh_query.iter() {
                if let Some(mesh) = for_voxels.meshes.get(mesh_handle) {
                    // if let Some(VertexAttributeValues::Float32x3(positions)) = mesh.attribute(Mesh::ATTRIBUTE_POSITION) {
                    //     for position in positions.iter() {
                    //         let local = Vec3::from(*position);
                    //         let world = global_transform.transform_point(local);
                    //         let x = ((world.x + (res_garden_height_and_width.width / 2.0)) / voxel_size.as_f32()) as usize;
                    //         let y = ((world.y) / voxel_size.as_f32()) as usize;
                    //         let z = ((world.z + (res_garden_height_and_width.height / 2.0)) / voxel_size.as_f32()) as usize;
                    //         // println!("pos: {x}, {z}, {y}");
                    //         if x < res_voxels.grid_x_and_z && z < res_voxels.grid_x_and_z && y < res_voxels.grid_y {
                    //             res_voxels.voxel_types[x][z][y] = VoxelType::Solid;
                    //             res_voxels.voxel_plant_types[x][z][y] = match name.as_str() {
                    //                 s if s.contains("bigtree") => PlantType::Bigtree,
                    //                 s if s.contains("smalltree") => PlantType::Smalltree,
                    //                 s if s.contains("shrub") => PlantType::Shrub,
                    //                 s if s.contains("groundcover") => PlantType::Groundcover,
                    //                 s if s.contains("flower") => PlantType::Flower,
                    //                 _ => PlantType::None,
                    //             };
                    //         }
                    //     }
                    // }

                    if let Some(aabb) = mesh.compute_aabb() {

                        let aabb_center: Vec3 = aabb.center.into();
                        let aabb_offsets = [
                            Vec3::new(-aabb.half_extents.x, -aabb.half_extents.y, -aabb.half_extents.z),
                            Vec3::new(-aabb.half_extents.x, -aabb.half_extents.y,  aabb.half_extents.z),
                            Vec3::new(-aabb.half_extents.x,  aabb.half_extents.y, -aabb.half_extents.z),
                            Vec3::new(-aabb.half_extents.x,  aabb.half_extents.y,  aabb.half_extents.z),
                            Vec3::new( aabb.half_extents.x, -aabb.half_extents.y, -aabb.half_extents.z),
                            Vec3::new( aabb.half_extents.x, -aabb.half_extents.y,  aabb.half_extents.z),
                            Vec3::new( aabb.half_extents.x,  aabb.half_extents.y, -aabb.half_extents.z),
                            Vec3::new( aabb.half_extents.x,  aabb.half_extents.y,  aabb.half_extents.z),
                        ];

                        let mut aabb_min = global_transform.transform_point(aabb_center + aabb_offsets[0]);
                        let mut aabb_max = aabb_min;
                        for aabb_offset in &aabb_offsets[1..] {
                            let p = global_transform.transform_point(aabb_center + *aabb_offset);
                            aabb_min = aabb_min.min(p);
                            aabb_max = aabb_max.max(p);
                        }

                        let grid_min = Vec3::new(-(res_args.width / 2.0) / voxel_size.as_f32() , 0.0, -(res_args.height / 2.0) / voxel_size.as_f32() );
                        let grid_max = Vec3::new((res_args.width / 2.0) / voxel_size.as_f32() , 50.0, (res_args.height / 2.0) / voxel_size.as_f32() );
                        
                        let start = aabb_min.floor().clamp(grid_min, grid_max);
                        let end = aabb_max.ceil().clamp(grid_min, grid_max);

                        // println!("-------------------");
                        // println!("aabb: {:?}", aabb);
                        // println!("aabb_min: {:?}", aabb_min);
                        // println!("aabb_max: {:?}", aabb_max);
                        // println!("-------------------");

                        let mut x = start.x;
                        while x <= end.x {
                            let mut y = start.y;
                            while y <= end.y {
                                let mut z = start.z;
                                while z <= end.z {

                                    let x_idx = (x as f32 + res_args.width / 2.0) / voxel_size.as_f32();
                                    let z_idx = (z as f32 + res_args.height / 2.0) / voxel_size.as_f32();
                                    let y_idx = y as f32 / voxel_size.as_f32();

                                    if x_idx > 0.0 && x_idx < for_voxels.res_voxels.grid_x_and_z as f32 &&
                                        z_idx > 0.0 && z_idx < for_voxels.res_voxels.grid_x_and_z as f32 &&
                                        y_idx > 0.0 && y_idx < 50.0 {
                                            for_voxels.res_voxels.voxel_types[x_idx as usize][z_idx as usize][y_idx as usize] = VoxelType::Solid;
                                        }
                                    
                                    z += voxel_size.as_f32();
                                }
                                y += voxel_size.as_f32();
                            }
                            x += voxel_size.as_f32();
                        }
                    }
                }
            }

            // top voxels
            info!(
                "[step {:03}/{:03}] [voxels] Calculating TOP voxels",
                step_i,
                step_total,
            );

            for x in 0..for_voxels.res_voxels.grid_x_and_z {
                // println!("top voxels row: {x}");
                for z in 0..for_voxels.res_voxels.grid_x_and_z {
                    let mut found_top = false;
                    for y in (0..for_voxels.res_voxels.grid_y).rev() { 
                        if for_voxels.res_voxels.voxel_types[x][z][y] == VoxelType::Solid {
                            if !found_top {
                                for_voxels.res_voxels.voxel_types[x][z][y] = VoxelType::Top;
                                found_top = true;
                            }
                        }
                    }
                }
            }

            // shadow voxels
            info!(
                "[step {:03}/{:03}] [voxels] Calculating SHADOW voxels",
                step_i,
                step_total,
            );
            
            let max_shadow_radius = for_voxels.res_voxels.grid_y;
            for x in 0..for_voxels.res_voxels.grid_x_and_z {
                // println!("shadow voxels row: {x}");
                for z in 0..for_voxels.res_voxels.grid_x_and_z {
                    for y in (0..for_voxels.res_voxels.grid_y).rev() { 
                        if for_voxels.res_voxels.voxel_types[x][z][y] == VoxelType::Top {
                            'r: for r in 1..=max_shadow_radius {
                                if y < r { break 'r; }
                                for dx in -(r as isize)..=(r as isize) {
                                    for dz in -(r as isize)..=(r as isize) {
                                        if dx.abs() + dz.abs() > r as isize { continue; } // affects pyramid shape
                                        let is_in_bounds = x as isize + dx >= 0 && 
                                            x as isize + dx < for_voxels.res_voxels.grid_x_and_z as isize && 
                                            z as isize + dz >= 0 && 
                                            z as isize + dz < for_voxels.res_voxels.grid_x_and_z as isize;
                                        if is_in_bounds {
                                            let x_shadow = (x as isize + dx) as usize;
                                            let z_shadow = (z as isize + dz) as usize;
                                            let y_shadow = y - r;
                                            for_voxels.res_voxels.voxel_types[x_shadow][z_shadow][y_shadow] = VoxelType::Shadow;
                                            let add_value = 1.0 / (r as f32 * 10.0 * voxel_size.as_f32());
                                            for_voxels.res_voxels.voxel_shadow_values[x_shadow][z_shadow][y_shadow] += add_value;
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }

            // ground voxels
            info!(
                "[step {:03}/{:03}] [voxels] Calculating GROUND voxels",
                step_i,
                step_total,
            );

            for x in 0..for_voxels.res_voxels.grid_x_and_z {
                for z in 0..for_voxels.res_voxels.grid_x_and_z {
                    for_voxels.res_voxels.voxel_types[x][z][0] = VoxelType::Ground;
                }
            }

            // path voxels
            info!(
                "[step {:03}/{:03}] [voxels] Calculating PATH voxels",
                step_i,
                step_total,
            );

            let mut n_path_voxels = 0;
            for path in for_voxels.res_parcel_buildings_paths_plants.paths.iter() {
                let path_polygon_coords = path.iter().map(|&(y, x)| (x as f64, y as f64)).collect::<Vec<_>>();
                let path_polygon_linestring = LineString::from(path_polygon_coords);
                let path_polygon = geo::Polygon::new(path_polygon_linestring, vec![]);

                for x in 0..for_voxels.res_voxels.grid_x_and_z {
                    for z in 0..for_voxels.res_voxels.grid_x_and_z {
                        let x_f64 = (x as f64 * voxel_size.as_f32() as f64) - (res_args.width / 2.0) as f64;
                        let z_f64 = (z as f64 * voxel_size.as_f32() as f64) - (res_args.height / 2.0) as f64;
                        let point = Point::new(x_f64, z_f64);

                        if path_polygon.contains(&point) && for_voxels.res_voxels.voxel_types[x][z][0] != VoxelType::Path{
                            for_voxels.res_voxels.voxel_types[x][z][0] = VoxelType::Path;
                            n_path_voxels += 1;
                        }
                    }
                }
            }

            // shadow metric
            info!(
                "[step {:03}/{:03}] [voxels] Calculating shadow metric",
                step_i,
                step_total,
            );

            let n_columns = res_args.arg_voxel_shadow_metric_column_count as usize;
            let column_radius = res_args.arg_voxel_shadow_metric_column_radius as usize;
            let column_diameter = column_radius * 2 + 1;
            let mut rng = rand::rngs::StdRng::seed_from_u64(0);

            let mut column_base_center_candidates = Vec::new();
            for x in column_diameter..for_voxels.res_voxels.grid_x_and_z - column_diameter {
                for z in column_diameter..for_voxels.res_voxels.grid_x_and_z - column_diameter {
                    // Only consider positions on path at ground level
                    if for_voxels.res_voxels.voxel_types[x][z][0] == VoxelType::Path {
                        // Check if this path point is a "middle" by seeing if at least two neighbors are also Path
                        let mut neighbor_count = 0;
                        let neighbors = [
                            (x - 1, z),
                            (x + 1, z),
                            (x, z - 1),
                            (x, z + 1),
                        ];
                        for &(nx, nz) in neighbors.iter() {
                            if for_voxels.res_voxels.voxel_types[nx][nz][0] == VoxelType::Path {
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
                        if nx < for_voxels.res_voxels.grid_x_and_z && nz < for_voxels.res_voxels.grid_x_and_z {
                            for ny in 0..50 {
                                for_voxels.res_voxels.voxel_types[nx][nz][ny] = VoxelType::Special;
                                column_shadow_sums[i] += for_voxels.res_voxels.voxel_shadow_values[nx][nz][ny];
                            }
                        }
                    }
                }
            }

            let avg_column_shadow_sum = column_shadow_sums.iter().copied().sum::<f32>() / column_shadow_sums.len() as f32;
            info!(
                "[step {:03}/{:03}] [voxels] Calculated avg_column_shadow_sum: {}",
                step_i,
                step_total,
                avg_column_shadow_sum,
            );
            
            st.stage = OptStage::ApplyCandidate { settle_left: opt_cfg.settle_frames };
        }
        OptStage::SaveViewPosition { mut settle_left } => {
            if settle_left > 0 {
                settle_left -= 1;
                st.stage = OptStage::SaveViewPosition { settle_left };
                return;
            }

            // If the view-position render target wasn't created (should exist for optimize-inside), skip.
            let Some(viewpos_target) = render.viewpos_target.as_ref() else {
                st.stage = OptStage::SaveStep { settle_left: opt_cfg.settle_frames, step_idx: 0, after: AfterStep::StartGen };
                return;
            };

            let garden = res_args.max_width_or_height as f64;
            // Match the capture camera defaults used in setup():
            let _cam_x = if opt_cfg.camera_x.is_finite() { opt_cfg.camera_x } else { 0.0 };
            let _cam_z = if opt_cfg.camera_z.is_finite() { opt_cfg.camera_z } else { -0.45 * garden };

            st.save_viewpos_done = false;
            st.eval_id += 1;
            let save_eval_id = st.eval_id;
            let out_path = st.output_dir.join("view_position.png");
            let out_path_s = out_path.to_string_lossy().to_string();
            let tx = st.tx.clone();

            let cams_xz: Vec<(f64, f64, f64, f64)> = st
                .metric_views
                .iter()
                .map(|v| (v.cam_x, v.cam_z, v.look_x, v.look_z))
                .collect();

            commands
                .spawn(Screenshot::image(viewpos_target.0.clone()))
                .observe(save_view_positions_overlay_to_disk(out_path_s, cams_xz, garden))
                .observe(move |_trigger: Trigger<ScreenshotCaptured>| {
                    let _ = tx.send(OptMsg {
                        eval_id: save_eval_id,
                        kind: OptMsgKind::SavedViewPosition,
                        svf: None,
                        fit: None,
                        gen: None,
                        view_idx: None,
                    });
                });

            st.stage = OptStage::WaitSaveViewPosition;
        }
        OptStage::WaitSaveViewPosition => {
            if !st.save_viewpos_done {
                return;
            }
            // After warmup, capture baseline artifacts (step_00000) so step numbering is:
            // step_00000 = original scene, step_00001..step_{max_iters} = best-so-far after each generation.
            st.stage = OptStage::SaveStep { settle_left: opt_cfg.settle_frames, step_idx: 0, after: AfterStep::StartGen };
        }
        OptStage::StartGen => {
            let (_step_i, _step_total) = fmt_step(st.gen, opt_cfg.max_iters);
            // Always sample the next generation around the best-so-far solution.
            // This keeps the search anchored to the best scene even if a generation performs worse overall.
            if st.best_global_u.len() == st.cma.m.len() {
                st.cma.m.clone_from(&st.best_global_u);
            }
            st.population = st.cma.ask(&mut st.rng, &mut st.spare);
            st.cand_idx = 0;
            st.stage = OptStage::ApplyCandidate { settle_left: opt_cfg.settle_frames };
        }
        OptStage::ApplyCandidate { mut settle_left } => {
            if st.cand_idx >= st.population.len() {
                st.stage = OptStage::GenUpdate;
                return;
            }

            // Apply current candidate u to plant transforms (and swap assets to best aspect match).
            // Do this only once per candidate (on the first settle frame); subsequent frames just wait.
            if settle_left == opt_cfg.settle_frames {
                st.current_u = st.population[st.cand_idx].u.clone();
                st.pending_swap_entities.clear();
                st.current_species_log = apply_candidate_to_scene(
                    &opt_cfg,
                    &st.plants,
                    st.scale_uniform,
                    &st.current_u,
                    st.gmm.as_ref(),
                    &mut commands,
                    &swap,
                    &mut transforms_q,
                    &mut st.pending_swap_entities,
                );
            }

            // Dynamic settling: wait until swapped scenes are ready (or until timeout).
            // If we didn't swap anything, still wait at least 1 frame.
            let mut ready = true;
            if !st.pending_swap_entities.is_empty() {
                for &e in &st.pending_swap_entities {
                    if let Ok(inst) = swap.scene_instances_q.get(e) {
                        if !swap.scene_spawner.instance_is_ready(**inst) {
                            ready = false;
                            break;
                        }
                    } else {
                        ready = false;
                        break;
                    }
                }
            }
            if ready && !st.pending_swap_entities.is_empty() {
                settle_left = 0;
            }
            if st.pending_swap_entities.is_empty() && settle_left > 1 {
                settle_left = 1;
            }
            if settle_left > 0 {
                settle_left -= 1;
                st.stage = OptStage::ApplyCandidate { settle_left };
                return;
            }

            // No post-swap mesh-based renormalization needed: we rescale using the known model base XYZ.

            // Recompute voxel-based metrics (avg_column_shadow_sum + biomass).
            // This must happen after applying candidate scales so the metrics are candidate-dependent.
            let (step_i, step_total) = fmt_step(st.gen, opt_cfg.max_iters);
            let plant_roots: Vec<Entity> = st.plants.iter().map(|p| p.entity).collect();
            let vox = compute_voxel_metrics_for_scene(
                step_i,
                step_total,
                &mut for_voxels,
                &res_args,
                &swap.children,
                &plant_roots,
            );
            st.partial_shadow = Some(vox.avg_column_shadow_sum);
            st.partial_biomass = Some(vox.biomass);

            // Acoustic-exposure objective (paper Sec. "In-scene Rendering and
            // Metric Computation"): export the voxelized candidate and run the
            // Python diffusion solver. Skipped when the weight is zero.
            if opt_cfg.noise_reduction_weight > 0.0 {
                let scene = AcousticsScene {
                    res_voxels: &for_voxels.res_voxels,
                    buildings: &for_voxels.res_parcel_buildings_paths_plants.buildings,
                    res_args: &res_args,
                };
                match compute_noise_reduction_db_for_scene(&opt_cfg, &scene, &st.output_dir) {
                    Ok(db) => st.partial_noise = Some(db),
                    Err(e) => {
                        error!("acoustic objective failed ({}); using 0.0 dB for this candidate", e);
                        st.partial_noise = Some(0.0);
                    }
                }
            } else {
                // Inactive term: pin to the target so its squared error is zero.
                st.partial_noise = Some(opt_cfg.target_noise_reduction);
            }

            // Ensure quad is on fisheye.
            if let Ok(quad_entity) = render.output_quad_query.single() {
                commands.entity(quad_entity).insert(MeshMaterial3d(fisheye_handle.0.clone()));
            }

            // Start a new evaluation.
            st.eval_id += 1;
            st.partial_svf = None;
            st.partial_fit = None;

            // If views are disabled (views_max=0), skip view-based SVF/fit computation entirely.
            // This is useful for biomass/shadow-only runs.
            if st.metric_views.is_empty() {
                st.partial_svf = Some(opt_cfg.target_svf);
                st.partial_fit = Some(opt_cfg.target_fit);
                st.stage = OptStage::WaitMetrics;
                return;
            }

            // If SVF is not being optimized, skip fisheye capture entirely (major speedup).
            if opt_cfg.svf_weight <= 0.0 {
                let svf = opt_cfg.target_svf;
                st.partial_svf = Some(svf);
                for v in &mut st.metric_views_svf {
                    *v = Some(svf);
                }
                // Proceed directly to skyline metrics across views.
                for v in &mut st.metric_views_fit {
                    *v = None;
                }
                st.stage = OptStage::SwapToMetricView {
                    settle_left: opt_cfg.views_settle_frames.max(1),
                    view_idx: 0,
                };
                return;
            }

            // Compute SVF across all metric views first.
            for v in &mut st.metric_views_svf {
                *v = None;
            }
            st.stage = OptStage::SwapToFisheyeView {
                settle_left: opt_cfg.views_settle_frames.max(1),
                view_idx: 0,
            };
        }
        OptStage::SwapToFisheyeView { mut settle_left, view_idx } => {
            if view_idx >= st.metric_views.len() {
                // Aggregate SVF across views (or default to 0) and proceed to skyline metrics.
                let mut sum = 0.0;
                let mut count = 0usize;
                for v in &st.metric_views_svf {
                    if let Some(s) = *v {
                        sum += s;
                        count += 1;
                    }
                }
                st.partial_svf = Some(if count > 0 { sum / (count as f64) } else { 0.0 });

                // Now compute skyline metrics across all configured metric views.
                for v in &mut st.metric_views_fit {
                    *v = None;
                }
                st.stage = OptStage::SwapToMetricView {
                    settle_left: opt_cfg.views_settle_frames.max(1),
                    view_idx: 0,
                };
                return;
            }

            // Move fisheye face cameras to this view position.
            //
            // Important: the fisheye compositor shader (`fisheye_material.wgsl`) assumes the
            // face textures are axis-aligned in WORLD space:
            // - front  = -Z, back = +Z, left = -X, right = +X, up = +Y
            //
            // Therefore, we must NOT yaw/pitch these face cameras per view, otherwise the
            // fisheye will be stitched from mismatched directions (and can show "ground").
            let cam_y = if opt_cfg.camera_y.is_finite() { opt_cfg.camera_y } else { 1.6 };
            let v = st.metric_views[view_idx].clone();
            let pos = Vec3::new(v.cam_x as f32, cam_y as f32, v.cam_z as f32);

            let cam_query = cameras.p1();
            let mut set_cam = |name: &str, dir: Vec3, up_vec: Vec3| {
                for (e, nm) in cam_query.iter() {
                    if nm.as_str() != name {
                        continue;
                    }
                    if let Ok(mut tr) = transforms_q.get_mut(e) {
                        tr.translation = pos;
                        tr.look_at(pos + dir, up_vec);
                    }
                    break;
                }
            };
            set_cam("Cam_Front", Vec3::NEG_Z, Vec3::Y);
            set_cam("Cam_Back", Vec3::Z, Vec3::Y);
            set_cam("Cam_Right", Vec3::X, Vec3::Y);
            set_cam("Cam_Left", Vec3::NEG_X, Vec3::Y);
            // For the +Y face, keep a stable roll convention matching the shader (up = -Z).
            set_cam("Cam_Up", Vec3::Y, Vec3::NEG_Z);

            if settle_left > 0 {
                settle_left -= 1;
                st.stage = OptStage::SwapToFisheyeView { settle_left, view_idx };
                return;
            }

            // Capture fisheye and compute SVF for this view.
            if opt_cfg.log_candidate_metrics {
                let (step_i, step_total) = fmt_step(st.gen, opt_cfg.max_iters);
                info!(
                    "[step {:03}/{:03}] [cand {:02}/{}] [view {}/{}] Computing SVF from fish-eye view",
                    step_i,
                    step_total,
                    st.cand_idx + 1,
                    st.population.len(),
                    view_idx + 1,
                    st.metric_views.len()
                );
            }
            let eval_id = st.eval_id;
            let tx = st.tx.clone();
            let metrics_cfg = opt_cfg.metrics.clone();
            let view_i = view_idx;
            let mut ec = commands.spawn(Screenshot::primary_window());
            ec.observe(move |trigger: Trigger<ScreenshotCaptured>| {
                let img = trigger.event().0.clone();
                let svf = match img.try_into_dynamic() {
                    Ok(dyn_img) => {
                        let rgb = dyn_img.to_rgb8();
                        let (svf, _sky_px, _valid_px, _radius_px) =
                            compute_svf_from_rgb8(&rgb, metrics_cfg.svf_black_tolerance);
                        svf
                    }
                    Err(e) => {
                        warn!(
                            "SVF screenshot decode failed (eval_id={} view_idx={}): {}. Using svf=0.0 to avoid stalling.",
                            eval_id, view_i, e
                        );
                        0.0
                    }
                };
                let _ = tx.send(OptMsg {
                    eval_id,
                    kind: OptMsgKind::FisheyeMetrics,
                    svf: Some(svf),
                    fit: None,
                    gen: None,
                    view_idx: Some(view_i),
                });
            });
            if candidate_views_enabled(&opt_cfg, st.cand_idx) {
                let out_dir = candidate_dir(&st.output_dir, st.gen, st.cand_idx);
                ec.observe(save_to_disk_async(out_dir.join(format!("view_{view_idx:02}_fisheye.png"))));
            }
            st.stage = OptStage::WaitFisheyeView { view_idx };
        }
        OptStage::WaitFisheyeView { view_idx } => {
            if view_idx >= st.metric_views_svf.len() {
                return;
            }
            if st.metric_views_svf[view_idx].is_some() {
                let next = view_idx + 1;
                st.stage = OptStage::SwapToFisheyeView {
                    settle_left: opt_cfg.views_settle_frames.max(1),
                    view_idx: next,
                };
            }
        }
        OptStage::SwapToMetricView { mut settle_left, view_idx } => {
            if view_idx >= st.metric_views.len() {
                // Aggregate what we have (or default to 0) and proceed.
                let mut sum_fit = 0.0;
                let mut count = 0usize;
                for i in 0..st.metric_views.len() {
                    if let Some(f) = st.metric_views_fit[i] {
                        sum_fit += f;
                        count += 1;
                    }
                }
                if count > 0 {
                    st.partial_fit = Some(sum_fit / (count as f64));
                } else {
                    st.partial_fit = Some(0.0);
                }
                st.stage = OptStage::WaitMetrics;
                return;
            }

            // Update the movable camera transform to this view.
            let cam_y = if opt_cfg.camera_y.is_finite() { opt_cfg.camera_y } else { 1.6 };
            let mut metric_cam_entity: Option<Entity> = None;
            for (e, name) in cameras.p1().iter() {
                if name.as_str() == "Cam_MetricView" {
                    metric_cam_entity = Some(e);
                    break;
                }
            }
            let Some(cam_entity) = metric_cam_entity else {
                return;
            };
            let v = st.metric_views[view_idx].clone();
            if let Ok(mut tr) = transforms_q.get_mut(cam_entity) {
                tr.translation = Vec3::new(v.cam_x as f32, cam_y as f32, v.cam_z as f32);
                let pos = tr.translation;
                let target = look_target_with_pitch(pos, v.look_x as f32, v.look_z as f32, opt_cfg.views_look_pitch_deg);
                tr.look_at(target, Vec3::Y);
            }

            if settle_left > 0 {
                settle_left -= 1;
                st.stage = OptStage::SwapToMetricView { settle_left, view_idx };
                return;
            }

            let metric_view_target = &metric_view_target;

            // Request skyline metrics from the metric view render target.
            if opt_cfg.log_candidate_metrics {
                let (step_i, step_total) = fmt_step(st.gen, opt_cfg.max_iters);
                info!(
                    "[step {:03}/{:03}] [cand {:02}/{}] [view {}/{}] Computing skyline fit from camera view",
                    step_i,
                    step_total,
                    st.cand_idx + 1,
                    st.population.len(),
                    view_idx + 1,
                    st.metric_views.len()
                );
            }
            let eval_id = st.eval_id;
            let tx = st.tx.clone();
            let metrics_cfg = opt_cfg.metrics.clone();
            let palette = st.segmask_palette.clone();
            let view_i = view_idx;
            let fit_mode = metrics_cfg.skyline_fit_mode.trim().to_lowercase();
            let (sine_freq, sine_amp, sine_x_shift) = skyline_sine_params_for_view(&metrics_cfg, view_i);
            let sine_active = sine_freq > 0.0 && sine_amp > 0.0;
            let target_line_ab = if (fit_mode == "target_line_mse" || fit_mode == "plant_tops_mse" || sine_active)
                && view_i < metrics_cfg.skyline_fit_target_line_a_list.len()
                && view_i < metrics_cfg.skyline_fit_target_line_b_list.len()
            {
                Some((
                    metrics_cfg.skyline_fit_target_line_a_list[view_i],
                    metrics_cfg.skyline_fit_target_line_b_list[view_i],
                ))
            } else {
                None
            };
            let mut ec = commands.spawn(Screenshot::image(metric_view_target.0.clone()));
            ec.observe(move |trigger: Trigger<ScreenshotCaptured>| {
                let img = trigger.event().0.clone();
                // IMPORTANT: If skyline fit extraction fails, return a large penalty (not 0.0).
                // 0.0 corresponds to a perfect fit for MSE-style metrics and breaks optimization.
                let fit_fail_penalty: f64 = 1.0e6;
                let fit = match img.try_into_dynamic() {
                    Ok(dyn_img) => {
                        let rgb = dyn_img.to_rgb8();
                        match compute_skyline_metrics_from_rgb8_with_target_line(
                            &rgb,
                            &metrics_cfg,
                            target_line_ab,
                            Some((sine_freq, sine_amp, sine_x_shift)),
                            Some(&palette),
                        ) {
                            Some((fit, _phase)) => fit,
                            None => {
                                warn!(
                                    "Skyline fit failed (eval_id={} view_idx={}): skyline extraction returned None. Using fit={} penalty.",
                                    eval_id, view_i, fit_fail_penalty
                                );
                                fit_fail_penalty
                            }
                        }
                    }
                    Err(e) => {
                        warn!(
                            "Skyline screenshot decode failed (eval_id={} view_idx={}): {}. Using fit={} penalty.",
                            eval_id, view_i, e, fit_fail_penalty
                        );
                        fit_fail_penalty
                    }
                };
                let _ = tx.send(OptMsg {
                    eval_id,
                    kind: OptMsgKind::ViewMetrics,
                    svf: None,
                    fit: Some(fit),
                    gen: None,
                    view_idx: Some(view_i),
                });
            });
            // Optional per-candidate capture (reuses the same screenshot).
            if candidate_views_enabled(&opt_cfg, st.cand_idx) {
                let out_dir = candidate_dir(&st.output_dir, st.gen, st.cand_idx);
                ec.observe(save_to_disk_async(out_dir.join(format!("view_{view_idx:02}.png"))));
            }
            st.stage = OptStage::WaitMetricView { view_idx };
        }
        OptStage::WaitMetricView { view_idx } => {
            if view_idx >= st.metric_views.len() {
                return;
            }
            if st.metric_views_fit[view_idx].is_some() {
                if view_idx + 1 == st.metric_views.len() {
                    // No noisy logs; final candidate line will include aggregated metrics.
                }
                let next = view_idx + 1;
                if next >= st.metric_views.len() {
                    let mut sum_fit = 0.0;
                    let mut count = 0usize;
                    for i in 0..st.metric_views.len() {
                        if let Some(f) = st.metric_views_fit[i] {
                            sum_fit += f;
                            count += 1;
                        }
                    }
                    if count > 0 {
                        st.partial_fit = Some(sum_fit / (count as f64));
                    } else {
                        // IMPORTANT: No skyline fits were computed; treat as hard failure (not perfect fit).
                        st.partial_fit = Some(1.0e6);
                    }
                    st.stage = OptStage::WaitMetrics;
                } else {
                    st.stage = OptStage::SwapToMetricView {
                        settle_left: opt_cfg.views_settle_frames.max(1),
                        view_idx: next,
                    };
                }
            }
        }
        OptStage::WaitMetrics => {
            if let (Some(svf), Some(fit), Some(shadow), Some(biomass), Some(noise_reduction)) = (
                st.partial_svf,
                st.partial_fit,
                st.partial_shadow,
                st.partial_biomass,
                st.partial_noise,
            ) {
                // Compute objective and store.
                let mut effective_mults: Vec<f64> =
                    Vec::with_capacity(scale_param_count(st.scale_uniform, st.plants.len()));
                for (j, p) in st.plants.iter().enumerate() {
                    let (_new_radius, _new_height, eff_radius, eff_height) =
                        scaled_values_for_plant(&opt_cfg, p, st.scale_uniform, &st.current_u, j);
                    if st.scale_uniform {
                        effective_mults.push(uniform_effective_mult(p, eff_radius, eff_height));
                    } else {
                        effective_mults.push(eff_radius);
                        effective_mults.push(eff_height);
                    }
                }

                let obj = compute_objective(
                    &opt_cfg,
                    &st.orig_scales,
                    &effective_mults,
                    svf,
                    fit,
                    shadow,
                    biomass,
                    noise_reduction,
                    &st.metric_views_svf,
                    &st.metric_views_fit,
                );
                st.population[st.cand_idx].f = Some(obj);
                st.population[st.cand_idx].svf = Some(svf);
                st.population[st.cand_idx].fit = Some(fit);
                st.population[st.cand_idx].shadow = Some(shadow);
                st.population[st.cand_idx].biomass = Some(biomass);
                st.population[st.cand_idx].noise_reduction = Some(noise_reduction);

                // Optional per-candidate metrics JSON for quick inspection.
                if candidate_views_enabled(&opt_cfg, st.cand_idx) {
                    let out_dir = candidate_dir(&st.output_dir, st.gen, st.cand_idx);
                    let _ = fs::create_dir_all(&out_dir);
                    let path = out_dir.join("candidate_metrics.json");
                    let doc = serde_json::json!({
                        "gen": st.gen,
                        "cand_idx": st.cand_idx,
                        "objective": obj,
                        "svf": svf,
                        "svf_views": st.metric_views_svf,
                        "fit": fit,
                        "fit_views": st.metric_views_fit,
                        "avg_column_shadow_sum": shadow,
                        "biomass": biomass,
                        "noise_reduction_db": noise_reduction,
                        "views_mode": !st.metric_views.is_empty(),
                        "metric_views_count": st.metric_views.len(),
                    });
                    if let Ok(bytes) = serde_json::to_vec_pretty(&doc) {
                        let _ = fs::write(path, bytes);
                    }
                }

                if obj < st.best_global_f {
                    st.best_global_f = obj;
                    st.best_global_u = st.current_u.clone();
                    st.best_global_metrics = (svf, fit, shadow, biomass, noise_reduction);
                    st.best_species_log = st.current_species_log.clone();
                    if !st.metric_views.is_empty() {
                        st.best_global_svf_views = st.metric_views_svf.clone();
                        st.best_global_fit_views = st.metric_views_fit.clone();
                    }
                }

                if opt_cfg.log_candidate_metrics {
                    let (step_i, step_total) = fmt_step(st.gen, opt_cfg.max_iters);
                    info!(
                        "[step {:03}/{:03}] [cand {:02}/{}] f={:.6} svf={:.4} fit={:.4} shadow={:.4} biomass={:.3}",
                        step_i,
                        step_total,
                        st.cand_idx + 1,
                        st.population.len(),
                        obj,
                        svf,
                        fit,
                        shadow,
                        biomass
                    );
                }

                // Swap quad back to fisheye for the next candidate.
                if let Ok(quad_entity) = render.output_quad_query.single() {
                    commands.entity(quad_entity).insert(MeshMaterial3d(fisheye_handle.0.clone()));
                }

                st.cand_idx += 1;
                st.partial_shadow = None;
                st.partial_biomass = None;
                st.stage = OptStage::ApplyCandidate { settle_left: opt_cfg.settle_frames };
            }
        }
        OptStage::GenUpdate => {
            let pop = std::mem::take(&mut st.population);
            st.cma.tell(st.gen, pop.clone());

            // Find best in generation (store + log).
            let mut best_f = f64::INFINITY;
            let mut best_svf = 0.0;
            let mut best_fit = 0.0;
            let mut best_shadow = 0.0;
            let mut best_biomass = 0.0;
            let mut best_u: Option<Vec<f64>> = None;
            for c in &pop {
                if let (Some(f), Some(svf), Some(fit), Some(shadow), Some(biomass)) =
                    (c.f, c.svf, c.fit, c.shadow, c.biomass)
                {
                    if f < best_f {
                        best_f = f;
                        best_svf = svf;
                        best_fit = fit;
                        best_shadow = shadow;
                        best_biomass = biomass;
                        best_u = Some(c.u.clone());
                    }
                }
            }
            if best_f.is_finite() {
                st.best_gen_f = best_f;
                st.best_gen_metrics = (best_svf, best_fit, best_shadow, best_biomass);
                if let Some(u) = best_u {
                    st.best_gen_u = u;
                }
                // Always log per-generation summary metrics (not per-candidate).
                let (step_i, step_total) = fmt_step(st.gen, opt_cfg.max_iters);
                info!(
                    "[step {:03}/{:03}] best_gen_f={:.6} svf={:.4} fit={:.4} shadow={:.4} biomass={:.3} sigma={:.4}",
                    step_i,
                    step_total,
                    best_f,
                    best_svf,
                    best_fit,
                    best_shadow,
                    best_biomass,
                    st.cma.sigma
                );
            }

            st.gen += 1;

            // Two-stage optimization: after `two_stage_uniform_iters` generations, switch from
            // uniform parameterization (n_plants) to per-axis parameterization (2*n_plants).
            if st.gmm.is_none() && !opt_cfg.scale_uniform && st.scale_uniform && opt_cfg.two_stage_uniform_iters > 0 && st.gen >= opt_cfg.two_stage_uniform_iters {
                let n_plants = st.plants.len().max(1);
                let mut x0_fine: Vec<f64> = Vec::with_capacity(n_plants * 2);
                for j in 0..n_plants {
                    let u = st.cma.m.get(j).copied().unwrap_or(0.0);
                    x0_fine.push(u);
                    x0_fine.push(u);
                }
                let sigma_fine = opt_cfg.sigma0;

                // Expand stored u-vectors to match the new dimensionality.
                let expand = |u: &Vec<f64>| -> Vec<f64> {
                    let mut out = Vec::with_capacity(u.len() * 2);
                    for &x in u {
                        out.push(x);
                        out.push(x);
                    }
                    out
                };
                st.best_global_u = expand(&st.best_global_u);
                st.best_gen_u = expand(&st.best_gen_u);
                st.current_u = expand(&st.current_u);

                st.cma = CmaEsDiag::new(x0_fine, sigma_fine);
                st.scale_uniform = false;
                st.spare = None;

                info!(
                    "[step {:03}/{:03}] Switching to fine (radius/height) stage: n={} sigma0={:.3}",
                    st.gen,
                    opt_cfg.max_iters,
                    st.cma.n,
                    sigma_fine
                );
            }

            if opt_cfg.save_step_images {
                // Step index equals number of completed generations (so last step is step_{max_iters}).
                let step_idx = st.gen;
                let after = if st.gen >= opt_cfg.max_iters { AfterStep::FinalSave } else { AfterStep::StartGen };
                st.stage = OptStage::SaveStep { settle_left: opt_cfg.settle_frames, step_idx, after };
            } else if st.gen >= opt_cfg.max_iters {
                st.stage = OptStage::FinalSave { settle_left: opt_cfg.settle_frames };
            } else {
                st.stage = OptStage::StartGen;
            }
        }
        OptStage::SaveStep { mut settle_left, step_idx, after } => {
            // Render and save best global so far for this step.
            // step_00000 is baseline; steps 1..max_iters correspond to best-so-far after each generation.
            if step_idx > 0 && settle_left == opt_cfg.settle_frames {
                st.current_u = st.best_global_u.clone();
                st.pending_swap_entities.clear();
                // Allow extra time for swapped GLTF scenes to finish loading before we capture screenshots.
                // This avoids step overlays changing even when best_global doesn't change.
                st.save_swap_wait_left = 300;
                let _ = apply_candidate_to_scene(
                    &opt_cfg,
                    &st.plants,
                    st.scale_uniform,
                    &st.current_u,
                    st.gmm.as_ref(),
                    &mut commands,
                    &swap,
                    &mut transforms_q,
                    &mut st.pending_swap_entities,
                );
            }

            // Before settling down and capturing, wait (with a bounded budget) for swapped scenes to be ready.
            if !st.pending_swap_entities.is_empty() && settle_left > 0 {
                let mut ready = true;
                for &e in &st.pending_swap_entities {
                    if let Ok(inst) = swap.scene_instances_q.get(e) {
                        if !swap.scene_spawner.instance_is_ready(**inst) {
                            ready = false;
                            break;
                        }
                    } else {
                        ready = false;
                        break;
                    }
                }
                if !ready {
                    if st.save_swap_wait_left > 0 {
                        st.save_swap_wait_left -= 1;
                        st.stage = OptStage::SaveStep { settle_left, step_idx, after };
                        return;
                    } else {
                        warn!(
                            "SaveStep: swapped scenes still not ready after wait budget; capturing anyway (step={:05})",
                            step_idx
                        );
                    }
                } else {
                    st.pending_swap_entities.clear();
                }
            }

            if settle_left > 0 {
                settle_left -= 1;
                st.stage = OptStage::SaveStep { settle_left, step_idx, after };
                return;
            }

            // No post-swap mesh-based renormalization needed: we rescale using the known model base XYZ.

            // Ensure quad is fisheye.
            if let Ok(quad_entity) = render.output_quad_query.single() {
                commands.entity(quad_entity).insert(MeshMaterial3d(fisheye_handle.0.clone()));
            }

            let sd = step_dir(&st.output_dir, step_idx);
            let _ = fs::create_dir_all(&sd);

            // Write optimizer metadata early for this step.
            // The step summary lives in `step_XXXXX/aggregated_metrics.json`.
            let metrics_path = sd.join(step_aggregated_metrics_path(step_idx));
            let best_global_f = if st.best_global_f.is_finite() { Some(st.best_global_f) } else { None };
            write_metrics_json_merge(
                &metrics_path,
                serde_json::json!({
                    "optimizer_step": step_idx,
                    "optimizer_gen": if step_idx > 0 { Some(step_idx - 1) } else { None },
                    "optimizer_kind": if step_idx == 0 { "baseline" } else { "step" },
                    "optimizer_best_global_f": best_global_f,
                    "optimizer_max_iters": opt_cfg.max_iters
                }),
            );

            // Write per-step optimized plants JSON matching this step's rendered scene.
            // This captures both the best-so-far scales and the chosen asset variants.
            let plants_path = res_args.arg_plants_json.clone();
            let out_plants_path = sd.join("optimized_plants.json");
            if let Ok(f) = File::open(&plants_path) {
                let reader = BufReader::new(f);
                if let Ok(mut doc) = serde_json::from_reader::<_, Value>(reader) {
                    if let Some(arr) = doc.get_mut("plants").and_then(|v| v.as_array_mut()) {
                        for (j, p) in st.plants.iter().enumerate() {
                            let (new_radius, new_height, _eff_radius, _eff_height) =
                                scaled_values_for_plant(&opt_cfg, p, st.scale_uniform, &st.best_global_u, j);
                            if let Some(obj) = arr.get_mut(p.json_index).and_then(|v| v.as_object_mut()) {
                                let models = match p.class {
                                    PlantClass::Shrub => &swap.plant_model_catalog.shrub_models,
                                    PlantClass::SmallTree => &swap.plant_model_catalog.smalltree_models,
                                    PlantClass::BigTree => &swap.plant_model_catalog.bigtree_models,
                                };
                                let chosen_name = swap
                                    .scene_roots_q
                                    .get(p.entity)
                                    .ok()
                                    .and_then(|r| model_name_for_handle(models, &r.0))
                                    .unwrap_or("unknown");

                                if !obj.contains_key("type_name_original") {
                                    if let Some(v) = obj.get("type_name").cloned() {
                                        obj.insert("type_name_original".to_string(), v);
                                    }
                                }
                                obj.insert("type_name".to_string(), Value::from(chosen_name));
                                obj.insert("scale_radius".to_string(), Value::from(new_radius));
                                obj.insert("scale_height".to_string(), Value::from(new_height));
                                if obj.contains_key("scale") {
                                    let avg = 0.5 * (new_radius + new_height);
                                    obj.insert("scale".to_string(), Value::from(avg));
                                }
                            }
                        }
                        if let Ok(bytes) = serde_json::to_vec_pretty(&doc) {
                            let _ = fs::write(&out_plants_path, bytes);
                        }
                    }
                }
            }

            // Save fisheye per view (and compute SVF per view) before saving metric views.
            if opt_cfg.svf_weight <= 0.0 {
                st.save_fisheye_done = true;
                st.save_fisheye_view_done = true;
                st.stage = OptStage::SaveMetricView {
                    settle_left: opt_cfg.views_settle_frames.max(1),
                    step_idx,
                    after,
                    view_idx: 0,
                };
            } else {
                st.save_fisheye_done = false;
                st.save_fisheye_view_done = false;
                st.stage = OptStage::SaveStepFisheyeView {
                    settle_left: opt_cfg.views_settle_frames.max(1),
                    step_idx,
                    after,
                    view_idx: 0,
                };
            }
            return;
        }
        OptStage::SaveStepFisheyeView { mut settle_left, step_idx, after, view_idx } => {
            if view_idx >= st.metric_views.len() {
                // Done saving per-view fisheyes for this step.
                st.save_fisheye_done = true;
                st.stage = OptStage::WaitSaveFisheye { step_idx, after };
                return;
            }

            // Move fisheye face cameras to this view position (axis-aligned; see note above).
            let cam_y = if opt_cfg.camera_y.is_finite() { opt_cfg.camera_y } else { 1.6 };
            let v = st.metric_views[view_idx].clone();
            let pos = Vec3::new(v.cam_x as f32, cam_y as f32, v.cam_z as f32);
            let cam_query = cameras.p1();
            let mut set_cam = |name: &str, dir: Vec3, up_vec: Vec3| {
                for (e, nm) in cam_query.iter() {
                    if nm.as_str() != name {
                        continue;
                    }
                    if let Ok(mut tr) = transforms_q.get_mut(e) {
                        tr.translation = pos;
                        tr.look_at(pos + dir, up_vec);
                    }
                    break;
                }
            };
            set_cam("Cam_Front", Vec3::NEG_Z, Vec3::Y);
            set_cam("Cam_Back", Vec3::Z, Vec3::Y);
            set_cam("Cam_Right", Vec3::X, Vec3::Y);
            set_cam("Cam_Left", Vec3::NEG_X, Vec3::Y);
            set_cam("Cam_Up", Vec3::Y, Vec3::NEG_Z);

            if settle_left > 0 {
                settle_left -= 1;
                st.stage = OptStage::SaveStepFisheyeView { settle_left, step_idx, after, view_idx };
                return;
            }

            st.save_fisheye_view_done = false;
            st.eval_id += 1;
            let save_eval_id = st.eval_id;
            let tx = st.tx.clone();
            let metrics_cfg = opt_cfg.metrics.clone();

            let sd = step_dir(&st.output_dir, step_idx);
            let _ = fs::create_dir_all(&sd);
            let view_path = sd.join(format!("view_{view_idx:02}_fisheye.png"));
            let view_path_s = view_path.to_string_lossy().to_string();

            // Capture fisheye (primary window), save per-view fisheye image, and write SVF into its metrics JSON.
            let mut ec = commands.spawn(Screenshot::primary_window());
            ec.observe(save_to_disk(view_path_s.clone()));
            ec.observe(move |trigger: Trigger<ScreenshotCaptured>| {
                let img = trigger.event().0.clone();
                let dyn_img = match img.try_into_dynamic() {
                    Ok(d) => d,
                    Err(_) => return,
                };
                let rgb = dyn_img.to_rgb8();
                let (svf, _sky_px, _valid_px, _radius_px) = compute_svf_from_rgb8(&rgb, metrics_cfg.svf_black_tolerance);
                // Merge SVF into the same per-view metrics file that skyline metrics use (`view_XX_metrics.json`).
                // This avoids splitting fisheye metrics into a separate file.
                let view_metrics_path = sd.join(format!("view_{view_idx:02}_metrics.json"));
                write_metrics_json_merge(
                    &view_metrics_path,
                    serde_json::json!({
                        "svf": svf,
                        "svf_black_tolerance": metrics_cfg.svf_black_tolerance
                    }),
                );
                let _ = tx.send(OptMsg {
                    eval_id: save_eval_id,
                    kind: OptMsgKind::SavedFisheyeView,
                    svf: Some(svf),
                    fit: None,
                    gen: Some(step_idx),
                    view_idx: Some(view_idx),
                });
            });

            st.stage = OptStage::WaitSaveStepFisheyeView { step_idx, after, view_idx };
        }
        OptStage::WaitSaveStepFisheyeView { step_idx, after, view_idx } => {
            if !st.save_fisheye_view_done {
                return;
            }
            st.stage = OptStage::SaveStepFisheyeView {
                settle_left: opt_cfg.views_settle_frames.max(1),
                step_idx,
                after,
                view_idx: view_idx + 1,
            };
        }
        OptStage::WaitSaveFisheye { step_idx, after } => {
            if !st.save_fisheye_done {
                return;
            }
            if opt_cfg.save_face_views {
                // Save the 4 individual face views from the existing capture cameras before panorama save.
                // This does NOT spawn new cameras: it screenshots the render targets already produced by
                // Cam_Front / Cam_Back / Cam_Left / Cam_Right.
                let face_camera_query = cameras.p0();
                let sd = step_dir(&st.output_dir, step_idx);
                if let Some(img) = find_named_camera_image_target(&face_camera_query, "Cam_Front") {
                    let p = sd
                        .join("front.png")
                        .to_string_lossy()
                        .to_string();
                    commands.spawn(Screenshot::image(img)).observe(save_to_disk(p));
                }
                if let Some(img) = find_named_camera_image_target(&face_camera_query, "Cam_Back") {
                    let p = sd
                        .join("back.png")
                        .to_string_lossy()
                        .to_string();
                    commands.spawn(Screenshot::image(img)).observe(save_to_disk(p));
                }
                if let Some(img) = find_named_camera_image_target(&face_camera_query, "Cam_Left") {
                    let p = sd
                        .join("left.png")
                        .to_string_lossy()
                        .to_string();
                    commands.spawn(Screenshot::image(img)).observe(save_to_disk(p));
                }
                if let Some(img) = find_named_camera_image_target(&face_camera_query, "Cam_Right") {
                    let p = sd
                        .join("right.png")
                        .to_string_lossy()
                        .to_string();
                    commands.spawn(Screenshot::image(img)).observe(save_to_disk(p));
                }
            }

            st.stage = OptStage::SaveMetricView {
                settle_left: opt_cfg.views_settle_frames.max(1),
                step_idx,
                after,
                view_idx: 0,
            };
        }
        OptStage::SaveMetricView { mut settle_left, step_idx, after, view_idx } => {
            if view_idx >= st.metric_views.len() {
                // Done saving views for this step.

                // In views-mode, write a step-level aggregate metrics JSON that matches what the optimizer uses.
                // Per-view metrics live in `step_XXXXX/view_YY_metrics.json`.
                let sd = step_dir(&st.output_dir, step_idx);
                let metrics_path = sd.join(step_aggregated_metrics_path(step_idx));
                let views_count = st.metric_views.len();
                if views_count > 0 {
                    let mut svf_views: Vec<Option<f64>> = Vec::with_capacity(views_count);
                    let mut fit_views: Vec<Option<f64>> = Vec::with_capacity(views_count);
                    let (mut svf_avg, mut fit_avg, mut shadow_avg, mut biomass_avg, mut noise_avg) = st.best_global_metrics;

                    if step_idx == 0 {
                        // Baseline: read per-view metrics from the just-written files and seed best_global_*.
                        let read_key = |p: &Path, key: &str| -> Option<f64> {
                            let s = fs::read_to_string(p).ok()?;
                            let v: serde_json::Value = serde_json::from_str(&s).ok()?;
                            v.get(key).and_then(|x| x.as_f64())
                        };
                        let mut sum_svf = 0.0;
                        let mut sum_fit = 0.0;
                        let mut c_svf = 0usize;
                        let mut c_fit = 0usize;

                        for i in 0..views_count {
                            let view_p = sd.join(format!("view_{i:02}_metrics.json"));
                            let svf_i = read_key(&view_p, "svf");
                            let fit_i = read_key(&view_p, "fit");
                            svf_views.push(svf_i);
                            fit_views.push(fit_i);
                            if let Some(v) = svf_i { sum_svf += v; c_svf += 1; }
                            if let Some(v) = fit_i { sum_fit += v; c_fit += 1; }
                        }
                        svf_avg = if c_svf > 0 { sum_svf / (c_svf as f64) } else { 0.0 };
                        fit_avg = if c_fit > 0 { sum_fit / (c_fit as f64) } else { 0.0 };

                        // Baseline voxel metrics: compute from current (multiplier=1.0) scene.
                        // This matches what the optimizer would use for candidate evaluation.
                        let plant_roots: Vec<Entity> = st.plants.iter().map(|p| p.entity).collect();
                        let vox = compute_voxel_metrics_for_scene(
                            0,
                            opt_cfg.max_iters,
                            &mut for_voxels,
                            &res_args,
                            &swap.children,
                            &plant_roots,
                        );
                        shadow_avg = vox.avg_column_shadow_sum;
                        biomass_avg = vox.biomass;

                        // Baseline acoustic exposure (multiplier = 1.0 scene), same
                        // gating as candidate evaluation.
                        if opt_cfg.noise_reduction_weight > 0.0 {
                            let scene = AcousticsScene {
                                res_voxels: &for_voxels.res_voxels,
                                buildings: &for_voxels.res_parcel_buildings_paths_plants.buildings,
                                res_args: &res_args,
                            };
                            noise_avg = match compute_noise_reduction_db_for_scene(&opt_cfg, &scene, &st.output_dir) {
                                Ok(db) => db,
                                Err(e) => {
                                    error!("baseline acoustic objective failed ({}); using 0.0 dB", e);
                                    0.0
                                }
                            };
                        } else {
                            noise_avg = opt_cfg.target_noise_reduction;
                        }

                        // Seed best_global_* to match baseline (multiplier=1.0).
                        let effective_mults = vec![
                            1.0_f64;
                            scale_param_count(st.scale_uniform, st.plants.len().max(1))
                        ];
                        let obj = compute_objective(
                            &opt_cfg,
                            &st.orig_scales,
                            &effective_mults,
                            svf_avg,
                            fit_avg,
                            shadow_avg,
                            biomass_avg,
                            noise_avg,
                            &svf_views,
                            &fit_views,
                        );
                        st.best_global_metrics = (svf_avg, fit_avg, shadow_avg, biomass_avg, noise_avg);
                        st.best_global_f = obj;
                        st.best_global_svf_views = svf_views.clone();
                        st.best_global_fit_views = fit_views.clone();

                        let (step_i, step_total) = fmt_step(0, opt_cfg.max_iters);
                        info!(
                            "[step {:03}/{:03}] baseline_f={:.6} svf={:.4} fit={:.4} shadow={:.4} biomass={:.3}",
                            step_i,
                            step_total,
                            obj,
                            svf_avg,
                            fit_avg,
                            shadow_avg,
                            biomass_avg
                        );
                        write_metrics_json_merge(
                            &metrics_path,
                            serde_json::json!({
                                "optimizer_best_global_f": if obj.is_finite() { Some(obj) } else { None },
                                "optimizer_best_global_metrics_eval": { "svf": svf_avg, "fit": fit_avg, "avg_column_shadow_sum": shadow_avg, "biomass": biomass_avg, "noise_reduction_db": noise_avg }
                            }),
                        );
                    } else {
                        // Non-baseline steps: use the optimizer's best_global metrics and per-view arrays captured at evaluation time.
                        svf_views = st.best_global_svf_views.clone();
                        fit_views = st.best_global_fit_views.clone();
                    }

                    write_metrics_json_merge(
                        &metrics_path,
                        serde_json::json!({
                            "metric_mode": "views",
                            "metric_views_count": views_count,
                            "svf": svf_avg,
                            "fit": fit_avg,
                            "avg_column_shadow_sum": shadow_avg,
                            "biomass": biomass_avg,
                            "noise_reduction_db": noise_avg,
                            "species_assignments": if st.gmm.is_some() { serde_json::to_value(&st.best_species_log).unwrap_or(serde_json::Value::Null) } else { serde_json::Value::Null },
                            "svf_views": svf_views,
                            "fit_views": fit_views
                        }),
                    );
                } else {
                    // No-views mode: still write step-level metrics (shadow/biomass) so plots have data.
                    // SVF/fit are treated as fixed defaults (targets) when views are disabled.
                    let (mut svf_avg, mut fit_avg, mut shadow_avg, mut biomass_avg, mut noise_avg) = st.best_global_metrics;
                    let svf_views: Vec<Option<f64>> = Vec::new();
                    let fit_views: Vec<Option<f64>> = Vec::new();

                    if step_idx == 0 {
                        // Baseline voxel metrics: compute from current (multiplier=1.0) scene.
                        let plant_roots: Vec<Entity> = st.plants.iter().map(|p| p.entity).collect();
                        let vox = compute_voxel_metrics_for_scene(
                            0,
                            opt_cfg.max_iters,
                            &mut for_voxels,
                            &res_args,
                            &swap.children,
                            &plant_roots,
                        );
                        shadow_avg = vox.avg_column_shadow_sum;
                        biomass_avg = vox.biomass;
                        svf_avg = opt_cfg.target_svf;
                        fit_avg = opt_cfg.target_fit;

                        // Baseline acoustic exposure (multiplier = 1.0 scene), same
                        // gating as candidate evaluation.
                        if opt_cfg.noise_reduction_weight > 0.0 {
                            let scene = AcousticsScene {
                                res_voxels: &for_voxels.res_voxels,
                                buildings: &for_voxels.res_parcel_buildings_paths_plants.buildings,
                                res_args: &res_args,
                            };
                            noise_avg = match compute_noise_reduction_db_for_scene(&opt_cfg, &scene, &st.output_dir) {
                                Ok(db) => db,
                                Err(e) => {
                                    error!("baseline acoustic objective failed ({}); using 0.0 dB", e);
                                    0.0
                                }
                            };
                        } else {
                            noise_avg = opt_cfg.target_noise_reduction;
                        }

                        // Seed best_global_* to match baseline (multiplier=1.0).
                        let effective_mults = vec![
                            1.0_f64;
                            scale_param_count(st.scale_uniform, st.plants.len().max(1))
                        ];
                        let obj = compute_objective(
                            &opt_cfg,
                            &st.orig_scales,
                            &effective_mults,
                            svf_avg,
                            fit_avg,
                            shadow_avg,
                            biomass_avg,
                            noise_avg,
                            &svf_views,
                            &fit_views,
                        );
                        st.best_global_metrics = (svf_avg, fit_avg, shadow_avg, biomass_avg, noise_avg);
                        st.best_global_f = obj;
                        st.best_global_svf_views = svf_views.clone();
                        st.best_global_fit_views = fit_views.clone();

                        write_metrics_json_merge(
                            &metrics_path,
                            serde_json::json!({
                                "optimizer_best_global_f": if obj.is_finite() { Some(obj) } else { None },
                                "optimizer_best_global_metrics_eval": { "svf": svf_avg, "fit": fit_avg, "avg_column_shadow_sum": shadow_avg, "biomass": biomass_avg, "noise_reduction_db": noise_avg }
                            }),
                        );
                    }

                    write_metrics_json_merge(
                        &metrics_path,
                        serde_json::json!({
                            "metric_mode": "no_views",
                            "metric_views_count": 0,
                            "svf": svf_avg,
                            "fit": fit_avg,
                            "avg_column_shadow_sum": shadow_avg,
                            "biomass": biomass_avg,
                            "species_assignments": if st.gmm.is_some() { serde_json::to_value(&st.best_species_log).unwrap_or(serde_json::Value::Null) } else { serde_json::Value::Null },
                            "noise_reduction_db": noise_avg,
                            "svf_views": svf_views,
                            "fit_views": fit_views
                        }),
                    );
                }

                match after {
                    AfterStep::StartGen => st.stage = OptStage::StartGen,
                    AfterStep::FinalSave => st.stage = OptStage::FinalSave { settle_left: opt_cfg.settle_frames },
                }
                return;
            }

            // Move metric-view camera to this view.
            let cam_y = if opt_cfg.camera_y.is_finite() { opt_cfg.camera_y } else { 1.6 };
            let mut metric_cam_entity: Option<Entity> = None;
            for (e, name) in cameras.p1().iter() {
                if name.as_str() == "Cam_MetricView" {
                    metric_cam_entity = Some(e);
                    break;
                }
            }
            let Some(cam_entity) = metric_cam_entity else {
                return;
            };
            let v = st.metric_views[view_idx].clone();
            if let Ok(mut tr) = transforms_q.get_mut(cam_entity) {
                tr.translation = Vec3::new(v.cam_x as f32, cam_y as f32, v.cam_z as f32);
                let pos = tr.translation;
                let target = look_target_with_pitch(pos, v.look_x as f32, v.look_z as f32, opt_cfg.views_look_pitch_deg);
                tr.look_at(target, Vec3::Y);
            }

            if settle_left > 0 {
                settle_left -= 1;
                st.stage = OptStage::SaveMetricView { settle_left, step_idx, after, view_idx };
                return;
            }

            let metric_view_target = &metric_view_target;

            st.save_metric_view_done = false;
            st.eval_id += 1;
            let save_eval_id = st.eval_id;
            let tx = st.tx.clone();
            let sd = step_dir(&st.output_dir, step_idx);
            let _ = fs::create_dir_all(&sd);
            let view_png = sd.join(format!("view_{view_idx:02}.png"));
            let view_overlay = sd.join(format!("view_{view_idx:02}_overlay.png"));
            let metrics_cfg = opt_cfg.metrics.clone();

            // info!(
            //     "Scheduling metric view save: step={:05} view_idx={} eval_id={} -> {}",
            //     step_idx,
            //     view_idx,
            //     save_eval_id,
            //     view_png.display()
            // );

            let fit_mode = metrics_cfg.skyline_fit_mode.trim().to_lowercase();
            let (sine_freq, sine_amp, sine_x_shift) = skyline_sine_params_for_view(&metrics_cfg, view_idx);
            let sine_active = sine_freq > 0.0 && sine_amp > 0.0;
            let target_line_ab = if (fit_mode == "target_line_mse" || fit_mode == "plant_tops_mse" || sine_active)
                && view_idx < metrics_cfg.skyline_fit_target_line_a_list.len()
                && view_idx < metrics_cfg.skyline_fit_target_line_b_list.len()
            {
                Some((
                    metrics_cfg.skyline_fit_target_line_a_list[view_idx],
                    metrics_cfg.skyline_fit_target_line_b_list[view_idx],
                ))
            } else {
                None
            };
            let mut ec = commands.spawn(Screenshot::image(metric_view_target.0.clone()));
            ec.observe(save_to_disk(view_png.clone()));
            ec.observe(save_skyline_metrics_and_overlay_to_disk_with_target_line(
                view_png.clone(),
                view_overlay,
                metrics_cfg,
                target_line_ab,
                Some((sine_freq, sine_amp, sine_x_shift)),
                Some(st.segmask_palette.clone()),
            ));
            ec.observe(move |_trigger: Trigger<ScreenshotCaptured>| {
                // info!(
                //     "Metric view screenshot captured: step={:05} view_idx={} eval_id={}",
                //     step_idx, view_idx, save_eval_id
                // );
                let _ = tx.send(OptMsg {
                    eval_id: save_eval_id,
                    kind: OptMsgKind::SavedMetricView,
                    svf: None,
                    fit: None,
                    gen: Some(step_idx),
                    view_idx: Some(view_idx),
                });
            });

            st.stage = OptStage::WaitSaveMetricView { step_idx, after, view_idx };
        }
        OptStage::WaitSaveMetricView { step_idx, after, view_idx } => {
            if !st.save_metric_view_done {
                // Helpful breadcrumb if we get stuck waiting for the screenshot callback.
                if (step_idx == 0 && view_idx == 0) || (view_idx == 0 && step_idx % 5 == 0) {
                    // info!(
                    //     "Waiting for metric view save... step={:05} view_idx={} eval_id={}",
                    //     step_idx, view_idx, st.eval_id
                    // );
                }
                return;
            }
            st.stage = OptStage::SaveMetricView {
                settle_left: opt_cfg.views_settle_frames.max(1),
                step_idx,
                after,
                view_idx: view_idx + 1,
            };
        }
        OptStage::FinalSave { mut settle_left } => {
            // Apply best global and save final images + optimized_plants.json, then exit.
            if settle_left == opt_cfg.settle_frames {
                st.current_u = st.best_global_u.clone();
                st.pending_swap_entities.clear();
                st.save_swap_wait_left = 300;
                for (j, p) in st.plants.iter().enumerate() {
                    let (new_radius, new_height, _eff_radius, _eff_height) =
                        scaled_values_for_plant(&opt_cfg, p, st.scale_uniform, &st.current_u, j);

                    let desired_world_w = (new_radius * p.ref_width) as f32;
                    let desired_world_h = (new_height * p.ref_height) as f32;
                    let models = match p.class {
                        PlantClass::Shrub => &swap.plant_model_catalog.shrub_models,
                        PlantClass::SmallTree => &swap.plant_model_catalog.smalltree_models,
                        PlantClass::BigTree => &swap.plant_model_catalog.bigtree_models,
                    };
                    let current_handle = swap.scene_roots_q.get(p.entity).ok().map(|r| &r.0);

                    let cur_model = current_handle
                        .and_then(|h| find_model_by_handle(models, h))
                        .unwrap_or(&models[0]);
                    let eps = 1e-6_f32;
                    let sx0 = desired_world_w / cur_model.base_width.abs().max(eps);
                    let sy0 = desired_world_h / cur_model.base_height.abs().max(eps);
                    let current_world_xyz = Vec3::new(
                        sx0 * cur_model.base_x,
                        sy0 * cur_model.base_y,
                        sx0 * cur_model.base_z,
                    );
                    let chosen = pick_model_by_aspect_with_hysteresis(
                        models,
                        current_world_xyz,
                        current_handle,
                        opt_cfg.asset_switch_hysteresis,
                    );

                    let mut need_swap = true;
                    if let Ok(root) = swap.scene_roots_q.get(p.entity) {
                        if root.0 == chosen.handle {
                            need_swap = false;
                        }
                    }
                    if need_swap {
                        // Only despawn direct children recursively (avoid double-despawning the same subtree).
                        if let Ok(children) = swap.children.get(p.entity) {
                            for child in children.iter() {
                                commands.entity(child).despawn();
                            }
                        }
                        commands.entity(p.entity).remove::<SceneInstance>();
                        commands.entity(p.entity).insert(SceneRoot(chosen.handle.clone()));
                        commands.entity(p.entity).insert(SegmaskMaterialIndex {
                            index: p.json_index as i32 + 1,
                        });
                        st.pending_swap_entities.push(p.entity);
                    }
                    if let Ok(mut tr) = transforms_q.get_mut(p.entity) {
                        let sx = current_world_xyz.x / chosen.base_x.abs().max(eps);
                        let sy = current_world_xyz.y / chosen.base_y.abs().max(eps);
                        let sz = current_world_xyz.z / chosen.base_z.abs().max(eps);
                        tr.scale = Vec3::new(sx, sy, sz);
                    }
                }
            }

            if !st.pending_swap_entities.is_empty() && settle_left > 0 {
                let mut ready = true;
                for &e in &st.pending_swap_entities {
                    if let Ok(inst) = swap.scene_instances_q.get(e) {
                        if !swap.scene_spawner.instance_is_ready(**inst) {
                            ready = false;
                            break;
                        }
                    } else {
                        ready = false;
                        break;
                    }
                }
                if !ready {
                    if st.save_swap_wait_left > 0 {
                        st.save_swap_wait_left -= 1;
                        st.stage = OptStage::FinalSave { settle_left };
                        return;
                    } else {
                        warn!(
                            "FinalSave: swapped scenes still not ready after wait budget; capturing anyway"
                        );
                    }
                } else {
                    st.pending_swap_entities.clear();
                }
            }

            if settle_left > 0 {
                settle_left -= 1;
                st.stage = OptStage::FinalSave { settle_left };
                return;
            }

            // No post-swap mesh-based renormalization needed: we rescale using the known model base XYZ.

            // Ensure quad is fisheye for the final fisheye capture.
            if let Ok(quad_entity) = render.output_quad_query.single() {
                commands.entity(quad_entity).insert(MeshMaterial3d(fisheye_handle.0.clone()));
            }

            st.save_fisheye_done = false;
            st.save_fisheye_view_done = false;
            st.eval_id += 1;

            // Write final optimizer metadata early; metric writers will merge computed fields later.
            let fd = final_dir(&st.output_dir);
            let _ = fs::create_dir_all(&fd);
            let final_metrics_path_root = st.output_dir.join("aggregated_metrics.json");
            let best_global_f = if st.best_global_f.is_finite() { Some(st.best_global_f) } else { None };
            let (svf, fit, shadow, biomass, noise_reduction) = st.best_global_metrics;
            write_metrics_json_merge(
                &final_metrics_path_root,
                serde_json::json!({
                    "optimizer_kind": "final",
                    "optimizer_step": st.gen,
                    "optimizer_gen": if st.gen > 0 { Some(st.gen - 1) } else { None },
                    "optimizer_max_iters": opt_cfg.max_iters,
                    "optimizer_best_global_f": best_global_f,
                    "optimizer_best_global_metrics_eval": {
                        "svf": svf,
                        "fit": fit,
                        "avg_column_shadow_sum": shadow,
                        "biomass": biomass,
                        "noise_reduction_db": noise_reduction
                    }
                }),
            );

            // Skip fisheye generation if SVF isn't optimized.
            if opt_cfg.svf_weight <= 0.0 {
                st.save_fisheye_done = true;
                st.save_fisheye_view_done = true;
                st.stage = OptStage::SaveFinalMetricView {
                    settle_left: opt_cfg.views_settle_frames.max(1),
                    view_idx: 0,
                };
                return;
            }

            let final_fisheye_path = fd.join("fisheye.png");
            let _final_fisheye = final_fisheye_path.to_string_lossy().to_string();
            // Save per-view fisheyes (and compute SVF per view).
            st.stage = OptStage::SaveFinalFisheyeView {
                settle_left: opt_cfg.views_settle_frames.max(1),
                view_idx: 0,
            };
        }
        OptStage::SaveFinalFisheyeView { mut settle_left, view_idx } => {
            if view_idx >= st.metric_views.len() {
                st.save_fisheye_done = true;
                st.stage = OptStage::WaitFinalFisheye;
                return;
            }

            // Move fisheye face cameras to this view position (axis-aligned; see note above).
            let cam_y = if opt_cfg.camera_y.is_finite() { opt_cfg.camera_y } else { 1.6 };
            let v = st.metric_views[view_idx].clone();
            let pos = Vec3::new(v.cam_x as f32, cam_y as f32, v.cam_z as f32);
            let cam_query = cameras.p1();
            let mut set_cam = |name: &str, dir: Vec3, up_vec: Vec3| {
                for (e, nm) in cam_query.iter() {
                    if nm.as_str() != name {
                        continue;
                    }
                    if let Ok(mut tr) = transforms_q.get_mut(e) {
                        tr.translation = pos;
                        tr.look_at(pos + dir, up_vec);
                    }
                    break;
                }
            };
            set_cam("Cam_Front", Vec3::NEG_Z, Vec3::Y);
            set_cam("Cam_Back", Vec3::Z, Vec3::Y);
            set_cam("Cam_Right", Vec3::X, Vec3::Y);
            set_cam("Cam_Left", Vec3::NEG_X, Vec3::Y);
            set_cam("Cam_Up", Vec3::Y, Vec3::NEG_Z);

            if settle_left > 0 {
                settle_left -= 1;
                st.stage = OptStage::SaveFinalFisheyeView { settle_left, view_idx };
                return;
            }

            st.save_fisheye_view_done = false;
            st.eval_id += 1;
            let save_eval_id = st.eval_id;
            let tx = st.tx.clone();
            let metrics_cfg = opt_cfg.metrics.clone();

            let fd = final_dir(&st.output_dir);
            let _ = fs::create_dir_all(&fd);
            let view_path = fd.join(format!("view_{view_idx:02}_fisheye.png"));
            let view_path_s = view_path.to_string_lossy().to_string();
            let fisheye_path = fd.join("fisheye.png");
            let view_metrics_path = fd.join(format!("view_{view_idx:02}_metrics.json"));

            let mut ec = commands.spawn(Screenshot::primary_window());
            ec.observe(save_to_disk(view_path_s.clone()));
            if view_idx == 0 {
                // Save fisheye alias inside `final/`.
                ec.observe(save_to_disk(fisheye_path));
            }
            ec.observe(move |trigger: Trigger<ScreenshotCaptured>| {
                let img = trigger.event().0.clone();
                let dyn_img = match img.try_into_dynamic() {
                    Ok(d) => d,
                    Err(_) => return,
                };
                let rgb = dyn_img.to_rgb8();
                let (svf, _sky_px, _valid_px, _radius_px) = compute_svf_from_rgb8(&rgb, metrics_cfg.svf_black_tolerance);
                write_metrics_json_merge(
                    &view_metrics_path,
                    serde_json::json!({
                        "svf": svf,
                        "svf_black_tolerance": metrics_cfg.svf_black_tolerance
                    }),
                );
                let _ = tx.send(OptMsg {
                    eval_id: save_eval_id,
                    kind: OptMsgKind::SavedFisheyeView,
                    svf: Some(svf),
                    fit: None,
                    gen: None,
                    view_idx: Some(view_idx),
                });
            });

            st.stage = OptStage::WaitSaveFinalFisheyeView { view_idx };
        }
        OptStage::WaitSaveFinalFisheyeView { view_idx } => {
            if !st.save_fisheye_view_done {
                return;
            }
            st.stage = OptStage::SaveFinalFisheyeView {
                settle_left: opt_cfg.views_settle_frames.max(1),
                view_idx: view_idx + 1,
            };
        }
        OptStage::WaitFinalFisheye => {
            if !st.save_fisheye_done {
                return;
            }
            if opt_cfg.save_face_views {
                // Save the 4 individual face views from the existing capture cameras before final panorama save.
                let face_camera_query = cameras.p0();
                let fd = final_dir(&st.output_dir);
                let _ = fs::create_dir_all(&fd);
                if let Some(img) = find_named_camera_image_target(&face_camera_query, "Cam_Front") {
                    commands
                        .spawn(Screenshot::image(img))
                        .observe(save_to_disk(fd.join("front.png")));
                }
                if let Some(img) = find_named_camera_image_target(&face_camera_query, "Cam_Back") {
                    commands
                        .spawn(Screenshot::image(img))
                        .observe(save_to_disk(fd.join("back.png")));
                }
                if let Some(img) = find_named_camera_image_target(&face_camera_query, "Cam_Left") {
                    commands
                        .spawn(Screenshot::image(img))
                        .observe(save_to_disk(fd.join("left.png")));
                }
                if let Some(img) = find_named_camera_image_target(&face_camera_query, "Cam_Right") {
                    commands
                        .spawn(Screenshot::image(img))
                        .observe(save_to_disk(fd.join("right.png")));
                }
            }
            // Save final metric-view images (and overlays).
            st.stage = OptStage::SaveFinalMetricView {
                settle_left: opt_cfg.views_settle_frames.max(1),
                view_idx: 0,
            };
        }
        OptStage::SaveFinalMetricView { mut settle_left, view_idx } => {
            if view_idx >= st.metric_views.len() {
                // Write final aggregate metrics into `aggregated_metrics.json` (root).
                let final_metrics_path_root = st.output_dir.join("aggregated_metrics.json");
                let (svf, fit, shadow, biomass, noise_reduction) = st.best_global_metrics;
                if st.metric_views.is_empty() {
                    write_metrics_json_merge(
                        &final_metrics_path_root,
                        serde_json::json!({
                            "metric_mode": "no_views",
                            "metric_views_count": 0,
                            "svf": svf,
                            "fit": fit,
                            "avg_column_shadow_sum": shadow,
                            "biomass": biomass,
                            "noise_reduction_db": noise_reduction,
                            "svf_views": [],
                            "fit_views": []
                        }),
                    );
                } else {
                    write_metrics_json_merge(
                        &final_metrics_path_root,
                        serde_json::json!({
                            "metric_mode": "views",
                            "metric_views_count": st.metric_views.len(),
                            "svf": svf,
                            "fit": fit,
                            "avg_column_shadow_sum": shadow,
                            "biomass": biomass,
                            "svf_views": st.best_global_svf_views,
                            "fit_views": st.best_global_fit_views
                        }),
                    );
                }
                st.stage = OptStage::WriteOutputsAndExit;
                return;
            }

            // Move metric-view camera to this view.
            let cam_y = if opt_cfg.camera_y.is_finite() { opt_cfg.camera_y } else { 1.6 };
            let mut metric_cam_entity: Option<Entity> = None;
            for (e, name) in cameras.p1().iter() {
                if name.as_str() == "Cam_MetricView" {
                    metric_cam_entity = Some(e);
                    break;
                }
            }
            let Some(cam_entity) = metric_cam_entity else {
                return;
            };
            let v = st.metric_views[view_idx].clone();
            if let Ok(mut tr) = transforms_q.get_mut(cam_entity) {
                tr.translation = Vec3::new(v.cam_x as f32, cam_y as f32, v.cam_z as f32);
                let pos = tr.translation;
                let target = look_target_with_pitch(pos, v.look_x as f32, v.look_z as f32, opt_cfg.views_look_pitch_deg);
                tr.look_at(target, Vec3::Y);
            }

            if settle_left > 0 {
                settle_left -= 1;
                st.stage = OptStage::SaveFinalMetricView { settle_left, view_idx };
                return;
            }

            let metric_view_target = &metric_view_target;

            st.save_metric_view_done = false;
            st.eval_id += 1;
            let save_eval_id = st.eval_id;
            let tx = st.tx.clone();
            let fd = final_dir(&st.output_dir);
            let _ = fs::create_dir_all(&fd);
            let view_png = fd.join(format!("view_{view_idx:02}.png"));
            let view_overlay = fd.join(format!("view_{view_idx:02}_overlay.png"));
            let metrics_cfg = opt_cfg.metrics.clone();

            info!(
                "Scheduling final metric view save: view_idx={} eval_id={} -> {}",
                view_idx,
                save_eval_id,
                view_png.display()
            );

            let fit_mode = metrics_cfg.skyline_fit_mode.trim().to_lowercase();
            let (sine_freq, sine_amp, sine_x_shift) = skyline_sine_params_for_view(&metrics_cfg, view_idx);
            let sine_active = sine_freq > 0.0 && sine_amp > 0.0;
            let target_line_ab = if (fit_mode == "target_line_mse" || fit_mode == "plant_tops_mse" || sine_active)
                && view_idx < metrics_cfg.skyline_fit_target_line_a_list.len()
                && view_idx < metrics_cfg.skyline_fit_target_line_b_list.len()
            {
                Some((
                    metrics_cfg.skyline_fit_target_line_a_list[view_idx],
                    metrics_cfg.skyline_fit_target_line_b_list[view_idx],
                ))
            } else {
                None
            };
            let mut ec = commands.spawn(Screenshot::image(metric_view_target.0.clone()));
            ec.observe(save_to_disk(view_png.clone()));
            ec.observe(save_skyline_metrics_and_overlay_to_disk_with_target_line(
                view_png,
                view_overlay,
                metrics_cfg,
                target_line_ab,
                Some((sine_freq, sine_amp, sine_x_shift)),
                Some(st.segmask_palette.clone()),
            ));
            ec.observe(move |_trigger: Trigger<ScreenshotCaptured>| {
                info!(
                    "Final metric view screenshot captured: view_idx={} eval_id={}",
                    view_idx, save_eval_id
                );
                let _ = tx.send(OptMsg {
                    eval_id: save_eval_id,
                    kind: OptMsgKind::SavedMetricView,
                    svf: None,
                    fit: None,
                    gen: None,
                    view_idx: Some(view_idx),
                });
            });

            st.stage = OptStage::WaitSaveFinalMetricView { view_idx };
        }
        OptStage::WaitSaveFinalMetricView { view_idx } => {
            if !st.save_metric_view_done {
                if view_idx == 0 {
                    info!("Waiting for final metric view save... view_idx={} eval_id={}", view_idx, st.eval_id);
                }
                return;
            }
            st.stage = OptStage::SaveFinalMetricView {
                settle_left: opt_cfg.views_settle_frames.max(1),
                view_idx: view_idx + 1,
            };
        }
        OptStage::WriteOutputsAndExit => {
            // Write optimized plants JSON (best scales).
            let plants_path = res_args.arg_plants_json.clone();
            let out_plants_path = st.output_dir.join("optimized_plants.json");
            if let Ok(f) = File::open(&plants_path) {
                let reader = BufReader::new(f);
                if let Ok(mut doc) = serde_json::from_reader::<_, Value>(reader) {
                    if let Some(arr) = doc.get_mut("plants").and_then(|v| v.as_array_mut()) {
                        for (j, p) in st.plants.iter().enumerate() {
                            let (new_radius, new_height, _eff_radius, _eff_height) =
                                scaled_values_for_plant(&opt_cfg, p, st.scale_uniform, &st.best_global_u, j);
                            if let Some(obj) = arr.get_mut(p.json_index).and_then(|v| v.as_object_mut()) {
                                // Record the final chosen asset variant (based on best_global_u).
                                // This matches what we render for the final metrics/views.
                                let models = match p.class {
                                    PlantClass::Shrub => &swap.plant_model_catalog.shrub_models,
                                    PlantClass::SmallTree => &swap.plant_model_catalog.smalltree_models,
                                    PlantClass::BigTree => &swap.plant_model_catalog.bigtree_models,
                                };
                                let chosen_name = swap
                                    .scene_roots_q
                                    .get(p.entity)
                                    .ok()
                                    .and_then(|r| model_name_for_handle(models, &r.0))
                                    .unwrap_or("unknown");

                                if !obj.contains_key("type_name_original") {
                                    if let Some(v) = obj.get("type_name").cloned() {
                                        obj.insert("type_name_original".to_string(), v);
                                    }
                                }
                                obj.insert("type_name".to_string(), Value::from(chosen_name));

                                obj.insert("scale_radius".to_string(), Value::from(new_radius));
                                obj.insert("scale_height".to_string(), Value::from(new_height));
                                if obj.contains_key("scale") {
                                    let avg = 0.5 * (new_radius + new_height);
                                    obj.insert("scale".to_string(), Value::from(avg));
                                }
                            }
                        }
                        if let Ok(bytes) = serde_json::to_vec_pretty(&doc) {
                            let _ = fs::write(&out_plants_path, bytes);
                            info!("optimized_plants_json={}", out_plants_path.display());
                        }
                    }
                }
            }

            let (svf, fit, shadow, biomass, noise_reduction) = st.best_global_metrics;
            info!("best_global_eval_svf={:.6}", svf);
            info!("best_global_eval_fit={:.6}", fit);
            info!("best_global_eval_avg_column_shadow_sum={:.6}", shadow);
            info!("best_global_eval_biomass={:.6}", biomass);
            if opt_cfg.noise_reduction_weight > 0.0 {
                info!("best_global_eval_noise_reduction_db={:.6}", noise_reduction);
            }
            info!("best_global_f={:.8}", st.best_global_f);
            info!("final_metrics_json={}", st.output_dir.join("aggregated_metrics.json").display());

            st.stage = OptStage::Done;
        }
        OptStage::Done => {
            exit.send(AppExit::Success);
        }
    }
}
