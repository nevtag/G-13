//! Native LCD applets shared by the hardware frame and GUI preview.
use super::{Framebuffer, LcdConfig, LcdModel};
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Applet {
    #[default]
    Status,
    Clock,
    Performance,
    Countdown,
    Stopwatch,
    Media,
    Temperatures,
}

impl Applet {
    pub const ALL: [Self; 7] = [
        Self::Status,
        Self::Clock,
        Self::Performance,
        Self::Countdown,
        Self::Stopwatch,
        Self::Media,
        Self::Temperatures,
    ];
    pub fn parse(s: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|a| a.as_str() == s.trim().to_ascii_lowercase())
    }
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Status => "status",
            Self::Clock => "clock",
            Self::Performance => "performance",
            Self::Countdown => "countdown",
            Self::Stopwatch => "stopwatch",
            Self::Media => "media",
            Self::Temperatures => "temperatures",
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Status => crate::i18n::text("Statusanzeige"),
            Self::Clock => crate::i18n::text("Uhr & Datum"),
            Self::Performance => crate::i18n::text("Systemauslastung"),
            Self::Countdown => "Countdown",
            Self::Stopwatch => crate::i18n::text("Stoppuhr"),
            Self::Media => crate::i18n::text("Medienanzeige"),
            Self::Temperatures => crate::i18n::text("Temperaturen"),
        }
    }
    pub fn description(self) -> &'static str {
        match self {
            Self::Status => crate::i18n::text("Aktives Profil und zuletzt betätigte Taste."),
            Self::Clock => crate::i18n::text("Lokale Uhrzeit mit Sekunden, Wochentag und Datum."),
            Self::Performance => crate::i18n::text("Aktuelle CPU-Auslastung und Arbeitsspeicherbelegung."),
            Self::Countdown => crate::i18n::text("Einstellbarer Timer mit Start, Pause und Zurücksetzen."),
            Self::Stopwatch => crate::i18n::text("Verstrichene Zeit mit Start, Pause und Zurücksetzen."),
            Self::Media => if cfg!(windows) { crate::i18n::text("Titel und Interpret der aktuellen Windows-Mediensitzung.") }
                else { crate::i18n::text("Titel und Interpret eines MPRIS-Medienprogramms über playerctl.") },
            Self::Temperatures => if cfg!(windows) { crate::i18n::text("Aktuelle Temperaturen der in HWiNFO freigegebenen Sensoren.") }
                else { crate::i18n::text("Aktuelle Temperaturen der Linux-Hardwaresensoren.") },
        }
    }
}

#[derive(Default)]
pub struct Timer {
    elapsed: Duration,
    started: Option<Duration>,
}
impl Timer {
    pub fn elapsed(&self, now: Duration) -> Duration {
        self.elapsed
            + self
                .started
                .map(|s| now.saturating_sub(s))
                .unwrap_or_default()
    }
    pub fn start(&mut self, now: Duration) {
        if self.started.is_none() {
            self.started = Some(now);
        }
    }
    pub fn pause(&mut self, now: Duration) {
        self.elapsed = self.elapsed(now);
        self.started = None;
    }
    pub fn reset(&mut self) {
        *self = Self::default();
    }
    pub fn running(&self) -> bool {
        self.started.is_some()
    }
}

#[derive(Clone, Copy)]
pub struct CpuTimes {
    pub idle: u64,
    pub kernel: u64,
    pub user: u64,
}
pub fn cpu_percent(before: CpuTimes, after: CpuTimes) -> Option<f64> {
    let total = after
        .kernel
        .checked_sub(before.kernel)?
        .checked_add(after.user.checked_sub(before.user)?)?;
    let idle = after.idle.checked_sub(before.idle)?;
    if total == 0 {
        return None;
    }
    Some(100.0 * total.saturating_sub(idle) as f64 / total as f64)
}

#[derive(Default, Clone)]
pub struct SystemData {
    pub cpu: Option<f64>,
    pub ram: Option<(u64, u64)>,
}

#[derive(Clone)]
pub struct TemperatureReading {
    pub sensor: String,
    pub label: String,
    pub celsius: f64,
}

impl TemperatureReading {
    pub fn short_label(&self) -> String {
        let label = self.label.to_lowercase();
        if label.contains("tctl/tdie") {
            "CPU Tctl/Tdie".into()
        } else if label.contains("cpu")
            && (label.contains("average") || label.contains("durchschnitt"))
        {
            crate::i18n::text("CPU Mittel").into()
        } else {
            self.label
                .replace(" (Tdie)", "")
                .replace("Temperature", "Temp.")
                .replace("Temperatur", "Temp.")
        }
    }
}

#[derive(Clone, Default)]
pub struct TemperatureData {
    pub readings: Vec<TemperatureReading>,
    pub status: String,
}
#[derive(Default, Clone)]
pub struct ClockData {
    pub time: String,
    pub date: String,
}
#[derive(Default, Clone)]
pub struct MediaData {
    pub title: String,
    pub artist: String,
    pub status: String,
}

