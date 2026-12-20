//! Read-only recognition of the French combat UI in client coordinates.
mod tint;
pub use tint::Detector;
use crate::capture_geometry as geo;
use eframe::egui::{Color32, ColorImage};
use std::fmt::Write as _;

const BUTTON_RGB: [(u8, u8); 3] = [(100, 221), (121, 237), (0, 68)];
// The reference crop is 44 px high on a 720 px client (6.1 %). Measured on a
// 1500 x 1400 client the same button is 3.1 %: keep a wide band, the colour,
// the aspect and the fill already reject the rest of the UI.
const BUTTON_HEIGHT: (f32, f32) = (0.02, 0.09);
const BUTTON_ASPECT: (f32, f32) = (3.0, 5.0);
const BUTTON_FILL: f32 = 0.55;
const INK_MIN: u8 = 210;
const LABEL_WIDTH: (f32, f32) = (0.47, 0.78);
const LABEL_HEIGHT: (f32, f32) = (0.15, 0.36);
const LABEL_MAX_ERROR: f32 = 0.21;
const LABEL_MIN_INK_RECALL: f32 = 0.62;
// Normalized white ink of “FIN DE TOUR”, sampled from the reference crop.
const LABEL: [&str; 7] = [
    "####..#..#...#....####...#####....####...###..#...#..####.",
    "......#..##..#....#...#..#..........#...#..#..#...#..#..#.",
    ".#....#..###.#....#...#..#..........#...#..##.#...#..#..#.",
    ".###..#..#.###....#...#..###........#...#...#.#...#..####.",
    ".#....#..#..##....#...#..#..........#...#..##.##..#..#.##.",
    ".#....#..#..##....##.##..##.........#...##.#...#.##..#.##.",
    ".#....#..#...#....####...#####......#....##.....##...#..##",
];

const ZONE_BLUE_MIN: i16 = 130;
const ZONE_RED_MAX: i16 = 110;
const ZONE_BLUE_RED_GAP: i16 = 70;
const ZONE_BLUE_GREEN_GAP: i16 = 50;
const FLOOR_RGB: [(u8, u8); 3] = [(194, 237), (215, 252), (204, 244)];
const FLOOR_GREEN_RED_GAP: (u8, u8) = (9, 28);
const FLOOR_GREEN_BLUE_GAP: (u8, u8) = (4, 19);
// The green movement overlay has a gradient, measured on a real screenshot.
const TACTICAL_FLOOR_RGB: [(u8, u8); 3] = [(40, 108), (160, 199), (12, 91)];
const TACTICAL_FLOOR_GREEN_RED_GAP: (u8, u8) = (88, 128);
const TACTICAL_FLOOR_RED_BLUE_GAP: (u8, u8) = (14, 33);
// Movement overlay on the olive map: the brightness changes across the tile,
// but the channel gaps remain stable in the measurements from the live log.
const OLIVE_MOVEMENT_RGB: [(u8, u8); 3] = [(46, 119), (126, 209), (0, 69)];
const TILE_ASPECT: (f32, f32) = (1.8, 2.2);
const TILE_MIN_FILL: f32 = 0.42;
// Fractions of the painted diamond's width, inferred from the reference.
const GRID_X: f32 = 62.0 / 110.0;
const GRID_Y: f32 = 31.0 / 110.0;
const GRID_TOLERANCE: f32 = 0.08;
const TILE_SIZE_TOLERANCE: f32 = 0.16;
// Ignore the antialiased rim; require every pixel in the inner diamond.
const TILE_INTERIOR: f32 = 0.90;
const FLOOR_INTERIOR: f32 = 0.98;
const FLOOR_CORE: f32 = 0.78;
const FLOOR_MIN_PERCENT: usize = 94;

#[derive(Clone, Copy)]
struct Bounds {
    left: usize,
    top: usize,
    right: usize,
    bottom: usize,
    area: usize,
}

impl Bounds {
    fn at(x: usize, y: usize) -> Self {
        Self {
            left: x,
            top: y,
            right: x,
            bottom: y,
            area: 0,
        }
    }

    fn add(&mut self, x: usize, y: usize) {
        self.left = self.left.min(x);
        self.right = self.right.max(x);
        self.top = self.top.min(y);
        self.bottom = self.bottom.max(y);
        self.area += 1;
    }

    fn width(self) -> usize {
        self.right - self.left + 1
    }
    fn height(self) -> usize {
        self.bottom - self.top + 1
    }
    fn aspect(self) -> f32 {
        self.width() as f32 / self.height() as f32
    }
    fn fill(self) -> f32 {
        self.area as f32 / (self.width() * self.height()) as f32
    }
    fn center(self) -> (f32, f32) {
        (
            (self.left + self.right) as f32 / 2.0,
            (self.top + self.bottom) as f32 / 2.0,
        )
    }
}

fn between<T: PartialOrd>(n: T, (lo, hi): (T, T)) -> bool {
    lo <= n && n <= hi
}

fn valid(image: &ColorImage) -> bool {
    let [w, h] = image.size;
    w > 0 && h > 0 && w.checked_mul(h) == Some(image.pixels.len())
}

fn matches_rgb(c: Color32, rgb: [(u8, u8); 3]) -> bool {
    between(c.r(), rgb[0]) && between(c.g(), rgb[1]) && between(c.b(), rgb[2])
}

fn components(
    image: &ColorImage,
    is_member: impl Fn(Color32) -> bool,
) -> impl Iterator<Item = Bounds> {
    components_from_mask(image.size[0], image.pixels.iter().copied().map(is_member).collect())
}

fn components_from_mask(w: usize, mut mask: Vec<bool>) -> impl Iterator<Item = Bounds> {
    let mut stack = Vec::new();
    (0..mask.len()).filter_map(move |seed| {
        if !mask[seed] {
            return None;
        }
        mask[seed] = false;
        stack.push(seed);
        let mut bounds = Bounds::at(seed % w, seed / w);
        while let Some(i) = stack.pop() {
            let x = i % w;
            bounds.add(x, i / w);
            for next in [
                (x > 0).then(|| i - 1),
                (x + 1 < w).then(|| i + 1),
                (i >= w).then(|| i - w),
                (i + w < mask.len()).then(|| i + w),
            ]
            .into_iter()
            .flatten()
            {
                if mask[next] {
                    mask[next] = false;
                    stack.push(next);
                }
            }
        }
        Some(bounds)
    })
}

fn text_bounds(image: &ColorImage, button: Bounds, ink_min: u8) -> Option<Bounds> {
    let ink = |c: Color32| c.r().min(c.g()).min(c.b()) >= ink_min;
    let stride = image.size[0];
    let (w, h) = (button.width(), button.height());
    let mut text = None::<Bounds>;
    for y in button.top + h / 5..=button.bottom - h / 5 {
        for x in button.left + w / 10..=button.right - w / 10 {
            if ink(image.pixels[y * stride + x]) {
                text.get_or_insert_with(|| Bounds::at(x, y)).add(x, y);
            }
        }
    }
    text
}

// PRÊT has a compact, centred label. Reject blank green rectangles,
// solid highlights and unreadable long labels instead of clicking them.
fn has_ready_label(image: &ColorImage, button: Bounds) -> bool {
    let Some(text) = text_bounds(image, button, 175) else { return false; };
    let (x, y) = button.center();
    let (tx, ty) = text.center();
    let (w, h) = (button.width() as f32, button.height() as f32);
    if !between(text.width() as f32 / w, (0.18, 0.41))
        || !between(text.height() as f32 / h, (0.16, 0.49))
        || (x-tx).abs() > w*0.06 || (y-ty).abs() > h*0.13
        || !between(text.fill(), (0.15, 0.76)) {
        return false;
    }
    // Require visible ink in all four quarters of the compact label.
    let mut bands = [0; 4];
    for y in text.top..=text.bottom {
        for x in text.left..=text.right {
            let c = image.pixels[y * image.size[0] + x];
            if c.r().min(c.g()).min(c.b()) >= 175 {
                bands[(x-text.left)*4/text.width()] += 1;
            }
        }
    }
    bands.into_iter().all(|n| n*16 >= text.area)
}

