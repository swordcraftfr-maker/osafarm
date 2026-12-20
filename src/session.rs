mod plan;
mod result;
use crate::{capture_geometry as geo, vision, overlay};
use std::time::{Duration, Instant};

fn valid_spell_rect([w,h]:[usize;2],(x,y):(i32,i32),(right,bottom):(i32,i32))->bool {
    x>=0&&y>=0&&right>x&&bottom>y&&right as usize<=w&&bottom as usize<=h
        &&(right-x) as usize>=geo::x(w,geo::SPELL_RECT_MIN[0])
        &&(bottom-y) as usize>=geo::y(h,geo::SPELL_RECT_MIN[1])
}

struct SpellSnapshot {
    image:eframe::egui::ColorImage,
    texture:eframe::egui::TextureHandle,
    first:Option<eframe::egui::Pos2>,
    selection:Option<((i32,i32),(i32,i32))>,
}

use crate::combat_vision::Detector;

struct SummonPreview {
    image: eframe::egui::ColorImage,
    before: Option<eframe::egui::ColorImage>,
    mask: Option<eframe::egui::TextureHandle>,
    isolated: bool,
    picker: bool,
    error: Option<&'static str>,
    texture: eframe::egui::TextureHandle,
    centers: Vec<(i32, i32)>,
    target: Option<(i32, i32)>,
    summary: String,
}

fn snapshot_point(size:[usize;2],preview:eframe::egui::Rect,p:eframe::egui::Pos2)->(i32,i32) {
    let x=((p.x-preview.left())/preview.width()).clamp(0.0,1.0);
    let y=((p.y-preview.top())/preview.height()).clamp(0.0,1.0);
    ((x*size[0] as f32).round() as i32,(y*size[1] as f32).round() as i32)
}

#[cfg(test)]
#[test]
fn spell_rect_matches_at_three_resolutions() {
    for [w,h] in geo::TEST_SIZES {
        let x=geo::x(w,120) as i32;
        let y=geo::y(h,100) as i32;
        let width=geo::x(w,120) as i32;
        let height=geo::y(h,20) as i32;
        assert!(valid_spell_rect([w,h],(x,y),(x+width,y+height)));
        assert!(!valid_spell_rect([w,h],(x,y),(x+width-1,y+height)));
        assert!(!valid_spell_rect([w,h],(x,y),(x+width,y+height-1)));
        assert!(!valid_spell_rect([w,h],(x,y),(x+width,h as i32+1)));
    }
}

// Dropping a receiver invalidates the result, not the running OCR process.
// Keep a global bound even across focus changes, cancellations and closed sessions.
fn spawn_ocr<T:Send+'static>(job:impl FnOnce()->T+Send+'static)->Result<std::sync::mpsc::Receiver<T>,String>{
    use std::sync::atomic::{AtomicUsize,Ordering::Relaxed};
    static ACTIVE:AtomicUsize=AtomicUsize::new(0);
    struct Slot;
    impl Drop for Slot {fn drop(&mut self){ACTIVE.fetch_sub(1,Relaxed);}}
    let mut active=ACTIVE.load(Relaxed);
    loop {
        if active>=3 {return Err("OCR occupé : réessayez".into());}
        match ACTIVE.compare_exchange_weak(active,active+1,Relaxed,Relaxed){Ok(_)=>break,Err(current)=>active=current}
    }
    let slot=Slot;
    let (tx,rx)=std::sync::mpsc::channel();
    std::thread::Builder::new().name("osafarm-ocr".into()).spawn(move||{let _slot=slot;let _=tx.send(job());}).map_err(|e|format!("Démarrage OCR : {e}"))?;
    Ok(rx)
}

use crate::combat_vision::ActionLabel;

type ActionReading = (Vec<u8>, Option<ActionLabel>);

#[derive(Default)]
struct ActionOcr {
    last_probe: Option<Instant>,
    pending: Option<std::sync::mpsc::Receiver<ActionReading>>,
    cached: Option<ActionReading>,
    confirmed: Option<ActionLabel>,
    failure_reported: bool,
}

