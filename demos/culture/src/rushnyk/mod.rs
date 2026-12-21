//! RUSHNYK — Thread & Loom: a demoscene celebration of Ruthenian / Carpatho-Rusyn
//! *rushnyk* & *vyshyvanka* cross-stitch embroidery, crystallographic wallpaper
//! symmetries ($p2mm, cmm, p4m$), the three-tier Tree of Life (*Derevo Zhyttia*),
//! and Carpathian *kylym* flat-weave tapestry weaving.
//!
//! Keys: Space pause, Left/Right previous/next scene, E explore,
//! F fullscreen, Esc or Q quit.

pub mod gfx;
pub mod music;
pub mod timeline;
pub mod weave;

use engine::Demo;
use engine::clock::Clock;
use engine::gfx::Gpu;
use engine::music::Levels;

struct Patterns {
    kryvulka: weave::Pattern,
    wall_p2mm: weave::Pattern,
    wall_cmm: weave::Pattern,
    wall_p4m: weave::Pattern,
    tree: weave::Pattern,
    kylym: weave::Pattern,
}

/// RUSHNYK as an `engine::Demo`.
pub struct Rushnyk {
    patterns: Option<Patterns>,
}

impl Demo for Rushnyk {
    const TITLE: &'static str = "RUSHNYK";
    const NAME: &'static str = "rushnyk";
    const EXPLORE_KEYS: &'static str =
        "drag pan/orbit, wheel zoom (linen fibers to full tapestry), m motif, p palette, w wind billow, space pause, r replay";
    const SCORE: &'static dyn engine::music::Score = &music::Music;
    type Scene = gfx::Gfx;
    type Explore = timeline::Explore;

    fn load() -> Result<Rushnyk, String> {
        let t0 = std::time::Instant::now();
        let patterns = Patterns {
            kryvulka: weave::kryvulka_pattern(),
            wall_p2mm: weave::wallpaper_p2mm(),
            wall_cmm: weave::wallpaper_cmm(),
            wall_p4m: weave::wallpaper_p4m(),
            tree: weave::derevo_zhyttia_pattern(),
            kylym: weave::kylym_pattern(),
        };
        eprintln!(
            "rushnyk: procedural stitch grids built in {:.1}ms",
            t0.elapsed().as_secs_f32() * 1000.0
        );
        Ok(Rushnyk {
            patterns: Some(patterns),
        })
    }

    fn scene(&mut self, gpu: &Gpu) -> Result<gfx::Gfx, String> {
        let p = self
            .patterns
            .take()
            .ok_or_else(|| "rushnyk patterns already uploaded to GPU".to_string())?;
        gfx::Gfx::new(
            gpu,
            &gfx::Inputs {
                kryvulka: &p.kryvulka,
                wall_p2mm: &p.wall_p2mm,
                wall_cmm: &p.wall_cmm,
                wall_p4m: &p.wall_p4m,
                tree: &p.tree,
                kylym: &p.kylym,
            },
        )
    }

    fn scene_starts() -> Vec<f64> {
        timeline::scene_starts()
    }

    fn frame(&mut self, clock: Clock, size: [u32; 2], levels: &Levels) -> gfx::FrameDesc {
        timeline::frame(clock, size, levels)
    }

    fn explore(
        &mut self,
        e: &mut timeline::Explore,
        clock: Clock,
        song: Clock,
        size: [u32; 2],
        levels: &Levels,
    ) -> gfx::FrameDesc {
        timeline::explore(e, clock, song, size, levels)
    }
}

/// Runs RUSHNYK with this process's command line.
pub fn run() {
    engine::run::<Rushnyk>();
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Full headless GPU smoke verification across all 5 scenes (`box2` Vulkan 1.4).
    #[test]
    #[ignore = "requires a headless GPU adapter"]
    fn smoke_headless_gpu() {
        let problems = engine::smoke::smoke::<Rushnyk>([640, 400]).unwrap();
        assert!(problems.is_empty(), "GPU smoke problems: {problems:#?}");
    }
}
