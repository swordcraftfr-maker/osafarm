mod farming;
mod capture_geometry;
mod combat_vision;
mod character_ocr;
mod vision;
mod ui;
mod overlay;
mod session;
mod input;
mod shortcuts;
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
    shortcuts: shortcuts::Profile,
}
impl Default for App {
    fn default()->Self { Self { windows:windows(), sessions:vec![Session::new(1)], active:0,next_id:2,page:0,shortcuts:Default::default() } }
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
            ui.label(egui::RichText::new("MES SESSIONS").small().strong().color(egui::Color32::LIGHT_GRAY));
            egui::ScrollArea::vertical().id_salt("sessions").max_height(180.0).show(ui,|ui| {
                for (i,s) in self.sessions.iter().enumerate() {
                    let name=if s.character.name.is_empty() {format!("Session {:02}",s.id)} else {s.character.name.clone()};
                    let subtitle=s.state_label();
                    let color=if s.running() {egui::Color32::from_rgb(72,217,176)} else if s.paused() {egui::Color32::from_rgb(245,190,90)} else {egui::Color32::GRAY};
                    let (rect,response)=ui.allocate_exact_size(egui::vec2(ui.available_width(),46.0),egui::Sense::click());
                    let fill=if self.active==i {egui::Color32::from_rgb(30,80,73)} else if response.hovered() {egui::Color32::from_rgb(35,46,62)} else {egui::Color32::from_rgb(26,35,49)};
                    let p=ui.painter().with_clip_rect(rect);
                    p.rect_filled(rect,6.0,fill);
                    p.circle_filled(rect.left_center()+egui::vec2(12.0,0.0),4.0,color);
                    p.text(rect.left_top()+egui::vec2(24.0,7.0),egui::Align2::LEFT_TOP,name,egui::FontId::proportional(14.0),egui::Color32::WHITE);
                    p.text(rect.left_top()+egui::vec2(24.0,25.0),egui::Align2::LEFT_TOP,subtitle,egui::FontId::proportional(11.0),egui::Color32::LIGHT_GRAY);
                    if response.clicked() {self.active=i;}
                }
            });
            if ui.add_sized([ui.available_width(),28.0],egui::Button::new("+  Nouvelle session").fill(egui::Color32::from_rgb(24,105,87))).clicked() {
                self.sessions.push(Session::new(self.next_id)); self.next_id+=1; self.active=self.sessions.len()-1;
            }
            if self.sessions.len()>1 {
                let key=egui::Id::new("close_session").with(self.sessions[self.active].id);
                let confirm=ctx.data(|d|d.get_temp::<bool>(key)).unwrap_or(false);
                if confirm {
                    ui.label("Fermer et perdre les données ?");
                    ui.horizontal(|ui| {
                        if ui.button("Confirmer").clicked() {self.sessions.remove(self.active); self.active=self.active.min(self.sessions.len()-1);ctx.data_mut(|d|d.insert_temp(key,false));}
                        if ui.button("Annuler").clicked() {ctx.data_mut(|d|d.insert_temp(key,false));}
                    });
                } else if ui.button("Fermer la session").clicked() {ctx.data_mut(|d|d.insert_temp(key,true));}
            }
            ui.separator();
            ui.label(egui::RichText::new("FENÊTRE ET CAPTURE").small().color(egui::Color32::LIGHT_GRAY));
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
                    if ui::session_button(ui,"Pause",2,s.can_pause(),egui::Color32::from_rgb(100,77,35)) {s.pause();}
                    if ui::session_button(ui,"Arrêt",3,s.target.is_some(),egui::Color32::from_rgb(112,48,57)) {s.stop();}
                });
            });
            ui.separator();
            ui::navigation(ui,&mut self.page);
        });
        for (i,s) in self.sessions.iter_mut().enumerate() {if i!=self.active{s.tick(false,&self.shortcuts);}}
        let s=&mut self.sessions[self.active];
        s.tick(true,&self.shortcuts);
        egui::CentralPanel::default().show(ctx,|ui| {
            ui.add_space(10.0);
            ui.heading(egui::RichText::new(ui::PAGES[self.page]).size(25.0));
            ui.label(egui::RichText::new(format!("SESSION {:02}  /  {}",s.id,self.windows.iter().find(|(h,_)|Some(*h)==s.target).map(|(_,t)|t.as_str()).unwrap_or("Aucune fenêtre"))).color(egui::Color32::LIGHT_GRAY));
            if let Some(reason)=s.automation_status(){ui.label(format!("Automatisation : {reason}"));}
            ui.add_space(12.0);
            if self.page==0 || self.page==2 {
                ui.columns(3,|cols| {
                     ui::metric(&mut cols[0],"État",s.state_label());
                    ui::metric(&mut cols[1],"Latence GDI",&s.latency.map(|v|format!("{v:.1} ms")).unwrap_or("Inconnue".into()));
                    ui::metric(&mut cols[2],"Capture FPS",&format!("{:.1}",s.fps));
                });
                ui.add_space(16.0);
                ui.label(&s.status);
                if let Some(t)=s.changed {ui.label(format!("Dernier changement : {:.1} s",t.elapsed().as_secs_f64()));}
                ui.separator();
            }
            if self.page==0 || self.page==1 {
                ui.heading("Personnage");if ui.add_enabled(s.target.is_some()&&!s.ocr_busy(),egui::Button::new("Actualiser les caractéristiques")).clicked(){s.refresh_character();}ui.label(&s.ocr_status);for (i,label) in ["Vitalité","Force","Intelligence","Chance","Agilité","Sagesse"].iter().enumerate(){ui.label(format!("{label} : {}",s.character.stats[i].map(|v|v.to_string()).unwrap_or("Inconnu".into())));} 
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
                ui.label("Nom et caractéristiques lus par OCR. Niveau, XP, PV, PA et PM restent à intégrer.");
            } else if self.page==2 {
                ui.heading("Diagnostic visuel");
                ui.label("Activez le jeu. Ouvrez C manuellement pour contrôler le rectangle, ou lancez une lecture complète.");
                ui.add_space(8.0);
                if ui.add_enabled(s.target.is_some(),egui::Button::new(if s.panel_test {"Masquer le rectangle"}else{"Afficher le rectangle"})).clicked(){s.toggle_panel_test();}
                ui.label(&s.panel_message);
                if let Some((x,y,w,h))=s.panel_geometry(){ui.label(format!("Position : {x}, {y} | Dimensions : {w} × {h}"));if h>0{ui.label(format!("Ratio : {:.3} / référence 0.584",w as f64/h as f64));}}
                ui.separator();
                ui.heading("Test de lecture OCR");
                ui.label("Tesseract 5.5.0 • Nom et six caractéristiques");
                if ui.add_enabled(s.target.is_some()&&!s.ocr_busy(),egui::Button::new("Tester la lecture complète")).clicked(){s.test_character_ocr();}
                ui.label(if s.ocr_status.is_empty(){"Aucune lecture effectuée"}else{&s.ocr_status});
                ui.label(format!("Caractéristiques disponibles : {}/6",s.character.stats.iter().filter(|v|v.is_some()).count()));
                egui::Grid::new("ocr_diagnostic_values").striped(true).show(ui,|ui|{
                    for (i,label) in ["Vitalité","Force","Intelligence","Chance","Agilité","Sagesse"].iter().enumerate(){ui.label(*label);ui.label(s.character.stats[i].map(|v|v.to_string()).unwrap_or("Inconnu".into()));ui.end_row();}
                });
                ui.separator();
                ui.heading("OCR des groupes");
                if ui.button(if s.farm_manual{"Arrêter le test manuel"}else{"Tester les rectangles avec Z manuel"}).clicked(){s.toggle_farm_manual();}
                ui.label("Détection continue sur la fenêtre sélectionnée. Affichez les groupes avec Z : turquoise = bandeau complet.");
                if ui.button("Analyser / annuler les groupes").clicked(){s.toggle_farm();}
                ui.label(s.farm_status());
                farm_xp_table(ui,s.farm_results());
                egui::ScrollArea::vertical().id_salt("farm_ocr_images").max_height(380.0).show(ui,|ui|{
                    for (i,g) in s.farm_results().iter().enumerate(){
                        ui.group(|ui|{
                            ui.label(format!("Groupe {} : niveau {} / XP {}",i+1,if g.level>0{g.level.to_string()}else{"?".into()},if g.xp>0{g.xp.to_string()}else{"?".into()}));
                            ui.label(format!("Niveau : {} | XP : {}",g.raw_level,g.raw_xp));
                            for (label,image) in [("Capture",&g.original),("Masque niveau",&g.level_mask),("Masque XP",&g.xp_mask)]{
                                ui.label(label);
                                let texture=ui.ctx().load_texture(format!("farm_{i}_{label}"),image.clone(),egui::TextureOptions::NEAREST);
                                let size=texture.size_vec2();let scale=(ui.available_width()/size.x).min(1.0);
                                ui.add(egui::Image::new(&texture).fit_to_exact_size(size*scale));
                            }
                        });
                    }
                });
            }
            else if self.page==3 {ui.heading("Détection directe des monstres");if ui.button(if s.monster_test{"Arrêter la détection"}else{"Détecter les monstres"}).clicked(){s.toggle_monsters();}if ui.add_enabled(s.monster_test,egui::Button::new("Tester un clic unique")).clicked(){s.request_monster_click();}ui.separator();ui.heading("Analyse des groupes");if ui.button("Analyser / annuler les groupes").clicked(){s.toggle_farm();}ui.label(s.farm_status());farm_xp_table(ui,s.farm_results());}
            else if self.page==4 || self.page==9 {
                egui::ScrollArea::vertical().id_salt(("combat_settings",self.page,s.id)).show(ui, |ui| {
                    if self.page==4 {
                        s.combat_ui(ui,&self.shortcuts);
                    } else {
                        s.invocation_ui(ui,&self.shortcuts);
                        ui.separator();
                        self.shortcuts.ui(ui);
                    }
                });
            }
            else if self.page==10 {s.input.ui(ui,s.target);ui.separator();ui.heading("Diagnostic des groupes");if ui.button("Lancer / annuler l’analyse Z").clicked(){s.toggle_farm();}ui.label(s.farm_status());farm_xp_table(ui,s.farm_results());for g in s.farm_results(){ui.label(format!("Niveau OCR : {:?} | XP OCR : {:?}",g.raw_level,g.raw_xp));}}
            else {ui.label("Module non implémenté.");}
        });
        s.snapshot_ui(ctx);
        if self.sessions.iter().any(|s|s.target.is_some()) {let hz=self.sessions.iter().filter(|s|s.panel_test && s.running()).filter_map(|s|s.target).map(vision::refresh_hz).max();ctx.request_repaint_after(hz.map_or(Duration::from_millis(100),|hz|Duration::from_secs_f64(1.0/hz.max(1) as f64)));}
    }
}
fn farm_xp_table(ui:&mut egui::Ui,groups:&[crate::farming::Group]){
    if groups.is_empty(){ui.label("Aucun résultat OCR. Lancez une analyse.");return;}
    let mut rows:Vec<_>=groups.iter().enumerate().collect();
    rows.sort_by_key(|(_,g)|std::cmp::Reverse(g.xp_proposals.iter().flatten().copied().max().unwrap_or(0)));
    egui::Grid::new("farm_xp_proposals").striped(true).show(ui,|ui|{
        for label in ["Groupe","Niveau","XP lecture 1","XP lecture 2","Validation"]{ui.strong(label);}ui.end_row();
        for (i,g) in rows{
            ui.label((i+1).to_string());
            ui.label(if g.level>0{g.level.to_string()}else{"?".into()});
            for v in g.xp_proposals{ui.label(v.map(|n|format!("{n} XP")).unwrap_or("Illisible".into()));}
            if g.level>0&&g.xp>0{ui.colored_label(egui::Color32::from_rgb(72,217,176),"Confirmé");}else{ui.colored_label(egui::Color32::from_rgb(245,190,90),"Non confirmé");}
            ui.end_row();
        }
    });
}
fn main() -> eframe::Result<()> {
    eframe::run_native("OsaFarm", eframe::NativeOptions { viewport: egui::ViewportBuilder::default().with_inner_size([1280.0, 800.0]).with_min_inner_size([800.0, 550.0]), ..Default::default() }, Box::new(|cc| {
        ui::theme(&cc.egui_ctx);
        Ok(Box::new(App::default()))
    }))
}
