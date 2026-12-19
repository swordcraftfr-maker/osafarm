use eframe::egui;
#[derive(Debug)]
pub struct Group {pub x:i32,pub y:i32,pub level:u32,pub xp:u32,pub width:i32,pub height:i32,pub raw_level:String,pub raw_xp:String,pub xp_proposals:[Option<u32>;2],pub original:egui::ColorImage,pub level_mask:egui::ColorImage,pub xp_mask:egui::ColorImage}
fn dark(c:egui::Color32)->bool {c.r()<75&&c.g()<75&&c.b()<105&&c.b()>=c.r().saturating_add(3)&&c.r().abs_diff(c.g())<22}
fn candidates(image:&egui::ColorImage)->Vec<(usize,usize,usize,usize)>{
 let [w,h]=image.size;
 if w.checked_mul(h)!=Some(image.pixels.len()){return Vec::new();}
 let step=2usize;let gw=w/step;let gh=h/step;
 let mut mask=vec![false;gw*gh];
 for y in 0..gh{for x in 0..gw{mask[y*gw+x]=dark(image.pixels[y*step*w+x*step]);}}
 let mut out=Vec::new();
 for seed in 0..mask.len(){
  if !mask[seed]{continue;}mask[seed]=false;
  let mut stack=vec![seed];let(mut l,mut r,mut t,mut b)=(seed%gw,seed%gw,seed/gw,seed/gw);let mut count=0;
  while let Some(p)=stack.pop(){let x=p%gw;let y=p/gw;l=l.min(x);r=r.max(x);t=t.min(y);b=b.max(y);count+=1;
   for q in [if x>0{Some(p-1)}else{None},if x+1<gw{Some(p+1)}else{None},if y>0{Some(p-gw)}else{None},if y+1<gh{Some(p+gw)}else{None}].into_iter().flatten(){if mask[q]{mask[q]=false;stack.push(q);}}
  }
  let bw=(r-l+1)*step;let bh=(b-t+1)*step;
  if !(65..=360).contains(&bw)||bh<bw*55/100||bh>bw*4||count*100<(r-l+1)*(b-t+1)*55{continue;}
  out.push((l*step,t*step,bw,bh));
 }
 out.sort_by_key(|v|std::cmp::Reverse(v.2*v.3));out.truncate(40);out
}
pub fn manual_boxes(image:&egui::ColorImage)->Vec<Group>{
 candidates(image).into_iter().map(|(x,y,w,h)|Group{x:(x+w/2) as i32,y:y as i32,width:w as i32,height:h as i32,level:0,xp:0,raw_level:String::new(),raw_xp:String::new(),xp_proposals:[None;2],original:egui::ColorImage::new([1,1],egui::Color32::BLACK),level_mask:egui::ColorImage::new([1,1],egui::Color32::BLACK),xp_mask:egui::ColorImage::new([1,1],egui::Color32::BLACK)}).collect()
}
pub fn scan(image:&egui::ColorImage)->Result<Vec<Group>,String>{
  let [w,h]=image.size;
  if w.checked_mul(h)!=Some(image.pixels.len()){return Err("Dimensions de capture incohérentes".into());}
  let deadline=std::time::Instant::now()+std::time::Duration::from_secs(30);
 let mut groups=Vec::new();
 for (x,y,width,_height) in candidates(image) {
  let line=(width as f64*0.20).round() as usize;
  let xp_height=(width as f64*0.185).round() as usize;
  if y+2*line>=h{continue;}
  let crop=|left:usize,top:usize,cw:usize,ch:usize| {
   let mut pixels=Vec::with_capacity(cw*ch);
   for yy in top..top+ch {pixels.extend_from_slice(&image.pixels[yy*w+left..yy*w+left+cw]);}
   egui::ColorImage{size:[cw,ch],pixels}
  };
  let original=crop(x,y,width,line+xp_height);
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
    crate::character_ocr::read_until(&data,digits,psm,deadline)
  };
  let inset=(width/20).max(2);
  let level_src=crop(x+inset,y,width-2*inset,line);
  let xp_src=crop(x+inset,y+line,width-2*inset,xp_height);
  let level_mask=normalize(&level_src,145);
  let xp_mask=normalize(&xp_src,105);
  let title=read(&level_mask,false,"7")?;
  let title2=read(&normalize(&level_src,120),false,"7")?;
  let raw=read(&xp_mask,false,"7")?;
  let raw2=read(&normalize(&xp_src,130),false,"7")?;
  let level_of=|s:&str| {
   let lower=s.to_lowercase();
   let (_,tail)=lower.split_once("niveau")?;
   tail.trim().parse::<u32>().ok().filter(|v|*v>0)
  };
  let xp_of=|s:&str| {
   let upper=s.to_uppercase();
   let tail=upper.trim().strip_suffix("XP").or_else(||upper.trim().strip_suffix("X P"))?;
   tail.chars().filter(|c|!c.is_whitespace()).collect::<String>().parse::<u32>().ok().filter(|v|*v>0)
  };
  let agree=|a:Option<u32>,b:Option<u32>|match(a,b){(Some(a),Some(b)) if a==b=>a,_=>0};
  let level=agree(level_of(&title),level_of(&title2));
  let xp=agree(xp_of(&raw),xp_of(&raw2));
  // Retain every geometric candidate for diagnostic review.
  groups.push(Group{x:(x+width/2) as i32,y:y as i32,level,xp,width:width as i32,height:(line+xp_height) as i32,raw_level:format!("{title} / {title2}"),raw_xp:format!("{raw} / {raw2}"),xp_proposals:[xp_of(&raw),xp_of(&raw2)],original,level_mask,xp_mask});
 }
 groups.sort_by_key(|g|(std::cmp::Reverse(g.level>0&&g.xp>0),std::cmp::Reverse(g.xp),g.level));
 Ok(groups)
}

