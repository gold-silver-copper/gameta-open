//! File preferences stay outside the world archive. A file (not a pack ID)
//! remains addressable even when its header is broken or two IDs collide.
use super::{Library, Pack, child, directory, named, read_limited, write_path};
use serde::{Deserialize, Serialize};
use std::{fs, path::Path, time::SystemTime};

const PREFS: &str = "modules.ron";
const LIMIT: usize = 32;
const BYTES: u64 = 512 * 1024;

#[derive(Clone, Copy)]
pub enum Action {
    Refresh,
    Install,
    DisableAll,
    Toggle(usize),
    Move(usize),
}

#[derive(Default, Serialize, Deserialize, Clone)]
#[serde(default, deny_unknown_fields)]
struct Preferences {
    order: Vec<String>,
    disabled: Vec<String>,
    theme: String,
    palette: String,
    score: String,
    attenuation: u8,
    rate_bias: i8,
}

#[derive(Clone, Copy)]
pub enum Choice {
    Theme,
    Palette,
    Score,
}

#[derive(Default)]
pub struct Entry {
    pub file: String,
    pub id: String,
    pub requires: Vec<String>,
    pub error: Option<String>,
    pub disabled: bool,
    pub rank: Option<usize>,
}

impl Entry {
    pub fn status(&self, held: bool) -> String {
        if self.disabled {
            "Off".into()
        } else if self.error.is_some() {
            "Blocked".into()
        } else if let Some(rank) = self.rank {
            if held {
                format!("Staged {rank:02}")
            } else {
                format!("On / {rank:02}")
            }
        } else {
            "Pending".into()
        }
    }
}

type Stamp = Vec<(String, u64, Option<SystemTime>)>;

#[derive(Default)]
pub struct Manager {
    pub entries: Vec<Entry>,
    pub auto: bool,
    pub rejected: bool,
    live: Vec<(String, String, usize)>,
    prefs: Preferences,
    prefs_error: bool,
    stamp: Stamp,
    elapsed: f32,
}

fn files(root: &Path, installing: bool) -> Result<Stamp, String> {
    let reserve = usize::from(installing);
    let mods = child(root, "mods")?;
    let mut stamp = Vec::new();
    if mods.try_exists().map_err(|e| e.to_string())? {
        for (i, entry) in fs::read_dir(mods).map_err(|e| e.to_string())?.enumerate() {
            if i + reserve >= 256 || stamp.len() + reserve > LIMIT {
                return Err("Limit: 32 packs, 256 directory entries".into());
            }
            let p = entry.map_err(|e| e.to_string())?.path();
            if p.extension().is_none_or(|e| e != "ron") {
                continue;
            }
            let Some(name) = p.file_name().and_then(|n| n.to_str()) else {
                eprintln!("Skipping non-UTF8 pack filename: {}", p.display());
                continue;
            };
            let meta = p.symlink_metadata().ok();
            stamp.push((
                name.into(),
                meta.as_ref().map_or(0, fs::Metadata::len),
                meta.and_then(|m| m.modified().ok()),
            ));
        }
    }
    if stamp.len() + reserve > LIMIT {
        return Err("Limit: 32 packs".into());
    }
    stamp.sort();
    Ok(stamp)
}

fn read_pack(root: &Path, file: &str) -> Result<Pack, String> {
    let path = child(root, &format!("mods/{file}"))?;
    read_limited(&path, BYTES)
}

impl Manager {
    pub fn start(&mut self) -> Result<Library, String> {
        let Some(root) = directory() else {
            return Library::stock();
        };
        // Don't overwrite malformed preferences with defaults on the next toggle.
        self.prefs_error = true;
        let path = child(&root, PREFS)?;
        if path.try_exists().map_err(|e| e.to_string())? {
            let prefs: Preferences =
                read_limited(&path, 128 * 1024).map_err(|e| format!("{PREFS}: {e}"))?;
            if prefs.attenuation > 100
                || !(-25..=25).contains(&prefs.rate_bias)
                || prefs.order.len() > LIMIT
                || prefs.disabled.len() > LIMIT
                || prefs
                    .order
                    .iter()
                    .chain(&prefs.disabled)
                    .any(|s| s.len() > 255)
                || [&prefs.theme, &prefs.palette, &prefs.score]
                    .into_iter()
                    .any(|id| !id.is_empty() && !named(id))
            {
                return Err(format!("Invalid {PREFS}"));
            }
            self.prefs = prefs;
        }
        self.prefs_error = false;
        let lib = self.scan(&root, Action::Refresh, 1)?;
        self.publish();
        Ok(lib)
    }

