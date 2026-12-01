use std::collections::HashMap;
use std::sync::{Arc, Mutex, RwLock};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};
use anyhow::Result;
use eframe::egui;
use crate::config::{actions::Binding, JoystickDir, ProfileSet, ProfileSource};
use crate::device_state::{Connection, DeviceState};
use crate::dispatcher::Dispatcher;

use crate::protocol::{G13Event, G13Key, MKey};
mod device;
mod artwork;
mod theme;
mod readout;
mod color_wheel;
mod lighting;
mod navigation;
mod design;
mod capture;
mod applets;
mod action_editor;
mod geometry;
mod schematic;

#[cfg(windows)]
fn find_main_window() -> isize {
    use windows_sys::Win32::UI::WindowsAndMessaging::{FindWindowW, GetWindowThreadProcessId};
    use windows_sys::Win32::System::Threading::GetCurrentProcessId;
    let title: Vec<u16> = "G13 Monitor\0".encode_utf16().collect();
    let hwnd = unsafe { FindWindowW(std::ptr::null(), title.as_ptr()) };
    if hwnd.is_null() { return 0; }
    // Scope to our own process: an unrelated window titled "G13 Monitor" must
    // not receive our ShowWindow/WM_CLOSE.
    let mut pid: u32 = 0;
    unsafe { GetWindowThreadProcessId(hwnd, &mut pid); }
    if pid == unsafe { GetCurrentProcessId() } { hwnd as isize } else { 0 }
}

#[cfg(windows)]
fn show_main_window() {
    use windows_sys::Win32::UI::WindowsAndMessaging::{SetForegroundWindow, ShowWindow, SW_SHOW};
    let hwnd = find_main_window();
    if hwnd != 0 {
        unsafe {
            ShowWindow(hwnd as _, SW_SHOW);
            SetForegroundWindow(hwnd as _);
        }
    }
}

#[cfg(windows)]
fn hide_main_window() {
    use windows_sys::Win32::UI::WindowsAndMessaging::{ShowWindow, SW_HIDE};
    let hwnd = find_main_window();
    if hwnd != 0 {
        unsafe { ShowWindow(hwnd as _, SW_HIDE); }
    }
}

#[cfg(windows)]
fn toggle_main_window() {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        IsWindowVisible, SetForegroundWindow, ShowWindow, SW_HIDE, SW_SHOW,
    };
    let hwnd = find_main_window();
    if hwnd != 0 {
        unsafe {
            if IsWindowVisible(hwnd as _) != 0 {
                ShowWindow(hwnd as _, SW_HIDE);
            } else {
                ShowWindow(hwnd as _, SW_SHOW);
                SetForegroundWindow(hwnd as _);
            }
        }
    }
}

pub fn run(config: Arc<RwLock<ProfileSet>>, config_path: std::path::PathBuf, start_minimized: bool) -> Result<()> {
    let state = Arc::new(Mutex::new(DeviceState::new()));
    let start_active = config.read().unwrap().start_active();
    let dry_run = Arc::new(AtomicBool::new(!start_active));

    // Device-centred editor with room for physical layout and selected-key details.
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1320.0, 900.0])
            .with_min_inner_size([1100.0, 760.0])
            .with_resizable(true)
            .with_visible(cfg!(target_os = "linux") || !start_minimized)
            .with_icon(std::sync::Arc::new({
                let (rgba, width, height) = crate::icon::render_g13_rgba(4, [230, 230, 230, 255], [24, 24, 24, 255]);
                egui::IconData { rgba, width, height }
            })),
        ..Default::default()
    };

    eframe::run_native(
        "G13 Monitor",
        options,
        Box::new(move |cc| Ok(Box::new(MonitorApp::new(cc, config, config_path, state, dry_run, start_minimized)))),
    )
    .map_err(|e| anyhow::anyhow!("eframe error: {e}"))?;
    Ok(())
}

/// Which section of the window is shown. Monitor is live today; the rest are
/// UI-vision placeholders being prototyped.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tab {
    Readout,
    Monitor,
    Profiles,
    Bindings,
    Catalog,
    Lcd,
    Lighting,
    Settings,
    Help,
}

#[derive(Clone)]
enum PromptKind { New, Duplicate { src: String }, Rename { filename: String } }

#[derive(Clone)]
struct NamePrompt {
    kind: PromptKind,
    buffer: String,
}

/// Deferred library-list action, collected inside egui closures and applied
/// after the ScrollArea returns (see `render_profiles`).
enum Action {
    Assign(String),
    LinkGame(String),
    BeginDelete(String),
    Prompt(NamePrompt),
}

const TABS: [(Tab, &str); 9] = [
    (Tab::Readout, "G13 auslesen"),
    (Tab::Monitor, "Tastentest"),
    (Tab::Profiles, "Spielprofile"),
    (Tab::Bindings, "Tastenbelegung"),
    (Tab::Catalog, "Profilkatalog"),
    (Tab::Lcd, "Display"),
    (Tab::Lighting, "Beleuchtung"),
    (Tab::Settings, "Einstellungen"),
    (Tab::Help, "Hilfe"),
];

#[derive(Default, Clone, PartialEq)]
struct BindingDraft {
    binding_edits: HashMap<G13Key, Binding>,
    label_edits: HashMap<G13Key, String>,
    joy_binding_edits: [Binding; 4],
    joy_label_edits: [String; 4],
}

pub struct MonitorApp {
    profiles: Arc<RwLock<ProfileSet>>,
    state: Arc<Mutex<DeviceState>>,
    dry_run: Arc<AtomicBool>,
    /// Set by the tray "Quit" handler so the close interception in `update()`
    /// allows the close instead of hiding to the tray.
    quit: Arc<AtomicBool>,
    /// True while the window is shown. The tray/activation handlers run on the
    /// message-loop thread (even while hidden), so they own the visibility truth
    /// via this atomic; `update()` reads/refreshes it.
    window_visible: Arc<AtomicBool>,
    tab: Tab,
    selection: geometry::Selection,
    device_view: device::DeviceView,
    system_theme: theme::SystemTheme,
    readout_view: readout::ReadoutView,
    lighting_view: lighting::LightingView,
    navigation: navigation::Navigation,
    bindings_list: bool,
    draft: BindingDraft,
    original: BindingDraft,
    pending_drafts: HashMap<std::path::PathBuf, BindingDraft>,
    draft_path: Option<std::path::PathBuf>,
    edits_for: Option<String>,
    save_status: Option<String>,
    import_status: Option<(String, std::path::PathBuf)>,
    #[cfg(windows)]
    tray: Option<crate::tray::TrayHandle>,
    last_persisted_active: bool,
    #[cfg(windows)]
    last_icon: Option<crate::tray::IconState>,
    config_path: std::path::PathBuf,
    working_directory_edit: String,
    saved_working_directory: std::path::PathBuf,
    working_directory_status: Option<(bool, String)>,
    name_prompt: Option<NamePrompt>,
    pending_delete: Option<String>,
    profiles_status: Option<String>,
    catalog_state: std::sync::Arc<std::sync::Mutex<crate::catalog::CatalogState>>,
    catalog_status: std::sync::Arc<std::sync::Mutex<Option<String>>>,
    pending_revert: Option<(std::path::PathBuf, String)>,
    tracker: Arc<Mutex<crate::lcd::ActivityTracker>>,
    lcd_live: Arc<Mutex<crate::lcd::applets::Live>>,
    lcd_save_error: Option<String>,
    ui_capture: capture::Capture,
    consumer: Option<std::thread::JoinHandle<()>>,
}

