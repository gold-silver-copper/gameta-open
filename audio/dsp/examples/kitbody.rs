//! The kit as one instrument, on a bench: what the crate's own drums do to
//! each other through a [`KitBody`], in numbers. For single strokes and for
//! a bar of kick, snare and hats: how loud the wires' buzz is against the
//! snare's own stroke, how long each head rings with its neighbours, how
//! loud everything added is against what went in (it is meant to be
//! character, not a second kit), how much a cymbal is still moving when it
//! is struck again, and what the block costs. Then the bounds a kit keeps,
//! each read off those numbers.
//!
//! Run: `cargo run --release -p dsp --example kitbody -- [--fault loud|loose]`.
//! `--fault loud` makes the wires ten times too loud; `--fault loose` lets
//! them leave the head at a hundredth of the motion: each breaks a bound.

use dsp::kitbody::{Couplings, HEADS, Head, KitBody, PIECES, Piece, Tuning};
use dsp::measure::{band_power, peak, power};
use dsp::{Cymbal, Drum, DrumTone, Kick};
use std::f32::consts::TAU;
use std::hint::black_box;
use std::time::Instant;

const RATES: [f32; 3] = [44_100.0, 48_000.0, 96_000.0];

/// What is wrong with the kit, if it was asked to be.
#[derive(Clone, Copy, PartialEq)]
enum Fault {
    None,
    Loud,
    Loose,
}

impl Fault {
    fn couplings(self) -> Couplings {
        let kit = Couplings::KIT;
        match self {
            Fault::None => kit,
            Fault::Loud => Couplings {
                wires: 10.0 * kit.wires,
                ..kit
            },
            Fault::Loose => Couplings {
                rest: 0.01 * kit.rest,
                ..kit
            },
        }
    }
}

/// A ratio of powers in decibels (nothing over something is -inf).
fn db(a: f32, b: f32) -> f32 {
    if a <= 0.0 {
        f32::NEG_INFINITY
    } else {
        10.0 * (a / b.max(1e-30)).log10()
    }
}

/// The power of `x` in the wires' band, 2 to 8 kHz.
fn wires_band(x: &[f32], rate: f32) -> f32 {
    band_power(x, rate, 2048, 1024, &[(2000.0, 8000.0)])
        .first()
        .copied()
        .unwrap_or(0.0)
}

/// `seconds` of whatever `f` gives.
fn take(rate: f32, seconds: f32, f: impl FnMut() -> f32) -> Vec<f32> {
    std::iter::repeat_with(f)
        .take((seconds * rate) as usize)
        .collect()
}

fn kick(rate: f32, vel: f32, seconds: f32) -> Vec<f32> {
    let mut kick = Kick::new(rate, 6);
    kick.hit(vel);
    take(rate, seconds, || kick.run())
}

fn snare(rate: f32, vel: f32, seconds: f32) -> Vec<f32> {
    let mut snare = Drum::new(rate, 7, DrumTone::SNARE);
    snare.hit(vel);
    take(rate, seconds, || snare.run())
}

fn tom(rate: f32, hz: f32, vel: f32, seconds: f32) -> Vec<f32> {
    let tone = DrumTone::TOM;
    let mut tom = Drum::new(rate, 8, tone.sized(tone.hz / hz).tuned(hz));
    tom.hit(vel);
    take(rate, seconds, || tom.run())
}

/// The tests' stand-in for a drum: a tone falling to 1/e in `ring` s.
fn burst(rate: f32, hz: f32, ring: f32, level: f32, seconds: f32) -> Vec<f32> {
    let mut i = 0u32;
    take(rate, seconds, || {
        let t = i as f32 / rate;
        i += 1;
        level * (-t / ring).exp() * (TAU * hz * t).sin()
    })
}

/// The tests' stand-in for a kick: a tone falling from 300 Hz to 50.
fn thump(rate: f32, level: f32, seconds: f32) -> Vec<f32> {
    let (mut i, mut turns) = (0u32, 0.0f32);
    take(rate, seconds, || {
        let t = i as f32 / rate;
        i += 1;
        turns = (turns + 50.0 * (1.0 + 5.0 * (-t / 0.025).exp()) / rate).fract();
        level * (-t / 0.1).exp() * (TAU * turns).sin()
    })
}

