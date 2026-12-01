//! Linux keyboard output via uinput; works below both X11 and Wayland.
use super::{KeyCombo, KeyInjector, Modifier};
use anyhow::{anyhow, Context, Result};
use evdev::{uinput::VirtualDevice, AttributeSet, EventType, InputEvent, KeyCode};
use std::collections::{HashMap, HashSet};
use std::sync::Mutex;

pub struct LinuxInjector {
    keys: HashMap<String, u16>,
    state: Mutex<State>,
}
struct State {
    device: Option<VirtualDevice>,
    pressed: HashSet<u16>,
}

fn key_map() -> HashMap<String, u16> {
    // Linux input-event-codes.h. Names in stored profiles remain platform independent.
    let mut keys = HashMap::new();
    for (ch, code) in "abcdefghijklmnopqrstuvwxyz".chars().zip([
        30, 48, 46, 32, 18, 33, 34, 35, 23, 36, 37, 38, 50, 49, 24, 25, 16, 19, 31, 20, 22, 47, 17,
        45, 21, 44,
    ]) {
        keys.insert(ch.to_string(), code);
    }
    if crate::app_paths::keyboard_layout() == "de" {
        keys.insert("y".into(), 44);
        keys.insert("z".into(), 21);
    }
    for (ch, code) in "1234567890".chars().zip(2..=11) {
        keys.insert(ch.to_string(), code);
    }
    for (i, code) in (59..=68).chain([87, 88]).chain(183..=194).enumerate() {
        keys.insert(format!("f{}", i + 1), code);
    }
    for (name, code) in [
        ("enter", 28),
        ("return", 28),
        ("esc", 1),
        ("escape", 1),
        ("space", 57),
        ("tab", 15),
        ("backspace", 14),
        ("delete", 111),
        ("insert", 110),
        ("home", 102),
        ("end", 107),
        ("pageup", 104),
        ("pagedown", 109),
        ("up", 103),
        ("down", 108),
        ("left", 105),
        ("right", 106),
        ("capslock", 58),
        ("printscreen", 99),
        ("pause", 119),
        ("numlock", 69),
        ("scrolllock", 70),
        ("ctrl", 29),
        ("control", 29),
        ("shift", 42),
        ("alt", 56),
        ("windows", 125),
        ("win", 125),
        ("playpause", 164),
        ("nexttrack", 163),
        ("next", 163),
        ("prevtrack", 165),
        ("prev", 165),
        ("mediastop", 166),
        ("volup", 115),
        ("volumeup", 115),
        ("voldown", 114),
        ("volumedown", 114),
        ("mute", 113),
    ] {
        keys.insert(name.into(), code);
    }
    keys
}

impl LinuxInjector {
    pub fn new() -> Self {
        let keys = key_map();
        let device = Self::create_device(&keys)
            .map_err(|e| log::warn!("{e:#}"))
            .ok();
        Self {
            keys,
            state: Mutex::new(State {
                device,
                pressed: HashSet::new(),
            }),
        }
    }
    fn create_device(keys: &HashMap<String, u16>) -> Result<VirtualDevice> {
        let mut supported = AttributeSet::<KeyCode>::new();
        for code in keys
            .values()
            .copied()
            .chain([29, 97, 42, 54, 56, 100, 125, 126])
        {
            supported.insert(KeyCode::new(code));
        }
        VirtualDevice::builder()
            .context(crate::i18n::text("Kein Zugriff auf /dev/uinput. Das G13-Paket installieren und neu anmelden."))?
            .name("G13 Control Keyboard")
            .with_keys(&supported)?
            .build()
            .context("Virtuelle G13-Tastatur konnte nicht erstellt werden")
    }
    fn code(&self, key: &str) -> Result<u16> {
        self.keys
            .get(key)
            .copied()
            .ok_or_else(|| anyhow!("Unbekannte Linux-Taste: {key}"))
    }
    fn modifier(modifier: &Modifier) -> u16 {
        match modifier {
            Modifier::Ctrl | Modifier::LeftCtrl => 29,
            Modifier::RightCtrl => 97,
            Modifier::Shift | Modifier::LeftShift => 42,
            Modifier::RightShift => 54,
            Modifier::Alt | Modifier::LeftAlt => 56,
            Modifier::RightAlt => 100,
            Modifier::Windows | Modifier::LeftWindows => 125,
            Modifier::RightWindows => 126,
        }
    }
    fn combo_codes(&self, combo: &KeyCombo) -> Result<Vec<u16>> {
        let mut codes: Vec<_> = combo.modifiers.iter().map(Self::modifier).collect();
        if let Some(key) = &combo.key {
            codes.push(self.code(key)?);
        }
        let mut seen = HashSet::new();
        codes.retain(|c| seen.insert(*c));
        Ok(codes)
    }
    fn emit(&self, codes: &[u16], down: bool) -> Result<()> {
        let mut state = self
            .state
            .lock()
            .map_err(|_| anyhow!("Tastenausgabe gesperrt"))?;
        if state.device.is_none() {
            state.device = Some(Self::create_device(&self.keys)?);
        }
        let events: Vec<_> = codes
            .iter()
            .map(|&code| {
                InputEvent::new(
                    EventType::KEY.0,
                    code,
                    if !down {
                        0
                    } else if state.pressed.contains(&code) {
                        2
                    } else {
                        1
                    },
                )
            })
            .collect();
        if let Err(error) = state.device.as_mut().unwrap().emit(&events) {
            // Destroying the virtual device also releases every held output key.
            state.device = None;
            state.pressed.clear();
            return Err(error.into());
        }
        for code in codes {
            if down {
                state.pressed.insert(*code);
            } else {
                state.pressed.remove(code);
            }
        }
        Ok(())
    }
}
impl KeyInjector for LinuxInjector {
    fn press(&self, combo: &KeyCombo) -> Result<()> {
        self.combo_down(combo)?;
        self.combo_up(combo)
    }
    fn key_down(&self, key: &str) -> Result<()> {
        self.emit(&[self.code(key)?], true)
    }
    fn key_up(&self, key: &str) -> Result<()> {
        self.emit(&[self.code(key)?], false)
    }
    fn combo_down(&self, combo: &KeyCombo) -> Result<()> {
        self.emit(&self.combo_codes(combo)?, true)
    }
    fn combo_up(&self, combo: &KeyCombo) -> Result<()> {
        let mut codes = self.combo_codes(combo)?;
        codes.reverse();
        self.emit(&codes, false)
    }
}

pub fn access_error() -> Option<&'static str> {
    if !std::path::Path::new("/dev/uinput").exists() {
        Some(crate::i18n::text("Tastenausgabe nicht bereit: uinput fehlt. Paketinstallation und Linux-Neustart prüfen."))
    } else if unsafe { libc::access(c"/dev/uinput".as_ptr(), libc::W_OK) } != 0 {
        Some(crate::i18n::text("Tastenausgabe nicht bereit: Zugriff auf uinput fehlt. Nach der Paketinstallation neu anmelden."))
    } else {
        None
    }
}
