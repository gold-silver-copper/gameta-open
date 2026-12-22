//! Materials: one table of what each is, one row a material, holding what
//! the engine reads of it (its density, stiffness, crush and bending
//! strength). The table is data: its user's content fills it, with its
//! sources. What else a user knows of a material (how it is drawn, what a
//! round does to it) is the user's own, kept by its `MaterialId` or name.
//!
//! A sheet thinner than its voxel (a 1.2 mm drum's steel in a 3.1 cm
//! voxel) is a row of its own, its solid's in all but its `fill`: the
//! share of its voxel's depth it fills. What a ray crosses of it is the
//! run through its voxels times that share; what it weighs, its voxels'
//! volume times its density times that share.

use std::collections::BTreeMap;

use crate::matter::thermal::{Burns, Flows, Gives, Thermal, Weakens};

/// A material's place in its table.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, serde::Serialize, serde::Deserialize,
)]
pub struct MaterialId(pub u8);

/// What a material is (its user's content's rows, with their sources).
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Material {
    pub name: String,
    /// Of the solid (kg/m³).
    pub density_kg_m3: f32,
    /// The share of its voxel's depth it fills: 1 a solid, less a sheet.
    pub fill: f32,
    /// Whether it is brittle (a sheet of it breaks, not bends: `sheet`).
    pub brittle: bool,
    /// What a voxel of it takes: the energy (J, per voxel 1/32 m a side)
    /// that knocks it out, and the stress it gives way at crushed (MPa).
    /// With no `knock_j` it is crushed through its depth (its strength over
    /// its volume): the work of crushing ductile or porous matter flat.
    /// Brittle matter breaks out with far less and sets its own (glass 12 J
    /// against its 30 MPa's 915 J).
    pub knock_j: f32,
    pub crush_mpa: f32,
    /// The stress at its faces (MPa) at which it breaks bent, by the
    /// elastic formula 6M/t² (its modulus of rupture; along a plate's
    /// longer span, where the two ways differ); none (0) for what
    /// does not break in bending (a ductile metal yields: its crush; a
    /// ground, a sand, a tissue, a liquid spans nothing).
    pub bend_mpa: f32,
    /// Its modulus of rupture across a plate's longer span (MPa), where it
    /// differs from `bend_mpa`'s along it: boards side by side, nothing
    /// across their joints; brick masonry across its bed joints.
    pub bend_across_mpa: f32,
    /// How stiff it is pressed (its elastic modulus, Young's E, MPa; a
    /// fluid's, confined, its bulk modulus) and how it bulges as it is
    /// (Poisson's ratio ν; a fluid's nought, so that E/(1 − ν²) is its bulk
    /// modulus): what a contact's spring is made of (`give`).
    pub modulus_mpa: f32,
    pub poisson: f32,
    /// The share of the work of pressing it in that it does not give back
    /// as it springs out (its hysteresis: a loading cycle's energy
    /// dissipation ratio): what rolling on it loses (`physics/voxphys/voxphys`).
    pub hysteresis: f32,
    /// The blood that flows through a kilogram of it (ml/s): a tissue's
    /// perfusion; nought for what is not alive. A living tissue crushed
    /// flows out of the way (`Physics::knocks_at`).
    pub perfusion: f32,
    /// A sheet, or a row its user made of another (`Materials::add`): the
    /// solid it is of.
    pub of: Option<MaterialId>,
    /// Heat: none means it never takes or passes heat.
    pub thermal: Option<Thermal>,
    /// What burns of it, if it burns (a solid).
    pub burns: Option<Burns>,
    /// It is a liquid: how it flows, boils and burns.
    pub flows: Option<Flows>,
    /// It gives way when hot: it melts or falls out at `at_c`.
    pub gives: Option<Gives>,
    /// Its shear strength (MPa). Nought: it carries nothing in the load
    /// solve and is weight only (glass, contents, earth, liquids).
    pub shear_mpa: f32,
    /// Its strength and stiffness against temperature (`Weakens::NONE`: no
    /// change).
    pub weakens: Weakens,
    /// The share of its volume a liquid soaks into (its open porosity).
    pub soaks: f32,
    /// Its voxel's own second moment and plastic modulus, relative to the
    /// thin square tube its fill is read as: 1, or a user's own ratio (a
    /// voxel that stands for an I-section).
    pub section: f32,
}

