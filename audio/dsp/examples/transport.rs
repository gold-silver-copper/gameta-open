//! The transport's bench: the tables behind its laws, printed. How each
//! machine stops and starts, what a stop does to a pitch, where the head's
//! gap loss and bump are at each speed, how a tape saturates, how deep and
//! how fast each machine's wow is, how large the step at a start is, and
//! what it all costs.
//!
//! `--fault` plants one: the stop made instantaneous and the start a hard
//! edge (a butt splice). The two laws at the end are then broken, and say
//! so.

use dsp::read::{Sinc, cubic};
use dsp::transport::{
    Disc, Drive, FOLDED, Flaws, Format, Head, MOST_DRIVE, Motor, Oxide, Read, SLANT, Splice,
    Stylus, Transport,
};
use std::f32::consts::FRAC_1_SQRT_2;
use std::f64::consts::TAU;
use std::hint::black_box;
use std::time::Instant;

const RATE: f32 = 44_100.0;

/// The machines, each with the flaws and the format it comes with.
const MACHINES: [(&str, Drive, Flaws); 3] = [
    ("cassette", Drive::CASSETTE, Flaws::CASSETTE),
    ("reel", Drive::REEL, Flaws::REEL),
    ("turntable", Drive::TURNTABLE, Flaws::RECORD),
];

/// A stop takes at least this long from nine tenths of the speed to one
/// tenth: no machine sheds its momentum at once.
const LEAST_STOP: f32 = 0.02;
/// The largest step between two samples at a start from silence into a
/// loud tone at its crest, against the tone's own largest step.
const MOST_STEP: f32 = 1.05;

fn db(x: f32) -> f32 {
    20.0 * x.max(1e-12).log10()
}

/// The amplitude of the sine at `freq` in `x` (Goertzel's sum).
fn tone(x: &[f32], rate: f32, freq: f32) -> f32 {
    let turn = 2.0 * (TAU * f64::from(freq) / f64::from(rate)).cos();
    let (mut a, mut b) = (0.0, 0.0);
    for v in x {
        (a, b) = (f64::from(*v) + turn * a - b, a);
    }
    (2.0 * (a * a + b * b - turn * a * b).max(0.0).sqrt() / x.len().max(1) as f64) as f32
}

fn sine(rate: f32, freq: f32, n: usize) -> Vec<f32> {
    (0..n)
        .map(|i| (TAU * f64::from(freq) * i as f64 / f64::from(rate)).sin() as f32)
        .collect()
}

/// The second half of `x`: what is left when a start has settled.
fn late(x: &[f32]) -> &[f32] {
    x.get(x.len() / 2..).unwrap_or(&[])
}

/// The speed of `t` a sample, for `seconds`.
fn speeds(t: &mut Transport, seconds: f32) -> Vec<f32> {
    (0..(seconds * RATE) as usize)
        .map(|_| {
            t.run();
            t.speed()
        })
        .collect()
}

/// Seconds until `v` first is at or under `level`.
fn falls_to(v: &[f32], level: f32) -> f32 {
    v.iter().position(|s| *s <= level).unwrap_or(v.len()) as f32 / RATE
}

/// A machine's speed through a stop, from running (with the fault: at
/// once).
fn stop(drive: Drive, how: Motor, fault: bool) -> Vec<f32> {
    let mut t = Transport::new(RATE, drive, Flaws::NONE, 1).rolling();
    let mut v = speeds(&mut t, 0.05);
    t.motor(how);
    let n = (30.0 * RATE) as usize;
    if fault {
        v.extend(std::iter::repeat_n(0.0, 4096));
        return v;
    }
    for _ in 0..n {
        t.run();
        v.push(t.speed());
        if t.speed() <= 0.0 {
            break;
        }
    }
    v
}