/// What a kit did with one piece's sound: what it added on each piece and
/// how each head moved, a sample each.
struct Played {
    added: Vec<[f32; PIECES]>,
    rings: Vec<[f32; HEADS]>,
    /// The kit's measure (what the wires' rest is a share of), a sample
    /// each.
    levels: Vec<f32>,
}

impl Played {
    fn added(&self, piece: Piece) -> Vec<f32> {
        self.added
            .iter()
            .map(|a| a.get(piece as usize).copied().unwrap_or(0.0))
            .collect()
    }

    /// The most the snare's lower head pulled away from the wires, as a
    /// share of the level the kit remembered then: what their rest is a
    /// share of.
    fn pull(&self) -> f32 {
        self.ring(Head::Bottom)
            .iter()
            .zip(&self.levels)
            .filter(|(_, level)| **level > 0.0)
            .fold(0.0f32, |m, (head, level)| m.max(-head / level))
    }

    fn ring(&self, head: Head) -> Vec<f32> {
        self.rings
            .iter()
            .map(|r| r.get(head as usize).copied().unwrap_or(0.0))
            .collect()
    }
}

/// `sound` on `piece` alone, then `tail` seconds of nothing.
fn play(body: &mut KitBody, rate: f32, piece: Piece, sound: &[f32], tail: f32) -> Played {
    let n = sound.len() + (tail * rate) as usize;
    let mut played = Played {
        added: Vec::with_capacity(n),
        rings: Vec::with_capacity(n),
        levels: Vec::with_capacity(n),
    };
    let silence = std::iter::repeat_n(0.0, (tail * rate) as usize);
    for x in sound.iter().copied().chain(silence) {
        let mut heard = [0.0; PIECES];
        if let Some(h) = heard.get_mut(piece as usize) {
            *h = x;
        }
        body.run(heard);
        played.added.push(body.added());
        played.rings.push(body.rings());
        played.levels.push(body.measure());
    }
    played
}

/// A kit as the bench has it: the stage kit's tuning, the fault's wires.
fn kit(rate: f32, fault: Fault) -> KitBody {
    let mut body = KitBody::new(rate, Tuning::STAGE, 3);
    body.set(fault.couplings());
    body
}

/// The peak of `x`, and the seconds from it to the last sample within
/// 60 dB of it.
fn ring_time(x: &[f32], rate: f32) -> (f32, f32) {
    let top = peak(x);
    let at = x.iter().position(|v| v.abs() >= top).unwrap_or(0);
    let last = x.iter().rposition(|v| v.abs() > 1e-3 * top).unwrap_or(at);
    (top, last.saturating_sub(at) as f32 / rate)
}

/// The buzz `sound` on `piece` makes, in the wires' band, against a full
/// snare stroke of the same peak (dB), how long it lasts (s), and how many
/// times the wires' rest the lower head pulls away at the most.
fn buzz(rate: f32, fault: Fault, piece: Piece, sound: &[f32]) -> (f32, f32, f32) {
    buzz_on(rate, fault.couplings(), piece, sound)
}

/// [`buzz`] on a kit whose pieces share as `c` says.
fn buzz_on(rate: f32, c: Couplings, piece: Piece, sound: &[f32]) -> (f32, f32, f32) {
    let stroke = snare(rate, 1.0, 0.5);
    let same_peak = (peak(sound) / peak(&stroke).max(1e-9)).powi(2);
    let mut whole = KitBody::new(rate, Tuning::STAGE, 3);
    whole.set(c);
    let played = play(&mut whole, rate, piece, sound, 0.0);
    let mut only = KitBody::new(rate, Tuning::STAGE, 3);
    only.set(Couplings {
        sympathy: 0.0,
        common: 0.0,
        ..c
    });
    let wires = play(&mut only, rate, piece, sound, 0.0).added(Piece::Snare);
    let top = peak(&wires);
    let first = wires.iter().position(|v| *v != 0.0);
    let last = wires.iter().rposition(|v| v.abs() > 1e-3 * top);
    let lasts = match (first, last) {
        (Some(a), Some(b)) => b.saturating_sub(a) as f32 / rate,
        _ => 0.0,
    };
    let under = db(
        wires_band(&played.added(Piece::Snare), rate),
        wires_band(&stroke, rate) * same_peak,
    );
    (under, lasts, played.pull() / c.rest.max(1e-9))
}

