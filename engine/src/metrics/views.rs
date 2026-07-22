use crate::prelude::*;


pub(crate) fn pixel_to_lat_lon_normalized_100(
    px: i32,
    py: i32,
    img_w: u32,
    img_h: u32,
    padding_px: f64,
) -> (f64, f64) {
    // Mirror `src/landscaping/geometry/coordinates.py` mapping:
    // norm_x = (x - padding)/active_w; final_x = norm_x*100 - 50; lon = -final_x
    // norm_y = (y - padding)/active_h; final_y = norm_y*100 - 50; lat = -final_y
    let w = (img_w as f64).max(1.0);
    let h = (img_h as f64).max(1.0);
    let pad = padding_px.max(0.0);
    let active_w = (w - 2.0 * pad).max(1.0);
    let active_h = (h - 2.0 * pad).max(1.0);

    let x = (px as f64).clamp(0.0, w - 1.0);
    let y = (py as f64).clamp(0.0, h - 1.0);
    let norm_x = (x - pad) / active_w;
    let norm_y = (y - pad) / active_h;
    let final_x = norm_x * 100.0 - 50.0;
    let final_y = norm_y * 100.0 - 50.0;

    let lon = -final_x;
    let lat = -final_y;
    (lat, lon)
}

pub(crate) fn lat_lon_to_world_xy(lat: f64, lon: f64, garden_size: f64) -> (f64, f64) {
    // If the input JSON uses the python pipeline's normalized [-50, 50] convention,
    // Rust maps it into world coords by scaling to garden_size (i.e., [-g/2, g/2]).
    let g = garden_size.max(1e-6);
    let s = g / 100.0;
    (lon * s, lat * s)
}

pub(crate) fn skyline_profile_mse(y_profile: &[f64], target_y: &[f64], h: usize, normalize: bool) -> Option<f64> {
    if y_profile.is_empty() || y_profile.len() != target_y.len() {
        return None;
    }
    let mut sum = 0.0;
    for i in 0..y_profile.len() {
        let d = y_profile[i] - target_y[i];
        sum += d * d;
    }
    let mut mse = sum / (y_profile.len() as f64);
    if normalize {
        let denom = ((h.saturating_sub(1)).max(1) as f64).powi(2);
        mse /= denom.max(1e-12);
    }
    Some(mse)
}

pub(crate) type SegmaskPalette = HashMap<u32, usize>;

pub(crate) fn rgb_key(rgb: [u8; 3]) -> u32 {
    ((rgb[0] as u32) << 16) | ((rgb[1] as u32) << 8) | (rgb[2] as u32)
}

pub(crate) fn srgba_to_u8(color: Srgba) -> [u8; 4] {
    let r = (color.red * 255.0).round().clamp(0.0, 255.0) as u8;
    let g = (color.green * 255.0).round().clamp(0.0, 255.0) as u8;
    let b = (color.blue * 255.0).round().clamp(0.0, 255.0) as u8;
    let a = (color.alpha * 255.0).round().clamp(0.0, 255.0) as u8;
    [r, g, b, a]
}

pub(crate) fn build_segmask_palette(num_plants: usize) -> SegmaskPalette {
    let mut map = HashMap::with_capacity(num_plants.max(1));
    for i in 0..num_plants {
        let color = color_index_to_color(i as i32 + 1);
        let rgba = srgba_to_u8(color);
        let key = rgb_key([rgba[0], rgba[1], rgba[2]]);
        map.insert(key, i);
    }
    map
}

pub(crate) fn extract_plant_top_points(
    rgb: &image::RgbImage,
    palette: &SegmaskPalette,
) -> Vec<(f64, f64)> {
    if palette.is_empty() {
        return Vec::new();
    }
    let (w_u32, h_u32) = rgb.dimensions();
    let w = w_u32 as usize;
    let h = h_u32 as usize;
    if w == 0 || h == 0 {
        return Vec::new();
    }
    let n = palette.len();
    let mut min_y: Vec<Option<usize>> = vec![None; n];
    let mut sum_x: Vec<u64> = vec![0; n];
    let mut count_x: Vec<u32> = vec![0; n];

    for y in 0..h {
        for x in 0..w {
            let p = rgb.get_pixel(x as u32, y as u32).0;
            let key = rgb_key(p);
            let Some(&idx) = palette.get(&key) else { continue };
            if idx >= n {
                continue;
            }
            match min_y[idx] {
                None => {
                    min_y[idx] = Some(y);
                    sum_x[idx] = x as u64;
                    count_x[idx] = 1;
                }
                Some(cur_min) => {
                    if y < cur_min {
                        min_y[idx] = Some(y);
                        sum_x[idx] = x as u64;
                        count_x[idx] = 1;
                    } else if y == cur_min {
                        sum_x[idx] += x as u64;
                        count_x[idx] = count_x[idx].saturating_add(1);
                    }
                }
            }
        }
    }

    let mut points = Vec::new();
    for i in 0..n {
        let Some(y) = min_y[i] else { continue };
        if count_x[i] == 0 {
            continue;
        }
        let x = (sum_x[i] as f64) / (count_x[i] as f64);
        points.push((x, y as f64));
    }
    points
}

pub(crate) fn plant_tops_fit_from_segmask(
    rgb: &image::RgbImage,
    palette: &SegmaskPalette,
    target_line_ab: (f64, f64),
    sine_params: Option<(f64, f64, f64)>,
    normalize: bool,
) -> Option<(f64, Option<f64>)> {
    let points = extract_plant_top_points(rgb, palette);
    if points.is_empty() {
        return None;
    }
    let (a, b) = target_line_ab;
    let (_w_u32, h_u32) = rgb.dimensions();
    let h = h_u32 as usize;
    let mut xs = Vec::with_capacity(points.len());
    let mut ys = Vec::with_capacity(points.len());
    for (x, y) in &points {
        xs.push(*x);
        ys.push(*y);
    }
    if let Some((freq, amp, x_shift)) = sine_params {
        if freq > 0.0 && amp > 0.0 {
            // Keep the target curve deterministic across frames/steps.
            // If you want phase fitting, re-introduce target_sine_best_phase behind a config flag.
            let phase = 0.0;
            let target = target_sine_curve(&xs, a, b, freq, amp, phase, x_shift);
            let mut sum = 0.0;
            let n = xs.len().min(ys.len()).min(target.len());
            if n == 0 {
                return None;
            }
            for i in 0..n {
                let d = ys[i] - target[i];
                sum += d * d;
            }
            let mut mse = sum / (n as f64);
            if normalize {
                let denom = ((h.saturating_sub(1)).max(1) as f64).powi(2);
                mse /= denom.max(1e-12);
            }
            return Some((mse, Some(phase)));
        }
    }
    let mut sum = 0.0;
    for (x, y) in &points {
        let d = *y - (a * *x + b);
        sum += d * d;
    }
    let mut mse = sum / (points.len() as f64);
    if normalize {
        let denom = ((h.saturating_sub(1)).max(1) as f64).powi(2);
        mse /= denom.max(1e-12);
    }
    Some((mse, None))
}

pub(crate) fn target_line_pixels(a: f64, b: f64, w: usize, h: usize) -> Vec<f64> {
    let mut out: Vec<f64> = Vec::with_capacity(w);
    if w == 0 || h == 0 {
        return out;
    }
    let max_y = (h.saturating_sub(1)) as f64;
    for i in 0..w {
        let x = i as f64;
        let y = (a * x + b).clamp(0.0, max_y);
        out.push(y);
    }
    out
}
