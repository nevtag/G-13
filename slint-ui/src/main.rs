#![cfg_attr(windows, windows_subsystem = "windows")]
#![allow(dead_code)]
#[path = "../../src/i18n.rs"]
mod i18n;
#[cfg_attr(windows, path = "../../src/app_paths.rs")]
#[cfg_attr(target_os = "linux", path = "../../src/injector/linux_paths.rs")]
mod app_paths;
#[path = "injector/appearance.rs"]
mod appearance;
#[path = "../../src/monitor/artwork.rs"]
mod artwork;
#[path = "../../src/config.rs"]
mod config;
#[path = "../../src/games.rs"]
mod games;
mod drafts;
#[path = "../../src/injector/mod.rs"]
mod injector;
#[path = "../../src/joystick.rs"]
mod joystick;
#[path = "../../src/lcd/mod.rs"]
mod lcd;
#[path = "../../src/led/mod.rs"]
mod led;
#[path = "../../src/profiles.rs"]
mod profiles;
#[path = "../../src/protocol.rs"]
mod protocol;
slint::include_modules!();

use config::{Profile, ProfileSet};
use protocol::MKey;
use slint::{ComponentHandle, ModelRc, Rgba8Pixel, SharedPixelBuffer, VecModel};
use std::{
    cell::RefCell,
    path::{Path, PathBuf},
    rc::Rc,
    sync::{Arc, Mutex, RwLock},
};
const MODES: [MKey; 3] = [MKey::M1, MKey::M2, MKey::M3];

#[derive(serde::Deserialize)]
struct Layout {
    id: String,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    lx: f32,
    ly: f32,
    lw: f32,
}

