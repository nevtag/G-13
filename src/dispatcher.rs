use anyhow::Result;
use std::sync::{Arc, RwLock};
use std::time::Instant;
use crate::config::{JoystickConfig, JoystickDir, ProfileSet};
use crate::injector::KeyInjector;
use crate::joystick::{HoldAction, JoystickMapper};
use crate::protocol::{G13Event, G13Key, MKey};
mod engine;
use engine::{Engine, Trigger};

pub struct Dispatcher {
    profiles: Arc<RwLock<ProfileSet>>,
    engine: Engine,
    joystick: JoystickMapper,
    game_generation: u64,
    profile_stamp: (MKey, std::path::PathBuf, u64),
}
impl Dispatcher {
    pub fn new(profiles: Arc<RwLock<ProfileSet>>, injector: Box<dyn KeyInjector>) -> Self {
        let profile_stamp = { let set = profiles.read().unwrap(); (set.active(), set.active_path(), set.active_profile().map(|p| p.revision()).unwrap_or(0)) };
        let game_generation = profiles.read().unwrap().games.generation;
        Self { game_generation, profiles, engine: Engine::new(injector), joystick: JoystickMapper::new(), profile_stamp }
    }
    pub fn handle(&mut self, event: G13Event) -> Result<()> { self.handle_at(event, Instant::now()) }
    fn handle_at(&mut self, event: G13Event, now: Instant) -> Result<()> {
        self.check_profile(now);
        match event {
            G13Event::KeyDown(key) => self.key_down(key, now),
            G13Event::KeyUp(key) => self.engine.up(Trigger::Key(key), now),
            G13Event::JoystickMove { x,y } => self.joystick_move(x,y,now),
            G13Event::MKeyDown(m) => {
                if self.profiles.read().unwrap().mkey_is_programmed(m) { self.key_down(m.binding_key(),now); }
                else if m != MKey::MR {
                    self.profiles.write().unwrap().set_active(m);
                    self.check_profile(now);
                }
            }
            G13Event::MKeyUp(m) => self.engine.up(Trigger::Key(m.binding_key()),now),
            G13Event::DisplayNext | G13Event::DisplayButton(_) => {}, // Handled by the LCD tracker, even in dry-run.
        }
        Ok(())
    }
    pub fn toggles_active(&self, event: G13Event) -> bool {
        matches!(event, G13Event::MKeyDown(MKey::MR)) && !self.profiles.read().unwrap().mkey_is_programmed(MKey::MR)
    }
    fn key_down(&mut self, key: G13Key, now: Instant) {
        let (binding,timing) = { let set = self.profiles.read().unwrap(); (set.active_profile().map(|p|p.behavior(key)).unwrap_or_default(), set.autorepeat()) };
        self.engine.down(Trigger::Key(key),binding,timing,now);
    }
    fn joystick_move(&mut self,x:u8,y:u8,now:Instant) {
        let dirs = [JoystickDir::Up,JoystickDir::Down,JoystickDir::Left,JoystickDir::Right];
        let (bindings,deadzone,timing) = {
            let set = self.profiles.read().unwrap();
            (dirs.map(|dir|set.active_profile().map(|p|p.joystick_behavior(dir)).unwrap_or_default()),set.joystick_deadzone(),set.autorepeat())
        };
        // Mapper tracks physical direction edges; the scheduler owns each action.
        let targets = dirs.map(|dir|Some(dir.as_str().to_string()));
        let cfg = JoystickConfig { up: targets[0].clone(), down: targets[1].clone(), left: targets[2].clone(), right: targets[3].clone() };
        for event in self.joystick.update(x,y,&cfg,deadzone) {
            match event {
                HoldAction::KeyDown { dir,.. } => {
                    let index = dirs.iter().position(|d|*d==dir).unwrap_or(0);
                    self.engine.down(Trigger::Joystick(dir),bindings[index].clone(),timing,now);
                }
                HoldAction::KeyUp { dir,.. } => self.engine.up(Trigger::Joystick(dir),now),
            }
        }
    }
    fn check_profile(&mut self,now:Instant) {
        let (generation, stamp) = { let set=self.profiles.read().unwrap(); (set.games.generation, (set.active(),set.active_path(),set.active_profile().map(|p| p.revision()).unwrap_or(0))) };
        if self.game_generation != generation {
            self.engine.release_all();
            // Keep physical joystick edges until the stick actually leaves a direction.
            self.profile_stamp = stamp;
            self.game_generation = generation;
            return;
        }
        if stamp != self.profile_stamp {
            // Keep ordinary held G-keys until their real key-up; cancel scheduled
            // actions so an old profile cannot start another macro or double click.
            self.engine.cancel_advanced();
            for event in self.joystick.release_all() {
                if let HoldAction::KeyUp { dir,.. } = event { self.engine.up(Trigger::Joystick(dir),now); }
            }
            self.profile_stamp=stamp;
        }
    }
    pub fn tick(&mut self,now:Instant) { self.check_profile(now); self.engine.tick(now); }
    pub fn release_held(&mut self) { self.joystick.release_all(); self.engine.release_all(); }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::ProfileSet;
    use crate::injector::{KeyCombo, Modifier};
    use crate::protocol::{G13Event, G13Key, MKey};
    use std::sync::{Arc, Mutex, RwLock};
    use std::time::{Duration, Instant};

