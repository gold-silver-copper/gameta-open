//! The authored models (`assets/models/*.ron`): a person's parts, what it
//! wears over them and the guns it holds, each a small grid of voxels at
//! the drawing's density (32 a metre) in its own frame, built as the
//! renderer starts from a list of shapes and checked. A voxel names a
//! palette slot (skin, top, band, metal…) and a shade, not a colour: the
//! look a person wears (`looks.ron`) gives each slot its colour, so one
//! model shows every kit.
//!
//! A model file is `(steps: [...], points: {...})`: each step a shape and
//! what it does there, in order, a later over an earlier.
//! - `Box((x0, y0, z0), (x1, y1, z1))`: the voxels from one corner to the
//!   other, both kept (voxel coordinates: voxel `(i, j, k)` spans `i..i+1`
//!   thirty-seconds of a metre each way);
//! - `Round((x, y, z), (hx, hy, hz))`: the voxels whose centres lie in the
//!   ellipsoid of that centre and half sizes (voxels);
//! - `Bar((x, y, z), (x, y, z), r)`: those within `r` of the line between.
//!
//! `Add(slot, shade)` fills them, `Paint(slot, shade)` recolours only those
//! already filled, `Cut` empties them. A shade (-1, 0 or 1) is a step
//! darker or lighter on the slot's ramp. `points` names places in the
//! model (voxels): a gun's `muzzle` and `support` (where the other hand
//! holds it).
//!
//! The frames, as the sim poses them (`Figure`): a part's origin the middle
//! of its capsule, +Z toward its near joint, +X forward, +Y its left at rest
//! (a foot along +X, heel to toe); a gun's at its grip, +X along the bore, +Z
//! its top.

use std::collections::BTreeMap;

use glam::{IVec3, Vec3};
use serde::Deserialize;
use voxphys::matter::{MaterialId, Object, Voxel};

use crate::DrawError;
use crate::look::{Ramp, Tone};
use gunfight_sim::{
    body::{PARTS, Part},
    content::items::Category,
};

mod files {
    include!(concat!(env!("OUT_DIR"), "/models.rs"));
}

/// The models' voxel (m): the drawing's.
pub const VOXEL_M: f32 = 1.0 / 32.0;
/// The most voxels a shape may reach across, each way.
const MOST_SPAN: i32 = 96;
/// The furthest voxel coordinate a model step may touch (keeps `p + 1` in
/// `Object::bounds()` and stretching strictly representable).
const MOST_COORD: i32 = 16_384;

/// What a voxel shows: the look gives each its colour.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Deserialize)]
pub enum Slot {
    Skin,
    Hair,
    Top,
    Legs,
    Boots,
    Gloves,
    /// An armband's cloth (the worn band's colour).
    Band,
    Helmet,
    Vest,
    Plate,
    Pack,
    Webbing,
    Metal,
    Furniture,
    Wood,
    Glass,
    Dark,
    /// The upper arm and the forearm, apart from the shirt.
    Sleeve,
    Forearm,
    /// A cloth's second and third tone (camouflage's blotches, a check's
    /// squares), over the top, the legs and the sleeve.
    TopB,
    TopC,
    LegsB,
    LegsC,
    SleeveB,
    /// A dressing's paper and its cross.
    White,
    Red,
    /// A band round the right arm, apart from the left's (`Models::band`).
    BandR,
}

impl Slot {
    /// The slot a cloth's second or third tone falls back to.
    pub fn plain(self) -> Self {
        match self {
            Slot::TopB | Slot::TopC => Slot::Top,
            Slot::LegsB | Slot::LegsC => Slot::Legs,
            Slot::SleeveB => Slot::Sleeve,
            Slot::BandR => Slot::Band,
            other => other,
        }
    }

    pub const ALL: [Slot; 27] = [
        Slot::Skin,
        Slot::Hair,
        Slot::Top,
        Slot::Legs,
        Slot::Boots,
        Slot::Gloves,
        Slot::Band,
        Slot::Helmet,
        Slot::Vest,
        Slot::Plate,
        Slot::Pack,
        Slot::Webbing,
        Slot::Metal,
        Slot::Furniture,
        Slot::Wood,
        Slot::Glass,
        Slot::Dark,
        Slot::Sleeve,
        Slot::Forearm,
        Slot::TopB,
        Slot::TopC,
        Slot::LegsB,
        Slot::LegsC,
        Slot::SleeveB,
        Slot::White,
        Slot::Red,
        Slot::BandR,
    ];
}

