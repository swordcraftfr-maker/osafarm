//! Segment the spell overlay by hue. No terrain palette or floor votes.
use super::{
    components_from_mask, geo, grid_neighbors, summon_rejection, valid, Bounds, Color32, ColorImage,
};

#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub enum Detector {
    Tint { hue: i16, tolerance: i16 },
    Terrain,
}

impl Default for Detector {
    fn default() -> Self {
        Self::Tint {
            hue: 230,
            tolerance: 27,
        }
    }
}

// HSV hue for the blue sector. Reject near-grey pixels, where hue is unstable.
// Integer arithmetic avoids per-pixel floating point conversion.
fn hue(c: Color32) -> Option<i16> {
    let (r, g, b) = (i16::from(c.r()), i16::from(c.g()), i16::from(c.b()));
    if b <= r || b <= g {
        return None;
    }
    let chroma = b - r.min(g);
    if chroma < 9 || chroma * 10 < b {
        return None;
    }
    Some(240 + 60 * (r - g) / chroma)
}

impl Detector {
    pub fn sampled(self, pixel: Color32) -> Option<Self> {
        let hue = hue(pixel).filter(|h| (195..=265).contains(h))?;
        let tolerance = match self {
            Self::Tint { tolerance, .. } => tolerance,
            Self::Terrain => 27,
        };
        Some(Self::Tint { hue, tolerance })
    }

    fn accepts(self, c: Color32) -> bool {
        match self {
            Self::Tint { hue: h, tolerance } => hue(c).is_some_and(|v| (v - h).abs() <= tolerance),
            Self::Terrain => super::shaded_blue(c),
        }
    }

    // Subtract pre-existing highlights before extracting connected components.
    // This also separates cells that touch a static blue object in the scene.
    fn keep(self, pixel: Color32, old: Option<Color32>) -> bool {
        self.accepts(pixel) && !old.is_some_and(|c| self.accepts(c))
    }

    pub fn isolated(self, image: &ColorImage, before: Option<&ColorImage>) -> ColorImage {
        let before = before.filter(|b| b.size == image.size && valid(b));
        let mut out = image.clone();
        for (i, p) in out.pixels.iter_mut().enumerate() {
            if !self.keep(*p, before.map(|b| b.pixels[i])) {
                *p = Color32::BLACK;
            }
        }
        out
    }

    pub fn visible(self, image: &ColorImage, before: Option<&ColorImage>) -> bool {
        match self {
            Self::Terrain => super::has_summon_preview(image),
            _ => !self.centers(image, before).is_empty(),
        }
    }

    pub fn centers(self, image: &ColorImage, before: Option<&ColorImage>) -> Vec<(i32, i32)> {
        if self == Self::Terrain {
            return super::summon_preview_centers(image);
        }
        if !valid(image) || before.is_some_and(|b| b.size != image.size || !valid(b)) {
            return Vec::new();
        }
        let mask = image
            .pixels
            .iter()
            .enumerate()
            .map(|(i, &pixel)| self.keep(pixel, before.map(|b| b.pixels[i])))
            .collect();
        let tiles: Vec<_> = components_from_mask(image.size[0], mask)
            .filter(|&tile| {
                summon_rejection(image.size, tile).is_none() && self.filled(image, before, tile)
            })
            .collect();
        let mut eligible: Vec<_> = tiles
            .iter()
            .copied()
            .filter(|&tile| {
                tiles
                    .iter()
                    .copied()
                    .any(|other| grid_neighbors(image.size, tile, other))
            })
            .collect();
        // Keep the normal ranking when the full grid is available. The only
        // clickable component in a corner must still pass filled() above.
        if eligible.is_empty() {
            eligible.extend(
                tiles
                    .into_iter()
                    .filter(|&t| self.corner_grid(image, before, t)),
            );
        }
        eligible
            .into_iter()
            .map(|tile| {
                let (x, y) = tile.center();
                (x.round() as i32, y.round() as i32)
            })
            .collect()
    }

    fn corner_grid(self, image: &ColorImage, before: Option<&ColorImage>, tile: Bounds) -> bool {
        let (cx, cy) = tile.center();
        let width = tile.width() as f32;
        let rx = (width - 1.0) * 0.5;
        let ry = (tile.height() - 1) as f32 * 0.5;
        if rx < 10.0 || ry < 5.0 {
            return false;
        }
        // Opposite fragments share an axis and cannot confirm the grid alone.
        let axes = [(1., 1.), (1., -1.), (2., 0.), (0., 2.)];
        super::grid_scales(image.size, tile).any(|scale| {
            let mut votes = 0;
            for (dx, dy) in axes {
                if [-1., 1.].into_iter().any(|sign| {
                    let x = cx + sign * dx * super::GRID_X * width;
                    let y = cy + sign * dy * super::GRID_Y * width / scale;
                    self.partial_neighbor(image, before, (x, y), (rx, ry))
                }) {
                    votes += 1;
                    if votes == 2 {
                        return true;
                    }
                }
            }
            false
        })
    }

