//! Species attribute database and GMM-based species substitution.
//!
//! Implements the attribute-space model of the paper: every vegetation asset
//! carries an attribute vector `z = [a, b, c, k_shade, k_bio, k_ac]` (Eq. 1),
//! and each species defines one Gaussian kernel `N(mu_j, Sigma_j)` (diagonal
//! `Sigma_j`) in that space. During CMA-ES refinement a per-instance attribute
//! proposal `z'_i` is assigned to the species with the maximum posterior,
//!
//! ```text
//! j* = argmax_j  pi_j * N(z'_i | mu_j, Sigma_j),
//! ```
//!
//! subject to an admissible Mahalanobis distance. If no species is admissible,
//! `z'_i` is projected back onto the closest threshold ellipsoid and the
//! projected attributes are used to set the crown radii and the metric
//! coefficients (paper Sec. "CMA-ES Refinement", Fig. "CMA-ES walk").

use crate::prelude::*;

pub(crate) const ATTR_DIM: usize = 6;

#[derive(Clone, Debug)]
pub(crate) struct SpeciesEntry {
    pub(crate) name: String,
    /// Key into the engine's `PlantModelCatalog` (e.g. "smalltree_10").
    pub(crate) model: String,
    /// Voxel material id used by the acoustic simulation export.
    pub(crate) mat_id: u8,
    /// Kernel mean: [a, b, c, k_shade, k_bio, k_ac].
    pub(crate) mu: [f64; ATTR_DIM],
    /// Diagonal standard deviations of the kernel.
    pub(crate) sigma: [f64; ATTR_DIM],
    /// Mixture weight pi_j (does not need to be normalized).
    pub(crate) weight: f64,
}

#[derive(Resource, Clone, Debug, Default)]
pub(crate) struct SpeciesDb {
    pub(crate) species: Vec<SpeciesEntry>,
}

/// Result of assigning an attribute proposal to a species.
#[derive(Clone, Debug)]
pub(crate) struct SpeciesAssignment {
    /// Index into `SpeciesDb::species`.
    pub(crate) species_idx: usize,
    /// Squared Mahalanobis distance of the (possibly projected) proposal.
    pub(crate) mahalanobis_sq: f64,
    /// Set when the raw proposal was outside every admissible ellipsoid and
    /// was projected back onto the closest one; contains the projected z'.
    pub(crate) projected: Option<[f64; ATTR_DIM]>,
}

impl SpeciesDb {
    pub(crate) fn load_from_json(path: &str) -> Result<Self, String> {
        let text = fs::read_to_string(path)
            .map_err(|e| format!("cannot read species database {path}: {e}"))?;
        let value: Value =
            serde_json::from_str(&text).map_err(|e| format!("invalid JSON in {path}: {e}"))?;
        let list = value
            .get("species")
            .and_then(|s| s.as_array())
            .ok_or_else(|| format!("{path}: missing top-level `species` array"))?;

        let attr = |obj: &Value, key: &str| -> Result<[f64; ATTR_DIM], String> {
            let o = obj
                .get(key)
                .and_then(|a| a.as_object())
                .ok_or_else(|| format!("{path}: species entry missing `{key}`"))?;
            let mut out = [0.0; ATTR_DIM];
            for (i, k) in ["a", "b", "c", "k_shade", "k_bio", "k_ac"].iter().enumerate() {
                out[i] = o
                    .get(*k)
                    .and_then(|v| v.as_f64())
                    .ok_or_else(|| format!("{path}: `{key}.{k}` missing or not a number"))?;
            }
            Ok(out)
        };

        let mut species = Vec::with_capacity(list.len());
        for entry in list {
            let name = entry.get("name").and_then(|v| v.as_str()).unwrap_or("?").to_string();
            let model = entry
                .get("model")
                .and_then(|v| v.as_str())
                .ok_or_else(|| format!("{path}: species `{name}` missing `model`"))?
                .to_string();
            let mat_id = entry.get("mat_id").and_then(|v| v.as_u64()).unwrap_or(0) as u8;
            let mu = attr(entry, "attributes")?;
            let mut sigma = attr(entry, "sigma")?;
            for s in sigma.iter_mut() {
                *s = s.max(1e-6); // guard degenerate kernels
            }
            let weight = entry.get("weight").and_then(|v| v.as_f64()).unwrap_or(1.0);
            species.push(SpeciesEntry { name, model, mat_id, mu, sigma, weight });
        }
        if species.is_empty() {
            return Err(format!("{path}: species list is empty"));
        }
        Ok(Self { species })
    }

