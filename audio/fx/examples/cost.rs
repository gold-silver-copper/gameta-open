//! What parts and effect nodes cost, per 64-frame quantum (reported, never
//! asserted). For each part: its constant-parameter path through `Driven`
//! against the same maths as a bare loop, and its path with every audio-rate
//! parameter moving each frame. Then the 4x oversampled amp and cab bus on two
//! inputs, a reverb's decay change, and a graph of six effects through the
//! engine.
//!
//! Run: `cargo run --release -p fx --example fx-cost`.

use dsp::filter::Mode;
use dsp::{Control, Driven, Frame, Io, Part};
use std::hint::black_box;
use std::time::Instant;

const Q: usize = 64;
const RATE: f32 = 48_000.0;
const WARM: usize = 2_000;
const RUNS: usize = 20_000;
/// Quanta timed at once for one part's sample (the clock's resolution is
/// tens of nanoseconds), the time divided by them.
const BATCH: usize = 16;

/// Median, p99.9 and max of `t`, in microseconds.
fn stats(mut t: Vec<f64>) -> (f64, f64, f64) {
    t.sort_by(f64::total_cmp);
    let at = |q: f64| {
        let i = (t.len().saturating_sub(1) as f64 * q) as usize;
        t.get(i).copied().unwrap_or(0.0)
    };
    (at(0.5), at(0.999), at(1.0))
}

/// The first channel of the first frame of `buf`.
fn first<F: Frame>(buf: &[F]) -> f32 {
    buf.first().map_or(0.0, |f| f.channel(0))
}

/// A frame of noise.
fn noise<F: Frame>(white: &mut dsp::White) -> F {
    F::from_fn(|_| 0.3 * white.sample())
}

/// The loop a caller writes by hand: the part run over a slice of frames,
/// keyed off itself, its signal kept.
#[inline(never)]
fn bare_loop<P: Part>(part: &mut P, frames: &mut [P::Frame], levels: &mut [f32]) {
    for (x, level) in frames.iter_mut().zip(levels.iter_mut()) {
        *x = part.run(*x);
        if P::SIGNAL.is_some() {
            *level = part.signal();
        }
    }
}

/// One part's three paths, timed in turn a batch of quanta at a time (so
/// drift hits all alike); reports the medians per quantum.
fn part<P: Part>(name: &str, make: impl Fn() -> P, values: &[f32]) {
    // (Each made and set through `black_box`, so no path is compiled for
    // the settings this example happens to use: a song's come at run time.)
    let mut bare = black_box(make());
    bare.clock(0);
    bare.set(black_box(values));
    let mut driven = Driven::new(black_box(make()));
    let mut moving = Driven::new(black_box(make()));
    let values = black_box(values);
    let constants: Vec<Control<'_>> = values.iter().map(|v| Control::Constant(*v)).collect();
    let table = P::PARAMS;
    let sweeps: Vec<Vec<f32>> = table
        .slice()
        .iter()
        .zip(values)
        .map(|(p, v)| match p.rate {
            dsp::Rate::Audio => (0..BATCH * Q)
                .map(|t| p.lo + (p.hi - p.lo) * (0.5 + 0.5 * (t as f32 * 0.001).sin()))
                .collect(),
            dsp::Rate::Block => vec![*v; BATCH * Q],
        })
        .collect();
    let mut state = dsp::White::new(22);
    let mut times = [Vec::new(), Vec::new(), Vec::new()];
    let mut sum = 0.0f32;
    let runs = (WARM + RUNS) / BATCH;
    for k in 0..runs {
        let input: Vec<[P::Frame; Q]> = (0..BATCH)
            .map(|_| std::array::from_fn(|_| noise(&mut state)))
            .collect();
        let mut bufs = input.clone();
        let mut levels = [0.0f32; Q];
        let t0 = Instant::now();
        for buf in bufs.iter_mut() {
            bare_loop(&mut bare, buf, &mut levels);
        }
        let t1 = Instant::now();
        sum += levels.iter().sum::<f32>() + bufs.iter().map(|b| first(b)).sum::<f32>();
        let mut bufs = input.clone();
        let mut levels = [0.0f32; Q];
        let t2 = Instant::now();
        for (b, buf) in bufs.iter_mut().enumerate() {
            let io = Io {
                frames: buf,
                key: None,
                signal: P::SIGNAL.map(|_| &mut levels[..]),
                onsets: std::iter::empty(),
            };
            driven.process(((k * BATCH + b) * Q) as u64, io, &constants);
        }
        let t3 = Instant::now();
        sum += levels.iter().sum::<f32>() + bufs.iter().map(|b| first(b)).sum::<f32>();
        let mut bufs = input;
        let t4 = Instant::now();
        for (b, buf) in bufs.iter_mut().enumerate() {
            let at = b * Q;
            let c: Vec<Control<'_>> = sweeps
                .iter()
                .zip(table.slice())
                .map(|(s, p)| match p.rate {
                    dsp::Rate::Audio => Control::Signal(s.get(at..at + Q).unwrap_or(&[])),
                    dsp::Rate::Block => Control::Constant(s.get(at).copied().unwrap_or(0.0)),
                })
                .collect();
            moving.process(((k * BATCH + b) * Q) as u64, Io::new(buf), &c);
        }
        let t5 = Instant::now();
        sum += bufs.iter().map(|b| first(b)).sum::<f32>();
        if k * BATCH >= WARM {
            let per = |a: Instant, b: Instant| (b - a).as_secs_f64() * 1e6 / BATCH as f64;
            times[0].push(per(t0, t1));
            times[1].push(per(t2, t3));
            times[2].push(per(t4, t5));
        }
    }
    black_box(sum);
    let [b, d, m] = times.map(|t| stats(t).0);
    println!(
        "{name:<14} bare {b:7.3} us  constant {d:7.3} us ({:+5.1} %)  audio-rate {m:7.3} us",
        100.0 * (d / b - 1.0)
    );
}

