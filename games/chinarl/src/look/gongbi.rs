//! 青绿, Blue-Green Scroll. The mineral landscape of a Song court scroll: azurite peaks and malachite
//! slopes on aged silk, every edge drawn again in gold.

use super::{Look, Words};
use crate::glyphs::Face;
use crate::lexicon::{Ground, Thing, Who};

pub static LOOK: Look = Look {
    key: "gongbi",
    zh: "青绿",
    en: "Blue-Green Scroll",
    map: Face::Kai,
    swell: 1.0,
    text: Face::Kai,
    snap: 1.0,
    vary: 0.22,
    sky: [[1.0, 0.98, 0.92], [0.86, 0.62, 0.46], [0.19, 0.24, 0.38]],
    lamp: [1.7, 1.05, 0.42],
    rain: 0xd8e4dc,
    words: Words {
        paper: 0xc4a067,
        ink: 0x2a1c10,
        faint: 0x6a4e2c,
        foe: 0xa02018,
        friend: 0x14506a,
        gear: 0x7a4a08,
        body: 0x7a2c20,
        deed: 0x3a2410,
        place: 0x1c5a44,
        life: 0xb02418,
    },
    ground,
    thing,
    who,
    wgsl: include_str!("gongbi.wgsl"),
};

fn ground(g: Ground) -> (u32, u32) {
    match g {
        Ground::Grass => (0x5f9a78, 0x82b490),
        Ground::Sand => (0xc6a468, 0xdcc088),
        Ground::Shallow => (0x8fae9a, 0xb0c8b0),
        Ground::Water => (0x5f8f96, 0x86b0b2),
        Ground::Road => (0xbc9860, 0xd4b47e),
        Ground::Soil => (0xa88450, 0xc2a068),
        Ground::Paddy => (0x7fa67a, 0xa2c094),
        Ground::Floor => (0xb48a58, 0xcaa472),
        Ground::Rock => (0x4c8a84, 0x70a89e),
        Ground::Mountain => (0x1f5c8c, 0x4a86b0),
        Ground::Snow => (0xe6dcc0, 0xc4c4b0),
        Ground::Bridge => (0x9c5a38, 0xc08058),
        Ground::Moss => (0x3c8468, 0x60a486),
        Ground::Wall => (0xd8c8a0, 0xb49c70),
        Ground::Roof => (0x2c5870, 0x5a8aa0),
    }
}

fn thing(t: Thing) -> u32 {
    match t {
        Thing::Pine => 0x10402c,
        Thing::Bamboo => 0x0e5a3a,
        Thing::Willow => 0x2a6a34,
        Thing::Peach => 0xb03a48,
        Thing::Flower => 0xd8606c,
        Thing::Boulder => 0x123a50,
        Thing::Lantern => 0xf0c040,
        Thing::Fire => 0xe04a18,
        Thing::Door => 0x6a2414,
        Thing::Table => 0x5a2c14,
        Thing::Bed => 0x7a2820,
        Thing::Wine => 0x6a2010,
        Thing::Rice => 0x8a6a10,
        Thing::Well => 0x20384a,
        Thing::Mushroom => 0x8a3420,
        Thing::Buddha => 0xe0b030,
        Thing::Reed => 0x3a6a30,
        Thing::Lotus => 0xd05878,
        Thing::Incense => 0x7a3a20,
    }
}

fn who(w: Who) -> (u32, u32) {
    match w {
        Who::Me => (0x140c08, 0xf6e6b8),
        Who::Tiger => (0xa81808, 0xffe6a0),
        Who::Merchant => (0x3a1c58, 0xf6e6b8),
        Who::Child => (0x7a2414, 0xf6e6b8),
        Who::Dog => (0x4a2c14, 0xf6e6b8),
        Who::Hen => (0x6a4010, 0xf6e6b8),
        Who::Fish => (0xd84a20, 0x2c5a68),
        Who::Monk => (0x6a3408, 0xf6e6b8),
        Who::Crane => (0x203038, 0xfffaf0),
        Who::Ghost => (0x1c5a5a, 0xe8f0e0),
        Who::Ox => (0x2a1c14, 0xecd8a8),
        Who::Dragon => (0xffd860, 0x0c2c48),
    }
}
