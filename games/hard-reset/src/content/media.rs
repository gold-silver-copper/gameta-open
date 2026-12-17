use super::{Library, named};
use crate::api::Mat;
use crate::audio::{Palette, Score};
use crate::maps::Map;
use serde::Deserialize;

#[derive(Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Variant {
    pub id: String,
    pub map: Map,
    pub slot: usize,
}

#[derive(Clone, Copy, PartialEq, Deserialize)]
pub enum Pattern {
    Stripes,
    Checks,
    Crosswalk,
}

#[derive(Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Texture {
    pub id: String,
    material: String,
    pub pattern: Pattern,
    pub cells: u8,
    pub ink: u32,
    #[serde(skip)]
    pub mat: Mat,
    #[serde(skip)]
    pub color: u32,
}

impl Library {
    pub(super) fn add_media(
        &mut self,
        palettes: Vec<Palette>,
        scores: Vec<Score>,
        levels: Vec<Variant>,
        textures: Vec<Texture>,
    ) -> Result<(), String> {
        macro_rules! add {
            ($list:ident, $item:ident, $valid:expr) => {
                if !named(&$item.id) || $item.id == "Default" || !($valid) {
                    return Err(format!("Invalid {}: {}", stringify!($list), $item.id));
                }
                if self.$list.iter().any(|old| old.id == $item.id) {
                    return Err(format!("Duplicate {}: {}", stringify!($list), $item.id));
                }
                self.$list.push($item);
            };
        }
        for p in palettes {
            add!(palettes, p, p.valid());
        }
        for s in scores {
            add!(scores, s, s.valid());
        }
        for level in levels {
            add!(
                levels,
                level,
                (1..=crate::props::SHEETS).contains(&level.slot)
            );
        }
        for mut t in textures {
            let m = self
                .materials
                .iter()
                .find(|m| m.id == t.material)
                .ok_or_else(|| format!("{}: unknown material {}", t.id, t.material))?;
            t.mat = m.mat;
            t.color = m.color;
            add!(
                textures,
                t,
                (2..=8).contains(&t.cells) && t.ink <= 0xffffff && t.ink != t.color
            );
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::props::{Edit, Editor};

    #[test]
    fn invalid_assets_cannot_reach_the_mixer_or_select_arbitrary_paths() {
        let pack = || ron::from_str::<super::super::Pack>(include_str!("orbit.ron")).unwrap();
        let mut p = pack();
        p.palettes[0].cues[0].seconds = f32::INFINITY;
        assert!(Library::stock().unwrap().add(p).is_err());
        let mut p = pack();
        let cues = &mut p.palettes[0].cues;
        cues.push(cues[0]);
        assert!(Library::stock().unwrap().add(p).is_err());
        let mut p = pack();
        p.scores[0].rate = f32::NAN;
        assert!(Library::stock().unwrap().add(p).is_err());
        let p = ron::from_str(r#"(id:"skip", levels:[(id:"bad", map:block, slot:0)])"#).unwrap();
        assert!(Library::stock().unwrap().add(p).is_err());
        assert!(ron::from_str::<Variant>(r#"(id:"bad", map:block, slot:1, path:"a")"#).is_err());
    }

    #[test]
    fn repeated_prints_keep_one_solid_and_bounded_decoration() {
        let mut sim = crate::tests::arena();
        sim.lib
            .add(ron::from_str(include_str!("orbit.ron")).unwrap())
            .unwrap();
        let mut editor = Editor::default();
        editor.apply(&mut sim, Edit::Place, 1).unwrap();
        let base = sim.w.props[0].parts[0];
        for i in (0..sim.lib.textures.len()).cycle().take(6) {
            editor.texture(&mut sim, i).unwrap();
            let parts = &sim.w.props[0].parts;
            assert!((2..=33).contains(&parts.len()));
            assert_eq!(parts.iter().filter(|p| p.solid).count(), 1);
            assert_eq!(parts[0].half, base.half);
            assert_eq!(parts[0].rot, base.rot);
        }
    }
}
