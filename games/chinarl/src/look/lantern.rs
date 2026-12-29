//! 夜行, Lantern Road. Earth, water and leaf in their own colours: each ground's character sinks
//! into it, and what moves or shines comes forward. Night belongs to the lamps.

use super::{Look, Words};
use crate::glyphs::Face;
use crate::lexicon::{Ground, Thing, Who};

pub static LOOK: Look = Look {
    key: "lantern",
    zh: "夜行",
    en: "Lantern Road",
    map: Face::Serif,
    swell: 1.0,
    text: Face::Serif,
    snap: 1.0,
    vary: 0.3,
    sky: [[1.05, 1.0, 0.92], [0.62, 0.42, 0.4], [0.085, 0.12, 0.24]],
    lamp: [2.3, 1.25, 0.48],
    rain: 0x9fc0d8,
    words: Words {
        paper: 0x14110e,
        ink: 0xe9dfcb,
        faint: 0x9a8d78,
        foe: 0xff6a4a,
        friend: 0x8fd0b8,
        gear: 0xf0c060,
        body: 0xe8a08a,
        deed: 0xf4d9a0,
        place: 0x9ccf7e,
        life: 0xe0483a,
    },
    ground,
    thing,
    who,
    wgsl: include_str!("lantern.wgsl"),
};

fn ground(g: Ground) -> (u32, u32) {
    match g {
        Ground::Grass => (0x2f4a24, 0x4c6e38),
        Ground::Sand => (0xb39662, 0xcdb380),
        Ground::Shallow => (0x4f8a8c, 0x7db4b0),
        Ground::Water => (0x1d4c66, 0x3b7c98),
        Ground::Road => (0x6e5a42, 0x8a7456),
        Ground::Soil => (0x54402c, 0x705840),
        Ground::Paddy => (0x3c5a48, 0x5a7f62),
        Ground::Floor => (0x4a3626, 0x664c36),
        Ground::Rock => (0x55544e, 0x74726a),
        Ground::Mountain => (0x43474c, 0x6b7076),
        Ground::Snow => (0xa9b6c0, 0xcfd9e0),
        Ground::Bridge => (0x6a4226, 0x906040),
        Ground::Moss => (0x29422c, 0x426440),
        Ground::Wall => (0x6a625a, 0x968c80),
        Ground::Roof => (0x283238, 0x46565e),
    }
}

fn thing(t: Thing) -> u32 {
    match t {
        Thing::Pine => 0x6fa860,
        Thing::Bamboo => 0x9cc85a,
        Thing::Willow => 0x9cc070,
        Thing::Peach => 0xe58fa0,
        Thing::Flower => 0xf0b8c0,
        Thing::Boulder => 0x9a978c,
        Thing::Lantern => 0xffc860,
        Thing::Fire => 0xff8a30,
        Thing::Door => 0xc08850,
        Thing::Table => 0xa87848,
        Thing::Bed => 0xb0604c,
        Thing::Wine => 0xd8b070,
        Thing::Rice => 0xd8c860,
        Thing::Well => 0x9aa0a0,
        Thing::Mushroom => 0xd88a60,
        Thing::Buddha => 0xf0cc70,
        Thing::Reed => 0xa8b070,
        Thing::Lotus => 0xf0a0c0,
        Thing::Incense => 0xd0a080,
    }
}

fn who(w: Who) -> (u32, u32) {
    match w {
        Who::Me => (0xfff6e0, 0x120c08),
        Who::Tiger => (0xffa030, 0x1a0c04),
        Who::Merchant => (0xd8c0f0, 0x120c14),
        Who::Child => (0xffd0a0, 0x140c08),
        Who::Dog => (0xe0b080, 0x140c08),
        Who::Hen => (0xf0e0c0, 0x140c08),
        Who::Fish => (0xb0e0f0, 0x0c2030),
        Who::Monk => (0xf0b060, 0x140c08),
        Who::Crane => (0xffffff, 0x101418),
        Who::Ghost => (0xb8f0e8, 0x081418),
        Who::Ox => (0xb0a8a0, 0x100c0a),
        Who::Dragon => (0xffd860, 0x2a1004),
    }
}
