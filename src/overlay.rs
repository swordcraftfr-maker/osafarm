#[derive(Clone, Copy)]
pub enum Command { Start, Pause, KeyboardYes, KeyboardNo, ConfirmEnd, CombatAuto, InvocationSlot(usize), CalibrateSpells }
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum State { Running, Paused, Stopped }

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Hud<'a> {
    pub notice: &'a str,
    pub block_reason: Option<&'a str>,
    pub monster_count: Option<usize>,
    pub engagement: bool,
    pub combat_pending: bool,
    pub invocation_mask: u32,
    pub calibrating: bool,
    pub icons: &'a [String],
    pub spell_rect: Option<(usize, usize, usize, usize)>,
}

#[cfg(any(windows, test))]
fn hide_for_interaction(bar: usize, keyboard: Option<u8>, calibrating: bool, ctrl_down: bool, hovered: bool) -> bool {
    let panel_bar = (8..=10).contains(&bar);
    let keyboard_bar = panel_bar && matches!(keyboard, Some(0..=2));
    let expanded_only = (15..=42).contains(&bar);
    (expanded_only && !ctrl_down && !(calibrating && matches!(bar, 15 | 42)))
        || (calibrating && !keyboard_bar && (bar == 6 || (8..=14).contains(&bar) || (16..=41).contains(&bar)))
        || (!ctrl_down && hovered && bar >= 4 && !panel_bar)
}

#[cfg(test)]
mod tests {
    use super::hide_for_interaction;

    #[test]
    fn compact_mode_hides_only_the_drawer_and_keeps_calibration_accessible() {
        for bar in 15..=42 {
            assert!(hide_for_interaction(bar, None, false, false, false));
            assert!(!hide_for_interaction(bar, None, false, true, false));
        }
        for bar in [4, 5, 6, 7] {
            assert!(!hide_for_interaction(bar, None, false, false, false));
        }
        for bar in [15, 42] {
            assert!(!hide_for_interaction(bar, None, true, false, false));
        }
    }

    #[test]
    fn keyboard_bars_are_not_hidden_by_hover_without_ctrl_or_by_calibration() {
        for bar in 8..=10 {
            for phase in 0..=2 {
                assert!(!hide_for_interaction(bar, Some(phase), false, false, true));
                assert!(!hide_for_interaction(bar, Some(phase), true, false, true));
            }
        }
        assert!(hide_for_interaction(8, Some(3), true, false, true));
        assert!(hide_for_interaction(5, None, false, false, true));
        assert!(!hide_for_interaction(5, None, false, true, true));
        assert!(hide_for_interaction(11, Some(1), true, true, false));
    }
}

