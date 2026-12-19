use eframe::egui;
use std::time::{Duration, Instant};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Method { Post, Send, Physical }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Action { Left, Right, Double }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Mode { Background }
pub struct Diagnostic {
    keyboard_prompt:bool,
    keyboard_confirm:Option<(isize,isize)>,
    keyboard_valid:Option<(isize,isize)>,
    groups_held:Option<(isize,isize)>,
    uia_name:String,
    uia_job:Option<std::sync::mpsc::Receiver<String>>,
    key_pending:Option<(Instant,isize,Method,bool,i32,i32)>,
    mode:Mode, method: Method, action: Action, x:i32, y:i32, vm:bool,
    pending:Option<(Instant,isize,Method,Action,i32,i32,Mode)>,
    log:Vec<String>,
    notice:Option<(Instant,String)>,
    armed:bool, key_down:bool,
}
impl Default for Diagnostic {
    fn default()->Self { Self {keyboard_prompt:false,keyboard_confirm:None,keyboard_valid:None,groups_held:None,uia_name:"Inventaire".into(),uia_job:None,key_pending:None,mode:Mode::Background,method:Method::Send,action:Action::Left,x:0,y:0,vm:false,pending:None,log:Vec::new(),notice:None,armed:false,key_down:false} }
}
impl Diagnostic {
    pub fn reset_target(&mut self, bound:bool) {
        // Preserve an already-running UIA job so it still blocks another invocation.
        self.cancel();
        self.keyboard_valid=None;self.notice=None;self.x=0;self.y=0;
        self.keyboard_prompt=bound;
    }
    pub fn cancel(&mut self) { self.keyboard_prompt=false; let waiting=self.keyboard_confirm.take().is_some(); self.armed=false; if waiting | self.pending.take().is_some() | self.key_pending.take().is_some() {self.log.push("Test annulé".into());self.notice=Some((Instant::now()+Duration::from_secs(4),"TEST ANNULE".into()));} }
    // The keyboard test is a diagnostic only: the automation never waits for it
    // (Romain, 16h51). A send that cannot reach the game reports its error in the
    // banner, and every send path still checks the recipient itself.
    pub fn keyboard_ready(&self,_h:isize)->bool {true}
    pub fn emergency_pressed(&self)->bool {emergency()}
    pub fn keyboard_panel(&self)->Option<u8>{if self.keyboard_confirm.is_some(){Some(2)}else if self.keyboard_prompt {Some(if self.key_pending.is_some(){1}else{0})}else{None}}
    fn start_keyboard_test(&mut self, now: Instant, h: isize, method: Method, character: bool) {
        self.armed = false;
        self.keyboard_valid = None;
        self.keyboard_prompt = method == Method::Post && !character;
        self.key_pending = Some((now + Duration::from_secs(3), h, method, character, self.x, self.y));
    }

    // True while the keyboard test owns this tick, including the tick that sends it.
    fn tick_keyboard_test(
        &mut self,
        now: Instant,
        target: Option<isize>,
        send: impl FnOnce(isize, Method, bool, i32, i32) -> Result<(String, isize), String>,
    ) -> bool {
        let Some((at, h, method, character, x, y)) = self.key_pending else { return false; };
        if target != Some(h) {
            self.cancel();
        } else if now >= at {
            self.key_pending = None;
            let result = send(h, method, character, x, y);
            if let Ok((_, recipient)) = &result {
                if method == Method::Post && !character {
                    self.keyboard_valid = Some((h, *recipient));
                    self.keyboard_confirm = None;
                    self.keyboard_prompt = false;
                    self.log.push("Clavier validé automatiquement".into());
                }
            }
            self.notice = Some((Instant::now() + Duration::from_secs(5), if result.is_ok() {
                "TOUCHE I EMISE".into()
            } else {
                "CLAVIER REFUSE - voir journal".into()
            }));
            self.log.push(result.map(|(line, _)| line).unwrap_or_else(|e| e));
            if self.log.len() > 100 { self.log.drain(..self.log.len() - 100); }
        }
        true
    }

