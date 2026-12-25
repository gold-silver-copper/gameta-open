//! The game's content, loaded once from `assets/data` and never changed:
//! the manifest (`content.manifest.ron`) names the files, and each
//! definition is named by a `DefId` handed out as it loads, its text id
//! (`weapon.condor_lmg`) looked up once. Items and kits hold `DefId`s; no
//! definition is copied.
//!
//! The tables grow field by field as the PRs play them; a field the code
//! doesn't read yet is left out, and serde skips it in the file.

pub mod ballistics;
pub mod items;
pub mod materials;
pub mod people;
pub mod plan;

use std::{collections::BTreeMap, fmt, path::Path};

use serde::{Deserialize, de::DeserializeOwned};
use voxphys::Surfaces;
use voxphys::matter::{MaterialId, Materials};

pub use self::{
    ballistics::Ballistics,
    items::{ItemDef, ItemKind},
    materials::{GameMaterial, MaterialLook},
    people::PeopleRules,
    plan::{Fixtures, Plan},
};
use crate::ids::{DefId, LookId, ModelId};

/// The manifest's file name, in the data directory.
pub const MANIFEST: &str = "content.manifest.ron";

/// The schema the files are written in; a manifest of another is refused.
const SCHEMA_VERSION: u32 = 2;

#[derive(Debug, Deserialize)]
struct Manifest {
    schema_version: u32,
    /// The item files, in order.
    items: Vec<String>,
    materials: String,
    ballistics: String,
    fixtures: String,
    people: String,
    gunfight: String,
    senses: String,
    minds: String,
    archetypes: String,
    kits: String,
    appearance: String,
    tasks: String,
}

/// Everything the data defines.
#[derive(Debug)]
pub struct Content {
    items: Vec<ItemDef>,
    item_ids: BTreeMap<String, DefId>,
    /// The engine's table of materials as the data defines them (the
    /// physics' own copy gains the sheets laid of them).
    pub materials: Materials,
    /// The game's rows, by the same places.
    game_materials: Vec<GameMaterial>,
    pub surfaces: Surfaces,
    pub ballistics: Ballistics,
    pub fixtures: Fixtures,
    /// The rules for people: the rig, zones, damage, armour, recoil.
    pub people: PeopleRules,
    /// How people look.
    pub appearance: crate::body::look::Appearances,
    /// The gunfight's generator.
    pub plan: Plan,
    /// The one rule of sight and of hearing.
    pub senses: crate::sight::Senses,
    /// The bots: their minds, archetypes and kits.
    pub minds: crate::bots::Minds,
    pub archetypes: Vec<crate::bots::Archetype>,
    pub kits: Vec<crate::bots::Kit>,
    /// How long the hands' tasks take.
    pub tasks: crate::tasks::Timings,
    /// The models' names (`assets/models/<name>.ron`) in `ModelId` order,
    /// each item's model, and the kits' looks' names in `LookId` order.
    models: Vec<String>,
    item_models: Vec<Option<ModelId>>,
    looks: Vec<String>,
}

