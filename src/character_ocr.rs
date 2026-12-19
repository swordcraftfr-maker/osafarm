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
 let scale=3;let mut data=format!("P5\n{} {}\n255\n",w*scale+16,h*scale+16).into_bytes();
 for yy in -8..h*scale+8 {for xx in -8..w*scale+8 {
 let v=if xx<0||yy<0||xx>=w*scale||yy>=h*scale{255}else{let c=image.pixels[(y+yy/scale) as usize*image.size[0]+(x+xx/scale) as usize];if c.r().min(c.g()).min(c.b())>145 && c.r().abs_diff(c.g())<40{0}else{255}};
 data.push(v);
 }}
 Some(data)
}
pub fn prepare(image:&egui::ColorImage,p:PanelRect)->Job{
 let mut regions=vec![crop(image,p,0.235,0.052,0.68,0.033)];
 let (x,y,w,h)=p;
 for i in 0..6 {
  let cy=0.225+i as f64*0.143;
  let mut hits=0;
  for yy in (y+((cy-0.055)*h as f64) as i32)..(y+((cy+0.018)*h as f64) as i32){
   for xx in (x+(0.025*w as f64) as i32)..(x+(0.17*w as f64) as i32){
    if xx<0||yy<0||xx>=image.size[0] as i32||yy>=image.size[1] as i32{continue;}
    let c=image.pixels[yy as usize*image.size[0]+xx as usize];let (r,g,b)=(c.r() as i32,c.g() as i32,c.b() as i32);
    let ok=match i{0=>r>120&&r>g+40&&r>b+25,1=>r>90&&g>65&&r>b+25&&g>b+15,2=>r>150&&g>60&&r>g+25&&g>b+20,3=>b>110&&g>90&&b>r+30,4=>g>100&&g>r+10&&g>b+20,_=>b>100&&b>g+20&&r>g+5};
    if ok{hits+=1;}
   }
  }
  regions.push(if hits>=4{crop(image,p,0.025,cy+0.012,0.15,0.043)}else{None});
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
