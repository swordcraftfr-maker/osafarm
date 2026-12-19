use eframe::egui;
#[cfg(windows)]
pub fn capture(handle:Option<isize>)->Result<egui::ColorImage,String>{
 use windows_sys::Win32::{Foundation::*,Graphics::Gdi::*,UI::WindowsAndMessaging::*};
 let h=handle.ok_or("Selectionnez une fenetre")? as HWND;
 unsafe {
 let mut r:RECT=std::mem::zeroed();
 if IsWindow(h)==0 || IsIconic(h)!=0 || GetClientRect(h,&mut r)==0{return Err("Fenetre indisponible ou minimisee".into());}
 let (w,t)=(r.right-r.left,r.bottom-r.top);if w<=0||t<=0||w>8192||t>8192{return Err("Dimensions invalides".into());}
 let mut origin=POINT{x:0,y:0};
 if ClientToScreen(h,&mut origin)==0{return Err("Origine client indisponible".into());}
 let dc=GetDC(std::ptr::null_mut());if dc.is_null(){return Err("GetDC a echoue".into());}
 let mem=CreateCompatibleDC(dc);if mem.is_null(){ReleaseDC(std::ptr::null_mut(),dc);return Err("CreateCompatibleDC a echoue".into());}
 let bmp=CreateCompatibleBitmap(dc,w,t);if bmp.is_null(){DeleteDC(mem);ReleaseDC(std::ptr::null_mut(),dc);return Err("Bitmap indisponible".into());}
 let old=SelectObject(mem,bmp);let ok=BitBlt(mem,0,0,w,t,dc,origin.x,origin.y,SRCCOPY|CAPTUREBLT);SelectObject(mem,old);
 let mut info:BITMAPINFO=std::mem::zeroed();info.bmiHeader.biSize=std::mem::size_of::<BITMAPINFOHEADER>() as u32;info.bmiHeader.biWidth=w;info.bmiHeader.biHeight=-t;info.bmiHeader.biPlanes=1;info.bmiHeader.biBitCount=32;info.bmiHeader.biCompression=BI_RGB;
 let mut pixels=vec![0u8;w as usize*t as usize*4];let lines=GetDIBits(mem,bmp,0,t as u32,pixels.as_mut_ptr().cast(),&mut info,DIB_RGB_COLORS);DeleteObject(bmp);DeleteDC(mem);ReleaseDC(std::ptr::null_mut(),dc);
 if ok==0||lines!=t{return Err("Capture GDI impossible".into());}for p in pixels.chunks_exact_mut(4){p.swap(0,2);p[3]=255;}Ok(egui::ColorImage::from_rgba_unmultiplied([w as usize,t as usize],&pixels))
 }
}
#[cfg(windows)]
#[allow(dead_code)]
pub fn physical_click(handle:Option<isize>,x:i32,y:i32)->Result<String,String>{
 use windows_sys::Win32::{Foundation::*,Graphics::Gdi::ClientToScreen,UI::{WindowsAndMessaging::*,Input::KeyboardAndMouse::*}};
 let h=handle.ok_or("Selectionnez une fenetre")? as HWND;
 unsafe {let mut r:RECT=std::mem::zeroed();if IsWindow(h)==0||GetForegroundWindow()!=h||GetClientRect(h,&mut r)==0||x<0||y<0||x>=r.right||y>=r.bottom{return Err("Clic annule : jeu non actif ou coordonnees invalides".into());}let mut p=POINT{x,y};if ClientToScreen(h,&mut p)==0||SetCursorPos(p.x,p.y)==0{return Err("Positionnement impossible".into());}mouse_event(MOUSEEVENTF_LEFTDOWN,0,0,0,0);mouse_event(MOUSEEVENTF_LEFTUP,0,0,0,0);}
 Ok("Clic physique envoye dans la session Windows ; reception a verifier".into())
}
#[cfg(not(windows))]pub fn capture(_:Option<isize>)->Result<egui::ColorImage,String>{Err("Windows requis".into())}
#[cfg(not(windows))]#[allow(dead_code)]
pub fn physical_click(_:Option<isize>,_:i32,_:i32)->Result<String,String>{Err("Windows requis".into())}

pub type PanelRect=(i32,i32,i32,i32);
pub const PANEL_RATIO:f64=0.584;
/// Locate connected dark blue regions, allowing text and icon holes.
pub fn character_panel(image:&egui::ColorImage)->Option<PanelRect>{
 let [w,h]=image.size;let step=4;let (gw,gh)=(w/step,h/step);
 if gw<40||gh<60{return None;}
 let mut mask=vec![false;gw*gh];
 for y in 0..gh {for x in 0..gw {
  let c=image.pixels[(y*step+2)*w+x*step+2];
  mask[y*gw+x]=c.r()>=15 && c.r()<=85 && c.g()>=15 && c.g()<=90 && c.b()>=c.r().saturating_add(5) && c.b()>=c.g().saturating_add(4) && c.b()<=125;
 }}
 let mut best=None;let mut best_score=0.0_f64;let mut stack=Vec::new();
 for i in 0..mask.len(){
  if !mask[i]{continue;}mask[i]=false;stack.push(i);
  let (mut l,mut r,mut t,mut b)=(i%gw,i%gw,i/gw,i/gw);let mut count=0;
  while let Some(j)=stack.pop(){
   let (x,y)=(j%gw,j/gw);l=l.min(x);r=r.max(x);t=t.min(y);b=b.max(y);count+=1;
   for n in [if x>0{Some(j-1)}else{None},if x+1<gw{Some(j+1)}else{None},if y>0{Some(j-gw)}else{None},if y+1<gh{Some(j+gw)}else{None}].into_iter().flatten(){if mask[n]{mask[n]=false;stack.push(n);}}
  }
  let (bw,bh)=(r-l+1,b-t+1);
  if bw<35||bh<55||bw>gw*3/4||bh>gh*95/100{continue;}
  let ratio=bw as f64/bh as f64;let fill=count as f64/(bw*bh) as f64;
  if !(0.38..=0.85).contains(&ratio)||fill<0.42{continue;}
  let error=(ratio/PANEL_RATIO-1.0).abs();
  let score=fill*(bw*bh) as f64/(1.0+12.0*(error/0.05).powi(2));
  if score>best_score{
   best_score=score;
   // Fit inside the candidate: never extend into unrelated scenery.
   let fw=((bw*step) as f64).min((bh*step) as f64*PANEL_RATIO).round() as i32;
   let fh=(fw as f64/PANEL_RATIO).round() as i32;
   let x=(l*step) as i32+((bw*step) as i32-fw)/2;
   let y=(t*step) as i32+((bh*step) as i32-fh)/2;
   best=Some((x,y,fw,fh));
  }
 }
 best
}
