use eframe::egui;
#[cfg(windows)]
pub fn capture(handle:Option<isize>)->Result<egui::ColorImage,String>{
 use windows_sys::Win32::{Foundation::*,Graphics::Gdi::*,UI::WindowsAndMessaging::*};
 let h=handle.ok_or("Selectionnez une fenetre")? as HWND;
 unsafe {
 let mut r:RECT=std::mem::zeroed();
 if IsWindow(h)==0 || IsIconic(h)!=0 || GetClientRect(h,&mut r)==0{return Err("Fenetre indisponible ou minimisee".into());}
 let (w,t)=(r.right-r.left,r.bottom-r.top);if w<=0||t<=0||w>8192||t>8192{return Err("Dimensions invalides".into());}
 let dc=GetDC(h);if dc.is_null(){return Err("GetDC a echoue".into());}
 let mem=CreateCompatibleDC(dc);if mem.is_null(){ReleaseDC(h,dc);return Err("CreateCompatibleDC a echoue".into());}
 let bmp=CreateCompatibleBitmap(dc,w,t);if bmp.is_null(){DeleteDC(mem);ReleaseDC(h,dc);return Err("Bitmap indisponible".into());}
 let old=SelectObject(mem,bmp);let ok=BitBlt(mem,0,0,w,t,dc,0,0,SRCCOPY);SelectObject(mem,old);
 let mut info:BITMAPINFO=std::mem::zeroed();info.bmiHeader.biSize=std::mem::size_of::<BITMAPINFOHEADER>() as u32;info.bmiHeader.biWidth=w;info.bmiHeader.biHeight=-t;info.bmiHeader.biPlanes=1;info.bmiHeader.biBitCount=32;info.bmiHeader.biCompression=BI_RGB;
 let mut pixels=vec![0u8;w as usize*t as usize*4];let lines=GetDIBits(mem,bmp,0,t as u32,pixels.as_mut_ptr().cast(),&mut info,DIB_RGB_COLORS);DeleteObject(bmp);DeleteDC(mem);ReleaseDC(h,dc);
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
/// Experimental visual detector: violet header, dark blue body, bright title.
pub fn character_panel(image:&egui::ColorImage)->Option<PanelRect>{
 let [w,h]=image.size;
 if w<180 || h<280{return None;}
 let p=|x:usize,y:usize|image.pixels[y*w+x];
 let header=|c:egui::Color32|c.r()>=42 && c.r()<=115 && c.g()>=40 && c.g()<=110 && c.b()>=c.r().saturating_add(5) && c.b()>=c.g().saturating_add(8);
 let body=|c:egui::Color32|c.r()>=18 && c.r()<=65 && c.g()>=19 && c.g()<=70 && c.b()>=c.r().saturating_add(5) && c.b()<=105;
 let mut best=None;let mut best_score=0usize;
 for y in (4..h-240).step_by(4){
  let mut x=0;
  while x<w {
   if !header(p(x,y)){x+=1;continue;}
   let left=x;while x<w && header(p(x,y)){x+=1;}
   let width=x-left;
   if !(160..=1200).contains(&width) || left+width>=w {continue;}
   let mut bright=0;
   for yy in y.saturating_sub(12)..(y+24).min(h){for xx in left+width/5..left+width*4/5{let c=p(xx,yy);if c.r()>180 && c.g()>180 && c.b()>180{bright+=1;}}}
   if bright<65{continue;}
   let mut bottom=y+32;let mut misses=0;
   for yy in (y+32..h).step_by(4){
    let hits=(1..10).filter(|k|body(p(left+width*k/10,yy))).count();
    if hits>=6 {bottom=yy;misses=0;}else{misses+=1;if misses>=5{break;}}
   }
   let height=bottom.saturating_sub(y);
   if height<240 || height*100<width*145 || height*100>width*195{continue;}
   let score=height*width;
   if score>best_score {best_score=score;best=Some((left as i32,y.saturating_sub(4) as i32,width as i32,(height+4) as i32));}
  }
 }
 best
}
