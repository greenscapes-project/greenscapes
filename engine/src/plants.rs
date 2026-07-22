use crate::prelude::*;


#[derive(Copy, Clone, PartialEq)]
// Variant names intentionally mirror the `engine/assets/models/` directory
// names they map to.
#[allow(non_camel_case_types)]
pub(crate) enum PlantType {
    None,
    Bigtree,
    Smalltree,
    Shrub,
    Groundcover,
    Flower,

    smalltree_1,
    smalltree_5,
    smalltree_10,
    smalltree_12,
    smalltree_13,
    smalltree_14,
    smalltree_17,
    smalltree_18,
    smalltree_19,
    smalltree_20,
    smalltree_21,
    smalltree_23,
    smalltree_24,
    smalltree_25,
    smalltree_26,
    smalltree_27,
    smalltree_28,
    smalltree_29,
    smalltree_30,

    Different,
}

impl PlantType {
    pub(crate) fn get_ordinal(&self) -> usize {
        match self {
            PlantType::None => 0,
            
            PlantType::Bigtree => 1,
            PlantType::Smalltree => 2,
            PlantType::Shrub => 3,
            PlantType::Groundcover => 4,
            PlantType::Flower => 5,

            PlantType::smalltree_1  => 11,
            PlantType::smalltree_5  => 15,
            PlantType::smalltree_10 => 110,
            PlantType::smalltree_12 => 112,
            PlantType::smalltree_13 => 113,
            PlantType::smalltree_14 => 114,
            PlantType::smalltree_17 => 117,
            PlantType::smalltree_18 => 118,
            PlantType::smalltree_19 => 119,
            PlantType::smalltree_20 => 120,
            PlantType::smalltree_21 => 121,
            PlantType::smalltree_23 => 123,
            PlantType::smalltree_24 => 124,
            PlantType::smalltree_25 => 125,
            PlantType::smalltree_26 => 126,
            PlantType::smalltree_27 => 127,
            PlantType::smalltree_28 => 128,
            PlantType::smalltree_29 => 129,
            PlantType::smalltree_30 => 130,

            PlantType::Different => 69,
        }
    }
}

#[derive(Component)]
pub(crate) struct PlantTypeComponent(pub(crate) PlantType);


#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PlantClass {
    Shrub,
    SmallTree,
    BigTree,
}

#[derive(Clone)]
pub(crate) struct PlantModelInfo {
    pub(crate) name: &'static str,
    pub(crate) handle: Handle<Scene>,
    // Real model dimensions at Transform scale=1, in (X, Y, Z).
    pub(crate) base_x: f32,
    pub(crate) base_y: f32,
    pub(crate) base_z: f32,
    pub(crate) base_width: f32,
    pub(crate) base_height: f32,
    // Precomputed aspect ratios (useful in the optimizer swap loop).
    pub(crate) aspect_x_over_y: f32,
    pub(crate) aspect_z_over_y: f32,
    pub(crate) aspect_w_over_h: f32, // where w = max(x, z), h = y
    pub(crate) class: PlantClass,
}

#[derive(Resource, Clone)]
pub(crate) struct PlantModelCatalog {
    pub(crate) shrub_models: Vec<PlantModelInfo>,
    pub(crate) smalltree_models: Vec<PlantModelInfo>,
    pub(crate) bigtree_models: Vec<PlantModelInfo>,
}

pub(crate) fn model_shape_score(models_target_width: f32, models_target_height: f32, m: &PlantModelInfo) -> f32 {
    // Prefer matching *shape* (aspect ratio) over absolute size. We renormalize sizes anyway.
    // Use a small size tie-breaker so identical ratios don't pick an arbitrary extreme model.
    let eps = 1e-6_f32;
    let t_w = models_target_width.abs().max(eps);
    let t_h = models_target_height.abs().max(eps);
    let target_ar = t_w / t_h;
    let target_log_ar = target_ar.ln();

    let model_log_ar = m.aspect_w_over_h.abs().max(eps).ln();
    let ar_dist = (model_log_ar - target_log_ar).abs();

    // Tie-break by relative size difference (very small weight).
    let sx = (m.base_width - models_target_width) / t_w;
    let sy = (m.base_height - models_target_height) / t_h;
    let size_dist = (sx * sx + sy * sy).sqrt();

    ar_dist + 0.05 * size_dist
}