    fn publish(&mut self) {
        self.rejected = false;
        self.live = self
            .entries
            .iter()
            .filter_map(|e| e.rank.map(|rank| (e.file.clone(), e.id.clone(), rank)))
            .collect();
    }

    pub fn live_status(&self, entry: &Entry) -> String {
        match self.live.iter().find(|(file, _, _)| file == &entry.file) {
            Some((_, id, rank)) => format!("Live from this file: {rank:02} / {id}"),
            None => "Not live from this file".into(),
        }
    }

    pub fn faults(&self) -> usize {
        self.entries
            .iter()
            .filter(|e| !e.disabled && e.error.is_some())
            .count()
    }

    pub fn theme<'a>(&self, lib: &'a Library) -> Option<&'a super::Theme> {
        lib.themes.iter().find(|t| t.id == self.prefs.theme)
    }

    pub fn palette<'a>(&self, lib: &'a Library) -> Option<&'a crate::audio::Palette> {
        lib.palettes.iter().find(|p| p.id == self.prefs.palette)
    }

    pub fn score<'a>(&self, lib: &'a Library) -> Option<&'a crate::audio::Score> {
        lib.scores.iter().find(|s| s.id == self.prefs.score)
    }

    pub fn music_volume(&self) -> u8 {
        100 - self.prefs.attenuation
    }

    pub fn music_rate(&self) -> u8 {
        (100 + self.prefs.rate_bias) as u8
    }

    pub fn trim(&mut self, volume: bool, by: i32) -> Result<(), String> {
        if self.prefs_error {
            return Err("Repair modules.ron and restart first".into());
        }
        let mut prefs = self.prefs.clone();
        let step = by.signum() * 5;
        if volume {
            prefs.attenuation = (i32::from(prefs.attenuation) - step).clamp(0, 100) as u8;
        } else {
            prefs.rate_bias = (i32::from(prefs.rate_bias) + step).clamp(-25, 25) as i8;
        }
        super::save(PREFS, &prefs)?;
        self.prefs = prefs;
        Ok(())
    }

    pub fn cycle(&mut self, lib: &Library, choice: Choice, by: i32) -> Result<(), String> {
        if self.prefs_error {
            return Err("Repair modules.ron and restart first".into());
        }
        let mut prefs = self.prefs.clone();
        let (id, names): (&mut String, Vec<&str>) = match choice {
            Choice::Theme => (
                &mut prefs.theme,
                lib.themes.iter().map(|t| t.id.as_str()).collect(),
            ),
            Choice::Palette => (
                &mut prefs.palette,
                lib.palettes.iter().map(|t| t.id.as_str()).collect(),
            ),
            Choice::Score => (
                &mut prefs.score,
                lib.scores.iter().map(|t| t.id.as_str()).collect(),
            ),
        };
        let at = names
            .iter()
            .position(|name| *name == id.as_str())
            .map_or(0, |i| i + 1);
        let next = (at as i32 + by).rem_euclid(names.len() as i32 + 1) as usize;
        *id = next
            .checked_sub(1)
            .and_then(|i| names.get(i))
            .copied()
            .unwrap_or_default()
            .into();
        super::save(PREFS, &prefs)?;
        self.prefs = prefs;
        Ok(())
    }

    // Poll only while the developer has Modules open, never during play.
    pub fn changed(&mut self, dt: f32) -> Result<bool, String> {
        self.elapsed += dt;
        if !self.auto || self.elapsed < 1.0 {
            return Ok(false);
        }
        self.elapsed = 0.0;
        let root = directory().ok_or("No game folder")?;
        Ok(files(&root, false)? != self.stamp)
    }

    // A stable lock outside mods/ covers both the count and publication.
    // An unrelated editor need not participate; never wait in the UI.
    pub fn publish_pack(
        root: &Path,
        write: impl FnOnce() -> Result<(), String>,
    ) -> Result<(), String> {
        let path = child(root, "modules.lock")?;
        if path.try_exists().map_err(|e| e.to_string())? && !path.is_file() {
            return Err("Expected a regular modules.lock file".into());
        }
        let guard = fs::File::options()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(path)
            .map_err(|e| format!("Module lock: {e}"))?;
        guard
            .try_lock()
            .map_err(|e| format!("Module publication busy / retry: {e}"))?;
        files(root, true)?;
        write()
    }

    pub fn update(&mut self, action: Action, by: i32) -> Result<Library, String> {
        let root = directory().ok_or("No game folder")?;
        if self.prefs_error {
            return Err("Repair modules.ron and restart first".into());
        }
        if matches!(action, Action::Install) {
            Self::publish_pack(&root, || super::example(&root))?;
        }
        let lib = self.scan(&root, action, by)?;
        if matches!(action, Action::Refresh | Action::Install) && self.faults() > 0 {
            self.rejected = true;
            return Err("Reload held / fix or disable blocked files".into());
        }
        self.publish();
        Ok(lib)
    }

    fn scan(&mut self, root: &Path, action: Action, by: i32) -> Result<Library, String> {
        let stamp = files(root, false)?;
        let mut prefs = self.prefs.clone();
        let order = &self.prefs.order;
        let mut names: Vec<_> = stamp.iter().map(|(n, ..)| n.clone()).collect();
        names.sort_by_key(|n| order.iter().position(|v| v == n).unwrap_or(LIMIT));
        prefs.disabled.retain(|n| names.contains(n));
        match action {
            Action::Refresh | Action::Install => (),
            Action::DisableAll => prefs.disabled.clone_from(&names),
            Action::Toggle(i) | Action::Move(i) => {
                let file = &self.entries.get(i).ok_or("Reload list first")?.file;
                let pos = names
                    .iter()
                    .position(|n| n == file)
                    .ok_or("File gone / reload list")?;
                if matches!(action, Action::Toggle(_)) {
                    if prefs.disabled.contains(file) {
                        prefs.disabled.retain(|n| n != file);
                    } else {
                        prefs.disabled.push(file.clone());
                    }
                } else {
                    let cursor = (pos as i32 + by).clamp(0, names.len() as i32 - 1) as usize;
                    names.swap(pos, cursor);
                }
            }
        }
        let mut entries = Vec::new();
        let mut packs = Vec::new();
        for file in &names {
            let mut entry = Entry {
                file: file.clone(),
                disabled: prefs.disabled.contains(file),
                ..Entry::default()
            };
            let pack = match read_pack(root, file) {
                Ok(pack) => {
                    if !named(&pack.id)
                        || pack.requires.len() > LIMIT
                        || pack.requires.iter().any(|r| !named(r))
                    {
                        entry.error = Some(
                            "Bad pack ID or needs: 1-26 printable ASCII, max 32 dependencies"
                                .into(),
                        );
                        None
                    } else {
                        entry.id.clone_from(&pack.id);
                        entry.requires.clone_from(&pack.requires);
                        (!entry.disabled).then_some(pack)
                    }
                }
                Err(e) => {
                    entry.error = Some(e.chars().take(220).collect());
                    None
                }
            };
            entries.push(entry);
            packs.push(pack);
        }
        let lib = resolve(&mut entries, packs)?;
        for e in &entries {
            if !e.disabled
                && let Some(reason) = &e.error
            {
                eprintln!("{}: {reason}", e.file);
            }
        }
        if !matches!(action, Action::Refresh | Action::Install) {
            prefs.order = names;
            write_path(&child(root, PREFS)?, &prefs)?;
            self.prefs = prefs;
        }
        self.entries = entries;
        self.stamp = stamp;
        Ok(lib)
    }
}

