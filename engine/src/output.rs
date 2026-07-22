use crate::prelude::*;


pub(crate) fn strip_fisheye_suffix_png(path: &str) -> String {
    // If a caller passes `*_fisheye.png` as the output path, treat it as base `*.png`.
    if let Some(stem) = path.strip_suffix(".png") {
        if let Some(stem2) = stem.strip_suffix("_fisheye") {
            return format!("{stem2}.png");
        }
    }
    path.to_string()
}

pub(crate) fn derive_fisheye_path(base: &str) -> String {
    // Base is typically `*.png`. We produce `*_fisheye.png` (idempotent).
    if let Some(stem) = base.strip_suffix(".png") {
        if stem.ends_with("_fisheye") {
            format!("{stem}.png")
        } else {
            format!("{stem}_fisheye.png")
        }
    } else if base.ends_with("_fisheye") {
        format!("{base}.png")
    } else {
        format!("{base}_fisheye.png")
    }
}

pub(crate) fn derive_panorama_path(base: &str) -> String {
    if let Some(stripped) = base.strip_suffix(".png") {
        format!("{stripped}_pano.png")
    } else {
        format!("{base}_pano.png")
    }
}

pub(crate) fn derive_face_view_path(base: &str, face: &str) -> String {
    let f = face.trim();
    if f.is_empty() {
        return base.to_string();
    }
    if let Some(stripped) = base.strip_suffix(".png") {
        format!("{stripped}_{f}.png")
    } else {
        format!("{base}_{f}.png")
    }
}

pub(crate) fn find_named_camera_image_target(
    face_camera_query: &Query<(&Name, &Camera)>,
    camera_name: &str,
) -> Option<Handle<Image>> {
    for (name, cam) in face_camera_query.iter() {
        if name.as_str() != camera_name {
            continue;
        }
        if let RenderTarget::Image(img_target) = &cam.target {
            return Some(img_target.handle.clone());
        }
        return None;
    }
    None
}

pub(crate) fn derive_metrics_path(png_path: &Path) -> PathBuf {
    let parent = png_path.parent().unwrap_or_else(|| Path::new("."));
    let stem_raw = png_path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("output");
    // If metrics are derived from a fisheye filename like `*_fisheye.png`,
    // keep the metrics file stable as `*_metrics.json`.
    let stem = stem_raw.strip_suffix("_fisheye").unwrap_or(stem_raw);
    parent.join(format!("{stem}_metrics.json"))
}

pub(crate) fn step_aggregated_metrics_path(_step_idx: usize) -> PathBuf {
    PathBuf::from("aggregated_metrics.json")
}


pub(crate) fn merge_json_object_in_place(dst: &mut serde_json::Value, patch: serde_json::Value) {
    let serde_json::Value::Object(dst_map) = dst else { return; };
    let serde_json::Value::Object(patch_map) = patch else { return; };
    for (k, v) in patch_map {
        dst_map.insert(k, v);
    }
}

pub(crate) fn write_metrics_json_merge(metrics_path: &Path, patch: serde_json::Value) {
    if let Some(parent) = metrics_path.parent() {
        let _ = fs::create_dir_all(parent);
    }

    let mut base = match fs::read_to_string(metrics_path) {
        Ok(s) => serde_json::from_str::<serde_json::Value>(&s).unwrap_or_else(|_| serde_json::json!({})),
        Err(_) => serde_json::json!({}),
    };
    if !base.is_object() {
        base = serde_json::json!({});
    }

    merge_json_object_in_place(&mut base, patch);
    if let Ok(bytes) = serde_json::to_vec_pretty(&base) {
        match fs::write(metrics_path, bytes) {
            Err(e) => error!("Cannot save metrics, IO error: {e}"),
            Ok(_) => {}
        }
    }
}



