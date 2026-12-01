//! Persist the data directory independently of the configuration it contains.
//! Launching the executable never depends on a shortcut's "Start in" directory.
use anyhow::{bail, ensure, Context, Result};
use std::path::{Path, PathBuf};
use winreg::{enums::HKEY_CURRENT_USER, RegKey};

const SETTINGS_KEY: &str = r"Software\G13Control";
const DIRECTORY_VALUE: &str = "WorkingDirectory";

pub fn configured_directory() -> Result<Option<PathBuf>> {
    let result = RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey(SETTINGS_KEY)
        .and_then(|key| key.get_value::<String, _>(DIRECTORY_VALUE));
    match result {
        Ok(directory) => Ok(Some(PathBuf::from(directory))),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e).context(crate::i18n::text("Das gespeicherte Arbeitsverzeichnis konnte nicht gelesen werden")),
    }
}

fn validate_directory(directory: &Path) -> Result<PathBuf> {
    ensure!(
        directory.is_absolute(),
        crate::i18n::text("Bitte einen vollständigen Ordnerpfad auswählen.")
    );
    ensure!(
        directory.is_dir(),
        crate::tr_format!("Der Ordner ist nicht verfügbar: {}", "The folder is unavailable: {}", directory.display())
    );
    let canonical = directory.canonicalize()?;
    // Keep ordinary drive/UNC spelling for the settings field and folder picker.
    let text = canonical.to_string_lossy();
    let directory = if let Some(unc) = text.strip_prefix(r"\\?\UNC\") {
        PathBuf::from(format!(r"\\{unc}"))
    } else if let Some(local) = text.strip_prefix(r"\\?\") {
        PathBuf::from(local)
    } else {
        canonical
    };
    let config = directory.join("config.toml");
    ensure!(
        config.is_file(),
        crate::tr_format!("Im Ordner {} fehlt config.toml. Bitte den G13-Datenordner auswählen.", "The folder {} does not contain config.toml. Please choose the G13 data directory.", directory.display())
    );
    crate::config::ProfileSet::load(&config)
        .context(crate::i18n::text("Die Konfiguration im gewählten Ordner konnte nicht geladen werden"))?;
    Ok(directory)
}

/// Validate first; a failed selection leaves the previous setting intact.
pub fn save_working_directory(directory: &Path) -> Result<PathBuf> {
    let directory = validate_directory(directory)?;
    let (key, _) = RegKey::predef(HKEY_CURRENT_USER).create_subkey(SETTINGS_KEY)?;
    key.set_value(DIRECTORY_VALUE, &directory.to_string_lossy().as_ref())
        .context(crate::i18n::text("Das Arbeitsverzeichnis konnte nicht gespeichert werden"))?;
    Ok(directory)
}

pub fn resolve_config_path() -> Result<PathBuf> {
    if let Some(directory) = configured_directory()? {
        // Never silently switch to another profile set if the saved directory
        // was moved, is unavailable, or contains an invalid configuration.
        return Ok(validate_directory(&directory)?.join("config.toml"));
    }

    let exe = std::env::current_exe().context(crate::i18n::text("Programmpfad konnte nicht ermittelt werden"))?;
    let directory = exe
        .parent()
        .context(crate::i18n::text("Programmordner konnte nicht ermittelt werden"))?;
    let mut candidates = vec![directory.to_path_buf()];
    // Adopt an existing Cargo checkout on first start, including target/<triple>/release.
    // Packaged applications use config.toml beside the executable instead.
    if matches!(
        directory.file_name().and_then(|s| s.to_str()),
        Some("release" | "debug")
    ) {
        for target in directory.ancestors().skip(1).take(2) {
            if target.file_name().is_some_and(|s| s == "target") {
                if let Some(project) = target.parent() {
                    candidates.push(project.to_path_buf());
                }
                break;
            }
        }
    }
    for candidate in candidates {
        if candidate.join("config.toml").is_file() {
            return Ok(save_working_directory(&candidate)?.join("config.toml"));
        }
    }
    bail!(crate::i18n::text("Noch kein Arbeitsverzeichnis gespeichert. Bitte den Ordner mit Deiner G13-Konfiguration auswählen."))
}

/// UI language is a per-user preference, separate from profiles.
pub fn saved_language() -> Result<Option<String>> {
    match RegKey::predef(HKEY_CURRENT_USER).open_subkey(SETTINGS_KEY)
        .and_then(|key| key.get_value("Language")) {
        Ok(value) => Ok(Some(value)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e.into()),
    }
}
pub fn save_language(language: &str) -> Result<()> {
    ensure!(matches!(language, "de" | "en"), "Unsupported language");
    let (key, _) = RegKey::predef(HKEY_CURRENT_USER).create_subkey(SETTINGS_KEY)?;
    key.set_value("Language", &language)?;
    Ok(())
}