impl Material {
    /// A solid of `density_kg_m3` called `name`, nothing else said of it
    /// (rigid: it does not give pressed).
    pub fn solid(name: &str, density_kg_m3: f32) -> Self {
        Self {
            name: name.to_owned(),
            density_kg_m3,
            fill: 1.0,
            brittle: false,
            knock_j: 0.0,
            crush_mpa: 0.0,
            bend_mpa: 0.0,
            bend_across_mpa: 0.0,
            modulus_mpa: f32::INFINITY,
            poisson: 0.0,
            hysteresis: 0.0,
            perfusion: 0.0,
            of: None,
            thermal: None,
            burns: None,
            flows: None,
            gives: None,
            shear_mpa: 0.0,
            weakens: Weakens::NONE,
            soaks: 0.0,
            section: 1.0,
        }
    }

    /// A liquid of `density_kg_m3` called `name` that flows as `flows`
    /// says: filling its voxel, its modulus its bulk modulus (a fluid's
    /// Poisson's ratio nought), crushed at `LIQUID_CRUSH_MPA` through its
    /// depth (no `knock_j`: 1 kPa over its volume, next to nothing),
    /// carrying nothing.
    pub fn liquid(name: &str, density_kg_m3: f32, flows: Flows) -> Self {
        Self {
            crush_mpa: LIQUID_CRUSH_MPA,
            modulus_mpa: flows.bulk_mpa,
            flows: Some(flows),
            ..Self::solid(name, density_kg_m3)
        }
    }

    /// A voxel's worth of it weighs this much a cubic metre of the voxel
    /// (kg/m³): its density times its fill.
    pub fn voxel_density(&self) -> f32 {
        self.density_kg_m3 * self.fill
    }

    /// How far (m) a voxel of it `size` (m) a side gives pressed end to end
    /// by a pascal over its face, the rest of it held (a layer on what
    /// bears it): its depth (its size times its fill) times (1 − ν²) over its
    /// modulus, the plane-strain modulus of Hertz's contact (Johnson,
    /// *Contact Mechanics*, 1985, ch. 4–5). Two voxels pressed on each other
    /// give the sum: springs in series. Nought for a rigid one.
    pub fn give(&self, size: f32) -> f32 {
        size * self.fill * (1.0 - self.poisson * self.poisson) / (self.modulus_mpa * 1e6)
    }
}

/// The crush strength of a liquid (MPa): 1 kPa (estimated: kerosene's
/// dynamic pressure at 1.6 m/s, ½ρv²). Not nought, which a crush reads as
/// "never gives".
pub const LIQUID_CRUSH_MPA: f32 = 0.001;

/// The table of materials, at most `Materials::MOST` of them.
#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct Materials {
    list: Vec<Material>,
    /// Each burn row's next row down (`burnt`), by its row.
    burnt: BTreeMap<MaterialId, MaterialId>,
}

impl Materials {
    /// How many materials a table holds: a voxel packs its material in a
    /// byte, one value of which is empty.
    pub const MOST: usize = 255;

    /// Adds `material`, and gives its place; none if the table is full.
    /// A row that burns brings its burn rows (`thermal::burn_rows`), added
    /// after it, and none of them if they do not all fit; a liquid's crush
    /// is raised to at least `LIQUID_CRUSH_MPA`.
    pub fn add(&mut self, mut material: Material) -> Option<MaterialId> {
        if material.flows.is_some() {
            material.crush_mpa = material.crush_mpa.max(LIQUID_CRUSH_MPA);
        }
        let solid = self.solid_of_new(&material);
        let rows = crate::matter::thermal::burn_rows(&material, solid);
        if self.list.len() + 1 + rows.len() > Self::MOST {
            return None;
        }
        let id = MaterialId(u8::try_from(self.list.len()).ok()?);
        self.list.push(material);
        let mut above = id;
        for row in rows {
            let next = MaterialId(u8::try_from(self.list.len()).ok()?);
            self.list.push(row);
            self.burnt.insert(above, next);
            above = next;
        }
        Some(id)
    }