fn has_end_turn_label(image: &ColorImage, button: Bounds, ink_min: u8) -> bool {
    let ink = |c: Color32| c.r().min(c.g()).min(c.b()) >= ink_min;
    let stride = image.size[0];
    let (w, h) = (button.width(), button.height());
    let Some(text) = text_bounds(image,button,ink_min) else {
        return false;
    };
    if !between(text.width() as f32 / w as f32, LABEL_WIDTH)
        || !between(text.height() as f32 / h as f32, LABEL_HEIGHT)
    {
        return false;
    }
    let (mut errors, mut expected_ink, mut shared_ink, mut total) = (0, 0, 0, 0);
    for (row, pattern) in LABEL.iter().enumerate() {
        let y = text.top + (2 * row + 1) * text.height() / (2 * LABEL.len());
        for (col, byte) in pattern.bytes().enumerate() {
            let x = text.left + (2 * col + 1) * text.width() / (2 * pattern.len());
            let observed = ink(image.pixels[y * stride + x]);
            let expected = byte == b'#';
            errors += usize::from(observed != expected);
            expected_ink += usize::from(expected);
            shared_ink += usize::from(expected && observed);
            total += 1;
        }
    }
    errors as f32 <= total as f32 * LABEL_MAX_ERROR
        && shared_ink as f32 >= expected_ink as f32 * LABEL_MIN_INK_RECALL
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActionLabel {
    Ready,
    EndTurn,
}

pub struct ActionButton(Bounds,ActionLabel);

fn button_faces(image: &ColorImage) -> impl Iterator<Item=Bounds> + '_ {
    components(image, |c| matches_rgb(c, BUTTON_RGB))
        .filter(|button| {
            between(button.height() as f32 / image.size[1] as f32, BUTTON_HEIGHT)
                && between(button.aspect(), BUTTON_ASPECT)
                && button.fill() >= BUTTON_FILL
        })
}

pub fn action_button(image: &ColorImage) -> Option<ActionButton> {
    if !valid(image) { return None; }
    button_faces(image).filter_map(|face| {
        let label = if has_end_turn_label(image, face, INK_MIN) {
            ActionLabel::EndTurn
        } else if has_ready_label(image,face) {
            ActionLabel::Ready
        } else {
            return None;
        };
        Some(ActionButton(face,label))
    }).max_by_key(|button|button.0.area)
}

/// Disabled action buttons can hold an existing combat, but never start one.
pub fn inactive_action_button(image: &ColorImage) -> bool {
    if !valid(image) {
        return false;
    }
    components(image, |c| c.r() >= 60 && c.b() <= 155
        && c.r().max(c.g()).max(c.b()) - c.r().min(c.g()).min(c.b()) <= 32)
        .any(|button| between(button.height() as f32 / image.size[1] as f32, (0.02, 0.13))
            && between(button.aspect(), (2.2, 5.0)) && button.fill() >= BUTTON_FILL
            && (has_end_turn_label(image, button, 160) || has_ready_label(image,button)))
}

/// Without the HUD, require opposing tiles or a coherent blue grid. A single
/// blue mark or a straight strip of blue diamonds is not enough on its own.
pub fn placement_zone(image: &ColorImage) -> bool {
    if !valid(image) {
        return false;
    }
    let [_, h] = image.size;
    let tiles = |color: fn(Color32) -> bool| {
        components(image, color).filter(move |tile| {
            let (_, y) = tile.center();
            y >= h as f32 / 12.0 && y <= h as f32 * 0.82
                && tile_rejection(image.size, *tile).is_none()
        })
    };
    let orange: Vec<_> = tiles(|c| {
        c.r() > 200 && (66..165).contains(&c.g()) && c.b() < 85 && c.r() - c.g() > 65
    }).collect();
    let blue_tiles: Vec<_> = tiles(blue).collect();
    blue_tiles.iter().copied().any(|a| {
        orange.iter().copied().any(|b| grid_neighbors(image.size, a, b))
            || grid_scales(image.size, a).any(|scale| {
                // One direct diagonal neighbor on each grid axis. Compare the
                // signs of the offsets to distinguish the two axes.
                let (ax, ay) = a.center();
                let mut axes = [false; 2];
                for b in blue_tiles.iter().copied().filter(|&b| {
                    grid_offset_matches(scale, a, b, (GRID_X, GRID_Y))
                }) {
                    let (bx, by) = b.center();
                    axes[usize::from((bx > ax) == (by > ay))] = true;
                    if axes == [true, true] {
                        return true;
                    }
                }
                false
            })
    })
}

impl ActionButton {
    pub fn center(&self) -> (i32, i32) {
        let (x, y) = self.0.center();
        (x.round() as i32, y.round() as i32)
    }

    pub fn visual_label(&self) -> ActionLabel { self.1 }

    pub fn label_mask(&self, image: &ColorImage) -> Vec<u8> {
        let button = self.0;
        let pad = button.height() / 8;
        let width = button.width() + 2 * pad;
        let height = button.height() + 2 * pad;
        let mut data = format!("P5\n{width} {height}\n255\n").into_bytes();
        let start = data.len();
        data.resize(start + width * height, 255);
        for y in 0..button.height() {
            for x in 0..button.width() {
                let c = image.pixels[(button.top + y) * image.size[0] + button.left + x];
                if c.r().min(c.g()).min(c.b()) >= 175 {
                    data[start + (y + pad) * width + x + pad] = 0;
                }
            }
        }
        data
    }
}

fn parse_action_label(text: &str) -> Option<ActionLabel> {
    let text: String = text.to_uppercase().chars().filter(|c| c.is_alphabetic()).collect();
    match text.as_str() {
        "PRÊT" | "PRET" => Some(ActionLabel::Ready),
        "FINDETOUR" => Some(ActionLabel::EndTurn),
        _ => None,
    }
}

pub fn read_action_label(mask: &[u8]) -> Option<ActionLabel> {
    crate::character_ocr::read(mask, false, "7").ok().and_then(|s| parse_action_label(&s))
}

fn blue(c: Color32) -> bool {
    let (r, g, b) = (i16::from(c.r()), i16::from(c.g()), i16::from(c.b()));
    b > ZONE_BLUE_MIN
        && r < ZONE_RED_MAX
        && b - r > ZONE_BLUE_RED_GAP
        && b - g > ZONE_BLUE_GREEN_GAP
}

// The olive map tints the spell overlay; placement keeps its original palette.
fn summon_blue(c: Color32) -> bool {
    let (r,g,b)=(i16::from(c.r()),i16::from(c.g()),i16::from(c.b()));
    blue(c) || ((40..=105).contains(&r) && (115..=155).contains(&b)
        && (7..=19).contains(&(g-r)) && b-g>=17)
}

fn resembles_summon_blue(c: Color32) -> bool {
    let (r,g,b)=(i16::from(c.r()),i16::from(c.g()),i16::from(c.b()));
    summon_blue(c) || (b>=100 && b-r>=21 && b-g>=15 && g>=r-3 && g-r<=35)
}

// A shaded spell can lose absolute brightness while retaining blue contrast.
// This mask is only used on a second pass with independent grid evidence.
fn shaded_blue(c: Color32) -> bool {
    let (r, g, b) = (i16::from(c.r()), i16::from(c.g()), i16::from(c.b()));
    resembles_summon_blue(c)
        || (b >= 60 && b - r >= 16 && b - g >= 11 && (-3..=35).contains(&(g - r)))
}

fn color_distance(a:Color32,b:Color32)->u8 {
    a.r().abs_diff(b.r()).max(a.g().abs_diff(b.g())).max(a.b().abs_diff(b.b()))
}