/// A voxel's tone byte: its slot and shade.
fn byte(slot: Slot, shade: i8) -> u8 {
    slot as u8 * 3 + (shade.clamp(-1, 1) + 1) as u8
}

/// A tone byte's slot and shade.
pub fn slot_of(b: u8) -> Option<(Slot, i8)> {
    Some((*Slot::ALL.get(usize::from(b / 3))?, (b % 3) as i8 - 1))
}

#[derive(Debug, Clone, Copy, Deserialize)]
enum Shape {
    Box((i32, i32, i32), (i32, i32, i32)),
    Round((f32, f32, f32), (f32, f32, f32)),
    Bar((f32, f32, f32), (f32, f32, f32), f32),
}

#[derive(Debug, Clone, Copy, Deserialize)]
enum Fill {
    Add(Slot, i8),
    Paint(Slot, i8),
    Cut,
}

#[derive(Debug, Deserialize)]
struct Step(Shape, Fill);

#[derive(Debug, Deserialize)]
struct File {
    steps: Vec<Step>,
    #[serde(default)]
    points: BTreeMap<String, (f32, f32, f32)>,
}

/// A model: its voxels and its named points (m, in its frame).
pub struct Model {
    pub object: Object,
    pub points: BTreeMap<String, Vec3>,
}

fn v3((x, y, z): (f32, f32, f32)) -> Vec3 {
    Vec3::new(x, y, z)
}

impl Shape {
    /// Its voxels' least and most corners (both kept).
    fn bounds(self) -> (IVec3, IVec3) {
        let cells =
            |lo: Vec3, hi: Vec3| ((lo - 0.5).floor().as_ivec3(), (hi - 0.5).ceil().as_ivec3());
        match self {
            Shape::Box((a, b, c), (d, e, f)) => {
                let (p, q) = (IVec3::new(a, b, c), IVec3::new(d, e, f));
                (p.min(q), p.max(q))
            }
            Shape::Round(c, h) => cells(v3(c) - v3(h).abs(), v3(c) + v3(h).abs()),
            Shape::Bar(a, b, r) => {
                let (a, b) = (v3(a), v3(b));
                cells(a.min(b) - r.abs(), a.max(b) + r.abs())
            }
        }
    }

    /// Whether voxel `p` is in it.
    fn holds(self, p: IVec3) -> bool {
        let c = p.as_vec3() + 0.5;
        match self {
            Shape::Box(..) => true,
            Shape::Round(o, h) => {
                let h = v3(h).abs().max(Vec3::splat(1e-3));
                ((c - v3(o)) / h).length_squared() <= 1.0
            }
            Shape::Bar(a, b, r) => {
                let (a, b) = (v3(a), v3(b));
                let ab = b - a;
                let t = if ab.length_squared() > 0.0 {
                    ((c - a).dot(ab) / ab.length_squared()).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                c.distance_squared(a + ab * t) <= r * r
            }
        }
    }
}

/// Model `name` built from its file's text.
fn build(name: &str, text: &str) -> Result<Model, DrawError> {
    let refuse = |m: String| DrawError(format!("assets/models/{name}.ron: {m}"));
    let file: File = ron::from_str(text).map_err(|e| refuse(e.to_string()))?;
    let mut object = Object::new(VOXEL_M);
    for (n, Step(shape, fill)) in file.steps.iter().enumerate() {
        let (lo, hi) = shape.bounds();
        if !(lo.cmpge(IVec3::splat(-MOST_COORD)).all() && hi.cmple(IVec3::splat(MOST_COORD)).all())
        {
            return Err(refuse(format!(
                "step {n}: coordinate beyond {MOST_COORD} voxels"
            )));
        }
        if hi.saturating_sub(lo).cmpgt(IVec3::splat(MOST_SPAN)).any() {
            return Err(refuse(format!(
                "step {n}: more than {MOST_SPAN} voxels across"
            )));
        }
        for z in lo.z..=hi.z {
            for y in lo.y..=hi.y {
                for x in lo.x..=hi.x {
                    let p = IVec3::new(x, y, z);
                    if !shape.holds(p) {
                        continue;
                    }
                    let voxel = |slot, shade| Voxel::new(MaterialId(0), byte(slot, shade));
                    let becomes = match *fill {
                        Fill::Add(slot, shade) => Some(voxel(slot, shade)),
                        Fill::Paint(slot, shade) if object.get(p).is_some() => {
                            Some(voxel(slot, shade))
                        }
                        Fill::Paint(..) => continue,
                        Fill::Cut => None,
                    };
                    object.set(p, becomes);
                }
            }
        }
    }
    if object.is_empty() {
        return Err(refuse("no voxels".into()));
    }
    let mut points = BTreeMap::new();
    for (k, p) in file.points {
        let p = v3(p);
        if !p.is_finite() {
            return Err(refuse(format!("point {k}: not a number")));
        }
        points.insert(k, p * VOXEL_M);
    }
    Ok(Model { object, points })
}

/// `gun` stretched along its bore so its muzzle is `length` voxels ahead of
/// its origin: a voxel at x shows what the gun has at x over the stretch.
/// None where it has no muzzle.
fn stretched(gun: &Model, length: i32) -> Option<Model> {
    let muzzle = gun.points.get("muzzle")?.x;
    let k = length as f32 * VOXEL_M / muzzle;
    if length <= 0 || !k.is_finite() || k <= 0.0 {
        return None;
    }
    let (lo, hi) = gun.object.bounds()?;
    let to = |x: i32| (x as f32 * k).round() as i32;
    let mut object = Object::new(VOXEL_M);
    for x in to(lo.x)..to(hi.x) {
        let from = ((x as f32 + 0.5) / k).floor() as i32;
        for z in lo.z..hi.z {
            for y in lo.y..hi.y {
                if let Some(v) = gun.object.get(IVec3::new(from, y, z)) {
                    object.set(IVec3::new(x, y, z), Some(v));
                }
            }
        }
    }
    let scale = Vec3::new(k, 1.0, 1.0);
    let points = gun
        .points
        .iter()
        .map(|(n, p)| (n.clone(), *p * scale))
        .collect();
    Some(Model { object, points })
}
/// A part's model's name: a left and a right share one.
fn part_model(part: Part) -> &'static str {
    match part {
        Part::Head => "head",
        Part::Torso => "torso",
        Part::Pelvis => "pelvis",
        Part::UpperArmL | Part::UpperArmR => "upper_arm",
        Part::ForearmL | Part::ForearmR => "forearm",
        Part::HandL | Part::HandR => "hand",
        Part::ThighL | Part::ThighR => "thigh",
        Part::ShinL | Part::ShinR => "shin",
        Part::FootL | Part::FootR => "foot",
    }
}

