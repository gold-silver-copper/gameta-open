//! 像素, Cartridge. A twelve pixel bitmap face at three times its size, few colours, light in
//! hard dithered steps: the roguelike a handheld never had.

use super::{Look, Words};
use crate::glyphs::Face;
use crate::lexicon::{Ground, Thing, Who};

pub static LOOK: Look = Look {
    key: "pixel",
    zh: "像素",
    en: "Cartridge",
    map: Face::Pixel,
    swell: 1.0,
    text: Face::Pixel,
    snap: 12.0,
    vary: 0.0,
    sky: [[1.0, 1.0, 1.0], [0.72, 0.48, 0.56], [0.16, 0.18, 0.4]],
    lamp: [1.7, 1.0, 0.42],
    rain: 0x73c8f0,
    words: Words {
        paper: 0x1a1c2c,
        ink: 0xf4f4f4,
        faint: 0x94b0c2,
        foe: 0xff5d6c,
        friend: 0x73eff7,
        gear: 0xffcd75,
        body: 0xef9d8f,
        deed: 0xffcd75,
        place: 0xa7f070,
        life: 0xff5d6c,
    },
    ground,
    thing,
    who,
    wgsl: include_str!("pixel.wgsl"),
};

fn ground(g: Ground) -> (u32, u32) {
    match g {
        Ground::Grass => (0x2a6a4a, 0x3f8a58),
        Ground::Sand => (0xd8a868, 0xecc88a),
        Ground::Shallow => (0x3f94c0, 0x68b8d8),
        Ground::Water => (0x2f5ab0, 0x4a80d0),
        Ground::Road => (0x8a6a5a, 0xa88470),
        Ground::Soil => (0x6a4a44, 0x866058),
        Ground::Paddy => (0x3a7a68, 0x58a080),
        Ground::Floor => (0x5c4048, 0x785660),
        Ground::Rock => (0x566c86, 0x7488a2),
        Ground::Mountain => (0x3c4c6c, 0x5e7494),
        Ground::Snow => (0xc8d8e4, 0xecf4f8),
        Ground::Bridge => (0x8c5038, 0xb07050),
        Ground::Moss => (0x225a48, 0x327a56),
        Ground::Wall => (0x94707a, 0xb8949a),
        Ground::Roof => (0x333c57, 0x505c7c),
    }
}

fn thing(t: Thing) -> u32 {
    match t {
        Thing::Pine => 0x5fd068,
        Thing::Bamboo => 0xa7f070,
        Thing::Willow => 0xc0e060,
        Thing::Peach => 0xff9ab0,
        Thing::Flower => 0xffc0d0,
        Thing::Boulder => 0xa8bccc,
        Thing::Lantern => 0xffe070,
        Thing::Fire => 0xff8840,
        Thing::Door => 0xf0a060,
        Thing::Table => 0xc88858,
        Thing::Bed => 0xe07070,
        Thing::Wine => 0xffcd75,
        Thing::Rice => 0xf0e060,
        Thing::Well => 0x94b0c2,
        Thing::Mushroom => 0xff8a68,
        Thing::Buddha => 0xffe070,
        Thing::Reed => 0xb8d070,
        Thing::Lotus => 0xffa0d8,
        Thing::Incense => 0xf0b080,
    }
}

fn who(w: Who) -> (u32, u32) {
    match w {
        Who::Me => (0xffffff, 0x1a1c2c),
        Who::Tiger => (0xffa030, 0x1a1c2c),
        Who::Merchant => (0xd8a0ff, 0x1a1c2c),
        Who::Child => (0xffd0a0, 0x1a1c2c),
        Who::Dog => (0xf0b070, 0x1a1c2c),
        Who::Hen => (0xffffff, 0x1a1c2c),
        Who::Fish => (0x73eff7, 0x1a1c2c),
        Who::Monk => (0xffcd75, 0x1a1c2c),
        Who::Crane => (0xffffff, 0x1a1c2c),
        Who::Ghost => (0xa0ffe8, 0x1a1c2c),
        Who::Ox => (0xc0c8d8, 0x1a1c2c),
        Who::Dragon => (0xffe070, 0xb13e53),
    }
}
