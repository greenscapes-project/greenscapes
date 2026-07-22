use crate::prelude::*;


pub(crate) fn compute_svf_from_rgb8(img: &image::RgbImage, black_tolerance: u8) -> (f64, u64, u64, f64) {
    let (w, h) = img.dimensions();
    let cx = w as f64 / 2.0;
    let cy = h as f64 / 2.0;
    let radius = (w.min(h) as f64) / 2.0;
    let r2 = radius * radius;

    let mut sky: u64 = 0;
    let mut valid: u64 = 0;
    for y in 0..h {
        for x in 0..w {
            let dx = (x as f64 + 0.5) - cx;
            let dy = (y as f64 + 0.5) - cy;
            if dx * dx + dy * dy <= r2 {
                valid += 1;
                let p = img.get_pixel(x, y).0;
                if p[0] <= black_tolerance && p[1] <= black_tolerance && p[2] <= black_tolerance {
                    sky += 1;
                }
            }
        }
    }

    let svf = if valid > 0 { sky as f64 / valid as f64 } else { 0.0 };
    (svf, sky, valid, radius)
}
