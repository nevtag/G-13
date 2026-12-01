//! Native Windows color roles, including custom and high-contrast palettes.
use eframe::egui::{self, Color32, Stroke};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Palette {
    window: Color32,
    text: Color32,
    face: Color32,
    button_text: Color32,
    highlight: Color32,
    highlight_text: Color32,
    border: Color32,
    disabled: Color32,
    link: Color32,
}

#[derive(Clone, Copy)]
struct ModernColors {
    background: Color32,
    foreground: Color32,
    accent: Color32,
}

// The user wants the Windows system mode, which may differ from the app mode.
fn system_is_dark(system_light: Option<u32>, apps_light: Option<u32>) -> bool {
    system_light.or(apps_light) == Some(0)
}

fn choose_palette(
    classic: Palette,
    dark: bool,
    high_contrast: bool,
    modern: Option<ModernColors>,
) -> Palette {
    if high_contrast || !dark {
        return classic;
    }
    let modern = modern.unwrap_or(ModernColors {
        background: Color32::BLACK,
        foreground: Color32::WHITE,
        accent: classic.highlight,
    });
    // UISettings follows AppsUseLightTheme. In a mixed theme, put the darker
    // of its native background/foreground pair behind the text for system mode.
    let (background, foreground) = if luminance(modern.background) < luminance(modern.foreground) {
        (modern.background, modern.foreground)
    } else {
        (modern.foreground, modern.background)
    };
    let surface = |amount| {
        Color32::from_rgb(
            egui::lerp((background.r() as f32)..=(foreground.r() as f32), amount) as u8,
            egui::lerp((background.g() as f32)..=(foreground.g() as f32), amount) as u8,
            egui::lerp((background.b() as f32)..=(foreground.b() as f32), amount) as u8,
        )
    };
    Palette {
        window: background,
        text: foreground,
        face: surface(0.12),
        button_text: foreground,
        highlight: modern.accent,
        highlight_text: readable_accent_text(modern.accent),
        border: surface(0.35),
        disabled: surface(0.60),
        link: foreground,
    }
}

fn luminance(c: Color32) -> u32 {
    299 * u32::from(c.r()) + 587 * u32::from(c.g()) + 114 * u32::from(c.b())
}

fn readable_accent_text(accent: Color32) -> Color32 {
    let linear = |c: u8| {
        let c = f32::from(c) / 255.0;
        if c <= 0.04045 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    let luminance =
        0.2126 * linear(accent.r()) + 0.7152 * linear(accent.g()) + 0.0722 * linear(accent.b());
    if (luminance + 0.05) / 0.05 > 1.05 / (luminance + 0.05) {
        Color32::BLACK
    } else {
        Color32::WHITE
    }
}

impl Palette {
    fn visuals(self) -> egui::Visuals {
        let mut v = if luminance(self.window) < luminance(self.text) {
            egui::Visuals::dark()
        } else {
            egui::Visuals::light()
        };
        v.override_text_color = None;
        v.panel_fill = self.face;
        v.window_fill = self.face;
        v.extreme_bg_color = self.window;
        v.faint_bg_color = self.window;
        v.code_bg_color = self.window;
        v.hyperlink_color = self.link;
        // Windows has no semantic error/success color. Keep the readable
        // system foreground and convey status using explicit words and symbols.
        v.warn_fg_color = self.text;
        v.error_fg_color = self.text;
        v.selection.bg_fill = self.highlight;
        v.selection.stroke = Stroke::new(1.0_f32, self.highlight_text);
        v.window_stroke = Stroke::new(1.0_f32, self.border);
        v.text_cursor.stroke = Stroke::new(1.0_f32, self.text);
        v.window_shadow = egui::epaint::Shadow::NONE;
        v.popup_shadow = egui::epaint::Shadow::NONE;
        for widget in [
            &mut v.widgets.noninteractive,
            &mut v.widgets.inactive,
            &mut v.widgets.hovered,
            &mut v.widgets.active,
            &mut v.widgets.open,
        ] {
            widget.bg_fill = self.face;
            widget.weak_bg_fill = self.face;
            widget.bg_stroke = Stroke::new(1.0_f32, self.border);
            widget.fg_stroke = Stroke::new(1.0_f32, self.button_text);
            widget.corner_radius = egui::CornerRadius::same(2);
        }
        v.widgets.noninteractive.fg_stroke.color = self.text;
        v.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, self.highlight);
        for widget in [&mut v.widgets.active, &mut v.widgets.open] {
            widget.bg_fill = self.highlight;
            widget.weak_bg_fill = self.highlight;
            widget.fg_stroke.color = self.highlight_text;
        }
        v
    }
}