    /// The row a voxel of `id` burning steps down to: its next burn row,
    /// its char at the last; none for the char, or a row that does not burn.
    pub fn burnt(&self, id: MaterialId) -> Option<MaterialId> {
        self.burnt.get(&id).copied()
    }

    /// The solid a row about to be added is of: its own `of`, or the place
    /// it will take.
    fn solid_of_new(&self, material: &Material) -> MaterialId {
        material
            .of
            .unwrap_or_else(|| MaterialId(u8::try_from(self.list.len()).unwrap_or(u8::MAX)))
    }

    /// The material at `id`.
    pub fn get(&self, id: MaterialId) -> Option<&Material> {
        self.list.get(id.0 as usize)
    }

    /// The place of the material called `name`.
    pub fn id(&self, name: &str) -> Option<MaterialId> {
        let i = self.list.iter().position(|m| m.name == name)?;
        u8::try_from(i).ok().map(MaterialId)
    }

    /// Every material with its place, in order.
    pub fn iter(&self) -> impl Iterator<Item = (MaterialId, &Material)> {
        self.list
            .iter()
            .enumerate()
            .map(|(i, m)| (MaterialId(i as u8), m))
    }

    pub fn len(&self) -> usize {
        self.list.len()
    }

    pub fn is_empty(&self) -> bool {
        self.list.is_empty()
    }

    /// The solid `id` is a sheet of, or itself.
    pub fn solid_of(&self, id: MaterialId) -> MaterialId {
        self.get(id).and_then(|m| m.of).unwrap_or(id)
    }

    /// A sheet of `of` `thick_m` thick laid in voxels `voxel_m` a side: as
    /// many voxels deep as it takes (`voxels`), each filled by the share of
    /// its depth that makes the sheet's thickness, its row (the table's own
    /// if it has it, else added; none if full). A thickness of whole voxels
    /// is the solid itself.
    pub fn sheet(&mut self, of: MaterialId, thick_m: f32, voxel_m: f32) -> Option<Sheet> {
        let of = self.solid_of(of);
        let voxels = ((thick_m / voxel_m) - 1e-3).ceil().max(1.0);
        let fill = (thick_m / (voxels * voxel_m)).clamp(0.0, 1.0);
        Some(Sheet {
            id: self.share(of, fill)?,
            voxels: voxels as u32,
        })
    }

    /// `of` filling `fill` of each voxel (a sheet's share of its depth, or
    /// what of a part's box its material is: an engine's iron round its
    /// bores): its row (the table's own if it has it, else added; none if
    /// full), named for the solid and its share. All of it is the solid
    /// itself.
    pub fn share(&mut self, of: MaterialId, fill: f32) -> Option<MaterialId> {
        let of = self.solid_of(of);
        let fill = fill.clamp(0.0, 1.0);
        if fill >= 1.0 - 1e-3 {
            return Some(of);
        }
        let solid = self.get(of)?;
        let name = format!("{}, {:.1} %", solid.name, fill * 100.0);
        let found = self
            .iter()
            .find(|(_, m)| m.of == Some(of) && m.name == name && (m.fill - fill).abs() < 1e-4);
        if let Some((id, _)) = found {
            return Some(id);
        }
        let row = Material {
            name,
            fill,
            of: Some(of),
            ..solid.clone()
        };
        self.add(row)
    }
}

/// A sheet laid in voxels: its row, and how many voxels deep it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Sheet {
    pub id: MaterialId,
    pub voxels: u32,
}

/// One voxel of matter: its material, and the tone it is drawn in (the
/// shade within the material: a weave, a print, a stain).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub struct Voxel {
    pub material: MaterialId,
    pub tone: u8,
}

impl Voxel {
    pub fn new(material: MaterialId, tone: u8) -> Self {
        Self { material, tone }
    }

