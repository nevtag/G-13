//! Read-only HWiNFO Gadget output. No SDK, driver installation or sensor writes.
use crate::lcd::applets::{TemperatureData, TemperatureReading};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use winreg::{enums::HKEY_CURRENT_USER, RegKey};

const SOURCES: [&str; 2] = [r"Software\HWiNFO64\VSB", r"Software\HWiNFO32\VSB"];

fn unavailable(message: &str) -> TemperatureData {
    TemperatureData {
        readings: Vec::new(),
        status: message.into(),
    }
}

fn read_source(key: &RegKey) -> Option<TemperatureData> {
    // Registry output can survive HWiNFO exiting. Never present old readings as
    // live temperatures. FILETIME is 100 ns ticks since 1601, Unix time since 1970.
    let metadata = key.query_info().ok()?;
    let written = ((metadata.last_write_time.dwHighDateTime as u64) << 32)
        | metadata.last_write_time.dwLowDateTime as u64;
    let written = written.checked_sub(116_444_736_000_000_000)? / 10_000_000;
    let now = SystemTime::now().duration_since(UNIX_EPOCH).ok()?.as_secs();
    if now.saturating_sub(written) > 30 || written > now.saturating_add(5) {
        return None;
    }

    let mut indices: Vec<u32> = key
        .enum_values()
        .filter_map(Result::ok)
        .filter_map(|(name, _)| name.strip_prefix("Label")?.parse().ok())
        .collect();
    indices.sort_unstable();
    let mut readings = Vec::new();
    for index in indices.into_iter().take(512) {
        let Ok(label) = key.get_value::<String, _>(format!("Label{index}")) else {
            continue;
        };
        let Ok(display) = key.get_value::<String, _>(format!("Value{index}")) else {
            continue;
        };
        let Ok(raw) = key.get_value::<String, _>(format!("ValueRaw{index}")) else {
            continue;
        };
        // Use the published unit, not the sensor name: voltage/clock/load entries
        // from the same device must never be interpreted as temperatures.
        let display = display.trim();
        let fahrenheit = display.ends_with("°F") || display.ends_with('℉');
        if !fahrenheit && !display.ends_with("°C") && !display.ends_with('℃') {
            continue;
        }
        let Ok(value) = raw.trim().replace(',', ".").parse::<f64>() else {
            continue;
        };
        let celsius = if fahrenheit {
            (value - 32.0) / 1.8
        } else {
            value
        };
        if !celsius.is_finite() || !(-50.0..=200.0).contains(&celsius) {
            continue;
        }
        readings.push(TemperatureReading {
            sensor: key.get_value(format!("Sensor{index}")).unwrap_or_default(),
            label,
            celsius,
        });
    }
    if readings.is_empty() {
        return Some(unavailable(
            crate::i18n::text("In HWiNFO sind keine Temperaturwerte für das Gadget freigegeben."),
        ));
    }
    Some(TemperatureData {
        readings,
        status: crate::i18n::text("Quelle: HWiNFO").into(),
    })
}

fn sample() -> TemperatureData {
    let user = RegKey::predef(HKEY_CURRENT_USER);
    let mut empty = None;
    for path in SOURCES {
        if let Ok(key) = user.open_subkey(path) {
            if let Some(data) = read_source(&key) {
                if !data.readings.is_empty() {
                    return data;
                }
                empty = Some(data);
            }
        }
    }
    empty.unwrap_or_else(|| unavailable(crate::i18n::text("Keine aktuellen HWiNFO-Temperaturdaten verfügbar.")))
}

pub fn spawn_reader(live: Arc<Mutex<crate::lcd::applets::Live>>) {
    std::thread::spawn(move || loop {
        // Query outside the LCD/UI lock so sensor access never stalls rendering
        // or the input event consumer. Reopen each time to recover after restart.
        let data = sample();
        if let Ok(mut live) = live.lock() {
            live.temperatures = data;
        } else {
            return;
        }
        std::thread::sleep(Duration::from_secs(1));
    });
}
