//! The hand-written world of about 1900: powers, ports, sea routes, wires,
//! squadrons and the quarrels that could have become wars.
//!
//! Distances are nautical miles, rounded, from memory of the period's tables:
//! good to about a tenth. Wires follow the real companies (Eastern Telegraph,
//! Great Northern, the All Red Line, the French and German companies) with
//! many real relay stations folded into one. README.md lists what is invented.

use serde::{Deserialize, Serialize};
use std::ops::{Index, IndexMut};
use std::sync::OnceLock;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Power {
    Britain,
    France,
    Germany,
    Russia,
}

impl Power {
    pub const ALL: [Power; 4] = [Power::Britain, Power::France, Power::Germany, Power::Russia];

    pub fn name(self) -> &'static str {
        match self {
            Power::Britain => "Britain",
            Power::France => "France",
            Power::Germany => "Germany",
            Power::Russia => "Russia",
        }
    }

    pub fn adjective(self) -> &'static str {
        match self {
            Power::Britain => "British",
            Power::France => "French",
            Power::Germany => "German",
            Power::Russia => "Russian",
        }
    }

    pub fn rivals(self) -> impl Iterator<Item = Power> {
        Power::ALL.into_iter().filter(move |p| *p != self)
    }
}

/// One value for each power.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct By<T>(pub [T; 4]);

impl<T> By<T> {
    pub fn from_fn(f: impl FnMut(Power) -> T) -> By<T> {
        By(Power::ALL.map(f))
    }
}

impl<T> Index<Power> for By<T> {
    type Output = T;
    fn index(&self, p: Power) -> &T {
        let [b, f, g, r] = &self.0;
        match p {
            Power::Britain => b,
            Power::France => f,
            Power::Germany => g,
            Power::Russia => r,
        }
    }
}

impl<T> IndexMut<Power> for By<T> {
    fn index_mut(&mut self, p: Power) -> &mut T {
        let [b, f, g, r] = &mut self.0;
        match p {
            Power::Britain => b,
            Power::France => f,
            Power::Germany => g,
            Power::Russia => r,
        }
    }
}

/// A port or capital: its row in [`Atlas::sites`].
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
pub struct Place(pub u8);

/// A squadron: its row in [`Atlas::squadrons`]. The same ships all campaign.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct Fleet(pub u8);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// The cable room itself. Never taken.
    Capital,
    /// A home port. Never taken.
    Home,
    /// A coaling station overseas: somebody else's home, and it can change hands.
    Station,
    /// A port of a state that is not one of the four.
    Neutral,
    /// A port the powers quarrel over.
    Disputed,
}

pub struct Site {
    pub name: &'static str,
    pub lat: f64,
    pub lon: f64,
    pub kind: Kind,
    pub owner: Option<Power>,
}

pub struct Squadron {
    pub name: &'static str,
    pub flag: &'static str,
    pub owner: Power,
    pub strength: i32,
    pub base: Place,
}

pub struct Sea {
    pub a: Place,
    pub b: Place,
    pub nm: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Medium {
    Cable,
    Land,
}

pub struct Line {
    pub a: Place,
    pub b: Place,
    pub nm: u32,
    pub medium: Medium,
    pub owner: Option<Power>,
    /// The year it opens; 0 when it was there already.
    pub year: u16,
    pub company: &'static str,
}

/// A quarrel that can come up at a disputed port.
pub struct Quarrel {
    pub place: Place,
    pub title: &'static str,
    /// Who lives there and decides for the place.
    pub locals: &'static str,
    pub local_strength: i32,
    /// 1 slight, 2 real, 3 a matter of national honour.
    pub interest: By<i32>,
    pub years: (u16, u16),
    pub story: &'static str,
}

pub struct Atlas {
    pub sites: Vec<Site>,
    pub seas: Vec<Sea>,
    pub lines: Vec<Line>,
    pub squadrons: Vec<Squadron>,
    pub quarrels: Vec<Quarrel>,
    /// Names in the tables that match no site: always empty, and a test says so.
    pub unknown: Vec<&'static str>,
}

impl Atlas {
    pub fn site(&self, p: Place) -> &Site {
        self.sites.get(usize::from(p.0)).unwrap_or(&NOWHERE)
    }

