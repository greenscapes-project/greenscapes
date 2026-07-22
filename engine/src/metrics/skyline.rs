use crate::prelude::*;


pub(crate) fn skyline_sine_params_for_view(metrics_cfg: &MetricsConfig, view_idx: usize) -> (f64, f64, f64) {
    if view_idx < metrics_cfg.skyline_fit_target_sine_frequency_list.len()
        && view_idx < metrics_cfg.skyline_fit_target_sine_amplitude_list.len()
        && view_idx < metrics_cfg.skyline_fit_target_sine_x_shift_list.len()
    {
        (
            metrics_cfg.skyline_fit_target_sine_frequency_list[view_idx],
            metrics_cfg.skyline_fit_target_sine_amplitude_list[view_idx],
            metrics_cfg.skyline_fit_target_sine_x_shift_list[view_idx],
        )
    } else {
        (
            metrics_cfg.skyline_fit_target_sine_frequency,
            metrics_cfg.skyline_fit_target_sine_amplitude,
            0.0,
        )
    }
}

pub(crate) fn resolve_sine_params(
    metrics_cfg: &MetricsConfig,
    sine_params: Option<(f64, f64, f64)>,
) -> (f64, f64, f64) {
    sine_params.unwrap_or((
        metrics_cfg.skyline_fit_target_sine_frequency,
        metrics_cfg.skyline_fit_target_sine_amplitude,
        0.0,
    ))
}

pub(crate) fn compute_skyline_fit_metric(
    metrics_cfg: &MetricsConfig,
    x_profile: &[f64],
    y_profile: &[f64],
    w: usize,
    h: usize,
    target_line_ab: Option<(f64, f64)>,
    sine_params: Option<(f64, f64, f64)>,
) -> Option<(f64, Option<f64>)> {
    let mode = metrics_cfg.skyline_fit_mode.trim().to_lowercase();
    let (sine_freq, sine_amp, sine_x_shift) = resolve_sine_params(metrics_cfg, sine_params);
    let sine_active = sine_freq > 0.0 && sine_amp > 0.0;
    if mode == "auto_fit" {
        return compute_flatness_score(
            x_profile,
            y_profile,
            metrics_cfg.flat_scale_px,
            metrics_cfg.flat_w1,
            metrics_cfg.flat_w2,
            metrics_cfg.flat_w3,
        )
        .map(|v| (v, None));
    }
    if mode == "periodicity" {
        // Paper Sec. "Skyline flatness and periodicity": the periodicity score
        // is the average of the dominant-frequency power ratio in the FFT and
        // the strongest autocorrelation peak, computed on the detrended
        // skyline. Exposed as a fit value in [0, 1] so `target_fit` can match
        // a desired degree of periodicity.
        if x_profile.len() != y_profile.len() || y_profile.len() < 2 {
            return None;
        }
        let (a, b) = linear_fit_xy(x_profile, y_profile)?;
        let detrended: Vec<f64> = x_profile
            .iter()
            .zip(y_profile.iter())
            .map(|(x, y)| y - (a * x + b))
            .collect();
        return compute_periodicity_score(&detrended, 512).map(|(score, ..)| (score, None));
    }
    if let Some((a, b)) = target_line_ab {
        if a.is_finite() && b.is_finite() {
            if sine_active {
                return target_sine_mse(
                    x_profile,
                    y_profile,
                    a,
                    b,
                    sine_freq,
                    sine_amp,
                    sine_x_shift,
                    metrics_cfg.skyline_fit_mse_normalize,
                    h,
                )
                .map(|(mse, phase)| (mse, Some(phase)));
            }
            let target = target_line_pixels(a, b, w, h);
            return skyline_profile_mse(
                y_profile,
                &target,
                h,
                metrics_cfg.skyline_fit_mse_normalize,
            )
            .map(|mse| (mse, None));
        }
    }
    // Fall back to standard flatness if per-view line isn't provided.
    compute_flatness_score(
        x_profile,
        y_profile,
        metrics_cfg.flat_scale_px,
        metrics_cfg.flat_w1,
        metrics_cfg.flat_w2,
        metrics_cfg.flat_w3,
    )
    .map(|v| (v, None))
}

