//! 青花, Blue & White. Cobalt under a clear glaze: strokes darken where the pigment pools, the
//! white has a blue shadow and a web of crackle, danger is copper red.

use super::{Look, Words};
use crate::glyphs::Face;
use crate::lexicon::{Ground, Thing, Who};

pub static LOOK: Look = Look {
    key: "porcelain",
    zh: "青花",
    en: "Blue & White",
    map: Face::Carved,
    swell: 1.05,
    text: Face::Kai,
    snap: 1.0,
    vary: 0.07,
    sky: [[1.0, 1.0, 1.0], [0.86, 0.8, 0.84], [0.36, 0.45, 0.7]],
    lamp: [1.05, 0.8, 0.52],
    rain: 0x5078b8,
    words: Words {
        paper: 0xeef3f6,
        ink: 0x16306e,
        faint: 0x6a84b0,
        foe: 0xb02c28,
        friend: 0x2c68a8,
        gear: 0x1c4a9c,
        body: 0x8a3a48,
        deed: 0x16306e,
        place: 0x2a7090,
        life: 0xb02c28,
    },
    ground,
    thing,
    who,
    wgsl: include_str!("porcelain.wgsl"),
};

fn ground(g: Ground) -> (u32, u32) {
    match g {
        Ground::Grass => (0xdfe9ef, 0xa9c0da),
        Ground::Sand => (0xf0f3f2, 0xccd8e2),
        Ground::Shallow => (0xc6d9ea, 0x8fb0d4),
        Ground::Water => (0x9dbbdd, 0x6a92c6),
        Ground::Road => (0xf3f5f4, 0xc2d0de),
        Ground::Soil => (0xe2e8ea, 0xb2c2d2),
        Ground::Paddy => (0xd2e2ea, 0x98b6d2),
        Ground::Floor => (0xf2f5f6, 0xcbd7e2),
        Ground::Rock => (0xcfdae4, 0x94aac4),
        Ground::Mountain => (0x7f9fcc, 0x4a70ac),
        Ground::Snow => (0xf8fbfc, 0xc6d6e6),
        Ground::Bridge => (0xd8e2ea, 0x9ab0cc),
        Ground::Moss => (0xd2e0ea, 0x9cb6d2),
        Ground::Wall => (0x5c80b8, 0x90aed4),
        Ground::Roof => (0x3a5ea0, 0x6e90c4),
    }
}

fn thing(t: Thing) -> u32 {
    match t {
        Thing::Pine => 0x143a80,
        Thing::Bamboo => 0x1c4e98,
        Thing::Willow => 0x2c60a4,
        Thing::Peach => 0x3c5cac,
        Thing::Flower => 0x4a74bc,
        Thing::Boulder => 0x28508c,
        Thing::Lantern => 0xb8602c,
        Thing::Fire => 0xc03c20,
        Thing::Door => 0x143474,
        Thing::Table => 0x28508c,
        Thing::Bed => 0x2c5494,
        Thing::Wine => 0x1c4484,
        Thing::Rice => 0x3a68a4,
        Thing::Well => 0x20488c,
        Thing::Mushroom => 0x3c60a0,
        Thing::Buddha => 0x102c70,
        Thing::Reed => 0x4474a8,
        Thing::Lotus => 0x5078c0,
        Thing::Incense => 0x4068a0,
    }
}

fn who(w: Who) -> (u32, u32) {
    match w {
        Who::Me => (0x081c58, 0xfcfefe),
        Who::Tiger => (0xa81c1c, 0xfcfefe),
        Who::Merchant => (0x143c8c, 0xfcfefe),
        Who::Child => (0x2850a0, 0xfcfefe),
        Who::Dog => (0x1c4484, 0xfcfefe),
        Who::Hen => (0x2c589c, 0xfcfefe),
        Who::Fish => (0x0c2c74, 0xd4e4f2),
        Who::Monk => (0x143880, 0xfcfefe),
        Who::Crane => (0x103078, 0xffffff),
        Who::Ghost => (0x2c6c94, 0xf4fafc),
        Who::Ox => (0x102c68, 0xfcfefe),
        Who::Dragon => (0x0a2468, 0xf4f9fc),
    }
}