    pub fn keyboard_action(&mut self,target:Option<isize>,yes:bool){
        if !yes {if self.keyboard_confirm.take().is_some(){self.keyboard_prompt=true;}else{self.cancel();} self.notice=None;return;}
        if let Some((h,w))=self.keyboard_confirm.take(){if target==Some(h){match close_inventory(h,w){Ok(())=>{self.keyboard_valid=Some((h,w));self.keyboard_prompt=false;self.notice=None;self.log.push("Clavier validé ; fermeture I envoyée".into());},Err(e)=>{self.log.push(e);self.keyboard_prompt=true;}}}return;}
        if self.key_pending.is_none() && self.pending.is_none() && self.uia_job.is_none(){if let Some(h)=target {if window_usable(h){self.start_keyboard_test(Instant::now(),h,Method::Post,false);}else{self.log.push("Fenêtre indisponible pour le test I".into());}}}
    }
    pub fn notice(&self)->Option<String> {
        if self.keyboard_confirm.is_some() {return None;}
        if let Some((at,_,_,_,_,_))=self.key_pending {return Some(format!("TEST CLAVIER I dans {} s | F8",at.saturating_duration_since(Instant::now()).as_secs()+1));}
        if let Some((at,_,m,_,x,y,_))=self.pending {return Some(format!("TEST {:?} dans {} s | {},{} | F8",m,at.saturating_duration_since(Instant::now()).as_secs()+1,x,y));}
        self.notice.as_ref().filter(|(at,_)|*at>Instant::now()).map(|(_,s)|s.clone())
    }
    pub fn marker(&self)->Option<(i32,i32)> {self.pending.map(|(_,_,_,_,x,y,_)|(x,y))}
    pub fn tick(&mut self,target:Option<isize>,selected:bool) {
        if let Some(job)=&self.uia_job {match job.try_recv(){Ok(line)=>{self.log.push(line);self.uia_job=None;},Err(std::sync::mpsc::TryRecvError::Disconnected)=>{self.log.push("UIA : worker interrompu".into());self.uia_job=None;},_=>{}}}
        if self.keyboard_valid.is_some_and(|(h,_)|target!=Some(h)||!window_usable(h)){self.keyboard_valid=None;self.log.push("Clavier : validation expirée".into());}
        if self.keyboard_confirm.is_some_and(|(h,_)|target!=Some(h)||!window_usable(h)){self.keyboard_confirm=None;}
        let down=test_key(); let pressed=down && !self.key_down; self.key_down=down;
        if !selected || emergency() {self.armed=false;self.cancel();return;}
        if self.tick_keyboard_test(Instant::now(),target,inventory_key) {return;}
        if pressed && self.armed && self.pending.is_none() && (self.method!=Method::Physical || self.vm) {
            self.armed=false;
            if let Some(h)=target {if let Some((x,y))=cursor_target(h) {self.x=x;self.y=y;self.pending=Some((Instant::now()+Duration::from_secs(3),h,self.method,self.action,x,y,self.mode));} else {self.log.push("Curseur hors de la cible active".into());}}
        }
        if let Some((at,h,m,a,x,y,mode))=self.pending {
            if target!=Some(h) {self.cancel();return;}
            if Instant::now()>=at {
                self.pending=None;
                let start=Instant::now();
                let result=execute_mode(h,m,a,x,y,mode);
                self.notice=Some((Instant::now()+Duration::from_secs(5),if result.is_ok() {"TEST EMIS - reaction a verifier".into()} else {"TEST REFUSE - voir journal".into()}));
                self.log.push(format!("{:?} {:?} ({x},{y}) : {} ({:.1} ms)",m,a,result.unwrap_or_else(|e|e),start.elapsed().as_secs_f64()*1000.0));
                if self.log.len()>100 {self.log.remove(0);}
            }
        }
    }
    pub fn ui(&mut self,ui:&mut egui::Ui,target:Option<isize>) {
        let accent=egui::Color32::from_rgb(72,217,176);
        let amber=egui::Color32::from_rgb(245,190,90);
        let panel=egui::Color32::from_rgb(23,31,43);
        let stroke=egui::Stroke::new(1.0_f32,egui::Color32::from_rgb(48,61,76));
        let frame=||egui::Frame::none().fill(panel).stroke(stroke).rounding(8.0).inner_margin(egui::Margin::same(14.0));
        self.mode=Mode::Background;
        if target.is_none() {self.cancel();}
        let busy=self.pending.is_some() || self.key_pending.is_some() || self.uia_job.is_some() || self.keyboard_confirm.is_some();
        let enabled=target.is_some() && !busy;
        egui::ScrollArea::vertical().id_salt("input_diagnostic").show(ui,|ui|{
            frame().show(ui,|ui|{
                ui.set_width(ui.available_width());
                ui.horizontal_wrapped(|ui|{
                    ui.label(egui::RichText::new("ARRIÈRE-PLAN STRICT").strong().color(accent));
                    ui.separator();
                    ui.label(egui::RichText::new(if target.is_some() {"Cible sélectionnée"}else{"Aucune fenêtre sélectionnée"}).color(if target.is_some(){accent}else{amber}));
                });
                ui.small("Aucun déplacement du curseur physique. Aucun changement de focus.");
                if let Some(h)=target {ui.monospace(format!("HWND : {:#x}",h as usize));}
            });
            ui.add_space(10.0);
            frame().show(ui,|ui|{
                ui.set_width(ui.available_width());
                ui.heading("01  Configuration");
                ui.add_space(6.0);
                ui.add_enabled_ui(!busy,|ui|{
                    ui.label("Méthode de transmission");
                    ui.horizontal_wrapped(|ui|{
                        ui.selectable_value(&mut self.method,Method::Send,"SendMessage · recommandé");
                        ui.selectable_value(&mut self.method,Method::Post,"PostMessage");
                    });
                    ui.add_space(8.0);
                    ui.label("Type de clic");
                    ui.horizontal_wrapped(|ui|{
                        ui.selectable_value(&mut self.action,Action::Left,"Gauche");
                        ui.selectable_value(&mut self.action,Action::Right,"Droit");
                        ui.selectable_value(&mut self.action,Action::Double,"Double");
                    });
                    ui.add_space(8.0);
                    ui.horizontal_wrapped(|ui|{
                        ui.label("X client");
                        ui.add(egui::DragValue::new(&mut self.x).range(0..=32767));
                        ui.label("Y client");
                        ui.add(egui::DragValue::new(&mut self.y).range(0..=32767));
                    });
                });
            });
            ui.add_space(10.0);
            frame().show(ui,|ui|{
                ui.set_width(ui.available_width());
                ui.heading("02  Ciblage et exécution");
                ui.add_space(6.0);
                if let Some((at,..))=self.pending {
                    let remaining=at.saturating_duration_since(Instant::now()).as_secs_f32();
                    ui.add(egui::ProgressBar::new((1.0-remaining/3.0).clamp(0.0,1.0)).fill(amber).text(format!("Clic dans {remaining:.1} s")));
                } else if self.armed {
                    ui.label(egui::RichText::new("ARMÉ — visez dans le jeu puis appuyez sur ² ou F9").strong().color(amber));
                } else {
                    ui.label(if target.is_some() {"Prêt pour un test unique"}else{"Sélectionnez une fenêtre dans la session."});
                }
                ui.add_space(8.0);
                ui.horizontal_wrapped(|ui|{
                    let arm=egui::Button::new(if self.armed {"Désarmer"}else{"Armer le ciblage"}).min_size(egui::vec2(150.0,36.0));
                    if ui.add_enabled(enabled,arm).clicked(){self.armed=!self.armed;}
                    let test=egui::Button::new("Tester dans 3 s").min_size(egui::vec2(140.0,36.0));
                    if ui.add_enabled(enabled,test).clicked(){
                        self.armed=false;
                        if let Some(h)=target {self.pending=Some((Instant::now()+Duration::from_secs(3),h,self.method,self.action,self.x,self.y,self.mode));}
                    }
                    if ui.add_enabled(busy || self.armed,egui::Button::new("Annuler").min_size(egui::vec2(90.0,36.0))).clicked(){self.cancel();}
                });
                ui.small("² / F9 : capturer le point   |   F8 : annuler   |   Délai : 3 secondes");
                if let Some(notice)=self.notice(){ui.label(notice);}
            });
            ui.add_space(10.0);
            frame().show(ui,|ui|{
                ui.set_width(ui.available_width());
                ui.heading("03  Tests clavier");
                ui.small("Fermez l’inventaire avant le test. Un envoi I / PostMessage réussi valide le clavier ; vérifiez la réaction du jeu.");
                ui.label(egui::RichText::new(if self.keyboard_valid.is_some() {"Clavier validé"}else{"Clavier non validé"}).color(if self.keyboard_valid.is_some(){accent}else{amber}));
                if let Some((h,w))=self.keyboard_confirm {
                    ui.label("L'inventaire est-il ouvert ?");
                    ui.horizontal_wrapped(|ui|{
                        if ui.button("OK — fermer et valider").clicked(){
                            self.keyboard_confirm=None;
                            self.keyboard_prompt=false;
                            self.notice=None;
                            match close_inventory(h,w) {
                                Ok(())=>{self.keyboard_valid=Some((h,w));self.log.push("Clavier validé par utilisateur ; fermeture I envoyée, réaction à vérifier".into());},
                                Err(e)=>{self.keyboard_valid=None;self.log.push(e);}
                            }
                        }
                        if ui.button("Non").clicked(){self.keyboard_prompt=false;self.notice=None;self.keyboard_confirm=None;self.keyboard_valid=None;self.log.push("Clavier : test non validé".into());}
                    });
                }
                ui.horizontal_wrapped(|ui|{
                    for (label,m,character) in [("I / PostMessage",Method::Post,false),("I / SendMessage",Method::Send,false),("i / WM_CHAR",Method::Send,true)] {
                        if ui.add_enabled(enabled && self.key_pending.is_none(),egui::Button::new(label)).clicked(){
                            if let Some(h)=target {self.start_keyboard_test(Instant::now(),h,m,character);}
                        }
                    }
                });
                if let Some((at,..))=self.key_pending {ui.label(format!("Clavier dans {:.1} s",at.saturating_duration_since(Instant::now()).as_secs_f32()));}
            });
            ui.add_space(10.0);
            frame().show(ui,|ui|{
                ui.set_width(ui.available_width());
                ui.heading("04  Accessibilité Windows (UIA)");
                ui.small("Exploration en lecture seule ou invocation explicite d'un élément nommé. Aucun focus demandé.");
                ui.text_edit_singleline(&mut self.uia_name);
                ui.horizontal_wrapped(|ui|{
                    for (label,invoke) in [("Explorer les éléments",false),("Invoquer le nom exact",true)] {
                        if ui.add_enabled(enabled && self.uia_job.is_none() && (!invoke || !self.uia_name.trim().is_empty()),egui::Button::new(label)).clicked(){
                            self.armed=false;
                            if let Some(h)=target {self.uia_job=Some(start_uia(h,self.uia_name.clone(),invoke));}
                        }
                    }
                });
                if self.uia_job.is_some(){ui.spinner();ui.label("UIA en cours — invocation déjà lancée non annulable.");}
            });
            ui.add_space(10.0);
            frame().show(ui,|ui|{
                ui.set_width(ui.available_width());
                ui.horizontal_wrapped(|ui|{
                    ui.heading("05  Journal");
                    ui.label(format!("{} événements",self.log.len()));
                    if ui.add_enabled(!self.log.is_empty(),egui::Button::new("Effacer")).clicked(){self.log.clear();}
                    if ui.add_enabled(!self.log.is_empty(),egui::Button::new("Copier")).clicked(){ui.ctx().copy_text(self.log.join("\n"));}
                });
                ui.small("Retour API uniquement : la réaction du jeu reste à vérifier.");
                ui.separator();
                if self.log.is_empty(){ui.label("Aucun test enregistré.");}
                egui::ScrollArea::vertical().id_salt("input_log").max_height(240.0).show(ui,|ui|{
                    for line in self.log.iter().rev(){ui.label(line);ui.separator();}
                });
            });
        });
    }
}

