//! The Prelude of Bach's first cello suite on the physical cello
//! ([`dsp::cello`]): a cellist who reads the notes, decides where each
//! lies and how the bow is shared out, and plays them on four strings, a
//! bridge and a body.
//!
//! ```text
//! cellist [OUT.wav] [--bars N] [--rehearse TIMES] [--dry] [--report] [--plan] [--ear]
//! ```

use std::process::ExitCode;

use dsp::cello::{Ask, Cellist};
use dsp::resample::Resampler;
use string_songs::GRID;
use string_songs::bach::{BARS, CHORD, I, level, loud, times};

/// The cello's own rate: twice the file's.
const OVER: usize = 2;
const RATE: f32 = dsp::SR;
/// The room: how long it rings (seconds), its size, and how much of it
/// the microphones hear beside the cello itself (dB).
const ROOM: (f32, f32, f32) = (1.3, 0.8, -9.0);

/// The piece as the score has it, for the cellist to read.
fn asks(bars: usize) -> Vec<Ask> {
    let at = times();
    let when = |k: usize| at.get(k).copied().unwrap_or(0.0);
    let mut asks = Vec::new();
    for (bar, row) in BARS.iter().enumerate().take(bars) {
        let mut step = 0;
        for &(len, pitch, how) in *row {
            let k = bar * GRID + step;
            let len = usize::from(len);
            let held = len >= 3;
            asks.push(Ask {
                slur: how == I,
                loud: level(loud(k)),
                accent: if step % 8 == 0 { 0.4 } else { 0.0 },
                vibrato: if held { 1.0 } else { 0.0 },
                ..Ask::new(when(k), when(k + len) - when(k), f32::from(pitch))
            });
            step += len;
        }
    }
    if bars > BARS.len() {
        // The last chord, rolled from its bass.
        let k = BARS.len() * GRID;
        let end = when(k + GRID);
        let starts = [when(k), when(k) + 0.22, when(k) + 0.36];
        for (i, (pitch, on)) in CHORD.into_iter().zip(starts).enumerate() {
            let until = starts.get(i + 1).copied().unwrap_or(end);
            asks.push(Ask {
                slur: i > 0,
                loud: level(loud(k)),
                accent: if i == 0 { 0.6 } else { 0.0 },
                vibrato: if i == 2 { 1.0 } else { 0.0 },
                ..Ask::new(on, until - on, pitch)
            });
        }
    }
    asks
}