pub(crate) fn compute_skyline_metrics_from_rgb8_with_target_line(
    rgb: &image::RgbImage,
    metrics_cfg: &MetricsConfig,
    target_line_ab: Option<(f64, f64)>,
    sine_params: Option<(f64, f64, f64)>,
    plant_palette: Option<&SegmaskPalette>,
) -> Option<(f64, Option<f64>)> {
    let (w_u32, h_u32) = rgb.dimensions();
    let w = w_u32 as usize;
    let h = h_u32 as usize;
    if w == 0 || h == 0 {
        return None;
    }

    let tol = metrics_cfg.skyline_black_tolerance;
    let mut sky = vec![false; w * h];
    for y in 0..h {
        for x in 0..w {
            let p = rgb.get_pixel(x as u32, y as u32).0;
            sky[y * w + x] = p[0] <= tol && p[1] <= tol && p[2] <= tol;
        }
    }
    let keep = compute_top_connected_sky_mask(&sky, w, h);
    let y_profile = extract_skyline_profile_from_sky_mask(&keep, w, h)?;
    let x_profile: Vec<f64> = (0..w).map(|i| i as f64).collect();

    let fit_mode = metrics_cfg.skyline_fit_mode.trim().to_lowercase();
    if fit_mode == "plant_tops_mse" {
        if let (Some(ab), Some(palette)) = (target_line_ab, plant_palette) {
            if let Some((fit, phase)) = plant_tops_fit_from_segmask(
                rgb,
                palette,
                ab,
                sine_params,
                metrics_cfg.skyline_fit_mse_normalize,
            ) {
                return Some((fit, phase));
            }
        }
    }
    compute_skyline_fit_metric(
        metrics_cfg,
        &x_profile,
        &y_profile,
        w,
        h,
        target_line_ab,
        sine_params,
    )
}


pub(crate) fn compute_top_connected_sky_mask(sky: &[bool], w: usize, h: usize) -> Vec<bool> {
    use std::collections::VecDeque;
    let mut keep = vec![false; w * h];
    let mut q: VecDeque<(usize, usize)> = VecDeque::new();

    // Seed with top border sky pixels.
    for x in 0..w {
        if sky[x] {
            keep[x] = true;
            q.push_back((x, 0));
        }
    }

    // 8-connected flood fill.
    let dirs: [(i32, i32); 8] = [
        (-1, -1),
        (0, -1),
        (1, -1),
        (-1, 0),
        (1, 0),
        (-1, 1),
        (0, 1),
        (1, 1),
    ];
    while let Some((x, y)) = q.pop_front() {
        for (dx, dy) in dirs {
            let nx = x as i32 + dx;
            let ny = y as i32 + dy;
            if nx < 0 || ny < 0 {
                continue;
            }
            let nxu = nx as usize;
            let nyu = ny as usize;
            if nxu >= w || nyu >= h {
                continue;
            }
            let idx = nyu * w + nxu;
            if !keep[idx] && sky[idx] {
                keep[idx] = true;
                q.push_back((nxu, nyu));
            }
        }
    }

    keep
}