#[cfg(test)]
mod keyboard_tests {
    use super::*;

    #[test]
    fn post_inventory_waits_three_seconds_then_sends_once_and_validates() {
        let now = Instant::now();
        let mut d = Diagnostic::default();
        d.reset_target(true);
        assert_eq!(d.keyboard_panel(), Some(0));
        d.start_keyboard_test(now, 7, Method::Post, false);
        assert_eq!(d.keyboard_panel(), Some(1));
        assert!(d.tick_keyboard_test(now + Duration::from_millis(2999), Some(7), |_, _, _, _, _| panic!("envoi prématuré")));
        assert_eq!(d.keyboard_panel(), Some(1));
        assert!(d.keyboard_valid.is_none());

        let deadline = now + Duration::from_secs(3);
        assert!(d.tick_keyboard_test(deadline, Some(7), |h, method, character, x, y| {
            assert_eq!((h, method, character, x, y), (7, Method::Post, false, 0, 0));
            Ok(("I transmis".into(), 8))
        }));
        assert_eq!(d.keyboard_valid, Some((7, 8)));
        assert_eq!(d.keyboard_panel(), None);
        assert!(d.log.iter().any(|line| line == "Clavier validé automatiquement"));
        assert!(!d.tick_keyboard_test(deadline, Some(7), |_, _, _, _, _| panic!("double envoi")));
    }

    #[test]
    fn failed_post_can_be_retried_and_other_methods_do_not_validate() {
        let now = Instant::now();
        let deadline = now + Duration::from_secs(3);
        let mut d = Diagnostic::default();
        d.start_keyboard_test(now, 7, Method::Post, false);
        assert!(d.tick_keyboard_test(deadline, Some(7), |_, _, _, _, _| Err("Envoi refusé".into())));
        assert_eq!(d.keyboard_panel(), Some(0));
        assert!(d.keyboard_valid.is_none());
        for character in [false, true] {
            d.start_keyboard_test(now, 7, Method::Send, character);
            assert_eq!(d.keyboard_panel(), None);
            assert!(d.tick_keyboard_test(deadline, Some(7), |_, _, _, _, _| Ok(("I transmis".into(), 8))));
            assert!(d.keyboard_valid.is_none());
        }
        assert!(!d.log.iter().any(|line| line == "Clavier validé automatiquement"));
    }