fn stops_and_starts() {
    println!("STOPS AND STARTS (seconds; speeds as a share of the machine's own)");
    println!(
        "  machine     braked: to 50 %  to 10 %  to rest | power cut: to 50 %  to 10 %  to rest \
         | start: to 99.5 %  peak    within 0.3 % from | its motor alone"
    );
    for (name, drive, _) in MACHINES {
        let braked = stop(drive, Motor::Brake, false);
        let cut = stop(drive, Motor::Coast, false);
        let (b5, b1, b0) = (
            falls_to(&braked, 0.5) - 0.05,
            falls_to(&braked, 0.1) - 0.05,
            falls_to(&braked, 0.0) - 0.05,
        );
        let (c5, c1, c0) = (
            falls_to(&cut, 0.5) - 0.05,
            falls_to(&cut, 0.1) - 0.05,
            falls_to(&cut, 0.0) - 0.05,
        );
        let mut t = Transport::new(RATE, drive, Flaws::NONE, 1);
        t.motor(Motor::Run);
        let up = speeds(&mut t, 4.0 * drive.rise());
        let reached = up.iter().position(|s| *s >= 0.995).unwrap_or(up.len()) as f32 / RATE;
        let peak = up.iter().copied().fold(0.0, f32::max);
        let out = up.iter().rposition(|s| (s - 1.0).abs() >= 0.003);
        let settled = out.map_or(0.0, |i| (i + 1) as f32 / RATE);
        let rise = drive.rise();
        println!(
            "  {name:<10} {b5:>15.3} {b1:>8.3} {b0:>8.3} | {c5:>18.2} {c1:>8.2} {c0:>8.2} \
             | {reached:>16.3} {peak:>6.4} {settled:>18.3} | {rise:.3}"
        );
    }
    println!("  A STOP'S PITCH (semitones under the tape's own, through a braked stop)");
    for (name, drive, _) in MACHINES {
        let v = stop(drive, Motor::Brake, false);
        let whole = v.len().saturating_sub((0.05 * RATE) as usize);
        let fall: Vec<String> = [0.1f32, 0.25, 0.5, 0.75, 0.9]
            .iter()
            .map(|share| {
                let at = (0.05 * RATE) as usize + (share * whole as f32) as usize;
                let speed = v.get(at).copied().unwrap_or(0.0);
                let semis = 12.0 * speed.max(1e-6).log2();
                format!("{semis:>6.1}")
            })
            .collect();
        let fall = fall.join(" ");
        println!("  {name:<10} at 10, 25, 50, 75, 90 % of the stop: {fall}");
    }
}

/// How much of a steady tone at `hz` a head lets through, the tape
/// passing at `speed`.
fn through(head: &Head, rate: f32, hz: f32, speed: f32, seconds: f32) -> f32 {
    let mut head = head.clone();
    let n = (seconds * rate) as usize;
    let heard: Vec<f32> = (sine(rate, hz, n).iter())
        .map(|x| head.run(*x, speed))
        .collect();
    tone(late(&heard), rate, hz)
}

fn head() {
    let rate = 96_000.0;
    println!("THE GAP'S LOSS (the frequency it takes 3 dB from, Hz, at 96 kHz)");
    println!("  format (speed, gap)             tape speed: what the gap gives / measured");
    let wide = Format {
        gap: 6.0e-6,
        ..Format::CASSETTE
    };
    let formats = [
        ("cassette", Format::CASSETTE),
        ("cassette, a 6 micron gap", wide),
        ("reel at 19 cm/s", Format::REEL_19),
        ("reel at 38 cm/s", Format::REEL_38),
    ];
    for (name, format) in formats {
        let head = Head::new(rate, format, 1).quiet();
        let cells: Vec<String> = [0.25f32, 0.5, 1.0, 2.0]
            .iter()
            .map(|speed| {
                let given = format.gap_loss(*speed);
                if given > 0.25 * rate {
                    return format!("x{speed}: {given:.0} / over the band");
                }
                let whole = through(&head, rate, 300.0 * speed, *speed, 0.2);
                let (mut low, mut high) = (200.0f32, 0.45 * rate);
                for _ in 0..16 {
                    let mid = (low * high).sqrt();
                    if through(&head, rate, mid, *speed, 0.05) / whole > FRAC_1_SQRT_2 {
                        low = mid;
                    } else {
                        high = mid;
                    }
                }
                format!("x{speed}: {given:.0} / {low:.0}")
            })
            .collect();
        let cells = cells.join("   ");
        println!("  {name:<26} {cells}");
    }
    println!("THE HEAD'S BUMP (where it is loudest under 1 kHz, Hz, and how far over 1 kHz, dB)");
    for (name, format) in [("cassette", Format::CASSETTE), ("reel at 38 cm/s", Format::REEL_38)] {
        let head = Head::new(RATE, format, 1).quiet();
        let cells: Vec<String> = [0.5f32, 1.0, 2.0]
            .iter()
            .map(|speed| {
                let middle = through(&head, RATE, 1000.0, *speed, 0.5);
                let (at, most) = (0..160)
                    .map(|k| 12.0 * 2f32.powf(k as f32 / 24.0))
                    .map(|hz| (hz, through(&head, RATE, hz, *speed, 0.5)))
                    .fold((0.0, 0.0), |best, now| if now.1 > best.1 { now } else { best });
                let given = format.bump_at(*speed);
                let over = db(most) - db(middle);
                format!("x{speed}: said {given:.0}, found {at:.0} (+{over:.2} dB)")
            })
            .collect();
        let cells = cells.join("   ");
        println!("  {name:<16} {cells}");
    }
}

