//! Workshop exchange is a patch against an authored room, never a savegame.
//! The map key chooses a directory; nothing inside the file chooses a path.
use super::{Editor, Layout};
use crate::api::{Block, Kind, Light, Prop, Room};
use crate::content::{self, Pattern, Texture, Variant};
use crate::items::PARCEL;
use crate::maps::Map;
use crate::save::valid_layout;
use crate::sim::Sim;
use crate::space::Space;
use glam::Vec3;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

pub const SHEETS: usize = 99;
const VERSION: u8 = 1;

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Sheet {
    version: u8,
    map: Map,
    base: u64,
    removed: Vec<u32>,
    props: Vec<Prop>,
    lights: Vec<Light>,
}

fn encode(value: &impl Serialize) -> Result<String, String> {
    ron::ser::to_string(value).map_err(|e| e.to_string())
}

// Compatibility check only, not a trust decision. A new wall or reassigned
// authored ID should never silently change what a previously shared edit does.
fn signature(room: &Room) -> Result<u64, String> {
    let data = (
        &room.blocks,
        &room.props,
        &room.lights,
        room.spawn,
        room.yaw,
        &room.places,
        &room.bots,
    );
    Ok(seed::from_text(&encode(&data)?))
}

fn compatible(kind: Kind, original: Kind) -> bool {
    match (kind, original) {
        (Kind::Loose | Kind::Fixed, _) | (Kind::Breakable, Kind::Breakable) => true,
        (Kind::Switch(a), Kind::Switch(b)) => a == b,
        (Kind::Swing(a), Kind::Swing(b)) => a == b,
        (Kind::Lift(a), Kind::Lift(b)) | (Kind::Slide(a), Kind::Slide(b)) => a == b,
        _ => false,
    }
}

impl Sheet {
    fn capture(sim: &Sim) -> Result<Self, String> {
        let layout = Layout::from(sim);
        let originals: BTreeMap<_, _> = sim.room.props.iter().map(|p| (p.id, p)).collect();
        let present: HashSet<_> = layout.props.iter().map(|p| p.id).collect();
        let removed = originals
            .keys()
            .filter(|id| !present.contains(*id))
            .copied()
            .collect();
        let mut props = Vec::new();
        for mut p in layout.props {
            p.vel = Vec3::ZERO;
            if let Some(base) = originals.get(&p.id)
                && encode(base)? == encode(&p)?
            {
                continue;
            }
            props.push(p);
        }
        Ok(Self {
            version: VERSION,
            map: sim.map,
            base: signature(&sim.room)?,
            removed,
            props,
            lights: layout.lights,
        })
    }

