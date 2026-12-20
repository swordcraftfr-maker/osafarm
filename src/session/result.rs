use super::{spawn_ocr, Duration, Instant};
use eframe::egui::{Color32, ColorImage};
use std::sync::mpsc::Receiver;

fn dark(c: Color32) -> bool {
    c.r() < 64 && c.g() < 64 && c.b() < 98
}
fn header(c: Color32) -> bool {
    (62..=111).contains(&c.r())
        && c.g().abs_diff(c.r()) < 16
        && (14..=46).contains(&c.b().saturating_sub(c.r()))
}
fn gold(c: Color32) -> bool {
    c.r() > 175
        && c.g() > 105
        && c.r().saturating_sub(c.b()) > 90
        && c.g().saturating_sub(c.b()) > 55
}

// Find the horizontal separator under the ribbon, then check both ends of
// the header and the diagonals of its close glyph. All offsets are relative
// to the measured panel width, not the desktop or client resolution.
pub(super) fn close_point(image: &ColorImage) -> Option<(i32, i32)> {
    let [w, h] = image.size;
    if w < 220 || h < 100 || w.checked_mul(h) != Some(image.pixels.len()) {
        return None;
    }
    let at = |x: usize, y: usize| image.pixels[y * w + x];
    for y in (16..h - 30).step_by(2) {
        let mut x = 0;
        while x < w {
            if !dark(at(x, y)) {
                x += 4;
                continue;
            }
            let mut l = x;
            while l > 0 && dark(at(l - 1, y)) {
                l -= 1;
            }
            while x < w && dark(at(x, y)) {
                x += 3;
            }
            let mut r = x.min(w);
            while r > l && !dark(at(r - 1, y)) {
                r -= 1;
            }
            let width = r - l;
            if !(220..=1600).contains(&width) || l == 0 || r == w {
                continue;
            }
            let u = |n: usize| (n * width + 267) / 534;
            if y < u(55) || y + u(94) >= h {
                continue;
            }
            let row = y - u(12);
            if ![50, 100, 430, 480]
                .iter()
                .all(|&a| header(at(l + u(a), row)))
            {
                continue;
            }
            let mut boundary = y;
            while boundary > row && dark(at(l + u(100), boundary - 1)) {
                boundary -= 1;
            }
            let cy = boundary - u(18);
            let cx = r - u(19);
            if (0..10)
                .filter(|i| dark(at(l + u(35 + i * 50), y + u(92))))
                .count()
                < 7
            {
                continue;
            }
            let mut yellow = 0;
            let mut ink = 0;
            for dy in (u(16)..=u(36)).step_by(2) {
                for dx in (u(177)..u(357)).step_by(2) {
                    let p = at(l + dx, boundary - dy);
                    yellow += usize::from(gold(p));
                    ink += usize::from(p.r() > 200 && p.g() > 190 && p.b() > 165);
                }
            }
            if yellow < u(70) * u(2) || ink < u(8) {
                continue;
            }
            let radius = u(6).max(3);
            let bright = |x, y| {
                let p = at(x, y);
                p.r() > 119 && p.g() > 119 && p.b() > 130
            };
            for yy in cy.saturating_sub(2)..=cy + 2 {
                for xx in cx - 2..=cx + 2 {
                    let mut hits = [0, 0];
                    for d in 0..=2 * radius {
                        let px = xx + d - radius;
                        for (i, py) in [yy + d - radius, yy + radius - d].into_iter().enumerate() {
                            if (py - 1..=py + 1).any(|v| bright(px, v)) {
                                hits[i] += 1;
                            }
                        }
                    }
                    if hits.into_iter().all(|v| v * 4 >= (2 * radius + 1) * 3)
                        && [
                            at(xx - radius, yy),
                            at(xx + radius, yy),
                            at(xx, yy - radius),
                            at(xx, yy + radius),
                        ]
                        .into_iter()
                        .all(header)
                    {
                        return Some((xx as i32, yy as i32));
                    }
                }
            }
        }
    }
    None
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) struct Stamp {
    minute: u16,
    count: usize,
}
impl Stamp {
    pub fn label(self) -> String {
        format!(
            "{:02}:{:02} · occurrence {}",
            self.minute / 60,
            self.minute % 60,
            self.count
        )
    }
    fn newer(self, old: Self) -> bool {
        let elapsed = (self.minute + 1440 - old.minute) % 1440;
        (elapsed == 0 && self.count > old.count) || (1..=720).contains(&elapsed)
    }
}

fn parse(text: &str) -> Option<Stamp> {
    let mut last: Option<Stamp> = None;
    for line in text.lines() {
        let line = line.to_lowercase().replace(['é', 'è', 'ê'], "e");
        let Some((prefix, message)) = line.split_once(']') else {
            continue;
        };
        let Some((_, time)) = prefix.rsplit_once('[') else {
            continue;
        };
        let Some((h, m)) = time.trim().split_once(':') else {
            continue;
        };
        if h.len() != 2 || m.len() != 2 {
            continue;
        }
        let (Ok(h), Ok(m)) = (h.parse::<u16>(), m.parse::<u16>()) else {
            continue;
        };
        let letters: String = message.chars().filter(char::is_ascii_alphabetic).collect();
        if h >= 24
            || m >= 60
            || !letters.starts_with("combattermine")
            || !letters.contains("findecombat")
        {
            continue;
        }
        let minute = 60 * h + m;
        last = Some(Stamp {
            minute,
            count: 1 + last.filter(|s| s.minute == minute).map_or(0, |s| s.count),
        });
    }
    last
}

