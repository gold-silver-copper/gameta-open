//! The low end on a bench: what a kick and a sub on one note lose to each
//! other as the phase between them is swept, and what each cure of
//! `dsp::lowend` leaves of that loss (reported, never asserted).
//!
//! The kick stands in for the gabber kick (a sine swept onto its note,
//! driven; the same sweep, hold and fall as its presets), the sub for the
//! 808 (a sine that drops into its note from 2.2 times it). The pair is
//! read as a track's teacher reads it: in the band they share, over a
//! window, the sum against the two powers added; and against the louder of
//! the two alone as they came.
//!
//! Run: `cargo run --release -p dsp --example lowend` for the whole
//! report, with `--against` for the planted fault alone (a sub started
//! half a turn from where the kick's tail is).

use dsp::Part;
use dsp::lowend::{
    Band, Cure, Listener, Lock, LowEnd, Reading, Sweep, Tuner, start_delay, start_phase,
};
use std::hint::black_box;
use std::time::Instant;

const RATE: f32 = 48_000.0;
/// The note the pair plays (Hz): an A.
const NOTE: f32 = 55.0;
/// An eighth note at 173 beats a minute (s): the window a teacher reads.
const EIGHTH: f64 = 60.0 / 173.0 / 2.0;
/// The phases a sweep is tried at.
const STEPS: u32 = 16;

/// A kick's sound: the gabber presets' numbers.
struct Sound {
    name: &'static str,
    high: f32,
    sweep: f32,
    hold: f32,
    decay: f32,
    drive: f32,
}

const fn sound(name: &'static str, high: f32, sweep: f32, hold: f32, fall: (f32, f32)) -> Sound {
    Sound {
        name,
        high,
        sweep,
        hold,
        decay: fall.0,
        drive: fall.1,
    }
}

const SOUNDS: [Sound; 7] = [
    sound("gabber", 600.0, 0.015, 0.12, (0.035, 8.0)),
    sound("hard", 900.0, 0.01, 0.2, (0.08, 4.0)),
    sound("boom", 180.0, 0.02, 0.4, (0.3, 1.2)),
    sound("punch", 220.0, 0.017, 0.18, (0.035, 1.5)),
    sound("distorted punch", 300.0, 0.017, 0.2, (0.035, 6.0)),
    sound("speedcore", 600.0, 0.013, 0.16, (0.03, 30.0)),
    sound("terror", 900.0, 0.01, 0.11, (0.025, 40.0)),
];

/// The sweep of a kick of sound `k` landing on `land` Hz from `turn`.
fn kick_sweep(k: &Sound, land: f32, turn: f32) -> Sweep {
    Sweep {
        high: k.high.max(land),
        land,
        tau: k.sweep,
        turn,
    }
}

/// The sweep of an 808 on `land` Hz from `turn`.
fn sub_sweep(land: f32, turn: f32) -> Sweep {
    Sweep {
        high: 2.2 * land,
        land,
        tau: 1.0 / 30.0,
        turn,
    }
}

/// The kick `t` seconds after its stroke, held for at most `written`.
fn kick_at(k: &Sound, sweep: &Sweep, written: f64, t: f64) -> f32 {
    if t < 0.0 {
        return 0.0;
    }
    let (hold, fall) = (f64::from(k.hold).min(written), f64::from(k.decay));
    let env = if t < hold {
        1.0 - 0.3 * t / hold
    } else {
        0.7 * (-(t - hold) / fall).exp()
    };
    let env = (env * (t / 0.000_5).min(1.0)) as f32;
    0.55 * (sweep.sample(t) * env * k.drive).tanh() * env.powf(0.3)
}

/// The sub `t` seconds after its stroke.
fn sub_at(sweep: &Sweep, t: f64) -> f32 {
    if t < 0.0 {
        return 0.0;
    }
    let amp = (1.0 - (-t / 0.02).exp()) * (-0.9 * t).exp();
    0.7 * (sweep.sample(t) * 1.8).tanh() * amp as f32
}

fn power(x: &[f32]) -> f64 {
    x.iter().map(|v| f64::from(*v) * f64::from(*v)).sum::<f64>() / x.len().max(1) as f64
}

fn db(ratio: f64) -> f64 {
    10.0 * ratio.max(1e-12).log10()
}

/// The samples of `x` from `from` to `to` seconds.
fn span(x: &[f32], from: f64, to: f64) -> &[f32] {
    let at = |t: f64| ((t * f64::from(RATE)) as usize).min(x.len());
    x.get(at(from)..at(to)).unwrap_or(&[])
}

/// One stroke as it leaves a low end: the kick, the sub and their sum in
/// the band, and what the low end's own ear read at the end of the kick's
/// body.
struct Heard {
    kick: Vec<f32>,
    sub: Vec<f32>,
    both: Vec<f32>,
    read: Reading,
}