/// A kit's look: the colours of its slots.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct LookDef {
    pub name: String,
    /// The skins and hair its people are given (one each, by who they
    /// are); none, the base's.
    #[serde(default)]
    pub skins: Vec<Tone>,
    #[serde(default)]
    pub hair: Vec<Tone>,
    #[serde(default)]
    pub palette: BTreeMap<Slot, Tone>,
}

#[derive(Debug, Deserialize)]
struct LooksFile {
    base: BTreeMap<Slot, Tone>,
    skins: Vec<Tone>,
    hair: Vec<Tone>,
    /// The model each kind of worn item is drawn as, on its part, laid in
    /// this order.
    worn: Vec<(Category, String, Part)>,
    looks: Vec<LookDef>,
}

/// Every model and look, built and checked.
pub struct Models {
    pub list: Vec<Model>,
    by_name: BTreeMap<String, usize>,
    pub looks: Vec<LookDef>,
    pub base: BTreeMap<Slot, Tone>,
    pub skins: Vec<Tone>,
    pub hair: Vec<Tone>,
    /// Each kind of worn item's model and part, in the order they are laid.
    worn: Vec<(Category, usize, Part)>,
    /// Each part's model, in `Part::ALL`'s order.
    pub parts: [usize; PARTS],
    /// The guns refitted to a muzzle (`fit`): by model and voxels to it.
    fitted: BTreeMap<(usize, i32), usize>,
    /// The looks a person's own clothes and gear made of a kit's
    /// (`dressed`): by the kit's look and the tones given.
    derived: BTreeMap<(usize, Vec<(Slot, u8)>), usize>,
    /// The band models made for the right side (`band`): by the left's.
    right: BTreeMap<usize, usize>,
}

