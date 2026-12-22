//! The Prelude of Bach's first cello suite on the physical cello
//! ([`dsp::cello`]): a cellist who reads the notes, decides where each
//! lies and how the bow is shared out, and plays them on four strings, a
//! bridge and a body. Or on another of the cello's family
//! ([`dsp::cello::Size`]), by a player with that size's hand and bow, the
//! piece moved to where it sits on those strings as it sits on a cello's:
//! a twelfth up on the violin (in D), an octave up on the viola, a fifth
//! down on the double bass (in C, its lowest note the F over the open E),
//! where it is also played half as slowly again.
//!
//! ```text
//! cellist [OUT.wav] [--size violin|viola|cello|bass] [--shift SEMITONES] [--bars N]
//!         [--rehearse TIMES] [--dry] [--report] [--plan] [--ear]
//!         [--plain X] [--place X] [--weight X] [--bite X] [--rise X]
//!         [--slow X] [--seed N] [--ring X] [--top X] [--ribbon X]
//! ```
//!
//! `--plain` to `--rise` try the player's bow at other figures than the
//! size's own ([`dsp::cello::Playing`]); `--slow` plays the piece that many
//! times as slowly; `--seed` is another instrument and another pair of
//! hands; `--ring`, `--top` and `--ribbon` try strings that ring that many
//! times as long at 2 kHz and keep their top that many times as high, and
//! hair that many times as wide.

use std::process::ExitCode;

use dsp::cello::{Ask, Cellist, Size};
use dsp::resample::Resampler;
use string_songs::GRID;
use string_songs::bach::{BARS, CHORD, I, level, loud, times};

/// The cello's own rate: twice the file's.
const OVER: usize = 2;
const RATE: f32 = dsp::SR;
/// The room: how long it rings (seconds), its size, and how much of it
/// the microphones hear beside the cello itself (dB).
const ROOM: (f32, f32, f32) = (1.3, 0.8, -9.0);

/// How many semitones the piece is moved to sit on an instrument of
/// `size`.
fn moved(size: &Size) -> f32 {
    match size.name {
        "violin" => 19.0,
        "viola" => 12.0,
        "bass" => -7.0,
        _ => 0.0,
    }
}

/// The piece as the score has it, moved `shift` semitones and played
/// `slow` times as slowly, for the cellist to read.
fn asks(bars: usize, shift: f32, slow: f64) -> Vec<Ask> {
    let at = times();
    let when = |k: usize| slow * at.get(k).copied().unwrap_or(0.0);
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
                ..Ask::new(when(k), when(k + len) - when(k), f32::from(pitch) + shift)
            });
            step += len;
        }
    }
    if bars > BARS.len() {
        // The last chord, rolled from its bass.
        let k = BARS.len() * GRID;
        let end = when(k + GRID);
        let starts = [when(k), when(k) + slow * 0.22, when(k) + slow * 0.36];
        for (i, (pitch, on)) in CHORD.into_iter().zip(starts).enumerate() {
            let until = starts.get(i + 1).copied().unwrap_or(end);
            asks.push(Ask {
                slur: i > 0,
                loud: level(loud(k)),
                accent: if i == 0 { 0.6 } else { 0.0 },
                vibrato: if i == 2 { 1.0 } else { 0.0 },
                ..Ask::new(on, until - on, pitch + shift)
            });
        }
    }
    asks
}