/// A gabber kick struck `lead` seconds after a sub of `level`, through a
/// low end with `cure` on it.
fn stroke(kick: &Sweep, sub: &Sweep, level: f32, lead: f64, cure: Cure) -> Heard {
    let Some(gabber) = SOUNDS.first() else {
        return Heard {
            kick: Vec::new(),
            sub: Vec::new(),
            both: Vec::new(),
            read: LowEnd::new(RATE).heard(),
        };
    };
    let n = ((lead + 0.4) * f64::from(RATE)) as usize;
    let read_at = ((lead + f64::from(gabber.hold)) * f64::from(RATE)) as usize;
    let mut low = LowEnd::with(RATE, cure);
    let (mut band_kick, mut band_sub) = (Band::new(RATE), Band::new(RATE));
    let mut heard = Heard {
        kick: Vec::with_capacity(n),
        sub: Vec::with_capacity(n),
        both: Vec::with_capacity(n),
        read: low.heard(),
    };
    for i in 0..n {
        let t = i as f64 / f64::from(RATE);
        let k = kick_at(gabber, kick, 1.0, t - lead);
        let s = level * sub_at(sub, t);
        let [k, s] = low.run([k, s]);
        let (k, s) = (band_kick.run(k), band_sub.run(s));
        heard.kick.push(k);
        heard.sub.push(s);
        heard.both.push(k + s);
        if i == read_at {
            heard.read = low.heard();
        }
    }
    heard
}

/// The level a sub needs to be as loud as the kick in the band over the
/// kick's body.
fn matched(lead: f64) -> f32 {
    let Some(gabber) = SOUNDS.first() else {
        return 1.0;
    };
    let h = stroke(
        &kick_sweep(gabber, NOTE, 0.0),
        &sub_sweep(NOTE, 0.0),
        1.0,
        lead,
        Cure::Off,
    );
    let body = |x: &[f32]| power(span(x, lead + 0.045, lead + 0.12));
    (body(&h.kick) / body(&h.sub).max(1e-12)).sqrt() as f32
}

/// One cure's readings over a sweep: as a teacher reads the stems (the sum
/// against the two powers; windows it would not count left out), and the
/// sum against the louder of the two as they came.
struct Column {
    cure: Cure,
    name: &'static str,
    teacher: Vec<f64>,
    louder: Vec<f64>,
}

/// The least, the most and the spread of `x`.
fn range(x: &[f64]) -> Option<(f64, f64, f64)> {
    let low = x.iter().copied().fold(f64::INFINITY, f64::min);
    let high = x.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    (!x.is_empty()).then_some((low, high, high - low))
}

fn shown(v: Option<f64>) -> String {
    v.map_or_else(|| "     --".to_string(), |v| format!("{v:+7.1}"))
}

/// The pair's loss as the kick's phase is swept, over the window `from`
/// to `to` seconds after the kick, under each cure. `lead` is how long
/// before the kick the sub was struck (0: with it; a held sub cannot be
/// started where the kick's tail is, and has no start to show). `against`
/// starts the sub half a turn from where the rule says, and sweeps nothing.
fn sweep(title: &str, lead: f64, (from, to): (f64, f64), against: bool) {
    let Some(gabber) = SOUNDS.first() else {
        return;
    };
    let level = matched(lead);
    println!("\n{title}");
    println!(
        "  window {:.0} to {:.0} ms after the kick; sub struck {:.0} ms before it",
        from * 1e3,
        to * 1e3,
        lead * 1e3
    );
    println!("  each cure: sum/powers as a teacher reads the stems, then sum/louder as they came");
    let mut columns: Vec<Column> = [
        (Cure::Off, "off"),
        (Cure::Start, "start"),
        (Cure::Duck, "duck"),
        (Cure::Split, "split"),
        (Cure::Yield, "yield"),
    ]
    .into_iter()
    .map(|(cure, name)| Column {
        cure,
        name,
        teacher: Vec::new(),
        louder: Vec::new(),
    })
    .collect();
    let steps = if against { 1 } else { STEPS };
    for step in 0..steps {
        let turn = step as f32 / steps as f32;
        let kick = kick_sweep(gabber, NOTE, turn);
        let rule = start_phase(&kick, 0.0, &sub_sweep(NOTE, 0.0));
        let free = if against { rule + 0.5 } else { 0.0 };
        let window = |x: &[f32]| power(span(x, lead + from, lead + to));
        let raw = stroke(&kick, &sub_sweep(NOTE, free), level, lead, Cure::Off);
        let louder = window(&raw.kick).max(window(&raw.sub));
        let mut line = format!("  kick from {turn:.3}");
        for c in &mut columns {
            if c.cure == Cure::Start && lead > 0.0 {
                line += &format!(" | {:>5}      --      --", c.name);
                continue;
            }
            let start = if c.cure == Cure::Start { rule } else { free };
            let h = stroke(&kick, &sub_sweep(NOTE, start), level, lead, c.cure);
            let (pk, ps, pb) = (window(&h.kick), window(&h.sub), window(&h.both));
            // (The teacher's rule: both over -50 dB, neither 12 dB under
            // the other.)
            let counted = pk > 1e-5 && ps > 1e-5 && (db(pk) - db(ps)).abs() <= 12.0;
            let teacher = counted.then(|| db(pb / (pk + ps)));
            let over = db(pb / louder.max(1e-12));
            c.teacher.extend(teacher);
            c.louder.push(over);
            line += &format!(" | {:>5} {} {}", c.name, shown(teacher), shown(Some(over)));
            if against {
                let r = h.read;
                line += &format!(
                    "\n      {:>5}: its ear at the body's end: sum/powers {:+.1} dB, under in step \
                     {:+.1} dB, {:.3} turns apart, sub {:+.1} dB against the kick",
                    c.name,
                    r.over_powers(),
                    r.under_step(),
                    r.apart(),
                    db(r.sub / r.kick.max(1e-12)),
                );
            }
        }
        println!("{line}");
    }
    for c in &columns {
        let teacher = range(&c.teacher).map_or_else(
            || "no window counted".to_string(),
            |(low, high, spread)| {
                format!(
                    "worst {low:+.1} best {high:+.1} spread {spread:.1} ({} of {steps} counted)",
                    c.teacher.len()
                )
            },
        );
        let louder = range(&c.louder).map_or_else(
            || "nothing".to_string(),
            |(low, high, spread)| format!("worst {low:+.1} best {high:+.1} spread {spread:.1}"),
        );
        println!(
            "  = {:>5}: sum/powers {teacher}; sum/louder {louder}",
            c.name
        );
    }
}

