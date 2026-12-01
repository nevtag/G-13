//! Keyboard recording used only while a binding field is explicitly armed.
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn recording_preserves_modifier_side_and_shift_w_order() {
        for (modifier, expected) in [
            (0xa0, "lshift+w"),
            (0xa1, "rshift+w"),
            (0xa2, "lctrl+w"),
            (0xa3, "rctrl+w"),
        ] {
            let mut r = Recorder::default();
            r.down(modifier);
            r.down(0x57);
            assert_eq!(r.up(0x57).as_deref(), Some(expected));
        }
    }
    #[test]
    fn modifier_only_records_and_release_does_not_change_captured_chord() {
        let mut r = Recorder::default();
        r.down(0xa1);
        assert_eq!(r.up(0xa1).as_deref(), Some("rshift"));
        let mut r = Recorder::default();
        r.down(0xa3);
        r.down(0x57);
        assert!(r.up(0xa3).is_none());
        assert_eq!(r.up(0x57).as_deref(), Some("rctrl+w"));
    }
}

use std::collections::BTreeSet;
#[derive(Default)]
struct Recorder {
    modifiers: BTreeSet<u32>,
    primary: Option<u32>,
    candidate: Option<String>,
}
fn modifier_name(vk: u32) -> Option<&'static str> {
    match vk {
        0xa0 => Some("lshift"),
        0xa1 => Some("rshift"),
        0xa2 => Some("lctrl"),
        0xa3 => Some("rctrl"),
        0xa4 => Some("lalt"),
        0xa5 => Some("ralt"),
        0x5b => Some("lwin"),
        0x5c => Some("rwin"),
        _ => None,
    }
}
impl Recorder {
    fn down(&mut self, vk: u32) {
        if modifier_name(vk).is_some() {
            self.modifiers.insert(vk);
            if self.primary.is_none() {
                self.candidate = Some(self.chord(None));
            }
        } else {
            let keys = super::key_map::build_key_map();
            let key = keys
                .iter()
                .filter(|(_, value)| u32::from(**value) == vk)
                .map(|(key, _)| key.as_str())
                .filter(|key| {
                    !matches!(
                        *key,
                        "return" | "escape" | "next" | "prev" | "volumeup" | "volumedown"
                    )
                })
                .min();
            if let Some(key) = key {
                self.primary = Some(vk);
                self.candidate = Some(self.chord(Some(key)));
            }
        }
    }
    fn chord(&self, key: Option<&str>) -> String {
        let mut parts: Vec<_> = self
            .modifiers
            .iter()
            .filter_map(|vk| modifier_name(*vk))
            .collect();
        if let Some(key) = key {
            parts.push(key);
        }
        parts.join("+")
    }
    fn up(&mut self, vk: u32) -> Option<String> {
        self.modifiers.remove(&vk);
        if self.primary == Some(vk) || (self.primary.is_none() && self.modifiers.is_empty()) {
            self.candidate.take()
        } else {
            None
        }
    }
}

pub enum Update {
    Idle,
    Recording(Option<String>),
    Finished(String),
}
#[cfg(windows)]
#[allow(unused_imports)]
pub use native::{cancel, poll, start};
#[cfg(target_os = "linux")]
pub use linux_capture::{cancel, feed, poll, start};

