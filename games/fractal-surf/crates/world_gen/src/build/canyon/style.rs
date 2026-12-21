//! The canyon's world styles: how a canyon kit is painted, and the sky and
//! grade it is seen under. Fourteen, three kits split by sub-style
//! (`CanyonDef::styles`).

use crate::content::SubStyle;
use crate::art::field::Palette;

use crate::build::world::WorldGrade;

/// A canyon world style: how its rock is coloured ([`Self::palette`]) and
/// the grade it is seen under ([`Self::grade`]). The names are looks, not
/// shapes: every canyon has the same rock.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CanyonStyle {
    GlitchVoid,
    BoneDesert,
    Megastructure,
    Archipelago,
    CoralReef,
    RibbonSky,
    EmberCrust,
    SaltFlats,
    Cathedral,
    BasaltColumns,
    CrystalForest,
    Hoodoos,
    IceShards,
    PaperCity,
}

impl CanyonStyle {
    /// The palette vertex colours come from, by sub-style.
    pub(crate) fn palette(self, sub: SubStyle) -> Palette {
        let pick = |options: [Vec<(f32, [f32; 3])>; 3]| Palette::new(sub.pick(options));
        match self {
            Self::GlitchVoid => pick([
                vec![
                    (0.0, [0.02, 0.0, 0.05]),
                    (0.7, [0.12, 0.02, 0.22]),
                    (1.0, [0.0, 0.9, 0.9]),
                ],
                vec![
                    (0.0, [0.0, 0.0, 0.0]),
                    (0.8, [0.05, 0.05, 0.08]),
                    (1.0, [1.0, 0.1, 0.5]),
                ],
                vec![
                    (0.0, [0.03, 0.02, 0.0]),
                    (0.7, [0.2, 0.15, 0.02]),
                    (1.0, [0.9, 0.9, 0.2]),
                ],
            ]),
            Self::BoneDesert => pick([
                vec![
                    (0.0, [0.55, 0.42, 0.26]),
                    (0.6, [0.82, 0.68, 0.45]),
                    (1.0, [0.95, 0.9, 0.8]),
                ],
                vec![
                    (0.0, [0.4, 0.3, 0.12]),
                    (0.6, [0.9, 0.75, 0.3]),
                    (1.0, [1.0, 0.98, 0.8]),
                ],
                vec![
                    (0.0, [0.45, 0.12, 0.1]),
                    (0.5, [0.75, 0.35, 0.2]),
                    (1.0, [0.98, 0.9, 0.7]),
                ],
            ]),
            Self::Megastructure => pick([
                vec![
                    (0.0, [0.18, 0.18, 0.2]),
                    (0.5, [0.42, 0.42, 0.44]),
                    (1.0, [0.6, 0.58, 0.55]),
                ],
                vec![
                    (0.0, [0.3, 0.1, 0.05]),
                    (0.5, [0.6, 0.3, 0.15]),
                    (1.0, [0.85, 0.7, 0.5]),
                ],
                vec![
                    (0.0, [0.05, 0.15, 0.2]),
                    (0.5, [0.15, 0.45, 0.55]),
                    (1.0, [0.6, 0.85, 0.85]),
                ],
            ]),
            Self::Archipelago => pick([
                vec![
                    (0.0, [0.2, 0.3, 0.4]),
                    (0.5, [0.75, 0.85, 0.95]),
                    (1.0, [1.0, 1.0, 1.0]),
                ],
                vec![
                    (0.0, [0.15, 0.25, 0.2]),
                    (0.5, [0.4, 0.6, 0.35]),
                    (1.0, [0.8, 0.9, 0.6]),
                ],
                vec![
                    (0.0, [0.2, 0.35, 0.25]),
                    (0.5, [0.7, 0.75, 0.55]),
                    (1.0, [0.98, 0.97, 0.9]),
                ],
            ]),
            Self::CoralReef => pick([
                vec![
                    (0.0, [0.0, 0.25, 0.3]),
                    (0.5, [0.1, 0.7, 0.7]),
                    (1.0, [0.95, 0.35, 0.7]),
                ],
                vec![
                    (0.0, [0.1, 0.05, 0.25]),
                    (0.5, [0.7, 0.3, 0.6]),
                    (1.0, [1.0, 0.75, 0.4]),
                ],
                vec![
                    (0.0, [0.0, 0.2, 0.15]),
                    (0.5, [0.2, 0.75, 0.45]),
                    (1.0, [0.95, 0.95, 0.5]),
                ],
            ]),
            Self::RibbonSky => pick([
                vec![(0.0, [0.1, 0.1, 0.3]), (1.0, [0.5, 0.55, 0.9])],
                vec![(0.0, [0.3, 0.1, 0.2]), (1.0, [0.95, 0.6, 0.7])],
                vec![(0.0, [0.02, 0.25, 0.15]), (1.0, [0.3, 1.0, 0.6])],
            ]),
            Self::EmberCrust => pick([
                vec![
                    (0.0, [1.0, 0.35, 0.05]),
                    (0.3, [0.25, 0.08, 0.02]),
                    (1.0, [0.12, 0.1, 0.1]),
                ],
                vec![
                    (0.0, [1.0, 0.7, 0.1]),
                    (0.3, [0.3, 0.12, 0.05]),
                    (1.0, [0.15, 0.13, 0.12]),
                ],
                vec![
                    (0.0, [0.4, 0.9, 1.0]),
                    (0.3, [0.05, 0.08, 0.15]),
                    (1.0, [0.12, 0.12, 0.15]),
                ],
            ]),
            Self::SaltFlats => pick([
                vec![(0.0, [0.75, 0.7, 0.72]), (1.0, [0.98, 0.96, 0.95])],
                vec![(0.0, [0.9, 0.45, 0.35]), (1.0, [1.0, 0.85, 0.75])],
                vec![(0.0, [0.3, 0.55, 0.7]), (1.0, [0.85, 0.95, 1.0])],
            ]),
            // Three stones, separated by *lightness* rather than hue: a
            // basalt with green walls is not a basalt. Lab distance is
            // dominated by L, so near-black, pale ash and rust-stained clear
            // the 12 the palette guard asks for while all three still read
            // as rock.
            Self::BasaltColumns => pick([
                vec![(0.0, [0.05, 0.06, 0.09]), (1.0, [0.3, 0.34, 0.42])],
                vec![(0.0, [0.16, 0.2, 0.3]), (1.0, [0.58, 0.7, 0.9])],
                vec![(0.0, [0.13, 0.08, 0.06]), (1.0, [0.58, 0.38, 0.28])],
            ]),
            Self::Cathedral => pick([
                vec![(0.0, [0.4, 0.38, 0.36]), (1.0, [0.85, 0.83, 0.8])],
                vec![(0.0, [0.15, 0.15, 0.3]), (1.0, [0.6, 0.6, 0.85])],
                vec![(0.0, [0.35, 0.2, 0.12]), (1.0, [0.95, 0.75, 0.45])],
            ]),
            Self::Hoodoos => pick([
                vec![
                    (0.0, [0.55, 0.2, 0.35]),
                    (0.5, [0.9, 0.5, 0.45]),
                    (1.0, [1.0, 0.85, 0.7]),
                ],
                vec![
                    (0.0, [0.25, 0.2, 0.3]),
                    (0.5, [0.6, 0.45, 0.5]),
                    (1.0, [0.9, 0.85, 0.8]),
                ],
                vec![
                    (0.0, [0.2, 0.25, 0.2]),
                    (0.5, [0.55, 0.5, 0.35]),
                    (1.0, [0.9, 0.9, 0.7]),
                ],
            ]),
            Self::IceShards => pick([
                vec![
                    (0.0, [0.05, 0.15, 0.35]),
                    (0.6, [0.4, 0.75, 0.95]),
                    (1.0, [0.9, 0.98, 1.0]),
                ],
                vec![
                    (0.0, [0.1, 0.05, 0.3]),
                    (0.6, [0.6, 0.5, 0.95]),
                    (1.0, [0.95, 0.9, 1.0]),
                ],
                vec![
                    (0.0, [0.0, 0.2, 0.2]),
                    (0.6, [0.3, 0.8, 0.75]),
                    (1.0, [0.9, 1.0, 0.95]),
                ],
            ]),
            Self::PaperCity => pick([
                vec![
                    (0.0, [0.9, 0.3, 0.25]),
                    (0.5, [0.98, 0.9, 0.8]),
                    (1.0, [1.0, 1.0, 1.0]),
                ],
                vec![
                    (0.0, [0.2, 0.4, 0.9]),
                    (0.5, [0.85, 0.9, 0.98]),
                    (1.0, [1.0, 1.0, 1.0]),
                ],
                vec![
                    (0.0, [0.1, 0.1, 0.1]),
                    (0.5, [0.7, 0.7, 0.7]),
                    (1.0, [1.0, 1.0, 1.0]),
                ],
            ]),
            Self::CrystalForest => pick([
                vec![
                    (0.0, [0.15, 0.05, 0.3]),
                    (0.6, [0.4, 0.2, 0.6]),
                    (1.0, [0.8, 0.6, 1.0]),
                ],
                vec![
                    (0.0, [0.05, 0.1, 0.25]),
                    (0.6, [0.2, 0.4, 0.7]),
                    (1.0, [0.6, 0.9, 1.0]),
                ],
                vec![
                    (0.0, [0.2, 0.05, 0.15]),
                    (0.6, [0.6, 0.15, 0.4]),
                    (1.0, [1.0, 0.7, 0.9]),
                ],
            ]),
        }
    }

