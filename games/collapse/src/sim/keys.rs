//! The ten palaces, the goods they lack and the skies they live under, each with a map from every
//! key to a value: looking one up cannot miss.

use serde::{Deserialize, Serialize};
use std::ops::{Index, IndexMut};

macro_rules! keys {
    ($(#[$doc:meta])* $key:ident, $(#[$mapdoc:meta])* $map:ident, $n:literal: $($name:ident $field:ident),+) => {
        $(#[$doc])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
        pub enum $key { $($name),+ }

        impl $key {
            pub const ALL: [$key; $n] = [$($key::$name),+];

            /// Its place in [`Self::ALL`].
            pub fn index(self) -> usize {
                self as usize
            }
        }

        $(#[$mapdoc])*
        #[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
        pub struct $map<T> { $($field: T),+ }

        impl<T> $map<T> {
            pub fn from_fn(mut f: impl FnMut($key) -> T) -> Self {
                $map { $($field: f($key::$name)),+ }
            }

            pub fn iter(&self) -> impl Iterator<Item = ($key, &T)> {
                [$(($key::$name, &self.$field)),+].into_iter()
            }

            pub fn iter_mut(&mut self) -> impl Iterator<Item = ($key, &mut T)> {
                [$(($key::$name, &mut self.$field)),+].into_iter()
            }
        }

        impl<T> Index<$key> for $map<T> {
            type Output = T;
            fn index(&self, key: $key) -> &T {
                match key { $($key::$name => &self.$field),+ }
            }
        }

        impl<T> IndexMut<$key> for $map<T> {
            fn index_mut(&mut self, key: $key) -> &mut T {
                match key { $($key::$name => &mut self.$field),+ }
            }
        }
    };
}

keys! {
    /// A palace, and the people who answer to it even after it has burned.
    Seat,
    /// One value for each palace.
    Seats, 10:
    Hattusa hattusa, Ugarit ugarit, PiRamesses pi_ramesses, Mycenae mycenae, Pylos pylos,
    Troy troy, Enkomi enkomi, Ashur ashur, Babylon babylon, Knossos knossos
}

keys! {
    /// What a promise can be about.
    Good,
    /// One value for each good.
    Goods, 5:
    Grain grain, Copper copper, Tin tin, Finery finery, Water water
}

keys! {
    /// A sky: palaces under one share their rain (or their flood).
    Region,
    /// One value for each sky.
    Regions, 5:
    Aegean aegean, Anatolia anatolia, Levant levant, Nile nile, Rivers rivers
}

/// What a palace starts with. The places are real; every number is invented for the game.
#[derive(Clone, Copy, Debug)]
pub struct Site {
    pub name: &'static str,
    pub realm: &'static str,
    pub lat: f64,
    pub lon: f64,
    pub region: Region,
    /// People, in tens of thousands.
    pub people: f32,
    /// Harvest of an ordinary year with good tools, for each person's need of 1.
    pub fields: f32,
    pub copper: f32,
    pub tin: f32,
    pub finery: f32,
    pub monuments: u8,
    pub walls: u8,
    pub quarry: u8,
    /// What its finery is.
    pub ware: &'static str,
}

impl Seat {
    pub fn site(self) -> Site {
        let s = |name,
                 realm,
                 (lat, lon),
                 region,
                 people,
                 fields,
                 metals: (f32, f32),
                 finery,
                 stone: (u8, u8, u8),
                 ware| Site {
            name,
            realm,
            lat,
            lon,
            region,
            people,
            fields,
            copper: metals.0,
            tin: metals.1,
            finery,
            monuments: stone.0,
            walls: stone.1,
            quarry: stone.2,
            ware,
        };
        use Region::{Aegean, Anatolia, Levant, Nile, Rivers};
        match self {
            Seat::Hattusa => s(
                "Hattusa",
                "Hatti",
                (40.02, 34.62),
                Anatolia,
                18.0,
                0.92,
                (8.0, 0.0),
                3.5,
                (6, 4, 3),
                "silver",
            ),
            Seat::Ugarit => s(
                "Ugarit",
                "Ugarit",
                (35.60, 35.78),
                Levant,
                8.0,
                0.90,
                (0.0, 0.0),
                6.0,
                (3, 2, 3),
                "purple cloth",
            ),
            Seat::PiRamesses => s(
                "Pi-Ramesses",
                "Egypt",
                (30.80, 31.83),
                Nile,
                28.0,
                1.28,
                (0.0, 0.0),
                10.0,
                (8, 2, 5),
                "gold",
            ),
            Seat::Mycenae => s(
                "Mycenae",
                "Mycenae",
                (37.73, 22.76),
                Aegean,
                12.0,
                0.96,
                (0.0, 0.0),
                5.0,
                (4, 4, 3),
                "painted ware",
            ),
            Seat::Pylos => s(
                "Pylos",
                "Pylos",
                (37.03, 21.70),
                Aegean,
                9.0,
                1.04,
                (0.0, 0.0),
                4.0,
                (3, 0, 3),
                "scented oil",
            ),
            Seat::Troy => s(
                "Troy",
                "Wilusa",
                (39.96, 26.24),
                Anatolia,
                8.0,
                1.04,
                (0.0, 0.0),
                3.5,
                (2, 5, 3),
                "horses",
            ),
            Seat::Enkomi => s(
                "Enkomi",
                "Alashiya",
                (35.16, 33.89),
                Levant,
                8.0,
                0.84,
                (40.0, 0.0),
                1.5,
                (2, 2, 3),
                "ivory",
            ),
            Seat::Ashur => s(
                "Ashur",
                "Assyria",
                (35.46, 43.26),
                Rivers,
                13.0,
                1.00,
                (0.0, 21.0),
                2.5,
                (4, 3, 3),
                "wool",
            ),
            Seat::Babylon => s(
                "Babylon",
                "Babylonia",
                (32.54, 44.42),
                Rivers,
                20.0,
                1.22,
                (0.0, 8.0),
                6.0,
                (6, 3, 4),
                "lapis",
            ),
            Seat::Knossos => s(
                "Knossos",
                "Crete",
                (35.30, 25.16),
                Aegean,
                9.0,
                1.00,
                (0.0, 0.0),
                4.5,
                (4, 0, 3),
                "saffron",
            ),
        }
    }

    pub fn name(self) -> &'static str {
        self.site().name
    }

    /// The palaces a ship or a donkey reaches without passing another.
    pub fn neighbours(self) -> &'static [Seat] {
        use Seat::{
            Ashur, Babylon, Enkomi, Hattusa, Knossos, Mycenae, PiRamesses, Pylos, Troy, Ugarit,
        };
        match self {
            Hattusa => &[Troy, Ugarit, Ashur],
            Ugarit => &[Enkomi, Hattusa, PiRamesses, Ashur, Babylon],
            PiRamesses => &[Ugarit, Enkomi, Knossos],
            Mycenae => &[Pylos, Knossos, Troy],
            Pylos => &[Mycenae, Knossos],
            Troy => &[Mycenae, Hattusa, Enkomi],
            Enkomi => &[Ugarit, PiRamesses, Knossos, Troy],
            Ashur => &[Babylon, Ugarit, Hattusa],
            Babylon => &[Ashur, Ugarit],
            Knossos => &[Mycenae, Pylos, Enkomi, PiRamesses],
        }
    }

    /// The palaces a tablet or a cargo passes on its shortest way to `to`, without the two ends.
    pub fn between(self, to: Seat) -> Vec<Seat> {
        let mut paths = vec![vec![self]];
        for _ in 0..Seat::ALL.len() {
            let mut longer = Vec::new();
            for path in &paths {
                let Some(last) = path.last() else { continue };
                for next in last.neighbours() {
                    if *next == to {
                        return path.iter().skip(1).copied().collect();
                    }
                    if !path.contains(next) {
                        let mut p = path.clone();
                        p.push(*next);
                        longer.push(p);
                    }
                }
            }
            paths = longer;
        }
        Vec::new()
    }

    /// True when this palace can hold back the river that `down` drinks: the Euphrates leaves
    /// Hittite country and the Tigris passes Ashur before either reaches Babylon.
    pub fn upstream_of(self, down: Seat) -> bool {
        down == Seat::Babylon && matches!(self, Seat::Hattusa | Seat::Ashur)
    }
}

impl Good {
    pub fn name(self) -> &'static str {
        match self {
            Good::Grain => "grain",
            Good::Copper => "copper",
            Good::Tin => "tin",
            Good::Finery => "finery",
            Good::Water => "water",
        }
    }
}

impl Region {
    pub fn name(self) -> &'static str {
        match self {
            Region::Aegean => "the Aegean",
            Region::Anatolia => "Anatolia",
            Region::Levant => "the Levant coast",
            Region::Nile => "the Nile",
            Region::Rivers => "the Two Rivers",
        }
    }
}