/// The first, second, third and fifth harmonics of what a tape gives of a
/// steady tone.
fn recorded(speed: f32, bias: f32, hz: f32, level: f32) -> [f32; 4] {
    let mut tape = Oxide::new(RATE, speed, 0.0, bias);
    let n = (0.5 * RATE) as usize;
    let heard: Vec<f32> = (sine(RATE, hz, n).iter())
        .map(|x| tape.run(level * x))
        .collect();
    [1.0f32, 2.0, 3.0, 5.0].map(|k| tone(late(&heard), RATE, hz * k))
}

fn saturation() {
    let speed = Format::CASSETTE.speed;
    println!("A TAPE'S CURVE (a 400 Hz tone on a cassette; dB re the level it saturates at)");
    println!("  in     | biased: out   2nd %   3rd %   5th % | half the bias: out   2nd %   3rd %");
    for k in -6..=2 {
        let level_db = k as f32 * 6.0;
        let level = 10f32.powf(level_db / 20.0);
        let [f, h2, h3, h5] = recorded(speed, 1.0, 400.0, level);
        let [uf, uh2, uh3, _] = recorded(speed, 0.5, 400.0, level);
        let (out, p2, p3, p5) = (db(f), 100.0 * h2 / f, 100.0 * h3 / f, 100.0 * h5 / f);
        let (uout, up2, up3) = (db(uf), 100.0 * uh2 / uf, 100.0 * uh3 / uf);
        println!(
            "  {level_db:>+6.1} | {out:>11.2} {p2:>7.4} {p3:>7.3} {p5:>7.3} \
             | {uout:>18.2} {up2:>7.4} {up3:>7.3}"
        );
    }
    println!("  THE TOP AGAINST THE BIAS (12 kHz against 400 Hz, a quiet tone, dB)");
    let tops: Vec<String> = [0.4f32, 0.6, 0.8, 1.0, 1.2, 1.4]
        .iter()
        .map(|bias| {
            let [high, ..] = recorded(speed, *bias, 12_000.0, 0.01);
            let [low, ..] = recorded(speed, *bias, 400.0, 0.01);
            let top = db(high) - db(low);
            format!("x{bias}: {top:+.2}")
        })
        .collect();
    let tops = tops.join("   ");
    println!("  bias {tops}");
    println!("  HIGHS AGAINST THE SPEED (how far a 6 kHz tone at -10 dB is squashed, dB)");
    let speeds = [
        ("2.38 cm/s", 0.5 * speed),
        ("4.76 cm/s", speed),
        ("19 cm/s", Format::REEL_19.speed),
        ("38 cm/s", Format::REEL_38.speed),
    ];
    for (name, speed) in speeds {
        let [quiet, ..] = recorded(speed, 1.0, 6000.0, 0.003);
        let [loud, ..] = recorded(speed, 1.0, 6000.0, 0.3);
        let squashed = db(quiet / 0.003) - db(loud / 0.3);
        println!("  {name:<10} {squashed:.2}");
    }
}

