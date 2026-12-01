use crate::config::{Profile, ProfileSet};
use anyhow::{Context, Result};
use serde::Deserialize;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, RwLock};
use std::time::Duration;

#[derive(Clone, Debug, Deserialize)]
pub struct GameLink {
    pub name: String,
    pub executable: PathBuf,
    pub profile: String,
}

fn same_executable(left: &Path, right: &Path) -> bool {
    #[cfg(windows)]
    {
        fn normalized(path: &Path) -> String {
            let path = path.to_string_lossy().replace('/', "\\").to_lowercase();
            if let Some(unc) = path.strip_prefix(r"\\?\unc\") {
                return format!(r"\\{unc}");
            }
            path.strip_prefix(r"\\?\").unwrap_or(&path).to_owned()
        }
        normalized(left) == normalized(right)
    }
    #[cfg(target_os = "linux")]
    {
        left == right
    }
}

#[derive(Clone, Debug, Default)]
pub struct GameProfiles {
    pub links: Vec<GameLink>,
    loaded: HashMap<String, Profile>,
    // None represents the standard layout (the user's existing M-slot).
    selected: Option<usize>,
    detected: Option<usize>,
    pub locked: bool,
    pub menu_open: bool,
    pub generation: u64,
}

impl GameProfiles {
    pub fn load(dir: &Path, links: Vec<GameLink>) -> Self {
        let mut loaded = HashMap::new();
        for link in &links {
            if loaded.contains_key(&link.profile)
                || Path::new(&link.profile).file_name() != Some(link.profile.as_ref())
            {
                continue;
            }
            match Profile::load(&dir.join(&link.profile)) {
                Ok(profile) => {
                    loaded.insert(link.profile.clone(), profile);
                }
                Err(e) => log::warn!("Spielprofil {}: {e:#}", link.profile),
            }
        }
        Self {
            loaded,
            links,
            ..Self::default()
        }
    }

    fn find(&self, exe: &Path) -> Option<usize> {
        self.links.iter().position(|link| {
            same_executable(&link.executable, exe) && self.loaded.contains_key(&link.profile)
        })
    }

    pub fn current(&self) -> Option<&GameLink> {
        self.selected.and_then(|index| self.links.get(index))
    }
    pub fn profile(&self) -> Option<&Profile> {
        self.loaded.get(&self.current()?.profile)
    }
    pub fn profile_mut(&mut self) -> Option<&mut Profile> {
        let link = self.links.get(self.selected?)?;
        self.loaded.get_mut(&link.profile)
    }
    pub fn display_name<'a>(&'a self, link: &'a GameLink) -> &'a str {
        self.loaded
            .get(&link.profile)
            .and_then(Profile::meta_name)
            .filter(|name| !name.trim().is_empty())
            .unwrap_or_else(|| link.profile.strip_suffix(".toml").unwrap_or(&link.profile))
    }

    pub fn title(&self) -> &str {
        self.current()
            .map_or(crate::i18n::text("Standardbelegung"), |link| self.display_name(link))
    }
    pub fn status(&self) -> String {
        let mode = if self.locked {
            crate::i18n::text("Verriegelt")
        } else if self.selected != self.detected {
            crate::i18n::text("Manuell")
        } else {
            crate::i18n::text("Automatisch")
        };
        format!("{mode} · {}", self.title())
    }

    fn select(&mut self, next: Option<usize>) {
        if next != self.selected {
            self.selected = next;
            self.generation = self.generation.wrapping_add(1);
        }
    }
    fn observe(&mut self, path: Option<&Path>) {
        let next = path.and_then(|exe| self.find(exe));
        if self.detected != next {
            self.detected = next;
            if !self.locked {
                self.select(next);
            }
        }
    }
    pub fn toggle_lock(&mut self) {
        self.locked = !self.locked;
        if !self.locked {
            self.select(self.detected);
        }
    }
    pub fn row(&self) -> usize {
        self.selected.map_or(0, |i| i + 1)
    }
    pub fn step(&mut self, down: bool) {
        if self.locked {
            return;
        }
        let count = self.links.len() + 1;
        let mut row = self.row();
        for _ in 0..count {
            row = if down {
                (row + 1) % count
            } else {
                (row + count - 1) % count
            };
            let next = row.checked_sub(1);
            if next.is_none_or(|i| self.loaded.contains_key(&self.links[i].profile)) {
                self.select(next);
                break;
            }
        }
    }

    pub fn restore(&mut self, old: &Self) {
        self.menu_open = old.menu_open;
        self.generation = old.generation;
        self.selected = old.current().and_then(|link| self.find(&link.executable));
        self.detected = old
            .detected
            .and_then(|i| self.find(&old.links[i].executable));
        self.locked = old.locked && (old.selected.is_none() || self.selected.is_some());
        if self.current().map(|g| &g.profile) != old.current().map(|g| &g.profile) {
            self.generation = self.generation.wrapping_add(1);
        }
    }
}

pub fn save_links(config: &Path, links: &[GameLink]) -> Result<()> {
    use toml_edit::{value, ArrayOfTables, DocumentMut, Item, Table};
    let mut doc = std::fs::read_to_string(config)?.parse::<DocumentMut>()?;
    let mut tables = ArrayOfTables::new();
    for game in links {
        let mut table = Table::new();
        table["name"] = value(&game.name);
        table["executable"] = value(
            game.executable
                .to_str()
                .context(crate::i18n::text("Programmpfad ist kein gültiger Text"))?,
        );
        table["profile"] = value(&game.profile);
        tables.push(table);
    }
    if links.is_empty() {
        doc.remove("games");
    } else {
        doc["games"] = Item::ArrayOfTables(tables);
    }
    std::fs::write(config, doc.to_string()).context(crate::i18n::text("Spielverknüpfungen speichern"))
}

pub fn link_game(links: &mut Vec<GameLink>, exe: PathBuf, profile: String) -> Result<()> {
    let executable = exe.canonicalize().context(crate::i18n::text("Spielprogramm öffnen"))?;
    if let Some(link) = links
        .iter_mut()
        .find(|link| same_executable(&link.executable, &executable))
    {
        link.profile = profile;
    } else {
        let name = exe
            .file_stem()
            .context(crate::i18n::text("Spielname fehlt"))?
            .to_string_lossy()
            .into_owned();
        links.push(GameLink {
            name,
            executable,
            profile,
        });
    }
    Ok(())
}

pub fn watch(profiles: Arc<RwLock<ProfileSet>>) {
    std::thread::spawn(move || {
        let mut reader = crate::injector::foreground::Reader::default();
        loop {
            if !profiles.read().unwrap().games.links.is_empty() {
                let exe = reader.executable();
                profiles.write().unwrap().games.observe(exe.as_deref());
            }
            std::thread::sleep(Duration::from_millis(150));
        }
    });
}
