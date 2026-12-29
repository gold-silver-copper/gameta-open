//! 漆器, Lacquer & Gold. A carved box: cinnabar and black lacquer rubbed to a shine, things inlaid
//! in gold and mother of pearl that catch a moving light.

use super::{Look, Words};
use crate::glyphs::Face;
use crate::lexicon::{Ground, Thing, Who};

pub static LOOK: Look = Look {
    key: "lacquer",
    zh: "漆器",
    en: "Lacquer & Gold",
    map: Face::Black,
    swell: 0.98,
    text: Face::Serif,
    snap: 1.0,
    vary: 0.18,
    sky: [[1.0, 0.95, 0.9], [0.8, 0.58, 0.48], [0.34, 0.27, 0.3]],
    lamp: [2.0, 1.2, 0.5],
    rain: 0xd8b070,
    words: Words {
        paper: 0x140606,
        ink: 0xe8c070,
        faint: 0x9a6a3c,
        foe: 0xff5038,
        friend: 0x8cd0b4,
        gear: 0xffd878,
        body: 0xf09870,
        deed: 0xffe8b0,
        place: 0xb0d8a0,
        life: 0xe83820,
    },
    ground,
    thing,
    who,
    wgsl: include_str!("lacquer.wgsl"),
};

fn ground(g: Ground) -> (u32, u32) {
    match g {
        Ground::Grass => (0x4a0e0a, 0x7a2414),
        Ground::Sand => (0x8a3a18, 0xb0602c),
        Ground::Shallow => (0x182428, 0x34504e),
        Ground::Water => (0x0a1216, 0x20383c),
        Ground::Road => (0x6a1a10, 0x943420),
        Ground::Soil => (0x3c0e0a, 0x642016),
        Ground::Paddy => (0x2a1c10, 0x54401e),
        Ground::Floor => (0x5a120c, 0x82281a),
        Ground::Rock => (0x241410, 0x463028),
        Ground::Mountain => (0x120a0a, 0x3a2620),
        Ground::Snow => (0x4c4034, 0x8a7860),
        Ground::Bridge => (0x702410, 0xa04c24),
        Ground::Moss => (0x380c0a, 0x5c2218),
        Ground::Wall => (0x1c0a08, 0x54301c),
        Ground::Roof => (0x0e0808, 0x342018),
    }
}

fn thing(t: Thing) -> u32 {
    match t {
        Thing::Pine => 0xc89840,
        Thing::Bamboo => 0xd8b050,
        Thing::Willow => 0xb89850,
        Thing::Peach => 0xf0b0a0,
        Thing::Flower => 0xf8d0c0,
        Thing::Boulder => 0x8a7050,
        Thing::Lantern => 0xffd870,
        Thing::Fire => 0xff8030,
        Thing::Door => 0xe0a848,
        Thing::Table => 0xc08838,
        Thing::Bed => 0xb87840,
        Thing::Wine => 0xe8c070,
        Thing::Rice => 0xe0c050,
        Thing::Well => 0xa0b0a8,
        Thing::Mushroom => 0xd89060,
        Thing::Buddha => 0xffe080,
        Thing::Reed => 0xa89048,
        Thing::Lotus => 0xf0c0d0,
        Thing::Incense => 0xd8a060,
    }
}

fn who(w: Who) -> (u32, u32) {
    match w {
        Who::Me => (0xfff4d0, 0x100404),
        Who::Tiger => (0xffc030, 0x180402),
        Who::Merchant => (0xb8f0e0, 0x100404),
        Who::Child => (0xf8d0a0, 0x100404),
        Who::Dog => (0xe0b878, 0x100404),
        Who::Hen => (0xf8e8c0, 0x100404),
        Who::Fish => (0xa8e8e0, 0x061014),
        Who::Monk => (0xf0c060, 0x100404),
        Who::Crane => (0xf4fffa, 0x100404),
        Who::Ghost => (0xa0f0e0, 0x040c0c),
        Who::Ox => (0xd0b898, 0x100404),
        Who::Dragon => (0xffe080, 0x200402),
    }
}