fn rgb_delta(before: Color32, after: Color32) -> [i16; 3] {
    [i16::from(after.r()) - i16::from(before.r()),
     i16::from(after.g()) - i16::from(before.g()),
     i16::from(after.b()) - i16::from(before.b())]
}

fn olive_movement_transition(before: Color32, after: Color32) -> bool {
    // Live centers: (89,173,33) -> (89,100,128), and the same offsets
    // on the brighter tile. Compare paired pixels, not the absolute gradient.
    let dr = i16::from(after.r()) - i16::from(before.r());
    let dg = i16::from(before.g()) - i16::from(after.g());
    let db = i16::from(after.b()) - i16::from(before.b());
    before.g() > before.r() && before.r() > before.b()
        && dr.abs() <= 24 && between(dg, (46, 100)) && between(db, (68, 122))
        && resembles_summon_blue(after)
}

fn floor(c: Color32) -> bool {
    (matches_rgb(c, FLOOR_RGB)
        && between(c.g().saturating_sub(c.r()), FLOOR_GREEN_RED_GAP)
        && between(c.g().saturating_sub(c.b()), FLOOR_GREEN_BLUE_GAP))
        || (matches_rgb(c, TACTICAL_FLOOR_RGB)
            && between(c.g().saturating_sub(c.r()), TACTICAL_FLOOR_GREEN_RED_GAP)
            && between(c.r().saturating_sub(c.b()), TACTICAL_FLOOR_RED_BLUE_GAP))
        || (matches_rgb(c, OLIVE_MOVEMENT_RGB)
            && between(c.g().saturating_sub(c.r()), (79, 89))
            && between(c.r().saturating_sub(c.b()), (51, 61)))
        || ((180..=204).contains(&c.r()) && (87..=108).contains(&c.b())
            && (1..=4).contains(&c.r().saturating_sub(c.g()))
            && (93..=101).contains(&c.r().saturating_sub(c.b())))
}

fn grid_scales([w, h]: [usize; 2], tile: Bounds) -> impl Iterator<Item = f32> {
    // Client aspect ratio is not a proxy for tile aspect: most screenshots
    // preserve the grid's proportions, but some older captures were stretched.
    [1.0, (geo::reference_y(h, 1) / geo::reference_x(w, 1)) as f32]
        .into_iter()
        .filter(move |&scale| between(tile.aspect() / scale, TILE_ASPECT))
}

fn tile_rejection(size: [usize; 2], tile: Bounds) -> Option<&'static str> {
    tile_shape_rejection(size, tile, geo::TILE_W)
}

// The spell grid may fill most of the viewport at high zoom. Keep the
// original placement limits so a larger preview never authorizes F1.
fn summon_rejection(size: [usize; 2], tile: Bounds) -> Option<&'static str> {
    tile_shape_rejection(size, tile, [geo::TILE_W[0], 320])
}

fn tile_shape_rejection(
    size: [usize; 2],
    tile: Bounds,
    widths: [usize; 2],
) -> Option<&'static str> {
    if !geo::in_width_range(size[0], tile.width(), widths) {
        Some("width_out_of_range")
    } else if grid_scales(size, tile).next().is_none() {
        Some("aspect")
    } else if !between(tile.fill(), (TILE_MIN_FILL, 0.65)) {
        Some("fill")
    } else {
        None
    }
}

fn grid_neighbors(size: [usize; 2], a: Bounds, b: Bounds) -> bool {
    grid_scales(size, a).any(|scale| {
        [(GRID_X, GRID_Y), (2.0 * GRID_X, 0.0), (0.0, 2.0 * GRID_Y)]
            .into_iter()
            .any(|offset| grid_offset_matches(scale, a, b, offset))
    })
}

fn grid_offset_matches(y_scale: f32, a: Bounds, b: Bounds, (gx, gy): (f32, f32)) -> bool {
    let w = a.width() as f32;
    let (x, y) = a.center();
    let (bx, by) = b.center();
    let dx = (bx - x).abs() / w;
    let dy = (by - y).abs() / w * y_scale;
    (b.width() as f32 / w - 1.0).abs() <= TILE_SIZE_TOLERANCE
        && (dx - gx).abs() <= GRID_TOLERANCE
        && (dy - gy).abs() <= GRID_TOLERANCE
}

fn center_color(image:&ColorImage,tile:Bounds)->Color32 {
    let (x,y)=tile.center();
    image.pixels[y.round() as usize*image.size[0]+x.round() as usize]
}

// A checkerboard changes brightness between adjacent cells. Compare
// channel differences as well as brightness, on both sides of selection.
fn same_shade(a: Color32, b: Color32) -> bool {
    let [r, g, blue] = rgb_delta(a, b);
    color_distance(a, b) <= 48 && r.max(g).max(blue) - r.min(g).min(blue) <= 6
}

fn matching_grid(
    before: &ColorImage,
    after: &ColorImage,
    tile: Bounds,
    neighbors: &[Bounds],
) -> bool {
    let (cx, cy) = tile.center();
    let a = center_color(before, tile);
    let b = center_color(after, tile);
    grid_scales(after.size, tile).any(|scale| {
        let mut axes = [false; 2];
        for &other in neighbors {
            if !grid_offset_matches(scale, tile, other, (GRID_X, GRID_Y)) {
                continue;
            }
            let old = center_color(before, other);
            let new = center_color(after, other);
            if !resembles_summon_blue(old)
                && resembles_summon_blue(new)
                && color_distance(old, new) >= 18
                && same_shade(a, old)
                && same_shade(b, new)
            {
                let (x, y) = other.center();
                axes[usize::from((x > cx) == (y > cy))] = true;
            }
        }
        axes == [true, true]
    })
}

// Establish two independent diagonals painted by the same selection.
// A static blue decoration or a row of highlights is insufficient.
fn changed_axes(
    before: &ColorImage,
    after: &ColorImage,
    tile: Bounds,
    neighbors: &[Bounds],
    accepts: impl Fn(Bounds) -> bool,
) -> bool {
    let (cx, cy) = tile.center();
    let center = center_color(after, tile);
    grid_scales(after.size, tile).any(|scale| {
        let mut axes = [false; 2];
        for &other in neighbors {
            if !grid_offset_matches(scale, tile, other, (GRID_X, GRID_Y)) {
                continue;
            }
            let old = center_color(before, other);
            let new = center_color(after, other);
            if !shaded_blue(old)
                && shaded_blue(new)
                && color_distance(old, new) >= 18
                && color_distance(new, center) <= 24
                && accepts(other)
            {
                let (x, y) = other.center();
                axes[usize::from((x > cx) == (y > cy))] = true;
            }
        }
        axes == [true, true]
    })
}

// Movement tint varies in brightness. Require a consistent green-blue gap,
// a gradient (not a solid green object) and an intact core on each witness.
fn movement_gradient(image: &ColorImage, tile: Bounds, reference: Color32) -> bool {
    let (cx, cy) = tile.center();
    let (rx, ry) = (
        (tile.width() - 1) as f32 * 0.5,
        (tile.height() - 1) as f32 * 0.5,
    );
    let gap = i16::from(reference.g()) - i16::from(reference.b());
    if gap < 55 || reference.g() <= reference.r() || reference.r() <= reference.b() {
        return false;
    }
    let (mut lo, mut hi) = (u8::MAX, u8::MIN);
    let (mut total, mut good) = (0, 0);
    for y in tile.top..=tile.bottom {
        for x in tile.left..=tile.right {
            let radius = (x as f32 - cx).abs() / rx + (y as f32 - cy).abs() / ry;
            if radius > FLOOR_INTERIOR {
                continue;
            }
            total += 1;
            let c = image.pixels[y * image.size[0] + x];
            let matches = c.g() > c.r()
                && c.r() > c.b()
                && (i16::from(c.g()) - i16::from(c.b()) - gap).abs() <= 10
                && color_distance(c, reference) <= 48;
            if matches {
                good += 1;
                if radius <= FLOOR_CORE {
                    lo = lo.min(c.r());
                    hi = hi.max(c.r());
                }
            } else if radius <= FLOOR_CORE {
                return false;
            }
        }
    }
    total > 0 && hi.saturating_sub(lo) >= 14 && good * 100 >= total * FLOOR_MIN_PERCENT
}

