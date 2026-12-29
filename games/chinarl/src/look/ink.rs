//! 水墨, Ink Wash. Ink on raw paper: washes pool and dry at their edges, brush characters
//! bleed into the fibres, and the only colour is the cinnabar of danger.

use super::{Look, Words};
use crate::glyphs::Face;
use crate::lexicon::{Ground, Thing, Who};

pub static LOOK: Look = Look {
    key: "ink",
    zh: "水墨",
    en: "Ink Wash",
    map: Face::Brush,
    swell: 1.12,
    text: Face::Kai,
    snap: 1.0,
    vary: 0.1,
    sky: [[1.0, 1.0, 1.0], [0.8, 0.72, 0.66], [0.26, 0.28, 0.35]],
    lamp: [1.0, 0.62, 0.3],
    rain: 0x3c4248,
    words: Words {
        paper: 0xebe2cf,
        ink: 0x23201d,
        faint: 0x7d7466,
        foe: 0xb02a1c,
        friend: 0x40586a,
        gear: 0x6a4a2a,
        body: 0x5c3a34,
        deed: 0x23201d,
        place: 0x3f5f50,
        life: 0xb02a1c,
    },
    ground,
    thing,
    who,
    wgsl: include_str!("ink.wgsl"),
};

fn ground(g: Ground) -> (u32, u32) {
    match g {
        Ground::Grass => (0xd9d2bd, 0xaca48e),
        Ground::Sand => (0xeae0c8, 0xcfc3a6),
        Ground::Shallow => (0xc4c8c2, 0x98a09c),
        Ground::Water => (0x9ea8a8, 0x74807f),
        Ground::Road => (0xe2d8c0, 0xb8ac92),
        Ground::Soil => (0xcfc4ac, 0xa3977f),
        Ground::Paddy => (0xc9ccbc, 0x98a08c),
        Ground::Floor => (0xe4dac4, 0xc2b69c),
        Ground::Rock => (0xb8b2a4, 0x8a8478),
        Ground::Mountain => (0x8c8a84, 0x605e5a),
        Ground::Snow => (0xf2eee2, 0xc8c6bc),
        Ground::Bridge => (0xbcae94, 0x8a7c66),
        Ground::Moss => (0xc4c2ac, 0x949278),
        Ground::Wall => (0x6e6860, 0x4a4540),
        Ground::Roof => (0x5a5854, 0x82807a),
    }
}

fn thing(t: Thing) -> u32 {
    match t {
        Thing::Pine => 0x22241f,
        Thing::Bamboo => 0x2c3a2c,
        Thing::Willow => 0x39402f,
        Thing::Peach => 0x7a3a36,
        Thing::Flower => 0xa85a50,
        Thing::Boulder => 0x3a3834,
        Thing::Lantern => 0xb4481c,
        Thing::Fire => 0xb82a12,
        Thing::Door => 0x3a2c20,
        Thing::Table => 0x4a3a2a,
        Thing::Bed => 0x4a3430,
        Thing::Wine => 0x6a3c20,
        Thing::Rice => 0x5a5830,
        Thing::Well => 0x34383a,
        Thing::Mushroom => 0x6a3c2c,
        Thing::Buddha => 0x8a5a1c,
        Thing::Reed => 0x4c5038,
        Thing::Lotus => 0x9c4a50,
        Thing::Incense => 0x6a5040,
    }
}

fn who(w: Who) -> (u32, u32) {
    match w {
        Who::Me => (0x0c0a09, 0xf4ecda),
        Who::Tiger => (0xb01c10, 0xf4ecda),
        Who::Merchant => (0x2c3c50, 0xf0e8d6),
        Who::Child => (0x50342c, 0xf0e8d6),
        Who::Dog => (0x3c3028, 0xf0e8d6),
        Who::Hen => (0x5a4a38, 0xf0e8d6),
        Who::Fish => (0x2a3c48, 0xd4d8d2),
        Who::Monk => (0x3a2a18, 0xf0e8d6),
        Who::Crane => (0x1c2428, 0xfaf6ea),
        Who::Ghost => (0x3a5a58, 0xe8ece4),
        Who::Ox => (0x201c1a, 0xe8e0cc),
        Who::Dragon => (0x080808, 0xe8dfca),
    }
}
