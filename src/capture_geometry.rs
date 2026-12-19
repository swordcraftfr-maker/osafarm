//! Geometry calibrated to the French game UI in a 1280 × 720 **client**
//! capture (no window chrome), not the size of the desktop or OsaFarm window.
//! A reference x length is a fraction of 1280; a y length of 720.

const REF_W: usize = 1280;
const REF_H: usize = 720;

pub const FARM_FRAME_MIN: [usize; 2] = [320, 240];
pub const PANEL_FRAME_MIN: [usize; 2] = [160, 240];
pub const GROUP_W: [usize; 2] = [65, 360];
pub const GROUP_H_OVER_W: [usize; 2] = [55, 400]; // percent in reference geometry
// Incarnam screenshots contain 38–42 px bodies at a ~2560 px client width.
pub const MONSTER_W: [usize; 2] = [18, 72];
pub const MONSTER_H_OVER_W: [usize; 2] = [85, 145];
pub const COMPONENT_FILL_PERCENT: usize = 55;
pub const GROUP_INSET_W: usize = 2;
pub const GROUP_INSET_DIVISOR: usize = 20;
pub const GROUP_LINE_H_OVER_W: f64 = 0.20;
pub const GROUP_XP_H_OVER_W: f64 = 0.185;
pub const VICTORY_RIBBON_W: [usize; 7] = [120, 160, 200, 240, 300, 360, 420];
pub const VICTORY_CENTER_STEP_W: usize = 8;
pub const VICTORY_SAMPLE_STEP: [usize; 2] = [4, 4];
pub const LOADING_SAMPLE_STEP: [usize; 2] = [8, 8];
pub const PANEL_MIN: [usize; 2] = [140, 220];
pub const PANEL_TITLE_OFFSET_H: usize = 4;
pub const PANEL_TITLE_BAND_H: usize = 8;
pub const PANEL_EDGE_RADIUS: [usize; 2] = [12, 12];
pub const PANEL_EDGE_STEP: [usize; 2] = [4, 4];
pub const PANEL_EDGE_PROBE: [usize; 2] = [2, 2];
pub const PANEL_JUMP_TOLERANCE: [usize; 2] = [24, 24];
pub const PANEL_POSITION_DEADBAND: [usize; 2] = [2, 2];
pub const PANEL_SIZE_DEADBAND: [usize; 2] = [8, 8];
pub const PANEL_GROWTH_W: usize = 8;
pub const PANEL_OCR_CROP_MIN: [usize; 2] = [2, 2];
pub const SPELL_RECT_MIN: [usize; 2] = [120, 20];
pub const TILE_W: [usize; 2] = [36, 225];

pub fn x(w: usize, reference: usize) -> usize {
    (w as u128 * reference as u128 / REF_W as u128) as usize
}

pub fn y(h: usize, reference: usize) -> usize {
    (h as u128 * reference as u128 / REF_H as u128) as usize
}

pub fn reference_x(w: usize, pixels: usize) -> f64 {
    pixels as f64 * REF_W as f64 / w as f64
}

pub fn reference_y(h: usize, pixels: usize) -> f64 {
    pixels as f64 * REF_H as f64 / h as f64
}

pub fn in_width_range(w: usize, pixels: usize, [lo, hi]: [usize; 2]) -> bool {
    let scaled = pixels as u128 * REF_W as u128;
    (lo as u128 * w as u128..=hi as u128 * w as u128).contains(&scaled)
}

pub fn in_height_range(bw: usize, bh: usize, [lo, hi]: [usize; 2]) -> bool {
    // Height over width is scale-free: the UI grows uniformly on both axes, so
    // the ratio needs no reference normalization. Mixing the capture's width
    // and height (a 1500 x 1400 client is not 16:9) rejected every component
    // and the monsters disappeared.
    let low = lo as u128 * bw as u128 / 100;
    let high = hi as u128 * bw as u128 / 100;
    (low..=high).contains(&(bh as u128))
}

pub fn height_from_width([w, h]: [usize; 2], bw: usize, ratio: f64) -> usize {
    (reference_x(w, bw) * ratio / reference_y(h, 1)).round() as usize
}

pub fn y_from_x([w, h]: [usize; 2], bw: usize, divisor: usize) -> usize {
    (bw as u128 * REF_W as u128 * h as u128 / (divisor as u128 * w as u128 * REF_H as u128))
        as usize
}

pub fn center_distance_key([w, h]: [usize; 2], cx: usize, cy: usize) -> u128 {
    // Squared distance in reference coordinates, with the shared denominator
    // omitted so equal distances still compare exactly.
    let dx = cx.abs_diff(w / 2) as u128 * REF_W as u128 * h as u128;
    let dy = cy.abs_diff(h / 2) as u128 * REF_H as u128 * w as u128;
    dx * dx + dy * dy
}

pub fn usable_frame([w, h]: [usize; 2], [min_w, min_h]: [usize; 2]) -> bool {
    // A frame cannot use a fraction of itself as its own minimum. At the
    // scale of the longer normalized axis, require enough of the other axis.
    // Raster requirements (nonempty samples) are checked by the callers.
    w > 0
        && h > 0
        && w as u128 * REF_H as u128 >= h as u128 * min_w as u128
        && h as u128 * REF_W as u128 >= w as u128 * min_h as u128
}

#[cfg(test)]
pub const TEST_SIZES: [[usize; 2]; 3] = [[1280, 720], [1500, 1400], [2560, 1440]];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reference_component_limits_preserve_rounding() {
        for (width, aspect, legacy_width, lo, hi) in [
            (GROUP_W, GROUP_H_OVER_W, 65..=360, 55, 400),
            (MONSTER_W, MONSTER_H_OVER_W, 18..=72, 85, 145),
        ] {
            for bw in (2..=420).step_by(2) {
                assert_eq!(in_width_range(1280, bw, width), legacy_width.contains(&bw));
                for bh in (2..=720).step_by(2) {
                    assert_eq!(
                        in_height_range(bw, bh, aspect),
                        (bw * lo / 100..=bw * hi / 100).contains(&bh)
                    );
                }
            }
        }
    }

    #[test]
    fn minimum_frame_span_is_relative_to_the_other_axis() {
        for [w, h] in TEST_SIZES {
            for min in [FARM_FRAME_MIN, PANEL_FRAME_MIN] {
                assert!(usable_frame([w, h], min));
                assert!(!usable_frame([h * min[0] / 720 - 1, h], min));
                assert!(!usable_frame([w, w * min[1] / 1280 - 1], min));
            }
        }
        assert!(usable_frame([720, 405], FARM_FRAME_MIN)); // small but well-proportioned
    }
}
