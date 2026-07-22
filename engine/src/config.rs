use crate::prelude::*;


#[derive(Resource, Clone)]
pub(crate) struct MetricsConfig {
    pub(crate) svf_black_tolerance: u8,
    pub(crate) skyline_black_tolerance: u8,

    /// How to compute the skyline fit metric (this fills the `fit` value).
    /// - "auto_fit" (default): use the original flatness heuristic (flat_scale_px + flat_w1/w2/w3)
    /// - "target_line_mse": fit = MSE(skyline_y, a*x + b) using per-view `skyline_fit_target_line_*_list`
    /// - "plant_tops_mse": fit = MSE(plant_top_y, a*x + b) using segmask colors + target line
    pub(crate) skyline_fit_mode: String,
    /// If true, normalize line/profile MSE by (h-1)^2 so values are roughly scale-invariant across image sizes.
    pub(crate) skyline_fit_mse_normalize: bool,

    /// Used when `skyline_fit_mode == "target_line_mse"`: per-view target line y = a*x + b (pixel space).
    /// Index corresponds to view index in `views_vectors_json`.
    pub(crate) skyline_fit_target_line_a_list: Vec<f64>,
    pub(crate) skyline_fit_target_line_b_list: Vec<f64>,

    /// If > 0, fit is computed as MSE to a target sine wave.
    /// Sine is centered on the target line with this frequency (cycles per pixel).
    /// Scalar fallback used when per-view lists are missing or too short.
    pub(crate) skyline_fit_target_sine_frequency: f64,
    /// Sine amplitude in pixels (used with skyline_fit_target_sine_frequency).
    /// Scalar fallback used when per-view lists are missing or too short.
    pub(crate) skyline_fit_target_sine_amplitude: f64,
    /// Per-view sine frequency (cycles per pixel). Index corresponds to view index in `views_vectors_json`.
    pub(crate) skyline_fit_target_sine_frequency_list: Vec<f64>,
    /// Per-view sine amplitude in pixels. Index corresponds to view index in `views_vectors_json`.
    pub(crate) skyline_fit_target_sine_amplitude_list: Vec<f64>,
    /// Per-view sine X-shift in pixels. Index corresponds to view index in `views_vectors_json`.
    /// Used only when sine frequency and amplitude are enabled; defaults to 0.
    pub(crate) skyline_fit_target_sine_x_shift_list: Vec<f64>,

    // Flatness (match Python defaults)
    pub(crate) flat_scale_px: f64,
    pub(crate) flat_w1: f64,
    pub(crate) flat_w2: f64,
    pub(crate) flat_w3: f64,

}

impl Default for MetricsConfig {
    fn default() -> Self {
        Self {
            svf_black_tolerance: 0,
            skyline_black_tolerance: 0,
            skyline_fit_mode: "auto_fit".to_string(),
            skyline_fit_mse_normalize: false,
            skyline_fit_target_line_a_list: Vec::new(),
            skyline_fit_target_line_b_list: Vec::new(),
            skyline_fit_target_sine_frequency: 0.0,
            skyline_fit_target_sine_amplitude: 0.0,
            skyline_fit_target_sine_frequency_list: Vec::new(),
            skyline_fit_target_sine_amplitude_list: Vec::new(),
            skyline_fit_target_sine_x_shift_list: Vec::new(),
            flat_scale_px: 50.0,
            flat_w1: 1.0,
            flat_w2: 2.0,
            flat_w3: 2.0,
        }
    }
}

#[derive(Resource, Clone)]
pub(crate) struct AestheticOptConfig {
    pub(crate) metrics: MetricsConfig,

    // Output
    pub(crate) output_dir: String,
    /// If true, log per-candidate and per-generation optimizer metrics (INFO).
    /// This includes lines like `[cand ..] ...` and `best_gen_f=...`.
    pub(crate) log_candidate_metrics: bool,
    // Path to the loaded metrics config file (used to copy into the output dir for reproducibility).
    pub(crate) config_path: String,