fn free_diamond(before: &ColorImage, after: &ColorImage, tile: Bounds, neighbors:&[Bounds], adaptive: bool) -> Result<(), String> {
    let [w, h] = after.size;
    if tile.left == 0 || tile.top == 0 || tile.right + 1 == w || tile.bottom + 1 == h {
        return Err("edge".into());
    }
    let (cx, cy) = tile.center();
    let (rx, ry) = (
        (tile.width() - 1) as f32 / 2.0,
        (tile.height() - 1) as f32 / 2.0,
    );
    let center=center_color(before,tile);
    let after_center = center_color(after, tile);
    let center_delta = rgb_delta(center, after_center);
    let preview = if adaptive { shaded_blue } else { resembles_summon_blue };

    let grid_has_both_axes = grid_scales(after.size, tile).any(|scale| {
        let mut axes = [false; 2];
        for &neighbor in neighbors {
            if grid_offset_matches(scale, tile, neighbor, (GRID_X, GRID_Y))
                && color_distance(center, center_color(before, neighbor)) <= 14 {
                let (nx, ny) = neighbor.center();
                axes[usize::from((nx > cx) == (ny > cy))] = true;
            }
        }
        axes.into_iter().all(|found| found)
    });
    let shaded_grid = !floor(center) && center.r().max(center.g()).max(center.b()) >= 48
        && center.g().saturating_sub(center.r()) <= 100
        && matching_grid(before, after, tile, neighbors);
    let (mut shaded, mut shaded_core_misses) = (0, 0);
    let (mut floor_pixels,mut inspected,mut core_misses,mut prior_blue,mut preview_misses)=(0,0,0,0,0);
    let (mut similar,mut irregular_core,mut preview_area,mut preview_core_misses)=(0,0,0,0);
    let (mut transition_pixels, mut transition_core_misses) = (0, 0);
    let (mut coherent, mut coherent_core_misses) = (0, 0);
    for y in tile.top..=tile.bottom {
        for x in tile.left..=tile.right {
            let radius = (x as f32 - cx).abs() / rx + (y as f32 - cy).abs() / ry;
            let p = y * w + x;
            if radius <= FLOOR_INTERIOR {
                inspected+=1;
                let is_floor=floor(before.pixels[p]);
                floor_pixels+=usize::from(is_floor);
                core_misses+=usize::from(radius<=FLOOR_CORE && !is_floor);
                prior_blue+=usize::from(resembles_summon_blue(before.pixels[p])
                    || (radius<=FLOOR_CORE && shaded_blue(before.pixels[p])));
                let close=color_distance(center,before.pixels[p])<=12;
                similar+=usize::from(close);
                irregular_core+=usize::from(radius<=FLOOR_CORE && !close);
                let transition = olive_movement_transition(before.pixels[p], after.pixels[p]);
                transition_pixels += usize::from(transition);
                transition_core_misses += usize::from(radius <= FLOOR_CORE && !transition);
                if shaded_grid {
                    let old = before.pixels[p];
                    let new = after.pixels[p];
                    let consistent = same_shade(center, old) && resembles_summon_blue(new)
                        && color_distance(old, new) >= 18 && color_distance(after_center, new) <= 48;
                    shaded += usize::from(consistent);
                    shaded_core_misses += usize::from(radius <= FLOOR_CORE && !consistent);
                }
                if grid_has_both_axes {
                    let a = before.pixels[p];
                    let b = after.pixels[p];
                    let changed_like_center = resembles_summon_blue(b)
                        && color_distance(a, b) >= 18
                        && rgb_delta(a, b).into_iter().zip(center_delta)
                            .all(|(local, reference)| (local - reference).abs() <= 24);
                    coherent += usize::from(changed_like_center);
                    coherent_core_misses += usize::from(radius <= FLOOR_CORE && !changed_like_center);
                }
            }
            if radius <= TILE_INTERIOR {
                preview_area+=1;
                let matches=preview(after.pixels[p]) && color_distance(before.pixels[p],after.pixels[p])>=18;
                preview_misses+=usize::from(!matches);
                preview_core_misses+=usize::from(radius<=FLOOR_CORE && !matches);
            }
        }
    }
    // A small amount of texture at the outline is normal. Never relax the
    // core or accept an already painted preview as a newly selected spell.
    let known_floor=core_misses==0 && floor_pixels*100>=inspected*FLOOR_MIN_PERCENT;
    // New maps need no named palette, but an unknown floor must be coherent
    // across several tiles. Do not reinterpret a damaged known floor as new.
    let votes=if !floor(center) && center.r().max(center.g()).max(center.b())>=48
        && center.g().saturating_sub(center.r())<=100 {
        neighbors.iter().filter(|&&other|color_distance(center,center_color(before,other))<=14).count()
    } else {0};
    let like_floor=votes>=2 && irregular_core==0 && similar*100>=inspected*FLOOR_MIN_PERCENT;
    let transition_floor = neighbors.len() >= 2 && transition_core_misses == 0
        && transition_pixels * 100 >= inspected * FLOOR_MIN_PERCENT;
    let patterned_floor = !floor(center) && center.g().saturating_sub(center.r()) <= 100
        && grid_has_both_axes && coherent_core_misses == 0
        && coherent * 100 >= inspected * FLOOR_MIN_PERCENT;
    let shaded_floor = shaded_grid && shaded_core_misses == 0
        && shaded * 100 >= inspected * FLOOR_MIN_PERCENT;
    let supported = known_floor || like_floor || transition_floor || patterned_floor || shaded_floor;
    let movement = adaptive && !supported && prior_blue == 0 && movement_gradient(before, tile, center);
    if adaptive && !changed_axes(before, after, tile, neighbors, |other| {
        !movement || movement_gradient(before, other, center)
    }) {
        return Err("unconfirmed_axes".into());
    }
    if prior_blue>0 || !(supported || movement) {
        let target = center_color(after, tile);
        return Err(format!("before_not_floor floor={floor_pixels}/{inspected} core_misses={core_misses} before_blue={prior_blue} similar={similar}/{inspected} core_irregular={irregular_core} neighbors={votes} transition={transition_pixels}/{inspected} transition_core_misses={transition_core_misses} shade={shaded}/{inspected} grid_axes={grid_has_both_axes} coherent={coherent}/{inspected} coherent_core_misses={coherent_core_misses} center_rgb={},{},{} after_rgb={},{},{}",center.r(),center.g(),center.b(),target.r(),target.g(),target.b()));
    }
    if preview_core_misses>0 || preview_misses*100>preview_area*4 {
        return Err(format!("after_not_blue misses={preview_misses}/{preview_area} core_misses={preview_core_misses}"));
    }
    Ok(())
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    fn summon_target(before: &ColorImage, after: &ColorImage) -> Option<(i32, i32)> {
        super::summon_target(before, after, |_| {})
    }

    const FLOOR: Color32 = Color32::from_rgb(220, 239, 228);
    const BLUE: Color32 = Color32::from_rgb(66, 85, 162);
    const STONE: Color32 = Color32::from_rgb(147, 136, 110);

    fn paint(image: &mut ColorImage, (x0, y0, x1, y1): (usize, usize, usize, usize), c: Color32) {
        for y in y0..y1 {
            for x in x0..x1 {
                image.pixels[y * image.size[0] + x] = c;
            }
        }
    }

    fn stretch(source: &ColorImage, factor: usize) -> ColorImage {
        let [w, h] = source.size;
        let mut out = ColorImage::new([w * factor, h * factor], Color32::BLACK);
        for y in 0..h * factor {
            for x in 0..w * factor {
                out.pixels[y * w * factor + x] = source.pixels[(y / factor) * w + x / factor];
            }
        }
        out
    }

    fn paint_ready(frame:&mut ColorImage,left:usize,top:usize){
        for (i, glyph) in [
            ["####.","#...#","####.","#....","#...."],
            ["####.","#...#","####.","#..#.","#...#"],
            ["#####","#....","####.","#....","#####"],
            ["#####","..#..","..#..","..#..","..#.."],
        ].iter().enumerate(){
            for (row,line) in glyph.iter().enumerate(){
                for (col,pixel) in line.bytes().enumerate(){
                    if pixel==b'#' {
                        let (x,y)=(left+12*i+2*col,top+2*row);
                        paint(frame,(x,y,x+2,y+2),Color32::WHITE);
                    }
                }
            }
        }
        paint(frame,(left+28,top-3,left+30,top-1),Color32::WHITE);
    }

    pub(crate) fn action_frame(has_template: bool) -> ColorImage {
        let mut frame = ColorImage::new([320, 720], Color32::BLACK);
        paint(&mut frame, (24, 42, 200, 86), Color32::from_rgb(147, 171, 12));
        if !has_template {
            paint_ready(&mut frame,90,58);
        } else {
            for (y, row) in LABEL.iter().enumerate() {
                for (x, byte) in row.bytes().enumerate() {
                    if byte == b'#' {
                        let (x, y) = (54 + 2 * x, 57 + 2 * y);
                        paint(&mut frame, (x, y, x + 2, y + 2), Color32::WHITE);
                    }
                }
            }
        }
        frame
    }

    pub(crate) fn grey_action_frame() -> ColorImage {
        let mut frame=action_frame(true);
        for pixel in &mut frame.pixels {
            if matches_rgb(*pixel,BUTTON_RGB) {*pixel=Color32::from_rgb(79,81,92);}
            else if *pixel==Color32::WHITE {*pixel=Color32::from_rgb(180,180,181);}
        }
        frame
    }

    #[test]
    fn disabled_ready_and_larger_blank_panel_never_win_the_click() {
        let mut frame=action_frame(false);
        paint(&mut frame,(12,300,260,355),Color32::from_rgb(147,171,12));
        let button=action_button(&frame).unwrap();
        assert_eq!(button.center(),(112,64));
        assert_eq!(button.visual_label(),ActionLabel::Ready);
        for p in &mut frame.pixels {
            if matches_rgb(*p,BUTTON_RGB) {*p=Color32::from_rgb(79,81,92);}
        }
        assert!(action_button(&frame).is_none());
        assert!(inactive_action_button(&frame));
    }

    #[test]
    fn grey_end_turn_is_not_a_green_action_button() {
        let frame=grey_action_frame();
        assert!(inactive_action_button(&frame));
        assert!(action_button(&frame).is_none());
        assert!(!inactive_action_button(&ColorImage::new(frame.size,Color32::from_rgb(79,81,92))));
    }

    #[test]
    fn opposing_placement_tiles_must_be_aligned_to_the_grid() {
        let mut frame=ColorImage::new([1280,720],STONE);
        diamond(&mut frame,(500,300),55,27,BLUE);
        assert!(!placement_zone(&frame));
        diamond(&mut frame,(610,300),55,27,Color32::from_rgb(217,130,30));
        assert!(!placement_zone(&frame));
        diamond(&mut frame,(500,362),55,27,Color32::from_rgb(217,130,30));
        assert!(placement_zone(&frame));
        assert!(placement_zone(&stretch(&frame,2)));
        assert!(action_button(&frame).is_none());
    }

    pub(crate) fn placement_frame(size: [usize;2]) -> ColorImage {
        let mut frame=ColorImage::new(size,STONE);
        diamond(&mut frame,(500,300),55,27,BLUE);
        diamond(&mut frame,(500,362),55,27,Color32::from_rgb(217,130,30));
        frame
    }

    #[test]
    fn visual_phase_uses_end_turn_template_without_ocr_or_timer() {
        let mut frame = ColorImage::new([320, 720], Color32::BLACK);
        assert!(action_button(&frame).is_none());
        for color in [
            Color32::from_rgb(72, 217, 176),
            Color32::from_rgb(245, 190, 90),
        ] {
            paint(&mut frame, (24, 42, 200, 86), color);
            assert!(action_button(&frame).is_none());
        }
        let frame = action_frame(false);
        assert_eq!(action_button(&frame).unwrap().visual_label(), ActionLabel::Ready);
        let mut frame = action_frame(true);
        assert_eq!(action_button(&frame).unwrap().visual_label(), ActionLabel::EndTurn);
        let larger = stretch(&frame, 2);
        assert_eq!(action_button(&larger).unwrap().visual_label(), ActionLabel::EndTurn);
        paint(&mut frame, (54, 57, 170, 71), Color32::WHITE);
        assert!(action_button(&frame).is_none());
        paint(&mut frame,(24,42,200,86),Color32::from_rgb(147,171,12));
        assert!(action_button(&frame).is_none());
    }

    #[test]
    fn action_button_filters_by_ratios_at_both_scales() {
        // 2 % to 9 % of the client height after the in-game measurement (3.1 % seen),
        // aspect 3 to 5, so a thin strip or a square is still rejected.
        let lime = Color32::from_rgb(221, 121, 68);
        for (w, h, expected) in [(24, 8, true), (80, 16, true), (60, 18, true),
            (80, 20, false), (20, 10, false), (60, 10, false), (9, 3, false)] {
            let mut frame = ColorImage::new([160, 200], Color32::BLACK);
            paint(&mut frame, (10, 100, 10 + w, 100 + h), lime);
            assert_eq!(button_faces(&frame).next().is_some(), expected);
            assert_eq!(button_faces(&stretch(&frame, 2)).next().is_some(), expected);
        }
    }

    #[test]
    fn action_button_is_found_on_a_tall_client() {
        // Measured in game: 1500 x 1400 client, 141 x 44 button (3.1 % of the height).
        let mut frame = ColorImage::new([1500, 1400], Color32::BLACK);
        paint(&mut frame, (1300, 1200, 1441, 1244), Color32::from_rgb(147, 171, 12));
        paint_ready(&mut frame,1347,1216);
        let button = action_button(&frame).expect("bouton visible sur un client haut");
        assert_eq!(button.visual_label(), ActionLabel::Ready);
        assert!(!button.label_mask(&frame).is_empty());
    }

    #[test]
    fn parses_only_supported_action_labels() {
        assert_eq!(parse_action_label(" Prêt\n"), Some(ActionLabel::Ready));
        assert_eq!(parse_action_label("PRET"), Some(ActionLabel::Ready));
        assert_eq!(parse_action_label("FIN DE TOUR"), Some(ActionLabel::EndTurn));
        assert_eq!(parse_action_label("FIN DU COMBAT"), None);
        assert_eq!(parse_action_label(""), None);
    }

    fn diamond(image: &mut ColorImage, (cx, cy): (i32, i32), rx: i32, ry: i32, c: Color32) {
        for y in cy - ry..=cy + ry {
            for x in cx - rx..=cx + rx {
                if (x - cx).abs() * ry + (y - cy).abs() * rx <= rx * ry {
                    image.pixels[y as usize * image.size[0] + x as usize] = c;
                }
            }
        }
    }

    pub(crate) fn invocation_frames() -> (ColorImage, ColorImage) {
        let button = action_frame(true);
        let mut before = ColorImage::new([1280,720],FLOOR);
        for y in 42..86 {
            before.pixels[y*1280+24..y*1280+200].copy_from_slice(&button.pixels[y*320+24..y*320+200]);
        }
        let mut after = before.clone();
        diamond(&mut after,(640,360),27,13,BLUE);
        diamond(&mut after,(671,376),27,13,BLUE);
        (before,after)
    }

    #[test]
    fn finds_tile_center_at_three_resolutions_not_blue_noise() {
        for [w, h] in geo::TEST_SIZES {
            let x = |v| geo::x(w, v) as i32;
            let y = |v| geo::y(h, v) as i32;
            let before = ColorImage::new([w, h], FLOOR);
            let mut after = before.clone();
            paint(&mut after, (x(12) as usize, y(6) as usize, x(70) as usize, y(27) as usize), BLUE);
            let center = (x(640), y(360));
            diamond(&mut after, center, x(27), y(13), BLUE);
            diamond(&mut after, (x(671), y(376)), x(27), y(13), BLUE);
            assert_eq!(summon_target(&before, &after), Some(center));
            assert_eq!(summon_target(&after, &after), None);
        }
    }

    #[test]
    fn finds_uniform_blue_tiles_on_tall_client() {
        let before = ColorImage::new([1464,1166], FLOOR);
        let mut after = before.clone();
        diamond(&mut after, (720,560), 55, 27, BLUE);
        diamond(&mut after, (782,591), 55, 27, BLUE);
        assert_eq!(summon_target(&before,&after), Some((720,560)));
    }

    pub(crate) fn blue_only_frames() -> (ColorImage, ColorImage, [(i32, i32); 11]) {
        let occupied = (369, 249);
        let free = [(284, 204), (369, 204), (454, 204), (326, 227), (411, 227),
            (284, 249), (454, 249), (326, 272), (411, 272), (284, 294), (369, 294)];
        let colors = [Color32::from_rgb(54, 72, 156), Color32::from_rgb(60, 78, 156),
            Color32::from_rgb(66, 84, 162), Color32::from_rgb(72, 90, 162)];
        let mut before = ColorImage::new([721, 499], FLOOR);
        paint(&mut before, (361, 239, 378, 258), Color32::from_rgb(28, 144, 146));
        let mut after = before.clone();
        for (i, center) in free.into_iter().chain([occupied]).enumerate() {
            // Leave a small gutter between the staggered rows, like the capture.
            diamond(&mut after, center, 40, 20, colors[i % colors.len()]);
        }
        (before, after, free)
    }

    #[test]
    fn blue_only_grid_with_occupied_center_finds_a_free_tile_without_button() {
        let (before, after, free) = blue_only_frames();
        assert!(action_button(&after).is_none());
        let mut logs = Vec::new();
        let target = super::summon_target(&before, &after, |report| logs.push(report.to_owned()));
        assert!(free.contains(&target.expect("case libre adjacente")));
        assert!(placement_zone(&after));
        assert_eq!(logs.len(), 1);
        assert!(logs[0].starts_with("components=12 "));
        assert!(logs[0].contains("free_diamond=false:before_not_floor"));
        assert_eq!(logs[0].matches(" eligible]").count(), 11);
    }

    #[test]
    fn rejects_clipped_or_isolated_tiles_and_logs_each_filter() {
        let before = ColorImage::new([721, 499], FLOOR);
        let mut after = before.clone();
        diamond(&mut after, (40, 206), 40, 20, BLUE); // touches the edge
        diamond(&mut after, (85, 229), 40, 20, BLUE); // valid neighbor
        diamond(&mut after, (500, 205), 40, 20, BLUE); // isolated
        paint(&mut after, (400, 300, 402, 302), BLUE); // width
        paint(&mut after, (440, 300, 475, 335), BLUE); // aspect
        paint(&mut after, (510, 300, 590, 340), BLUE); // fill
        let mut log = String::new();
        assert_eq!(super::summon_target(&before, &after, |s| log = s.to_owned()), Some((85, 229)));
        assert!(log.starts_with("components=6 "));
        for reason in ["width_out_of_range", " aspect]", " fill]", "no_neighbor", "free_diamond=false:edge"] {
            assert!(log.contains(reason), "missing {reason}: {log}");
        }
        assert!(!placement_zone(&after));
    }

    #[test]
    fn skips_creature_partial_obstacle_and_fully_blocked_tile() {
        let mut before = ColorImage::new([1280, 720], FLOOR);
        let mut after = before.clone();
        // The closest tile is occupied by the creature before the preview paints it.
        paint(
            &mut before,
            (633, 353, 647, 365),
            Color32::from_rgb(36, 107, 110),
        );
        // This obstacle overlaps the left tile, off-center. Another covers a full tile.
        paint(&mut before, (598, 339, 604, 347), STONE);
        diamond(&mut before, (640, 329), 27, 13, STONE);
        for center in [(640, 360), (609, 344), (640, 329), (671, 344)] {
            diamond(&mut after, center, 27, 13, BLUE);
        }
        assert_eq!(summon_target(&before, &after), Some((671, 344)));
        // An obstacle which appears only in the preview still cuts the diamond.
        paint(&mut after, (676, 341, 682, 349), STONE);
        assert_eq!(summon_target(&before, &after), None);
    }

    #[test]
    fn recognizes_an_unlisted_floor_and_blue_with_grid_evidence() {
        let unknown=Color32::from_rgb(163,151,117);
        let tinted=Color32::from_rgb(110,121,145);
        assert!(!floor(unknown) && !summon_blue(tinted));
        let mut before=ColorImage::new([1280,720],unknown);
        let mut after=before.clone();
        for center in [(640,360),(609,344),(671,344),(640,329)] {
            diamond(&mut after,center,27,13,tinted);
        }
        assert_eq!(summon_target(&before,&after),Some((640,360)));
        paint(&mut before,(637,358,644,363),STONE);
        assert!(summon_target(&before,&after).is_some_and(|p|p!=(640,360)));
        assert_eq!(summon_target(&after,&after),None);
        let mut isolated=before.clone();
        diamond(&mut isolated,(671,344),27,13,tinted);
        assert_eq!(summon_target(&before,&isolated),None);
    }

    #[test]
    fn preview_centers_from_one_image_require_a_filled_diamond_and_grid() {
        let mut image = ColorImage::new([1280, 720], STONE);
        for p in [(640,360),(609,344),(671,344),(400,200),(640,329)] {
            diamond(&mut image,p,27,13,BLUE);
        }
        paint(&mut image,(635,325,645,334),STONE);
        let candidates = super::summon_preview_centers(&image);
        assert_eq!(candidates.len(),3);
        for p in [(640,360),(609,344),(671,344)] { assert!(candidates.contains(&p)); }
        assert!(super::summon_preview_centers(&ColorImage::default()).is_empty());
    }

    #[test]
    fn zoomed_preview_does_not_expand_placement_detection() {
        let before = ColorImage::new([511, 404], FLOOR);
        let mut after = before.clone();
        for p in [(278, 139), (216, 170), (340, 170)] {
            diamond(&mut after, p, 54, 27, BLUE);
        }
        assert!(!placement_zone(&after));
        assert_eq!(super::summon_preview_centers(&after).len(), 3);
        assert_eq!(summon_target(&before, &after), Some((216, 170)));
    }

    #[test]
    fn shaded_checkerboard_needs_two_changed_axes_and_an_intact_core() {
        let mut before = ColorImage::new([1280, 720], Color32::from_rgb(125, 103, 70));
        for p in [(609, 344), (671, 344)] {
            diamond(&mut before, p, 27, 13, Color32::from_rgb(160, 138, 105));
        }
        let mut after = before.clone();
        for p in [(640, 360), (609, 344), (671, 344)] {
            diamond(&mut after, p, 27, 13, Color32::from_rgb(89, 100, 128));
        }
        assert_eq!(summon_target(&before, &after), Some((640, 360)));
        let mut blocked = before.clone();
        blocked.pixels[360 * 1280 + 5 + 640] = STONE;
        assert_eq!(summon_target(&blocked, &after), None);
        diamond(
            &mut before,
            (609, 344),
            27,
            13,
            Color32::from_rgb(89, 100, 128),
        );
        assert_eq!(summon_target(&before, &after), None);
    }

    #[test]
    fn recognizes_grid_pattern_without_matching_the_initial_color() {
        let blue = Color32::from_rgb(89, 100, 128);
        let mut before = ColorImage::new([1280,720], Color32::BLACK);
        for (i, p) in before.pixels.iter_mut().enumerate() {
            let v = ((i % 1280) % 31).min(22) as u8;
            *p = Color32::from_rgb(155 + v, 125 + v, 60 + v);
        }
        let mut after = before.clone();
        for center in [(640,360),(609,344),(671,344)] {
            diamond(&mut after, center, 27, 13, blue);
        }
        assert_eq!(summon_target(&before,&after),Some((640,360)));
        assert_eq!(summon_target(&after,&after),None);
        let mut line = before.clone();
        for center in [(640,360),(609,344),(671,376)] {
            diamond(&mut line, center, 27, 13, blue);
        }
        assert_eq!(summon_target(&before,&line),None);
        paint(&mut before,(638,358,642,362),STONE);
        assert_ne!(summon_target(&before,&after),Some((640,360)));
    }

    #[test]
    fn uses_paired_transition_on_a_gradient_outside_the_floor_palette() {
        let (mut before, mut after, free) = blue_only_frames();
        let w = before.size[0];
        for (i, (a, b)) in before.pixels.iter_mut().zip(after.pixels.iter_mut()).enumerate() {
            let v = ((i % w) % 35) as u8;
            if *a == FLOOR {
                *a = Color32::from_rgb(52 + v, 125 + v, 10 + v);
                assert!(!floor(*a));
            }
            if *b != FLOOR && *b != *a {
                *b = Color32::from_rgb(61 + v, 68 + v, 115 + v);
            } else {
                *b = *a;
            }
        }
        let mut report = String::new();
        assert!(super::summon_target(&before, &after, |s| report = s.to_owned())
            .is_some_and(|p| free.contains(&p)));
        assert!(report.contains("transition_core_misses="));
        assert_eq!(summon_target(&after, &after), None);
    }

    #[test]
    fn accepts_live_olive_movement_gradient_but_rejects_stale_preview_and_obstacles() {
        let (before, mut after, free) = blue_only_frames();
        let mut green = before.clone();
        for (i, pixel) in green.pixels.iter_mut().enumerate() {
            if *pixel == FLOOR {
                let v = ((i % green.size[0]) % 27) as u8;
                *pixel = Color32::from_rgb(73 + v, 157 + v, 17 + v);
            }
            if after.pixels[i] == FLOOR {
                after.pixels[i] = *pixel;
            }
        }
        let mut report = String::new();
        let target = super::summon_target(&green, &after, |s| report = s.to_owned());
        assert!(target.is_some_and(|p| free.contains(&p)));
        assert_eq!(report.matches(" eligible]").count(), 11);
        assert!(report.contains("before_not_floor"));
        assert_eq!(summon_target(&after, &after), None);
    }

    #[test]
    fn accepts_measured_olive_floor_and_muted_blue_but_not_stale_or_obstructed_tiles() {
        let (mut before,mut after,free)=blue_only_frames();
        for p in &mut before.pixels {if *p==FLOOR {*p=Color32::from_rgb(186,184,89);}}
        for (i,p) in after.pixels.iter_mut().enumerate(){
            if *p==BLUE {*p=if i%2==0{Color32::from_rgb(54,67,140)}else{Color32::from_rgb(89,100,128)};}
        }
        let mut report=String::new();
        let target=super::summon_target(&before,&after,|s|report=s.to_owned()).unwrap();
        assert!(free.contains(&target));
        assert_eq!(report.matches(" eligible]").count(),11);
        assert_eq!(summon_target(&after,&after),None);
    }

    #[test]
    fn selects_measured_green_floor_but_rejects_other_green_and_stale_blue() {
        let (before, after, free)=blue_only_frames();
        for shade in [Color32::from_rgb(97,189,80),Color32::from_rgb(101,193,84)] {
            let mut green=before.clone();
            let rim=Color32::from_rgb(55,172,28);
            for (index,p) in green.pixels.iter_mut().enumerate() {
                if *p==FLOOR {*p=if index%3==0 {rim} else {shade};}
            }
            let mut report=String::new();
            let target=super::summon_target(&green,&after,|s|report=s.to_owned());
            assert!(free.contains(&target.expect("sol vert mesuré dans le journal")));
            assert_eq!(report.matches(" eligible]").count(),11);
            assert!(report.contains("core_misses=") && report.contains("before_blue=0"));
        }
        let unrelated=ColorImage::new(before.size,Color32::from_rgb(60,193,85));
        assert_eq!(summon_target(&unrelated,&after),None);
        assert_eq!(summon_target(&after,&after),None);
    }

    #[test]
    fn accepts_sparse_floor_rim_noise_but_not_core_obstacles_or_stale_blue() {
        let (before, after)=invocation_frames();
        let mut textured=before.clone();
        for (x,y) in [(615,360),(640,348),(665,360),(640,372),(630,352)] {
            textured.pixels[y*1280+x]=STONE;
        }
        assert_eq!(summon_target(&textured,&after),Some((640,360)));
        for (x,y) in [(640,360),(633,359)] {textured.pixels[y*1280+x]=STONE;}
        assert_eq!(summon_target(&textured,&after),Some((671,376)));
        let mut stale=String::new();
        assert_eq!(super::summon_target(&after,&after,|s|stale=s.to_owned()),None);
        assert!(stale.contains("before_blue=") && stale.contains("center_rgb=66,85,162"));
    }

    pub(crate) fn corner_grid() -> (ColorImage, ColorImage) {
        let (before, mut after) = dim_grid();
        // Keep only the lower half of the two neighboring diamonds.
        after.pixels[..164*640].copy_from_slice(&before.pixels[..164*640]);
        (before,after)
    }

    pub(crate) fn dim_grid() -> (ColorImage, ColorImage) {
        let before = ColorImage::new([640, 360], Color32::from_rgb(186, 184, 89));
        let mut after = before.clone();
        let dim = Color32::from_rgb(35, 46, 75);
        for p in [(320, 180), (289, 164), (351, 164)] {
            diamond(&mut after, p, 27, 13, dim);
        }
        (before, after)
    }

    #[test]
    fn preserves_clear_and_olive_targets_without_fallback() {
        for (ground, tint) in [
            (
                Color32::from_rgb(210, 230, 218),
                Color32::from_rgb(72, 90, 162),
            ),
            (
                Color32::from_rgb(186, 184, 89),
                Color32::from_rgb(89, 100, 128),
            ),
        ] {
            let before = ColorImage::new([640, 360], ground);
            let mut after = before.clone();
            for p in [(320, 180), (351, 196)] {
                diamond(&mut after, p, 27, 13, tint);
            }
            assert_eq!(
                super::summon_target(&before, &after, |report| {
                    assert!(!report.contains("adaptive="));
                }),
                Some((320, 180))
            );
        }
    }

    #[test]
    fn dark_grid_needs_two_changed_axes_and_no_previous_preview() {
        let (before, after) = dim_grid();
        assert!(!placement_zone(&after));
        assert_eq!(super::summon_preview_centers(&after).len(), 3);
        assert_eq!(summon_target(&before, &after), Some((320, 180)));
        let mut prior = before.clone();
        diamond(
            &mut prior,
            (289, 164),
            27,
            13,
            Color32::from_rgb(35, 46, 75),
        );
        assert_eq!(summon_target(&prior, &after), None);
        let mut bright = after.clone();
        for p in [(320, 180), (289, 164), (351, 164)] {
            diamond(&mut bright, p, 27, 13, BLUE);
        }
        assert_eq!(summon_target(&after, &bright), None);
        let mut blocked = after.clone();
        blocked.pixels[180 * 640 + 321] = STONE;
        assert_eq!(summon_target(&before, &blocked), None);
    }

    #[test]
    fn mixed_brightness_grid_keeps_the_dim_target_in_click_checks() {
        let (_, mut after) = dim_grid();
        for p in [(289, 164), (351, 164)] {
            diamond(&mut after, p, 27, 13, BLUE);
        }
        let centers = super::summon_preview_centers(&after);
        assert_eq!(centers.len(), 3);
        assert!(centers.contains(&(320, 180)));
    }

    #[test]
    fn movement_gradient_requires_a_clear_core_and_matching_witnesses() {
        let (mut before, mut after) = dim_grid();
        for (i, p) in before.pixels.iter_mut().enumerate() {
            let v = ((i % 640) % 35) as u8;
            *p = Color32::from_rgb(65 + v, 174 + v / 2, 36 + v / 2);
        }
        // A dark overlay isolates the fallback from the legacy olive transition.
        for (old, new) in before.pixels.iter().zip(&mut after.pixels) {
            if !shaded_blue(*new) {
                *new = *old;
            }
        }
        assert!(super::scan_grid(&before, &after, false).0.is_none());
        assert_eq!(summon_target(&before, &after), Some((320, 180)));
        for (x, y) in [(325, 180), (289, 164), (351, 164)] {
            let mut occupied = before.clone();
            occupied.pixels[y * 640 + x] = STONE;
            assert_eq!(summon_target(&occupied, &after), None);
        }
    }

    #[test]
    fn refuses_single_unconfirmed_diamond_and_inconsistent_images() {
        let before = ColorImage::new([1280, 720], FLOOR);
        let mut after = before.clone();
        diamond(&mut after, (640, 360), 27, 13, BLUE);
        assert_eq!(summon_target(&before, &after), None);
        let truncated = ColorImage {
            size: before.size,
            pixels: vec![FLOOR],
        };
        assert_eq!(summon_target(&truncated, &after), None);
        assert_eq!(
            summon_target(&before, &ColorImage::new([240, 179], BLUE)),
            None
        );
    }
}