#[cfg(target_os = "linux")]
mod linux_capture {
    use super::*;
    use eframe::egui;
    use std::sync::{LazyLock, Mutex};
    use std::time::{Duration, Instant};
    struct Session { owner: u64, recorder: Recorder, started: Instant, finished: Option<String> }
    static SESSION: LazyLock<Mutex<Option<Session>>> = LazyLock::new(|| Mutex::new(None));
    pub fn start(owner: u64) -> Result<(), String> {
        *SESSION.lock().map_err(|_| crate::i18n::text("Tastenerfassung gesperrt"))? = Some(Session {
            owner, recorder: Recorder::default(), started: Instant::now(), finished: None,
        });
        Ok(())
    }
    pub fn cancel(owner: u64) {
        if let Ok(mut session) = SESSION.lock() {
            if session.as_ref().is_some_and(|s| s.owner == owner) { *session = None; }
        }
    }
    pub fn poll(owner: u64) -> Update {
        let Ok(mut guard) = SESSION.lock() else { return Update::Idle };
        let Some(session) = guard.as_mut().filter(|s| s.owner == owner) else { return Update::Idle };
        if let Some(value) = session.finished.take() { *guard = None; return Update::Finished(value); }
        if session.started.elapsed() > Duration::from_secs(15) { *guard = None; return Update::Idle; }
        Update::Recording(session.recorder.candidate.clone())
    }
    fn modifiers(session: &mut Session, modifiers: egui::Modifiers) {
        // egui exposes modifier state, but not its side. Use the left modifier;
        // the editor lets the user explicitly select either side afterwards.
        for (vk, held) in [(0xa0,modifiers.shift),(0xa2,modifiers.ctrl),(0xa4,modifiers.alt),(0x5b,modifiers.mac_cmd)] {
            let was_held = session.recorder.modifiers.contains(&vk);
            if held && !was_held { session.recorder.down(vk); }
            if !held && was_held {
                if let Some(value) = session.recorder.up(vk) { session.finished = Some(value); }
            }
        }
    }
    pub fn feed(input: &mut egui::RawInput) {
        let Ok(mut guard) = SESSION.lock() else { return };
        let Some(session) = guard.as_mut() else { return };
        if !input.focused || session.started.elapsed() > Duration::from_secs(15) { *guard = None; return; }
        if session.finished.is_some() { return; }
        let keys = super::super::key_map::build_key_map();
        for event in &input.events {
            if let egui::Event::Key { key, pressed, repeat, modifiers: mods, .. } = event {
                if *repeat { continue; }
                modifiers(session,*mods);
                let name = match key {
                    egui::Key::ArrowUp => "up".into(), egui::Key::ArrowDown => "down".into(),
                    egui::Key::ArrowLeft => "left".into(), egui::Key::ArrowRight => "right".into(),
                    _ => format!("{key:?}").trim_start_matches("Num").to_lowercase(),
                };
                if let Some(vk) = keys.get(&name) {
                    if *pressed { session.recorder.down(u32::from(*vk)); }
                    else if let Some(value) = session.recorder.up(u32::from(*vk)) { session.finished = Some(value); }
                }
                if session.finished.is_some() { break; }
            }
        }
        if session.finished.is_none() { modifiers(session,input.modifiers); }
        input.events.retain(|event| !matches!(event,egui::Event::Key {..} | egui::Event::Text(_) | egui::Event::Copy | egui::Event::Cut | egui::Event::Paste(_)));
    }
}

