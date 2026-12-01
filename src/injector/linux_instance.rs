//! Per-user flock and a private Unix datagram socket for window activation.
use anyhow::{Context, Result};
use std::fs::{File, OpenOptions};
use std::os::fd::AsRawFd;
use std::os::unix::{
    fs::{OpenOptionsExt, PermissionsExt},
    net::UnixDatagram,
};
use std::path::PathBuf;
use std::sync::{LazyLock, Mutex};
use std::time::{Duration, Instant};

static SOCKET: LazyLock<Mutex<Option<UnixDatagram>>> = LazyLock::new(|| Mutex::new(None));
pub enum Acquired {
    First(Guard),
    Already,
}
pub struct Guard {
    _lock: File,
    socket: PathBuf,
}
impl Drop for Guard {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.socket);
    }
}
fn directory() -> Result<PathBuf> {
    let directory = std::env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .map(|p| p.join("g13-control"))
        .unwrap_or(crate::app_paths::settings_directory()?.join("run"));
    std::fs::create_dir_all(&directory)?;
    std::fs::set_permissions(&directory, std::fs::Permissions::from_mode(0o700))?;
    Ok(directory)
}
fn acquire() -> Result<Acquired> {
    let directory = directory()?;
    let lock = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .mode(0o600)
        .open(directory.join("instance.lock"))?;
    if unsafe { libc::flock(lock.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } != 0 {
        let error = std::io::Error::last_os_error();
        if error.kind() == std::io::ErrorKind::WouldBlock {
            return Ok(Acquired::Already);
        }
        return Err(error).context("G13-Instanzsperre konnte nicht geöffnet werden");
    }
    let socket = directory.join("activate.sock");
    match std::fs::remove_file(&socket) {
        Ok(()) => {}
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => return Err(e.into()),
    }
    *SOCKET
        .lock()
        .map_err(|_| anyhow::anyhow!("Instanzsperre fehlgeschlagen"))? =
        Some(UnixDatagram::bind(&socket)?);
    Ok(Acquired::First(Guard {
        _lock: lock,
        socket,
    }))
}
pub fn acquire_retry(timeout: Duration) -> Result<Acquired> {
    let start = Instant::now();
    loop {
        match acquire()? {
            Acquired::Already if start.elapsed() < timeout => {
                std::thread::sleep(Duration::from_millis(100))
            }
            result => return Ok(result),
        }
    }
}
pub fn signal_existing() {
    if let (Ok(socket), Ok(dir)) = (UnixDatagram::unbound(), directory()) {
        let _ = socket.send_to(b"show", dir.join("activate.sock"));
    }
}
pub fn spawn_activation_listener(ctx: eframe::egui::Context) {
    let socket = SOCKET.lock().ok().and_then(|mut s| s.take());
    if let Some(socket) = socket {
        std::thread::spawn(move || {
            let mut message = [0; 32];
            while socket.recv(&mut message).is_ok() {
                ctx.send_viewport_cmd(eframe::egui::ViewportCommand::Minimized(false));
                ctx.send_viewport_cmd(eframe::egui::ViewportCommand::Focus);
                ctx.request_repaint();
            }
        });
    }
}
