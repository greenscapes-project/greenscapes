use crate::prelude::*;


pub(crate) fn clamp_i32(v: i32, lo: i32, hi: i32) -> i32 {
    if v < lo {
        lo
    } else if v > hi {
        hi
    } else {
        v
    }
}

pub(crate) fn draw_thick_point(img: &mut image::RgbImage, x: i32, y: i32, color: [u8; 3], thickness: i32) {
    let (w, h) = img.dimensions();
    let w = w as i32;
    let h = h as i32;
    let t = thickness.max(1);
    let r = t / 2;
    for dy in -r..=r {
        for dx in -r..=r {
            let xx = x + dx;
            let yy = y + dy;
            if xx >= 0 && xx < w && yy >= 0 && yy < h {
                img.put_pixel(xx as u32, yy as u32, image::Rgb(color));
            }
        }
    }
}

pub(crate) fn draw_line(img: &mut image::RgbImage, x0: i32, y0: i32, x1: i32, y1: i32, color: [u8; 3], thickness: i32) {
    // Bresenham
    let mut x0 = x0;
    let mut y0 = y0;
    let dx = (x1 - x0).abs();
    let sx = if x0 < x1 { 1 } else { -1 };
    let dy = -(y1 - y0).abs();
    let sy = if y0 < y1 { 1 } else { -1 };
    let mut err = dx + dy;
    loop {
        draw_thick_point(img, x0, y0, color, thickness);
        if x0 == x1 && y0 == y1 {
            break;
        }
        let e2 = 2 * err;
        if e2 >= dy {
            err += dy;
            x0 += sx;
        }
        if e2 <= dx {
            err += dx;
            y0 += sy;
        }
    }
}

pub(crate) fn draw_polyline_y(img: &mut image::RgbImage, y: &[f64], color: [u8; 3], thickness: i32) {
    let (w, h) = img.dimensions();
    let w = w as usize;
    let h_i32 = h as i32;
    let n = y.len().min(w);
    if n < 2 {
        return;
    }
    let mut prev_y = clamp_i32(y[0].round() as i32, 0, h_i32 - 1);
    for i in 1..n {
        let yy = clamp_i32(y[i].round() as i32, 0, h_i32 - 1);
        draw_line(img, (i - 1) as i32, prev_y, i as i32, yy, color, thickness);
        prev_y = yy;
    }
}

pub(crate) fn draw_rect(img: &mut image::RgbImage, x0: i32, y0: i32, x1: i32, y1: i32, color: [u8; 3], fill: bool) {
    let (w, h) = img.dimensions();
    let w = w as i32;
    let h = h as i32;
    let x0 = clamp_i32(x0, 0, w - 1);
    let x1 = clamp_i32(x1, 0, w - 1);
    let y0 = clamp_i32(y0, 0, h - 1);
    let y1 = clamp_i32(y1, 0, h - 1);
    let (xa, xb) = if x0 <= x1 { (x0, x1) } else { (x1, x0) };
    let (ya, yb) = if y0 <= y1 { (y0, y1) } else { (y1, y0) };

    if fill {
        for yy in ya..=yb {
            for xx in xa..=xb {
                img.put_pixel(xx as u32, yy as u32, image::Rgb(color));
            }
        }
    } else {
        for xx in xa..=xb {
            img.put_pixel(xx as u32, ya as u32, image::Rgb(color));
            img.put_pixel(xx as u32, yb as u32, image::Rgb(color));
        }
        for yy in ya..=yb {
            img.put_pixel(xa as u32, yy as u32, image::Rgb(color));
            img.put_pixel(xb as u32, yy as u32, image::Rgb(color));
        }
    }
}

