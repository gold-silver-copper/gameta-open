//! Loadouts as drawn: on a clear patch of a seeded map, a row for each kit
//! in the data, each person of it given a loadout of its own by
//! `gunfight_sim::loadout::issue` and standing as the sim poses them (no hostiles,
//! no fog). What each is given is printed, by name.
//!
//! The `kit_cards` example: `kit_cards <folder> [SEED]` writes
//! `<folder>/kits-z{2,3,4}.png` (`$ASSETS`: another copy of the assets).

use std::{error::Error, path::PathBuf, sync::Arc};

use glam::{Vec2, Vec3, vec2};
use gunfight_draw::{Frame, Renderer, View};
use gunfight_sim::{
    body::spawn,
    items::{self, Place},
    loadout,
};

const COLUMNS: usize = 8;

fn clear_spot(world: &gunfight_sim::World, start: Vec2, half: Vec2) -> Option<Vec2> {
    let nav_clear = |c: Vec2| {
        (0..12).all(|i| {
            (0..8).all(|j| {
                let p = c + vec2(
                    (i as f32 - 5.5) * (2.0 * half.x / 11.0),
                    (j as f32 - 3.5) * (2.0 * half.y / 7.0),
                );
                world.nav.cell(p) == gunfight_sim::nav::Cell::Open
            })
        })
    };
    (0..64).find_map(|r| {
        (0..48).find_map(|k| {
            let c = start + Vec2::from_angle(k as f32 / 48.0 * std::f32::consts::TAU) * r as f32;
            nav_clear(c).then_some(c)
        })
    })
}

fn main() -> Result<(), Box<dyn Error>> {
    let mut args = std::env::args().skip(1);
    let out = PathBuf::from(args.next().ok_or("usage: kit_cards <folder> [SEED]")?);
    let seed: u32 = args.next().map_or(Ok(6), |s| s.parse())?;
    let assets = std::env::var_os("ASSETS").map_or_else(
        || {
            PathBuf::from(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../../../games/gunfight/assets"
            ))
        },
        PathBuf::from,
    );
    let content = Arc::new(gunfight_sim::Content::load(&assets.join("data"))?);
    let mut world = gunfight_sim::map::world(content.clone(), seed, None)?;
    world.bots.minds.clear();
    let start = world.me().map_or(Vec2::ZERO, |p| p.at.truncate());
    world.player = None;
    let centre = clear_spot(&world, start, vec2(16.0, 10.0)).ok_or("no clear patch on this map")?;
    println!("seed {seed}: the cards at {centre}");
    let kits: Vec<&str> = content.kits.iter().map(|k| k.id.as_str()).collect();
    for (row, kit) in kits.iter().enumerate() {
        let y = (row as f32 - (kits.len() - 1) as f32 / 2.0) * 1.9;
        println!("{kit}:");
        for col in 0..COLUMNS {
            let x = (col as f32 - (COLUMNS - 1) as f32 / 2.0) * 1.1;
            let at = centre + vec2(x, y);
            let person = spawn(
                &mut world,
                Vec3::new(at.x, at.y, 0.0),
                0.3 + col as f32 * 0.05,
            );
            let drawn = (seed ^ (row as u32).wrapping_mul(257))
                .wrapping_add((col as u32).wrapping_mul(977));
            let gun = loadout::issue(&mut world, person, kit, drawn)?;
            let name = |id| {
                world
                    .items
                    .get(id)
                    .and_then(|i| content.item(i.def))
                    .map_or("?", |d| d.name.as_str())
            };
            let worn: Vec<&str> = world
                .items
                .iter()
                .filter(|(_, i)| matches!(i.place, Place::Worn { person: p, .. } if p == person))
                .filter_map(|(_, i)| content.item(i.def))
                .map(|d| d.name.as_str())
                .collect();
            let parts: Vec<&str> = world
                .items
                .iter()
                .filter(|(id, i)| {
                    matches!(i.place, Place::Mounted { .. }) && items::holds(&world.items, gun, *id)
                })
                .filter_map(|(_, i)| content.item(i.def))
                .map(|d| d.name.as_str())
                .collect();
            println!(
                "  {}: {} [{}] wearing {}",
                col,
                name(gun),
                parts.join(", "),
                worn.join(", ")
            );
        }
    }
    // Their guns posed and their rigs at rest (no one has a mind; they
    // stand still).
    for _ in 0..3 {
        world.step();
    }
    let mut renderer = Renderer::headless([1600, 1000])?;
    for z in [2u32, 3, 4] {
        let view = View {
            centre,
            pixels_per_m: 32.0 * z as f32,
        };
        let frame = Frame {
            world: &world,
            blend: 1.0,
            view,
            quads: &[],
            sky: None,
            outline: None,
        };
        renderer.picture(&frame, &out.join(format!("kits-z{z}.png")))?;
    }
    println!("pictures in {}", out.display());
    Ok(())
}
