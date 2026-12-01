pub use platform::Reader;

#[cfg(windows)]
mod platform {
    use std::ffi::OsString;
    use std::os::windows::ffi::OsStringExt;
    use std::path::PathBuf;
    use windows_sys::Win32::{
        Foundation::CloseHandle,
        System::Threading::{
            OpenProcess, QueryFullProcessImageNameW, PROCESS_QUERY_LIMITED_INFORMATION,
        },
        UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId},
    };

    #[derive(Default)]
    pub struct Reader;
    impl Reader {
        pub fn executable(&mut self) -> Option<PathBuf> {
            unsafe {
                let window = GetForegroundWindow();
                if window.is_null() {
                    return None;
                }
                let mut pid = 0;
                GetWindowThreadProcessId(window, &mut pid);
                let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
                if handle.is_null() {
                    return None;
                }
                let mut buf = vec![0u16; 32768];
                let mut len = buf.len() as u32;
                let ok = QueryFullProcessImageNameW(handle, 0, buf.as_mut_ptr(), &mut len);
                CloseHandle(handle);
                (ok != 0).then(|| OsString::from_wide(&buf[..len as usize]).into())
            }
        }
    }
}

#[cfg(target_os = "linux")]
pub fn wayland() -> bool {
    std::env::var_os("WAYLAND_DISPLAY").is_some()
        || std::env::var("XDG_SESSION_TYPE").as_deref() == Ok("wayland")
}

#[cfg(target_os = "linux")]
mod platform {
    use std::path::PathBuf;
    use x11rb::{
        connection::Connection,
        protocol::xproto::{AtomEnum, ConnectionExt},
        rust_connection::RustConnection,
    };

    struct Desktop {
        conn: RustConnection,
        root: u32,
        active: u32,
        pid: u32,
    }
    impl Desktop {
        fn open() -> anyhow::Result<Self> {
            let (conn, screen) = x11rb::connect(None)?;
            let root = conn.setup().roots[screen].root;
            let active = conn
                .intern_atom(false, b"_NET_ACTIVE_WINDOW")?
                .reply()?
                .atom;
            let pid = conn.intern_atom(false, b"_NET_WM_PID")?.reply()?.atom;
            Ok(Self {
                conn,
                root,
                active,
                pid,
            })
        }
        fn property(&self, window: u32, key: u32, ty: AtomEnum) -> anyhow::Result<Option<u32>> {
            let reply = self
                .conn
                .get_property(false, window, key, ty, 0, 1)?
                .reply()?;
            Ok(reply
                .value32()
                .and_then(|mut values| values.next())
                .filter(|&v| v != 0))
        }
        fn executable(&self) -> anyhow::Result<Option<PathBuf>> {
            let Some(win) = self.property(self.root, self.active, AtomEnum::WINDOW)? else {
                return Ok(None);
            };
            let Some(pid) = self.property(win, self.pid, AtomEnum::CARDINAL)? else {
                return Ok(None);
            };
            Ok(std::fs::read_link(format!("/proc/{pid}/exe")).ok())
        }
    }
    #[derive(Default)]
    pub struct Reader {
        desktop: Option<Desktop>,
    }
    impl Reader {
        pub fn executable(&mut self) -> Option<PathBuf> {
            if super::wayland() {
                return None;
            }
            if self.desktop.is_none() {
                self.desktop = Desktop::open().ok();
            }
            match self.desktop.as_ref()?.executable() {
                Ok(path) => path,
                Err(_) => {
                    self.desktop = None;
                    None
                }
            }
        }
    }
}
