use slint::ComponentHandle;
pub fn system_dark(system: Option<u32>, apps: Option<u32>) -> bool {
    system.or(apps) == Some(0)
}

pub fn apply(ui: &crate::MainWindow) {
    use windows_sys::Win32::{
        Graphics::Gdi::*,
        UI::{
            Accessibility::{HCF_HIGHCONTRASTON, HIGHCONTRASTW},
            WindowsAndMessaging::{SystemParametersInfoW, SPI_GETHIGHCONTRAST},
        },
    };
    let color = |role| {
        let c = unsafe { GetSysColor(role) };
        [c as u8, (c >> 8) as u8, (c >> 16) as u8]
    };
    let key = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER)
        .open_subkey(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize")
        .ok();
    let setting = |name| key.as_ref().and_then(|k| k.get_value::<u32, _>(name).ok());
    let dark = system_dark(
        setting("SystemUsesLightTheme"),
        setting("AppsUseLightTheme"),
    );
    let mut hc: HIGHCONTRASTW = unsafe { std::mem::zeroed() };
    hc.cbSize = std::mem::size_of::<HIGHCONTRASTW>() as u32;
    let high_contrast = unsafe {
        SystemParametersInfoW(
            SPI_GETHIGHCONTRAST,
            hc.cbSize,
            &mut hc as *mut _ as *mut _,
            0,
        )
    } == 0
        || hc.dwFlags & HCF_HIGHCONTRASTON != 0;
    let mut bg = color(COLOR_WINDOW);
    let mut fg = color(COLOR_WINDOWTEXT);
    let mut accent = color(COLOR_HIGHLIGHT);
    if !high_contrast {
        if let Ok(settings) = windows::UI::ViewManagement::UISettings::new() {
            use windows::UI::ViewManagement::UIColorType;
            let rgb = |v: UIColorType| settings.GetColorValue(v).map(|c| [c.R, c.G, c.B]);
            if let Ok(c) = rgb(UIColorType::Accent) {
                accent = c;
            }
            if dark {
                if let (Ok(a), Ok(b)) = (rgb(UIColorType::Background), rgb(UIColorType::Foreground))
                {
                    if a.iter().map(|&v| u32::from(v)).sum::<u32>()
                        < b.iter().map(|&v| u32::from(v)).sum::<u32>()
                    {
                        bg = a;
                        fg = b;
                    } else {
                        bg = b;
                        fg = a;
                    }
                } else {
                    bg = [0; 3];
                    fg = [255; 3];
                }
            }
        } else if dark {
            bg = [0; 3];
            fg = [255; 3];
        }
    }
    let mix = |fraction: f32| {
        std::array::from_fn(|i| {
            (bg[i] as f32 * (1. - fraction) + fg[i] as f32 * fraction).round() as u8
        })
    };
    let c = |v: [u8; 3]| slint::Color::from_rgb_u8(v[0], v[1], v[2]);
    let t = ui.global::<crate::Theme>();
    t.set_dark(dark);
    t.set_canvas(c(if high_contrast {
        bg
    } else if dark {
        mix(0.085)
    } else {
        mix(0.025)
    }));
    t.set_surface(c(if high_contrast {
        bg
    } else if dark {
        mix(0.13)
    } else {
        bg
    }));
    t.set_raised(c(if high_contrast {
        bg
    } else if dark {
        mix(0.19)
    } else {
        mix(0.055)
    }));
    t.set_text(c(fg));
    t.set_muted(c(if high_contrast {
        color(COLOR_GRAYTEXT)
    } else {
        mix(if dark { 0.67 } else { 0.58 })
    }));
    t.set_border(c(if high_contrast {
        fg
    } else {
        mix(if dark { 0.23 } else { 0.16 })
    }));
    t.set_accent(c(accent));
    let linear = |v: u8| {
        let s = v as f32 / 255.;
        if s <= 0.04045 {
            s / 12.92
        } else {
            ((s + 0.055) / 1.055).powf(2.4)
        }
    };
    let luminance =
        0.2126 * linear(accent[0]) + 0.7152 * linear(accent[1]) + 0.0722 * linear(accent[2]);
    t.set_accent_text(c(if high_contrast {
        color(COLOR_HIGHLIGHTTEXT)
    } else if luminance > 0.179 {
        [0; 3]
    } else {
        [255; 3]
    }));
    title_bar(dark && !high_contrast);
}

fn title_bar(dark: bool) {
    use windows_sys::Win32::{
        Graphics::Dwm::DwmSetWindowAttribute,
        System::Threading::GetCurrentProcessId,
        UI::WindowsAndMessaging::{FindWindowW, GetWindowThreadProcessId},
    };
    let title = "G13 Control · Slint\0".encode_utf16().collect::<Vec<_>>();
    unsafe {
        let window = FindWindowW(std::ptr::null(), title.as_ptr());
        let mut owner = 0;
        if window.is_null() {
            return;
        }
        GetWindowThreadProcessId(window, &mut owner);
        if owner != GetCurrentProcessId() {
            return;
        }
        let enabled = i32::from(dark);
        let value = &enabled as *const _ as *const std::ffi::c_void;
        if DwmSetWindowAttribute(window, 20, value, 4) < 0 {
            DwmSetWindowAttribute(window, 19, value, 4);
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn windows_system_mode_wins_over_application_mode() {
        assert!(super::system_dark(Some(0), Some(1)));
        assert!(!super::system_dark(Some(1), Some(0)));
        assert!(super::system_dark(None, Some(0)));
    }
}