struct Editor {
    originals: [Profile; 3],
    drafts: [Profile; 3],
    mode: usize,
    selected: String,
    dirty: [bool; 3],
    layout: Vec<Layout>,
    source: PathBuf,
}
impl Editor {
    fn load(source: &Path) -> anyhow::Result<Self> {
        let mut set = ProfileSet::load(source)?;
        let originals = std::array::from_fn(|i| {
            set.set_active(MODES[i]);
            set.active_profile().cloned().unwrap_or_default()
        });
        Ok(Self {
            drafts: originals.clone(),
            originals,
            mode: 0,
            selected: "G1".into(),
            dirty: [false; 3],
            layout: serde_json::from_str(include_str!("../assets/key-layout.json"))?,
            source: source.into(),
        })
    }
    fn profile(&self) -> &Profile {
        &self.drafts[self.mode]
    }
    fn selection(&self) -> drafts::Target {
        drafts::target(&self.selected).unwrap_or(drafts::Target::Key(protocol::G13Key::G1))
    }
    fn edit(&mut self, binding: Option<String>, label: Option<String>, repeat: Option<bool>) {
        let selected = self.selection();
        drafts::update(
            &mut self.drafts[self.mode],
            selected,
            binding,
            label,
            repeat,
        );
        self.dirty[self.mode] = true;
    }
    fn valid(&self) -> bool {
        self.layout.iter().all(|l| {
            drafts::target(&l.id)
                .is_some_and(|t| drafts::valid(&drafts::binding(self.profile(), t), t))
        })
    }
    fn name(&self) -> String {
        self.profile()
            .meta_name()
            .map(str::to_string)
            .unwrap_or_else(|| format!("Belegungssatz M{}", self.mode + 1))
    }
    fn save(&mut self) -> anyhow::Result<PathBuf> {
        anyhow::ensure!(
            self.valid(),
            "Bitte die ungültige Tastenkombination korrigieren."
        );
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("drafts");
        std::fs::create_dir_all(&dir)?;
        let path = dir.join(format!("m{}.toml", self.mode + 1));
        std::fs::write(&path, self.profile().to_toml()?)?;
        self.dirty[self.mode] = false;
        Ok(path)
    }
}
fn friendly(id: &str) -> String {
    match id {
        "Btn1" => "Daumentaste 1",
        "Btn2" => "Daumentaste 2",
        "Stick" => "Joystick-Klick",
        "Up" => "Joystick oben",
        "Down" => "Joystick unten",
        "Left" => "Joystick links",
        "Right" => "Joystick rechts",
        other => other,
    }
    .into()
}
fn refresh(ui: &MainWindow, ed: &Editor, fields: bool) {
    ui.set_mode(ed.mode as i32);
    ui.set_profile_name(ed.name().into());
    ui.set_selected_id(ed.selected.clone().into());
    ui.set_selected_name(friendly(&ed.selected).into());
    ui.set_dirty(ed.dirty[ed.mode]);
    ui.set_valid_binding(ed.valid());
    let mut count = 0;
    let items = ed
        .layout
        .iter()
        .filter_map(|l| {
            let target = drafts::target(&l.id)?;
            let binding = drafts::binding(ed.profile(), target);
            if !binding.is_empty() {
                count += 1;
            }
            Some(KeyItem {
                id: l.id.clone().into(),
                name: friendly(&l.id).into(),
                label: drafts::label(ed.profile(), target).into(),
                binding: binding.into(),
                x: l.x,
                y: l.y,
                w: l.w,
                h: l.h,
                lx: l.lx,
                ly: l.ly,
                lw: l.lw,
            })
        })
        .collect::<Vec<_>>();
    ui.set_keys(ModelRc::new(VecModel::from(items)));
    ui.set_binding_count(count);
    if fields {
        ui.set_action_name(drafts::label(ed.profile(), ed.selection()).into());
        ui.set_binding(drafts::binding(ed.profile(), ed.selection()).into());
        ui.set_repeat(drafts::repeated(ed.profile(), ed.selection()));
    }
}
fn device_image(rgb: [u8; 3]) -> anyhow::Result<slint::Image> {
    let image = artwork::load_colored(rgb)?;
    Ok(slint::Image::from_rgba8(
        SharedPixelBuffer::<Rgba8Pixel>::clone_from_slice(
            image.as_raw(),
            image.width(),
            image.height(),
        ),
    ))
}
fn set_color(ui: &MainWindow, hex: &str, brightness: f32) {
    let Some(c) = led::Color::from_hex(hex.trim()) else {
        ui.set_status("Bitte eine Farbe im Format #RRGGBB eingeben.".into());
        return;
    };
    let intensity = (brightness / 100.).clamp(0., 1.);
    match device_image([c.0, c.1, c.2].map(|v| (v as f32 * intensity).round() as u8)) {
        Ok(image) => {
            ui.set_device_image(image);
            ui.set_backlight(slint::Color::from_rgb_u8(c.0, c.1, c.2));
            ui.set_color_hex(c.to_hex().into());
            ui.set_brightness(brightness.clamp(0., 100.));
        }
        Err(e) => ui.set_status(format!("Gerätebild: {e}").into()),
    }
}
fn usb_present() -> bool {
    rusb::devices()
        .map(|list| {
            list.iter().any(|d| {
                d.device_descriptor()
                    .is_ok_and(|d| d.vendor_id() == 0x046d && d.product_id() == 0xc21c)
            })
        })
        .unwrap_or(false)
}
fn main() -> anyhow::Result<()> {
    i18n::init();
    std::env::set_var("SLINT_BACKEND", "winit-software");
    let source = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .join("config.toml");
    let profiles = Arc::new(RwLock::new(ProfileSet::load(&source)?));
    let editor = Rc::new(RefCell::new(Editor::load(&source)?));
    let ui = MainWindow::new()?;
    appearance::apply(&ui);
    refresh(&ui, &editor.borrow(), true);
    let lighting = profiles
        .read()
        .map_err(|_| anyhow::anyhow!("Profilzugriff"))?
        .backlight_config();
    set_color(
        &ui,
        &lighting.default_color.to_hex(),
        lighting.brightness * 100.,
    );
    ui.set_connected(usb_present());
    {
        let weak = ui.as_weak();
        let ed = editor.clone();
        ui.on_select_key(move |id| {
            if let Some(ui) = weak.upgrade() {
                let mut ed = ed.borrow_mut();
                if drafts::target(&id).is_some() {
                    ed.selected = id.to_string();
                    refresh(&ui, &ed, true);
                }
            }
        });
    }
    {
        let weak = ui.as_weak();
        let ed = editor.clone();
        let config = profiles.clone();
        ui.on_select_mode(move |mode| {
            if !(0..3).contains(&mode) {
                return;
            }
            if let Some(ui) = weak.upgrade() {
                let mut ed = ed.borrow_mut();
                ed.mode = mode as usize;
                if let Ok(mut set) = config.write() {
                    set.set_active(MODES[ed.mode]);
                }
                refresh(&ui, &ed, true);
            }
        });
    }
    {
        let weak = ui.as_weak();
        let ed = editor.clone();
        ui.on_edit_label(move |value| {
            if let Some(ui) = weak.upgrade() {
                let mut ed = ed.borrow_mut();
                ed.edit(None, Some(value.to_string()), None);
                refresh(&ui, &ed, false);
            }
        });
    }
    {
        let weak = ui.as_weak();
        let ed = editor.clone();
        ui.on_edit_binding(move |value| {
            if let Some(ui) = weak.upgrade() {
                let mut ed = ed.borrow_mut();
                ed.edit(Some(value.to_string()), None, None);
                refresh(&ui, &ed, false);
            }
        });
    }
    {
        let weak = ui.as_weak();
        let ed = editor.clone();
        ui.on_edit_repeat(move |value| {
            if let Some(ui) = weak.upgrade() {
                let mut ed = ed.borrow_mut();
                ed.edit(None, None, Some(value));
                refresh(&ui, &ed, false);
            }
        });
    }
    {
        let weak = ui.as_weak();
        let ed = editor.clone();
        ui.on_clear_binding(move || {
            if let Some(ui) = weak.upgrade() {
                let mut ed = ed.borrow_mut();
                ed.edit(Some(String::new()), Some(String::new()), Some(false));
                refresh(&ui, &ed, true);
            }
        });
    }
    {
        let weak = ui.as_weak();
        let ed = editor.clone();
        ui.on_reset_draft(move || {
            if let Some(ui) = weak.upgrade() {
                let mut ed = ed.borrow_mut();
                let m = ed.mode;
                ed.drafts[m] = ed.originals[m].clone();
                ed.dirty[m] = false;
                refresh(&ui, &ed, true);
                ui.set_status("Belegungssatz auf den geladenen Stand zurückgesetzt.".into());
            }
        });
    }
    {
        let weak = ui.as_weak();
        let ed = editor.clone();
        ui.on_save_draft(move || {
            if let Some(ui) = weak.upgrade() {
                let mut ed = ed.borrow_mut();
                let result = ed.save();
                refresh(&ui, &ed, false);
                ui.set_status(match result {
                    Ok(p) => format!("Entwurf gespeichert: {}", p.display()).into(),
                    Err(e) => e.to_string().into(),
                });
            }
        });
    }
    {
        let weak = ui.as_weak();
        let ed = editor.clone();
        ui.on_reload(move || {
            if let Some(ui) = weak.upgrade() {
                let source = ed.borrow().source.clone();
                match Editor::load(&source) {
                    Ok(loaded) => {
                        *ed.borrow_mut() = loaded;
                        refresh(&ui, &ed.borrow(), true);
                        ui.set_status("Vorhandene Belegungen neu geladen.".into());
                    }
                    Err(e) => ui.set_status(format!("Laden fehlgeschlagen: {e}").into()),
                }
            }
        });
    }
    {
        let weak = ui.as_weak();
        ui.on_change_color(move |hex, brightness| {
            if let Some(ui) = weak.upgrade() {
                set_color(&ui, &hex, brightness);
            }
        });
    }
    let live = Arc::new(Mutex::new(lcd::applets::Live::default()));
    let tracker = Arc::new(Mutex::new(lcd::ActivityTracker::new()));
    lcd::spawn_poller(
        profiles.clone(),
        Arc::new(std::sync::atomic::AtomicBool::new(true)),
        tracker,
        Arc::new(Mutex::new(lcd::Framebuffer::new().pack())),
        live.clone(),
    );
    {
        let cfg = profiles
            .read()
            .map_err(|_| anyhow::anyhow!("Profilzugriff"))?
            .lcd_config();
        ui.set_applet(
            lcd::applets::Applet::ALL
                .iter()
                .position(|&a| a == cfg.applet)
                .unwrap_or(0) as i32,
        );
    }
    {
        let config = profiles.clone();
        let weak = ui.as_weak();
        ui.on_choose_applet(move |index| {
            if let Some(&applet) = lcd::applets::Applet::ALL.get(index as usize) {
                if let Ok(mut set) = config.write() {
                    set.set_lcd_applet(applet);
                }
                if let Some(ui) = weak.upgrade() {
                    ui.set_applet(index);
                }
            }
        });
    }
    {
        let data = live.clone();
        let weak = ui.as_weak();
        ui.on_timer_action(move |action| {
            if let (Some(ui), Ok(mut live)) = (weak.upgrade(), data.lock()) {
                let now = live.now();
                let countdown = ui.get_applet() == 3;
                let done = countdown && live.remaining(now).is_zero();
                let timer = if countdown {
                    &mut live.countdown
                } else {
                    &mut live.stopwatch
                };
                if action == 1 {
                    timer.reset();
                } else if timer.running() {
                    timer.pause(now);
                } else {
                    if done {
                        timer.reset();
                    }
                    timer.start(now);
                }
            }
        });
    }
    let ticker = slint::Timer::default();
    {
        let weak = ui.as_weak();
        let data = live.clone();
        let mut ticks = 0u32;
        ticker.start(
            slint::TimerMode::Repeated,
            std::time::Duration::from_millis(200),
            move || {
                let Some(ui) = weak.upgrade() else { return };
                if let Ok(live) = data.lock() {
                    let mut pixels = vec![0u8; lcd::LCD_W * lcd::LCD_H * 4];
                    for y in 0..lcd::LCD_H {
                        for x in 0..lcd::LCD_W {
                            let rgba = if live.frame.get(x, y) {
                                [151, 225, 164, 255]
                            } else {
                                [12, 21, 16, 255]
                            };
                            let i = (y * lcd::LCD_W + x) * 4;
                            pixels[i..i + 4].copy_from_slice(&rgba);
                        }
                    }
                    ui.set_lcd_image(slint::Image::from_rgba8(
                        SharedPixelBuffer::<Rgba8Pixel>::clone_from_slice(&pixels, 160, 43),
                    ));
                    let detail = match ui.get_applet() {
                        1 => format!("{}  ·  {}", live.clock.time, live.clock.date),
                        2 => format!(
                            "CPU: {:.0} %   ·   RAM: {:.1} / {:.1} GB",
                            live.system.cpu.unwrap_or_default(),
                            live.system
                                .ram
                                .map(|(u, _)| u as f64 / 1073741824.)
                                .unwrap_or_default(),
                            live.system
                                .ram
                                .map(|(_, t)| t as f64 / 1073741824.)
                                .unwrap_or_default()
                        ),
                        3 => format!(
                            "Countdown · {} verbleibend",
                            lcd::applets::duration_text(
                                live.remaining(live.now()).as_secs_f64().ceil() as u64
                            )
                        ),
                        4 => format!(
                            "Stoppuhr · {}",
                            lcd::applets::duration_text(
                                live.stopwatch.elapsed(live.now()).as_secs()
                            )
                        ),
                        5 => format!(
                            "{}  {}  {}",
                            live.media.title, live.media.artist, live.media.status
                        ),
                        6 => if live.temperatures.readings.is_empty() {
                            live.temperatures.status.clone()
                        } else {
                            live.temperatures.readings.iter()
                                .map(|reading| format!("{}: {:.1} °C", reading.short_label(), reading.celsius))
                                .collect::<Vec<_>>().join(" · ")
                        },
                        _ => "Aktiver Belegungssatz und Profilname".into(),
                    };
                    ui.set_applet_detail(detail.into());
                }
                ticks += 1;
                if ticks % 10 == 0 {
                    appearance::apply(&ui);
                    ui.set_connected(usb_present());
                }
            },
        );
    }
    // Renderer-owned snapshot for visual QA, without capturing other windows.
    let args = std::env::args().collect::<Vec<_>>();
    if let Some(index) = args.iter().position(|a| a == "--gallery") {
        if let Some(dir) = args.get(index + 1) {
            let dir = PathBuf::from(dir);
            std::fs::create_dir_all(&dir)?;
            for page in 0..5 {
                let weak = ui.as_weak();
                let dir = dir.clone();
                slint::Timer::single_shot(
                    std::time::Duration::from_millis(1800 + page * 800),
                    move || {
                        if let Some(ui) = weak.upgrade() {
                            ui.set_page(page as i32);
                            let weak = ui.as_weak();
                            slint::Timer::single_shot(
                                std::time::Duration::from_millis(350),
                                move || {
                                    if let Some(ui) = weak.upgrade() {
                                        if let Ok(buffer) = ui.window().take_snapshot() {
                                            let _ = image::save_buffer(
                                                dir.join(format!("page-{page}.png")),
                                                buffer.as_bytes(),
                                                buffer.width(),
                                                buffer.height(),
                                                image::ColorType::Rgba8,
                                            );
                                        }
                                        if page == 4 {
                                            ui.set_page(0);
                                        }
                                    }
                                },
                            );
                        }
                    },
                );
            }
        }
    }
    if let Some(index) = args.iter().position(|a| a == "--snapshot") {
        if let Some(path) = args.get(index + 1) {
            let path = PathBuf::from(path);
            let weak = ui.as_weak();
            slint::Timer::single_shot(std::time::Duration::from_secs(2), move || {
                if let Some(ui) = weak.upgrade() {
                    match ui.window().take_snapshot() {
                        Ok(buffer) => {
                            let _ = image::save_buffer(
                                path,
                                buffer.as_bytes(),
                                buffer.width(),
                                buffer.height(),
                                image::ColorType::Rgba8,
                            );
                        }
                        Err(e) => eprintln!("Snapshot: {e}"),
                    }
                }
            });
        }
    }
    ui.show()?;
    ui.window().set_size(slint::LogicalSize::new(1320., 870.));
    appearance::apply(&ui);
    ui.run()?;
    Ok(())
}