impl Content {
    /// Loads the manifest in `dir` and every file it names.
    pub fn load(dir: &Path) -> Result<Self, ContentError> {
        let manifest: Manifest = read(dir, MANIFEST)?;
        if manifest.schema_version != SCHEMA_VERSION {
            return Err(ContentError {
                file: MANIFEST.into(),
                message: format!(
                    "schema_version {} (this build reads {SCHEMA_VERSION})",
                    manifest.schema_version
                ),
            });
        }
        let refused = |file: &str| {
            let file = file.to_owned();
            move |message: String| ContentError {
                file: file.clone(),
                message,
            }
        };
        let file: materials::MaterialsFile = read(dir, &manifest.materials)?;
        let tables = file.tables().map_err(refused(&manifest.materials))?;
        // Each file is read and checked as its field is made, in this order.
        let mut content = Self {
            items: Vec::new(),
            item_ids: BTreeMap::new(),
            materials: tables.engine,
            game_materials: tables.game,
            surfaces: tables.surfaces,
            ballistics: checked(dir, &manifest.ballistics, Ballistics::problem)?,
            plan: {
                let options = ron::Options::default()
                    .with_default_extension(ron::extensions::Extensions::UNWRAP_VARIANT_NEWTYPES);
                let plan: Plan = read_with(dir, &manifest.gunfight, &options)?;
                if let Some(message) = plan.problem().or_else(|| plan.loadout.problem()) {
                    return Err(refused(&manifest.gunfight)(message));
                }
                plan
            },
            senses: checked(dir, &manifest.senses, crate::sight::Senses::problem)?,
            minds: checked(dir, &manifest.minds, crate::bots::Minds::problem)?,
            people: checked(dir, &manifest.people, PeopleRules::problem)?,
            tasks: checked(dir, &manifest.tasks, crate::tasks::Timings::problem)?,
            appearance: checked(
                dir,
                &manifest.appearance,
                crate::body::look::Appearances::problem,
            )?,
            fixtures: read(dir, &manifest.fixtures)?,
            archetypes: read(dir, &manifest.archetypes)?,
            kits: read(dir, &manifest.kits)?,
            models: Vec::new(),
            item_models: Vec::new(),
            looks: Vec::new(),
        };
        for file in &manifest.items {
            let defs: Vec<ItemDef> = read(dir, file)?;
            for def in defs {
                let id = DefId(
                    u32::try_from(content.items.len()).map_err(|_| ContentError {
                        file: file.clone(),
                        message: "more items than a DefId counts".into(),
                    })?,
                );
                if content.item_ids.insert(def.id.clone(), id).is_some() {
                    return Err(refused(file)(format!("item id {:?} defined twice", def.id)));
                }
                content.items.push(def);
            }
        }
        content.index_models_and_looks();
        content.check_names().map_err(refused(&manifest.gunfight))?;
        crate::bots::check(&content).map_err(refused(&manifest.kits))?;
        crate::loadout::check(&content).map_err(refused(&manifest.gunfight))?;
        Ok(content)
    }

    /// The models and looks by name: each item's model (a gun's by its
    /// class, anything else's by its category, lower case), each kit's look.
    fn index_models_and_looks(&mut self) {
        let name = |d: &ItemDef| match (&d.model, d.weapon()) {
            (Some(m), _) => m.clone(),
            (None, Some(w)) => w.class.model().to_owned(),
            (None, None) => format!("{:?}", d.category()).to_lowercase(),
        };
        let mut models: Vec<String> = self.items.iter().map(name).collect();
        models.sort_unstable();
        models.dedup();
        self.item_models = self
            .items
            .iter()
            .map(|d| {
                let at = models.iter().position(|m| *m == name(d))?;
                u16::try_from(at).ok().map(ModelId)
            })
            .collect();
        self.models = models;
        let mut looks: Vec<String> = self.kits.iter().map(|k| k.look.clone()).collect();
        looks.sort_unstable();
        looks.dedup();
        self.looks = looks;
    }

    /// The model `def` is drawn as.
    pub fn model_of(&self, def: DefId) -> Option<ModelId> {
        self.item_models.get(def.0 as usize).copied().flatten()
    }

    /// A model's name (`assets/models/<name>.ron`).
    pub fn model_name(&self, id: ModelId) -> &str {
        self.models.get(id.index()).map_or("", String::as_str)
    }

    /// Every model's name, in `ModelId` order.
    pub fn models(&self) -> &[String] {
        &self.models
    }

    /// The look named `name`.
    pub fn look_of(&self, name: &str) -> Option<LookId> {
        let at = self.looks.iter().position(|l| l == name)?;
        u16::try_from(at).ok().map(LookId)
    }

    /// A look's name (`kits.ron`'s `look`).
    pub fn look_name(&self, id: LookId) -> &str {
        self.looks.get(id.index()).map_or("", String::as_str)
    }

    /// Every look's name, in `LookId` order.
    pub fn looks(&self) -> &[String] {
        &self.looks
    }

    /// The archetype with text id `name`.
    pub fn archetype(&self, name: &str) -> Option<&crate::bots::Archetype> {
        self.archetypes.iter().find(|a| a.id == name)
    }

    /// The kit with text id `name`.
    pub fn kit(&self, name: &str) -> Option<&crate::bots::Kit> {
        self.kits.iter().find(|k| k.id == name)
    }

