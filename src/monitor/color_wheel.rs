//! Hue ring and a rotating hue/white/black triangle, in display sRGB.
use crate::led::Color;
use eframe::egui::{self, Color32, Pos2, Sense, Stroke, Vec2};
use std::f32::consts::{FRAC_PI_2, TAU};

fn raw_weights(p: Pos2, [a, b, c]: [Pos2; 3]) -> [f32; 3] {
    let cross = |a: Vec2, b: Vec2| a.x * b.y - a.y * b.x;
    let denominator = cross(b - a, c - a);
    let w = cross(p - a, c - a) / denominator;
    let k = cross(b - a, p - a) / denominator;
    [1.0 - w - k, w, k]
}

fn weights(point: Pos2, vertices: [Pos2; 3]) -> [f32; 3] {
    let raw = raw_weights(point, vertices);
    if raw.iter().all(|w| *w >= 0.0) {
        return raw;
    }
    let mut closest = vertices[0];
    let mut distance = f32::INFINITY;
    for i in 0..3 {
        let a = vertices[i];
        let b = vertices[(i + 1) % 3];
        let edge = b - a;
        let t = ((point - a).dot(edge) / edge.length_sq()).clamp(0.0, 1.0);
        let candidate = a + t * edge;
        let d = candidate.distance_sq(point);
        if d < distance {
            closest = candidate;
            distance = d;
        }
    }
    let mut result = raw_weights(closest, vertices).map(|v| v.clamp(0.0, 1.0));
    let sum: f32 = result.iter().sum();
    for w in &mut result {
        *w /= sum;
    }
    result
}

fn point_from_sv(s: f32, v: f32, t: [Pos2; 3]) -> Pos2 {
    let p =
        t[0].to_vec2() * (s * v) + t[1].to_vec2() * ((1.0 - s) * v) + t[2].to_vec2() * (1.0 - v);
    Pos2::new(p.x, p.y)
}

fn sv_from_point(p: Pos2, t: [Pos2; 3]) -> (f32, f32) {
    let [h, w, _] = weights(p, t);
    let value = h + w;
    (if value > 0.00001 { h / value } else { 0.0 }, value)
}

#[derive(Clone, Copy)]
enum DragPart {
    Hue,
    Triangle,
}

#[derive(Default)]
pub(super) struct ColorWheel {
    hsv: egui::ecolor::Hsva,
    last: Option<Color>,
    drag: Option<DragPart>,
    hex: String,
}

fn srgb(hsv: egui::ecolor::Hsva) -> Color32 {
    let [r, g, b] = hsv
        .to_rgb()
        .map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8);
    Color32::from_rgb(r, g, b)
}

fn marker(painter: &egui::Painter, center: Pos2, radius: f32) {
    painter.circle_stroke(center, radius, Stroke::new(2.5_f32, Color32::BLACK));
    painter.circle_stroke(center, radius, Stroke::new(1.0_f32, Color32::WHITE));
}

impl ColorWheel {
    fn sync(&mut self, color: Color) {
        if self.last == Some(color) {
            return;
        }
        let mut hsv =
            egui::ecolor::Hsva::from_rgb([color.0, color.1, color.2].map(|v| v as f32 / 255.0));
        if hsv.s == 0.0 {
            hsv.h = self.hsv.h;
        }
        self.hsv = hsv;
        self.last = Some(color);
        self.hex = color.to_hex();
    }

