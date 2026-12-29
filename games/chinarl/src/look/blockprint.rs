//! 年画, New Year Woodblock. A kitchen god print: flat festival colours inside a black key line, each
//! block a little out of register, the paper showing where ink missed.

use super::{Look, Words};
use crate::glyphs::Face;
use crate::lexicon::{Ground, Thing, Who};

pub static LOOK: Look = Look {
    key: "blockprint",
    zh: "年画",
    en: "New Year Woodblock",
    map: Face::Poster,
    swell: 0.98,
    text: Face::Poster,
    snap: 1.0,
    vary: 0.06,
    sky: [[1.0, 1.0, 1.0], [0.95, 0.7, 0.62], [0.32, 0.32, 0.62]],
    lamp: [1.3, 0.9, 0.35],
    rain: 0x2468b0,
    words: Words {
        paper: 0xf4e4c0,
        ink: 0x1c1412,
        faint: 0x80604a,
        foe: 0xd01c1c,
        friend: 0x186848,
        gear: 0xb05800,
        body: 0xa82848,
        deed: 0x1c1412,
        place: 0x1c5aa0,
        life: 0xd01c1c,
    },
    ground,
    thing,
    who,
    wgsl: include_str!("blockprint.wgsl"),
};

fn ground(g: Ground) -> (u32, u32) {
    match g {
        Ground::Grass => (0x9cc070, 0x80a858),
        Ground::Sand => (0xf4d488, 0xe0ba68),
        Ground::Shallow => (0x98cce0, 0x78b0cc),
        Ground::Water => (0x5aa4d4, 0x4088bc),
        Ground::Road => (0xf0dcb4, 0xd8bc8c),
        Ground::Soil => (0xdcb078, 0xc09458),
        Ground::Paddy => (0xb4d088, 0x94b468),
        Ground::Floor => (0xf0c49c, 0xd8a47c),
        Ground::Rock => (0xb8b4b0, 0x9a9490),
        Ground::Mountain => (0x5c94b0, 0x40789a),
        Ground::Snow => (0xfcf8ec, 0xd4dce0),
        Ground::Bridge => (0xe08850, 0xc46c38),
        Ground::Moss => (0x84b478, 0x6a9a60),
        Ground::Wall => (0xe45848, 0xc03c30),
        Ground::Roof => (0x3c6c88, 0x5a8caa),
    }
}

fn thing(t: Thing) -> u32 {
    match t {
        Thing::Pine => 0x187840,
        Thing::Bamboo => 0x2c9c40,
        Thing::Willow => 0x58a828,
        Thing::Peach => 0xf06090,
        Thing::Flower => 0xf88098,
        Thing::Boulder => 0x707880,
        Thing::Lantern => 0xffc020,
        Thing::Fire => 0xf84818,
        Thing::Door => 0xb04018,
        Thing::Table => 0xb06028,
        Thing::Bed => 0xd83c50,
        Thing::Wine => 0xc83020,
        Thing::Rice => 0xe8b010,
        Thing::Well => 0x4878a0,
        Thing::Mushroom => 0xe06030,
        Thing::Buddha => 0xf8b818,
        Thing::Reed => 0x78a030,
        Thing::Lotus => 0xf870a8,
        Thing::Incense => 0xd07838,
    }
}

fn who(w: Who) -> (u32, u32) {
    match w {
        Who::Me => (0x1a1010, 0xfffaf0),
        Who::Tiger => (0xb81010, 0xffd840),
        Who::Merchant => (0x58207c, 0xfff0d8),
        Who::Child => (0xa02820, 0xfff0d8),
        Who::Dog => (0x5c3414, 0xfff0d8),
        Who::Hen => (0x7c4408, 0xfffaf0),
        Who::Fish => (0xa82810, 0xc8ecf8),
        Who::Monk => (0x7c3c08, 0xffe8b0),
        Who::Crane => (0x182840, 0xffffff),
        Who::Ghost => (0x145c58, 0xe8fff4),
        Who::Ox => (0x2c2420, 0xf4e4d0),
        Who::Dragon => (0xc01410, 0xffd428),
    }
}