/// The bounds a kit keeps, counted as they are read.
struct Bounds {
    broken: u32,
}

impl Bounds {
    fn check(&mut self, holds: bool, what: &str) {
        if !holds {
            self.broken += 1;
        }
        println!("  bound {}: {what}", if holds { "kept" } else { "BROKEN" });
    }
}

/// Single strokes at `rate`: the wires under each drum, and the heads.
fn strokes(rate: f32, fault: Fault, bounds: &mut Bounds) {
    println!("single strokes at {rate} Hz");
    println!("  the wires' buzz, 2 to 8 kHz, against a full snare stroke of the same peak:");
    for vel in [1.0, 0.5, 0.25] {
        let (under, lasts, pull) = buzz(rate, fault, Piece::Kick, &kick(rate, vel, 0.5));
        println!(
            "    kick at {vel}: {under:.1} dB, for {:.0} ms (the head pulls {pull:.1} times the rest)",
            1e3 * lasts
        );
        if vel == 1.0 {
            bounds.check(
                (-30.0..=-20.0).contains(&under),
                &format!("a full kick's buzz is 20 to 30 dB under ({under:.1})"),
            );
        }
    }
    let quarter: Vec<f32> = kick(rate, 1.0, 0.5).iter().map(|x| 0.25 * x).collect();
    let (full, ..) = buzz(rate, fault, Piece::Kick, &kick(rate, 1.0, 0.5));
    let stated = Couplings {
        full: 0.25 * fault.couplings().full,
        ..fault.couplings()
    };
    let (trimmed, ..) = buzz_on(rate, stated, Piece::Kick, &quarter);
    println!(
        "    the full kick 12 dB down, its full stroke stated 12 dB down: {trimmed:.1} dB \
         ({:+.2} dB against itself at full level)",
        trimmed - full
    );
    bounds.check(
        (trimmed - full).abs() <= 0.5,
        "a kit stated 12 dB down buzzes as much against itself, within 0.5 dB",
    );
    let soft: Vec<String> = [0.5, 0.25, 0.1, 0.04]
        .iter()
        .map(|by| {
            let quiet: Vec<f32> = kick(rate, 1.0, 0.5).iter().map(|x| by * x).collect();
            let (under, _, pull) = buzz(rate, fault, Piece::Kick, &quiet);
            format!("{by} of it {:+.1} dB ({pull:.1} times the rest)", under - full)
        })
        .collect();
    println!(
        "    the full kick played softer and not stated, against itself at full level: {}",
        soft.join(", ")
    );
    let (tenth, ..) = buzz(
        rate,
        fault,
        Piece::Kick,
        &kick(rate, 1.0, 0.5).iter().map(|x| 0.1 * x).collect::<Vec<f32>>(),
    );
    bounds.check(
        tenth <= full - 3.0,
        &format!(
            "a passage a tenth as loud buzzes 3 dB and more less against itself ({:+.1})",
            tenth - full
        ),
    );
    // A crash louder than the kick, struck half a second before it.
    let crashed = |with: bool| {
        let mut crash = Cymbal::crash(rate, 9);
        crash.hit(1.0);
        let mut body = kit(rate, fault);
        body.set(Couplings {
            sympathy: 0.0,
            common: 0.0,
            ..fault.couplings()
        });
        let mut ring = || if with { 1.5 * crash.run() } else { 0.0 };
        for _ in 0..(0.5 * rate) as usize {
            body.run([0.0, 0.0, 0.0, 0.0, ring(), 0.0]);
        }
        let wires: Vec<f32> = kick(rate, 0.7, 0.5)
            .iter()
            .map(|k| {
                body.run([*k, 0.0, 0.0, 0.0, ring(), 0.0]);
                body.added().get(Piece::Snare as usize).copied().unwrap_or(0.0)
            })
            .collect();
        wires_band(&wires, rate)
    };
    let moved = db(crashed(true), crashed(false));
    println!("    a kick's buzz after a crash, against the same kick alone: {moved:+.2} dB");
    bounds.check(
        moved.abs() <= 1.0,
        "a crash before a kick moves its buzz by no more than a decibel",
    );
    for hz in Tuning::STAGE.toms {
        let (under, lasts, pull) = buzz(rate, fault, Piece::Toms, &tom(rate, hz, 1.0, 0.5));
        println!(
            "    tom at {hz} Hz: {under:.1} dB, for {:.0} ms (the head pulls {pull:.1} times the rest)",
            1e3 * lasts
        );
    }
    let sweep: Vec<String> = [120.0, 140.0, 155.0, 165.0, 175.0, 185.0, 195.0, 210.0, 240.0, 294.0]
        .iter()
        .map(|hz| {
            let (under, _, pull) = buzz(rate, fault, Piece::Toms, &tom(rate, *hz, 1.0, 0.5));
            format!("{hz} Hz {under:.1} dB ({pull:.1})")
        })
        .collect();
    println!(
        "    a tom tuned across the snare's pitch ({} Hz): {}",
        Tuning::STAGE.snare,
        sweep.join(", ")
    );
    let hat = {
        let mut hat = Cymbal::hat(rate, 8);
        hat.hit(1.0);
        take(rate, 0.5, || hat.run())
    };
    let (under, _, pull) = buzz(rate, fault, Piece::Hats, &hat);
    let mut only = kit(rate, fault);
    only.set(Couplings {
        sympathy: 0.0,
        common: 0.0,
        ..fault.couplings()
    });
    let wires = peak(&play(&mut only, rate, Piece::Hats, &hat, 0.0).added(Piece::Snare));
    println!("    hat: {under:.1} dB (the head pulls {pull:.2} times the rest; the wires sound {wires:.3e})");
    bounds.check(
        wires == 0.0,
        &format!("a hat alone throws no wires ({wires:.3e})"),
    );
    let mut off = kit(rate, fault);
    off.snares(false);
    let down = play(&mut off, rate, Piece::Kick, &kick(rate, 1.0, 0.5), 0.0);
    let up = play(
        &mut kit(rate, fault),
        rate,
        Piece::Kick,
        &kick(rate, 1.0, 0.5),
        0.0,
    );
    let lever = db(
        wires_band(&up.added(Piece::Snare), rate),
        wires_band(&down.added(Piece::Snare), rate).max(1e-30),
    );
    println!("    lever up against lever down, a full kick: {lever:.1} dB");

    println!("  the tests' strokes (a thump for a kick), the buzz's power:");
    for level in [0.05, 0.25, 0.5, 1.0] {
        let played = play(
            &mut kit(rate, fault),
            rate,
            Piece::Kick,
            &thump(rate, level, 0.4),
            0.1,
        );
        println!(
            "    thump at {level}: {:.3e} (the lower head pulls {:.1} times the rest)",
            wires_band(&played.added(Piece::Snare), rate),
            played.pull() / fault.couplings().rest.max(1e-9)
        );
    }
    // A loud stroke, then a ghost a tenth as loud, in one bar; and the
    // same ghost alone, ten seconds of silence after.
    let mut body = kit(rate, fault);
    let loud = play(&mut body, rate, Piece::Kick, &thump(rate, 1.0, 0.4), 0.0);
    let ghost = play(&mut body, rate, Piece::Kick, &thump(rate, 0.1, 0.4), 10.0);
    let lone = play(&mut body, rate, Piece::Kick, &thump(rate, 0.1, 0.4), 0.0);
    let n = (0.4 * rate) as usize;
    let head = |played: &Played| -> Vec<f32> {
        played.added(Piece::Snare).into_iter().take(n).collect()
    };
    let (loud, ghost, lone) = (
        wires_band(&head(&loud), rate),
        wires_band(&head(&ghost), rate),
        wires_band(&head(&lone), rate),
    );
    println!(
        "    a ghost a tenth as loud: right after a full thump its buzz is {:.1} dB under the \
         loud one's, alone after ten seconds of silence {:.1} dB under (a tenth as far would \
         be 20)",
        -db(ghost, loud),
        -db(lone, loud)
    );
    bounds.check(
        ghost > 1e-4 * loud && ghost < 0.01 * loud,
        "a ghost in a bar buzzes 20 to 40 dB under the loud stroke's buzz",
    );
    bounds.check(
        lone < 0.01 * loud,
        "a lone ghost after silence buzzes more than 20 dB under a full stroke's buzz",
    );

    println!("  the heads' ring after a full stroke beside them (level under the stroke, 60 dB time):");
    let c = fault.couplings();
    let beside = [
        ("kick", Piece::Kick, kick(rate, 1.0, 0.5)),
        ("snare", Piece::Snare, snare(rate, 1.0, 0.5)),
        ("high tom", Piece::Toms, tom(rate, 165.0, 1.0, 0.5)),
    ];
    for (name, piece, sound) in &beside {
        let played = play(&mut kit(rate, fault), rate, *piece, sound, 3.0);
        let line: Vec<String> = Head::ALL
            .iter()
            .map(|head| {
                let (top, time) = ring_time(&played.ring(*head), rate);
                let under = db((c.sympathy * top).powi(2), peak(sound).powi(2));
                format!("{head:?} {under:.0} dB {time:.2} s")
            })
            .collect();
        println!("    after a {name}: {}", line.join(", "));
    }

    // Two toms a tritone apart, a stroke at one's pitch from the kick's place.
    let (low, up) = (150.0, 150.0 * 2f32.sqrt());
    let tuning = Tuning {
        toms: [up, low, 60.0],
        ..Tuning::STAGE
    };
    let mut body = KitBody::new(rate, tuning, 3);
    body.set(c);
    let played = play(
        &mut body,
        rate,
        Piece::Kick,
        &burst(rate, low, 0.15, 0.8, 0.5),
        0.0,
    );
    let apart = db(
        power(&played.ring(Head::MidTom)),
        power(&played.ring(Head::HighTom)),
    );
    println!("  a tom tuned to a stroke against one a tritone away: {apart:.1} dB more ring");
    bounds.check(
        apart >= 10.0,
        &format!("the tuned tom rings 10 dB and more over the other ({apart:.1})"),
    );
}

