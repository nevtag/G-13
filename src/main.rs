#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(not(any(windows, target_os = "linux")))]
compile_error!("G13 Control supports Windows and Linux.");

#[cfg_attr(target_os = "linux", path = "injector/linux_paths.rs")]
mod app_paths;
#[cfg_attr(target_os = "linux", path = "injector/linux_autostart.rs")]
mod autostart;
mod catalog;
mod config;
mod device_state;
mod dispatcher;
mod g13_glyphs;
mod games;
mod icon;
mod i18n;
mod injector;
mod joystick;
mod lcd;
mod led;
mod logitech_import;
mod monitor;
mod profiles;
mod protocol;
mod readout;
mod runtime;
#[cfg_attr(target_os = "linux", path = "injector/linux_instance.rs")]
mod single_instance;
mod tray;
mod usb;

use anyhow::Result;

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let headless = args.iter().any(|a| a == "--headless");
    let minimized = args.iter().any(|a| a == "--minimized");
    let restart = args.iter().any(|a| a == "--restart");

    #[cfg(windows)]
    if headless {
        // Reattach to the launching terminal so logs are visible under windows_subsystem=windows.
        unsafe {
            windows_sys::Win32::System::Console::AttachConsole(u32::MAX);
        } // ATTACH_PARENT_PROCESS
    }

    env_logger::init();
    i18n::init();
    log::info!("g13-driver v{}", env!("G13_VERSION"));

    let result = run(headless, minimized, restart);
    if let Err(error) = &result {
        log::error!("G13 startup failed: {error:#}");
        if !headless {
            rfd::MessageDialog::new()
                .set_title(crate::i18n::text("G13 Control konnte nicht gestartet werden"))
                .set_description(format!("{error:#}"))
                .set_level(rfd::MessageLevel::Error)
                .show();
        }
    }
    result
}

fn run(headless: bool, minimized: bool, restart: bool) -> Result<()> {
    #[cfg(target_os = "linux")]
    let _guard = {
        let acquired = single_instance::acquire_retry(if restart {
            std::time::Duration::from_secs(10)
        } else {
            std::time::Duration::ZERO
        })?;
        match acquired {
            single_instance::Acquired::First(guard) => guard,
            single_instance::Acquired::Already => {
                single_instance::signal_existing();
                return Ok(());
            }
        }
    };
    if headless {
        return launch(true, minimized);
    }

    // GUI: enforce single instance.
    #[cfg(windows)]
    {
        let acq = if restart {
            single_instance::acquire_retry(std::time::Duration::from_secs(10))
        } else {
            single_instance::acquire()
        };
        match acq {
            single_instance::Acquired::Already => {
                single_instance::signal_existing();
                return Ok(());
            }
            single_instance::Acquired::First(guard) => {
                let _guard = guard;
                return launch(false, minimized);
            }
        }
    }
    #[cfg(not(windows))]
    launch(false, minimized)
}

fn launch(headless: bool, minimized: bool) -> Result<()> {
    let config_path = loop {
        match app_paths::resolve_config_path() {
            Ok(path) => break path,
            Err(error) if headless => return Err(error),
            Err(error) => {
                let choice = rfd::MessageDialog::new()
                    .set_title(crate::i18n::text("G13-Arbeitsverzeichnis auswählen"))
                    .set_description(crate::tr_format!(
                        "{error:#}\n\nWähle den Ordner mit config.toml und Deinen Profilen.", "{error:#}\n\nChoose the folder containing config.toml and your profiles."
                    ))
                    .set_buttons(rfd::MessageButtons::OkCancel)
                    .show();
                if choice != rfd::MessageDialogResult::Ok {
                    return Ok(());
                }
                let Some(directory) = rfd::FileDialog::new()
                    .set_title(crate::i18n::text("G13-Arbeitsverzeichnis (mit config.toml)"))
                    .pick_folder()
                else {
                    return Ok(());
                };
                match app_paths::save_working_directory(&directory) {
                    Ok(directory) => break directory.join("config.toml"),
                    Err(error) => {
                        rfd::MessageDialog::new()
                            .set_title(crate::i18n::text("G13-Arbeitsverzeichnis nicht übernommen"))
                            .set_description(format!("{error:#}"))
                            .set_level(rfd::MessageLevel::Error)
                            .show();
                    }
                }
            }
        }
    };
    // Set before spawning any worker. All config/profile paths remain absolute;
    // relative auxiliary files also use the directory selected in Settings.
    if let Some(directory) = config_path.parent() {
        std::env::set_current_dir(directory)?;
    }
    let config = runtime::load_config_and_watch(config_path.clone())?;
    if headless {
        runtime::run_headless(config)
    } else {
        monitor::run(config, config_path, minimized)
    }
}

#[cfg(test)]
mod version_tests {
    #[test]
    fn binary_version_matches_version_txt() {
        let file = std::fs::read_to_string("version.txt").expect("version.txt at crate root");
        assert_eq!(env!("G13_VERSION"), file.trim());
        assert!(!env!("G13_VERSION").is_empty());
    }
}