pub(crate) fn glyph_5x7(c: char) -> [u8; 7] {
    // Each row uses 5 bits (MSB..LSB). Only minimal set needed for legend.
    match c {
        'A' => [0b01110, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001],
        'D' => [0b11110, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b11110],
        'E' => [0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b11111],
        'F' => [0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b10000],
        'G' => [0b01110, 0b10001, 0b10000, 0b10111, 0b10001, 0b10001, 0b01110],
        'I' => [0b11111, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b11111],
        'K' => [0b10001, 0b10010, 0b10100, 0b11000, 0b10100, 0b10010, 0b10001],
        'L' => [0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b11111],
        'N' => [0b10001, 0b11001, 0b10101, 0b10011, 0b10001, 0b10001, 0b10001],
        'P' => [0b11110, 0b10001, 0b10001, 0b11110, 0b10000, 0b10000, 0b10000],
        'R' => [0b11110, 0b10001, 0b10001, 0b11110, 0b10100, 0b10010, 0b10001],
        'S' => [0b01111, 0b10000, 0b10000, 0b01110, 0b00001, 0b00001, 0b11110],
        'T' => [0b11111, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100],
        'Y' => [0b10001, 0b10001, 0b01010, 0b00100, 0b00100, 0b00100, 0b00100],
        '0' => [0b01110, 0b10001, 0b10011, 0b10101, 0b11001, 0b10001, 0b01110],
        '1' => [0b00100, 0b01100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110],
        '2' => [0b01110, 0b10001, 0b00001, 0b00010, 0b00100, 0b01000, 0b11111],
        '3' => [0b11110, 0b00001, 0b00001, 0b01110, 0b00001, 0b00001, 0b11110],
        '4' => [0b00010, 0b00110, 0b01010, 0b10010, 0b11111, 0b00010, 0b00010],
        '5' => [0b11111, 0b10000, 0b10000, 0b11110, 0b00001, 0b00001, 0b11110],
        '6' => [0b00110, 0b01000, 0b10000, 0b11110, 0b10001, 0b10001, 0b01110],
        '7' => [0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b01000, 0b01000],
        '8' => [0b01110, 0b10001, 0b10001, 0b01110, 0b10001, 0b10001, 0b01110],
        '9' => [0b01110, 0b10001, 0b10001, 0b01111, 0b00001, 0b00010, 0b11100],
        ' ' => [0, 0, 0, 0, 0, 0, 0],
        _ => [0, 0, 0, 0, 0, 0, 0],
    }
}

pub(crate) fn draw_text_5x7(img: &mut image::RgbImage, x0: i32, y0: i32, text: &str, color: [u8; 3], scale: i32) {
    let (w, h) = img.dimensions();
    let w = w as i32;
    let h = h as i32;
    let scale = scale.max(1);
    let mut x = x0;
    for ch in text.chars() {
        let rows = glyph_5x7(ch);
        for (ry, row) in rows.iter().enumerate() {
            for rx in 0..5 {
                let bit = (row >> (4 - rx)) & 1;
                if bit == 0 {
                    continue;
                }
                for sy in 0..scale {
                    for sx in 0..scale {
                        let xx = x + (rx as i32) * scale + sx;
                        let yy = y0 + (ry as i32) * scale + sy;
                        if xx >= 0 && xx < w && yy >= 0 && yy < h {
                            img.put_pixel(xx as u32, yy as u32, image::Rgb(color));
                        }
                    }
                }
            }
        }
        x += (6 * scale) as i32; // 5px glyph + 1px gap
    }
}

pub(crate) fn add_skyline_overlay_legend(img: &mut image::RgbImage, show_periodic: bool, show_target: bool) {
    // Colors are in RGB (image crate).
    let col_skyline = [255u8, 0u8, 255u8]; // magenta
    let col_fit = [255u8, 255u8, 0u8]; // yellow
    let col_per = [0u8, 255u8, 255u8]; // cyan
    let col_target = [0u8, 255u8, 0u8]; // green
    let white = [255u8, 255u8, 255u8];
    let black = [0u8, 0u8, 0u8];

    let pad = 6;
    let line_len = 22;
    let line_gap = 14;
    let x0 = 10;
    let y0 = 10;
    let rows = 2 + if show_periodic { 1 } else { 0 } + if show_target { 1 } else { 0 };
    let box_w = 140;
    let box_h = pad + rows * line_gap + pad;

    draw_rect(img, x0, y0, x0 + box_w, y0 + box_h, black, true);
    draw_rect(img, x0, y0, x0 + box_w, y0 + box_h, white, false);

    let text_scale = 1;

    // Row 1: SKYLINE
    let y1 = y0 + pad + 3;
    draw_line(img, x0 + pad, y1 + 4, x0 + pad + line_len, y1 + 4, col_skyline, 2);
    draw_text_5x7(img, x0 + pad + line_len + 8, y1, "SKYLINE", white, text_scale);

    // Row 2: FIT
    let y2 = y1 + line_gap;
    draw_line(img, x0 + pad, y2 + 4, x0 + pad + line_len, y2 + 4, col_fit, 2);
    draw_text_5x7(img, x0 + pad + line_len + 8, y2, "FIT", white, text_scale);

    // Optional rows: PER and TARGET
    let mut yy = y2;
    if show_periodic {
        yy += line_gap;
        draw_line(img, x0 + pad, yy + 4, x0 + pad + line_len, yy + 4, col_per, 2);
        draw_text_5x7(img, x0 + pad + line_len + 8, yy, "PER", white, text_scale);
    }
    if show_target {
        yy += line_gap;
        draw_line(img, x0 + pad, yy + 4, x0 + pad + line_len, yy + 4, col_target, 2);
        draw_text_5x7(img, x0 + pad + line_len + 8, yy, "TARGET", white, text_scale);
    }
}

