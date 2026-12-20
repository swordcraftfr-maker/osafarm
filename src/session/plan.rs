use super::{valid_spell_rect, Detector, Session};
use eframe::egui;
use serde::{Deserialize, Serialize};
use std::fs;

#[derive(Clone, Default, Serialize, Deserialize)]
struct Counts {
    manual: Option<u8>,
    estimated: u8,
}
impl Counts {
    fn total(&self) -> u8 {
        self.manual
            .unwrap_or_default()
            .saturating_add(self.estimated)
    }
    fn label(&self) -> String {
        match (self.manual, self.estimated) {
            (None, 0) => "Non vérifié".into(),
            (Some(n), 0) => format!("{n} confirmé(s)"),
            _ => format!("≈ {} estimé(s)", self.total()),
        }
    }
}

#[derive(Clone, Default, Serialize, Deserialize)]
struct Spell {
    name: String,
    goal: u8,
    counts: Counts,
}
impl Spell {
    fn reached(&self) -> bool {
        self.goal > 0 && self.counts.total() >= self.goal
    }
    fn name(&self, i: usize) -> String {
        if self.name.trim().is_empty() {
            format!("Sort {}", i + 1)
        } else {
            self.name.clone()
        }
    }
}

#[derive(Default)]
pub(super) struct Plan {
    spells: [Spell; 24],
    number: u64,
    message: String,
}
impl Plan {
    pub fn new(number: u64) -> Self {
        Self {
            number,
            ..Default::default()
        }
    }
    pub fn reset(&mut self) {
        for spell in &mut self.spells {
            spell.counts = Counts::default();
        }
    }
    pub fn estimate(&mut self, i: usize) {
        let n = &mut self.spells[i].counts.estimated;
        *n = n.saturating_add(1);
    }
    pub fn fulfilled(&self) -> u32 {
        self.spells
            .iter()
            .enumerate()
            .fold(0, |bits, (i, s)| bits | (u32::from(s.reached()) << i))
    }
}

#[derive(Serialize, Deserialize)]
struct Profile {
    version: u8,
    spells: [Spell; 24],
    order: [usize; 24],
    mask: u32,
    detector: Detector,
    icons: Vec<String>,
    rect: Option<(usize, usize, usize, usize)>,
    size: Option<[usize; 2]>,
}
impl Profile {
    fn validate(&self) -> Result<(), String> {
        let mut order = self.order;
        order.sort_unstable();
        if self.version != 1
            || order != std::array::from_fn(|i| i)
            || self.mask >> 24 != 0
            || self.spells.iter().any(|s| s.name.chars().count() > 40)
        {
            return Err("Version, nom ou ordre des sorts incorrect".into());
        }
        if let Detector::Tint { hue, tolerance } = self.detector {
            if !(195..=265).contains(&hue) || !(5..=40).contains(&tolerance) {
                return Err("Teinte invalide".into());
            }
        }
        match (self.rect, self.size) {
            (None, None) if self.icons.is_empty() => Ok(()),
            (Some((x, y, r, b)), Some(size))
                if size.into_iter().all(|v| v > 0 && v <= 32768)
                    && x < r
                    && y < b
                    && r <= size[0]
                    && b <= size[1]
                    && valid_spell_rect(size, (x as i32, y as i32), (r as i32, b as i32))
                    && self.icons.len() == 24
                    && self.icons.iter().all(|s| {
                        s.len() == 21 * 21 * 6 && s.bytes().all(|v| v.is_ascii_hexdigit())
                    }) =>
            {
                Ok(())
            }
            _ => Err("Calibration incomplète ou hors limites".into()),
        }
    }
}

