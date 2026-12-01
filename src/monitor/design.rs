//! Shared presentation for the existing egui pages.
use eframe::egui::{self, Color32, FontFamily, FontId, Frame, Margin, RichText, Stroke};

pub(super) fn setup(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    if let Some(windows) = std::env::var_os("WINDIR") {
        let dir = std::path::PathBuf::from(windows).join("Fonts");
        for (name, file) in [
            ("Segoe UI", "segoeui.ttf"),
            ("Segoe UI Semibold", "seguisb.ttf"),
        ] {
            if let Ok(bytes) = std::fs::read(dir.join(file)) {
                fonts
                    .font_data
                    .insert(name.into(), egui::FontData::from_owned(bytes).into());
                if name == "Segoe UI" {
                    fonts
                        .families
                        .entry(FontFamily::Proportional)
                        .or_default()
                        .insert(0, name.into());
                } else {
                    fonts
                        .families
                        .insert(FontFamily::Name(name.into()), vec![name.into()]);
                }
            }
        }
    }
    let heading = if fonts
        .families
        .contains_key(&FontFamily::Name("Segoe UI Semibold".into()))
    {
        FontFamily::Name("Segoe UI Semibold".into())
    } else {
        FontFamily::Proportional
    };
    ctx.set_fonts(fonts);
    ctx.all_styles_mut(|style| {
        style
            .text_styles
            .insert(egui::TextStyle::Heading, FontId::new(24., heading.clone()));
        style
            .text_styles
            .insert(egui::TextStyle::Body, FontId::proportional(15.));
        style
            .text_styles
            .insert(egui::TextStyle::Button, FontId::proportional(14.));
        style
            .text_styles
            .insert(egui::TextStyle::Small, FontId::proportional(12.));
        style.spacing.item_spacing = egui::vec2(10., 10.);
        style.spacing.button_padding = egui::vec2(14., 8.);
        style.spacing.interact_size.y = 36.;
        style.spacing.window_margin = Margin::same(20);
        style.spacing.menu_margin = Margin::same(8);
        style.spacing.combo_height = 260.;
        style.interaction.tooltip_delay = 0.45;
    });
}

fn mix(a: Color32, b: Color32, amount: f32) -> Color32 {
    Color32::from_rgb(
        egui::lerp(a.r() as f32..=b.r() as f32, amount).round() as u8,
        egui::lerp(a.g() as f32..=b.g() as f32, amount).round() as u8,
        egui::lerp(a.b() as f32..=b.b() as f32, amount).round() as u8,
    )
}

fn high_contrast(ctx: &egui::Context) -> bool {
    ctx.data(|data| data.get_temp(egui::Id::new("windows-high-contrast")))
        .unwrap_or(false)
}

pub(super) fn canvas(ctx: &egui::Context) -> Color32 {
    let style = ctx.style();
    let v = &style.visuals;
    if v.dark_mode && !high_contrast(ctx) {
        mix(v.panel_fill, Color32::BLACK, 0.28)
    } else {
        v.panel_fill
    }
}

pub(super) fn surface(ctx: &egui::Context) -> Color32 {
    let style = ctx.style();
    let v = &style.visuals;
    if v.dark_mode || high_contrast(ctx) {
        v.panel_fill
    } else {
        mix(v.panel_fill, Color32::WHITE, 0.8)
    }
}

pub(super) fn card(ui: &egui::Ui) -> Frame {
    Frame::new()
        .fill(surface(ui.ctx()))
        .corner_radius(12)
        .stroke(ui.visuals().widgets.noninteractive.bg_stroke)
        .inner_margin(20)
}

pub(super) fn field(ui: &mut egui::Ui, value: &mut String, hint: &str) -> egui::Response {
    ui.add_sized(
        [ui.available_width(), 40.],
        egui::TextEdit::singleline(value)
            .margin(egui::vec2(12., 10.))
            .hint_text(hint),
    )
}

pub(super) fn caption(ui: &mut egui::Ui, text: &str) {
    ui.label(
        RichText::new(text)
            .size(12.)
            .color(ui.visuals().weak_text_color()),
    );
}

pub(super) fn primary(ui: &egui::Ui, text: &str) -> egui::Button<'static> {
    egui::Button::new(RichText::new(text.to_owned()).color(ui.visuals().selection.stroke.color))
        .fill(ui.visuals().selection.bg_fill)
        .stroke(Stroke::NONE)
        .min_size(egui::vec2(180., 40.))
}
