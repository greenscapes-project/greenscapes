use crate::prelude::*;


pub(crate) fn point_in_polygon_zx(x: f32, z: f32, polygon_zx: &[(f32, f32)]) -> bool {
    // polygon points are stored as (z, x) pairs.
    let mut inside = false;
    let n = polygon_zx.len();
    if n < 3 {
        return false;
    }
    for j in 0..n {
        let (pz1, px1) = polygon_zx[j];
        let (pz2, px2) = polygon_zx[(j + 1) % n];
        if ((pz1 > z) != (pz2 > z)) && (x < (px2 - px1) * (z - pz1) / (pz2 - pz1) + px1) {
            inside = !inside;
        }
    }
    inside
}
