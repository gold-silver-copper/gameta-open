//! 皮影, Shadow Puppets. Dyed hide held against a lamp behind a cloth: the light is on the far
//! side of everything, warm at the middle and gone at the edges.

use super::{Look, Words};
use crate::glyphs::Face;
use crate::lexicon::{Ground, Thing, Who};

pub static LOOK: Look = Look {
    key: "shadow",
    zh: "皮影",
    en: "Shadow Puppets",
    map: Face::Poster,
    swell: 0.98,
    text: Face::Carved,
    snap: 1.0,
    vary: 0.16,
    sky: [[1.0, 0.86, 0.62], [0.88, 0.52, 0.3], [0.4, 0.25, 0.22]],
    lamp: [1.1, 0.62, 0.24],
    rain: 0x5a2c10,
    words: Words {
        paper: 0x1c0c06,
        ink: 0xf4cc88,
        faint: 0xa06c3c,
        foe: 0xff5a30,
        friend: 0x8cc878,
        gear: 0xffb848,
        body: 0xe88860,
        deed: 0xffe0a0,
        place: 0xa8c870,
        life: 0xf04424,
    },
    ground,
    thing,
    who,
    wgsl: include_str!("shadow.wgsl"),
};

fn ground(g: Ground) -> (u32, u32) {
    match g {
        Ground::Grass => (0xb8a050, 0x968038),
        Ground::Sand => (0xf0c880, 0xd4a860),
        Ground::Shallow => (0x9cb088, 0x7c9470),
        Ground::Water => (0x6c9488, 0x507a70),
        Ground::Road => (0xe4b468, 0xc49450),
        Ground::Soil => (0xc48c4c, 0xa47038),
        Ground::Paddy => (0xa8a854, 0x888a3c),
        Ground::Floor => (0xd89c58, 0xb88040),
        Ground::Rock => (0xa88458, 0x8a683e),
        Ground::Mountain => (0x7a5a48, 0x5a3e30),
        Ground::Snow => (0xf4dcb0, 0xd0b080),
        Ground::Bridge => (0xb06838, 0x8e4c24),
        Ground::Moss => (0x8c8c40, 0x70702c),
        Ground::Wall => (0x6a3420, 0x8c5030),
        Ground::Roof => (0x4a2418, 0x6c3c26),
    }
}

fn thing(t: Thing) -> u32 {
    match t {
        Thing::Pine => 0x24401c,
        Thing::Bamboo => 0x2c5420,
        Thing::Willow => 0x3c5c20,
        Thing::Peach => 0x9c2430,
        Thing::Flower => 0xb83840,
        Thing::Boulder => 0x3c2a20,
        Thing::Lantern => 0xc84810,
        Thing::Fire => 0xd82c08,
        Thing::Door => 0x4c1c10,
        Thing::Table => 0x4a2414,
        Thing::Bed => 0x6c1c1c,
        Thing::Wine => 0x6c2410,
        Thing::Rice => 0x6a5410,
        Thing::Well => 0x2c3430,
        Thing::Mushroom => 0x7c2c18,
        Thing::Buddha => 0x8c4c08,
        Thing::Reed => 0x4c5820,
        Thing::Lotus => 0xa02c50,
        Thing::Incense => 0x6c3018,
    }
}

fn who(w: Who) -> (u32, u32) {
    match w {
        Who::Me => (0x140604, 0xffe8b0),
        Who::Tiger => (0x8c1004, 0xffe0a0),
        Who::Merchant => (0x34184c, 0xffe8b0),
        Who::Child => (0x601c0c, 0xffe8b0),
        Who::Dog => (0x38200c, 0xffe8b0),
        Who::Hen => (0x5c3408, 0xffe8b0),
        Who::Fish => (0x0c3838, 0xc4d4a0),
        Who::Monk => (0x4c2404, 0xffe8b0),
        Who::Crane => (0x182028, 0xfff4d0),
        Who::Ghost => (0x0c4c44, 0xf0f0c0),
        Who::Ox => (0x1c1008, 0xf4d8a0),
        Who::Dragon => (0x480c04, 0xffd070),
    }
}
