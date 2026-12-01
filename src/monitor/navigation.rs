//! Top navigation with original Logitech icons and Windows-themed button states.
use super::{Tab, TABS};
use eframe::egui::{self, Color32, Rect, Sense, Stroke, StrokeKind, TextureHandle, Vec2};

const ICONS: [&[u8]; 9] = [
    include_bytes!("../../assets/logitech-g13/navigation/home_off.png"),
    include_bytes!("../../assets/logitech-g13/navigation/input_tracker_off.png"),
    include_bytes!("../../assets/logitech-g13/navigation/profiletogo_off.png"),
    include_bytes!("../../assets/logitech-g13/navigation/gkey_off.png"),
    include_bytes!("../../assets/logitech-g13/navigation/folder_normal.png"),
    include_bytes!("../../assets/logitech-g13/navigation/lcd_off.png"),
    include_bytes!("../../assets/logitech-g13/navigation/backlight_off.png"),
    include_bytes!("../../assets/logitech-g13/navigation/btn_settings_off.png"),
    include_bytes!("../../assets/logitech-g13/navigation/btn_help_off.png"),
];

#[derive(Default)]
pub(super) struct Navigation {
    icons: Vec<Option<TextureHandle>>,
}

impl Navigation {
    pub(super) fn show(&mut self, ui: &mut egui::Ui, active: &mut Tab) {
        if self.icons.is_empty() {
            self.icons = ICONS
                .iter()
                .enumerate()
                .map(|(i, bytes)| {
                    match image::load_from_memory_with_format(bytes, image::ImageFormat::Png) {
                        Ok(image) => {
                            let image = image.into_rgba8();
                            Some(ui.ctx().load_texture(
                                format!("nav-{i}"),
                                egui::ColorImage::from_rgba_unmultiplied(
                                    [image.width() as usize, image.height() as usize],
                                    image.as_raw(),
                                ),
                                egui::TextureOptions::LINEAR,
                            ))
                        }
                        Err(error) => {
                            log::warn!("Navigation icon {i}: {error}");
                            None
                        }
                    }
                })
                .collect();
        }
        let gap = 8.0;
        let width = 88.0;
        egui::ScrollArea::horizontal()
            .id_salt("top-navigation")
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = gap;
                    for (i, (tab, label)) in TABS.into_iter().enumerate() {
                        let label = crate::i18n::text(label);
                        let (rect, response) =
                            ui.allocate_exact_size(Vec2::new(width, 72.0), Sense::click());
                        if response.clicked() {
                            *active = tab;
                        }
                        let selected = *active == tab;
                        response.widget_info(|| {
                            egui::WidgetInfo::selected(
                                egui::WidgetType::Button,
                                true,
                                selected,
                                label,
                            )
                        });
                        let visuals = ui.visuals();
                        let painter = ui.painter_at(rect);
                        if selected || response.hovered() || response.has_focus() {
                            painter.rect_filled(
                                rect.shrink(1.0),
                                8.0,
                                visuals.widgets.inactive.bg_fill,
                            );
                            if response.has_focus() {
                                painter.rect_stroke(
                                    rect.shrink(1.0),
                                    8.0,
                                    Stroke::new(1.5_f32, visuals.selection.bg_fill),
                                    StrokeKind::Inside,
                                );
                            }
                        }
                        if let Some(texture) = &self.icons[i] {
                            let max_size = if tab == Tab::Catalog {
                                Vec2::new(46.0, 52.0)
                            } else {
                                Vec2::splat(64.0)
                            };
                            let icon_rect = Rect::from_center_size(
                                rect.center() - Vec2::new(0.0, 2.0),
                                max_size,
                            );
                            painter.image(
                                texture.id(),
                                icon_rect,
                                Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0)),
                                Color32::WHITE,
                            );
                        }
                        if selected {
                            let underline = Rect::from_center_size(
                                rect.center_bottom() - Vec2::new(0.0, 4.0),
                                Vec2::new(56.0, 3.0),
                            );
                            painter.rect_filled(underline, 1.5, visuals.selection.bg_fill);
                        }
                        response.on_hover_text(label);
                    }
                });
            });
    }
}
