//! Persisted actions shared by the editor and the non-blocking input scheduler.
use crate::injector::{key_map::build_key_map, KeyCombo};
use anyhow::{bail, Result};
use serde::{Deserialize, Serialize};

pub const MAX_PAUSE_MS: u64 = 3_600_000;
pub const MAX_STEPS: usize = 256;
pub const MIN_DOUBLE_MS: u64 = 50;
pub const MAX_DOUBLE_MS: u64 = 2_000;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum BindingAction {
    Key {
        keys: String,
    },
    Macro {
        #[serde(default)]
        steps: Vec<MacroStep>,
        #[serde(default)]
        loop_while_held: bool,
    },
}
impl Default for BindingAction {
    fn default() -> Self {
        Self::Key {
            keys: String::new(),
        }
    }
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MacroStep {
    pub keys: String,
    #[serde(default)]
    pub pause_ms: u64,
}
impl Default for MacroStep {
    fn default() -> Self {
        Self {
            keys: String::new(),
            pause_ms: 100,
        }
    }
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DoubleClick {
    #[serde(default = "enabled_by_default", skip_serializing_if = "is_enabled")]
    pub enabled: bool,
    pub window_ms: u64,
    pub action: BindingAction,
}
fn enabled_by_default() -> bool {
    true
}
fn is_enabled(value: &bool) -> bool {
    *value
}
impl Default for DoubleClick {
    fn default() -> Self {
        Self {
            enabled: true,
            window_ms: 250,
            action: BindingAction::default(),
        }
    }
}
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Binding {
    #[serde(default)]
    pub action: BindingAction,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub double_click: Option<DoubleClick>,
}
impl Binding {
    pub fn key(keys: impl Into<String>) -> Self {
        Self {
            action: BindingAction::Key { keys: keys.into() },
            double_click: None,
        }
    }
    pub fn is_empty(&self) -> bool {
        self.action.is_empty() && !self.double_click.as_ref().is_some_and(|d| d.enabled)
    }
    pub fn validate(&self) -> Result<()> {
        self.action.validate()?;
        if let Some(double) = self.double_click.as_ref().filter(|d| d.enabled) {
            if !(MIN_DOUBLE_MS..=MAX_DOUBLE_MS).contains(&double.window_ms) {
                bail!(
                    crate::tr_format!("Doppelklick-Zeit muss zwischen {MIN_DOUBLE_MS} und {MAX_DOUBLE_MS} ms liegen.", "Double-click time must be between {MIN_DOUBLE_MS} and {MAX_DOUBLE_MS} ms.")
                );
            }
            if double.action.is_empty() {
                bail!(crate::tr_format!("Bitte eine Doppelklick-Aktion festlegen.", "Please choose a double-click action."));
            }
            double.action.validate()?;
        }
        Ok(())
    }
}
impl BindingAction {
    pub fn is_empty(&self) -> bool {
        matches!(self, Self::Key { keys } if keys.trim().is_empty())
    }
    pub fn summary(&self) -> String {
        match self {
            Self::Key { keys } => keys.clone(),
            Self::Macro {
                steps,
                loop_while_held,
            } => crate::tr_format!(
                "Makro · {}{}", "Macro · {}{}",
                steps.len(),
                if *loop_while_held { " ↻" } else { "" }
            ),
        }
    }
    pub fn validate(&self) -> Result<()> {
        let valid = build_key_map();
        let check = |keys: &str| -> Result<()> {
            let combo = KeyCombo::parse(keys)?;
            if combo.key.as_ref().is_some_and(|k| !valid.contains_key(k)) {
                bail!(crate::tr_format!("Unbekannte Taste: {keys}", "Unknown key: {keys}"));
            }
            Ok(())
        };
        match self {
            Self::Key { keys } if keys.trim().is_empty() => Ok(()),
            Self::Key { keys } => check(keys),
            Self::Macro { steps, .. } => {
                if steps.is_empty() || steps.len() > MAX_STEPS {
                    bail!(crate::tr_format!("Ein Makro benötigt 1 bis {MAX_STEPS} Schritte.", "A macro requires 1 to {MAX_STEPS} steps."));
                }
                for (i, step) in steps.iter().enumerate() {
                    check(&step.keys).map_err(|e| anyhow::anyhow!(crate::tr_format!("Schritt {}: {e}", "Step {}: {e}", i + 1)))?;
                    if step.pause_ms > MAX_PAUSE_MS {
                        bail!(crate::tr_format!("Pause in Schritt {} ist zu lang.", "Pause in step {} is too long.", i + 1));
                    }
                }
                Ok(())
            }
        }
    }
}
