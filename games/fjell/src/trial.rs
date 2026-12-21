//! Measuring without a window: `fjell --trial fall [function]` throws the
//! ragdoll down the start of a run in five worlds and times every step of
//! each fall. With `function` the ground is asked of the height function
//! itself, as it was before the ragdoll kept a patch of the drawn ground.

use crate::ragdoll::Ragdoll;
use crate::world::Terrain;
use glam::Vec3;
use std::fmt::Write;
use std::time::Instant;
use ::world::terrain::Ground as _;

/// The value `q` of the way (0..1) through `sorted`; 0 of none.
pub(crate) fn at(sorted: &[f32], q: f32) -> f32 {
    sorted
        .get(((sorted.len() as f32 - 1.0) * q).round().max(0.0) as usize)
        .copied()
        .unwrap_or(0.0)
}

pub fn fall(patched: bool) -> Result<String, String> {
    let mut out = format!(
        "ground: {}\nworld  build_ms  steps  step_ms p50   p95    max   over_1ms  seconds  metres\n",
        if patched {
            "a patch of the drawn triangles"
        } else {
            "the height function"
        }
    );
    let mut all = Vec::new();
    for seed in [1u32, 4, 7, 42, 232] {
        let t = Terrain::new(seed);
        let begin = crate::route::start(&t).ok_or(format!("no start in world {seed}"))?;
        let top = begin.line.top();
        let n = t.normal(top.x, top.z);
        let down = Vec3::new(n.x, 0.0, n.z).normalize_or(Vec3::Z);
        let began = Instant::now();
        let mut r = Ragdoll::new(&t, top, down, down * 15.0)?;
        r.patched = patched;
        let build = began.elapsed().as_secs_f32() * 1000.0;
        let mut steps = Vec::new();
        while !r.at_rest() {
            let began = Instant::now();
            r.step(&t, 1.0 / 120.0, false)?;
            steps.push(began.elapsed().as_secs_f32() * 1000.0);
        }
        let (p, _) = r.pelvis();
        let mut sorted = steps.clone();
        sorted.sort_by(f32::total_cmp);
        let _ = writeln!(
            out,
            "{seed:5}  {build:8.2}  {:5}  {:11.3}  {:5.3}  {:5.3}  {:8}  {:7.1}  {:6.0}",
            steps.len(),
            at(&sorted, 0.5),
            at(&sorted, 0.95),
            at(&sorted, 1.0),
            steps.iter().filter(|s| **s > 1.0).count(),
            r.age,
            p.distance(top),
        );
        all.extend(steps);
    }
    all.sort_by(f32::total_cmp);
    let _ = writeln!(
        out,
        "all five: step_ms p50 {:.3} p95 {:.3} max {:.3}; two steps a frame at 60 fps: {:.3} ms a frame at the median, {:.3} at the worst",
        at(&all, 0.5),
        at(&all, 0.95),
        at(&all, 1.0),
        2.0 * at(&all, 0.5),
        2.0 * at(&all, 1.0),
    );
    Ok(out)
}