fn wow() {
    println!("WOW AND FLUTTER (a 3150 Hz tone read off each machine, 8 s)");
    println!(
        "  machine, its flaws         peak %  RMS %   | strongest sway: Hz (it turns at) \
         | once a turn, set %"
    );
    let all = [
        ("cassette, decent", Drive::CASSETTE, Flaws::CASSETTE),
        ("cassette, worn", Drive::CASSETTE, Flaws::WORN),
        ("reel", Drive::REEL, Flaws::REEL),
        ("turntable, hole 0.2 mm off", Drive::TURNTABLE, Flaws::RECORD),
    ];
    for (name, drive, flaws) in all {
        let mut t = Transport::new(RATE, drive, flaws, 1).rolling();
        let n = 8 * RATE as usize;
        let heard: Vec<f32> = (0..n)
            .map(|_| (TAU * 3150.0 * t.run().at / f64::from(RATE)).sin() as f32)
            .collect();
        // (Each cycle's frequency, between the places it rises through zero.)
        let rises: Vec<f32> = (heard.windows(2).enumerate())
            .filter_map(|(i, w)| match w {
                [a, b] if *a < 0.0 && *b >= 0.0 => Some(i as f32 + a / (a - b)),
                _ => None,
            })
            .collect();
        let hz: Vec<f32> = (rises.windows(2))
            .filter_map(|w| match w {
                [a, b] => Some(RATE / (b - a)),
                _ => None,
            })
            .collect();
        let middle = hz.iter().sum::<f32>() / hz.len().max(1) as f32;
        let sway: Vec<f32> = hz.iter().map(|f| f / middle - 1.0).collect();
        let peak = 100.0 * sway.iter().fold(0.0f32, |m, s| m.max(s.abs()));
        let power = sway.iter().map(|s| s * s).sum::<f32>() / sway.len().max(1) as f32;
        let rms = 100.0 * power.sqrt();
        // (From 0.3 Hz: under it is the tone's own slow beat with the rate.)
        let (at, _) = (6..=300)
            .map(|k| 0.05 * k as f32)
            .map(|f| (f, tone(&sway, middle, f)))
            .fold((0.0, 0.0), |best, now| if now.1 > best.1 { now } else { best });
        let turns = drive.turns();
        let set = 100.0 * flaws.once;
        println!(
            "  {name:<26} {peak:>6.3} {rms:>6.3}  | {at:>19.2} ({turns:.2}) | {set:>12.3}"
        );
    }
}

fn noise_and_tracing() {
    println!("HISS (dB RMS under the level the tape saturates at: the format's, and a head's)");
    let formats = [
        ("cassette", Format::CASSETTE),
        ("reel at 19 cm/s", Format::REEL_19),
        ("reel at 38 cm/s", Format::REEL_38),
    ];
    for (name, format) in formats {
        let mut head = Head::new(RATE, format, 7);
        let heard: Vec<f32> = (0..RATE as usize).map(|_| head.run(0.0, 1.0)).collect();
        let power = heard.iter().map(|v| v * v).sum::<f32>() / heard.len().max(1) as f32;
        let (said, found) = (format.hiss(), db(power.sqrt()));
        println!("  {name:<16} {said:>7.1} {found:>7.1}");
    }
    println!("TRACING (a 1 kHz tone's second harmonic, %, at the start and the end of a side)");
    for level in [0.125f32, 0.25, 0.5, 1.0] {
        let bent = |disc: Disc| {
            let mut stylus = Stylus::new(RATE, disc, 1).quiet();
            let n = RATE as usize / 2;
            let heard: Vec<f32> = (sine(RATE, 1000.0, n).iter())
                .map(|x| stylus.run(level * x, 1.0))
                .collect();
            100.0 * tone(late(&heard), RATE, 2000.0) / tone(late(&heard), RATE, 1000.0)
        };
        let (outer, inner) = (bent(Disc::OUTER), bent(Disc::INNER));
        let level_db = db(level);
        println!("  at {level_db:>+6.1} dB: {outer:>6.2} at 146 mm, {inner:>6.2} at 60 mm");
    }
}

