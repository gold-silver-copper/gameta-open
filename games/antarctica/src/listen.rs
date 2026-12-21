//! `antarctica --wav PATH SECS`: what a walk sounds like, rendered to a file
//! with no sound card: the music, the wind and the steps, played by the
//! game's own sounds on a manual output, which gives what the device would
//! have been given. The walker stands for the first and last fifth and walks
//! between.

use crate::app::openness;
use crate::sky;
use crate::sound::{Ground, Sounds, Weather};
use crate::terrain::{Sampler, Store};
use crate::walker::{Intent, Walker};
use antarctica::tiles::proj;
use synth::play::{Out, SR};
use seed::num::smoothstep;
use compose::door::sfx::Wind;
use std::path::Path;

/// Renders `secs` seconds of a walk from `x`, `y` starting at `t` into `path`,
/// and gives a line on its levels.
pub fn walk(
    store: &Store,
    x: f64,
    y: f64,
    t: f64,
    secs: f32,
    path: &Path,
) -> Result<String, String> {
    let out = Out::manual();
    let mut music = crate::sound::Score::start(&out, t as u64);
    let mut sounds = Sounds::start(out.clone());
    let knobs = sounds.wind.clone();
    // The wind alone, as the device would play it: the same synth on the
    // same dials, on an output of its own.
    let alone = Out::manual();
    let _wind = alone.add(Wind::new(knobs.clone()));
    let mut s = Sampler::new(store);
    let mut w = Walker::set_down(&mut s, x, y, 0.0).ok_or("that place is open sea")?;
    let dt = 1.0 / 60.0;
    let frames = (secs / dt) as usize;
    let block = (dt * SR).round() as usize;
    let mut all: Vec<f32> = Vec::with_capacity((secs * SR * 2.0) as usize + 4096);
    let (mut last, mut side, mut nstep) = (0.0f64, 1.0f32, 0usize);
    let mut wind_sq = 0.0f64;
    let (mut diff, mut peak) = (0.0f64, 0.0f32);
    let mut air = crate::weather::Air::default();
    let mut kinds = [0usize; Ground::ALL.len()];
    for f in 0..frames {
        let now = t + f as f64 * f64::from(dt);
        let (lat, lon) = proj::to_geo(w.x(), w.y());
        let sun = sky::sun(now, lat, lon).elevation;
        air = crate::weather::air(&mut s, w.x(), w.y(), w.h(), now, sun);
        let walking = f > frames / 5 && f < frames * 4 / 5;
        let shove = (f64::from(air.speed) - 6.0).max(0.0) * 0.09;
        let want = Intent {
            forward: if walking { 1.0 } else { 0.0 },
            push: [air.wind[0] * shove, air.wind[1] * shove],
            ..Intent::default()
        };
        w.step(&mut s, want, f64::from(dt));
        if w.walked() - last >= 0.72 {
            last = w.walked();
            side = -side;
            let kind = crate::sound::footing(crate::sound::underfoot(&mut s, w.x(), w.y(), &air));
            if let Some(k) = Ground::ALL.iter().position(|g| *g == kind)
                && let Some(n) = kinds.get_mut(k)
            {
                *n += 1;
            }
            sounds.step(kind, 0.75, side);
            nstep += 1;
        }
        let moving = if walking { 1.0 } else { 0.0 };
        let open = openness(&mut s, &w);
        let weather = Weather {
            moving,
            wind: air.speed,
            drift: air.drift,
            dark: 1.0 - smoothstep(-8.0, 15.0, sun as f32),
            open,
        };
        music.tell(&weather, dt);
        // (The songs to come are waited for: the render is the same twice.)
        music.music.await_next();
        knobs.speed.set(air.speed);
        knobs.drift.set(air.drift);
        knobs.shelter.set(1.0 - open);
        knobs
            .rock
            .set(crate::sound::rock_around(&mut s, w.x(), w.y()));
        let buf = out.advance(block);
        let wind = alone.advance(block);
        wind_sq += wind.iter().map(|v| f64::from(*v).powi(2)).sum::<f64>();
        peak = buf.iter().fold(peak, |p, s| p.max(s.abs()));
        for [l, r] in buf.as_chunks::<2>().0 {
            diff += f64::from((l - r).abs());
        }
        all.extend_from_slice(&buf);
    }
    synth::play::wav::write(path, &all).map_err(|e| format!("{}: {e}", path.display()))?;
    let n = all.len().max(1) as f64;
    let db = |sq: f64| dsp::measure::db((sq / n) as f32);
    let total: f64 = all.iter().map(|v| f64::from(*v).powi(2)).sum();
    let underfoot: Vec<String> = Ground::ALL
        .iter()
        .zip(kinds)
        .filter(|(_, n)| *n > 0)
        .map(|(g, n)| format!("{} {n}", g.name()))
        .collect();
    Ok(format!(
        "{}: {secs:.0} s, {nstep} steps ({}), wind {:.1} m/s, {:.0} C; rms all {:.1} dB, wind alone {:.1} dB; peak {peak:.2}; left-right differ by {:.4} on average",
        path.display(),
        underfoot.join(", "),
        air.speed,
        air.temperature,
        db(total),
        db(wind_sq),
        diff / (n / 2.0)
    ))
}
