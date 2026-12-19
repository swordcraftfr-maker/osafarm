use eframe::egui;
#[derive(Debug)]
pub struct Group {pub x:i32,pub y:i32,pub level:u32,pub xp:u32,pub width:i32,pub height:i32,pub raw_level:String,pub raw_xp:String,pub original:egui::ColorImage,pub level_mask:egui::ColorImage,pub xp_mask:egui::ColorImage}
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
  let crop=|left:usize,top:usize,cw:usize,ch:usize| {
   let mut pixels=Vec::with_capacity(cw*ch);
   for yy in top..top+ch {pixels.extend_from_slice(&image.pixels[yy*w+left..yy*w+left+cw]);}
   egui::ColorImage{size:[cw,ch],pixels}
  };
  let original=crop(x,y,width,line*2);
  let normalize=|src:&egui::ColorImage,threshold:u8| {
   let [sw,sh]=src.size;
   let mut minx=sw;let mut miny=sh;let mut maxx=0;let mut maxy=0;
   let ink=|c:egui::Color32|c.r().min(c.g()).min(c.b())>=threshold;
   for yy in 0..sh{for xx in 0..sw{if ink(src.pixels[yy*sw+xx]){minx=minx.min(xx);miny=miny.min(yy);maxx=maxx.max(xx);maxy=maxy.max(yy);}}}
   if minx==sw{return egui::ColorImage::new([24,24],egui::Color32::WHITE);}
   let scale=(48/(maxy-miny+1)).clamp(2,8);
   let dw=(maxx-minx+1)*scale+24;let dh=(maxy-miny+1)*scale+24;
   let mut out=egui::ColorImage::new([dw,dh],egui::Color32::WHITE);
   for yy in 12..dh-12{for xx in 12..dw-12{if ink(src.pixels[(miny+(yy-12)/scale)*sw+minx+(xx-12)/scale]){out.pixels[yy*dw+xx]=egui::Color32::BLACK;}}}
   out
  };
  let read=|mask:&egui::ColorImage,digits:bool,psm:&str| {
   let mut data=format!("P5\n{} {}\n255\n",mask.size[0],mask.size[1]).into_bytes();
   data.extend(mask.pixels.iter().map(|c|c.r()));
   crate::character_ocr::read(&data,digits,psm)
  };
  let title_mask=normalize(&crop(x,y,width,line),145);
  let title=read(&title_mask,false,"7")?;
  if !title.to_lowercase().contains("niveau"){continue;}
  let lx=width*65/100;let level_src=crop(x+lx,y,width-lx,line);
  let xp_src=crop(x+width/12,y+line,width*72/100,line);
  let level_mask=normalize(&level_src,145);
  let xp_mask=normalize(&xp_src,105);
  let number=|v:&str|v.chars().filter(|c|!c.is_whitespace()).collect::<String>().parse::<u32>().ok().filter(|v|*v>0);
  let a=read(&level_mask,true,"7")?;let b=read(&normalize(&level_src,120),true,"8")?;
  let c=read(&xp_mask,true,"7")?;let d=read(&normalize(&xp_src,130),true,"8")?;
  let agree=|a:&str,b:&str|match (number(a),number(b)){(Some(a),Some(b)) if a==b=>a,_=>0};
  let level=agree(&a,&b);let xp=agree(&c,&d);
  groups.push(Group{x:(x+width/2) as i32,y:y as i32,level,xp,width:width as i32,height:(line*2) as i32,raw_level:format!("{title} / {a} / {b}"),raw_xp:format!("{c} / {d}"),original,level_mask,xp_mask});
 }
 groups.sort_by_key(|g|(std::cmp::Reverse(g.level>0&&g.xp>0),std::cmp::Reverse(g.xp),g.level));
 Ok(groups)
}
