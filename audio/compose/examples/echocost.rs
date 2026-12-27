//! Scratch: what one and two echoes more cost, on the heaviest songs there are.
use compose::pattern::lower::{RATE, Tapes, lower_with};
use compose::pattern::score::Score;
use compose::vau;
use std::sync::Mutex;
use std::time::Instant;
use synth::fx::{Echo, Send, Utility};
use synth::song::{Curve, Pair, Song, SongBuilder};

/// The score with an echo of their own on its first so many parts.
fn with(score: &Score, echoes: usize, tapes: &mut Tapes) -> Song {
    let tap = |s: &mut SongBuilder, sound: Pair, k: usize| -> Pair {
        if k >= echoes {
            return sound;
        }
        let send = s.add(Send::new());
        s.bind(send, Send::GAIN, Curve::constant(-10.0));
        s.wire(sound, send.pair());
        let echo = s.add(Echo::new());
        s.bind(echo, Echo::TIME, Curve::constant(0.25));
        s.bind(echo, Echo::FEEDBACK, Curve::constant(0.6));
        s.wire(send.pair(), echo.pair());
        let sum = s.add(Utility::new());
        s.wire(sound, sum.pair());
        s.wire(echo.pair(), sum.pair());
        sum.pair()
    };
    lower_with(score, Some(&tap), tapes).unwrap()
}

fn time(song: &Song, frames: usize) -> f64 {
    let t = Instant::now();
    let out = synth::mixer::render(song, frames, 2).unwrap();
    std::hint::black_box(out);
    t.elapsed().as_secs_f64()
}

fn main() {
    let rate = RATE as usize;
    // Which are the heaviest: twenty seconds of eight songs of each genre.
    let all: Vec<(&str, u64)> = compose::vau::GENRES
        .iter()
        .flat_map(|g| (0..8).map(|n| (*g, n)))
        .collect();
    let next = Mutex::new(all.into_iter());
    let found: Mutex<Vec<(f64, &str, u64)>> = Mutex::new(Vec::new());
    std::thread::scope(|s| {
        for _ in 0..std::thread::available_parallelism().map_or(2, usize::from) {
            s.spawn(|| {
                loop {
                    let Some((g, n)) = next.lock().unwrap().next() else {
                        break;
                    };
                    let score = vau::piece(g, n).unwrap().score;
                    let song = with(&score, 0, &mut Tapes::default());
                    let took = time(&song, 20 * rate);
                    found.lock().unwrap().push((took, g, n));
                }
            });
        }
    });
    let mut found = found.into_inner().unwrap();
    found.sort_by(|a, b| b.0.total_cmp(&a.0));
    println!(
        "ECHO heaviest: {:?}",
        found
            .iter()
            .take(10)
            .map(|f| (f.1, f.2, (f.0 * 100.0).round() / 100.0))
            .collect::<Vec<_>>()
    );
    let blocks = (16 * rate / 128) as f64;
    let (mut one, mut two) = (0.0, 0.0);
    for (_, g, n) in found.iter().take(10) {
        let score = vau::piece(g, *n).unwrap().score;
        let mut tapes = Tapes::default();
        let songs = [0, 1, 2].map(|k| with(&score, k, &mut tapes));
        let mut best = [f64::MAX; 3];
        for _ in 0..4 {
            for (b, s) in best.iter_mut().zip(&songs) {
                *b = b.min(time(s, 16 * rate));
            }
        }
        let us = best.map(|b| b * 1e6 / blocks);
        let more = [us[1] - us[0], us[2] - us[0]];
        println!(
            "ECHO {g} {n}: {:.1} us a block; one more {:+.2} ({:+.2} %), two {:+.2} ({:+.2} %)",
            us[0],
            more[0],
            100.0 * more[0] / us[0],
            more[1],
            100.0 * more[1] / us[0]
        );
        one += more[0] / us[0];
        two += more[1] / us[0];
    }
    println!(
        "ECHO in the middle of ten: one {:.2} %, two {:.2} %",
        10.0 * one,
        10.0 * two
    );
}