// Stable topological ordering: the first ready file wins, not the first
// filename. Add into a private candidate so a late failure leaks no content.
fn resolve(entries: &mut [Entry], mut packs: Vec<Option<Pack>>) -> Result<Library, String> {
    let mut lib = Library::stock()?;
    loop {
        let ready = packs.iter_mut().enumerate().find(|(_, pack)| {
            pack.as_ref()
                .is_some_and(|p| p.requires.iter().all(|id| lib.packs.contains(id)))
        });
        let Some((index, slot)) = ready else { break };
        let Some(pack) = slot.take() else { break };
        let conflict = entries
            .iter()
            .find(|e| e.id == pack.id && e.rank.is_some())
            .map(|e| format!("Duplicate ID: {} already loaded", e.file));
        let entry = entries.get_mut(index).ok_or("Missing module row")?;
        if conflict.is_some() {
            entry.error = conflict;
            continue;
        }
        let mut candidate = lib.clone();
        match candidate.add(pack) {
            Ok(()) => {
                entry.rank = Some(lib.packs.len());
                lib = candidate;
            }
            Err(e) => entry.error = Some(e.chars().take(180).collect()),
        }
    }
    let off: Vec<_> = entries
        .iter()
        .filter(|e| e.disabled)
        .map(|e| e.id.clone())
        .collect();
    let failed: Vec<_> = entries
        .iter()
        .filter(|e| !e.disabled && e.error.is_some())
        .map(|e| e.id.clone())
        .collect();
    for (entry, pack) in entries.iter_mut().zip(&packs) {
        if let Some(p) = pack {
            entry.error = Some(blocked(p, &lib, &packs, &off, &failed));
        }
    }
    Ok(lib)
}

