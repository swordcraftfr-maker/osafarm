use eframe::egui;
pub struct Binding { pub label:String, pub key:String, pub hold:bool }
pub struct Profile { rows:Vec<Binding>, tab:usize, search:String }
impl Default for Profile {
 fn default()->Self {
  let mut rows=Vec::new();
  for (label,key,hold) in [
   ("Inventaire","I",false),("Interactions","Y",true),("Informations monstres hors combat","Z",true),
   ("Informations des entités","",false),("Passer son tour","",false),("Prêt en combat","",false),
   ("Caractéristiques","C",false),("Sorts","",false),("Carte du monde","",false),("Quêtes","",false),
   ("Métiers","",false),("Bestiaire","",false),("Amis","",false),("Guilde","",false),("Alliance","",false),
   ("Monture","",false),("Succès","",false),("Équipement","",false),("Chat","",false),("Fermer une fenêtre","",false),
   ("Mode tactique","",false),("Mode créatures","",false),("Afficher la grille","",false),("Afficher les PV","",false),
   ("Afficher les déplacements","",false),("Fin de placement","",false),("Objets rapides","",false)
  ] {rows.push(Binding{label:label.into(),key:key.into(),hold});}
  for (i,key) in ["&","é","\"","'","(","-","è","_","ç","à",")","="].iter().enumerate(){
   rows.push(Binding{label:format!("Sort {}",i+1),key:key.to_string(),hold:false});
   rows.push(Binding{label:format!("Sort {}",i+13),key:format!("Ctrl + {key}"),hold:false});
  }
  Self{rows,tab:0,search:String::new()}
 }
}
impl Profile {
 pub fn spell_key(&self,i:usize)->&str { if i>=24{return "";} &self.rows[27+(i%12)*2+i/12].key }

 pub fn ui(&mut self,ui:&mut egui::Ui){
  let accent=egui::Color32::from_rgb(72,217,176);
  let panel=egui::Color32::from_rgb(26,35,49);
  let frame=||egui::Frame::none().fill(panel).rounding(8.0).inner_margin(egui::Margin::same(12.0));
  frame().show(ui,|ui|{
   ui.set_width(ui.available_width());
   ui.heading("Raccourcis du jeu");
   ui.horizontal_wrapped(|ui|{
    ui.label(egui::RichText::new("AZERTY").strong().color(accent));
    ui.label(format!("{} / {} configurés",self.rows.iter().filter(|r|!r.key.trim().is_empty()).count(),self.rows.len()));
    ui.label("PostMessage · arrière-plan strict");
   });
   ui.small("Profil modifiable en mémoire. Aucun envoi de touche depuis cette page.");
   ui.horizontal_wrapped(|ui|{
    ui.add(egui::TextEdit::singleline(&mut self.search).desired_width(220.0).hint_text("Rechercher une commande…"));
    if ui.button("Effacer la recherche").clicked(){self.search.clear();}
    if ui.button("Réinitialiser").clicked(){*self=Self::default();}
   });
  });
  ui.add_space(10.0);
  ui.horizontal_wrapped(|ui|{
   for (i,title) in ["Vue générale","Interface","Combat & vision","Barres de sorts"].iter().enumerate(){
    ui.selectable_value(&mut self.tab,i,*title);
   }
  });
  let query=self.search.to_lowercase();
  let tab=self.tab;
  egui::ScrollArea::vertical().auto_shrink([false,false]).id_salt("game_shortcuts").show(ui,|ui|{
   for (title,indices,category) in [
    ("Interface du jeu",vec![0,6,7,8,9,10,11,12,13,14,15,16,17,18,19,26],1),
    ("Combat et observation",vec![1,2,3,4,5,20,21,22,23,24,25],2),
    ("Barre de sorts 1",(0..12).map(|i|27+i*2).collect::<Vec<_>>(),3),
    ("Barre de sorts 2 · Ctrl",(0..12).map(|i|28+i*2).collect::<Vec<_>>(),3)
   ] {
    if tab!=0 && tab!=category {continue;}
    let visible:Vec<usize>=indices.into_iter().filter(|&i|query.is_empty() || self.rows[i].label.to_lowercase().contains(&query) || self.rows[i].key.to_lowercase().contains(&query)).collect();
    if visible.is_empty(){continue;}
    ui.add_space(12.0);
    ui.heading(title);
    let available=ui.available_width();
    let gap=ui.spacing().item_spacing.x;
    let minimum=if category==3 {130.0}else{240.0};
    let columns=((available+gap)/(minimum+gap)).floor().clamp(1.0,if category==3 {12.0}else{4.0}) as usize;
    let outer=((available-gap*(columns-1) as f32)/columns as f32).floor().max(1.0);
    for chunk in visible.chunks(columns){
     ui.horizontal_top(|ui|{
      for &i in chunk {
       let row=&mut self.rows[i];
       ui.push_id(i,|ui|{
        ui.allocate_ui_with_layout(egui::vec2(outer,if category==3 {90.0}else{112.0}),egui::Layout::top_down(egui::Align::Min),|ui|{
         ui.set_max_width(outer);
         frame().show(ui,|ui|{
          let width=(outer-24.0).max(1.0);
          ui.set_width(width);
          ui.set_max_width(width);
          ui.set_min_height(if category==3 {65.0}else{88.0});
          ui.add(egui::Label::new(egui::RichText::new(&row.label).strong()).wrap());
          let configured=!row.key.trim().is_empty();
          ui.add_sized([width,26.0],egui::TextEdit::singleline(&mut row.key).hint_text("À définir").font(egui::TextStyle::Body));
          if row.label=="Interactions" {row.hold=true;ui.label(egui::RichText::new("Maintien obligatoire").color(egui::Color32::from_rgb(245,190,90)));}
          else if category!=3 {ui.checkbox(&mut row.hold,"Maintenir");}
          else {ui.small(if configured {"Appui"}else{"Non configuré"});}
         });
        });
       });
      }
     });
     ui.add_space(5.0);
    }
   }
  });
 }
}
