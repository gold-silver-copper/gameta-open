//! Borrego's desert renderer as two demo scenes on `stage`: the column at El Alamein and the
//! burning town of Tobruk. The game's sky, haze, shadows, dust and town draw them; the scenes
//! only place things and move the camera.

#![allow(dead_code)]

mod brush;
mod furniture;
mod fx;
mod heights;
mod look;
mod mesh;
mod people;
mod props;
mod render;
mod replay;
mod ride;
mod rocks;
mod scenes;
mod sim;
mod sound;
mod streets;
mod war;

pub use borrego_world::World;
pub use scenes::{afrika, alamein, retreat, tobruk};

/// Seed 7's lookout above the dry lake. The town is founded within reach of it.
const LOOKOUT: (f32, f32) = (20_775.0, 1_875.0);

/// The world for `seed` at `file` (baked there first if need be), with its town.
/// Without a site near the lookout, the nearest one farther out.
pub fn open_world(file: &std::path::Path, seed: u32) -> std::io::Result<World> {
    let mut w = World::open(file, seed)?;
    let start = glam::Vec2::new(LOOKOUT.0, LOOKOUT.1);
    let mut spots = vec![start];
    for ring in 1..8 {
        for k in 0..(ring * 6) {
            let a = k as f32 / (ring * 6) as f32 * std::f32::consts::TAU;
            spots.push(start + glam::Vec2::from_angle(a) * ring as f32 * 4_000.0);
        }
    }
    for near in spots {
        w = w.with_town(near);
        if let Some(t) = w.town() {
            eprintln!("borrego: the town stands at {:?}", t.centre());
            break;
        }
    }
    Ok(w)
}

/// The cores work may be shared over, read once.
pub fn cores() -> usize {
    static CORES: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
    *CORES.get_or_init(|| std::thread::available_parallelism().map_or(1, |n| n.get()))
}
