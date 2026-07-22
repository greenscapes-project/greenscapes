use crate::prelude::*;


#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum OptMsgKind {
    FisheyeMetrics,
    ViewMetrics,
    SavedFisheye,
    SavedFisheyeView,
    SavedViewPosition,
    SavedMetricView,
}

#[derive(Debug, Clone)]
pub(crate) struct OptMsg {
    pub(crate) eval_id: u64,
    pub(crate) kind: OptMsgKind,
    pub(crate) svf: Option<f64>,
    pub(crate) fit: Option<f64>,
    pub(crate) gen: Option<usize>,
    pub(crate) view_idx: Option<usize>,
}

#[derive(Debug, Clone)]
pub(crate) struct CandidateEval {
    pub(crate) u: Vec<f64>,
    pub(crate) y: Vec<f64>,
    pub(crate) f: Option<f64>,
    pub(crate) svf: Option<f64>,
    pub(crate) fit: Option<f64>,
    pub(crate) shadow: Option<f64>,
    pub(crate) biomass: Option<f64>,
    /// Excess acoustic attenuation in dB (None when the acoustic objective is disabled).
    pub(crate) noise_reduction: Option<f64>,
}

pub(crate) struct CmaEsDiag {
    pub(crate) n: usize,
    pub(crate) lam: usize,
    pub(crate) mu: usize,
    pub(crate) weights: Vec<f64>,
    pub(crate) mueff: f64,

    pub(crate) cc: f64,
    pub(crate) cs: f64,
    pub(crate) c1: f64,
    pub(crate) cmu: f64,
    pub(crate) damps: f64,
    pub(crate) chi_n: f64,

    pub(crate) m: Vec<f64>,
    pub(crate) sigma: f64,
    pub(crate) c_diag: Vec<f64>,
    pub(crate) p_c: Vec<f64>,
    pub(crate) p_s: Vec<f64>,
}

impl CmaEsDiag {
    pub(crate) fn new(x0: Vec<f64>, sigma0: f64) -> Self {
        let n = x0.len().max(1);
        let lam = (4.0 + (3.0 * (n as f64).ln()).floor()) as usize;
        let lam = lam.max(4);
        let mu = lam / 2;

        let mut weights: Vec<f64> = (1..=mu)
            .map(|i| (mu as f64 + 0.5).ln() - (i as f64).ln() )
            .collect();
        let w_sum: f64 = weights.iter().sum();
        if w_sum > 0.0 {
            for w in &mut weights {
                *w /= w_sum;
            }
        }
        let w2_sum: f64 = weights.iter().map(|w| w * w).sum();
        let mueff = if w2_sum > 0.0 { 1.0 / w2_sum } else { 1.0 };

        let nf = n as f64;
        let cc = (4.0 + mueff / nf) / (nf + 4.0 + 2.0 * mueff / nf);
        let cs = (mueff + 2.0) / (nf + mueff + 5.0);
        let c1 = 2.0 / ((nf + 1.3) * (nf + 1.3) + mueff);
        let cmu = (1.0 - c1).min(2.0 * (mueff - 2.0 + 1.0 / mueff) / ((nf + 2.0) * (nf + 2.0) + mueff));
        let damps = 1.0 + 2.0 * (0.0f64).max(((mueff - 1.0) / (nf + 1.0)).sqrt() - 1.0) + cs;
        let chi_n = nf.sqrt() * (1.0 - 1.0 / (4.0 * nf) + 1.0 / (21.0 * nf * nf));

        Self {
            n,
            lam,
            mu,
            weights,
            mueff,
            cc,
            cs,
            c1,
            cmu,
            damps,
            chi_n,
            m: x0,
            sigma: sigma0,
            c_diag: vec![1.0; n],
            p_c: vec![0.0; n],
            p_s: vec![0.0; n],
        }
    }