    #[test]
    fn explicit_cancel_or_changed_target_never_sends() {
        let now = Instant::now();
        let deadline = now + Duration::from_secs(3);
        let mut d = Diagnostic::default();
        d.start_keyboard_test(now, 7, Method::Post, false);
        d.cancel();
        assert!(!d.tick_keyboard_test(deadline, Some(7), |_, _, _, _, _| panic!("test annulé")));
        d.start_keyboard_test(now, 7, Method::Post, false);
        assert!(d.tick_keyboard_test(deadline, Some(9), |_, _, _, _, _| panic!("cible modifiée")));
        assert_eq!(d.keyboard_panel(), None);
        assert!(d.key_pending.is_none());
        assert!(d.keyboard_valid.is_none());
    }
}
#[cfg(windows)]
pub fn test_key()->bool {unsafe {use windows_sys::Win32::UI::Input::KeyboardAndMouse::*; let k=MapVirtualKeyW(0x29,3); GetAsyncKeyState(k as i32)<0 || GetAsyncKeyState(0x78)<0}}
#[cfg(not(windows))]
pub fn test_key()->bool {false}
#[cfg(windows)]
pub fn cursor_target(target:isize)->Option<(i32,i32)> {unsafe {use windows_sys::Win32::{Foundation::*,Graphics::Gdi::ScreenToClient,UI::WindowsAndMessaging::*};let h=target as HWND;let mut p:POINT=std::mem::zeroed();let mut r:RECT=std::mem::zeroed();if GetCursorPos(&mut p)==0 || GetAncestor(WindowFromPoint(p),GA_ROOT)!=h || ScreenToClient(h,&mut p)==0 || GetClientRect(h,&mut r)==0 || p.x<0 || p.y<0 || p.x>=r.right || p.y>=r.bottom {None}else{Some((p.x,p.y))}}}
#[cfg(not(windows))]
pub fn cursor_target(_:isize)->Option<(i32,i32)>{None}
#[cfg(windows)]
fn emergency()->bool {unsafe {windows_sys::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState(0x77)<0}}
#[cfg(not(windows))]
fn emergency()->bool {false}
#[cfg(windows)]
fn execute(target:isize,method:Method,action:Action,x:i32,y:i32,background:bool,frame:Option<[usize;2]>)->Result<String,String> {
    use windows_sys::Win32::{Foundation::*,Graphics::Gdi::ClientToScreen,UI::{WindowsAndMessaging::*,Input::KeyboardAndMouse::*}};
    unsafe {
        let h=target as HWND;
        let mut r:RECT=std::mem::zeroed();
        if IsWindow(h)==0 || IsWindowVisible(h)==0 || IsIconic(h)!=0 || GetClientRect(h,&mut r)==0 || x<0 || y<0 || x>=r.right || y>=r.bottom || x>32767 || y>32767 {return Err("Cible ou coordonnées invalides".into());}
        let mut p=POINT{x,y};
        if ClientToScreen(h,&mut p)==0 {return Err("Conversion écran impossible".into());}
        if emergency(){return Err("Annulé par F8".into());}
        if !background && GetForegroundWindow()!=h {return Err("Cible non active au moment du test".into());}
        let recipient=if background {let mut child=h; for _ in 0..32 {let mut local=p; if windows_sys::Win32::Graphics::Gdi::ScreenToClient(child,&mut local)==0 {break;} let next=ChildWindowFromPointEx(child,local,CWP_SKIPINVISIBLE|CWP_SKIPDISABLED|CWP_SKIPTRANSPARENT); if next.is_null() || next==child {break;} child=next;} child} else {WindowFromPoint(p)};
        if recipient.is_null() || GetAncestor(recipient,GA_ROOT)!=h {return Err("Point masqué ou hors cible".into());}
        let mut class=[0u16;256];
        let len=GetClassNameW(recipient,class.as_mut_ptr(),256).max(0) as usize;
        let detail=format!("HWND principal={:#x}, destinataire={:#x}, classe={}, actif={}",h as usize,recipient as usize,String::from_utf16_lossy(&class[..len]),GetForegroundWindow()==h);
        if method==Method::Physical {
            let expected = frame.ok_or("Capture de combat absente")?;
            if [r.right as usize, r.bottom as usize] != expected {
                return Err("Dimensions du jeu modifiées".into());
            }
            if combat_mouse_busy() {
                return Err("Souris ou modificateur déjà enfoncé".into());
            }
            if GetForegroundWindow()!=h || GetAncestor(WindowFromPoint(p),GA_ROOT)!=h {return Err("Fenêtre cible non active ou point masqué".into());}
            if SetCursorPos(p.x,p.y)==0 {return Err("Déplacement refusé".into());}
            let mut actual: POINT = std::mem::zeroed();
            let mut mapped = POINT { x, y };
            if GetCursorPos(&mut actual) == 0 || actual.x != p.x || actual.y != p.y {
                return Err("Curseur déplacé ou limité".into());
            }
            if GetForegroundWindow() != h || WindowFromPoint(actual) != recipient
                || GetClientRect(h, &mut r) == 0 || [r.right as usize,r.bottom as usize] != expected
                || ClientToScreen(h, &mut mapped) == 0 || mapped.x != p.x || mapped.y != p.y || emergency() || combat_mouse_busy()
            {
                return Err("Cible modifiée ou F8".into());
            }
            let (down,up)=if action==Action::Right {(MOUSEEVENTF_RIGHTDOWN,MOUSEEVENTF_RIGHTUP)}else{(MOUSEEVENTF_LEFTDOWN,MOUSEEVENTF_LEFTUP)};
            let mut events:Vec<INPUT>=Vec::new();
            for _ in 0..if action==Action::Double {2}else{1} {
                for flags in [down,up] {let mut event:INPUT=std::mem::zeroed();event.r#type=INPUT_MOUSE;event.Anonymous.mi.dwFlags=flags;events.push(event);}
            }
            let n=SendInput(events.len() as u32,events.as_ptr(),std::mem::size_of::<INPUT>() as i32);
            // Unity can sample the cursor on its next frame. Leave it at the
            // selected cell in the dedicated VM instead of warping it back.
            if n == 1 {
                let _ = SendInput(1, &events[1], std::mem::size_of::<INPUT>() as i32);
            }
            if n!=events.len() as u32 {return Err(format!("SendInput : {n}/{} événements acceptés",events.len()));}
            return Ok(format!("SendInput : {n}/{} événements acceptés ; {detail}",events.len()));
        }
        if windows_sys::Win32::Graphics::Gdi::ScreenToClient(recipient,&mut p)==0 || p.x<0 || p.y<0 || p.x>32767 || p.y>32767 {return Err(format!("Coordonnées enfant invalides ; {detail}"));}
        let lp=((p.y as u32)<<16 | p.x as u32) as LPARAM;
        let (down,up,key)=if action==Action::Right {(WM_RBUTTONDOWN,WM_RBUTTONUP,2)}else{(WM_LBUTTONDOWN,WM_LBUTTONUP,1)};
        let mut messages=vec![(WM_MOUSEMOVE,0),(down,key),(up,0)];
        if action==Action::Double {messages.extend([(WM_LBUTTONDBLCLK,1),(up,0)]);}
        for (msg,key) in messages {
            if method==Method::Post {
                if PostMessageW(recipient,msg,key,lp)==0 {return Err(format!("PostMessage refusé : Win32 {} ; {detail}",GetLastError()));}
            } else {
                let mut result=0usize;
                if SendMessageTimeoutW(recipient,msg,key,lp,SMTO_ABORTIFHUNG|SMTO_BLOCK,100,&mut result)==0 {return Err(format!("SendMessageTimeout : Win32 {} ; {detail}",GetLastError()));}
            }
        }
        Ok(format!("Messages transmis ; réception effective non confirmée ; {detail}"))
    }
}
#[cfg(not(windows))]
fn execute(_:isize,_:Method,_:Action,_:i32,_:i32,_:bool,_:Option<[usize;2]>)->Result<String,String>{Err("Windows requis".into())}

#[cfg(windows)]
fn execute_mode(h:isize,m:Method,a:Action,x:i32,y:i32,mode:Mode)->Result<String,String>{
    let _=mode;
    if m==Method::Physical {return Err("SendInput incompatible avec arrière-plan strict".into());}
    execute(h,m,a,x,y,true,None)
}
#[cfg(not(windows))]
fn execute_mode(h:isize,m:Method,a:Action,x:i32,y:i32,_:Mode)->Result<String,String>{execute(h,m,a,x,y,false,None)}

#[cfg(windows)]
fn inventory_key(target:isize,method:Method,character:bool,x:i32,y:i32)->Result<(String,isize),String>{
    use windows_sys::Win32::{Foundation::*,UI::{WindowsAndMessaging::*,Input::KeyboardAndMouse::*}};
    unsafe {
        let h=target as HWND;
        if IsWindow(h)==0 || IsWindowVisible(h)==0 || IsIconic(h)!=0 || emergency(){return Err("Clavier : cible indisponible ou annulation".into());}
        use windows_sys::Win32::Graphics::Gdi::{ClientToScreen,ScreenToClient};
        let mut rect:RECT=std::mem::zeroed();
        if GetClientRect(h,&mut rect)==0 || rect.right<=0 || rect.bottom<=0 {return Err("Clavier : zone client invalide".into());}
        let (x,y)=if (x==0 && y==0) || x<0 || y<0 || x>=rect.right || y>=rect.bottom {(rect.right/2,rect.bottom/2)}else{(x,y)};
        let mut point=POINT{x,y};
        if ClientToScreen(h,&mut point)==0 {return Err("Clavier : conversion impossible".into());}
        let mut recipient=h;
        for _ in 0..32 {
            let mut local=point;
            if ScreenToClient(recipient,&mut local)==0 {return Err("Clavier : conversion enfant impossible".into());}
            let next=ChildWindowFromPointEx(recipient,local,CWP_SKIPINVISIBLE|CWP_SKIPDISABLED|CWP_SKIPTRANSPARENT);
            if next.is_null() || next==recipient {break;}
            recipient=next;
        }
        // Prefer the previously validated window class, independently of mouse coordinates.
        recipient=prefer_chromium(h,recipient,true)?;
        if IsWindow(recipient)==0 || GetAncestor(recipient,GA_ROOT)!=h {return Err("Clavier : destinataire invalide".into());}
        let mut class=[0u16;256];
        let len=GetClassNameW(recipient,class.as_mut_ptr(),256).max(0) as usize;
        let detail=format!("HWND={:#x}, classe={}, actif={}",recipient as usize,String::from_utf16_lossy(&class[..len]),GetForegroundWindow()==h);
        let vk=0x49usize;
        let scan=MapVirtualKeyW(vk as u32,0);
        let down=(1u32 | (scan<<16)) as LPARAM;
        let up=((down as u32)|0xc0000000) as i32 as LPARAM;
        let events=if character {vec![(WM_CHAR,0x69usize,down)]}else{vec![(WM_KEYDOWN,vk,down),(WM_KEYUP,vk,up)]};
        for (msg,vk,lp) in events {
            if method==Method::Post {if PostMessageW(recipient,msg,vk,lp)==0{return Err(format!("Clavier I : PostMessage événement {msg:#x}, erreur {} ; {detail}",GetLastError()));}}
            else {let mut result=0usize;if SendMessageTimeoutW(recipient,msg,vk,lp,SMTO_ABORTIFHUNG|SMTO_BLOCK,100,&mut result)==0{return Err(format!("Clavier I : SendMessage événement {msg:#x}, erreur {} ; {detail}",GetLastError()));}}
        }
        Ok((format!("Clavier I {:?}, WM_CHAR={character} : messages transmis ; {detail} ; réaction à vérifier",method),recipient as isize))
    }
}
#[cfg(not(windows))]
fn inventory_key(_:isize,_:Method,_:bool,_:i32,_:i32)->Result<(String,isize),String>{Err("Windows requis".into())}

#[cfg(windows)]
fn prefer_chromium(h:windows_sys::Win32::Foundation::HWND, fallback:windows_sys::Win32::Foundation::HWND,
                   required:bool)->Result<windows_sys::Win32::Foundation::HWND,String>{
    use windows_sys::Win32::{Foundation::*,UI::WindowsAndMessaging::*};
    fn chromium(w:HWND)->bool {
        let mut buf=[0u16;256];
        let n=unsafe {GetClassNameW(w,buf.as_mut_ptr(),256)}.max(0) as usize;
        String::from_utf16_lossy(&buf[..n])=="Chrome_WidgetWin_1"
    }
    unsafe extern "system" fn collect(w:HWND,data:LPARAM)->BOOL {
        let found=unsafe {&mut *(data as *mut Vec<HWND>)};
        if chromium(w) && unsafe {IsWindowVisible(w)}!=0 {found.push(w);}
        1
    }
    if chromium(fallback) {return Ok(fallback);}
    unsafe {
        let mut candidates:Vec<HWND>=Vec::new();
        EnumChildWindows(h,Some(collect),&mut candidates as *mut Vec<HWND> as LPARAM);
        if chromium(h) {candidates.push(h);}
        match candidates.as_slice() {
            [] if !required=>return Ok(fallback),
            [only]=>return Ok(*only),
            _=>{}
        }
        let thread=GetWindowThreadProcessId(h,std::ptr::null_mut());
        let mut info:GUITHREADINFO=std::mem::zeroed();
        info.cbSize=std::mem::size_of::<GUITHREADINFO>() as u32;
        if thread!=0 && GetGUIThreadInfo(thread,&mut info)!=0 && candidates.contains(&info.hwndFocus) {return Ok(info.hwndFocus);}
        Err(format!("Clavier : {} candidats Chromium ; destinataire non identifié",candidates.len()))
    }
}

fn start_uia(h:isize,name:String,invoke:bool)->std::sync::mpsc::Receiver<String>{
    let (tx,rx)=std::sync::mpsc::channel();
    std::thread::spawn(move||{let _=tx.send(run_uia(h,&name,invoke));});
    rx
}
#[cfg(windows)]
fn run_uia(h:isize,name:&str,invoke:bool)->String{
    use std::{process::{Command,Stdio},os::windows::process::CommandExt};
    use windows_sys::Win32::UI::WindowsAndMessaging::*;
    unsafe {if IsWindow(h as _)==0 || IsIconic(h as _)!=0 || emergency(){return "UIA : cible indisponible".into();}}
    let script=r#"
$ErrorActionPreference='Stop'
Add-Type -AssemblyName UIAutomationClient
Add-Type -AssemblyName UIAutomationTypes
$root=[System.Windows.Automation.AutomationElement]::FromHandle([IntPtr]([long]$env:OSA_HWND))
if ($null -eq $root) { throw 'No UIA root' }
$walker=[System.Windows.Automation.TreeWalker]::ControlViewWalker
$q=New-Object 'System.Collections.Generic.Queue[System.Windows.Automation.AutomationElement]'
$q.Enqueue($root)
$matches=New-Object 'System.Collections.Generic.List[System.Windows.Automation.AutomationElement]'
$n=0
$truncated=$false
while ($q.Count -gt 0 -and $n -lt 200) {
 $e=$q.Dequeue(); $n++
 $p=$null
 $can=$e.TryGetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern,[ref]$p)
 $label=$e.Current.Name
 if ($can -and $e.Current.IsEnabled -and $label -eq $env:OSA_NAME) {$matches.Add($e)}
 if ($env:OSA_INVOKE -eq '0') { Write-Output ("{0} | {1} | Invoke={2}" -f $e.Current.ControlType.ProgrammaticName,$label,$can) }
  $child=$walker.GetFirstChild($e)
  while ($null -ne $child -and ($n + $q.Count) -lt 200) {$q.Enqueue($child);$child=$walker.GetNextSibling($child)}
  if ($null -ne $child) {$truncated=$true}
}
Write-Output ("UIA explored={0}, matches={1}, remaining={2}" -f $n,$matches.Count,$q.Count)
if ($env:OSA_INVOKE -eq '1') {
 if ($matches.Count -ne 1 -or $q.Count -ne 0 -or $truncated) {throw 'Exact unique match not established'}
 $pattern=$matches[0].GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern)
 $pattern.Invoke()
 Write-Output 'Invoke returned; verify game reaction'
}
"#;
    let mut child=match Command::new("powershell.exe").args(["-NoProfile","-NonInteractive","-Command",script]).env("OSA_HWND",h.to_string()).env("OSA_NAME",name).env("OSA_INVOKE",if invoke{"1"}else{"0"}).creation_flags(0x08000000).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn(){Ok(c)=>c,Err(e)=>return format!("UIA : {e}")};
    use std::io::Read;
    let out=child.stdout.take().map(|mut p|std::thread::spawn(move||{let mut b=Vec::new();let _=p.read_to_end(&mut b);b}));
    let err=child.stderr.take().map(|mut p|std::thread::spawn(move||{let mut b=Vec::new();let _=p.read_to_end(&mut b);b}));
    let start=Instant::now();
    loop {match child.try_wait(){Ok(Some(status))=>{let o=out.and_then(|t|t.join().ok()).unwrap_or_default();let e=err.and_then(|t|t.join().ok()).unwrap_or_default();return format!("UIA {status}\n{}\n{}",String::from_utf8_lossy(&o),String::from_utf8_lossy(&e));},Ok(None) if start.elapsed()<Duration::from_secs(15)=>std::thread::sleep(Duration::from_millis(50)),_=>{let _=child.kill();let _=child.wait();return "UIA : délai dépassé ou erreur processus".into();}}}
}
#[cfg(not(windows))]
fn run_uia(_:isize,_:&str,_:bool)->String{"Windows requis".into()}

