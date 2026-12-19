use crate::capture_geometry as geo;
use eframe::egui;
#[cfg(windows)]
pub fn capture(handle:Option<isize>)->Result<egui::ColorImage,String>{
 use windows_sys::Win32::{Foundation::*,Graphics::Gdi::*,Storage::Xps::{PrintWindow,PW_CLIENTONLY},UI::WindowsAndMessaging::*};
  let h=handle.ok_or("Selectionnez une fenetre")? as HWND;
 unsafe {
 let mut r:RECT=std::mem::zeroed();
 if IsWindow(h)==0 || IsWindowVisible(h)==0 || IsIconic(h)!=0 || GetClientRect(h,&mut r)==0{return Err("Fenêtre indisponible ou minimisée".into());}
 let (w,t)=(r.right-r.left,r.bottom-r.top);if w<=0||t<=0||w>8192||t>8192{return Err("Dimensions invalides".into());}
 let dc=GetDC(h);if dc.is_null(){return Err("GetDC a échoué".into());}
 let mem=CreateCompatibleDC(dc);if mem.is_null(){ReleaseDC(h,dc);return Err("CreateCompatibleDC a échoué".into());}
 let bmp=CreateCompatibleBitmap(dc,w,t);if bmp.is_null(){DeleteDC(mem);ReleaseDC(h,dc);return Err("Bitmap indisponible".into());}
 let old=SelectObject(mem,bmp);
 if old.is_null()||old as isize == -1{DeleteDC(mem);DeleteObject(bmp);ReleaseDC(h,dc);return Err("Sélection du bitmap GDI impossible".into());}
 // Ask the window for its client pixels, never read the covering desktop.
 // Start with black so a successful PrintWindow that paints nothing fails closed.
 const PW_RENDERFULLCONTENT:u32=2;
 let ok=PatBlt(mem,0,0,w,t,BLACKNESS)!=0 && PrintWindow(h,mem,PW_CLIENTONLY|PW_RENDERFULLCONTENT)!=0;
 let restored=SelectObject(mem,old);
 let mut info:BITMAPINFO=std::mem::zeroed();info.bmiHeader.biSize=std::mem::size_of::<BITMAPINFOHEADER>() as u32;info.bmiHeader.biWidth=w;info.bmiHeader.biHeight=-t;info.bmiHeader.biPlanes=1;info.bmiHeader.biBitCount=32;info.bmiHeader.biCompression=BI_RGB;
 let mut pixels=Vec::new();
 let len=w as usize*t as usize*4;
 let lines=if ok&&!restored.is_null()&&restored as isize != -1&&pixels.try_reserve_exact(len).is_ok(){pixels.resize(len,0u8);GetDIBits(mem,bmp,0,t as u32,pixels.as_mut_ptr().cast(),&mut info,DIB_RGB_COLORS)}else{0};
 DeleteDC(mem);DeleteObject(bmp);ReleaseDC(h,dc);
   if !ok||lines!=t{return Err("Capture GDI de la fenêtre impossible".into());}
   if IsWindow(h)==0 || IsWindowVisible(h)==0 || IsIconic(h)!=0 || GetClientRect(h,&mut r)==0 || (w,t)!=(r.right-r.left,r.bottom-r.top){return Err("Fenêtre modifiée pendant la capture".into());}
   if pixels.chunks_exact(4).all(|p|p[..3].iter().all(|&v|v<5)){return Err("Image noire".into());}
  for p in pixels.chunks_exact_mut(4){p.swap(0,2);p[3]=255;}Ok(egui::ColorImage::from_rgba_unmultiplied([w as usize,t as usize],&pixels))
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
pub fn character_panel(image:&egui::ColorImage,previous:Option<PanelRect>)->Option<PanelRect>{
 let [w,h]=image.size;let step=4;let (gw,gh)=(w/step,h/step);
  if !geo::usable_frame(image.size,geo::PANEL_FRAME_MIN)||gw<3||gh<3||w.checked_mul(h)!=Some(image.pixels.len()){return None;}
 let panel_height=|bw:usize|geo::height_from_width(image.size,bw,1.0/PANEL_RATIO);
 let min_w=geo::x(w,geo::PANEL_MIN[0]).div_ceil(step);
 let min_h=geo::y(h,geo::PANEL_MIN[1]).div_ceil(step);
 let mut mask=vec![false;gw*gh];
 for y in 0..gh {for x in 0..gw {
  let c=image.pixels[(y*step+2)*w+x*step+2];
  mask[y*gw+x]=c.r()>=15 && c.r()<=100 && c.g()>=15 && c.g()<=105 && c.r().abs_diff(c.g())<=14 && c.b()>=c.r().saturating_add(8) && c.b()>=c.g().saturating_add(7) && c.b()<=145;
 }}

 // Detect the title strip independently of connected body/background regions.
 let header=|x:usize,y:usize|{let c=image.pixels[(y*step+2)*w+x*step+2];c.r()>=60&&c.r()<=115&&c.r().abs_diff(c.g())<=12&&c.b()>=c.r().saturating_add(17)&&c.b()<=150};
 let mut anchor=None;
 let mut anchor_score=0.0_f64;
 for y in 1..gh {
  let mut x=0;
  while x<gw {
   if !header(x,y){x+=1;continue;}
   let l=x;while x<gw&&header(x,y){x+=1;}
   let bw=x-l;if bw<min_w||bw>gw*3/4{continue;}
   let bh=panel_height(bw);
   let title_offset=geo::y_from_x(image.size,bw,25).max(geo::y(h,geo::PANEL_TITLE_OFFSET_H)/step);
   let title_band=geo::y_from_x(image.size,bw,12).max(geo::y(h,geo::PANEL_TITLE_BAND_H)/step);
   if bh==0||y+bh>gh||y+title_offset>=gh{continue;}
   // Prefer the upper edge of the strip, not a row inside it.
   let mut above=0;let mut body=0;let mut title=0;
   for k in 1..10 {
    let xx=l+bw*k/10;
    if header(xx,y-1){above+=1;}
    if header(xx,y+title_offset){title+=1;}
    for j in [2,4,6,8] {if mask[(y+bh*j/10)*gw+xx]{body+=1;}}
   }
   if above>3||title<5||body<27{continue;}
   let mut white=0;
   for yy in y..(y+title_band).min(gh){for xx in l+bw/4..l+bw*3/4{
    let c=image.pixels[(yy*step+2)*w+xx*step+2];if c.r()>180&&c.g()>180&&c.b()>180{white+=1;}
   }}
   if white<bw/5{continue;}
   let score=body as f64+title as f64+ (white as f64/bw as f64).min(3.0)*5.0;
   if score>anchor_score{anchor_score=score;anchor=Some(((l*step) as i32,(y*step) as i32,(bw*step) as i32,(bh*step) as i32));}
  }
 }
 if anchor.is_some(){return anchor;}
 // Close one-cell gaps without connecting distant regions.
 let mut dilated=mask.clone();
 for y in 1..gh-1 {for x in 1..gw-1 {let i=y*gw+x;dilated[i]=mask[i]||mask[i-1]||mask[i+1]||mask[i-gw]||mask[i+gw];}}
 for y in 1..gh-1 {for x in 1..gw-1 {let i=y*gw+x;mask[i]=mask[i]||(dilated[i]&&dilated[i-1]&&dilated[i+1]&&dilated[i-gw]&&dilated[i+gw]);}}
 let mut best=None;let mut best_score=0.0_f64;let mut stack=Vec::new();
 for i in 0..mask.len(){
  if !mask[i]{continue;}mask[i]=false;stack.push(i);
  let (mut l,mut r,mut t,mut b)=(i%gw,i%gw,i/gw,i/gw);let mut count=0;
  while let Some(j)=stack.pop(){
   let (x,y)=(j%gw,j/gw);l=l.min(x);r=r.max(x);t=t.min(y);b=b.max(y);count+=1;
   for n in [if x>0{Some(j-1)}else{None},if x+1<gw{Some(j+1)}else{None},if y>0{Some(j-gw)}else{None},if y+1<gh{Some(j+gw)}else{None}].into_iter().flatten(){if mask[n]{mask[n]=false;stack.push(n);}}
  }
  let (bw,bh)=(r-l+1,b-t+1);
   if bw<min_w||bh<min_h||bw>gw*3/4||bh>gh*95/100{continue;}
   let ratio=geo::reference_x(w,bw)/geo::reference_y(h,bh);let fill=count as f64/(bw*bh) as f64;
  if !(0.38..=0.85).contains(&ratio)||fill<0.42{continue;}
  let error=(ratio/PANEL_RATIO-1.0).abs();
  let continuity=previous.map_or(1.0,|(x,y,pw,ph)|{
    let dx=((l*step) as f64+(bw*step) as f64/2.0)-(x as f64+pw as f64/2.0);
    let dy=(((t*step) as f64+(bh*step) as f64/2.0)-(y as f64+ph as f64/2.0))*geo::reference_y(h,1)/geo::reference_x(w,1);
   let distance=dx.hypot(dy)/pw.max(1) as f64;
   let size=((bw*step) as f64/pw.max(1) as f64-1.0).abs();
   1.0+3.0/(1.0+distance*distance*4.0+size*size*8.0)
  });
  let score=continuity*fill*(bw*bh) as f64/(1.0+6.0*(error/0.05).powi(2));
  if score>best_score{
   best_score=score;
   // Fit inside the candidate: never extend into unrelated scenery.
    let fw=((bw*step) as f64).min(geo::reference_y(h,bh*step)*PANEL_RATIO/geo::reference_x(w,1)).round() as i32;
    let fh=panel_height(fw as usize) as i32;
   let x=(l*step) as i32+((bw*step) as i32-fw)/2;
   let y=(t*step) as i32+((bh*step) as i32-fh)/2;
   // Refine the position by comparing contrast across the four estimated edges.
   let mut edge_best=(0.0_f64,x,y);
   let contrast=|ax:i32,ay:i32,bx:i32,by:i32|->f64{
    if ax<0||ay<0||bx<0||by<0||ax>=w as i32||bx>=w as i32||ay>=h as i32||by>=h as i32{return 0.0;}
    let a=image.pixels[ay as usize*w+ax as usize];let b=image.pixels[by as usize*w+bx as usize];
    (a.r().abs_diff(b.r()) as f64+a.g().abs_diff(b.g()) as f64+a.b().abs_diff(b.b()) as f64).min(120.0)
   };
    let rx=geo::x(w,geo::PANEL_EDGE_RADIUS[0]) as i32;let ry=geo::y(h,geo::PANEL_EDGE_RADIUS[1]) as i32;
    let sx=geo::x(w,geo::PANEL_EDGE_STEP[0]).max(1);let sy=geo::y(h,geo::PANEL_EDGE_STEP[1]).max(1);
    let px_offset=geo::x(w,geo::PANEL_EDGE_PROBE[0]).max(1) as i32;let py_offset=geo::y(h,geo::PANEL_EDGE_PROBE[1]).max(1) as i32;
    let rx=rx-rx%sx as i32;let ry=ry-ry%sy as i32;
    for dy in (-ry..=ry).step_by(sy){for dx in (-rx..=rx).step_by(sx){
    let (xx,yy)=(x+dx,y+dy);if xx<0||yy<0||xx+fw>w as i32||yy+fh>h as i32{continue;}
    let mut edge=0.0;
     for k in 1..10{let px=xx+fw*k/10;let py=yy+fh*k/10;edge+=contrast(xx-px_offset,py,xx+px_offset,py)+contrast(xx+fw-px_offset,py,xx+fw+px_offset,py)+contrast(px,yy-py_offset,px,yy+py_offset)+contrast(px,yy+fh-py_offset,px,yy+fh+py_offset);}
     edge-=2.0*(geo::reference_x(w,dx.unsigned_abs() as usize)+geo::reference_y(h,dy.unsigned_abs() as usize));
    if edge>edge_best.0{edge_best=(edge,xx,yy);}
   }}
   let (_,x,y)=edge_best;
   best=Some((x,y,fw,fh));
  }
 }
 best
}

#[cfg(windows)]
pub fn refresh_hz(target:isize)->u32 {
 use windows_sys::Win32::Graphics::Gdi::*;
 unsafe {
  let monitor=MonitorFromWindow(target as _,MONITOR_DEFAULTTONEAREST);
  let mut info:MONITORINFOEXW=std::mem::zeroed();
  info.monitorInfo.cbSize=std::mem::size_of::<MONITORINFOEXW>() as u32;
  if GetMonitorInfoW(monitor,(&mut info as *mut MONITORINFOEXW).cast())!=0 {
   let mut mode:DEVMODEW=std::mem::zeroed();
   mode.dmSize=std::mem::size_of::<DEVMODEW>() as u16;
   if EnumDisplaySettingsW(info.szDevice.as_ptr(),ENUM_CURRENT_SETTINGS,&mut mode)!=0 && mode.dmDisplayFrequency>1 {
    return mode.dmDisplayFrequency;
   }
  }
 }
 60
}
#[cfg(not(windows))]
pub fn refresh_hz(_:isize)->u32{60}

#[cfg(test)]
mod tests {
 use super::*;

 #[test]
 fn panel_and_distractor_match_at_three_resolutions() {
  for [w,h] in geo::TEST_SIZES {
   let mut frame=egui::ColorImage::new([w,h],egui::Color32::BLACK);
   let mut paint=|[l,t,r,b]:[usize;4]|{
    for y in geo::y(h,t)..geo::y(h,b){
     frame.pixels[y*w+geo::x(w,l)..y*w+geo::x(w,r)].fill(egui::Color32::from_rgb(35,37,62));
    }
   };
   paint([200,150,310,340]); // shaped like a panel, below the width and height minima
   paint([520,145,710,470]);
   let (x,y,pw,ph)=character_panel(&frame,None).expect("panel");
   for (actual,expected) in [(x,geo::x(w,520)),(y,geo::y(h,145)),(pw,geo::x(w,190)),(ph,geo::y(h,325))]{
    assert!(actual.abs_diff(expected as i32)<=geo::y(h,16) as u32,"{w}x{h}: {actual} vs {expected}");
   }
   for row in frame.pixels.chunks_exact_mut(w){row[geo::x(w,450)..].fill(egui::Color32::BLACK);}
   assert!(character_panel(&frame,None).is_none(),"distractor at {w}x{h}");
  }
 }
}
