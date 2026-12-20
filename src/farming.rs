mod silhouettes;
use crate::capture_geometry as geo;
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
   if !geo::in_width_range(w,bw,geo::GROUP_W)||!geo::in_height_range(bw,bh,geo::GROUP_H_OVER_W)||count*100<(r-l+1)*(b-t+1)*geo::COMPONENT_FILL_PERCENT{continue;}
  out.push((l*step,t*step,bw,bh));
 }
 out.sort_by_key(|v|std::cmp::Reverse(v.2*v.3));out.truncate(40);out
}
pub fn manual_boxes(image:&egui::ColorImage)->Vec<Group>{
 candidates(image).into_iter().map(|(x,y,w,h)|Group{x:(x+w/2) as i32,y:y as i32,width:w as i32,height:h as i32,level:0,xp:0,raw_level:String::new(),raw_xp:String::new(),xp_proposals:[None;2],original:egui::ColorImage::new([1,1],egui::Color32::BLACK),level_mask:egui::ColorImage::new([1,1],egui::Color32::BLACK),xp_mask:egui::ColorImage::new([1,1],egui::Color32::BLACK)}).collect()
}
fn group_crop(size:[usize;2],width:usize)->(usize,usize,usize){
 (geo::height_from_width(size,width,geo::GROUP_LINE_H_OVER_W),
  geo::height_from_width(size,width,geo::GROUP_XP_H_OVER_W),
  (width/geo::GROUP_INSET_DIVISOR).max(geo::x(size[0],geo::GROUP_INSET_W)).min((width-1)/2))
}
pub fn scan(image:&egui::ColorImage)->Result<Vec<Group>,String>{
  let [w,h]=image.size;
  if w.checked_mul(h)!=Some(image.pixels.len()){return Err("Dimensions de capture incohérentes".into());}
  let deadline=std::time::Instant::now()+std::time::Duration::from_secs(30);
 let mut groups=Vec::new();
 for (x,y,width,_height) in candidates(image) {
   let (line,xp_height,inset)=group_crop(image.size,width);
   if line==0||xp_height==0||y+2*line>=h||y+line+xp_height>h{continue;}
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
 let gw=w.div_ceil(2);let gh=h.div_ceil(2);
 let mut mask=vec![false;gw*gh];
 // Include the shaded crown so the box is centered on the body, not the eye.
 // Exclude pure black map void, which otherwise joins unrelated components.
 let body=|c:egui::Color32| (12..105).contains(&c.r()) && c.g()<110 && c.b()<130 && c.b()>=c.r() && c.r().abs_diff(c.g())<25;
 for y in 0..gh{for x in 0..gw{mask[y*gw+x]=body(image.pixels[y*2*w+x*2]);}}
 let mut out=Vec::new();
 for seed in 0..mask.len(){
  if !mask[seed]{continue;}mask[seed]=false;
  let mut stack=vec![seed];let(mut l,mut r,mut t,mut b)=(seed%gw,seed%gw,seed/gw,seed/gw);let mut count=0;
  while let Some(p)=stack.pop(){let x=p%gw;let y=p/gw;l=l.min(x);r=r.max(x);t=t.min(y);b=b.max(y);count+=1;
   for q in [if x>0{Some(p-1)}else{None},if x+1<gw{Some(p+1)}else{None},if y>0{Some(p-gw)}else{None},if y+1<gh{Some(p+gw)}else{None}].into_iter().flatten(){if mask[q]{mask[q]=false;stack.push(q);}}
  }
  let bw=(r-l+1)*2;let bh=(b-t+1)*2;
   if !geo::in_width_range(w,bw,geo::MONSTER_W)||!geo::in_height_range(bw,bh,geo::MONSTER_H_OVER_W)||count*100<(r-l+1)*(b-t+1)*geo::COMPONENT_FILL_PERCENT||l==0||t==0||r+1==gw||b+1==gh{continue;}
  let x=l*2;let y=t*2;
  if x<w/5&&y<h/2{continue;}
   // Bright eyes can cross the midpoint. Require local dark support instead
   // of trusting one pixel (or letting a hollow outline through).
   let mut center_dark=0;
   for yy in [y+bh/4,y+bh/2,y+3*bh/4] {for xx in [x+bw/4,x+bw/2,x+3*bw/4] {
    center_dark+=usize::from(body(image.pixels[yy*w+xx]));
   }}
   if center_dark<5{continue;}
  out.push(monster_rect(x,y,bw,bh));
 }
 out.sort_by_key(|g|geo::center_distance_key(image.size,g.x as usize,(g.y+g.height/2) as usize));
 let mut grouped=Vec::new();
 for b in silhouettes::find(image){
     out.retain(|g|g.x.abs_diff(b.x as i32)>b.r as u32 || (g.y+g.height/2).abs_diff(b.y as i32)>b.r as u32);
     grouped.push(monster_rect(b.x-b.r,b.y-b.r,2*b.r,2*b.r));
 }
 grouped.extend(out);
 grouped.truncate(20);
 grouped
}

fn monster_rect(x:usize,y:usize,bw:usize,bh:usize)->Group{
 Group{x:(x+bw/2) as i32,y:y as i32,width:bw as i32,height:bh as i32,level:0,xp:0,raw_level:String::new(),raw_xp:String::new(),xp_proposals:[None;2],original:egui::ColorImage::new([1,1],egui::Color32::BLACK),level_mask:egui::ColorImage::new([1,1],egui::Color32::BLACK),xp_mask:egui::ColorImage::new([1,1],egui::Color32::BLACK)}
}

pub fn victory_visible(image:&egui::ColorImage)->bool{
  let [w,h]=image.size;if !geo::usable_frame(image.size,geo::FARM_FRAME_MIN)||w.checked_mul(h)!=Some(image.pixels.len()){return false;}
 let gold=|c:egui::Color32|c.r()>175&&c.g()>105&&c.r().saturating_sub(c.b())>90&&c.g().saturating_sub(c.b())>55;
 let dark=|c:egui::Color32|c.r()<80&&c.g()<80&&c.b()<115&&c.b()>c.r();
 // Ribbon text interrupts gold runs: measure coverage across a window instead.
 let sx=geo::x(w,geo::VICTORY_SAMPLE_STEP[0]).max(1);
 let sy=geo::y(h,geo::VICTORY_SAMPLE_STEP[1]).max(1);
 let ribbons=geo::VICTORY_RIBBON_W.map(|bw|(geo::x(w,bw)/2,geo::y(h,bw/10),geo::y(h,bw*4/5),[bw/4,bw/2,bw*3/4].map(|dy|geo::y(h,dy))));
 for y in (h/12..h*4/5).step_by(sy){
 for cx in (w/8..w*7/8).step_by(geo::x(w,geo::VICTORY_CENTER_STEP_W).max(1)){
 for (half,gold_h,body_h,rows) in ribbons{
 let [a,b,c]=rows;
 if half==0||gold_h==0||cx<half||cx+half>=w||y+body_h>=h{continue;}
 let mut n=0;let mut total=0;
 for yy in (y..y+gold_h).step_by(sy){for xx in (cx-half..cx+half).step_by(sx){total+=1;if gold(image.pixels[yy*w+xx]){n+=1;}}}
 if n*100<total*48{continue;}
 let mut n=0;let mut total=0;
 for yy in [y+a,y+b,y+c]{for xx in (cx-half..cx+half).step_by(sx){total+=1;if dark(image.pixels[yy*w+xx]){n+=1;}}}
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
  let [w,h]=image.size;if !geo::usable_frame(image.size,geo::FARM_FRAME_MIN)||w.checked_mul(h)!=Some(image.pixels.len()){return true;}
 let(mut dark,mut total)=(0usize,0usize);
 for y in (h/5..h*4/5).step_by(geo::y(h,geo::LOADING_SAMPLE_STEP[1]).max(1)){for x in (w/4..w*4/5).step_by(geo::x(w,geo::LOADING_SAMPLE_STEP[0]).max(1)){let c=image.pixels[y*w+x];total+=1;if c.r().max(c.g()).max(c.b())<30{dark+=1;}}}
 total==0||dark*100>=total*90
}

#[cfg(test)]
mod tests {
 use super::*;
 const BLUE_GREY:egui::Color32=egui::Color32::from_rgb(45,45,65);
 const SKY:egui::Color32=egui::Color32::from_rgb(200,210,225);

 fn paint(image:&mut egui::ColorImage,[l,t,r,b]:[usize;4],color:egui::Color32){
  // The reference layout scales uniformly: the game letterboxes inside the
  // client, so the height does not stretch a 16:9 UI on a 1500 x 1400 window
  // (measured: a 44 px button stays ~50 px, not 85).
  let [w,_]=image.size;
  let s=|v:usize|(v as u128*w as u128/1280) as usize;
  for y in s(t)..s(b){
   image.pixels[y*w+s(l)..y*w+s(r)].fill(color);
  }
 }

 #[test]
 fn groups_and_monsters_match_at_three_resolutions(){
  for size in geo::TEST_SIZES {
   let mut frame=egui::ColorImage::new(size,SKY);
   for rect in [[400,200,510,280],[560,200,610,270],[680,200,790,235],[870,160,960,560],[1020,200,1170,310]]{
    paint(&mut frame,rect,BLUE_GREY);
   }
   paint(&mut frame,[1024,204,1166,306],SKY); // outline: low fill
   assert_eq!(manual_boxes(&frame).len(),1,"groups at {size:?}");
   frame.pixels.fill(SKY);
   for rect in [[460,350,500,390],[520,350,536,370],[550,350,600,370],[620,350,660,424],[710,350,810,450]]{
    paint(&mut frame,rect,BLUE_GREY);
   }
   assert_eq!(monster_boxes(&frame).len(),1,"monsters at {size:?}");
   let [w,h]=size;
   let (line,xp,inset)=group_crop(size,geo::x(w,100));
   assert!(line.abs_diff(geo::y(h,20))<=1 && xp.abs_diff(geo::y(h,19))<=1);
   assert_eq!(inset,geo::x(w,5));
   assert_eq!(group_crop(size,geo::x(w,20)).2,geo::x(w,2));
  }
 }

 #[test]
 fn monster_boxes_include_small_incarnam_bodies_but_not_narrow_noise(){
  for size in geo::TEST_SIZES {
   let mut frame=egui::ColorImage::new(size,SKY);
   paint(&mut frame,[460,350,480,373],BLUE_GREY); // ~40 × 46 at 2560-wide
   paint(&mut frame,[520,350,536,370],BLUE_GREY); // below the measured band
   paint(&mut frame,[600,350,623,360],BLUE_GREY); // flat decoration
   let boxes=monster_boxes(&frame);
   assert_eq!(boxes.len(),1,"at {size:?}");
   assert!(boxes[0].x.abs_diff(geo::x(size[0],470) as i32)<=2);
  }
 }

 #[test]
 fn monster_boxes_keep_bright_eyes_and_reject_clipped_candidates(){
  let [w,h]=[1465,1167]; // odd size exercises the last half-resolution sample
  let mut frame=egui::ColorImage::new([w,h],SKY);
  let paint=|frame:&mut egui::ColorImage,[l,t,r,b]:[usize;4],c|{
   for y in t..b {frame.pixels[y*w+l..y*w+r].fill(c);}
  };
  paint(&mut frame,[810,150,850,166],egui::Color32::from_rgb(96,99,116));
  paint(&mut frame,[810,166,850,194],BLUE_GREY);
  paint(&mut frame,[820,170,840,181],SKY);
  paint(&mut frame,[1425,200,w,244],BLUE_GREY); // clipped at the right edge
  paint(&mut frame,[600,0,640,44],BLUE_GREY); // clipped at the top
  paint(&mut frame,[900,300,980,400],egui::Color32::BLACK); // map void
  let boxes=monster_boxes(&frame);
  assert_eq!(boxes.len(),1);
  assert_eq!((boxes[0].x,boxes[0].y,boxes[0].width,boxes[0].height),(830,150,40,44));
 }

 #[test]
 fn victory_and_loading_match_at_three_resolutions(){
  for size in geo::TEST_SIZES {
   let mut frame=egui::ColorImage::new(size,egui::Color32::BLACK);
   assert!(loading_frame(&frame),"black frame at {size:?}");
   frame.pixels.fill(SKY);
   assert!(!loading_frame(&frame),"clear frame at {size:?}");
   let gold=egui::Color32::from_rgb(210,155,35);
   paint(&mut frame,[526,200,754,222],gold);
   assert!(!victory_visible(&frame),"gold alone at {size:?}");
   paint(&mut frame,[525,225,755,402],BLUE_GREY);
   assert!(victory_visible(&frame),"ribbon and result panel at {size:?}");
  }
 }

 #[test]
 fn malformed_capture_is_not_actionable() {
  let image=egui::ColorImage{size:[640,480],pixels:vec![]};
  assert!(loading_frame(&image));
  assert!(crate::combat_vision::action_button(&image).is_none());
  assert!(!victory_visible(&image));
  assert!(victory_text(&image).is_err());
  assert!(monster_boxes(&image).is_empty());
  assert!(manual_boxes(&image).is_empty());
  assert!(scan(&image).is_err());
 }
}