/// `fjell --trial mountain`: how tall and steep the mountain a run begins
/// on is, in five worlds: the summit, where the run begins, the line down
/// and the ground round the summit.
pub fn mountain() -> Result<String, String> {
    let mut out = String::from(
        "world  summit_m  start_m  below_summit  flare_m  drop_m  line_m  line_deg mean/p90/max  line_share_25-45  relief_3km_m  ground_within_1km_deg p50/p90  share_35-45  search_s\n",
    );
    for seed in [1u32, 4, 7, 42, 232] {
        let t = Terrain::new(seed);
        let began = Instant::now();
        let Some(begin) = crate::route::start(&t) else {
            let _ = writeln!(
                out,
                "{seed:5}  no line from any summit ({:.1} s)",
                began.elapsed().as_secs_f32()
            );
            continue;
        };
        let search = began.elapsed().as_secs_f32();
        let summit = t
            .cairn(begin.cell.0, begin.cell.1)
            .ok_or("the start's summit has no cairn")?;
        let (top, flare) = (begin.line.top(), begin.line.flare());
        // the line, walked every 4 m
        let (mut length, mut slopes) = (0.0, Vec::new());
        for w in begin.line.points.windows(2) {
            let [a, b] = w else { continue };
            let flat = glam::Vec2::new(b.x - a.x, b.z - a.z);
            let steps = (flat.length() / 4.0).ceil().max(1.0) as usize;
            for s in 0..steps {
                let p = glam::Vec2::new(a.x, a.z) + flat * (s as f32 / steps as f32);
                let q = glam::Vec2::new(a.x, a.z) + flat * ((s + 1) as f32 / steps as f32);
                let run = p.distance(q).max(0.1);
                slopes.push(
                    ((t.height(p.x, p.y) - t.height(q.x, q.y)) / run)
                        .atan()
                        .to_degrees(),
                );
                length += run;
            }
        }
        slopes.sort_by(f32::total_cmp);
        let mean = slopes.iter().sum::<f32>() / slopes.len().max(1) as f32;
        // the ground round the summit
        let mut lowest = f32::MAX;
        let mut ground = Vec::new();
        for j in -30..=30 {
            for i in -30..=30 {
                let (x, z) = (summit.x + i as f32 * 100.0, summit.z + j as f32 * 100.0);
                let far = (i * i + j * j) as f32 * 1e4;
                if far <= 9.0e6 {
                    lowest = lowest.min(t.height(x, z));
                }
                if far <= 1.0e6 {
                    ground.push(t.normal(x, z).y.clamp(-1.0, 1.0).acos().to_degrees());
                }
            }
        }
        ground.sort_by(f32::total_cmp);
        let steep = ground.iter().filter(|g| (35.0..=45.0).contains(*g)).count() as f32
            / ground.len().max(1) as f32;
        let _ = writeln!(
            out,
            "{seed:5}  {:8.0}  {:7.0}  {:12.0}  {:7.0}  {:6.0}  {:6.0}  {:6.1} / {:4.1} / {:4.1}  {:16.2}  {:12.0}  {:10.1} / {:4.1}  {:10.2}  {search:8.1}",
            summit.y,
            top.y,
            summit.y - top.y,
            flare.y,
            top.y - flare.y,
            length,
            mean,
            at(&slopes, 0.9),
            at(&slopes, 1.0),
            slopes.iter().filter(|s| (25.0..=45.0).contains(*s)).count() as f32
                / slopes.len().max(1) as f32,
            summit.y - lowest,
            at(&ground, 0.5),
            at(&ground, 0.9),
            steep,
        );
    }
    Ok(out)
}