/// What the ear reads of two equal tones a given part of a turn apart.
fn listener() {
    println!("\nThe ear on two equal 55 Hz tones (sum/powers, under in step, turns apart):");
    for (name, apart) in [
        ("in step", 0.0),
        ("a quarter apart", 0.25),
        ("against", 0.5),
    ] {
        let mut ear = Listener::new(RATE);
        let a = Sweep::held(NOTE);
        let b = Sweep { turn: apart, ..a };
        for i in 0..RATE as usize {
            let t = i as f64 / f64::from(RATE);
            ear.hear(a.sample(t), b.sample(t));
        }
        let r = ear.reading();
        println!(
            "  {name:>16}: {:+7.2} dB {:+8.2} dB {:.3}",
            r.over_powers(),
            r.under_step(),
            r.apart()
        );
    }
}

/// Where each kick's tail is against its note: by its sweep's closed form
/// and by a tuner that hears it.
fn tuning() {
    println!("\nThe kick's tuning against its note (55 Hz), cents sharp:");
    println!(
        "  {:>16} {:>9} {:>9} {:>11} {:>11} {:>12} {:>13}",
        "kick", "at 87 ms", "at 173", "5 cents by", "tuner hears", "a 16th long", "a semitone up"
    );
    for k in &SOUNDS {
        let sweep = kick_sweep(k, NOTE, 0.0);
        let hear = |land: f32, written: f64| {
            let sweep = kick_sweep(k, land, 0.0);
            let mut tuner = Tuner::new(RATE);
            for i in 0..(1.5 * f64::from(RATE)) as usize {
                let t = i as f64 / f64::from(RATE);
                tuner.hear(kick_at(k, &sweep, written, t));
            }
            tuner.cents(NOTE)
        };
        println!(
            "  {:>16} {:>9.1} {:>9.1} {:>8.0} ms {:>11.1} {:>12.1} {:>13.1}",
            k.name,
            sweep.cents(EIGHTH / 2.0),
            sweep.cents(EIGHTH),
            sweep.within(5.0) * 1e3,
            hear(NOTE, 1.0),
            hear(NOTE, EIGHTH / 2.0),
            hear(NOTE * (1.0f32 / 12.0).exp2(), 1.0),
        );
    }
}