#[cfg(windows)]
fn read_palette() -> (Palette, bool) {
    use windows::UI::ViewManagement::{UIColorType, UISettings};
    use windows_sys::Win32::Graphics::Gdi::*;
    use windows_sys::Win32::UI::Accessibility::{HCF_HIGHCONTRASTON, HIGHCONTRASTW};
    use windows_sys::Win32::UI::WindowsAndMessaging::{SystemParametersInfoW, SPI_GETHIGHCONTRAST};
    let color = |role| {
        // GetSysColor returns COLORREF (0x00BBGGRR), not packed RGB.
        let c = unsafe { GetSysColor(role) };
        Color32::from_rgb(c as u8, (c >> 8) as u8, (c >> 16) as u8)
    };
    let classic = Palette {
        window: color(COLOR_WINDOW),
        text: color(COLOR_WINDOWTEXT),
        face: color(COLOR_BTNFACE),
        button_text: color(COLOR_BTNTEXT),
        highlight: color(COLOR_HIGHLIGHT),
        highlight_text: color(COLOR_HIGHLIGHTTEXT),
        border: color(COLOR_WINDOWFRAME),
        disabled: color(COLOR_GRAYTEXT),
        link: color(COLOR_HOTLIGHT),
    };
    let mut contrast: HIGHCONTRASTW = unsafe { std::mem::zeroed() };
    contrast.cbSize = std::mem::size_of::<HIGHCONTRASTW>() as u32;
    let read_contrast = unsafe {
        SystemParametersInfoW(
            SPI_GETHIGHCONTRAST,
            contrast.cbSize,
            &mut contrast as *mut _ as *mut _,
            0,
        )
    } != 0;
    // Preserve the native palette if the accessibility setting cannot be read.
    let high_contrast = !read_contrast || contrast.dwFlags & HCF_HIGHCONTRASTON != 0;
    let settings = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER)
        .open_subkey(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize")
        .ok();
    let setting = |name| {
        settings
            .as_ref()
            .and_then(|key| key.get_value::<u32, _>(name).ok())
    };
    let dark = system_is_dark(
        setting("SystemUsesLightTheme"),
        setting("AppsUseLightTheme"),
    );
    let modern = (|| -> windows::core::Result<ModernColors> {
        let ui = UISettings::new()?;
        let color = |role| {
            ui.GetColorValue(role)
                .map(|c| Color32::from_rgb(c.R, c.G, c.B))
        };
        Ok(ModernColors {
            background: color(UIColorType::Background)?,
            foreground: color(UIColorType::Foreground)?,
            accent: color(UIColorType::Accent)?,
        })
    })()
    .ok();
    (
        choose_palette(classic, dark, high_contrast, modern),
        high_contrast,
    )
}

fn refine_visuals(v: &mut egui::Visuals, high_contrast: bool) {
    let mix = |a: Color32, b: Color32, t: f32| {
        Color32::from_rgb(
            egui::lerp(a.r() as f32..=b.r() as f32, t).round() as u8,
            egui::lerp(a.g() as f32..=b.g() as f32, t).round() as u8,
            egui::lerp(a.b() as f32..=b.b() as f32, t).round() as u8,
        )
    };
    v.window_corner_radius = egui::CornerRadius::same(10);
    for widget in [
        &mut v.widgets.inactive,
        &mut v.widgets.hovered,
        &mut v.widgets.active,
        &mut v.widgets.open,
        &mut v.widgets.noninteractive,
    ] {
        widget.corner_radius = egui::CornerRadius::same(4);
    }
    if high_contrast {
        return;
    }
    let text = v.text_color();
    let border = mix(v.panel_fill, text, if v.dark_mode { 0.16 } else { 0.13 });
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, border);
    v.window_stroke = Stroke::new(1.0_f32, border);
    v.widgets.inactive.bg_fill = mix(v.panel_fill, text, if v.dark_mode { 0.055 } else { 0.025 });
    v.widgets.inactive.weak_bg_fill = v.widgets.inactive.bg_fill;
    v.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, border);
    v.widgets.hovered.bg_fill = mix(v.widgets.inactive.bg_fill, v.selection.bg_fill, 0.14);
    v.widgets.hovered.weak_bg_fill = v.widgets.hovered.bg_fill;
    v.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, v.selection.bg_fill);
    // Text inputs use the same gently raised surface as other controls.
    v.extreme_bg_color = v.widgets.inactive.bg_fill;
}

pub(super) struct SystemTheme {
    #[cfg(windows)]
    next_read: std::time::Instant,
    #[cfg(windows)]
    palette: Option<(Palette, bool)>,
}

impl Default for SystemTheme {
    fn default() -> Self {
        Self {
            #[cfg(windows)]
            next_read: std::time::Instant::now(),
            #[cfg(windows)]
            palette: None,
        }
    }
}