    pub(crate) fn find_by_model(&self, model: &str) -> Option<(usize, &SpeciesEntry)> {
        self.species.iter().enumerate().find(|(_, s)| s.model == model)
    }

    /// Population statistics of the kernel means, used to whiten the CMA-ES
    /// attribute search dimensions.
    pub(crate) fn attribute_stats(&self) -> ([f64; ATTR_DIM], [f64; ATTR_DIM]) {
        let n = self.species.len() as f64;
        let mut mean = [0.0; ATTR_DIM];
        for s in &self.species {
            for d in 0..ATTR_DIM {
                mean[d] += s.mu[d] / n;
            }
        }
        let mut std = [0.0; ATTR_DIM];
        for s in &self.species {
            for d in 0..ATTR_DIM {
                std[d] += (s.mu[d] - mean[d]).powi(2) / n;
            }
        }
        for d in 0..ATTR_DIM {
            // Floor keeps degenerate dimensions (all species share the value,
            // e.g. default k_shade = k_bio = 1.0) searchable without blow-ups.
            std[d] = std[d].sqrt().max(0.05 * mean[d].abs()).max(1e-3);
        }
        (mean, std)
    }

    fn mahalanobis_sq(z: &[f64; ATTR_DIM], s: &SpeciesEntry) -> f64 {
        let mut d2 = 0.0;
        for d in 0..ATTR_DIM {
            let dd = (z[d] - s.mu[d]) / s.sigma[d];
            d2 += dd * dd;
        }
        d2
    }

    /// Assign a proposal to the maximum-posterior species (paper Eq. 4).
    ///
    /// `threshold` is the admissible Mahalanobis distance. If the proposal is
    /// outside the threshold ellipsoid of every species, it is projected onto
    /// the closest ellipsoid (along the line to that kernel's mean) and the
    /// projected attributes are returned in `SpeciesAssignment::projected`.
    pub(crate) fn assign(&self, z: &[f64; ATTR_DIM], threshold: f64) -> SpeciesAssignment {
        let thr_sq = threshold * threshold;

        // Log-posterior (up to a shared constant): log pi_j - 0.5 (d^2 + log|Sigma_j|).
        let mut best_admissible: Option<(usize, f64, f64)> = None; // (idx, log_post, d2)
        let mut closest: (usize, f64) = (0, f64::INFINITY); // (idx, d2) over all species
        for (j, s) in self.species.iter().enumerate() {
            let d2 = Self::mahalanobis_sq(z, s);
            let log_det: f64 = s.sigma.iter().map(|v| v.ln() * 2.0).sum();
            let log_post = s.weight.max(1e-12).ln() - 0.5 * (d2 + log_det);
            if d2 <= thr_sq {
                if best_admissible.map_or(true, |(_, lp, _)| log_post > lp) {
                    best_admissible = Some((j, log_post, d2));
                }
            }
            if d2 < closest.1 {
                closest = (j, d2);
            }
        }

        if let Some((j, _, d2)) = best_admissible {
            return SpeciesAssignment { species_idx: j, mahalanobis_sq: d2, projected: None };
        }

        // No admissible species: project z onto the threshold ellipsoid of the
        // closest kernel, i.e. move toward mu_j until the Mahalanobis distance
        // equals the threshold.
        let (j, d2) = closest;
        let s = &self.species[j];
        let t = threshold / d2.sqrt().max(1e-12); // in (0, 1)
        let mut z_proj = [0.0; ATTR_DIM];
        for d in 0..ATTR_DIM {
            z_proj[d] = s.mu[d] + (z[d] - s.mu[d]) * t;
        }
        SpeciesAssignment { species_idx: j, mahalanobis_sq: thr_sq, projected: Some(z_proj) }
    }
}

/// Per-instance attribute coefficients used by the functional metrics and the
/// acoustic voxel export. Inserted at spawn time and updated whenever CMA-ES
/// substitutes the instance's species.
#[derive(Component, Clone, Copy, Debug)]
pub(crate) struct PlantAttributes {
    pub(crate) mat_id: u8,
    pub(crate) k_shade: f32,
    pub(crate) k_bio: f32,
    #[allow(dead_code)]
    pub(crate) k_ac: f32,
}

impl Default for PlantAttributes {
    fn default() -> Self {
        Self { mat_id: 1, k_shade: 1.0, k_bio: 1.0, k_ac: 1.0 }
    }
}
