//! What grows or lies on the ground: derived from the ground, its
//! water and what people have made near it, never stored.

use super::relief::{self, SEA};
use super::{Land, Place, Sample, Surface, Works};
use glam::Vec2;
use seed::{Fractal, Noise};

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
    /// Ground too steep to grow on.
    Rock,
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
    if grade > 0.7 {
        return Cover::Rock;
    }
    let seed = land.seed;
    let noise =
        |wave: f32, salt: u64| 0.5 + 0.5 * Noise::value(seed ^ salt, 0).at(p.x / wave, p.y / wave);
    if s.h < SEA + 0.7 && relief::base(seed, p) < 2.0 {
        return Cover::Sand;
    }
    if s.wet.edge < 70.0 && s.h - s.wet.beside < 0.9 && noise(45.0, 0xA1) > 0.4 {
        return Cover::Marsh;
    }
    // Fields reach as far from a place as it has hands to work them.
    let worked = works
        .sites
        .iter()
        .map(|site| {
            let reach = match site.place {
                Place::City => 520.0,
                Place::Town => 420.0,
                Place::Village => 340.0,
                Place::Hamlet | Place::Monastery => 220.0,
                Place::Farm => 150.0,
                _ => return f32::INFINITY,
            };
            site.outside(p) / reach
        })
        .fold(f32::INFINITY, f32::min);
    if worked < 1.0 && grade < 0.14 && noise(70.0, 0xA2) > 0.15 + 0.5 * worked * worked {
        return Cover::Field;
    }
    let rugged = relief::rugged(seed, p);
    let wood = 0.5
        + 0.5 * Fractal::new(3).fbm(&Noise::value(seed ^ 0xA3, 0), p.x / 700.0, p.y / 700.0)
        + 0.2 * rugged;
    if wood > 0.56 && worked > 0.6 && s.h > 1.5 {
        return Cover::Forest;
    }
    if rugged > 0.6 && relief::hills(seed, p) > 34.0 {
        return Cover::Heath;
    }
    Cover::Meadow
}