    pub(super) fn show(&mut self, ui: &mut egui::Ui, color: &mut Color) -> bool {
        self.sync(*color);
        let original = *color;
        let width = ui.available_width();
        let side = width.min(224.0);
        let (rect, response) =
            ui.allocate_exact_size(Vec2::new(width, side), Sense::click_and_drag());
        response.widget_info(|| {
            egui::WidgetInfo::labeled(egui::WidgetType::Other, true, crate::i18n::text("Farbkreis und Farbdreieck"))
        });
        let center = rect.center();
        let outer = side * 0.46;
        let inner = outer - side * 0.085;
        let triangle = |h: f32| {
            [0.0, TAU / 3.0, -TAU / 3.0]
                .map(|offset| center + Vec2::angled(h * TAU - FRAC_PI_2 + offset) * (inner - 6.0))
        };
        let t = triangle(self.hsv.h);
        if ui.is_enabled()
            && response.contains_pointer()
            && ui.input(|i| i.pointer.primary_pressed())
        {
            if let Some(p) = ui.input(|i| i.pointer.interact_pos()) {
                let distance = p.distance(center);
                self.drag = if distance >= inner && distance <= outer {
                    Some(DragPart::Hue)
                } else if raw_weights(p, t).iter().all(|v| *v >= 0.0) {
                    Some(DragPart::Triangle)
                } else {
                    None
                };
            }
        }
        if let (Some(part), Some(p)) = (self.drag, ui.input(|i| i.pointer.interact_pos())) {
            match part {
                DragPart::Hue => {
                    self.hsv.h =
                        ((p.y - center.y).atan2(p.x - center.x) + FRAC_PI_2).rem_euclid(TAU) / TAU
                }
                DragPart::Triangle => {
                    (self.hsv.s, self.hsv.v) = sv_from_point(p, t);
                }
            }
            let c = srgb(self.hsv);
            *color = Color(c.r(), c.g(), c.b());
            self.last = Some(*color);
            self.hex = color.to_hex();
        }
        if !ui.input(|i| i.pointer.primary_down()) {
            self.drag = None;
        }

        let painter = ui.painter_at(rect);
        let mut ring = egui::Mesh::default();
        const SEGMENTS: u32 = 120;
        for i in 0..=SEGMENTS {
            let hue = i as f32 / SEGMENTS as f32;
            let direction = Vec2::angled(hue * TAU - FRAC_PI_2);
            let c = srgb(egui::ecolor::Hsva::new(hue, 1.0, 1.0, 1.0));
            ring.colored_vertex(center + inner * direction, c);
            ring.colored_vertex(center + outer * direction, c);
            if i < SEGMENTS {
                let b = i * 2;
                ring.add_triangle(b, b + 1, b + 2);
                ring.add_triangle(b + 1, b + 3, b + 2);
            }
        }
        painter.add(egui::Shape::mesh(ring));
        let t = triangle(self.hsv.h);
        let hue = srgb(egui::ecolor::Hsva::new(self.hsv.h, 1.0, 1.0, 1.0));
        let mut mesh = egui::Mesh::default();
        // Subdivide to keep gamma-space colors in agreement with the RGB sliders.
        let mut tri = |points: [(u32, u32); 3]| {
            let base = mesh.vertices.len() as u32;
            for (i, j) in points {
                let h = i as f32 / 24.0;
                let w = j as f32 / 24.0;
                let p = t[0].to_vec2() * h + t[1].to_vec2() * w + t[2].to_vec2() * (1.0 - h - w);
                let channel = |c: u8| (h * c as f32 + w * 255.0).clamp(0.0, 255.0).round() as u8;
                mesh.colored_vertex(
                    Pos2::new(p.x, p.y),
                    Color32::from_rgb(channel(hue.r()), channel(hue.g()), channel(hue.b())),
                );
            }
            mesh.add_triangle(base, base + 1, base + 2);
        };
        for i in 0..24 {
            for j in 0..24 - i {
                tri([(i, j), (i + 1, j), (i, j + 1)]);
                if i + j + 1 < 24 {
                    tri([(i + 1, j), (i + 1, j + 1), (i, j + 1)]);
                }
            }
        }
        painter.add(egui::Shape::mesh(mesh));
        marker(
            &painter,
            center + Vec2::angled(self.hsv.h * TAU - FRAC_PI_2) * (inner + outer) * 0.5,
            4.0,
        );
        marker(&painter, point_from_sv(self.hsv.s, self.hsv.v, t), 4.0);

        let mut rgb = [color.0, color.1, color.2];
        for (i, name) in [crate::i18n::text("Rot"), crate::i18n::text("Grün"), crate::i18n::text("Blau")].iter().enumerate() {
            ui.horizontal(|ui| {
                ui.add_sized([38.0, 20.0], egui::Label::new(*name));
                ui.add(egui::Slider::new(&mut rgb[i], 0..=255));
            });
        }
        *color = Color(rgb[0], rgb[1], rgb[2]);
        self.sync(*color);
        ui.horizontal(|ui| {
            ui.label("Hex");
            if ui
                .add(
                    egui::TextEdit::singleline(&mut self.hex)
                        .desired_width(86.0)
                        .hint_text("#00AAFF"),
                )
                .changed()
            {
                if let Some(c) = Color::from_hex(&self.hex) {
                    *color = c;
                    self.sync(c);
                }
            }
            let (swatch, _) = ui.allocate_exact_size(Vec2::new(40.0, 20.0), Sense::hover());
            ui.painter()
                .rect_filled(swatch, 3.0, Color32::from_rgb(color.0, color.1, color.2));
        });
        if Color::from_hex(&self.hex).is_none() {
            ui.colored_label(
                ui.visuals().error_fg_color,
                crate::i18n::text("Sechs Hex-Ziffern eingeben, z. B. #00AAFF."),
            );
        }
        *color != original
    }