#[cfg(windows)]
mod native {
    use super::*;
    use std::sync::{LazyLock, Mutex};
    use std::time::{Duration, Instant};
    use windows_sys::Win32::{
        Foundation::{GetLastError, HWND},
        UI::{
            Input::KeyboardAndMouse::{GetActiveWindow, GetAsyncKeyState},
            Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass},
            WindowsAndMessaging::*,
        },
    };

    const SUBCLASS_ID: usize = 0x47313343;
    struct Active {
        id: u64,
        window: usize,
        started: Instant,
        recorder: Recorder,
    }
    #[derive(Default)]
    struct Shared {
        active: Option<Active>,
        finished: Option<(u64, String)>,
        blocked: BTreeSet<u32>,
    }
    static SHARED: LazyLock<Mutex<Shared>> = LazyLock::new(|| Mutex::new(Shared::default()));

    /// Window messages contain the physical scan code and extended-key flag.
    /// Unlike a global low-level hook, this receives the same keyboard input as
    /// the focused G13 window, including input from remappers and remote sessions.
    fn physical_key(vk: u32, lparam: isize) -> u32 {
        let scan = ((lparam as usize >> 16) & 0xff) as u32;
        let extended = (lparam as usize & (1 << 24)) != 0;
        match vk {
            0x10 => {
                if scan == 0x36 {
                    0xa1
                } else {
                    0xa0
                }
            }
            0x11 => {
                if extended {
                    0xa3
                } else {
                    0xa2
                }
            }
            0x12 => {
                if extended {
                    0xa5
                } else {
                    0xa4
                }
            }
            key => key,
        }
    }

    unsafe extern "system" fn window_input(
        window: HWND,
        message: u32,
        wparam: usize,
        lparam: isize,
        _subclass: usize,
        _data: usize,
    ) -> isize {
        if matches!(message, WM_KILLFOCUS | WM_CANCELMODE | WM_NCDESTROY) {
            if let Ok(mut shared) = SHARED.lock() {
                if shared
                    .active
                    .as_ref()
                    .is_some_and(|active| active.window == window as usize)
                {
                    shared.active = None;
                }
                shared.blocked.clear();
            }
            if message == WM_NCDESTROY {
                RemoveWindowSubclass(window, Some(window_input), SUBCLASS_ID);
            }
        }
        let down = matches!(message, WM_KEYDOWN | WM_SYSKEYDOWN);
        let up = matches!(message, WM_KEYUP | WM_SYSKEYUP);
        if down || up {
            let key = physical_key(wparam as u32, lparam);
            let mut consume = false;
            if let Ok(mut shared) = SHARED.lock() {
                if up {
                    consume = shared.blocked.remove(&key);
                }
                if shared
                    .active
                    .as_ref()
                    .is_some_and(|active| active.started.elapsed() > Duration::from_secs(15))
                {
                    shared.active = None;
                }
                if let Some(active) = shared
                    .active
                    .as_mut()
                    .filter(|active| active.window == window as usize)
                {
                    if down {
                        // Native auto-repeat must not replace the original chord
                        // after its modifiers have already been released.
                        if lparam as usize & (1 << 30) == 0 {
                            active.recorder.down(key);
                        }
                        shared.blocked.insert(key);
                        consume = true;
                    } else if let Some(value) = active.recorder.up(key) {
                        let id = active.id;
                        shared.finished = Some((id, value));
                        shared.active = None;
                    }
                }
            }
            // Consume only this window's recording messages. No global hook,
            // keyboard interception in other apps, or foreground-PID polling.
            if consume {
                return 0;
            }
        }
        DefSubclassProc(window, message, wparam, lparam)
    }

    /// Called on the egui/window thread when the user clicks a capture field.
    pub fn start(id: u64) -> Result<(), String> {
        let window = unsafe { GetActiveWindow() };
        if window.is_null() {
            return Err(
                crate::i18n::text("Bitte das G13-Fenster aktivieren und das Tastenfeld erneut anklicken.").into(),
            );
        }
        if unsafe { SetWindowSubclass(window, Some(window_input), SUBCLASS_ID, 0) } == 0 {
            return Err(crate::tr_format!(
                "Tastenerfassung konnte nicht gestartet werden (Windows-Fehler {}).", "Could not start key capture (Windows error {}).",
                unsafe { GetLastError() }
            ));
        }
        let mut recorder = Recorder::default();
        for key in [0xa0, 0xa1, 0xa2, 0xa3, 0xa4, 0xa5, 0x5b, 0x5c] {
            if unsafe { GetAsyncKeyState(key as i32) } < 0 {
                recorder.down(key);
            }
        }
        let mut shared = SHARED
            .lock()
            .map_err(|_| crate::i18n::text("Tastenerfassung nicht verfügbar.").to_string())?;
        shared.active = Some(Active {
            id,
            window: window as usize,
            started: Instant::now(),
            recorder,
        });
        shared.finished = None;
        Ok(())
    }
    pub fn cancel(id: u64) {
        if let Ok(mut shared) = SHARED.lock() {
            if shared.active.as_ref().is_some_and(|active| active.id == id) {
                shared.active = None;
            }
        }
    }
    pub fn poll(id: u64) -> Update {
        let Ok(mut shared) = SHARED.lock() else {
            return Update::Idle;
        };
        if shared
            .active
            .as_ref()
            .is_some_and(|active| active.started.elapsed() > Duration::from_secs(15))
        {
            shared.active = None;
        }
        if shared
            .finished
            .as_ref()
            .is_some_and(|(field, _)| *field == id)
        {
            if let Some((_, value)) = shared.finished.take() {
                return Update::Finished(value);
            }
        }
        match &shared.active {
            Some(active) if active.id == id => Update::Recording(active.recorder.candidate.clone()),
            _ => Update::Idle,
        }
    }
}