    // Sample a fixed lattice inside the expected diamond and just beyond
    // its rim. A solid blue patch or an unchanged decoration cannot vote.
    fn partial_neighbor(
        self,
        image: &ColorImage,
        before: Option<&ColorImage>,
        (cx, cy): (f32, f32),
        (rx, ry): (f32, f32),
    ) -> bool {
        let [w, h] = image.size;
        if cx - rx < 0. || cy - ry < 0. || cx + rx > (w - 1) as f32 || cy + ry > (h - 1) as f32 {
            return false;
        }
        let (mut core, mut rim) = (0, 0);
        let (mut inside, mut outside) = (0, 0);
        for j in -10i32..=10 {
            let y = (cy + ry * j as f32 / 10.).round() as usize;
            for i in -10i32..=10 {
                let radius = i.abs() + j.abs();
                if radius > 9 && !(12..=13).contains(&radius) {
                    continue;
                }
                let x = (cx + rx * i as f32 / 10.).round() as usize;
                let index = y * w + x;
                let changed =
                    i32::from(self.keep(image.pixels[index], before.map(|b| b.pixels[index])));
                if radius <= 9 {
                    core += changed;
                    inside += 1;
                } else {
                    rim += changed;
                    outside += 1;
                }
            }
        }
        let coverage = 100 * core / inside;
        let spill = 100 * rim / outside;
        coverage >= 46 && spill <= 32 && coverage >= spill + 25
    }

    fn filled(self, image: &ColorImage, before: Option<&ColorImage>, tile: Bounds) -> bool {
        let [w, h] = image.size;
        if tile.left == 0
            || tile.top == 0
            || tile.right + 1 == w
            || tile.bottom + 1 == h
            || tile.width() < 5
            || tile.height() < 3
        {
            return false;
        }
        let (cx, cy) = tile.center();
        let (rx, ry) = (
            (tile.width() - 1) as f32 / 2.,
            (tile.height() - 1) as f32 / 2.,
        );
        let (mut total, mut misses) = (0, 0);
        for y in tile.top..=tile.bottom {
            for x in tile.left..=tile.right {
                let radius = (x as f32 - cx).abs() / rx + (y as f32 - cy).abs() / ry;
                if radius > 0.90 {
                    continue;
                }
                let i = y * w + x;
                // An opaque highlight can cover a creature. Reject sharp
                // internal contours from the previous frame, regardless of hue.
                if radius <= 0.72
                    && before.is_some_and(|b| {
                        let p = b.pixels[i];
                        super::color_distance(p, b.pixels[i - 1]) > 64
                            || super::color_distance(p, b.pixels[i - w]) > 64
                    })
                {
                    return false;
                }
                total += 1;
                if !self.keep(image.pixels[i], before.map(|b| b.pixels[i])) {
                    if radius <= 0.72 {
                        return false;
                    }
                    misses += 1;
                }
            }
        }
        total > 0 && misses * 100 <= total * 4
    }

    pub fn target(
        self,
        before: &ColorImage,
        after: &ColorImage,
        log: impl FnOnce(&str),
    ) -> Option<(i32, i32)> {
        if self == Self::Terrain {
            return super::summon_target(before, after, log);
        }
        if before.size != after.size || !valid(before) || !valid(after) {
            log("mode=tint invalid_frames selected=None");
            return None;
        }
        let centers = self.centers(after, Some(before));
        self.choose(after.size, &centers, log)
    }

