use crate::{vision, overlay};
use std::time::{Duration, Instant};

struct Sample { panel:Option<vision::PanelRect>, latency: f64, fps: f64, status: String, changed: Option<Instant> }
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
                let mut panel=None;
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
                if let Ok(mut slot) = output.lock() { *slot = Some(Sample { panel, latency, fps, status, changed }); }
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
    pub level: Option<u32>,
    pub xp: Option<u64>,
    pub hp: Option<u32>,
    pub max_hp: Option<u32>,
    pub ap: Option<u32>,
    pub mp: Option<u32>,
}
pub struct Session {
    panel:Option<vision::PanelRect>,
    pub panel_test:bool,
    panel_open_pending:bool,
    pub panel_message:String,
    focus_paused: bool,
    elapsed: Duration,
    started: Option<Instant>,
    pub input: crate::input::Diagnostic,
    pub id: u64,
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
        Self { panel:None, panel_test:false,panel_open_pending:false,panel_message:String::new(), focus_paused:false, input:Default::default(), elapsed:Duration::ZERO, started:None, id, target:None, character:Character::default(), worker:None, outline:Default::default(), status:"Sélectionnez une fenêtre".into(), latency:None, fps:0.0, changed:None }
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
        if let Some(h)=self.target { if !self.running() { self.worker=Some(Worker::start(h,self.panel_test)); self.started=Some(Instant::now()); self.status="Observation".into(); } }
    }
    pub fn pause(&mut self) { self.panel=None; self.focus_paused=false; self.input.cancel(); if let Some(start)=self.started.take() {self.elapsed+=start.elapsed();} self.worker=None; self.fps=0.0; self.status="En pause".into(); }
    pub fn stop(&mut self) { self.panel_test=false;self.panel_open_pending=false; self.panel=None; self.focus_paused=false; self.input.cancel(); self.started=None; self.elapsed=Duration::ZERO; self.worker=None; self.fps=0.0; self.latency=None; self.changed=None; self.status="Arrêté".into(); }
    pub fn toggle_panel_test(&mut self){
        if self.panel_test {self.panel_test=false;self.panel_open_pending=false;self.panel=None;self.panel_message="Test arrêté".into();}
        else if self.target.is_some(){self.panel_test=true;self.panel_open_pending=true;self.panel_message="Activez le jeu (panneau C fermé avant le test)".into();}
        if let Some(h)=self.target {if self.running(){self.worker=Some(Worker::start(h,self.panel_test));}}
    }
    pub fn tick(&mut self, selected:bool) {
        self.input.tick(self.target,selected);

        if let Some(command)=self.outline.command() {
            if selected && self.target.is_some() { match command {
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
        if selected && !inactive && self.panel_test {
            if let Some(h)=self.target {
                if self.panel_open_pending {
                    self.panel_open_pending=false;
                    self.panel_message=match self.input.open_character(h){Ok(())=>"C envoyé ; recherche du panneau".into(),Err(e)=>format!("{e} ; ouvrez C manuellement")};
                }
                if !self.running(){self.start();}
            }
        }
        let state=if self.running() {overlay::State::Running} else if self.status=="En pause" {overlay::State::Paused} else {overlay::State::Stopped};
        let seconds=(self.elapsed+self.started.map(|t|t.elapsed()).unwrap_or_default()).as_secs();
        if let Some(worker)=&self.worker {
            if let Ok(mut slot)=worker.latest.try_lock() {
                if let Some(s)=slot.take() { self.panel=s.panel;if self.panel_test {if let Some((x,y,w,h))=s.panel {self.panel_message=format!("Panneau détecté : {x},{y} | {w} × {h}");}else if !self.panel_open_pending {self.panel_message="Aucun candidat visuel détecté".into();}} self.latency=Some(s.latency); self.fps=s.fps; self.status=s.status; self.changed=s.changed; }
            }
        }
        self.outline.update(if selected {self.target} else {None},state,seconds,self.input.notice().as_deref(),self.input.marker(),self.input.keyboard_panel().or(if inactive {Some(3)}else{None}),if self.panel_test && self.running() && !inactive {self.panel}else{None});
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
