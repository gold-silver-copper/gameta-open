//! `materials.ron`: the one table of materials, read once into two tables
//! by the same place (`MaterialId`): the engine's rows (`Materials`, what
//! the physics reads) and the game's (`GameMaterial`: how a round meets
//! it, how it is drawn), and the surfaces a contact reads.

use serde::Deserialize;
use voxphys::{Surface, Surfaces};
use voxphys_matter::{Material, MaterialId, Materials};

use crate::map::lay::{Lay, hex};

/// How a material is drawn: its tones (sRGB; a voxel's tone picks one),
/// how rough its face is (0 a mirror, 1 matte), how much it reflects
/// square on, and whether light goes through it.
#[derive(Debug, Clone, PartialEq)]
pub struct MaterialLook {
    pub tones: Vec<[u8; 3]>,
    /// How much of an item's own colour a thing made of it takes (0: its
    /// tones only; 1: the item's colour: a dyed cloth, a painted part).
    pub dyed: f32,
    pub rough: f32,
    pub reflect: f32,
    pub clear: bool,
}

/// What the game knows of a material that the engine does not read.
#[derive(Debug, Clone, PartialEq)]
pub struct GameMaterial {
    /// The ballistic relation's: the work to displace a cubic metre (J/m³)
    /// and its hardness (0..=1: the ricochet angle).
    pub strength_j_m3: f32,
    pub hardness: f32,
    /// How far (m) a round's energy spreads in it.
    pub spall_m: f32,
    /// How wide (m, for 100 J) a brittle material breaks out about a
    /// round's channel (0: ductile).
    pub crater_m: f32,
    /// How its tones are laid in what is built of it.
    pub lay: Lay,
    pub look: MaterialLook,
}

#[derive(Debug, Clone, Copy, Deserialize)]
struct DamageRow {
    knock_j: f32,
    spall_m: f32,
    #[serde(default)]
    crater_m: f32,
    crush_mpa: f32,
    #[serde(default)]
    bend_mpa: f32,
    #[serde(default)]
    bend_across_mpa: Option<f32>,
}

fn one() -> f32 {
    1.0
}

#[derive(Debug, Clone, Deserialize)]
struct LookRow {
    tones: Vec<String>,
    #[serde(default)]
    lay: Lay,
    #[serde(default = "one")]
    rough: f32,
    #[serde(default)]
    reflect: f32,
    #[serde(default)]
    dyed: f32,
}

#[derive(Debug, Clone, Deserialize)]
struct Row {
    name: String,
    density_kg_m3: f32,
    strength_j_m3: f32,
    hardness: f32,
    brittle: bool,
    modulus_mpa: f32,
    poisson: f32,
    #[serde(default)]
    hysteresis: f32,
    friction: f32,
    #[serde(default)]
    clear: bool,
    #[serde(default)]
    perfusion_ml_min_kg: f32,
    #[serde(default)]
    damage: Option<DamageRow>,
    look: LookRow,
}

#[derive(Debug, Clone, Deserialize)]
struct PairRow {
    between: (String, String),
    friction: f32,
}

/// `materials.ron` as written.
#[derive(Debug, Clone, Deserialize)]
pub(super) struct MaterialsFile {
    materials: Vec<Row>,
    pairs: Vec<PairRow>,
}

/// The tables read from `materials.ron`.
#[derive(Debug, Clone)]
pub struct MaterialTables {
    pub engine: Materials,
    /// The game's rows, by the engine's places.
    pub game: Vec<GameMaterial>,
    pub surfaces: Surfaces,
}