#[cfg(windows)]
pub fn window_usable(h:isize)->bool {
 use windows_sys::Win32::UI::WindowsAndMessaging::*;
 unsafe {IsWindow(h as _)!=0 && IsWindowVisible(h as _)!=0 && IsIconic(h as _)==0}
}
#[cfg(not(windows))]
pub fn window_usable(_:isize)->bool{false}
#[cfg(windows)]
fn keyboard_recipient_valid(h:isize,w:isize)->bool {
 use windows_sys::Win32::UI::WindowsAndMessaging::*;
  unsafe {window_usable(h) && IsWindow(w as _)!=0 && GetAncestor(w as _,GA_ROOT)==h as _ && IsWindowVisible(w as _)!=0}
}
#[cfg(not(windows))]
fn keyboard_recipient_valid(_:isize,_:isize)->bool{false}
#[cfg(windows)]
fn close_inventory(h:isize,w:isize)->Result<(),String>{
 use windows_sys::Win32::{Foundation::*,UI::{WindowsAndMessaging::*,Input::KeyboardAndMouse::*}};
 if !keyboard_recipient_valid(h,w)||emergency(){return Err("Clavier : fermeture annulée, cible invalide".into());}
 unsafe {
  let vk=0x49usize;
  let down=(1u32|(MapVirtualKeyW(vk as u32,0)<<16)) as LPARAM;
  let up=((down as u32)|0xc0000000) as i32 as LPARAM;
  if PostMessageW(w as _,WM_KEYDOWN,vk,down)==0{return Err(format!("Fermeture I : erreur {}",GetLastError()));}
  if PostMessageW(w as _,WM_KEYUP,vk,up)==0{return Err(format!("Relâchement I : erreur {}",GetLastError()));}
 }
 Ok(())
}
#[cfg(not(windows))]
fn close_inventory(_:isize,_:isize)->Result<(),String>{Err("Windows requis".into())}

