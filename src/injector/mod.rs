pub mod capture;
pub mod foreground;
#[cfg(windows)]
pub mod display_data;
#[cfg(target_os = "linux")]
#[path = "linux_display_data.rs"]
pub mod display_data;
#[cfg(windows)]
pub mod temperatures;
pub mod key_map;
#[cfg(windows)]
pub mod windows;
#[cfg(target_os = "linux")]
pub mod linux;

pub fn platform_injector() -> Box<dyn KeyInjector> {
    #[cfg(windows)]
    { Box::new(windows::WindowsInjector::new()) }
    #[cfg(target_os = "linux")]
    { Box::new(linux::LinuxInjector::new()) }
}

use anyhow::{bail, Result};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyCombo {
    pub modifiers: Vec<Modifier>,
    pub key: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Modifier {
    Ctrl,
    Shift,
    Alt,
    Windows,
    LeftCtrl,
    RightCtrl,
    LeftShift,
    RightShift,
    LeftAlt,
    RightAlt,
    LeftWindows,
    RightWindows,
}

pub trait KeyInjector: Send + Sync {
    fn press(&self, combo: &KeyCombo) -> Result<()>;
    /// Press and hold a single key down (no release). For joystick hold-to-move.
    fn key_down(&self, key: &str) -> Result<()>;
    /// Release a single key previously held with `key_down`.
    fn key_up(&self, key: &str) -> Result<()>;
    /// Press modifiers + key down and hold them (for hold-means-hold G-keys).
    fn combo_down(&self, combo: &KeyCombo) -> Result<()>;
    /// Release a combo previously held with `combo_down`.
    fn combo_up(&self, combo: &KeyCombo) -> Result<()>;
}

impl KeyCombo {
    pub fn display(&self) -> String {
        let mut parts: Vec<String> = self
            .modifiers
            .iter()
            .map(|m| {
                match m {
                    Modifier::Ctrl | Modifier::LeftCtrl => "LStrg",
                    Modifier::RightCtrl => "RStrg",
                    Modifier::Shift | Modifier::LeftShift => "LShift",
                    Modifier::RightShift => "RShift",
                    Modifier::Alt | Modifier::LeftAlt => "LAlt",
                    Modifier::RightAlt => "RAlt",
                    Modifier::Windows | Modifier::LeftWindows => "LWin",
                    Modifier::RightWindows => "RWin",
                }
                .to_string()
            })
            .collect();
        if let Some(key) = &self.key {
            parts.push(key.to_uppercase());
        }
        parts.join(" + ")
    }
    pub fn parse(s: &str) -> Result<Self> {
        let lower = s.to_lowercase();
        let mut modifiers = Vec::new();
        let mut key: Option<String> = None;

        for part in lower.split('+').map(str::trim) {
            if part.is_empty() {
                continue; // tolerate trailing/double '+'
            }
            match part {
                "ctrl" | "control" | "strg" => modifiers.push(Modifier::Ctrl),
                "lctrl" | "lcontrol" | "lstrg" => modifiers.push(Modifier::LeftCtrl),
                "rctrl" | "rcontrol" | "rstrg" => modifiers.push(Modifier::RightCtrl),
                "lshift" => modifiers.push(Modifier::LeftShift),
                "rshift" => modifiers.push(Modifier::RightShift),
                "lalt" => modifiers.push(Modifier::LeftAlt),
                "ralt" | "altgr" => modifiers.push(Modifier::RightAlt),
                "lwin" => modifiers.push(Modifier::LeftWindows),
                "rwin" => modifiers.push(Modifier::RightWindows),
                "shift" => modifiers.push(Modifier::Shift),
                "alt" => modifiers.push(Modifier::Alt),
                "windows" | "win" | "super" => modifiers.push(Modifier::Windows),
                k => {
                    if key.is_some() {
                        bail!("multiple non-modifier keys in combo: {}", s);
                    }
                    key = Some(k.to_string());
                }
            }
        }

        if key.is_none() && modifiers.is_empty() {
            bail!("empty combo: {}", s);
        }
        Ok(Self { modifiers, key })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_single_key() {
        let c = KeyCombo::parse("f5").unwrap();
        assert_eq!(c.key.as_deref(), Some("f5"));
        assert!(c.modifiers.is_empty());
    }

    #[test]
    fn parse_ctrl_c() {
        let c = KeyCombo::parse("ctrl+c").unwrap();
        assert_eq!(c.key.as_deref(), Some("c"));
        assert_eq!(c.modifiers, vec![Modifier::Ctrl]);
    }

    #[test]
    fn parse_shift_ctrl_esc() {
        let c = KeyCombo::parse("shift+ctrl+esc").unwrap();
        assert_eq!(c.key.as_deref(), Some("esc"));
        assert!(c.modifiers.contains(&Modifier::Ctrl));
        assert!(c.modifiers.contains(&Modifier::Shift));
    }

    #[test]
    fn parse_is_case_insensitive() {
        let c = KeyCombo::parse("CTRL+C").unwrap();
        assert_eq!(c.key.as_deref(), Some("c"));
        assert_eq!(c.modifiers, vec![Modifier::Ctrl]);
    }

    #[test]
    fn parse_windows_key() {
        let c = KeyCombo::parse("windows+d").unwrap();
        assert_eq!(c.key.as_deref(), Some("d"));
        assert_eq!(c.modifiers, vec![Modifier::Windows]);
    }

    #[test]
    fn parse_modifier_only_is_ok() {
        let c = KeyCombo::parse("ctrl+shift").unwrap();
        assert!(c.key.is_none());
        assert_eq!(c.modifiers, vec![Modifier::Ctrl, Modifier::Shift]);
        let c = KeyCombo::parse("shift").unwrap();
        assert!(c.key.is_none());
        assert_eq!(c.modifiers, vec![Modifier::Shift]);
    }

    #[test]
    fn parse_empty_is_error() {
        assert!(KeyCombo::parse("").is_err());
        assert!(KeyCombo::parse("+").is_err());
    }

    #[test]
    fn parse_two_keys_is_error() {
        assert!(KeyCombo::parse("a+b").is_err());
    }
    #[test]
    fn left_right_modifiers_parse_and_display_without_losing_the_side() {
        for (text, modifier, display) in [
            ("LShift + W", Modifier::LeftShift, "LShift + W"),
            ("RShift+w", Modifier::RightShift, "RShift + W"),
            ("lctrl+w", Modifier::LeftCtrl, "LStrg + W"),
            ("RStrg + W", Modifier::RightCtrl, "RStrg + W"),
        ] {
            let combo = KeyCombo::parse(text).unwrap();
            assert_eq!(combo.modifiers, vec![modifier]);
            assert_eq!(combo.display(), display);
            assert_eq!(KeyCombo::parse(&combo.display()).unwrap(), combo);
        }
    }
}