    /// Every material and item the generator and the fixtures name is in
    /// the tables.
    fn check_names(&self) -> Result<(), String> {
        let m = &self.plan.map;
        let f = &self.fixtures;
        let mut names = m.materials();
        names.extend([
            f.berm.material.as_str(),
            &f.boards.material,
            &f.shards.material,
            &f.sill,
        ]);
        for prop in f.props.values() {
            names.push(&prop.material);
            names.extend(prop.model.iter().filter_map(plan::Prim::of_material));
        }
        if let Some(missing) = names.into_iter().find(|n| self.materials.id(n).is_none()) {
            return Err(format!("{missing}: no such material"));
        }
        if let Some(missing) = m.props().into_iter().find(|n| !f.props.contains_key(*n)) {
            return Err(format!("{missing}: no such prop"));
        }
        Ok(())
    }

    /// The item definition `id` names.
    pub fn item(&self, id: DefId) -> Option<&ItemDef> {
        self.items.get(id.0 as usize)
    }

    /// The item definition with text id `name` (`weapon.condor_lmg`).
    pub fn item_id(&self, name: &str) -> Option<DefId> {
        self.item_ids.get(name).copied()
    }

    /// Every item definition with its id, in file order.
    pub fn items(&self) -> impl Iterator<Item = (DefId, &ItemDef)> {
        (0u32..).map(DefId).zip(&self.items)
    }

    /// The game's row of material `id` of `materials` (the physics' table:
    /// a sheet laid of a material is its solid's).
    pub fn material(&self, materials: &Materials, id: MaterialId) -> Option<&GameMaterial> {
        self.game_materials
            .get(usize::from(materials.solid_of(id).0))
    }

    /// How material `id` of `materials` (the physics' table) is drawn.
    pub fn material_look(&self, materials: &Materials, id: MaterialId) -> Option<&MaterialLook> {
        self.material(materials, id).map(|m| &m.look)
    }
}

/// A problem with the content: the file, and what in it.
#[derive(Debug, Clone, PartialEq)]
pub struct ContentError {
    pub file: String,
    pub message: String,
}

impl fmt::Display for ContentError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.file, self.message)
    }
}

impl std::error::Error for ContentError {}

/// `file` read (`read`), and refused for the `problem` it has, if any.
fn checked<T: DeserializeOwned>(
    dir: &Path,
    file: &str,
    problem: impl Fn(&T) -> Option<String>,
) -> Result<T, ContentError> {
    let value = read(dir, file)?;
    match problem(&value) {
        Some(message) => Err(ContentError {
            file: file.to_owned(),
            message,
        }),
        None => Ok(value),
    }
}

/// Reads `file` (relative to `dir`) as RON. A refusal names the path to
/// the field refused, why, and where it is in the file
/// (`[3].mass_kg: expected a float (12:30-12:34)`).
fn read<T: DeserializeOwned>(dir: &Path, file: &str) -> Result<T, ContentError> {
    read_with(dir, file, &ron::Options::default())
}

/// `file`'s bytes: read from `dir`, or, in a browser, built in (build.rs).
#[cfg(not(target_family = "wasm"))]
fn bytes(dir: &Path, file: &str) -> Result<Vec<u8>, String> {
    std::fs::read(dir.join(file)).map_err(|e| e.to_string())
}

#[cfg(target_family = "wasm")]
fn bytes(_: &Path, file: &str) -> Result<Vec<u8>, String> {
    mod built {
        include!(concat!(env!("OUT_DIR"), "/content.rs"));
    }
    let found = built::FILES.iter().find(|(name, _)| *name == file);
    let (_, text) = found.ok_or("not built in")?;
    Ok(text.as_bytes().to_vec())
}

/// Like [`read`], with caller-chosen RON options.
fn read_with<T: DeserializeOwned>(
    dir: &Path,
    file: &str,
    options: &ron::Options,
) -> Result<T, ContentError> {
    let error = |message: String| ContentError {
        file: file.to_owned(),
        message,
    };
    let bytes = bytes(dir, file).map_err(error)?;
    let refused = |e: ron::error::SpannedError| format!("{} ({})", e.code, e.span);
    let mut deserializer = ron::Deserializer::from_bytes_with_options(&bytes, options)
        .map_err(|e| error(refused(e)))?;
    let value = serde_path_to_error::deserialize(&mut deserializer).map_err(|e| {
        let path = e.path().to_string();
        error(format!(
            "{path}: {}",
            refused(deserializer.span_error(e.into_inner()))
        ))
    })?;
    deserializer
        .end()
        .map_err(|e| error(refused(deserializer.span_error(e))))?;
    Ok(value)
}
