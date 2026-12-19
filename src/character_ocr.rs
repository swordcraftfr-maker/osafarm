use eframe::egui;
use crate::{capture_geometry as geo, vision::PanelRect};
use std::io::{Read, Write};
use std::process::{Command,Stdio};
use std::time::{Duration, Instant};

#[derive(Clone,Default)]
pub struct Reading {pub name:Option<String>,pub stats:[Option<u32>;6]}
pub struct Job {pub regions:Vec<Option<Vec<u8>>>}
fn crop(image:&egui::ColorImage,p:PanelRect,x:f64,y:f64,w:f64,h:f64)->Option<Vec<u8>>{
 let (px,py,pw,ph)=p;
 let (x,y,w,h)=(px+(x*pw as f64).round() as i32,py+(y*ph as f64).round() as i32,(w*pw as f64).round() as i32,(h*ph as f64).round() as i32);
 let [cw,ch]=image.size;
 if x<0||y<0||w<geo::x(cw,geo::PANEL_OCR_CROP_MIN[0]).max(1) as i32||h<geo::y(ch,geo::PANEL_OCR_CROP_MIN[1]).max(1) as i32||x+w>cw as i32||y+h>ch as i32{return None;}
 // Tighten to the actual bright glyphs before scaling, not to the icon.
 let mut bounds=(w,h,-1,-1);
 let ink=|xx:i32,yy:i32|{let c=image.pixels[(y+yy) as usize*image.size[0]+(x+xx) as usize];c.r().min(c.g()).min(c.b())>135 && c.r().abs_diff(c.g())<40 && c.g().abs_diff(c.b())<45};
 for yy in 0..h {for xx in 0..w {if ink(xx,yy){bounds.0=bounds.0.min(xx);bounds.1=bounds.1.min(yy);bounds.2=bounds.2.max(xx);bounds.3=bounds.3.max(yy);}}}
 if bounds.2<bounds.0{return None;}
 let (left,top,right,bottom)=bounds;
 let (gw,gh)=(right-left+1,bottom-top+1);
 let scale=(48/gh.max(1)).clamp(2,8);
 let mut data=format!("P5\n{} {}\n255\n",gw*scale+24,gh*scale+24).into_bytes();
 for yy in -12..gh*scale+12 {for xx in -12..gw*scale+12 {
 let v=if xx<0||yy<0||xx>=gw*scale||yy>=gh*scale{255}else if ink(left+xx/scale,top+yy/scale){0}else{255};
 data.push(v);
 }}

 Some(data)
}
pub fn prepare(image:&egui::ColorImage,p:PanelRect)->Job{
 // Reference panel: 462 x 792. Values centered at x=43, y=203+113*i.
 // Wide crops tolerate small errors in the detected panel boundaries.
 let mut regions=vec![crop(image,p,0.235,0.052,0.68,0.033)];
 for i in 0..6 {
     let cy=(203.0+113.0*i as f64)/792.0;
     regions.push(crop(image,p,0.015,cy-0.020,0.165,0.040));
 }
 Job{regions}
}
pub(crate) fn read(data:&[u8],digits:bool,psm:&str)->Result<String,String>{
 read_until(data,digits,psm,Instant::now()+Duration::from_secs(5))
}

pub(crate) fn read_until(data:&[u8],digits:bool,psm:&str,deadline:Instant)->Result<String,String>{
 let deadline=deadline.min(Instant::now()+Duration::from_secs(5));
 if Instant::now()>=deadline{return Err("Délai OCR dépassé".into());}
 let root=std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("runtime").join("ocr").join("5.5.0");
 let exe=std::fs::read_to_string(root.join("executable.txt")).ok().map(|p|std::path::PathBuf::from(p.trim())).unwrap_or_else(||root.join("tesseract.exe"));
 if !exe.is_file(){return Err("Runtime OCR absent : relancez Lancer.cmd".into());}
 let data_dir=exe.parent().ok_or("Chemin OCR invalide")?.join("tessdata");
 let mut cmd=Command::new(exe);
 cmd.arg("--tessdata-dir").arg(data_dir);
 cmd.args(["stdin","stdout","--psm",psm,"-l","eng"]);
 if digits{cmd.args(["-c","tessedit_char_whitelist=0123456789"]);}
 #[cfg(windows)] {use std::os::windows::process::CommandExt;cmd.creation_flags(0x08000000);}
 let mut child=cmd.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().map_err(|e|format!("Tesseract indisponible : {e}"))?;
  let stdin=child.stdin.take();
  let stdout=child.stdout.take();
  let result=std::thread::scope(|scope| -> Result<String,String> {
   // Drain stdout and feed stdin concurrently; neither pipe can block the deadline loop.
   let writer=std::thread::Builder::new().spawn_scoped(scope,move||stdin.ok_or_else(||std::io::Error::other("stdin OCR indisponible"))?.write_all(data));
   let reader=std::thread::Builder::new().spawn_scoped(scope,move|| {
    let mut bytes=Vec::new();
    stdout.ok_or_else(||std::io::Error::other("stdout OCR indisponible"))?.take(64*1024+1).read_to_end(&mut bytes)?;
    Ok::<_,std::io::Error>(bytes)
   });
   let status=if writer.is_err()||reader.is_err(){Err("Impossible de démarrer les échanges OCR".into())}else{wait_until(&mut child,deadline)};
   if status.is_err(){let _=child.kill();let _=child.wait();}
   if !status?.success(){return Err("Échec Tesseract (vérifier eng.traineddata)".into());}
   writer.map_err(|e|e.to_string())?.join().map_err(|_|"Écriture OCR interrompue")?.map_err(|e|e.to_string())?;
   let bytes=reader.map_err(|e|e.to_string())?.join().map_err(|_|"Lecture OCR interrompue")?.map_err(|e|e.to_string())?;
   if bytes.len()>64*1024{return Err("Sortie OCR trop longue".into());}
   Ok(String::from_utf8_lossy(&bytes).trim().to_owned())
  });
  result
}