    pub fn choose(
        self,
        size: [usize; 2],
        centers: &[(i32, i32)],
        log: impl FnOnce(&str),
    ) -> Option<(i32, i32)> {
        let best = centers
            .iter()
            .copied()
            .min_by_key(|&(x, y)| (geo::center_distance_key(size, x as usize, y as usize), y, x));
        log(&format!(
            "mode={self:?} frame={:?} candidates={} selected={best:?}",
            size,
            centers.len()
        ));
        best
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::combat_vision::tests::{blue_only_frames, corner_grid, dim_grid};

    #[test]
    fn only_the_intact_diamond_is_clickable_between_wall_fragments() {
        let (before, after) = corner_grid();
        for d in [
            Detector::default(),
            Detector::default()
                .sampled(after.pixels[180 * 640 + 320])
                .unwrap(),
        ] {
            assert_eq!(d.centers(&after, None), [(320, 180)]);
            assert_eq!(d.centers(&after, Some(&before)), [(320, 180)]);
            assert_eq!(d.target(&before, &after, |_| {}), Some((320, 180)));
            assert_eq!(d.target(&after, &after, |_| {}), None);
        }
    }

    #[test]
    fn one_fragment_or_a_preexisting_highlight_is_insufficient() {
        let (before, after) = corner_grid();
        let d = Detector::default();
        let mut stale = before.clone();
        let mut missing = after.clone();
        for y in 164..=177 {
            for x in 262..=316 {
                let i = y * 640 + x;
                if (289i32 - x as i32).abs() * 13 + (y - 164) as i32 * 27 <= 27 * 13 {
                    stale.pixels[i] = after.pixels[i];
                    missing.pixels[i] = before.pixels[i];
                }
            }
        }
        assert_eq!(d.target(&before, &missing, |_| {}), None);
        assert_eq!(d.target(&stale, &after, |_| {}), None);
    }

    #[test]
    fn corner_does_not_override_obstacles_or_click_into_a_wall() {
        let (mut before, mut after) = corner_grid();
        let d = Detector::default();
        let i = 180 * 640 + 320;
        before.pixels[i] = Color32::BLACK;
        assert_eq!(d.target(&before, &after, |_| {}), None);
        after.pixels[i] = Color32::WHITE;
        assert!(d.centers(&after, None).is_empty());
    }

    #[test]
    fn blue_rectangles_beyond_the_rim_cannot_confirm_a_grid() {
        let (before, mut after) = corner_grid();
        let blue = after.pixels[180 * 640 + 320];
        for y in 148..=176 {
            for x in [289, 351] {
                after.pixels[y * 640 + x - 29..y * 640 + x + 30].fill(blue);
            }
        }
        assert_eq!(Detector::default().target(&before, &after, |_| {}), None);
    }

    #[test]
    fn hue_ignores_brightness_but_rejects_neutrals_and_foliage() {
        let d = Detector::default();
        for [r, g, b] in [[12, 16, 36], [48, 64, 144], [108, 124, 204], [89, 100, 128]] {
            assert!(d.accepts(Color32::from_rgb(r, g, b)));
        }
        for [r, g, b] in [
            [210, 230, 218],
            [180, 178, 83],
            [13, 13, 16],
            [100, 101, 104],
            [42, 180, 52],
        ] {
            assert!(!d.accepts(Color32::from_rgb(r, g, b)));
        }
    }

    #[test]
    fn sampling_another_tint_recomputes_the_mask_and_target() {
        let (before, mut after) = dim_grid();
        let tint = Color32::from_rgb(12, 82, 110);
        for p in &mut after.pixels {
            if Detector::default().accepts(*p) {
                *p = tint;
            }
        }
        let d = Detector::default();
        assert_eq!(d.target(&before, &after, |_| {}), None);
        let picked = d.sampled(tint).unwrap();
        assert_eq!(picked.target(&before, &after, |_| {}), Some((320, 180)));
        let mask = picked.isolated(&after, Some(&before));
        assert_eq!(mask.pixels[180 * 640 + 320], tint);
        assert_eq!(mask.pixels[0], Color32::BLACK);
        assert!(picked.sampled(Color32::WHITE).is_none());
    }

    #[test]
    fn unknown_terrain_needs_no_floor_votes() {
        let (mut before, mut after) = dim_grid();
        for (i, p) in before.pixels.iter_mut().enumerate() {
            let v = ((i % 640) % 50) as u8;
            let old = *p;
            *p = Color32::from_rgb(53 + v, 196, 62 + v / 2);
            if after.pixels[i] == old {
                after.pixels[i] = *p;
            }
        }
        assert_eq!(Detector::Terrain.target(&before, &after, |_| {}), None);
        assert_eq!(
            Detector::default().target(&before, &after, |_| {}),
            Some((320, 180))
        );
    }

    #[test]
    fn a_covered_creature_and_stale_highlights_are_not_clickable() {
        let (before, after, free) = blue_only_frames();
        let d = Detector::default();
        assert!(free.contains(&d.target(&before, &after, |_| {}).unwrap()));
        assert_eq!(d.target(&after, &after, |_| {}), None);
        assert!(d
            .isolated(&after, Some(&after))
            .pixels
            .iter()
            .all(|p| *p == Color32::BLACK));
        assert_eq!(d.target(&ColorImage::default(), &after, |_| {}), None);
    }

    #[test]
    fn subtract_static_blue_before_extracting_connected_components() {
        let (mut before, mut after) = dim_grid();
        for x in 180..=261 {
            for y in 162..=166 {
                let i = y * 640 + x;
                before.pixels[i] = Color32::from_rgb(35, 46, 75);
                after.pixels[i] = before.pixels[i];
            }
        }
        let d = Detector::default();
        assert!(!d.centers(&after, None).contains(&(289, 164)));
        assert!(d.centers(&after, Some(&before)).contains(&(289, 164)));
    }
}
