//! Non-blocking, clock-driven actions. No sleeps or worker threads per macro.
use crate::config::{
    actions::{Binding, BindingAction, MacroStep},
    AutoRepeat, JoystickDir,
};
use crate::injector::{
    key_map::{build_key_map, tap_only_keys},
    KeyCombo, KeyInjector, Modifier,
};
use crate::protocol::G13Key;
use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(super) enum Trigger {
    Key(G13Key),
    Joystick(JoystickDir),
}
struct ClickWindow {
    action: BindingAction,
    deadline: Instant,
    timing: AutoRepeat,
    released: bool,
}
struct Held {
    combo: KeyCombo,
    simple: bool,
    next_repeat: Instant,
    interval: Duration,
}
struct Run {
    trigger: Trigger,
    steps: Vec<MacroStep>,
    index: usize,
    due: Instant,
    looping: bool,
}

pub(super) struct Engine {
    output: Output,
    pressed: HashSet<Trigger>,
    click_windows: HashMap<Trigger, ClickWindow>,
    held: HashMap<Trigger, Held>,
    runs: Vec<Run>,
    media: HashSet<String>,
}
impl Engine {
    pub fn new(injector: Box<dyn KeyInjector>) -> Self {
        Self {
            output: Output::new(injector),
            pressed: HashSet::new(),
            click_windows: HashMap::new(),
            held: HashMap::new(),
            runs: Vec::new(),
            media: tap_only_keys(),
        }
    }
    pub fn down(&mut self, trigger: Trigger, binding: Binding, timing: AutoRepeat, now: Instant) {
        if self.pressed.contains(&trigger) {
            return; // Ignore duplicate HID down edges; they are not double clicks.
        }
        self.pressed.insert(trigger);
        if let Some(first) = self.click_windows.remove(&trigger) {
            if first.released && now < first.deadline {
                self.start(trigger, first.action, first.timing, now);
                return;
            }
        }
        if binding.is_empty() {
            return;
        }
        if let Err(error) = binding.validate() {
            log::warn!("{trigger:?}: {error:#}");
            return;
        }
        if let Some(double) = binding
            .double_click
            .as_ref()
            .filter(|double| double.enabled)
        {
            self.click_windows.insert(
                trigger,
                ClickWindow {
                    action: double.action.clone(),
                    deadline: now + Duration::from_millis(double.window_ms),
                    timing,
                    released: false,
                },
            );
        }
        // The click window only recognizes a possible second press. It never
        // delays, suppresses, or replays the first action.
        self.start(trigger, binding.action, timing, now);
    }
    pub fn up(&mut self, trigger: Trigger, _now: Instant) {
        self.pressed.remove(&trigger);
        if let Some(first) = self.click_windows.get_mut(&trigger) {
            first.released = true;
        }
        if let Some(held) = self.held.remove(&trigger) {
            self.output.release(&held.combo, held.simple);
        }
        self.runs
            .retain(|run| run.trigger != trigger || !run.looping);
    }
    fn start(&mut self, trigger: Trigger, action: BindingAction, timing: AutoRepeat, now: Instant) {
        match action {
            BindingAction::Key { keys } => {
                if keys.trim().is_empty() {
                    return;
                }
                let combo = match KeyCombo::parse(&keys) {
                    Ok(c) => c,
                    Err(e) => {
                        log::warn!("{e}");
                        return;
                    }
                };
                let media = combo.key.as_ref().is_some_and(|k| self.media.contains(k));
                if media || !self.pressed.contains(&trigger) {
                    self.output.tap(&combo, media);
                } else {
                    let simple =
                        matches!(trigger, Trigger::Joystick(_)) && combo.modifiers.is_empty();
                    if self.output.acquire(&combo, simple) {
                        self.held.insert(
                            trigger,
                            Held {
                                combo,
                                simple,
                                next_repeat: now + Duration::from_millis(timing.delay_ms),
                                interval: Duration::from_millis(timing.interval_ms.max(1)),
                            },
                        );
                    }
                }
            }
            BindingAction::Macro {
                steps,
                loop_while_held,
            } => {
                if steps.is_empty() || (loop_while_held && !self.pressed.contains(&trigger)) {
                    return;
                }
                // Re-triggering a running one-shot restarts it, never stacks unbounded jobs.
                self.runs.retain(|r| r.trigger != trigger);
                self.runs.push(Run {
                    trigger,
                    steps,
                    index: 0,
                    due: now,
                    looping: loop_while_held,
                });
                self.advance_macros(now);
            }
        }
    }
    pub fn tick(&mut self, now: Instant) {
        self.click_windows.retain(|_, first| now < first.deadline);
        self.advance_macros(now);
        for held in self.held.values_mut() {
            if now >= held.next_repeat {
                if let Some(key) = &held.combo.key {
                    self.output.repeat(key);
                }
                // Never replay a backlog after a stall (or suspend/resume).
                held.next_repeat = now + held.interval;
            }
        }
    }
    fn advance_macros(&mut self, now: Instant) {
        for run in &mut self.runs {
            let mut budget = 64;
            while now >= run.due && run.index < run.steps.len() && budget > 0 {
                budget -= 1;
                let step = &run.steps[run.index];
                if let Ok(combo) = KeyCombo::parse(&step.keys) {
                    let media = combo.key.as_ref().is_some_and(|k| self.media.contains(k));
                    self.output.tap(&combo, media);
                }
                run.index += 1;
                run.due = now + Duration::from_millis(step.pause_ms);
                if run.index == run.steps.len()
                    && run.looping
                    && self.pressed.contains(&run.trigger)
                {
                    run.index = 0;
                    // Even a zero-pause loop yields to HID releases and other keys.
                    run.due = now + Duration::from_millis(step.pause_ms.max(1));
                    break;
                }
            }
        }
        self.runs.retain(|r| r.index < r.steps.len());
    }
    pub fn cancel_advanced(&mut self) {
        self.click_windows.clear();
        self.runs.clear();
    }
    pub fn release_all(&mut self) {
        self.click_windows.clear();
        self.runs.clear();
        self.pressed.clear();
        for (_, held) in self.held.drain() {
            self.output.release(&held.combo, held.simple);
        }
    }
}

