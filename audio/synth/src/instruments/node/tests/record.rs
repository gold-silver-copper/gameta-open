use super::*;
use crate::instruments::node::kit::{self, Drum, Kit, Stroke};
use dsp::Part as _;

fn band(x: &[f32], lo: f32, hi: f32) -> f32 {
    let r = RATE as f32;
    let mut f = [
        dsp::Biquad::highpass(r, lo, 0.707),
        dsp::Biquad::highpass(r, lo, 0.707),
        dsp::Biquad::lowpass(r, hi.min(0.45 * r), 0.707),
        dsp::Biquad::lowpass(r, hi.min(0.45 * r), 0.707),
    ];
    let y: Vec<f32> = x
        .iter()
        .map(|v| f.iter_mut().fold(*v, |a, b| b.run(a)))
        .collect();
    10.0 * (y.iter().map(|v| v * v).sum::<f32>() / y.len().max(1) as f32)
        .max(1e-20)
        .log10()
}

/// One bar of a break at 170 bpm on `kit`, through `c`: its mono first bar
/// and the second of quiet after it.
fn bar(kit_: kit::KitPreset, c: &crate::fx::record::Character) -> Vec<f32> {
    let mut s = SongBuilder::new(map());
    let k = s.add(Kit::new(kit_));
    let out = crate::fx::record::chain(&mut s, k.pair(), c);
    s.output_pair(out, [0, 1]);
    let six = 4_235i64;
    let pat: [(usize, Drum); 14] = [
        (0, Drum::Kick),
        (2, Drum::Kick),
        (4, Drum::Snare),
        (7, Drum::Snare),
        (9, Drum::Snare),
        (10, Drum::Kick),
        (12, Drum::Snare),
        (0, Drum::Hat),
        (2, Drum::Hat),
        (4, Drum::Hat),
        (6, Drum::Hat),
        (8, Drum::Hat),
        (10, Drum::Hat),
        (12, Drum::Hat),
    ];
    for (i, (st, d)) in pat.iter().enumerate() {
        s.note(
            k,
            note(i as u32 + 1, *st as i64 * six, six, Stroke::of(*d)).velocity(0.9),
        );
    }
    let out = play(&s.build().unwrap(), (16 * six) as usize + RATE as usize);
    out.chunks(2).map(|f| 0.5 * (f[0] + f[1])).collect()
}

fn features(m: &[f32]) -> Vec<f32> {
    let n = 16 * 4_235;
    let b = &m[..n];
    let bands = [
        (20.0, 120.0),
        (120.0, 600.0),
        (600.0, 2_000.0),
        (2_000.0, 6_000.0),
        (6_000.0, 12_000.0),
        (12_000.0, 20_000.0),
    ];
    let lv: Vec<f32> = bands.iter().map(|(lo, hi)| band(b, *lo, *hi)).collect();
    let total = 10.0
        * (b.iter().map(|v| v * v).sum::<f32>() / n as f32)
            .max(1e-20)
            .log10();
    let peak = 20.0
        * b.iter()
            .fold(0.0f32, |a, v| a.max(v.abs()))
            .max(1e-9)
            .log10();
    // (Its tail: the level 100 to 300 ms after the bar, against the bar.)
    let t = &m[n + 4_800..n + 14_400];
    let tail = (10.0
        * (t.iter().map(|v| v * v).sum::<f32>() / t.len() as f32)
            .max(1e-9)
            .log10())
    .max(-90.0)
        - total;
    // (Its floor: the quietest 5 ms of the bar, against the bar.)
    let floor = b
        .chunks(240)
        .map(|c| {
            (10.0
                * (c.iter().map(|v| v * v).sum::<f32>() / c.len() as f32)
                    .max(1e-9)
                    .log10())
            .max(-90.0)
        })
        .fold(f32::INFINITY, f32::min)
        - total;
    // (Held: the share of sounding samples equal to the one before, a
    // sampler's sample-and-hold, in percent.)
    let sounding: Vec<usize> = (1..n).filter(|i| b[*i].abs() > 1e-4).collect();
    let held = 100.0 * sounding.iter().filter(|i| b[**i] == b[**i - 1]).count() as f32
        / sounding.len().max(1) as f32;
    let mut f: Vec<f32> = lv.iter().map(|v| v - total).collect();
    f.extend([peak - total, tail, floor, held]);
    f
}

/// Every recording character is apart from every other at a break's first
/// bar: one bar of the stage kit's break through each, read for its band
/// shape (six bands against its level), its crest, its tail after the bar,
/// its floor between hits and its share of held samples (a sampler's), and
/// every two differ by an audible step in one of them at least: 2.5 dB of
/// band shape (rms over the six), 3 dB of crest, 10 dB of tail or of floor,
/// or 20 points of held samples.
#[test]
fn every_recording_character_is_apart_at_the_first_bar() {
    let all = crate::fx::record::CHARACTERS;
    let fs: Vec<Vec<f32>> = all.iter().map(|c| features(&bar(kit::STAGE, c))).collect();
    for i in 0..all.len() {
        for j in i + 1..all.len() {
            let (a, b) = (&fs[i], &fs[j]);
            let bands = ((0..6).map(|k| (a[k] - b[k]).powi(2)).sum::<f32>() / 6.0).sqrt();
            let apart = [
                bands / 2.5,
                (a[6] - b[6]).abs() / 3.0,
                (a[7] - b[7]).abs() / 10.0,
                (a[8] - b[8]).abs() / 10.0,
                (a[9] - b[9]).abs() / 20.0,
            ]
            .iter()
            .fold(0.0f32, |m, v| m.max(*v));
            assert!(
                apart >= 1.0,
                "{} and {}: {apart} apart",
                all[i].name,
                all[j].name
            );
        }
    }
}