pub(crate) fn save_skyline_metrics_to_disk(
    metrics_base_png: impl AsRef<Path>,
    metrics_cfg: MetricsConfig,
    _plant_palette: Option<SegmaskPalette>,
) -> impl FnMut(Trigger<ScreenshotCaptured>) {
    let base_png = metrics_base_png.as_ref().to_owned();
    move |trigger| {
        let img = trigger.event().0.clone();
        let dyn_img = match img.try_into_dynamic() {
            Ok(d) => d,
            Err(_) => return,
        };
        let rgb = dyn_img.to_rgb8();
        let (w_u32, h_u32) = rgb.dimensions();
        let w = w_u32 as usize;
        let h = h_u32 as usize;
        if w == 0 || h == 0 {
            return;
        }

        let mut sky = vec![false; w * h];
        for y in 0..h {
            for x in 0..w {
                let p = rgb.get_pixel(x as u32, y as u32).0;
                let tol = metrics_cfg.skyline_black_tolerance;
                let is_sky = p[0] <= tol && p[1] <= tol && p[2] <= tol;
                sky[y * w + x] = is_sky;
            }
        }
        let keep = compute_top_connected_sky_mask(&sky, w, h);
        let y_profile = match extract_skyline_profile_from_sky_mask(&keep, w, h) {
            Some(v) => v,
            None => return,
        };
        let x_profile: Vec<f64> = (0..w).map(|i| i as f64).collect();

        let (fit, _phase) = match compute_skyline_fit_metric(
            &metrics_cfg,
            &x_profile,
            &y_profile,
            w,
            h,
            None,
            None,
        ) {
            Some(v) => v,
            None => return,
        };


        // Also write an overlay visualization next to the pano: *_pano_overlay.png.
        // Base is derived from fisheye metrics path, e.g. step_00001_fisheye.png -> step_00001.png -> step_00001_pano.png.
        let base_s = base_png.to_string_lossy().to_string();
        let base_norm = strip_fisheye_suffix_png(&base_s);
        let pano_path_s = derive_panorama_path(&base_norm);
        let overlay_path_s = if let Some(stem) = pano_path_s.strip_suffix(".png") {
            format!("{stem}_overlay.png")
        } else {
            format!("{pano_path_s}_overlay.png")
        };
        let overlay_path = PathBuf::from(overlay_path_s);

        let (trend_a, trend_b) = match linear_fit_xy(&x_profile, &y_profile) {
            Some(v) => v,
            None => return,
        };
        let trend_y: Vec<f64> = x_profile.iter().map(|&xx| trend_a * xx + trend_b).collect();
        let mut overlay = rgb.clone();
        // Draw fit curves first, then skyline on top.
        draw_polyline_y(&mut overlay, &trend_y, [255u8, 255u8, 0u8], 2);
        let target = None::<Vec<f64>>;
        draw_polyline_y(&mut overlay, &y_profile, [255u8, 0u8, 255u8], 2);
        add_skyline_overlay_legend(&mut overlay, false, target.is_some());

        if let Some(parent) = overlay_path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            let _ = overlay.save(&overlay_path);
        }

        let metrics_path = derive_metrics_path(&base_png);
        let mut patch = serde_json::json!({
            "fit": fit,
            "skyline_fit_mode": metrics_cfg.skyline_fit_mode,
            "skyline_black_tolerance": metrics_cfg.skyline_black_tolerance,
            "panorama_width": w_u32,
            "panorama_height": h_u32,
        });
        if metrics_cfg.skyline_fit_mode.trim().to_lowercase() != "auto_fit" {
            if let Some(obj) = patch.as_object_mut() {
                obj.insert(
                    "skyline_fit_mse_normalize".to_string(),
                    serde_json::Value::from(metrics_cfg.skyline_fit_mse_normalize),
                );
            }
        }
        write_metrics_json_merge(&metrics_path, patch);
    }
}