pub struct Live {
    epoch: Instant,
    pub countdown: Timer,
    pub stopwatch: Timer,
    pub countdown_seconds: u32,
    pub system: SystemData,
    pub temperatures: TemperatureData,
    pub clock: ClockData,
    pub media: MediaData,
    pub frame: Framebuffer,
}
impl Default for Live {
    fn default() -> Self {
        Self {
            epoch: Instant::now(),
            countdown: Timer::default(),
            stopwatch: Timer::default(),
            countdown_seconds: 300,
            system: SystemData::default(),
            temperatures: TemperatureData::default(),
            clock: ClockData::default(),
            media: MediaData::default(),
            frame: Framebuffer::new(),
        }
    }
}
impl Live {
    pub fn now(&self) -> Duration {
        self.epoch.elapsed()
    }
    pub fn set_duration(&mut self, seconds: u32) {
        let seconds = seconds.clamp(1, 86_400);
        if self.countdown_seconds != seconds {
            self.countdown_seconds = seconds;
            self.countdown.reset();
        }
    }
    pub fn tick(&mut self, now: Duration) {
        let limit = Duration::from_secs(self.countdown_seconds.into());
        if self.countdown.elapsed(now) >= limit {
            self.countdown.elapsed = limit;
            self.countdown.started = None;
        }
    }
    pub fn remaining(&self, now: Duration) -> Duration {
        Duration::from_secs(self.countdown_seconds.into())
            .saturating_sub(self.countdown.elapsed(now))
    }
}

pub fn duration_text(seconds: u64) -> String {
    format!(
        "{:02}:{:02}:{:02}",
        (seconds / 3600).min(99),
        (seconds / 60) % 60,
        seconds % 60
    )
}
fn centered(fb: &mut Framebuffer, y: i32, text: &str, scale: i32) {
    fb.draw_text(
        ((super::LCD_W as i32 - super::text_width(text, scale)) / 2).max(0),
        y,
        text,
        scale,
    );
}
fn line(fb: &mut Framebuffer, y: i32, text: &str) {
    let ascii = text
        .replace('ä', "ae")
        .replace('ö', "oe")
        .replace('ü', "ue")
        .replace('ß', "ss");
    fb.draw_text(2, y, &super::sanitize(&super::truncate(&ascii, 26)), 1);
}
fn bar(fb: &mut Framebuffer, y: i32, percent: Option<f64>) {
    if let Some(p) = percent {
        fb.fill_rect(
            2,
            y,
            (156.0 * p.clamp(0.0, 100.0) / 100.0).round() as i32,
            8,
            true,
        );
    }
}