pub fn monster_boxes(image:&egui::ColorImage)->Vec<Group>{
  let [w,h]=image.size;
  if w.checked_mul(h)!=Some(image.pixels.len()){return Vec::new();}
 let gw=w/2;let gh=h/2;
 let mut mask=vec![false;gw*gh];
 for y in 0..gh{for x in 0..gw{let c=image.pixels[y*2*w+x*2];mask[y*gw+x]=c.r()<85&&c.g()<95&&c.b()<110&&c.b()>=c.r()&&c.r().abs_diff(c.g())<25;}}
 let mut out=Vec::new();
 for seed in 0..mask.len(){
  if !mask[seed]{continue;}mask[seed]=false;
  let mut stack=vec![seed];let(mut l,mut r,mut t,mut b)=(seed%gw,seed%gw,seed/gw,seed/gw);let mut count=0;
  while let Some(p)=stack.pop(){let x=p%gw;let y=p/gw;l=l.min(x);r=r.max(x);t=t.min(y);b=b.max(y);count+=1;
   for q in [if x>0{Some(p-1)}else{None},if x+1<gw{Some(p+1)}else{None},if y>0{Some(p-gw)}else{None},if y+1<gh{Some(p+gw)}else{None}].into_iter().flatten(){if mask[q]{mask[q]=false;stack.push(q);}}
  }
  let bw=(r-l+1)*2;let bh=(b-t+1)*2;
  if !(24..=72).contains(&bw)||bh<bw*85/100||bh>bw*145/100||count*100<(r-l+1)*(b-t+1)*55||l==0||t==0||r+1==gw||b+1==gh{continue;}
  let x=l*2;let y=t*2;
  if x<w/5&&y<h/2{continue;}
  let center=image.pixels[(y+bh/2)*w+x+bw/2];
  if center.r()>100||center.g()>110{continue;}
  out.push(Group{x:(x+bw/2) as i32,y:y as i32,width:bw as i32,height:bh as i32,level:0,xp:0,raw_level:String::new(),raw_xp:String::new(),xp_proposals:[None;2],original:egui::ColorImage::new([1,1],egui::Color32::BLACK),level_mask:egui::ColorImage::new([1,1],egui::Color32::BLACK),xp_mask:egui::ColorImage::new([1,1],egui::Color32::BLACK)});
 }
 out.sort_by_key(|g|{let dx=g.x as i64-w as i64/2;let dy=g.y as i64+g.height as i64/2-h as i64/2;dx*dx+dy*dy});out.truncate(20);out
}

pub fn placement_visible(image:&egui::ColorImage)->bool{
  let [w,h]=image.size;if w<320||h<240||w.checked_mul(h)!=Some(image.pixels.len()){return false;}
 let(mut blue,mut orange)=(0usize,0usize);
 for y in (h/12..h*82/100).step_by(4){for x in (0..w).step_by(4){
 let c=image.pixels[y*w+x];let(r,g,b)=(c.r() as i32,c.g() as i32,c.b() as i32);
 if b>145&&g>85&&b-r>85&&b-g>25{blue+=1;}
 if r>200&&g>65&&g<165&&b<85&&r-g>65{orange+=1;}
 }}
 if blue<45||orange<45{return false;}
 // Look for a wide, contiguous lime-green ready button in the lower HUD.
 for y in (h*85/100..h.saturating_sub(8)).step_by(2){
 let mut run=0usize;
 for x in w/3..w{
 let c=image.pixels[y*w+x];let(r,g,b)=(c.r() as i32,c.g() as i32,c.b() as i32);
 if g>115&&r>75&&g>=r&&g-b>85&&r-b>55{run+=1;}else{run=0;}
 if run>=w/25 && run>=35 {
 let mid=x-run/2;
 let c=image.pixels[(y+6)*w+mid];
 if c.g()>110&&c.g().saturating_sub(c.b())>70{return true;}
 }
 }
 }
 false
}