pub(crate) fn model_aspect_score_xyz(desired_world_xyz: Vec3, m: &PlantModelInfo) -> f32 {
    // Compare intrinsic model proportions to desired world-space proportions.
    // Use log-space for stability and additive distance across axes.
    let eps = 1e-6_f32;
    let dx = desired_world_xyz.x.abs().max(eps);
    let dy = desired_world_xyz.y.abs().max(eps);
    let dz = desired_world_xyz.z.abs().max(eps);

    let desired_log_x_over_y = (dx / dy).ln();
    let desired_log_z_over_y = (dz / dy).ln();

    let mx = m.aspect_x_over_y.abs().max(eps).ln();
    let mz = m.aspect_z_over_y.abs().max(eps).ln();

    (mx - desired_log_x_over_y).abs() + (mz - desired_log_z_over_y).abs()
}

pub(crate) fn pick_best_model(models: &[PlantModelInfo], target_width: f32, target_height: f32) -> (PlantModelInfo, f32) {
    let mut best: Option<(PlantModelInfo, f32)> = None;
    for m in models {
        let score = model_shape_score(target_width, target_height, m);
        match &best {
            Some((_bm, best_score)) if score >= *best_score => {}
            _ => best = Some((m.clone(), score)),
        }
    }
    best.unwrap_or_else(|| (models[0].clone(), model_shape_score(target_width, target_height, &models[0])))
}

pub(crate) fn pick_best_model_by_aspect(models: &[PlantModelInfo], desired_world_xyz: Vec3) -> (PlantModelInfo, f32) {
    let mut best: Option<(PlantModelInfo, f32)> = None;
    for m in models {
        let score = model_aspect_score_xyz(desired_world_xyz, m);
        match &best {
            Some((_bm, best_score)) if score >= *best_score => {}
            _ => best = Some((m.clone(), score)),
        }
    }
    best.unwrap_or_else(|| (models[0].clone(), model_aspect_score_xyz(desired_world_xyz, &models[0])))
}

pub(crate) fn find_model_by_handle<'a>(models: &'a [PlantModelInfo], handle: &Handle<Scene>) -> Option<&'a PlantModelInfo> {
    models.iter().find(|m| m.handle == *handle)
}

/// Look a model up by its catalog key (e.g. "smalltree_10") across all
/// classes. Used by GMM substitution, which may cross class boundaries.
pub(crate) fn find_model_by_name_any_class<'a>(
    catalog: &'a PlantModelCatalog,
    name: &str,
) -> Option<&'a PlantModelInfo> {
    catalog
        .shrub_models
        .iter()
        .chain(catalog.smalltree_models.iter())
        .chain(catalog.bigtree_models.iter())
        .find(|m| m.name == name)
}

/// Find a model by handle across all classes.
pub(crate) fn find_model_by_handle_any_class<'a>(
    catalog: &'a PlantModelCatalog,
    handle: &Handle<Scene>,
) -> Option<&'a PlantModelInfo> {
    catalog
        .shrub_models
        .iter()
        .chain(catalog.smalltree_models.iter())
        .chain(catalog.bigtree_models.iter())
        .find(|m| m.handle == *handle)
}


pub(crate) fn pick_model_by_aspect_with_hysteresis(
    models: &[PlantModelInfo],
    desired_world_xyz: Vec3,
    current: Option<&Handle<Scene>>,
    hysteresis: f64,
) -> PlantModelInfo {
    let (best, best_score) = pick_best_model_by_aspect(models, desired_world_xyz);
    let h = (hysteresis as f32).max(0.0);
    let Some(cur_handle) = current else {
        return best;
    };
    let Some(cur_model) = find_model_by_handle(models, cur_handle) else {
        return best;
    };
    let cur_score = model_aspect_score_xyz(desired_world_xyz, cur_model);
    if best_score + h < cur_score {
        best
    } else {
        cur_model.clone()
    }
}

pub(crate) fn model_name_for_handle<'a>(models: &'a [PlantModelInfo], handle: &Handle<Scene>) -> Option<&'a str> {
    models.iter().find(|m| m.handle == *handle).map(|m| m.name)
}


