use crate::prelude::*;


pub(crate) fn compute_objective(
    cfg: &AestheticOptConfig,
    orig_scales: &[f64],
    effective_mults: &[f64],
    svf: f64,
    fit: f64,
    shadow: f64,
    biomass: f64,
    noise_reduction: f64,
    svf_views: &[Option<f64>],
    fit_views: &[Option<f64>],
) -> f64 {
    // Target-Based Normalization:
    // cost = weight * ((value - target) / target)^2
    // For multi-view metrics, compute per-view costs then mean before applying weight.
    // For zero targets, use a reference denominator (e.g., image_height) or a safe constant.
    let eps = 1e-12_f64;
    let denom_or = |target: f64, fallback: f64| -> f64 {
        let t = target.abs();
        if t > eps {
            t
        } else {
            fallback.abs().max(1.0).max(eps)
        }
    };
    let rel_sq_err = |value: f64, target: f64, denom: f64| -> f64 {
        let d = denom.abs().max(eps);
        let e = (value - target) / d;
        e * e
    };
    let mean_rel_sq_err = |vals: &[Option<f64>], scalar_fallback: f64, target: f64, denom: f64| -> f64 {
        let mut sum = 0.0_f64;
        let mut n = 0usize;
        for v in vals {
            if let Some(x) = *v {
                if x.is_finite() {
                    sum += rel_sq_err(x, target, denom);
                    n += 1;
                }
            }
        }
        if n > 0 {
            sum / (n as f64)
        } else {
            rel_sq_err(scalar_fallback, target, denom)
        }
    };

    let svf_denom = denom_or(cfg.target_svf, 1.0); // SVF is naturally in [0,1]
    // Skyline/Fit: if target is 0, normalize by a reference scale from config (image height in pixels).
    let fit_ref = (cfg.views_image_height.max(1) as f64).max(1.0);
    let fit_denom = denom_or(cfg.target_fit, fit_ref);
    let shadow_denom = denom_or(cfg.target_shadow, 1.0);
    let biomass_denom = denom_or(cfg.target_biomass, 1.0);

    let noise_denom = denom_or(cfg.target_noise_reduction, 1.0);

    let mut total_cost = 0.0_f64;
    total_cost += cfg.svf_weight * mean_rel_sq_err(svf_views, svf, cfg.target_svf, svf_denom);
    total_cost += cfg.fit_weight * mean_rel_sq_err(fit_views, fit, cfg.target_fit, fit_denom);
    total_cost += cfg.shadow_weight * rel_sq_err(shadow, cfg.target_shadow, shadow_denom);
    total_cost += cfg.biomass_weight * rel_sq_err(biomass, cfg.target_biomass, biomass_denom);
    total_cost +=
        cfg.noise_reduction_weight * rel_sq_err(noise_reduction, cfg.target_noise_reduction, noise_denom);

    // Regularization (kept): penalize deviation from original scales; configured via cfg.reg.
    if cfg.reg > 0.0 && !orig_scales.is_empty() {
        let mut sum = 0.0;
        for m in effective_mults {
            sum += (m - 1.0) * (m - 1.0);
        }
        total_cost += cfg.reg * (sum / (effective_mults.len() as f64));
    }

    total_cost
}

pub(crate) fn scale_param_count(scale_uniform: bool, plant_count: usize) -> usize {
    if scale_uniform {
        plant_count
    } else {
        plant_count * 2
    }
}

pub(crate) fn uniform_clamped_mult(cfg: &AestheticOptConfig, plant: &OptPlantEntry, mult: f64) -> f64 {
    let mut min_mult_abs = 0.0_f64;
    let mut max_mult_abs = f64::INFINITY;
    if plant.original_json_scale_radius > 0.0 {
        min_mult_abs =
            min_mult_abs.max(cfg.scale_radius_min_abs / plant.original_json_scale_radius);
        max_mult_abs =
            max_mult_abs.min(cfg.scale_radius_max_abs / plant.original_json_scale_radius);
    }
    if plant.original_json_scale_height > 0.0 {
        min_mult_abs =
            min_mult_abs.max(cfg.scale_height_min_abs / plant.original_json_scale_height);
        max_mult_abs =
            max_mult_abs.min(cfg.scale_height_max_abs / plant.original_json_scale_height);
    }
    if max_mult_abs < min_mult_abs {
        max_mult_abs = min_mult_abs;
    }
    mult.clamp(min_mult_abs, max_mult_abs)
}