impl MonitorApp {
    fn new(
        cc: &eframe::CreationContext<'_>,
        profiles: Arc<RwLock<ProfileSet>>,
        config_path: std::path::PathBuf,
        state: Arc<Mutex<DeviceState>>,
        dry_run: Arc<AtomicBool>,
        start_minimized: bool,
    ) -> Self {
        cc.egui_ctx.set_theme(egui::ThemePreference::System);
        design::setup(&cc.egui_ctx);
        let last_persisted_active = !dry_run.load(Ordering::Relaxed);
        let quit = Arc::new(AtomicBool::new(false));
        let window_visible = Arc::new(AtomicBool::new(!start_minimized));
        #[cfg_attr(not(windows), allow(unused_mut))]
        let mut app = Self {
            profiles,
            state,
            dry_run,
            quit,
            window_visible,
            tab: if std::env::args().any(|a| a == "--lighting") { Tab::Lighting }
                 else if std::env::args().any(|a| a == "--readout") { Tab::Readout }
                 else if std::env::args().any(|a| a == "--display") { Tab::Lcd }
                 else if std::env::args().any(|a| a == "--settings") { Tab::Settings } else { Tab::Bindings },
            selection: geometry::Selection::Key(G13Key::G1),
            device_view: device::DeviceView::default(),
            system_theme: theme::SystemTheme::default(),
            readout_view: readout::ReadoutView::default(),
            lighting_view: lighting::LightingView::default(),
            navigation: navigation::Navigation::default(),
            bindings_list: false,
            draft: BindingDraft::default(),
            original: BindingDraft::default(),
            pending_drafts: HashMap::new(),
            draft_path: None,
            edits_for: None,
            save_status: None,
            import_status: None,
            #[cfg(windows)]
            tray: None,
            last_persisted_active,
            #[cfg(windows)]
            last_icon: None,
            working_directory_edit: config_path.parent().unwrap_or(std::path::Path::new(""))
                .to_string_lossy().into_owned(),
            saved_working_directory: config_path.parent().unwrap_or(std::path::Path::new("")).to_path_buf(),
            working_directory_status: None,
            config_path,
            name_prompt: None,
            pending_delete: None,
            profiles_status: None,
            catalog_state: std::sync::Arc::new(std::sync::Mutex::new(crate::catalog::CatalogState::Idle)),
            catalog_status: std::sync::Arc::new(std::sync::Mutex::new(None)),
            pending_revert: None,
            tracker: Arc::new(Mutex::new(crate::lcd::ActivityTracker::new())),
            lcd_live: Arc::new(Mutex::new(crate::lcd::applets::Live::default())),
            lcd_save_error: None,
            ui_capture: capture::Capture::default(),
            consumer: None,
        };

        // Windows: build the tray from the current state and start the
        // activation waiter. A tray-build failure logs and falls back to a
        // plain window (tray = None).
        //
        // Tray and activation events are handled by global event handlers /
        // a bridge thread rather than polled in `update()`: eframe's `update()`
        // does not run while the window is hidden (no repaints), but the tray
        // handlers run on the message-loop thread whenever a tray message
        // arrives — so they work even while hidden. They act on the window
        // directly through the egui `Context` (Clone + Send + Sync).
        #[cfg(windows)]
        {
            let active = !app.dry_run.load(Ordering::Relaxed);
            let st = crate::tray::icon_state(false, active); // not connected yet at startup
            let tray = crate::tray::TrayHandle::new(st, active, crate::autostart::is_enabled())
                .map_err(|e| log::warn!("tray unavailable: {e:#}"))
                .ok();

            if let Some(tray) = &tray {
                let ctx = cc.egui_ctx.clone();
                let ids = tray.ids();
                let (show_id, active_id, autostart_id, quit_id) =
                    (ids.show.clone(), ids.active.clone(), ids.autostart.clone(), ids.quit.clone());
                let dry_run = app.dry_run.clone();
                let window_visible = app.window_visible.clone();
                let quit = app.quit.clone();

                // Menu events (right-click menu items). These run on the
                // message-loop thread even while the window is hidden, so they
                // show/hide the OS window directly via Win32 — eframe pauses its
                // viewport-command processing while hidden, so Visible(true)
                // would never be applied.
                tray_icon::menu::MenuEvent::set_event_handler(Some(move |ev: tray_icon::menu::MenuEvent| {
                    if ev.id == show_id {
                        toggle_main_window();
                        use windows_sys::Win32::UI::WindowsAndMessaging::IsWindowVisible;
                        let visible = unsafe { IsWindowVisible(find_main_window() as _) != 0 };
                        window_visible.store(visible, Ordering::Relaxed);
                        ctx.request_repaint();
                    } else if ev.id == active_id {
                        let dry = dry_run.load(Ordering::Relaxed);
                        dry_run.store(!dry, Ordering::Relaxed);
                        ctx.request_repaint();
                    } else if ev.id == autostart_id {
                        if crate::autostart::is_enabled() {
                            if let Err(e) = crate::autostart::disable() {
                                log::warn!("autostart toggle failed: {e:#}");
                            }
                        } else if let Err(e) = crate::autostart::enable() {
                            log::warn!("autostart toggle failed: {e:#}");
                        }
                        ctx.request_repaint();
                    } else if ev.id == quit_id {
                        quit.store(true, std::sync::atomic::Ordering::Relaxed);
                        // Show the window first: eframe's update() (which honors the
                        // quit flag to allow the close) does not run while hidden, so
                        // we must un-hide before posting the close or Quit is ignored.
                        show_main_window();
                        use windows_sys::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_CLOSE};
                        let hwnd = find_main_window();
                        if hwnd != 0 { unsafe { PostMessageW(hwnd as _, WM_CLOSE, 0, 0); } }
                        ctx.request_repaint();
                    }
                }));
            }

            // A second launch signals us to show the window. Bridge the
            // activation channel to the window on its own thread so it works
            // while hidden (update() would not run to drain it).
            let (tx, rx) = std::sync::mpsc::channel();
            crate::single_instance::spawn_activation_waiter(tx);
            let ctx = cc.egui_ctx.clone();
            let window_visible = app.window_visible.clone();
            std::thread::spawn(move || {
                while rx.recv().is_ok() {
                    show_main_window();
                    window_visible.store(true, Ordering::Relaxed);
                    ctx.request_repaint();
                }
            });

            app.tray = tray;
        }

        app.start_consumer(cc.egui_ctx.clone());
        #[cfg(target_os = "linux")]
        {
            crate::single_instance::spawn_activation_listener(cc.egui_ctx.clone());
            if start_minimized {
                cc.egui_ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
            }
        }
        app
    }

    /// Start the USB supervisor + the event consumer. Called ONCE at startup.
    ///
    /// The supervisor thread owns `tx` (kept alive across reconnects) and the
    /// shared state + ctx: it opens the G13, marks Connected, blocks in
    /// `reader.run` until disconnect, marks Disconnected, then retries every 2s.
    /// Because it holds `tx`, the consumer's channel never closes, so a
    /// disconnect/reconnect cycle does not tear down the consumer.
    fn start_consumer(&mut self, ctx: egui::Context) {
        let (tx, rx) = std::sync::mpsc::channel();
        let desired = std::sync::Arc::new(std::sync::Mutex::new(
            self.profiles.read().unwrap().desired_led_state(self.dry_run.load(Ordering::Relaxed))));
        crate::led::spawn_poller(self.profiles.clone(), self.dry_run.clone(), desired.clone());
        let lcd_frame = std::sync::Arc::new(std::sync::Mutex::new(crate::lcd::Framebuffer::new().pack()));
        crate::lcd::spawn_poller(
            self.profiles.clone(),
            self.dry_run.clone(),
            self.tracker.clone(),
            lcd_frame.clone(),
            self.lcd_live.clone(),
        );

        // Supervisor: owns connection state and reconnects automatically.
        {
            let state = self.state.clone();
            let ctx = ctx.clone();
            let desired_sup = desired.clone();
            let lcd_sup = lcd_frame.clone();
            std::thread::spawn(move || loop {
                match crate::usb::UsbReader::open() {
                    Ok(reader) => {
                        { state.lock().unwrap().connection = Connection::Connected; }
                        ctx.request_repaint();
                        let _ = reader.run(tx.clone(), desired_sup.clone(), lcd_sup.clone()); // blocks until disconnect
                        {
                            state.lock().unwrap().connection =
                                Connection::Disconnected(crate::i18n::text("device disconnected").to_string());
                        }
                        ctx.request_repaint();
                    }
                    Err(e) => {
                        { state.lock().unwrap().connection = Connection::Disconnected(format!("{e:#}")); }
                        ctx.request_repaint();
                    }
                }
                std::thread::sleep(std::time::Duration::from_secs(2));
            });
        }

        let injector = crate::injector::platform_injector();
        let dispatcher = Dispatcher::new(self.profiles.clone(), injector);
        let state = self.state.clone();
        let dry_run = self.dry_run.clone();
        let profiles = self.profiles.clone();
        let tracker = self.tracker.clone();
        let quit = self.quit.clone();
        self.consumer = Some(std::thread::spawn(move || consumer_loop(rx, dispatcher, state, dry_run, ctx, profiles, tracker, quit)));
    }
}

impl Drop for MonitorApp {
    fn drop(&mut self) {
        self.quit.store(true, Ordering::Relaxed);
        if let Some(consumer) = self.consumer.take() { let _ = consumer.join(); }
    }
}

/// Drains the event stream: updates DeviceState for display always; injects via
/// the dispatcher only when Active. A short recv timeout lets us notice a
/// Dry-run toggle promptly so an Active->Dry-run switch releases held keys even
/// with no new events. Connection state is owned by the supervisor (which keeps
/// tx alive across reconnects), so the channel does not close on a mere
/// disconnect; the Disconnected arm here is only a safety exit if the supervisor
/// itself dies.
fn consumer_loop(
    rx: Receiver<G13Event>,
    mut dispatcher: Dispatcher,
    state: Arc<Mutex<DeviceState>>,
    dry_run: Arc<AtomicBool>,
    ctx: egui::Context,
    profiles: Arc<RwLock<crate::config::ProfileSet>>,
    tracker: Arc<Mutex<crate::lcd::ActivityTracker>>,
    quit: Arc<AtomicBool>,
) {
    let mut was_active = !dry_run.load(Ordering::Relaxed);
    loop {
        if quit.load(Ordering::Relaxed) { dispatcher.release_held(); return; }
        match rx.recv_timeout(Duration::from_millis(15)) {
            Ok(event) => {
                state.lock().unwrap().apply(&event);
                tracker.lock().unwrap().on_event(&event, &profiles);
                if dispatcher.toggles_active(event) {
                    dry_run.store(!dry_run.load(Ordering::Relaxed), Ordering::Relaxed);
                }
                let active = !dry_run.load(Ordering::Relaxed) && matches!(state.lock().unwrap().connection, Connection::Connected);
                if was_active && !active {
                    dispatcher.release_held();
                }
                if active {
                    if let Err(e) = dispatcher.handle(event) {
                        log::warn!("dispatch error: {e:#}");
                    }
                }
                was_active = active;
                dispatcher.tick(Instant::now());
                ctx.request_repaint();
            }
            Err(RecvTimeoutError::Timeout) => {
                let active = !dry_run.load(Ordering::Relaxed) && matches!(state.lock().unwrap().connection, Connection::Connected);
                if was_active && !active {
                    dispatcher.release_held();
                }
                was_active = active;
                dispatcher.tick(Instant::now());
            }
            // Only reachable if the supervisor thread died; connection state is
            // owned by the supervisor, so just release held keys and exit.
            Err(RecvTimeoutError::Disconnected) => {
                dispatcher.release_held();
                return;
            }
        }
    }
}

/// Fetch the GitHub catalog index on a background thread and store the result.
fn spawn_catalog_refresh(
    state: std::sync::Arc<std::sync::Mutex<crate::catalog::CatalogState>>,
    ctx: egui::Context,
) {
    std::thread::spawn(move || {
        *state.lock().unwrap() = crate::catalog::CatalogState::Loading;
        ctx.request_repaint();
        let next = match crate::catalog::fetch_index() {
            Ok(entries) => crate::catalog::CatalogState::Loaded(entries),
            Err(e) => {
                log::warn!("catalog refresh failed: {e:#}");
                crate::catalog::CatalogState::Failed(crate::i18n::text("couldn't load the catalog").into())
            }
        };
        *state.lock().unwrap() = next;
        ctx.request_repaint();
    });
}

// Physical G13 key arrangement: rows of 7, 7, 5, 3. Each row is centered when
// rendered, so the short rows sit under the wide ones and the whole block is
// centered in the window.
const ROWS: [&[G13Key]; 4] = [
    &[G13Key::G1, G13Key::G2, G13Key::G3, G13Key::G4, G13Key::G5, G13Key::G6, G13Key::G7],
    &[G13Key::G8, G13Key::G9, G13Key::G10, G13Key::G11, G13Key::G12, G13Key::G13, G13Key::G14],
    &[G13Key::G15, G13Key::G16, G13Key::G17, G13Key::G18, G13Key::G19],
    &[G13Key::G20, G13Key::G21, G13Key::G22],
];