    /// The grade a world and sub-style wear. Bloom runs hot where the world
    /// itself emits (void neon, ember cracks, crystal cores) and nearly off
    /// where the light is all sun on matte rock; temperature leans the frame
    /// into the world's climate; saturation and contrast stay within a
    /// band a tonemapped frame can absorb without clipping.
    pub(crate) fn grade(self, sub: SubStyle) -> WorldGrade {
        let s = sub.step();
        let g = WorldGrade::DEFAULT;
        match self {
            Self::GlitchVoid => WorldGrade {
                bloom: 0.30 + 0.02 * s,
                saturation: 1.12,
                contrast: 1.08,
                ..g
            },
            Self::EmberCrust => WorldGrade {
                bloom: 0.28,
                temperature: 0.18,
                saturation: 1.08,
                contrast: 1.06,
                ..g
            },
            Self::CrystalForest => WorldGrade {
                bloom: 0.22,
                temperature: -0.08,
                saturation: 1.1,
                ..g
            },
            Self::RibbonSky => WorldGrade {
                bloom: 0.2,
                saturation: 1.08,
                ..g
            },
            Self::IceShards => WorldGrade {
                bloom: 0.18,
                temperature: -0.15,
                saturation: 1.04,
                ..g
            },
            Self::CoralReef => WorldGrade {
                bloom: 0.18,
                saturation: 1.12,
                ..g
            },
            Self::Cathedral => WorldGrade {
                bloom: 0.14,
                exposure: -0.05,
                contrast: 1.05,
                ..g
            },
            Self::Megastructure => WorldGrade {
                bloom: 0.1,
                temperature: 0.1,
                saturation: 0.94,
                contrast: 1.05,
                ..g
            },
            Self::Archipelago => WorldGrade {
                bloom: 0.08,
                temperature: -0.05,
                ..g
            },
            Self::BasaltColumns => WorldGrade {
                bloom: 0.08,
                contrast: 1.04,
                ..g
            },
            Self::Hoodoos => WorldGrade {
                bloom: 0.06,
                temperature: 0.12,
                saturation: 1.05,
                ..g
            },
            Self::BoneDesert => WorldGrade {
                bloom: 0.05,
                temperature: 0.12,
                exposure: 0.05,
                ..g
            },
            Self::SaltFlats => WorldGrade {
                bloom: 0.05,
                exposure: 0.08,
                saturation: 0.96,
                ..g
            },
            Self::PaperCity => WorldGrade {
                bloom: 0.04,
                saturation: 1.06,
                contrast: 0.97,
                ..g
            },
        }
    }
}
