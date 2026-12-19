mod vision;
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
}
impl Default for App {
    fn default() -> Self {
        Self { windows: windows(), target: None, preview: None, live: false,
            last: Instant::now(), status: "Selectionnez une fenetre.".into() }
    }
}
impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        egui::TopBottomPanel::top("header").show(ctx, |ui| {
            ui.heading("OsaFarm | Vision");
            ui.label("Prototype de restauration - observation uniquement");
        });
        egui::SidePanel::left("controls").show(ctx, |ui| {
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
            if ui.button("Demarrer").clicked() { self.live = true; }
            if ui.button("Pause").clicked() { self.live = false; }
            if ui.button("Arret").clicked() { self.live = false; self.preview = None; }
            ui.label(&self.status);
        });
        if self.live && self.last.elapsed() >= Duration::from_millis(250) {
            self.last = Instant::now();
            match vision::capture(self.target) {
                Ok(image) => {
                    let black = image.pixels.iter().all(|p| p.r() < 5 && p.g() < 5 && p.b() < 5);
                    self.status = if black { "Capture noire".into() } else { format!("Capture {} x {}", image.size[0], image.size[1]) };
                    self.preview = Some(ctx.load_texture("capture", image, egui::TextureOptions::LINEAR));
                }
                Err(e) => { self.status = e; self.preview = None; }
            }
        }
        egui::CentralPanel::default().show(ctx, |ui| {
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
    eframe::run_native("OsaFarm", eframe::NativeOptions::default(), Box::new(|cc| {
        cc.egui_ctx.set_visuals(egui::Visuals::dark());
        Ok(Box::new(App::default()))
    }))
}
