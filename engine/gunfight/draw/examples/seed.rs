//! The renderer on a seeded map, headless: the gunfight's map of a seed
//! (`gunfight_sim::map::world`), the player at its start; a picture over the player,
//! then the player holding the trigger for two seconds where it aims and a
//! second picture (the holes the rounds knocked out).
//!
//! `cargo run --example seed -- <folder> [SEED] [PIXELS_PER_M]` writes
//! `<folder>/seed-N.png` and `<folder>/seed-N-fired.png`; `$ASSETS` names
//! another copy of the assets.

use std::{error::Error, path::PathBuf, sync::Arc};

use glam::vec2;
use gunfight_draw::{Frame, Quad, Renderer, View};
use gunfight_sim::{PersonId, World};

fn main() -> Result<(), Box<dyn Error>> {
    let mut args = std::env::args().skip(1);
    let out = PathBuf::from(
        args.next()
            .ok_or("usage: seed <folder> [SEED] [PIXELS_PER_M]")?,
    );
    let seed: u32 = args.next().map_or(Ok(6), |s| s.parse())?;
    let ppm: f32 = args.next().map_or(Ok(64.0), |s| s.parse())?;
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
    let mut world = gunfight_sim::map::world(content, seed, None)?;
    let player = world.player.ok_or("no player")?;
    let mut renderer = Renderer::headless([1280, 720])?;
    let mut quads = vec![Quad::rect(
        vec2(638.0, 350.0),
        vec2(4.0, 20.0),
        [1.0, 1.0, 1.0, 0.8],
    )];
    let label = format!("SEED {seed}");
    quads.push(Quad::text(
        vec2(16.0, 16.0),
        2.0,
        [0.9, 0.9, 0.85, 1.0],
        &label,
    ));
    let shot = Shot {
        player,
        ppm,
        quads: &quads,
    };
    shot.run(&mut renderer, &mut world, 30, false)?;
    renderer.picture(&shot.frame(&world), &out.join(format!("seed-{seed}.png")))?;
    println!("seed {seed}: gpu {:?} ms a frame", renderer.gpu_ms());
    shot.run(&mut renderer, &mut world, 120, true)?;
    renderer.picture(
        &shot.frame(&world),
        &out.join(format!("seed-{seed}-fired.png")),
    )?;
    println!(
        "fired: gpu {:?} ms a frame; pictures in {}",
        renderer.gpu_ms(),
        out.display()
    );
    Ok(())
}

/// What each frame is drawn with: the camera over the player.
struct Shot<'a> {
    player: PersonId,
    ppm: f32,
    quads: &'a [Quad],
}

impl Shot<'_> {
    fn frame<'w>(&'w self, world: &'w World) -> Frame<'w> {
        let at = world
            .people
            .get(self.player)
            .map_or(glam::Vec2::ZERO, |p| p.at.truncate());
        let view = View {
            centre: at,
            pixels_per_m: self.ppm,
        };
        Frame {
            world,
            blend: 0.0,
            view,
            quads: self.quads,
            sky: None,
            outline: None,
        }
    }

    /// `steps` steps, each drawn, the trigger held or not.
    fn run(
        &self,
        renderer: &mut Renderer,
        world: &mut World,
        steps: u32,
        trigger: bool,
    ) -> Result<(), Box<dyn Error>> {
        for _ in 0..steps {
            if let Some(p) = world.people.get_mut(self.player) {
                p.intent.trigger = trigger;
            }
            world.step();
            renderer.offscreen(&self.frame(world))?;
            renderer.finish()?;
        }
        Ok(())
    }
}