/// The three bindable thumb inputs (byte 7): two side buttons + the joystick click.
const THUMB: [G13Key; 3] = [G13Key::Btn1, G13Key::Btn2, G13Key::Stick];
const MODE_KEYS: [G13Key; 4] = [G13Key::M1, G13Key::M2, G13Key::M3, G13Key::MR];

impl eframe::App for MonitorApp {
    #[cfg(target_os = "linux")]
    fn raw_input_hook(&mut self, _ctx: &egui::Context, input: &mut egui::RawInput) {
        crate::injector::capture::feed(input);
    }
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.system_theme.refresh(ctx);
        // If update() is running, the window is (or is becoming) visible.
        // Keep the atomic accurate in case the OS showed us by other means.
        self.window_visible.store(true, Ordering::Relaxed);

        // Close (X) -> hide to tray instead of exiting, unless a tray "Quit"
        // requested the close (then let it through).
        #[cfg(windows)]
        if ctx.input(|i| i.viewport().close_requested()) {
            if self.quit.load(Ordering::Relaxed) {
                // allow the close — do nothing
            } else {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                // Hide via Win32 (not ViewportCommand::Visible) so show and hide
                // use the same mechanism — otherwise eframe's visibility state and
                // the OS window drift out of sync after a Win32 show.
                #[cfg(windows)]
                hide_main_window();
                self.window_visible.store(false, Ordering::Relaxed);
            }
        }
        // Minimize -> hide to tray.
        #[cfg(windows)]
        if ctx.input(|i| i.viewport().minimized == Some(true)) {
            #[cfg(windows)]
            hide_main_window();
            self.window_visible.store(false, Ordering::Relaxed);
        }

        let snapshot = self.state.lock().unwrap().clone();

        #[cfg(target_os = "linux")]
        if let Some(message) = crate::injector::linux::access_error() {
            egui::TopBottomPanel::bottom("linux-input-access").show(ctx, |ui| {
                ui.colored_label(ui.visuals().error_fg_color, message);
            });
        }

        // Persist a mode change (from any surface: header, Settings, tray).
        let active = !self.dry_run.load(Ordering::Relaxed);
        if active != self.last_persisted_active {
            self.last_persisted_active = active;
            if let Err(e) = self.profiles.read().unwrap().persist_start_active(active) {
                log::warn!("could not persist mode: {e:#}");
            }
        }

        // Sync the tray icon + checkmarks.
        #[cfg(windows)]
        if let Some(tray) = &mut self.tray {
            let connected = matches!(snapshot.connection, Connection::Connected);
            let st = crate::tray::icon_state(connected, active);
            if self.last_icon != Some(st) { tray.set_state(st); self.last_icon = Some(st); }
            tray.set_checks(active, crate::autostart::is_enabled());
        }

        egui::TopBottomPanel::top("hd").exact_height(76.)
            .frame(egui::Frame::new().fill(design::surface(ctx)).inner_margin(egui::Margin {left:24,right:24,top:12,bottom:12}))
            .show(ctx, |ui| {
                ui.horizontal_centered(|ui| {
                    let (logo, _) = ui.allocate_exact_size(egui::vec2(44.,44.),egui::Sense::hover());
                    let accent=ui.visuals().selection.bg_fill;
                    ui.painter().rect_filled(logo,12.,accent.gamma_multiply(0.16));
                    ui.painter().text(logo.center(),egui::Align2::CENTER_CENTER,"G13",egui::FontId::proportional(17.),accent);
                    ui.add_space(4.);
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y=2.;
                        ui.heading("G13 Control");
                        design::caption(ui,"Logitech Advanced Gameboard");
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center),|ui| {
                        let mut active=!self.dry_run.load(Ordering::Relaxed);
                        ui.selectable_value(&mut active,true,crate::i18n::text("Aktiv")).on_hover_text(crate::i18n::text("Die G13 führt ihre Tastenbelegungen aus."));
                        ui.selectable_value(&mut active,false,crate::i18n::text("Testmodus")).on_hover_text(crate::i18n::text("Tastendrücke werden angezeigt, aber nicht an andere Programme gesendet."));
                        self.dry_run.store(!active,Ordering::Relaxed);
                        ui.add_space(24.);
                        let (text,color,detail)=match &snapshot.connection {
                            Connection::Connected => (crate::i18n::text("Verbunden"),if ui.visuals().dark_mode {egui::Color32::from_rgb(105,215,147)}else{egui::Color32::from_rgb(0,117,43)},crate::i18n::text("Logitech G13 verbunden")),
                            Connection::Disconnected(why) => (crate::i18n::text("Nicht verbunden"),ui.visuals().weak_text_color(),why.as_str()),
                        };
                        ui.label(egui::RichText::new(text).size(13.).color(color)).on_hover_text(detail);
                        let (dot,_)=ui.allocate_exact_size(egui::vec2(9.,9.),egui::Sense::hover());
                        ui.painter().circle_filled(dot.center(),4.,color);
                    });
                });
            });

        egui::TopBottomPanel::bottom("ft")
            .frame(egui::Frame::new().fill(design::surface(ctx)).inner_margin(egui::Margin {left:24,right:24,top:8,bottom:8}))
            .show(ctx,|ui| {
                let set=self.profiles.read().unwrap();
                ui.horizontal(|ui| {
                    let joy=if set.active_profile().and_then(|p|p.joystick()).is_some(){
                        crate::tr_format!("Joystick aktiv · Totzone {}", "Joystick active · deadzone {}",set.joystick_deadzone())
                    }else{crate::i18n::text("Joystick nicht belegt").into()};
                    design::caption(ui,&joy);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center),|ui| {
                        if !set.games.links.is_empty() || set.games.locked {
                            design::caption(ui, &set.games.status());
                            ctx.request_repaint_after(Duration::from_millis(200));
                        }
                    });
                });
            });

        let previous_tab = self.tab;
        egui::TopBottomPanel::top("nav").exact_height(84.)
            .frame(egui::Frame::new().fill(design::surface(ctx)).inner_margin(egui::Margin {left:24,right:24,top:4,bottom:8}))
            .show(ctx, |ui| {
            self.navigation.show(ui,&mut self.tab);
        });
        if self.tab == Tab::Readout && previous_tab != Tab::Readout {
            self.readout_view.start(ctx);
        }

        egui::CentralPanel::default().frame(egui::Frame::new().fill(design::canvas(ctx)).inner_margin(24)).show(ctx, |ui| {
            match self.tab {
                Tab::Readout => {
                    if let Some(source) = self.readout_view.show(ui) {
                        let result = crate::logitech_import::convert(&source)
                            .and_then(|modes| self.profiles.write().unwrap().install_imported_profiles(modes));
                        match result {
                            Ok(backup) => {
                                self.import_status = Some((crate::tr_format!("{}: {} Belegungen für M1, M2 und M3 übernommen und gespeichert.", "{}: {} bindings for M1, M2 and M3 imported and saved.",
                                    source.name, source.assignments.len()), backup));
                                self.edits_for = None;
                                self.tab = Tab::Bindings;
                                ctx.request_repaint();
                            }
                            Err(error) => self.readout_view.import_failed(crate::tr_format!("Übernahme fehlgeschlagen: {error:#}", "Import failed: {error:#}")),
                        }
                    }
                },
                Tab::Monitor => self.render_monitor(ui, &snapshot),
                Tab::Profiles => { egui::ScrollArea::vertical().id_salt("profiles_page").show(ui, |ui| self.render_profiles(ui)); },
                Tab::Bindings => self.render_bindings(ui),
                Tab::Catalog => self.render_catalog(ui),
                Tab::Lcd => self.render_lcd(ui),
                Tab::Lighting => self.lighting_view.show(ui,&self.profiles),
                Tab::Settings => self.render_settings(ui),
                Tab::Help => self.render_help(ui),
            }
        });
        self.ui_capture.update(ctx);
    }
}