impl MaterialsFile {
    /// The tables, or what is wrong: a name twice, a tone not a colour or
    /// one its lay names it has not, a number out of its range, a pair of
    /// rows it has not.
    pub(super) fn tables(self) -> Result<MaterialTables, String> {
        let mut engine = Materials::default();
        let mut game = Vec::new();
        let mut rows = Vec::new();
        for row in self.materials {
            let name = row.name.clone();
            if engine.id(&name).is_some() {
                return Err(format!("{name}: named twice"));
            }
            let tones = row
                .look
                .tones
                .iter()
                .map(|t| hex(t))
                .collect::<Option<Vec<_>>>();
            let Some(tones) = tones.filter(|t| !t.is_empty()) else {
                return Err(format!("{name}: look.tones: each a colour, #rrggbb"));
            };
            if !row.look.lay.measured()
                || row
                    .look
                    .lay
                    .tones()
                    .iter()
                    .any(|t| usize::from(*t) >= tones.len())
            {
                return Err(format!(
                    "{name}: look.lay: a tone it has not, or a size not above 0"
                ));
            }
            let positive = [row.density_kg_m3, row.strength_j_m3, row.modulus_mpa];
            let shares = [
                row.hardness,
                row.look.rough,
                row.look.reflect,
                row.look.dyed,
            ];
            if positive.iter().any(|v| !(v.is_finite() && *v > 0.0))
                || shares.iter().any(|v| !(0.0..=1.0).contains(v))
                || !(0.0..=0.5).contains(&row.poisson)
                || !(0.0..=2.0).contains(&row.friction)
            {
                return Err(format!("{name}: a number out of its range"));
            }
            let d = row.damage;
            // (The damage stage walks every voxel within these of a round's
            // path: one far too long, or not a number, would never end.)
            let reaches = d.map_or([0.0; 2], |d| [d.spall_m, d.crater_m]);
            if reaches.iter().any(|v| !(0.0..=0.5).contains(v)) {
                return Err(format!("{name}: damage: spall_m and crater_m 0 to 0.5"));
            }
            let material = Material {
                brittle: row.brittle,
                knock_j: d.map_or(0.0, |d| d.knock_j),
                crush_mpa: d.map_or(0.0, |d| d.crush_mpa),
                bend_mpa: d.map_or(0.0, |d| d.bend_mpa),
                bend_across_mpa: d.map_or(0.0, |d| d.bend_across_mpa.unwrap_or(d.bend_mpa)),
                modulus_mpa: row.modulus_mpa,
                poisson: row.poisson,
                hysteresis: row.hysteresis,
                perfusion: row.perfusion_ml_min_kg / 60.0,
                ..Material::solid(&name, row.density_kg_m3)
            };
            if engine.add(material).is_none() {
                return Err(format!("{name}: more than {} materials", Materials::MOST));
            }
            let (restitution, rolling) = if name == "concrete" {
                (0.0, 0.015)
            } else {
                (0.0, 0.0)
            };
            rows.push(Surface {
                friction: row.friction,
                restitution,
                rolling,
            });
            game.push(GameMaterial {
                strength_j_m3: row.strength_j_m3,
                hardness: row.hardness,
                spall_m: d.map_or(0.0, |d| d.spall_m),
                crater_m: d.map_or(0.0, |d| d.crater_m),
                lay: row.look.lay,
                look: MaterialLook {
                    tones,
                    dyed: row.look.dyed,
                    rough: row.look.rough,
                    reflect: row.look.reflect,
                    clear: row.clear,
                },
            });
        }
        let mut surfaces = Surfaces {
            rows,
            ..Surfaces::default()
        };
        for pair in self.pairs {
            let (a, b) = &pair.between;
            let id = |n: &str| {
                engine
                    .id(n)
                    .ok_or_else(|| format!("pairs: {n}: no material"))
            };
            let (a, b) = (id(a)?, id(b)?);
            let key = (a.min(b), a.max(b));
            let (ra, rb) = (row_of(&surfaces, a), row_of(&surfaces, b));
            let surface = Surface {
                friction: pair.friction,
                restitution: ra.restitution.max(rb.restitution),
                rolling: ra.rolling.max(rb.rolling),
            };
            if surfaces.pairs.insert(key, surface).is_some() {
                return Err(format!("pairs: {:?} listed twice", pair.between));
            }
        }
        Ok(MaterialTables {
            engine,
            game,
            surfaces,
        })
    }
}

fn row_of(surfaces: &Surfaces, id: MaterialId) -> Surface {
    surfaces
        .rows
        .get(usize::from(id.0))
        .copied()
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A measure that would stall or panic the fight is refused where the
    /// data is read, not met in a step: a reach the damage stage walks
    /// voxel by voxel that is far too long or no number, a head that turns
    /// less than nothing, a capsule shorter than nothing.
    #[test]
    fn a_measure_the_fight_cannot_step_with_is_refused_when_read() {
        let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../games/gunfight/assets/data");
        let file: MaterialsFile = super::super::read(&data, "materials.ron").unwrap();
        let content = crate::Content::load(&data).unwrap();
        // Positive controls: shipped data and valid endpoints pass.
        assert!(file.clone().tables().is_ok());
        assert_eq!(content.senses.problem(), None);
        assert_eq!(content.people.problem(), None);
        for ok in [0.0, 0.5] {
            let mut file = file.clone();
            let d = file
                .materials
                .iter_mut()
                .find_map(|r| r.damage.as_mut())
                .unwrap();
            (d.spall_m, d.crater_m) = (ok, ok);
            assert!(file.tables().is_ok(), "reach endpoint {ok} should pass");
        }
        let mut fixed_head = content.senses.clone();
        fixed_head.sight.head_turn_rad = 0.0;
        assert_eq!(fixed_head.problem(), None);
        let mut zero_shin = content.people.clone();
        zero_shin.rig.shin.length_m = 0.0;
        assert_eq!(zero_shin.problem(), None);

        // Out-of-range damage reaches are refused.
        for bad in [f32::INFINITY, f32::NEG_INFINITY, f32::NAN, 1e9, -0.1] {
            for crater in [false, true] {
                let mut file = file.clone();
                let d = file
                    .materials
                    .iter_mut()
                    .find_map(|r| r.damage.as_mut())
                    .unwrap();
                (d.spall_m, d.crater_m) = if crater { (0.1, bad) } else { (bad, 0.0) };
                let err = file.tables().unwrap_err();
                assert!(
                    err.contains("spall_m and crater_m"),
                    "unexpected error for reach {bad}: {err}"
                );
            }
        }
        // Head turn rejects negative, NaN, and both infinities.
        for bad in [-0.1, f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            let mut senses = content.senses.clone();
            senses.sight.head_turn_rad = bad;
            let why = senses.problem().expect("head_turn_rad should be refused");
            assert!(why.contains("head_turn_rad"), "unexpected: {why}");
        }
        // Capsule lengths reject negative, NaN, infinities, and > 10 m.
        for bad in [-0.1, f32::NAN, f32::INFINITY, f32::NEG_INFINITY, 1e20] {
            let mut people = content.people.clone();
            people.rig.shin.length_m = bad;
            let why = people.problem().expect("shin length should be refused");
            assert!(why.contains("rig:"), "unexpected: {why}");
        }
    }
}