pub(crate) fn save_view_positions_overlay_to_disk(
    out_path: impl AsRef<Path>,
    cams_xz: Vec<(f64, f64, f64, f64)>,
    garden_size: f64,
) -> impl FnMut(Trigger<ScreenshotCaptured>) {
    let out_path = out_path.as_ref().to_owned();
    move |trigger| {
        let img = trigger.event().0.clone();
        let dyn_img = match img.try_into_dynamic() {
            Ok(d) => d,
            Err(_) => return,
        };
        let mut rgb = dyn_img.to_rgb8();
        let (w, h) = rgb.dimensions();
        if w == 0 || h == 0 {
            return;
        }

        // Same mapping as `save_view_position_overlay_to_disk` (world x,z -> pixels in top-down view).
        let g = garden_size.max(1e-6);
        let red = [255u8, 0u8, 0u8];
        let dir_color = [255u8, 64u8, 0u8];

        // Draw all view markers with indices.
        // Use slightly smaller markers than the single-view cross to keep things readable.
        let size = 10;
        let thick = 2;
        let text_scale = 2;
        let text_color = [255u8, 255u8, 255u8];
        let text_shadow = [0u8, 0u8, 0u8];
        for (idx, (cam_x, cam_z, look_x, look_z)) in cams_xz.iter().enumerate() {
            let u = 0.5 - (cam_x / g);
            let v = 0.5 - (cam_z / g);
            let px = ((u * ((w - 1) as f64)).round() as i32).clamp(0, (w - 1) as i32);
            let py = ((v * ((h - 1) as f64)).round() as i32).clamp(0, (h - 1) as i32);
            draw_line(&mut rgb, px - size, py, px + size, py, red, thick);
            draw_line(&mut rgb, px, py - size, px, py + size, red, thick);
            draw_thick_point(&mut rgb, px, py, red, thick + 1);

            let label = format!("{}", idx);
            let text_x = (px + size + 4).clamp(0, (w - 1) as i32);
            let text_y = (py - (7 * text_scale) / 2).clamp(0, (h - 1) as i32);
            draw_text_5x7(&mut rgb, text_x + 1, text_y + 1, &label, text_shadow, text_scale);
            draw_text_5x7(&mut rgb, text_x, text_y, &label, text_color, text_scale);

            // Draw look direction as a short arrow.
            let lu = 0.5 - (look_x / g);
            let lv = 0.5 - (look_z / g);
            let lpx = ((lu * ((w - 1) as f64)).round() as i32).clamp(0, (w - 1) as i32);
            let lpy = ((lv * ((h - 1) as f64)).round() as i32).clamp(0, (h - 1) as i32);
            let mut dx = (lpx - px) as f32;
            let mut dy = (lpy - py) as f32;
            let len = (dx * dx + dy * dy).sqrt().max(1.0);
            dx /= len;
            dy /= len;
            let arrow_len = 64.0;
            let ax = (px as f32 + dx * arrow_len).round() as i32;
            let ay = (py as f32 + dy * arrow_len).round() as i32;
            draw_line(&mut rgb, px, py, ax, ay, dir_color, thick);
            let head_len = 6.0;
            let sin = 0.5;
            let cos = 0.8660254;
            let hx1 = (ax as f32 - (dx * cos - dy * sin) * head_len).round() as i32;
            let hy1 = (ay as f32 - (dy * cos + dx * sin) * head_len).round() as i32;
            let hx2 = (ax as f32 - (dx * cos + dy * sin) * head_len).round() as i32;
            let hy2 = (ay as f32 - (dy * cos - dx * sin) * head_len).round() as i32;
            draw_line(&mut rgb, ax, ay, hx1, hy1, dir_color, thick);
            draw_line(&mut rgb, ax, ay, hx2, hy2, dir_color, thick);
        }

        if let Some(parent) = out_path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            if let Ok(format) = image::ImageFormat::from_path(&out_path) {
                let _ = rgb.save_with_format(&out_path, format);
            } else {
                let _ = rgb.save(&out_path);
            }
        }
    }
}

pub(crate) fn save_svf_metrics_to_disk(
    png_path: impl AsRef<Path>,
    metrics_cfg: MetricsConfig,
) -> impl FnMut(Trigger<ScreenshotCaptured>) {
    let png_path = png_path.as_ref().to_owned();
    move |trigger| {
        let img = trigger.event().0.clone();
        let dyn_img = match img.try_into_dynamic() {
            Ok(d) => d,
            Err(_e) => {
                // Best-effort: if the format isn't convertible, just skip metrics.
                return;
            }
        };

        // Match Bevy's `save_to_disk`: convert to 8-bit RGB (discard alpha).
        let rgb = dyn_img.to_rgb8();
        let (w, h) = rgb.dimensions();
        let (svf, sky_px, valid_px, radius_px) =
            compute_svf_from_rgb8(&rgb, metrics_cfg.svf_black_tolerance);

        let metrics_path = derive_metrics_path(&png_path);
        if let Some(parent) = metrics_path.parent() {
            let _ = fs::create_dir_all(parent);
        }

        let doc = serde_json::json!({
            "svf": svf,
            "svf_sky_pixels": sky_px,
            "svf_valid_pixels": valid_px,
            "black_tolerance": metrics_cfg.svf_black_tolerance,
            "width": w,
            "height": h,
            "circle_radius_px": radius_px,
            "source_png": png_path.to_string_lossy(),
            "metric_params": {
                "svf_black_tolerance": metrics_cfg.svf_black_tolerance,
                "skyline_black_tolerance": metrics_cfg.skyline_black_tolerance,
                "flat_scale_px": metrics_cfg.flat_scale_px,
                "flat_w1": metrics_cfg.flat_w1,
                "flat_w2": metrics_cfg.flat_w2,
                "flat_w3": metrics_cfg.flat_w3,
            }
        });

        write_metrics_json_merge(&metrics_path, doc);
    }
}