impl Session {
    fn encode_plan(&self) -> Result<Vec<u8>, String> {
        let profile = Profile {
            version: 1,
            spells: self.plan.spells.clone(),
            order: self.invocation_order,
            mask: self.invocation_mask,
            detector: self.detector,
            icons: self.spell_icons.clone(),
            rect: self.spell_rect,
            size: self.spell_calibration_size,
        };
        profile
            .validate()
            .and_then(|_| serde_json::to_vec_pretty(&profile).map_err(|e| e.to_string()))
    }
    fn apply_plan(&mut self, data: &[u8]) -> Result<(), String> {
        let p: Profile = serde_json::from_slice(data).map_err(|e| e.to_string())?;
        p.validate()?;
        self.pause();
        self.invocation_pending = None;
        self.invocation_attempted = 0;
        self.invocation_no_target = None;
        self.grey_spell_slots = 0;
        self.spell_snapshot = None;
        self.summon_preview = None;
        self.diagnostic_before = None;
        self.plan.spells = p.spells;
        self.invocation_order = p.order;
        self.invocation_mask = p.mask;
        self.detector = p.detector;
        self.spell_icons = p.icons;
        self.spell_rect = p.rect;
        self.spell_calibration_size = p.size;
        Ok(())
    }
    fn profile_file(&mut self, save: bool) -> Result<String, String> {
        let dir = crate::paths::base().join("profiles");
        let path = dir.join(format!("combat-{}.json", self.plan.number));
        if save {
            let bytes = self.encode_plan()?;
            let tmp = path.with_extension("json.tmp");
            fs::create_dir_all(&dir)
                .and_then(|_| fs::write(&tmp, bytes))
                .and_then(|_| fs::rename(tmp, &path))
                .map_err(|e| e.to_string())?;
            Ok(format!("Enregistré · {}", path.display()))
        } else {
            self.apply_plan(&fs::read(&path).map_err(|e| e.to_string())?)?;
            Ok(format!(
                "Chargé · {} · session en pause, vérifie les raccourcis",
                path.display()
            ))
        }
    }

    fn result_ui(&self, ui: &mut egui::Ui) {
        if !self.last_end.is_empty() {
            ui.label(format!("Dernière fin · {}", self.last_end));
        }
        if self.in_combat {
            ui.small(format!(
                "Chat · {}",
                if self.chat.status.is_empty() {
                    "Lecture en cours"
                } else {
                    &self.chat.status
                }
            ));
        }
    }
    pub fn overview_ui(&self, ui: &mut egui::Ui) {
        ui.heading(if self.in_combat {
            "Combat en cours"
        } else if self.result_seen {
            "Résultat ouvert"
        } else {
            "Hors combat"
        });
        ui.label(self.farm_status());
        self.result_ui(ui);
        ui.separator();
        ui.heading(if self.in_combat {
            "Invocations"
        } else {
            "Invocations · dernier état"
        });
        if self.invocation_mask == 0 {
            ui.label("Sélectionne les sorts dans Combat.");
        }
        egui::Grid::new("summary").striped(true).show(ui, |ui| {
            for i in self.invocation_order {
                if self.invocation_mask & (1 << i) == 0 {
                    continue;
                }
                let s = &self.plan.spells[i];
                ui.strong(s.name(i));
                ui.label(s.counts.label());
                if s.goal == 0 {
                    ui.label("Sans limite");
                } else {
                    ui.add(
                        egui::ProgressBar::new(s.counts.total() as f32 / s.goal as f32)
                            .desired_width(170.)
                            .text(format!("{} / {}", s.counts.total(), s.goal)),
                    );
                }
                ui.end_row();
            }
        });
    }