impl SystemTheme {
    pub(super) fn refresh(&mut self, ctx: &egui::Context) {
        #[cfg(windows)]
        {
            let now = std::time::Instant::now();
            ctx.request_repaint_after(std::time::Duration::from_secs(1));
            if now < self.next_read {
                return;
            }
            self.next_read = now + std::time::Duration::from_secs(1);
            let appearance = read_palette();
            if self.palette == Some(appearance) {
                return;
            }
            let (palette, high_contrast) = appearance;
            let mut visuals = palette.visuals();
            refine_visuals(&mut visuals, high_contrast);
            // Winit applies this to the native Windows title bar as well.
            let native_theme = if high_contrast {
                egui::SystemTheme::SystemDefault
            } else if visuals.dark_mode {
                egui::SystemTheme::Dark
            } else {
                egui::SystemTheme::Light
            };
            ctx.send_viewport_cmd(egui::ViewportCommand::SetTheme(native_theme));
            // Both egui theme slots use the native palette. An OS theme event
            // must not temporarily replace it with egui's default colors.
            ctx.all_styles_mut(|style| style.visuals = visuals.clone());
            ctx.data_mut(|data| {
                data.insert_temp(egui::Id::new("windows-graytext"), palette.disabled);
                data.insert_temp(egui::Id::new("windows-high-contrast"), high_contrast);
            });
            self.palette = Some(appearance);
        }
        #[cfg(not(windows))]
        let _ = ctx;
    }
}

pub(super) fn disabled_text(ui: &egui::Ui) -> Color32 {
    ui.ctx()
        .data(|data| data.get_temp(egui::Id::new("windows-graytext")))
        .unwrap_or_else(|| ui.visuals().weak_text_color())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn classic_palette() -> Palette {
        Palette {
            window: Color32::WHITE,
            text: Color32::BLACK,
            face: Color32::from_gray(240),
            button_text: Color32::BLACK,
            highlight: Color32::from_rgb(0, 120, 215),
            highlight_text: Color32::WHITE,
            border: Color32::BLACK,
            disabled: Color32::from_gray(128),
            link: Color32::BLUE,
        }
    }

    #[test]
    fn windows_system_mode_wins_over_separate_app_mode() {
        assert!(
            system_is_dark(Some(0), Some(1)),
            "user's actual mixed-mode setting"
        );
        assert!(!system_is_dark(Some(1), Some(0)));
        assert!(system_is_dark(None, Some(0)));
        assert!(!system_is_dark(None, None));
    }

    #[test]
    fn dark_system_mode_removes_light_surfaces_even_with_light_app_colors() {
        let modern = ModernColors {
            background: Color32::WHITE,
            foreground: Color32::BLACK,
            accent: Color32::from_rgb(0, 120, 215),
        };
        let p = choose_palette(classic_palette(), true, false, Some(modern));
        let v = p.visuals();
        assert!(v.dark_mode);
        for color in [
            v.panel_fill,
            v.window_fill,
            v.faint_bg_color,
            v.extreme_bg_color,
            v.widgets.inactive.bg_fill,
        ] {
            assert!(
                color.r() < 64 && color.g() < 64 && color.b() < 64,
                "{color:?}"
            );
        }
        assert_eq!(v.text_color(), Color32::WHITE);
        assert_eq!(v.selection.bg_fill, modern.accent);
    }

    #[test]
    fn light_and_high_contrast_modes_preserve_native_color_pairs() {
        let native = classic_palette();
        assert_eq!(choose_palette(native, false, false, None), native);
        assert_eq!(choose_palette(native, true, true, None), native);
    }

    #[test]
    fn windows_color_pairs_survive_light_and_high_contrast_palettes() {
        for (window, text, face, button_text, highlight, highlight_text) in [
            (
                Color32::WHITE,
                Color32::BLACK,
                Color32::from_gray(240),
                Color32::BLACK,
                Color32::from_rgb(0, 120, 215),
                Color32::WHITE,
            ),
            (
                Color32::BLACK,
                Color32::WHITE,
                Color32::BLACK,
                Color32::WHITE,
                Color32::YELLOW,
                Color32::BLACK,
            ),
        ] {
            let p = Palette {
                window,
                text,
                face,
                button_text,
                highlight,
                highlight_text,
                border: text,
                disabled: Color32::from_gray(128),
                link: highlight,
            };
            let mut v = p.visuals();
            refine_visuals(&mut v, true);
            assert_eq!(v.panel_fill, face);
            assert_eq!(v.extreme_bg_color, window);
            assert_eq!(v.text_color(), text);
            assert_eq!(v.widgets.inactive.bg_fill, face);
            assert_eq!(v.widgets.inactive.fg_stroke.color, button_text);
            assert_eq!(v.selection.bg_fill, highlight);
            assert_eq!(v.selection.stroke.color, highlight_text);
            assert_eq!(v.widgets.active.bg_fill, highlight);
            assert_eq!(v.widgets.active.fg_stroke.color, highlight_text);
        }
    }
}
