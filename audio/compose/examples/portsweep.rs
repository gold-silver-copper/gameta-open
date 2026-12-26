//! Bench only (never merged): how far a bow may let up between two notes of
//! one pitch before the string goes to its octave, on every size.
use dsp::cello::{Ask, Cellist, STRINGS, Size};

const RATE: f32 = 88_200.0;

struct Join {
    octave: f32,
    dip: f32,
    swell: f32,
}

fn db(x: &[f32]) -> f32 {
    10.0 * (x.iter().map(|v| v * v).sum::<f32>() / x.len().max(1) as f32 + 1e-14).log10()
}

fn joins(size: &Size, seed: u32, string: usize, up: f32, louds: [f32; 3], held: bool) -> Vec<Join> {
    let pitch = size.midi(string) + up;
    let one = |at: f64, len: f64, loud: f32, slur: bool| Ask {
        slur,
        loud,
        vibrato: 0.5,
        string: Some(string as u8),
        ..Ask::new(at, len, pitch)
    };
    let asks = if held {
        vec![one(0.2, 2.4, louds[0], false)]
    } else {
        vec![one(0.2, 0.8, louds[0], false), one(1.0, 0.8, louds[1], true), one(1.8, 0.8, louds[2], true)]
    };
    let mut p = Cellist::of(size, RATE, seed, &asks);
    let frames = (2.6 * RATE) as usize;
    let (mut heard, mut goes) = (Vec::with_capacity(frames), Vec::with_capacity(frames));
    let period = RATE / dsp::hz(pitch);
    let (mut stuck, mut was) = (period, false);
    for _ in 0..frames {
        heard.push(p.run()[0]);
        let slides = p.cello().felt(string).1 != 0.0;
        let new = slides && !was && stuck > 0.05 * period;
        stuck = if slides { 0.0 } else { stuck + 1.0 };
        was = slides;
        goes.push(new);
    }
    let at = |t: f32| (t * RATE) as usize;
    [1.0f32, 1.8]
        .into_iter()
        .map(|on| {
            // (The longest stretch it lets go over 1.4 times a period.)
            let wide = (6.0 * period).max(0.03 * RATE) as usize;
            let step = at(0.01);
            let (mut run, mut most) = (0, 0);
            let mut k = at(on - 0.1);
            while k + wide < at(on + 0.6) {
                let n = goes[k..k + wide].iter().filter(|g| **g).count() as f32;
                run = if n * period / wide as f32 > 1.4 { run + 1 } else { 0 };
                most = most.max(run);
                k += step;
            }
            let win = |a: f32, b: f32| -> Vec<f32> {
                (0..((b - a) / 0.01) as usize)
                    .map(|j| db(&heard[at(on + a + 0.01 * j as f32)..at(on + a + 0.01 * j as f32 + 0.04)]))
                    .collect()
            };
            let mean = |v: &[f32]| v.iter().sum::<f32>() / v.len() as f32;
            let before = mean(&win(-0.32, -0.16));
            let low = win(-0.12, 0.1).into_iter().fold(f32::MAX, f32::min);
            let high = win(0.0, 0.3).into_iter().fold(f32::MIN, f32::max);
            Join { octave: most as f32 * 0.01, dip: before - low, swell: high - low }
        })
        .collect()
}

fn main() {
    let depths = [0.3f32, 0.4, 0.5, 0.6, 0.75, 9.0];
    let work: Vec<(usize, usize)> = (0..Size::ALL.len()).flat_map(|s| (0..depths.len()).map(move |d| (s, d))).collect();
    let next = std::sync::atomic::AtomicUsize::new(0);
    std::thread::scope(|scope| {
        for _ in 0..4 {
            scope.spawn(|| loop {
                let k = next.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                let Some((s, d)) = work.get(k).copied() else { return };
                let (mut size, depth) = (Size::ALL[s], depths[d]);
                let held = depth > 1.0;
                if !held {
                    size.player.dips = depth;
                }
                for string in 0..STRINGS {
                    let mut all = Vec::new();
                    for louds in [[-2.2, -3.6, -3.1], [-9.0, -10.0, -9.0], [2.0, 0.0, 1.0]] {
                        for up in [0.0, 2.0, 7.0, 12.0] {
                            for seed in [1, 2, 4] {
                                all.extend(joins(&size, seed, string, up, louds, held));
                            }
                        }
                    }
                    let n = all.len() as f32;
                    let share = |t: f32| 100.0 * all.iter().filter(|j| j.octave > t).count() as f32 / n;
                    let mut dips: Vec<f32> = all.iter().map(|j| j.dip).collect();
                    let mut swells: Vec<f32> = all.iter().map(|j| j.swell).collect();
                    dips.sort_by(f32::total_cmp);
                    swells.sort_by(f32::total_cmp);
                    let q = |v: &[f32], p: f32| v[(p * (v.len() - 1) as f32) as usize];
                    println!(
                        "SWEEP {} dips {depth} string {string} octave>50ms {:.0}% >150ms {:.0}% dip {:.1} ({:.1}..{:.1}) swell {:.1} ({:.1}..{:.1})",
                        size.name, share(0.05), share(0.15),
                        q(&dips, 0.5), q(&dips, 0.1), q(&dips, 0.9), q(&swells, 0.5), q(&swells, 0.1), q(&swells, 0.9)
                    );
                }
            });
        }
    });
}