/// Without a button we only need presence to keep a pending spell alive.
/// Avoid a second full-frame mask when the normal grid is already visible.
pub fn has_summon_preview(image: &ColorImage) -> bool {
    valid(image)
        && (!preview_tiles(image, resembles_summon_blue).is_empty()
            || !preview_tiles(image, shaded_blue).is_empty())
}

/// Read-only preview: match the interior of a diamond and its grid neighbors.
/// This deliberately does not assert that the spell was selected or can be cast.
pub fn summon_preview_centers(image: &ColorImage) -> Vec<(i32, i32)> {
    if !valid(image) {
        return Vec::new();
    }
    // Keep the original coordinates when both masks see the same cell.
    // The post-click check must also see dim cells in a mixed grid.
    let mut tiles = preview_tiles(image, resembles_summon_blue);
    for tile in preview_tiles(image, shaded_blue) {
        let (x, y) = tile.center();
        if !tiles.iter().any(|existing| {
            let (a, b) = existing.center();
            (x - a).abs() <= tile.width() as f32 * 0.20
                && (y - b).abs() <= tile.height() as f32 * 0.20
        }) {
            tiles.push(tile);
        }
    }
    tiles
        .into_iter()
        .map(|tile| {
            let (x, y) = tile.center();
            (x.round() as i32, y.round() as i32)
        })
        .collect()
}