    struct MockInjector {
        combos: Arc<Mutex<Vec<KeyCombo>>>,
        holds: Arc<Mutex<Vec<String>>>,
        combo_downs: Arc<Mutex<Vec<KeyCombo>>>,
        combo_ups: Arc<Mutex<Vec<KeyCombo>>>,
    }

    impl MockInjector {
        fn new() -> (Self, Arc<Mutex<Vec<KeyCombo>>>) {
            let combos = Arc::new(Mutex::new(Vec::new()));
            let holds = Arc::new(Mutex::new(Vec::new()));
            (Self {
                combos: combos.clone(),
                holds,
                combo_downs: Arc::new(Mutex::new(Vec::new())),
                combo_ups: Arc::new(Mutex::new(Vec::new())),
            }, combos)
        }

        fn new_with_holds() -> (Self, Arc<Mutex<Vec<String>>>) {
            let combos = Arc::new(Mutex::new(Vec::new()));
            let holds = Arc::new(Mutex::new(Vec::new()));
            (Self {
                combos,
                holds: holds.clone(),
                combo_downs: Arc::new(Mutex::new(Vec::new())),
                combo_ups: Arc::new(Mutex::new(Vec::new())),
            }, holds)
        }

        fn new_combos() -> (Self, Arc<Mutex<Vec<KeyCombo>>>, Arc<Mutex<Vec<KeyCombo>>>) {
            let combos = Arc::new(Mutex::new(Vec::new()));
            let holds = Arc::new(Mutex::new(Vec::new()));
            let combo_downs = Arc::new(Mutex::new(Vec::new()));
            let combo_ups = Arc::new(Mutex::new(Vec::new()));
            (
                Self { combos, holds, combo_downs: combo_downs.clone(), combo_ups: combo_ups.clone() },
                combo_downs,
                combo_ups,
            )
        }
    }

    impl KeyInjector for MockInjector {
        fn press(&self, combo: &KeyCombo) -> anyhow::Result<()> {
            self.combos.lock().unwrap().push(combo.clone());
            Ok(())
        }
        fn key_down(&self, key: &str) -> anyhow::Result<()> {
            self.holds.lock().unwrap().push(format!("down:{}", key));
            Ok(())
        }
        fn key_up(&self, key: &str) -> anyhow::Result<()> {
            self.holds.lock().unwrap().push(format!("up:{}", key));
            Ok(())
        }
        fn combo_down(&self, combo: &KeyCombo) -> anyhow::Result<()> {
            self.combo_downs.lock().unwrap().push(combo.clone());
            Ok(())
        }
        fn combo_up(&self, combo: &KeyCombo) -> anyhow::Result<()> {
            self.combo_ups.lock().unwrap().push(combo.clone());
            Ok(())
        }
    }

    fn write(p: &std::path::Path, body: &str) { std::fs::write(p, body).unwrap(); }

