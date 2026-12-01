//! Clickable, code-drawn G13 layout. No vendor artwork is bundled.
use std::collections::HashMap;
use eframe::egui::{self, Align2, FontId, Rect, Sense, Stroke, StrokeKind, Vec2};
use crate::protocol::G13Key;

pub(super) fn show(
    ui: &mut egui::Ui,
    selected: &mut G13Key,
    bindings: &HashMap<G13Key, String>,
    labels: &HashMap<G13Key, String>,
    profile: &str,
) {
    let scale = (ui.available_width() / 510.0).clamp(0.65, 1.1);
    let (area, _) = ui.allocate_exact_size(Vec2::new(510.0, 575.0) * scale, Sense::hover());
    let at = |x: f32, y: f32| area.min + Vec2::new(x, y) * scale;
    let rect = |x: f32, y: f32, w: f32, h: f32| Rect::from_min_size(at(x, y), Vec2::new(w,h)*scale);
    let visuals = ui.visuals();
    let accent = visuals.selection.bg_fill;
    let painter = ui.painter();
    painter.add(egui::Shape::convex_polygon(
        [(95., 12.), (398., 12.), (466., 75.), (498., 230.),
         (470., 430.), (434., 558.), (75., 558.), (18., 420.), (3., 222.), (41., 79.)]
            .into_iter().map(|(x,y)|at(x,y)).collect(),
        visuals.panel_fill, Stroke::new(2.0_f32, visuals.widgets.noninteractive.bg_stroke.color)));
    painter.rect_filled(rect(126., 36., 254., 66.), 7.0, visuals.extreme_bg_color);
    painter.text(at(253., 51.), Align2::CENTER_TOP, crate::i18n::text("G13  /  SPIELPROFIL"), FontId::monospace(12.*scale), visuals.text_color());
    let short_profile: String = profile.chars().take(27).collect();
    painter.text(at(253., 78.), Align2::CENTER_CENTER, short_profile, FontId::monospace(12.*scale), visuals.text_color());
    for i in 0..4 {
        painter.rect_filled(rect(142.+i as f32*57., 113., 42., 8.), 2.0, visuals.widgets.noninteractive.bg_stroke.color);
    }
    painter.rect_filled(rect(92., 438., 328., 92.), 24.0, visuals.panel_fill);
    painter.text(at(256., 481.), Align2::CENTER_CENTER, "G13", FontId::proportional(32.*scale), visuals.widgets.hovered.bg_fill);

    let mut button = |key: G13Key, r: Rect| {
        let response = ui.interact(r, ui.id().with(format!("device-{key:?}")), Sense::click());
        if response.clicked() { *selected = key; }
        let chosen = *selected == key;
        let fill = if chosen { visuals.selection.bg_fill } else if response.hovered() { visuals.widgets.hovered.bg_fill } else { visuals.widgets.inactive.bg_fill };
        let painter = ui.painter();
        painter.rect_filled(r, 5.0, fill);
        painter.rect_stroke(r, 5.0, Stroke::new(if chosen {2.0_f32} else {1.0_f32}, if chosen {accent} else {visuals.widgets.inactive.bg_stroke.color}), StrokeKind::Inside);
        let name = match key { G13Key::Btn1 => crate::i18n::text("Daumen 1").into(), G13Key::Btn2 => crate::i18n::text("Daumen 2").into(), G13Key::Stick => "Stick".into(), _=>format!("{key:?}") };
        response.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::SelectableLabel, true, chosen, &name));
        painter.text(r.center_top()+Vec2::new(0.,8.*scale), Align2::CENTER_TOP, &name, FontId::proportional(12.*scale), if chosen { visuals.selection.stroke.color } else { visuals.text_color() });
        let binding = bindings.get(&key).filter(|s|!s.is_empty()).map(String::as_str).unwrap_or("—");
        let label = labels.get(&key).filter(|s|!s.is_empty()).map(String::as_str).unwrap_or(binding);
        let short: String = label.chars().take(8).collect();
        painter.text(r.center_bottom()-Vec2::new(0.,7.*scale), Align2::CENTER_BOTTOM, short, FontId::monospace(10.*scale), if chosen { visuals.selection.stroke.color } else { visuals.text_color() });
        response.on_hover_text(format!("{key:?}\n{label}\n{binding}\nZum Bearbeiten anklicken"));
    };
    for (i, &key) in super::MODE_KEYS.iter().enumerate() {
        button(key, rect(93.+i as f32*82., 126., 78., 40.));
    }
    for (row, keys) in super::ROWS.iter().enumerate() {
        let (start, width) = match row { 0|1=>(30.,60.), 2=>(92.,60.), _=>(123.,81.) };
        for (col, &key) in keys.iter().enumerate() {
            button(key, rect(start+col as f32*(width+4.),175.+row as f32*58.,width,51.));
        }
    }
    button(G13Key::Btn1, rect(382., 361., 55., 66.));
    button(G13Key::Stick, rect(441., 360., 55., 57.));
    button(G13Key::Btn2, rect(423., 424., 73., 49.));
}
