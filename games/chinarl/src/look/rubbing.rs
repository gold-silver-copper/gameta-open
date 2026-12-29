//! 拓片, Stone Rubbing. A stele pressed into wet paper and dabbed with ink: characters are the
//! paper left white, ruled in a grid, worn at the edges; one red seal.

use super::{Look, Words};
use crate::glyphs::Face;
use crate::lexicon::{Ground, Thing, Who};

pub static LOOK: Look = Look {
    key: "rubbing",
    zh: "拓片",
    en: "Stone Rubbing",
    map: Face::Black,
    swell: 0.92,
    text: Face::Serif,
    snap: 1.0,
    vary: 0.25,
    sky: [[1.0, 1.0, 1.0], [0.84, 0.76, 0.7], [0.4, 0.42, 0.5]],
    lamp: [1.3, 0.78, 0.42],
    rain: 0xc8c4b8,
    words: Words {
        paper: 0x11100f,
        ink: 0xe8e0d0,
        faint: 0x8a8276,
        foe: 0xe04a30,
        friend: 0xb8c8c0,
        gear: 0xd8b880,
        body: 0xd89888,
        deed: 0xf4ecd8,
        place: 0xb0bca0,
        life: 0xd03a24,
    },
    ground,
    thing,
    who,
    wgsl: include_str!("rubbing.wgsl"),
};

fn ground(g: Ground) -> (u32, u32) {
    match g {
        Ground::Grass => (0x1c1b19, 0x3c3a36),
        Ground::Sand => (0x3a3631, 0x5c574f),
        Ground::Shallow => (0x1a1e20, 0x3e4648),
        Ground::Water => (0x0e1113, 0x2c3438),
        Ground::Road => (0x34302b, 0x524c44),
        Ground::Soil => (0x262320, 0x443f39),
        Ground::Paddy => (0x1e201c, 0x42463c),
        Ground::Floor => (0x2c2824, 0x4a443d),
        Ground::Rock => (0x282624, 0x504c48),
        Ground::Mountain => (0x161514, 0x4a4744),
        Ground::Snow => (0x5a564f, 0x8a857a),
        Ground::Bridge => (0x38302a, 0x5c5046),
        Ground::Moss => (0x181a17, 0x363a32),
        Ground::Wall => (0x4a453e, 0x7a7368),
        Ground::Roof => (0x100f0e, 0x35322e),
    }
}

fn thing(t: Thing) -> u32 {
    match t {
        Thing::Pine => 0xb4b0a4,
        Thing::Bamboo => 0xc4c4b4,
        Thing::Willow => 0xb0b0a0,
        Thing::Peach => 0xd0b8b0,
        Thing::Flower => 0xdcc8c0,
        Thing::Boulder => 0x98948a,
        Thing::Lantern => 0xf0a850,
        Thing::Fire => 0xf07838,
        Thing::Door => 0xd0c0a8,
        Thing::Table => 0xb8a890,
        Thing::Bed => 0xb49c90,
        Thing::Wine => 0xd0b490,
        Thing::Rice => 0xc4bc98,
        Thing::Well => 0xa8aca8,
        Thing::Mushroom => 0xc8a898,
        Thing::Buddha => 0xf0dcb0,
        Thing::Reed => 0xa8a894,
        Thing::Lotus => 0xdcc0c4,
        Thing::Incense => 0xc8ac98,
    }
}

fn who(w: Who) -> (u32, u32) {
    match w {
        Who::Me => (0xfffaf0, 0x080706),
        Who::Tiger => (0xf04828, 0x0a0504),
        Who::Merchant => (0xd4dce0, 0x080706),
        Who::Child => (0xe8d4c0, 0x080706),
        Who::Dog => (0xd4c4b0, 0x080706),
        Who::Hen => (0xe8e0cc, 0x080706),
        Who::Fish => (0xb8ccd4, 0x080a0c),
        Who::Monk => (0xe4c898, 0x080706),
        Who::Crane => (0xffffff, 0x080706),
        Who::Ghost => (0xb0d4cc, 0x060a0a),
        Who::Ox => (0xc0b8ac, 0x080706),
        Who::Dragon => (0xfff0c8, 0x080404),
    }
}