/// How each note was played, as a teacher would mark it: whether its
/// string settled to one slip a period (a clean tone), how soon, and how
/// far from its pitch.
fn played(asks: &[Ask], lies: &[dsp::cello::Lies], felt: &[[(f32, bool, bool); 4]]) {
    let rate = RATE * OVER as f32;
    let (mut clean, mut sharp, mut slow, mut total) = (0, 0, 0, 0);
    let mut pitched: [Vec<f32>; 4] = Default::default();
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
            if let Some(p) = pitched.get_mut(s) {
                p.push(cents);
            }
            if cents.abs() > 15.0 {
                sharp += 1;
            }
        }
    }
    // How often the note's string lets go of the hair, a period, by how
    // long into the note (1: well bowed; more: it whistles or scratches;
    // less: it is held too long, a creak).
    let mut rates = [(0.0f32, 0.0f32); 8];
    let mut notes_rate = Vec::new();
    let mut by = [(0u32, 0u32, 0u32); 16];
    let mut by_loud = [(0u32, 0u32); 6];
    for (a, l) in asks.iter().zip(lies) {
        let s = usize::from(l.string);
        let (from, to) = ((a.at * f64::from(rate)) as usize, ((a.at + a.len) * f64::from(rate)) as usize);
        let Some(span) = felt.get(from..to.min(felt.len())) else {
            continue;
        };
        let period = rate / dsp::hz(a.pitch);
        let mend = (0.05 * period) as usize;
        let (mut stuck_for, mut slipping) = (mend + 1, false);
        let bin = (0.03 * rate) as usize;
        let (mut late_starts, mut late_n) = (0.0f32, 0.0f32);
        for (i, f) in span.iter().enumerate() {
            let k = (i / bin).min(7);
            if f.get(s).is_some_and(|f| f.1) {
                if !slipping && stuck_for > mend {
                    if let Some(r) = rates.get_mut(k) {
                        r.0 += 1.0;
                    }
                    if i >= span.len() / 3 {
                        late_starts += 1.0;
                    }
                }
                (slipping, stuck_for) = (true, 0);
            } else {
                stuck_for += 1;
                slipping = false;
            }
            if let Some(r) = rates.get_mut(k) {
                r.1 += 1.0 / period;
            }
            if i >= span.len() / 3 {
                late_n += 1.0 / period;
            }
        }
        notes_rate.push(late_starts / late_n.max(1e-6));
        let key = 4 * s + usize::from(a.slur) + 2 * usize::from(l.finger != 0);
        if let Some(b) = by.get_mut(key) {
            b.0 += 1;
            b.1 += u32::from(late_starts / late_n.max(1e-6) >= 1.3);
            b.2 += u32::from((late_starts / late_n.max(1e-6) - 1.0).abs() < 0.08);
        }
        let lk = (((a.loud + 6.0) / 3.0).max(0.0) as usize).min(5);
        if let Some(b) = by_loud.get_mut(lk) {
            b.0 += 1;
            b.1 += u32::from(late_starts / late_n.max(1e-6) >= 1.3);
        }
    }
    let line: Vec<String> = rates.iter().map(|r| format!("{:.2}", r.0 / r.1.max(1e-6))).collect();
    println!("  lettings-go a period, each 30 ms into a note: {}", line.join(" "));
    for (i, b) in by.iter().enumerate().filter(|b| b.1.0 > 0) {
        let names = ["own bow, open", "slurred, open", "own bow, stopped", "slurred, stopped"];
        println!("    string {} {:17}: {:3} notes, {:3} well bowed, {:3} scratch", i / 4, names.get(i % 4).copied().unwrap_or(""), b.0, b.2, b.1);
    }
    println!("    scratch by loudness (3 dB steps from -6): {by_loud:?}");
    let well = notes_rate.iter().filter(|r| (**r - 1.0).abs() < 0.08).count();
    let scratch = notes_rate.iter().filter(|r| **r >= 1.3).count();
    let creak = notes_rate.iter().filter(|r| **r <= 0.7).count();
    println!("  over each note's last two thirds: {well} of {} within 0.08 of one a period; {scratch} at 1.3 or more (whistle, scratch); {creak} at 0.7 or less (creak)", notes_rate.len());
    for (i, (n, good, slips)) in kinds.iter().enumerate().filter(|k| k.1.0 > 0) {
        let names = ["own bow, open", "slurred, open", "own bow, stopped", "slurred, stopped"];
        println!("  string {} {:18}: {good:3} of {n:3} clean, well bowed {:.0}% of the time", i / 4, names.get(i % 4).copied().unwrap_or(""), 100.0 * slips / *n as f32);
    }
    late.sort_by(f32::total_cmp);
    off.sort_by(|x, y| x.abs().total_cmp(&y.abs()));
    let mid = |v: &[f32], q: f32| v.get(((v.len() as f32 - 1.0) * q) as usize).copied().unwrap_or(0.0);
    println!("notes {total}: clean tone (one slip a period) {clean}, of those slow to speak (over 60 ms) {slow}; speaks in {:.0} ms typically, {:.0} ms at worst tenth", mid(&late, 0.5), mid(&late, 0.9));
    for (s, p) in pitched.iter_mut().enumerate().filter(|p| !p.1.is_empty()) {
        p.sort_by(f32::total_cmp);
        let far = p.iter().filter(|c| c.abs() > 15.0).count();
        println!("  string {s}: {:3} notes, {far:3} over 15 cents off; a tenth of them under {:+.1} cents, half under {:+.1}, a tenth over {:+.1}", p.len(), mid(p.as_slice(), 0.1), mid(p.as_slice(), 0.5), mid(p.as_slice(), 0.9));
    }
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
    let name = (args.iter().position(|a| a == "--size")).and_then(|i| args.get(i + 1));
    let Some(size) = name.map_or(Some(Size::CELLO), |n| Size::named(n)) else {
        eprintln!("--size: violin, viola, cello or bass");
        return ExitCode::FAILURE;
    };
    let (made, mut size) = (size, size);
    let given = |flag: &str| (args.iter().position(|a| a == flag)).and_then(|i| args.get(i + 1)?.parse::<f32>().ok());
    let own = size.player;
    let p = &mut size.player;
    (p.plain, p.place) = (given("--plain").unwrap_or(p.plain), given("--place").unwrap_or(p.place));
    (p.weight, p.bite) = (given("--weight").unwrap_or(p.weight), given("--bite").unwrap_or(p.bite));
    p.rise = given("--rise").map_or(p.rise, f64::from);
    // (A bassist takes the piece half as slowly again: a low string has
    // few periods in a sixteenth.)
    let slow = given("--slow").map_or(if size.name == "bass" { 1.5 } else { 1.0 }, f64::from);
    let seed = given("--seed").map_or(1, |s| s as u32);
    for s in &mut size.strings {
        s.ring.1 *= given("--ring").unwrap_or(1.0);
        s.top *= given("--top").unwrap_or(1.0);
    }
    size.ribbon *= given("--ribbon").unwrap_or(1.0);
    if size.strings != made.strings || size.ribbon != made.ribbon {
        println!("strings and hair of its own: ring at 2 kHz and top {:?}, hair {} m wide", size.strings.map(|s| (s.ring.1, s.top)), size.ribbon);
    }
    if slow != 1.0 || seed != 1 {
        println!("{slow} times as slowly; seed {seed}");
    }
    if size.player != own {
        let p = size.player;
        println!("a bow of its own: plain {}, place {}, weight {}, bite {}, rise {}", p.plain, p.place, p.weight, p.bite, p.rise);
    }
    let shift = (args.iter().position(|a| a == "--shift"))
        .and_then(|i| args.get(i + 1)?.parse().ok())
        .unwrap_or(moved(&size));
    let asks = asks(bars, shift, slow);
    let times = (args.iter().position(|a| a == "--rehearse")).and_then(|i| args.get(i + 1)?.parse().ok()).unwrap_or(2);
    let (mut cellist, ear) = Cellist::rehearsed_of(&size, RATE * OVER as f32, seed, &asks, times);
    if size != Size::CELLO || shift != 0.0 {
        println!("the {}, the piece moved {shift:+} semitones", size.name);
    }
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
    let trace: f32 = (args.iter().position(|a| a == "--trace")).and_then(|i| args.get(i + 1)?.parse().ok()).unwrap_or(0.0);
    let mut starts = [(0u32, false); 4];
    let mut felt_n = 0usize;
    let mut felt: Vec<[(f32, bool, bool); 4]> = Vec::new();
    for _ in 0..frames {
        for _ in 0..OVER {
            let heard = cellist.run();
            if trace > 0.0 && (felt_n as f32) < trace * RATE * OVER as f32 {
                let b = cellist.bow();
                let w = size.weight(b.angle, b.force);
                for (s, c) in starts.iter_mut().enumerate() {
                    let slip = cellist.cello().felt(s).1 != 0.0;
                    if slip && !c.1 {
                        c.0 += 1;
                    }
                    c.1 = slip;
                }
                if felt_n.is_multiple_of(441) {
                    println!("{:6.3} speed {:6.3} force {:5.2} place {:.3} angle {:5.2} | weight {:4.2} {:4.2} {:4.2} {:4.2} | lettings-go {} {} {} {}", felt_n as f32 / (RATE * OVER as f32), b.speed, b.force, b.place, b.angle / size.apart + 1.5, w[0], w[1], w[2], w[3], starts[0].0, starts[1].0, starts[2].0, starts[3].0);
                    for c in &mut starts {
                        c.0 = 0;
                    }
                }
            }
            felt_n += 1;
            if report {
                let mut now = [(0.0, false, false); 4];
                for (s, f) in now.iter_mut().enumerate() {
                    let (hair, slip, pull) = cellist.cello().felt(s);
                    *f = (pull, slip != 0.0, hair != 0.0);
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
        for [l, r] in samples.as_chunks_mut::<2>().0 {
            let [wl, wr] = dsp::Part::run(&mut room, [*l, *r]);
            (*l, *r) = (*l + send * wl, *r + send * wr);
        }
    }
    let peak = samples.iter().fold(0.0f32, |m, v| m.max(v.abs())).max(1e-9);
    for s in &mut samples {
        *s *= 0.7 / peak;
    }
    match synth::play::wav::write(std::path::Path::new(&out), &samples) {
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