pub fn render(model: &LcdModel, cfg: &LcdConfig, live: &Live, now: Duration) -> Framebuffer {
    if cfg.applet == Applet::Status {
        return super::render(model, cfg);
    }
    let mut fb = Framebuffer::new();
    match cfg.applet {
        Applet::Clock => {
            centered(&mut fb, 1, crate::i18n::text("UHR & DATUM"), 1);
            centered(&mut fb, 12, &live.clock.time, 2);
            centered(&mut fb, 34, &live.clock.date, 1);
        }
        Applet::Performance => {
            line(
                &mut fb,
                1,
                &live
                    .system
                    .cpu
                    .map(|p| format!("CPU  {p:.0} %"))
                    .unwrap_or_else(|| "CPU  --".into()),
            );
            bar(&mut fb, 11, live.system.cpu);
            let ram_percent = live
                .system
                .ram
                .map(|(used, total)| 100.0 * used as f64 / total.max(1) as f64);
            line(
                &mut fb,
                23,
                &live
                    .system
                    .ram
                    .map(|(used, total)| {
                        format!(
                            "RAM  {:.1}/{:.1} GB",
                            used as f64 / 1_073_741_824.0,
                            total as f64 / 1_073_741_824.0
                        )
                    })
                    .unwrap_or_else(|| "RAM  --".into()),
            );
            bar(&mut fb, 33, ram_percent);
        }
        Applet::Temperatures => {
            if live.temperatures.readings.is_empty() {
                line(&mut fb, 7, crate::i18n::text("Keine Temperaturdaten"));
                line(&mut fb, 23, if cfg!(windows) { crate::i18n::text("HWiNFO: Sensoren pruefen") } else { crate::i18n::text("Linux-Sensoren pruefen") });
            } else {
                for (row, reading) in live.temperatures.readings.iter().take(4).enumerate() {
                    let label = super::truncate(&super::sanitize(&reading.short_label()), 18);
                    line(&mut fb, 1 + row as i32 * 11, &label);
                    let value = format!("{:.1} C", reading.celsius);
                    fb.draw_text(
                        158 - super::text_width(&value, 1),
                        1 + row as i32 * 11,
                        &value,
                        1,
                    );
                }
            }
        }
        Applet::Countdown | Applet::Stopwatch => {
            let countdown = cfg.applet == Applet::Countdown;
            let (seconds, running) = if countdown {
                let remaining = live.remaining(now);
                (
                    remaining.as_secs() + u64::from(remaining.subsec_nanos() > 0),
                    live.countdown.running(),
                )
            } else {
                (
                    live.stopwatch.elapsed(now).as_secs(),
                    live.stopwatch.running(),
                )
            };
            centered(
                &mut fb,
                1,
                if countdown { "COUNTDOWN" } else { crate::i18n::text("STOPPUHR") },
                1,
            );
            centered(&mut fb, 13, &duration_text(seconds), 2);
            centered(
                &mut fb,
                35,
                if countdown && seconds == 0 {
                    crate::i18n::text("ABGELAUFEN")
                } else if running {
                    crate::i18n::text("LAEUFT")
                } else {
                    crate::i18n::text("PAUSIERT")
                },
                1,
            );
        }
        Applet::Media => {
            line(&mut fb, 0, crate::i18n::text("MEDIEN"));
            fb.draw_hline(0, 9, 160);
            line(&mut fb, 13, &live.media.title);
            line(&mut fb, 23, &live.media.artist);
            line(&mut fb, 35, &live.media.status);
        }
        Applet::Status => {}
    }
    fb
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn selection_roundtrips_and_unknown_values_fail() {
        for applet in Applet::ALL {
            assert_eq!(Applet::parse(applet.as_str()), Some(applet));
        }
        assert_eq!(Applet::parse("unknown"), None);
    }
    #[test]
    fn timers_resume_without_counting_paused_time_and_reset_stops() {
        let mut t = Timer::default();
        t.start(Duration::from_secs(10));
        assert_eq!(t.elapsed(Duration::from_secs(14)), Duration::from_secs(4));
        t.pause(Duration::from_secs(15));
        assert_eq!(t.elapsed(Duration::from_secs(50)), Duration::from_secs(5));
        t.start(Duration::from_secs(60));
        t.start(Duration::from_secs(61)); // repeated start must not lose time
        assert_eq!(t.elapsed(Duration::from_secs(63)), Duration::from_secs(8));
        t.reset();
        assert!(!t.running());
        assert_eq!(t.elapsed(Duration::from_secs(99)), Duration::ZERO);
    }
    #[test]
    fn cpu_usage_excludes_idle_already_included_in_kernel_time() {
        let before = CpuTimes {
            idle: 100,
            kernel: 200,
            user: 300,
        };
        let after = CpuTimes {
            idle: 150,
            kernel: 260,
            user: 340,
        };
        assert_eq!(cpu_percent(before, after), Some(50.0));
        assert_eq!(cpu_percent(before, before), None);
        assert_eq!(cpu_percent(after, before), None);
    }

    #[test]
    fn countdown_stops_at_zero_and_duration_changes_reset_only_countdown() {
        let mut live = Live::default();
        live.set_duration(5);
        live.countdown.start(Duration::from_secs(10));
        live.stopwatch.start(Duration::from_secs(10));
        live.tick(Duration::from_secs(16));
        assert_eq!(live.remaining(Duration::from_secs(20)), Duration::ZERO);
        assert!(!live.countdown.running());
        assert_eq!(
            live.stopwatch.elapsed(Duration::from_secs(20)),
            Duration::from_secs(10)
        );
        live.set_duration(90);
        assert_eq!(
            live.remaining(Duration::from_secs(20)),
            Duration::from_secs(90)
        );
        assert!(live.stopwatch.running());
    }

    #[test]
    fn selected_applets_render_distinct_frames_and_status_is_unchanged() {
        let mut live = Live::default();
        live.clock = ClockData {
            time: "13:24:56".into(),
            date: "MI  04.11.2026".into(),
        };
        live.system = SystemData {
            cpu: Some(42.0),
            ram: Some((8_589_934_592, 17_179_869_184)),
        };
        live.media = MediaData {
            title: "Ein sehr langer Titel mit Umlauten üöä".into(),
            artist: "Interpret".into(),
            status: "Wiedergabe".into(),
        };
        let model = LcdModel {
            mode: super::super::Mode::DryRun,
            slot: crate::protocol::MKey::M1,
            filename: Some("profil".into()),
            display_name: None,
            last: None,
            clock: None,
        };
        let mut cfg = LcdConfig::default();
        assert_eq!(
            render(&model, &cfg, &live, Duration::ZERO).pack(),
            super::super::render(&model, &cfg).pack()
        );
        let mut frames = std::collections::HashSet::new();
        for applet in Applet::ALL {
            cfg.applet = applet;
            let frame = render(&model, &cfg, &live, Duration::ZERO).pack();
            assert_eq!(frame[0], 3);
            assert!(frame[32..].iter().any(|&b| b != 0));
            assert!(frames.insert(frame), "duplicate frame: {applet:?}");
        }
        cfg.applet = Applet::Clock;
        let before = render(&model, &cfg, &live, Duration::ZERO).pack();
        live.clock.time = "13:24:57".into();
        assert_ne!(before, render(&model, &cfg, &live, Duration::ZERO).pack());
    }
}