    pub(crate) fn ask(&self, rng: &mut rand::rngs::StdRng, spare: &mut Option<f64>) -> Vec<CandidateEval> {
        let mut out = Vec::with_capacity(self.lam);
        for _ in 0..self.lam {
            let mut z = vec![0.0; self.n];
            for j in 0..self.n {
                z[j] = randn_box_muller(rng, spare);
            }

            let mut y = vec![0.0; self.n];
            let mut u = vec![0.0; self.n];
            for j in 0..self.n {
                let d = self.c_diag[j].max(1e-30).sqrt();
                y[j] = d * z[j];
                u[j] = self.m[j] + self.sigma * y[j];
            }
            out.push(CandidateEval {
                u,
                y,
                f: None,
                svf: None,
                fit: None,
                noise_reduction: None,
                shadow: None,
                biomass: None,
            });
        }
        out
    }

    pub(crate) fn tell(&mut self, it: usize, mut pop: Vec<CandidateEval>) {
        pop.sort_by(|a, b| a.f.unwrap_or(f64::INFINITY).total_cmp(&b.f.unwrap_or(f64::INFINITY)));
        let mu = self.mu.min(pop.len());
        if mu == 0 {
            return;
        }

        // y_w = sum(weights_i * y_i)
        let mut y_w = vec![0.0; self.n];
        for i in 0..mu {
            let w = self.weights.get(i).copied().unwrap_or(0.0);
            for j in 0..self.n {
                y_w[j] += w * pop[i].y[j];
            }
        }

        // m <- m + sigma * y_w
        for j in 0..self.n {
            self.m[j] += self.sigma * y_w[j];
        }

        // p_s update (elementwise inv_sqrt_C)
        for j in 0..self.n {
            let inv_sqrt = 1.0 / self.c_diag[j].max(1e-30).sqrt();
            self.p_s[j] = (1.0 - self.cs) * self.p_s[j]
                + (self.cs * (2.0 - self.cs) * self.mueff).sqrt() * (inv_sqrt * y_w[j]);
        }

        // sigma update
        let ps_norm = l2_norm(&self.p_s);
        self.sigma *= ((self.cs / self.damps) * (ps_norm / self.chi_n - 1.0)).exp();

        // hsig
        let denom = (1.0 - (1.0 - self.cs).powf(2.0 * ((it + 1) as f64))).sqrt();
        let hsig = if denom > 0.0 && (ps_norm / denom) < (1.4 + 2.0 / ((self.n + 1) as f64)) {
            1.0
        } else {
            0.0
        };

        // p_c update
        for j in 0..self.n {
            self.p_c[j] = (1.0 - self.cc) * self.p_c[j]
                + hsig * (self.cc * (2.0 - self.cc) * self.mueff).sqrt() * y_w[j];
        }

        // C diag update
        for j in 0..self.n {
            let mut sum_wyy = 0.0;
            for i in 0..mu {
                let w = self.weights.get(i).copied().unwrap_or(0.0);
                let yy = pop[i].y[j] * pop[i].y[j];
                sum_wyy += w * yy;
            }
            let c_old = self.c_diag[j];
            let rank_one = self.p_c[j] * self.p_c[j] + (1.0 - hsig) * self.cc * (2.0 - self.cc) * c_old;
            self.c_diag[j] = (1.0 - self.c1 - self.cmu) * c_old + self.c1 * rank_one + self.cmu * sum_wyy;
            if !self.c_diag[j].is_finite() || self.c_diag[j] <= 0.0 {
                self.c_diag[j] = 1e-12;
            }
        }
    }
}

pub(crate) fn l2_norm(v: &[f64]) -> f64 {
    v.iter().map(|x| x * x).sum::<f64>().sqrt()
}

pub(crate) fn randn_box_muller(rng: &mut rand::rngs::StdRng, spare: &mut Option<f64>) -> f64 {
    if let Some(z) = spare.take() {
        return z;
    }
    let mut u1: f64 = rng.random();
    let u2: f64 = rng.random();
    if u1 < 1e-12 {
        u1 = 1e-12;
    }
    let r = (-2.0 * u1.ln()).sqrt();
    let theta = 2.0 * std::f64::consts::PI * u2;
    let z0 = r * theta.cos();
    let z1 = r * theta.sin();
    *spare = Some(z1);
    z0
}

pub(crate) fn sigmoid(x: f64) -> f64 {
    if x >= 0.0 {
        let z = (-x).exp();
        1.0 / (1.0 + z)
    } else {
        let z = x.exp();
        z / (1.0 + z)
    }
}