#[cfg(windows)]
mod platform {
    use windows_sys::Win32::{Foundation::*, Graphics::Gdi::*, UI::WindowsAndMessaging::*};
    use windows_sys::Win32::Graphics::Dwm::DwmFlush;
    use super::{hide_for_interaction, Command, Hud, State};
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_CONTROL};
    unsafe extern "system" fn control_proc(h:HWND,msg:u32,wp:WPARAM,lp:LPARAM)->LRESULT {
        match msg {
            WM_MOUSEACTIVATE => return MA_NOACTIVATE as LRESULT,
            WM_LBUTTONUP => { SetWindowLongPtrW(h,GWLP_USERDATA,1); return 0; }
            WM_NCHITTEST => return HTCLIENT as LRESULT,
            WM_LBUTTONDOWN => return 0,
            _ => {}
        }
        DefWindowProcW(h,msg,wp,lp)
    }
    fn rounded(p:&mut tiny_skia::Pixmap,x:f32,y:f32,w:f32,h:f32,r:f32,color:[u8;4]) {
        let mut b=tiny_skia::PathBuilder::new();b.move_to(x+r,y);b.line_to(x+w-r,y);b.quad_to(x+w,y,x+w,y+r);b.line_to(x+w,y+h-r);b.quad_to(x+w,y+h,x+w-r,y+h);b.line_to(x+r,y+h);b.quad_to(x,y+h,x,y+h-r);b.line_to(x,y+r);b.quad_to(x,y,x+r,y);b.close();
        if let Some(path)=b.finish(){let mut paint=tiny_skia::Paint::default();paint.set_color_rgba8(color[0],color[1],color[2],color[3]);p.fill_path(&path,&paint,tiny_skia::FillRule::Winding,tiny_skia::Transform::identity(),None);}
    }
    unsafe fn present(bar: HWND, i: usize, x:i32,y:i32,w:i32,t:i32,state:State,seconds:u64,notice:Option<&str>,panel:Option<(u8,bool)>,hud:Option<Hud<'_>>) -> bool {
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
        if old.is_null() || old as isize == -1 { DeleteDC(dc); DeleteObject(bitmap); return false; }
        let pixels=std::slice::from_raw_parts_mut(bits as *mut u32,(w as usize)*(t as usize));
        pixels.fill(match i {18=>0xff48d9b0,19=>0xff60a5fa,16=>0xff253244,17=>0xff48d9b0,15=>0xff101720,11..=14=>0xffffa52e,8=>0xff202936,9=>if panel.is_some_and(|(p,a)|p==2 || (p==0 && a)){0xff186957}else{0xff35404d},10=>0xff35404d,4=>0xff10151f,6=>0xff644d23,7=>0,5=>if state==State::Running {0xff644d23} else {0xff186957},_=>match state {State::Running=>0xff48d9b0,State::Paused=>0xfff5be5a,State::Stopped=>0xff8995a3}});
        if matches!(i, 4 | 5 | 15..=17 | 42) {
            let active = hud.is_some_and(|h| h.engagement);
            let bg = match i {
                5 if state == State::Running => [91, 62, 33, 255],
                5 => [23, 86, 73, 255],
                17 if active => [25, 99, 81, 255],
                16 | 17 | 42 => [35, 48, 66, 255],
                _ => [16, 24, 36, 255],
            };
            if let Some(mut surface) = tiny_skia::Pixmap::new(w as u32,t as u32) {
                rounded(&mut surface,0.0,0.0,w as f32,t as f32,9.0,bg);
                if i == 4 {
                    let accent = match state {
                        State::Running => [83, 222, 179, 255],
                        State::Paused => [248, 191, 94, 255],
                        State::Stopped => [147, 161, 181, 255],
                    };
                    rounded(&mut surface,12.0,14.0,8.0,8.0,4.0,accent);
                }
                for (dst,src) in pixels.iter_mut().zip(surface.data().as_chunks::<4>().0) {
                    *dst=u32::from_le_bytes([src[2],src[1],src[0],src[3]]);
                }
            }
            SetBkMode(dc, TRANSPARENT as i32);
            let line = |text: &str, left, top, right, height, size: i32, weight, color, align| {
                let face: Vec<u16> = "Segoe UI".encode_utf16().chain(Some(0)).collect();
                let font = CreateFontW(-size,0,0,0,weight,0,0,0,1,0,0,4,0,face.as_ptr());
                let old_font = if font.is_null() { std::ptr::null_mut() } else { SelectObject(dc,font) };
                let mut rect = RECT {left,top,right,bottom:top+height};
                let wide: Vec<u16> = text.encode_utf16().collect();
                SetTextColor(dc,color);
                DrawTextW(dc,wide.as_ptr(),wide.len() as i32,&mut rect,
                    DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS | DT_NOPREFIX | align);
                if !old_font.is_null() { SelectObject(dc,old_font); }
                if !font.is_null() { DeleteObject(font); }
            };
            let white = 0x00f8f3ed;
            let muted = 0x00dac6b3;
            let mint = 0x00b3de53;
            if i == 4 {
                let title = match state {
                    State::Paused => "Pause",
                    State::Stopped => "Arrêt",
                    _ if hud.is_some_and(|h| h.combat_pending) => "Combat",
                    _ if active => "Recherche",
                    _ => "Observation",
                };
                line(title,27,5,129,24,16,600,white,DT_LEFT);
                let time = format!("{:02}:{:02}:{:02}",seconds/3600,(seconds/60)%60,seconds%60);
                line(&time,130,5,205,24,14,400,muted,DT_RIGHT);
                line("CTRL",210,5,w-12,24,12,600,mint,DT_RIGHT);
                let status = hud.map_or("", |h| h.block_reason.unwrap_or(h.notice));
                let status = if state != State::Running && !hud.is_some_and(|h| h.calibrating) {
                    "Maintenir Ctrl pour les commandes"
                } else { status };
                line(status,12,29,w-10,23,14,400,muted,DT_LEFT);
            } else if i == 15 {
                let spells = hud.map_or(0, |h| h.invocation_mask.count_ones());
                let info = if hud.is_some_and(|h| h.calibrating) {
                    hud.map_or("", |h| h.notice).to_owned()
                } else if let Some(count) = hud.and_then(|h| h.monster_count) {
                    format!("{count} silhouettes   ·   {spells} sorts cochés")
                } else {
                    format!("Invocations   ·   {spells} sorts cochés")
                };
                line(&info,12,0,w-10,t,14,600,mint,DT_LEFT);
            } else if i != 5 {
                let label = match i {
                    16 => "Confirmer la fin",
                    17 if active => "Désarmer",
                    17 => "Armer",
                    _ if hud.is_some_and(|h| h.calibrating) => "Annuler la calibration",
                    _ => "Calibrer les sorts",
                };
                line(label,6,0,w-6,t,14,600,white,DT_CENTER);
            }
            GdiFlush();
            // GDI clears alpha under text. Preserve the antialiased corners.
            for yy in 0..t {
                for xx in 6..w-6 {
                    if yy >= 3 && yy < t-3 { pixels[(yy*w+xx) as usize] |= 0xff000000; }
                }
            }
        }
        if (18..=41).contains(&i) {
            let mask=hud.map_or(0,|h|h.invocation_mask);
            let active=mask&(1u32<<(i-18))!=0;
            pixels.fill(if active{0xff48d9b0}else{0xff536073});
            let icon=hud.and_then(|h|h.icons.get(i-18)).map(String::as_str).unwrap_or("");
            for yy in 2..t-2 {for xx in 2..w-2 {
                let k=((yy-2)*21+xx-2) as usize*6;
                let rgb=icon.get(k..k+6).and_then(|v|u32::from_str_radix(v,16).ok()).unwrap_or(0x253244);
                pixels[(yy*w+xx) as usize]=0xff000000|rgb;
            }}
            for p in pixels.iter_mut(){*p|=0xff000000;}
        }
        if i>=43 {
            pixels.fill(0);
            for yy in 0..t {for xx in 0..w {if xx<2||yy<2||xx>=w-2||yy>=t-2 {pixels[(yy*w+xx) as usize]=0xff48d9b0;}}}
        }
        if i==5 {
            for yy in 0..t { for xx in 0..w {
                let dx=xx-w/2; let dy=yy-t/2;
                let mark=if state==State::Running {dy.abs()<=6 && (2..=4).contains(&dx.abs())} else {dx>=-5 && dx<=6 && dy.abs()<= (6-dx)/2};
                if mark {pixels[(yy*w+xx) as usize]=0xfff7ede5;}
            }}
        }
        if i==6 {
            SetBkMode(dc,TRANSPARENT as i32);SetTextColor(dc,0x00ffffff);
            let text:Vec<u16>=notice.unwrap_or("").encode_utf16().collect();
            TextOutW(dc,8,8,text.as_ptr(),text.len() as i32);GdiFlush();
            for p in pixels.iter_mut() { *p |= 0xff000000; }
        }
        if i==7 {for yy in 0..t {for xx in 0..w {let dx=xx-w/2;let dy=yy-t/2;let d=dx*dx+dy*dy;if (225..=324).contains(&d) || (dx.abs()<=1 && dy.abs()<=5) || (dy.abs()<=1 && dx.abs()<=5) {pixels[(yy*w+xx) as usize]=0xfff5be5a;}}}}
        if (8..=10).contains(&i) {
            let (phase,active)=panel.unwrap_or((0,false));
            let accent=if phase==3 || (phase==0 && !active){0xfff5be5a}else{0xff48d9b0};
            let enabled=phase==2 || active;
            let radius=if i==8 {16}else{9};
            let bg=if i==8 {0xff111a26}else if i==9 && enabled {0xff205e50}else{0xff253344};
            for yy in 0..t {for xx in 0..w {
                let dx=(radius-xx).max(xx-(w-1-radius)).max(0);
                let dy=(radius-yy).max(yy-(t-1-radius)).max(0);
                let d=dx*dx+dy*dy;
                pixels[(yy*w+xx) as usize]=if d>radius*radius {0}else if d>(radius-1)*(radius-1) || xx==0 || yy==0 || xx==w-1 || yy==t-1 {0xff34465a}else{bg};
            }}
            if i==8 {
                for yy in 18..62 {for xx in 20..64 {
                    let dx=xx-42;let dy=yy-40;
                    if dx*dx+dy*dy<=21*21 {pixels[(yy*w+xx) as usize]=0xff263647;}
                    if phase==3 {if dy.abs()<=9 && (3..=6).contains(&dx.abs()){pixels[(yy*w+xx) as usize]=accent;}}
                    else if dx.abs()<=11 && dy.abs()<=7 && (dx.abs()>=10 || dy.abs()>=6 || (dy==0 && dx%4==0)){pixels[(yy*w+xx) as usize]=accent;}
                }}
                if phase!=3 {for xx in 20..w-20 {pixels[(78*w+xx) as usize]=0xff34465a;}}
            }
            SetBkMode(dc,TRANSPARENT as i32);
            let draw=|line:&str,x:i32,y:i32,size:i32,weight:i32,color:u32| {
                let face:Vec<u16>="Segoe UI".encode_utf16().chain(Some(0)).collect();
                let font=CreateFontW(-size,0,0,0,weight,0,0,0,1,0,0,4,0,face.as_ptr());
                let previous=if font.is_null(){std::ptr::null_mut()}else{SelectObject(dc,font)};
                SetTextColor(dc,color);
                let text:Vec<u16>=line.encode_utf16().collect();
                TextOutW(dc,x,y,text.as_ptr(),text.len() as i32);
                if !previous.is_null(){SelectObject(dc,previous);}if !font.is_null(){DeleteObject(font);}
            };
            if i==8 {
                draw("OSAFARM  /  DIAGNOSTIC",80,17,12,600,0x00aeb3a4);
                draw("Test clavier (facultatif)",80,35,23,600,0x00f5f2ed);
                draw(match phase {2=>"L'inventaire s'est-il ouvert ?",1=>"Test clavier en cours...",_=>if active {"Fenêtre disponible : test possible"}else{"Fenêtre indisponible"}},20,91,16,600,if active {0x00b0d948}else{0x005abef5});
                draw(match phase {2=>"Confirmez uniquement si le test a réussi.",1=>"Envoi de la touche I",_=>"Ce test ne bloque pas l’automatisation."},20,116,14,400,0x00c5b9aa);
            }else{
                draw(if i==9 {if phase==2 {"Oui, valider"}else{"Tester le clavier (I)"}}else if phase==2 {"Non, réessayer"}else{"Annuler"},16,10,16,600,if i==9 && !enabled {0x009b9286}else{0x00f5f2ed});
            }
            GdiFlush();
            for yy in 0..t {for xx in 0..w {let dx=(radius-xx).max(xx-(w-1-radius)).max(0);let dy=(radius-yy).max(yy-(t-1-radius)).max(0);let p=&mut pixels[(yy*w+xx) as usize];if dx*dx+dy*dy>radius*radius {*p=0;}else{*p|=0xff000000;}}}
        }
        let dest=POINT{x,y}; let src=POINT{x:0,y:0}; let size=SIZE{cx:w,cy:t};
        let blend=BLENDFUNCTION{BlendOp:0,BlendFlags:0,SourceConstantAlpha:255,AlphaFormat:1};
        let ok=UpdateLayeredWindow(bar,std::ptr::null_mut(),&dest,&size,dc,&src,0,&blend,ULW_ALPHA)!=0;
        SelectObject(dc,old); DeleteObject(bitmap); DeleteDC(dc);
        ok
    }
    pub struct Outline { group_bars:Vec<HWND>, group_signature:Vec<(i32,i32,i32,i32,bool)>, bars: [HWND; 67], geometry: [Option<(i32,i32,i32,i32)>; 67], visual: Option<(State,u64)>, hover_hidden: bool, notice:Option<String>, panel:Option<(u8,bool)>, hud:Option<(String,Option<usize>,bool,u32,bool,bool)>, icons:Vec<String> }
    impl Default for Outline {
        fn default() -> Self { Self { group_bars:Vec::new(), group_signature:Vec::new(), bars: [std::ptr::null_mut(); 67], geometry: [None; 67], visual:None, hover_hidden:false, notice:None,panel:None,hud:None,icons:Vec::new() } }
    }
    impl Outline {
        pub fn hide(&mut self) {
            unsafe { for h in self.bars { if !h.is_null() { SetWindowLongPtrW(h,GWLP_USERDATA,0); ShowWindow(h, SW_HIDE); } } for h in self.group_bars.drain(..){DestroyWindow(h);} }
            self.group_signature.clear();self.geometry = [None; 67]; self.visual=None; self.hover_hidden=false;self.notice=None;self.panel=None;
        }
        pub fn command(&mut self)->Option<Command> {
            unsafe {
                let mut result=None;
                for i in [5,9,10,16,17].into_iter().chain(18..43) {
                    let h=self.bars[i];
                    if !h.is_null() && GetWindowLongPtrW(h,GWLP_USERDATA)!=0 {
                        SetWindowLongPtrW(h,GWLP_USERDATA,0);
                        if self.geometry[i].is_some() {result=match i {42=>Some(Command::CalibrateSpells),18..=41=>Some(Command::InvocationSlot(i-18)),17=>Some(Command::CombatAuto),16=>Some(Command::ConfirmEnd),9=>Some(Command::KeyboardYes),10=>Some(Command::KeyboardNo),_=>self.visual.map(|(state,_)|if state==State::Running {Command::Pause} else {Command::Start})};}
                    }
                }
                result
            }
        }
        pub fn update(&mut self, target: Option<isize>, state:State, seconds:u64,notice:Option<&str>,marker:Option<(i32,i32)>,keyboard:Option<u8>,bounds:Option<crate::vision::PanelRect>,hud:Hud<'_>,manual:bool,groups:&[crate::farming::Group]) {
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
                let logo_fits = w >= 336 && t >= 104;
                let mut point=POINT{x:0,y:0};
                let marker_ok=if let Some((x,y))=marker {point=POINT{x,y};ClientToScreen(h,&mut point)!=0} else {false};
                let panel=keyboard.map(|p|(p,true));
                let ph=if matches!(keyboard,Some(3)){108}else if matches!(keyboard,Some(1)){154}else{206};
                let cx=r.left+(w-440)/2;let cy=r.top+(t-ph)/2;
                let mut origin=POINT{x:0,y:0};let origin_ok=ClientToScreen(h,&mut origin)!=0;let bounds_ok=bounds.is_some() && origin_ok;
                let (bx,by,bw,bh)=bounds.unwrap_or((0,0,4,4));let bx=bx+origin.x;let by=by+origin.y;
                let mut positions=vec![(r.left,r.top,w,2),(r.left,r.bottom-2,w,2),(r.left,r.top,2,t),(r.right-2,r.top,2,t),(r.left+12,r.top+36,266,56),(r.left+282,r.top+36,42,56),(r.left+12,r.top+274,420,32),(point.x-20,point.y-20,40,40),(cx,cy,440,ph),(cx+20,cy+150,194,40),(cx+226,cy+150,194,40),(bx,by,bw,4),(bx,by+bh-4,bw,4),(bx,by,4,bh),(bx+bw-4,by,4,bh),(r.left+12,r.top+96,312,32),(r.left+170,r.top+132,154,34),(r.left+12,r.top+132,if hud.combat_pending {154}else{312},34)];
                for n in 0..24 {positions.push((r.left+12+(n%12)*26,r.top+208+(n/12)*26,25,25));}
                positions.push((r.left+12,r.top+170,312,34));
                let grid=hud.spell_rect.filter(|_|origin_ok);
                for n in 0..24 {if let Some((l,t,r,b))=grid {let (l,t,r,b)=(l as i32,t as i32,r as i32,b as i32);let col=n%12;let row=n/12;let x=l+col*(r-l)/12;let y=t+row*(b-t)/2;let xx=l+(col+1)*(r-l)/12;let yy=t+(row+1)*(b-t)/2;positions.push((origin.x+x,origin.y+y,xx-x,yy-y));}else{positions.push((r.left,r.top,1,1));}}
                let mut cursor:POINT=std::mem::zeroed();
                let cursor_ok=GetCursorPos(&mut cursor)!=0;
                let ctrl_down=GetAsyncKeyState(VK_CONTROL as i32)<0;
                if ctrl_down { self.hover_hidden=false; }
                else if cursor_ok {
                    self.hover_hidden=cursor.x>=r.left+8 && cursor.x<r.left+324 && cursor.y>=r.top+32 && cursor.y<r.top+94;
                }
                let hud_hidden=!ctrl_down&&!hud.calibrating&&cursor_ok&&cursor.x>=r.left+12&&cursor.x<r.left+324&&cursor.y>=r.top+94&&cursor.y<r.top+260;
                let calibrating=hud.calibrating;
                let banner_text=hud.block_reason.unwrap_or(hud.notice);
                let hud_changed=self.hud.as_ref().map_or(true,|(notice,count,engagement,mask,calibrating,combat)|*combat!=hud.combat_pending||notice!=banner_text||*count!=hud.monster_count||*engagement!=hud.engagement||*mask!=hud.invocation_mask||*calibrating!=hud.calibrating);
                let icons_changed=self.icons.as_slice()!=hud.icons;
                let mut changed=false;
                let mut complete=true;
                let visual_changed=self.visual!=Some((state,seconds));
                let state_changed=self.visual.map(|v|v.0)!=Some(state);
                for (i,(x,y,w,t)) in positions.into_iter().enumerate() {
                    let hovered=cursor_ok&&cursor.x>=x&&cursor.x<x+w&&cursor.y>=y&&cursor.y<y+t;
                    if (i>=43 && (grid.is_none() || !ctrl_down || calibrating)) || hide_for_interaction(i,keyboard,calibrating,ctrl_down,hovered) || (hud_hidden&&(15..=42).contains(&i)&&!(calibrating&&i==15)) || ((18..=42).contains(&i) && (r.right-r.left<336 || r.bottom-r.top<270)) || ((11..=14).contains(&i) && !bounds_ok) || ((15..=17).contains(&i) && (r.right-r.left<336 || r.bottom-r.top<260)) || (i==16 && !hud.combat_pending) || ((8..=10).contains(&i) && (panel.is_none() || r.right-r.left<440 || r.bottom-r.top<ph || (i>=9 && matches!(keyboard,Some(1)|Some(3))))) || (i==7 && !marker_ok) || ((i==4 || i==5) && (!logo_fits || self.hover_hidden)) || (i==6 && (notice.is_none() || r.right-r.left<432 || r.bottom-r.top<308)) {
                        if self.geometry[i].take().is_some() { let bar=self.bars[i]; SetWindowLongPtrW(bar,GWLP_USERDATA,0); ShowWindow(bar, SW_HIDE); changed=true; }
                        continue;
                    }
                    if self.bars[i].is_null() {
                        self.bars[i]=CreateWindowExW(WS_EX_LAYERED|WS_EX_NOACTIVATE|WS_EX_TOOLWINDOW|if !([5,9,10,16,17].contains(&i)||(18..=42).contains(&i)) {WS_EX_TRANSPARENT} else {0}, if !([5,9,10,16,17].contains(&i)||(18..=42).contains(&i)) {class.as_ptr()} else {controls.as_ptr()}, std::ptr::null(), WS_POPUP, x,y,w,t,std::ptr::null_mut(),std::ptr::null_mut(),std::ptr::null_mut(),std::ptr::null());
                        if self.bars[i].is_null() { complete=false; continue; }
                        if i>=4 {let _=SetWindowDisplayAffinity(self.bars[i],0x11);}
                        
                    }
                    let bar=self.bars[i];
                    if self.geometry[i] == Some((x,y,w,t)) && !(i==4 && visual_changed) && !state_changed && !(([4,15,17].contains(&i)||(18..=42).contains(&i)) && hud_changed) && !((18..=41).contains(&i)&&icons_changed) && !(i==6 && self.notice.as_deref()!=notice) && !((8..=10).contains(&i) && self.panel!=panel) { continue; }
                    if !present(bar,i,x,y,w,t,state,seconds,notice,panel,Some(hud)) || SetWindowPos(bar, HWND_TOPMOST,x,y,w,t,SWP_NOACTIVATE|SWP_SHOWWINDOW)==0 {
                        SetWindowLongPtrW(bar,GWLP_USERDATA,0); ShowWindow(bar,SW_HIDE); self.geometry[i]=None; complete=false; continue;
                    }
                    self.geometry[i] = Some((x,y,w,t));
                    changed=true;
                }
                let signature:Vec<_>=groups.iter().take(if origin_ok {20}else{0}).map(|g|(g.x+origin.x,g.y+origin.y,g.width,g.height,manual||g.level>0&&g.xp>0)).collect();
                if signature!=self.group_signature {self.group_signature=signature;
                for &bar in &self.group_bars {DestroyWindow(bar);} self.group_bars.clear();
                if origin_ok {
                    for (n,g) in groups.iter().take(20).enumerate(){
                        let x=origin.x+g.x-g.width/2;let y=origin.y+g.y;
                        let good=g.level>0&&g.xp>0;
                        let color=if good&&n==0{0x00ffd065}else if good{0x0048d9b0}else{0x00ffa52e};
                        let colorref=((color&255)<<16)|(color&0xff00)|((color>>16)&255);
                        
                        let regions=if manual{vec![(y,g.height,18)]}else{vec![(y,g.height,if good{0}else{11})]};
                        for (ry,rh,kind) in regions{if rh<3{continue;}for (xx,yy,ww,hh) in [(x,ry,g.width,3),(x,ry+rh-3,g.width,3),(x,ry,3,rh),(x+g.width-3,ry,3,rh)]{
                            let bar=CreateWindowExW(WS_EX_LAYERED|WS_EX_NOACTIVATE|WS_EX_TOOLWINDOW|WS_EX_TRANSPARENT,class.as_ptr(),std::ptr::null(),WS_POPUP,xx,yy,ww,hh,std::ptr::null_mut(),std::ptr::null_mut(),std::ptr::null_mut(),std::ptr::null());
                            if !bar.is_null(){let _=SetWindowDisplayAffinity(bar,0x11);if present(bar,kind,xx,yy,ww,hh,if n==0{State::Paused}else{State::Running},0,None,None,None)&&SetWindowPos(bar,HWND_TOPMOST,xx,yy,ww,hh,SWP_NOACTIVATE|SWP_SHOWWINDOW)!=0{self.group_bars.push(bar);}else{DestroyWindow(bar);self.group_signature.clear();}let _=colorref;}else{self.group_signature.clear();}
                        }}
                    }
                }
                }
                if complete { self.visual=Some((state,seconds)); self.notice=notice.map(str::to_owned);self.panel=panel;if hud_changed{self.hud=Some((banner_text.into(),hud.monster_count,hud.engagement,hud.invocation_mask,hud.calibrating,hud.combat_pending));}if icons_changed{self.icons=hud.icons.to_vec();} }
                if changed { let _=DwmFlush(); }
            }
        }
    }
    impl Drop for Outline { fn drop(&mut self) { unsafe { for h in self.bars { if !h.is_null() { DestroyWindow(h); } } for &h in &self.group_bars{DestroyWindow(h);} } } }
}
#[cfg(not(windows))]
mod platform {
    #[derive(Default)] pub struct Outline;
    impl Outline { pub fn update(&mut self, _: Option<isize>, _:super::State, _:u64, _:Option<&str>, _:Option<(i32,i32)>,_:Option<u8>,_:Option<crate::vision::PanelRect>,_:super::Hud<'_>,_:bool,_:&[crate::farming::Group]) {} pub fn command(&mut self)->Option<super::Command> {None} pub fn hide(&mut self) {} }
}
pub use platform::Outline;
