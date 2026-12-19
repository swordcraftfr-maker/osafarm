use eframe::egui;
pub const PAGES: [&str; 10] = ["Tableau de bord", "Personnage", "Vision & OCR", "Farming", "Combat", "Stratégie", "Bestiaire", "Historique", "Journal", "Paramètres"];
pub fn theme(ctx: &egui::Context) {
    let mut style = (*ctx.style()).clone();
    style.visuals = egui::Visuals::dark();
    style.visuals.panel_fill = egui::Color32::from_rgb(16, 21, 31);
    style.visuals.window_fill = egui::Color32::from_rgb(26, 35, 49);
    style.visuals.widgets.inactive.bg_fill = egui::Color32::from_rgb(35, 46, 62);
    style.visuals.selection.bg_fill = egui::Color32::from_rgb(30, 95, 83);
    style.spacing.item_spacing = egui::vec2(10.0, 9.0);
    style.spacing.button_padding = egui::vec2(12.0, 7.0);
    ctx.set_style(style);
}
pub fn navigation(ui: &mut egui::Ui, page: &mut usize) {
    ui.label(egui::RichText::new("ESPACE DE TRAVAIL").small().color(egui::Color32::GRAY));
    for (i, name) in PAGES.iter().enumerate() {
        if ui.selectable_label(*page == i, *name).clicked() { *page = i; }
    }
}
pub fn metric(ui: &mut egui::Ui, label: &str, value: &str) {
    egui::Frame::none().fill(egui::Color32::from_rgb(26, 35, 49))
        .inner_margin(egui::Margin::same(12.0)).rounding(8.0).show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.label(egui::RichText::new(label).small().color(egui::Color32::LIGHT_GRAY));
            ui.label(egui::RichText::new(value).size(20.0).color(egui::Color32::from_rgb(90, 220, 183)));
        });
}

pub fn session_button(ui: &mut egui::Ui, label: &str, icon: usize, enabled: bool, fill: egui::Color32) -> bool {
    let width=ui.available_width();
    let response=ui.add_enabled(enabled,egui::Button::new("").fill(fill).rounding(6.0).min_size(egui::vec2(width,34.0)));
    let p=ui.painter();
    let c=if enabled {egui::Color32::WHITE} else {egui::Color32::GRAY};
    let center=response.rect.left_center()+egui::vec2(17.0,0.0);
    let stroke=egui::Stroke::new(1.7,c);
    match icon {
        0 => {
            let points:Vec<_>=(0..=20).map(|i| { let a=0.4+i as f32*0.26; center+egui::vec2(a.cos()*6.0,a.sin()*6.0) }).collect();
            p.add(egui::Shape::line(points,stroke));
            p.line_segment([center+egui::vec2(5.0,-5.0),center+egui::vec2(6.0,0.0)],stroke);
            p.line_segment([center+egui::vec2(6.0,0.0),center+egui::vec2(1.0,-1.0)],stroke);
        }
        1 => { p.add(egui::Shape::convex_polygon(vec![center+egui::vec2(-4.0,-7.0),center+egui::vec2(7.0,0.0),center+egui::vec2(-4.0,7.0)],c,egui::Stroke::NONE)); }
        2 => { for x in [-3.0,3.0] { p.rect_filled(egui::Rect::from_center_size(center+egui::vec2(x,0.0),egui::vec2(3.0,13.0)),1.0,c); } }
        _ => { p.rect_filled(egui::Rect::from_center_size(center,egui::vec2(12.0,12.0)),2.0,c); }
    }
    p.text(response.rect.left_center()+egui::vec2(34.0,0.0),egui::Align2::LEFT_CENTER,label,egui::FontId::proportional(14.0),c);
    response.clicked()
}