    // Multi-view metrics (optional). If set, skyline metrics are computed across these views
    // instead of using the panorama render target.
    pub(crate) views_vectors_json: String,
    /// Pixel-space calibration for `views_vectors_json` (the coordinate system the vectors were generated in).
    /// If not set (0), defaults to `views_image_width/height` (legacy behavior).
    pub(crate) views_vectors_image_width: u32,
    pub(crate) views_vectors_image_height: u32,
    /// If finite, overrides `views_padding_px` for interpreting `views_vectors_json`.
    pub(crate) views_vectors_padding_px: f64,
    pub(crate) views_image_width: u32,
    pub(crate) views_image_height: u32,
    /// How many views to use from `views_vectors_json`:
    /// - -1: use all views from file
    /// -  0: disable views entirely (skip view-based metrics; useful for biomass/shadow-only runs)
    /// - >0: use the first N views from file
    pub(crate) views_max: i64,
    /// If NaN, use python pipeline default: padding = 100 * (image_width / 1024).
    pub(crate) views_padding_px: f64,
    /// Frames to wait after moving the metric-view camera before capturing a screenshot.
    /// This is intentionally separate from `settle_frames` (which is for scene/physics settling
    /// after changing plant scales).
    pub(crate) views_settle_frames: u32,
    /// Upward pitch (in degrees) applied to all metric views (SVF fisheye and skyline camera).
    /// 0 = horizontal, positive looks up (more sky), negative looks down.
    pub(crate) views_look_pitch_deg: f32,
    /// Horizontal field-of-view in degrees for the metric-view camera (`Cam_MetricView`).
    /// Clamped to [60, 150]. (Bevy uses vertical FOV internally; we convert using aspect ratio.)
    pub(crate) views_fov_deg: f32,
    /// If true, save per-candidate camera views into per-step directories:
    /// `output_dir/step_{gen:05}/candidates/cand_{cand_idx:03}/...`
    pub(crate) save_candidate_views: bool,
    /// If 0, save all candidates. Otherwise, save only the first N candidates per generation.
    pub(crate) save_candidate_views_max_per_gen: usize,

    // Capture camera (used by `segmask-save-inside` and `optimize-inside`)
    // World coordinates: x, y, z (plants are spawned at x=lon, z=lat).
    // If any component is not set in JSON, a sensible default is used in `setup()`.
    pub(crate) camera_x: f64,
    pub(crate) camera_y: f64,
    pub(crate) camera_z: f64,

    // Targets
    pub(crate) target_svf: f64,
    pub(crate) target_fit: f64,
    pub(crate) target_shadow: f64,
    pub(crate) target_biomass: f64,
    /// Target excess attenuation (dB) at the path receivers; the solver and
    /// its parameters are documented in `python/greenscapes/acoustics/`.
    pub(crate) target_noise_reduction: f64,

    // Weights
    pub(crate) svf_weight: f64,
    pub(crate) fit_weight: f64,
    pub(crate) shadow_weight: f64,
    pub(crate) biomass_weight: f64,
    /// Weight of the acoustic-exposure objective. When 0 (the default) the
    /// per-candidate diffusion simulation is skipped entirely.
    pub(crate) noise_reduction_weight: f64,

    // Acoustic simulation bridge (active only when `noise_reduction_weight > 0`).
    /// Python interpreter used to launch `greenscapes.acoustics.simulate`.
    /// Point this at the virtualenv where the `greenscapes` package is installed.
    pub(crate) acoustics_python: String,
    /// Number of receiver viewpoints sampled along the path network (paper: 8).
    pub(crate) acoustics_receiver_count: usize,
    /// Sound-source position in world coordinates (x = lon axis, z = lat axis).
    /// NaN (unset) places the source near the north-east parcel corner.
    pub(crate) acoustics_source_x: f64,
    pub(crate) acoustics_source_z: f64,

