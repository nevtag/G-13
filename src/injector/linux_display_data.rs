//! Read-only Linux data sources. Slow media/sensor reads have their own worker.
use crate::lcd::applets::{
    ClockData, Live, MediaData, SystemData, TemperatureData, TemperatureReading,
};
use std::sync::{Arc, Mutex, RwLock};
use std::time::{Duration, Instant};

pub fn clock() -> ClockData {
    let now = unsafe { libc::time(std::ptr::null_mut()) };
    let mut local: libc::tm = unsafe { std::mem::zeroed() };
    if unsafe { libc::localtime_r(&now, &mut local) }.is_null() {
        return ClockData::default();
    }
    let days = if crate::i18n::is_english() { ["SUN", "MON", "TUE", "WED", "THU", "FRI", "SAT"] } else { ["SO", "MO", "DI", "MI", "DO", "FR", "SA"] };
    let day = days
        .get(local.tm_wday as usize)
        .copied()
        .unwrap_or("");
    ClockData {
        time: format!(
            "{:02}:{:02}:{:02}",
            local.tm_hour, local.tm_min, local.tm_sec
        ),
        date: format!(
            "{day}  {:02}.{:02}.{:04}",
            local.tm_mday,
            local.tm_mon + 1,
            local.tm_year + 1900
        ),
    }
}

#[derive(Default)]
pub struct SystemSampler {
    previous: Option<(u64, u64)>,
}
impl SystemSampler {
    pub fn sample(&mut self) -> SystemData {
        let times = std::fs::read_to_string("/proc/stat").ok().and_then(|s| {
            let values = s
                .lines()
                .find(|l| l.starts_with("cpu "))?
                .split_whitespace()
                .skip(1)
                .take(8)
                .map(str::parse::<u64>)
                .collect::<Result<Vec<_>, _>>()
                .ok()?;
            if values.len() < 5 {
                return None;
            }
            Some((values.iter().sum::<u64>(), values[3] + values[4]))
        });
        let cpu = self
            .previous
            .zip(times)
            .and_then(|((old_total, old_idle), (total, idle))| {
                let elapsed = total.checked_sub(old_total)?;
                if elapsed == 0 {
                    return None;
                }
                Some(
                    100.0 * elapsed.saturating_sub(idle.checked_sub(old_idle)?) as f64
                        / elapsed as f64,
                )
            });
        self.previous = times;
        let ram = std::fs::read_to_string("/proc/meminfo").ok().and_then(|s| {
            let value = |key: &str| {
                s.lines()
                    .find_map(|l| l.strip_prefix(key))?
                    .split_whitespace()
                    .next()?
                    .parse::<u64>()
                    .ok()
                    .map(|v| v.saturating_mul(1024))
            };
            let total = value("MemTotal:")?;
            Some((total.saturating_sub(value("MemAvailable:")?), total))
        });
        SystemData { cpu, ram }
    }
}

fn temperatures() -> TemperatureData {
    let mut readings = Vec::new();
    let mut devices = std::fs::read_dir("/sys/class/hwmon")
        .into_iter()
        .flatten()
        .filter_map(Result::ok)
        .map(|e| e.path())
        .collect::<Vec<_>>();
    devices.sort();
    for device in devices {
        let name = std::fs::read_to_string(device.join("name")).unwrap_or_else(|_| "Sensor".into());
        let name = name.trim();
        let mut inputs = std::fs::read_dir(&device)
            .into_iter()
            .flatten()
            .filter_map(Result::ok)
            .map(|e| e.path())
            .filter(|p| {
                p.file_name()
                    .and_then(|n| n.to_str())
                    .is_some_and(|n| n.starts_with("temp") && n.ends_with("_input"))
            })
            .collect::<Vec<_>>();
        inputs.sort();
        for input in inputs {
            let Some(stem) = input
                .file_name()
                .and_then(|s| s.to_str())
                .and_then(|s| s.strip_suffix("_input"))
            else {
                continue;
            };
            let Some(celsius) = std::fs::read_to_string(&input)
                .ok()
                .and_then(|s| s.trim().parse::<f64>().ok())
                .map(|v| v / 1000.0)
                .filter(|v| v.is_finite() && (-50.0..=200.0).contains(v))
            else {
                continue;
            };
            let label = std::fs::read_to_string(device.join(format!("{stem}_label")))
                .unwrap_or_else(|_| stem.into());
            readings.push(TemperatureReading {
                sensor: input.display().to_string(),
                label: format!("{name} {}", label.trim()),
                celsius,
            });
        }
    }
    // CPU/GPU temperatures first, then other hwmon sensors; stable ordering.
    readings.sort_by_key(|r| {
        let label = r.label.to_lowercase();
        if label.contains("k10temp") || label.contains("coretemp") {
            0
        } else if label.contains("amdgpu") || label.contains("nouveau") {
            1
        } else {
            2
        }
    });
    let status = if readings.is_empty() {
        crate::i18n::text("Keine lesbaren Linux-Temperatursensoren gefunden.").into()
    } else {
        crate::tr_format!("{} Sensorwerte · Linux hwmon", "{} sensor readings · Linux hwmon", readings.len())
    };
    TemperatureData { readings, status }
}

fn playerctl(args: &[&str]) -> std::io::Result<String> {
    use std::io::Read;
    use std::process::{Command, Stdio};
    let mut child = Command::new("playerctl")
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()?;
    let started = Instant::now();
    loop {
        if let Some(status) = child.try_wait()? {
            if !status.success() {
                return Err(std::io::Error::other(crate::i18n::text("Keine aktive Wiedergabe")));
            }
            let mut output = String::new();
            if let Some(stdout) = child.stdout.take() {
                stdout.take(65536).read_to_string(&mut output)?;
            }
            return Ok(output.trim_end().into());
        }
        if started.elapsed() > Duration::from_secs(2) {
            let _ = child.kill();
            let _ = child.wait();
            return Err(std::io::Error::new(
                std::io::ErrorKind::TimedOut,
                crate::i18n::text("Medienprogramm antwortet nicht"),
            ));
        }
        std::thread::sleep(Duration::from_millis(25));
    }
}
fn media() -> MediaData {
    match playerctl(&["metadata", "--format", "{{title}}\n{{artist}}"]) {
        Ok(text) => {
            let mut lines = text.lines();
            MediaData {
                title: lines.next().unwrap_or_default().into(),
                artist: lines.next().unwrap_or_default().into(),
                status: match playerctl(&["status"]).as_deref() {
                    Ok("Playing") => crate::i18n::text("Wiedergabe"),
                    Ok("Paused") => crate::i18n::text("Pausiert"),
                    _ => crate::i18n::text("Angehalten"),
                }
                .into(),
            }
        }
        Err(e) => MediaData {
            status: if e.kind() == std::io::ErrorKind::NotFound {
                crate::i18n::text("Für Medienanzeigen bitte playerctl installieren.").into()
            } else {
                crate::i18n::text("Keine aktive Wiedergabe").into()
            },
            ..Default::default()
        },
    }
}
pub fn spawn_media_reader(
    profiles: Arc<RwLock<crate::config::ProfileSet>>,
    live: Arc<Mutex<Live>>,
) {
    std::thread::spawn(move || loop {
        let sensors = temperatures();
        let selected = profiles
            .read()
            .map(|s| s.lcd_config().applet == crate::lcd::applets::Applet::Media)
            .unwrap_or(false);
        let media = selected.then(media);
        if let Ok(mut live) = live.lock() {
            live.temperatures = sensors;
            if let Some(media) = media {
                live.media = media;
            }
        }
        std::thread::sleep(Duration::from_secs(1));
    });
}
