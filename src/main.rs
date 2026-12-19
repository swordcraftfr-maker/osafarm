mod vision;
mod ui;
mod overlay;
mod session;
use session::Session;
use eframe::egui;
use std::time::Duration;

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
    windows: Vec<(isize,String)>,
    sessions: Vec<Session>,
    active: usize,
    next_id: u64,
    page: usize,
}
impl Default for App {
    fn default()->Self { Self { windows:windows(), sessions:vec![Session::new(1)], active:0,next_id:2,page:0 } }
}
impl eframe::App for App {
    fn update(&mut self,ctx:&egui::Context,_:&mut eframe::Frame) {
        egui::TopBottomPanel::top("header").show(ctx,|ui| {
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("OSAFARM").size(21.0).strong().color(egui::Color32::from_rgb(72,217,176)));
                ui.separator();
                ui.label(format!("{} session(s) · {} en observation",self.sessions.len(),self.sessions.iter().filter(|s|s.running()).count()));
            });
        });
        egui::SidePanel::left("controls").default_width(220.0).show(ctx,|ui| {
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("SESSIONS").strong());
                if ui.button("+").on_hover_text("Nouvelle session").clicked() {
                    self.sessions.push(Session::new(self.next_id)); self.next_id+=1; self.active=self.sessions.len()-1;
                }
                if ui.add_enabled(self.sessions.len()>1,egui::Button::new("×")).on_hover_text("Fermer la session sélectionnée").clicked() {
                    self.sessions.remove(self.active); self.active=self.active.min(self.sessions.len()-1);
                }
            });
            egui::ScrollArea::vertical().id_salt("sessions").max_height(130.0).show(ui,|ui| {
                for (i,s) in self.sessions.iter().enumerate() {
                    let name=if s.character.name.is_empty() {format!("Session {:02}",s.id)} else {s.character.name.clone()};
                    if ui.selectable_label(self.active==i,format!("{} {}",if s.running() {"●"} else {"○"},name)).clicked() {self.active=i;}
                }
            });
            ui.separator();
            let occupied:Vec<isize>=self.sessions.iter().enumerate().filter(|(i,_)|*i!=self.active).filter_map(|(_,s)|s.target).collect();
            let s=&mut self.sessions[self.active];
            ui.push_id(s.id,|ui| {
                ui.horizontal(|ui| {
                    let label=self.windows.iter().find(|(h,_)|Some(*h)==s.target).map(|(_,t)|t.clone()).unwrap_or_else(||"Fenêtre cible".into());
                    let mut target=s.target;
                    egui::ComboBox::from_id_salt("target").width((ui.available_width()-45.0).max(60.0)).selected_text(label).show_ui(ui,|ui| {
                        ui.selectable_value(&mut target,None,"Aucune");
                        for (h,title) in &self.windows { if !occupied.contains(h) {ui.selectable_value(&mut target,Some(*h),title);} }
                    });
                    s.bind(target);
                    if ui::session_button(ui,"Actualiser",0,true,egui::Color32::from_rgb(45,60,78)) {self.windows=windows();}
                });
                ui.horizontal(|ui| {
                    if ui::session_button(ui,"Démarrer",1,s.target.is_some()&&!s.running(),egui::Color32::from_rgb(24,105,87)) {s.start();}
                    if ui::session_button(ui,"Pause",2,s.running(),egui::Color32::from_rgb(100,77,35)) {s.pause();}
                    if ui::session_button(ui,"Arrêt",3,s.target.is_some(),egui::Color32::from_rgb(112,48,57)) {s.stop();}
                });
            });
            ui.separator();
            ui::navigation(ui,&mut self.page);
        });
        for (i,s) in self.sessions.iter_mut().enumerate() {s.tick(i==self.active);}
        let s=&mut self.sessions[self.active];
        egui::CentralPanel::default().show(ctx,|ui| {
            ui.add_space(10.0);
            ui.heading(egui::RichText::new(ui::PAGES[self.page]).size(25.0));
            ui.label(egui::RichText::new(format!("SESSION {:02}  /  {}",s.id,self.windows.iter().find(|(h,_)|Some(*h)==s.target).map(|(_,t)|t.as_str()).unwrap_or("Aucune fenêtre"))).color(egui::Color32::LIGHT_GRAY));
            ui.add_space(12.0);
            if self.page==0 || self.page==2 {
                ui.columns(3,|cols| {
                    ui::metric(&mut cols[0],"État",if s.running() {"Observation"} else {"Inactif"});
                    ui::metric(&mut cols[1],"Latence GDI",&s.latency.map(|v|format!("{v:.1} ms")).unwrap_or("Inconnue".into()));
                    ui::metric(&mut cols[2],"Capture FPS",&format!("{:.1}",s.fps));
                });
                ui.add_space(16.0);
                ui.label(&s.status);
                if let Some(t)=s.changed {ui.label(format!("Dernier changement : {:.1} s",t.elapsed().as_secs_f64()));}
                ui.separator();
            }
            if self.page==0 || self.page==1 {
                ui.heading("Personnage");
                if self.page==1 {
                    ui.horizontal(|ui| {ui.label("Nom (manuel)");ui.text_edit_singleline(&mut s.character.name);});
                }
                ui.columns(3,|cols| {
                    ui::metric(&mut cols[0],"Nom",if s.character.name.is_empty() {"Inconnu"} else {&s.character.name});
                    ui::metric(&mut cols[1],"Niveau",&s.character.level.map(|v|v.to_string()).unwrap_or("Inconnu".into()));
                    ui::metric(&mut cols[2],"XP",&s.character.xp.map(|v|v.to_string()).unwrap_or("Inconnue".into()));
                });
                ui.columns(3,|cols| {
                    ui::metric(&mut cols[0],"PV",&match (s.character.hp,s.character.max_hp) {(Some(a),Some(b))=>format!("{a}/{b}"),_=>"Inconnus".into()});
                    ui::metric(&mut cols[1],"PA",&s.character.ap.map(|v|v.to_string()).unwrap_or("Inconnus".into()));
                    ui::metric(&mut cols[2],"PM",&s.character.mp.map(|v|v.to_string()).unwrap_or("Inconnus".into()));
                });
                ui.label("Données propres à cette session. OCR non implémenté.");
            } else if self.page==2 {ui.label("Capture interne sans aperçu. OCR non implémenté.");}
            else {ui.label("Module non implémenté.");}
        });
        if self.sessions.iter().any(|s|s.target.is_some()) {ctx.request_repaint_after(Duration::from_millis(100));}
    }
}
fn main() -> eframe::Result<()> {
    eframe::run_native("OsaFarm", eframe::NativeOptions { viewport: egui::ViewportBuilder::default().with_inner_size([1280.0, 800.0]).with_min_inner_size([800.0, 550.0]), ..Default::default() }, Box::new(|cc| {
        ui::theme(&cc.egui_ctx);
        Ok(Box::new(App::default()))
    }))
}
