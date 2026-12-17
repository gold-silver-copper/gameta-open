//! The reference tower and the aircraft (contract §11.1), built for voxels
//! of `s` metres: the rows they are made of, the tower (or a slice of its
//! storeys) and the aircraft. Shared by the example and the load's T11.

use glam::{IVec2, IVec3};
use voxphys_matter::{
    Burns, Flows, Gives, Material, MaterialId, Materials, Object, Thermal, Voxel, Weakens,
};

const STOREYS: i32 = 60;

/// The rows the tower and the aircraft are made of.
pub(crate) struct Rows {
    pub(crate) earth: MaterialId,
    pub(crate) perimeter: [MaterialId; 6],
    pub(crate) joint: [MaterialId; 6],
    pub(crate) core: [MaterialId; 6],
    pub(crate) floor: MaterialId,
    pub(crate) spandrel: MaterialId,
    pub(crate) glass: MaterialId,
    pub(crate) gypsum: MaterialId,
    pub(crate) insulation: MaterialId,
    pub(crate) contents: MaterialId,
    pub(crate) kerosene: MaterialId,
    pub(crate) skin: MaterialId,
}

/// The aircraft: 60 t in all, 38 m³ of it kerosene in its wings' tanks.
pub(crate) const AIRCRAFT_KG: f32 = 60_000.0;
const FUEL_M3: f32 = 38.0;