fn preview_tiles(image: &ColorImage, preview: fn(Color32) -> bool) -> Vec<Bounds> {
    let [w, h] = image.size;
    let tiles: Vec<_> = components(image, preview)
        .filter(|&tile| {
            if summon_rejection(image.size, tile).is_some()
                || tile.left == 0
                || tile.top == 0
                || tile.right + 1 == w
                || tile.bottom + 1 == h
            {
                return false;
            }
            let (cx, cy) = tile.center();
            let (rx, ry) = (
                (tile.width() - 1) as f32 / 2.0,
                (tile.height() - 1) as f32 / 2.0,
            );
            let (mut covered, mut total) = (0, 0);
            for y in tile.top..=tile.bottom {
                for x in tile.left..=tile.right {
                    let radius = (x as f32 - cx).abs() / rx + (y as f32 - cy).abs() / ry;
                    if radius <= 0.85 {
                        total += 1;
                        covered += usize::from(preview(image.pixels[y * w + x]));
                    }
                }
            }
            total > 0 && covered * 100 >= total * 96 && preview(center_color(image, tile))
        })
        .collect();
    tiles
        .iter()
        .copied()
        .filter(|&tile| {
            tiles
                .iter()
                .copied()
                .any(|other| grid_neighbors(image.size, tile, other))
        })
        .collect()
}

