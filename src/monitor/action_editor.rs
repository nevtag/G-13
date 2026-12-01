use super::design;
use crate::config::actions::{
    Binding, BindingAction, DoubleClick, MacroStep, MAX_DOUBLE_MS, MAX_PAUSE_MS, MAX_STEPS,
    MIN_DOUBLE_MS,
};
use crate::injector::{capture, KeyCombo};
use eframe::egui;

pub fn summary(binding: &Binding) -> String {
    let single = binding.action.summary();
    if binding.double_click.as_ref().is_some_and(|d| d.enabled) {
        if single.trim().is_empty() {
            crate::i18n::text("Doppelklick").into()
        } else {
            format!("{single} · 2×")
        }
    } else {
        single
    }
}
pub fn row(ui: &mut egui::Ui, name: &str, binding: &mut Binding, label: &mut String) {
    egui::CollapsingHeader::new(format!("{name}    {}    {}", label, summary(binding)))
        .id_salt(name)
        .show(ui, |ui| {
            ui.set_max_width(560.);
            edit(ui, binding, label);
        });
}
pub fn edit(ui: &mut egui::Ui, binding: &mut Binding, label: &mut String) {
    design::caption(ui, crate::i18n::text("NAME DER AKTION"));
    design::field(ui, label, crate::i18n::text("z. B. Nachladen"));
    ui.add_space(6.);
    design::caption(
        ui,
        if binding.double_click.as_ref().is_some_and(|d| d.enabled) {
            crate::i18n::text("EINZELKLICK")
        } else {
            crate::i18n::text("FUNKTION")
        },
    );
    ui.push_id("single-action", |ui| action(ui, &mut binding.action));
    ui.add_space(8.);
    ui.separator();
    let mut enabled = binding.double_click.as_ref().is_some_and(|d| d.enabled);
    ui.horizontal(|ui| {
        let (rect, response) = ui.allocate_exact_size(egui::vec2(36., 22.), egui::Sense::click());
        if response.clicked() {
            enabled = !enabled;
        }
        response.widget_info(|| {
            egui::WidgetInfo::selected(
                egui::WidgetType::Checkbox,
                ui.is_enabled(),
                enabled,
                crate::i18n::text("Doppelklick"),
            )
        });
        let fill = if enabled {
            ui.visuals().selection.bg_fill
        } else {
            ui.visuals().widgets.inactive.bg_fill
        };
        ui.painter().rect_filled(rect, 11., fill);
        let center = egui::pos2(
            if enabled {
                rect.right() - 11.
            } else {
                rect.left() + 11.
            },
            rect.center().y,
        );
        ui.painter().circle_filled(
            center,
            8.,
            if enabled {
                ui.visuals().selection.stroke.color
            } else {
                ui.visuals().text_color()
            },
        );
        if ui
            .add(egui::Label::new(crate::i18n::text("Doppelklick")).sense(egui::Sense::click()))
            .clicked()
        {
            enabled = !enabled;
        }
    });
    if enabled && binding.double_click.is_none() {
        binding.double_click = Some(DoubleClick::default());
    }
    if let Some(double) = &mut binding.double_click {
        double.enabled = enabled;
    }
    if let Some(double) = binding.double_click.as_mut().filter(|d| d.enabled) {
        ui.horizontal(|ui| {
            ui.label(crate::i18n::text("Zeitfenster"));
            ui.add(
                egui::DragValue::new(&mut double.window_ms)
                    .range(MIN_DOUBLE_MS..=MAX_DOUBLE_MS)
                    .suffix(" ms")
                    .speed(10.),
            );
        });
        ui.small(crate::i18n::text("Der erste Tastendruck löst die normale Aktion sofort aus. Ein zweiter Tastendruck innerhalb des Zeitfensters löst die Doppelklick-Aktion aus."));
        design::caption(ui, crate::i18n::text("DOPPELKLICK-AKTION"));
        ui.push_id("double-action", |ui| action(ui, &mut double.action));
    }
    if let Err(e) = binding.validate() {
        ui.colored_label(ui.visuals().error_fg_color, e.to_string());
    }
    ui.add_space(8.);
    if ui
        .add_sized(
            [ui.available_width(), 36.],
            egui::Button::new(crate::i18n::text("Belegung leeren")),
        )
        .clicked()
    {
        *binding = Binding::default();
        label.clear();
    }
}
fn action(ui: &mut egui::Ui, action: &mut BindingAction) {
    let mut is_macro = matches!(action, BindingAction::Macro { .. });
    egui::ComboBox::from_id_salt("kind")
        .width(ui.available_width())
        .selected_text(if is_macro { crate::i18n::text("Makro") } else { crate::i18n::text("Normale Taste") })
        .show_ui(ui, |ui| {
            ui.selectable_value(&mut is_macro, false, crate::i18n::text("Normale Taste"));
            ui.selectable_value(&mut is_macro, true, crate::i18n::text("Makro"));
        });
    if is_macro != matches!(action, BindingAction::Macro { .. }) {
        *action = if is_macro {
            BindingAction::Macro {
                steps: vec![MacroStep::default()],
                loop_while_held: false,
            }
        } else {
            BindingAction::default()
        };
    }
    match action {
        BindingAction::Key { keys } => {
            key_field(ui, keys);
            ui.small(crate::i18n::text("Wird beim Halten gedrückt gehalten und automatisch wiederholt. Modifier bleiben gehalten; Medientasten werden einmal ausgelöst."));
        }
        BindingAction::Macro {
            steps,
            loop_while_held,
        } => {
            egui::ComboBox::from_id_salt("macro-mode")
                .width(ui.available_width())
                .selected_text(if *loop_while_held {
                    crate::i18n::text("Loop · solange gehalten")
                } else {
                    crate::i18n::text("Einmal")
                })
                .show_ui(ui, |ui| {
                    ui.selectable_value(loop_while_held, false, crate::i18n::text("Einmal"));
                    ui.selectable_value(loop_while_held, true, crate::i18n::text("Loop · solange gehalten"));
                });
            ui.small(
                crate::i18n::text("Jeder Schritt drückt die Kombination kurz. Danach folgt die eingestellte Pause."),
            );
            if *loop_while_held {
                ui.small(crate::i18n::text("Loslassen stoppt den Loop sofort. Die letzte Pause gilt auch vor dem nächsten Durchlauf."));
            }
            let mut remove = None;
            let mut swap = None;
            let count = steps.len();
            for (i, step) in steps.iter_mut().enumerate() {
                ui.push_id(i, |ui| {
                    egui::Frame::group(ui.style())
                        .inner_margin(8)
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.label(crate::tr_format!("Schritt {}", "Step {}", i + 1));
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        if ui
                                            .small_button("×")
                                            .on_hover_text(crate::i18n::text("Schritt entfernen"))
                                            .clicked()
                                        {
                                            remove = Some(i);
                                        }
                                        if ui
                                            .add_enabled(
                                                i + 1 < count,
                                                egui::Button::new("↓").small(),
                                            )
                                            .on_hover_text(crate::i18n::text("Nach unten"))
                                            .clicked()
                                        {
                                            swap = Some((i, i + 1));
                                        }
                                        if ui
                                            .add_enabled(i > 0, egui::Button::new("↑").small())
                                            .on_hover_text(crate::i18n::text("Nach oben"))
                                            .clicked()
                                        {
                                            swap = Some((i, i - 1));
                                        }
                                    },
                                );
                            });
                            key_field(ui, &mut step.keys);
                            ui.horizontal(|ui| {
                                ui.label(crate::i18n::text("Pause danach"));
                                ui.add(
                                    egui::DragValue::new(&mut step.pause_ms)
                                        .range(0..=MAX_PAUSE_MS)
                                        .suffix(" ms")
                                        .speed(10.),
                                );
                            });
                        });
                });
            }
            if let Some(i) = remove {
                steps.remove(i);
            } else if let Some((a, b)) = swap {
                steps.swap(a, b);
            }
            if ui
                .add_enabled(
                    steps.len() < MAX_STEPS,
                    egui::Button::new(crate::i18n::text("+ Schritt hinzufügen")),
                )
                .clicked()
            {
                steps.push(MacroStep::default());
            }
        }
    }
}

