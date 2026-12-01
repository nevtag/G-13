//! XDG data and settings locations, independent of the launch directory.
use anyhow::{ensure, Context, Result};
use serde::{Deserialize, Serialize};
use std::io::Write;
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};

#[derive(Default, Deserialize, Serialize)]
struct Settings {
    working_directory: Option<PathBuf>,
    keyboard_layout: Option<String>,
    language: Option<String>,
}

pub fn xdg_directory(variable: &str, fallback: &str) -> Result<PathBuf> {
    if let Some(path) = std::env::var_os(variable)
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
    {
        return Ok(path);
    }
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .context(crate::i18n::text("HOME ist nicht gesetzt"))?;
    Ok(home.join(fallback))
}

pub fn settings_directory() -> Result<PathBuf> {
    Ok(xdg_directory("XDG_CONFIG_HOME", ".config")?.join("g13-control"))
}

fn load_settings() -> Result<Settings> {
    match std::fs::read_to_string(settings_directory()?.join("settings.toml")) {
        Ok(text) => toml::from_str(&text).context(crate::i18n::text("G13-Einstellungen konnten nicht gelesen werden")),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Settings::default()),
        Err(e) => Err(e.into()),
    }
}

fn store_settings(settings: &Settings) -> Result<()> {
    let directory = settings_directory()?;
    std::fs::create_dir_all(&directory)?;
    std::fs::set_permissions(&directory, std::fs::Permissions::from_mode(0o700))?;
    let temp = directory.join(format!("settings-{}.tmp", std::process::id()));
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(0o600)
        .open(&temp)?;
    file.write_all(toml::to_string_pretty(settings)?.as_bytes())?;
    file.sync_all()?;
    std::fs::rename(temp, directory.join("settings.toml"))?;
    Ok(())
}

pub fn configured_directory() -> Result<Option<PathBuf>> {
    Ok(load_settings()?.working_directory)
}

pub fn keyboard_layout() -> String {
    load_settings()
        .ok()
        .and_then(|s| s.keyboard_layout)
        .unwrap_or_else(|| {
            let locale = std::env::var("LC_ALL")
                .ok()
                .filter(|s| !s.is_empty())
                .or_else(|| std::env::var("LANG").ok())
                .unwrap_or_default();
            if locale.starts_with("de") { "de" } else { "us" }.into()
        })
}

pub fn save_keyboard_layout(layout: &str) -> Result<()> {
    ensure!(matches!(layout, "de" | "us"), crate::i18n::text("Unbekanntes Tastaturlayout"));
    let mut settings = load_settings()?;
    settings.keyboard_layout = Some(layout.into());
    store_settings(&settings)
}

fn validate_directory(directory: &Path) -> Result<PathBuf> {
    ensure!(
        directory.is_absolute(),
        crate::i18n::text("Bitte einen vollständigen Ordnerpfad auswählen.")
    );
    let directory = directory
        .canonicalize()
        .context(crate::i18n::text("Arbeitsverzeichnis ist nicht verfügbar"))?;
    crate::config::ProfileSet::load(&directory.join("config.toml"))
        .context(crate::i18n::text("Im Arbeitsverzeichnis fehlt eine gültige config.toml mit Profilen"))?;
    Ok(directory)
}

pub fn save_working_directory(directory: &Path) -> Result<PathBuf> {
    let directory = validate_directory(directory)?;
    let mut settings = load_settings()?;
    settings.working_directory = Some(directory.clone());
    store_settings(&settings)?;
    Ok(directory)
}

fn seed_file(path: &Path, contents: &str) -> Result<()> {
    match std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(path)
    {
        Ok(mut file) => {
            file.write_all(contents.as_bytes())?;
            file.sync_all()?;
        }
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
        Err(e) => return Err(e.into()),
    }
    Ok(())
}

pub fn resolve_config_path() -> Result<PathBuf> {
    if let Some(directory) = configured_directory()? {
        return Ok(validate_directory(&directory)?.join("config.toml"));
    }
    let directory = xdg_directory("XDG_DATA_HOME", ".local/share")?.join("g13-control");
    std::fs::create_dir_all(directory.join("profiles"))?;
    if !directory.join("config.toml").exists() {
        seed_file(
            &directory.join("profiles/basic.toml"),
            include_str!("../../packaging/defaults/profiles/basic.toml"),
        )?;
        seed_file(
            &directory.join("profiles/media.toml"),
            include_str!("../../packaging/defaults/profiles/media.toml"),
        )?;
        seed_file(
            &directory.join("config.toml"),
            include_str!("../../packaging/defaults/config.toml"),
        )?;
    }
    Ok(save_working_directory(&directory)?.join("config.toml"))
}

pub fn saved_language() -> Result<Option<String>> { Ok(load_settings()?.language) }
pub fn save_language(language: &str) -> Result<()> {
    ensure!(matches!(language, "de" | "en"), "Unsupported language");
    let mut settings = load_settings()?;
    settings.language = Some(language.into());
    store_settings(&settings)
}
