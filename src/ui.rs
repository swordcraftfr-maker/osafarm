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