// Keep timestamps and counts only. No raw chat is logged or written to disk.
fn chat_mask(image: &ColorImage) -> Vec<u8> {
    let [w, h] = image.size;
    let width = if w < 600 {
        w
    } else {
        (w * 43 / 100).clamp(420, 760).min(w)
    };
    let height = if h < 200 {
        h
    } else {
        (h / 5).clamp(110, 320).min(h)
    };
    let scale = if width < 580 { 3 } else { 2 };
    let mut bytes = format!("P5\n{} {}\n255\n", width * scale, height * scale).into_bytes();
    for y in h - height..h {
        let offset = bytes.len();
        for c in &image.pixels[y * w..y * w + width] {
            let grey = (u16::from(c.r()) * 3 + u16::from(c.g()) * 6 + u16::from(c.b())) / 10;
            bytes.extend(std::iter::repeat_n(255 - grey as u8, scale));
        }
        for _ in 1..scale {
            bytes.extend_from_within(offset..offset + width * scale);
        }
    }
    bytes
}

#[derive(Default)]
pub(super) struct Chat {
    job: Option<Receiver<Result<Option<Stamp>, String>>>,
    at: Option<Instant>,
    missing_since: Option<Instant>,
    initialized: bool,
    baseline: Option<Stamp>,
    pending: Option<Stamp>,
    pub status: String,
}
impl Chat {
    fn observe(&mut self, current: Option<Stamp>) -> bool {
        if !self.initialized {
            self.initialized = true;
            self.baseline = current;
        }
        let fresh = current.filter(|s| self.baseline.is_none_or(|old| s.newer(old)));
        self.status = current.map_or_else(|| "Aucune fin horodatée lisible".into(), Stamp::label);
        if fresh.is_some() && self.pending == fresh {
            self.baseline = fresh;
            self.pending = None;
            return true;
        }
        self.pending = fresh;
        false
    }

    // Give the second reading a short bounded window when the HUD disappears.
    pub fn waiting(&self) -> bool {
        self.missing_since
            .is_some_and(|at| at.elapsed() < Duration::from_secs(2))
            && (self.pending.is_some() || self.job.is_some())
    }

    pub fn tick(&mut self, image: &ColorImage, missing: bool) -> bool {
        if missing {
            self.missing_since.get_or_insert_with(Instant::now);
        } else {
            self.missing_since = None;
        }
        if let Some(rx) = &self.job {
            match rx.try_recv() {
                Ok(Ok(stamp)) => {
                    self.job = None;
                    let had_reference = self.baseline.is_some();
                    if self.observe(stamp) && (had_reference || missing) {
                        return true;
                    }
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => return false,
                _ => {
                    self.job = None;
                    self.pending = None;
                    self.status = "OCR du chat indisponible".into();
                }
            }
        }
        if self
            .at
            .is_none_or(|t| t.elapsed() >= Duration::from_millis(if missing { 250 } else { 950 }))
            && image.size[0] > 0
            && image.size[1] > 0
            && image.size[0].checked_mul(image.size[1]) == Some(image.pixels.len())
        {
            self.at = Some(Instant::now());
            let bytes = chat_mask(image);
            self.job = spawn_ocr(move || {
                crate::character_ocr::read(&bytes, false, "6").map(|text| parse(&text))
            })
            .ok();
        }
        false
    }
}

#[derive(Default)]
pub(super) struct Dialog {
    pub position: Option<(i32, i32)>,
    pub frames: u8,
    pub absent: u8,
    pub attempts: u8,
    pub sent: Option<Instant>,
}
impl Dialog {
    pub fn see(&mut self, point: Option<(i32, i32)>) {
        self.frames = if self.position == point {
            self.frames.saturating_add(1)
        } else {
            1
        };
        self.position = point;
        self.absent = 0;
    }
    pub fn due(&self) -> bool {
        self.attempts < 2
            && self
                .sent
                .is_none_or(|t| t.elapsed() >= Duration::from_millis(1200))
    }
}
#[cfg(test)]
mod tests {
    use super::super::{CombatInput, Session};
    use super::*;

