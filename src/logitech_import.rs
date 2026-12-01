//! Convert stored Logitech commands into editable application profiles.
use crate::{
    config::{Profile, RawConfig, RawJoystick, RawMeta},
    injector::{key_map::build_key_map, KeyCombo},
    readout::{LogitechMacro, LogitechProfile},
};
use anyhow::{Context, Result};
use std::collections::{HashMap, HashSet};

fn token(value: &str) -> String {
    match value.trim().to_ascii_uppercase().as_str() {
        "LCTRL" | "LCONTROL" | "CONTROL" => "ctrl".into(),
        "LSHIFT" => "shift".into(),
        "LALT" => "alt".into(),
        "LWIN" | "LWINDOWS" => "win".into(),
        "SPACEBAR" => "space".into(),
        "ESCAPE" => "esc".into(),
        "PRTSC" | "SYSRQ" => "printscreen".into(),
        "PGUP" => "pageup".into(),
        "PGDN" => "pagedown".into(),
        _ => value.trim().to_ascii_lowercase(),
    }
}

fn command(action: &LogitechMacro) -> Result<String> {
    anyhow::ensure!(
        action.kind == "keystroke",
        "Befehlstyp '{}' wird noch nicht unterstützt",
        action.kind
    );
    let mut parts = Vec::new();
    for modifier in &action.modifiers {
        let value = token(modifier);
        anyhow::ensure!(
            matches!(value.as_str(), "ctrl" | "shift" | "alt" | "win" | "windows"),
            "Unbekannter Modifikator: {modifier}"
        );
        if !parts.contains(&value) {
            parts.push(value);
        }
    }
    for key in &action.keys {
        let value = token(key);
        anyhow::ensure!(!value.is_empty(), "Leerer Tastencode");
        if !parts.contains(&value) {
            parts.push(value);
        }
    }
    let binding = parts.join("+");
    let combo = KeyCombo::parse(&binding)?;
    if let Some(key) = &combo.key {
        anyhow::ensure!(
            build_key_map().contains_key(key),
            "Unbekannter Tastencode: {key}"
        );
    }
    Ok(binding)
}