/// The table (§2.2's values, §10.2's rows), for voxels `s` (m) a side.
pub(crate) fn table(s: f32) -> Option<(Materials, Rows)> {
    let mut t = Materials::default();
    let mut add = |m: Material| t.add(m);
    let earth = add(Material {
        crush_mpa: 0.0,
        ..Material::solid("earth", 1800.0)
    })?;
    let steel = add(Material {
        crush_mpa: 275.0,
        modulus_mpa: 210_000.0,
        poisson: 0.3,
        knock_j: 40.0,
        shear_mpa: 159.0,
        thermal: Some(Thermal::STEEL),
        weakens: Weakens::STEEL,
        ..Material::solid("steel", 7850.0)
    })?;
    let floor = add(Material {
        crush_mpa: 14.0,
        knock_j: 54.0,
        shear_mpa: 6.0,
        modulus_mpa: 30_000.0,
        poisson: 0.2,
        // (100 mm of concrete on deck and joists, smeared over the voxel.)
        fill: (0.1 / s).min(1.0),
        thermal: Some(Thermal::CONCRETE),
        weakens: Weakens::STEEL,
        ..Material::solid("composite floor", 2300.0)
    })?;
    let glass_solid = add(Material {
        brittle: true,
        crush_mpa: 50.0,
        knock_j: 12.0,
        bend_mpa: 45.0,
        modulus_mpa: 70_000.0,
        poisson: 0.22,
        thermal: Some(Thermal::GLASS),
        gives: Some(Gives {
            at_c: 300.0,
            latent_j_kg: 0.0,
            into: None,
        }),
        ..Material::solid("glass", 2500.0)
    })?;
    let gypsum_solid = add(Material {
        brittle: true,
        crush_mpa: 3.0,
        knock_j: 9.0,
        bend_mpa: 4.0,
        thermal: Some(Thermal::GYPSUM),
        ..Material::solid("gypsum board", 1440.0)
    })?;
    let insulation = add(Material {
        crush_mpa: 0.1,
        thermal: Some(Thermal::INSULATION),
        ..Material::solid("sprayed insulation", 300.0)
    })?;
    let wood = add(Material {
        crush_mpa: 5.0,
        bend_mpa: 40.0,
        thermal: Some(Thermal::WOOD),
        burns: Some(Burns::WOOD),
        soaks: 0.3,
        ..Material::solid("wood", 450.0)
    })?;
    let kerosene = add(Material::liquid("kerosene", 800.0, Flows::KEROSENE))?;
    add(Material::liquid("water", 1000.0, Flows::WATER))?;
    let molten = add(Material::liquid(
        "molten aluminium",
        2375.0,
        Flows::MOLTEN_ALUMINIUM,
    ))?;
    let aluminium = add(Material {
        crush_mpa: 300.0,
        modulus_mpa: 72_000.0,
        poisson: 0.33,
        knock_j: 30.0,
        shear_mpa: 173.0,
        thermal: Some(Thermal::ALUMINIUM),
        gives: Some(Gives {
            at_c: 660.0,
            latent_j_kg: 397e3,
            into: Some(molten),
        }),
        ..Material::solid("aluminium", 2780.0)
    })?;
    // Each column's steel, as a share of its voxels, by height band: a
    // perimeter column one voxel, a core column 0.5 m square.
    let band = |b: i32| (60 - 10 * b) as f32 / 60.0;
    let perimeter: [MaterialId; 6] = (0..6)
        .map(|b| t.share(steel, 0.01375 * band(b) / (s * s)))
        .collect::<Option<Vec<_>>>()?
        .try_into()
        .ok()?;
    let core: [MaterialId; 6] = (0..6)
        .map(|b| t.share(steel, 0.075 * band(b) / 0.25))
        .collect::<Option<Vec<_>>>()?
        .try_into()
        .ok()?;
    let spandrel = t.share(steel, 0.01 / s)?;
    // (At each floor the spandrel plate joins the perimeter column: the
    // joint is the thicker of the two.)
    let mut joint = perimeter;
    for (b, row) in (0..).zip(&mut joint) {
        if 0.01375 * band(b) < 0.01 * s {
            *row = spandrel;
        }
    }
    let glass = t.share(glass_solid, 0.006 / s)?;
    let gypsum = t.share(gypsum_solid, 0.032 / s)?;
    // 420 MJ/m² of contents in one layer of voxels (EN 1991-1-2 Table E.4).
    let contents = t.share(wood, (420.0 / (17.5 * 450.0 * s)).min(1.0))?;
    // The aircraft's skin: what its structure weighs, over its voxels.
    let (skin, tanks) = aircraft_voxels(s);
    let structure = AIRCRAFT_KG - 800.0 * tanks.len() as f32 * s * s * s;
    let skin = t.share(
        aluminium,
        structure / (skin.len() as f32 * s * s * s * 2780.0),
    )?;
    let rows = Rows {
        earth,
        perimeter,
        joint,
        core,
        floor,
        spandrel,
        glass,
        gypsum,
        insulation,
        contents,
        kerosene,
        skin,
    };
    Some((t, rows))
}

/// The plan: what each voxel column of the tower is, in voxels `n` to the
/// metre, the tower's middle at the origin.
struct Plan {
    n: i32,
    /// The storeys built: from the first one's number (its steel's band),
    /// how many.
    storeys: (i32, i32),
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Spot {
    Outside,
    /// A perimeter column, or the façade between them.
    Column,
    Facade,
    /// A core column, a shaft's wall, a shaft's inside.
    Core,
    Wall,
    Shaft,
    /// A floor with contents on it, or a bare one.
    Contents,
    Floor,
}

impl Plan {
    /// Metres to voxels.
    fn v(&self, m: f32) -> i32 {
        (m * self.n as f32).round() as i32
    }

    /// The shafts: four 4 × 4 m lifts in the core's corners, two 3 × 6 m
    /// stairs between them (m, lower corner and size).
    const SHAFTS: [(f32, f32, f32, f32); 6] = [
        (-7.0, -7.0, 4.0, 4.0),
        (-7.0, 3.0, 4.0, 4.0),
        (3.0, -7.0, 4.0, 4.0),
        (3.0, 3.0, 4.0, 4.0),
        (-1.5, -7.0, 3.0, 6.0),
        (-1.5, 1.0, 3.0, 6.0),
    ];

