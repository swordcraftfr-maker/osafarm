use crate::{vision, overlay};
use std::time::{Duration, Instant};

struct Sample { job:Option<crate::character_ocr::Job>, panel:Option<vision::PanelRect>, latency: f64, fps: f64, status: String, changed: Option<Instant> }
struct Worker {
    stop: std::sync::Arc<std::sync::atomic::AtomicBool>,
    latest: std::sync::Arc<std::sync::Mutex<Option<Sample>>>,
    thread: Option<std::thread::JoinHandle<()>>,
}
impl Worker {
    fn start(target: isize, detect:bool) -> Self {
        use std::sync::{Arc, Mutex, atomic::{AtomicBool, Ordering}};
        let stop = Arc::new(AtomicBool::new(false));
        let latest = Arc::new(Mutex::new(None));
        let (flag, output) = (stop.clone(), latest.clone());
        let thread = std::thread::spawn(move || {
            use std::hash::{Hash, Hasher};
            let mut fingerprint = None;
            let mut tracked:Option<vision::PanelRect>=None;
            let mut last_seen=Instant::now();
            let mut frame_size=None;
            let mut last_job=Instant::now()-Duration::from_secs(2);
            let mut pending_jump:Option<(vision::PanelRect,u8)>=None;
            let mut changed = None;
            let mut count = 0;
            let mut fps = 0.0;
            let mut since = Instant::now();
            let mut hz=if detect {vision::refresh_hz(target)}else{30};
            let mut refresh_checked=Instant::now();
            while !flag.load(Ordering::Relaxed) {
                let start = Instant::now();
                if detect && refresh_checked.elapsed()>=Duration::from_secs(1){hz=vision::refresh_hz(target);refresh_checked=Instant::now();}
                let result = if crate::input::game_active(target) {vision::capture(Some(target))} else {Err("Jeu inactif : capture suspendue".into())};
                let latency = start.elapsed().as_secs_f64()*1000.0;
                let mut panel=None;let mut job=None;
                let status = match result {
                    Ok(image) => {
                        if detect {
                            if frame_size!=Some(image.size){frame_size=Some(image.size);tracked=None;pending_jump=None;}
                            if let Some(next)=vision::character_panel(&image,tracked){
                                let jump=tracked.is_some_and(|old| (old.0-next.0).abs()>old.2/2 || (old.1-next.1).abs()>old.3/2 || (old.2-next.2).abs()>old.2/5);
                                let accept=if jump {let n=match pending_jump {Some((p,n)) if (p.0-next.0).abs()<24 && (p.1-next.1).abs()<24 && (p.2-next.2).abs()<24=>n.saturating_add(1),_=>1};pending_jump=Some((next,n));n>=3}else{true};
                                if accept {pending_jump=None;last_seen=Instant::now();
                                tracked=Some(match tracked {
                                    Some(old) if (old.0-next.0).abs()<=2 && (old.1-next.1).abs()<=2 && (old.2-next.2).abs()<=8 && (old.3-next.3).abs()<=8=>old,
                                    Some(old) if next.2>old.2+old.2/8 || next.3>old.3+old.3/8=>{let w=next.2.min(old.2+8);let h=(w as f64/vision::PANEL_RATIO).round() as i32;(next.0+(next.2-w)/2,next.1+(next.3-h)/2,w,h)},
                                    _=>next
                                });}
                            }else{pending_jump=None;}
                            if last_seen.elapsed()>Duration::from_millis(800){tracked=None;pending_jump=None;}
                            panel=tracked;
                            if let Some(p)=panel {if last_job.elapsed()>=Duration::from_secs(1){job=Some(crate::character_ocr::prepare(&image,p));last_job=Instant::now();}}
                        }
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
                if let Ok(mut slot) = output.lock() { if job.is_none() && panel.is_some(){job=slot.as_mut().and_then(|s:&mut Sample|s.job.take());} *slot = Some(Sample { job,panel, latency, fps, status, changed }); }
                std::thread::sleep(Duration::from_secs_f64(1.0/hz.max(1) as f64).saturating_sub(start.elapsed()));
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

#[derive(Default)]
pub struct Character {
    pub name: String,
    pub stats:[Option<u32>;6],
    pub level: Option<u32>,
    pub xp: Option<u64>,
    pub hp: Option<u32>,
    pub max_hp: Option<u32>,
    pub ap: Option<u32>,
    pub mp: Option<u32>,
}
pub struct Session {
    pub monster_test:bool,
    pub monster_count:Option<usize>,
    engage_armed:bool,
    combat_pending:bool,
    engage_at:Option<Instant>,
    ready_sent:bool,
    ready_at:Option<Instant>,
    escape_at:Option<Instant>,
    map_loading:bool,
    map_stable:u8,
    turn_visual_frames:u8,
    turn_visual_active:bool,
    ready_attempts:u8,
    ready_retry_at:Option<Instant>,
    invocation_mask:u32,
    invocation_attempted:u32,
    invocation_pending:Option<(Instant,usize,eframe::egui::ColorImage)>,
    invocation_wait:Option<Instant>,
    spell_calibrating:bool,
    spell_first:Option<(i32,i32)>,
    spell_key_down:bool,
    spell_icons:Vec<String>,
    spell_rect:Option<(usize,usize,usize,usize)>,
    spell_in_combat:bool,
    combat_black_seen:bool,
    return_frames:u8,
    victory_ocr:Option<std::sync::mpsc::Receiver<bool>>,
    victory_probe:Option<Instant>,
    victory_frames:u8,
    result_seen:bool,
    escape_sent:bool,
    result_clear:u8,
    placement_frames:u8,
    monster_click:bool,
    pub farm_manual:bool,
    farm_manual_boxes:Vec<crate::farming::Group>,
    farm_manual_at:Option<Instant>,
    farm_requested:bool,
    farm_keyboard_prompted:bool,
    farm_job:Option<std::sync::mpsc::Receiver<Result<Vec<crate::farming::Group>,String>>>,
    farm_since:Option<Instant>,
    farm_groups:Vec<crate::farming::Group>,
    farm_observed:Option<Instant>,
    farm_notice:String,
    panel:Option<vision::PanelRect>,
    pub panel_test:bool,
    pub ocr_status:String,
    ocr_job:Option<std::sync::mpsc::Receiver<Result<crate::character_ocr::Reading,String>>>,
    ocr_requested:bool,
    ocr_since:Instant,
    panel_open_pending:bool,
    pub panel_message:String,
    focus_paused: bool,
    elapsed: Duration,
    started: Option<Instant>,
    pub input: crate::input::Diagnostic,
    pub id: u64,
    log_last:String,
    log_at:Option<Instant>,
    pub target: Option<isize>,
    pub character: Character,
    worker: Option<Worker>,
    outline: overlay::Outline,
    pub status: String,
    pub latency: Option<f64>,
    pub fps: f64,
    pub changed: Option<Instant>,
}
impl Session {
    pub fn new(id:u64) -> Self {
        Self { ready_attempts:0,ready_retry_at:None,invocation_attempted:0,invocation_pending:None,invocation_wait:None,turn_visual_frames:0,turn_visual_active:false,spell_calibrating:false,spell_first:None,spell_key_down:false,spell_icons:Vec::new(),spell_rect:None,spell_in_combat:false,invocation_mask:0,escape_at:None,combat_black_seen:false,return_frames:0,map_loading:false,map_stable:0,ready_at:None,victory_ocr:None,victory_probe:None,log_last:String::new(),log_at:None,victory_frames:0,result_seen:false,escape_sent:false,result_clear:0,combat_pending:false,engage_at:None,ready_sent:false,placement_frames:0,monster_count:None,engage_armed:false,monster_test:false,monster_click:false,farm_manual:false,farm_manual_boxes:Vec::new(),farm_manual_at:None,farm_groups:Vec::new(),farm_observed:None,farm_requested:false,farm_keyboard_prompted:false,farm_job:None,farm_since:None,farm_notice:String::new(),ocr_status:String::new(),ocr_job:None,ocr_requested:false,ocr_since:Instant::now(),panel:None, panel_test:false,panel_open_pending:false,panel_message:String::new(), focus_paused:false, input:Default::default(), elapsed:Duration::ZERO, started:None, id, target:None, character:Character::default(), worker:None, outline:Default::default(), status:"Sélectionnez une fenêtre".into(), latency:None, fps:0.0, changed:None }
    }
    pub fn running(&self)->bool { self.worker.is_some() }
    pub fn bind(&mut self,target:Option<isize>) {
        if self.target != target {
            self.stop();
            self.target=target;
            self.panel=None;
            self.input.open_keyboard_prompt();
            self.character=Character::default();
            self.status="Fenêtre sélectionnée".into();
        }
    }
    pub fn start(&mut self) {
        if let Some(h)=self.target { if !self.running() { self.worker=Some(Worker::start(h,self.panel_test||self.ocr_requested)); self.started=Some(Instant::now()); self.status="Observation".into(); } }
    }
    pub fn toggle_monsters(&mut self){let enable=!self.monster_test;self.cancel_farm();self.monster_test=enable;self.farm_manual=enable;self.farm_notice=if enable{"Recherche des monstres"}else{"Test arrêté"}.into();}
    pub fn request_monster_click(&mut self){if self.monster_test{self.monster_click=true;self.farm_notice="Clic unique armé : activez le jeu".into();}}
    pub fn toggle_farm_manual(&mut self){let enable=!self.farm_manual;self.cancel_farm();self.farm_manual=enable;self.farm_notice=if enable{"Maintenez Z manuellement"}else{"Test manuel arrêté"}.into();}
    pub fn farm_results(&self)->&[crate::farming::Group]{&self.farm_groups}
    pub fn farm_status(&self)->&str {if self.farm_notice.is_empty(){"En attente"}else{&self.farm_notice}}
    pub fn toggle_farm(&mut self){if self.farm_requested{self.cancel_farm();self.farm_notice="Analyse annulée".into();return;}if self.target.is_none(){self.farm_notice="Sélectionnez le jeu".into();return;}self.farm_requested=true;self.farm_notice="Commande reçue : activez le jeu".into();if !self.running()&&!self.focus_paused{self.start();}}
    fn cancel_farm(&mut self){self.ready_attempts=0;self.ready_retry_at=None;self.engage_at=None;self.turn_visual_frames=0;self.turn_visual_active=false;self.invocation_pending=None;self.invocation_attempted=0;self.invocation_wait=None;self.escape_at=None;self.combat_black_seen=false;self.return_frames=0;self.map_loading=false;self.map_stable=0;self.ready_at=None;self.victory_ocr=None;self.victory_probe=None;self.victory_frames=0;self.result_seen=false;self.escape_sent=false;self.escape_at=None;self.result_clear=0;self.engage_armed=false;self.combat_pending=false;self.combat_black_seen=false;self.return_frames=0;self.ready_sent=false;self.ready_at=None;self.victory_ocr=None;self.victory_probe=None;self.placement_frames=0;self.monster_test=false;self.monster_click=false;self.farm_manual=false;self.farm_manual_boxes.clear();self.farm_manual_at=None;if self.farm_since.is_some(){if let Some(h)=self.target{self.input.release_groups(h);}}self.farm_groups.clear();self.farm_observed=None;self.farm_requested=false;self.farm_keyboard_prompted=false;self.farm_job=None;self.farm_since=None;self.farm_notice.clear();}
    pub fn pause(&mut self) { self.cancel_farm(); self.panel=None; self.focus_paused=false; self.input.cancel(); if let Some(start)=self.started.take() {self.elapsed+=start.elapsed();} self.worker=None; self.fps=0.0; self.status="En pause".into(); }
    pub fn stop(&mut self) { self.cancel_farm(); self.ocr_job=None;self.ocr_requested=false; self.panel_test=false;self.panel_open_pending=false; self.panel=None; self.focus_paused=false; self.input.cancel(); self.started=None; self.elapsed=Duration::ZERO; self.worker=None; self.fps=0.0; self.latency=None; self.changed=None; self.status="Arrêté".into(); }
    pub fn refresh_character(&mut self){if self.target.is_none()||self.ocr_job.is_some(){return;}self.ocr_requested=true;self.ocr_since=Instant::now();self.ocr_status="Activez le jeu ; ouverture C".into();self.panel_open_pending=self.panel.is_none();if let Some(h)=self.target{if self.running(){self.worker=Some(Worker::start(h,true));}}}
    pub fn ocr_busy(&self)->bool { self.ocr_requested || self.ocr_job.is_some() }
    pub fn panel_geometry(&self)->Option<vision::PanelRect>{self.panel}
    pub fn toggle_panel_test(&mut self){
        if self.target.is_none(){return;}
        self.panel_test=!self.panel_test;
        self.panel_message=if self.panel_test {"Activez le jeu et ouvrez C manuellement pour calibrer.".into()}else{"Diagnostic masqué".into()};
        if let Some(h)=self.target {if self.running(){self.worker=Some(Worker::start(h,self.panel_test||self.ocr_requested));}}
    }
    pub fn test_character_ocr(&mut self){
        if self.ocr_busy()||self.target.is_none(){return;}
        self.panel_test=true;
        self.refresh_character();
    }
    fn log_event(&self,event:&str){
        use std::io::Write;
        let stamp=std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default();
        let path=std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("osafarm-events.log");
        match std::fs::OpenOptions::new().create(true).append(true).open(path){
            Ok(mut file)=>{if let Err(e)=writeln!(file,"{}.{:03} UTC_EPOCH pid={} session={} {}",stamp.as_secs(),stamp.subsec_millis(),std::process::id(),self.id,event){eprintln!("Journal OsaFarm : {e}");}},
            Err(e)=>eprintln!("Journal OsaFarm : {e}"),
        }
    }
    pub fn tick(&mut self, selected:bool, shortcuts:&crate::shortcuts::Profile) {
        self.input.tick(self.target,selected);

        if let Some(command)=self.outline.command() {
            if selected && self.target.is_some() { match command {
                overlay::Command::CalibrateSpells=>{self.spell_in_combat=self.spell_in_combat||self.turn_visual_active||self.placement_frames>=2;self.cancel_farm();self.input.cancel();self.spell_key_down=true;self.spell_calibrating=!self.spell_calibrating;self.spell_first=None;self.farm_notice=if self.spell_calibrating{"Coin haut gauche : Ctrl + clic"}else{"Calibration annulée"}.into();},
                overlay::Command::InvocationSlot(i)=>{if i<24&&!shortcuts.spell_key(i).trim().is_empty(){self.invocation_mask^=1u32<<i;self.log_event(&format!("INVOCATION CONFIG mask={}",self.invocation_mask));}},
                overlay::Command::CombatAuto=>{let arm=!self.engage_armed;self.cancel_farm();self.panel_test=false;self.panel_open_pending=false;self.ocr_requested=false;self.ocr_job=None;self.spell_calibrating=false;self.spell_first=None;self.engage_armed=arm;if arm&&!self.running()&&!self.focus_paused{self.start();}self.farm_notice=if self.engage_armed{"Engagement armé"}else{"Engagement désactivé"}.into();},
                overlay::Command::ConfirmEnd=>{if self.combat_pending{self.engage_armed=false;self.combat_pending=false;self.spell_in_combat=false;self.ready_sent=false;self.result_seen=false;self.escape_sent=false;self.result_clear=0;self.victory_frames=0;self.farm_notice="Fin confirmée : réactivez engagement".into();}},
                overlay::Command::Start=>self.start(),
                overlay::Command::KeyboardYes=>self.input.keyboard_action(self.target,true),
                overlay::Command::KeyboardNo=>self.input.keyboard_action(self.target,false),
                overlay::Command::Pause=>if self.running() || self.focus_paused {self.pause();},
            }}
        }
        let inactive=selected && self.target.is_some_and(|h|!crate::input::game_active(h));
        if inactive && self.running() {
            if let Some(start)=self.started.take(){self.elapsed+=start.elapsed();}
            self.worker=None;
            self.fps=0.0;
            self.focus_paused=true; self.panel=None;
            self.status="En pause".into();
        } else if self.focus_paused && selected && !inactive {
            self.focus_paused=false;
            self.start();
        }
        if selected && !inactive && (self.panel_test||self.ocr_requested) {
            if let Some(h)=self.target {
                if self.panel_open_pending {
                    self.panel_open_pending=false;self.ocr_since=Instant::now();
                    self.panel_message=match self.input.open_character(h){Ok(())=>"C envoyé ; recherche du panneau".into(),Err(e)=>format!("{e} ; ouvrez C manuellement")};
                }
                if !self.running(){self.start();}
            }
        }
        if self.input.emergency_pressed(){self.cancel_farm();self.spell_calibrating=false;self.spell_first=None;}
        if inactive || !selected || !self.running() || self.input.emergency_pressed() {
            self.turn_visual_frames = 0;
            self.turn_visual_active = false;
            self.invocation_pending=None;
        }
        let down=crate::input::calibration_click();
        if selected&&!inactive&&self.spell_calibrating&&down&&!self.spell_key_down {if let Some(h)=self.target {if let Some(p)=crate::input::cursor_target(h){self.log_event(&format!("SPELL CALIBRATION point={p:?}"));if let Some(a)=self.spell_first {if let Ok(image)=vision::capture(Some(h)){let [w,t]=image.size;let (x,y)=(a.0 as usize,a.1 as usize);let (right,bottom)=(p.0 as usize,p.1 as usize);if a.0>=0&&a.1>=0&&p.0>=0&&p.1>=0&&right<=w&&bottom<=t&&right.saturating_sub(x)>=120&&bottom.saturating_sub(y)>=20 {let rect=Some((x,y,right,bottom));let icons:Vec<String>=(0..24).map(|i|{let mut out=String::new();for yy in 0..21 {for xx in 0..21 {let sx=x+((i%12)*21+xx)*(right-x)/(12*21);let sy=y+((i/12)*21+yy)*(bottom-y)/(2*21);let c=image.pixels[sy*w+sx];out.push_str(&format!("{:02x}{:02x}{:02x}",c.r(),c.g(),c.b()));}}out}).collect();self.spell_rect=rect;self.spell_icons=icons;self.spell_calibrating=false;self.spell_first=None;self.farm_notice="Barre calibrée".into();self.log_event("SPELL CALIBRATION OK");}else{self.farm_notice="Rectangle invalide : Ctrl + clic en bas à droite".into();}}}else{self.spell_first=Some(p);self.farm_notice="Coin bas droit : Ctrl + clic".into();}}}}
        self.spell_key_down=down;
        if inactive||!selected||self.farm_observed.is_some_and(|t|t.elapsed()>Duration::from_secs(8)){self.farm_observed=None;}
        if self.farm_manual && selected && !inactive{
            if self.farm_manual_at.map_or(true,|t|t.elapsed()>Duration::from_millis(200)){
                self.farm_manual_at=Some(Instant::now());
                if let Some(h)=self.target{match vision::capture(Some(h)){Ok(image)=>{self.farm_manual_boxes=if self.monster_test{crate::farming::monster_boxes(&image)}else{crate::farming::manual_boxes(&image)};if self.monster_test{self.monster_count=Some(self.farm_manual_boxes.len());}self.farm_notice=format!("{} candidats | {}x{}",self.farm_manual_boxes.len(),image.size[0],image.size[1]);if self.monster_click&&self.monster_test{self.monster_click=false;if let Some(g)=self.farm_manual_boxes.first(){self.farm_notice=match crate::input::click_monster(h,g.x,g.y+g.height/2){Ok(_)=>"Clic transmis : vérifiez le combat".into(),Err(e)=>e};self.monster_test=false;self.farm_manual=false;self.farm_manual_boxes.clear();}else{self.farm_notice="Aucun monstre candidat : clic annulé".into();}}},Err(e)=>{self.farm_manual_boxes.clear();self.farm_notice=format!("Capture : {e}");}}}
            }
        }else{self.farm_manual_boxes.clear();if inactive||!selected{self.farm_manual_at=None;}}
        if selected&&!inactive&&!self.spell_calibrating&&!self.farm_manual&&!self.farm_requested&&!self.ocr_busy()&&!self.panel_test {
            if self.farm_manual_at.map_or(true,|t|t.elapsed()>Duration::from_millis(500)){
                self.farm_manual_at=Some(Instant::now());
                if let Some(h)=self.target{
                    match vision::capture(Some(h)){
                        Ok(image)=>{
 let loading=crate::farming::loading_frame(&image);
 if loading {
 self.turn_visual_frames=0;self.turn_visual_active=false;
 if self.combat_pending&&self.ready_at.is_some_and(|t|t.elapsed()>=Duration::from_secs(5))&&!self.combat_black_seen{self.combat_black_seen=true;self.log_event("TRANSITION COMBAT_BLACK_SEEN");}
 self.return_frames=0;
 if !self.map_loading{self.log_event("TRANSITION MAP_LOADING");}
 self.map_loading=true;self.map_stable=0;self.result_clear=0;self.victory_frames=0;self.victory_ocr=None;self.monster_count=None;
 self.farm_notice="Chargement de la carte : attente".into();
 }else{
 if self.map_loading{self.map_stable=self.map_stable.saturating_add(1);if self.map_stable>=4{self.map_loading=false;self.log_event("TRANSITION MAP_STABLE");}}
 let hud_turn=self.combat_pending&&!self.map_loading&&crate::farming::turn_visual_candidate(&image);
 let placement_raw=crate::farming::placement_visible(&image);
 let placement=!self.ready_sent&&placement_raw;
 if self.combat_pending && self.ready_sent && placement_raw && !hud_turn && self.ready_at.is_some_and(|t|t.elapsed()>=Duration::from_secs(4)) { self.ready_sent=false; self.ready_at=None; self.log_event("READY NOT CONFIRMED"); }
 let placement=placement||(!self.ready_sent&&placement_raw);
 if self.combat_pending&&(placement||hud_turn) {self.spell_in_combat=true;}
 if self.combat_pending&&((placement&&self.placement_frames>=1)||(hud_turn&&!placement)) {self.engage_at=None;}
 if self.engage_at.is_some_and(|t|t.elapsed()>=Duration::from_secs(12))&&!self.map_loading&&!placement&&!hud_turn {self.engage_at=None;self.combat_pending=false;self.ready_sent=false;self.ready_at=None;self.engage_armed=false;self.log_event("ENGAGEMENT TIMEOUT");self.farm_notice="Engagement non confirmé : réarmez après vérification".into();}
 // A session can be armed after combat has already started.
 if hud_turn && !placement && self.engage_armed && self.running() && self.combat_pending && self.ready_at.is_none() {
 self.combat_pending=true;
 self.ready_sent=true;
 self.ready_at=Some(Instant::now()-Duration::from_secs(5));
 self.log_event("TRANSITION EXISTING_COMBAT");
 }
 let eligible=!self.map_loading&&self.combat_pending&&!placement&&self.ready_at.is_some_and(|t|t.elapsed()>=Duration::from_secs(5));
 let visual=eligible&&crate::farming::victory_visible(&image);
 let mut confirmed=false;
 let mut rejected=false;
 if let Some(rx)=&self.victory_ocr{match rx.try_recv(){Ok(v)=>{confirmed=v&&visual;rejected=!v;self.victory_ocr=None;self.log_event(&format!("RESULT OCR confirmed={confirmed}"));},Err(std::sync::mpsc::TryRecvError::Disconnected)=>{self.victory_ocr=None;},_=>{}}}
 if visual&&(!self.result_seen||self.escape_sent)&&self.victory_ocr.is_none()&&self.victory_probe.map_or(true,|t|t.elapsed()>=Duration::from_secs(2)){
 self.victory_probe=Some(Instant::now());let (tx,rx)=std::sync::mpsc::channel();self.victory_ocr=Some(rx);let frame=image.clone();std::thread::spawn(move||{let _=tx.send(crate::farming::victory_text(&frame));});
 }
 let victory=visual&&(confirmed||(self.result_seen&&!self.escape_sent));
 if confirmed{self.victory_frames=1;self.result_clear=0;}
 if placement{self.victory_ocr=None;}
 if self.combat_pending&&!self.result_seen{self.farm_notice=format!("Combat : placement={} prêt={} tour={} invocations={}",placement,self.ready_sent,hud_turn,self.invocation_mask.count_ones());}
 if self.combat_pending && !self.map_loading && !self.result_seen && !visual && hud_turn && (self.ready_sent || !placement) { self.turn_visual_frames=self.turn_visual_frames.saturating_add(1); } else { self.turn_visual_frames=0; }
 let turn_candidate=self.turn_visual_frames>=2;
 if turn_candidate!=self.turn_visual_active {self.turn_visual_active=turn_candidate;self.log_event(if turn_candidate {"TURN VISUAL CANDIDATE"} else {"TURN VISUAL LOST"});}
 if !turn_candidate || !self.engage_armed || !self.running() || self.input.emergency_pressed() {
 if self.turn_visual_frames==0 {self.invocation_pending=None;self.invocation_attempted=0;self.invocation_wait=None;}
 } else if self.invocation_wait.map_or(true,|at|Instant::now()>=at) {
 if let Some((at,slot,before))=self.invocation_pending.take() {
 if at.elapsed()<Duration::from_millis(800) {self.invocation_pending=Some((at,slot,before));}
 else {
 let [w,height]=image.size;
 let blue=|c:eframe::egui::Color32| c.b()>145 && c.g()>75 && c.b().saturating_sub(c.r())>65 && c.b().saturating_sub(c.g())>15;
 let mut target=None;
 if before.size==image.size && w>320 && height>240 {
 'scan: for y in (height/8..height*3/4).step_by(4) {for x in (w/8..w*7/8).step_by(4) {
 if [-4i32,0,4].iter().all(|dy|[-8i32,0,8].iter().all(|dx|{let p=(y as i32+dy) as usize*w+(x as i32+dx) as usize;blue(image.pixels[p])&&!blue(before.pixels[p])})) {target=Some((x as i32,y as i32));break 'scan;}
 }}
 }
 if let Some((x,y))=target {let result=crate::input::click_monster(h,x,y);self.log_event(&format!("INVOCATION TARGET slot={} x={} y={} result={:?}",slot+1,x,y,result));}
 else {self.log_event(&format!("INVOCATION NO TARGET slot={}",slot+1));}
 self.invocation_wait=Some(Instant::now()+Duration::from_millis(1500));
 }
 } else if let Some(slot)=(0..24usize).find(|i|self.invocation_mask & !self.invocation_attempted & (1u32<<*i)!=0) {
 self.invocation_attempted|=1u32<<slot;
 match self.input.spell_shortcut(h,shortcuts.spell_key(slot)){
 Ok(())=>{self.invocation_pending=Some((Instant::now(),slot,image.clone()));self.log_event(&format!("INVOCATION SELECT slot={} key={}",slot+1,shortcuts.spell_key(slot)));},
 Err(e)=>{self.invocation_attempted&=!(1u32<<slot);self.invocation_wait=Some(Instant::now()+Duration::from_secs(2));self.log_event(&format!("INVOCATION ERROR {e}"));self.farm_notice=e;}
 }
 }
 }
 if victory {
 self.victory_frames=self.victory_frames.saturating_add(1);self.result_clear=0;
 if self.combat_pending&&self.victory_frames>=2 {
 self.result_seen=true;
 if !self.input.keyboard_ready(h){self.farm_notice="Résultat détecté : Échap manuel requis".into();}
 if self.engage_armed&&self.running()&&!self.escape_sent&&self.input.keyboard_ready(h)&&!self.input.emergency_pressed(){
 self.escape_sent=true;self.log_event("ACTION ESCAPE");self.farm_notice=match self.input.dismiss_result(h){Ok(())=>{self.escape_at=Some(Instant::now());self.victory_ocr=None;self.victory_probe=None;"Échap transmis : attente fermeture".into()},Err(e)=>e};
 }
 }
 }else{self.victory_frames=0;if self.result_seen{if !visual||rejected{self.result_clear=self.result_clear.saturating_add(1);}}}
 if placement{self.placement_frames=self.placement_frames.saturating_add(1);if !self.map_loading&&self.engage_armed&&self.combat_pending&&!self.ready_sent&&self.running()&&self.placement_frames>=2&&self.ready_attempts<3&&self.ready_retry_at.map_or(true,|t|t.elapsed()>=Duration::from_secs(2)){if self.input.keyboard_ready(h){self.ready_attempts+=1;self.ready_retry_at=Some(Instant::now());self.log_event("ACTION F1");self.farm_notice=match self.input.ready_combat(h){Ok(())=>{self.ready_sent=true;self.ready_at=Some(Instant::now());"F1 transmis : attente du combat".into()},Err(e)=>{self.log_event(&format!("READY ERROR {e}"));e}};}else{self.farm_notice="Placement : F1 manuel requis, clavier non validé".into();}}}else{self.placement_frames=0;}let candidates=crate::farming::monster_boxes(&image);self.monster_count=Some(candidates.len());
 if self.combat_black_seen&&!self.map_loading&&!placement&&!visual&&!hud_turn&&!self.ready_sent&&!candidates.is_empty(){self.return_frames=self.return_frames.saturating_add(1);}else{self.return_frames=0;}
 if self.combat_pending&&self.return_frames>=3{
 self.result_seen=true;self.result_clear=4;self.log_event("TRANSITION MAP_RETURN_FALLBACK");
 }
 if let Some(at)=self.escape_at{if at.elapsed()<Duration::from_secs(5){self.farm_notice=format!("Retour carte : attente {} s",5-at.elapsed().as_secs());}else if self.combat_pending{self.farm_notice=format!("Retour carte : confirmation {}/4",self.result_clear);}}
 if self.result_seen&&self.result_clear>=4&&self.victory_ocr.is_none()&&!self.map_loading&&!placement&&!victory&&self.escape_at.map_or(true,|at|at.elapsed()>=Duration::from_secs(5)){self.combat_pending=false;self.ready_sent=false;self.result_seen=false;self.escape_sent=false;self.result_clear=0;self.spell_in_combat=false;self.farm_notice="Résultat fermé : reprise de la recherche".into();self.log_event("TRANSITION RESULT_CLOSED");}
                            if self.engage_armed&&!self.map_loading&&!self.combat_pending&&!victory&&self.running()&&!self.input.emergency_pressed()&&!self.input.keyboard_ready(h){self.farm_notice="Validez le clavier avant engagement".into();if self.input.keyboard_panel().is_none(){self.input.open_keyboard_prompt();}}
                            if self.engage_armed&&!self.map_loading&&!self.combat_pending&&!victory&&self.running()&&!self.input.emergency_pressed()&&self.input.keyboard_ready(h)&&self.input.keyboard_panel().is_none()&&(!placement||!candidates.is_empty()){
                                self.farm_notice=format!("Recherche : {} candidats",candidates.len());if let Some(g)=candidates.first(){self.log_event(&format!("ACTION CLICK x={} y={} candidates={}",g.x,g.y+g.height/2,candidates.len()));self.farm_notice=match crate::input::click_monster(h,g.x,g.y+g.height/2){Ok(_)=>{self.combat_pending=true;self.ready_attempts=0;self.ready_retry_at=None;self.invocation_attempted=0;self.invocation_pending=None;self.invocation_wait=None;self.engage_at=Some(Instant::now());self.escape_at=None;self.combat_black_seen=false;self.return_frames=0;self.ready_sent=false;self.ready_at=None;self.victory_ocr=None;self.victory_probe=None;"Clic transmis : attente placement".into()},Err(e)=>{self.engage_armed=false;e}};}
                            }
                        }
                        },Err(e)=>{self.invocation_pending=None;self.invocation_wait=None;self.turn_visual_frames=0;self.turn_visual_active=false;self.map_loading=true;self.map_stable=0;self.result_clear=0;self.victory_ocr=None;self.monster_count=None;self.farm_notice=format!("Capture : {e}");}
                    }
                }
            }
        }
        if self.engage_armed&&!self.combat_pending{if inactive{self.farm_notice="Attente : jeu inactif".into();}else if !self.running(){self.farm_notice="Attente : session en pause".into();}else if self.farm_manual||self.farm_requested||self.ocr_busy()||self.panel_test{self.farm_notice="Attente : diagnostic actif".into();}else if self.placement_frames>0{self.farm_notice="Attente : placement détecté".into();}}
        let ready=self.target.is_some_and(|h|self.input.keyboard_ready(h));
        if self.farm_requested {
            if !selected||inactive||!ready||!self.running()||self.ocr_busy(){
                if self.farm_since.take().is_some(){if let Some(h)=self.target{self.input.release_groups(h);}}self.farm_job=None;
                self.farm_notice=if !selected||inactive {"Analyse : pause, jeu inactif"}else if !ready {"Analyse : pause, validez le clavier"}else if self.ocr_busy() {"Analyse : attente OCR personnage"}else{"Analyse : session en pause"}.into();
                if selected&&!ready&&self.input.keyboard_panel().is_none() {self.input.open_keyboard_prompt();self.farm_keyboard_prompted=true;}
            }else if self.farm_since.is_none()&&self.farm_job.is_none(){
                self.farm_keyboard_prompted=false;
                if let Some(h)=self.target {match self.input.show_groups(h){
                    Ok(())=>{self.farm_since=Some(Instant::now());self.farm_notice="Z maintenu : capture dans 350 ms".into();},
                    Err(e)=>{self.farm_requested=false;self.farm_notice=e;}
                }}
            }
        }
        if self.farm_since.is_some_and(|t|t.elapsed()>Duration::from_millis(350)){
            self.farm_since=None;
            if let Some(h)=self.target{let captured=if crate::input::game_active(h){vision::capture(Some(h))}else{Err("Jeu inactif".into())};self.input.release_groups(h);let(tx,rx)=std::sync::mpsc::channel();self.farm_job=Some(rx);std::thread::spawn(move||{let _=tx.send(captured.and_then(|image|crate::farming::scan(&image)));});}
        }
        if let Some(rx)=&self.farm_job{match rx.try_recv(){
            Ok(result)=>{self.farm_requested=false;self.farm_job=None;self.farm_notice=match result{Ok(groups)=>{let count=groups.iter().filter(|g|g.level>0&&g.xp>0).count();let msg=if count>0{format!("{count}/{} fiables | meilleur : {} XP",groups.len(),groups[0].xp)}else{format!("0/{} fiables : diagnostic OCR",groups.len())};self.farm_groups=groups;self.farm_observed=Some(Instant::now());msg},Err(e)=>e};},
            Err(std::sync::mpsc::TryRecvError::Disconnected)=>{self.farm_requested=false;self.farm_job=None;self.farm_notice="Analyse interrompue".into();},_=>{}
        }}
        let state=if self.running() {overlay::State::Running} else if self.status=="En pause" {overlay::State::Paused} else {overlay::State::Stopped};
        let seconds=(self.elapsed+self.started.map(|t|t.elapsed()).unwrap_or_default()).as_secs();
        if let Some(worker)=&self.worker {
            if let Ok(mut slot)=worker.latest.try_lock() {
                if let Some(s)=slot.take() { if self.ocr_requested && self.ocr_job.is_none() && !self.panel_open_pending && self.ocr_since.elapsed()>Duration::from_millis(350){if let Some(job)=s.job{let (tx,rx)=std::sync::mpsc::channel();self.ocr_job=Some(rx);self.ocr_status="Lecture OCR en cours".into();std::thread::spawn(move||{let _=tx.send(crate::character_ocr::run(job));});}} self.panel=s.panel;if self.panel_test {if let Some((x,y,w,h))=s.panel {self.panel_message=format!("Panneau détecté : {x},{y} | {w} × {h}");}else if !self.panel_open_pending {self.panel_message="Aucun candidat visuel détecté".into();}} self.latency=Some(s.latency); self.fps=s.fps; self.status=s.status; self.changed=s.changed; }
            }
        }
        if let Some(rx)=&self.ocr_job {match rx.try_recv(){Ok(result)=>{self.ocr_job=None;self.ocr_requested=false;match result{Ok(r)=>{if let Some(name)=r.name{self.character.name=name;}self.character.stats=r.stats;self.ocr_status=if self.character.stats.iter().all(Option::is_some){"Caractéristiques lues (à vérifier)".into()}else{"Lecture partielle : déplacez le panneau puis actualisez".into()};},Err(e)=>self.ocr_status=e}},Err(std::sync::mpsc::TryRecvError::Disconnected)=>{self.ocr_job=None;self.ocr_requested=false;self.ocr_status="OCR interrompu".into();},_=>{}}}else if self.ocr_requested && !inactive && self.ocr_since.elapsed()>Duration::from_secs(4){self.ocr_status="Déplacez la fenêtre Caractéristiques pour faciliter la détection".into();}
        let snapshot=format!("escape_wait={} black_seen={} return_frames={} loading={} stable={} selected={} focus={} running={} engagement={} combat_pending={} keyboard={} placement={} victory={} result_seen={} escape_sent={} ready_sent={} clear={} monsters={:?} manual={} analysis={} ocr={} panel_test={} status={:?}",self.escape_at.is_some_and(|at|at.elapsed()<Duration::from_secs(5)),self.combat_black_seen,self.return_frames,self.map_loading,self.map_stable,selected,!inactive,self.running(),self.engage_armed,self.combat_pending,ready,self.placement_frames>0,self.victory_frames>0,self.result_seen,self.escape_sent,self.ready_sent,self.result_clear,self.monster_count,self.farm_manual,self.farm_requested,self.ocr_busy(),self.panel_test,self.farm_notice);
        if snapshot!=self.log_last||self.log_at.map_or(true,|t|t.elapsed()>=Duration::from_secs(10)){
            self.log_event(&snapshot);self.log_last=snapshot;self.log_at=Some(Instant::now());
        }
        let safe_name=self.character.name.replace('|',"¦");
        let stats=format!("{}|VIT {}  FOR {}|INT {}  CHA {}|AGI {}  SAG {}",if self.character.name.is_empty(){"Personnage"}else{&safe_name},self.character.stats[0].map_or("?".into(),|v|v.to_string()),self.character.stats[1].map_or("?".into(),|v|v.to_string()),self.character.stats[2].map_or("?".into(),|v|v.to_string()),self.character.stats[3].map_or("?".into(),|v|v.to_string()),self.character.stats[4].map_or("?".into(),|v|v.to_string()),self.character.stats[5].map_or("?".into(),|v|v.to_string()));
        let safe_notice=self.farm_notice.replace('|',"¦");
        let stats=format!("{stats}|{}|{}|{}",if safe_notice.is_empty(){"En attente"}else{&safe_notice},if ready{"Clavier disponible"}else{"Clavier non validé"},if self.engage_armed{1}else{0});
        let stats=format!("{stats}|{}|{}",self.monster_count.map_or("?".into(),|n|n.to_string()),if self.engage_armed{1}else{0});
        let stats=format!("{stats}|{}",self.invocation_mask);
        let stats=(0..24).fold(stats,|mut s,i|{s.push('|');s.push_str(&shortcuts.spell_key(i).replace('|',"¦"));s});
        let stats=format!("{stats}|{}|{}",if self.spell_calibrating{1}else{0},(0..24).map(|i|self.spell_icons.get(i).map(String::as_str).unwrap_or("")).collect::<Vec<_>>().join("|"));
        let stats=format!("{stats}|{}",(if self.spell_calibrating{self.spell_rect}else{None}).map(|(x,y,r,b)|format!("{x},{y},{r},{b}")).unwrap_or_default());
        self.outline.update(if selected {self.target} else {None},state,seconds,self.input.notice().as_deref(),self.input.marker(),if self.farm_manual||self.combat_pending||self.placement_frames>0{None}else{self.input.keyboard_panel().or(if inactive {Some(3)}else{None})},if self.panel_test && self.running() && !inactive {self.panel}else{None},Some(&stats),self.farm_manual,if self.farm_manual{&self.farm_manual_boxes}else if self.farm_observed.is_some(){&self.farm_groups}else{&[]});
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn characters_are_isolated() {
        let mut a=Session::new(1); let b=Session::new(2);
        a.character.name="Test".into(); a.character.level=Some(20);
        assert!(b.character.name.is_empty()); assert_eq!(b.character.level,None);
        a.bind(Some(1)); assert_eq!(a.character.level,None);
    }
}