/// How each note was played, as a teacher would mark it: whether its
/// string settled to one slip a period (a clean tone), how soon, and how
/// far from its pitch.
fn played(asks: &[Ask], lies: &[dsp::cello::Lies], felt: &[[(f32, bool); 4]]) {
    let rate = RATE * OVER as f32;
    let (mut clean, mut sharp, mut slow, mut total) = (0, 0, 0, 0);
    let mut late = Vec::new();
    let mut off = Vec::new();
    let mut kinds = [(0u32, 0u32, 0.0f32); 16];
    for (a, l) in asks.iter().zip(lies) {
        let s = usize::from(l.string);
        let (from, to) = ((a.at * f64::from(rate)) as usize, ((a.at + a.len) * f64::from(rate)) as usize);
        let Some(span) = felt.get(from..to.min(felt.len())) else {
            continue;
        };
        let hz = dsp::hz(a.pitch);
        let period = (rate / hz) as usize;
        // Whether it is well bowed, over each stretch of four periods.
        let per: Vec<bool> = span
            .chunks(4 * period)
            .filter(|c| c.len() == 4 * period)
            .map(|c| {
                let slipping: Vec<bool> = c.iter().map(|f| f.get(s).is_some_and(|f| f.1)).collect();
                dsp::cello::one_slip(&slipping, rate / hz)
            })
            .collect();
        let settled = per.iter().position(|p| *p);
        let after = settled.and_then(|k| per.get(k..)).unwrap_or(&[]);
        let good = after.iter().filter(|p| **p).count();
        total += 1;
        let is_clean = !after.is_empty() && good * 10 >= after.len() * 8;
        let kind = usize::from(a.slur) + 2 * usize::from(l.finger != 0);
        if let Some(k) = kinds.get_mut(4 * s + kind) {
            k.0 += 1;
            k.1 += u32::from(is_clean);
            k.2 += per.iter().filter(|p| **p).count() as f32 / per.len().max(1) as f32;
        }
        if is_clean {
            clean += 1;
            let ms = settled.unwrap_or(0) as f32 * 4.0 * period as f32 / rate * 1000.0;
            late.push(ms);
            if ms > 60.0 {
                slow += 1;
            }
        }
        // Its pitch, over its second half.
        let pull: Vec<f32> = span.iter().skip(span.len() / 2).map(|f| f.get(s).map_or(0.0, |f| f.0)).collect();
        let like = |lag: usize| -> f32 { pull.iter().zip(pull.iter().skip(lag)).map(|(x, y)| x * y).sum() };
        let (lo, hi) = ((rate / (hz * 1.06)) as usize, (rate / (hz / 1.06)) as usize + 1);
        if pull.len() > 3 * hi {
            let best = (lo..=hi).max_by(|x, y| like(*x).total_cmp(&like(*y))).unwrap_or(lo);
            let (x, y, z) = (like(best - 1), like(best), like(best + 1));
            let frac = 0.5 * (x - z) / (x - 2.0 * y + z).min(-1e-12);
            let cents = 1200.0 * (rate / (best as f32 + frac) / hz).log2();
            off.push(cents);
            if cents.abs() > 15.0 {
                sharp += 1;
            }
        }
    }
    for (i, (n, good, slips)) in kinds.iter().enumerate().filter(|k| k.1.0 > 0) {
        let names = ["own bow, open", "slurred, open", "own bow, stopped", "slurred, stopped"];
        println!("  string {} {:18}: {good:3} of {n:3} clean, well bowed {:.0}% of the time", i / 4, names.get(i % 4).copied().unwrap_or(""), 100.0 * slips / *n as f32);
    }
    late.sort_by(f32::total_cmp);
    off.sort_by(|x, y| x.abs().total_cmp(&y.abs()));
    let mid = |v: &[f32], q: f32| v.get(((v.len() as f32 - 1.0) * q) as usize).copied().unwrap_or(0.0);
    println!("notes {total}: clean tone (one slip a period) {clean}, of those slow to speak (over 60 ms) {slow}; speaks in {:.0} ms typically, {:.0} ms at worst tenth", mid(&late, 0.5), mid(&late, 0.9));
    println!("pitch: within {:.1} cents typically, {:.1} at worst tenth; over 15 cents off: {sharp}", mid(&off, 0.5).abs(), mid(&off, 0.9).abs());
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let out = (args.iter().find(|a| !a.starts_with("--") && a.ends_with(".wav")))
        .cloned()
        .unwrap_or_else(|| "cellist.wav".to_string());
    let bars = (args.iter().position(|a| a == "--bars"))
        .and_then(|i| args.get(i + 1)?.parse().ok())
        .unwrap_or(BARS.len() + 1);
    let asks = asks(bars);
    let times = (args.iter().position(|a| a == "--rehearse")).and_then(|i| args.get(i + 1)?.parse().ok()).unwrap_or(2);
    let (mut cellist, ear) = Cellist::rehearsed(RATE * OVER as f32, 1, &asks, times);
    if args.iter().any(|a| a == "--ear") {
        for (s, off) in ear.off.iter().enumerate() {
            println!("string {s}: {:?}", off.iter().take(13).map(|c| c.round() as i32).collect::<Vec<_>>());
        }
    }
    if args.iter().any(|a| a == "--plan") {
        for (a, l) in asks.iter().zip(cellist.lies()) {
            println!("{:8.3} {:5.1} string {} finger {} hand {}", a.at, a.pitch, l.string, l.finger, l.hand);
        }
    }
    let seconds = cellist.ends() + 4.0;
    let frames = (seconds * f64::from(RATE)) as usize;
    let mut down = [Resampler::<OVER>::new(), Resampler::<OVER>::new()];
    let mut samples = Vec::with_capacity(2 * frames);
    // What each string's bridge end and its hair did, for the report.
    let report = args.iter().any(|a| a == "--report");
    let mut felt: Vec<[(f32, bool); 4]> = Vec::new();
    for _ in 0..frames {
        for _ in 0..OVER {
            let heard = cellist.run();
            if report {
                let mut now = [(0.0, false); 4];
                for (s, f) in now.iter_mut().enumerate() {
                    let (_, slip, pull) = cellist.cello().felt(s);
                    *f = (pull, slip != 0.0);
                }
                felt.push(now);
            }
            for (d, h) in down.iter_mut().zip(heard) {
                d.push(h);
            }
        }
        samples.extend(down.iter().map(Resampler::down));
    }
    if report {
        played(&asks, cellist.lies(), &felt);
    }
    // The room the microphones stand in: small, and heard a little.
    if !args.iter().any(|a| a == "--dry") {
        let mut room = dsp::reverb::Reverb::with_room(RATE, ROOM.0, ROOM.1);
        let send = 10f32.powf(ROOM.2 / 20.0);
        for pair in samples.chunks_exact_mut(2) {
            if let [l, r] = pair {
                let [wl, wr] = dsp::Part::run(&mut room, [*l, *r]);
                (*l, *r) = (*l + send * wl, *r + send * wr);
            }
        }
    }
    let peak = samples.iter().fold(0.0f32, |m, v| m.max(v.abs())).max(1e-9);
    for s in &mut samples {
        *s *= 0.7 / peak;
    }
    match play::wav::write(std::path::Path::new(&out), &samples) {
        Ok(()) => {
            println!("{out}: {seconds:.1} s, peak {peak:.4} before it was set to 0.7");
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("{out}: {e}");
            ExitCode::FAILURE
        }
    }
}