pub(crate) fn extract_skyline_profile_from_sky_mask(keep_sky: &[bool], w: usize, h: usize) -> Option<Vec<f64>> {
    let mut y: Vec<Option<f64>> = vec![None; w];

    for x in 0..w {
        if !keep_sky[x] {
            continue;
        }
        // Find first non-sky pixel from top.
        let mut found_non_sky: Option<usize> = None;
        for row in 0..h {
            if !keep_sky[row * w + x] {
                found_non_sky = Some(row);
                break;
            }
        }
        let yy = match found_non_sky {
            None => (h - 1) as f64,
            Some(0) => 0.0,
            Some(r) => (r - 1) as f64,
        };
        y[x] = Some(yy);
    }

    let valid_count = y.iter().filter(|v| v.is_some()).count();
    let min_valid = (w as f64 * 0.05).round() as usize;
    let min_valid = min_valid.max(10);
    if valid_count < min_valid {
        return None;
    }

    // Interpolate missing columns (match np.interp behavior).
    let first_valid = (0..w).find(|&i| y[i].is_some())?;
    let last_valid = (0..w).rfind(|&i| y[i].is_some())?;
    let first_val = y[first_valid].unwrap();
    let last_val = y[last_valid].unwrap();
    for i in 0..first_valid {
        y[i] = Some(first_val);
    }
    for i in (last_valid + 1)..w {
        y[i] = Some(last_val);
    }

    let mut i = first_valid;
    while i <= last_valid {
        if y[i].is_some() {
            i += 1;
            continue;
        }
        // gap start
        let gap_start = i - 1;
        let left_val = y[gap_start].unwrap();
        let mut j = i;
        while j <= last_valid && y[j].is_none() {
            j += 1;
        }
        if j > last_valid {
            break;
        }
        let right_val = y[j].unwrap();
        let denom = (j - gap_start) as f64;
        for k in i..j {
            let t = (k - gap_start) as f64 / denom;
            y[k] = Some(left_val + t * (right_val - left_val));
        }
        i = j + 1;
    }

    Some(y.into_iter().map(|v| v.unwrap_or(0.0)).collect())
}

pub(crate) fn linear_fit_xy(x: &[f64], y: &[f64]) -> Option<(f64, f64)> {
    let n = x.len().min(y.len());
    if n < 2 {
        return None;
    }
    let mut sum_x = 0.0;
    let mut sum_y = 0.0;
    let mut sum_x2 = 0.0;
    let mut sum_xy = 0.0;
    for i in 0..n {
        let xi = x[i];
        let yi = y[i];
        sum_x += xi;
        sum_y += yi;
        sum_x2 += xi * xi;
        sum_xy += xi * yi;
    }
    let nf = n as f64;
    let denom = nf * sum_x2 - sum_x * sum_x;
    if denom.abs() < 1e-12 {
        return None;
    }
    let a = (nf * sum_xy - sum_x * sum_y) / denom;
    let b = (sum_y - a * sum_x) / nf;
    Some((a, b))
}

pub(crate) fn compute_flatness_score(
    x: &[f64],
    y: &[f64],
    flat_scale_px: f64,
    w1: f64,
    w2: f64,
    w3: f64,
) -> Option<f64> {
    let (a, b) = linear_fit_xy(x, y)?;
    let n = x.len().min(y.len());
    if n < 2 {
        return None;
    }

    let mut z: Vec<f64> = Vec::with_capacity(n);
    for i in 0..n {
        z.push(y[i] - (a * x[i] + b));
    }
    let mean = z.iter().sum::<f64>() / (n as f64);
    for v in &mut z {
        *v -= mean;
    }

    let var = z.iter().map(|v| v * v).sum::<f64>() / (n as f64);
    let std_px = var.max(0.0).sqrt();

    let mut tv_sum = 0.0;
    for i in 0..(n - 1) {
        tv_sum += (z[i + 1] - z[i]).abs();
    }
    let tv_px_per_step = tv_sum / ((n - 1) as f64);

    let mut curv_sum = 0.0;
    if n >= 3 {
        for i in 0..(n - 2) {
            let d2 = z[i + 2] - 2.0 * z[i + 1] + z[i];
            curv_sum += d2 * d2;
        }
        curv_sum /= (n - 2) as f64;
    }
    let curvature_rms_px = curv_sum.max(0.0).sqrt();

    let s = flat_scale_px.max(1e-6);
    let std_norm = std_px / s;
    let tv_norm = tv_px_per_step / s;
    let curv_norm = curvature_rms_px / s;
    let xscore = w1 * std_norm + w2 * tv_norm + w3 * curv_norm;
    Some((-xscore).exp())
}

pub(crate) fn target_sine_best_phase(x: &[f64], y: &[f64], a: f64, b: f64, freq_cyc_per_px: f64) -> f64 {
    let w = 2.0 * std::f64::consts::PI * freq_cyc_per_px;
    let mut s = 0.0;
    let mut c = 0.0;
    for i in 0..x.len().min(y.len()) {
        let xi = x[i];
        let ri = y[i] - (a * xi + b);
        s += ri * (w * xi).sin();
        c += ri * (w * xi).cos();
    }
    if s.abs() < 1e-12 && c.abs() < 1e-12 {
        0.0
    } else {
        c.atan2(s)
    }
}