pub(crate) fn save_skyline_metrics_and_overlay_to_disk_with_target_line(
    png_path: impl AsRef<Path>,
    overlay_path: impl AsRef<Path>,
    metrics_cfg: MetricsConfig,
    target_line_ab: Option<(f64, f64)>,
    sine_params: Option<(f64, f64, f64)>,
    plant_palette: Option<SegmaskPalette>,
) -> impl FnMut(Trigger<ScreenshotCaptured>) {
    let png_path = png_path.as_ref().to_owned();
    let overlay_path = overlay_path.as_ref().to_owned();
    move |trigger| {
        let img = trigger.event().0.clone();
        let dyn_img = match img.try_into_dynamic() {
            Ok(d) => d,
            Err(_) => return,
        };
        let rgb = dyn_img.to_rgb8();
        let (w_u32, h_u32) = rgb.dimensions();
        let w = w_u32 as usize;
        let h = h_u32 as usize;
        if w == 0 || h == 0 {
            return;
        }

        let mut sky = vec![false; w * h];
        for y in 0..h {
            for x in 0..w {
                let p = rgb.get_pixel(x as u32, y as u32).0;
                let tol = metrics_cfg.skyline_black_tolerance;
                sky[y * w + x] = p[0] <= tol && p[1] <= tol && p[2] <= tol;
            }
        }
        let keep = compute_top_connected_sky_mask(&sky, w, h);
        let y_profile = match extract_skyline_profile_from_sky_mask(&keep, w, h) {
            Some(v) => v,
            None => return,
        };
        let x_profile: Vec<f64> = (0..w).map(|i| i as f64).collect();

        let fit_mode = metrics_cfg.skyline_fit_mode.trim().to_lowercase();
        let (sine_freq, sine_amp, sine_x_shift) = resolve_sine_params(&metrics_cfg, sine_params);
        let sine_active = sine_freq > 0.0 && sine_amp > 0.0;
        let mut target_phase: Option<f64> = None;
        let fit = if fit_mode == "plant_tops_mse" {
            if let (Some(ref palette), Some(ab)) = (plant_palette.as_ref(), target_line_ab) {
                if let Some((fit, phase)) = plant_tops_fit_from_segmask(
                    &rgb,
                    palette,
                    ab,
                    Some((sine_freq, sine_amp, sine_x_shift)),
                    metrics_cfg.skyline_fit_mse_normalize,
                ) {
                    target_phase = phase;
                    fit
                } else {
                    let (fallback, phase) = match compute_skyline_fit_metric(
                        &metrics_cfg,
                        &x_profile,
                        &y_profile,
                        w,
                        h,
                        target_line_ab,
                        Some((sine_freq, sine_amp, sine_x_shift)),
                    ) {
                        Some(v) => v,
                        None => return,
                    };
                    target_phase = phase;
                    fallback
                }
            } else {
                let (fallback, phase) = match compute_skyline_fit_metric(
                    &metrics_cfg,
                    &x_profile,
                    &y_profile,
                    w,
                    h,
                    target_line_ab,
                    Some((sine_freq, sine_amp, sine_x_shift)),
                ) {
                    Some(v) => v,
                    None => return,
                };
                target_phase = phase;
                fallback
            }
        } else {
            let (fit, phase) = match compute_skyline_fit_metric(
                &metrics_cfg,
                &x_profile,
                &y_profile,
                w,
                h,
                target_line_ab,
                Some((sine_freq, sine_amp, sine_x_shift)),
            ) {
                Some(v) => v,
                None => return,
            };
            target_phase = phase;
            fit
        };

        let (a, b) = match linear_fit_xy(&x_profile, &y_profile) {
            Some(v) => v,
            None => return,
        };

        // Overlay rendering
        let mode = fit_mode.as_str();
        let (trend_a, trend_b) = if mode == "plant_tops_mse" {
            if let Some(ref palette) = plant_palette {
                let pts = extract_plant_top_points(&rgb, palette);
                if pts.len() >= 2 {
                    let xs: Vec<f64> = pts.iter().map(|(x, _)| *x).collect();
                    let ys: Vec<f64> = pts.iter().map(|(_, y)| *y).collect();
                    linear_fit_xy(&xs, &ys).unwrap_or((a, b))
                } else {
                    (a, b)
                }
            } else {
                (a, b)
            }
        } else {
            (a, b)
        };
        let trend_y: Vec<f64> = x_profile.iter().map(|&xx| trend_a * xx + trend_b).collect();

        let mut overlay = rgb.clone();
        draw_polyline_y(&mut overlay, &trend_y, [255u8, 255u8, 0u8], 2);
        let target = if let Some((a_tgt, b_tgt)) = target_line_ab {
            if sine_active {
                // Important: use the same phase that was used to compute the metric (if available),
                // otherwise fall back to phase=0 for visualization.
                let phase = target_phase.unwrap_or(0.0);
                Some(target_sine_curve(
                    &x_profile,
                    a_tgt,
                    b_tgt,
                    sine_freq,
                    sine_amp,
                    phase,
                    sine_x_shift,
                ))
            } else if mode == "target_line_mse" || mode == "plant_tops_mse" {
                Some(target_line_pixels(a_tgt, b_tgt, w, h))
            } else {
                None
            }
        } else {
            None
        };
        if let Some(ref tgt_y) = target {
            draw_polyline_y(&mut overlay, tgt_y, [0u8, 255u8, 0u8], 2);
        }
        draw_polyline_y(&mut overlay, &y_profile, [255u8, 0u8, 255u8], 2);
        add_skyline_overlay_legend(&mut overlay, false, target.is_some());

        if let Some(parent) = overlay_path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            let _ = overlay.save(&overlay_path);
        }

        // Write metrics JSON associated with the view png.
        let metrics_path = derive_metrics_path(&png_path);
        let mut patch = serde_json::json!({
            "fit": fit,
            "skyline_fit_mode": metrics_cfg.skyline_fit_mode,
            "skyline_black_tolerance": metrics_cfg.skyline_black_tolerance,
            "width": w_u32,
            "height": h_u32,
            "source_png": png_path.to_string_lossy(),
            "overlay_png": overlay_path.to_string_lossy(),
        });
        if mode == "target_line_mse" || mode == "plant_tops_mse" {
            if let Some(obj) = patch.as_object_mut() {
                obj.insert(
                    "skyline_fit_mse_normalize".to_string(),
                    serde_json::Value::from(metrics_cfg.skyline_fit_mse_normalize),
                );
                if let Some((a, b)) = target_line_ab {
                    obj.insert("skyline_fit_target_line_a".to_string(), serde_json::Value::from(a));
                    obj.insert("skyline_fit_target_line_b".to_string(), serde_json::Value::from(b));
                }
                obj.insert("skyline_fit_target_line_mse".to_string(), serde_json::Value::from(fit));
            }
        }
        if sine_active {
            if let Some(obj) = patch.as_object_mut() {
                obj.insert(
                    "skyline_fit_target_sine_frequency".to_string(),
                    serde_json::Value::from(sine_freq),
                );
                obj.insert(
                    "skyline_fit_target_sine_amplitude".to_string(),
                    serde_json::Value::from(sine_amp),
                );
                if let Some(phase) = target_phase {
                    obj.insert("skyline_fit_target_sine_phase".to_string(), serde_json::Value::from(phase));
                }
            }
        }
        write_metrics_json_merge(&metrics_path, patch);
    }
}