/// Validate every assignment before any profile is written. Names are labels,
/// never substitutes for the actual stored key codes.
pub fn convert(source: &LogitechProfile) -> Result<[Profile; 3]> {
    anyhow::ensure!(
        !source.assignments.is_empty(),
        "Keine G13-Belegungen gefunden"
    );
    let mut modes: [RawConfig; 3] = std::array::from_fn(|i| RawConfig {
        actions: HashMap::new(), joystick_actions: HashMap::new(),
        meta: Some(RawMeta {
            name: Some(format!("{} · M{}", source.name, i + 1)),
            ..Default::default()
        }),
        keys: HashMap::new(),
        joystick: None,
        repeat: HashMap::new(),
        labels: HashMap::new(),
    });
    let mut seen = HashSet::new();
    for assignment in &source.assignments {
        anyhow::ensure!(
            (1..=3).contains(&assignment.mode),
            "Unbekannter Modus: M{}",
            assignment.mode
        );
        anyhow::ensure!(
            seen.insert((assignment.mode, &assignment.control)),
            "Doppelte Belegung: M{} {}",
            assignment.mode,
            assignment.control
        );
        let action = source
            .macros
            .get(&assignment.macro_id)
            .context("Logitech-Befehl fehlt")?;
        let binding = command(action).with_context(|| {
            format!(
                "M{} {} ({})",
                assignment.mode, assignment.control, action.name
            )
        })?;
        let profile = &mut modes[(assignment.mode - 1) as usize];
        let direction = match assignment.control.as_str() {
            "G26" => Some("up"),
            "G27" => Some("right"),
            "G28" => Some("down"),
            "G29" => Some("left"),
            _ => None,
        };
        if let Some(direction) = direction {
            anyhow::ensure!(
                build_key_map().contains_key(&binding),
                "M{} {}: Joystick-Kombination '{}' wird noch nicht unterstützt",
                assignment.mode,
                assignment.control,
                binding
            );
            let joystick = profile.joystick.get_or_insert_with(|| RawJoystick {
                mode: None,
                deadzone: None,
                up: None,
                down: None,
                left: None,
                right: None,
                labels: Some(HashMap::new()),
                repeat: None,
            });
            match direction {
                "up" => joystick.up = Some(binding),
                "right" => joystick.right = Some(binding),
                "down" => joystick.down = Some(binding),
                _ => joystick.left = Some(binding),
            }
            joystick
                .labels
                .as_mut()
                .unwrap()
                .insert(direction.into(), action.name.clone());
        } else {
            let key = match assignment.control.as_str() {
                "G23" => "Btn1",
                "G24" => "Btn2",
                "G25" => "Stick",
                other => other,
            };
            profile.keys.insert(key.into(), binding);
            profile.labels.insert(key.into(), action.name.clone());
        }
    }
    let [m1, m2, m3] = modes;
    Ok([
        Profile::from_raw(m1)?,
        Profile::from_raw(m2)?,
        Profile::from_raw(m3)?,
    ])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{config::JoystickDir, protocol::G13Key, readout::parse_logitech};
    use std::path::Path;

    fn source() -> LogitechProfile {
        parse_logitech(r#"<profiles><profile name="Standardprofil"><macros>
          <macro guid="a" name="STRG + 2"><keystroke><key value="2"/><modifier value="LCTRL"/></keystroke></macro>
          <macro guid="b" name="X"><keystroke><key value="Q"/></keystroke></macro>
          <macro guid="c" name="Sprint"><keystroke><key value="LSHIFT"/></keystroke></macro>
          <macro guid="d" name="springen"><keystroke><key value="LEFT"/></keystroke></macro>
          <macro guid="e" name="Space"><keystroke><key value="SPACEBAR"/></keystroke></macro>
          <macro guid="f" name="8"><keystroke><key value="8"/></keystroke></macro>
          </macros><assignments devicecategory="Logitech.Gaming.LeftHandedController">
          <assignment shiftstate="1" contextid="G2" macroguid="a"/>
          <assignment shiftstate="1" contextid="G17" macroguid="b"/>
          <assignment shiftstate="1" contextid="G15" macroguid="c"/>
          <assignment shiftstate="1" contextid="G26" macroguid="d"/>
          <assignment shiftstate="1" contextid="G25" macroguid="f"/>
          <assignment shiftstate="2" contextid="G2" macroguid="e"/>
          <assignment shiftstate="3" contextid="G24" macroguid="b"/>
          </assignments></profile></profiles>"#,Path::new("source.xml")).unwrap().remove(0)
    }

    #[test]
    fn logitech_import_preserves_modes_labels_modifiers_and_joystick() {
        let modes = convert(&source()).unwrap();
        assert_eq!(modes[0].get_binding(G13Key::G2), Some("ctrl+2"));
        assert_eq!(modes[0].get_binding(G13Key::G17), Some("q"));
        assert_eq!(modes[0].label(G13Key::G17), Some("X"));
        assert_eq!(modes[0].get_binding(G13Key::G15), Some("shift"));
        assert_eq!(modes[0].get_binding(G13Key::Stick), Some("8"));
        assert_eq!(modes[0].joystick().unwrap().up.as_deref(), Some("left"));
        assert_eq!(modes[0].joystick_label(JoystickDir::Up), Some("springen"));
        assert_eq!(modes[1].get_binding(G13Key::G2), Some("space"));
        assert_eq!(modes[2].get_binding(G13Key::Btn2), Some("q"));
        assert!(modes[2].get_binding(G13Key::G2).is_none());
    }

    #[test]
    fn logitech_import_rejects_unsupported_actions_and_unknown_keys() {
        let mut p = source();
        p.macros.get_mut("a").unwrap().kind = "multikey".into();
        assert!(convert(&p).is_err());
        let mut p = source();
        p.macros.get_mut("a").unwrap().keys = vec!["UNKNOWN".into()];
        assert!(convert(&p).is_err());
        let mut p = source();
        p.assignments[0].control = "G99".into();
        assert!(convert(&p).is_err());
    }
}