pub(crate) fn target_sine_curve(
    x: &[f64],
    a: f64,
    b: f64,
    freq_cyc_per_px: f64,
    amp_px: f64,
    phase: f64,
    x_shift_px: f64,
) -> Vec<f64> {
    let w = 2.0 * std::f64::consts::PI * freq_cyc_per_px;
    x.iter()
        .map(|&xi| a * xi + b + amp_px * (w * (xi + x_shift_px) + phase).sin())
        .collect()
}

pub(crate) fn target_sine_mse(
    x: &[f64],
    y: &[f64],
    a: f64,
    b: f64,
    freq_cyc_per_px: f64,
    amp_px: f64,
    x_shift_px: f64,
    normalize: bool,
    h: usize,
) -> Option<(f64, f64)> {
    if freq_cyc_per_px <= 0.0 || amp_px <= 0.0 {
        return None;
    }
    if x.is_empty() || y.is_empty() {
        return None;
    }
    // Keep the target curve deterministic across frames/steps.
    // If you want phase fitting, re-introduce target_sine_best_phase behind a config flag.
    let phase = 0.0;
    let target = target_sine_curve(x, a, b, freq_cyc_per_px, amp_px, phase, x_shift_px);
    let mut sum = 0.0;
    let n = x.len().min(y.len()).min(target.len());
    if n == 0 {
        return None;
    }
    for i in 0..n {
        let d = y[i] - target[i];
        sum += d * d;
    }
    let mut mse = sum / (n as f64);
    if normalize {
        let denom = ((h.saturating_sub(1)).max(1) as f64).powi(2);
        mse /= denom.max(1e-12);
    }
    Some((mse, phase))
}

pub(crate) fn downsample_mean(z: &[f64], max_len: usize) -> (Vec<f64>, usize) {
    if z.is_empty() {
        return (Vec::new(), 1);
    }
    let n = z.len();
    if n <= max_len {
        return (z.to_vec(), 1);
    }
    let step = (n + max_len - 1) / max_len;
    let mut out: Vec<f64> = Vec::with_capacity((n + step - 1) / step);
    let mut i = 0;
    while i < n {
        let end = (i + step).min(n);
        let mut sum = 0.0;
        for v in &z[i..end] {
            sum += *v;
        }
        out.push(sum / ((end - i) as f64));
        i = end;
    }
    (out, step)
}

pub(crate) fn dft_power_spectrum(z: &[f64]) -> Vec<f64> {
    let n = z.len();
    let half = n / 2;
    let mut power = vec![0.0; half + 1];
    if n == 0 {
        return power;
    }
    let two_pi = std::f64::consts::PI * 2.0;
    for k in 0..=half {
        let mut re = 0.0;
        let mut im = 0.0;
        for (t, &v) in z.iter().enumerate() {
            let ang = two_pi * (k as f64) * (t as f64) / (n as f64);
            re += v * ang.cos();
            im -= v * ang.sin();
        }
        power[k] = re * re + im * im;
    }
    power
}

