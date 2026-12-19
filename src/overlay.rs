#[derive(Clone, Copy)]
pub enum Command { Start, Pause, KeyboardYes, KeyboardNo }
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum State { Running, Paused, Stopped }
#[cfg(windows)]
mod platform {
    use windows_sys::Win32::{Foundation::*, Graphics::Gdi::*, UI::WindowsAndMessaging::*};
    use windows_sys::Win32::Graphics::Dwm::DwmFlush;
    use super::{Command, State};
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_CONTROL};
    unsafe extern "system" fn control_proc(h:HWND,msg:u32,wp:WPARAM,lp:LPARAM)->LRESULT {
        match msg {
            WM_MOUSEACTIVATE => return MA_NOACTIVATE as LRESULT,
            WM_LBUTTONUP => { SetWindowLongPtrW(h,GWLP_USERDATA,1); return 0; }
            WM_LBUTTONDOWN => return 0,
            _ => {}
        }
        DefWindowProcW(h,msg,wp,lp)
    }
    unsafe fn present(bar: HWND, i: usize, x:i32,y:i32,w:i32,t:i32,state:State,seconds:u64,notice:Option<&str>,panel:Option<(u8,bool)>) -> bool {
        let dc=CreateCompatibleDC(std::ptr::null_mut());
        if dc.is_null() { return false; }
        let mut info: BITMAPINFO=std::mem::zeroed();
        info.bmiHeader.biSize=std::mem::size_of::<BITMAPINFOHEADER>() as u32;
        info.bmiHeader.biWidth=w;
        info.bmiHeader.biHeight=-t;
        info.bmiHeader.biPlanes=1;
        info.bmiHeader.biBitCount=32;
        let mut bits=std::ptr::null_mut();
        let bitmap=CreateDIBSection(dc,&info,DIB_RGB_COLORS,&mut bits,std::ptr::null_mut(),0);
        if bitmap.is_null() || bits.is_null() { if !bitmap.is_null(){DeleteObject(bitmap);} DeleteDC(dc); return false; }
        let old=SelectObject(dc,bitmap);
        let pixels=std::slice::from_raw_parts_mut(bits as *mut u32,(w as usize)*(t as usize));
        pixels.fill(match i {8=>0xff202936,9=>if panel.is_some_and(|(p,a)|p==2 || (p==0 && a)){0xff186957}else{0xff35404d},10=>0xff35404d,4=>0xff10151f,6=>0xff644d23,7=>0,5=>if state==State::Running {0xff644d23} else {0xff186957},_=>match state {State::Running=>0xff48d9b0,State::Paused=>0xfff5be5a,State::Stopped=>0xff8995a3}});
        if i==5 {
            for yy in 0..t { for xx in 0..w {
                let dx=xx-w/2; let dy=yy-t/2;
                let mark=if state==State::Running {dy.abs()<=6 && (2..=4).contains(&dx.abs())} else {dx>=-5 && dx<=6 && dy.abs()<= (6-dx)/2};
                if mark {pixels[(yy*w+xx) as usize]=0xfff7ede5;}
            }}
        }
        if i==4 {
            for yy in 0..t { for xx in 0..w {
                if xx<4 || (xx-18).abs()+(yy-16).abs()<=8 { pixels[(yy*w+xx) as usize]=match state {State::Running=>0xff48d9b0,State::Paused=>0xfff5be5a,State::Stopped=>0xff8995a3}; }
            }}
            SetBkMode(dc,TRANSPARENT as i32);
            SetTextColor(dc,0x00f7ede5);
            let label=match state {State::Running=>"ACTIF",State::Paused=>"PAUSE",State::Stopped=>"ARRET"};
            let text:Vec<u16>=format!("OSAFARM  |  {}  {:02}:{:02}:{:02}",label,seconds/3600,(seconds/60)%60,seconds%60).encode_utf16().collect();
            TextOutW(dc,36,6,text.as_ptr(),text.len() as i32);
            SetTextColor(dc,0x00a3a09a);
            let hint:Vec<u16>="CTRL : maintenir le bandeau".encode_utf16().collect();
            TextOutW(dc,36,25,hint.as_ptr(),hint.len() as i32);
            GdiFlush();
            for p in pixels.iter_mut() { *p |= 0xff000000; }
        }
        if i==6 {
            SetBkMode(dc,TRANSPARENT as i32);SetTextColor(dc,0x00ffffff);
            let text:Vec<u16>=notice.unwrap_or("").encode_utf16().collect();
            TextOutW(dc,8,8,text.as_ptr(),text.len() as i32);GdiFlush();
            for p in pixels.iter_mut() { *p |= 0xff000000; }
        }
        if i==7 {for yy in 0..t {for xx in 0..w {let dx=xx-w/2;let dy=yy-t/2;let d=dx*dx+dy*dy;if (225..=324).contains(&d) || (dx.abs()<=1 && dy.abs()<=5) || (dy.abs()<=1 && dx.abs()<=5) {pixels[(yy*w+xx) as usize]=0xfff5be5a;}}}}
        if i>=8 {
            let (phase,active)=panel.unwrap_or((0,false));
            SetBkMode(dc,TRANSPARENT as i32);
            SetTextColor(dc,0x00ffffff);
            let lines:Vec<(&str,i32)>=match i {
                8=>vec![(if phase==3 {"OSAFARM | En attente"}else{"OSAFARM | Validation du clavier"},14),(match phase {3=>"Activez le jeu pour reprendre",2=>"L'inventaire est-il ouvert ?",1=>"Test clavier en cours...",_=>if active {"Jeu actif - test disponible"}else{"En attente : activez le jeu"}},44)],
                9=>vec![(if phase==2 {"Oui - valider"}else{"Tester le clavier"},10)],
                _=>vec![(if phase==2 {"Non - reessayer"}else{"Continuer"},10)]
            };
            for (line,y) in lines {let text:Vec<u16>=line.encode_utf16().collect();TextOutW(dc,12,y,text.as_ptr(),text.len() as i32);}
            GdiFlush();for p in pixels.iter_mut(){*p|=0xff000000;}
        }
        let dest=POINT{x,y}; let src=POINT{x:0,y:0}; let size=SIZE{cx:w,cy:t};
        let blend=BLENDFUNCTION{BlendOp:0,BlendFlags:0,SourceConstantAlpha:255,AlphaFormat:1};
        let ok=UpdateLayeredWindow(bar,std::ptr::null_mut(),&dest,&size,dc,&src,0,&blend,ULW_ALPHA)!=0;
        SelectObject(dc,old); DeleteObject(bitmap); DeleteDC(dc);
        ok
    }
    pub struct Outline { bars: [HWND; 11], geometry: [Option<(i32,i32,i32,i32)>; 11], visual: Option<(State,u64)>, hover_hidden: bool, notice:Option<String>, panel:Option<(u8,bool)> }
    impl Default for Outline {
        fn default() -> Self { Self { bars: [std::ptr::null_mut(); 11], geometry: [None; 11], visual:None, hover_hidden:false, notice:None,panel:None } }
    }
    impl Outline {
        pub fn hide(&mut self) {
            unsafe { for h in self.bars { if !h.is_null() { ShowWindow(h, SW_HIDE); } } }
            self.geometry = [None; 11]; self.visual=None; self.hover_hidden=false;self.notice=None;self.panel=None;
        }
        pub fn command(&mut self)->Option<Command> {
            unsafe {
                let mut result=None;
                for i in [5,9,10] {
                    let h=self.bars[i];
                    if !h.is_null() && GetWindowLongPtrW(h,GWLP_USERDATA)!=0 {
                        SetWindowLongPtrW(h,GWLP_USERDATA,0);
                        if self.geometry[i].is_some() {result=match i {9=>Some(Command::KeyboardYes),10=>Some(Command::KeyboardNo),_=>self.visual.map(|(state,_)|if state==State::Running {Command::Pause} else {Command::Start})};}
                    }
                }
                result
            }
        }
        pub fn update(&mut self, target: Option<isize>, state:State, seconds:u64,notice:Option<&str>,marker:Option<(i32,i32)>,keyboard:Option<u8>) {
            unsafe {
                let Some(target) = target else { self.hide(); return; };
                let h = target as HWND;
                let mut r: RECT = std::mem::zeroed();
                if IsWindow(h)==0 || IsIconic(h)!=0 || IsWindowVisible(h)==0 || GetWindowRect(h,&mut r)==0 { self.hide(); return; }
                let w=r.right-r.left; let t=r.bottom-r.top;
                if w<8 || t<8 { self.hide(); return; }
                let class: Vec<u16> = "STATIC".encode_utf16().chain(Some(0)).collect();
                let controls:Vec<u16>="OsaFarmControls".encode_utf16().chain(Some(0)).collect();
                let mut wc:WNDCLASSW=std::mem::zeroed();
                wc.lpfnWndProc=Some(control_proc);
                wc.lpszClassName=controls.as_ptr();
                RegisterClassW(&wc);
                let logo_fits = w >= 320 && t >= 94;
                let mut point=POINT{x:0,y:0};
                let marker_ok=if let Some((x,y))=marker {point=POINT{x,y};ClientToScreen(h,&mut point)!=0} else {false};
                let panel=keyboard.map(|p|(p,GetAncestor(GetForegroundWindow(),GA_ROOT)==h));
                let cx=r.left+(w-400)/2;let cy=r.top+(t-150)/2;
                let positions=[(r.left,r.top,w,2),(r.left,r.bottom-2,w,2),(r.left,r.top,2,t),(r.right-2,r.top,2,t),(r.left+12,r.top+36,276,48),(r.left+290,r.top+36,28,48),(r.left+12,r.top+94,420,32),(point.x-20,point.y-20,40,40),(cx,cy,400,150),(cx+12,cy+96,180,36),(cx+208,cy+96,180,36)];
                let mut cursor:POINT=std::mem::zeroed();
                let cursor_ok=GetCursorPos(&mut cursor)!=0;
                let ctrl_down=GetAsyncKeyState(VK_CONTROL as i32)<0;
                if ctrl_down { self.hover_hidden=false; }
                else if cursor_ok {
                    self.hover_hidden=cursor.x>=r.left+8 && cursor.x<r.left+322 && cursor.y>=r.top+32 && cursor.y<r.top+88;
                }
                let mut changed=false;
                let mut complete=true;
                let visual_changed=self.visual!=Some((state,seconds));
                let state_changed=self.visual.map(|v|v.0)!=Some(state);
                for (i,(x,y,w,t)) in positions.into_iter().enumerate() {
                    if self.bars[i].is_null() {
                        self.bars[i]=CreateWindowExW(WS_EX_LAYERED|WS_EX_NOACTIVATE|WS_EX_TOOLWINDOW|if ![5,9,10].contains(&i) {WS_EX_TRANSPARENT} else {0}, if ![5,9,10].contains(&i) {class.as_ptr()} else {controls.as_ptr()}, std::ptr::null(), WS_POPUP, x,y,w,t,std::ptr::null_mut(),std::ptr::null_mut(),std::ptr::null_mut(),std::ptr::null());
                        if self.bars[i].is_null() { complete=false; continue; }
                        
                    }
                    let bar=self.bars[i];
                    if (i>=8 && (panel.is_none() || r.right-r.left<400 || r.bottom-r.top<150 || (i>=9 && matches!(keyboard,Some(1)|Some(3))))) || (i==7 && !marker_ok) || ((i==4 || i==5) && (!logo_fits || self.hover_hidden)) || (i==6 && (notice.is_none() || r.right-r.left<432 || r.bottom-r.top<136)) {
                        if self.geometry[i].take().is_some() { ShowWindow(bar, SW_HIDE); changed=true; }
                        continue;
                    }
                    if self.geometry[i] == Some((x,y,w,t)) && !(i==4 && visual_changed) && !state_changed && !(i==6 && self.notice.as_deref()!=notice) && !(i>=8 && self.panel!=panel) { continue; }
                    if !present(bar,i,x,y,w,t,state,seconds,notice,panel) { complete=false; continue; }
                    if SetWindowPos(bar, HWND_TOPMOST,x,y,w,t,SWP_NOACTIVATE|SWP_SHOWWINDOW)==0 { complete=false; continue; }
                    self.geometry[i] = Some((x,y,w,t));
                    changed=true;
                }
                if complete { self.visual=Some((state,seconds)); self.notice=notice.map(str::to_owned);self.panel=panel; }
                if changed { let _=DwmFlush(); }
            }
        }
    }
    impl Drop for Outline { fn drop(&mut self) { unsafe { for h in self.bars { if !h.is_null() { DestroyWindow(h); } } } } }
}
#[cfg(not(windows))]
mod platform {
    #[derive(Default)] pub struct Outline;
    impl Outline { pub fn update(&mut self, _: Option<isize>, _:super::State, _:u64, _:Option<&str>, _:Option<(i32,i32)>,_:Option<u8>) {} pub fn command(&mut self)->Option<super::Command> {None} }
}
pub use platform::Outline;