pub fn victory_visible(image:&egui::ColorImage)->bool{
  let [w,h]=image.size;if w<320||h<240||w.checked_mul(h)!=Some(image.pixels.len()){return false;}
 let gold=|c:egui::Color32|c.r()>175&&c.g()>105&&c.r().saturating_sub(c.b())>90&&c.g().saturating_sub(c.b())>55;
 let dark=|c:egui::Color32|c.r()<80&&c.g()<80&&c.b()<115&&c.b()>c.r();
 // Ribbon text interrupts gold runs: measure coverage across a window instead.
 for y in (h/12..h*4/5).step_by(4){
 for cx in (w/8..w*7/8).step_by(8){
 for bw in [120usize,160,200,240,300,360,420]{
 let half=bw/2;if cx<half||cx+half>=w||y+bw*4/5>=h{continue;}
 let mut n=0;let mut total=0;
 for yy in (y..y+bw/10).step_by(4){for xx in (cx-half..cx+half).step_by(4){total+=1;if gold(image.pixels[yy*w+xx]){n+=1;}}}
 if n*100<total*48{continue;}
 let mut n=0;let mut total=0;
 for yy in [y+bw/4,y+bw/2,y+bw*3/4]{for xx in (cx-half..cx+half).step_by(4){total+=1;if dark(image.pixels[yy*w+xx]){n+=1;}}}
 if n*100>=total*75{return true;}
 }
 }
 }
 false
}

// Require the actual result title, not just a gold object.
pub fn victory_text(image:&egui::ColorImage)->Result<bool,String>{
  let [w,h]=image.size;
  if w.checked_mul(h)!=Some(image.pixels.len()){return Err("Dimensions de capture incohérentes".into());}
  let (x0,x1,y0,y1)=(w/8,w*7/8,h/12,h*4/5);
  if x1<=x0||y1<=y0{return Ok(false);}
 let mut data=format!("P5\n{} {}\n255\n",x1-x0,y1-y0).into_bytes();
 for y in y0..y1{for x in x0..x1{let c=image.pixels[y*w+x];data.push(if c.r()>200&&c.g()>190&&c.b()>150{0}else{255});}}
 crate::character_ocr::read(&data,false,"11").map(|s|s.split(|c:char|!c.is_alphabetic()).any(|word|word.eq_ignore_ascii_case("VICTOIRE")))
}

/// Ignore HUD and borders; a nearly black central playfield is not actionable.
pub fn loading_frame(image:&egui::ColorImage)->bool{
  let [w,h]=image.size;if w<320||h<240||w.checked_mul(h)!=Some(image.pixels.len()){return true;}
 let(mut dark,mut total)=(0usize,0usize);
 for y in (h/5..h*4/5).step_by(8){for x in (w/4..w*4/5).step_by(8){let c=image.pixels[y*w+x];total+=1;if c.r().max(c.g()).max(c.b())<30{dark+=1;}}}
 total==0||dark*100>=total*90
}

 
/// Observation only: a lime timer bar above a green end-turn button.
pub fn turn_visual_candidate(image: &egui::ColorImage) -> bool {
    let [w,h] = image.size;
    if w < 200 || h < 150 || image.pixels.len() != w.saturating_mul(h) { return false; }
    let lime = |c: egui::Color32| c.g() >= 175 && c.r() >= 100 && c.g() >= c.r().saturating_sub(25) && c.b() < 140;
    let green = |c: egui::Color32| c.g() >= 95 && c.r() >= 45 && c.g() >= c.r().saturating_sub(30) && c.b() < 85;
    for y in h/2..h.saturating_sub(35) {
        let mut start = 0;
        let mut run = 0;
        for x in 0..w {
            if lime(image.pixels[y*w+x]) {
                if run == 0 { start = x; }
                run += 1;
                if run == 45 {
                    let end = (start+140).min(w);
                    let mut rows = 0;
                    for yy in y+12..(y+95).min(h) {
                        let count = (start..end).filter(|&xx| green(image.pixels[yy*w+xx])).count();
                        if count >= 35 { rows += 1; }
                    }
                    if rows >= 12 { return true; }
                }
            } else { run = 0; }
        }
    }
    false
}

#[cfg(test)]
mod tests {
 use super::*;
 #[test]
 fn malformed_capture_is_not_actionable() {
  let image=egui::ColorImage{size:[640,480],pixels:vec![]};
  assert!(loading_frame(&image));
  assert!(!placement_visible(&image));
  assert!(!turn_visual_candidate(&image));
  assert!(!victory_visible(&image));
  assert!(victory_text(&image).is_err());
  assert!(monster_boxes(&image).is_empty());
  assert!(manual_boxes(&image).is_empty());
  assert!(scan(&image).is_err());
 }
}