pub(crate) fn compute_periodicity_score(
    z: &[f64],
    downsample_max: usize,
) -> Option<(f64, f64, f64, f64, usize)> {
    let n = z.len();
    if n < 32 {
        return Some((0.0, 0.0, f64::INFINITY, 0.0, 0));
    }

    let (z_ds, step_px) = downsample_mean(z, downsample_max.max(1));
    let n2 = z_ds.len();
    if n2 < 32 {
        return Some((0.0, 0.0, f64::INFINITY, 0.0, 0));
    }

    let power = dft_power_spectrum(&z_ds);
    if power.len() < 2 {
        return Some((0.0, 0.0, f64::INFINITY, 0.0, 0));
    }

    let mut total = 0.0;
    let mut dom_k = 1usize;
    let mut peak = 0.0;
    for k in 1..power.len() {
        total += power[k];
        if power[k] > peak {
            peak = power[k];
            dom_k = k;
        }
    }
    let peak_ratio = if total > 0.0 { peak / total } else { 0.0 };

    let dom_freq_cyc_per_sample = (dom_k as f64) / (n2 as f64);
    let dom_freq_cyc_per_px = dom_freq_cyc_per_sample / (step_px as f64);
    let dom_wavelength_px = if dom_freq_cyc_per_px > 0.0 {
        1.0 / dom_freq_cyc_per_px
    } else {
        f64::INFINITY
    };

    // ACF peak in a window around dominant wavelength.
    let denom = z_ds.iter().map(|v| v * v).sum::<f64>();
    let denom = if denom > 0.0 { denom } else { 1.0 };
    let dom_wavelength_samples = if dom_freq_cyc_per_sample > 0.0 {
        1.0 / dom_freq_cyc_per_sample
    } else {
        f64::INFINITY
    };

    let (lo, hi) = if dom_wavelength_samples.is_finite() {
        let lo = (0.5 * dom_wavelength_samples).floor() as usize;
        let hi = (1.5 * dom_wavelength_samples).ceil() as usize;
        (lo.max(5), hi.min(n2.saturating_sub(1)))
    } else {
        (20, (n2 / 2).min(n2.saturating_sub(1)))
    };

    let mut acf_peak = 0.0;
    let mut acf_lag = 0usize;
    if hi > lo + 5 {
        for lag in lo..=hi {
            let mut num = 0.0;
            for i in 0..(n2 - lag) {
                num += z_ds[i] * z_ds[i + lag];
            }
            let acf = num / denom;
            if acf > acf_peak {
                acf_peak = acf;
                acf_lag = lag;
            }
        }
    }

    let combined = 0.5 * (peak_ratio + acf_peak.max(0.0));
    Some((combined, peak_ratio, dom_freq_cyc_per_px, dom_wavelength_px, acf_lag))
}

pub(crate) fn fit_periodic_sinusoid_at_frequency(
    x: &[f64],
    y: &[f64],
    a: f64,
    b: f64,
    frequency_cyc_per_px: f64,
) -> Option<Vec<f64>> {
    // Fit z(x) ~= c1*sin(w*x) + c2*cos(w*x) in least squares, where
    // z = (y - (a*x+b)) - mean(y - (a*x+b)), and w = 2*pi*freq.
    let f = frequency_cyc_per_px;
    if !f.is_finite() || f <= 0.0 {
        return None;
    }
    let n = x.len().min(y.len());
    if n < 2 {
        return None;
    }

    let mut resid: Vec<f64> = Vec::with_capacity(n);
    for i in 0..n {
        resid.push(y[i] - (a * x[i] + b));
    }
    let mean = resid.iter().sum::<f64>() / (n as f64);
    for v in &mut resid {
        *v -= mean;
    }

    let w = 2.0 * std::f64::consts::PI * f;
    let mut sss = 0.0;
    let mut scc = 0.0;
    let mut ssc = 0.0;
    let mut szs = 0.0;
    let mut szc = 0.0;
    for i in 0..n {
        let si = (w * x[i]).sin();
        let ci = (w * x[i]).cos();
        let zi = resid[i];
        sss += si * si;
        scc += ci * ci;
        ssc += si * ci;
        szs += zi * si;
        szc += zi * ci;
    }

    // Solve:
    // [sss ssc][c1] = [szs]
    // [ssc scc][c2]   [szc]
    let det = sss * scc - ssc * ssc;
    if det.abs() < 1e-12 {
        return None;
    }
    let c1 = (szs * scc - szc * ssc) / det;
    let c2 = (szc * sss - szs * ssc) / det;

    let mut out: Vec<f64> = Vec::with_capacity(n);
    for i in 0..n {
        let trend = a * x[i] + b;
        let zi_fit = c1 * (w * x[i]).sin() + c2 * (w * x[i]).cos();
        out.push(trend + mean + zi_fit);
    }
    Some(out)
}