    pub(super) fn presets(ui: &mut egui::Ui, color: &mut Color) -> bool {
        let original = *color;
        const PRESETS: [[u8; 3]; 22] = [
            [255, 255, 255],
            [170, 170, 170],
            [255, 0, 0],
            [255, 85, 0],
            [255, 170, 0],
            [255, 255, 0],
            [170, 255, 0],
            [85, 255, 0],
            [0, 255, 0],
            [0, 255, 85],
            [0, 255, 170],
            [0, 0, 0],
            [85, 85, 85],
            [255, 0, 85],
            [255, 0, 170],
            [255, 0, 255],
            [170, 0, 255],
            [85, 0, 255],
            [0, 0, 255],
            [0, 85, 255],
            [0, 170, 255],
            [0, 255, 255],
        ];
        for row in PRESETS.chunks(11) {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                for &[r, g, b] in row {
                    let c = Color(r, g, b);
                    let response = ui.add(
                        egui::Button::new("")
                            .fill(Color32::from_rgb(r, g, b))
                            .min_size(Vec2::splat(20.0))
                            .stroke(Stroke::new(
                                if *color == c { 2.0_f32 } else { 1.0_f32 },
                                if *color == c {
                                    ui.visuals().selection.bg_fill
                                } else {
                                    ui.visuals().widgets.noninteractive.bg_stroke.color
                                },
                            )),
                    );
                    response.widget_info(|| {
                        egui::WidgetInfo::labeled(
                            egui::WidgetType::Button,
                            true,
                            crate::tr_format!("Farbe {}", "Color {}", c.to_hex()),
                        )
                    });
                    if response.on_hover_text(c.to_hex()).clicked() {
                        *color = c;
                    }
                }
            });
        }
        *color != original
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn triangle_selection_reaches_color_white_and_black() {
        let t = [Pos2::new(100., 0.), Pos2::new(0., 100.), Pos2::ZERO];
        assert_eq!(sv_from_point(t[0], t), (1., 1.));
        assert_eq!(sv_from_point(t[1], t), (0., 1.));
        assert_eq!(sv_from_point(t[2], t), (0., 0.));
    }

    #[test]
    fn triangle_round_trip_and_outside_drag_stays_on_edge() {
        let t = [Pos2::new(100., 0.), Pos2::new(0., 100.), Pos2::ZERO];
        for (s, v) in [(0.2, 0.8), (1., 0.5), (0., 0.4)] {
            let (ss, vv) = sv_from_point(point_from_sv(s, v, t), t);
            assert!((ss - s).abs() < 0.0001 && (vv - v).abs() < 0.0001);
        }
        assert_eq!(sv_from_point(Pos2::new(80., 80.), t), (0.5, 1.));
        assert_eq!(sv_from_point(Pos2::new(-40., -20.), t), (0., 0.));
    }
}