/// What a bar of kick, snare and hats sounds, a sample each, and how
/// much the hats were still moving just before each of their strokes.
fn bar(rate: f32, bars: usize) -> (Vec<[f32; PIECES]>, Vec<f32>) {
    let step = ((rate * 60.0 / 174.0 / 4.0) as usize).max(1);
    let mut kick = Kick::new(rate, 6);
    let mut snare = Drum::new(rate, 7, DrumTone::SNARE);
    let mut hat = Cymbal::hat(rate, 8);
    let mut watch = KitBody::new(rate, Tuning::STAGE, 3);
    let mut moving = Vec::new();
    let mut sound = Vec::with_capacity(16 * step * bars);
    for i in 0..16 * step * bars {
        if i.is_multiple_of(step) {
            let at = (i / step) % 16;
            if at == 0 || at == 10 {
                kick.hit(1.0);
            }
            if at == 4 || at == 12 {
                snare.hit(1.0);
            }
            if at.is_multiple_of(2) {
                moving.push(watch.moving(Piece::Hats));
                hat.hit(0.8);
            }
        }
        let heard = [kick.run(), snare.run(), hat.run(), 0.0, 0.0, 0.0];
        watch.run(heard);
        sound.push(heard);
    }
    (sound, moving)
}

/// The bar through the kit: what was added against what went in.
fn in_a_bar(rate: f32, fault: Fault, bounds: &mut Bounds) {
    println!("a bar of kick, snare and hats (174 a minute, two bars) at {rate} Hz");
    let (sound, moving) = bar(rate, 2);
    let mut body = kit(rate, fault);
    let mut added = Vec::with_capacity(sound.len());
    for heard in &sound {
        body.run(*heard);
        added.push(body.added());
    }
    let of = |all: &[[f32; PIECES]], piece: Piece| -> Vec<f32> {
        all.iter()
            .map(|a| a.get(piece as usize).copied().unwrap_or(0.0))
            .collect()
    };
    let sum = |all: &[[f32; PIECES]]| -> Vec<f32> {
        all.iter().map(|a| a.iter().sum::<f32>()).collect()
    };
    let whole = db(power(&sum(&added)), power(&sum(&sound)));
    println!("  everything added against everything played: {whole:.1} dB");
    for piece in [Piece::Kick, Piece::Snare, Piece::Toms] {
        let level = db(power(&of(&added, piece)), power(&sum(&sound)));
        println!("    added on the {piece:?}'s microphone: {level:.1} dB");
    }
    let dry = of(&sound, Piece::Snare);
    let wires = db(
        wires_band(&of(&added, Piece::Snare), rate),
        wires_band(&dry, rate),
    );
    println!("  the buzz against the dry snare, 2 to 8 kHz, over the bar: {wires:.1} dB");
    bounds.check(
        whole <= -20.0,
        &format!("what is added stays 20 dB and more under the kit ({whole:.1})"),
    );
    let (least, most) = moving
        .iter()
        .skip(1)
        .fold((f32::INFINITY, 0.0f32), |(lo, hi), m| (lo.min(*m), hi.max(*m)));
    println!(
        "  the hats, just before each stroke after the first: still moving {least:.2} to {most:.2}"
    );

    let mut crash = Cymbal::crash(rate, 9);
    let mut body = kit(rate, fault);
    crash.hit(1.0);
    print!("  a crash, how much it still moves and how a stroke then is answered:");
    for i in 0..(4.0 * rate) as usize + 1 {
        if i.is_multiple_of((0.5 * rate) as usize) {
            let answer = body.answer(Piece::Cymbals);
            print!(
                " {:.1} s: {:.2} (attack {:.2}, wash {:.2});",
                i as f32 / rate,
                body.moving(Piece::Cymbals),
                answer.attack,
                answer.wash
            );
        }
        body.run([0.0, 0.0, 0.0, 0.0, crash.run(), 0.0]);
    }
    println!();
}