/// Clicking the field records a physical chord, including left/right modifiers.
/// The text alternative remains available for keys absent from a keyboard.
fn key_field(ui: &mut egui::Ui, keys: &mut String) {
    let id = ui.make_persistent_id("capture-keys");
    let status = capture::poll(id.value());
    let recording = matches!(status, capture::Update::Recording(_));
    let mut preview = None;
    match status {
        capture::Update::Finished(value) => {
            *keys = value;
        }
        capture::Update::Recording(value) => {
            preview = value;
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(16));
        }
        capture::Update::Idle => {}
    }
    let display = |s: &str| {
        KeyCombo::parse(s)
            .map(|combo| combo.display())
            .unwrap_or_else(|_| s.to_string())
    };
    let text = if recording {
        preview
            .as_deref()
            .map(display)
            .unwrap_or_else(|| crate::i18n::text("Tastenkombination drücken …").into())
    } else if keys.is_empty() {
        crate::i18n::text("Klicken und Taste drücken …").into()
    } else {
        display(keys)
    };
    let button = egui::Button::new(text)
        .selected(recording)
        .min_size(egui::vec2(ui.available_width(), 40.));
    let capture_hint = if cfg!(windows) {
        crate::i18n::text("Klicken, Kombination drücken und loslassen. Linke und rechte Modifier werden getrennt erkannt.")
    } else {
        crate::i18n::text("Klicken, Kombination drücken und loslassen. Die Modifier-Seite anschließend unter Links/Rechts auswählen.")
    };
    if ui.add(button).on_hover_text(capture_hint).clicked() {
        if recording {capture::cancel(id.value());}
        else {
            match capture::start(id.value()) {
                Ok(()) => { ui.ctx().data_mut(|data|data.remove::<String>(id.with("error"))); ui.ctx().request_repaint(); }
                Err(error) => ui.ctx().data_mut(|data|data.insert_temp(id.with("error"),error)),
            }
        }
    }
    ui.horizontal(|ui| {
        ui.menu_button(crate::i18n::text("Als Text eingeben"), |ui| {
            capture::cancel(id.value());
            ui.set_min_width(240.);
            ui.add(egui::TextEdit::singleline(keys).hint_text("lshift+w / rctrl+w"));
            ui.small(crate::i18n::text("L/R: lshift, rshift, lctrl, rctrl (auch lstrg/rstrg)."));
        });
        if recording && ui.small_button(crate::i18n::text("Abbrechen")).clicked() {
            capture::cancel(id.value());
        }
        #[cfg(target_os = "linux")]
        ui.menu_button(crate::i18n::text("Links/Rechts"), |ui| {
            if let Ok(mut combo) = KeyCombo::parse(keys) {
                use crate::injector::Modifier;
                let mut changed = false;
                for modifier in &mut combo.modifiers {
                    let (left, right, name) = match modifier {
                        Modifier::Ctrl | Modifier::LeftCtrl | Modifier::RightCtrl => (Modifier::LeftCtrl, Modifier::RightCtrl,crate::i18n::text("Strg")),
                        Modifier::Shift | Modifier::LeftShift | Modifier::RightShift => (Modifier::LeftShift, Modifier::RightShift,"Shift"),
                        Modifier::Alt | Modifier::LeftAlt | Modifier::RightAlt => (Modifier::LeftAlt, Modifier::RightAlt,"Alt"),
                        _ => (Modifier::LeftWindows, Modifier::RightWindows,"Super"),
                    };
                    ui.horizontal(|ui| {
                        ui.label(name);
                        changed |= ui.selectable_value(modifier,left,crate::i18n::text("Links")).changed();
                        changed |= ui.selectable_value(modifier,right,crate::i18n::text("Rechts")).changed();
                    });
                }
                if changed { *keys = combo.display(); }
            }
            ui.small(crate::i18n::text("Die Aufnahme setzt Modifier zunächst auf Links. Hier kannst Du Rechts wählen."));
        });
    });
    if let Some(error) = ui
        .ctx()
        .data(|data| data.get_temp::<String>(id.with("error")))
    {
        ui.colored_label(ui.visuals().error_fg_color, error);
    }
}
