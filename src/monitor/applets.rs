use crate::{
    config::ProfileSet,
    lcd::{
        self,
        applets::{duration_text, Applet, Live},
    },
};
use eframe::egui;
use std::sync::{Arc, Mutex, RwLock};

pub(super) fn show(
    ui: &mut egui::Ui,
    profiles: &Arc<RwLock<ProfileSet>>,
    live: &Arc<Mutex<Live>>,
    save_error: &mut Option<String>,
) {
    ui.heading("Display-Applets");
    ui.label("Wähle die Anzeige für das G13-Display.");
    ui.add_space(10.0);
    let mut cfg = match profiles.read() {
        Ok(s) => s.lcd_config(),
        Err(_) => return,
    };
    let original = cfg;
    egui::ComboBox::from_label("Applet")
        .width(230.0)
        .selected_text(cfg.applet.label())
        .show_ui(ui, |ui| {
            for applet in Applet::ALL {
                ui.selectable_value(&mut cfg.applet, applet, applet.label());
            }
        });
    ui.label(cfg.applet.description());
    ui.weak("Runde Display-Taste am G13: Auslastung ↔ Temperaturen.");
    ui.add_space(12.0);

    if cfg.applet == Applet::Status {
        ui.collapsing("Statusanzeige anpassen", |ui| {
            egui::ComboBox::from_label("Zeile 1: Titel")
                .selected_text(match cfg.line1_left {
                    lcd::Line1Left::Name => "Anwendungsname",
                    _ => "Version",
                })
                .show_ui(ui, |ui| {
                    ui.selectable_value(
                        &mut cfg.line1_left,
                        lcd::Line1Left::Name,
                        "Anwendungsname",
                    );
                    ui.selectable_value(&mut cfg.line1_left, lcd::Line1Left::Version, "Version");
                });
            ui.checkbox(&mut cfg.line1_clock, "Uhrzeit anzeigen");
            egui::ComboBox::from_label("Betriebsmodus")
                .selected_text(match cfg.line1_mode {
                    lcd::ModeDisplay::Label => "Text",
                    lcd::ModeDisplay::Icon => "Symbol",
                    _ => "Aus",
                })
                .show_ui(ui, |ui| {
                    for (v, s) in [
                        (lcd::ModeDisplay::Label, "Text"),
                        (lcd::ModeDisplay::Icon, "Symbol"),
                        (lcd::ModeDisplay::Off, "Aus"),
                    ] {
                        ui.selectable_value(&mut cfg.line1_mode, v, s);
                    }
                });
            egui::ComboBox::from_label("Profilname")
                .selected_text(match cfg.line2_source {
                    lcd::Line2Source::Filename => "Dateiname",
                    _ => "Anzeigename",
                })
                .show_ui(ui, |ui| {
                    ui.selectable_value(
                        &mut cfg.line2_source,
                        lcd::Line2Source::Filename,
                        "Dateiname",
                    );
                    ui.selectable_value(
                        &mut cfg.line2_source,
                        lcd::Line2Source::Display,
                        "Anzeigename",
                    );
                });
            egui::ComboBox::from_label("Tastenanzeige")
                .selected_text(match cfg.line3_trigger {
                    lcd::Line3Trigger::Last => "Letzte Taste",
                    _ => "Gehaltene Taste",
                })
                .show_ui(ui, |ui| {
                    ui.selectable_value(
                        &mut cfg.line3_trigger,
                        lcd::Line3Trigger::Last,
                        "Letzte Taste",
                    );
                    ui.selectable_value(
                        &mut cfg.line3_trigger,
                        lcd::Line3Trigger::Held,
                        "Gehaltene Taste",
                    );
                });
            ui.checkbox(&mut cfg.line3_mapping, "Tastenbelegung anzeigen");
            ui.checkbox(&mut cfg.line3_label, "Aktionsname anzeigen");
        });
    }
    if let Ok(mut data) = live.lock() {
        let now = data.now();
        if matches!(cfg.applet, Applet::Countdown | Applet::Stopwatch) {
            let countdown = cfg.applet == Applet::Countdown;
            if countdown {
                ui.horizontal(|ui| {
                    ui.label("Dauer (Sekunden):");
                    ui.add_enabled(
                        !data.countdown.running(),
                        egui::DragValue::new(&mut cfg.countdown_seconds).range(1..=86_400),
                    );
                    for minutes in [1, 5, 10, 30] {
                        if ui
                            .add_enabled(
                                !data.countdown.running(),
                                egui::Button::new(format!("{minutes} min")),
                            )
                            .clicked()
                        {
                            cfg.countdown_seconds = minutes * 60;
                        }
                    }
                });
                data.set_duration(cfg.countdown_seconds);
            }
            let seconds = if countdown {
                data.remaining(now).as_secs_f64().ceil() as u64
            } else {
                data.stopwatch.elapsed(now).as_secs()
            };
            ui.label(
                egui::RichText::new(duration_text(seconds))
                    .monospace()
                    .size(24.0),
            );
            let timer = if countdown {
                &mut data.countdown
            } else {
                &mut data.stopwatch
            };
            ui.horizontal(|ui| {
                if ui
                    .button(if timer.running() {
                        "Pause"
                    } else if countdown && seconds == 0 {
                        "Neu starten"
                    } else {
                        "Start"
                    })
                    .clicked()
                {
                    if timer.running() {
                        timer.pause(now);
                    } else {
                        if countdown && seconds == 0 {
                            timer.reset();
                        }
                        timer.start(now);
                    }
                }
                if ui.button("Zurücksetzen").clicked() {
                    timer.reset();
                }
                ui.label(if countdown && seconds == 0 {
                    "Abgelaufen"
                } else if timer.running() {
                    "Läuft"
                } else {
                    "Pausiert"
                });
            });
            ui.weak("Läuft auch beim Wechsel des Applets oder des Anwendungsbereichs weiter.");
        }
        match cfg.applet {
            Applet::Clock => {
                ui.label(format!("{} · {}", data.clock.time, data.clock.date));
            }
            Applet::Performance => {
                ui.label(
                    data.system
                        .cpu
                        .map(|p| format!("CPU: {p:.0} %"))
                        .unwrap_or_else(|| "CPU: Messung wird vorbereitet …".into()),
                );
                ui.label(
                    data.system
                        .ram
                        .map(|(u, t)| {
                            format!(
                                "RAM: {:.1} von {:.1} GB belegt",
                                u as f64 / 1_073_741_824.0,
                                t as f64 / 1_073_741_824.0
                            )
                        })
                        .unwrap_or_else(|| "RAM: nicht verfügbar".into()),
                );
            }
            Applet::Temperatures => {
                ui.label(&data.temperatures.status);
                for reading in &data.temperatures.readings {
                    ui.label(format!("{}: {:.1} °C", reading.label, reading.celsius))
                        .on_hover_text(&reading.sensor);
                }
                ui.weak("Das Display zeigt die ersten vier freigegebenen Temperaturen.");
                #[cfg(windows)]
                ui.weak(
                    "Weitere Werte in HWiNFO unter Sensor-Einstellungen → HWiNFO Gadget freigeben.",
                );
                #[cfg(target_os = "linux")]
                ui.weak("Die verfügbaren Temperaturen werden automatisch aus den Linux-Hardwaresensoren gelesen.");
            }
            Applet::Media => {
                ui.label(&data.media.title);
                ui.label(&data.media.artist);
                ui.label(&data.media.status);
                ui.weak(if cfg!(windows) { "Zeigt Medienprogramme, die ihre Wiedergabe an Windows melden." }
                    else { "Zeigt MPRIS-Medienprogramme. Dafür muss playerctl installiert sein." });
            }
            _ => {}
        }
        ui.add_space(16.0);
        ui.separator();
        ui.label("Live-Vorschau · G13 LCD · 160 × 43 Pixel");
        ui.add_space(8.0);
        let scale = (ui.available_width() / lcd::LCD_W as f32)
            .clamp(1.0, 4.0)
            .floor();
        let (resp, painter) = ui.allocate_painter(
            egui::vec2(lcd::LCD_W as f32 * scale, lcd::LCD_H as f32 * scale),
            egui::Sense::hover(),
        );
        painter.rect_filled(resp.rect, 2.0, ui.visuals().extreme_bg_color);
        for y in 0..lcd::LCD_H {
            for x in 0..lcd::LCD_W {
                if data.frame.get(x, y) {
                    let p = resp.rect.min + egui::vec2(x as f32 * scale, y as f32 * scale);
                    painter.rect_filled(
                        egui::Rect::from_min_size(p, egui::vec2(scale, scale)),
                        0.0,
                        ui.visuals().text_color(),
                    );
                }
            }
        }
    }
    let retry = if let Some(error) = save_error.as_ref() {
        ui.colored_label(ui.visuals().error_fg_color, error);
        ui.button("Speichern erneut versuchen").clicked()
    } else {
        false
    };
    if cfg != original || retry {
        if let Ok(mut set) = profiles.write() {
            set.set_lcd_applet(cfg.applet);
            set.set_lcd_countdown_seconds(cfg.countdown_seconds);
            set.set_lcd_line1_left(cfg.line1_left);
            set.set_lcd_line1_clock(cfg.line1_clock);
            set.set_lcd_line1_mode(cfg.line1_mode);
            set.set_lcd_line2_source(cfg.line2_source);
            set.set_lcd_line3_trigger(cfg.line3_trigger);
            set.set_lcd_line3_mapping(cfg.line3_mapping);
            set.set_lcd_line3_label(cfg.line3_label);
            *save_error = set
                .persist_lcd()
                .err()
                .map(|e| format!("Display-Einstellungen konnten nicht gespeichert werden: {e:#}"));
        }
    }
    ui.add_space(8.0);
    ui.weak("Applet-Auswahl und Anzeigeeinstellungen werden automatisch gespeichert.");
    ui.ctx()
        .request_repaint_after(std::time::Duration::from_millis(150));
}