    fn resolve(&self, sim: &Sim) -> Result<Layout, String> {
        let room = &sim.room;
        if self.version != VERSION || self.map != sim.map || self.base != signature(room)? {
            return Err("Layout requires the matching map and base revision".into());
        }
        if self.removed.len() > room.props.len() || !valid_layout(&self.props, &self.lights) {
            return Err("Invalid layout values, duplicate IDs or object limit".into());
        }
        // Existing switches address the original light order. Only color and
        // power can change on those lights. New workshop lights stand alone.
        if self.lights.len() < room.lights.len()
            || self.lights.iter().enumerate().any(|(i, l)| {
                l.color > 0xffffff
                    || match room.lights.get(i) {
                        Some(base) => {
                            l.group != base.group || l.pos != base.pos || l.radius != base.radius
                        }
                        None => l.group != 0 || l.radius <= 0.0,
                    }
            })
        {
            return Err("Invalid light or changed base light identity".into());
        }
        let mut props: BTreeMap<_, _> = room.props.iter().map(|p| (p.id, p)).collect();
        let last = props.keys().next_back().copied().unwrap_or(0);
        for id in &self.removed {
            if props.remove(id).is_none() {
                return Err(format!("Unknown or repeated removal: {id}"));
            }
        }
        for p in &self.props {
            if p.id >= PARCEL
                || p.vel != Vec3::ZERO
                || p.parts.is_empty()
                || p.parts.iter().any(|b| b.color > 0xffffff)
                || (!matches!(p.kind, Kind::Fixed) && !p.parts.iter().any(|b| b.solid))
                || p.name.trim().is_empty()
                || p.name.chars().any(char::is_control)
            {
                return Err(format!("Invalid workshop prop {}", p.id));
            }
            let matches = |base: &Prop| {
                p.name == base.name
                    && compatible(p.kind, base.kind)
                    && p.parts
                        .iter()
                        .map(|b| b.solid)
                        .eq(base.parts.iter().map(|b| b.solid))
            };
            if p.id <= last {
                if !props.get(&p.id).is_some_and(|base| matches(base)) {
                    return Err(format!("Cannot replace base identity {}", p.id));
                }
            } else if !matches!(p.kind, Kind::Loose | Kind::Fixed)
                && !room.props.iter().any(matches)
            {
                return Err(format!("Unrecognized mechanism {}", p.id));
            }
            props.insert(p.id, p);
        }
        let props: Vec<_> = props.into_values().cloned().collect();
        if !valid_layout(&props, &self.lights) {
            return Err("Combined layout exceeds limits".into());
        }
        // Check the recipient's actual fixed geometry, not a floor or bounds
        // supplied by the author of the file. Staged space is never rendered.
        let mut space = Space::new(room);
        space.sync(&props);
        if !space.clear(room.spawn + Vec3::Y * 0.01, 2.1) {
            return Err("Keep the base entry clear for all character heights".into());
        }
        if room
            .places
            .iter()
            .any(|(_, p)| space.spawn(*p, 2.1).is_none())
        {
            return Err("Layout blocks a travel destination".into());
        }
        Ok(Layout {
            props,
            lights: self.lights.clone(),
            selected: None,
        })
    }
}

// A texture is a thin, non-solid inlay on the local +Y face. Only the
// single solid of a Workshop form supplies collision, even after repainting.
fn paint(p: &mut Prop, t: &Texture) -> Result<(), String> {
    let Some(mut base) = p.parts.first().copied() else {
        return Err("Empty model".into());
    };
    if !base.solid
        || p.parts.iter().skip(1).any(|part| part.solid)
        || !matches!(p.kind, Kind::Fixed | Kind::Loose)
    {
        return Err("Choose a single-panel Workshop form".into());
    }
    base.mat = t.mat;
    base.color = t.color;
    p.parts.clear();
    p.parts.push(base);
    let n = t.cells;
    let (cols, rows) = match t.pattern {
        Pattern::Stripes => (n, 1),
        Pattern::Crosswalk => (1, n),
        Pattern::Checks => (n, n),
    };
    let dx = base.half.x / f32::from(cols);
    let dz = base.half.z / f32::from(rows);
    for x in 0..cols {
        for z in 0..rows {
            if (x + z).is_multiple_of(2) {
                let offset = Vec3::new(
                    (2.0 * f32::from(x) + 1.0) * dx - base.half.x,
                    base.half.y,
                    (2.0 * f32::from(z) + 1.0) * dz - base.half.z,
                );
                p.parts.push(Block {
                    center: base.center + base.rot * offset,
                    rot: base.rot,
                    half: Vec3::new(dx * 0.98, 0.002, dz * 0.98),
                    color: t.ink,
                    mat: t.mat,
                    solid: false,
                });
            }
        }
    }
    Ok(())
}

impl Editor {
    pub fn texture(&mut self, sim: &mut Sim, index: usize) -> Result<(), String> {
        let t = sim.lib.textures.get(index).ok_or("Choose a texture")?;
        let mut next = Layout::from(sim);
        let p = next
            .props
            .iter_mut()
            .find(|p| Some(p.id) == sim.selected)
            .ok_or("Select a placed form")?;
        if sim.room.props.iter().any(|original| original.id >= p.id) {
            return Err("Place a new form first; base models are protected".into());
        }
        paint(p, t)?;
        self.commit(sim, next)
    }

    // Reference an export, never inline or execute paths supplied by a pack.
    pub fn register(&self, sim: &Sim) -> Result<String, String> {
        let root = content::directory().ok_or("No writable game folder")?;
        self.register_at(sim, &root)
    }

