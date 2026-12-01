# Display applets

Open **Display** and select an **Applet**. Selection and display settings are
saved automatically in `[lcd]`; existing configurations default to `status`.
The display page and device artwork use the same rendered frame as USB output.

| Selection | Configuration value | Content |
|---|---|---|
| Statusanzeige | `status` | Existing profile and key-activity display |
| Uhr & Datum | `clock` | Local time with seconds, weekday and date |
| Systemauslastung | `performance` | CPU utilization and physical RAM usage |
| Countdown | `countdown` | Configurable 1–86400 seconds; start/pause/reset |
| Stoppuhr | `stopwatch` | Elapsed time; start/pause/reset |
| Medienanzeige | `media` | Current Windows media session title, artist and playback state |
| Temperaturen | `temperatures` | Live temperature readings published by HWiNFO Gadget |

The performance display uses two rows with CPU/RAM values and solid, borderless
bars. It has no applet title on the LCD, leaving the full height for the readings.

The round display button opens the profile list. Press it again to advance to
performance or temperatures. The fourth softkey returns to the previous applet.
The hardware switch applies to the running session, including dry-run mode; it
does not write profiles or reset held keys. The applet dropdown saves the startup
selection as before.

Temperatures are read once per second from the current user's existing
`Software\HWiNFO64\VSB` (or `HWiNFO32\VSB`) registry output. HWiNFO must be running
and publishing the desired sensors under **Sensor Settings → HWiNFO Gadget**.
The app does not install drivers or change HWiNFO settings. The LCD shows the first
four published temperature readings in their Gadget order; the app shows all of
them with the device name in a tooltip. Fahrenheit output is converted to Celsius.
Missing or invalid readings are omitted, and registry output older than 30 seconds
is treated as unavailable, rather than displaying stale temperatures as current.
The source currently configured on this machine exposes three CPU temperatures;
GPU or other readings appear when they are also enabled for Gadget output.

Protocol reference: [G13 display-cycle button BD, byte 6 bit 0](https://github.com/ecraven/g13/blob/master/g13_keys.cc).
Sensor source: [HWiNFO Gadget registry reporting](https://www.hwinfo.com/forum/threads/hwinfo-gadget-not-writing-to-registry.10618/).

Timers continue across page/applet switches while this application runs. Full
application exit stops them; running timer state is not persisted. Changing the
countdown duration resets that timer. Status display customization is retained
when another applet is selected. The headless driver also honors the saved applet.

These are native implementations, not the installed Logitech applet executables.
Launching arbitrary original LGS applets requires a separate LCD SDK compatibility
layer. The original local Clock/Countdown/Media executables were inspected but
neither changed nor launched by this feature.

Windows data sources are isolated in `src/injector/display_data.rs`. CPU/RAM are
sampled once per second. The media reader runs separately, keeping WinRT queries
off the GUI and LCD rendering threads. Players must publish a Windows media
session; an empty session is shown as **Keine aktive Wiedergabe**.

API references: [GetSystemTimes](https://learn.microsoft.com/en-us/windows/win32/api/processthreadsapi/nf-processthreadsapi-getsystemtimes)
(kernel time includes idle time), [GlobalMemoryStatusEx](https://learn.microsoft.com/en-us/windows/win32/api/sysinfoapi/nf-sysinfoapi-globalmemorystatusex),
and [Windows media sessions](https://devblogs.microsoft.com/oldnewthing/20231108-00/?p=108980/).

Validation: `cargo test --locked`. The opt-in, read-only Windows smoke test is
`cargo test --locked windows_display_data_smoke -- --ignored --nocapture` in an
interactive user session. Start the display page with `g13-driver.exe --display`.
