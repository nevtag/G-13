//! Freedesktop per-user login autostart. The package never enables it globally.
use anyhow::{ensure, Result};

fn path() -> Result<std::path::PathBuf> {
    Ok(
        crate::app_paths::xdg_directory("XDG_CONFIG_HOME", ".config")?
            .join("autostart/g13-control.desktop"),
    )
}

pub fn is_enabled() -> bool {
    path()
        .ok()
        .and_then(|p| std::fs::read_to_string(p).ok())
        .is_some_and(|text| !text.lines().any(|l| l.trim() == "Hidden=true"))
}

pub fn enable() -> Result<()> {
    let exe = std::env::current_exe()?;
    let exe = exe
        .to_str()
        .ok_or_else(|| anyhow::anyhow!("Programmpfad ist kein UTF-8"))?;
    ensure!(!exe.contains(['\n', '\r']), "Ungültiger Programmpfad");
    // Desktop Exec quoting is not shell quoting: escape its reserved characters
    // and double literal % to avoid interpreting field codes in executable paths.
    let escaped = exe
        .replace('\\', "\\\\\\\\")
        .replace('"', "\\\\\"")
        .replace('`', "\\\\`")
        .replace('$', "\\\\$")
        .replace('%', "%%");
    let file = path()?;
    std::fs::create_dir_all(file.parent().unwrap())?;
    std::fs::write(file, format!(
        "[Desktop Entry]\nType=Application\nName=G13 Control\nExec=\"{escaped}\" --minimized\nIcon=g13-control\nTerminal=false\nX-GNOME-Autostart-enabled=true\n"))?;
    Ok(())
}

pub fn disable() -> Result<()> {
    match std::fs::remove_file(path()?) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e.into()),
    }
}