    fn tmp(tag: &str) -> std::path::PathBuf {
        use std::sync::atomic::{AtomicU64, Ordering};
        static CTR: AtomicU64 = AtomicU64::new(0);
        let n = CTR.fetch_add(1, Ordering::Relaxed);
        let d = std::env::temp_dir().join(format!("g13-disp-{tag}-{n}"));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    fn make_config(pairs: &[(&str, &str)]) -> Arc<RwLock<ProfileSet>> {
        let d = tmp("single");
        std::fs::create_dir_all(&d).unwrap();
        let mut body = String::from("[keys]\n");
        for (k, v) in pairs { body.push_str(&format!("{k} = \"{v}\"\n")); }
        write(&d.join("config.toml"), &body);
        Arc::new(RwLock::new(ProfileSet::load(&d.join("config.toml")).unwrap()))
    }

    fn config_with_joystick() -> Arc<RwLock<ProfileSet>> {
        let d = tmp("joy");
        std::fs::create_dir_all(&d).unwrap();
        let body = "[keys]\n[joystick]\nup = \"w\"\ndown = \"s\"\nleft = \"a\"\nright = \"d\"\n";
        write(&d.join("config.toml"), body);
        Arc::new(RwLock::new(ProfileSet::load(&d.join("config.toml")).unwrap()))
    }

    fn profiles_two() -> Arc<RwLock<ProfileSet>> {
        let d = tmp("two");
        std::fs::create_dir_all(d.join("profiles")).unwrap();
        write(&d.join("profiles/default.toml"), "[keys]\nG1 = \"ctrl+c\"\n");
        write(&d.join("profiles/game.toml"), "[keys]\nG1 = \"space\"\n[joystick]\nup=\"w\"\n");
        write(&d.join("config.toml"), "profiles_dir=\"profiles\"\nm1=\"default.toml\"\nm2=\"game.toml\"\n");
        Arc::new(RwLock::new(ProfileSet::load(&d.join("config.toml")).unwrap()))
    }

    // --- Migrated tests (press -> combo_down) ---

    #[test]
    fn key_down_triggers_injection() {
        let config = make_config(&[("G1", "ctrl+c")]);
        let (injector, downs, _ups) = MockInjector::new_combos();
        let mut d = Dispatcher::new(config, Box::new(injector));

        d.handle(G13Event::KeyDown(G13Key::G1)).unwrap();

        let downs = downs.lock().unwrap();
        assert_eq!(downs.len(), 1);
        assert_eq!(downs[0].key.as_deref(), Some("c"));
        assert_eq!(downs[0].modifiers, vec![Modifier::Ctrl]);
    }

    #[test]
    fn two_keys_dispatched_independently() {
        let config = make_config(&[("G1", "ctrl+c"), ("G2", "f5")]);
        let (injector, downs, _ups) = MockInjector::new_combos();
        let mut d = Dispatcher::new(config, Box::new(injector));

        d.handle(G13Event::KeyDown(G13Key::G1)).unwrap();
        d.handle(G13Event::KeyDown(G13Key::G2)).unwrap();

        let downs = downs.lock().unwrap();
        assert_eq!(downs.len(), 2);
        assert_eq!(downs[1].key.as_deref(), Some("f5"));
        assert!(downs[1].modifiers.is_empty());
    }

    // --- Retained tests (unchanged behavior) ---

    #[test]
    fn unmapped_key_does_nothing() {
        let config = make_config(&[]);
        let (injector, calls) = MockInjector::new();
        let mut d = Dispatcher::new(config, Box::new(injector));

        d.handle(G13Event::KeyDown(G13Key::G5)).unwrap();

        assert!(calls.lock().unwrap().is_empty());
    }

    #[test]
    fn joystick_move_left_holds_key() {
        let (injector, holds) = MockInjector::new_with_holds();
        let mut d = Dispatcher::new(config_with_joystick(), Box::new(injector));
        d.handle(G13Event::JoystickMove { x: 0, y: 127 }).unwrap();
        assert_eq!(*holds.lock().unwrap(), vec!["down:a".to_string()]);
    }

    #[test]
    fn joystick_return_to_center_releases_key() {
        let (injector, holds) = MockInjector::new_with_holds();
        let mut d = Dispatcher::new(config_with_joystick(), Box::new(injector));
        d.handle(G13Event::JoystickMove { x: 0, y: 127 }).unwrap();
        d.handle(G13Event::JoystickMove { x: 127, y: 127 }).unwrap();
        assert_eq!(*holds.lock().unwrap(), vec!["down:a".to_string(), "up:a".to_string()]);
    }

    #[test]
    fn joystick_ignored_when_no_config() {
        let (injector, holds) = MockInjector::new_with_holds();
        let config = make_config(&[("G1", "ctrl+c")]); // no [joystick]
        let mut d = Dispatcher::new(config, Box::new(injector));
        d.handle(G13Event::JoystickMove { x: 0, y: 127 }).unwrap();
        assert!(holds.lock().unwrap().is_empty());
    }

    #[test]
    fn release_held_lifts_keys() {
        let (injector, holds) = MockInjector::new_with_holds();
        let mut d = Dispatcher::new(config_with_joystick(), Box::new(injector));
        d.handle(G13Event::JoystickMove { x: 0, y: 0 }).unwrap(); // hold a + w
        holds.lock().unwrap().clear();
        d.release_held();
        let mut got = holds.lock().unwrap().clone();
        got.sort();
        assert_eq!(got, vec!["up:a".to_string(), "up:w".to_string()]);
    }

    #[test]
    fn mkey_switches_active_profile() {
        let (injector, downs, _ups) = MockInjector::new_combos();
        let mut d = Dispatcher::new(profiles_two(), Box::new(injector));
        d.handle(G13Event::MKeyDown(MKey::M2)).unwrap();
        d.handle(G13Event::KeyDown(G13Key::G1)).unwrap();
        assert_eq!(downs.lock().unwrap()[0].key.as_deref(), Some("space"));
    }

    #[test]
    fn programmable_mkeys_dispatch_all_four_usb_presses_and_releases() {
        let config = make_config(&[("M1", "f1"), ("M2", "f2"), ("M3", "f3"), ("MR", "ctrl+c")]);
        let (injector, downs, ups) = MockInjector::new_combos();
        let mut d = Dispatcher::new(config.clone(), Box::new(injector));
        let mut parser = crate::protocol::ReportParser::new();
        for event in parser.parse(&[1, 127, 127, 0, 0, 128, 0xe0, 1]) { d.handle(event).unwrap(); }
        assert_eq!(config.read().unwrap().active(), MKey::M1, "bindings must not also switch profiles");
        assert_eq!(downs.lock().unwrap().iter().map(|c| c.key.clone()).collect::<Vec<_>>(),
            [Some("f1".into()), Some("f2".into()), Some("f3".into()), Some("c".into())]);
        for event in parser.parse(&[1, 127, 127, 0, 0, 128, 0, 0]) { d.handle(event).unwrap(); }
        assert_eq!(*ups.lock().unwrap(), *downs.lock().unwrap());
    }

    #[test]
    fn programmable_mkeys_release_original_combo_after_profile_change_and_shutdown() {
        let config = make_config(&[("M2", "ctrl+c"), ("M3", "shift")]);
        let (injector, _, ups) = MockInjector::new_combos();
        let mut d = Dispatcher::new(config.clone(), Box::new(injector));
        d.handle(G13Event::MKeyDown(MKey::M2)).unwrap();
        d.handle(G13Event::MKeyDown(MKey::M3)).unwrap();
        config.write().unwrap().set_active(MKey::M3);
        d.handle(G13Event::MKeyUp(MKey::M2)).unwrap();
        assert_eq!(ups.lock().unwrap()[0], KeyCombo::parse("ctrl+c").unwrap());
        d.release_held();
        assert_eq!(ups.lock().unwrap()[1], KeyCombo::parse("shift").unwrap());
        d.handle(G13Event::MKeyUp(MKey::M3)).unwrap();
        assert_eq!(ups.lock().unwrap().len(), 2, "already released keys must not release twice");
    }

    #[test]
    fn programmable_mkeys_mr_replaces_mode_toggle_but_empty_restores_it() {
        for (binding, toggles) in [("ctrl+c", false), ("playpause", false), ("", true), ("  ", true)] {
            let (injector, _) = MockInjector::new();
            let d = Dispatcher::new(make_config(&[("MR", binding)]), Box::new(injector));
            assert_eq!(d.toggles_active(G13Event::MKeyDown(MKey::MR)), toggles, "{binding:?}");
            assert!(!d.toggles_active(G13Event::MKeyUp(MKey::MR)));
            assert!(!d.toggles_active(G13Event::MKeyDown(MKey::M1)));
        }
        let (injector, _) = MockInjector::new();
        let d = Dispatcher::new(make_config(&[]), Box::new(injector));
        assert!(d.toggles_active(G13Event::MKeyDown(MKey::MR)));
    }

    #[test]
    fn mkey_switch_releases_held_joystick() {
        let (injector, holds) = MockInjector::new_with_holds();
        let mut d = Dispatcher::new(profiles_two(), Box::new(injector));
        // With M2 (has joystick up=w) active, hold up so a key is held.
        d.handle(G13Event::MKeyDown(MKey::M2)).unwrap();
        d.handle(G13Event::JoystickMove { x: 127, y: 0 }).unwrap(); // hold "w"
        holds.lock().unwrap().clear();
        // Switch back to M1 -> release_joystick fires before the switch.
        d.handle(G13Event::MKeyDown(MKey::M1)).unwrap();
        assert!(holds.lock().unwrap().iter().any(|s| s == "up:w"));
    }

    // --- New hold-means-hold tests ---

    #[test]
    fn gkey_holds_and_releases() {
        let (injector, downs, ups) = MockInjector::new_combos();
        let mut d = Dispatcher::new(make_config(&[("G1", "ctrl+c")]), Box::new(injector));
        d.handle(G13Event::KeyDown(G13Key::G1)).unwrap();
        assert_eq!(downs.lock().unwrap().len(), 1);
        assert_eq!(downs.lock().unwrap()[0].key.as_deref(), Some("c"));
        assert!(ups.lock().unwrap().is_empty());
        d.handle(G13Event::KeyUp(G13Key::G1)).unwrap();
        assert_eq!(ups.lock().unwrap()[0].key.as_deref(), Some("c"));
    }

    #[test]
    fn gkey_modifier_only_holds() {
        let (injector, downs, ups) = MockInjector::new_combos();
        let mut d = Dispatcher::new(make_config(&[("G1", "shift")]), Box::new(injector));
        d.handle(G13Event::KeyDown(G13Key::G1)).unwrap();
        assert!(downs.lock().unwrap()[0].key.is_none());
        assert_eq!(downs.lock().unwrap()[0].modifiers, vec![Modifier::Shift]);
        // The modifier-only combo is released on KeyUp too.
        d.handle(G13Event::KeyUp(G13Key::G1)).unwrap();
        assert!(ups.lock().unwrap()[0].key.is_none());
        assert_eq!(ups.lock().unwrap()[0].modifiers, vec![Modifier::Shift]);
    }

    #[test]
    fn media_key_taps_not_held() {
        let (injector, downs, ups) = MockInjector::new_combos();
        let calls = injector.combos.clone(); // press() recording
        let mut d = Dispatcher::new(make_config(&[("G1", "playpause")]), Box::new(injector));
        d.handle(G13Event::KeyDown(G13Key::G1)).unwrap();
        assert!(downs.lock().unwrap().is_empty(), "media key should not be held");
        assert_eq!(calls.lock().unwrap().len(), 1, "media key should tap via press");
        d.handle(G13Event::KeyUp(G13Key::G1)).unwrap();
        assert!(ups.lock().unwrap().is_empty(), "no release for a tapped media key");
    }

    #[test]
    fn release_held_lifts_held_gkeys() {
        let (injector, _downs, ups) = MockInjector::new_combos();
        let mut d = Dispatcher::new(make_config(&[("G1", "w")]), Box::new(injector));
        d.handle(G13Event::KeyDown(G13Key::G1)).unwrap();
        d.release_held();
        assert_eq!(ups.lock().unwrap()[0].key.as_deref(), Some("w"));
    }

    fn make_config_repeat(keys: &str, repeat: &str, delay: u64, interval: u64) -> Arc<RwLock<ProfileSet>> {
        let d = tmp("rep");
        std::fs::create_dir_all(&d).unwrap();
        let body = format!(
            "[keys]\n{keys}\n[repeat]\n{repeat}\n[autorepeat]\ndelay_ms = {delay}\ninterval_ms = {interval}\n"
        );
        write(&d.join("config.toml"), &body);
        Arc::new(RwLock::new(ProfileSet::load(&d.join("config.toml")).unwrap()))
    }

    #[test]
    fn held_key_repeats_after_delay() {
        let (injector, holds) = MockInjector::new_with_holds();
        let config = make_config_repeat("G1 = \"a\"", "G1 = true", 100, 50);
        let mut d = Dispatcher::new(config, Box::new(injector));
        let t0 = Instant::now();
        d.handle(G13Event::KeyDown(G13Key::G1)).unwrap();
        d.tick(t0); // schedules first repeat at t0+100ms; no fire yet
        assert!(holds.lock().unwrap().is_empty());
        d.tick(t0 + Duration::from_millis(101)); // first repeat
        assert_eq!(*holds.lock().unwrap(), vec!["down:a".to_string()]);
        d.tick(t0 + Duration::from_millis(151)); // second repeat
        assert_eq!(*holds.lock().unwrap(),
            vec!["down:a".to_string(), "down:a".to_string()]);
    }

    #[test]
    fn ordinary_key_repeats_without_legacy_repeat_opt_in() {
        let (injector, holds) = MockInjector::new_with_holds();
        // Legacy opt-in flags no longer disable automatic repetition.
        let config = make_config_repeat("G1 = \"a\"", "G2 = true", 100, 50);
        let mut d = Dispatcher::new(config, Box::new(injector));
        let t0 = Instant::now();
        d.handle(G13Event::KeyDown(G13Key::G1)).unwrap();
        d.tick(t0);
        d.tick(t0 + Duration::from_millis(500));
        assert_eq!(*holds.lock().unwrap(),vec!["down:a"]);
    }

    #[test]
    fn combo_repeat_fires_key_only() {
        let (injector, holds) = MockInjector::new_with_holds();
        let config = make_config_repeat("G1 = \"ctrl+c\"", "G1 = true", 100, 50);
        let mut d = Dispatcher::new(config, Box::new(injector));
        let t0 = Instant::now();
        d.handle(G13Event::KeyDown(G13Key::G1)).unwrap();
        d.tick(t0); // first tick anchors the schedule at t0+100ms; no fire yet
        d.tick(t0 + Duration::from_millis(101)); // first repeat
        assert_eq!(*holds.lock().unwrap(), vec!["down:c".to_string()]);
    }

    #[test]
    fn modifier_only_repeat_is_noop() {
        let (injector, holds) = MockInjector::new_with_holds();
        let config = make_config_repeat("G1 = \"shift\"", "G1 = true", 100, 50);
        let mut d = Dispatcher::new(config, Box::new(injector));
        let t0 = Instant::now();
        d.handle(G13Event::KeyDown(G13Key::G1)).unwrap();
        d.tick(t0 + Duration::from_millis(300));
        assert!(holds.lock().unwrap().is_empty(), "modifier-only has no key to repeat");
    }

    #[test]
    fn media_key_with_repeat_never_held_or_repeated() {
        let (injector, holds) = MockInjector::new_with_holds();
        let config = make_config_repeat("G1 = \"playpause\"", "G1 = true", 100, 50);
        let mut d = Dispatcher::new(config, Box::new(injector));
        let t0 = Instant::now();
        d.handle(G13Event::KeyDown(G13Key::G1)).unwrap();
        d.tick(t0 + Duration::from_millis(300));
        assert!(holds.lock().unwrap().is_empty()); // tapped via press(), never held
    }

    #[test]
    fn repeat_stops_after_key_up() {
        let (injector, holds) = MockInjector::new_with_holds();
        let config = make_config_repeat("G1 = \"a\"", "G1 = true", 100, 50);
        let mut d = Dispatcher::new(config, Box::new(injector));
        let t0 = Instant::now();
        d.handle(G13Event::KeyDown(G13Key::G1)).unwrap();
        d.tick(t0); // anchor
        d.tick(t0 + Duration::from_millis(101)); // one repeat
        assert_eq!(holds.lock().unwrap().len(), 1);
        d.handle(G13Event::KeyUp(G13Key::G1)).unwrap();
        holds.lock().unwrap().clear();
        d.tick(t0 + Duration::from_millis(300)); // released -> no more
        assert!(holds.lock().unwrap().is_empty());
    }

    #[test]
    fn joystick_repeat_refires_on_tick() {
        let d = tmp("joyrep");
        std::fs::create_dir_all(&d).unwrap();
        write(&d.join("config.toml"),
            "[keys]\n[joystick]\nup = \"w\"\ndown = \"s\"\n\
             [joystick.repeat]\nup = true\n\
             [autorepeat]\ndelay_ms = 0\ninterval_ms = 1\n");
        let config = Arc::new(RwLock::new(ProfileSet::load(&d.join("config.toml")).unwrap()));
        let (injector, holds) = MockInjector::new_with_holds();
        let mut disp = Dispatcher::new(config, Box::new(injector));

        // Full up -> key_down("w") once; repeat registered for Up.
        disp.handle(G13Event::JoystickMove { x: 127, y: 0 }).unwrap();
        assert_eq!(holds.lock().unwrap().clone(), vec!["down:w"]);

        // tick past the (zero) delay -> "w" re-fires.
        let t0 = Instant::now();
        disp.tick(t0);                              // schedules next_repeat
        disp.tick(t0 + Duration::from_millis(5));   // fires repeats
        assert!(holds.lock().unwrap().iter().filter(|k| *k == "down:w").count() >= 2,
            "up should auto-repeat: {:?}", holds.lock().unwrap());

        // Move down: up releases and down now repeats automatically as well.
        holds.lock().unwrap().clear();
        disp.handle(G13Event::JoystickMove { x: 127, y: 255 }).unwrap();
        // Up releases (records "up:w"), Down presses ("down:s"); the mock records both.
        assert_eq!(holds.lock().unwrap().clone(), vec!["up:w", "down:s"]);
        disp.tick(Instant::now() + Duration::from_millis(50));
        assert!(holds.lock().unwrap().iter().filter(|k| *k == "down:s").count() >= 2);
        assert!(!holds.lock().unwrap().iter().any(|k| k == "down:w"), "released direction must stop repeating");
    }

    /// Model the pressed-key state visible to a receiver, rather than counting
    /// calls. This catches accidental releases when another G-key arrives.
    struct HeldStateInjector(Arc<Mutex<std::collections::BTreeSet<String>>>);
    impl KeyInjector for HeldStateInjector {
        fn press(&self, _: &KeyCombo) -> anyhow::Result<()> {
            panic!("held Shift/W must never be sent as a tap");
        }
        fn key_down(&self,key:&str)->anyhow::Result<()> {self.0.lock().unwrap().insert(key.into());Ok(())}
        fn key_up(&self,key:&str)->anyhow::Result<()> {self.0.lock().unwrap().remove(key);Ok(())}
        fn combo_down(&self,combo:&KeyCombo)->anyhow::Result<()> {
            for m in &combo.modifiers {self.key_down(&format!("{m:?}").to_lowercase())?;}
            if let Some(k)=&combo.key {self.key_down(k)?;} Ok(())
        }
        fn combo_up(&self,combo:&KeyCombo)->anyhow::Result<()> {
            if let Some(k)=&combo.key {self.key_up(k)?;}
            for m in &combo.modifiers {self.key_up(&format!("{m:?}").to_lowercase())?;} Ok(())
        }
    }

    #[test]
    fn shift_and_w_from_usb_stay_held_in_both_orders_until_individually_released() {
        const SHIFT:u32=1<<14; // G15
        const W:u32=1<<3; // G4
        for (first,released) in [(SHIFT,W),(W,SHIFT),(0,W),(0,SHIFT)] {
            let state=Arc::new(Mutex::new(std::collections::BTreeSet::new()));
            let mut dispatcher=Dispatcher::new(make_config(&[("G15","shift"),("G4","w")]),Box::new(HeldStateInjector(state.clone())));
            let mut parser=crate::protocol::ReportParser::new();
            let mut report=|mask:u32,d:&mut Dispatcher| {
                let bytes=[1,127,127,mask as u8,(mask>>8)as u8,(mask>>16)as u8,0,0];
                for event in parser.parse(&bytes) {d.handle(event).unwrap();}
            };
            report(first,&mut dispatcher);
            report(SHIFT|W,&mut dispatcher);
            let expected=std::collections::BTreeSet::from(["shift".into(),"w".into()]);
            assert_eq!(*state.lock().unwrap(),expected);
            let start=Instant::now();
            for second in 0..120 {
                report(SHIFT|W,&mut dispatcher);
                dispatcher.tick(start+Duration::from_secs(second));
                assert_eq!(*state.lock().unwrap(),expected,"both keys must remain held without a timeout");
            }
            report((SHIFT|W)&!released,&mut dispatcher);
            let remaining=if released==W {"shift"}else{"w"};
            assert_eq!(*state.lock().unwrap(),std::collections::BTreeSet::from([remaining.into()]));
            report(0,&mut dispatcher);
            assert!(state.lock().unwrap().is_empty());
        }
    }
    #[test]
    fn macro_runs_first_step_on_press_and_next_after_pause() {
        let dir = tmp("macro");
        std::fs::create_dir_all(&dir).unwrap();
        write(&dir.join("config.toml"), r#"[keys]
[actions.G1.action]
kind = "macro"
[[actions.G1.action.steps]]
keys = "a"
pause_ms = 100
[[actions.G1.action.steps]]
keys = "b"
pause_ms = 0
"#);
        let cfg = Arc::new(RwLock::new(ProfileSet::load(&dir.join("config.toml")).unwrap()));
        let (injector, downs, _) = MockInjector::new_combos();
        let mut dispatcher = Dispatcher::new(cfg, Box::new(injector));
        dispatcher.handle(G13Event::KeyDown(G13Key::G1)).unwrap();
        assert_eq!(downs.lock().unwrap().len(), 1);
        dispatcher.handle(G13Event::KeyUp(G13Key::G1)).unwrap();
        dispatcher.tick(Instant::now() + Duration::from_millis(101));
        assert_eq!(downs.lock().unwrap().iter().map(|c| c.key.as_deref().unwrap().to_string()).collect::<Vec<_>>(), vec!["a", "b"]);
    }

    fn action_config(body: &str) -> Arc<RwLock<ProfileSet>> {
        let dir=tmp("actions"); std::fs::create_dir_all(&dir).unwrap();
        write(&dir.join("config.toml"),body);
        Arc::new(RwLock::new(ProfileSet::load(&dir.join("config.toml")).unwrap()))
    }
    fn double_config() -> Arc<RwLock<ProfileSet>> { action_config(r#"
[keys]
G2="x"
[actions.G1.action]
kind="key"
keys="a"
[actions.G1.double_click]
window_ms=250
[actions.G1.double_click.action]
kind="key"
keys="b"
"#) }
    #[test]
    fn double_click_follows_immediate_first_action_and_holds_until_release() {
        let (injector,downs,ups)=MockInjector::new_combos();
        let mut d=Dispatcher::new(double_config(),Box::new(injector));let t=Instant::now();
        let single=KeyCombo::parse("a").unwrap();let double=KeyCombo::parse("b").unwrap();
        d.handle_at(G13Event::KeyDown(G13Key::G1),t).unwrap();
        assert_eq!(*downs.lock().unwrap(),vec![single.clone()]);
        assert!(ups.lock().unwrap().is_empty());
        d.handle_at(G13Event::KeyUp(G13Key::G1),t+Duration::from_millis(20)).unwrap();
        assert_eq!(*ups.lock().unwrap(),vec![single.clone()]);
        d.tick(t+Duration::from_millis(100));
        assert_eq!(downs.lock().unwrap().len(),1);
        d.handle_at(G13Event::KeyDown(G13Key::G1),t+Duration::from_millis(249)).unwrap();
        assert_eq!(*downs.lock().unwrap(),vec![single.clone(),double.clone()]);
        d.tick(t+Duration::from_millis(500));
        assert_eq!(*ups.lock().unwrap(),vec![single.clone()]);
        d.handle_at(G13Event::KeyUp(G13Key::G1),t+Duration::from_millis(501)).unwrap();
        assert_eq!(*ups.lock().unwrap(),vec![single,double]);
    }
    #[test]
    fn first_click_is_immediate_and_timeout_never_replays_it() {
        for released in [true,false] {
            let (injector,downs,ups)=MockInjector::new_combos();
            let mut d=Dispatcher::new(double_config(),Box::new(injector));let t=Instant::now();
            d.handle_at(G13Event::KeyDown(G13Key::G1),t).unwrap();
            assert_eq!(*downs.lock().unwrap(),vec![KeyCombo::parse("a").unwrap()]);
            if released {d.handle_at(G13Event::KeyUp(G13Key::G1),t+Duration::from_millis(20)).unwrap();}
            d.tick(t+Duration::from_millis(249));d.tick(t+Duration::from_millis(250));
            assert_eq!(downs.lock().unwrap().len(),1);
            assert_eq!(ups.lock().unwrap().len(),usize::from(released));
            d.release_held();assert_eq!(ups.lock().unwrap().len(),1);
        }
    }
    #[test]
    fn second_press_at_timeout_is_a_new_single_click_and_other_keys_are_immediate() {
        let (injector,downs,_)=MockInjector::new_combos();
        let mut d=Dispatcher::new(double_config(),Box::new(injector));let t=Instant::now();
        d.handle_at(G13Event::KeyDown(G13Key::G1),t).unwrap();
        d.handle_at(G13Event::KeyUp(G13Key::G1),t+Duration::from_millis(10)).unwrap();
        d.handle_at(G13Event::KeyDown(G13Key::G2),t+Duration::from_millis(30)).unwrap();
        assert_eq!(downs.lock().unwrap()[1].key.as_deref(),Some("x"));
        d.handle_at(G13Event::KeyDown(G13Key::G1),t+Duration::from_millis(250)).unwrap();
        d.handle_at(G13Event::KeyUp(G13Key::G1),t+Duration::from_millis(260)).unwrap();
        d.tick(t+Duration::from_millis(500));
        assert_eq!(downs.lock().unwrap().iter().filter(|c|c.key.as_deref()==Some("a")).count(),2);
        assert!(!downs.lock().unwrap().iter().any(|c|c.key.as_deref()==Some("b")));
    }
    fn loop_config(pause:u64) -> Arc<RwLock<ProfileSet>> { action_config(&format!(r#"
[keys]
G2="shift"
[actions.G1.action]
kind="macro"
loop_while_held=true
[[actions.G1.action.steps]]
keys="ctrl+a"
pause_ms={pause}
[[actions.G1.action.steps]]
keys="b"
pause_ms={pause}
"#)) }
    #[test]
    fn macro_loop_pauses_repeats_and_stops_on_release_without_blocking_other_keys() {
        let (injector,downs,_)=MockInjector::new_combos();
        let mut d=Dispatcher::new(loop_config(50),Box::new(injector));let t=Instant::now();
        d.handle_at(G13Event::KeyDown(G13Key::G1),t).unwrap();
        d.tick(t+Duration::from_millis(49));assert_eq!(downs.lock().unwrap().len(),1);
        d.handle_at(G13Event::KeyDown(G13Key::G2),t+Duration::from_millis(49)).unwrap();
        assert_eq!(downs.lock().unwrap()[1],KeyCombo::parse("shift").unwrap());
        d.tick(t+Duration::from_millis(50)); assert_eq!(downs.lock().unwrap()[2].key.as_deref(),Some("b"));
        d.tick(t+Duration::from_millis(99)); assert_eq!(downs.lock().unwrap().len(),3);
        d.tick(t+Duration::from_millis(100)); assert_eq!(downs.lock().unwrap().len(),4);
        d.handle_at(G13Event::KeyUp(G13Key::G1),t+Duration::from_millis(101)).unwrap();
        d.tick(t+Duration::from_secs(10)); assert_eq!(downs.lock().unwrap().len(),4);
    }
    #[test]
    fn zero_pause_loop_is_bounded_and_cancellation_clears_click_windows_and_macros() {
        let (injector,downs,_)=MockInjector::new_combos();
        let mut d=Dispatcher::new(loop_config(0),Box::new(injector)); let t=Instant::now();
        d.handle_at(G13Event::KeyDown(G13Key::G1),t).unwrap();
        assert_eq!(downs.lock().unwrap().len(),2);
        d.tick(t+Duration::from_secs(3600));assert_eq!(downs.lock().unwrap().len(),4);
        d.release_held();d.tick(t+Duration::from_secs(7200));assert_eq!(downs.lock().unwrap().len(),4);
        let (injector,downs,_)=MockInjector::new_combos();
        let mut d=Dispatcher::new(double_config(),Box::new(injector));
        d.handle_at(G13Event::KeyDown(G13Key::G1),t).unwrap();
        d.release_held();d.tick(t+Duration::from_secs(1));
        assert_eq!(*downs.lock().unwrap(),vec![KeyCombo::parse("a").unwrap()]);
    }
    #[test]
    fn macro_and_other_combo_do_not_release_shared_shift_or_w() {
        let state=Arc::new(Mutex::new(std::collections::BTreeSet::new()));
        let cfg=action_config(r#"
[keys]
G15="shift"
G4="w"
G5="shift+a"
[actions.G1.action]
kind="macro"
[[actions.G1.action.steps]]
keys="shift+w"
pause_ms=100
[[actions.G1.action.steps]]
keys="shift+x"
pause_ms=0
"#);
        let mut d=Dispatcher::new(cfg,Box::new(HeldStateInjector(state.clone())));let t=Instant::now();
        for key in [G13Key::G15,G13Key::G4,G13Key::G5,G13Key::G1] { d.handle_at(G13Event::KeyDown(key),t).unwrap(); }
        d.handle_at(G13Event::KeyUp(G13Key::G5),t).unwrap();
        let expected=std::collections::BTreeSet::from(["shift".into(),"w".into()]);
        assert_eq!(*state.lock().unwrap(),expected);
        d.tick(t+Duration::from_millis(100));assert_eq!(*state.lock().unwrap(),expected);
        d.release_held();assert!(state.lock().unwrap().is_empty());
    }
    #[test]
    fn macro_mr_is_programmed_and_profile_change_cancels_old_macro() {
        let config=action_config(r#"
[keys]
[actions.MR.action]
kind="macro"
[[actions.MR.action.steps]]
keys="a"
pause_ms=100
[[actions.MR.action.steps]]
keys="b"
pause_ms=0
"#);
        let (injector,downs,_)=MockInjector::new_combos();let mut d=Dispatcher::new(config.clone(),Box::new(injector));let t=Instant::now();
        assert!(!d.toggles_active(G13Event::MKeyDown(MKey::MR)));
        d.handle_at(G13Event::MKeyDown(MKey::MR),t).unwrap();
        config.write().unwrap().set_active(MKey::M2);
        d.tick(t+Duration::from_millis(101));assert_eq!(downs.lock().unwrap().len(),1);
    }
    #[test]
    fn double_click_can_run_a_loop_macro() {
        let config=action_config(r#"
[keys]
[actions.Stick.action]
kind="key"
keys="a"
[actions.Stick.double_click]
window_ms=250
[actions.Stick.double_click.action]
kind="macro"
loop_while_held=true
[[actions.Stick.double_click.action.steps]]
keys="b"
pause_ms=50
"#);
        let (injector,downs,_)=MockInjector::new_combos();let mut d=Dispatcher::new(config,Box::new(injector));let t=Instant::now();
        d.handle_at(G13Event::KeyDown(G13Key::Stick),t).unwrap();
        d.handle_at(G13Event::KeyUp(G13Key::Stick),t+Duration::from_millis(10)).unwrap();
        d.handle_at(G13Event::KeyDown(G13Key::Stick),t+Duration::from_millis(20)).unwrap();
        d.tick(t+Duration::from_millis(70));
        d.handle_at(G13Event::KeyUp(G13Key::Stick),t+Duration::from_millis(80)).unwrap();
        d.tick(t+Duration::from_secs(1));
        assert_eq!(*downs.lock().unwrap(),vec![KeyCombo::parse("a").unwrap(),KeyCombo::parse("b").unwrap(),KeyCombo::parse("b").unwrap()]);
    }

    #[test]
    fn explicit_left_shift_shares_ownership_with_legacy_shift() {
        for reverse in [false,true] {
            let (injector,downs,ups)=MockInjector::new_combos();
            let mut d=Dispatcher::new(make_config(&[("G15","shift"),("G1","lshift+w")]),Box::new(injector));
            let keys=if reverse {[G13Key::G1,G13Key::G15]}else{[G13Key::G15,G13Key::G1]};
            d.handle(G13Event::KeyDown(keys[0])).unwrap();d.handle(G13Event::KeyDown(keys[1])).unwrap();
            assert_eq!(downs.lock().unwrap().iter().flat_map(|c|c.modifiers.iter()).count(),1);
            d.handle(G13Event::KeyUp(G13Key::G1)).unwrap();
            assert_eq!(*ups.lock().unwrap(),vec![KeyCombo::parse("w").unwrap()]);
            d.handle(G13Event::KeyUp(G13Key::G15)).unwrap();
            assert_eq!(ups.lock().unwrap()[1],KeyCombo::parse("shift").unwrap());
        }
    }
    #[test]
    fn disabled_double_click_keeps_settings_but_single_action_is_immediate() {
        let cfg=action_config(r#"
[keys]
[actions.G1.action]
kind="key"
keys="w"
[actions.G1.double_click]
enabled=false
window_ms=250
[actions.G1.double_click.action]
kind="key"
keys="rshift+w"
"#);
        let (injector,downs,_)=MockInjector::new_combos();let mut d=Dispatcher::new(cfg,Box::new(injector));
        d.handle(G13Event::KeyDown(G13Key::G1)).unwrap();
        assert_eq!(*downs.lock().unwrap(),vec![KeyCombo::parse("w").unwrap()]);
    }

}