    /// Packed in two bytes, nought for none.
    pub(crate) fn pack(self) -> u16 {
        ((u16::from(self.material.0) + 1) << 8) | u16::from(self.tone)
    }

    pub(crate) fn unpack(bits: u16) -> Option<Self> {
        let material = (bits >> 8).checked_sub(1)?;
        Some(Self {
            material: MaterialId(material as u8),
            tone: (bits & 0xff) as u8,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A content contract: a voxel keeps its material and tone packed, and
    /// none is none.
    #[test]
    fn a_voxel_packs_and_unpacks() {
        for (m, t) in [(0, 0), (3, 200), (254, 255)] {
            let v = Voxel::new(MaterialId(m), t);
            assert_eq!(Voxel::unpack(v.pack()), Some(v));
        }
        assert_eq!(Voxel::unpack(0), None);
    }

    /// A physical fact: a sheet laid in voxels holds its thickness, as
    /// many voxels deep as it needs, each filled by its share; a sheet of
    /// the same is the same row, and whole voxels are the solid.
    #[test]
    fn a_sheet_holds_its_thickness_in_its_voxels() {
        let mut table = Materials::default();
        let steel = table
            .add(Material::solid("steel", 7800.0))
            .unwrap_or(MaterialId(0));
        let v = 1.0 / 32.0;
        for (thick, voxels) in [(0.0012, 1), (0.02, 1), (0.04, 2), (0.15, 5)] {
            let sheet = table.sheet(steel, thick, v).unwrap();
            let fill = table.get(sheet.id).unwrap().fill;
            assert_eq!(sheet.voxels, voxels, "{thick}");
            assert!(
                (sheet.voxels as f32 * v * fill - thick).abs() < 1e-5,
                "{thick}: {fill}"
            );
        }
        let a = table.sheet(steel, 0.0012, v).unwrap();
        assert_eq!(table.sheet(a.id, 0.0012, v), Some(a));
        assert_eq!(table.sheet(steel, 2.0 * v, v).map(|s| s.id), Some(steel));
        assert_eq!(table.solid_of(a.id), steel);
    }

    /// A content contract: a row that burns brings its burn rows, each a
    /// step of its fuel down to its char, the last row down the char; a
    /// share of it brings its own; a table without room for them all takes
    /// none; a liquid's crush is never nought.
    #[test]
    fn a_row_that_burns_brings_its_burn_rows() {
        use crate::matter::thermal::{Burns, Flows};
        let mut table = Materials::default();
        let wood = Material {
            burns: Some(Burns::WOOD),
            ..Material::solid("wood", 450.0)
        };
        let id = table.add(wood.clone()).unwrap();
        assert_eq!(table.len(), 5);
        let mut row = id;
        let mut fills = Vec::new();
        while let Some(next) = table.burnt(row) {
            fills.push(table.get(next).unwrap().fill);
            assert_eq!(table.solid_of(next), id);
            row = next;
        }
        let want = [0.8125, 0.625, 0.4375, 0.25];
        assert!(
            fills.iter().zip(want).all(|(a, b)| (a - b).abs() < 1e-6),
            "{fills:?}"
        );
        assert!(table.get(row).unwrap().name.ends_with("char"));
        let contents = table.share(id, 0.21).unwrap();
        assert_eq!(table.len(), 10, "a share burns down through its own rows");
        assert!(
            (table.get(table.burnt(contents).unwrap()).unwrap().fill - 0.21 * 0.8125).abs() < 1e-6
        );
        let mut full = Materials::default();
        for i in 0..Materials::MOST - 3 {
            full.add(Material::solid(&format!("{i}"), 1.0)).unwrap();
        }
        assert_eq!(full.add(wood), None);
        assert_eq!(full.len(), Materials::MOST - 3, "nothing added");
        let kerosene = Material {
            crush_mpa: 0.0,
            ..Material::liquid("kerosene", 800.0, Flows::KEROSENE)
        };
        let k = table.add(kerosene).unwrap();
        assert_eq!(table.get(k).unwrap().crush_mpa, LIQUID_CRUSH_MPA);
    }
}