#[cfg(windows)]
pub fn game_active(h:isize)->bool {unsafe {use windows_sys::Win32::UI::WindowsAndMessaging::*;GetAncestor(GetForegroundWindow(),GA_ROOT)==h as _}}
#[cfg(not(windows))]
pub fn game_active(_:isize)->bool{false}

#[cfg(windows)]
fn recipient_at(h:isize)->Option<isize>{
 use windows_sys::Win32::{Foundation::*,Graphics::Gdi::{ClientToScreen,ScreenToClient},UI::WindowsAndMessaging::*};
 unsafe{
  let root=h as HWND;
  if IsWindow(root)==0||IsIconic(root)!=0{return None;}
  let mut r:RECT=std::mem::zeroed();
  if GetClientRect(root,&mut r)==0||r.right<=0||r.bottom<=0{return None;}
  let mut p=POINT{x:r.right/2,y:r.bottom/2};
  if ClientToScreen(root,&mut p)==0{return None;}
  let mut child=root;
  for _ in 0..32{
   let mut local=p;
   if ScreenToClient(child,&mut local)==0{break;}
   let next=ChildWindowFromPointEx(child,local,CWP_SKIPINVISIBLE|CWP_SKIPDISABLED|CWP_SKIPTRANSPARENT);
   if next.is_null()||next==child{break;}
   child=next;
  }
  (GetAncestor(child,GA_ROOT)==root).then_some(child as isize)
 }
}
#[cfg(not(windows))]
fn recipient_at(_:isize)->Option<isize>{None}
#[cfg(windows)]
pub fn window_exists(h:isize)->bool {unsafe {windows_sys::Win32::UI::WindowsAndMessaging::IsWindow(h as _)!=0}}
#[cfg(not(windows))]
pub fn window_exists(_:isize)->bool {false}