fn main() {
    println!("per 64-frame quantum, medians over {RUNS} quanta");
    let r = RATE;
    let d = |t: dsp::Table| t.slice().iter().map(|p| p.default).collect::<Vec<f32>>();
    part(
        "biquad",
        || dsp::Biquad::new(Mode::Lowpass, r),
        &d(dsp::Biquad::TABLE),
    );
    part("one-pole", || dsp::OnePole::new(r, 500.0), &[500.0]);
    part("svf", || dsp::Svf::new(r, 500.0, 1.0), &[500.0, 2.0]);
    part(
        "ladder",
        || dsp::Ladder::new(r, 800.0, 0.5),
        &[800.0, 0.7, 2.0],
    );
    part(
        "diode ladder",
        || dsp::DiodeLadder::new(r, 800.0, 0.5),
        &[800.0, 0.7, 2.0],
    );
    part("adaa tanh", dsp::AdaaTanh::default, &[]);
    part("echo", || dsp::Echo::new(r), &d(dsp::Echo::TABLE));
    part("reverb", || dsp::Reverb::new(r), &d(dsp::Reverb::TABLE));
    part(
        "compressor",
        || dsp::Compressor::new(r),
        &d(dsp::Compressor::TABLE),
    );
    part("limiter", || dsp::Limiter::new(r), &d(dsp::Limiter::TABLE));
    part("tape", || dsp::Tape::new(r), &[0.6]);
    part("dust", || dsp::Dust::new(r), &[12.0, -24.0, -54.0]);
    part("amp (4x)", || dsp::Amp::new(r), &d(dsp::Amp::TABLE));
    part("cab", || dsp::Cab::new(r), &d(dsp::Cab::TABLE));
    part("gate", || dsp::Gate::new(r), &d(dsp::Gate::TABLE));
    part(
        "follower",
        || dsp::Follower::new(r),
        &d(dsp::Follower::TABLE),
    );
    part("ducker", || dsp::Ducker::new(r), &d(dsp::Ducker::TABLE));
    part("drive (2x)", || dsp::Drive::new(r), &d(dsp::Drive::TABLE));
    part(
        "drive dry twin",
        || dsp::DriveDry::new(r),
        &d(dsp::Drive::TABLE),
    );
    part(
        "drive, wet/dry",
        || dsp::WetDry::new(dsp::Drive::new(r)),
        &d(<dsp::WetDry<dsp::Drive> as Part>::PARAMS),
    );
    part("width", || dsp::Width::new(r), &d(dsp::Width::TABLE));
    part("crush", || dsp::Crush::new(r), &d(dsp::Crush::TABLE));
    part("utility", dsp::Utility::default, &d(dsp::Utility::TABLE));
    part(
        "ensemble",
        || dsp::Ensemble::new(r),
        &d(dsp::Ensemble::TABLE),
    );
    part("chorus", || dsp::Chorus::new(r), &d(dsp::Chorus::TABLE));
    part("phaser", || dsp::Phaser::new(r), &d(dsp::Phaser::TABLE));
    part(
        "master",
        || dsp::master(r),
        &dsp::MasterSettings {
            drive: 0.5,
            ..dsp::MasterSettings::BAND
        }
        .values(),
    );
    bus();
    decay();
    graph();
}