    // Species database / discrete substitution
    /// Path to the species attribute database JSON (see `data/species/species.json`).
    /// Required for `species_substitution: gmm` and for species-aware acoustics.
    pub(crate) species_db: String,
    /// Discrete asset-substitution mechanism used during refinement:
    /// - "aspect": nearest aspect-ratio model within the class (with hysteresis),
    /// - "gmm": attribute-space Gaussian-mixture assignment (paper Sec. "CMA-ES
    ///   Refinement"); adds six attribute dimensions per instance to the
    ///   CMA-ES search space and requires `species_db`.
    pub(crate) species_substitution: String,
    /// Admissible Mahalanobis distance for GMM species assignment.
    pub(crate) gmm_mahalanobis_threshold: f64,

    // CMA-ES (separable / diagonal)
    pub(crate) max_iters: usize,
    pub(crate) sigma0: f64,
    /// If true, apply a single uniform scale multiplier to both radius and height.
    pub(crate) scale_uniform: bool,
    /// If > 0, apply hysteresis when switching plant assets to reduce flip-flopping.
    /// Interpretation: only switch if the best model score improves by more than this margin.
    pub(crate) asset_switch_hysteresis: f64,
    /// If this is > 0 and `scale_uniform` is false, run CMA-ES in two stages:
    /// first a uniform scaling stage, then a per-axis (radius/height) stage.
    pub(crate) two_stage_uniform_iters: usize,
    // Per-axis scale bounds (radius = X/Z, height = Y).
    pub(crate) scale_radius_min_mult: f64,
    pub(crate) scale_radius_max_mult: f64,
    pub(crate) scale_radius_min_abs: f64,
    pub(crate) scale_radius_max_abs: f64,
    pub(crate) scale_height_min_mult: f64,
    pub(crate) scale_height_max_mult: f64,
    pub(crate) scale_height_min_abs: f64,
    pub(crate) scale_height_max_abs: f64,
    pub(crate) reg: f64,
    pub(crate) seed: u64,

    // Render/control
    pub(crate) warmup_frames: u32,
    pub(crate) settle_frames: u32,
    pub(crate) save_step_images: bool,
    pub(crate) save_face_views: bool,
}

impl Default for AestheticOptConfig {
    fn default() -> Self {
        Self {
            metrics: MetricsConfig::default(),
            output_dir: "optimizer_output".to_string(),
            log_candidate_metrics: true,
            config_path: "".to_string(),
            views_vectors_json: "".to_string(),
            views_vectors_image_width: 0,
            views_vectors_image_height: 0,
            views_vectors_padding_px: f64::NAN,
            views_image_width: 1024,
            views_image_height: 1024,
            views_max: -1,
            views_padding_px: f64::NAN,
            views_settle_frames: 1,
            views_look_pitch_deg: 0.0,
            views_fov_deg: 90.0,
            save_candidate_views: false,
            save_candidate_views_max_per_gen: 0,
            // Use NaN to mean "not specified"; `setup()` will substitute defaults.
            camera_x: f64::NAN,
            camera_y: f64::NAN,
            camera_z: f64::NAN,
            target_svf: 0.7,
            target_fit: 0.15,
            target_shadow: 0.0,
            target_biomass: 0.0,
            target_noise_reduction: 0.0,
            svf_weight: 1.0,
            fit_weight: 1.0,
            shadow_weight: 0.0,
            biomass_weight: 0.0,
            noise_reduction_weight: 0.0,
            acoustics_python: "python3".to_string(),
            acoustics_receiver_count: 8,
            acoustics_source_x: f64::NAN,
            acoustics_source_z: f64::NAN,
            species_db: "".to_string(),
            species_substitution: "aspect".to_string(),
            gmm_mahalanobis_threshold: 3.0,
            max_iters: 15,
            sigma0: 1.5,
            scale_uniform: false,
            asset_switch_hysteresis: 0.0,
            two_stage_uniform_iters: 0,
            scale_radius_min_mult: 0.2,
            scale_radius_max_mult: 3.0,
            scale_radius_min_abs: 0.3,
            scale_radius_max_abs: 4.0,
            scale_height_min_mult: 0.2,
            scale_height_max_mult: 3.0,
            scale_height_min_abs: 0.3,
            scale_height_max_abs: 4.0,
            reg: 1e-3,
            seed: 0,
            warmup_frames: 30,
            settle_frames: 2,
            save_step_images: true,
            save_face_views: false,
        }
    }
}

