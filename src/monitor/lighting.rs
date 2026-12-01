use super::color_wheel::ColorWheel;
use crate::{config::ProfileSet, led::Color, protocol::MKey};
use eframe::egui::{self, Color32, Sense, Vec2};
use std::sync::{Arc, RwLock};

#[derive(Default)]
pub(super) struct LightingView {
    wheel: ColorWheel,
    preview: Option<(Color, egui::TextureHandle)>,
    save_error: Option<String>,
}

impl LightingView {
    pub(super) fn show(&mut self, ui: &mut egui::Ui, profiles: &Arc<RwLock<ProfileSet>>) {
        ui.heading(crate::i18n::text("Beleuchtung"));
        ui.label(crate::i18n::text("Farbe und Helligkeit der G13 einstellen."));
        ui.add_space(10.0);
        let mut cfg = profiles.read().unwrap().backlight_config();
        let original = cfg;
        let mut active = profiles.read().unwrap().active();
        let original_active = active;
        let names = {
            let p = profiles.read().unwrap();
            [MKey::M1, MKey::M2, MKey::M3].map(|m| p.name(m).unwrap_or(crate::i18n::text("Kein Profil")).to_string())
        };
        ui.horizontal_top(|ui| {
            ui.allocate_ui_with_layout(Vec2::new(322.0,ui.available_height()), egui::Layout::top_down(egui::Align::Min), |ui| {
                egui::ScrollArea::vertical().id_salt("lighting-controls").show(ui, |ui| {
                    egui::Frame::group(ui.style()).show(ui, |ui| {
                        ui.set_width(292.0);
                        ui.spacing_mut().slider_width = 176.0;
                        let slot = super::slot_index(active).unwrap_or(0);
                        let mut color = if cfg.per_profile { cfg.slot_colors[slot].unwrap_or(cfg.default_color) } else { cfg.default_color };
                        ui.label(egui::RichText::new(if cfg.per_profile { crate::tr_format!("Farbe für {active:?}", "Color for {active:?}") } else { "Allgemeine Farbe".into() }).strong().color(ui.visuals().text_color()));
                        let mut color_changed = self.wheel.show(ui,&mut color);
                        ui.add_space(6.0);
                        let mut brightness = (cfg.brightness*100.0).round() as u32;
                        ui.label(crate::i18n::text("Helligkeit"));
                        if ui.add(egui::Slider::new(&mut brightness,0..=100).suffix(" %")).changed() {
                            cfg.brightness = brightness as f32 / 100.0;
                        }
                        ui.add_space(10.0);
                        color_changed |= ColorWheel::presets(ui,&mut color);
                        if color_changed {
                            if cfg.per_profile { cfg.slot_colors[slot] = Some(color); }
                            else { cfg.default_color = color; }
                        }
                        ui.add_space(12.0);
                        ui.label(egui::RichText::new(crate::i18n::text("Erweitert")).strong().color(ui.visuals().text_color()));
                        ui.checkbox(&mut cfg.per_profile,crate::i18n::text("Beleuchtungseinstellung nach Profil aktivieren"));
                        if cfg.per_profile {
                            ui.label(crate::i18n::text("Aktives Profil"));
                            ui.horizontal(|ui| {
                                for (i,m) in [MKey::M1,MKey::M2,MKey::M3].into_iter().enumerate() {
                                    ui.selectable_value(&mut active,m,format!("{m:?}")).on_hover_text(&names[i]);
                                }
                            });
                            ui.small(&names[super::slot_index(active).unwrap_or(0)]);
                            if ui.button(crate::i18n::text("Allgemeine Farbe für dieses Profil verwenden")).clicked() {
                                cfg.slot_colors[super::slot_index(active).unwrap_or(0)] = None;
                            }
                        }
                        ui.checkbox(&mut cfg.mkey_indicator,crate::i18n::text("M-Tasten-Statusanzeigen einschalten"));
                        ui.add_space(8.0);
                        ui.weak(crate::i18n::text("Änderungen wirken sofort und werden automatisch gespeichert. 0 % schaltet die Beleuchtung aus."));
                        if let Some(error) = &self.save_error { ui.colored_label(ui.visuals().error_fg_color,error); }
                    });
                });
            });
            ui.separator();
            ui.vertical(|ui| {
                let rgb = crate::led::resolve(active,false,&cfg).rgb;
                let color = Color(rgb.0,rgb.1,rgb.2);
                ui.heading(crate::i18n::text("Farbvorschau"));
                ui.horizontal(|ui| {
                    let (r,_) = ui.allocate_exact_size(Vec2::new(30.0,20.0),Sense::hover());
                    ui.painter().rect_filled(r,3.0,Color32::from_rgb(rgb.0,rgb.1,rgb.2));
                    ui.label(crate::tr_format!("{} · {} % Helligkeit", "{} · {} % brightness",color.to_hex(),(cfg.brightness*100.0).round() as u32));
                });
                if self.preview.as_ref().map(|(c,_)|*c) != Some(color) {
                    match super::artwork::load_colored([rgb.0,rgb.1,rgb.2]) {
                        Ok(image) => {
                            let image = egui::ColorImage::from_rgba_unmultiplied([600,859],image.as_raw());
                            if let Some((c,texture)) = &mut self.preview { texture.set(image,egui::TextureOptions::LINEAR); *c=color; }
                            else { self.preview=Some((color,ui.ctx().load_texture("g13-lighting",image,egui::TextureOptions::LINEAR))); }
                        }
                        Err(error) => { ui.label(crate::tr_format!("Vorschau konnte nicht geladen werden: {error}", "Could not load preview: {error}")); }
                    }
                }
                if let Some((_,texture)) = &self.preview {
                    let size = ui.available_size();
                    let scale = (size.x/600.0).min(size.y.max(200.0)/859.0);
                    ui.add(egui::Image::new(texture).fit_to_exact_size(Vec2::new(600.0,859.0)*scale));
                }
            });
        });
        if cfg != original {
            let mut p = profiles.write().unwrap();
            p.set_backlight_default_color(cfg.default_color);
            p.set_backlight_brightness(cfg.brightness);
            p.set_backlight_per_profile(cfg.per_profile);
            p.set_backlight_mkey_indicator(cfg.mkey_indicator);
            for (i, c) in cfg.slot_colors.into_iter().enumerate() {
                p.set_backlight_slot_color(i, c);
            }
            self.save_error = p
                .persist_backlight()
                .err()
                .map(|e| crate::tr_format!("Speichern fehlgeschlagen: {e}", "Save failed: {e}"));
        }
        if active != original_active {
            profiles.write().unwrap().set_active(active);
        }
    }
}