impl Diagnostic {
 pub fn show_groups(&mut self,h:isize)->Result<(),String>{self.show_groups_with(h,recipient_at,group_key)}
 fn show_groups_with(&mut self,h:isize,recipient:impl FnOnce(isize)->Option<isize>,send:impl FnOnce(isize,isize,bool)->Result<(),String>)->Result<(),String>{
  if let Some((held,_))=self.groups_held {
   return if held==h {Ok(())} else {Err("Z déjà maintenu sur une autre fenêtre".into())};
  }
  let w=recipient(h).ok_or("Destinataire clavier indisponible")?;
  send(h,w,true)?;
  self.groups_held=Some((h,w));
  Ok(())
 }
 pub fn release_groups(&mut self)->Result<(),String>{self.release_groups_with(group_key)}
 fn release_groups_with(&mut self,send:impl FnOnce(isize,isize,bool)->Result<(),String>)->Result<(),String>{
  let result=self.groups_held.take().map_or(Ok(()),|(h,w)|send(h,w,false));
  if let Err(e)=&result {self.log.push(e.clone());}
  result
 }
 pub fn dismiss_result(&self,h:isize)->Result<(),String>{
  let w=recipient_at(h).ok_or("Destinataire clavier indisponible")?;
  character_key(h,w,0x1b)
  }
 pub fn open_character(&self,h:isize)->Result<(),String>{
   let w=recipient_at(h).ok_or("Destinataire clavier indisponible")?;
  character_key(h,w,0x43)
 }
}
#[cfg(test)]
mod group_tests {
 use super::*;
 #[test]
 fn z_is_pressed_once_and_released_once_on_the_original_recipient(){
  let mut d=Diagnostic::default();
  let sent=std::cell::RefCell::new(Vec::new());
  let send=|h,w,pressed|{sent.borrow_mut().push((h,w,pressed));Ok(())};
  d.show_groups_with(11,|_|Some(22),send).unwrap();
  d.show_groups_with(11,|_|panic!("Z is already held"),send).unwrap();
  assert!(d.show_groups_with(12,|_|panic!("Z is already held"),send).is_err());
  d.release_groups_with(send).unwrap();
  d.release_groups_with(send).unwrap();
  assert_eq!(*sent.borrow(),[(11,22,true),(11,22,false)]);
 }
}
impl Drop for Diagnostic {
 fn drop(&mut self) {let _=self.release_groups();}
}
#[cfg(windows)]
fn group_key(h:isize,w:isize,pressed:bool)->Result<(),String>{
 use windows_sys::Win32::{Foundation::*,UI::{WindowsAndMessaging::*,Input::KeyboardAndMouse::*}};
  unsafe {
   if IsWindow(w as _)==0 || GetAncestor(w as _,GA_ROOT)!=h as _ || (pressed&&(!keyboard_recipient_valid(h,w)||emergency())){return Err("Z : destinataire invalide ou F8".into());}
 let scan=MapVirtualKeyW(0x5a,0);
 let down=(1u32|(scan<<16)) as LPARAM;
 let up=((down as u32)|0xc0000000) as i32 as LPARAM;
 if pressed {if PostMessageW(w as _,WM_KEYDOWN,0x5a,down)==0{return Err("Z : pression refusée".into());}} else if PostMessageW(w as _,WM_KEYUP,0x5a,up)==0{return Err("Z : relâchement refusé".into());}
 }
 Ok(())
}
#[cfg(not(windows))]
fn group_key(_:isize,_:isize,_:bool)->Result<(),String>{Err("Windows requis".into())}
#[cfg(windows)]
fn character_key(h:isize,w:isize,vk:usize)->Result<(),String>{
 use windows_sys::Win32::{Foundation::*,UI::{WindowsAndMessaging::*,Input::KeyboardAndMouse::*}};
 if !keyboard_recipient_valid(h,w)||emergency(){return Err("Destinataire clavier invalide ou F8".into());}
 unsafe {let down=(1u32|(MapVirtualKeyW(vk as u32,0)<<16)) as LPARAM;let up=((down as u32)|0xc0000000) as i32 as LPARAM;
  if PostMessageW(w as _,WM_KEYDOWN,vk,down)==0{return Err(format!("Envoi touche {vk:#x} : erreur {}",GetLastError()));}
  if PostMessageW(w as _,WM_KEYUP,vk,up)==0{return Err(format!("Relâchement touche {vk:#x} : erreur {}",GetLastError()));}}
 Ok(())
}
#[cfg(not(windows))]
fn character_key(_:isize,_:isize,_:usize)->Result<(),String>{Err("Windows requis".into())}