/// Spike C's case: two active inputs into a shared stereo 4x amp and cab,
/// plus the dry path, per quantum.
fn bus() {
    let mut rig = dsp::Stereo::new(|| dsp::Series(dsp::Amp::new(RATE), dsp::Cab::new(RATE)));
    let v: Vec<f32> = dsp::Voicing::HEAVY.values().to_vec();
    rig.set(&v);
    let mut state = dsp::White::new(7);
    let mut t = Vec::new();
    let mut sum = 0.0;
    for k in 0..WARM + RUNS {
        let input: [[f32; 2]; Q] = std::array::from_fn(|_| noise(&mut state));
        let t0 = Instant::now();
        for x in input {
            let [a, b] = rig.run(x);
            let [l, r] = x;
            sum += a + b + l + r;
        }
        if k >= WARM {
            t.push(t0.elapsed().as_secs_f64() * 1e6);
        }
    }
    black_box(sum);
    let (m, p, x) = stats(t);
    println!(
        "4x amp and cab bus, two inputs and dry: median {m:.2} us, p99.9 {p:.2}, max {x:.2} (spike C: 96 us)"
    );
}

/// A reverb's decay changed: the change, then the quantum after it.
fn decay() {
    let mut room = dsp::Reverb::new(RATE);
    let mut state = dsp::White::new(9);
    for _ in 0..2_000 {
        for _ in 0..Q {
            room.run(noise(&mut state));
        }
    }
    let (mut change, mut quantum) = (Vec::new(), Vec::new());
    let mut sum = 0.0;
    for k in 0..RUNS {
        let decay = if k % 2 == 0 { 1.5 } else { 2.5 };
        let t0 = Instant::now();
        room.set(&[decay, 0.3, 0.8, 0.0, 0.5, 200.0, 0.0, 1.0]);
        let t1 = Instant::now();
        for _ in 0..Q {
            let [l, _] = room.run(noise(&mut state));
            sum += l;
        }
        let t2 = Instant::now();
        change.push((t1 - t0).as_secs_f64() * 1e6);
        quantum.push((t2 - t0).as_secs_f64() * 1e6);
    }
    black_box(sum);
    let (c, cp, cx) = stats(change);
    let (q, qp, qx) = stats(quantum);
    println!(
        "reverb decay change: {c:.3} us (p99.9 {cp:.3}, max {cx:.3}); with its quantum {q:.2} us (p99.9 {qp:.2}, max {qx:.2})"
    );
}

#[path = "shared/band.rs"]
mod band;

/// The six cases of the graph proof through the engine, each alone and all
/// together, per quantum.
fn graph() {
    let mut songs = band::cases(RATE as u32);
    songs.push(("all six", band::song(RATE as u32)));
    for (name, song) in songs {
        let Ok(song) = song else {
            eprintln!("{name}: refused");
            continue;
        };
        let Ok((mut host, mut engine)) = mixer::Host::new(&mixer::Config::default()) else {
            eprintln!("no engine");
            return;
        };
        if host
            .seek_at(&song, song::EngineFrame(0), song::SongFrame(0))
            .is_err()
        {
            eprintln!("{name}: refused by the host");
            continue;
        }
        let mut t = Vec::new();
        let mut sum = 0.0;
        // (The band is four bars, 1500 quanta: it is played over and over
        // from its start.)
        for k in 0..WARM + RUNS {
            if k % 1_500 == 0 && k > 0 {
                let at = song::EngineFrame((k * Q) as u64);
                if host.seek_at(&song, at, song::SongFrame(0)).is_err() {
                    host.drain();
                }
            }
            let t0 = Instant::now();
            let b = engine.step();
            sum += b.first().and_then(|c| c.first()).copied().unwrap_or(0.0);
            if k >= WARM {
                t.push(t0.elapsed().as_secs_f64() * 1e6);
            }
            host.drain();
        }
        black_box(sum);
        let (m, p, x) = stats(t);
        println!(
            "graph, {name}: median {m:.2} us, p99.9 {p:.2}, max {x:.2} per quantum (1333.3 us of real time)"
        );
    }
}