/// `fjell --trial descent PATH`: three minutes of the music as a descent
/// drives it, written to PATH as a WAV, and what it did every ten seconds.
/// The old skiing model skis world 7's line from its start (it looks along
/// the line, brakes above 100 km/h, poles when slow); the music is told of
/// it as the game tells it, and rendered with no sound device.
pub fn descent(path: &std::path::Path) -> Result<String, String> {
    use crate::music::{Band, Moment};
    use crate::player::{Controls, Mode, Player};
    use dsp::measure;
    const SECONDS: usize = 180;
    let t = Terrain::new(7);
    let begin = crate::route::start(&t).ok_or("no start in world 7")?;
    let top = begin.line.top();
    let mut p = Player::new(top);
    p.skis = true;
    p.mode = Mode::Ski;
    let device = synth::play::Out::manual();
    let mut band = Band::start(&device, 7);
    band.tell(&Moment::default(), 0.0);
    band.settle();
    let dt = 1.0 / crate::game::RATE as f32;
    let mut sound = Vec::with_capacity(SECONDS * synth::play::SR as usize * 2);
    let mut arrived = false;
    let mut out = String::from("s      km/h  asked  intensity  section  bpm   rms_dBFS\n");
    let (mut lo, mut hi) = (f32::MAX, 0.0f32);
    let mut window: Vec<f32> = Vec::new();
    for step in 0..SECONDS * crate::game::RATE as usize {
        let to = begin.line.ahead(p.pos, 40.0);
        if p.pos.distance(begin.line.flare()) < 40.0 {
            arrived = true;
        }
        p.yaw = (to.x - p.pos.x).atan2(-(to.z - p.pos.z));
        let speed = p.speed();
        // (it steers with A/D toward the line ahead: the look turns only the head)
        let off = seed::num::angle_delta(p.heading, p.yaw);
        let c = Controls {
            move_x: (off * 3.0).clamp(-1.0, 1.0),
            move_z: if arrived || speed > 28.0 {
                -1.0
            } else if speed < 6.0 {
                1.0
            } else {
                0.0
            },
            // slow, it poles: a stroke begun every three quarters of a second
            pole: !arrived && speed < 9.0 && step % 90 == 0,
            ..Controls::default()
        };
        p.step(dt, &c, &t);
        let now = match p.mode {
            Mode::Ski | Mode::Air => {
                crate::game::ski_intensity(p.speed(), t.normal(p.pos.x, p.pos.z).y)
            }
            Mode::Tumble(_) => 0.85,
            _ => 0.2,
        } + (p.pos.y / 1800.0).clamp(0.0, 1.0) * 0.12;
        let intensity = now.min(1.0);
        band.tell(
            &Moment {
                intensity,
                // and the danger, as the game sets it
                danger: crate::game::fall_danger(&p, &t),
                rest: arrived && p.speed() < 1.0,
                altitude: (p.pos.y / 1800.0).clamp(0.0, 1.0),
            },
            dt,
        );
        // (Three minutes play into the next song: it is waited for.)
        band.await_next();
        let buf = band.advance(dt);
        sound.extend_from_slice(&buf);
        window.extend_from_slice(&buf);
        (lo, hi) = (lo.min(band.bpm()), hi.max(band.bpm()));
        if (step + 1) % (10 * crate::game::RATE as usize) == 0 {
            let _ = writeln!(
                out,
                "{:3}  {:6.0}  {:5.2}  {:9.2}  {:7}  {:5.1}  {:8.1}",
                (step + 1) / crate::game::RATE as usize,
                p.speed() * 3.6,
                intensity,
                band.intensity(),
                band.section(),
                band.bpm(),
                measure::level(&window),
            );
            window.clear();
        }
    }
    // the largest step between neighbouring half-seconds of level, and the two sides
    let half = synth::play::SR as usize;
    let levels: Vec<f32> = sound.chunks(half).map(measure::level).collect();
    let jump = levels
        .windows(2)
        .enumerate()
        .skip(4)
        .map(|(i, w)| (w.iter().fold(0.0, |a: f32, b| b - a).abs(), i))
        .fold((0.0f32, 0usize), |a, b| if b.0 > a.0 { b } else { a });
    let peak = measure::peak(&sound);
    let sides = sound
        .as_chunks::<2>()
        .0
        .iter()
        .map(|[l, r]| (l - r).abs())
        .fold(0.0f32, f32::max);
    synth::play::wav::write(path, &sound).map_err(|e| e.to_string())?;
    let _ = writeln!(
        out,
        "tempo {lo:.1} to {hi:.1} bpm (the songs' own); peak {:.2}; left and right differ by up to {sides:.2}; the largest step between neighbouring half-seconds of level: {:.1} dB at {:.1} s",
        peak,
        jump.0,
        jump.1 as f32 * 0.5,
    );
    Ok(out)
}

/// `fjell --trial music`: ten songs in a row as fjell's band writes them
/// (world 7's), each in a line: its tempo, key, scale, length and form, and
/// who plays in each chair on what.
pub fn music() -> Result<String, String> {
    const KEYS: [&str; 12] = [
        "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
    ];
    let band = crate::music::band();
    let mut out = String::new();
    for seed in 7..17u64 {
        let m = band.write(seed)?;
        let key = KEYS.get(m.key.rem_euclid(12) as usize).copied();
        let _ = writeln!(
            out,
            "song {seed}: {:.0} bpm, {} {}, {:.0} s, {} bars",
            m.bpm,
            key.unwrap_or("?"),
            m.scale,
            m.seconds(),
            m.bars()
        );
        let form: Vec<String> = m
            .sections
            .iter()
            .map(|s| format!("{} {} ({:.2})", s.name, s.bars, s.energy))
            .collect();
        let _ = writeln!(out, "  form (bars, strength): {}", form.join(", "));
        for (chair, (player, on)) in band.players.iter().zip(&m.chairs).enumerate() {
            let _ = writeln!(out, "  chair {chair}: {}: {}", player.name, on.join(", "));
        }
    }
    Ok(out)
}