/// A sub started by what a lock hears of the kick, and one held back by
/// the rule's delay: what the pair loses against in step, in the tail.
fn by_ear() {
    let Some(gabber) = SOUNDS.first() else {
        return;
    };
    println!("\nA sub struck 100 ms into a gabber kick (tail 20 to 100 ms on, under in step, dB):");
    println!(
        "  {:>10} {:>10} {:>10} {:>10} {:>12}",
        "kick from", "at zero", "by sweep", "by ear", "by delay (ms)"
    );
    let age = 0.1;
    let n = (0.3 * f64::from(RATE)) as usize;
    for step in 0..8u32 {
        let kick = kick_sweep(gabber, NOTE, step as f32 / 8.0);
        let mut lock = Lock::new(RATE, NOTE);
        let pure = |t: f64| kick.sample(t);
        for i in 0..(age * f64::from(RATE)) as usize {
            lock.hear(pure(i as f64 / f64::from(RATE)));
        }
        let free = sub_sweep(NOTE, 0.0);
        let delay = start_delay(&kick, age, &free);
        let lost = |sub: &Sweep, late: f64| {
            let (mut k, mut s) = (Vec::with_capacity(n), Vec::with_capacity(n));
            for i in 0..n {
                let t = i as f64 / f64::from(RATE);
                k.push(pure(t + age));
                s.push(if t < late {
                    0.0
                } else {
                    sub.sample(t - late)
                });
            }
            let both: Vec<f32> = k.iter().zip(&s).map(|(a, b)| a + b).collect();
            let tail = |x: &[f32]| power(span(x, 0.12, 0.2));
            let most = tail(&k).sqrt() + tail(&s).sqrt();
            db(tail(&both) / (most * most))
        };
        println!(
            "  {:>10.3} {:>+10.2} {:>+10.2} {:>+10.2} {:>+7.2} ({:>4.1})",
            kick.turn,
            lost(&free, 0.0),
            lost(&sub_sweep(NOTE, start_phase(&kick, age, &free)), 0.0),
            lost(&sub_sweep(NOTE, lock.start(&free)), 0.0),
            lost(&free, delay),
            delay * 1e3,
        );
    }
}

/// What each block costs a sample.
fn cost() {
    let Some(gabber) = SOUNDS.first() else {
        return;
    };
    println!("\nCost (ns a sample, one core; 48 kHz is 20833 ns a sample of real time):");
    let (kick, sub) = (kick_sweep(gabber, NOTE, 0.0), sub_sweep(NOTE, 0.3));
    let pair: Vec<(f32, f32)> = (0..RATE as usize)
        .map(|i| {
            let t = (i % 12_000) as f64 / f64::from(RATE);
            (kick_at(gabber, &kick, 1.0, t), sub_at(&sub, t))
        })
        .collect();
    let timed = |name: &str, run: &mut dyn FnMut(f32, f32) -> f32| {
        let turns = 20;
        let mut sum = 0.0f32;
        let start = Instant::now();
        for _ in 0..turns {
            for (k, s) in &pair {
                sum += run(black_box(*k), black_box(*s));
            }
        }
        let ns = start.elapsed().as_nanos() as f64 / (turns * pair.len()) as f64;
        println!("  {name:>22}: {ns:6.1}   (sum {:.3})", black_box(sum));
    };
    for (name, cure) in [
        ("low end, off", Cure::Off),
        ("low end, start", Cure::Start),
        ("low end, duck", Cure::Duck),
        ("low end, split", Cure::Split),
        ("low end, yield", Cure::Yield),
    ] {
        let mut low = LowEnd::with(RATE, cure);
        timed(name, &mut |k, s| {
            let [a, b] = low.run([k, s]);
            a + b
        });
    }
    let mut ear = Listener::new(RATE);
    timed("listener alone", &mut |k, s| {
        ear.hear(k, s);
        ear.reading().both as f32
    });
    let mut lock = Lock::new(RATE, NOTE);
    timed("lock alone", &mut |k, _| {
        lock.hear(k);
        lock.level()
    });
    let mut tuner = Tuner::new(RATE);
    timed("tuner alone", &mut |k, _| {
        tuner.hear(k);
        tuner.hz() as f32
    });
}

fn main() {
    let against = std::env::args().any(|a| a == "--against");
    let body = (0.045, 0.12);
    let eighth = (0.0, EIGHTH);
    println!("The low end on a bench: a gabber kick and an 808, both on 55 Hz, as loud as each");
    println!("other in the band over the kick's body. All readings in dB, in 30 to 120 Hz.");
    sweep(
        "PLANTED: the sub started half a turn from the kick's tail (the kick's body)",
        0.0,
        body,
        true,
    );
    sweep(
        "PLANTED: the same, over the eighth note the kick starts",
        0.0,
        eighth,
        true,
    );
    if against {
        return;
    }
    sweep(
        "The kick's phase swept, sub struck with it: the kick's body",
        0.0,
        body,
        false,
    );
    sweep(
        "The kick's phase swept, sub struck with it: the eighth note",
        0.0,
        eighth,
        false,
    );
    sweep(
        "The kick's phase swept under a held sub: the kick's body",
        0.5,
        body,
        false,
    );
    sweep(
        "The kick's phase swept under a held sub: the eighth note",
        0.5,
        eighth,
        false,
    );
    listener();
    tuning();
    by_ear();
    cost();
}