fn wait_until(child:&mut std::process::Child,deadline:Instant)->Result<std::process::ExitStatus,String>{
 loop{
  if let Some(status)=child.try_wait().map_err(|e|e.to_string())?{return Ok(status);}
  let left=deadline.saturating_duration_since(Instant::now());
  if left.is_zero(){return Err("Délai OCR dépassé".into());}
  std::thread::sleep(left.min(Duration::from_millis(20)));
 }
}
// Conservative topology check on the normalized PGM glyph.
fn loop_digit(data:&[u8])->Option<u32>{
 let mut lines=data.splitn(4,|b|*b==b'\n');
 if lines.next()?!=b"P5"{return None;}
 let dims=std::str::from_utf8(lines.next()?).ok()?;
 let mut d=dims.split_whitespace();
 let w:usize=d.next()?.parse().ok()?;let h:usize=d.next()?.parse().ok()?;
 if lines.next()?!=b"255" || w<25 || h<25{return None;}
 let pix=lines.next()?;if pix.len()!=w.checked_mul(h)?{return None;}
 let (gw,gh)=(w-24,h-24);
 if gw*100<gh*35 || gw*100>gh*95{return None;}
 // Reject separated glyphs (including multiple digits).
 let mut runs=0;let mut prev=false;
 for x in 12..w-12{let ink=(12..h-12).any(|y|pix[y*w+x]==0);if ink&&!prev{runs+=1;}prev=ink;}
 if runs!=1{return None;}
 let mut seen=vec![false;pix.len()];let mut holes=Vec::new();
 for start in 0..pix.len(){
  if seen[start]||pix[start]==0{continue;}
  let mut stack=vec![start];seen[start]=true;
  let(mut count,mut sum_y,mut min_y,mut max_y,mut outside)=(0usize,0usize,h,0usize,false);
  while let Some(i)=stack.pop(){
   let(x,y)=(i%w,i/w);count+=1;sum_y+=y;min_y=min_y.min(y);max_y=max_y.max(y);
   outside|=x==0||y==0||x+1==w||y+1==h;
   for (nx,ny) in [(x.wrapping_sub(1),y),(x+1,y),(x,y.wrapping_sub(1)),(x,y+1)]{
    if nx<w&&ny<h{let j=ny*w+nx;if !seen[j]&&pix[j]!=0{seen[j]=true;stack.push(j);}}
   }
  }
  if !outside&&count>=gw*gh/35&&count>0{holes.push(((sum_y as f64/count as f64-12.0)/gh as f64,(max_y-min_y+1) as f64/gh as f64));}
 }
 holes.sort_by(|a,b|a.0.total_cmp(&b.0));
 match holes.as_slice(){
  [(a,_),(b,_)] if *a<0.48&&*b>0.52=>Some(8),
  [(a,span)] if *a>0.40&&*a<0.60&&*span>0.45=>Some(0),
  _=>None
 }
}
#[cfg(test)]
mod tests{
 use super::*;
 fn glyph(two:bool)->Vec<u8>{
  let(w,h)=(48usize,64usize);let mut p=vec![255;w*h];
  for y in 12..52{for x in 12..36{if x<16||x>=32||y<16||y>=48||(two&&(30..34).contains(&y)){p[y*w+x]=0;}}}
  let mut out=format!("P5\n{w} {h}\n255\n").into_bytes();out.extend(p);out
 }
 #[test]fn loops(){assert_eq!(loop_digit(&glyph(true)),Some(8));assert_eq!(loop_digit(&glyph(false)),Some(0));}
 #[test]fn rejects_extra_regions(){
  let mut regions=vec![None;8];regions[7]=Some(glyph(false));
  assert_eq!(run(Job{regions}).err().as_deref(),Some("Nombre de régions OCR invalide"));
 }
 #[cfg(unix)]
 #[test]fn blocked_child_hits_deadline(){
  let mut child=Command::new("sleep").arg("10").spawn().unwrap();
  let result=wait_until(&mut child,Instant::now()+Duration::from_millis(30));
  let _=child.kill();let _=child.wait();
  assert_eq!(result.err().as_deref(),Some("Délai OCR dépassé"));
 }
}

pub fn run(job:Job)->Result<Reading,String>{
  if job.regions.len()!=7{return Err("Nombre de régions OCR invalide".into());}
  let deadline=Instant::now()+Duration::from_secs(20);
  let mut result=Reading::default();
 for (i,region) in job.regions.into_iter().enumerate(){if let Some(data)=region{
  let value=read_until(&data,i!=0,"7",deadline)?;
 if i==0{if !value.is_empty()&&value.len()<=40&&value.chars().all(|c|c.is_alphanumeric()||c=='-'||c==' '){result.name=Some(value);}}
 else{
 let primary=value.parse::<u32>().ok();
 result.stats[i-1]=if value.is_empty() || primary.is_none() || value.len()==1 {
      let single=read_until(&data,true,"10",deadline)?;
     let fallback=if single.len()==1 {single.parse::<u32>().ok()}else{None};
     let shape=loop_digit(&data);
     match (primary,fallback,shape){
      (Some(a),Some(b),_) if a==b=>Some(a),
      (a,b,Some(c)) if (a.is_none()&&b.is_none())||a==Some(c)||b==Some(c)=>Some(c),
      (Some(a),None,None)=>Some(a),
      (None,Some(b),None)=>Some(b),
      _=>None
     }
 }else{primary};
}
 }}
 Ok(result)
}
