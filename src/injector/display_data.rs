//! Read-only Windows data sources for LCD applets; no GUI-thread blocking.
use crate::lcd::applets::{cpu_percent, ClockData, CpuTimes, MediaData, SystemData};
use windows_sys::Win32::{
    Foundation::{FILETIME, SYSTEMTIME},
    System::{
        SystemInformation::{GetLocalTime, GlobalMemoryStatusEx, MEMORYSTATUSEX},
        Threading::GetSystemTimes,
    },
};

pub fn clock() -> ClockData {
    let mut time: SYSTEMTIME = unsafe { std::mem::zeroed() };
    unsafe {
        GetLocalTime(&mut time);
    }
    let days = if crate::i18n::is_english() { ["SUN", "MON", "TUE", "WED", "THU", "FRI", "SAT"] } else { ["SO", "MO", "DI", "MI", "DO", "FR", "SA"] };
    let day = days
        .get(time.wDayOfWeek as usize)
        .copied()
        .unwrap_or("");
    ClockData {
        time: format!("{:02}:{:02}:{:02}", time.wHour, time.wMinute, time.wSecond),
        date: format!(
            "{day}  {:02}.{:02}.{:04}",
            time.wDay, time.wMonth, time.wYear
        ),
    }
}

#[derive(Default)]
pub struct SystemSampler {
    previous: Option<CpuTimes>,
}
impl SystemSampler {
    pub fn sample(&mut self) -> SystemData {
        let mut idle: FILETIME = unsafe { std::mem::zeroed() };
        let mut kernel = idle;
        let mut user = idle;
        let cpu = if unsafe { GetSystemTimes(&mut idle, &mut kernel, &mut user) } != 0 {
            let ticks = |f: FILETIME| ((f.dwHighDateTime as u64) << 32) | f.dwLowDateTime as u64;
            let current = CpuTimes {
                idle: ticks(idle),
                kernel: ticks(kernel),
                user: ticks(user),
            };
            let result = self.previous.and_then(|p| cpu_percent(p, current));
            self.previous = Some(current);
            result
        } else {
            self.previous = None;
            None
        };
        let mut memory: MEMORYSTATUSEX = unsafe { std::mem::zeroed() };
        memory.dwLength = std::mem::size_of::<MEMORYSTATUSEX>() as u32;
        let ram = if unsafe { GlobalMemoryStatusEx(&mut memory) } != 0 {
            Some((
                memory.ullTotalPhys.saturating_sub(memory.ullAvailPhys),
                memory.ullTotalPhys,
            ))
        } else {
            None
        };
        SystemData { cpu, ram }
    }
}

pub fn media() -> windows::core::Result<MediaData> {
    use windows::Media::Control::{
        GlobalSystemMediaTransportControlsSessionManager as Manager,
        GlobalSystemMediaTransportControlsSessionPlaybackStatus as Status,
    };
    let manager = Manager::RequestAsync()?.get()?;
    // An empty WinRT interface can surface as Error::empty (S_OK) or
    // E_POINTER. This is the normal case when no player exposes a session.
    let session = match manager.GetCurrentSession() {
        Ok(session) => session,
        Err(e) if e.code().0 == 0 || e.code().0 == 0x80004003u32 as i32 => {
            return Ok(MediaData {
                status: crate::i18n::text("Keine aktive Wiedergabe").into(),
                ..Default::default()
            })
        }
        Err(e) => return Err(e),
    };
    let properties = session.TryGetMediaPropertiesAsync()?.get()?;
    let status = session.GetPlaybackInfo()?.PlaybackStatus()?;
    Ok(MediaData {
        title: properties.Title()?.to_string_lossy(),
        artist: properties.Artist()?.to_string_lossy(),
        status: if status == Status::Playing {
            crate::i18n::text("Wiedergabe")
        } else if status == Status::Paused {
            crate::i18n::text("Pausiert")
        } else {
            crate::i18n::text("Angehalten")
        }
        .into(),
    })
}

pub fn spawn_media_reader(
    profiles: std::sync::Arc<std::sync::RwLock<crate::config::ProfileSet>>,
    live: std::sync::Arc<std::sync::Mutex<crate::lcd::applets::Live>>,
) {
    std::thread::spawn(move || {
        use windows::Win32::System::WinRT::{RoInitialize, RO_INIT_MULTITHREADED};
        let init = unsafe { RoInitialize(RO_INIT_MULTITHREADED) };
        loop {
            let selected = profiles
                .read()
                .map(|s| s.lcd_config().applet == crate::lcd::applets::Applet::Media)
                .unwrap_or(false);
            if selected {
                let data = if init.is_err() {
                    MediaData {
                        status: crate::i18n::text("Medienzugriff nicht verfügbar").into(),
                        ..Default::default()
                    }
                } else {
                    media().unwrap_or_else(|e| MediaData {
                        status: crate::tr_format!("Medienfehler: {}", "Media error: {}", e.code()),
                        ..Default::default()
                    })
                };
                if let Ok(mut live) = live.lock() {
                    live.media = data;
                }
            }
            std::thread::sleep(std::time::Duration::from_secs(1));
        }
    });
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "Manual smoke test against the interactive Windows session"]
    fn windows_display_data_smoke() {
        let clock = super::clock();
        assert_eq!(clock.time.len(), 8);
        let mut sampler = super::SystemSampler::default();
        sampler.sample();
        std::thread::sleep(std::time::Duration::from_secs(1));
        let system = sampler.sample();
        let cpu = system.cpu.expect("CPU counters");
        let (used, total) = system.ram.expect("physical memory");
        assert!((0.0..=100.0).contains(&cpu));
        assert!(total > 0 && used <= total);
        println!(
            "Clock: {} {}; CPU: {cpu:.1}%; RAM: {used}/{total}",
            clock.time, clock.date
        );
        unsafe {
            windows::Win32::System::WinRT::RoInitialize(
                windows::Win32::System::WinRT::RO_INIT_MULTITHREADED,
            )
            .unwrap();
        }
        let media = super::media();
        unsafe {
            windows::Win32::System::WinRT::RoUninitialize();
        }
        let media = media.expect("Windows media-session access");
        println!(
            "Media: {}; title present: {}",
            media.status,
            !media.title.is_empty()
        );
    }
}