    fn register_at(&self, sim: &Sim, root: &Path) -> Result<String, String> {
        let sheet: Sheet = content::read_path(&self.sheet_path(sim.map, root)?)
            .map_err(|e| format!("Export {} first: {e}", self.sheet_name()))?;
        sheet.resolve(sim)?;
        let slot = self.sheet + 1;
        let map = sim.map.id();
        let name = format!("level-{map}-{slot:02}");
        let id = format!("{} {slot:02}", sim.map.label());
        let text = format!(
            r#"(id: "{name}", requires: ["block"],
    levels: [(id: "{id}", map: {map}, slot: {slot})],
)"#
        );
        if sim.lib.packs.contains(&name) || sim.lib.levels.iter().any(|v| v.id == id) {
            return Err("Level ID already in use; choose another slot".into());
        }
        content::Manager::publish_pack(root, || {
            let path = content::child(root, &format!("mods/{name}.ron"))?;
            publish(&path, text.as_bytes())
        })?;
        Ok(id)
    }

    pub fn variant(&mut self, sim: &mut Sim, level: &Variant) -> Result<(), String> {
        let root = content::directory().ok_or("No game folder")?;
        self.variant_at(sim, level, &root)
    }

    fn variant_at(&mut self, sim: &mut Sim, level: &Variant, root: &Path) -> Result<(), String> {
        if level.map != sim.map || !(1..=SHEETS).contains(&level.slot) {
            return Err("Choose the matching base map and slot".into());
        }
        let old = self.sheet;
        self.sheet = level.slot - 1;
        let result = self.exchange_at(sim, false, root);
        self.sheet = old;
        result
    }

    pub fn sheet_name(&self) -> String {
        format!("layout-{:02}.ron", self.sheet.saturating_add(1))
    }

    fn sheet_path(&self, map: Map, root: &Path) -> Result<PathBuf, String> {
        if self.sheet >= SHEETS {
            return Err("Choose a workshop slot".into());
        }
        content::child(
            root,
            &format!("workshop/{}/{}", map.id(), self.sheet_name()),
        )
    }

    pub fn exchange(&mut self, sim: &mut Sim, export: bool) -> Result<(), String> {
        let root = content::directory().ok_or("No writable game folder")?;
        self.exchange_at(sim, export, &root)
    }

    fn exchange_at(&mut self, sim: &mut Sim, export: bool, root: &Path) -> Result<(), String> {
        if sim.held.is_some() {
            return Err("Release the carried prop before sharing".into());
        }
        let path = self.sheet_path(sim.map, root)?;
        if export {
            let sheet = Sheet::capture(sim)?;
            sheet.resolve(sim)?;
            let pretty = ron::ser::PrettyConfig::new().depth_limit(5);
            let text = ron::ser::to_string_pretty(&sheet, pretty).map_err(|e| e.to_string())?;
            publish(&path, text.as_bytes())?;
            sim.say(format!(
                "Exported workshop/{}/{}",
                sim.map.id(),
                self.sheet_name()
            ));
        } else {
            let sheet: Sheet =
                content::read_path(&path).map_err(|e| format!("{}: {e}", self.sheet_name()))?;
            let next = sheet.resolve(sim)?;
            self.commit(sim, next)?;
            sim.say(format!(
                "Imported {}   /   CTRL Z to undo",
                self.sheet_name()
            ));
        }
        Ok(())
    }
}