    #[test]
    fn repeated_messages_need_two_reads_then_are_consumed() {
        let line = "[00:49] Combat terminé (ouvrir l’écran de Fin de combat).\n";
        let mut chat = Chat::default();
        assert!(!chat.observe(parse(line)));
        let more = parse(&line.repeat(2));
        assert!(!chat.observe(more));
        assert!(!chat.observe(None));
        assert!(!chat.observe(more));
        assert!(chat.observe(more));
        assert!(!chat.observe(more));
        assert!(!chat.observe(more));
        assert_eq!(
            parse(&(line.repeat(3) + &line.replace("49", "50").repeat(2))),
            Some(Stamp {
                minute: 50,
                count: 2
            })
        );
    }
    #[test]
    fn reject_invalid_time_truncated_text_and_player_messages() {
        for s in [
            "[24:02] Combat termine fin de combat",
            "[09:60] Combat termine fin de combat",
            "[09:00] Combat terminé",
            "[19:00] Bob : Combat terminé fin de combat",
            "Combat terminé fin de combat",
        ] {
            assert_eq!(parse(s), None);
        }
        let before = parse("[23:59] Combat termine (ouvrir l'ecran de Fin de combat)").unwrap();
        let after = parse("[00:00] Combat terminé (ouvrir l'écran de Fin de combat)").unwrap();
        assert!(after.newer(before));
        assert!(!before.newer(after));
    }
    fn panel(cross: bool) -> ColorImage {
        let mut image = ColorImage::new([708, 322], Color32::from_rgb(150, 143, 80));
        let mut block = |x: std::ops::Range<usize>, y: std::ops::Range<usize>, color| {
            for row in y {
                image.pixels[row * 708 + x.start..row * 708 + x.end].fill(color);
            }
        };
        block(34..568, 89..262, Color32::from_rgb(22, 22, 36));
        block(34..568, 55..89, Color32::from_rgb(84, 84, 114));
        block(200..401, 45..76, Color32::from_rgb(235, 185, 35));
        block(266..329, 55..65, Color32::WHITE);
        if cross {
            for i in 0..13 {
                for y in [65 + i, 77 - i] {
                    block(543 + i..544 + i, y..y + 1, Color32::from_rgb(164, 164, 193));
                }
            }
        }
        image
    }
    #[test]
    fn chat_ends_grey_turn_without_clicking_or_reusing_old_line() {
        let mut s = Session::new(1);
        s.observe_combat(true, false, true, false);
        s.engage_armed = true;
        let img = crate::combat_vision::tests::grey_action_frame();
        let initial = Stamp {
            minute: 49,
            count: 3,
        };
        let latest = Stamp {
            minute: 50,
            count: 2,
        };
        assert!(!s.chat.observe(Some(initial)));
        for (reading, active) in [(initial, true), (latest, true), (latest, false)] {
            let (tx, rx) = std::sync::mpsc::channel();
            tx.send(Ok(Some(reading))).unwrap();
            s.chat.at = Some(Instant::now());
            s.chat.job = Some(rx);
            assert!(
                !s.farm_frame(1, &img, &Default::default(), true, &|_, _, _| panic!(
                    "entrée sans fenêtre"
                ))
            );
            assert_eq!(s.in_combat, active);
        }
        assert!(s.last_end.contains("00:50"));
        assert!(!s.result_seen);
    }

    #[test]
    fn require_both_diagonals_and_ribbon() {
        assert!(close_point(&panel(false)).is_none());
        let mut img = panel(true);
        let (x, y) = close_point(&img).unwrap();
        assert!(x.abs_diff(549) <= 2 && y.abs_diff(71) <= 2);
        img.pixels[45 * 708..55 * 708].fill(Color32::BLACK);
        for y in 55..76 {
            img.pixels[y * 708 + 200..y * 708 + 401].fill(Color32::BLACK);
        }
        assert_eq!(close_point(&img), None);
    }
    #[test]
    fn result_blocks_actions_until_gone_and_retries_only_once() {
        let mut s = Session::new(1);
        s.engage_armed = true;
        s.observe_combat(true, false, true, false);
        let img = panel(true);
        let clicks = std::cell::Cell::new(0);
        let send = |_: &crate::input::Diagnostic, _: isize, action: CombatInput<'_>| {
            assert!(
                matches!(action,CombatInput::Click(x,y) if x.abs_diff(549)<=2 && y.abs_diff(71)<=2)
            );
            clicks.set(clicks.get() + 1);
            Ok(())
        };
        let keys = Default::default();
        assert!(!s.farm_frame(1, &img, &keys, true, &send));
        assert_eq!(clicks.get(), 0);
        assert!(!s.farm_frame(1, &img, &keys, false, &send));
        assert!(!s.in_combat && s.result_seen);
        assert_eq!(clicks.get(), 0);
        for _ in 0..2 {
            assert!(!s.farm_frame(1, &img, &keys, true, &send));
        }
        assert_eq!(clicks.get(), 1);
        for _ in 0..3 {
            s.dialog.sent = Some(Instant::now() - Duration::from_secs(2));
            assert!(!s.farm_frame(1, &img, &keys, true, &send));
        }
        assert_eq!(clicks.get(), 2);
        let empty = ColorImage::new([708, 322], Color32::from_rgb(120, 130, 140));
        for expected in [true, false] {
            assert!(!s.farm_frame(1, &empty, &keys, true, &send));
            assert_eq!(s.result_seen, expected);
        }
    }
}