pub(crate) fn load_aesthetic_opt_config_from_yaml(path: &str) -> AestheticOptConfig {
    let mut cfg = AestheticOptConfig::default();
    let trimmed = path.trim();
    if trimmed.is_empty() {
        return cfg;
    }
    cfg.config_path = trimmed.to_string();

    let s = match fs::read_to_string(trimmed) {
        Ok(v) => v,
        Err(e) => {
            error!("Cannot read metrics config ({}): {}", trimmed, e);
            return cfg;
        }
    };
    let ext = Path::new(trimmed)
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_lowercase();
    if ext != "yaml" && ext != "yml" {
        error!(
            "Metrics config must be a YAML file (.yaml/.yml). Got: {}",
            trimmed
        );
        return cfg;
    }
    let v: Value = match serde_yaml::from_str::<Value>(&s) {
        Ok(v) => v,
        Err(e) => {
            error!("Cannot parse metrics config YAML ({}): {}", trimmed, e);
            return cfg;
        }
    };
    let obj = match v.as_object() {
        Some(o) => o,
        None => {
            error!("Metrics config must be an object at the root ({}).", trimmed);
            return cfg;
        }
    };

    fn read_u8(obj: &serde_json::Map<String, Value>, key: &str, out: &mut u8) {
        if let Some(v) = obj.get(key) {
            if let Some(n) = v.as_u64() {
                *out = (n.min(255)) as u8;
            }
        }
    }
    fn read_usize(obj: &serde_json::Map<String, Value>, key: &str, out: &mut usize) {
        if let Some(v) = obj.get(key) {
            if let Some(n) = v.as_u64() {
                *out = (n as usize).max(1);
            }
        }
    }
    fn read_i64(obj: &serde_json::Map<String, Value>, key: &str, out: &mut i64) {
        if let Some(v) = obj.get(key) {
            if let Some(n) = v.as_i64() {
                *out = n;
            } else if let Some(n) = v.as_u64() {
                *out = (n.min(i64::MAX as u64)) as i64;
            }
        }
    }
    fn read_f64(obj: &serde_json::Map<String, Value>, key: &str, out: &mut f64) {
        if let Some(v) = obj.get(key) {
            if let Some(n) = v.as_f64() {
                if n.is_finite() {
                    *out = n;
                }
            }
        }
    }
    fn read_bool(obj: &serde_json::Map<String, Value>, key: &str, out: &mut bool) {
        if let Some(v) = obj.get(key) {
            if let Some(b) = v.as_bool() {
                *out = b;
            }
        }
    }
    fn read_string(obj: &serde_json::Map<String, Value>, key: &str, out: &mut String) {
        if let Some(v) = obj.get(key) {
            if let Some(s) = v.as_str() {
                let t = s.trim();
                if !t.is_empty() {
                    *out = t.to_string();
                }
            }
        }
    }
    fn read_vec_f64(obj: &serde_json::Map<String, Value>, key: &str, out: &mut Vec<f64>) {
        if let Some(v) = obj.get(key) {
            if let Some(arr) = v.as_array() {
                let mut tmp: Vec<f64> = Vec::with_capacity(arr.len());
                for x in arr {
                    if let Some(n) = x.as_f64() {
                        if n.is_finite() {
                            tmp.push(n);
                        }
                    }
                }
                if !tmp.is_empty() {
                    *out = tmp;
                }
            }
        }
    }

    // Metrics knobs
    read_u8(obj, "svf_black_tolerance", &mut cfg.metrics.svf_black_tolerance);
    read_u8(obj, "skyline_black_tolerance", &mut cfg.metrics.skyline_black_tolerance);
    read_bool(obj, "log_candidate_metrics", &mut cfg.log_candidate_metrics);
    if let Some(v) = obj.get("skyline_fit_mode").and_then(|v| v.as_str()) {
        let t = v.trim();
        if !t.is_empty() {
            cfg.metrics.skyline_fit_mode = t.to_string();
        }
    } else {
        read_string(obj, "skyline_flatness_mode", &mut cfg.metrics.skyline_fit_mode);
    }
    if let Some(v) = obj.get("skyline_fit_mse_normalize").and_then(|v| v.as_bool()) {
        cfg.metrics.skyline_fit_mse_normalize = v;
    } else if let Some(v) = obj.get("skyline_flatness_mse_normalize").and_then(|v| v.as_bool()) {
        cfg.metrics.skyline_fit_mse_normalize = v;
    }
    if obj.contains_key("skyline_fit_target_line_a_list") {
        read_vec_f64(
            obj,
            "skyline_fit_target_line_a_list",
            &mut cfg.metrics.skyline_fit_target_line_a_list,
        );
    } else {
        read_vec_f64(
            obj,
            "skyline_flatness_target_line_a_list",
            &mut cfg.metrics.skyline_fit_target_line_a_list,
        );
    }
    if obj.contains_key("skyline_fit_target_line_b_list") {
        read_vec_f64(
            obj,
            "skyline_fit_target_line_b_list",
            &mut cfg.metrics.skyline_fit_target_line_b_list,
        );
    } else {
        read_vec_f64(
            obj,
            "skyline_flatness_target_line_b_list",
            &mut cfg.metrics.skyline_fit_target_line_b_list,
        );
    }
    if obj.contains_key("skyline_fit_target_sine_frequency") {
        read_f64(
            obj,
            "skyline_fit_target_sine_frequency",
            &mut cfg.metrics.skyline_fit_target_sine_frequency,
        );
    } else {
        read_f64(
            obj,
            "skyline_periodicity_target_sine_frequency",
            &mut cfg.metrics.skyline_fit_target_sine_frequency,
        );
    }
    if obj.contains_key("skyline_fit_target_sine_frequency_list") {
        read_vec_f64(
            obj,
            "skyline_fit_target_sine_frequency_list",
            &mut cfg.metrics.skyline_fit_target_sine_frequency_list,
        );
    } else {
        read_vec_f64(
            obj,
            "skyline_periodicity_target_sine_frequency_list",
            &mut cfg.metrics.skyline_fit_target_sine_frequency_list,
        );
    }
    if obj.contains_key("skyline_fit_target_sine_amplitude") {
        read_f64(
            obj,
            "skyline_fit_target_sine_amplitude",
            &mut cfg.metrics.skyline_fit_target_sine_amplitude,
        );
    } else {
        read_f64(
            obj,
            "skyline_periodicity_target_sine_amplitude",
            &mut cfg.metrics.skyline_fit_target_sine_amplitude,
        );
    }
    if obj.contains_key("skyline_fit_target_sine_amplitude_list") {
        read_vec_f64(
            obj,
            "skyline_fit_target_sine_amplitude_list",
            &mut cfg.metrics.skyline_fit_target_sine_amplitude_list,
        );
    } else {
        read_vec_f64(
            obj,
            "skyline_periodicity_target_sine_amplitude_list",
            &mut cfg.metrics.skyline_fit_target_sine_amplitude_list,
        );
    }

    // Optional: per-view sine X-shift (pixels). No legacy alias for now.
    read_vec_f64(
        obj,
        "skyline_fit_target_sine_x_shift_list",
        &mut cfg.metrics.skyline_fit_target_sine_x_shift_list,
    );
    read_f64(obj, "flat_scale_px", &mut cfg.metrics.flat_scale_px);
    read_f64(obj, "flat_w1", &mut cfg.metrics.flat_w1);
    read_f64(obj, "flat_w2", &mut cfg.metrics.flat_w2);
    read_f64(obj, "flat_w3", &mut cfg.metrics.flat_w3);

    // Output
    read_string(obj, "output_dir", &mut cfg.output_dir);

    // Multi-view metrics (optional)
    read_string(obj, "views_vectors_json", &mut cfg.views_vectors_json);
    if let Some(v) = obj.get("views_vectors_image_width").and_then(|v| v.as_u64()) {
        cfg.views_vectors_image_width = (v as u32).max(1);
    }
    if let Some(v) = obj.get("views_vectors_image_height").and_then(|v| v.as_u64()) {
        cfg.views_vectors_image_height = (v as u32).max(1);
    }
    if let Some(v) = obj.get("views_vectors_padding_px").and_then(|v| v.as_f64()) {
        cfg.views_vectors_padding_px = v;
    }
    if let Some(v) = obj.get("views_image_width").and_then(|v| v.as_u64()) {
        cfg.views_image_width = (v as u32).max(1);
    }
    if let Some(v) = obj.get("views_image_height").and_then(|v| v.as_u64()) {
        cfg.views_image_height = (v as u32).max(1);
    }
    // views_max: -1 = all, 0 = disable views, >0 = first N
    read_i64(obj, "views_max", &mut cfg.views_max);
    read_f64(obj, "views_padding_px", &mut cfg.views_padding_px);
    if let Some(v) = obj.get("views_settle_frames").and_then(|v| v.as_u64()) {
        cfg.views_settle_frames = (v as u32).max(1);
    }
    if let Some(v) = obj.get("views_look_pitch_deg").and_then(|v| v.as_f64()) {
        if v.is_finite() {
            cfg.views_look_pitch_deg = (v as f32).clamp(-89.0, 89.0);
        }
    }
    if let Some(v) = obj.get("views_fov_deg").and_then(|v| v.as_f64()) {
        if v.is_finite() {
            cfg.views_fov_deg = (v as f32).clamp(60.0, 150.0);
        }
    }
    if let Some(v) = obj.get("save_candidate_views").and_then(|v| v.as_bool()) {
        cfg.save_candidate_views = v;
    }
    if let Some(v) = obj.get("save_candidate_views_max_per_gen").and_then(|v| v.as_u64()) {
        cfg.save_candidate_views_max_per_gen = v as usize;
    }

    // Camera
    read_f64(obj, "camera_x", &mut cfg.camera_x);
    read_f64(obj, "camera_y", &mut cfg.camera_y);
    read_f64(obj, "camera_z", &mut cfg.camera_z);

    // Optimization targets + parameters
    read_f64(obj, "target_svf", &mut cfg.target_svf);
    if let Some(v) = obj.get("target_fit").and_then(|v| v.as_f64()) {
        if v.is_finite() {
            cfg.target_fit = v;
        }
    } else {
        read_f64(obj, "target_flatness", &mut cfg.target_fit);
    }
    // Shadow metric target (avg_column_shadow_sum).
    if let Some(v) = obj.get("target_shadow").and_then(|v| v.as_f64()) {
        if v.is_finite() {
            cfg.target_shadow = v;
        }
    } else if let Some(v) = obj.get("target_avg_column_shadow_sum").and_then(|v| v.as_f64()) {
        if v.is_finite() {
            cfg.target_shadow = v;
        }
    }
    // Biomass metric target (summed voxel volume).
    if let Some(v) = obj.get("target_biomass").and_then(|v| v.as_f64()) {
        if v.is_finite() {
            cfg.target_biomass = v;
        }
    } else if let Some(v) = obj.get("target_volume").and_then(|v| v.as_f64()) {
        if v.is_finite() {
            cfg.target_biomass = v;
        }
    }

    read_f64(obj, "svf_weight", &mut cfg.svf_weight);
    if let Some(v) = obj.get("fit_weight").and_then(|v| v.as_f64()) {
        if v.is_finite() {
            cfg.fit_weight = v;
        }
    } else {
        read_f64(obj, "flatness_weight", &mut cfg.fit_weight);
    }
    if let Some(v) = obj.get("shadow_weight").and_then(|v| v.as_f64()) {
        if v.is_finite() {
            cfg.shadow_weight = v;
        }
    }
    if let Some(v) = obj.get("biomass_weight").and_then(|v| v.as_f64()) {
        if v.is_finite() {
            cfg.biomass_weight = v;
        }
    } else if let Some(v) = obj.get("volume_weight").and_then(|v| v.as_f64()) {
        if v.is_finite() {
            cfg.biomass_weight = v;
        }
    }

    // Acoustic-exposure objective and solver bridge.
    read_f64(obj, "target_noise_reduction", &mut cfg.target_noise_reduction);
    read_f64(obj, "noise_reduction_weight", &mut cfg.noise_reduction_weight);
    read_string(obj, "acoustics_python", &mut cfg.acoustics_python);
    read_usize(obj, "acoustics_receiver_count", &mut cfg.acoustics_receiver_count);
    read_f64(obj, "acoustics_source_x", &mut cfg.acoustics_source_x);
    read_f64(obj, "acoustics_source_z", &mut cfg.acoustics_source_z);

    // Species database and discrete substitution mechanism.
    read_string(obj, "species_db", &mut cfg.species_db);
    read_string(obj, "species_substitution", &mut cfg.species_substitution);
    read_f64(obj, "gmm_mahalanobis_threshold", &mut cfg.gmm_mahalanobis_threshold);
    match cfg.species_substitution.as_str() {
        "aspect" | "gmm" => {}
        other => {
            panic!(
                "species_substitution must be \"aspect\" or \"gmm\", got \"{other}\" in {}",
                path
            );
        }
    }
    if cfg.species_substitution == "gmm" && cfg.species_db.is_empty() {
        panic!("species_substitution: gmm requires species_db to be set in {}", path);
    }
    if cfg.noise_reduction_weight > 0.0 && cfg.species_db.is_empty() {
        warn!(
            "noise_reduction_weight > 0 without species_db: all vegetation voxels \
             will use the first species' acoustic descriptors"
        );
    }

    read_usize(obj, "max_iters", &mut cfg.max_iters);
    read_f64(obj, "sigma0", &mut cfg.sigma0);
    read_bool(obj, "scale_uniform", &mut cfg.scale_uniform);
    read_f64(obj, "asset_switch_hysteresis", &mut cfg.asset_switch_hysteresis);
    read_usize(obj, "two_stage_uniform_iters", &mut cfg.two_stage_uniform_iters);
    // Note: read_usize clamps explicit zeros to 1 (legacy behavior kept for
    // exact reproduction of the reported experiments, which therefore ran
    // with a uniform first generation). GMM substitution ignores the
    // two-stage schedule entirely.

    let required_scale_keys = [
        "scale_radius_min_mult",
        "scale_radius_max_mult",
        "scale_radius_min_abs",
        "scale_radius_max_abs",
        "scale_height_min_mult",
        "scale_height_max_mult",
        "scale_height_min_abs",
        "scale_height_max_abs",
    ];
    let missing_keys: Vec<&str> = required_scale_keys
        .iter()
        .copied()
        .filter(|k| !obj.contains_key(*k))
        .collect();
    if !missing_keys.is_empty() {
        panic!(
            "Missing required scale bounds in config (separate radius/height required): {:?}",
            missing_keys
        );
    }

    read_f64(obj, "scale_radius_min_mult", &mut cfg.scale_radius_min_mult);
    read_f64(obj, "scale_radius_max_mult", &mut cfg.scale_radius_max_mult);
    read_f64(obj, "scale_radius_min_abs", &mut cfg.scale_radius_min_abs);
    read_f64(obj, "scale_radius_max_abs", &mut cfg.scale_radius_max_abs);
    read_f64(obj, "scale_height_min_mult", &mut cfg.scale_height_min_mult);
    read_f64(obj, "scale_height_max_mult", &mut cfg.scale_height_max_mult);
    read_f64(obj, "scale_height_min_abs", &mut cfg.scale_height_min_abs);
    read_f64(obj, "scale_height_max_abs", &mut cfg.scale_height_max_abs);
    read_f64(obj, "reg", &mut cfg.reg);
    if let Some(v) = obj.get("seed").and_then(|v| v.as_u64()) {
        cfg.seed = v;
    }
    if let Some(v) = obj.get("warmup_frames").and_then(|v| v.as_u64()) {
        cfg.warmup_frames = v as u32;
    }
    if let Some(v) = obj.get("settle_frames").and_then(|v| v.as_u64()) {
        cfg.settle_frames = v as u32;
    }
    if let Some(v) = obj.get("save_step_images").and_then(|v| v.as_bool()) {
        cfg.save_step_images = v;
    }
    if let Some(v) = obj.get("save_face_views").and_then(|v| v.as_bool()) {
        cfg.save_face_views = v;
    }

    info!("Loaded aesthetic optimizer config from {}.", trimmed);
    cfg
}

