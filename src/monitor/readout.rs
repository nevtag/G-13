use super::{device::DeviceView, geometry::Selection};
use crate::{
    protocol::G13Key,
    readout::{LogitechMacro, LogitechProfile, Snapshot},
};
use eframe::egui;
use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
};

#[derive(Default)]
enum LoadState {
    #[default]
    Idle,
    Loading,
    Ready(Arc<Snapshot>),
}

pub(super) struct ReadoutView {
    state: Arc<Mutex<LoadState>>,
    profile_index: usize,
    mode: u8,
    selection: Selection,
    device: DeviceView,
    auto_import: bool,
    import_error: Option<String>,
}

impl Default for ReadoutView {
    fn default() -> Self {
        Self {
            state: Arc::new(Mutex::new(LoadState::Idle)),
            profile_index: 0,
            mode: 1,
            selection: Selection::Key(G13Key::G1),
            device: DeviceView::default(),
            auto_import: false,
            import_error: None,
        }
    }
}

fn stored_keys(action: &LogitechMacro) -> String {
    if action.kind != "keystroke" {
        return crate::tr_format!("Befehlstyp: {}", "Command type: {}", action.kind);
    }
    action
        .modifiers
        .iter()
        .chain(&action.keys)
        .cloned()
        .collect::<Vec<_>>()
        .join(" + ")
}

fn control(selection: Selection) -> String {
    match selection {
        Selection::Key(G13Key::Btn1) => "G23".into(),
        Selection::Key(G13Key::Btn2) => "G24".into(),
        Selection::Key(G13Key::Stick) => "G25".into(),
        Selection::Joystick(i) => ["G26", "G28", "G29", "G27"][i].into(),
        Selection::Key(k) => format!("{k:?}"),
    }
}