    pub fn squadron(&self, f: Fleet) -> &Squadron {
        self.squadrons.get(usize::from(f.0)).unwrap_or(&NOBODY)
    }

    pub fn places(&self) -> impl Iterator<Item = Place> + use<> {
        (0..self.sites.len() as u8).map(Place)
    }

    pub fn fleets(&self) -> impl Iterator<Item = Fleet> + use<> {
        (0..self.squadrons.len() as u8).map(Fleet)
    }

    pub fn fleets_of(&self, p: Power) -> impl Iterator<Item = Fleet> + use<'_> {
        self.fleets().filter(move |f| self.squadron(*f).owner == p)
    }

    pub fn find(&self, name: &str) -> Option<Place> {
        self.sites
            .iter()
            .position(|s| s.name == name)
            .map(|i| Place(i as u8))
    }

    pub fn capital(&self, p: Power) -> Place {
        self.find(match p {
            Power::Britain => "London",
            Power::France => "Paris",
            Power::Germany => "Berlin",
            Power::Russia => "St Petersburg",
        })
        .unwrap_or_default()
    }

    /// Whether ships can call there.
    pub fn is_port(&self, p: Place) -> bool {
        self.seas.iter().any(|s| s.a == p || s.b == p)
    }
}

static NOWHERE: Site = Site {
    name: "nowhere",
    lat: 0.0,
    lon: 0.0,
    kind: Kind::Neutral,
    owner: None,
};
static NOBODY: Squadron = Squadron {
    name: "no squadron",
    flag: "",
    owner: Power::Britain,
    strength: 0,
    base: Place(0),
};

const B: Option<Power> = Some(Power::Britain);
const F: Option<Power> = Some(Power::France);
const G: Option<Power> = Some(Power::Germany);
const R: Option<Power> = Some(Power::Russia);

