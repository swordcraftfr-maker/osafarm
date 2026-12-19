mod vision;
mod ui;
use eframe::egui;
use std::time::{Duration, Instant};

#[cfg(windows)]
fn windows() -> Vec<(isize, String)> {
    use windows_sys::Win32::{Foundation::*, UI::WindowsAndMessaging::*};
    unsafe extern "system" fn collect(hwnd: HWND, data: LPARAM) -> BOOL {
        if IsWindowVisible(hwnd) != 0 {
            let mut title = [0u16; 512];
            let n = GetWindowTextW(hwnd, title.as_mut_ptr(), title.len() as i32);
            if n > 0 {
                let list = &mut *(data as *mut Vec<(isize, String)>);
                list.push((hwnd as isize, String::from_utf16_lossy(&title[..n as usize])));
            }
        }
        1
    }
    let mut list = Vec::new();
    unsafe { EnumWindows(Some(collect), &mut list as *mut _ as LPARAM); }
    list
}
#[cfg(not(windows))]
fn windows() -> Vec<(isize, String)> { Vec::new() }

struct App {
    windows: Vec<(isize, String)>,
    target: Option<isize>,
    preview: Option<egui::TextureHandle>,
    live: bool,
    last: Instant,
    status: String,
    page: usize,
    latency: Option<f64>,
    frames: u64,
    fps: f64,
    fps_since: Instant,
    last_change: Option<Instant>,
    fingerprint: Option<u64>,
    region: Option<egui::Rect>,
    drag_start: Option<egui::Pos2>,
}
impl Default for App {
    fn default() -> Self {
        Self { windows: windows(), target: None, preview: None, live: false,
            last: Instant::now(), status: "Selectionnez une fenetre.".into(), page: 0, latency: None, frames: 0, fps: 0.0, fps_since: Instant::now(), last_change: None, fingerprint: None, region: None, drag_start: None }
    }
}
impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        egui::TopBottomPanel::top("header").show(ctx, |ui| {
            ui.horizontal(|ui| { ui.heading("OSAFARM"); ui.separator(); ui.label("Observation uniquement"); });
        });
        egui::SidePanel::left("controls").default_width(210.0).show(ctx, |ui| {
            ui::navigation(ui, &mut self.page);
            ui.separator();
            ui.heading("Session");
            if ui.button("Actualiser les fenetres").clicked() { self.windows = windows(); }
            let label = self.windows.iter().find(|(h, _)| Some(*h) == self.target)
                .map(|(_, t)| t.as_str()).unwrap_or("Selectionner");
            let previous = self.target;
            egui::ComboBox::from_id_salt("target").selected_text(label).show_ui(ui, |ui| {
                for (h, title) in &self.windows {
                    ui.selectable_value(&mut self.target, Some(*h), title);
                }
            });
            if previous != self.target { self.preview = None; self.fingerprint = None; self.last_change = None; self.region = None; }
            if ui.add_enabled(self.target.is_some() && !self.live, egui::Button::new("Démarrer").fill(egui::Color32::from_rgb(25, 100, 82))).clicked() { self.live = true; self.frames = 0; self.fps = 0.0; self.fps_since = Instant::now(); }
            if ui.add_enabled(self.live, egui::Button::new("Pause")).clicked() { self.live = false; }
            if ui.button("Arrêt").clicked() { self.live = false; self.preview = None; }
            ui.label(&self.status);
        });
        if self.live && self.last.elapsed() >= Duration::from_millis(33) {
            self.last = Instant::now();
            let started = Instant::now();
            match vision::capture(self.target) {
                Ok(image) => {
                    self.latency = Some(started.elapsed().as_secs_f64() * 1000.0);
                    self.frames += 1;
                    use std::hash::{Hash, Hasher};
                    let mut hash = std::collections::hash_map::DefaultHasher::new();
                    for p in &image.pixels { p.to_array().hash(&mut hash); }
                    let fingerprint = hash.finish();
                    if self.fingerprint != Some(fingerprint) { self.last_change = Some(Instant::now()); self.fingerprint = Some(fingerprint); }
                    let black = image.pixels.iter().all(|p| p.r() < 5 && p.g() < 5 && p.b() < 5);
                    self.status = if black { "Capture noire".into() } else { format!("Capture {} x {}", image.size[0], image.size[1]) };
                    if let Some(texture) = &mut self.preview { texture.set(image, egui::TextureOptions::LINEAR); } else { self.preview = Some(ctx.load_texture("capture", image, egui::TextureOptions::LINEAR)); }
                }
                Err(e) => { self.status = e; self.preview = None; }
            }
        }
        if self.fps_since.elapsed() >= Duration::from_secs(1) { self.fps = self.frames as f64 / self.fps_since.elapsed().as_secs_f64(); self.frames = 0; self.fps_since = Instant::now(); }
        if !self.live { self.fps = 0.0; }
        egui::CentralPanel::default().show(ctx, |ui| {
            ui.heading(ui::PAGES[self.page]);
            ui.add_space(12.0);
            if self.page != 0 && self.page != 2 {
                ui.label("Module non implémenté. Aucune donnée disponible.");
                return;
            }
            ui.columns(3, |cols| {
                ui::metric(&mut cols[0], "État", if self.live { "Observation" } else { "Inactif" });
                ui::metric(&mut cols[1], "Latence GDI", &self.latency.map(|v| format!("{v:.1} ms")).unwrap_or("Inconnue".into()));
                ui::metric(&mut cols[2], "Capture FPS", &format!("{:.1}", self.fps));
            });
            ui.add_space(16.0);
            ui.heading("Vision en direct");
            ui.label(&self.status);
            if let Some(t) = self.last_change { ui.label(format!("Dernier changement visuel : {:.1} s", t.elapsed().as_secs_f64())); }
            if self.page == 2 { ui.label("Glissez sur l’image pour calibrer une région OCR (lecture non implémentée)."); if ui.button("Effacer la région").clicked() { self.region = None; } }
            ui.add_space(8.0);
            if let Some(texture) = &self.preview {
                let size = texture.size_vec2();
                let available = ui.available_size();
                let scale = (available.x / size.x).min(available.y / size.y).min(1.0).max(0.01);
                let response = ui.add(egui::Image::new((texture.id(), size * scale)).sense(egui::Sense::drag()));
                let rect = response.rect;
                if self.page == 2 {
                    if response.drag_started() {
                        self.drag_start = response.interact_pointer_pos().map(|p| egui::pos2(((p.x-rect.min.x)/rect.width()).clamp(0.0,1.0), ((p.y-rect.min.y)/rect.height()).clamp(0.0,1.0)));
                    }
                    if response.dragged() {
                        if let (Some(a), Some(p)) = (self.drag_start, response.interact_pointer_pos()) {
                            let b = egui::pos2(((p.x-rect.min.x)/rect.width()).clamp(0.0,1.0), ((p.y-rect.min.y)/rect.height()).clamp(0.0,1.0));
                            self.region = Some(egui::Rect::from_two_pos(a,b));
                        }
                    }
                }
                if let Some(r) = self.region {
                    let map = |p: egui::Pos2| rect.min + egui::vec2(p.x*rect.width(), p.y*rect.height());
                    let overlay = egui::Rect::from_two_pos(map(r.min),map(r.max));
                    ui.painter().rect_stroke(overlay, 0.0, egui::Stroke::new(2.0_f32, egui::Color32::LIGHT_BLUE));
                    ui.painter().text(overlay.min, egui::Align2::LEFT_BOTTOM, "OCR : zone manuelle", egui::FontId::proportional(12.0), egui::Color32::LIGHT_BLUE);
                }
            } else { ui.label("Aucun apercu disponible."); }
        });
        if self.live { ctx.request_repaint_after(Duration::from_millis(16)); }
    }
}
fn main() -> eframe::Result<()> {
    eframe::run_native("OsaFarm", eframe::NativeOptions { viewport: egui::ViewportBuilder::default().with_inner_size([1280.0, 800.0]).with_min_inner_size([800.0, 550.0]), ..Default::default() }, Box::new(|cc| {
        ui::theme(&cc.egui_ctx);
        Ok(Box::new(App::default()))
    }))
}
