use super::key_map::build_key_map;
use super::{KeyCombo, KeyInjector, Modifier};
use anyhow::{Context, Result};
use std::collections::HashMap;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    MapVirtualKeyW, SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_EXTENDEDKEY,
    KEYEVENTF_KEYUP, KEYEVENTF_SCANCODE, MAPVK_VK_TO_VSC_EX,
};

pub struct WindowsInjector {
    key_map: HashMap<String, u16>,
}

impl WindowsInjector {
    pub fn new() -> Self {
        Self {
            key_map: build_key_map(),
        }
    }

    fn modifier_vk(m: &Modifier) -> u16 {
        match m {
            Modifier::Ctrl | Modifier::LeftCtrl => 0xA2, // VK_LCONTROL
            Modifier::Shift | Modifier::LeftShift => 0xA0, // VK_LSHIFT
            Modifier::Alt | Modifier::LeftAlt => 0xA4,
            Modifier::Windows | Modifier::LeftWindows => 0x5B,
            Modifier::RightCtrl => 0xA3,
            Modifier::RightShift => 0xA1,
            Modifier::RightAlt => 0xA5,
            Modifier::RightWindows => 0x5C,
        }
    }

    fn make_input(vk: u16, flags: u32) -> INPUT {
        // Generic modifier names refer to the left-hand physical keys, including
        // when they are used through the single-key/joystick path.
        let vk = match vk {
            0x10 => 0xA0,
            0x11 => 0xA2,
            0x12 => 0xA4,
            other => other,
        };
        // Media keys use virtual-key delivery. Pause has an E1 sequence, which
        // KEYEVENTF_EXTENDEDKEY (E0 only) cannot represent as one scan-code event.
        let scan = if (0xAD..=0xB3).contains(&vk) || vk == 0x13 {
            0
        } else {
            unsafe { MapVirtualKeyW(vk.into(), MAPVK_VK_TO_VSC_EX) }
        };
        let physical = scan != 0 && scan & 0xFF00 != 0xE100;
        // Some keyboard layouts return an unprefixed scan for the navigation
        // cluster. These VKs identify the extended key, not its numpad twin.
        let extended = scan & 0xFF00 == 0xE000
            || matches!(vk,
            0x21..=0x28 | 0x2C..=0x2E | 0x5B..=0x5D | 0x6F | 0x90 | 0xA3 | 0xA5);
        let scan_flags = if physical {
            KEYEVENTF_SCANCODE | if extended { KEYEVENTF_EXTENDEDKEY } else { 0 }
        } else {
            0
        };
        INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: if physical { 0 } else { vk },
                    wScan: if physical { (scan & 0xFF) as u16 } else { 0 },
                    dwFlags: flags | scan_flags,
                    time: 0,
                    dwExtraInfo: 0,
                },
            },
        }
    }
}

impl WindowsInjector {
    fn send(&self, key: &str, flags: u32) -> Result<()> {
        let vk = *self
            .key_map
            .get(key)
            .with_context(|| format!("unknown key: {}", key))?;
        let input = Self::make_input(vk, flags);
        let sent = unsafe { SendInput(1, &input, std::mem::size_of::<INPUT>() as i32) };
        if sent == 0 {
            log::warn!("SendInput returned 0 for key {} (flags {})", key, flags);
        }
        Ok(())
    }

    fn send_batch(inputs: &[INPUT], what: &str) {
        if inputs.is_empty() {
            return;
        }
        let sent = unsafe {
            SendInput(
                inputs.len() as u32,
                inputs.as_ptr(),
                std::mem::size_of::<INPUT>() as i32,
            )
        };
        if sent == 0 {
            log::warn!("SendInput returned 0 for {what}");
        }
    }
}

impl KeyInjector for WindowsInjector {
    fn press(&self, combo: &KeyCombo) -> Result<()> {
        let vk = match &combo.key {
            Some(k) => Some(
                *self
                    .key_map
                    .get(k)
                    .with_context(|| format!("unknown key: {}", k))?,
            ),
            None => None,
        };

        let mut inputs: Vec<INPUT> = Vec::new();
        for m in &combo.modifiers {
            inputs.push(Self::make_input(Self::modifier_vk(m), 0));
        }
        if let Some(vk) = vk {
            inputs.push(Self::make_input(vk, 0));
        }
        if let Some(vk) = vk {
            inputs.push(Self::make_input(vk, KEYEVENTF_KEYUP));
        }
        for m in combo.modifiers.iter().rev() {
            inputs.push(Self::make_input(Self::modifier_vk(m), KEYEVENTF_KEYUP));
        }

        let sent = unsafe {
            SendInput(
                inputs.len() as u32,
                inputs.as_ptr(),
                std::mem::size_of::<INPUT>() as i32,
            )
        };
        if sent == 0 {
            log::warn!("SendInput returned 0 for combo {:?}", combo);
        }
        Ok(())
    }

