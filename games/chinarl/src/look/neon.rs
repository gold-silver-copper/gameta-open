//! 霓虹, Neon Rain. Every character a tube of light over wet black streets; the ground is a
//! faint hum, danger burns magenta, and rain smears it all downwards.

use super::{Look, Words};
use crate::glyphs::Face;
use crate::lexicon::{Ground, Thing, Who};

pub static LOOK: Look = Look {
    key: "neon",
    zh: "霓虹",
    en: "Neon Rain",
    map: Face::Heavy,
    swell: 0.94,
    text: Face::Sans,
    snap: 1.0,
    vary: 0.35,
    sky: [[0.8, 0.82, 0.95], [0.62, 0.5, 0.8], [0.42, 0.4, 0.72]],
    lamp: [1.5, 0.55, 0.95],
    rain: 0x60d0ff,
    words: Words {
        paper: 0x07060d,
        ink: 0xd8e8ff,
        faint: 0x6a78a0,
        foe: 0xff3a80,
        friend: 0x40f0d0,
        gear: 0xffc840,
        body: 0xff8ab0,
        deed: 0xfff0a0,
        place: 0x60e0ff,
        life: 0xff3a60,
    },
    ground,
    thing,
    who,
    wgsl: include_str!("neon.wgsl"),
};

fn ground(g: Ground) -> (u32, u32) {
    match g {
        Ground::Grass => (0x04120e, 0x0a3a28),
        Ground::Sand => (0x14100a, 0x40341a),
        Ground::Shallow => (0x06141c, 0x0e4458),
        Ground::Water => (0x030b1a, 0x0c3468),
        Ground::Road => (0x0c0c14, 0x2a2a42),
        Ground::Soil => (0x0e0a0a, 0x302220),
        Ground::Paddy => (0x06140e, 0x144a30),
        Ground::Floor => (0x120c14, 0x38243c),
        Ground::Rock => (0x0c0e12, 0x2c323c),
        Ground::Mountain => (0x0a0c1a, 0x2c3468),
        Ground::Snow => (0x10141e, 0x485a80),
        Ground::Bridge => (0x160a10, 0x4c2030),
        Ground::Moss => (0x04140c, 0x0c4428),
        Ground::Wall => (0x140a1c, 0x602c78),
        Ground::Roof => (0x0c0616, 0x3c1c60),
    }
}

fn thing(t: Thing) -> u32 {
    match t {
        Thing::Pine => 0x20e080,
        Thing::Bamboo => 0x60ff70,
        Thing::Willow => 0xa0f060,
        Thing::Peach => 0xff60b0,
        Thing::Flower => 0xff90d0,
        Thing::Boulder => 0x6070a0,
        Thing::Lantern => 0xffb030,
        Thing::Fire => 0xff6020,
        Thing::Door => 0x40c0ff,
        Thing::Table => 0x8060c0,
        Thing::Bed => 0xa050d0,
        Thing::Wine => 0xffd060,
        Thing::Rice => 0xd0e040,
        Thing::Well => 0x40a0e0,
        Thing::Mushroom => 0xff7050,
        Thing::Buddha => 0xffe060,
        Thing::Reed => 0x60c080,
        Thing::Lotus => 0xff70e0,
        Thing::Incense => 0xff9060,
    }
}

fn who(w: Who) -> (u32, u32) {
    match w {
        Who::Me => (0xffffff, 0x06060c),
        Who::Tiger => (0xff2a78, 0x10020a),
        Who::Merchant => (0xc080ff, 0x08040e),
        Who::Child => (0xffb070, 0x0c0604),
        Who::Dog => (0xe0a060, 0x0c0604),
        Who::Hen => (0xffe0a0, 0x0c0804),
        Who::Fish => (0x50f0ff, 0x021018),
        Who::Monk => (0xffc040, 0x0c0802),
        Who::Crane => (0xc0f0ff, 0x040a10),
        Who::Ghost => (0x60ffd8, 0x02100c),
        Who::Ox => (0x90a0c0, 0x06080c),
        Who::Dragon => (0xffd040, 0x140602),
    }
}