impl ReadoutView {
    pub(super) fn start(&mut self, ctx: &egui::Context) {
        let Ok(mut state) = self.state.lock() else {
            return;
        };
        *state = LoadState::Loading;
        self.auto_import = true;
        self.import_error = None;
        let state = self.state.clone();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let snapshot = Arc::new(crate::readout::read_all());
            if let Ok(mut state) = state.lock() {
                *state = LoadState::Ready(snapshot);
            }
            ctx.request_repaint();
        });
    }

    pub(super) fn import_failed(&mut self, error: String) {
        self.import_error = Some(error);
    }

    pub(super) fn show(&mut self, ui: &mut egui::Ui) -> Option<LogitechProfile> {
        let (idle, loading, snapshot) = match self.state.lock().as_deref() {
            Ok(LoadState::Idle) => (true, false, None),
            Ok(LoadState::Loading) => (false, true, None),
            Ok(LoadState::Ready(snapshot)) => (false, false, Some(snapshot.clone())),
            Err(_) => {
                ui.label(crate::i18n::text("Lesezustand konnte nicht geladen werden."));
                return None;
            }
        };
        let mut restart = idle;
        ui.horizontal(|ui| {
            ui.heading(crate::i18n::text("G13 auslesen"));
            if ui
                .add_enabled(!loading, egui::Button::new(crate::i18n::text("Erneut auslesen")))
                .clicked()
            {
                restart = true;
            }
        });
        if restart {
            self.start(ui.ctx());
            return None;
        }
        ui.label(crate::i18n::text("Die Logitech-Belegungen für M1, M2 und M3 werden in die Tastenbelegung übernommen und gespeichert."));
        if let Some(error) = &self.import_error {
            ui.colored_label(ui.visuals().error_fg_color, error);
        }
        let Some(snapshot) = snapshot else {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(crate::i18n::text("Gerät und Logitech-Profile werden gelesen …"));
            });
            return None;
        };
        ui.add_space(6.0);
        match &snapshot.usb {
            Ok(usb) => {
                if let Some(devices) = usb["devices"].as_array() {
                    for d in devices {
                        ui.horizontal_wrapped(|ui| {
                            ui.label(crate::tr_format!("Gerät: {} · USB 046D:C21C · Geräteversion {}", "Device: {} · USB 046D:C21C · device version {}",
                                d["product"].as_str().unwrap_or("G13"),
                                d["device_release"].as_str().unwrap_or("?")
                            ));
                            if let Some(data) = d["features"]["backlight_rgb"]["data"]
                                .as_array()
                                .filter(|d| d.len() == 5)
                            {
                                ui.label(crate::tr_format!("RGB-Rückmeldung: #{:02X}{:02X}{:02X}", "RGB readback: #{:02X}{:02X}{:02X}",
                                    data[1].as_u64().unwrap_or(0),
                                    data[2].as_u64().unwrap_or(0),
                                    data[3].as_u64().unwrap_or(0)
                                ));
                            }
                        });
                    }
                }
            }
            Err(error) => {
                ui.label(crate::tr_format!("Geräteabfrage: {error}", "Device query: {error}"));
            }
        }
        for warning in &snapshot.warnings {
            ui.label(warning);
        }
        ui.collapsing(crate::i18n::text("Geräteantworten und Quelle"), |ui| {
            ui.label(crate::i18n::text("USB-Daten stammen direkt von der G13. Die folgenden Belegungen stammen aus den Logitech-Profilen auf diesem PC."));
            ui.label(crate::i18n::text("Der interne Profilspeicher ist noch nicht ausgelesen."));
            if let Ok(usb) = &snapshot.usb {
                egui::ScrollArea::vertical().id_salt("readout-usb-details").max_height(160.0).show(ui, |ui| {
                    ui.monospace(serde_json::to_string_pretty(usb).unwrap_or_default());
                });
            }
        });
        ui.separator();
        if snapshot.profiles.is_empty() {
            ui.label(crate::i18n::text("Keine lokalen Logitech-Profile mit G13-Belegungen gefunden."));
            return None;
        }
        if self.auto_import {
            self.auto_import = false;
            if snapshot.profiles.len() == 1 {
                return Some(snapshot.profiles[0].clone());
            }
        }
        self.profile_index = self.profile_index.min(snapshot.profiles.len() - 1);
        let mut import = false;
        ui.horizontal(|ui| {
            egui::ComboBox::from_id_salt("readout-profile")
                .selected_text(&snapshot.profiles[self.profile_index].name)
                .show_ui(ui, |ui| {
                    for (i, profile) in snapshot.profiles.iter().enumerate() {
                        ui.selectable_value(&mut self.profile_index, i, &profile.name);
                    }
                });
            import = ui.button(crate::i18n::text("Belegungen übernehmen")).clicked();
            for mode in 1..=3 {
                let count = snapshot.profiles[self.profile_index]
                    .assignments
                    .iter()
                    .filter(|a| a.mode == mode)
                    .count();
                ui.selectable_value(
                    &mut self.mode,
                    mode,
                    crate::tr_format!("M{mode} ({count} Belegungen)", "M{mode} ({count} bindings)"),
                );
            }
        });
        if import {
            return Some(snapshot.profiles[self.profile_index].clone());
        }
        ui.weak(crate::i18n::text("Quelle: Logitech-Profil auf diesem PC · kein Abbild des internen Profilspeichers"));
        let profile = &snapshot.profiles[self.profile_index];
        let actions: HashMap<_, _> = profile
            .assignments
            .iter()
            .filter(|a| a.mode == self.mode)
            .filter_map(|a| {
                profile
                    .macros
                    .get(&a.macro_id)
                    .map(|m| (a.control.as_str(), m))
            })
            .collect();
        let mut bindings = HashMap::new();
        let mut labels = HashMap::new();
        for key in super::ROWS
            .iter()
            .flat_map(|row| row.iter())
            .copied()
            .chain([G13Key::Btn1, G13Key::Btn2, G13Key::Stick])
            .chain(super::MODE_KEYS)
        {
            if let Some(action) = actions.get(control(Selection::Key(key)).as_str()) {
                bindings.insert(key, stored_keys(action));
                labels.insert(key, action.name.clone());
            }
        }
        let joy: [String; 4] = std::array::from_fn(|i| {
            actions
                .get(control(Selection::Joystick(i)).as_str())
                .map(|a| stored_keys(a))
                .unwrap_or_default()
        });
        let joy_labels: [String; 4] = std::array::from_fn(|i| {
            actions
                .get(control(Selection::Joystick(i)).as_str())
                .map(|a| a.name.clone())
                .unwrap_or_default()
        });
        let size = ui.available_size();
        let left = (size.x * 0.68).min((size.x - 280.0).max(200.0));
        ui.horizontal_top(|ui| {
            ui.allocate_ui_with_layout(egui::vec2(left, size.y), egui::Layout::top_down(egui::Align::Min), |ui| {
                self.device.show(ui, &mut self.selection, &bindings, &labels,
                    &joy, &joy_labels, &profile.name, &crate::lcd::Framebuffer::new(), [255; 3]);
            });
            ui.separator();
            ui.allocate_ui_with_layout(egui::vec2(ui.available_width(), size.y), egui::Layout::top_down(egui::Align::Min), |ui| {
                let control = control(self.selection);
                ui.heading(format!("{control} · M{}", self.mode));
                ui.add_space(12.0);
                if let Some(action) = actions.get(control.as_str()) {
                    ui.label(crate::i18n::text("Name der Aktion"));
                    ui.label(&action.name);
                    ui.add_space(12.0);
                    ui.label(crate::i18n::text("In Logitech gespeicherter Befehl"));
                    ui.monospace(stored_keys(action));
                    ui.add_space(12.0);
                    ui.weak(crate::i18n::text("Aktionsname und gespeicherte Taste können voneinander abweichen."));
                } else { ui.label(crate::i18n::text("In diesem M-Modus nicht belegt.")); }
                ui.add_space(18.0);
                ui.separator();
                ui.label(crate::i18n::text("Logitech-Quelldatei"));
                ui.add(egui::Label::new(egui::RichText::new(profile.source.display().to_string()).small()).wrap());
                ui.add_space(12.0);
                ui.weak(crate::i18n::text("Bei mehreren Logitech-Profilen das gewünschte Profil auswählen und übernehmen. Die bisherigen Profildateien bleiben erhalten."));
            });
        });
        None
    }
}
