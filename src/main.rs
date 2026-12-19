mod vision;
mod ui;
mod overlay;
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

struct Sample { latency: f64, fps: f64, status: String, changed: Option<Instant> }
struct Worker {
    stop: std::sync::Arc<std::sync::atomic::AtomicBool>,
    latest: std::sync::Arc<std::sync::Mutex<Option<Sample>>>,
    thread: Option<std::thread::JoinHandle<()>>,
}
impl Worker {
    fn start(target: isize) -> Self {
        use std::sync::{Arc, Mutex, atomic::{AtomicBool, Ordering}};
        let stop = Arc::new(AtomicBool::new(false));
        let latest = Arc::new(Mutex::new(None));
        let (flag, output) = (stop.clone(), latest.clone());
        let thread = std::thread::spawn(move || {
            use std::hash::{Hash, Hasher};
            let mut fingerprint = None;
            let mut changed = None;
            let mut count = 0;
            let mut fps = 0.0;
            let mut since = Instant::now();
            while !flag.load(Ordering::Relaxed) {
                let start = Instant::now();
                let result = vision::capture(Some(target));
                let latency = start.elapsed().as_secs_f64()*1000.0;
                let status = match result {
                    Ok(image) => {
                        let mut hash = std::collections::hash_map::DefaultHasher::new();
                        for p in image.pixels.iter().step_by(16) { p.to_array().hash(&mut hash); }
                        let h = hash.finish();
                        if fingerprint != Some(h) { changed = Some(Instant::now()); fingerprint = Some(h); }
                        if image.pixels.iter().all(|p| p.r()<5 && p.g()<5 && p.b()<5) { "Capture noire".into() }
                        else { count += 1; format!("Capture {} x {}", image.size[0], image.size[1]) }
                    }
                    Err(e) => e,
                };
                if since.elapsed() >= Duration::from_secs(1) { fps = count as f64 / since.elapsed().as_secs_f64(); count=0; since=Instant::now(); }
                if let Ok(mut slot) = output.lock() { *slot = Some(Sample { latency, fps, status, changed }); }
                std::thread::sleep(Duration::from_millis(33).saturating_sub(start.elapsed()));
            }
        });
        Self { stop, latest, thread: Some(thread) }
    }
}
impl Drop for Worker {
    fn drop(&mut self) {
        self.stop.store(true, std::sync::atomic::Ordering::Relaxed);
        if let Some(t) = self.thread.take() { let _ = t.join(); }
    }
}
struct App {
    windows: Vec<(isize,String)>,
    target: Option<isize>,
    worker: Option<Worker>,
    outline: overlay::Outline,
    page: usize,
    status: String,
    latency: Option<f64>,
    fps: f64,
    changed: Option<Instant>,
}
impl Default for App {
    fn default() -> Self {
        Self { windows: windows(), target: None, worker: None, outline: Default::default(), page: 0, status: "Sélectionnez une fenêtre.".into(), latency: None, fps: 0.0, changed: None }
    }
}
impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        egui::TopBottomPanel::top("header").show(ctx, |ui| { ui.heading("OSAFARM | Observation"); });
        egui::SidePanel::left("controls").default_width(210.0).show(ctx, |ui| {
            ui::navigation(ui, &mut self.page);
            ui.separator();
            ui.add_space(4.0);
            egui::Frame::none().fill(egui::Color32::from_rgb(26,35,49))
                .rounding(8.0).inner_margin(egui::Margin::same(8.0)).show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.spacing_mut().item_spacing=egui::vec2(5.0,5.0);
                let (state,color)=if self.worker.is_some() { ("Observation",egui::Color32::from_rgb(72,217,176)) } else if self.status=="En pause" { ("En pause",egui::Color32::from_rgb(245,190,90)) } else { ("Inactif",egui::Color32::LIGHT_GRAY) };
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new("Session").strong());
                    let (rect,_)=ui.allocate_exact_size(egui::vec2(10.0,10.0),egui::Sense::hover());
                    ui.painter().circle_filled(rect.center(),4.0,color);
                    ui.label(egui::RichText::new(state).color(color));
                });

                let previous=self.target;
                let label=self.windows.iter().find(|(h,_)|Some(*h)==self.target).map(|(_,t)|t.clone()).unwrap_or_else(|| "Sélectionner".to_owned());
                ui.horizontal(|ui| {
                egui::ComboBox::from_id_salt("target").width((ui.available_width()-40.0).max(60.0)).selected_text(label).show_ui(ui, |ui| {
                    for (h,title) in &self.windows { ui.selectable_value(&mut self.target,Some(*h),title); }
                });
                if ui::session_button(ui,"Actualiser",0,true,egui::Color32::from_rgb(45,60,78)) { self.windows=windows(); }
                });
                if previous != self.target { self.worker=None; self.changed=None; self.latency=None; self.fps=0.0; self.status="Fenêtre sélectionnée".into(); }
                ui.horizontal(|ui| {
                if ui::session_button(ui,"Démarrer",1,self.target.is_some() && self.worker.is_none(),egui::Color32::from_rgb(24,105,87)) {
                    if let Some(h)=self.target { self.worker=Some(Worker::start(h)); }
                }
                if ui::session_button(ui,"Pause",2,self.worker.is_some(),egui::Color32::from_rgb(100,77,35)) { self.worker=None; self.fps=0.0; self.status="En pause".into(); }
                if ui::session_button(ui,"Arrêt",3,self.target.is_some(),egui::Color32::from_rgb(112,48,57)) { self.worker=None; self.target=None; self.fps=0.0; self.latency=None; self.changed=None; self.status="Arrêté".into(); }
                });
            });
        });
        self.outline.update(self.target);
        if let Some(worker)=&self.worker {
            if let Ok(mut slot)=worker.latest.try_lock() {
                if let Some(s)=slot.take() { self.latency=Some(s.latency); self.fps=s.fps; self.status=s.status; self.changed=s.changed; }
            }
        }
        egui::CentralPanel::default().show(ctx, |ui| {
            ui.heading(ui::PAGES[self.page]);
            ui.add_space(16.0);
            if self.page!=0 && self.page!=2 { ui.label("Module non implémenté."); return; }
            ui.columns(3, |cols| {
                ui::metric(&mut cols[0],"État",if self.worker.is_some() {"Observation"} else {"Inactif"});
                ui::metric(&mut cols[1],"Latence GDI",&self.latency.map(|v|format!("{v:.1} ms")).unwrap_or("Inconnue".into()));
                ui::metric(&mut cols[2],"Capture FPS",&format!("{:.1}",self.fps));
            });
            ui.add_space(24.0);
            ui.heading("Fenêtre surveillée");
            ui.label(self.windows.iter().find(|(h,_)|Some(*h)==self.target).map(|(_,t)|t.as_str()).unwrap_or("Aucune"));
            ui.label(&self.status);
            if let Some(t)=self.changed { ui.label(format!("Dernier changement échantillonné : {:.1} s",t.elapsed().as_secs_f64())); }
            ui.separator();
            ui.label("Encadrement turquoise de la fenêtre cible, même inactive. Logo masqué au survol.");
            ui.label("Capture interne sans aperçu. OCR non implémenté.");
        });
        if self.target.is_some() { ctx.request_repaint_after(Duration::from_millis(100)); }
    }
}
fn main() -> eframe::Result<()> {
    eframe::run_native("OsaFarm", eframe::NativeOptions { viewport: egui::ViewportBuilder::default().with_inner_size([1280.0, 800.0]).with_min_inner_size([800.0, 550.0]), ..Default::default() }, Box::new(|cc| {
        ui::theme(&cc.egui_ctx);
        Ok(Box::new(App::default()))
    }))
}