    pub(super) fn plan_ui(&mut self, ui: &mut egui::Ui, keys: &crate::shortcuts::Profile) {
        self.result_ui(ui);
        ui.separator();
        ui.heading("Invocations par combat");
        let editable = self.invocation_pending.is_none() && self.click_check.is_none();
        if !editable {
            ui.label("Ciblage en cours · modification suspendue");
        }
        ui.add_enabled_ui(editable, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label("Profil");
                ui.add(egui::DragValue::new(&mut self.plan.number).range(1..=9999));
                for (save, label) in [(true, "Sauvegarder"), (false, "Charger et mettre en pause")]
                {
                    if ui.button(label).clicked() {
                        self.plan.message = self
                            .profile_file(save)
                            .unwrap_or_else(|e| format!("Erreur · {e}"));
                    }
                }
                if ui.button("Réinitialiser les compteurs").clicked() {
                    self.plan.reset();
                }
            });
            if !self.plan.message.is_empty() {
                ui.small(&self.plan.message);
            }
            ui.collapsing("Choisir les sorts d’invocation", |ui| {
                for row in 0..2 {
                    ui.horizontal_wrapped(|ui| {
                        for i in row * 12..row * 12 + 12 {
                            let mut on = self.invocation_mask & (1 << i) != 0;
                            if ui
                                .add_enabled(
                                    on || !keys.spell_key(i).trim().is_empty(),
                                    egui::Checkbox::new(&mut on, (i + 1).to_string()),
                                )
                                .changed()
                            {
                                self.invocation_mask ^= 1 << i;
                            }
                        }
                    });
                }
            });
            let slots: Vec<_> = self
                .invocation_order
                .iter()
                .copied()
                .enumerate()
                .filter(|&(_, i)| self.invocation_mask & (1 << i) != 0)
                .collect();
            if slots.is_empty() {
                ui.label("Choisis un sort associé à un raccourci.");
                return;
            }
            ui.small("Objectif 0 = sans limite. Les estimations comptent pour la limite.");
            ui.small("Corrige le nombre observé ou clique sur Confirmer s’il est juste.");
            egui::ScrollArea::horizontal()
                .id_salt("spell_table")
                .show(ui, |ui| {
                    egui::Grid::new("plan").striped(true).show(ui, |ui| {
                        for label in [
                            "Priorité",
                            "Sort · touche",
                            "Créature",
                            "Objectif",
                            "État",
                            "Présents",
                            "Action",
                        ] {
                            ui.strong(label);
                        }
                        ui.end_row();
                        for (rank, &(idx, i)) in slots.iter().enumerate() {
                            ui.horizontal(|ui| {
                                if ui.add_enabled(rank > 0, egui::Button::new("↑")).clicked() {
                                    self.invocation_order.swap(idx, slots[rank - 1].0);
                                }
                                if ui
                                    .add_enabled(rank + 1 < slots.len(), egui::Button::new("↓"))
                                    .clicked()
                                {
                                    self.invocation_order.swap(idx, slots[rank + 1].0);
                                }
                            });
                            let spell = &mut self.plan.spells[i];
                            ui.label(format!("{} · {}", i + 1, keys.spell_key(i)));
                            ui.add(
                                egui::TextEdit::singleline(&mut spell.name)
                                    .desired_width(120.)
                                    .hint_text("Nom")
                                    .char_limit(40),
                            );
                            ui.add(egui::DragValue::new(&mut spell.goal));
                            let color = if spell.reached() {
                                egui::Color32::from_rgb(89, 215, 181)
                            } else {
                                ui.visuals().text_color()
                            };
                            let state = if spell.reached() {
                                format!("{} · atteint", spell.counts.label())
                            } else if self
                                .invocation_pending
                                .as_ref()
                                .is_some_and(|(_, slot, _)| *slot == i)
                            {
                                "Ciblage…".into()
                            } else if self.click_check.is_some_and(|c| c.slot == i) {
                                "Vérification…".into()
                            } else if self.invocation_no_target == Some(i) {
                                "Aucune case".into()
                            } else {
                                spell.counts.label()
                            };
                            let state = if spell.goal > 0 && !spell.reached() {
                                format!("{state} · reste {}", spell.goal - spell.counts.total())
                            } else {
                                state
                            };
                            ui.colored_label(color, state);
                            let mut n = spell.counts.total();
                            let changed = ui.add(egui::DragValue::new(&mut n)).changed();
                            if ui.button("Confirmer").clicked() || changed {
                                spell.counts = Counts {
                                    manual: Some(n),
                                    estimated: 0,
                                };
                            }
                            ui.end_row();
                        }
                    });
                });
        });
        ui.separator();
    }
}
#[cfg(test)]
mod tests {
    use super::super::{ActionLabel, ClickCheck, CombatInput, Instant};
    use super::*;
    use eframe::egui::{Color32, ColorImage};