/// Return the center of a newly painted, unobstructed diamond with grid evidence.
/// Compare against the floor *before* selection, so blue cannot hide occupation.
pub fn summon_target(
    before: &ColorImage,
    after: &ColorImage,
    log: impl FnOnce(&str),
) -> Option<(i32, i32)> {
    if before.size != after.size || !valid(before) || !valid(after) {
        log(&format!(
            "components=0 invalid_frames before={:?} after={:?}",
            before.size, after.size
        ));
        return None;
    }
    let (target, mut report) = scan_grid(before, after, false);
    let selected = if target.is_none() && before.pixels != after.pixels {
        let (fallback, detail) = scan_grid(before, after, true);
        let _ = write!(report, " adaptive={detail}");
        fallback
    } else {
        target
    };
    let _ = write!(report, " selected={selected:?}");
    log(&report);
    selected
}

fn scan_grid(
    before: &ColorImage,
    after: &ColorImage,
    adaptive: bool,
) -> (Option<(i32, i32)>, String) {
    let [w, h] = after.size;
    let mask = if adaptive {
        shaded_blue
    } else {
        resembles_summon_blue
    };
    let components: Vec<_> = components(after, mask)
        .map(|tile| (tile, summon_rejection(after.size, tile)))
        .collect();
    // A painted but occupied tile is still grid evidence. Check occupancy
    // only after finding neighbors, and only on the candidate to click.
    let tiles: Vec<_> = components
        .iter()
        .filter_map(|&(t, r)| r.is_none().then_some(t))
        .collect();
    let mut report = format!("components={} frame={w}x{h}", components.len());
    let mut best = None;
    let rank = |(x, y): (i32, i32)| {
        (
            geo::center_distance_key([w, h], x as usize, y as usize),
            y,
            x,
        )
    };
    for (tile, rejection) in components {
        let (x, y) = tile.center();
        let center = (x.round() as i32, y.round() as i32);
        let neighbors: Vec<_> = if rejection.is_none() {
            tiles
                .iter()
                .copied()
                .filter(|&other| grid_neighbors(after.size, tile, other))
                .collect()
        } else {
            Vec::new()
        };
        let (reason, detail) = if let Some(reason) = rejection {
            (reason, String::new())
        } else if neighbors.is_empty() {
            ("no_neighbor", String::new())
        } else if let Err(detail) = free_diamond(before, after, tile, &neighbors, adaptive) {
            ("free_diamond=false", detail)
        } else {
            if best.is_none_or(|previous| rank(center) < rank(previous)) {
                best = Some(center);
            }
            ("eligible", String::new())
        };
        let _ = write!(
            report,
            " [{:.1},{:.1} {}x{} aspect={:.2} fill={:.2} {reason}",
            x,
            y,
            tile.width(),
            tile.height(),
            tile.aspect(),
            tile.fill()
        );
        if !detail.is_empty() {
            let _ = write!(report, ":{detail}");
        }
        report.push(']');
    }
    (best, report)
}