pub(crate) fn scaled_values_for_plant(
    cfg: &AestheticOptConfig,
    plant: &OptPlantEntry,
    scale_uniform: bool,
    u: &[f64],
    plant_idx: usize,
) -> (f64, f64, f64, f64) {
    if scale_uniform {
        let denom_radius = (cfg.scale_radius_max_mult - cfg.scale_radius_min_mult).max(1e-9);
        let t = sigmoid(u[plant_idx]);
        let mult = cfg.scale_radius_min_mult + denom_radius * t;
        let mult = uniform_clamped_mult(cfg, plant, mult);

        let new_radius = plant.original_json_scale_radius * mult;
        let new_height = plant.original_json_scale_height * mult;
        let eff_radius = if plant.original_json_scale_radius > 0.0 {
            new_radius / plant.original_json_scale_radius
        } else {
            1.0
        };
        let eff_height = if plant.original_json_scale_height > 0.0 {
            new_height / plant.original_json_scale_height
        } else {
            1.0
        };
        (new_radius, new_height, eff_radius, eff_height)
    } else {
        let idx_radius = plant_idx * 2;
        let idx_height = idx_radius + 1;
        let denom_radius = (cfg.scale_radius_max_mult - cfg.scale_radius_min_mult).max(1e-9);
        let denom_height = (cfg.scale_height_max_mult - cfg.scale_height_min_mult).max(1e-9);
        let t_radius = sigmoid(u[idx_radius]);
        let t_height = sigmoid(u[idx_height]);
        let mult_radius = cfg.scale_radius_min_mult + denom_radius * t_radius;
        let mult_height = cfg.scale_height_min_mult + denom_height * t_height;
        let mut new_radius = plant.original_json_scale_radius * mult_radius;
        let mut new_height = plant.original_json_scale_height * mult_height;
        new_radius = new_radius.clamp(cfg.scale_radius_min_abs, cfg.scale_radius_max_abs);
        new_height = new_height.clamp(cfg.scale_height_min_abs, cfg.scale_height_max_abs);
        let eff_radius = if plant.original_json_scale_radius > 0.0 {
            new_radius / plant.original_json_scale_radius
        } else {
            1.0
        };
        let eff_height = if plant.original_json_scale_height > 0.0 {
            new_height / plant.original_json_scale_height
        } else {
            1.0
        };
        (new_radius, new_height, eff_radius, eff_height)
    }
}

pub(crate) fn uniform_effective_mult(plant: &OptPlantEntry, eff_radius: f64, eff_height: f64) -> f64 {
    if plant.original_json_scale_radius > 0.0 {
        eff_radius
    } else if plant.original_json_scale_height > 0.0 {
        eff_height
    } else {
        1.0
    }
}

#[derive(Clone)]
pub(crate) struct OptPlantEntry {
    pub(crate) json_index: usize,
    pub(crate) entity: Entity,
    pub(crate) original_json_scale_radius: f64,
    pub(crate) original_json_scale_height: f64,
    pub(crate) ref_width: f64,
    pub(crate) ref_height: f64,
    pub(crate) class: PlantClass,
    /// Canonical world-width per unit of `Transform.scale.x` for this plant.
    /// Computed once from the initial (unswapped) scene and used to keep sizes stable when swapping assets.
    pub(crate) canon_width_per_sx: f32,
    /// Canonical world-height per unit of `Transform.scale.y` for this plant.
    pub(crate) canon_height_per_sy: f32,
}