type SiteRow = (&'static str, f64, f64, Kind, Option<Power>);
const SITES: &[SiteRow] = &[
    ("London", 50.8, -1.1, Kind::Capital, B),
    ("Paris", 48.86, 2.35, Kind::Capital, F),
    ("Berlin", 52.52, 13.4, Kind::Capital, G),
    ("St Petersburg", 59.95, 29.8, Kind::Capital, R),
    ("Brest", 48.38, -4.49, Kind::Home, F),
    ("Toulon", 43.1, 5.93, Kind::Home, F),
    ("Wilhelmshaven", 53.52, 8.14, Kind::Home, G),
    ("Gibraltar", 36.14, -5.35, Kind::Station, B),
    ("Malta", 35.9, 14.51, Kind::Station, B),
    ("Suez", 31.2, 32.3, Kind::Station, B),
    ("Aden", 12.79, 45.0, Kind::Station, B),
    ("Bombay", 18.95, 72.84, Kind::Station, B),
    ("Colombo", 6.94, 79.85, Kind::Station, B),
    ("Singapore", 1.27, 103.85, Kind::Station, B),
    ("Hong Kong", 22.29, 114.16, Kind::Station, B),
    ("Fremantle", -32.05, 115.74, Kind::Station, B),
    ("Sydney", -33.86, 151.2, Kind::Station, B),
    ("Suva", -18.14, 178.44, Kind::Station, B),
    ("Vancouver", 49.28, -123.12, Kind::Station, B),
    ("Halifax", 44.65, -63.57, Kind::Station, B),
    ("Kingston", 17.97, -76.79, Kind::Station, B),
    ("Port of Spain", 10.65, -61.51, Kind::Station, B),
    ("Cape Town", -33.91, 18.43, Kind::Station, B),
    ("Zanzibar", -6.16, 39.19, Kind::Station, B),
    ("Stanley", -51.69, -57.86, Kind::Station, B),
    ("Dakar", 14.68, -17.43, Kind::Station, F),
    ("Djibouti", 11.6, 43.15, Kind::Station, F),
    ("Diego Suarez", -12.27, 49.29, Kind::Station, F),
    ("Saigon", 10.3, 107.0, Kind::Station, F),
    ("Nouméa", -22.27, 166.44, Kind::Station, F),
    ("Papeete", -17.54, -149.57, Kind::Station, F),
    ("Fort-de-France", 14.6, -61.07, Kind::Station, F),
    ("Duala", 4.0, 9.6, Kind::Station, G),
    ("Dar es Salaam", -6.82, 39.3, Kind::Station, G),
    ("Tsingtao", 36.06, 120.32, Kind::Station, G),
    ("Herbertshöhe", -4.35, 152.27, Kind::Station, G),
    ("Port Arthur", 38.8, 121.25, Kind::Station, R),
    ("Vladivostok", 43.1, 131.9, Kind::Home, R),
    ("New York", 40.65, -74.0, Kind::Neutral, None),
    ("Honolulu", 21.3, -157.87, Kind::Neutral, None),
    ("Manila", 14.58, 120.95, Kind::Neutral, None),
    ("Nagasaki", 32.74, 129.87, Kind::Neutral, None),
    ("Batavia", -6.1, 106.85, Kind::Neutral, None),
    ("St Vincent", 16.89, -25.0, Kind::Neutral, None),
    ("Pernambuco", -8.05, -34.87, Kind::Neutral, None),
    ("Montevideo", -34.9, -56.2, Kind::Neutral, None),
    ("Valparaíso", -33.03, -71.63, Kind::Neutral, None),
    ("Horta", 38.53, -28.62, Kind::Disputed, None),
    ("Tangier", 35.79, -5.81, Kind::Disputed, None),
    ("Canea", 35.52, 24.02, Kind::Disputed, None),
    ("Muscat", 23.62, 58.59, Kind::Disputed, None),
    ("Kuwait", 29.37, 47.98, Kind::Disputed, None),
    ("Sabang", 5.89, 95.32, Kind::Disputed, None),
    ("Bangkok", 13.5, 100.55, Kind::Disputed, None),
    ("Shanghai", 31.24, 121.7, Kind::Disputed, None),
    ("Chemulpo", 37.46, 126.6, Kind::Disputed, None),
    ("Masampo", 35.18, 128.57, Kind::Disputed, None),
    ("Vila", -17.74, 168.31, Kind::Disputed, None),
    ("Nukuʻalofa", -21.13, -175.2, Kind::Disputed, None),
    ("Apia", -13.83, -171.76, Kind::Disputed, None),
    ("La Guaira", 10.6, -66.93, Kind::Disputed, None),
    ("Samaná", 19.2, -69.33, Kind::Disputed, None),
    ("Monrovia", 6.33, -10.81, Kind::Disputed, None),
    ("Lourenço Marques", -25.97, 32.57, Kind::Disputed, None),
    ("Punta Arenas", -53.16, -70.9, Kind::Disputed, None),
];

const SEAS: &[(&str, &str, u32)] = &[
    ("London", "Brest", 240),
    ("London", "Wilhelmshaven", 330),
    ("London", "Gibraltar", 1150),
    ("London", "Horta", 1400),
    ("London", "Halifax", 2500),
    ("London", "St Vincent", 2350),
    ("Wilhelmshaven", "St Petersburg", 1000),
    ("Wilhelmshaven", "Horta", 1700),
    ("Wilhelmshaven", "Brest", 560),
    ("Brest", "Gibraltar", 950),
    ("Brest", "Tangier", 960),
    ("Brest", "Horta", 1150),
    ("Brest", "Dakar", 2350),
    ("Gibraltar", "Tangier", 35),
    ("Gibraltar", "Toulon", 700),
    ("Gibraltar", "Malta", 980),
    ("Gibraltar", "St Vincent", 1550),
    ("Gibraltar", "Horta", 980),
    ("Tangier", "Dakar", 1500),
    ("Tangier", "Toulon", 730),
    ("Toulon", "Malta", 610),
    ("Toulon", "Canea", 1050),
    ("Malta", "Canea", 530),
    ("Malta", "Suez", 940),
    ("Canea", "Suez", 500),
    ("Suez", "Aden", 1400),
    ("Suez", "Djibouti", 1390),
    ("Aden", "Djibouti", 130),
    ("Aden", "Muscat", 1200),
    ("Aden", "Bombay", 1650),
    ("Aden", "Colombo", 2100),
    ("Aden", "Zanzibar", 1770),
    ("Djibouti", "Diego Suarez", 1750),
    ("Djibouti", "Muscat", 1300),
    ("Muscat", "Kuwait", 750),
    ("Muscat", "Bombay", 850),
    ("Bombay", "Colombo", 900),
    ("Colombo", "Sabang", 920),
    ("Colombo", "Diego Suarez", 2300),
    ("Colombo", "Fremantle", 3120),
    ("Sabang", "Singapore", 600),
    ("Singapore", "Saigon", 650),
    ("Singapore", "Bangkok", 830),
    ("Singapore", "Batavia", 530),
    ("Singapore", "Hong Kong", 1440),
    ("Batavia", "Fremantle", 1750),
    ("Batavia", "Herbertshöhe", 2900),
    ("Saigon", "Bangkok", 640),
    ("Saigon", "Hong Kong", 930),
    ("Saigon", "Manila", 900),
    ("Hong Kong", "Manila", 640),
    ("Hong Kong", "Shanghai", 850),
    ("Manila", "Herbertshöhe", 2100),
    ("Shanghai", "Tsingtao", 400),
    ("Shanghai", "Nagasaki", 450),
    ("Shanghai", "Masampo", 500),
    ("Tsingtao", "Port Arthur", 270),
    ("Tsingtao", "Chemulpo", 330),
    ("Port Arthur", "Chemulpo", 290),
    ("Chemulpo", "Masampo", 400),
    ("Masampo", "Nagasaki", 170),
    ("Masampo", "Vladivostok", 540),
    ("Nagasaki", "Vladivostok", 660),
    ("Nagasaki", "Honolulu", 3750),
    ("Fremantle", "Sydney", 2400),
    ("Sydney", "Nouméa", 1060),
    ("Sydney", "Suva", 1730),
    ("Sydney", "Herbertshöhe", 1750),
    ("Herbertshöhe", "Vila", 1250),
    ("Herbertshöhe", "Apia", 2200),
    ("Nouméa", "Vila", 310),
    ("Vila", "Suva", 590),
    ("Suva", "Nukuʻalofa", 420),
    ("Suva", "Apia", 640),
    ("Nukuʻalofa", "Apia", 500),
    ("Apia", "Papeete", 1310),
    ("Apia", "Honolulu", 2260),
    ("Papeete", "Honolulu", 2380),
    ("Papeete", "Valparaíso", 4300),
    ("Honolulu", "Vancouver", 2400),
    ("Vancouver", "Valparaíso", 5900),
    ("Valparaíso", "Punta Arenas", 1430),
    ("Punta Arenas", "Stanley", 460),
    ("Stanley", "Montevideo", 1010),
    ("Montevideo", "Pernambuco", 2100),
    ("Montevideo", "Cape Town", 3650),
    ("Pernambuco", "St Vincent", 1650),
    ("Pernambuco", "Dakar", 1720),
    ("Pernambuco", "Port of Spain", 2050),
    ("St Vincent", "Dakar", 460),
    ("St Vincent", "Port of Spain", 2250),
    ("Dakar", "Monrovia", 740),
    ("Monrovia", "Duala", 1230),
    ("St Vincent", "Cape Town", 3900),
    ("Duala", "Cape Town", 2350),
    ("Cape Town", "Lourenço Marques", 1050),
    ("Lourenço Marques", "Diego Suarez", 1250),
    ("Lourenço Marques", "Zanzibar", 1500),
    ("Zanzibar", "Dar es Salaam", 45),
    ("Dar es Salaam", "Diego Suarez", 660),
    ("Halifax", "New York", 600),
    ("New York", "Horta", 2250),
    ("New York", "Brest", 3000),
    ("New York", "Samaná", 1420),
    ("New York", "Kingston", 1470),
    ("Kingston", "Samaná", 520),
    ("Kingston", "La Guaira", 740),
    ("Samaná", "Fort-de-France", 620),
    ("Fort-de-France", "La Guaira", 500),
    ("Fort-de-France", "Port of Spain", 260),
    ("Fort-de-France", "Horta", 2250),
    ("Port of Spain", "La Guaira", 330),
];

type LineRow = (
    &'static str,
    &'static str,
    u32,
    Medium,
    Option<Power>,
    u16,
    &'static str,
);
const C: Medium = Medium::Cable;
const L: Medium = Medium::Land;
const LINES: &[LineRow] = &[
    ("London", "Gibraltar", 1250, C, B, 0, "Eastern Telegraph"),
    ("Gibraltar", "Tangier", 40, C, B, 0, "Eastern Telegraph"),
    ("Gibraltar", "Malta", 1100, C, B, 0, "Eastern Telegraph"),
    ("Malta", "Suez", 950, C, B, 0, "Eastern Telegraph"),
    ("Suez", "Canea", 520, C, B, 0, "Eastern Telegraph"),
    ("Suez", "Aden", 1450, C, B, 0, "Eastern Telegraph"),
    ("Aden", "Bombay", 1850, C, B, 0, "Eastern Telegraph"),
    ("Bombay", "Colombo", 950, L, B, 0, "Indian Telegraphs"),
    (
        "Bombay",
        "Muscat",
        900,
        C,
        B,
        1901,
        "Indo-European Telegraph",
    ),
    ("Colombo", "Singapore", 1600, C, B, 0, "Eastern Extension"),
    ("Singapore", "Hong Kong", 1500, C, B, 0, "Eastern Extension"),
    ("Singapore", "Saigon", 650, C, B, 0, "Eastern Extension"),
    ("Singapore", "Batavia", 550, C, B, 0, "Eastern Extension"),
    ("Batavia", "Fremantle", 1800, C, B, 0, "Eastern Extension"),
    (
        "Fremantle",
        "Sydney",
        2400,
        L,
        B,
        0,
        "Australian Telegraphs",
    ),
    ("Hong Kong", "Shanghai", 900, C, B, 0, "Eastern Extension"),
    ("Hong Kong", "Manila", 650, C, B, 0, "Eastern Extension"),
    (
        "Aden",
        "Zanzibar",
        1900,
        C,
        B,
        0,
        "Eastern and South African",
    ),
    (
        "Zanzibar",
        "Lourenço Marques",
        1550,
        C,
        B,
        0,
        "Eastern and South African",
    ),
    (
        "Lourenço Marques",
        "Cape Town",
        1100,
        C,
        B,
        0,
        "Eastern and South African",
    ),
    (
        "Gibraltar",
        "St Vincent",
        1700,
        C,
        B,
        0,
        "Western Telegraph",
    ),
    (
        "St Vincent",
        "Pernambuco",
        1850,
        C,
        B,
        0,
        "Western Telegraph",
    ),
    (
        "Pernambuco",
        "Montevideo",
        2200,
        C,
        B,
        0,
        "Western Telegraph",
    ),
    (
        "Montevideo",
        "Valparaíso",
        900,
        L,
        None,
        0,
        "Transandine Telegraph",
    ),
    (
        "St Vincent",
        "Cape Town",
        4000,
        C,
        B,
        1900,
        "Eastern, by Ascension",
    ),
    ("St Vincent", "Duala", 2600, C, B, 0, "African Direct"),
    (
        "St Vincent",
        "Dakar",
        480,
        C,
        B,
        0,
        "West African Telegraph",
    ),
    ("London", "Halifax", 2600, C, B, 0, "Anglo-American"),
    ("Halifax", "New York", 650, C, B, 0, "Anglo-American"),
    ("Halifax", "Kingston", 1900, C, B, 0, "Direct West India"),
    (
        "Kingston",
        "Port of Spain",
        1050,
        C,
        B,
        0,
        "West India and Panama",
    ),
    ("Halifax", "Vancouver", 3300, L, B, 0, "Canadian Pacific"),
    ("Vancouver", "Suva", 5500, C, B, 1902, "Pacific Cable Board"),
    ("Suva", "Sydney", 1900, C, B, 1902, "Pacific Cable Board"),
    ("Paris", "Brest", 320, L, F, 0, "French Telegraphs"),
    ("Paris", "Toulon", 450, L, F, 0, "French Telegraphs"),
    ("Brest", "New York", 3250, C, F, 0, "Compagnie française"),
    ("New York", "Samaná", 1500, C, F, 0, "Compagnie française"),
    (
        "Samaná",
        "Fort-de-France",
        650,
        C,
        F,
        0,
        "Compagnie française",
    ),
    (
        "Fort-de-France",
        "La Guaira",
        520,
        C,
        F,
        0,
        "Compagnie française",
    ),
    ("Toulon", "Tangier", 800, C, F, 1901, "French State"),
    ("Brest", "Dakar", 2500, C, F, 1905, "French State"),
    ("Djibouti", "Aden", 140, C, F, 0, "French State"),
    ("Diego Suarez", "Zanzibar", 700, C, F, 0, "French State"),
    ("Sydney", "Nouméa", 1100, C, F, 0, "French State"),
    ("Saigon", "Bangkok", 500, L, F, 0, "Indochina Telegraphs"),
    (
        "Saigon",
        "Shanghai",
        1700,
        C,
        F,
        1902,
        "French State, by Amoy",
    ),
    ("Berlin", "Wilhelmshaven", 250, L, G, 0, "Reich Telegraphs"),
    (
        "Wilhelmshaven",
        "Horta",
        1900,
        C,
        G,
        1900,
        "Deutsch-Atlantische",
    ),
    ("Horta", "New York", 2300, C, G, 1900, "Deutsch-Atlantische"),
    ("Dar es Salaam", "Zanzibar", 50, C, G, 0, "Reich Telegraphs"),
    ("Tsingtao", "Shanghai", 420, C, G, 1900, "Reich Telegraphs"),
    (
        "Shanghai",
        "Herbertshöhe",
        3000,
        C,
        G,
        1905,
        "Deutsch-Niederländische, by Yap",
    ),
    ("London", "Horta", 1450, C, B, 0, "Europe and Azores"),
    ("London", "Paris", 200, L, None, 0, "Submarine Telegraph"),
    (
        "London",
        "Berlin",
        550,
        L,
        None,
        0,
        "by Emden and Lowestoft",
    ),
    ("Paris", "Berlin", 480, L, None, 0, "continental lines"),
    (
        "Berlin",
        "St Petersburg",
        720,
        L,
        None,
        0,
        "continental lines",
    ),
    (
        "London",
        "St Petersburg",
        1300,
        C,
        None,
        0,
        "Great Northern",
    ),
    (
        "St Petersburg",
        "Vladivostok",
        5200,
        L,
        R,
        0,
        "Siberian Telegraph",
    ),
    ("Vladivostok", "Nagasaki", 700, C, None, 0, "Great Northern"),
    ("Nagasaki", "Shanghai", 480, C, None, 0, "Great Northern"),
    ("Nagasaki", "Masampo", 180, C, None, 0, "Great Northern"),
    ("Masampo", "Chemulpo", 280, L, None, 0, "Korean Telegraphs"),
    (
        "Chemulpo",
        "Port Arthur",
        450,
        L,
        R,
        1901,
        "Manchurian lines",
    ),
    (
        "Vladivostok",
        "Port Arthur",
        700,
        L,
        R,
        0,
        "Manchurian lines",
    ),
    (
        "Berlin",
        "Bombay",
        5000,
        L,
        None,
        0,
        "Indo-European, by Teheran",
    ),
    ("New York", "Vancouver", 2900, L, None, 0, "Western Union"),
    (
        "Vancouver",
        "Honolulu",
        2500,
        C,
        None,
        1903,
        "Commercial Pacific",
    ),
    (
        "Honolulu",
        "Manila",
        4900,
        C,
        None,
        1903,
        "Commercial Pacific",
    ),
];

type SquadronRow = (&'static str, &'static str, Power, i32, &'static str);
const SQUADRONS: &[SquadronRow] = &[
    ("Channel Squadron", "Majestic", Power::Britain, 5, "London"),
    ("Mediterranean Fleet", "Renown", Power::Britain, 4, "Malta"),
    ("China Station", "Centurion", Power::Britain, 3, "Hong Kong"),
    (
        "East Indies Station",
        "Eclipse",
        Power::Britain,
        2,
        "Colombo",
    ),
    (
        "North America Station",
        "Crescent",
        Power::Britain,
        2,
        "Halifax",
    ),
    ("Northern Squadron", "Formidable", Power::France, 4, "Brest"),
    ("Toulon Squadron", "Brennus", Power::France, 4, "Toulon"),
    (
        "Far East Division",
        "D'Entrecasteaux",
        Power::France,
        3,
        "Saigon",
    ),
    (
        "Indian Ocean Division",
        "Catinat",
        Power::France,
        2,
        "Diego Suarez",
    ),
    (
        "Home Squadron",
        "Kaiser Friedrich III",
        Power::Germany,
        5,
        "Wilhelmshaven",
    ),
    (
        "East Asia Squadron",
        "Hertha",
        Power::Germany,
        4,
        "Tsingtao",
    ),
    (
        "African Cruisers",
        "Schwalbe",
        Power::Germany,
        2,
        "Dar es Salaam",
    ),
    ("Atlantic Cruisers", "Vineta", Power::Germany, 2, "Duala"),
    (
        "Baltic Fleet",
        "Petropavlovsk",
        Power::Russia,
        4,
        "St Petersburg",
    ),
    (
        "Pacific Squadron",
        "Rossia",
        Power::Russia,
        4,
        "Port Arthur",
    ),
    (
        "Mediterranean Division",
        "Imperator Nikolai I",
        Power::Russia,
        3,
        "Canea",
    ),
    (
        "Vladivostok Cruisers",
        "Rurik",
        Power::Russia,
        2,
        "Vladivostok",
    ),
];

type QuarrelRow = (
    &'static str,
    &'static str,
    &'static str,
    i32,
    [i32; 4],
    (u16, u16),
    &'static str,
);
const QUARRELS: &[QuarrelRow] = &[
    (
        "Muscat",
        "The lease at Bandar Jissah",
        "Sultan Faisal bin Turki",
        1,
        [3, 3, 1, 2],
        (1899, 1903),
        "In 1898 Sultan Faisal promised France a coaling station near Muscat. In February 1899 a British squadron threatened to shell his palace until he took the promise back.",
    ),
    (
        "Apia",
        "Two kings in Samoa",
        "Mataʻafa Iosefo and his council",
        2,
        [2, 1, 3, 1],
        (1899, 1901),
        "Samoans chose Mataʻafa. Foreign consuls chose another, and in March 1899 foreign warships shelled Samoan villages to make the point.",
    ),
    (
        "Masampo",
        "The anchorage at Masampo",
        "the Korean court",
        1,
        [2, 1, 1, 3],
        (1899, 1904),
        "Russia tried to buy the shore of Korea's best harbour in 1899 and 1900. The Korean court sold as little as it could, as slowly as it could.",
    ),
    (
        "Kuwait",
        "The end of the Baghdad railway",
        "Sheikh Mubarak",
        2,
        [3, 1, 3, 3],
        (1899, 1907),
        "Everyone wanted the railway to end at Kuwait. Sheikh Mubarak wanted Kuwait to stay his, and signed with whoever would keep the others away.",
    ),
    (
        "Tangier",
        "Who polices Morocco",
        "the Sultan's government at Fez",
        2,
        [2, 3, 3, 2],
        (1901, 1907),
        "In 1905 the Kaiser landed at Tangier to say Morocco was independent. He meant independent of France. Nobody had asked Morocco.",
    ),
    (
        "La Guaira",
        "Venezuela's debts",
        "President Castro's government",
        2,
        [3, 2, 3, 1],
        (1901, 1906),
        "In December 1902 British and German ships seized Venezuela's gunboats and blockaded its ports to collect debts for foreign bondholders.",
    ),
    (
        "Chemulpo",
        "The road to Seoul",
        "the Korean court",
        2,
        [2, 1, 1, 3],
        (1901, 1907),
        "Chemulpo is the port of Seoul. Korea declared itself neutral in January 1904; foreign troops landed there within three weeks.",
    ),
    (
        "Bangkok",
        "The Mekong frontier",
        "King Chulalongkorn's ministers",
        3,
        [2, 3, 2, 2],
        (1899, 1907),
        "French gunboats had forced the river to Bangkok in 1893. King Chulalongkorn spent the years after playing the powers against each other, and kept Siam.",
    ),
    (
        "Vila",
        "Land titles in the New Hebrides",
        "the chiefs of Efate",
        1,
        [2, 3, 2, 1],
        (1901, 1907),
        "Settlers sold each other land the people of Efate had never sold. In 1906 Britain and France agreed to rule the islands together.",
    ),
    (
        "Nukuʻalofa",
        "The Tongan treaty",
        "King George Tupou II",
        2,
        [3, 1, 3, 1],
        (1899, 1905),
        "Tonga had a constitution, a parliament and a king who read treaties before signing them. In May 1900 he signed one, under a cruiser's guns.",
    ),
    (
        "Lourenço Marques",
        "The harbour on Delagoa Bay",
        "the port and the Ronga chiefs",
        2,
        [3, 2, 3, 1],
        (1899, 1905),
        "In 1898 Britain and Germany secretly agreed how to divide Portugal's colonies if Lisbon went bankrupt. Portugal had taken the bay from the Ronga by force only four years earlier.",
    ),
    (
        "Canea",
        "Crete and the High Commissioner",
        "the Cretan Assembly",
        2,
        [2, 2, 2, 3],
        (1899, 1907),
        "Britain, France, Russia and Italy policed Crete from 1897. The Cretans wanted union with Greece and voted for it, again and again, until they had it.",
    ),
    (
        "Monrovia",
        "The Liberian loan",
        "the Liberian legislature",
        2,
        [2, 3, 2, 1],
        (1902, 1907),
        "Liberia's creditors offered help with its customs houses. Its neighbours, both colonies, kept finding that the border had been drawn too generously.",
    ),
    (
        "Samaná",
        "A bay for sale",
        "the Dominican government",
        2,
        [1, 3, 3, 1],
        (1900, 1907),
        "Samaná Bay was offered to, or wanted by, half the navies of the world. Dominicans had once fought a war partly over who might sell it.",
    ),
    (
        "Horta",
        "The cable house at Horta",
        "the people of Faial",
        1,
        [3, 2, 3, 1],
        (1900, 1907),
        "The world's cables met on Faial in the Azores. The rival companies worked side by side in one small town, and kept their doors locked.",
    ),
    (
        "Shanghai",
        "The Yangtze railways",
        "the Shanghai merchants' guilds",
        3,
        [3, 2, 2, 3],
        (1900, 1907),
        "Foreign banks held the railway concessions. Merchants and students in the treaty ports organised to buy them back, and often did.",
    ),
    (
        "Punta Arenas",
        "Coal in the Strait",
        "the Chilean governor",
        2,
        [2, 2, 3, 1],
        (1901, 1907),
        "Every steamer that would not round the Horn coaled at Punta Arenas. The Selkʼnam and Kawésqar, whose coasts these were, were being driven off them.",
    ),
    (
        "Sabang",
        "The coaling island",
        "the Acehnese and the port company",
        2,
        [2, 2, 3, 2],
        (1899, 1907),
        "The Dutch opened Sabang as a coaling port in the middle of their long war to conquer Aceh. Acehnese fighters were still on the mainland opposite.",
    ),
];

fn build() -> Atlas {
    let sites: Vec<Site> = SITES
        .iter()
        .map(|&(name, lat, lon, kind, owner)| Site {
            name,
            lat,
            lon,
            kind,
            owner,
        })
        .collect();
    let mut unknown = Vec::new();
    let mut at = |name: &'static str| match sites.iter().position(|s| s.name == name) {
        Some(i) => Place(i as u8),
        None => {
            unknown.push(name);
            Place::default()
        }
    };
    let seas = SEAS
        .iter()
        .map(|&(a, b, nm)| Sea {
            a: at(a),
            b: at(b),
            nm,
        })
        .collect();
    let lines = LINES
        .iter()
        .map(|&(a, b, nm, medium, owner, year, company)| Line {
            a: at(a),
            b: at(b),
            nm,
            medium,
            owner,
            year,
            company,
        })
        .collect();
    let squadrons = SQUADRONS
        .iter()
        .map(|&(name, flag, owner, strength, base)| Squadron {
            name,
            flag,
            owner,
            strength,
            base: at(base),
        })
        .collect();
    let quarrels = QUARRELS
        .iter()
        .map(
            |&(place, title, locals, local_strength, interest, years, story)| Quarrel {
                place: at(place),
                title,
                locals,
                local_strength,
                interest: By(interest),
                years,
                story,
            },
        )
        .collect();
    Atlas {
        sites,
        seas,
        lines,
        squadrons,
        quarrels,
        unknown,
    }
}

/// The one atlas, built when first asked for.
pub fn atlas() -> &'static Atlas {
    static ATLAS: OnceLock<Atlas> = OnceLock::new();
    ATLAS.get_or_init(build)
}
