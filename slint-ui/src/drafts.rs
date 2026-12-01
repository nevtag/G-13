use crate::{
    config::{JoystickDir, Profile},
    protocol::G13Key,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    Key(G13Key),
    Joy(JoystickDir),
}

pub const KEYS: [G13Key; 29] = [
    G13Key::G1,
    G13Key::G2,
    G13Key::G3,
    G13Key::G4,
    G13Key::G5,
    G13Key::G6,
    G13Key::G7,
    G13Key::G8,
    G13Key::G9,
    G13Key::G10,
    G13Key::G11,
    G13Key::G12,
    G13Key::G13,
    G13Key::G14,
    G13Key::G15,
    G13Key::G16,
    G13Key::G17,
    G13Key::G18,
    G13Key::G19,
    G13Key::G20,
    G13Key::G21,
    G13Key::G22,
    G13Key::M1,
    G13Key::M2,
    G13Key::M3,
    G13Key::MR,
    G13Key::Btn1,
    G13Key::Btn2,
    G13Key::Stick,
];
pub const DIRS: [JoystickDir; 4] = [
    JoystickDir::Up,
    JoystickDir::Down,
    JoystickDir::Left,
    JoystickDir::Right,
];

pub fn target(id: &str) -> Option<Target> {
    KEYS.into_iter()
        .find(|k| format!("{k:?}") == id)
        .map(Target::Key)
        .or_else(|| {
            DIRS.into_iter()
                .find(|d| format!("{d:?}") == id)
                .map(Target::Joy)
        })
}

pub fn binding(profile: &Profile, target: Target) -> String {
    match target {
        Target::Key(k) => profile.get_binding(k),
        Target::Joy(d) => profile.joystick().and_then(|j| match d {
            JoystickDir::Up => j.up.as_deref(),
            JoystickDir::Down => j.down.as_deref(),
            JoystickDir::Left => j.left.as_deref(),
            JoystickDir::Right => j.right.as_deref(),
        }),
    }
    .unwrap_or_default()
    .into()
}
pub fn label(profile: &Profile, target: Target) -> String {
    match target {
        Target::Key(k) => profile.label(k),
        Target::Joy(d) => profile.joystick_label(d),
    }
    .unwrap_or_default()
    .into()
}
pub fn repeated(profile: &Profile, target: Target) -> bool {
    match target {
        Target::Key(k) => profile.repeats(k),
        Target::Joy(d) => profile.joystick_repeats(d),
    }
}
pub fn update(
    profile: &mut Profile,
    target: Target,
    binding: Option<String>,
    label: Option<String>,
    repeat: Option<bool>,
) {
    match target {
        Target::Key(k) => {
            if let Some(value) = binding {
                let mut values = profile.bindings().clone();
                if value.trim().is_empty() {
                    values.remove(&k);
                } else {
                    values.insert(k, value.trim().to_lowercase());
                }
                profile.set_bindings(values);
            }
            if let Some(value) = label {
                let mut labels = KEYS
                    .into_iter()
                    .filter_map(|key| profile.label(key).map(|v| (key, v.to_string())))
                    .collect::<std::collections::HashMap<_, _>>();
                labels.insert(k, value);
                profile.set_labels(labels);
            }
            if let Some(value) = repeat {
                let mut values = KEYS
                    .into_iter()
                    .map(|key| (key, profile.repeats(key)))
                    .collect::<std::collections::HashMap<_, _>>();
                values.insert(k, value);
                profile.set_repeat(values);
            }
        }
        Target::Joy(d) => {
            if let Some(value) = binding {
                let mut j = profile
                    .joystick()
                    .cloned()
                    .unwrap_or(crate::config::JoystickConfig {
                        up: None,
                        down: None,
                        left: None,
                        right: None,
                    });
                let value = if value.trim().is_empty() {
                    None
                } else {
                    Some(value.trim().to_lowercase())
                };
                match d {
                    JoystickDir::Up => j.up = value,
                    JoystickDir::Down => j.down = value,
                    JoystickDir::Left => j.left = value,
                    JoystickDir::Right => j.right = value,
                }
                profile.set_joystick(Some(j));
            }
            if let Some(value) = label {
                let mut labels = DIRS
                    .into_iter()
                    .filter_map(|dir| profile.joystick_label(dir).map(|v| (dir, v.to_string())))
                    .collect::<std::collections::HashMap<_, _>>();
                labels.insert(d, value);
                profile.set_joystick_labels(labels);
            }
            if let Some(value) = repeat {
                let mut values = DIRS
                    .into_iter()
                    .map(|dir| (dir, profile.joystick_repeats(dir)))
                    .collect::<std::collections::HashMap<_, _>>();
                values.insert(d, value);
                profile.set_joystick_repeat(values);
            }
        }
    }
}

pub fn valid(text: &str, target: Target) -> bool {
    if text.trim().is_empty() {
        return true;
    }
    let map = crate::injector::key_map::build_key_map();
    if matches!(target, Target::Joy(_)) {
        return map.contains_key(&text.trim().to_ascii_lowercase());
    }
    crate::injector::KeyCombo::parse(text).is_ok_and(|c| c.key.is_none_or(|k| map.contains_key(&k)))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn draft_edits_preserve_other_keys_modes_and_original() {
        let original = Profile::from_raw(
            toml::from_str(
                "[keys]\nG1='esc'\nM1='f5'\n[labels]\nG1='ESC'\n[joystick]\nup='w'\ndown='s'\n",
            )
            .unwrap(),
        )
        .unwrap();
        let mut draft = original.clone();
        update(
            &mut draft,
            Target::Key(G13Key::G1),
            Some("ctrl+2".into()),
            Some("Aktion".into()),
            Some(true),
        );
        assert_eq!(binding(&draft, Target::Key(G13Key::G1)), "ctrl+2");
        assert_eq!(label(&draft, Target::Key(G13Key::G1)), "Aktion");
        assert!(repeated(&draft, Target::Key(G13Key::G1)));
        update(
            &mut draft,
            Target::Joy(JoystickDir::Up),
            Some("left".into()),
            Some("Springen".into()),
            Some(true),
        );
        assert_eq!(binding(&draft, Target::Joy(JoystickDir::Up)), "left");
        assert_eq!(label(&draft, Target::Joy(JoystickDir::Up)), "Springen");
        assert_eq!(binding(&draft, Target::Joy(JoystickDir::Down)), "s");
        assert_eq!(binding(&draft, Target::Key(G13Key::M1)), "f5");
        assert_eq!(binding(&original, Target::Key(G13Key::G1)), "esc");
    }
    #[test]
    fn all_controls_and_joystick_validation_match_driver() {
        for k in KEYS {
            assert_eq!(target(&format!("{k:?}")), Some(Target::Key(k)));
        }
        for d in DIRS {
            assert_eq!(target(&format!("{d:?}")), Some(Target::Joy(d)));
        }
        assert!(target("G99").is_none());
        assert!(valid("ctrl+2", Target::Key(G13Key::G1)));
        assert!(!valid("ctrl+2", Target::Joy(JoystickDir::Up)));
        assert!(!valid("unknown", Target::Key(G13Key::G1)));
    }
}
