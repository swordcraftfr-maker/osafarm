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
}
impl Default for App {
    fn default() -> Self {
        Self { windows: windows(), target: None, preview: None, live: false,
            last: Instant::now(), status: "Selectionnez une fenetre.".into(), page: 0, latency: None, frames: 0 }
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
            if previous != self.target { self.preview = None; }
            if ui.add_enabled(self.target.is_some() && !self.live, egui::Button::new("Démarrer").fill(egui::Color32::from_rgb(25, 100, 82))).clicked() { self.live = true; }
            if ui.add_enabled(self.live, egui::Button::new("Pause")).clicked() { self.live = false; }
            if ui.button("Arrêt").clicked() { self.live = false; self.preview = None; }
            ui.label(&self.status);
        });
        if self.live && self.last.elapsed() >= Duration::from_millis(250) {
            self.last = Instant::now();
            let started = Instant::now();
            match vision::capture(self.target) {
                Ok(image) => {
                    self.latency = Some(started.elapsed().as_secs_f64() * 1000.0);
                    self.frames += 1;
                    let black = image.pixels.iter().all(|p| p.r() < 5 && p.g() < 5 && p.b() < 5);
                    self.status = if black { "Capture noire".into() } else { format!("Capture {} x {}", image.size[0], image.size[1]) };
                    if let Some(texture) = &mut self.preview { texture.set(image, egui::TextureOptions::LINEAR); } else { self.preview = Some(ctx.load_texture("capture", image, egui::TextureOptions::LINEAR)); }
                }
                Err(e) => { self.status = e; self.preview = None; }
            }
        }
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
                ui::metric(&mut cols[2], "Captures réussies", &self.frames.to_string());
            });
            ui.add_space(16.0);
            ui.heading("Vision en direct");
            ui.label(&self.status);
            ui.add_space(8.0);
            if let Some(texture) = &self.preview {
                let size = texture.size_vec2();
                let available = ui.available_size();
                let scale = (available.x / size.x).min(available.y / size.y).min(1.0).max(0.01);
                ui.image((texture.id(), size * scale));
            } else { ui.label("Aucun apercu disponible."); }
        });
        if self.live { ctx.request_repaint_after(Duration::from_millis(100)); }
    }
}
fn main() -> eframe::Result<()> {
    eframe::run_native("OsaFarm", eframe::NativeOptions { viewport: egui::ViewportBuilder::default().with_inner_size([1280.0, 800.0]).with_min_inner_size([800.0, 550.0]), ..Default::default() }, Box::new(|cc| {
        ui::theme(&cc.egui_ctx);
        Ok(Box::new(App::default()))
    }))
}
