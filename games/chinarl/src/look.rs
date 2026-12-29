//! Art directions. Each is data: a typeface for the map and one for words,
//! the colours of every ground, thing and creature, the light of noon, dusk
//! and night, and a shader that draws the ground, the figures on it, the
//! panel, and the finished picture. The world never knows which is on.

use crate::glyphs::Face;
use crate::lexicon::{Ground, Thing, Who};
use crate::say::Tone;

mod blockprint;
mod gongbi;
mod ink;
mod lacquer;
mod lantern;
mod neon;
mod pixel;
mod porcelain;
mod rubbing;
mod shadow;

/// The panel's colours (sRGB, 0xRRGGBB).
#[derive(Clone, Copy, Debug)]
pub struct Words {
    pub paper: u32,
    pub ink: u32,
    pub faint: u32,
    pub foe: u32,
    pub friend: u32,
    pub gear: u32,
    pub body: u32,
    pub deed: u32,
    pub place: u32,
    pub life: u32,
}

impl Words {
    pub fn tone(&self, tone: Tone) -> u32 {
        match tone {
            Tone::Plain => self.ink,
            Tone::Foe => self.foe,
            Tone::Friend => self.friend,
            Tone::Gear => self.gear,
            Tone::Body => self.body,
            Tone::Deed => self.deed,
            Tone::Place => self.place,
        }
    }
}

pub struct Look {
    /// Its name on the command line.
    pub key: &'static str,
    pub zh: &'static str,
    pub en: &'static str,
    /// The face of the map, and its size against a tile's usual 36 pixels.
    pub map: Face,
    pub swell: f32,
    pub text: Face,
    /// Text sizes are whole multiples of this (a bitmap face's own size).
    pub snap: f32,
    /// How much one tile's colour differs from the next of its kind.
    pub vary: f32,
    /// Daylight (linear RGB) at noon, dusk and night.
    pub sky: [[f32; 3]; 3],
    /// Lamplight (linear RGB).
    pub lamp: [f32; 3],
    pub rain: u32,
    pub words: Words,
    /// A ground's (background, character).
    pub ground: fn(Ground) -> (u32, u32),
    pub thing: fn(Thing) -> u32,
    /// A creature's (character, what is behind it).
    pub who: fn(Who) -> (u32, u32),
    /// `ground`, `figure`, `panel` and `finish` (see `base.wgsl`).
    pub wgsl: &'static str,
}

pub static LOOKS: [&Look; 10] = [
    &lantern::LOOK,
    &ink::LOOK,
    &gongbi::LOOK,
    &neon::LOOK,
    &lacquer::LOOK,
    &porcelain::LOOK,
    &pixel::LOOK,
    &rubbing::LOOK,
    &shadow::LOOK,
    &blockprint::LOOK,
];

/// The look called `key`.
pub fn called(key: &str) -> Option<usize> {
    LOOKS.iter().position(|l| l.key == key)
}
