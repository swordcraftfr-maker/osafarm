#[derive(Clone, Copy)]
pub enum Command { Start, Pause, KeyboardYes, KeyboardNo, RefreshCharacter, CombatAuto }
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
    unsafe fn present(bar: HWND, i: usize, x:i32,y:i32,w:i32,t:i32,state:State,seconds:u64,notice:Option<&str>,panel:Option<(u8,bool)>,stats:Option<&str>) -> bool {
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
        pixels.fill(match i {18=>0xff48d9b0,19=>0xff60a5fa,16=>0xff253244,17=>0xff48d9b0,15=>0xff101720,11..=14=>0xffffa52e,8=>0xff202936,9=>if panel.is_some_and(|(p,a)|p==2 || (p==0 && a)){0xff186957}else{0xff35404d},10=>0xff35404d,4=>0xff10151f,6=>0xff644d23,7=>0,5=>if state==State::Running {0xff644d23} else {0xff186957},_=>match state {State::Running=>0xff48d9b0,State::Paused=>0xfff5be5a,State::Stopped=>0xff8995a3}});
        if (15..=17).contains(&i) {
            if let Some(mut surface)=tiny_skia::Pixmap::new(w as u32,t as u32){
                let bg=if i==15{[16,23,32,255]}else if i==16{[37,50,68,255]}else{[72,217,176,255]};
                rounded(&mut surface,0.0,0.0,w as f32,t as f32,10.0,bg);
                if i==15 {for n in 0..6{rounded(&mut surface,10.0+(n%3) as f32*98.0,48.0+(n/3) as f32*78.0,92.0,72.0,9.0,[28,38,51,255]);}rounded(&mut surface,8.0,207.0,296.0,76.0,9.0,[28,38,51,255]);}
                for (dst,src) in pixels.iter_mut().zip(surface.data().chunks_exact(4)){*dst=u32::from_le_bytes([src[2],src[1],src[0],src[3]]);}
            }
        }
        if i==15 {
            let parts:Vec<&str>=stats.unwrap_or("").split('|').collect();
            let labels=["Vitalité","Force","Intelligence","Chance","Agilité","Sagesse"];
            let colors=[0xffef5264,0xffc5a35b,0xffff9848,0xff65caff,0xff8bc76c,0xffb090ed];
            let mut values=Vec::new();for line in parts.iter().skip(1).take(3){for v in line.split_whitespace().skip(1).step_by(2){values.push(v);}}
            for n in 0..6 {let xx=10+(n%3) as i32*98;let yy=48+(n/3) as i32*78;
                // Original elemental line icons, antialiased by 4x coverage.
                let paths: &[&[(i32,i32)]] = &[&[(12,21),(3,12),(2,8),(4,4),(8,3),(12,7),(16,3),(20,4),(22,8),(21,12),(12,21)],&[(2,21),(10,4),(22,21),(2,21),(-1,-1),(7,10),(10,13),(13,9)],&[(12,2),(13,8),(17,5),(21,13),(20,18),(16,22),(8,22),(4,18),(3,13),(8,7),(8,13),(12,9),(12,2),(-1,-1),(12,21),(9,17),(12,13),(15,17),(12,21)],&[(12,2),(5,11),(3,15),(4,19),(8,22),(16,22),(20,19),(21,15),(19,11),(12,2),(-1,-1),(7,15),(7,18),(10,19)],&[(2,8),(15,8),(18,7),(19,5),(18,3),(15,3),(13,5),(-1,-1),(2,12),(20,12),(22,14),(21,16),(18,16),(-1,-1),(2,16),(11,16),(14,18),(13,21),(10,21)],&[(12,5),(9,2),(5,3),(4,6),(2,9),(3,13),(2,16),(5,20),(9,21),(12,18),(15,21),(19,20),(22,16),(21,13),(22,9),(20,6),(19,3),(15,2),(12,5),(12,18),(-1,-1),(5,7),(8,8),(8,12),(5,14),(-1,-1),(19,7),(16,8),(16,12),(19,14),(-1,-1),(8,16),(12,14),(16,16)]];
                GdiFlush();
                for iy in 0..24 {for ix in 0..24 {
                    let mut coverage=0u32;
                    for sy in 0..4 {for sx in 0..4 {
                        let px=ix as f32+(sx as f32+0.5)/4.0;let py=iy as f32+(sy as f32+0.5)/4.0;
                        if paths[n].windows(2).any(|seg|{let (a,b)=(seg[0],seg[1]);if a.0<0||b.0<0{return false;}let (ax,ay)=(a.0 as f32,a.1 as f32);let (dx,dy)=(b.0 as f32-ax,b.1 as f32-ay);let q=((px-ax)*dx+(py-ay)*dy)/(dx*dx+dy*dy).max(0.001);let q=q.clamp(0.0,1.0);(px-ax-q*dx).powi(2)+(py-ay-q*dy).powi(2)<=1.15}){coverage+=1;}
                    }}
                    let index=((yy+5+iy)*w+xx+34+ix) as usize;let bg=pixels[index];let fg=colors[n];let mut out=0xff000000;
                    for shift in [0,8,16]{out|=((((bg>>shift)&255)*(16-coverage)+((fg>>shift)&255)*coverage)/16)<<shift;}
                    pixels[index]=out;
                }}
            }
            SetBkMode(dc,TRANSPARENT as i32);
            let face:Vec<u16>="Segoe UI".encode_utf16().chain(Some(0)).collect();let font=CreateFontW(-15,0,0,0,600,0,0,0,1,0,0,4,0,face.as_ptr());
            let oldfont=if !font.is_null(){SelectObject(dc,font)}else{std::ptr::null_mut()};
            SetTextColor(dc,0x00ffffff);let name:Vec<u16>=parts.first().copied().unwrap_or("Personnage").encode_utf16().take(19).collect();TextOutW(dc,12,10,name.as_ptr(),name.len() as i32);
            for n in 0..6 {let xx=10+(n%3) as i32*98;let yy=48+(n/3) as i32*78;
                SetTextColor(dc,0x00b8b8b8);let label:Vec<u16>=labels[n].encode_utf16().collect();let mut rect=RECT{left:xx,top:yy+49,right:xx+92,bottom:yy+70};DrawTextW(dc,label.as_ptr(),label.len() as i32,&mut rect,DT_CENTER|DT_SINGLELINE|DT_END_ELLIPSIS);
                SetTextColor(dc,0x00ffffff);let value:Vec<u16>=values.get(n).copied().unwrap_or("?").encode_utf16().collect();let mut rect=RECT{left:xx,top:yy+29,right:xx+92,bottom:yy+49};DrawTextW(dc,value.as_ptr(),value.len() as i32,&mut rect,DT_CENTER|DT_SINGLELINE);
            }
            SetTextColor(dc,0x00b0d948);let heading:Vec<u16>="ANALYSE DES GROUPES".encode_utf16().collect();TextOutW(dc,12,212,heading.as_ptr(),heading.len() as i32);SetTextColor(dc,0x00b8b8b8);let msg:Vec<u16>=parts.get(4).copied().unwrap_or("En attente").encode_utf16().collect();let mut rect=RECT{left:12,top:234,right:300,bottom:260};DrawTextW(dc,msg.as_ptr(),msg.len() as i32,&mut rect,DT_WORDBREAK|DT_END_ELLIPSIS);let keyboard:Vec<u16>=parts.get(5).copied().unwrap_or("Clavier non validé").encode_utf16().collect();TextOutW(dc,12,260,keyboard.as_ptr(),keyboard.len() as i32);if !font.is_null(){SelectObject(dc,oldfont);DeleteObject(font);}GdiFlush();for p in pixels.iter_mut(){if *p!=0{*p|=0xff000000;}}
        }
        if i==16 || i==17 {SetBkMode(dc,TRANSPARENT as i32);SetTextColor(dc,if i==17{0x001e2510}else{0x00ffffff});let face:Vec<u16>="Segoe UI".encode_utf16().chain(Some(0)).collect();let font=CreateFontW(-14,0,0,0,600,0,0,0,1,0,0,4,0,face.as_ptr());let oldfont=if !font.is_null(){SelectObject(dc,font)}else{std::ptr::null_mut()};let text:Vec<u16>=(if i==17 {if stats.is_some_and(|s|s.ends_with("|1")){"Engagement : ON"}else{"Engagement : OFF"}}else{"Actualiser"}).encode_utf16().collect();TextOutW(dc,if i==17{72}else{15},if i==17{10}else{5},text.as_ptr(),text.len() as i32);if !font.is_null(){SelectObject(dc,oldfont);DeleteObject(font);}GdiFlush();for p in pixels.iter_mut(){*p|=0xff000000;}}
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
            let count=stats.and_then(|s|s.split('|').nth(7)).unwrap_or("?");
            let hint:Vec<u16>=format!("Monstres : {count}  |  CTRL").encode_utf16().collect();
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
                if !font.is_null(){SelectObject(dc,previous);DeleteObject(font);}
            };
            if i==8 {
                draw(if phase==3 {"OSAFARM  /  PAUSE AUTOMATIQUE"}else{"OSAFARM  /  CONFIGURATION"},80,17,12,600,0x00aeb3a4);
                draw(if phase==3 {"En attente du jeu"}else{"Validation du clavier"},80,35,23,600,0x00f5f2ed);
                if phase==3 {draw("Reprise automatique au retour du focus.",80,69,15,400,0x00c5b9aa);}
                else {
                    draw(match phase {2=>"L'inventaire s'est-il ouvert ?",1=>"Test clavier en cours...",_=>if active {"Jeu actif : test disponible"}else{"Fenêtre inactive : activez le jeu"}},20,91,16,600,if active {0x00b0d948}else{0x005abef5});
                    draw(match phase {2=>"Confirmez uniquement si le test a réussi.",1=>"Envoi de la touche I",_=>"Vérifiez les commandes avant de continuer."},20,116,14,400,0x00c5b9aa);
                }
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
    pub struct Outline { group_bars:Vec<HWND>, group_signature:Vec<(i32,i32,i32,i32,bool)>, bars: [HWND; 18], geometry: [Option<(i32,i32,i32,i32)>; 18], visual: Option<(State,u64)>, hover_hidden: bool, notice:Option<String>, panel:Option<(u8,bool)>,stats:Option<String> }
    impl Default for Outline {
        fn default() -> Self { Self { group_bars:Vec::new(), group_signature:Vec::new(), bars: [std::ptr::null_mut(); 18], geometry: [None; 18], visual:None, hover_hidden:false, notice:None,panel:None,stats:None } }
    }
    impl Outline {
        pub fn hide(&mut self) {
            unsafe { for h in self.bars { if !h.is_null() { ShowWindow(h, SW_HIDE); } } for &h in &self.group_bars{ShowWindow(h,SW_HIDE);} }
            self.group_signature.clear();self.geometry = [None; 18]; self.visual=None; self.hover_hidden=false;self.notice=None;self.panel=None;
        }
        pub fn command(&mut self)->Option<Command> {
            unsafe {
                let mut result=None;
                for i in [5,9,10,16,17] {
                    let h=self.bars[i];
                    if !h.is_null() && GetWindowLongPtrW(h,GWLP_USERDATA)!=0 {
                        SetWindowLongPtrW(h,GWLP_USERDATA,0);
                        if self.geometry[i].is_some() {result=match i {17=>Some(Command::CombatAuto),16=>Some(Command::RefreshCharacter),9=>Some(Command::KeyboardYes),10=>Some(Command::KeyboardNo),_=>self.visual.map(|(state,_)|if state==State::Running {Command::Pause} else {Command::Start})};}
                    }
                }
                result
            }
        }
        pub fn update(&mut self, target: Option<isize>, state:State, seconds:u64,notice:Option<&str>,marker:Option<(i32,i32)>,keyboard:Option<u8>,bounds:Option<crate::vision::PanelRect>,stats:Option<&str>,manual:bool,groups:&[crate::farming::Group]) {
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
                let ph=if matches!(keyboard,Some(3)){108}else if matches!(keyboard,Some(1)){154}else{206};
                let cx=r.left+(w-440)/2;let cy=r.top+(t-ph)/2;
                let mut origin=POINT{x:0,y:0};let origin_ok=ClientToScreen(h,&mut origin)!=0;let bounds_ok=bounds.is_some() && origin_ok;
                let (bx,by,bw,bh)=bounds.unwrap_or((0,0,4,4));let bx=bx+origin.x;let by=by+origin.y;
                let positions=[(r.left,r.top,w,2),(r.left,r.bottom-2,w,2),(r.left,r.top,2,t),(r.right-2,r.top,2,t),(r.left+12,r.top+36,276,48),(r.left+290,r.top+36,28,48),(r.left+12,r.top+94,420,32),(point.x-20,point.y-20,40,40),(cx,cy,440,ph),(cx+20,cy+150,194,40),(cx+226,cy+150,194,40),(bx,by,bw,4),(bx,by+bh-4,bw,4),(bx,by,4,bh),(bx+bw-4,by,4,bh),(r.left+12,r.top+138,312,290),(r.left+210,r.top+145,106,28),(r.left+12,r.top+432,312,38)];
                let mut cursor:POINT=std::mem::zeroed();
                let cursor_ok=GetCursorPos(&mut cursor)!=0;
                let ctrl_down=GetAsyncKeyState(VK_CONTROL as i32)<0;
                if ctrl_down { self.hover_hidden=false; }
                else if cursor_ok {
                    self.hover_hidden=cursor.x>=r.left+8 && cursor.x<r.left+322 && cursor.y>=r.top+32 && cursor.y<r.top+88;
                }
                let hud_hidden=!ctrl_down&&cursor_ok&&cursor.x>=r.left+12&&cursor.x<r.left+324&&cursor.y>=r.top+138&&cursor.y<r.top+470;
                let mut changed=false;
                let mut complete=true;
                let visual_changed=self.visual!=Some((state,seconds));
                let state_changed=self.visual.map(|v|v.0)!=Some(state);
                for (i,(x,y,w,t)) in positions.into_iter().enumerate() {
                    if self.bars[i].is_null() {
                        self.bars[i]=CreateWindowExW(WS_EX_LAYERED|WS_EX_NOACTIVATE|WS_EX_TOOLWINDOW|if ![5,9,10,16,17].contains(&i) {WS_EX_TRANSPARENT} else {0}, if ![5,9,10,16,17].contains(&i) {class.as_ptr()} else {controls.as_ptr()}, std::ptr::null(), WS_POPUP, x,y,w,t,std::ptr::null_mut(),std::ptr::null_mut(),std::ptr::null_mut(),std::ptr::null());
                        if self.bars[i].is_null() { complete=false; continue; }
                        if i>=11 {let _=SetWindowDisplayAffinity(self.bars[i],0x11);}
                        
                    }
                    let bar=self.bars[i];
                    if ((11..=14).contains(&i) && !bounds_ok) || ((15..=17).contains(&i) && (hud_hidden || stats.is_none() || r.right-r.left<336 || r.bottom-r.top<480)) || ((8..=10).contains(&i) && (panel.is_none() || r.right-r.left<440 || r.bottom-r.top<ph || (i>=9 && matches!(keyboard,Some(1)|Some(3))))) || (i==7 && !marker_ok) || ((i==4 || i==5) && (!logo_fits || self.hover_hidden)) || (i==6 && (notice.is_none() || r.right-r.left<432 || r.bottom-r.top<136)) {
                        if self.geometry[i].take().is_some() { ShowWindow(bar, SW_HIDE); changed=true; }
                        continue;
                    }
                    if self.geometry[i] == Some((x,y,w,t)) && !(i==4 && visual_changed) && !state_changed && !([4,15,17].contains(&i) && self.stats.as_deref()!=stats) && !(i==6 && self.notice.as_deref()!=notice) && !((8..=10).contains(&i) && self.panel!=panel) { continue; }
                    if !present(bar,i,x,y,w,t,state,seconds,notice,panel,stats) { complete=false; continue; }
                    if SetWindowPos(bar, HWND_TOPMOST,x,y,w,t,SWP_NOACTIVATE|SWP_SHOWWINDOW)==0 { complete=false; continue; }
                    self.geometry[i] = Some((x,y,w,t));
                    changed=true;
                }
                let signature:Vec<_>=groups.iter().take(20).map(|g|(g.x+origin.x,g.y+origin.y,g.width,g.height,manual||g.level>0&&g.xp>0)).collect();
                if signature!=self.group_signature {self.group_signature=signature;
                for &bar in &self.group_bars {DestroyWindow(bar);} self.group_bars.clear();
                if ClientToScreen(h,&mut origin)!=0 {
                    for (n,g) in groups.iter().take(20).enumerate(){
                        let x=origin.x+g.x-g.width/2;let y=origin.y+g.y;
                        let good=g.level>0&&g.xp>0;
                        let color=if good&&n==0{0x00ffd065}else if good{0x0048d9b0}else{0x00ffa52e};
                        let colorref=((color&255)<<16)|(color&0xff00)|((color>>16)&255);
                        
                        let regions=if manual{vec![(y,g.height,18)]}else{vec![(y,g.height,if good{0}else{11})]};
                        for (ry,rh,kind) in regions{if rh<3{continue;}for (xx,yy,ww,hh) in [(x,ry,g.width,3),(x,ry+rh-3,g.width,3),(x,ry,3,rh),(x+g.width-3,ry,3,rh)]{
                            let bar=CreateWindowExW(WS_EX_LAYERED|WS_EX_NOACTIVATE|WS_EX_TOOLWINDOW|WS_EX_TRANSPARENT,class.as_ptr(),std::ptr::null(),WS_POPUP,xx,yy,ww,hh,std::ptr::null_mut(),std::ptr::null_mut(),std::ptr::null_mut(),std::ptr::null());
                            if !bar.is_null(){let _=SetWindowDisplayAffinity(bar,0x11);let _=present(bar,kind,xx,yy,ww,hh,if n==0{State::Paused}else{State::Running},0,None,None,None);let _=colorref;SetWindowPos(bar,HWND_TOPMOST,xx,yy,ww,hh,SWP_NOACTIVATE|SWP_SHOWWINDOW);self.group_bars.push(bar);}
                        }}
                    }
                }
                }
                if complete { self.visual=Some((state,seconds)); self.notice=notice.map(str::to_owned);self.panel=panel;self.stats=stats.map(str::to_owned); }
                if changed { let _=DwmFlush(); }
            }
        }
    }
    impl Drop for Outline { fn drop(&mut self) { unsafe { for h in self.bars { if !h.is_null() { DestroyWindow(h); } } for &h in &self.group_bars{DestroyWindow(h);} } } }
}
#[cfg(not(windows))]
mod platform {
    #[derive(Default)] pub struct Outline;
    impl Outline { pub fn update(&mut self, _: Option<isize>, _:super::State, _:u64, _:Option<&str>, _:Option<(i32,i32)>,_:Option<u8>,_:Option<crate::vision::PanelRect>,_:Option<&str>,_:bool,_:&[crate::farming::Group]) {} pub fn command(&mut self)->Option<super::Command> {None} }
}
pub use platform::Outline;