/// A loud 1 kHz tone at its crest started from silence through `splice`,
/// the tape at `pitch` times its speed: the largest step between two
/// samples, and the tone's own largest step once it is all there (both
/// as shares of the peak).
fn step(splice: Splice, pitch: f32) -> (f32, f32) {
    let cut = (0.1 * RATE) as usize;
    let reel: Vec<f32> = (0..3 * cut)
        .map(|i| (TAU * 1000.0 * (i as f64 - cut as f64) / f64::from(RATE)).cos() as f32)
        .collect();
    let mut t = Transport::new(RATE, Drive::REEL, Flaws::NONE, 1);
    t.pitch(pitch);
    let mut t = t.rolling();
    t.seek(cut as f64 - 0.02 * f64::from(RATE));
    let heard: Vec<f32> = (0..(0.06 * RATE) as usize)
        .map(|_| {
            let Read { at, .. } = t.run();
            splice.share(at - cut as f64) * cubic(&reel, at)
        })
        .collect();
    let peak = heard.iter().fold(0.0f32, |m, v| m.max(v.abs())).max(1e-9);
    let most = |x: &[f32]| {
        (x.windows(2))
            .filter_map(|w| match w {
                [a, b] => Some((b - a).abs()),
                _ => None,
            })
            .fold(0.0, f32::max)
    };
    let own = most(heard.get(2 * heard.len() / 3..).unwrap_or(&[]));
    (most(&heard) / peak, own / peak)
}

/// The two laws the planted fault breaks; whether both held.
fn laws(fault: bool) -> bool {
    println!("EDGES (the largest step at a start from silence / the tone's own, of the peak)");
    let slanted = Splice::cut(RATE, Format::REEL_38, SLANT);
    let all = [
        ("a butt splice (none long)", Splice::of(0.0)),
        ("a millisecond", Splice::of(0.001 * f64::from(RATE))),
        ("a 2 mm track cut at 60 degrees, 38 cm/s", slanted),
    ];
    for (name, splice) in all {
        let ms = 1000.0 * splice.frames() as f32 / RATE;
        let ((own, its), (fast, faster)) = (step(splice, 1.0), step(splice, 2.0));
        println!(
            "  {name:<40} {ms:>5.2} ms: {own:.3} / {its:.3} at speed, \
             {fast:.3} / {faster:.3} at twice"
        );
    }
    println!(
        "THE LAWS{}",
        if fault {
            " (WITH THE FAULT PLANTED: the stop at once, the start a butt splice)"
        } else {
            ""
        }
    );
    let mut held = true;
    for (name, drive, _) in MACHINES {
        let v = stop(drive, Motor::Brake, fault);
        let rose = (v.windows(2)).any(|w| matches!(w, [a, b] if b > a));
        let glide = falls_to(&v, 0.1) - falls_to(&v, 0.9);
        let ok = !rose && glide >= LEAST_STOP;
        held &= ok;
        let word = if ok { "holds" } else { "BROKEN" };
        println!(
            "  a stop glides ({name}): from 90 % to 10 % in {glide:.4} s \
             (at least {LEAST_STOP}), rose: {rose}: {word}"
        );
    }
    let start = if fault {
        Splice::of(0.0)
    } else {
        Splice::of(0.001 * f64::from(RATE))
    };
    for pitch in [1.0f32, 2.0] {
        let (stepped, own) = step(start, pitch);
        let times = stepped / own.max(1e-9);
        let ok = times <= MOST_STEP;
        held &= ok;
        let word = if ok { "holds" } else { "BROKEN" };
        println!(
            "  a start steps no more than its tone (at {pitch} times the speed): {times:.3} \
             times the tone's own step (at most {MOST_STEP}): {word}"
        );
    }
    held
}

/// The loudest thing under a 9 kHz tone that a tape driven `drive` dB
/// over its saturation gives, against the tone (dB), at `rate`.
fn folded(rate: f32, drive: f32) -> f32 {
    let mut tape = Oxide::new(rate, Format::CASSETTE.speed, 0.0, 1.0);
    let n = (0.5 * rate) as usize;
    let level = 10f32.powf(drive / 20.0);
    let heard: Vec<f32> = (sine(rate, 9000.0, n).iter())
        .map(|x| tape.run(level * x))
        .collect();
    let own = tone(late(&heard), rate, 9000.0);
    let under = (1..=80)
        .map(|k| tone(late(&heard), rate, 100.0 * k as f32))
        .fold(0.0, f32::max);
    db(under / own.max(1e-12))
}