impl ActionOcr {
    fn diagnostic(&mut self, mask: Vec<u8>, visual: ActionLabel) -> Option<&'static str> {
        let mut failed = false;
        if let Some(rx) = &self.pending {
            match rx.try_recv() {
                Ok(result) => {
                    failed = result.1.is_none();
                    self.cached = Some(result);
                    self.pending = None;
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    failed = true;
                    self.pending = None;
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => {}
            }
        }
        if failed && !self.failure_reported {
            self.failure_reported = true;
            return Some("ACTION OCR UNAVAILABLE");
        }
        // Both labels can share the same bounds, so key the cache by the text mask.
        if let Some((_, Some(label))) = self.cached.as_ref().filter(|(key, _)| *key == mask) {
            if *label == visual && self.confirmed != Some(visual) {
                self.confirmed = Some(visual);
                return Some(match visual {
                    ActionLabel::Ready => "ACTION OCR CONFIRMED READY",
                    ActionLabel::EndTurn => "ACTION OCR CONFIRMED END TURN",
                });
            }
            return None;
        }
        if self.pending.is_none() && self.last_probe.map_or(true, |t| t.elapsed() >= Duration::from_secs(2)) {
            self.last_probe = Some(Instant::now());
            self.pending = spawn_ocr(move || {
                let label = crate::combat_vision::read_action_label(&mask);
                (mask, label)
            }).ok();
            failed |= self.pending.is_none();
        }
        if failed && !self.failure_reported {
            self.failure_reported = true;
            return Some("ACTION OCR UNAVAILABLE");
        }
        None
    }
}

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
                 let result = vision::capture(Some(target));
                let latency = start.elapsed().as_secs_f64()*1000.0;
                let mut panel=None;let mut job=None;
                let status = match result {
                    Ok(image) => {
                        if detect {
                            if frame_size!=Some(image.size){frame_size=Some(image.size);tracked=None;pending_jump=None;}
                            if let Some(next)=vision::character_panel(&image,tracked){
                                let [w,h]=image.size;
                                let sx=|v|geo::x(w,v) as i32;let sy=|v|geo::y(h,v) as i32;
                                let jump=tracked.is_some_and(|old| (old.0-next.0).abs()>old.2/2 || (old.1-next.1).abs()>old.3/2 || (old.2-next.2).abs()>old.2/5);
                                let accept=if jump {let n=match pending_jump {Some((p,n)) if (p.0-next.0).abs()<sx(geo::PANEL_JUMP_TOLERANCE[0]).max(1) && (p.1-next.1).abs()<sy(geo::PANEL_JUMP_TOLERANCE[1]).max(1) && (p.2-next.2).abs()<sx(geo::PANEL_JUMP_TOLERANCE[0]).max(1)=>n.saturating_add(1),_=>1};pending_jump=Some((next,n));n>=3}else{true};
                                if accept {pending_jump=None;last_seen=Instant::now();
                                tracked=Some(match tracked {
                                    Some(old) if (old.0-next.0).abs()<=sx(geo::PANEL_POSITION_DEADBAND[0]) && (old.1-next.1).abs()<=sy(geo::PANEL_POSITION_DEADBAND[1]) && (old.2-next.2).abs()<=sx(geo::PANEL_SIZE_DEADBAND[0]) && (old.3-next.3).abs()<=sy(geo::PANEL_SIZE_DEADBAND[1])=>old,
                                    Some(old) if next.2>old.2+old.2/8 || next.3>old.3+old.3/8=>{let w=next.2.min(old.2+sx(geo::PANEL_GROWTH_W).max(1));let h=geo::height_from_width(image.size,w as usize,1.0/vision::PANEL_RATIO) as i32;(next.0+(next.2-w)/2,next.1+(next.3-h)/2,w,h)},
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

#[derive(Clone, Debug, PartialEq, Eq)]
enum BlockReason {
    Paused, GameMissing, CapturePending, CaptureFailed(String), Diagnostic,
    ResultOpen, MapLoading, NotArmed, NotInCombat, UnstablePlacement, InactiveTurn, SendRefused(String),
}

impl BlockReason {
    fn message(&self) -> String {
        match self {
            Self::Paused => "Session en pause",
            Self::GameMissing => "Jeu absent : sélectionnez une fenêtre",
            Self::CapturePending => "En attente de la première capture",
            Self::CaptureFailed(error) => return format!("Capture en échec : {error}"),
            Self::Diagnostic => "Diagnostic ou calibration en cours",
            Self::ResultOpen => "Résultat ouvert · engagement suspendu",
            Self::MapLoading => "Carte en chargement ou non stabilisée",
            Self::NotArmed => "Engagement non armé",
            Self::NotInCombat => "Pas en combat",
            Self::UnstablePlacement => "Placement non stable",
            Self::InactiveTurn => "En attente d’un tour actif",
            Self::SendRefused(error) => return format!("Action interrompue · {error}"),
        }.into()
    }
}

#[derive(Clone, Copy, Default)]
enum DecisionCommand { #[default] None, ToggleEngagement, ConfirmEnd }

enum CombatInput<'a> { Key(&'a str), Click(i32,i32), Physical(i32, i32, [usize; 2]) }
#[derive(Clone, Copy)]
struct ClickCheck {
    slot:usize,
    point: (i32, i32),
    size: [usize; 2],
    deadline: Instant,
}

const COMBAT_CAPTURE_PERIOD: Duration = Duration::from_millis(250);
const ACTIVE_TURN_CAPTURE_PERIOD: Duration = Duration::from_millis(125);
const READY_RETRY_PERIOD: Duration = Duration::from_millis(750);
const END_TURN_RETRY_PERIOD: Duration = Duration::from_millis(1200);
const INVOCATION_FIRST_SCAN: Duration = Duration::from_millis(80);
const INVOCATION_PREVIEW_TIMEOUT: Duration = Duration::from_millis(900);
// Allow the next capture after the normal deadline, never a delayed VM resume.
const INVOCATION_MAX_AGE: Duration = Duration::from_millis(1500);
const ENGAGEMENT_TIMEOUT: Duration = Duration::from_secs(4);
const ENGAGEMENT_MAX_ATTEMPTS: usize = 2;

#[derive(Clone, Copy)]
struct MonsterPoint { x:i32, y:i32, size:[usize;2] }

impl MonsterPoint {
    fn near(self, other:Self) -> bool {
        self.size==other.size
            && self.x.abs_diff(other.x) as usize <= self.size[0]/50
            && self.y.abs_diff(other.y) as usize <= self.size[1]/50
    }
}

fn send_combat_input(input:&crate::input::Diagnostic,h:isize,action:CombatInput<'_>) -> Result<(),String> {
    match action {
        CombatInput::Key(key)=>input.spell_shortcut(h,key),
        CombatInput::Physical(x,y,size)=>crate::input::combat_mouse(h,x,y,size),
        CombatInput::Click(x,y)=>crate::input::click_monster(h,x,y).map(|_|()),
    }
}

fn reason_changed(previous:&mut Option<Option<BlockReason>>, next:Option<BlockReason>) -> bool {
    if previous.as_ref()==Some(&next) {return false;}
    *previous=Some(next);
    true
}

pub struct Session {
    decision_capture:Option<Result<(),String>>,
    decision_clear_map:bool,
    send_error:Option<String>,
    block_seen:Option<Option<BlockReason>>,
    pub monster_test:bool,
    pub monster_count:Option<usize>,
    engage_armed:bool,
    in_combat:bool,
    missing_combat_frames:u8,
    engage_at:Option<Instant>,
    engagement_seen:Vec<MonsterPoint>,
    engagement_tried:Vec<MonsterPoint>,
    ready_sent:bool,
    end_turn_sent:bool,
    end_turn_sent_at:Option<Instant>,
    end_turn_retried:bool,
    inactive_turn_frames:u8,
    map_loading:bool,
    map_stable:u8,
    turn_visual_frames:u8,
    turn_visual_active:bool,
    action_ocr:ActionOcr,
    ready_attempts:u8,
    ready_seen:bool,
    ready_position:Option<((i32,i32),[usize;2])>,
    placement_finished:bool,
    #[cfg(test)]
    test_clock:Option<Instant>,
    ready_retry_at:Option<Instant>,
    ready_last_sent:Option<Instant>,
    invocation_mask:u32,
    plan:plan::Plan,
    invocation_order:[usize;24],
    invocation_attempted:u32,
    invocation_pending:Option<(Instant,usize,eframe::egui::ColorImage)>,
    invocation_wait:Option<Instant>,
    physical_combat: bool,
    detector: Detector,
    click_check: Option<ClickCheck>,
    click_status: String,
    invocation_no_target:Option<usize>,
    spell_calibrating:bool,
    spell_snapshot:Option<SpellSnapshot>,
    summon_preview: Option<SummonPreview>,
    diagnostic_before: Option<eframe::egui::ColorImage>,
    spell_first:Option<(i32,i32)>,
    spell_key_down:bool,
    spell_icons:Vec<String>,
    spell_rect:Option<(usize,usize,usize,usize)>,
    spell_calibration_size:Option<[usize;2]>,
    grey_spell_slots:u32,
    victory_ocr:Option<std::sync::mpsc::Receiver<Result<bool,String>>>,
    victory_probe:Option<Instant>,
    result_seen:bool,
    chat:result::Chat,
    dialog:result::Dialog,
    last_end:String,
    placement_frames:u8,
    monster_click:Option<Instant>,
    pub farm_manual:bool,
    farm_manual_boxes:Vec<crate::farming::Group>,
    farm_manual_at:Option<Instant>,
    farm_requested:bool,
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
    manual_paused: bool,
    selection_paused: bool,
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
        Self { #[cfg(test)] test_clock:None, action_ocr:ActionOcr::default(), end_turn_sent:false, inactive_turn_frames:0, invocation_no_target:None,
        spell_calibration_size:None,grey_spell_slots:0,end_turn_sent_at:None,end_turn_retried:false,
        plan:plan::Plan::new(id),invocation_order:std::array::from_fn(|slot|slot),spell_snapshot:None,summon_preview:None,diagnostic_before:None,
        decision_capture:None,decision_clear_map:false,send_error:None,block_seen:None,
        engagement_seen:Vec::new(),engagement_tried:Vec::new(),ready_last_sent:None,
        detector:Detector::default(), physical_combat:false, click_check:None, click_status:String::new(), manual_paused:false,ready_attempts:0,ready_seen:false,ready_position:None,placement_finished:false,ready_retry_at:None,invocation_attempted:0,invocation_pending:None,invocation_wait:None,turn_visual_frames:0,turn_visual_active:false,spell_calibrating:false,spell_first:None,spell_key_down:false,spell_icons:Vec::new(),spell_rect:None,invocation_mask:0,map_loading:false,map_stable:0,victory_ocr:None,victory_probe:None,log_last:String::new(),log_at:None,result_seen:false,chat:Default::default(),dialog:Default::default(),last_end:String::new(),in_combat:false,missing_combat_frames:0,engage_at:None,ready_sent:false,placement_frames:0,monster_count:None,engage_armed:false,monster_test:false,monster_click:None,farm_manual:false,farm_manual_boxes:Vec::new(),farm_manual_at:None,farm_groups:Vec::new(),farm_observed:None,farm_requested:false,farm_job:None,farm_since:None,farm_notice:String::new(),ocr_status:String::new(),ocr_job:None,ocr_requested:false,ocr_since:Instant::now(),panel:None, panel_test:false,panel_open_pending:false,panel_message:String::new(), selection_paused:false, input:Default::default(), elapsed:Duration::ZERO, started:None, id, target:None, character:Character::default(), worker:None, outline:Default::default(), status:"Sélectionnez une fenêtre".into(), latency:None, fps:0.0, changed:None }
    }
    pub fn running(&self)->bool { self.worker.is_some() }
    pub fn paused(&self)->bool { self.manual_paused || self.selection_paused }
    pub fn can_pause(&self)->bool {self.running()||self.selection_paused||self.ocr_requested||self.panel_test}
    pub fn state_label(&self)->&'static str {
        if self.running() { "Observation" }
        else if self.selection_paused { "Pause automatique" }
        else if self.manual_paused { "En pause" }
        else if self.target.is_some() { "À l’arrêt" }
        else { "Fenêtre à sélectionner" }
    }
    pub fn bind(&mut self,target:Option<isize>) {
        if self.target != target {
            self.stop();
            self.physical_combat = false;
            self.detector = Detector::default();
            self.click_status.clear();
            self.target=target;
            self.outline.hide();
            self.input.reset_target(false);
            self.character=Character::default();
            self.ocr_status.clear();
            self.panel_message.clear();
            self.spell_rect=None;
            self.spell_snapshot=None;
            self.summon_preview=None;self.diagnostic_before=None;
            self.spell_calibration_size=None;
            self.grey_spell_slots=0;
            self.spell_icons.clear();
            self.in_combat=false;
            self.result_seen=false;
            self.plan=plan::Plan::new(self.id);
            self.chat=Default::default();
            self.dialog=Default::default();
            self.last_end.clear();
            self.reset_combat_actions();
            self.invocation_mask=0;
            self.invocation_order=std::array::from_fn(|slot|slot);
            self.monster_count=None;
            self.status=if target.is_some(){"Fenêtre sélectionnée"}else{"Sélectionnez une fenêtre"}.into();
        }
    }
    pub fn start(&mut self) {
        self.diagnostic_before = None;
        self.summon_preview = None;
        if let Some(h)=self.target { if !self.running() { self.manual_paused=false; self.selection_paused=false; self.worker=Some(Worker::start(h,self.panel_test||self.ocr_requested)); self.started=Some(Instant::now()); self.status="Observation".into(); } }
    }
    pub fn toggle_monsters(&mut self){let enable=!self.monster_test;self.cancel_farm();self.monster_test=enable;self.farm_manual=enable;self.farm_notice=if enable{"Recherche des monstres"}else{"Test arrêté"}.into();}
    pub fn request_monster_click(&mut self){if self.monster_test{self.monster_click=Some(Instant::now()+Duration::from_secs(5));self.farm_notice="Clic unique armé pendant 5 s".into();}}
    pub fn toggle_farm_manual(&mut self){let enable=!self.farm_manual;self.cancel_farm();self.farm_manual=enable;self.farm_notice=if enable{"Maintenez Z manuellement"}else{"Test manuel arrêté"}.into();}
    pub fn farm_results(&self)->&[crate::farming::Group]{&self.farm_groups}
    pub fn farm_status(&self)->&str {if self.farm_notice.is_empty(){"En attente"}else{&self.farm_notice}}

    fn next_invocation(&self,remaining:u32,grey:u32)->Option<usize> {
        self.invocation_order.iter().copied().find(|slot|remaining & !grey & (1u32<<slot)!=0)
    }

    pub fn combat_ui(&mut self, ui: &mut eframe::egui::Ui, shortcuts: &crate::shortcuts::Profile) {
        let phase = if self.paused() {
            "Pause"
        } else if !self.running() {
            "Arrêt"
        } else if !self.in_combat {
            "Hors combat"
        } else if self.invocation_pending.is_some() {
            "Ciblage"
        } else if self.turn_visual_active {
            "Tour actif"
        } else if self.placement_frames > 0 {
            "Placement"
        } else {
            "En attente"
        };
        ui.columns(3, |cols| {
            crate::ui::metric(&mut cols[0], "Phase", phase);
            crate::ui::metric(
                &mut cols[1],
                "Engagement",
                if self.engage_armed {
                    "Armé"
                } else {
                    "Désarmé"
                },
            );
            crate::ui::metric(
                &mut cols[2],
                "Sorts choisis",
                &self.invocation_mask.count_ones().to_string(),
            );
        });
        self.plan_ui(ui,shortcuts);
        ui.label(self.farm_status());
        ui.collapsing("Clics de combat", |ui| {
            ui.add_enabled_ui(!self.engage_armed && self.target.is_some(), |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.selectable_value(&mut self.physical_combat, false, "Messages Windows");
                    ui.selectable_value(&mut self.physical_combat, true, "Souris physique · VM");
                });
            });
            if self.engage_armed { ui.small("Désarme l’engagement pour changer de méthode."); }
            if self.physical_combat {
                ui.label("Engagement et combat · garde le jeu au premier plan. Le curseur de la session Windows se déplace et reste sur la cible. F8 pour arrêter.");
            } else {
                ui.small("Le client peut ignorer les messages Windows. En VM, essaie la souris physique.");
            }
            if !self.click_status.is_empty() { ui.label(&self.click_status); }
        });
        self.invocation_ui(ui);
    }

    fn summon_diagnostic_ui(&mut self, ui: &mut eframe::egui::Ui) {
        use eframe::egui;
        ui.group(|ui| {
            ui.strong("Détection des cases d’invocation");
            let previous = self.detector;
            ui.add_enabled_ui(!self.engage_armed, |ui| {
                ui.horizontal_wrapped(|ui| {
                    let tint = matches!(self.detector, Detector::Tint { .. });
                    if ui.selectable_label(tint, "Couleur seule").clicked() && !tint {
                        self.detector = Detector::default();
                    }
                    ui.selectable_value(&mut self.detector, Detector::Terrain, "Ancien filtre de terrain");
                    if ui.button("Réinitialiser").clicked() { self.detector = Detector::default(); }
                });
            });
            if previous != self.detector { self.summon_preview = None; }
            if let Detector::Tint { hue, tolerance } = self.detector {
                ui.label(format!("Teinte {hue}° ± {tolerance}° · pipette disponible sur la capture figée"));
            }
            ui.strong("Tester sans clic");
            ui.label("Capture le terrain avant le sort. Sélectionne ensuite le sort à la main, sans déplacer la caméra, puis capture la grille.");
            ui.small("La capture met la session en pause et désarme l’engagement.");
            ui.add_enabled_ui(self.target.is_some(), |ui| {
                ui.horizontal_wrapped(|ui| {
                    let before = ui.button("1 · Capturer le terrain").clicked();
                    let compare = ui.add_enabled(self.diagnostic_before.is_some(),
                        egui::Button::new("2 · Comparer la grille")).clicked();
                    let single = ui.button("Voir les cases seules").clicked();
                    if !before && !compare && !single { return; }
                    self.pause();
                    self.spell_snapshot = None;
                    self.summon_preview = None;
                    if !compare { self.diagnostic_before = None; }
                    match vision::capture(self.target) {
                        Ok(image) if before => self.diagnostic_before = Some(image),
                        Ok(image) => self.inspect_grid(ui.ctx(), image),
                        Err(error) => self.farm_notice = format!("Diagnostic : {error}"),
                    }
                });
            });
            if let Some(frame) = &self.diagnostic_before {
                ui.label(format!("Terrain mémorisé · {} × {}", frame.size[0], frame.size[1]));
            }
            if self.farm_notice.starts_with("Diagnostic : ") { ui.label(&self.farm_notice); }
        });
    }

    fn inspect_grid(&mut self, ctx: &eframe::egui::Context, image: eframe::egui::ColorImage) {
        let before = self.diagnostic_before.take();
        let texture = ctx.load_texture(
            "Capture d’invocation",
            image.clone(),
            eframe::egui::TextureOptions::LINEAR,
        );
        self.summon_preview = Some(SummonPreview {
            image,
            before,
            texture,
            mask: None,
            isolated: false,
            picker: false,
            error: None,
            centers: Vec::new(),
            target: None,
            summary: String::new(),
        });
        self.refresh_preview(ctx);
    }

    fn refresh_preview(&mut self, ctx: &eframe::egui::Context) {
        let Some(p) = &mut self.summon_preview else {
            return;
        };
        let before = p.before.as_ref();
        p.centers = self.detector.centers(&p.image, before);
        let mut report = String::new();
        p.target = before.and_then(|b| match self.detector {
            Detector::Tint { .. } => self
                .detector
                .choose(p.image.size, &p.centers, |s| report = s.to_owned()),
            Detector::Terrain => self.detector.target(b, &p.image, |s| report = s.to_owned()),
        });
        p.summary = match (before, p.target) {
            (None, _) => "Aperçu seul · sélection du sort non vérifiée".into(),
            (Some(b), _) if b.size != p.image.size => {
                "Dimensions modifiées · reprends les deux captures".into()
            }
            (_, Some(point)) => {
                if !p.centers.contains(&point) {
                    p.centers.push(point);
                }
                format!("Cible simulée en vert · X {}   Y {}", point.0, point.1)
            }
            _ => {
                "Aucune cible · vérifie la teinte, les obstacles et les cases déjà visibles".into()
            }
        };
        p.mask = match self.detector {
            Detector::Tint { .. } => Some(ctx.load_texture(
                "Teinte isolée",
                self.detector.isolated(&p.image, before),
                eframe::egui::TextureOptions::NEAREST,
            )),
            Detector::Terrain => None,
        };
        let event = format!(
            "INVOCATION PREVIEW frame={:?} count={} target={:?}",
            p.image.size,
            p.centers.len(),
            p.target
        );
        self.log_event(&event);
        if !report.is_empty() {
            self.log_event(&format!("INVOCATION DIAGNOSTIC {report}"));
        }
    }

    fn invocation_ui(&mut self,ui:&mut eframe::egui::Ui) {
        use eframe::egui;
        ui.group(|ui|{
            ui.strong("Calibration de la barre de sorts");
            let status=if self.spell_calibrating {if self.spell_first.is_some(){"2/2 · coin inférieur droit"}else{"1/2 · coin supérieur gauche"}}
                else if self.spell_rect.is_some(){"Barre calibrée · Ctrl affiche la grille en jeu"}else{"Barre non calibrée"};
            ui.label(status);
            ui.label("Affiche deux rangées de 12 sorts en couleur, puis sélectionne la barre sur une capture figée ici.");
            ui.small("La calibration désarme l’engagement automatique. Réactive-le après vérification.");
            if ui.add_enabled(self.target.is_some(),egui::Button::new("Capturer et calibrer")).clicked(){
                self.cancel_farm();self.input.cancel();self.spell_calibrating=false;self.spell_first=None;
                self.spell_snapshot=None;
                match vision::capture(self.target) {
                    Ok(image)=>{
                        let texture=ui.ctx().load_texture("Capture de calibration",image.clone(),egui::TextureOptions::LINEAR);
                        self.spell_snapshot=Some(SpellSnapshot{image,texture,first:None,selection:None});
                    }
                    Err(e)=>self.farm_notice=format!("Calibration : {e}"),
                }
            }
            if self.farm_notice.starts_with("Calibration : "){ui.label(&self.farm_notice);}
        });
        ui.collapsing("Diagnostic des cases et réglage de la teinte", |ui| self.summon_diagnostic_ui(ui));
    }

    fn toggle_spell_calibration(&mut self) {
        self.spell_snapshot=None;
        self.cancel_farm();
        self.input.cancel();
        self.spell_key_down=true;
        self.spell_calibrating=!self.spell_calibrating;
        self.spell_first=None;
        self.farm_notice=if self.spell_calibrating {"1/2 · Ctrl + clic au coin supérieur gauche"}else{"Calibration annulée"}.into();
    }

    pub fn snapshot_ui(&mut self,ctx:&eframe::egui::Context) {
        use eframe::egui;
        let mut refresh = false;
        if let Some(preview) = &mut self.summon_preview {
            let mut open = true;
            let screen = ctx.screen_rect().size();
            egui::Window::new("Cases d’invocation détectées").open(&mut open).resizable(false)
                .default_width(screen.x * 0.82).show(ctx, |ui| {
                    ui.label(format!("{} candidat(s) · Aucun clic de ciblage envoyé", preview.centers.len()));
                    ui.strong(&preview.summary);
                    if let Detector::Tint { hue, tolerance } = &mut self.detector {
                        ui.horizontal_wrapped(|ui| {
                            if ui.selectable_label(preview.picker, "Pipette").clicked() {
                                preview.picker = !preview.picker;
                                preview.isolated = false;
                                preview.error = None;
                            }
                            if ui.checkbox(&mut preview.isolated, "Isoler la couleur").changed() { preview.picker=false; }
                            ui.label(format!("Teinte {hue}°"));
                            refresh |= ui.add(egui::Slider::new(tolerance, 5..=40).suffix("°").text("Tolérance")).changed();
                        });
                        if preview.picker { ui.small("Clique dans le bleu d’une case sur cette image. Aucun clic ne part dans le jeu."); }
                        if let Some(reason) = preview.error { ui.colored_label(egui::Color32::GOLD,reason); }
                    }
                    let native = preview.texture.size_vec2();
                    let scale = (ui.available_width()/native.x).min((screen.y-190.0).max(100.0)/native.y).min(1.0);
                    let (rect, response) = ui.allocate_exact_size(native*scale, egui::Sense::click());
                    if preview.picker && response.clicked() {
                        if let Some(pos) = response.interact_pointer_pos() {
                            let [w,h] = preview.image.size;
                            let x = (((pos.x-rect.left())/scale) as usize).min(w-1);
                            let y = (((pos.y-rect.top())/scale) as usize).min(h-1);
                            if let Some(detector) = self.detector.sampled(preview.image.pixels[y*w+x]) {
                                self.detector = detector;
                                preview.picker = false;
                                preview.isolated = true;
                                preview.error = None;
                                refresh = true;
                            } else {
                                preview.error = Some("Choisis un point bleu du losange, hors du décor.");
                            }
                        }
                    }
                    let texture = if preview.isolated { preview.mask.as_ref().unwrap_or(&preview.texture) } else { &preview.texture };
                    let painter = ui.painter();
                    painter.image(texture.id(), rect, egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0,1.0)), egui::Color32::WHITE);
                    for &(x,y) in &preview.centers {
                        if preview.picker { break; }
                        let p = egui::pos2(rect.left()+(x as f32+0.5)*scale, rect.top()+(y as f32+0.5)*scale);
                        let chosen = preview.target == Some((x,y));
                        let color = if chosen { egui::Color32::from_rgb(70, 255, 155) } else { egui::Color32::WHITE };
                        let stroke = egui::Stroke::new(if chosen { 4.0_f32 } else { 2.0_f32 }, color);
                        painter.circle_stroke(p, 7.0, stroke);
                        painter.line_segment([p-egui::vec2(5.0,0.0),p+egui::vec2(5.0,0.0)],stroke);
                        painter.line_segment([p-egui::vec2(0.0,5.0),p+egui::vec2(0.0,5.0)],stroke);
                    }
                    ui.small("Capture figée. Fermer n’active pas l’automatisation.");
                });
            if !open { self.summon_preview = None; }
        }
        if refresh { self.refresh_preview(ctx); }
        let Some(snap)=&mut self.spell_snapshot else {return;};
        let mut open=true;
        let mut confirm=false;
        let screen=ctx.screen_rect().size();
        egui::Window::new("Calibration sur capture").open(&mut open).resizable(false)
            .default_width(screen.x*0.82).show(ctx,|ui| {
                ui.label("Trace un rectangle autour des deux rangées, puis valide. Rien n’est envoyé au jeu.");
                let native=snap.texture.size_vec2();
                let scale=(ui.available_width()/native.x).min(screen.y*0.72/native.y).min(1.0);
                let (rect,response)=ui.allocate_exact_size(native*scale,egui::Sense::drag());
                let painter=ui.painter();
                painter.image(snap.texture.id(),rect,egui::Rect::from_min_max(egui::Pos2::ZERO,egui::pos2(1.0,1.0)),egui::Color32::WHITE);
                let pointer=ctx.input(|i|i.pointer.latest_pos());
                if response.drag_started(){snap.first=ctx.input(|i|i.pointer.press_origin()).or(pointer);snap.selection=None;}
                let mut preview=None;
                if let (Some(first),Some(pointer))=(snap.first,pointer) {
                    let area=egui::Rect::from_two_pos(rect.clamp(first),rect.clamp(pointer));
                    preview=Some(area);
                    if response.drag_stopped(){
                        snap.selection=Some((snapshot_point(snap.image.size,rect,area.min),snapshot_point(snap.image.size,rect,area.max)));
                        snap.first=None;
                    }
                }
                if preview.is_none() {
                    preview=snap.selection.map(|((x,y),(r,b))|{
                        let [w,h]=snap.image.size;
                        let p=|x,y|egui::pos2(rect.left()+x as f32/w as f32*rect.width(),rect.top()+y as f32/h as f32*rect.height());
                        egui::Rect::from_min_max(p(x,y),p(r,b))
                    });
                }
                let valid=snap.selection.is_some_and(|(a,b)|valid_spell_rect(snap.image.size,a,b));
                if let Some(area)=preview {
                    let color=if valid || snap.first.is_some(){egui::Color32::from_rgb(72,217,176)}else{egui::Color32::LIGHT_RED};
                    ui.painter().rect_stroke(area,0.0,egui::Stroke::new(2.0_f32,color));
                    let grid=egui::Stroke::new(1.0_f32,color);
                    for n in 1..12 {let x=area.left()+area.width()*n as f32/12.0;ui.painter().line_segment([egui::pos2(x,area.top()),egui::pos2(x,area.bottom())],grid);}
                    ui.painter().line_segment([egui::pos2(area.left(),area.center().y),egui::pos2(area.right(),area.center().y)],grid);
                }
                if snap.selection.is_some() && !valid {ui.label("Sélection trop petite : trace à nouveau les deux rangées.");}
                confirm=ui.add_enabled(valid,egui::Button::new("Valider la barre")).clicked();
            });
        if confirm {
            if let Some(snap)=self.spell_snapshot.take(){
                if let Some((a,b))=snap.selection{self.save_spell_calibration(&snap.image,a,b);}
            }
        } else if !open {self.spell_snapshot=None;}
    }

    fn save_spell_calibration(&mut self,image:&eframe::egui::ColorImage,a:(i32,i32),b:(i32,i32))->bool {
        use std::fmt::Write;
        if !valid_spell_rect(image.size,a,b) || image.size[0].checked_mul(image.size[1])!=Some(image.pixels.len()){return false;}
        let (x,y,right,bottom)=(a.0 as usize,a.1 as usize,b.0 as usize,b.1 as usize);
        self.spell_icons=(0..24).map(|i|{
            let mut out=String::with_capacity(21*21*6);
            for yy in 0..21 {for xx in 0..21 {
                let sx=x+((i%12)*21+xx)*(right-x)/(12*21);
                let sy=y+((i/12)*21+yy)*(bottom-y)/(2*21);
                let c=image.pixels[sy*image.size[0]+sx];
                let _=write!(out,"{:02x}{:02x}{:02x}",c.r(),c.g(),c.b());
            }}
            out
        }).collect();
        self.spell_rect=Some((x,y,right,bottom));
        self.spell_calibration_size=Some(image.size);
        self.grey_spell_slots=0;
        self.spell_calibrating=false;
        self.spell_first=None;
        self.farm_notice="Barre calibrée".into();
        self.log_event("SPELL CALIBRATION OK");
        true
    }
    pub fn toggle_farm(&mut self){if self.farm_requested{self.cancel_farm();self.farm_notice="Analyse annulée".into();return;}if self.target.is_none(){self.farm_notice="Sélectionnez le jeu".into();return;}self.farm_requested=true;self.farm_notice="Analyse demandée".into();if !self.running()&&!self.selection_paused{self.start();}}
    fn cancel_farm(&mut self){
        if self.click_check.take().is_some() { self.click_status = "Vérification du clic interrompue".into(); }
        self.reset_engagement_attempts();self.missing_combat_frames=0;self.turn_visual_frames=0;self.turn_visual_active=false;self.placement_frames=0;self.invocation_pending=None;self.invocation_wait=None;self.map_loading=false;self.map_stable=0;self.victory_ocr=None;self.engage_armed=false;self.monster_test=false;self.monster_click=None;self.farm_manual=false;self.farm_manual_boxes.clear();self.farm_manual_at=None;let _=self.release_group_key();self.farm_groups.clear();self.farm_observed=None;self.farm_requested=false;self.farm_job=None;self.farm_since=None;self.farm_notice.clear();}
    fn cancel_panel(&mut self){
        if self.ocr_busy(){self.ocr_status="Lecture annulée".into();}
        self.ocr_job=None;self.ocr_requested=false;self.panel_test=false;self.panel_open_pending=false;self.panel=None;
    }
    pub fn pause(&mut self) { self.cancel_farm(); self.cancel_panel(); self.selection_paused=false; self.manual_paused=true; self.decision_capture=None; self.send_error=None; self.spell_calibrating=false; self.spell_first=None; self.input.cancel(); if let Some(start)=self.started.take() {self.elapsed+=start.elapsed();} self.worker=None; self.fps=0.0; self.latency=None; self.status="En pause".into(); }
    pub fn stop(&mut self) { self.pause(); self.diagnostic_before=None; self.summon_preview=None; self.manual_paused=false; self.started=None; self.elapsed=Duration::ZERO; self.changed=None; self.status="Arrêté".into(); }
    pub fn refresh_character(&mut self){if self.target.is_none()||self.ocr_busy(){return;}self.manual_paused=false;self.ocr_requested=true;self.ocr_since=Instant::now();self.ocr_status="Ouverture du panneau avec C".into();self.panel_open_pending=self.panel.is_none();if let Some(h)=self.target{if self.running(){self.worker=None;self.worker=Some(Worker::start(h,true));}}}
    pub fn ocr_busy(&self)->bool { self.ocr_requested || self.ocr_job.is_some() }
    pub fn panel_geometry(&self)->Option<vision::PanelRect>{self.panel}
    pub fn toggle_panel_test(&mut self){
        if self.target.is_none(){return;}
        self.panel_test=!self.panel_test;
        self.panel_message=if self.panel_test {"Activez le jeu et ouvrez C manuellement pour calibrer.".into()}else{"Diagnostic masqué".into()};
        if self.panel_test{self.manual_paused=false;}else{self.panel=None;}
        if let Some(h)=self.target {if self.running(){self.worker=None;self.worker=Some(Worker::start(h,self.panel_test||self.ocr_requested));}}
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
        if self.target.is_some_and(|h|!crate::input::window_exists(h)){self.bind(None);}
        self.input.tick(self.target,selected);

        let mut command_for_decision=DecisionCommand::None;
        if let Some(command)=self.outline.command() {
            if selected && self.target.is_some() { match command {
                 overlay::Command::CalibrateSpells=>self.toggle_spell_calibration(),
                overlay::Command::InvocationSlot(i)=>{if i<24 && self.invocation_pending.is_none() && self.click_check.is_none() && !shortcuts.spell_key(i).trim().is_empty(){self.invocation_mask^=1u32<<i;self.log_event(&format!("INVOCATION CONFIG mask={}",self.invocation_mask));}},
                overlay::Command::CombatAuto=>command_for_decision=DecisionCommand::ToggleEngagement,
                overlay::Command::ConfirmEnd=>command_for_decision=DecisionCommand::ConfirmEnd,
                overlay::Command::Start=>self.start(),
                overlay::Command::KeyboardYes=>self.input.keyboard_action(self.target,true),
                overlay::Command::KeyboardNo=>self.input.keyboard_action(self.target,false),
                 overlay::Command::Pause=>if self.can_pause() {self.pause();},
            }}
        }
        let foreground=self.target.is_some_and(crate::input::game_active);
        if !selected {self.monster_click=None;self.spell_first=None;self.spell_snapshot=None;self.summon_preview=None;self.diagnostic_before=None;}
        if !selected { self.victory_ocr=None;self.missing_combat_frames=0; }
        if !selected && self.running() {
            if let Some(start)=self.started.take(){self.elapsed+=start.elapsed();}
            self.worker=None;
            self.fps=0.0;
            self.latency=None;
            self.selection_paused=true; self.panel=None;
            self.decision_capture=None;
            self.placement_frames=0;
            self.status="En pause".into();
        } else if self.selection_paused && selected {
            self.start();
        }
        let emergency=self.input.emergency_pressed();
        if emergency{self.cancel_farm();self.cancel_panel();self.send_error=None;self.spell_calibrating=false;self.spell_first=None;self.spell_snapshot=None;self.summon_preview=None;self.diagnostic_before=None;}
        if selected && !self.manual_paused && (self.panel_test||self.ocr_requested) {
            if let Some(h)=self.target {
                if self.panel_open_pending {
                    self.panel_open_pending=false;self.ocr_since=Instant::now();
                    self.panel_message=match self.input.open_character(h){Ok(())=>"C envoyé ; recherche du panneau".into(),Err(e)=>format!("{e} ; ouvrez C manuellement")};
                }
                if !self.running(){self.start();}
            }
        }
        if !selected || !self.running() || emergency {
            self.turn_visual_frames = 0;
            self.turn_visual_active = false;
            self.invocation_pending=None;
        }
        let down=crate::input::calibration_click();
        if selected && foreground && self.spell_calibrating && down && !self.spell_key_down {
            if let Some((h,p))=self.target.and_then(|h|crate::input::cursor_target(h).map(|p|(h,p))) {
                self.log_event(&format!("SPELL CALIBRATION point={p:?}"));
                if let Some(a)=self.spell_first {
                    if let Ok(image)=vision::capture(Some(h)) {
                        if !self.save_spell_calibration(&image,a,p) {
                            self.farm_notice="Rectangle invalide : Ctrl + clic en bas à droite".into();
                        }
                    }
                } else {
                    self.spell_first=Some(p);
                    self.farm_notice="2/2 · Ctrl + clic au coin inférieur droit".into();
                }
            }
        }
        self.spell_key_down=down;
        if !selected||self.farm_observed.is_some_and(|t|t.elapsed()>Duration::from_secs(8)){self.farm_observed=None;}
        if !selected{self.farm_manual_at=None;self.farm_manual_boxes.clear();self.engagement_seen.clear();}
        let engagement_notice=self.decision_tick(selected,emergency,command_for_decision,shortcuts,
            |h|vision::capture(Some(h)),send_combat_input);
        let ready=self.target.is_some_and(|h|self.input.keyboard_ready(h));
        if self.farm_requested && self.in_combat {
            let _=self.release_group_key();
            self.farm_since=None;
            self.farm_job=None;
            self.farm_requested=false;
        }
        let groups_block=if !selected {Some("Analyse : session non sélectionnée")}
            else if !ready {Some("Analyse : clavier indisponible")}
            else if self.ocr_busy() {Some("Analyse : attente OCR personnage")}
            else if !self.running() {Some("Analyse : session en pause")}
            else if !self.decision_clear_map || !matches!(self.decision_capture,Some(Ok(()))) {
                Some("Analyse : attente d’une carte vérifiée")
            } else {None};
        self.start_groups_capture(groups_block,crate::input::Diagnostic::show_groups);
        if self.farm_since.is_some_and(|t|t.elapsed()>Duration::from_millis(350)){
            let captured=vision::capture(self.target);
            let released=self.release_group_key();
            self.farm_since=None;
            match released.and(captured).and_then(|image|spawn_ocr(move||crate::farming::scan(&image))){
                Ok(rx)=>self.farm_job=Some(rx),Err(e)=>{self.farm_requested=false;self.farm_notice=e;}
            }
        }
        if let Some(rx)=&self.farm_job{match rx.try_recv(){
            Ok(result)=>{self.farm_requested=false;self.farm_job=None;self.farm_notice=match result{Ok(groups)=>{let count=groups.iter().filter(|g|g.level>0&&g.xp>0).count();let msg=if count>0{format!("{count}/{} fiables | meilleur : {} XP",groups.len(),groups[0].xp)}else{format!("0/{} fiables : diagnostic OCR",groups.len())};self.farm_groups=groups;self.farm_observed=Some(Instant::now());msg},Err(e)=>e};},
            Err(std::sync::mpsc::TryRecvError::Disconnected)=>{self.farm_requested=false;self.farm_job=None;self.farm_notice="Analyse interrompue".into();},_=>{}
        }}
        let state=if self.running() {overlay::State::Running} else if self.paused() {overlay::State::Paused} else {overlay::State::Stopped};
        let seconds=(self.elapsed+self.started.map(|t|t.elapsed()).unwrap_or_default()).as_secs();
        if let Some(worker)=&self.worker {
            if let Ok(mut slot)=worker.latest.try_lock() {
                if let Some(s)=slot.take() { if selected && self.ocr_requested && self.ocr_job.is_none() && !self.panel_open_pending && self.ocr_since.elapsed()>Duration::from_millis(350){if let Some(job)=s.job{match spawn_ocr(move||crate::character_ocr::run(job)){Ok(rx)=>{self.ocr_job=Some(rx);self.ocr_status="Lecture OCR en cours".into();},Err(e)=>{self.ocr_requested=false;self.ocr_status=e;}}}} self.panel=s.panel;if self.panel_test {if let Some((x,y,w,h))=s.panel {self.panel_message=format!("Panneau détecté : {x},{y} | {w} × {h}");}else if !self.panel_open_pending {self.panel_message="Aucun candidat visuel détecté".into();}} self.latency=Some(s.latency); self.fps=s.fps; self.status=s.status; self.changed=s.changed; }
            }
        }
        if let Some(rx)=&self.ocr_job {match rx.try_recv(){Ok(result)=>{self.ocr_job=None;self.ocr_requested=false;match result{Ok(r)=>{if let Some(name)=r.name{self.character.name=name;}self.character.stats=r.stats;self.ocr_status=if self.character.stats.iter().all(Option::is_some){"Caractéristiques lues (à vérifier)".into()}else{"Lecture partielle : déplacez le panneau puis actualisez".into()};},Err(e)=>self.ocr_status=e}},Err(std::sync::mpsc::TryRecvError::Disconnected)=>{self.ocr_job=None;self.ocr_requested=false;self.ocr_status="OCR interrompu".into();},_=>{}}}else if self.ocr_requested && selected && self.ocr_since.elapsed()>Duration::from_secs(12){self.ocr_requested=false;self.panel_open_pending=false;self.ocr_status="Panneau non détecté : ouvrez C et réessayez".into();}
        if let Some(notice)=engagement_notice {self.farm_notice=notice;}
        let snapshot=format!("loading={} stable={} selected={} focus={} running={} engagement={} in_combat={} keyboard={} placement={} result_seen={} ready_sent={} monsters={:?} manual={} analysis={} ocr={} panel_test={}",self.map_loading,self.map_stable,selected,foreground,self.running(),self.engage_armed,self.in_combat,ready,self.placement_frames>0,self.result_seen,self.ready_sent,self.monster_count,self.farm_manual,self.farm_requested,self.ocr_busy(),self.panel_test);
        if snapshot!=self.log_last||self.log_at.map_or(true,|t|t.elapsed()>=Duration::from_secs(10)){
            self.log_event(&snapshot);self.log_last=snapshot;self.log_at=Some(Instant::now());
        }
        let reason=self.block_reason();
        let reason_text=reason.as_ref().map(BlockReason::message);
        let show_search=matches!(reason,Some(BlockReason::NotInCombat)) && !self.farm_notice.is_empty();
        if reason_changed(&mut self.block_seen,reason) {
            self.log_event(&format!("AUTOMATION : {}",reason_text.as_deref().unwrap_or("aucun blocage")));
        }
        let notice=if self.farm_notice.is_empty(){"En attente"}else{&self.farm_notice};
        let hud=overlay::Hud{notice,block_reason:if show_search || self.spell_calibrating || self.click_check.is_some() {None}else{reason_text.as_deref()},monster_count:self.monster_count,engagement:self.engage_armed,combat_pending:self.in_combat,invocation_mask:self.invocation_mask,calibrating:self.spell_calibrating,icons:&self.spell_icons,spell_rect:self.spell_rect};
        self.outline.update(if selected {self.target} else {None},state,seconds,self.input.notice().as_deref(),if self.spell_calibrating{self.spell_first}else{self.input.marker()},self.input.keyboard_panel(),if self.panel_test && self.running() {self.panel}else{None},hud,self.farm_manual,if self.farm_manual{&self.farm_manual_boxes}else if self.farm_observed.is_some(){&self.farm_groups}else{&[]});
    }

    fn diagnostic_active(&self) -> bool {
        self.spell_calibrating || self.spell_snapshot.is_some() || self.farm_requested || self.ocr_busy() || self.panel_test
    }

    fn release_group_key(&mut self) -> Result<(),String> {
        let result=self.input.release_groups();
        if self.farm_since.is_some() || result.is_err() {
            self.log_event(&format!("GROUPS Z RELEASE result={result:?}"));
        }
        result
    }

    fn start_groups_capture(&mut self, blocked:Option<&str>, press:impl FnOnce(&mut crate::input::Diagnostic,isize)->Result<(),String>) {
        if !self.farm_requested {return;}
        if let Some(reason)=blocked {
            // A request that has already pressed Z must not restart when the
            // blocker clears. A request still waiting to press may proceed.
            if self.farm_since.is_some() {
                let _=self.release_group_key();
                self.farm_since=None;
                self.farm_requested=false;
            }
            self.farm_notice=reason.into();
            return;
        }
        if self.farm_since.is_some() || self.farm_job.is_some() {return;}
        if let Some(h)=self.target {
            let result=press(&mut self.input,h);
            self.log_event(&format!("GROUPS Z PRESS result={result:?}"));
            match result {
                Ok(())=>{self.farm_since=Some(Instant::now());self.farm_notice="Z maintenu : capture dans 350 ms".into();},
                Err(e)=>{self.farm_requested=false;self.farm_notice=e;}
            }
        }
    }

    fn block_reason(&self) -> Option<BlockReason> {
        use BlockReason::*;
        Some(if self.paused() { Paused }
        else if self.target.is_none() { GameMissing }
        else if let Some(Err(error)) = &self.decision_capture { CaptureFailed(error.clone()) }
        else if !self.running() && !self.farm_manual { Paused }
        else if let Some(error) = &self.send_error { SendRefused(error.clone()) }
        else if self.diagnostic_active() || self.farm_manual { Diagnostic }
        else if self.decision_capture.is_none() { CapturePending }
        else if self.result_seen { ResultOpen }
        else if self.map_loading { MapLoading }
        else if !self.engage_armed { NotArmed }
        else if !self.in_combat { NotInCombat }
        else if self.placement_frames == 1 { UnstablePlacement }
        else if self.placement_frames == 0 && self.turn_visual_frames < 2 { InactiveTurn }
        else { return None; })
    }

    pub fn automation_status(&self) -> Option<String> {
        self.block_reason().map(|reason|reason.message())
    }

    // `selected` is the OsaFarm session tab, not the foreground HWND.
    fn decision_tick(&mut self, selected: bool, emergency: bool, command: DecisionCommand,
                     shortcuts: &crate::shortcuts::Profile,
                     capture: impl FnOnce(isize) -> Result<eframe::egui::ColorImage,String>,
                     send: impl Fn(&crate::input::Diagnostic,isize,CombatInput<'_>) -> Result<(),String>) -> Option<String> {
        let h=self.target.filter(|_|selected && !emergency)?;
        let commanded=!matches!(command,DecisionCommand::None);
        let diagnostics=self.diagnostic_active();
        let period=if self.farm_manual {Duration::from_millis(200)}
             else if self.in_combat && self.turn_visual_active {ACTIVE_TURN_CAPTURE_PERIOD}
             else if self.in_combat || self.engage_at.is_some() || self.engage_armed {COMBAT_CAPTURE_PERIOD}
            else {Duration::from_millis(500)};
        if !commanded && (!(self.farm_manual || self.running() && (!diagnostics || self.farm_requested))
            || self.farm_manual_at.is_some_and(|t|t.elapsed()<=period)) { return None; }

        self.farm_manual_at=Some(Instant::now());
        self.decision_clear_map=false;
        match capture(h) {
            Ok(image)=>{
                self.decision_capture=Some(Ok(()));
                let act=!commanded && !self.paused() && (!diagnostics || self.farm_manual);
                self.decision_clear_map=self.farm_frame(h,&image,shortcuts,act,&send);
            }
            Err(e)=>{
                self.farm_frame_unavailable();
                self.decision_capture=Some(Err(e));
            }
        }
        match command {
            DecisionCommand::None=>None,
            DecisionCommand::ToggleEngagement=>{
                if self.engage_armed || (matches!(self.decision_capture,Some(Ok(()))) && (self.in_combat || self.decision_clear_map)) {
                    self.toggle_engagement();
                } else {self.farm_notice="Combat non vérifiable : armement ignoré".into();}
                Some(self.farm_notice.clone())
            }
            DecisionCommand::ConfirmEnd=>{
                self.farm_notice=if !matches!(self.decision_capture,Some(Ok(()))) {"Fin non vérifiable"}
                    else if self.in_combat {"Fin non confirmée : combat toujours détecté"}
                    else {"Fin de combat confirmée"}.into();
                Some(self.farm_notice.clone())
            }
        }
    }

    fn record_send<T>(&mut self, result: Result<T,String>) -> Result<T,String> {
        self.send_error=result.as_ref().err().cloned();
        result
    }
    fn reset_combat_actions(&mut self) {
        if self.click_check.take().is_some() {
            self.click_status = "Combat terminé · effet du clic non vérifié".into();
        }
        self.missing_combat_frames=0;
        self.ready_sent=false;
        self.end_turn_sent=false;
        self.end_turn_sent_at=None;
        self.end_turn_retried=false;
        self.inactive_turn_frames=0;
        self.ready_attempts=0;
        self.ready_seen=false;
        self.ready_position=None;
        self.placement_finished=false;
        self.ready_retry_at=None;
        self.ready_last_sent=None;
        self.placement_frames=0;
        self.observe_action_button(false);
        self.invocation_attempted=0;
        self.grey_spell_slots=0;
        self.victory_ocr=None;
        self.victory_probe=None;
    }

    fn observe_combat(&mut self, positive:bool, grey:bool, clear:bool, victory:bool) -> bool {
        let was_in_combat=self.in_combat;
        self.missing_combat_frames=if was_in_combat && clear && !positive && !grey {
            self.missing_combat_frames.saturating_add(1)
        } else {0};
        self.in_combat=if was_in_combat {
            !victory && self.missing_combat_frames<4
        } else {positive};
        if self.in_combat!=was_in_combat {
            if self.in_combat {
                self.plan.reset();
                self.chat=Default::default();
                self.dialog=Default::default();
            }
            if let Some(at)=self.engage_at {
                self.log_event(&format!("ENGAGEMENT CONFIRMED elapsed_ms={}",at.elapsed().as_millis()));
            }
            self.reset_engagement_attempts();
            self.send_error=None;
            self.reset_combat_actions();
        }
        self.in_combat
    }

    fn farm_frame_unavailable(&mut self) {
        self.engagement_seen.clear();
        self.end_turn_sent_at=None;
        self.inactive_turn_frames=0;
        self.observe_action_button(false);
        self.placement_frames=0;
        self.missing_combat_frames=0;
        self.victory_ocr=None;
        self.dialog.frames=0;
        self.map_loading=true;
        self.map_stable=0;
        self.monster_count=None;
    }

    fn farm_frame(&mut self, h:isize, image:&eframe::egui::ColorImage, shortcuts:&crate::shortcuts::Profile, act:bool,
                  send:&impl Fn(&crate::input::Diagnostic,isize,CombatInput<'_>)->Result<(),String>) -> bool {
        use crate::{combat_vision as cv, farming};
        // A result overlay can leave tactical tiles or a disabled button
        // visible underneath. Its measured header takes priority.
        let close = if self.in_combat || self.result_seen || self.engage_armed || self.farm_requested {
            result::close_point(image)
        } else {None};
        if close.is_some() {
            return self.handle_dialog(h,image.size,close,act,send);
        }
        let button=cv::action_button(image);
         let grey=button.is_none() && cv::inactive_action_button(image);
         if button.is_none() && !grey && farming::loading_frame(image) {
            self.farm_frame_unavailable();
            self.farm_notice="Chargement de la carte : attente".into();
            return false;
        }
        if self.map_loading {
            self.map_stable+=1;
            self.map_loading=self.map_stable<4;
        }
        let placement_zone=button.is_none() && !grey && cv::placement_zone(image);
        // A muted spell grid may fail the stricter placement palette. Only
        // consider it during an already selected spell, never to initiate F1.
        let spell_grid = button.is_none() && !grey && !placement_zone && self.in_combat
            && ((self.turn_visual_active && self.invocation_pending.is_some()) || self.click_check.is_some())
            && self.detector.visible(image, self.invocation_pending.as_ref().map(|(_,_,frame)| frame));
        let positive=button.is_some() || placement_zone || spell_grid;
        let chat_end = self.in_combat && self.invocation_pending.is_none()
            && self.chat.tick(image,!positive && !grey);
        // A short animation can hide both signals. Wait without input before
        // running the expensive victory scan. A grey button cancels normally.
        if self.in_combat && !chat_end && !positive && !grey && self.turn_visual_active
            && self.invocation_pending.as_ref().is_some_and(|(at, _, before)| {
                before.size == image.size && at.elapsed() < INVOCATION_PREVIEW_TIMEOUT
            })
        {
            self.turn_visual_frames = 0;
            self.farm_notice = "Invocation : attente de la grille".into();
            return false;
        }
        let result=!positive && (!grey || chat_end || self.result_seen) && (self.in_combat || self.result_seen || self.engage_armed || self.farm_requested)
            && farming::victory_visible(image);
        let chat_confirmed = chat_end && !positive;
        if chat_confirmed {
            self.last_end = format!("Fin détectée dans le chat · {}", self.chat.status);
            self.log_event(&format!("TRANSITION CHAT_END {}",self.chat.status));
        }
        let title = self.confirm_victory(image,result);
        if result && (title || chat_confirmed || self.result_seen) {
            return self.handle_dialog(h,image.size,None,act,send);
        }
        if self.result_seen {
            self.dialog.absent=self.dialog.absent.saturating_add(1);
            if self.dialog.absent>=2 {
                self.result_seen=false;
                self.dialog=Default::default();
                self.send_error=None;
                self.farm_notice="Résultat fermé · reprise de l’observation".into();
                self.log_event("RESULT CLOSED");
            }
            return false;
        }
        self.dialog=Default::default();
        let was_in_combat=self.in_combat;
        let await_chat=self.missing_combat_frames>=3 && !positive && !grey && !result
            && !chat_confirmed && self.chat.waiting();
        if await_chat {
            self.farm_notice="Fin possible · vérification du chat".into();
            return false;
        }
        let in_combat=self.observe_combat(positive,grey,!self.map_loading && !result,chat_confirmed);
        if result {
            self.farm_notice="Résultat possible · vérification du titre et du chat".into();
            return false;
        }
        if in_combat {
            if !was_in_combat {
                self.log_event("TRANSITION COMBAT_ENTERED");
                self.chat.tick(image,false);
            }
            self.monster_click=None;
            if self.farm_manual && self.monster_test {
                self.farm_manual_boxes=farming::monster_boxes(image);
                self.monster_count=Some(self.farm_manual_boxes.len());
            } else {
                self.monster_count=None;
                self.farm_manual_boxes.clear();
            }
            self.result_seen=false;
             self.observe_inactive_turn(grey);
             let (label,action_center)=button.map_or((None,None),|button| {
                 let visual=button.visual_label();
                 if let Some(event)=self.action_ocr.diagnostic(button.label_mask(image),visual) {self.log_event(event);}
                 (Some(visual),Some(button.center()))
             });
            // A positive combat signal is actionable without four generic map
            // frames after a blackout; the phase still needs consecutive evidence.
             let focus_ok = !self.physical_combat || crate::input::game_active(h);
             if !focus_ok && self.invocation_pending.is_some() {
                 if let Some((_, slot, _)) = self.invocation_pending.take() {
                     self.invocation_attempted &= !(1u32 << slot);
                 }
                 self.engage_armed = false;
                 self.send_error = Some("Focus perdu pendant le ciblage · engagement désarmé".into());
             }
             let busy = self.physical_combat && crate::input::combat_mouse_busy();
             self.combat_frame(h,image,shortcuts,label,action_center,placement_zone || spell_grid,
                 act && positive && !self.farm_manual && focus_ok && !busy,send);
             if !focus_ok && self.engage_armed {
                 self.farm_notice = "Souris VM · remets le jeu au premier plan".into();
             }
            if positive {self.map_loading=false;}
        } else if was_in_combat {
            // Don't send engagement input on the frame that exited combat.
            if !chat_confirmed {
                self.last_end="Signaux de combat disparus · issue inconnue".into();
                self.log_event("TRANSITION COMBAT_BUTTON_LOST");
            }
            self.farm_notice=self.last_end.clone();
        } else if !grey && !result && !self.map_loading {
            self.result_seen=false;
            if act {self.engagement_frame(h,image,send);} else {self.engagement_seen.clear();}
            return true;
        }
        self.engagement_seen.clear();
        false
    }

    fn handle_dialog(&mut self, h:isize, size:[usize;2], point:Option<(i32,i32)>, act:bool,
        send:&impl Fn(&crate::input::Diagnostic,isize,CombatInput<'_>)->Result<(),String>)->bool {
        self.dialog.see(point);
        self.engagement_seen.clear();
        self.invocation_pending=None;
        self.monster_click=None;
        if point.is_some() && self.dialog.frames < 2 {
            self.farm_notice="Vérification de la fenêtre de résultat".into();
            return false;
        }
        if !self.result_seen {
            self.observe_combat(false,false,false,true);
            self.result_seen=true;
            self.last_end=if point.is_some() {"Victoire · fenêtre reconnue".into()}
                else {"Fin du combat · résultat visible".into()};
            self.log_event(&format!("TRANSITION RESULT close={point:?}"));
        }
        self.farm_notice="Résultat ouvert · attente de fermeture".into();
        if !act || !self.engage_armed || self.farm_manual || self.paused() {return false;}
        if self.physical_combat && (!crate::input::game_active(h) || crate::input::combat_mouse_busy()) {
            self.farm_notice="Résultat ouvert · active le jeu et relâche Ctrl".into();
            return false;
        }
        if self.dialog.attempts>=2 || (point.is_none() && self.dialog.attempts>0) {
            if self.dialog.sent.is_some_and(|t|t.elapsed()>=Duration::from_millis(1200)){
                self.farm_notice="Résultat toujours ouvert · fermeture manuelle requise".into();
            }
            return false;
        }
        if !self.dialog.due() {return false;}
        // Never repeat Escape blindly. A retry requires the cross on the current frame.
        let sent = match point {
            Some((x,y))=>send(&self.input,h,self.combat_click(x,y,size)),
            None if self.dialog.attempts==0=>self.input.dismiss_result(h),
            None=>return false,
        };
        self.dialog.attempts+=1;
        self.dialog.sent=Some(Instant::now());
        self.log_event(&format!("RESULT DISMISS attempt={} close={point:?} sent={sent:?}",self.dialog.attempts));
        let _=self.record_send(sent);
        false
    }

    fn confirm_victory(&mut self, image:&eframe::egui::ColorImage, visible:bool) -> bool {
        if !visible {self.victory_ocr=None;return false;}
        if let Some(rx)=&self.victory_ocr {
            match rx.try_recv() {
                Ok(Ok(true))=>return true,
                Err(std::sync::mpsc::TryRecvError::Empty)=>return false,
                Ok(Err(e))=>self.log_event(&format!("RESULT OCR ERROR {e}")),
                _=>{}
            }
            self.victory_ocr=None;
        }
        if self.victory_probe.map_or(true,|t|t.elapsed()>=Duration::from_secs(2)) {
            self.victory_probe=Some(Instant::now());
            let frame=image.clone();
            match spawn_ocr(move||crate::farming::victory_text(&frame)) {
                Ok(rx)=>self.victory_ocr=Some(rx),Err(e)=>self.log_event(&e),
            }
        }
        false
    }

    fn reset_engagement_attempts(&mut self) {
        self.engage_at=None;
        self.engagement_seen.clear();
        self.engagement_tried.clear();
    }

    fn engagement_frame(&mut self, h:isize, image:&eframe::egui::ColorImage,
                        send:&impl Fn(&crate::input::Diagnostic,isize,CombatInput<'_>)->Result<(),String>) {
        use crate::farming;
        if self.monster_click.is_some_and(|deadline| Instant::now() >= deadline) {
            self.monster_click=None;
            self.farm_notice="Clic unique expiré".into();
            return;
        }
        if self.physical_combat && (self.engage_armed || self.monster_click.is_some())
            && (!crate::input::game_active(h) || crate::input::combat_mouse_busy()) {
            self.engagement_seen.clear();
            self.farm_notice="Engagement VM · active le jeu et relâche les touches et boutons".into();
            return;
        }
        if self.farm_manual {
            self.farm_manual_boxes=if self.monster_test {farming::monster_boxes(image)} else {farming::manual_boxes(image)};
            if self.monster_test {self.monster_count=Some(self.farm_manual_boxes.len());}
            self.farm_notice=format!("{} candidats | {}x{}",self.farm_manual_boxes.len(),image.size[0],image.size[1]);
            if self.monster_test && self.monster_click.take().is_some_and(|deadline|Instant::now()<deadline) {
                if let Some(g)=self.farm_manual_boxes.first() {
                    self.farm_notice=match self.record_send(send(&self.input,h,self.combat_click(g.x,g.y+g.height/2,image.size))) {
                        Ok(_)=>"Clic transmis : vérifiez le combat".into(),Err(_)=>"Clic non transmis".into(),
                    };
                    self.monster_test=false;self.farm_manual=false;self.farm_manual_boxes.clear();
                } else {self.farm_notice="Aucun monstre candidat : clic annulé".into();}
            }
            return;
        }
        if !self.engage_armed {return;}
        let candidates=farming::monster_boxes(image);
        self.monster_count=Some(candidates.len());
        let points=candidates.iter().map(|g|MonsterPoint{x:g.x,y:g.y+g.height/2,size:image.size}).collect();
        self.try_engagement(h,points,Instant::now(),send);
    }

    fn try_engagement(&mut self,h:isize,points:Vec<MonsterPoint>,now:Instant,
                      send:&impl Fn(&crate::input::Diagnostic,isize,CombatInput<'_>)->Result<(),String>) {
        let seen=std::mem::replace(&mut self.engagement_seen,points);
        if let Some(at)=self.engage_at {
            let elapsed=now.saturating_duration_since(at);
            if elapsed<ENGAGEMENT_TIMEOUT {return;}
            self.engage_at=None;
            self.log_event(&format!("ENGAGEMENT TIMEOUT attempt={} elapsed_ms={}",self.engagement_tried.len(),elapsed.as_millis()));
        }
        if self.engagement_tried.len()>=ENGAGEMENT_MAX_ATTEMPTS {
            self.engage_armed=false;
            self.farm_notice="Engagement arrêté après deux essais non confirmés".into();
            return;
        }
        // Preserve detector ranking. After a timeout prefer another cluster
        // over another member standing next to the first target.
        let candidate=self.engagement_seen.iter().filter(|p|seen.iter().any(|q|p.near(*q))
            && !self.engagement_tried.iter().any(|q|p.near(*q)))
            .min_by_key(|p|self.engagement_tried.iter().any(|q|p.size==q.size
                && p.x.abs_diff(q.x) as usize<=p.size[0]/12
                && p.y.abs_diff(q.y) as usize<=p.size[0]/12)).copied();
        let Some(p)=candidate else {
            self.farm_notice=if self.engagement_tried.is_empty(){format!("Recherche : {} candidats, attente de confirmation",self.engagement_seen.len())}
                else {"Clic non confirmé : recherche d’un autre groupe".into()};
            return;
        };
        self.engagement_tried.push(p);
        let result=send(&self.input,h,self.combat_click(p.x,p.y,p.size));
        self.log_event(&format!("ACTION CLICK attempt={} x={} y={} candidates={} method={} result={result:?}",self.engagement_tried.len(),p.x,p.y,self.engagement_seen.len(),if self.physical_combat {"SendInput"}else{"PostMessage"}));
        self.farm_notice=match self.record_send(result) {
            Ok(())=>{self.engage_at=Some(now);format!("{} · cible ({}, {}) · attente du placement",if self.physical_combat {"Souris VM"}else{"PostMessage"},p.x,p.y)},
            Err(_)=>{self.engage_armed=false;"Engagement désactivé : envoi du clic refusé".into()},
        };
    }

    fn combat_click(&self, x: i32, y: i32, size: [usize; 2]) -> CombatInput<'static> {
        if self.physical_combat {
            CombatInput::Physical(x, y, size)
        } else {
            CombatInput::Click(x, y)
        }
    }

    fn check_click(&mut self, image: &eframe::egui::ColorImage) -> bool {
        let Some(check) = self.click_check else {
            return false;
        };
        if Instant::now() < check.deadline {
            self.farm_notice = "Invocation : vérification du clic".into();
            return true;
        }
        self.click_check = None;
        let resized = image.size != check.size;
        let still_visible = !resized
            && self.detector.centers(image,None)
                .into_iter()
                .any(|(x, y)| x.abs_diff(check.point.0) <= 4 && y.abs_diff(check.point.1) <= 4);
        if resized || still_visible {
            self.engage_armed = false;
            self.click_status = if resized {
                "Dimensions modifiées après le clic"
            } else {
                "Clic non confirmé, grille encore visible"
            }
            .into();
            self.farm_notice = format!("{} · Engagement désarmé", self.click_status);
            self.send_error = Some(self.farm_notice.clone());
            self.log_event(&format!(
                "INVOCATION UNCONFIRMED point={:?} resized={resized}",
                check.point
            ));
            return true;
        }
        self.click_status = "Grille disparue ou modifiée · invocation non vérifiée".into();
        self.plan.estimate(check.slot);
        self.log_event(&format!("INVOCATION PREVIEW_CHANGED slot={}",check.slot+1));
        false
    }

    fn action_now(&self) -> Instant {
        #[cfg(test)]
        if let Some(now) = self.test_clock { return now; }
        Instant::now()
    }

    fn combat_frame(&mut self, h:isize, image:&eframe::egui::ColorImage, shortcuts:&crate::shortcuts::Profile,
                     label:Option<ActionLabel>, action_center:Option<(i32,i32)>, placement_zone:bool, act:bool,
                    send:&impl Fn(&crate::input::Diagnostic,isize,CombatInput<'_>)->Result<(),String>) {
        if self.click_check.is_some() && (label == Some(ActionLabel::EndTurn) || placement_zone)
            && self.check_click(image) { return; }
        // After a spell has been attempted, a grid without HUD may be its
        // preview, not deployment: do not send F1 or select a new spell here.
         if label.is_none() && placement_zone && self.invocation_attempted != 0 {
             self.end_turn_sent_at=None;
             self.grey_spell_slots=0;
            self.placement_frames=0;
            if act && self.engage_armed && self.turn_visual_active && self.invocation_pending.is_some() {
                self.resolve_invocation(h,image,send);
            }
            if self.invocation_pending.is_none() {
                self.turn_visual_frames=0;
                self.turn_visual_active=false;
            }
            return;
        }
        let ready = label == Some(ActionLabel::Ready);
        let point = action_center.filter(|_| ready);
        let position = point.map(|p| (p, image.size));
        if position != self.ready_position {
            self.placement_frames = 0;
            self.ready_position = position;
        }
        if ready && !self.ready_seen {
            // Grid-only attempts must never exhaust the button's own budget.
            self.ready_seen = true;
            self.ready_attempts = 0;
        }
        let placement = ready || placement_zone;
         if placement || label!=Some(ActionLabel::EndTurn) {self.end_turn_sent_at=None;}
        let stable_placement=self.observe_placement(placement);
        let stable_turn=self.observe_action_button(label==Some(ActionLabel::EndTurn) && !placement);
        if stable_turn {
            self.placement_finished=true;
            if let Some(at)=self.ready_last_sent.take() {
                self.log_event(&format!("READY PHASE_CHANGED attempt={} elapsed_ms={}",self.ready_attempts,at.elapsed().as_millis()));
            }
            self.ready_retry_at=None;
        }
        self.farm_notice=if placement {"Combat : placement"}else if label.is_some(){"Combat : tour actif"}else{"Combat : aucun bouton actif, attente"}.into();
        if stable_turn && self.invocation_mask==0 {
            self.farm_notice="Tour actif : aucun sort d’invocation configuré".into();
        } else if let Some(slot)=self.invocation_no_target {
            self.farm_notice=format!("Invocation {} : aucune case bleue valide",slot+1);
        }
        if !act || !self.engage_armed {return;}
        if placement {
            self.grey_spell_slots = 0;
            if self.placement_finished || (self.ready_seen && point.is_none()) {
                self.farm_notice = "Attente du tour · aucun clic de placement".into();
                return;
            }
            let now = self.action_now();
            if !stable_placement || self.ready_retry_at.is_some_and(|at| now < at) {
                return;
            }
            if self.ready_attempts >= 3 {
                self.farm_notice = if point.is_some() {
                    "PRÊT toujours visible après trois clics · vérifie la méthode de clic"
                } else {
                    "Placement après trois tentatives · attente du bouton PRÊT"
                }.into();
                if self.ready_retry_at.take().is_some() {
                    self.log_event(&format!("READY UNCONFIRMED attempts=3 center={point:?}"));
                }
                return;
            }
            let (action,event) = match point {
                Some((x,y)) => (self.combat_click(x,y,image.size), "ACTION READY CLICK"),
                None if placement_zone && !self.ready_seen && self.input.keyboard_ready(h) =>
                    (CombatInput::Key("F1"), "ACTION F1"),
                None => return,
            };
            self.ready_attempts += 1;
            self.ready_retry_at = Some(now + READY_RETRY_PERIOD);
            let result = send(&self.input,h,action);
            self.log_event(&format!("{event} attempt={} center={point:?} result={result:?}", self.ready_attempts));
            self.farm_notice = match self.record_send(result) {
                Ok(()) => {
                    self.ready_sent = true;
                    self.ready_last_sent = Some(now);
                    if point.is_some() {"Clic PRÊT · attente du tour"} else {"F1 · attente du tour"}.into()
                }
                Err(_) => "PRÊT non transmis".into(),
            };
            return;
        }
         let grey_slots=if self.turn_visual_active {self.grey_spells(image)} else {0};
         let confirmed_grey=self.grey_spell_slots & grey_slots;
         self.grey_spell_slots=grey_slots;
         if !stable_turn {return;}
         if self.end_turn_sent {
             if let (Some(at),Some((x,y)))=(self.end_turn_sent_at,action_center) {
                 if !self.end_turn_retried && at.elapsed()>=END_TURN_RETRY_PERIOD {
                     self.end_turn_retried=true;
                     let result=send(&self.input,h,self.combat_click(x,y,image.size));
                     self.log_event(&format!("ACTION END TURN via=button retry=1 result={result:?}"));
                     let _=self.record_send(result);
                 }
             }
             return;
         }
         if self.invocation_wait.is_some_and(|at|Instant::now()<at) {return;}
         let remaining=self.invocation_mask & !self.invocation_attempted & !self.plan.fulfilled();
         if self.invocation_pending.is_some() {
             self.resolve_invocation(h,image,send);
         } else if let Some(slot)=self.next_invocation(remaining,grey_slots) {
            if shortcuts.spell_key(slot).trim().is_empty() {
                self.engage_armed=false;
                self.send_error=Some(format!("Sort {} sans raccourci · engagement désarmé",slot+1));
                return;
            }
            self.invocation_attempted|=1u32<<slot;
            let result=send(&self.input,h,CombatInput::Key(shortcuts.spell_key(slot)));
            match self.record_send(result) {
                Ok(())=>{self.invocation_no_target=None;self.invocation_pending=Some((Instant::now(),slot,image.clone()));self.log_event(&format!("INVOCATION SELECT slot={} key={}",slot+1,shortcuts.spell_key(slot)));},
                Err(e)=>{self.log_event(&format!("INVOCATION SELECT REFUSED slot={} {e}",slot+1));self.invocation_wait=Some(Instant::now()+Duration::from_secs(2));self.farm_notice="Raccourci d’invocation non transmis".into();}
            }
         } else if self.invocation_mask != 0 && remaining & !confirmed_grey == 0 && label==Some(ActionLabel::EndTurn) {
             if confirmed_grey & remaining != 0 {
                 self.log_event(&format!("INVOCATION GREY mask={}",confirmed_grey & remaining));
             }
             let key=shortcuts.end_turn_key();
             let (action,via)=if !key.is_empty() && self.input.keyboard_ready(h) {
                 (CombatInput::Key(key),"key")
             } else if let Some((x,y))=action_center {
                 (self.combat_click(x,y,image.size),"button")
             } else {return;};
             self.end_turn_sent=true;
             self.end_turn_sent_at=Some(Instant::now());
             let result=send(&self.input,h,action);
             self.log_event(&format!("ACTION END TURN via={via} result={result:?}"));
             self.farm_notice=match self.record_send(result) {
            Ok(())=>"Fin de tour transmise".into(),Err(_)=>"Fin de tour non transmise".into(),
            };
         }
     }

    fn observe_inactive_turn(&mut self, grey:bool) {
        self.inactive_turn_frames=if grey {self.inactive_turn_frames.saturating_add(1)} else {0};
        if self.inactive_turn_frames==2 {
            if self.click_check.take().is_some() {
                self.click_status = "Tour terminé · effet du clic non vérifié".into();
            }
            self.invocation_attempted=0;
            if self.end_turn_sent {self.log_event("END TURN PHASE_CHANGED");}
            self.end_turn_sent=false;
            self.end_turn_sent_at=None;
            self.end_turn_retried=false;
        }
    }

    fn grey_spells(&self,image:&eframe::egui::ColorImage)->u32 {
        let [w,h]=image.size;
        let Some((left,top,right,bottom))=self.spell_rect else {return 0;};
        if self.spell_calibration_size!=Some(image.size) || right>w || bottom>h
            || right<=left || bottom<=top || w.checked_mul(h)!=Some(image.pixels.len()) {return 0;}
        let mut mask=0;
        for (slot,reference) in self.spell_icons.iter().take(24).enumerate() {
            if self.invocation_mask & (1<<slot)==0 || reference.len()!=21*21*6 {continue;}
            let mut evidence=0;
            let mut faded=0;
            for yy in 5..16 {for xx in 5..16 {
                let offset=(yy*21+xx)*6;
                let Some(rgb)=reference.get(offset..offset+6) else {continue;};
                let Ok(old)=u32::from_str_radix(rgb,16) else {continue;};
                let before=[(old>>16) as u8,(old>>8) as u8,old as u8];
                let sx=left+((slot%12)*21+xx)*(right-left)/(12*21);
                let sy=top+((slot/12)*21+yy)*(bottom-top)/(2*21);
                let p=image.pixels[sy*w+sx];
                let after=[p.r(),p.g(),p.b()];
                let spread=|c:[u8;3]|c.into_iter().max().unwrap()-c.into_iter().min().unwrap();
                let sum=|c:[u8;3]|c.into_iter().map(u32::from).sum::<u32>();
                let chroma=spread(before);
                if chroma<26 || sum(before)<135 {continue;}
                evidence+=1;
                let current=spread(after);
                let luminance=sum(after);
                if u16::from(current)*100 <= u16::from(chroma)*65 && current<=35
                    && luminance*100 <= sum(before)*85 && luminance*3>=sum(before) {faded+=1;}
            }}
            if evidence>=20 && faded*100>=evidence*80 {mask|=1<<slot;}
        }
        mask
    }

    fn resolve_invocation(
        &mut self,
        h: isize,
        image: &eframe::egui::ColorImage,
        send: &impl Fn(&crate::input::Diagnostic, isize, CombatInput<'_>) -> Result<(), String>,
    ) {
        let Some((at, slot, before)) = self.invocation_pending.take() else {
            return;
        };
        let elapsed = self.action_now().saturating_duration_since(at);
        if elapsed < INVOCATION_FIRST_SCAN {
            self.invocation_pending = Some((at, slot, before));
            return;
        }
        let mut diagnostic = None;
        let target = self.detector.target(&before, image, |report| {
            diagnostic = Some(report.to_owned())
        });
        if before.size == image.size && target.is_none() && elapsed < INVOCATION_PREVIEW_TIMEOUT {
            self.invocation_pending = Some((at, slot, before));
            return;
        }
        if let Some(report) = diagnostic {
            self.log_event(&format!(
                "INVOCATION SCAN slot={} elapsed_ms={} {report}",
                slot + 1,
                elapsed.as_millis()
            ));
        }
        if self.action_now().saturating_duration_since(at) > INVOCATION_MAX_AGE || before.size != image.size {
            self.invocation_no_target = Some(slot);
            self.farm_notice = format!(
                "Invocation {} : capture périmée ou redimensionnée",
                slot + 1
            );
            self.log_event(&format!(
                "INVOCATION CANCEL slot={} age_ms={} resized={}",
                slot + 1,
                self.action_now().saturating_duration_since(at).as_millis(),
                before.size != image.size
            ));
            return;
        }
        if let Some((x, y)) = target {
            let result = send(&self.input, h, self.combat_click(x,y,image.size));
            let result = self.record_send(result);
            self.log_event(&format!(
                "INVOCATION TARGET slot={} x={} y={} sent={} method={} error={:?}",
                slot + 1,
                x,
                y,
                result.is_ok(),
                if self.physical_combat { "SendInput" } else { "PostMessage" },
                result.as_ref().err()
            ));
            if let Err(error) = result {
                self.engage_armed = false;
                self.invocation_attempted &= !(1u32 << slot);
                self.click_status = format!("Clic refusé · {error}");
                self.farm_notice.clone_from(&self.click_status);
                return;
            }
            let deadline = Instant::now() + Duration::from_millis(1500);
            self.click_status = format!("Clic transmis en ({x}, {y}) · en attente");
            self.click_check = Some(ClickCheck { slot, point: (x,y), size: image.size, deadline });
            self.invocation_wait = Some(deadline);
        } else {
            self.invocation_no_target = Some(slot);
            self.farm_notice = format!("Invocation {} : aucune case bleue valide", slot + 1);
            self.log_event(&format!(
                "INVOCATION NO TARGET slot={} elapsed_ms={}",
                slot + 1,
                elapsed.as_millis()
            ));
        }
    }
    fn observe_placement(&mut self, placement: bool) -> bool {
        self.placement_frames = if placement { self.placement_frames.saturating_add(1) } else { 0 };
        self.placement_frames >= 2
    }
    fn observe_action_button(&mut self, visible:bool) -> bool {
        if visible {
            self.turn_visual_frames=self.turn_visual_frames.saturating_add(1);
        } else {
            self.turn_visual_frames=0;
            self.grey_spell_slots=0;
            self.invocation_pending=None;
            self.invocation_wait=None;
            self.invocation_no_target=None;
        }
        self.turn_visual_active=visible;
        self.turn_visual_frames>=2
    }
    fn toggle_engagement(&mut self) {
        let arm=!self.engage_armed;
        self.send_error=None;
        if self.in_combat {
            // The command frame itself never sends a spell or monster click.
            if arm && !self.running() && !self.selection_paused && self.target.is_some() {
                self.start();
            }
            self.engage_armed=arm;
            self.reset_engagement_attempts();
            if !arm {
                self.invocation_pending=None;
                if self.click_check.take().is_some() { self.click_status = "Vérification du clic interrompue".into(); }
            }
            self.farm_notice=if arm {"Automatisation du combat armée"}else{"Engagement désactivé"}.into();
            return;
        }
        self.cancel_farm();
        self.cancel_panel();
        self.spell_calibrating=false;self.spell_first=None;
        self.invocation_pending=None;self.turn_visual_frames=0;self.turn_visual_active=false;
        self.engage_armed=arm;
        if arm&&!self.running()&&!self.selection_paused{self.start();}
        self.farm_notice=if arm{"Engagement armé"}else{"Engagement désactivé"}.into();
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn decision_sends_ready_and_invocation_without_foreground_or_keyboard_test() {
        let mut s = Session::new(1);
        let h=123;
        assert!(!crate::input::game_active(h));
        s.bind(Some(h));
        s.input.reset_target(true);
        s.start();
        s.invocation_mask=1;
        s.action_ocr.last_probe=Some(Instant::now());
        let shortcuts=crate::shortcuts::Profile::default();
        let sent=std::cell::RefCell::new(Vec::new());
        let send=|_:&crate::input::Diagnostic,target,action:CombatInput<'_>| {
            assert_eq!(target,h);
            sent.borrow_mut().push(match action {
                CombatInput::Key(key)=>key.to_owned(),
                CombatInput::Physical(..)=>panic!("souris physique non activée"),
                CombatInput::Click(x,y)=>format!("clic {x},{y}"),
            });
            Ok(())
        };
        let (before,after)=crate::combat_vision::tests::invocation_frames();
        let tick=|s:&mut Session,command,frame| {
            s.farm_manual_at=None;
            s.decision_tick(true,false,command,&shortcuts,|target| {
                assert_eq!(target,h);
                Ok(frame)
            },&send);
        };
        let ready=crate::combat_vision::tests::action_frame(false);
        let (x,y)=crate::combat_vision::action_button(&ready).unwrap().center();
        let click=format!("clic {x},{y}");
        tick(&mut s,DecisionCommand::ToggleEngagement,ready.clone());
        assert!(sent.borrow().is_empty());
        tick(&mut s,DecisionCommand::None,ready);
        assert_eq!(*sent.borrow(),[click.as_str()]);
        tick(&mut s,DecisionCommand::None,before.clone());
        assert_eq!(*sent.borrow(),[click.as_str()]);
        assert!(s.ready_last_sent.is_some());
        tick(&mut s,DecisionCommand::None,before);
        assert_eq!(*sent.borrow(),[click.as_str(),shortcuts.spell_key(0)]);
        assert!(s.ready_last_sent.is_none() && s.ready_retry_at.is_none());
        assert!(s.running() && s.in_combat && s.engage_armed && s.ready_sent);
        s.test_clock=Some(s.invocation_pending.as_ref().unwrap().0+Duration::from_secs(1));
        tick(&mut s,DecisionCommand::None,after);
        assert_eq!(*sent.borrow(),[click.as_str(),shortcuts.spell_key(0),"clic 640,360"]);
        assert_eq!(s.input.keyboard_panel(),Some(0));
    }

    #[test]
    fn block_reason_reports_the_first_cause_and_only_changes_are_logged() {
        use BlockReason::*;
        let mut s=Session::new(1);
        assert_eq!(s.block_reason(),Some(GameMissing));
        s.pause();
        assert_eq!(s.block_reason(),Some(Paused));
        s.bind(Some(123));
        s.start();
        assert_eq!(s.block_reason(),Some(CapturePending));
        s.decision_capture=Some(Err("Image noire".into()));
        s.send_error=Some("F1".into());
        assert_eq!(s.block_reason(),Some(CaptureFailed("Image noire".into())));
        s.decision_capture=Some(Ok(()));
        assert_eq!(s.block_reason(),Some(SendRefused("F1".into())));
        s.record_send(Ok(())).unwrap();
        s.panel_test=true;
        assert_eq!(s.block_reason(),Some(Diagnostic));
        s.panel_test=false;
        s.map_loading=true;
        assert_eq!(s.block_reason(),Some(MapLoading));
        s.map_loading=false;
        assert_eq!(s.block_reason(),Some(NotArmed));
        s.engage_armed=true;
        assert_eq!(s.block_reason(),Some(NotInCombat));
        s.in_combat=true;
        assert_eq!(s.block_reason(),Some(InactiveTurn));
        s.placement_frames=1;
        assert_eq!(s.block_reason(),Some(UnstablePlacement));
        for expected in [true,false] {
            assert_eq!(reason_changed(&mut s.block_seen,Some(UnstablePlacement)),expected);
        }
        s.placement_frames=2;
        assert_eq!(s.block_reason(),None);
        assert!(reason_changed(&mut s.block_seen,None));
        assert!(!reason_changed(&mut s.block_seen,None));
        assert!(reason_changed(&mut s.block_seen,Some(UnstablePlacement)));
    }

    #[test]
    fn decision_reports_capture_and_send_failures_without_sending_blindly() {
        use BlockReason::*;
        let mut s=Session::new(1);
        s.bind(Some(123));
        let shortcuts=crate::shortcuts::Profile::default();
        let never_send=|_:&crate::input::Diagnostic,_:isize,_:CombatInput<'_>| panic!("envoi sans capture fiable");
        s.decision_tick(true,false,DecisionCommand::ToggleEngagement,&shortcuts,
            |_|Err("Image noire".into()),never_send);
        assert_eq!(s.block_reason(),Some(CaptureFailed("Image noire".into())));
        assert!(!s.engage_armed);
        s.decision_tick(true,true,DecisionCommand::ToggleEngagement,&shortcuts,
            |_|panic!("F8 doit bloquer la décision"),never_send);
        s.start();
        s.action_ocr.last_probe=Some(Instant::now());
        let ready=|_|Ok(crate::combat_vision::tests::action_frame(false));
        s.decision_tick(true,false,DecisionCommand::ToggleEngagement,&shortcuts,ready,never_send);
        // Allow valid frames to stabilize after the failed capture.
        for _ in 0..3 {
            s.farm_manual_at=None;
            s.decision_tick(true,false,DecisionCommand::None,&shortcuts,ready,|_,_,action| {
                assert!(matches!(action,CombatInput::Click(112,64)));
                Err("Windows refuse le clic".into())
            });
        }
        assert_eq!(s.block_reason(),Some(SendRefused("Windows refuse le clic".into())));
        assert!(!s.ready_sent);
    }

    #[test]
    fn characters_are_isolated() {
        let mut a=Session::new(1); let b=Session::new(2);
        a.character.name="Test".into(); a.character.level=Some(20);
        assert!(b.character.name.is_empty()); assert_eq!(b.character.level,None);
        a.bind(Some(1)); assert_eq!(a.character.level,None);
    }
    #[test]
    fn label_follows_state_not_capture_message() {
        let mut s=Session::new(1);
        s.pause();s.status="Capture 640 x 480".into();
        assert_eq!(s.state_label(),"En pause");
        s.stop();s.selection_paused=true;
        assert_eq!(s.state_label(),"Pause automatique");
        s.stop();
        assert!(!s.paused());
    }
    #[test]
    fn target_change_drops_calibration_and_pending_actions() {
        let mut s=Session::new(1);
        s.bind(Some(1));s.invocation_mask=7;s.spell_rect=Some((0,0,120,20));s.spell_calibrating=true;s.monster_count=Some(2);
        s.bind(Some(2));
        assert_eq!(s.invocation_mask,0);
        assert!(s.spell_rect.is_none());
        assert!(!s.spell_calibrating);
        assert!(s.monster_count.is_none());
    }
    #[test]
    fn engagement_switch_in_combat_arms_without_unlocking_it() {
        let mut s=Session::new(1);
        s.engage_armed=true;s.in_combat=true;s.ready_sent=true;
        s.toggle_engagement();
        assert!(!s.engage_armed && s.in_combat && s.ready_sent);
        s.toggle_engagement();
        assert!(s.engage_armed && s.in_combat && s.ready_sent);
        assert!(s.farm_status().contains("combat armée"));
        assert!(!s.running());
    }
    #[test]
    fn monster_click_pending_is_not_combat_then_positive_signal_enters_once() {
        let mut s=Session::new(1);
        s.engage_at=Some(Instant::now());
        assert!(!s.observe_combat(false,false,true,false));
        assert!(s.engage_at.is_some());
        assert!(s.observe_combat(true,false,true,false));
        assert!(s.engage_at.is_none());
        assert!(!s.engage_armed);
        s.ready_attempts=2;
        s.invocation_attempted=5;
        for _ in 0..6 {assert!(s.observe_combat(false,true,true,false));}
        assert!(s.observe_combat(true,false,true,false));
        assert_eq!((s.ready_attempts,s.invocation_attempted),(2,5));
    }
    #[test]
    fn combat_exits_on_confirmed_victory_or_four_clear_missing_frames() {
        let mut s=Session::new(1);
        assert!(s.observe_combat(true,false,true,false));
        for _ in 0..3 { assert!(s.observe_combat(false,false,true,false)); }
        s.farm_frame_unavailable();
        assert!(s.in_combat);
        assert!(s.observe_combat(false,false,false,false));
        for _ in 0..3 { assert!(s.observe_combat(false,false,true,false)); }
        assert!(!s.observe_combat(false,false,true,false));
        assert!(!s.observe_combat(false,true,true,false));
        assert!(s.observe_combat(true,false,true,false));
        assert!(!s.observe_combat(false,false,false,true));
    }
    #[test]
    fn positive_capture_cancels_monster_click_and_blocks_same_frame_arming() {
        let mut s=Session::new(1);
        s.farm_manual=true;
        s.monster_test=true;
        s.request_monster_click();
        s.monster_count=Some(3);
        let image=crate::combat_vision::tests::action_frame(false);
        let shortcuts=crate::shortcuts::Profile::default();
        assert!(!s.farm_frame(0,&image,&shortcuts,true,&send_combat_input));
        assert!(s.in_combat);
        assert!(s.monster_click.is_none());
        assert_eq!(s.monster_count,Some(0));
        s.toggle_engagement();
        assert!(s.engage_armed);
        assert!(s.farm_status().contains("combat armée"));
    }
    #[test]
    fn green_button_distinguishes_placement_from_active_turn() {
        let mut s=Session::new(1);
        for (has_template, expected_placement) in [(false, true), (true, false)] {
            let image = crate::combat_vision::tests::action_frame(has_template);
            for stable in [false, true] {
                let button = crate::combat_vision::action_button(&image);
                let label = button.as_ref().map(|button| button.visual_label());
                assert_eq!(s.observe_placement(label == Some(ActionLabel::Ready)), stable && expected_placement);
                assert_eq!(s.observe_action_button(button.is_some()), stable);
            }
            s.observe_action_button(false);
        }
    }
    #[test]
    fn action_ocr_does_not_reuse_a_label_for_changed_text() {
        let (tx, rx) = std::sync::mpsc::channel();
        let mut ocr = ActionOcr { last_probe: Some(Instant::now()), pending: Some(rx), ..Default::default() };
        tx.send((vec![1], Some(ActionLabel::Ready))).unwrap();
        assert_eq!(ocr.diagnostic(vec![2], ActionLabel::Ready), None);
        assert_eq!(ocr.diagnostic(vec![1], ActionLabel::EndTurn), None);
        assert_eq!(ocr.diagnostic(vec![1], ActionLabel::Ready), Some("ACTION OCR CONFIRMED READY"));
        assert_eq!(ocr.diagnostic(vec![1], ActionLabel::Ready), None);
        assert!(ocr.pending.is_none());
    }
    #[test]
    fn unreadable_action_ocr_is_reported_once() {
        let mut ocr = ActionOcr { last_probe: Some(Instant::now()), ..Default::default() };
        for expected in [Some("ACTION OCR UNAVAILABLE"), None] {
            let (tx, rx) = std::sync::mpsc::channel();
            tx.send((vec![1], None)).unwrap();
            ocr.pending = Some(rx);
            assert_eq!(ocr.diagnostic(vec![1], ActionLabel::Ready), expected);
        }
    }
    #[test]
    fn missing_button_cancels_placement_without_unlocking_combat() {
        let mut s=Session::new(1);
        s.in_combat=true;s.engage_armed=true;s.turn_visual_active=true;
        s.turn_visual_frames=2;s.invocation_attempted=1;
        s.invocation_pending=Some((Instant::now(),0,eframe::egui::ColorImage::default()));
        s.invocation_wait=Some(Instant::now());
        assert!(!s.observe_action_button(false));
        assert!(s.in_combat && s.engage_armed);
        assert!(s.invocation_pending.is_none() && s.invocation_wait.is_none());
        assert_eq!(s.invocation_attempted,1);
        assert!(!s.observe_action_button(true));
        assert!(s.observe_action_button(true));
    }

    #[test]
    fn scaled_snapshot_maps_back_to_client_and_saves_all_icons() {
        use eframe::egui::{pos2,Color32,ColorImage,Rect};
        let mut s=Session::new(1);
        let image=ColorImage::new([1280,720],Color32::from_rgb(16,32,48));
        let preview=Rect::from_min_max(pos2(20.0,30.0),pos2(660.0,390.0));
        let a=snapshot_point(image.size,preview,pos2(420.0,345.0));
        let b=snapshot_point(image.size,preview,pos2(660.0,380.0));
        assert_eq!((a,b),((800,630),(1280,700)));
        assert!(!s.save_spell_calibration(&image,a,a));
        assert!(s.save_spell_calibration(&image,a,b));
        assert_eq!(s.spell_rect,Some((800,630,1280,700)));
        assert_eq!(s.spell_calibration_size,Some(image.size));
        assert_eq!(s.spell_icons,vec!["102030".repeat(21*21);24]);
    }

    #[test]
    fn configured_priority_skips_grey_and_already_attempted_spells() {
        let mut s=Session::new(1);
        s.invocation_order.swap(0,3);
        let configured=0b1011;
        assert_eq!(s.next_invocation(configured,0),Some(3));
        assert_eq!(s.next_invocation(configured,0b1000),Some(1));
        assert_eq!(s.next_invocation(configured & !0b1010,0),Some(0));
        assert_eq!(s.next_invocation(0b1000,0b1000),None);
    }

    #[test]
    fn end_turn_retries_once_only_on_a_stable_active_button() {
        let mut s=Session::new(1);
        s.engage_armed=true;
        s.invocation_mask=1;
        s.invocation_attempted=1;
        let profile=crate::shortcuts::Profile::default();
        let frame=eframe::egui::ColorImage::default();
        let clicks=std::cell::Cell::new(0);
        let send=|_:&crate::input::Diagnostic,_:isize,action:CombatInput<'_>|{
            assert!(matches!(action,CombatInput::Click(10,10)));
            clicks.set(clicks.get()+1);
            Ok(())
        };
        let tick=|s:&mut Session,label:Option<ActionLabel>|s.combat_frame(1,&frame,&profile,label,
            label.map(|_|(10,10)),false,true,&send);
        let active=Some(ActionLabel::EndTurn);
        tick(&mut s,active);
        tick(&mut s,active);
        tick(&mut s,active);
        assert_eq!(clicks.get(),1);
        s.end_turn_sent_at=Some(Instant::now()-END_TURN_RETRY_PERIOD);
        tick(&mut s,active);
        assert_eq!(clicks.get(),2);
        tick(&mut s,None);
        for _ in 0..3 {tick(&mut s,active);}
        assert_eq!(clicks.get(),2);
    }

    #[test]
    fn calibrated_spell_skips_only_confirmed_grey_at_the_same_size() {
        use eframe::egui::{Color32,ColorImage};
        let mut s=Session::new(1);
        s.engage_armed=true;
        s.invocation_mask=1;
        s.spell_rect=Some((0,0,120,24));
        s.spell_calibration_size=Some([160,48]);
        s.spell_icons=vec!["d08030".repeat(21*21)];
        let grey=ColorImage::new([160,48],Color32::from_rgb(82,75,68));
        let colored=ColorImage::new([160,48],Color32::from_rgb(40,100,230));
        let dark=ColorImage::new([160,48],Color32::BLACK);
        assert_eq!(s.grey_spells(&grey),1);
        for frame in [&colored,&dark,&ColorImage::new([161,48],grey.pixels[0])] {
            assert_eq!(s.grey_spells(frame),0);
        }
        let clicks=std::cell::Cell::new(0);
        let send=|_:&crate::input::Diagnostic,_:isize,action:CombatInput<'_>|{
            assert!(matches!(action,CombatInput::Click(10,10)));
            clicks.set(clicks.get()+1);
            Ok(())
        };
        let profile=crate::shortcuts::Profile::default();
        let tick=|s:&mut Session|s.combat_frame(1,&grey,&profile,Some(ActionLabel::EndTurn),Some((10,10)),false,true,&send);
        tick(&mut s);
        assert_eq!(clicks.get(),0);
        tick(&mut s);
        assert_eq!(clicks.get(),1);
        assert_eq!(s.invocation_attempted,0);
    }

    #[test]
    fn unavailable_spell_passes_once_without_shortcut_and_rearms_on_grey() {
        let mut s=Session::new(1);
        s.engage_armed=true;
        s.invocation_mask=1;
        s.action_ocr.last_probe=Some(Instant::now());
        let profile=crate::shortcuts::Profile::default();
        assert!(profile.end_turn_key().is_empty());
        let active=crate::combat_vision::tests::action_frame(true);
        let grey=crate::combat_vision::tests::grey_action_frame();
        let unclear=eframe::egui::ColorImage::new(active.size,eframe::egui::Color32::from_rgb(150,120,90));
        let sent=std::cell::RefCell::new(Vec::new());
        let send=|_:&crate::input::Diagnostic,_:isize,input:CombatInput<'_>| {
            sent.borrow_mut().push(match input {
                CombatInput::Key(key)=>key.to_owned(),
                CombatInput::Physical(..)=>panic!("souris physique non activée"),
                CombatInput::Click(x,y)=>{
                    assert_eq!((x,y),crate::combat_vision::action_button(&active).unwrap().center());
                    "FIN DE TOUR".into()
                }
            });
            Ok(())
        };
        let tick=|s:&mut Session,frame|{s.farm_frame(1,frame,&profile,true,&send);};
        for _ in 0..2 {tick(&mut s,&active);}
        assert_eq!(*sent.borrow(),[profile.spell_key(0)]);
        s.invocation_pending.as_mut().unwrap().0=Instant::now()-Duration::from_secs(2);
        for _ in 0..3 {tick(&mut s,&active);}
        assert_eq!(*sent.borrow(),[profile.spell_key(0),"FIN DE TOUR"]);
        tick(&mut s,&unclear);
        tick(&mut s,&grey);
        for _ in 0..2 {tick(&mut s,&active);}
        assert_eq!(sent.borrow().len(),2);
        for _ in 0..2 {tick(&mut s,&grey);}
        for _ in 0..2 {tick(&mut s,&active);}
        assert_eq!(*sent.borrow(),[profile.spell_key(0),"FIN DE TOUR",profile.spell_key(0)]);
    }

    #[test]
    fn invocations_skip_missing_blue_target_and_restart_in_next_combat() {
        let mut s=Session::new(1);
        s.engage_armed=true;
        s.invocation_mask=3;
        let profile=crate::shortcuts::Profile::default();
        let (before,_)=crate::combat_vision::tests::invocation_frames();
        let sent=std::cell::RefCell::new(Vec::new());
        let send=|_:&crate::input::Diagnostic,_:isize,input:CombatInput<'_>| {
            match input {CombatInput::Key(key)=>sent.borrow_mut().push(key.to_owned()),
                CombatInput::Physical(..)|CombatInput::Click(..)=>panic!("clic sans case bleue")}
            Ok(())
        };
         let tick=|s:&mut Session,label|s.combat_frame(1,&before,&profile,Some(label),None,false,true,&send);
        assert!(s.observe_combat(true,false,true,false));
        tick(&mut s,ActionLabel::Ready);
        tick(&mut s,ActionLabel::EndTurn);
        assert!(sent.borrow().is_empty());
        tick(&mut s,ActionLabel::EndTurn);
        assert_eq!(*sent.borrow(),[profile.spell_key(0)]);
        s.test_clock=Some(s.invocation_pending.as_ref().unwrap().0+Duration::from_secs(1));
        tick(&mut s,ActionLabel::EndTurn);
        assert!(s.farm_status().contains("aucune case bleue valide"));
        tick(&mut s,ActionLabel::EndTurn);
        assert_eq!(*sent.borrow(),[profile.spell_key(0),profile.spell_key(1)]);
        assert!(!s.observe_combat(false,false,false,true));
        assert!(s.observe_combat(true,false,true,false));
        assert!(s.invocation_pending.is_none());
        tick(&mut s,ActionLabel::EndTurn);
        tick(&mut s,ActionLabel::EndTurn);
        assert_eq!(*sent.borrow(),[profile.spell_key(0),profile.spell_key(1),profile.spell_key(0)]);
    }

    #[test]
    fn invocation_waits_for_blue_and_clicks_before_the_deadline() {
        let mut s=Session::new(1);
        let (before,after)=crate::combat_vision::tests::invocation_frames();
        let calls=std::cell::Cell::new(0);
        let send=|_:&crate::input::Diagnostic,_:isize,action:CombatInput<'_>|{
            assert!(matches!(action,CombatInput::Click(640,360)));
            calls.set(calls.get()+1);
            Ok(())
        };
        s.invocation_pending=Some((Instant::now()-INVOCATION_FIRST_SCAN,0,before.clone()));
        s.resolve_invocation(1,&before,&send);
        assert_eq!(calls.get(),0);
        assert!(s.invocation_pending.is_some());
        s.resolve_invocation(1,&after,&send);
        assert_eq!(calls.get(),1);
        assert!(s.invocation_pending.is_none());
    }

    #[test]
    fn dim_terrain_routes_one_click_only_during_a_pending_spell() {
        let mut s = Session::new(1);
        let (before, after) = crate::combat_vision::tests::dim_grid();
        let profile = crate::shortcuts::Profile::default();
        let sent = std::cell::Cell::new(0);
        let send = |_: &crate::input::Diagnostic, _: isize, event: CombatInput<'_>| {
            assert!(matches!(event, CombatInput::Click(320, 180)));
            sent.set(sent.get() + 1);
            Ok(())
        };
        s.engage_armed = true;
        s.observe_combat(true, false, true, false);
        s.turn_visual_active = true;
        s.invocation_attempted = 1;
        s.invocation_pending = Some((Instant::now() - INVOCATION_FIRST_SCAN, 0, before));
        for _ in 0..2 {
            s.farm_frame(1, &after, &profile, true, &send);
        }
        assert_eq!(sent.get(), 1);
        assert!(s.invocation_pending.is_none());
        assert_eq!(s.ready_attempts, 0);
    }

    #[test]
    fn corner_grid_clicks_once_and_detects_a_persistent_preview() {
        let (before,after)=crate::combat_vision::tests::corner_grid();
        let mut s=Session::new(1);
        s.engage_armed=true;
        s.observe_combat(true,false,true,false);
        s.turn_visual_active=true;
        s.invocation_attempted=1;
        s.invocation_pending=Some((Instant::now()-INVOCATION_FIRST_SCAN,0,before));
        s.test_clock=Some(Instant::now());
        let keys=Default::default();
        let sent=std::cell::Cell::new(0);
        let send=|_:&crate::input::Diagnostic,_:isize,event:CombatInput<'_>| {
            assert!(matches!(event,CombatInput::Click(320,180)));
            sent.set(sent.get()+1);
            Ok(())
        };
        s.farm_frame(1,&after,&keys,true,&send);
        assert_eq!(sent.get(),1);
        s.click_check.as_mut().unwrap().deadline=Instant::now();
        s.farm_frame(1,&after,&keys,true,&send);
        assert_eq!(sent.get(),1);
        assert!(!s.engage_armed);
        assert_eq!(s.ready_attempts,0);
    }

    #[test]
    fn muted_grid_survives_an_animation_without_sending_a_second_key() {
        let mut s = Session::new(1);
        let profile = crate::shortcuts::Profile::default();
        let (before, mut after, free) = crate::combat_vision::tests::blue_only_frames();
        for (old, new) in before.pixels.iter().zip(&mut after.pixels) {
            if old != new {
                *new = eframe::egui::Color32::from_rgb(89, 100, 128);
            }
        }
        assert!(!crate::combat_vision::placement_zone(&after));
        s.observe_combat(true, false, true, false);
        s.engage_armed = true;
        s.invocation_mask = 1;
        let actions = std::cell::Cell::new(0);
        let send = |_: &crate::input::Diagnostic, _: isize, input: CombatInput<'_>| {
            match (actions.get(), input) {
                (0, CombatInput::Key(k)) => assert_eq!(k, profile.spell_key(0)),
                (1, CombatInput::Click(x, y)) => assert!(free.contains(&(x, y))),
                _ => panic!("action parasite"),
            }
            actions.set(actions.get() + 1);
            Ok(())
        };
        for _ in 0..2 {
            s.combat_frame(
                1,
                &before,
                &profile,
                Some(ActionLabel::EndTurn),
                None,
                false,
                true,
                &send,
            );
        }
        s.farm_frame(1, &before, &profile, true, &send);
        assert_eq!(actions.get(), 1);
        s.invocation_pending.as_mut().unwrap().0 = Instant::now() - INVOCATION_FIRST_SCAN;
        s.farm_frame(1, &after, &profile, true, &send);
        assert_eq!(actions.get(), 2);
        assert!(s.invocation_pending.is_none());
    }

    #[test]
    fn physical_mode_is_explicit_and_does_not_follow_another_window() {
        let mut s = Session::new(1);
        s.bind(Some(1));
        assert!(matches!(
            s.combat_click(5, 6, [80, 90]),
            CombatInput::Click(5, 6)
        ));
        s.physical_combat = true;
        assert!(matches!(
            s.combat_click(5, 6, [80, 90]),
            CombatInput::Physical(5, 6, [80, 90])
        ));
        s.bind(Some(2));
        assert!(!s.physical_combat);
    }

    #[test]
    fn unchanged_grid_disarms_without_a_second_click_or_end_turn() {
        let mut s = Session::new(1);
        let (before, after) = crate::combat_vision::tests::invocation_frames();
        s.engage_armed = true;
        s.physical_combat = true;
        s.invocation_pending = Some((Instant::now() - INVOCATION_FIRST_SCAN, 0, before));
        s.resolve_invocation(1, &after, &|_, _, event| {
            assert!(matches!(event, CombatInput::Physical(640, 360, size) if size == after.size));
            Ok(())
        });
        assert!(s.check_click(&after));
        assert!(s.engage_armed);
        s.click_check.as_mut().unwrap().deadline = Instant::now();
        s.combat_frame(
            1,
            &after,
            &Default::default(),
            Some(ActionLabel::EndTurn),
            None,
            false,
            true,
            &|_, _, _| panic!("action sur une grille inchangée"),
        );
        assert!(!s.engage_armed && s.click_check.is_none());
        assert!(s.click_status.contains("non confirmé"));
    }

    #[test]
    fn disappeared_grid_is_not_reported_as_a_summon() {
        let mut s = Session::new(1);
        let (before, _) = crate::combat_vision::tests::invocation_frames();
        s.engage_armed = true;
        s.click_check = Some(ClickCheck {
            slot:0, point: (640, 360),
            size: before.size,
            deadline: Instant::now(),
        });
        assert!(!s.check_click(&before));
        assert!(s.engage_armed && s.click_check.is_none());
        assert!(s.click_status.contains("non vérifiée"));
    }

    #[test]
    fn rejected_click_never_leaves_an_armed_session() {
        let mut s = Session::new(1);
        let (before, after) = crate::combat_vision::tests::invocation_frames();
        s.engage_armed = true;
        s.invocation_pending = Some((Instant::now() - INVOCATION_FIRST_SCAN, 0, before));
        s.invocation_attempted = 3;
        s.resolve_invocation(1, &after, &|_, _, _| Err("Fenêtre masquée".into()));
        assert_eq!(s.invocation_attempted, 2);
        assert!(!s.engage_armed && s.click_check.is_none());
        assert!(s.click_status.contains("Fenêtre masquée"));
    }

    #[test]
    fn pause_clears_delayed_click_verification() {
        let mut s = Session::new(1);
        s.click_check = Some(ClickCheck {
            slot:0, point: (12, 18),
            size: [320, 240],
            deadline: Instant::now(),
        });
        s.pause();
        assert!(s.click_check.is_none());
        assert!(!s.engage_armed);
    }

    #[test]
    fn stale_or_resized_invocation_never_clicks() {
        let (before, after) = crate::combat_vision::tests::invocation_frames();
        let mut s = Session::new(1);
        for (age, frame) in [
            (Duration::from_secs(3), after),
            (INVOCATION_FIRST_SCAN, eframe::egui::ColorImage::default()),
        ] {
            s.invocation_pending = Some((Instant::now() - age, 0, before.clone()));
            s.resolve_invocation(1, &frame, &|_, _, _| {
                panic!("clic sur une référence invalide")
            });
            assert!(s.invocation_pending.is_none());
            assert_eq!(s.invocation_no_target, Some(0));
        }
    }

    #[test]
    fn combat_panel_renders_without_a_bound_window() {
        use eframe::egui;
        let mut s = Session::new(1);
        let ctx = egui::Context::default();
        let output = ctx.run(Default::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| s.combat_ui(ui, &Default::default()));
        });
        assert!(!output.shapes.is_empty());
        assert!(!s.running() && !s.engage_armed);
    }

    #[test]
    fn grey_button_cancels_pending_spell_even_during_animation() {
        let mut s = Session::new(1);
        let grey = crate::combat_vision::tests::grey_action_frame();
        s.observe_combat(true, false, true, false);
        s.engage_armed = true;
        s.turn_visual_active = true;
        s.invocation_pending = Some((Instant::now(), 0, grey.clone()));
        s.farm_frame(1, &grey, &Default::default(), true, &|_, _, _| {
            panic!("tour inactif")
        });
        assert!(s.invocation_pending.is_none());
        assert!(!s.turn_visual_active);
    }

    #[test]
    fn sampled_tint_is_shared_by_the_preview_and_the_pending_click() {
        let mut s = Session::new(1);
        let ctx = eframe::egui::Context::default();
        let (before, mut after) = crate::combat_vision::tests::dim_grid();
        let tint = eframe::egui::Color32::from_rgb(12, 82, 110);
        for (old, new) in before.pixels.iter().zip(&mut after.pixels) {
            if old != new {
                *new = tint;
            }
        }
        s.diagnostic_before = Some(before.clone());
        s.inspect_grid(&ctx, after.clone());
        assert_eq!(s.summon_preview.as_ref().unwrap().target, None);
        s.detector = s.detector.sampled(tint).unwrap();
        s.refresh_preview(&ctx);
        let preview = s.summon_preview.as_ref().unwrap();
        assert_eq!(preview.target, Some((320, 180)));
        assert!(preview.mask.is_some());
        let _ = ctx.run(Default::default(), |ctx| s.snapshot_ui(ctx));
        s.invocation_pending = Some((Instant::now() - INVOCATION_FIRST_SCAN, 0, before));
        s.resolve_invocation(1, &after, &|_, _, event| {
            assert!(matches!(event, CombatInput::Click(320, 180)));
            Ok(())
        });
        assert_eq!(s.click_check.unwrap().point, (320, 180));
        s.bind(Some(2));
        assert_eq!(s.detector, Detector::default());
        assert!(s.summon_preview.is_none());
    }

    #[test]
    fn diagnostic_uses_live_target_and_consumes_reference() {
        let mut s = Session::new(1);
        let ctx = eframe::egui::Context::default();
        let (before, after) = crate::combat_vision::tests::invocation_frames();
        s.diagnostic_before = Some(before);
        s.inspect_grid(&ctx, after.clone());
        assert_eq!(s.summon_preview.as_ref().unwrap().target, Some((640, 360)));
        assert!(s.diagnostic_before.is_none());
        s.inspect_grid(&ctx, after);
        assert!(s.summon_preview.as_ref().unwrap().target.is_none());
    }

    #[test]
    fn pending_invocation_can_finish_on_blue_grid_without_button_or_f1() {
        let mut s=Session::new(1);
        s.engage_armed=true;
        s.invocation_mask=3;
        let profile=crate::shortcuts::Profile::default();
        let (before,after,free)=crate::combat_vision::tests::blue_only_frames();
        let sent=std::cell::Cell::new(0);
        let send=|_:&crate::input::Diagnostic,_:isize,input:CombatInput<'_>| {
            match (sent.get(),input) {
                (0,CombatInput::Key(key))=>assert_eq!(key,profile.spell_key(0)),
                (1,CombatInput::Click(x,y))=>assert!(free.contains(&(x,y))),
                _=>panic!("action inattendue sur le quadrillage d’invocation"),
            }
            sent.set(sent.get()+1);
            Ok(())
        };
        assert!(s.observe_combat(true,false,true,false));
        for _ in 0..2 {
             s.combat_frame(1,&before,&profile,Some(ActionLabel::EndTurn),None,false,true,&send);
        }
        assert_eq!(sent.get(),1);
        s.test_clock=Some(s.invocation_pending.as_ref().unwrap().0+Duration::from_secs(1));
        for _ in 0..3 {
            s.farm_frame(1,&after,&profile,true,&send);
        }
        assert_eq!(sent.get(),2);
        assert!(s.invocation_pending.is_none() && s.invocation_wait.is_some());
        assert_eq!(s.ready_attempts,0);
    }

    #[test]
    fn visible_ready_clicks_first_and_retries_without_keyboard() {
        let mut s=Session::new(1);
        s.engage_armed=true;
        let profile=crate::shortcuts::Profile::default();
        let frame=crate::combat_vision::tests::action_frame(false);
        let center=crate::combat_vision::action_button(&frame).unwrap().center();
        let calls=std::cell::Cell::new(0);
        let tick=|s:&mut Session|s.farm_frame(1,&frame,&profile,true,&|_,_,input| {
            match (calls.get(),input) {
                (0..=2,CombatInput::Click(x,y))=>assert_eq!((x,y),center),
                _=>panic!("envoi inattendu pendant le placement"),
            }
            calls.set(calls.get()+1);
            Ok(())
        });
        let start=Instant::now();
        s.test_clock=Some(start);
        tick(&mut s);
        assert_eq!(calls.get(),0);
        tick(&mut s);
        tick(&mut s);
        assert_eq!(calls.get(),1);
        for n in 1..=4 {
            s.test_clock=Some(start+READY_RETRY_PERIOD*n);
            tick(&mut s);
            assert_eq!(calls.get(),(n+1).min(3));
        }
    }

    #[test]
    fn ready_requires_stable_center_and_never_toggles_back_with_f1() {
        let mut s=Session::new(1);
        s.engage_armed=true;
        s.physical_combat=true;
        let img=crate::combat_vision::tests::action_frame(false);
        let keys=Default::default();
        let count=std::cell::Cell::new(0);
        let send=|_:&crate::input::Diagnostic,_:isize,action:CombatInput<'_>|{
            assert!(matches!(action, CombatInput::Physical(112,64,[320,720])));
            count.set(count.get()+1);
            Ok(())
        };
        s.ready_attempts=3;
        for x in [80,112,112] {
            s.combat_frame(1,&img,&keys,Some(ActionLabel::Ready),Some((x,64)),false,true,&send);
        }
        assert_eq!(count.get(),1);
        s.test_clock=Some(Instant::now()+Duration::from_secs(2));
        for _ in 0..4 {
            s.combat_frame(1,&img,&keys,None,None,true,true,&send);
        }
        assert_eq!(count.get(),1);
        for label in [ActionLabel::EndTurn,ActionLabel::Ready] {
            for _ in 0..2 {
                s.combat_frame(1,&img,&keys,Some(label),Some((112,64)),false,true,&send);
            }
        }
        assert_eq!(count.get(),1);
    }

    #[test]
    fn tall_client_placement_sends_f1_on_second_frame_and_caps_retries() {
        let mut s=Session::new(1);
        s.engage_armed=true;
        s.map_loading=true;
        let start=Instant::now();
        s.test_clock=Some(start);
        let profile=crate::shortcuts::Profile::default();
        let frame=crate::combat_vision::tests::placement_frame([1464,1166]);
        assert!(crate::combat_vision::action_button(&frame).is_none());
        let sent=std::cell::Cell::new(0);
        let tick=|s:&mut Session|s.farm_frame(1,&frame,&profile,true,&|_,_,input| {
            assert!(matches!(input,CombatInput::Key("F1")));
            sent.set(sent.get()+1);
            if sent.get()==1 {Err("F1 refusé".into())} else {Ok(())}
        });
        tick(&mut s);
        assert_eq!(sent.get(),0);
        tick(&mut s);
        assert_eq!(sent.get(),1);
        assert_eq!(s.ready_retry_at,Some(start+READY_RETRY_PERIOD));
        s.test_clock=Some(start+READY_RETRY_PERIOD-Duration::from_millis(1));
        tick(&mut s);
        assert_eq!(sent.get(),1);
        for n in 2..=4 {
            s.test_clock=Some(start+READY_RETRY_PERIOD*(n-1));
            tick(&mut s);
            assert_eq!(sent.get(),n.min(3));
        }
        assert!(s.farm_status().contains("trois tentatives"));
    }

    #[test]
    fn engagement_tries_only_distinct_stable_groups_then_stops() {
        let mut s=Session::new(1);
        s.engage_armed=true;
        let pt=|x|MonsterPoint{x,y:300,size:[1000,720]};
        let start=Instant::now();
        let sent=std::cell::RefCell::new(Vec::new());
        let send=|_:&crate::input::Diagnostic,_:isize,input:CombatInput<'_>| {
            let CombatInput::Click(x,_) = input else {panic!("une touche a été envoyée");};
            sent.borrow_mut().push(x);
            Ok(())
        };
        s.try_engagement(1,vec![pt(500)],start,&send);
        assert!(sent.borrow().is_empty());
        s.try_engagement(1,vec![pt(501),pt(680)],start,&send);
        assert_eq!(*sent.borrow(),[501]);
        let later=start+ENGAGEMENT_TIMEOUT;
        s.try_engagement(1,vec![pt(500),pt(681)],later-Duration::from_millis(1),&send);
        assert_eq!(*sent.borrow(),[501]);
        s.try_engagement(1,vec![pt(500),pt(680)],later,&send);
        assert_eq!(*sent.borrow(),[501,680]);
        let deadline=later+ENGAGEMENT_TIMEOUT;
        s.try_engagement(1,vec![pt(500),pt(680),pt(800)],deadline,&send);
        assert!(!s.engage_armed);
        assert_eq!(*sent.borrow(),[501,680]);
    }

    #[test]
    fn vm_engagement_uses_frame_size_and_retries_another_cluster_first() {
        let mut s=Session::new(1);
        s.physical_combat=true;
        s.engage_armed=true;
        let size=[1280,720];
        let targets=||[400,442,930].map(|x|MonsterPoint{x,y:310,size}).to_vec();
        let now=Instant::now();
        let sent=std::cell::RefCell::new(Vec::new());
        let send=|_:&crate::input::Diagnostic,_:isize,event:CombatInput<'_>|{
            let CombatInput::Physical(x,310,frame)=event else {panic!("mode physique ignoré")};
            assert_eq!(frame,size);
            sent.borrow_mut().push(x);
            Ok(())
        };
        s.try_engagement(1,targets(),now,&send);
        assert!(sent.borrow().is_empty());
        s.try_engagement(1,targets(),now,&send);
        s.try_engagement(1,targets(),now+ENGAGEMENT_TIMEOUT,&send);
        assert_eq!(*sent.borrow(),[400,930]);
    }

    #[test]
    fn vm_engagement_drops_stale_candidates_without_focus() {
        let mut s=Session::new(1);
        s.physical_combat=true;
        s.engage_armed=true;
        s.engagement_seen.push(MonsterPoint{x:400,y:310,size:[1280,720]});
        s.engagement_frame(0,&Default::default(),&|_,_,_|panic!("clic hors focus"));
        assert!(s.engagement_seen.is_empty());
        assert!(s.engagement_tried.is_empty());
        assert!(s.engage_armed);
    }

    #[test]
    fn expired_manual_click_is_not_replayed_when_focus_returns(){
        let mut s=Session::new(1);
        s.toggle_monsters();
        s.monster_click=Some(Instant::now()-Duration::from_secs(1));
        s.engagement_frame(1,&Default::default(),&|_,_,_|panic!("clic périmé"));
        assert!(s.monster_click.is_none());
        assert!(s.farm_status().contains("expiré"));
    }

    #[test]
    fn engagement_resets_after_confirmation_and_ignores_invalid_frames() {
        let mut s=Session::new(1);
        s.engage_armed=true;
        let point=MonsterPoint{x:500,y:300,size:[1000,720]};
        let now=Instant::now();
        let calls=std::cell::Cell::new(0);
        let send=|_:&crate::input::Diagnostic,_:isize,_:CombatInput<'_>|{calls.set(calls.get()+1);Ok(())};
        s.try_engagement(1,vec![point],now,&send);
        s.farm_frame_unavailable();
        s.try_engagement(1,vec![point],now,&send);
        assert_eq!(calls.get(),0);
        s.try_engagement(1,vec![point],now,&send);
        assert_eq!(calls.get(),1);
        assert!(s.observe_combat(true,false,true,false));
        assert!(s.engage_at.is_none() && s.engagement_tried.is_empty());
        assert!(!s.observe_combat(false,false,false,true));
        s.try_engagement(1,vec![point],now,&send);
        assert_eq!(calls.get(),1);
        s.try_engagement(1,vec![point],now,&send);
        assert_eq!(calls.get(),2);
    }

    #[test]
    fn group_request_requires_clear_map_even_without_combat_lock() {
        use eframe::egui::{Color32,ColorImage};
        let mut s=Session::new(1);
        s.target=Some(1);
        let profile=crate::shortcuts::Profile::default();
        let grey=crate::combat_vision::tests::grey_action_frame();
        let clear=ColorImage::new(grey.size,Color32::from_rgb(150,120,90));
        let run=|s:&mut Session,frame:ColorImage|s.decision_tick(true,false,DecisionCommand::ConfirmEnd,
            &profile,|_|Ok(frame),|_,_,_|panic!("action de combat inattendue"));
        run(&mut s, clear);
        assert!(s.decision_clear_map);
        run(&mut s, grey);
        assert!(matches!(s.decision_capture,Some(Ok(()))));
        assert!(!s.decision_clear_map && !s.in_combat);
    }

    #[test]
    fn group_request_does_not_repeat_after_refusal_or_interruption() {
        let mut s=Session::new(1);
        s.target=Some(1);
        s.farm_requested=true;
        s.start_groups_capture(None,|_,_|Err("Z refusé".into()));
        assert_eq!(s.farm_status(),"Z refusé");
        let never_press=|_:&mut crate::input::Diagnostic,_|panic!("Z renvoyé sans nouvelle demande");
        s.start_groups_capture(None,never_press);
        s.farm_requested=true;
        s.start_groups_capture(None,|_,_|Ok(()));
        s.start_groups_capture(None,never_press);
        s.start_groups_capture(Some("Pause"),never_press);
        assert!(s.farm_since.is_none() && !s.farm_requested);
        s.start_groups_capture(None,never_press);
    }
}