fn blocked<'a>(
    mut pack: &'a Pack,
    lib: &Library,
    pending: &'a [Option<Pack>],
    off: &[String],
    failed: &[String],
) -> String {
    let mut chain = vec![pack.id.as_str()];
    while let Some(id) = pack.requires.iter().find(|id| !lib.packs.contains(id)) {
        if chain.contains(&id.as_str()) {
            chain.push(id);
            return format!("Cycle: {}", chain.join(" > "));
        }
        chain.push(id);
        let Some(next) = pending.iter().flatten().find(|p| p.id == *id) else {
            let reason = if failed.contains(id) {
                "Blocked"
            } else if off.contains(id) {
                "Disabled"
            } else {
                "Missing"
            };
            return format!("{reason}: {id} / {}", chain.join(" > "));
        };
        pack = next;
    }
    "Dependency blocked".into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn providers_precede_dependents_and_failed_candidates_never_publish() {
        let sources = [
            r#"(id:"consumer", requires:["base"])"#,
            r#"(id:"loop", requires:["back"])"#,
            r#"(id:"back", requires:["loop"])"#,
            r#"(id:"fault", chords:[(id:"Leak", rhythm:5, force:0.4, effect:Mend, tone:1.0)],
                movements:[(id:"Impossible", gravity:0.0, air:10.0, jump:300.0, friction:2.0)])"#,
            r#"(id:"base")"#,
            r#"(id:"orphan", requires:["fault"])"#,
            r#"(id:"missing", requires:["unknown"])"#,
        ];
        let packs = sources.map(|s| ron::from_str::<Pack>(s).unwrap());
        let mut entries: Vec<_> = packs
            .iter()
            .map(|p| Entry {
                id: p.id.clone(),
                ..Entry::default()
            })
            .collect();
        let lib = resolve(&mut entries, packs.into_iter().map(Some).collect()).unwrap();
        assert!(entries[4].rank.is_some() && entries[4].rank < entries[0].rank);
        assert!(entries[1].error.as_ref().unwrap().contains("Cycle"));
        assert!(entries[5].error.as_ref().unwrap().contains("Blocked"));
        assert!(entries[6].error.as_ref().unwrap().contains("Missing"));
        assert!(lib.chords.iter().all(|c| c.id != "Leak"));
    }

    #[test]
    fn example_designs_survive_serialization_and_pack_reordering() {
        use crate::settings::Rules;
        let mut lib = Library::stock().unwrap();
        let example = || ron::from_str::<Pack>(include_str!("orbit.ron")).unwrap();
        let extra = || {
            ron::from_str::<Pack>(
                r#"(id:"music", chords:[
            (id:"Dawn", rhythm:10, force:0.25, effect:Chain, tone:0.8)])"#,
            )
            .unwrap()
        };
        lib.add(example()).unwrap();
        lib.add(extra()).unwrap();
        let mut look = crate::tests::arena().w.look();
        look.gear = lib
            .equipment
            .iter()
            .find(|e| e.id == "Sundial")
            .unwrap()
            .gear;
        lib.garments
            .iter()
            .find(|g| g.id == "Eclipse parka")
            .unwrap()
            .apply(&mut look.avatar);
        let mut rules = Rules::default();
        lib.movements
            .iter()
            .find(|m| m.id == "Moonwalk")
            .unwrap()
            .apply(&mut rules);
        let saved = ron::ser::to_string(&(look, rules)).unwrap();
        let (restored, rules): (crate::content::Look, Rules) = ron::from_str(&saved).unwrap();
        let mut other = Library::stock().unwrap();
        other.add(extra()).unwrap();
        other.add(example()).unwrap();
        assert!(restored.valid() && rules.valid());
        assert_eq!(other.chord(restored.gear).unwrap().id, "Perihelion");
        assert!(
            other
                .garments
                .iter()
                .any(|g| g.id == "Eclipse parka" && g.worn(restored.avatar))
        );
        assert!(
            other
                .movements
                .iter()
                .any(|m| m.id == "Moonwalk" && m.active(&rules))
        );
        assert!(Library::stock().unwrap().chord(restored.gear).is_some());
    }
}