    /// The core columns' lower corners (m): six a side round the core's
    /// edge, four within.
    fn core_columns() -> Vec<(f32, f32)> {
        let at = |i: i32| -8.0 + 3.1 * i as f32;
        let mut out = Vec::new();
        for j in 0..6 {
            for i in 0..6 {
                if i == 0 || i == 5 || j == 0 || j == 5 {
                    out.push((at(i), at(j)));
                }
            }
        }
        out.extend([(-2.25, -2.25), (1.75, -2.25), (-2.25, 1.75), (1.75, 1.75)]);
        out
    }

    fn spot(&self, x: i32, y: i32) -> Spot {
        let (h, n) = (self.v(20.0), self.n);
        if x < -h || y < -h || x >= h || y >= h {
            return Spot::Outside;
        }
        if x == -h || y == -h || x == h - 1 || y == h - 1 {
            let on_x_face = x == -h || x == h - 1;
            let along = if on_x_face { y + h } else { x + h };
            return if along.rem_euclid(n) == 0 {
                Spot::Column
            } else {
                Spot::Facade
            };
        }
        let c = self.v(8.0);
        if x >= -c && y >= -c && x < c && y < c {
            let half = self.v(0.5).max(1);
            for (cx, cy) in Self::core_columns() {
                let (cx, cy) = (self.v(cx), self.v(cy));
                if x >= cx && x < cx + half && y >= cy && y < cy + half {
                    return Spot::Core;
                }
            }
            for (sx, sy, w, d) in Self::SHAFTS {
                let (x0, y0, x1, y1) = (self.v(sx), self.v(sy), self.v(sx + w), self.v(sy + d));
                if x >= x0 && y >= y0 && x < x1 && y < y1 {
                    let edge = x == x0 || y == y0 || x == x1 - 1 || y == y1 - 1;
                    return if edge { Spot::Wall } else { Spot::Shaft };
                }
            }
            return Spot::Floor;
        }
        let four = self.v(4.0);
        if (x.div_euclid(four) + y.div_euclid(four)).rem_euclid(2) == 0 {
            Spot::Contents
        } else {
            Spot::Floor
        }
    }

