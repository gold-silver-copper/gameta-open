//! The gunfight's generator (`gunfight.ron`): how a map is drawn (its
//! themes: `map::theme`) and how loadouts are; and the fixtures it builds
//! (`fixtures.ron`): the props' models, the heights.

use std::collections::BTreeMap;

use serde::Deserialize;

pub use crate::map::theme::MapPlan;

/// A choice and how likely it is against the others of its list.
pub type Weighted<T> = Vec<(T, f32)>;
/// A least and a most, both held.
pub type Span = (u8, u8);

#[derive(Debug, Clone, Deserialize)]
pub struct Plan {
    pub map: MapPlan,
    /// How each person's loadout is drawn.
    pub loadout: crate::loadout::LoadoutPlan,
}

/// What a piece is built as: a full-height wall, a thin one (a board, a
/// sheet), a low one, or a panel of its own height (m), each of a
/// material by name.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub enum Build {
    Wall(String),
    Thin(String),
    Low(String),
    Panel(String, f32),
}

#[derive(Debug, Clone, Deserialize)]
pub struct Wall {
    pub build: Build,
    pub thick_m: f32,
    pub weight: f32,
}

impl Wall {
    /// A wall of `build`, `thick_m` thick, that no draw weighs.
    pub fn of(build: Build, thick_m: f32) -> Self {
        let weight = 1.0;
        Self {
            build,
            thick_m,
            weight,
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct Block {
    pub build: Build,
    pub size: (f32, f32),
}

#[derive(Debug, Clone, Deserialize)]
pub enum Cover {
    Piece { build: Build, size: (f32, f32) },
    Prop(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Deserialize)]
pub enum DoorStyle {
    Hinged,
    Heavy,
    Double,
    Broken,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
pub enum WindowStyle {
    Sill,
    Broken,
    Boarded,
}

impl Plan {
    /// What is wrong with it: the map's themes (`map::theme`).
    pub(super) fn problem(&self) -> Option<String> {
        self.map.problem()
    }
}

/// `fixtures.ron`: the props by name, and how tall each kind of piece
/// stands.
#[derive(Debug, Clone, Deserialize)]
pub struct Fixtures {
    pub props: BTreeMap<String, PropDef>,
    #[serde(deserialize_with = "berm_layer")]
    pub berm: Layer,
    pub boards: Layer,
    pub shards: Layer,
    pub sill: String,
    pub heights: Heights,
}

fn berm_layer<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Layer, D::Error> {
    #[derive(Deserialize)]
    struct Berm {
        material: String,
        thick_m: f32,
    }
    let Berm { material, thick_m } = Berm::deserialize(d)?;
    Ok(Layer { material, thick_m })
}

/// A layer of a material, so thick (m).
#[derive(Debug, Clone, Deserialize)]
pub struct Layer {
    pub material: String,
    pub thick_m: f32,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Heights {
    pub wall_m: f32,
    pub low_m: f32,
    pub boards_m: f32,
    pub bank_m: f32,
}

/// A prop: its footprint, height, main material and model.
#[derive(Debug, Clone, Deserialize)]
pub struct PropDef {
    pub shape: Shape,
    /// What of it a body cannot stand in, if less than its shape (a
    /// tree's trunk under its crown, a stall under its awning).
    #[serde(default)]
    pub solid_m: Option<(f32, f32)>,
    pub height_m: f32,
    pub material: String,
    pub model: Vec<Prim>,
}

#[derive(Debug, Clone, Copy, Deserialize)]
pub enum Shape {
    Rect { size_m: (f32, f32) },
    Round { radius_m: f32 },
}

impl Shape {
    /// Its footprint's size (m).
    pub fn size_m(self) -> (f32, f32) {
        match self {
            Shape::Rect { size_m } => size_m,
            Shape::Round { radius_m } => (radius_m * 2.0, radius_m * 2.0),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
pub enum Axis {
    X,
    Y,
    Z,
}

/// What a primitive is made of: its own material (none: the prop's), and
/// a shell of a sheet so thick (none: solid).
#[derive(Debug, Clone, Default, Deserialize)]
pub struct Stuff {
    #[serde(default)]
    pub material: Option<String>,
    #[serde(default)]
    pub wall_m: Option<f32>,
}

/// One primitive of a prop's model (m, from its footprint's middle on the
/// ground), in its tone (none: as its material lays them); a carve takes
/// out what its shape covers of what came before.
#[derive(Debug, Clone, Deserialize)]
pub enum Prim {
    Box {
        at: (f32, f32, f32),
        half: (f32, f32, f32),
        #[serde(default)]
        tone: Option<String>,
        #[serde(default)]
        of: Stuff,
    },
    Cylinder {
        at: (f32, f32, f32),
        axis: Axis,
        radius: f32,
        half: f32,
        #[serde(default)]
        tone: Option<String>,
        #[serde(default)]
        of: Stuff,
    },
    Carve(Box<Prim>),
}

impl Prim {
    /// The material it names, if it names one.
    pub fn of_material(&self) -> Option<&str> {
        match self {
            Self::Box { of, .. } | Self::Cylinder { of, .. } => of.material.as_deref(),
            Self::Carve(_) => None,
        }
    }
}
