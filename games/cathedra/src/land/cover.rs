//! What grows or lies on the ground: derived from the ground, its
//! water and what people have made near it, never stored.

use super::relief::{self, SEA};
use super::{Land, Place, Sample, Surface, Wet, Works};
use glam::Vec2;
use seed::num::smoothstep;
use seed::{Fractal, Noise};

/// No wood or field grows higher than about this, and the snow lies
/// from about this up: the mountains' feet stand at 170 to 280 m and
/// their summits at 400 to 750, so a mountain is wooded below, heath and
/// scree over that, and white on top.
const TREELINE: f32 = 320.0;
const SNOWLINE: f32 = 420.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Cover {
    Sea,
    Lake,
    River,
    /// Wet ground beside water.
    Marsh,
    /// A beach.
    Sand,
    Meadow,
    /// Ploughland round where people live.
    Field,
    Forest,
    /// Rough high ground.
    Heath,
    /// Ground too steep to grow on, and the scree over the trees.
    Rock,
    /// Snow that lies the year round on the heights.
    Snow,
    Road,
    Lane,
    /// The ground of a settlement or of a building's lot.
    Yard,
    Orchard,
    Vineyard,
}

impl Cover {
    #[cfg(test)]
    pub fn wet(self) -> bool {
        matches!(self, Cover::Sea | Cover::Lake | Cover::River)
    }
}

/// What is at `p`, whose smooth ground is `s` and whose grade is `grade`.
pub fn of(land: &Land, works: &Works, p: Vec2, s: &Sample, grade: f32) -> Cover {
    if !s.dry() {
        return if s.wet.level < s.level || s.level <= SEA {
            Cover::Sea
        } else if s.wet.lake {
            Cover::Lake
        } else {
            Cover::River
        };
    }
    match s.surface {
        Surface::Road => return Cover::Road,
        Surface::Lane => return Cover::Lane,
        Surface::Pad(_) => return Cover::Yard,
        Surface::Land => {}
    }
    for site in &works.sites {
        if matches!(site.place, Place::Orchard | Place::Vineyard) && site.outside(p) <= 0.0 {
            return if site.place == Place::Orchard {
                Cover::Orchard
            } else {
                Cover::Vineyard
            };
        }
    }
    wild(land.seed, p, s.h, grade, &s.wet, worked(works, p).0)
}

/// How far `p` is from where people live, as a share of how far they
/// work the land from there (under 1 within their fields' reach, 0 on a
/// settlement's own ground, infinite out of anyone's): fields reach as
/// far from a place as it has hands to work them. And whether `p` is on
/// a settlement's own ground.
pub fn worked(works: &Works, p: Vec2) -> (f32, bool) {
    works
        .sites
        .iter()
        .filter_map(|site| {
            let reach = match site.place {
                Place::City => 520.0,
                Place::Town => 420.0,
                Place::Village => 340.0,
                Place::Hamlet | Place::Monastery => 220.0,
                Place::Farm => 150.0,
                _ => return None,
            };
            let out = site.outside(p);
            Some((out / reach, out <= 0.0))
        })
        .fold((f32::INFINITY, false), |a, b| (a.0.min(b.0), a.1 || b.1))
}

/// How high the trees go at `p` and where the snow begins: each its
/// own height, a little higher here and lower there.
pub fn lines(seed: u64, p: Vec2) -> (f32, f32) {
    let sway = Noise::value(seed ^ 0xA5, 0).at(p.x / 420.0, p.y / 420.0);
    (TREELINE + 15.0 * sway, SNOWLINE + 20.0 * sway)
}

/// What grows or lies on dry ground at `p` that nothing is built on:
/// its height `h`, its grade, the water near it, and how far it is from
/// where people live as a share of how far they work the land (`worked`:
/// under 1 within their fields' reach, infinite out of anyone's). From
/// the foot of a mountain up: meadow and field, wood, heath and scree,
/// crags, snow.
pub fn wild(seed: u64, p: Vec2, h: f32, grade: f32, wet: &Wet, worked: f32) -> Cover {
    let (trees, snow) = lines(seed, p);
    if h > snow {
        // Snow does not lie on a cliff.
        return if grade > 0.62 {
            Cover::Rock
        } else {
            Cover::Snow
        };
    }
    if grade > 0.7 {
        return Cover::Rock;
    }
    if h > trees {
        return if grade > 0.38 {
            Cover::Rock
        } else {
            Cover::Heath
        };
    }
    let noise =
        |wave: f32, salt: u64| 0.5 + 0.5 * Noise::value(seed ^ salt, 0).at(p.x / wave, p.y / wave);
    if h < SEA + 0.7 && relief::base(seed, p) < 2.0 {
        return Cover::Sand;
    }
    if wet.edge < 70.0 && h - wet.beside < 0.9 && noise(45.0, 0xA1) > 0.4 {
        return Cover::Marsh;
    }
    if worked < 1.0 && grade < 0.14 && noise(70.0, 0xA2) > 0.15 + 0.5 * worked * worked {
        return Cover::Field;
    }
    // Woods like rough country, and clothe a mountain's lower flanks.
    let rugged = relief::rugged(seed, p);
    let wood = 0.5
        + 0.5 * Fractal::new(3).fbm(&Noise::value(seed ^ 0xA3, 0), p.x / 700.0, p.y / 700.0)
        + 0.2 * rugged
        + 0.15 * smoothstep(170.0, 230.0, h);
    if wood > 0.56 && worked > 0.6 && h > 1.5 {
        return Cover::Forest;
    }
    if rugged > 0.6 && relief::hills(seed, p) > 34.0 {
        return Cover::Heath;
    }
    Cover::Meadow
}