// A complete, synced file first; the final name appears in one no-replace
// operation, even if two instances choose the same number concurrently.
fn publish(path: &Path, bytes: &[u8]) -> Result<(), String> {
    if bytes.len() > 16_000_000 {
        return Err("Workshop file exceeds 16 MB".into());
    }
    let folder = path.parent().ok_or("No workshop directory")?;
    let staging = window::data::Slots::at(Some(folder.to_owned()), "part");
    let temp = staging.save(|n| format!("layout-write-{n}"), bytes)?;
    let result = fs::hard_link(&temp.path, path);
    if let Err(e) = fs::remove_file(&temp.path) {
        eprintln!("Workshop staging cleanup: {e}");
    }
    result.map_err(|e| match e.kind() {
        std::io::ErrorKind::AlreadyExists => "File exists; choose another workshop slot".into(),
        _ => format!("Cannot publish workshop layout: {e}"),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::items::Cargo;
    use crate::props::Edit;
    use crate::tests::arena;

    #[test]
    fn fresh_maps_need_no_replacements() {
        for map in Map::ALL {
            let sim = Sim::new(map, map.build(), content::Library::stock().unwrap()).unwrap();
            let sheet = Sheet::capture(&sim).unwrap();
            assert!(sheet.removed.is_empty() && sheet.props.is_empty());
            let layout = sheet.resolve(&sim).unwrap();
            assert_eq!(layout.props.len(), sim.room.props.len());
        }
    }

    #[test]
    fn round_trip_is_no_clobber_undoable_and_keeps_local_parcels() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join(format!("../../target/hr-workshop-{}", std::process::id()));
        fs::create_dir_all(root.parent().unwrap()).unwrap();
        fs::create_dir(&root).unwrap();
        let mut sim = arena();
        let mut editor = Editor::default();
        let case = sim
            .w
            .bag
            .items
            .iter()
            .find(|it| it.cargo == Cargo::Case)
            .copied()
            .unwrap();
        editor.apply(&mut sim, Edit::Place, 1).unwrap();
        let object = sim.selected.unwrap();
        let pos = sim.w.props[0].pos;
        editor.apply(&mut sim, Edit::Lamp, 1).unwrap();
        editor.exchange_at(&mut sim, true, &root).unwrap();
        editor.undo(&mut sim, false);
        editor.undo(&mut sim, false);
        assert!(sim.drop_item(case.id));
        let inventory = sim.w.bag.clone();
        let parcel = sim.w.props[0].pos;
        assert!(editor.exchange_at(&mut sim, true, &root).is_err());
        #[derive(Deserialize)]
        struct Manifest {
            levels: Vec<Variant>,
        }
        let id = editor.register_at(&sim, &root).unwrap();
        assert!(editor.register_at(&sim, &root).is_err());
        let mut files = fs::read_dir(root.join("mods")).unwrap();
        let path = files.next().unwrap().unwrap().path();
        let manifest: Manifest = content::read_path(&path).unwrap();
        let level = &manifest.levels[0];
        assert_eq!(level.id, id);
        editor.sheet = 4;
        editor.variant_at(&mut sim, level, &root).unwrap();
        assert_eq!(editor.sheet, 4);
        let probe = |s: &Sim| s.space.ray(pos + Vec3::Y * 3.0, Vec3::NEG_Y * 5.0).id;
        assert_eq!(probe(&sim), object);
        assert_eq!(sim.w.lights.len(), 1);
        editor.undo(&mut sim, false);
        assert_ne!(probe(&sim), object);
        assert!(sim.w.lights.is_empty());
        editor.undo(&mut sim, true);
        assert_eq!(probe(&sim), object);
        assert_eq!(sim.w.bag, inventory);
        assert_eq!(
            sim.w
                .props
                .iter()
                .filter(|p| p.id == case.parcel_id() && p.pos == parcel)
                .count(),
            1
        );
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn rejects_wrong_map_revision_identity_and_obstructions() {
        let mut sim = arena();
        let mut editor = Editor::default();
        editor.apply(&mut sim, Edit::Place, 1).unwrap();
        let mut sheet = Sheet::capture(&sim).unwrap();
        sheet.map = Map::Concrete;
        assert!(sheet.resolve(&sim).is_err());
        sheet.map = sim.map;
        sheet.base ^= 1;
        assert!(sheet.resolve(&sim).is_err());
        sheet.base ^= 1;
        let original = sheet.props[0].clone();
        sheet.props.push(original.clone());
        assert!(sheet.resolve(&sim).is_err());
        sheet.props.pop();
        sheet.props[0].id = PARCEL | 1;
        assert!(sheet.resolve(&sim).is_err());
        sheet.props[0] = original;
        sheet.props[0].pos = sim.eye();
        assert!(sheet.resolve(&sim).is_err());
        assert_eq!(sim.pointed(8.0), sim.selected);
        assert_eq!(editor.undo.len(), 1);
    }
}
