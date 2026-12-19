use eframe::egui;
#[derive(Debug)]
pub struct Group {pub x:i32,pub y:i32,pub level:u32,pub xp:u32,pub width:i32,pub height:i32,pub raw_level:String,pub raw_xp:String}
fn dark(c:egui::Color32)->bool {c.r()<55&&c.g()<55&&c.b()<85&&c.b()>c.r().saturating_add(5)}
pub fn scan(image:&egui::ColorImage)->Result<Vec<Group>,String>{
 let (w,h)=(image.size[0],image.size[1]);
 let mut candidates=Vec::new();
 for y in (8..h.saturating_sub(50)).step_by(2){
  let mut x=1;
  while x<w.saturating_sub(1){
   if !dark(image.pixels[y*w+x]){x+=1;continue;}
   let left=x;while x<w&&dark(image.pixels[y*w+x]){x+=1;}
   let width=x-left;
   if width<85||width>320{continue;}
   let mid=left+width/2;
   if dark(image.pixels[(y-6)*w+mid])||!dark(image.pixels[(y+6)*w+mid]){continue;}
   if candidates.iter().any(|&(a,b,_):&(usize,usize,usize)|a.abs_diff(left)<15&&b.abs_diff(y)<15){continue;}
   candidates.push((left,y,width));
   if candidates.len()>=40{break;}
  }
  if candidates.len()>=40{break;}
 }
 let mut groups=Vec::new();
 for (x,y,width) in candidates {
  let line=(width as f64*0.20).round() as usize;
  if y+2*line>=h{continue;}
  let read=|top:usize,digits:bool,threshold:u8|->Result<String,String>{
   let mut data=format!("P5\n{} {}\n255\n",width*3+16,line*3+16).into_bytes();
   for yy in 0..line*3+16{for xx in 0..width*3+16{
    let v=if xx<8||yy<8||xx>=width*3+8||yy>=line*3+8{255}else{let c=image.pixels[(top+(yy-8)/3)*w+x+(xx-8)/3];if c.r().min(c.g()).min(c.b())>threshold{0}else{255}};data.push(v);
   }}
   crate::character_ocr::read(&data,digits,"7")
  };
  let title=read(y,false,145)?;if !title.to_lowercase().contains("niveau"){continue;}
  let level=title.split_whitespace().last().and_then(|v|v.trim_matches(|c:char|!c.is_ascii_digit()).parse::<u32>().ok()).unwrap_or(0);
  let raw_xp=read(y+line,false,105)?;let upper=raw_xp.trim().to_uppercase();let raw=upper.strip_suffix("XP").or_else(||upper.strip_suffix("X P")).unwrap_or("");
  let digits:String=raw.chars().filter(|c|!c.is_whitespace()&&*c!=\u{0027}\u{0027}).collect();
  let xp=digits.parse::<u32>().unwrap_or(0);
  groups.push(Group{x:(x+width/2) as i32,y:y as i32,level,xp,width:width as i32,height:(line*2) as i32,raw_level:title,raw_xp});
 }
 groups.sort_by_key(|g|(std::cmp::Reverse(g.level>0&&g.xp>0),std::cmp::Reverse(g.xp),g.level));
 Ok(groups)
}
