use eframe::egui;
pub struct Binding { pub label:String, pub key:String, pub hold:bool }
pub struct Profile { rows:Vec<Binding> }
impl Default for Profile {
 fn default()->Self {
  let mut rows=Vec::new();
  for (label,key,hold) in [
   ("Inventaire","I",false),("Interactions","Y",true),("Informations monstres hors combat","Z",false),
   ("Informations des entités","",false),("Passer son tour","",false),("Prêt en combat","",false),
   ("Caractéristiques","",false),("Sorts","",false),("Carte du monde","",false),("Quêtes","",false),
   ("Métiers","",false),("Bestiaire","",false),("Amis","",false),("Guilde","",false),("Alliance","",false),
   ("Monture","",false),("Succès","",false),("Équipement","",false),("Chat","",false),("Fermer une fenêtre","",false),
   ("Mode tactique","",false),("Mode créatures","",false),("Afficher la grille","",false),("Afficher les PV","",false),
   ("Afficher les déplacements","",false),("Fin de placement","",false),("Objets rapides","",false)
  ] {rows.push(Binding{label:label.into(),key:key.into(),hold});}
  for (i,key) in ["&","é","\"","'","(","-","è","_","ç","à",")","="].iter().enumerate(){
   rows.push(Binding{label:format!("Sort {}",i+1),key:key.to_string(),hold:false});
   rows.push(Binding{label:format!("Sort {}",i+13),key:format!("Ctrl + {key}"),hold:false});
  }
  Self{rows}
 }
}
impl Profile {
 pub fn ui(&mut self,ui:&mut egui::Ui){
  ui.heading("Raccourcis du jeu");
  ui.label("Profil AZERTY — les touches inconnues restent à renseigner selon le client.");
  ui.small("Configuration en mémoire pour cette session de l'application. Aucun envoi de touche depuis cette page.");
  if ui.button("Rétablir les valeurs initiales").clicked(){*self=Self::default();}
  egui::ScrollArea::vertical().id_salt("game_shortcuts").show(ui,|ui|{
   for (title,start,end) in [("Interface et combat",0,27),("Barres de sorts",27,self.rows.len())] {
    ui.heading(title);
    egui::Grid::new(title).striped(true).num_columns(3).show(ui,|ui|{
     ui.strong("Commande");ui.strong("Touche");ui.strong("Maintien");ui.end_row();
     for row in &mut self.rows[start..end] {
      ui.label(&row.label);
      ui.add(egui::TextEdit::singleline(&mut row.key).desired_width(100.0).hint_text("À définir"));
      if row.label=="Interactions" {row.hold=true;ui.label("Obligatoire");}else{ui.checkbox(&mut row.hold,"");}
      ui.end_row();
     }
    });
   }
  });
 }
}