/// What the block costs: seconds of sound a second of one core gives.
fn cost(rate: f32, fault: Fault) {
    let (sound, _) = bar(rate, 8);
    let seconds = sound.len() as f32 / rate;
    let mut body = kit(rate, fault);
    let mut sum = 0.0f32;
    let mut best = f64::INFINITY;
    for _ in 0..5 {
        let start = Instant::now();
        for heard in &sound {
            sum += body.run(black_box(*heard)).iter().sum::<f32>();
        }
        best = best.min(start.elapsed().as_secs_f64());
    }
    black_box(sum);
    println!(
        "cost at {rate} Hz: {:.0} seconds of sound a second of one core (the best of 5 runs of \
         {seconds:.1} s; {:.1} ns a sample)",
        f64::from(seconds) / best.max(1e-9),
        1e9 * best / sound.len().max(1) as f64
    );
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut fault = Fault::None;
    let mut words = args.iter();
    while let Some(word) = words.next() {
        match (word.as_str(), words.next().map(String::as_str)) {
            ("--fault", Some("loud")) => fault = Fault::Loud,
            ("--fault", Some("loose")) => fault = Fault::Loose,
            ("--fault", Some("none")) => fault = Fault::None,
            (other, value) => {
                println!("not understood: {other} {}", value.unwrap_or(""));
                return;
            }
        }
    }
    let c = fault.couplings();
    println!(
        "the kit's couplings: wires {}, rest {}, sympathy {}, common {}{}",
        c.wires,
        c.rest,
        c.sympathy,
        c.common,
        match fault {
            Fault::None => "",
            Fault::Loud => " (FAULT: the wires ten times too loud)",
            Fault::Loose => " (FAULT: the wires leave the head at a hundredth of the motion)",
        }
    );
    let mut bounds = Bounds { broken: 0 };
    for rate in RATES {
        strokes(rate, fault, &mut bounds);
    }
    in_a_bar(48_000.0, fault, &mut bounds);
    for rate in RATES {
        cost(rate, fault);
    }
    println!("bounds broken: {}", bounds.broken);
}