#[cfg(windows)]
pub fn combat_mouse_busy() -> bool {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
    [VK_LBUTTON, VK_RBUTTON, VK_CONTROL, VK_SHIFT, VK_MENU]
        .iter()
        .any(|&vk| unsafe { GetAsyncKeyState(vk as i32) < 0 })
}
#[cfg(not(windows))]
pub fn combat_mouse_busy() -> bool {
    false
}

pub fn combat_mouse(h: isize, x: i32, y: i32, frame: [usize; 2]) -> Result<(), String> {
    execute(h, Method::Physical, Action::Left, x, y, false, Some(frame)).map(|_| ())
}

pub fn click_monster(h:isize,x:i32,y:i32)->Result<String,String>{execute_mode(h,Method::Post,Action::Left,x,y,Mode::Background)}

#[cfg(windows)]
pub fn calibration_click()->bool {unsafe {use windows_sys::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState; GetAsyncKeyState(0x11)<0 && GetAsyncKeyState(0x01)<0}}
#[cfg(not(windows))]
pub fn calibration_click()->bool {false}

impl Diagnostic {
 pub fn spell_shortcut(&self,h:isize,key:&str)->Result<(),String>{
   let w=match self.keyboard_valid.filter(|&(target,w)|target==h&&keyboard_recipient_valid(h,w)) {
       Some((_,w))=>w,
       None=>{
           let w=recipient_at(h).ok_or("Destinataire clavier indisponible")?;
           #[cfg(windows)]
           let w=prefer_chromium(h as _,w as _,false)? as isize;
           w
       }
   };
  spell_shortcut_impl(h,w,key)
 }
}
#[cfg(windows)]
fn spell_shortcut_impl(h:isize,w:isize,key:&str)->Result<(),String>{
  use windows_sys::Win32::{Foundation::*,UI::{Input::KeyboardAndMouse::*,WindowsAndMessaging::*}};
 let mut ctrl=false;
 let mut shift=false;
 let mut alt=false;
 let mut vk=None;
 for part in key.split('+').map(str::trim){
  match part.to_ascii_lowercase().as_str(){
   "ctrl"|"control"=>ctrl=true,"shift"|"maj"=>shift=true,"alt"=>alt=true,
   _=>{
    if vk.is_some(){return Err("Raccourci ambigu".into());}
    if part.eq_ignore_ascii_case("F1"){vk=Some(0x70u16);continue;}
    let mut chars=part.chars();
    let ch=chars.next().ok_or("Raccourci vide")?;
    if chars.next().is_some()||ch as u32>65535{return Err("Raccourci non pris en charge".into());}
    let code=unsafe{VkKeyScanW(ch as u16)};
    if code == -1{return Err("Touche inconnue pour le clavier Windows".into());}
    let code=code as u16;
    vk=Some(code&255);shift|=code&256!=0;ctrl|=code&512!=0;alt|=code&1024!=0;
   }
  }
 }
 let vk=vk.ok_or("Touche manquante")?;
  if !keyboard_recipient_valid(h,w)||emergency(){return Err("Destinataire clavier invalide ou F8".into());}
 unsafe {
  let mut keys=Vec::new();
  if ctrl{keys.push(0x11u16);}if shift{keys.push(0x10);}if alt{keys.push(0x12);}keys.push(vk);
   let post=|k:u16,released:bool|{
    let alt_context=alt&&k==vk&&k!=0x12;
    let system=k==0x12||alt_context;
    let msg=match (system,released){(false,false)=>WM_KEYDOWN,(false,true)=>WM_KEYUP,(true,false)=>WM_SYSKEYDOWN,(true,true)=>WM_SYSKEYUP};
    let scan=MapVirtualKeyW(k as u32,MAPVK_VK_TO_VSC)&0xff;
    let bits=1|(scan<<16)|(if alt_context{1<<29}else{0})|(if released{0xc0000000}else{0});
    if PostMessageW(w as _,msg,k as WPARAM,(bits as i32) as LPARAM)==0 {
     Err(format!("PostMessage clavier {key} : erreur Win32 {}",GetLastError()))
    }else{Ok(())}
   };
   let mut pressed=Vec::new();
   let mut result=Ok(());
   for &k in &keys{
    result=if !keyboard_recipient_valid(h,w)||emergency(){Err("Destinataire clavier invalide ou F8".into())}else{post(k,false)};
    if result.is_err(){break;}
    pressed.push(k);
   }
   for &k in pressed.iter().rev(){
    let released=if keyboard_recipient_valid(h,w){post(k,true)}else{Err("Destinataire clavier perdu".into())};
    result=result.and(released);
   }
   result
  }
}
#[cfg(not(windows))]
fn spell_shortcut_impl(_:isize,_:isize,_:&str)->Result<(),String>{Err("Windows requis".into())}
