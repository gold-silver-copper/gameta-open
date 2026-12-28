//! Procedural music composition (`pattern`) and game-music runner (`door`).

pub mod pattern;
pub mod door;
pub mod vau;

#[cfg(test)]
#[global_allocator]
static ALLOC: assert_no_alloc::AllocDisabler = assert_no_alloc::AllocDisabler;

/// (Scratch.) Bowed lines four ways, and what they cost.
pub mod bowed {
    use dsp::cello::{Ask, Size, WAYS, line, rates};

    pub fn cost(clock: &dyn Fn() -> f64) {
        rates(clock, &mut |x| work::tell(&x));
    }

    pub fn lines() -> Vec<(String, Vec<[f32; 2]>)> {
        let mut out = Vec::new();
        for (name, size, held, top) in [("violin", Size::VIOLIN, 69.0, 76.0), ("cello", Size::CELLO, 50.0, 57.0), ("bass", Size::BASS, 38.0, 43.0)] {
            // (One note held, then the highest string held; a run of sixteenths at 140.)
            let mut long = vec![Ask::new(0.1, 3.0, held), Ask::new(3.3, 3.0, top + 9.0)];
            for a in &mut long {
                a.vibrato = 0.4;
            }
            let each = 60.0 / 140.0 / 4.0;
            let up = [0.0, 2.0, 3.0, 5.0, 7.0, 8.0, 10.0, 12.0, 10.0, 8.0, 7.0, 5.0, 3.0, 2.0];
            let fast: Vec<Ask> = (0..42).map(|k| Ask::new(0.1 + each * k as f64, each, top + up[k % 14])).collect();
            for (what, asks, secs) in [("held", &long, 7.0), ("fast", &fast, 5.2)] {
                for w in WAYS {
                    out.push((format!("{name}-{what}-{}", w.0), line(&size, asks, w, secs)));
                }
            }
        }
        out
    }
}