impl MonitorApp {
    /// The live view: physical-layout key grid, with the joystick panel below it.
    fn render_monitor(&self, ui: &mut egui::Ui, snapshot: &DeviceState) {
        let set = self.profiles.read().unwrap();
        let cfg = set.active_profile();

        // Deterministic centering: a cell is exactly 62px wide (48 content + 8
        // inner margin + 6 outer margin) with inter-cell spacing zeroed, so a row
        // is `len * 62`. Center each row inside a fixed block (widest row = 7), and
        // center that block in the available width. Long bindings truncate rather
        // than stretching a cell (full bindings live on the Bindings tab).
        const CELL: f32 = 62.0;
        const BLOCK_W: f32 = 7.0 * CELL;
        let indent = ((ui.available_width() - BLOCK_W) * 0.5).max(0.0);

        ui.horizontal(|ui| {
            ui.add_space(indent);
            ui.vertical(|ui| {
                ui.set_width(BLOCK_W);

                // M-keys indicator row (read-only), pinned above the key grid.
                ui.horizontal(|ui| {
                    ui.label(crate::i18n::text("M-keys:"));
                    let hot = ui.visuals().selection.bg_fill;
                    let dim = ui.visuals().text_color();
                    for (m, label) in [(MKey::M1, "M1"), (MKey::M2, "M2"), (MKey::M3, "M3"), (MKey::MR, "MR")] {
                        let on = snapshot.mkeys.contains(&m);
                        let text = if on { egui::RichText::new(label).color(ui.visuals().selection.stroke.color).background_color(hot) } else { egui::RichText::new(label).color(dim) };
                        ui.label(text);
                    }
                });
                ui.add_space(6.0);

                for row in ROWS {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 0.0;
                        ui.add_space((BLOCK_W - row.len() as f32 * CELL) * 0.5);
                        for &key in row {
                            let pressed = snapshot.pressed.contains(&key);
                            let binding = cfg.and_then(|c| c.get_binding(key)).unwrap_or("—");
                            let fill = if pressed { ui.visuals().selection.bg_fill } else { ui.visuals().extreme_bg_color };
                            let text = if pressed { ui.visuals().selection.stroke.color } else { ui.visuals().text_color() };
                            egui::Frame::new().fill(fill).inner_margin(4.0).outer_margin(3.0).corner_radius(4.0).show(ui, |ui| {
                                ui.visuals_mut().override_text_color = Some(text);
                                ui.set_width(48.0);
                                ui.vertical(|ui| {
                                    ui.label(egui::RichText::new(format!("{key:?}")).strong().color(text));
                                    ui.add(egui::Label::new(egui::RichText::new(binding).small()).truncate());
                                    let label = cfg.and_then(|c| c.label(key)).unwrap_or("");
                                    ui.add(egui::Label::new(egui::RichText::new(label).small().weak()).truncate());
                                });
                            });
                        }
                    });
                }

                ui.add_space(10.0);
                ui.separator();
                ui.add_space(6.0);

                // Thumb cells (left) + joystick (right), centered under the grid.
                ui.horizontal(|ui| {
                    ui.add_space((BLOCK_W - 140.0 - 70.0) * 0.5); // rough centering for thumb col + joystick
                    // Thumb column (left) — same cell frame as the G-key grid.
                    ui.vertical(|ui| {
                        for &key in &[G13Key::Btn1, G13Key::Btn2, G13Key::Stick] {
                            let pressed = snapshot.pressed.contains(&key);
                            let binding = cfg.and_then(|c| c.get_binding(key)).unwrap_or("—");
                            let label = cfg.and_then(|c| c.label(key)).unwrap_or("");
                            let fill = if pressed { ui.visuals().selection.bg_fill } else { ui.visuals().extreme_bg_color };
                            let text = if pressed { ui.visuals().selection.stroke.color } else { ui.visuals().text_color() };
                            egui::Frame::new().fill(fill).inner_margin(4.0).outer_margin(3.0).corner_radius(4.0).show(ui, |ui| {
                                ui.visuals_mut().override_text_color = Some(text);
                                ui.set_width(48.0);
                                ui.vertical(|ui| {
                                    ui.label(egui::RichText::new(format!("{key:?}")).strong().color(text));
                                    ui.add(egui::Label::new(egui::RichText::new(binding).small()).truncate());
                                    ui.add(egui::Label::new(egui::RichText::new(label).small().weak()).truncate());
                                });
                            });
                        }
                    });
                    ui.add_space(10.0);
                    // Joystick panel (right).
                    ui.vertical(|ui| {
                        ui.label("JOYSTICK");
                        let joy = cfg.and_then(|c| c.joystick());
                        let dz = set.joystick_deadzone();
                        let up = joy.and_then(|j| j.up.clone());
                        let down = joy.and_then(|j| j.down.clone());
                        let left = joy.and_then(|j| j.left.clone());
                        let right = joy.and_then(|j| j.right.clone());

                        let size = egui::vec2(140.0, 140.0);
                        let (resp, painter) = ui.allocate_painter(size, egui::Sense::hover());
                        let rect = resp.rect;
                        painter.rect_stroke(rect, 4.0, ui.visuals().widgets.noninteractive.bg_stroke, egui::StrokeKind::Inside);
                        let c = rect.center();
                        let dz_r = rect.width() * (dz as f32 / 255.0);
                        painter.circle_stroke(c, dz_r, ui.visuals().widgets.noninteractive.bg_stroke);
                        let px = rect.left() + rect.width() * (snapshot.joy_x as f32 / 255.0);
                        let py = rect.top() + rect.height() * (snapshot.joy_y as f32 / 255.0);
                        painter.circle_filled(egui::pos2(px, py), 6.0, ui.visuals().selection.bg_fill);

                        let hot = ui.visuals().selection.bg_fill;
                        let dim = ui.visuals().text_color();
                        let unset = theme::disabled_text(ui);
                        let a_left = snapshot.joy_x < 127u8.saturating_sub(dz);
                        let a_right = snapshot.joy_x > 127u8.saturating_add(dz);
                        let a_up = snapshot.joy_y < 127u8.saturating_sub(dz);
                        let a_down = snapshot.joy_y > 127u8.saturating_add(dz);
                        let show = |ui: &mut egui::Ui, arrow: &str, v: &Option<String>, active: bool| {
                            match v {
                                Some(s) => { let label = egui::RichText::new(format!("{arrow}{s}"));
                                    ui.label(if active { label.color(ui.visuals().selection.stroke.color).background_color(hot) } else { label.color(dim) }); }
                                None => { ui.colored_label(unset, crate::tr_format!("{arrow}(nicht belegt)", "{arrow}(unset)")); }
                            }
                        };
                        ui.horizontal(|ui| {
                            show(ui, "↑", &up, a_up);
                            show(ui, "↓", &down, a_down);
                            show(ui, "←", &left, a_left);
                            show(ui, "→", &right, a_right);
                        });
                    });
                });
            });
        });
    }

    // ---- UI-vision placeholders (not wired to real behavior yet) ----

    fn render_profiles(&mut self, ui: &mut egui::Ui) {
        ui.heading(crate::i18n::text("Spielprofile"));
        self.render_game_links(ui);
        ui.separator();
        ui.label(crate::i18n::text("Standardbelegung · M-Platz wählen und eine Belegung aus der Liste zuweisen."));
        ui.add_space(6.0);

        // Snapshot state under a short read lock.
        let (active, slot_names, dir) = {
            let set = self.profiles.read().unwrap();
            let names = [
                set.name(MKey::M1).map(String::from),
                set.name(MKey::M2).map(String::from),
                set.name(MKey::M3).map(String::from),
            ];
            (set.active(), names, set.profiles_dir().to_path_buf())
        };
        let entries = crate::profiles::list(&dir);
        let display_of = |filename: &str| -> String {
            entries.iter().find(|e| e.filename == filename)
                .map(|e| e.display_name.clone())
                .unwrap_or_else(|| filename.trim_end_matches(".toml").to_string())
        };

        // --- Slots ---
        let mkeys = [MKey::M1, MKey::M2, MKey::M3];
        let mut switch_to: Option<MKey> = None;
        // Deferred: (slot index, new color or None for "use default").
        let mut slot_color_change: Option<(usize, Option<crate::led::Color>)> = None;
        let cfg = self.profiles.read().unwrap().backlight_config();
        for (i, m) in mkeys.iter().enumerate() {
            let label = match &slot_names[i] {
                Some(f) => format!("{m:?}  —  {}", display_of(f)),
                None => crate::tr_format!("{m:?}  —  (nicht zugewiesen)", "{m:?}  —  (unassigned)"),
            };
            let mut use_default = cfg.slot_colors[i].is_none();
            let mut rgb = cfg.slot_colors[i]
                .map(|c| [c.0, c.1, c.2])
                .unwrap_or([cfg.default_color.0, cfg.default_color.1, cfg.default_color.2]);
            ui.horizontal(|ui| {
                if ui.add_enabled(self.standard_editable(), egui::SelectableLabel::new(*m == active, label)).clicked() {
                    switch_to = Some(*m);
                }
                if ui.checkbox(&mut use_default, crate::i18n::text("default")).changed() {
                    slot_color_change = Some((i, if use_default {
                        None
                    } else {
                        Some(crate::led::Color(rgb[0], rgb[1], rgb[2]))
                    }));
                }
                ui.add_enabled_ui(!use_default, |ui| {
                    if egui::color_picker::color_edit_button_srgb(ui, &mut rgb).changed() {
                        slot_color_change =
                            Some((i, Some(crate::led::Color(rgb[0], rgb[1], rgb[2]))));
                    }
                });
            });
        }
        if let Some(m) = switch_to {
            self.profiles.write().unwrap().set_active(m);
        }
        if let Some((i, c)) = slot_color_change {
            {
                let mut p = self.profiles.write().unwrap();
                p.set_backlight_slot_color(i, c);
                if c.is_some() { p.set_backlight_per_profile(true); }
            }
            if let Err(e) = self.profiles.read().unwrap().persist_backlight() {
                log::warn!("persist backlight failed: {e:#}");
            }
        }

        ui.add_space(10.0);
        ui.separator();

        // --- Folder bar ---
        ui.horizontal(|ui| {
            ui.label(crate::i18n::text("Folder:"));
            ui.monospace(elide_path(&dir, 48));
        });
        // Deferred folder-bar actions (avoid &mut self inside these closures).
        let mut do_change_folder = false;
        let mut do_open_folder = false;
        let mut do_unassign = false;
        ui.horizontal(|ui| {
            if ui.button(crate::i18n::text("Change folder…")).clicked() {
                do_change_folder = true;
            }
            if ui.button(crate::i18n::text("Open folder")).clicked() {
                do_open_folder = true;
            }
            if ui.button(crate::i18n::text("New profile")).clicked() {
                self.name_prompt = Some(NamePrompt { kind: PromptKind::New, buffer: String::new() });
            }
            if ui.add_enabled(self.standard_editable(), egui::Button::new(crate::i18n::text("Zuordnung aufheben"))).clicked() {
                do_unassign = true;
            }
        });
        if do_change_folder { self.change_folder(&dir); }
        if do_open_folder { open_folder(&dir); }
        if do_unassign { self.unassign_active(); }

        ui.add_space(8.0);

        // --- Library list ---
        // Collect the intended action inside the closures, then apply it AFTER
        // the ScrollArea closure returns (where `self` is freely mutable). This
        // is the generalized deferred-action pattern; the nested egui closures
        // borrow `ui` and would conflict with `&mut self` method calls.
        let active_slot_file = slot_index(active).and_then(|i| slot_names[i].clone());
        let mut action: Option<Action> = None;
        egui::ScrollArea::vertical().max_height(240.0).show(ui, |ui| {
            for e in &entries {
                ui.horizontal(|ui| {
                    let is_active_file = active_slot_file.as_deref() == Some(e.filename.as_str());
                    if ui.add_enabled(self.standard_editable(), egui::SelectableLabel::new(is_active_file, &e.display_name)).clicked() {
                        action = Some(Action::Assign(e.filename.clone()));
                    }
                    match (e.source, e.modified) {
                        (ProfileSource::Github, false) => { ui.weak("GitHub"); }
                        (ProfileSource::Github, true)  => { ui.weak(crate::i18n::text("GitHub · edited")); }
                        (ProfileSource::User, _) => {}
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.small_button(crate::i18n::text("Mit Spiel verknüpfen …")).clicked() {
                            action = Some(Action::LinkGame(e.filename.clone()));
                        }
                        if ui.small_button(crate::i18n::text("Delete")).clicked() {
                            action = Some(Action::BeginDelete(e.filename.clone()));
                        }
                        if ui.small_button(crate::i18n::text("Rename")).clicked() {
                            action = Some(Action::Prompt(NamePrompt {
                                kind: PromptKind::Rename { filename: e.filename.clone() },
                                buffer: e.display_name.clone(),
                            }));
                        }
                        if ui.small_button(crate::i18n::text("Duplicate")).clicked() {
                            action = Some(Action::Prompt(NamePrompt {
                                kind: PromptKind::Duplicate { src: e.filename.clone() },
                                buffer: crate::tr_format!("Kopie von {}", "Copy of {}", e.display_name),
                            }));
                        }
                    });
                });
            }
        });
        match action {
            Some(Action::LinkGame(f)) => self.link_game(f),
            Some(Action::Assign(f)) => self.assign_to_active(&f),
            Some(Action::BeginDelete(f)) => self.try_begin_delete(&f),
            Some(Action::Prompt(p)) => self.name_prompt = Some(p),
            None => {}
        }

        if let Some(s) = &self.profiles_status {
            ui.add_space(6.0);
            ui.weak(s);
        }

        self.render_name_prompt(ui.ctx(), &dir);
        self.render_delete_confirm(ui.ctx(), &dir, &entries);
    }

    fn standard_editable(&self) -> bool {
        let set = self.profiles.read().unwrap();
        !set.games.locked && set.games.current().is_none()
    }

    fn render_game_links(&mut self, ui: &mut egui::Ui) {
        let (links, names, locked, current) = {
            let set = self.profiles.read().unwrap();
            let names: Vec<_> = set.games.links.iter().map(|link| set.games.display_name(link).to_owned()).collect();
            (set.games.links.clone(), names, set.games.locked, set.games.row())
        };
        ui.horizontal(|ui| {
            ui.label(self.profiles.read().unwrap().games.status());
            if ui.button(if locked { crate::i18n::text("Entriegeln") } else { crate::i18n::text("Verriegeln") }).clicked() {
                self.profiles.write().unwrap().games.toggle_lock();
            }
        });
        #[cfg(target_os = "linux")]
        if crate::injector::foreground::wayland() {
            ui.label(crate::i18n::text("Wayland: Profile am G13 auswählen. Automatische Vordergrunderkennung ist unter X11 verfügbar."));
        }
        if links.is_empty() {
            ui.label(crate::i18n::text("Wähle bei einer Belegung unten „Mit Spiel verknüpfen …“ und öffne die Programmdatei des Spiels."));
            return;
        }
        let mut remove = None;
        egui::ScrollArea::vertical().id_salt("game_links").max_height(120.).show(ui, |ui| {
            for (i, game) in links.iter().enumerate() {
                ui.horizontal(|ui| {
                    ui.label(if current == i + 1 { "●" } else { "○" });
                    ui.label(&names[i]).on_hover_text(game.executable.display().to_string());
                    ui.label(&game.profile);
                    if ui.small_button(crate::i18n::text("Verknüpfung lösen")).clicked() { remove = Some(i); }
                });
            }
        });
        if let Some(index) = remove {
            let mut links = links;
            links.remove(index);
            self.save_game_links(&links);
        }
    }

    fn save_game_links(&mut self, links: &[crate::games::GameLink]) {
        let result = crate::games::save_links(&self.config_path, links)
            .and_then(|()| crate::runtime::reload_now(&self.profiles, &self.config_path));
        self.profiles_status = Some(match result {
            Ok(()) => crate::i18n::text("Spielverknüpfungen gespeichert.").into(),
            Err(e) => crate::tr_format!("Speichern fehlgeschlagen: {e:#}", "Save failed: {e:#}"),
        });
    }

    fn link_game(&mut self, filename: String) {
        let dialog = rfd::FileDialog::new().set_title(crate::i18n::text("Programmdatei des Spiels auswählen"));
        #[cfg(windows)]
        let dialog = dialog.add_filter(crate::i18n::text("Spielprogramm"), &["exe"]);
        let Some(path) = dialog.pick_file() else { return };
        let mut links = self.profiles.read().unwrap().games.links.clone();
        match crate::games::link_game(&mut links, path, filename) {
            Ok(()) => self.save_game_links(&links),
            Err(e) => self.profiles_status = Some(crate::tr_format!("Verknüpfen fehlgeschlagen: {e:#}", "Link failed: {e:#}")),
        }
    }

    fn assign_to_active(&mut self, filename: &str) {
        let active = self.profiles.read().unwrap().active();
        let persisted = self.profiles.read().unwrap().persist_slot(active, Some(filename));
        let res = persisted.and_then(|_| crate::runtime::reload_now(&self.profiles, &self.config_path));
        self.profiles_status = Some(match res {
            Ok(()) => crate::tr_format!("{active:?} zugewiesen.", "Assigned to {active:?}."),
            Err(e) => crate::tr_format!("Zuweisen fehlgeschlagen: {e}", "Assign failed: {e}"),
        });
    }

    fn unassign_active(&mut self) {
        let active = self.profiles.read().unwrap().active();
        let cleared = self.profiles.read().unwrap().persist_slot(active, None);
        let res = cleared.and_then(|_| crate::runtime::reload_now(&self.profiles, &self.config_path));
        self.profiles_status = Some(match res {
            Ok(()) => crate::tr_format!("Zuordnung für {active:?} aufgehoben.", "Cleared {active:?}."),
            Err(e) => crate::tr_format!("Aufheben der Zuordnung fehlgeschlagen: {e}", "Unassign failed: {e}"),
        });
    }

    fn change_folder(&mut self, current: &std::path::Path) {
        {
            let picked = rfd::FileDialog::new().set_directory(current).pick_folder();
            let Some(new_dir) = picked else { return };
            let res = (|| -> anyhow::Result<crate::profiles::CopyReport> {
                let report = crate::profiles::copy_into(current, &new_dir)?;
                self.profiles.read().unwrap().persist_profiles_dir(&new_dir)?;
                crate::runtime::reload_now(&self.profiles, &self.config_path)?;
                Ok(report)
            })();
            self.profiles_status = Some(match res {
                Ok(r) => crate::tr_format!("Ordner geändert. {} Profile kopiert, {} übersprungen.", "Folder changed. Copied {} profile(s), skipped {}.", r.copied, r.skipped),
                Err(e) => crate::tr_format!("Ordnerwechsel fehlgeschlagen: {e}", "Change folder failed: {e}"),
            });
        }

    }

    fn try_begin_delete(&mut self, filename: &str) {
        if self.profiles.read().unwrap().games.links.iter().any(|g| g.profile == filename) {
            self.profiles_status = Some(crate::i18n::text("Zum Löschen zuerst die Spielverknüpfung lösen.").into());
            return;
        }
        self.pending_delete = Some(filename.to_string());
    }

    fn render_name_prompt(&mut self, ctx: &egui::Context, dir: &std::path::Path) {
        let Some(mut prompt) = self.name_prompt.take() else { return };
        let mut open = true;
        let mut submit = false;
        egui::Modal::new(egui::Id::new("name_prompt")).show(ctx, |ui| {
            ui.set_width(320.0);
            let title = match &prompt.kind {
                PromptKind::New => crate::i18n::text("New profile"),
                PromptKind::Duplicate { .. } => crate::i18n::text("Duplicate profile"),
                PromptKind::Rename { .. } => crate::i18n::text("Rename profile"),
            };
            ui.heading(title);
            ui.add_space(4.0);
            let resp = ui.text_edit_singleline(&mut prompt.buffer);
            resp.request_focus();
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                let valid = !prompt.buffer.trim().is_empty();
                if ui.add_enabled(valid, egui::Button::new("OK")).clicked() { submit = true; }
                if ui.button(crate::i18n::text("Cancel")).clicked() { open = false; }
            });
        });
        if submit {
            let name = prompt.buffer.trim().to_string();
            let res: anyhow::Result<()> = (|| {
                match &prompt.kind {
                    PromptKind::New => { crate::profiles::create(dir, &name)?; }
                    PromptKind::Duplicate { src } => { crate::profiles::duplicate(dir, src, &name)?; }
                    PromptKind::Rename { filename } => { crate::profiles::rename(dir, filename, &name)?; }
                }
                crate::runtime::reload_now(&self.profiles, &self.config_path)
            })();
            self.profiles_status = Some(match res {
                Ok(()) => crate::i18n::text("Saved.").to_string(),
                Err(e) => crate::tr_format!("Fehlgeschlagen: {e}", "Failed: {e}"),
            });
            // fall through: prompt consumed (not re-stored)
        } else if open {
            self.name_prompt = Some(prompt); // keep showing until OK/Cancel
        }
    }

    fn render_delete_confirm(&mut self, ctx: &egui::Context, dir: &std::path::Path, entries: &[crate::profiles::ProfileEntry]) {
        let Some(filename) = self.pending_delete.clone() else { return };
        let display = entries.iter().find(|e| e.filename == filename)
            .map(|e| e.display_name.clone()).unwrap_or_else(|| filename.clone());
        let mut confirm = false;
        let mut cancel = false;
        egui::Modal::new(egui::Id::new("delete_confirm")).show(ctx, |ui| {
            ui.set_width(320.0);
            ui.heading(crate::i18n::text("Delete profile"));
            ui.label(crate::tr_format!("Profil „{display}“ löschen? Dabei wird die Datei entfernt.", "Delete profile '{display}'? This removes the file."));
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if ui.button(crate::i18n::text("Delete")).clicked() { confirm = true; }
                if ui.button(crate::i18n::text("Cancel")).clicked() { cancel = true; }
            });
        });
        if confirm {
            let res: anyhow::Result<()> = (|| {
                // Re-evaluate the plan against current state, then cascade unassigns.
                let slots_owned = {
                    let set = self.profiles.read().unwrap();
                    [set.name(MKey::M1).map(String::from),
                     set.name(MKey::M2).map(String::from),
                     set.name(MKey::M3).map(String::from)]
                };
                let slots = [slots_owned[0].as_deref(), slots_owned[1].as_deref(), slots_owned[2].as_deref()];
                let plan = crate::profiles::deletion_plan(&filename, slots);
                {
                    let set = self.profiles.read().unwrap();
                    for m in &plan.unassign { set.persist_slot(*m, None)?; }
                }
                crate::profiles::delete(dir, &filename)?;
                crate::runtime::reload_now(&self.profiles, &self.config_path)
            })();
            self.profiles_status = Some(match res {
                Ok(()) => crate::i18n::text("Deleted.").to_string(),
                Err(e) => crate::tr_format!("Löschen fehlgeschlagen: {e}", "Delete failed: {e}"),
            });
            self.pending_delete = None;
        } else if cancel {
            self.pending_delete = None;
        }
    }

    fn render_bindings(&mut self, ui: &mut egui::Ui) {
        if let Some((message, backup)) = &self.import_status {
            ui.label(message).on_hover_text(crate::tr_format!("Bisherige Profilzuordnung gesichert: {}", "Previous profile assignment backed up: {}", backup.display()));
        }
        // An empty active slot has no bindings to edit — show a notice and bail.
        {
            let set = self.profiles.read().unwrap();
            if set.active_profile().is_none() {
                drop(set);
                ui.heading(crate::i18n::text("Bindings"));
                ui.label(crate::i18n::text("No profile in the active slot — assign one on the Profiles tab."));
                return;
            }
        }

        // Which profile are we editing? Reload buffers when it changes.
        let active_name = self.profiles.read().unwrap().active_name().map(String::from);
        if self.edits_for != active_name {
            let set = self.profiles.read().unwrap();
            if set.active_name() != active_name.as_deref() { return; }
            // Populated (checked above), so active_profile() is Some.
            let path = set.active_path();
            if self.edits_for.is_some() && self.draft != self.original {
                if let Some(previous) = self.draft_path.take() {
                    self.pending_drafts.insert(previous, std::mem::take(&mut self.draft));
                }
            }
            if let Some(profile) = set.active_profile() {
                self.draft.binding_edits = ROWS.iter().flat_map(|row|row.iter()).chain(THUMB.iter()).chain(MODE_KEYS.iter())
                    .map(|&key|(key,profile.behavior(key))).collect();
                self.draft.label_edits = self.draft.binding_edits.keys().map(|&key|(key,profile.label(key).unwrap_or_default().to_string())).collect();
                let dirs=[JoystickDir::Up,JoystickDir::Down,JoystickDir::Left,JoystickDir::Right];
                self.draft.joy_binding_edits=dirs.map(|dir|profile.joystick_behavior(dir));
                self.draft.joy_label_edits=dirs.map(|dir|profile.joystick_label(dir).unwrap_or_default().to_string());
            }
            drop(set);
            self.original = self.draft.clone();
            if let Some(draft) = self.pending_drafts.remove(&path) { self.draft = draft; }
            self.draft_path = Some(path);
            self.edits_for = active_name.clone();
            self.save_status = None;
        }

        // Read provenance flags while holding the lock briefly, then drop the lock
        // before any further rendering or mutation.
        let (is_github, is_modified, origin, active_path) = {
            let set = self.profiles.read().unwrap();
            match set.active_profile() {
                Some(profile) => (
                    profile.source() == ProfileSource::Github,
                    profile.modified(),
                    profile.origin().map(String::from),
                    Some(set.active_path()),
                ),
                None => (false, false, None, None),
            }
        };

        let red = ui.visuals().error_fg_color;
        let all_valid = self.draft.binding_edits.values().chain(self.draft.joy_binding_edits.iter()).all(|b| b.validate().is_ok());

        // Pinned action bar — always visible regardless of window height.
        egui::TopBottomPanel::bottom("bindings_actions").show_separator_line(false)
            .frame(egui::Frame::new().fill(design::canvas(ui.ctx())).inner_margin(egui::Margin {left:0,right:0,top:12,bottom:0}))
            .show_inside(ui, |ui| {
            ui.add_space(4.0);
            if !all_valid {
                ui.colored_label(red, crate::i18n::text("Bitte die ungültigen Tastenkombinationen vor dem Speichern korrigieren."));
            }
            if is_github && is_modified {
                if let (Some(origin), Some(path)) = (origin.clone(), active_path.clone()) {
                    if ui.button(crate::i18n::text("Revert to GitHub version")).clicked() {
                        self.pending_revert = Some((path, origin));
                    }
                }
            }
            ui.horizontal(|ui| {
                if ui.add_enabled(all_valid, design::primary(ui,crate::i18n::text("Belegung speichern"))).clicked() {
                    let mut set=self.profiles.write().unwrap();
                    let result=(|| -> Result<()> {
                        anyhow::ensure!(set.active_name() == self.edits_for.as_deref(), crate::i18n::text("Das aktive Profil hat gewechselt. Bitte die Auswahl prüfen."));
                        let mut profile=set.active_profile().cloned().ok_or_else(||anyhow::anyhow!(crate::i18n::text("Kein aktives Profil")))?;
                        let dirs=[JoystickDir::Up,JoystickDir::Down,JoystickDir::Left,JoystickDir::Right];
                        profile.set_behaviors(self.draft.binding_edits.clone(),dirs.into_iter().zip(self.draft.joy_binding_edits.clone()).collect())?;
                        profile.set_labels(self.draft.label_edits.clone());
                        profile.set_joystick_labels(dirs.into_iter().zip(self.draft.joy_label_edits.clone()).collect());
                        set.save_editor_profile(profile)
                    })();
                    match result {
                        Ok(()) => { self.original = self.draft.clone(); self.save_status = Some(crate::i18n::text("Belegung gespeichert").into()); }
                        Err(e) => {
                            log::warn!("save failed: {e:#}");
                            self.save_status = Some(crate::tr_format!("Speichern fehlgeschlagen: {e:#}", "save failed: {e:#}"));
                        }
                    }
                }
                if ui.button(crate::i18n::text("Änderungen verwerfen")).clicked() {
                    self.edits_for = None; // forces a reload from the profile next frame
                }
                if let Some(s) = &self.save_status {
                    ui.label(s);
                }
            });
            if let Some(s) = self.catalog_status.lock().unwrap().clone() {
                ui.weak(s);
            }
            ui.add_space(4.0);
        });

        // The view selector controls presentation; profile selection stays on Profiles.
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y=4.;
                ui.heading(crate::i18n::text("Deine Tasten. Dein Ablauf."));
                design::caption(ui,crate::i18n::text("Wähle eine Taste auf der G13 und bearbeite ihre Funktion."));
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center),|ui| {
                ui.selectable_value(&mut self.bindings_list,true,crate::i18n::text("Liste"));
                ui.selectable_value(&mut self.bindings_list,false,crate::i18n::text("Geräteansicht"));
            });
        });
        if is_github && is_modified {
            design::caption(ui,crate::i18n::text("Dieses Profil enthält eigene Änderungen an einer GitHub-Vorlage."));
        }
        ui.add_space(8.);
        ui.ctx().request_repaint_after(Duration::from_millis(150));
        let (display_name, (r, g, b)) = {
            let profiles = self.profiles.read().unwrap();
            let name = profiles.active_profile()
                .and_then(|profile| profile.meta_name())
                .map(str::to_owned)
                .or_else(|| active_name.clone())
                .unwrap_or_else(|| crate::i18n::text("Kein Profil geladen").into());
            (name, profiles.desired_led_state(false).rgb)
        };
        ui.horizontal(|ui| {
            let (rect, _) = ui.allocate_exact_size(egui::vec2(18., 14.), egui::Sense::hover());
            ui.painter().rect_filled(rect, 3., egui::Color32::from_rgb(r, g, b));
            ui.painter().rect_stroke(
                rect, 3., ui.visuals().widgets.inactive.bg_stroke, egui::StrokeKind::Inside,
            );
            ui.label(crate::tr_format!("Tastenbeleuchtung · {}", "Key lighting · {}", crate::led::Color(r, g, b).to_hex()));
        });
        if !self.bindings_list {
            self.render_device_editor(ui, &display_name, [r, g, b]);
        } else {
            ui.weak(crate::i18n::text("Öffne eine Taste, um Einzelaktion, Makro und Doppelklick zu bearbeiten."));
            egui::ScrollArea::vertical().auto_shrink([false,false]).show(ui,|ui| {
                for &key in MODE_KEYS.iter().chain(ROWS.iter().flat_map(|row|row.iter())).chain(THUMB.iter()) {
                    action_editor::row(ui,&format!("{key:?}"),self.draft.binding_edits.entry(key).or_default(),self.draft.label_edits.entry(key).or_default());
                }
                ui.separator();ui.label("Joystick");
                for (i,name) in [crate::i18n::text("Oben"),crate::i18n::text("Unten"),crate::i18n::text("Links"),crate::i18n::text("Rechts")].into_iter().enumerate() {
                    action_editor::row(ui,name,&mut self.draft.joy_binding_edits[i],&mut self.draft.joy_label_edits[i]);
                }
            });
        }

        if let Some((path, origin)) = self.pending_revert.clone() {
            let mut go = false;
            let mut cancel = false;
            egui::Modal::new(egui::Id::new("revert_confirm")).show(ui.ctx(), |ui| {
                ui.set_width(320.0);
                ui.heading(crate::i18n::text("Revert to GitHub version"));
                ui.label(crate::i18n::text("Discard your changes and restore the downloaded version?"));
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    if ui.button(crate::i18n::text("Revert")).clicked() { go = true; }
                    if ui.button(crate::i18n::text("Cancel")).clicked() { cancel = true; }
                });
            });
            if go {
                let profiles = self.profiles.clone();
                let config_path = self.config_path.clone();
                let status = self.catalog_status.clone();
                let ctx = ui.ctx().clone();
                *status.lock().unwrap() = Some(crate::i18n::text("Reverting…").to_string());
                std::thread::spawn(move || {
                    let msg = match crate::catalog::revert(&path, &origin)
                        .and_then(|_| crate::runtime::reload_now(&profiles, &config_path)) {
                        Ok(()) => crate::i18n::text("Reverted to the GitHub version.").to_string(),
                        Err(e) => { log::warn!("revert failed: {e:#}"); crate::tr_format!("Wiederherstellen fehlgeschlagen: {e}", "Revert failed: {e}") }
                    };
                    *status.lock().unwrap() = Some(msg);
                    ctx.request_repaint();
                });
                self.pending_revert = None;
            } else if cancel {
                self.pending_revert = None;
            }
        }
    }

    fn lcd_frame(&self) -> crate::lcd::Framebuffer {
        self.lcd_live.lock().map(|data| data.frame.clone()).unwrap_or_else(|_| crate::lcd::Framebuffer::new())
    }

    fn render_device_editor(&mut self, ui: &mut egui::Ui, profile: &str, rgb: [u8; 3]) {
        use geometry::Selection;
        let fb=self.lcd_frame();
        let size=ui.available_size();
        let right_width=380.;
        let left_width=(size.x-right_width-20.).max(300.);
        let count=self.draft.binding_edits.values().chain(self.draft.joy_binding_edits.iter()).filter(|b|!b.is_empty()).count();
        let captions=self.draft.binding_edits.iter().map(|(k,b)|(*k,action_editor::summary(b))).collect();
        let joy_captions=self.draft.joy_binding_edits.each_ref().map(action_editor::summary);
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing.x=20.;
            ui.horizontal_top(|ui| {
                ui.allocate_ui_with_layout(egui::vec2(left_width,size.y),egui::Layout::top_down(egui::Align::Min),|ui| {
                    design::card(ui).show(ui,|ui| {
                        ui.set_width((left_width-42.).max(1.));
                        ui.set_height((size.y-42.).max(200.));
                        ui.horizontal(|ui| {
                            ui.vertical(|ui| {
                                ui.spacing_mut().item_spacing.y=2.;
                                ui.label(egui::RichText::new(profile).size(14.).strong().color(ui.visuals().text_color()));
                                design::caption(ui,&crate::tr_format!("{count} Belegungen", "{count} bindings"));
                            });
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center),|ui| {
                                egui::ComboBox::from_id_salt("device-zoom").width(145.)
                                    .selected_text(if self.device_view.overview {crate::i18n::text("Gesamte G13")}else{crate::i18n::text("Bearbeitungszoom")})
                                    .show_ui(ui,|ui| {
                                        ui.selectable_value(&mut self.device_view.overview,false,crate::i18n::text("Bearbeitungszoom"));
                                        ui.selectable_value(&mut self.device_view.overview,true,crate::i18n::text("Gesamte G13"));
                                    });
                            });
                        });
                        self.device_view.show(ui,&mut self.selection,&captions,&self.draft.label_edits,
                            &joy_captions,&self.draft.joy_label_edits,profile,&fb,rgb);
                    });
                });
                ui.allocate_ui_with_layout(egui::vec2(right_width,size.y),egui::Layout::top_down(egui::Align::Min),|ui| {
                    design::card(ui).show(ui,|ui| {
                        ui.set_width(right_width-42.);
                        ui.set_height((size.y-42.).max(200.));
                        egui::ScrollArea::vertical().id_salt("device_details").auto_shrink([false,false]).show(ui,|ui| {
                            ui.spacing_mut().item_spacing.y=8.;
                            let (name,badge)=match self.selection {
                                Selection::Key(G13Key::Btn1)=>(crate::i18n::text("Daumentaste 1").into(),"B1".into()),
                                Selection::Key(G13Key::Btn2)=>(crate::i18n::text("Daumentaste 2").into(),"B2".into()),
                                Selection::Key(G13Key::Stick)=>(crate::i18n::text("Joystick-Klick").into(),"JS".into()),
                                Selection::Key(k)=>(format!("{k:?}"),format!("{k:?}")),
                                Selection::Joystick(i)=>(format!("Joystick {}",[crate::i18n::text("oben"),crate::i18n::text("unten"),crate::i18n::text("links"),crate::i18n::text("rechts")][i]),["↑","↓","←","→"][i].into()),
                            };
                            ui.horizontal(|ui| {
                                let (rect,_)=ui.allocate_exact_size(egui::vec2(46.,46.),egui::Sense::hover());
                                let accent=ui.visuals().selection.bg_fill;
                                ui.painter().rect_filled(rect,9.,accent.gamma_multiply(0.14));
                                ui.painter().text(rect.center(),egui::Align2::CENTER_CENTER,badge,egui::FontId::proportional(16.),accent);
                                ui.vertical(|ui| {
                                    ui.spacing_mut().item_spacing.y=3.;
                                    ui.label(egui::RichText::new(&name).size(20.).strong().color(ui.visuals().text_color()));
                                    design::caption(ui,crate::i18n::text("Belegung bearbeiten"));
                                });
                            });
                            ui.separator();
                            match self.selection {
                                Selection::Key(G13Key::M1|G13Key::M2|G13Key::M3)=>{
                                    ui.small(crate::tr_format!("Ohne eigene Belegung: Profil {name} wählen.", "Without a custom binding: select profile {name}."));
                                }
                                Selection::Key(G13Key::MR)=>{ui.small(crate::i18n::text("Ohne eigene Belegung: Aktiv/Testmodus umschalten."));}
                                _=>{}
                            }
                            let (binding,label)=match self.selection {
                                Selection::Key(k)=>(self.draft.binding_edits.entry(k).or_default(),self.draft.label_edits.entry(k).or_default()),
                                Selection::Joystick(i)=>(&mut self.draft.joy_binding_edits[i],&mut self.draft.joy_label_edits[i]),
                            };
                            ui.push_id(name,|ui|action_editor::edit(ui,binding,label));
                            ui.add_space(10.);
                            ui.separator();
                            ui.collapsing(crate::i18n::text("Joystick-Richtungen"),|ui| {
                                for (i,direction) in [crate::i18n::text("Oben"),crate::i18n::text("Unten"),crate::i18n::text("Links"),crate::i18n::text("Rechts")].into_iter().enumerate() {
                                    ui.horizontal(|ui| {
                                        if ui.selectable_label(self.selection==Selection::Joystick(i),direction).clicked(){self.selection=Selection::Joystick(i);}
                                        ui.weak(if joy_captions[i].is_empty(){crate::i18n::text("Nicht belegt")}else{&joy_captions[i]});
                                    });
                                }
                            });
                            ui.collapsing(crate::i18n::text("Verfügbare Tasten"),|ui| {
                                ui.small("a–z, 0–9, f1–f24, enter, esc, space, tab, up, down, left, right, home, end, pageup, pagedown, insert, delete.");
                                ui.small(crate::i18n::text("Kombinationen mit ctrl, shift, alt und win, z. B. ctrl+shift+z."));
                                ui.small("Multimedia: playpause, nexttrack, prevtrack, volup, voldown, mute.");
                            });
                        });
                    });
                });
            });
        });
    }

    fn render_catalog(&mut self, ui: &mut egui::Ui) {
        ui.heading(crate::i18n::text("Catalog"));
        ui.label(crate::i18n::text("Download curated profiles from the g13-driver GitHub repo."));
        ui.add_space(6.0);

        if ui.button(crate::i18n::text("Refresh")).clicked() {
            spawn_catalog_refresh(self.catalog_state.clone(), ui.ctx().clone());
        }
        ui.add_space(8.0);

        // Snapshot state + local origins under short locks.
        let state = self.catalog_state.lock().unwrap().clone();
        let dir = self.profiles.read().unwrap().profiles_dir().to_path_buf();

        match state {
            crate::catalog::CatalogState::Idle =>
                { ui.weak(crate::i18n::text("Refresh to load the profile catalog from GitHub.")); }
            crate::catalog::CatalogState::Loading =>
                { ui.weak(crate::i18n::text("Loading…")); }
            crate::catalog::CatalogState::Failed(msg) =>
                { ui.colored_label(ui.visuals().error_fg_color, msg); }
            crate::catalog::CatalogState::Loaded(entries) => {
                let local_origins: std::collections::HashSet<String> = crate::profiles::list(&dir)
                    .into_iter().filter_map(|e| e.origin).collect();
                let marked = crate::catalog::mark_downloaded(entries, &local_origins);
                let mut to_download: Option<String> = None;
                egui::ScrollArea::vertical().max_height(320.0).show(ui, |ui| {
                    for (entry, downloaded) in &marked {
                        ui.horizontal(|ui| {
                            ui.label(&entry.name);
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if *downloaded {
                                    ui.add_enabled(false, egui::Button::new(crate::i18n::text("Downloaded")));
                                } else if ui.button(crate::i18n::text("Download")).clicked() {
                                    to_download = Some(entry.filename.clone());
                                }
                            });
                        });
                    }
                });
                if let Some(filename) = to_download {
                    self.start_download(&dir, &filename, ui.ctx().clone());
                }
            }
        }

        if let Some(s) = self.catalog_status.lock().unwrap().clone() {
            ui.add_space(6.0);
            ui.weak(s);
        }
    }

    fn start_download(&mut self, dir: &std::path::Path, filename: &str, ctx: egui::Context) {
        let dir = dir.to_path_buf();
        let filename = filename.to_string();
        let profiles = self.profiles.clone();
        let config_path = self.config_path.clone();
        let status = self.catalog_status.clone();
        *status.lock().unwrap() = Some(crate::tr_format!("{filename} wird heruntergeladen …", "Downloading {filename}…"));
        std::thread::spawn(move || {
            let msg = match crate::catalog::download(&dir, &filename)
                .and_then(|local| crate::runtime::reload_now(&profiles, &config_path).map(|_| local)) {
                Ok(local) => crate::tr_format!("{local} heruntergeladen.", "Downloaded {local}."),
                Err(e) => { log::warn!("download failed: {e:#}"); crate::tr_format!("Download fehlgeschlagen: {e}", "Download failed: {e}") }
            };
            *status.lock().unwrap() = Some(msg);
            ctx.request_repaint();
        });
    }

    fn render_lcd(&mut self, ui: &mut egui::Ui) {
        applets::show(ui, &self.profiles, &self.lcd_live, &mut self.lcd_save_error);
    }

    fn render_settings(&mut self, ui: &mut egui::Ui) {
        egui::ScrollArea::vertical().show(ui, |ui| self.render_settings_content(ui));
    }

    fn render_settings_content(&mut self, ui: &mut egui::Ui) {
        ui.heading(crate::i18n::text("Einstellungen"));
        ui.horizontal(|ui| {
            use crate::i18n::{self, Language};
            ui.label(crate::i18n::text("Sprache"));
            let mut selected = i18n::language();
            egui::ComboBox::from_id_salt("ui-language")
                .selected_text(match selected { Language::De => "Deutsch", Language::En => "English" })
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut selected, Language::De, "Deutsch");
                    ui.selectable_value(&mut selected, Language::En, "English");
                });
            if selected != i18n::language() {
                match i18n::save(selected) {
                    Ok(()) => {
                        self.working_directory_status = None;
                        #[cfg(windows)]
                        if let Some(tray) = &mut self.tray { tray.refresh_language(); }
                        ui.ctx().request_repaint();
                    }
                    Err(error) => self.working_directory_status = Some((true,
                        crate::tr_format!("Sprache konnte nicht gespeichert werden: {error:#}", "Could not save language: {error:#}"))),
                }
            }
        });
        ui.weak(crate::i18n::text("Gilt sofort. Profilnamen und Tastenbelegungen bleiben erhalten."));
        ui.separator();
        ui.add_space(8.0);
        ui.label(crate::i18n::text("Arbeitsverzeichnis für Einstellungen und Profile"));
        ui.add(egui::TextEdit::singleline(&mut self.working_directory_edit)
            .desired_width(f32::INFINITY));
        ui.horizontal(|ui| {
            if ui.button(crate::i18n::text("Ordner auswählen …")).clicked() {
                if let Some(directory) = rfd::FileDialog::new()
                    .set_title(crate::i18n::text("G13-Arbeitsverzeichnis (mit config.toml)"))
                    .set_directory(&self.saved_working_directory)
                    .pick_folder() {
                    self.working_directory_edit = directory.to_string_lossy().into_owned();
                    self.working_directory_status = None;
                }
            }
            if ui.button(crate::i18n::text("Verzeichnis speichern")).clicked() {
                match crate::app_paths::save_working_directory(
                    std::path::Path::new(self.working_directory_edit.trim())) {
                    Ok(directory) => {
                        self.working_directory_edit = directory.to_string_lossy().into_owned();
                        let changed = self.config_path.parent() != Some(directory.as_path());
                        self.saved_working_directory = directory;
                        self.working_directory_status = Some((false, if changed {
                            crate::i18n::text("Gespeichert. Das neue Verzeichnis wird beim nächsten Programmstart verwendet.")
                        } else {
                            crate::i18n::text("Arbeitsverzeichnis gespeichert. Das Programm kann direkt gestartet werden.")
                        }.into()));
                    }
                    Err(error) => self.working_directory_status = Some((true, format!("{error:#}"))),
                }
            }
            if self.config_path.parent() != Some(self.saved_working_directory.as_path())
                && ui.button(crate::i18n::text("Jetzt neu starten")).clicked() {
                let result = (|| -> anyhow::Result<()> {
                    let mut command = std::process::Command::new(std::env::current_exe()?);
                    command.args(["--restart", "--settings"]);
                    #[cfg(windows)]
                    { use std::os::windows::process::CommandExt; command.creation_flags(0x08000000); }
                    command.spawn()?;
                    Ok(())
                })();
                match result {
                    Ok(()) => {
                        self.quit.store(true, Ordering::Relaxed);
                        ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                    Err(error) => self.working_directory_status = Some((true,
                        crate::tr_format!("Neustart fehlgeschlagen: {error:#}", "Restart failed: {error:#}"))),
                }
            }
        });
        if let Some((error, message)) = &self.working_directory_status {
            if *error { ui.colored_label(ui.visuals().error_fg_color, message); }
            else { ui.label(message); }
        }
        ui.weak(crate::i18n::text("Wähle einen vorhandenen G13-Datenordner mit config.toml. Änderungen gelten nach einem Neustart."));
        ui.label(crate::tr_format!("Aktive Konfiguration: {}", "Active configuration: {}", self.config_path.display()));
        ui.label(crate::tr_format!("Profilordner: {}", "Profiles folder: {}", self.profiles.read().unwrap().profiles_dir().display()));
        ui.add_space(8.0);
        ui.separator();
        ui.add_space(8.0);
        let mut dry = self.dry_run.load(Ordering::Relaxed);
        if ui.checkbox(&mut dry, crate::i18n::text("Start in Dry-run (safe)")).changed() {
            self.dry_run.store(dry, Ordering::Relaxed);
        }
        {
            let mut on = crate::autostart::is_enabled();
            if ui.checkbox(&mut on, crate::i18n::text("Bei der Anmeldung automatisch starten")).changed() {
                let r = if on { crate::autostart::enable() } else { crate::autostart::disable() };
                if let Err(e) = r {
                    log::warn!("autostart toggle failed: {e:#}");
                    ui.colored_label(ui.visuals().error_fg_color, crate::tr_format!("Fehlgeschlagen: {e:#}", "failed: {e:#}"));
                }
            }
        }
        ui.add_space(10.0);
        ui.separator();
        ui.label(format!("Version: {}", env!("G13_VERSION")));
        #[cfg(target_os = "linux")]
        {
            let mut layout = crate::app_paths::keyboard_layout();
            let old = layout.clone();
            egui::ComboBox::from_id_salt("linux-keyboard-layout")
                .selected_text(if layout == "de" { crate::i18n::text("Deutsch · QWERTZ") } else { "US · QWERTY" })
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut layout, "de".into(), crate::i18n::text("Deutsch · QWERTZ"));
                    ui.selectable_value(&mut layout, "us".into(), "US · QWERTY");
                });
            if layout != old {
                if let Err(error) = crate::app_paths::save_keyboard_layout(&layout) {
                    self.working_directory_status = Some((true, error.to_string()));
                }
            }
            ui.weak(crate::i18n::text("Tastaturlayout der Linux-Sitzung auswählen. Änderungen gelten nach einem Programmneustart."));
            ui.weak(crate::i18n::text("Updates werden durch Installation eines neuen .deb-Pakets eingespielt."));
        }
        ui.add_space(6.0);
        #[cfg(windows)]
        ui.weak(crate::i18n::text("Close or minimize hides to the tray; the driver keeps running. Quit from the tray to exit."));
        #[cfg(target_os = "linux")]
        ui.weak(crate::i18n::text("Minimieren lässt die G13 weiterlaufen. Fenster schließen beendet das Programm."));
        ui.add_space(8.0);
        ui.separator();
        ui.label(crate::i18n::text("Joystick deadzone"));
        let mut dz = self.profiles.read().unwrap().joystick_deadzone();
        if ui.add(egui::Slider::new(&mut dz, 0..=127)).changed() {
            self.profiles.write().unwrap().set_joystick_deadzone(dz);
            if let Err(e) = self.profiles.read().unwrap().persist_joystick_deadzone(dz) {
                log::warn!("persist deadzone failed: {e:#}");
            }
        }
        ui.weak(crate::i18n::text("Distance the stick must move from center before a direction fires (applies to all profiles)."));

        ui.add_space(8.0);
        ui.separator();
        ui.label(crate::i18n::text("Beleuchtung"));
        if ui.button(crate::i18n::text("Farbkreis und Helligkeit öffnen")).clicked() { self.tab = Tab::Lighting; }
        ui.weak(crate::i18n::text("Farbe, Helligkeit und Profilfarben findest Du unter Beleuchtung."));
    }

    /// Static usage guide. Read-only, no locks needed.
    fn render_help(&self, ui: &mut egui::Ui) {
        ui.heading(crate::i18n::text("Hilfe"));
        egui::ScrollArea::vertical().show(ui, |ui| {
            ui.label(crate::i18n::text("G13 Control steuert die Logitech G13 unter Windows und Linux."));
            ui.heading(crate::i18n::text("Aktiv und Testmodus"));
            ui.label(crate::i18n::text("Aktiv sendet Tasten an das Programm im Vordergrund. Im Testmodus werden Eingaben nur angezeigt. MR schaltet ohne eigene Belegung den Modus um."));
            ui.heading(crate::i18n::text("Einrichtung"));
            #[cfg(windows)]
            ui.label(crate::i18n::text("Windows benötigt WinUSB für die G13. Die Einrichtung mit Zadig steht in docs/zadig-setup.md."));
            #[cfg(target_os = "linux")]
            ui.label(crate::i18n::text("Das Linux-Paket richtet USB- und uinput-Zugriff ein. Danach neu anmelden und die G13 neu anschließen. G13 Control als normaler Benutzer starten."));
            ui.heading(crate::i18n::text("Profile und Tasten"));
            ui.label(crate::i18n::text("Unter Spielprofile werden Standardbelegungen und Spiele verwaltet. Verknüpfte Spiele aktivieren ihr Profil im Vordergrund. Das Schloss sperrt die aktuelle Belegung. Unter Wayland ist die Auswahl manuell."));
            ui.label(crate::i18n::text("Unter Tastenbelegung kann jede Taste eine normale Kombination oder ein Makro ausführen. Ein Makro läuft einmal oder solange die Taste gehalten wird. Bei aktiviertem Doppelklick startet die Einzelaktion sofort; der zweite Druck löst die zusätzliche Aktion aus."));
            ui.label(crate::i18n::text("Display bietet Status, Uhr, Auslastung, Temperaturen, Countdown, Stoppuhr und Medien. Beleuchtung steuert Farbe und Helligkeit, auch je Profil."));
            ui.heading(crate::i18n::text("Fenster und Einstellungen"));
            #[cfg(windows)]
            ui.label(crate::i18n::text("Schließen oder Minimieren blendet das Fenster in den Infobereich aus. Zum Beenden das Menü im Infobereich verwenden."));
            #[cfg(target_os = "linux")]
            ui.label(crate::i18n::text("Minimieren lässt die G13 weiterlaufen. Fenster schließen beendet das Programm."));
            ui.label(crate::i18n::text("Unter Einstellungen werden Sprache, Arbeitsverzeichnis, Autostart und Joystick-Totzone gespeichert. Die Anwendung kann unabhängig vom Startordner direkt gestartet werden."));
        });
    }
}