    /// Column `(x, y)`'s runs (from, to (not), voxel).
    fn column(&self, rows: &Rows, (x, y): (i32, i32), out: &mut Vec<(i32, i32, Voxel)>) {
        let (n, g) = (self.n, self.v(40.0));
        if x < -g || y < -g || x >= g || y >= g {
            return;
        }
        out.push((-4 * n, 0, Voxel::new(rows.earth, 0)));
        let spot = self.spot(x, y);
        if spot == Spot::Outside {
            return;
        }
        let storey = 4 * n;
        let (first, storeys) = self.storeys;
        for k in 0..=storeys {
            let z = k * storey;
            let band = ((first + k) / 10).clamp(0, 5) as usize;
            let (Some(&joint), Some(&core), Some(&perimeter)) = (
                rows.joint.get(band),
                rows.core.get(band),
                rows.perimeter.get(band),
            ) else {
                return;
            };
            // (A column runs through the slab.)
            let slab = match spot {
                Spot::Column => Some(joint),
                Spot::Core => Some(core),
                Spot::Shaft => None,
                _ => Some(rows.floor),
            };
            if let Some(m) = slab {
                out.push((z, z + 1, Voxel::new(m, 0)));
            }
            if k == storeys {
                break;
            }
            let (lo, hi) = (z + 1, z + storey);
            let v = |m: MaterialId| Voxel::new(m, 0);
            match spot {
                Spot::Column => out.push((lo, hi, v(perimeter))),
                Spot::Core => out.push((lo, hi, v(core))),
                Spot::Wall => out.push((lo, hi, v(rows.gypsum))),
                Spot::Facade => {
                    out.push((lo, lo + n, v(rows.spandrel)));
                    out.push((lo + n, hi, v(rows.glass)));
                }
                Spot::Contents => out.push((lo, lo + 1, v(rows.contents))),
                Spot::Floor | Spot::Shaft | Spot::Outside => {}
            }
        }
    }
}

/// The tower on its ground, fireproofed: 20 mm of insulation (300 kg/m³)
/// on each column voxel's bare faces and under each floor voxel.
pub(crate) fn tower(s: f32, rows: &Rows) -> Object {
    slice(s, rows, (0, STOREYS))
}

/// Storeys `first..first + count` of the tower alone on its ground, as
/// they are built there.
pub(crate) fn slice(s: f32, rows: &Rows, storeys: (i32, i32)) -> Object {
    let plan = Plan {
        n: (1.0 / s).round().max(1.0) as i32,
        storeys,
    };
    let g = plan.v(40.0);
    let mut o = Object::from_columns(s, (IVec2::splat(-g), IVec2::splat(g)), |x, y, out| {
        plan.column(rows, (x, y), out)
    });
    let h = plan.v(20.0);
    let coat_kg = |faces: i32| 0.02 * 300.0 * faces as f32 * s * s;
    let columns: Vec<MaterialId> = rows.perimeter.iter().chain(&rows.core).copied().collect();
    let mut coats = Vec::new();
    for y in -h..h {
        for x in -h..h {
            for (z, v) in o.column(x, y) {
                let p = IVec3::new(x, y, z);
                if v.material == rows.floor && o.get(p - IVec3::Z).is_none() {
                    coats.push((p, coat_kg(1)));
                } else if columns.contains(&v.material) {
                    let bare = [IVec3::X, IVec3::NEG_X, IVec3::Y, IVec3::NEG_Y]
                        .iter()
                        .filter(|d| o.get(p + **d).is_none())
                        .count();
                    coats.push((p, coat_kg(bare as i32)));
                }
            }
        }
    }
    for (p, kg) in coats {
        o.lay_coat(p, rows.insulation, kg);
    }
    o
}

/// The aircraft's voxels in its own frame: a box fuselage 40 m long, 4 m
/// round, of one voxel of skin; two wings 15 m long, 5 m in chord and
/// 1 m deep (at least two voxels), their tanks inside their skin, as many
/// voxels as `FUEL_M3` makes. Its skin, then its tanks.
fn aircraft_voxels(s: f32) -> (Vec<IVec3>, Vec<IVec3>) {
    let n = (1.0 / s).round().max(1.0) as i32;
    let (mut skin, mut tanks) = (Vec::new(), Vec::new());
    let (len, half) = (40 * n, 2 * n);
    for x in 0..len {
        for y in -half..half {
            for z in -half..half {
                if y == -half || y == half - 1 || z == -half || z == half - 1 {
                    skin.push(IVec3::new(x, y, z));
                }
            }
        }
    }
    let tank = (FUEL_M3 / (s * s * s) / 2.0).round() as usize;
    let (chord, span, depth, x0) = (5 * n, 15 * n, n.max(2), 15 * n);
    for side in [-1, 1] {
        let mut filled = 0;
        for k in 0..span {
            let y = if side < 0 { -half - 1 - k } else { half + k };
            for x in x0..x0 + chord {
                for z in 0..depth {
                    let p = IVec3::new(x, y, z);
                    let edge = z == 0 || z == depth - 1 || x == x0 || x == x0 + chord - 1;
                    if !edge && filled < tank {
                        filled += 1;
                        tanks.push(p);
                    } else {
                        skin.push(p);
                    }
                }
            }
        }
    }
    (skin, tanks)
}

/// The aircraft as an object: `AIRCRAFT_KG` with its fuel.
pub(crate) fn aircraft(s: f32, rows: &Rows) -> Object {
    let mut o = Object::new(s);
    let (skin, tanks) = aircraft_voxels(s);
    for p in skin {
        o.set(p, Some(Voxel::new(rows.skin, 0)));
    }
    for p in tanks {
        o.set(p, Some(Voxel::new(rows.kerosene, 0)));
    }
    o.take_edits();
    o
}