    #[test]
    fn profile_round_trip_disarms_and_keeps_calibration() {
        let mut s = Session::new(1);
        let image = ColorImage::new([1280, 720], Color32::WHITE);
        assert!(s.save_spell_calibration(&image, (100, 200), (600, 300)));
        s.invocation_mask = 3;
        s.invocation_order.swap(0, 1);
        s.plan.spells[1].name = "Tofu".into();
        s.plan.spells[1].goal = 2;
        s.plan.estimate(1);
        let bytes = s.encode_plan().unwrap();
        let mut other = Session::new(2);
        other.engage_armed = true;
        other.apply_plan(&bytes).unwrap();
        assert!(other.paused() && !other.engage_armed);
        assert_eq!(other.plan.spells[1].counts.total(), 1);
        assert_eq!(other.encode_plan().unwrap(), bytes);
    }
    #[test]
    fn malformed_profile_cannot_change_session() {
        let mut s = Session::new(1);
        s.invocation_mask = 12;
        let original = s.encode_plan().unwrap();
        for (field, val) in [
            ("order", serde_json::json!(vec![1; 24])),
            ("mask", serde_json::json!(1 << 24)),
            ("rect", serde_json::json!([1, 1, 2, 2])),
            (
                "detector",
                serde_json::json!({"Tint":{"hue":300,"tolerance":2}}),
            ),
        ] {
            let mut object: serde_json::Value = serde_json::from_slice(&original).unwrap();
            object[field] = val;
            assert!(s.apply_plan(&serde_json::to_vec(&object).unwrap()).is_err());
            assert_eq!(s.encode_plan().unwrap(), original);
            assert!(!s.paused());
        }
    }
    #[test]
    fn render_plan_and_overview_with_all_slots() {
        let mut s = Session::new(1);
        s.invocation_mask = (1 << 24) - 1;
        s.plan.spells[0].goal = 2;
        s.plan.estimate(0);
        let ctx = egui::Context::default();
        for combat in [true, false] {
            let out = ctx.run(Default::default(), |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    if combat {
                        s.combat_ui(ui, &Default::default());
                    } else {
                        s.overview_ui(ui);
                    }
                });
            });
            assert!(!out.shapes.is_empty());
            assert_eq!(s.plan.spells[0].counts.estimated, 1);
        }
    }

    #[test]
    fn quota_skips_slot_until_new_fight() {
        let mut s = Session::new(1);
        s.observe_combat(true, false, true, false);
        s.invocation_mask = 3;
        s.engage_armed = true;
        s.plan.spells[0].goal = 2;
        s.plan.spells[0].counts.manual = Some(1);
        s.plan.estimate(0);
        s.plan.estimate(1);
        assert_eq!(s.plan.fulfilled(), 1);
        for _ in 0..2 {
            s.observe_inactive_turn(true);
        }
        s.observe_combat(false, true, true, false);
        let img = ColorImage::new([1280, 720], Color32::WHITE);
        let keys = crate::shortcuts::Profile::default();
        for _ in 0..2 {
            s.combat_frame(
                1,
                &img,
                &keys,
                Some(ActionLabel::EndTurn),
                None,
                false,
                true,
                &|_, _, event| {
                    assert!(matches!(event,CombatInput::Key(key) if key==keys.spell_key(1)));
                    Ok(())
                },
            );
        }
        assert_eq!(s.invocation_attempted, 2);
        s.observe_combat(false, false, true, true);
        assert_eq!(s.plan.fulfilled(), 1);
        s.observe_combat(true, false, true, false);
        assert_eq!(s.plan.fulfilled(), 0);
        assert_eq!(s.plan.spells[0].goal, 2);
        assert!(s.plan.spells[0].counts.manual.is_none());
    }
    #[test]
    fn only_changed_preview_increments_estimate_once() {
        let mut s = Session::new(1);
        let img = ColorImage::new([1280, 720], Color32::WHITE);
        for size in [[600, 400], img.size] {
            s.click_check = Some(ClickCheck {
                slot: 2,
                point: (20, 20),
                size,
                deadline: Instant::now(),
            });
            s.check_click(&img);
            s.check_click(&img);
            assert_eq!(
                s.plan.spells[2].counts.estimated,
                u8::from(size == img.size)
            );
            assert!(s.plan.spells[2].counts.manual.is_none());
        }
    }
}