impl Models {
    /// The models this build was made with, checked: every part's model
    /// there, every look's and gun's model named, every slot coloured.
    pub fn load() -> Result<Self, DrawError> {
        let mut list = Vec::new();
        let mut by_name = BTreeMap::new();
        let mut looks_text = None;
        for (name, text) in files::FILES {
            if *name == "looks" {
                looks_text = Some(*text);
                continue;
            }
            by_name.insert((*name).to_owned(), list.len());
            list.push(build(name, text)?);
        }
        let refuse = |m: String| DrawError(format!("assets/models/looks.ron: {m}"));
        let text = looks_text.ok_or_else(|| refuse("missing".into()))?;
        let file: LooksFile = ron::from_str(text).map_err(|e| refuse(e.to_string()))?;
        if let Some(s) = Slot::ALL
            .iter()
            .find(|s| s.plain() == **s && !file.base.contains_key(s))
        {
            return Err(refuse(format!("base: no colour for {s:?}")));
        }
        if file.skins.is_empty() || file.hair.is_empty() {
            return Err(refuse("no skins or no hair".into()));
        }
        let find = |m: &str| by_name.get(m).copied();
        let mut parts = [0; PARTS];
        for (slot, part) in parts.iter_mut().zip(Part::ALL) {
            let name = part_model(part);
            *slot = find(name)
                .ok_or_else(|| DrawError(format!("assets/models/{name}.ron: missing")))?;
        }
        let mut worn = Vec::with_capacity(file.worn.len());
        for (category, name, part) in &file.worn {
            let model = find(name).ok_or_else(|| refuse(format!("worn: no model {name}")))?;
            worn.push((*category, model, *part));
        }
        Ok(Self {
            list,
            by_name,
            looks: file.looks,
            base: file.base,
            skins: file.skins,
            hair: file.hair,
            worn,
            parts,
            fitted: BTreeMap::new(),
            derived: BTreeMap::new(),
            right: BTreeMap::new(),
        })
    }

    /// What an item of `category` is drawn as when worn: its place in the
    /// order they are laid, its model, its part. None: nothing shows.
    pub fn worn(&self, category: Category) -> Option<(usize, usize, Part)> {
        let at = self.worn.iter().position(|(c, ..)| *c == category)?;
        self.worn.get(at).map(|&(_, model, part)| (at, model, part))
    }

    /// What item `def` is drawn as when worn: its category's place and part,
    /// its own model where it names one that exists. Clothes show only
    /// through a look's colours, unless they name a model (a hat).
    pub fn worn_item(&self, def: &gunfight_sim::ItemDef) -> Option<(usize, usize, Part)> {
        let (at, model, part) = self.worn(def.category())?;
        let own = def.model.as_deref().and_then(|m| self.id(m));
        if def.category() == Category::Clothing && own.is_none() {
            return None;
        }
        Some((at, own.unwrap_or(model), part))
    }

    /// Look `base` with the slots of `over` given their tones (a person's
    /// own clothes and gear): made once for each set, its place among the
    /// looks.
    pub fn dressed(&mut self, base: usize, over: &[(Slot, Tone)]) -> usize {
        if over.is_empty() {
            return base;
        }
        let key = (
            base,
            over.iter().map(|&(s, t)| (s, t.code())).collect::<Vec<_>>(),
        );
        if let Some(&look) = self.derived.get(&key) {
            return look;
        }
        let mut def = self.looks.get(base).cloned().unwrap_or_default();
        for &(slot, tone) in over {
            def.palette.insert(slot, tone);
        }
        self.looks.push(def);
        let look = self.looks.len() - 1;
        self.derived.insert(key, look);
        look
    }

    /// Where on gun model `model` a part of socket `mount` goes (`rail`,
    /// `under`, `muzzle`...): its point (m, in the gun's frame).
    pub fn mount(&self, model: usize, point: &str) -> Option<Vec3> {
        self.get(model)?.points.get(point).copied()
    }

    /// The skin and hair of the person keyed `key` wearing look `look`:
    /// one of the look's (else the base's), by who it is.
    pub fn complexion(&self, look: usize, key: u64) -> (Tone, Tone) {
        let def = self.looks.get(look);
        let pick = |list: &[Tone], from: &[Tone], salt: u64| {
            let list = if list.is_empty() { from } else { list };
            let n = seed::mix(key, salt);
            list.get(n as usize % list.len().max(1))
                .copied()
                .unwrap_or(Tone(Ramp::Skin, 3))
        };
        (
            pick(def.map_or(&[][..], |d| &d.skins), &self.skins, 0),
            pick(def.map_or(&[][..], |d| &d.hair), &self.hair, 0x51),
        )
    }