fn slot_index(m: MKey) -> Option<usize> {
    match m { MKey::M1 => Some(0), MKey::M2 => Some(1), MKey::M3 => Some(2), MKey::MR => None }
}

fn elide_path(p: &std::path::Path, max: usize) -> String {
    let s = p.display().to_string();
    if s.chars().count() <= max { s } else {
        let tail: String = s.chars().rev().take(max - 1).collect::<Vec<_>>().into_iter().rev().collect();
        format!("…{tail}")
    }
}

#[cfg(windows)]
fn open_folder(dir: &std::path::Path) {
    let _ = std::process::Command::new("explorer").arg(dir).spawn();
}
#[cfg(not(windows))]
fn open_folder(dir: &std::path::Path) {
    let _ = std::process::Command::new("xdg-open").arg(dir).spawn();
}

#[cfg(test)]
mod tests {
    use super::ROWS;
    use std::collections::HashSet;

    #[test]
    fn rows_cover_all_22_keys_once() {
        let flat: Vec<_> = ROWS.iter().flat_map(|r| r.iter()).collect();
        assert_eq!(flat.len(), 22, "the physical layout must render all 22 G-keys");
        let unique: HashSet<_> = flat.iter().collect();
        // 22 unique keys out of 22 possible variants => every key exactly once.
        assert_eq!(unique.len(), 22, "no key may be duplicated or missing in ROWS");
    }
}