/// Count owners of every output key (including aliases and modifiers). Finishing
/// a macro or another binding must not lift Shift/W held by a different G13 key.
struct Output {
    injector: Box<dyn KeyInjector>,
    owners: HashMap<u16, usize>,
    key_map: HashMap<String, u16>,
}
impl Output {
    fn new(injector: Box<dyn KeyInjector>) -> Self {
        Self {
            injector,
            owners: HashMap::new(),
            key_map: build_key_map(),
        }
    }
    fn modifier_id(m: &Modifier) -> u16 {
        match m {
            Modifier::Ctrl | Modifier::LeftCtrl => 0xa2,
            Modifier::RightCtrl => 0xa3,
            Modifier::Shift | Modifier::LeftShift => 0xa0,
            Modifier::RightShift => 0xa1,
            Modifier::Alt | Modifier::LeftAlt => 0xa4,
            Modifier::RightAlt => 0xa5,
            Modifier::Windows | Modifier::LeftWindows => 0x5b,
            Modifier::RightWindows => 0x5c,
        }
    }
    fn id(&self, key: &str) -> u16 {
        self.key_map.get(key).copied().unwrap_or(0)
    }
    fn parts(&self, combo: &KeyCombo) -> Vec<u16> {
        let mut result: Vec<_> = combo.modifiers.iter().map(Self::modifier_id).collect();
        if let Some(k) = &combo.key {
            result.push(self.id(k));
        }
        result.sort_unstable();
        result.dedup();
        result
    }
    fn subset(&self, combo: &KeyCombo, desired_count: usize) -> KeyCombo {
        let mut modifiers = Vec::new();
        for m in &combo.modifiers {
            if !modifiers
                .iter()
                .any(|existing| Self::modifier_id(existing) == Self::modifier_id(m))
                && self.owners.get(&Self::modifier_id(m)).copied().unwrap_or(0) == desired_count
            {
                modifiers.push(m.clone());
            }
        }
        let key = combo
            .key
            .as_ref()
            .filter(|k| self.owners.get(&self.id(k)).copied().unwrap_or(0) == desired_count)
            .cloned();
        KeyCombo { modifiers, key }
    }
    fn send(&self, combo: &KeyCombo, simple: bool, down: bool) -> bool {
        if combo.key.is_none() && combo.modifiers.is_empty() {
            return true;
        }
        let result = if simple && combo.modifiers.is_empty() {
            if let Some(k) = &combo.key {
                if down {
                    self.injector.key_down(k)
                } else {
                    self.injector.key_up(k)
                }
            } else {
                Ok(())
            }
        } else if down {
            self.injector.combo_down(combo)
        } else {
            self.injector.combo_up(combo)
        };
        if let Err(e) = result {
            log::warn!("input injection failed: {e:#}");
            return false;
        }
        true
    }
    fn acquire(&mut self, combo: &KeyCombo, simple: bool) -> bool {
        if !self.send(&self.subset(combo, 0), simple, true) {
            return false;
        }
        for id in self.parts(combo) {
            *self.owners.entry(id).or_default() += 1;
        }
        true
    }
    fn release(&mut self, combo: &KeyCombo, simple: bool) {
        self.send(&self.subset(combo, 1), simple, false);
        for id in self.parts(combo) {
            if let Some(n) = self.owners.get_mut(&id) {
                *n = n.saturating_sub(1);
                if *n == 0 {
                    self.owners.remove(&id);
                }
            }
        }
    }
    fn repeat(&self, key: &str) {
        if let Err(e) = self.injector.key_down(key) {
            log::warn!("repeat failed: {e:#}");
        }
    }
    fn tap(&mut self, combo: &KeyCombo, media: bool) {
        if media
            && self
                .parts(combo)
                .iter()
                .all(|id| !self.owners.contains_key(id))
        {
            if let Err(e) = self.injector.press(combo) {
                log::warn!("media tap failed: {e:#}");
            }
            return;
        }
        let already_held = combo
            .key
            .as_ref()
            .is_some_and(|k| self.owners.contains_key(&self.id(k)));
        if self.acquire(combo, false) {
            if already_held {
                if let Some(k) = &combo.key {
                    self.repeat(k);
                }
            }
            self.release(combo, false);
        }
    }
}