    fn key_down(&self, key: &str) -> Result<()> {
        self.send(key, 0)
    }

    fn key_up(&self, key: &str) -> Result<()> {
        self.send(key, KEYEVENTF_KEYUP)
    }

    fn combo_down(&self, combo: &KeyCombo) -> Result<()> {
        let mut inputs: Vec<INPUT> = Vec::new();
        for m in &combo.modifiers {
            inputs.push(Self::make_input(Self::modifier_vk(m), 0));
        }
        if let Some(k) = &combo.key {
            let vk = *self
                .key_map
                .get(k)
                .with_context(|| format!("unknown key: {}", k))?;
            inputs.push(Self::make_input(vk, 0));
        }
        Self::send_batch(&inputs, "combo_down");
        Ok(())
    }

    fn combo_up(&self, combo: &KeyCombo) -> Result<()> {
        let mut inputs: Vec<INPUT> = Vec::new();
        if let Some(k) = &combo.key {
            let vk = *self
                .key_map
                .get(k)
                .with_context(|| format!("unknown key: {}", k))?;
            inputs.push(Self::make_input(vk, KEYEVENTF_KEYUP));
        }
        for m in combo.modifiers.iter().rev() {
            inputs.push(Self::make_input(Self::modifier_vk(m), KEYEVENTF_KEYUP));
        }
        Self::send_batch(&inputs, "combo_up");
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
        MapVirtualKeyW, KEYEVENTF_EXTENDEDKEY, KEYEVENTF_SCANCODE, MAPVK_VSC_TO_VK_EX,
    };

    #[test]
    fn left_shift_has_a_physical_scan_code_on_press_and_release() {
        let vk = WindowsInjector::modifier_vk(&Modifier::Shift);
        assert_eq!(
            vk, 0xA0,
            "the imported LSHIFT binding must address left Shift"
        );
        for flags in [0, KEYEVENTF_KEYUP] {
            let event = unsafe { WindowsInjector::make_input(vk, flags).Anonymous.ki };
            assert_eq!(event.wVk, 0);
            assert_eq!(event.wScan, 0x2A);
            assert_eq!(event.dwFlags, KEYEVENTF_SCANCODE | flags);
        }
    }

    #[test]
    fn w_is_a_physical_key_with_matching_down_and_up() {
        let down = unsafe { WindowsInjector::make_input(0x57, 0).Anonymous.ki };
        let up = unsafe {
            WindowsInjector::make_input(0x57, KEYEVENTF_KEYUP)
                .Anonymous
                .ki
        };
        assert_ne!(down.wScan, 0);
        assert_eq!(
            unsafe { MapVirtualKeyW(down.wScan.into(), MAPVK_VSC_TO_VK_EX) },
            0x57
        );
        assert_eq!(down.dwFlags, KEYEVENTF_SCANCODE);
        assert_eq!(up.dwFlags, KEYEVENTF_SCANCODE | KEYEVENTF_KEYUP);
        assert_eq!(up.wScan, down.wScan);
    }

    #[test]
    fn navigation_keys_keep_the_extended_scan_code_prefix() {
        let event = unsafe { WindowsInjector::make_input(0x26, 0).Anonymous.ki };
        assert_eq!(event.wScan, 0x48);
        assert_eq!(event.dwFlags, KEYEVENTF_SCANCODE | KEYEVENTF_EXTENDEDKEY);
    }

    #[test]
    fn media_keys_and_pause_keep_virtual_key_delivery() {
        for vk in [0xB3, 0xAF, 0xAD, 0x13] {
            let event = unsafe {
                WindowsInjector::make_input(vk, KEYEVENTF_KEYUP)
                    .Anonymous
                    .ki
            };
            assert_eq!(event.wVk, vk);
            assert_eq!(event.dwFlags, KEYEVENTF_KEYUP);
        }
    }
    #[test]
    fn left_right_modifier_scan_codes_are_distinct() {
        use windows_sys::Win32::UI::Input::KeyboardAndMouse::KEYEVENTF_EXTENDEDKEY;
        let left =
            WindowsInjector::make_input(WindowsInjector::modifier_vk(&Modifier::LeftShift), 0);
        let right =
            WindowsInjector::make_input(WindowsInjector::modifier_vk(&Modifier::RightShift), 0);
        unsafe {
            assert_eq!(left.Anonymous.ki.wScan, 0x2a);
            assert_eq!(right.Anonymous.ki.wScan, 0x36);
        }
        let left =
            WindowsInjector::make_input(WindowsInjector::modifier_vk(&Modifier::LeftCtrl), 0);
        let right =
            WindowsInjector::make_input(WindowsInjector::modifier_vk(&Modifier::RightCtrl), 0);
        unsafe {
            assert_eq!(left.Anonymous.ki.dwFlags & KEYEVENTF_EXTENDEDKEY, 0);
            assert_ne!(right.Anonymous.ki.dwFlags & KEYEVENTF_EXTENDEDKEY, 0);
        }
    }
}
