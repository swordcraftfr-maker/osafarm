//! Recover shaded, back-facing and partially occluded bodies in a group.
//! Match relative luminance across the rim instead of absolute RGB values.
use eframe::egui::ColorImage;

#[derive(Clone, Copy, Debug)]
pub(super) struct Body {
    pub x: usize,
    pub y: usize,
    pub r: usize,
    score: i32,
}

impl Body {
    fn adjacent(self, b: Self) -> bool {
        let d = self.r + b.r;
        if self.r.abs_diff(b.r) * 5 > d {
            return false;
        }
        let dx = self.x.abs_diff(b.x) * 100 / d;
        let dy = self.y.abs_diff(b.y) * 100 / d;
        ((120..=182).contains(&dx) && (53..=97).contains(&dy))
            || (dx <= 20 && (120..=182).contains(&dy))
    }
}

const RING: [(isize, isize); 16] = [
    (100, 0),
    (92, 38),
    (71, 71),
    (38, 92),
    (0, 100),
    (-38, 92),
    (-71, 71),
    (-92, 38),
    (-100, 0),
    (-92, -38),
    (-71, -71),
    (-38, -92),
    (0, -100),
    (38, -92),
    (71, -71),
    (92, -38),
];

pub(super) fn find(image: &ColorImage) -> Vec<Body> {
    let [w, h] = image.size;
    if w < 160 || h < 100 || w.checked_mul(h) != Some(image.pixels.len()) {
        return Vec::new();
    }
    let light: Vec<_> = image
        .pixels
        .iter()
        .map(|p| ((p.r() as i32 + 2 * p.g() as i32 + p.b() as i32) / 4) as u8)
        .collect();
    let mut hits = Vec::new();
    let mut previous = 0;
    for reference in [9, 10, 11, 12, 13, 14, 16, 18] {
        let r = (reference * w + 640) / 1280;
        if r < 6 || r == previous || r * 3 >= h {
            continue;
        }
        previous = r;
        let margin = r * 5 / 4 + 1;
        let step = (r / 5).max(2);
        let offsets = RING.map(|(dx, dy)| {
            let offset = |factor: isize| {
                let scale = |v: isize| (v * r as isize * factor + v.signum() * 5000) / 10000;
                scale(dx) + scale(dy) * w as isize
            };
            (offset(76), offset(119))
        });
        let crown = w * (r * 3 / 5);
        for y in (margin..h - margin).step_by(step) {
            for x in (margin..w - margin).step_by(step) {
                let i = y * w + x;
                let top = light[i - crown] as i32;
                if !(85..=190).contains(&top) || top - (light[i] as i32) < 20 {
                    continue;
                }
                let color = image.pixels[i];
                let rgb = [color.r(), color.g(), color.b()];
                if rgb.iter().max().unwrap() - rgb.iter().min().unwrap() > 60 {
                    continue;
                }
                let mut support = 0;
                let mut contrast = 0;
                let mut core = 0;
                let mut strength = 0;
                for (j, &(inner, outer)) in offsets.iter().enumerate() {
                    let inside = light[i.wrapping_add_signed(inner)] as i32;
                    let outside = light[i.wrapping_add_signed(outer)] as i32;
                    core += inside;
                    let limit = if inner < -(w as isize) { 174 } else { 134 };
                    support += i32::from((20..=limit).contains(&inside));
                    if outside - inside >= 24 {
                        contrast += 1;
                    }
                    strength += (outside - inside).clamp(0, 85);
                    if j == 7 && contrast < 4 {
                        break;
                    }
                }
                if support < 12 || contrast < 10 || top - core / 16 < 19 {
                    continue;
                }
                let score = strength + contrast * 35 + (top - core / 16) * 3;
                if score < 1120 {
                    continue;
                }
                hits.push(Body { x, y, r, score });
            }
        }
    }
    hits.sort_unstable_by_key(|b| std::cmp::Reverse(b.score));
    let mut peaks: Vec<Body> = Vec::new();
    for b in hits {
        if peaks
            .iter()
            .any(|a| a.x.abs_diff(b.x) < a.r.max(b.r) && a.y.abs_diff(b.y) < a.r.max(b.r))
        {
            continue;
        }
        peaks.push(b);
        if peaks.len() >= 160 {
            break;
        }
    }
    // The rim alone also responds to knots, rocks and dark market stalls.
    // Require a second body on the same isometric lattice and a strong anchor.
    let mut group: Vec<_> = peaks
        .iter()
        .copied()
        .filter(|a| {
            peaks
                .iter()
                .any(|b| a.score.max(b.score) >= 1500 && a.adjacent(*b))
        })
        .collect();
    group.sort_by_key(|b| {
        let p = image.pixels[b.y * w + b.x];
        let clear = p.b() >= p.r() && p.g() < 100 && p.b() < 130;
        (!clear, std::cmp::Reverse(b.score))
    });
    group
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::Color32;
    fn scene(w: usize, centers: &[(usize, usize)], tinted: bool) -> ColorImage {
        let mut image = ColorImage::new([w, w / 2], Color32::from_rgb(212, 194, 88));
        let scale = |v: usize| v * w / 1280;
        let r = scale(12);
        for &(cx, cy) in centers {
            let (x, y) = (scale(cx), scale(cy));
            for j in y - r..=y + r {
                for i in x - r..=x + r {
                    let (dx, dy) = (i.abs_diff(x), j.abs_diff(y));
                    if dx * dx + dy * dy > r * r {
                        continue;
                    }
                    let color = match (tinted, j + r / 4 < y) {
                        (true, true) => (145, 158, 127),
                        (true, false) => (89, 103, 64),
                        (false, true) => (125, 130, 142),
                        (false, false) => (50, 60, 67),
                    };
                    image.pixels[j * w + i] = Color32::from_rgb(color.0, color.1, color.2);
                }
            }
        }
        image
    }

    #[test]
    fn recovers_back_facing_and_tinted_groups_in_upper_left() {
        for w in [1280, 1600, 2048, 2560] {
            for tinted in [true, false] {
                let targets = [(120, 72), (155, 89), (120, 107)];
                let image = scene(w, &targets, tinted);
                let found = super::super::monster_boxes(&image);
                assert_eq!(found.len(), 3, "{w} {tinted}");
                for (x, y) in targets {
                    assert!(found
                        .iter()
                        .any(|b| b.x.abs_diff((x * w / 1280) as i32) <= 5
                            && (b.y + b.height / 2).abs_diff((y * w / 1280) as i32) <= 5));
                }
            }
        }
    }

    #[test]
    fn isolated_and_misaligned_round_decorations_do_not_override_the_hud() {
        for targets in [&[(95, 60)][..], &[(95, 60), (130, 60), (165, 60)]] {
            let image = scene(1280, targets, false);
            assert!(super::super::monster_boxes(&image).is_empty());
        }
    }

    #[test]
    fn both_detectors_merge_the_same_target_once() {
        let image = scene(1280, &[(760, 370), (795, 387)], false);
        assert_eq!(find(&image).len(), 2);
        assert_eq!(super::super::monster_boxes(&image).len(), 2);
    }
}