pub(crate) fn resolve_output_dir(dir: &str) -> PathBuf {
    let t = dir.trim();
    if t.is_empty() {
        return PathBuf::from("optimizer_output");
    }
    PathBuf::from(t)
}

pub(crate) fn candidate_views_enabled(opt_cfg: &AestheticOptConfig, cand_idx: usize) -> bool {
    if !opt_cfg.save_candidate_views {
        return false;
    }
    let max = opt_cfg.save_candidate_views_max_per_gen;
    max == 0 || cand_idx < max
}

pub(crate) fn candidate_views_dir(base_out_dir: &Path, gen: usize) -> PathBuf {
    base_out_dir.join(format!("step_{gen:05}")).join("candidates")
}

pub(crate) fn candidate_dir(base_out_dir: &Path, gen: usize, cand_idx: usize) -> PathBuf {
    candidate_views_dir(base_out_dir, gen).join(format!("cand_{cand_idx:03}"))
}

pub(crate) fn step_dir(base_out_dir: &Path, step_idx: usize) -> PathBuf {
    base_out_dir.join(format!("step_{step_idx:05}"))
}

pub(crate) fn final_dir(base_out_dir: &Path) -> PathBuf {
    base_out_dir.join("final")
}

pub(crate) fn vfov_from_hfov_deg(hfov_deg: f32, aspect_ratio: f32) -> f32 {
    // Bevy's PerspectiveProjection.fov is vertical FOV.
    // vfov = 2 * atan( tan(hfov/2) / aspect )
    let ar = aspect_ratio.max(1e-6);
    let hfov = hfov_deg.to_radians().clamp(1e-3, (179.0_f32).to_radians());
    2.0 * ((hfov * 0.5).tan() / ar).atan()
}

pub(crate) fn look_target_with_pitch(pos: Vec3, look_x: f32, look_z: f32, pitch_deg: f32) -> Vec3 {
    let dx = look_x - pos.x;
    let dz = look_z - pos.z;
    let mut yaw = Vec3::new(dx, 0.0, dz);
    if yaw.length_squared() < 1e-8 {
        yaw = Vec3::NEG_Z;
    } else {
        yaw = yaw.normalize();
    }
    let pr = pitch_deg.to_radians();
    let dir = yaw * pr.cos() + Vec3::Y * pr.sin();
    pos + dir
}

pub(crate) fn fmt_step(gen: usize, max_iters: usize) -> (usize, usize) {
    // Log-friendly: steps are 1-based and capped at max_iters (no "+1" for baseline).
    // We treat "baseline" as step 1 and generation 0 evaluations as step 1 as well.
    let total = max_iters.max(1);
    let step = (gen + 1).min(total);
    (step, total)
}