    /// What band `def` (an armband) is drawn as round segment `part`: its own
    /// model, on that part, laid over everything else worn; on the right
    /// side its Band voxels made BandR (made once), so each arm's band
    /// shows its own colour.
    pub fn band(
        &mut self,
        def: &gunfight_sim::ItemDef,
        part: Part,
    ) -> Option<(usize, usize, Part)> {
        let mut model = self.id(def.model.as_deref()?)?;
        if Self::band_slot(part) == Slot::BandR {
            model = match self.right.get(&model) {
                Some(&m) => m,
                None => {
                    let left = self.get(model)?;
                    let mut object = Object::new(VOXEL_M);
                    for (p, v) in left.object.voxels() {
                        let tone = match slot_of(v.tone) {
                            Some((Slot::Band, shade)) => byte(Slot::BandR, shade),
                            _ => v.tone,
                        };
                        object.set(p, Some(Voxel::new(v.material, tone)));
                    }
                    let points = left.points.clone();
                    self.list.push(Model { object, points });
                    let right = self.list.len() - 1;
                    self.right.insert(model, right);
                    right
                }
            };
        }
        Some((self.worn.len(), model, part))
    }

    /// The slot a band round `part` shows its colour in.
    pub fn band_slot(part: Part) -> Slot {
        match part {
            Part::UpperArmR | Part::ForearmR | Part::ThighR | Part::ShinR => Slot::BandR,
            _ => Slot::Band,
        }
    }

    /// The palette's code a voxel of tone byte `b` is drawn in, on a person
    /// of look `look`, skin and hair given.
    pub fn tone(&self, look: usize, (skin, hair): (Tone, Tone), b: u8) -> u8 {
        let Some((slot, shade)) = slot_of(b) else {
            return Tone(Ramp::Stone, 3).code();
        };
        let from_look = || {
            let palette = self.looks.get(look).map(|l| &l.palette);
            palette
                .and_then(|p| p.get(&slot).or_else(|| p.get(&slot.plain())))
                .or_else(|| self.base.get(&slot))
                .or_else(|| self.base.get(&slot.plain()))
                .copied()
                .unwrap_or(Tone(Ramp::Stone, 3))
        };
        let t = match slot {
            Slot::Skin => skin,
            Slot::Hair => hair,
            _ => from_look(),
        };
        // The accents are six colours of their own, not a ramp.
        let shaded = if t.0 == Ramp::Accent {
            t
        } else {
            Tone(t.0, (t.1 as i8 + shade).clamp(0, 5) as u8)
        };
        shaded.code()
    }

    /// Gun model `model` with its length along the bore refitted so its
    /// muzzle lies `muzzle_m` ahead of its grip, each gun of a class as long
    /// as its data says; made once. A model without a muzzle stays as it is.
    pub fn fit(&mut self, model: usize, muzzle_m: f32) -> usize {
        let length = (muzzle_m / VOXEL_M).round() as i32;
        if let Some(&m) = self.fitted.get(&(model, length)) {
            return m;
        }
        let fitted = self.list.get(model).and_then(|gun| stretched(gun, length));
        let id = fitted.map_or(model, |gun| {
            self.list.push(gun);
            self.list.len() - 1
        });
        self.fitted.insert((model, length), id);
        id
    }

    /// That every look the kits name has its colours and every gun class in
    /// the items its model with a muzzle.
    pub fn check(&self, content: &gunfight_sim::Content) -> Result<(), DrawError> {
        let refuse = |m: String| DrawError(format!("assets/models: {m}"));
        if let Some(l) = content.looks().iter().find(|l| self.look(l).is_none()) {
            return Err(refuse(format!("looks.ron: no look {l}")));
        }
        for (def, item) in content.items() {
            if item.weapon().is_none() {
                continue;
            }
            let name = content.model_of(def).map_or("", |m| content.model_name(m));
            if !self
                .id(name)
                .and_then(|m| self.get(m))
                .is_some_and(|g| g.points.contains_key("muzzle"))
            {
                return Err(refuse(format!("{name}.ron: no such gun with a muzzle")));
            }
        }
        Ok(())
    }

    /// Model `name`'s place in the list.
    pub fn id(&self, name: &str) -> Option<usize> {
        self.by_name.get(name).copied()
    }

    pub fn get(&self, id: usize) -> Option<&Model> {
        self.list.get(id)
    }

    /// Look `name`'s place in the list.
    pub fn look(&self, name: &str) -> Option<usize> {
        self.looks.iter().position(|l| l.name == name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn model_build_refuses_huge_span_and_coordinate_edge() {
        let huge =
            "(steps: [(Box((-2147483648, 0, 0), (2147483647, 0, 0)), Add(Metal, 0))], points: {})";
        assert!(build("huge", huge).is_err());

        let edge =
            "(steps: [(Box((2147483647, 0, 0), (2147483647, 0, 0)), Add(Metal, 0))], points: {})";
        assert!(build("edge", edge).is_err());

        let ok = "(steps: [(Box((0, 0, 0), (1, 1, 1)), Add(Metal, 0))], points: {})";
        assert!(build("ok", ok).is_ok());
    }
}
