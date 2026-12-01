#![allow(dead_code)]
#[path = "../src/i18n.rs"]
mod i18n;
#[cfg_attr(windows, path = "../src/app_paths.rs")]
#[cfg_attr(target_os = "linux", path = "../src/injector/linux_paths.rs")]
mod app_paths;
#[path = "../src/monitor/action_editor.rs"]
mod action_editor;
#[path = "../src/monitor/capture.rs"]
mod capture;
#[path = "../src/config.rs"]
mod config;
#[path = "../src/games.rs"]
mod games;
#[path = "../src/monitor/design.rs"]
mod design;
#[path = "../src/injector/mod.rs"]
mod injector;
#[path = "../src/joystick.rs"]
mod joystick;
#[path = "../src/lcd/mod.rs"]
mod lcd;
#[path = "../src/led/mod.rs"]
mod led;
#[path = "../src/profiles.rs"]
mod profiles;
#[path = "../src/protocol.rs"]
mod protocol;
#[path = "../src/monitor/theme.rs"]
mod theme;
use config::actions::{Binding, BindingAction, DoubleClick, MacroStep};
use eframe::egui;
struct Preview {
    bindings: [Binding; 3],
    labels: [String; 3],
    capture: capture::Capture,
    theme: theme::SystemTheme,
    started: std::time::Instant,
}
impl eframe::App for Preview {
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        self.theme.refresh(ctx);
        egui::CentralPanel::default().show(ctx, |ui| {
            ui.heading("Tasten-Editor · Renderprüfung");
            ui.label(
                "Isolierte Beispieldaten, keine Geräteansteuerung und keine Profilspeicherung.",
            );
            ui.add_space(12.);
            ui.columns(3, |columns| {
                for (index, ui) in columns.iter_mut().enumerate() {
                    ui.push_id(index, |ui| {
                        design::card(ui).show(ui, |ui| {
                            ui.set_width(330.);
                            egui::ScrollArea::vertical().id_salt(index).show(ui, |ui| {
                                action_editor::edit(
                                    ui,
                                    &mut self.bindings[index],
                                    &mut self.labels[index],
                                )
                            });
                        });
                    });
                }
            });
        });
        self.capture.update(ctx);
        if self.started.elapsed().as_secs() > 4 {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        ctx.request_repaint_after(std::time::Duration::from_millis(100));
    }
}
fn main() -> eframe::Result {
    i18n::init();
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([1220., 940.]),
        ..Default::default()
    };
    eframe::run_native(
        "G13 Editor – Renderprüfung",
        options,
        Box::new(|cc| {
            design::setup(&cc.egui_ctx);
            Ok(Box::new(Preview {
                bindings: [
                    Binding::key("lshift+w"),
                    Binding {
                        action: BindingAction::Macro {
                            steps: vec![
                                MacroStep {
                                    keys: "rctrl+a".into(),
                                    pause_ms: 150,
                                },
                                MacroStep {
                                    keys: "rctrl+c".into(),
                                    pause_ms: 300,
                                },
                            ],
                            loop_while_held: true,
                        },
                        double_click: None,
                    },
                    Binding {
                        action: BindingAction::Key { keys: "w".into() },
                        double_click: Some(DoubleClick {
                            enabled: true,
                            window_ms: 250,
                            action: BindingAction::Macro {
                                steps: vec![MacroStep {
                                    keys: "lshift+w".into(),
                                    pause_ms: 100,
                                }],
                                loop_while_held: false,
                            },
                        }),
                    },
                ],
                labels: [
                    "Laufen".into(),
                    "Kopierfolge".into(),
                    "Einzel- und Doppelklick".into(),
                ],
                capture: Default::default(),
                theme: Default::default(),
                started: std::time::Instant::now(),
            }))
        }),
    )
}
