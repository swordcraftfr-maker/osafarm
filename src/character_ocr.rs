use eframe::egui;
use crate::vision::PanelRect;
use std::io::Write;
use std::process::{Command,Stdio};

#[derive(Clone,Default)]
pub struct Reading {pub name:Option<String>,pub stats:[Option<u32>;6]}
pub struct Job {pub regions:Vec<Option<Vec<u8>>>}
fn crop(image:&egui::ColorImage,p:PanelRect,x:f64,y:f64,w:f64,h:f64)->Option<Vec<u8>>{
 let (px,py,pw,ph)=p;
 let (x,y,w,h)=(px+(x*pw as f64).round() as i32,py+(y*ph as f64).round() as i32,(w*pw as f64).round() as i32,(h*ph as f64).round() as i32);
 if x<0||y<0||w<2||h<2||x+w>image.size[0] as i32||y+h>image.size[1] as i32{return None;}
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
fn read(data:&[u8],digits:bool,psm:&str)->Result<String,String>{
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
 if let Some(mut stdin)=child.stdin.take(){if let Err(e)=stdin.write_all(data){let _=child.kill();let _=child.wait();return Err(e.to_string());}}
 let out=child.wait_with_output().map_err(|e|e.to_string())?;
 if !out.status.success(){return Err("Échec Tesseract (vérifier eng.traineddata)".into());}
 Ok(String::from_utf8_lossy(&out.stdout).trim().to_owned())
}
pub fn run(job:Job)->Result<Reading,String>{
 let mut result=Reading::default();
 for (i,region) in job.regions.into_iter().enumerate(){if let Some(data)=region{
 let value=read(&data,i!=0,"7")?;
 if i==0{if !value.is_empty()&&value.len()<=40&&value.chars().all(|c|c.is_alphanumeric()||c=='-'||c==' '){result.name=Some(value);}}
 else{
 let primary=value.parse::<u32>().ok();
 result.stats[i-1]=if value.is_empty() || primary.is_none() || value.len()==1 {
     let single=read(&data,true,"10")?;
     let fallback=if single.len()==1 {single.parse::<u32>().ok()}else{None};
     match (primary,fallback){(Some(a),Some(b)) if a!=b=>None,(Some(a),_)=>Some(a),(None,b)=>b}
 }else{primary};
}
 }}
 Ok(result)
}