fn folding() {
    println!(
        "FOLDING (the loudest thing under a hard-driven 9 kHz tone, dB under the tone; \
         promised under {FOLDED} to {MOST_DRIVE} dB over)"
    );
    for rate in [44_100.0f32, 48_000.0, 96_000.0] {
        let cells: Vec<String> = [-6.0f32, 0.0, 6.0, 12.0, 18.0]
            .iter()
            .map(|drive| {
                let under = folded(rate, *drive);
                format!("{drive:+} dB: {under:.1}")
            })
            .collect();
        let cells = cells.join("   ");
        println!("  at {rate} Hz: {cells}");
    }
}

fn cost() {
    println!("COST (seconds of sound a second of one core, at 44.1 kHz)");
    let n = 20 * RATE as usize;
    let reel = sine(RATE, 440.0, RATE as usize);
    let sinc = Sinc::new();
    let timed = |name: &str, f: &mut dyn FnMut() -> f32| {
        let began = Instant::now();
        let mut sum = 0.0f32;
        for _ in 0..n {
            sum += f();
        }
        black_box(sum);
        let took = began.elapsed().as_secs_f32();
        let each = n as f32 / RATE / took.max(1e-9);
        println!("  {name:<58} {each:>8.0}");
    };
    let mut t = Transport::new(RATE, Drive::CASSETTE, Flaws::WORN, 1).rolling();
    timed("the transport alone", &mut || t.run().speed);
    let mut tape = Oxide::new(RATE, Format::CASSETTE.speed, 0.0, 1.0);
    let mut i = 0usize;
    timed("the tape recorded (biased)", &mut || {
        i = (i + 1) % reel.len();
        tape.run(reel.get(i).copied().unwrap_or(0.0))
    });
    let mut tape = Oxide::new(RATE, Format::CASSETTE.speed, 0.0, 0.5);
    timed("the tape recorded (half the bias: hysteresis)", &mut || {
        i = (i + 1) % reel.len();
        tape.run(reel.get(i).copied().unwrap_or(0.0))
    });
    let mut head = Head::new(RATE, Format::CASSETTE, 2);
    timed("a head", &mut || head.run(0.3, 1.0));
    let mut stylus = Stylus::new(RATE, Disc::INNER, 3);
    timed("a stylus", &mut || stylus.run(0.3, 1.0));
    let mut t = Transport::new(RATE, Drive::CASSETTE, Flaws::WORN, 1).rolling();
    let (mut left, mut right) = (
        Head::new(RATE, Format::CASSETTE, 2),
        Head::new(RATE, Format::CASSETTE, 3),
    );
    let long = reel.len() as f64;
    timed("a stereo play: transport, sinc read of two, two heads", &mut || {
        let read = t.run();
        let at = 1.2 * read.at % long;
        let both = [reel.as_slice(), reel.as_slice()];
        let [l, r] = sinc.read_all(both, at, 1.2 * f64::from(read.speed));
        left.run(l, read.speed) + right.run(r, read.speed)
    });
    let mut t = Transport::new(RATE, Drive::CASSETTE, Flaws::WORN, 1).rolling();
    let (mut left, mut right) = (
        Head::new(RATE, Format::CASSETTE, 2),
        Head::new(RATE, Format::CASSETTE, 3),
    );
    timed("a stereo play, the cubic reading", &mut || {
        let read = t.run();
        let at = 1.2 * read.at % long;
        left.run(cubic(&reel, at), read.speed) + right.run(cubic(&reel, at), read.speed)
    });
}

fn main() {
    let fault = std::env::args().any(|a| a == "--fault");
    stops_and_starts();
    head();
    saturation();
    wow();
    noise_and_tracing();
    folding();
    let held = laws(fault);
    cost();
    println!(
        "{}",
        if held {
            "every law holds"
        } else {
            "A LAW IS BROKEN"
        }
    );
}
