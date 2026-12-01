//! Embedded Logitech artwork with independent hit areas and editable assignment labels.
//! Asset origin and checksums are recorded in assets/logitech-g13/provenance.json.
use std::collections::HashMap;
use eframe::egui::{self, Color32, FontId, Pos2, Rect, Sense, Stroke, StrokeKind, TextureHandle, Vec2};
use crate::protocol::G13Key;
use super::geometry::{self, Selection, AREAS};

#[derive(Default)]
pub(super) struct DeviceView {
    texture: Option<TextureHandle>,
    attempted_color: Option<[u8; 3]>,
    pub overview: bool,
}

impl DeviceView {
    fn load(&mut self, ctx: &egui::Context, rgb: [u8; 3]) {
        if self.attempted_color == Some(rgb) {
            return;
        }
        self.attempted_color = Some(rgb);
        match super::artwork::load_colored(rgb) {
            Ok(rgba) => {
                let image = egui::ColorImage::from_rgba_unmultiplied([600, 859], rgba.as_raw());
                if let Some(texture) = &mut self.texture {
                    texture.set(image, egui::TextureOptions::LINEAR);
                } else {
                    self.texture = Some(ctx.load_texture("g13-device", image, egui::TextureOptions::LINEAR));
                }
            }
            Err(error) => log::error!("Embedded G13 artwork could not be decoded: {error}"),
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn show(&mut self, ui: &mut egui::Ui, selected: &mut Selection,
        bindings: &HashMap<G13Key,String>, labels: &HashMap<G13Key,String>,
        joy: &[String;4], joy_labels: &[String;4], profile: &str,
        lcd: &crate::lcd::Framebuffer, rgb: [u8; 3],
    ) {
        self.load(ui.ctx(), rgb);
        let Some(body) = &self.texture else {
            ui.weak(crate::i18n::text("Gerätegrafik konnte nicht geladen werden – schematische Ansicht."));
            let mut key = match selected { Selection::Key(k)=>*k,_=>G13Key::G1 };
            super::schematic::show(ui,&mut key,bindings,labels,profile);
            if matches!(selected,Selection::Key(_)) { *selected=Selection::Key(key); }
            return;
        };
        // Leave room to the right for the joystick direction and click callout.
        let source = if self.overview {
            Rect::from_min_max(Pos2::ZERO,Pos2::new(600.,859.))
        } else { Rect::from_min_max(Pos2::new(0.,130.),Pos2::new(670.,650.)) };
        let size = Vec2::new(ui.available_width(), ui.available_height().max(120.));
        let (canvas, _) = ui.allocate_exact_size(size,Sense::hover());
        let dest = geometry::fit(canvas.shrink(10.),source);
        let scale = dest.width()/source.width();
        let pos = |p: Pos2|geometry::transform(p,source,dest);
        let painter = ui.painter_at(canvas);
        let visuals = ui.visuals();
        painter.rect_filled(canvas,10.0,super::design::surface(ui.ctx()));
        let artwork = source.intersect(Rect::from_min_max(Pos2::ZERO,Pos2::new(600.,859.)));
        let uv = Rect::from_min_max(Pos2::new(artwork.min.x/600.,artwork.min.y/859.),Pos2::new(artwork.max.x/600.,artwork.max.y/859.));
        painter.image(body.id(),Rect::from_min_max(pos(artwork.min),pos(artwork.max)),uv,Color32::WHITE);
        if self.overview {
            let screen = Rect::from_min_max(pos(Pos2::new(198.,31.)),pos(Pos2::new(402.,86.)));
            painter.rect_filled(screen,1.0,Color32::from_rgb(22,37,26));
            let px=screen.width()/160.;
            for y in 0..43 { for x in 0..160 {
                if lcd.get(x,y) {
                    painter.rect_filled(Rect::from_min_size(screen.min+Vec2::new(x as f32,y as f32)*px,Vec2::splat(px)),0.0,Color32::from_rgb(132,227,105));
                }
            }}
        }
        let mouse = ui.input(|i|i.pointer.hover_pos());
        for area in AREAS {
            let points: Vec<Pos2> = area.points.iter().map(|p|pos(Pos2::new(p[0],p[1]))).collect();
            let bounds=Rect::from_points(&points);
            let name = match area.target {
                Selection::Key(G13Key::Btn1)=>crate::i18n::text("Daumentaste 1").into(),
                Selection::Key(G13Key::Btn2)=>crate::i18n::text("Daumentaste 2").into(),
                Selection::Key(G13Key::Stick)=>crate::i18n::text("Joystick-Klick").into(),
                Selection::Key(k)=>format!("{k:?}"),
                Selection::Joystick(i)=>format!("Joystick {}",[crate::i18n::text("oben"),crate::i18n::text("unten"),crate::i18n::text("links"),crate::i18n::text("rechts")][i]),
            };
            let response=ui.interact(bounds,ui.id().with(format!("key-{:?}",area.target)),Sense::click());
            let hovered=mouse.is_some_and(|p|canvas.contains(p)&&geometry::contains(area.points,geometry::inverse(p,source,dest)));
            // Pointer hits use polygons; keyboard activation still uses the accessible widget.
            if response.clicked() && (hovered || response.clicked_by(egui::PointerButton::Primary) == false) { *selected=area.target; }
            response.widget_info(||egui::WidgetInfo::selected(egui::WidgetType::SelectableLabel,true,*selected==area.target,&name));
            let chosen=*selected==area.target;
            if chosen || hovered {
                let color=if chosen {visuals.selection.bg_fill} else {visuals.widgets.hovered.bg_stroke.color};
                painter.add(egui::Shape::convex_polygon(points,color.gamma_multiply(if chosen{0.2}else{0.1}),Stroke::new(if chosen{2.0_f32}else{1.0_f32},color)));
            }
            let (binding,label)=match area.target {
                Selection::Key(k)=>(bindings.get(&k).map(String::as_str).unwrap_or(""),labels.get(&k).map(String::as_str).unwrap_or("")),
                Selection::Joystick(i)=>(joy[i].as_str(),joy_labels[i].as_str()),
            };
            let display=if label.is_empty(){binding}else{label};
            response.on_hover_text(format!("{name}\n{}\n{binding}",if display.is_empty(){crate::i18n::text("Nicht belegt")}else{display}));
            if !self.overview {
                let center = match area.target {
                    Selection::Key(G13Key::Btn1)=>pos(Pos2::new(450.,551.)),
                    Selection::Key(G13Key::Btn2)=>pos(Pos2::new(520.,630.)),
                    Selection::Key(G13Key::Stick)=>pos(Pos2::new(630.,445.)),
                    Selection::Joystick(i)=>pos([Pos2::new(539.5,457.),Pos2::new(539.5,558.),Pos2::new(465.,503.5),Pos2::new(600.,503.5)][i]),
                    _=>bounds.center_top()-Vec2::new(0.,10.*scale),
                };
                let w=match area.target{
                    Selection::Key(G13Key::G20|G13Key::G22)=>106.,
                    Selection::Key(G13Key::M1|G13Key::M2|G13Key::M3|G13Key::MR)=>78.,
                    _=>60.
                }*scale;
                let label_rect=Rect::from_center_size(center,Vec2::new(w,(20.*scale).max(18.)));
                let label_response=ui.interact(label_rect,ui.id().with(format!("label-{:?}",area.target)),Sense::click());
                if label_response.clicked(){*selected=area.target;}
                label_response.widget_info(||egui::WidgetInfo::labeled(egui::WidgetType::Button,true,format!("{name}: {display}")));
                let label_bg=if chosen{visuals.selection.bg_fill}else{visuals.widgets.inactive.bg_fill};
                let label_fg=if chosen{visuals.selection.stroke.color}else{visuals.text_color()};
                if area.target == Selection::Key(G13Key::Stick) {
                    let pin=pos(Pos2::new(539.5,503.5));
                    let line=Stroke::new(1.25_f32,label_fg);
                    painter.line_segment([label_rect.left_bottom(),pin],line);
                    painter.circle_filled(pin,2.0*scale,label_fg);
                }
                painter.rect_filled(label_rect,4.0,label_bg);
                painter.rect_stroke(label_rect,4.0,if chosen{Stroke::new(1.0_f32,visuals.selection.bg_fill)}else{visuals.widgets.inactive.bg_stroke},StrokeKind::Inside);
                let text=if display.is_empty(){"—".to_string()}else{display.to_string()};
                let mut job=egui::text::LayoutJob::simple_singleline(text,FontId::proportional((12.*scale).clamp(10.5,14.)),label_fg);
                job.wrap.max_width=(w-6.).max(1.);
                job.wrap.max_rows=1;
                let galley=painter.layout_job(job);
                painter.galley(label_rect.center()-galley.size()/2.,galley,label_fg);
                label_response.on_hover_text(format!("{name}\n{display}\n{binding}"));
            }
        }
    }
}
