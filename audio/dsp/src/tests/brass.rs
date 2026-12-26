//! Brass: what the module's words promise of lips against a tube that
//! ends in a bell, measured on what the bell lets out.

use super::*;
use crate::measure::amp_db;
use crate::*;

const R: f32 = 44_100.0;
const FAMILY: [(&str, BrassPatch); 4] = [
    ("trumpet", BrassPatch::TRUMPET),
    ("trombone", BrassPatch::TROMBONE),
    ("horn", BrassPatch::HORN),
    ("tuba", BrassPatch::TUBA),
];

/// `seconds` of a note of MIDI `note` held `held` seconds.
fn note(
    patch: BrassPatch,
    breath: Breath,
    note: f32,
    vel: f32,
    held: f32,
    seconds: f32,
) -> Vec<f32> {
    let mut b = Brass::new(R, patch, 7);
    b.play(breath, hz(note), vel, (held * R) as u64);
    take((seconds * R) as usize, || b.run())
}

use super::span;

use super::span_level as level;

fn cents(x: &[f32], near: f32) -> f32 {
    super::cents_within(x, near, 0.75, 1.33)
}

/// A held note of a player who neither drifts nor hisses: what is left
/// is the instrument's own.
fn still(patch: BrassPatch, n: f32, vel: f32, seconds: f32) -> Vec<f32> {
    let mut b = Brass::new(R, patch, 7);
    b.turn(BrassTurns {
        unsteady: 0.0,
        air: 0.0,
        ..BrassTurns::default()
    });
    b.play(Breath::Long, hz(n), vel, (seconds * R) as u64);
    take((seconds * R) as usize, || b.run())
}

/// The notes of a patch's range, every `step`th.
fn notes(patch: &BrassPatch, step: usize) -> impl Iterator<Item = f32> {
    let (low, top) = patch.range();
    (low as i32..=top as i32).step_by(step).map(|n| n as f32)
}

#[test]
fn the_four_sizes_have_their_tubes_and_their_ranges() {
    // The trumpet's low E, the trombone's an octave under it, the horn's
    // low B and the tuba's low E; each to its top.
    let ranges = FAMILY.map(|(_, p)| p.range());
    assert_eq!(
        ranges,
        [(52.0, 84.0), (40.0, 74.0), (35.0, 77.0), (28.0, 58.0)]
    );
    for (name, patch) in FAMILY {
        let (low, top) = patch.range();
        // The lowest note is the second resonance of the longest tube; a
        // higher note is on a higher resonance, never under the second.
        assert_eq!(patch.resonance(hz(low)), 2, "{name}");
        assert!(patch.resonance(hz(top)) > 8, "{name}");
        let mut last = 2;
        for n in notes(&patch, 1) {
            let mode = patch.resonance(hz(n));
            assert!(
                mode >= last,
                "{name}: note {n} is on resonance {mode} under {last}"
            );
            last = mode;
        }
        // Nothing is played under or over what it reaches.
        for out in [low - 1.0, top + 1.0] {
            let mut b = Brass::new(R, patch, 1);
            b.play(Breath::Long, hz(out), 0.8, 20_000);
            assert_eq!(peak(&take(20_000, || b.run())), 0.0, "{name}");
        }
    }
}

#[test]
fn the_bell_sends_long_waves_back_and_lets_short_ones_out() {
    for (name, patch) in FAMILY {
        // (With no hand in it: a horn player's own sends more back.)
        let mut b = Brass::new(R, patch, 1);
        b.turn(BrassTurns {
            hand: -1.0,
            ..BrassTurns::default()
        });
        let _ = take((0.1 * R) as usize, || b.run());
        let [taps, gone] = b.bell();
        // What it sends back of a sine of `f` Hz.
        let back = |f: f32| {
            let (mut re, mut im) = (0.0f32, 0.0f32);
            for (i, t) in taps.iter().enumerate() {
                let w = std::f32::consts::TAU * f * i as f32 / R;
                re += t * w.cos();
                im += t * w.sin();
            }
            re.hypot(im)
        };
        // All of the longest waves, upside down.
        let sum: f32 = taps.iter().sum();
        assert!(
            (sum + 1.0).abs() < 0.05,
            "{name}: {sum} of a standing pressure comes back"
        );
        assert!(
            back(60.0) > 0.9,
            "{name}: {} of 60 Hz comes back",
            back(60.0)
        );
        // And it lets none of a standing pressure out, and far more of
        // 3 kHz than of 60 Hz.
        let out = |f: f32| {
            let (mut re, mut im) = (0.0f32, 0.0f32);
            for (i, t) in gone.iter().enumerate() {
                let w = std::f32::consts::TAU * f * i as f32 / R;
                re += t * w.cos();
                im += t * w.sin();
            }
            re.hypot(im)
        };
        let still: f32 = gone.iter().sum();
        assert!(
            still.abs() < 0.05,
            "{name}: {still} of a standing pressure gets out"
        );
        // (Of a short wave's pressure about a tenth is left at the rim
        // of a bell a hundred times the tube's area: its power is all
        // there.)
        let (long, short) = (out(60.0), out(3000.0));
        assert!(
            short > 5.0 * long,
            "{name}: {long} of 60 Hz gets out, {short} of 3 kHz"
        );
        let wide = patch.bore / patch.bell;
        assert!(
            short > 0.5 * wide && short < 2.0 * wide,
            "{name}: {short} of 3 kHz, the tube is {wide} of the bell"
        );
        // Less and less over its cutoff: under a third by 3 kHz.
        assert!(back(1500.0) < back(300.0), "{name}");
        assert!(
            back(3000.0) < 0.33,
            "{name}: {} of 3 kHz comes back",
            back(3000.0)
        );
    }
}

#[test]
fn the_tube_for_a_note_rings_at_the_note() {
    for (name, patch) in FAMILY {
        // (Up to its fifth resonance: higher, a tube's resonances are
        // too near each other to be told apart in what it rings at, and
        // there the note itself says where it is: the next test.)
        for n in notes(&patch, 2).filter(|n| patch.resonance(hz(*n)) <= 5) {
            let f = hz(n);
            let mut b = Brass::new(R, patch, 1);
            let rung = b.puff(f, 30_000);
            let near = loudest(&rung[1500..], R, f * 0.95, f * 1.05);
            let near = 1200.0 * (near / f).log2();
            assert!(
                near.abs() < 30.0,
                "{name} note {n}: the tube rings {near} cents off"
            );
        }
    }
}

#[test]
fn a_note_speaks_soon_is_in_tune_and_holds_its_level() {
    for (name, patch) in FAMILY {
        // A tuba or a low horn takes longer to speak than a trumpet.
        let soon = if patch.pedal < 32.0 { 0.16 } else { 0.12 };
        for n in notes(&patch, 2) {
            for vel in [0.15, 0.6, 1.0] {
                let x = note(patch, Breath::Long, n, vel, 1.0, 1.0);
                let what = format!("{name} note {n} velocity {vel}");
                assert_finite(&x);
                let off = cents(span(&x, 0.5, 1.0), hz(n));
                assert!(off.abs() < 10.0, "{what}: {off} cents off");
                let (then, later) = (level(&x, 0.4, 0.6), level(&x, 0.8, 1.0));
                assert!(
                    (then - later).abs() < 1.5,
                    "{what}: {then} dB then {later} dB"
                );
                let spoken = (0..50)
                    .find(|k| level(&x, *k as f32 * 0.01, *k as f32 * 0.01 + 0.01) > later - 6.0);
                let spoken = spoken.map_or(1.0, |k| k as f32 * 0.01);
                assert!(spoken <= soon, "{what}: speaks after {spoken} s");
                assert!(peak(&x) < 1.0, "{what}: peak {}", peak(&x));
            }
        }
    }
}

#[test]
fn a_note_is_its_tubes_harmonics() {
    for (name, patch) in FAMILY {
        let (low, top) = patch.range();
        for n in [low + 3.0, (low + top) / 2.0, top - 3.0] {
            let x = still(patch, n.round(), 0.7, 1.0);
            let s = span(&x, 0.5, 1.0);
            let f = loudest(s, R, hz(n.round()) * 0.97, hz(n.round()) * 1.03);
            // Played dead still and without air, all but three hundredths of
            // it (the ear still settles the pitch by a hair) is at whole
            // multiples of the note.
            let count = ((0.45 * R / f) as usize).min(60);
            let harmonics: f32 = (1..=count)
                .map(|k| 0.5 * tone(s, R, f * k as f32).powi(2))
                .sum();
            let whole = rms(s).powi(2);
            assert!(
                harmonics > 0.97 * whole,
                "{name} note {n}: {} of it is harmonics",
                harmonics / whole
            );
            // And it has upper harmonics: it is no sine.
            let second = tone(s, R, 2.0 * f).max(tone(s, R, 3.0 * f));
            assert!(amp_db(second / tone(s, R, f)) > -40.0, "{name} note {n}");
        }
    }
}

/// How bright a note is: where the middle of its power lies, in
/// harmonics of the note (1 for a sine; 2 with as much at its third
/// harmonic as at its first).
fn bright(x: &[f32], f: f32) -> f32 {
    let count = ((0.45 * R / f) as usize).min(40);
    let power = |k: usize| tone(x, R, f * k as f32).powi(2);
    let all: f32 = (1..=count).map(power).sum();
    (1..=count).map(|k| k as f32 * power(k)).sum::<f32>() / all
}

#[test]
fn louder_is_louder_and_brighter_and_soft_is_still_heard() {
    for (name, patch) in FAMILY {
        let (low, top) = patch.range();
        // The middle of its range and three quarters up it.
        for share in [0.5, 0.75] {
            let n = (low + (top - low) * share).round();
            let f = hz(n);
            let at = |vel: f32| {
                let x = note(patch, Breath::Long, n, vel, 1.0, 1.0);
                (level(&x, 0.5, 1.0), bright(span(&x, 0.5, 1.0), f))
            };
            let levels = [0.05, 0.35, 0.7, 1.0].map(at);
            for pair in levels.windows(2) {
                assert!(pair[1].0 > pair[0].0 + 0.2, "{name} note {n}: {levels:?}");
                // (Blown hard a trumpet is at its brightest before it is at
                // its loudest: recorded, 1343 Hz at mf and 1361 at ff.)
                assert!(pair[1].1 > 0.98 * pair[0].1, "{name} note {n}: {levels:?}");
            }
            let (soft, hard) = (levels[0], levels[3]);
            // The middle of the hardest note's power lies a quarter
            // higher up its harmonics than the softest's, and it is no
            // more than 16 dB louder: the softest is plainly heard.
            // (Recorded, from pp to ff: a trumpet's by 1.15 to 1.26, a horn's
            // high up by 1.28, lower by more.)
            let more = match name {
                "trumpet" => 1.15,
                "horn" => 1.2,
                _ => 1.25,
            };
            assert!(hard.1 > more * soft.1, "{name} note {n}: {levels:?}");
            assert!(hard.0 - soft.0 < 16.0, "{name} note {n}: {levels:?}");
        }
        // At the bottom of its range, louder is louder and no duller.
        let at = |vel: f32| {
            let x = note(patch, Breath::Long, low + 3.0, vel, 1.0, 1.0);
            (
                level(&x, 0.5, 1.0),
                bright(span(&x, 0.5, 1.0), hz(low + 3.0)),
            )
        };
        let (soft, hard) = (at(0.05), at(1.0));
        assert!(
            hard.0 > soft.0 + 5.0 && hard.1 > 0.95 * soft.1,
            "{name}: {soft:?} {hard:?}"
        );
    }
}

#[test]
fn a_line_is_even_from_note_to_note() {
    for (name, patch) in FAMILY {
        let levels: Vec<f32> = notes(&patch, 1)
            .map(|n| level(&note(patch, Breath::Long, n, 0.6, 0.8, 0.8), 0.5, 0.8))
            .collect();
        let mut sorted = levels.clone();
        sorted.sort_by(f32::total_cmp);
        let middle = sorted[sorted.len() / 2];
        for (k, l) in levels.iter().enumerate() {
            assert!(
                (l - middle).abs() < 8.0,
                "{name}: note {k} of its range is {l} dB, the middle {middle}"
            );
        }
    }
}

#[test]
fn a_short_note_is_over_while_a_long_one_is_blown() {
    for (name, patch) in FAMILY {
        let (low, top) = patch.range();
        let n = ((low + top) / 2.0).round();
        let long = note(patch, Breath::Long, n, 0.7, 1.0, 1.4);
        let short = note(patch, Breath::Staccato, n, 0.7, 1.0, 1.4);
        // It speaks: its loudest hundredth of a second is within 9 dB of
        // the long note's level.
        let most = (0..30).map(|k| level(&short, k as f32 * 0.01, k as f32 * 0.01 + 0.01));
        let most = most.fold(-200.0, f32::max);
        assert!(
            most > level(&long, 0.5, 1.0) - 9.0,
            "{name}: {most} dB at the most"
        );
        assert!(
            level(&short, 0.5, 1.0) < level(&long, 0.5, 1.0) - 40.0,
            "{name}"
        );
        // A long note stops when it is let go.
        assert!(
            level(&long, 1.25, 1.4) < level(&long, 0.5, 1.0) - 20.0,
            "{name}"
        );
    }
}

#[test]
fn a_swell_grows_and_arrives_at_the_note() {
    for (name, patch) in FAMILY {
        let (low, top) = patch.range();
        let n = ((low + top) / 2.0).round();
        let plain = note(patch, Breath::Long, n, 0.8, 2.0, 2.0);
        let swell = note(patch, Breath::Swell, n, 0.8, 2.0, 2.0);
        let (begun, grown) = (level(&swell, 0.2, 0.4), level(&swell, 1.6, 2.0));
        assert!(grown > begun + 8.0, "{name}: {begun} dB to {grown} dB");
        assert!((grown - level(&plain, 1.6, 2.0)).abs() < 1.0, "{name}");
        // It grows all the way: each fifth of a second louder than the
        // last, until it has arrived.
        let steps: Vec<f32> = (1..7)
            .map(|k| level(&swell, k as f32 * 0.2, k as f32 * 0.2 + 0.2))
            .collect();
        assert!(steps.windows(2).all(|p| p[1] > p[0]), "{name}: {steps:?}");
        assert!(
            cents(span(&swell, 0.3, 0.6), hz(n)).abs() < 15.0,
            "{name}: soft, it is the note"
        );
    }
}

#[test]
fn a_fall_drops_away_and_a_rip_climbs_into_the_note() {
    for (name, patch) in FAMILY {
        let (low, top) = patch.range();
        let n = ((low + top) / 2.0).round();
        let f = hz(n);
        let wide = |x: &[f32]| 1200.0 * (loudest(x, R, f * 0.4, f * 1.3) / f).log2();
        // A fall: the note, then its last third of a second under it and
        // dying.
        let fall = note(patch, Breath::Fall, n, 0.8, 1.5, 1.6);
        assert!(cents(span(&fall, 0.6, 1.1), f).abs() < 10.0, "{name}");
        let under = wide(span(&fall, 1.35, 1.5));
        assert!(under < -300.0, "{name}: a fall ends {under} cents off");
        assert!(
            level(&fall, 1.4, 1.5) < level(&fall, 0.6, 1.1) - 6.0,
            "{name}"
        );
        // A rip: from well under the note, and on it within a fifth of a
        // second, as loud as a tongued note.
        let rip = note(patch, Breath::Rip, n, 0.8, 1.0, 1.0);
        let from = wide(span(&rip, 0.02, 0.07));
        assert!(from < -400.0, "{name}: a rip starts {from} cents off");
        assert!(cents(span(&rip, 0.5, 1.0), f).abs() < 10.0, "{name}");
        let plain = note(patch, Breath::Long, n, 0.8, 1.0, 1.0);
        assert!(
            (level(&rip, 0.5, 1.0) - level(&plain, 0.5, 1.0)).abs() < 1.0,
            "{name}"
        );
    }
}

#[test]
fn a_slur_is_one_breath_and_a_tongued_note_a_new_one() {
    for (name, patch) in FAMILY {
        let (low, top) = patch.range();
        let n = ((low + top) / 2.0).round();
        // Two notes a tone apart, the second as the first ends.
        let breath = |second: Breath| {
            let mut b = Brass::new(R, patch, 7);
            b.play(Breath::Long, hz(n), 0.7, (0.5 * R) as u64);
            let mut x = take((0.5 * R) as usize, || b.run());
            b.play(second, hz(n + 2.0), 0.7, (0.5 * R) as u64);
            // The least breath the player of the second note has in the
            // 20 ms after it starts.
            let mut least = f32::MAX;
            for _ in 0..(0.02 * R) as usize {
                x.push(b.run());
                least = least.min(b.breath());
            }
            x.extend(take((0.5 * R) as usize, || b.run()));
            (x, least, b.breath())
        };
        let (slurred, kept, full) = breath(Breath::Slur);
        let (tongued, anew, _) = breath(Breath::Long);
        assert!(
            kept > 0.8 * full,
            "{name}: a slur's breath falls to {kept} of {full}"
        );
        assert!(
            anew < 0.2 * full,
            "{name}: a tongued note starts with {anew} of {full}"
        );
        for x in [&slurred, &tongued] {
            assert!(cents(span(x, 0.2, 0.5), hz(n)).abs() < 10.0, "{name}");
            assert!(
                cents(span(x, 0.8, 1.02), hz(n + 2.0)).abs() < 10.0,
                "{name}"
            );
        }
        // With nobody sounding, a slur is a tongued note.
        let alone = note(patch, Breath::Slur, n, 0.7, 0.5, 0.5);
        let plain = note(patch, Breath::Long, n, 0.7, 0.5, 0.5);
        assert_eq!(alone, plain, "{name}");
    }
}

#[test]
fn eight_notes_sound_at_once_and_a_choke_stops_them() {
    let mut b = Brass::new(R, BrassPatch::TROMBONE, 3);
    let chord = [41.0, 46.0, 53.0, 58.0, 62.0, 65.0, 68.0, 72.0];
    for n in chord {
        b.play(Breath::Long, hz(n), 0.6, (2.0 * R) as u64);
    }
    let x = take(R as usize, || b.run());
    // Each is in the chord as it is alone: no less than half of what
    // its own pitch has when only it plays.
    for n in chord {
        let f = hz(n);
        let alone = note(BrassPatch::TROMBONE, Breath::Long, n, 0.6, 1.0, 1.0);
        let (s, a) = (span(&x, 0.5, 1.0), span(&alone, 0.5, 1.0));
        let here = |x: &[f32]| tone(x, R, loudest(x, R, f * 0.985, f * 1.015));
        assert!(
            here(s) > 0.5 * here(a),
            "note {n}: {} in the chord, {} alone",
            here(s),
            here(a)
        );
    }
    b.choke();
    let after = take(R as usize, || b.run());
    assert!(level(&after, 0.5, 1.0) < level(&x, 0.5, 1.0) - 50.0);
}

/// The same note again is the same player, and is tongued again: the
/// tongue shuts the breath off before it lets it go, so the note stops
/// and starts.
#[test]
fn a_note_played_again_is_tongued_again() {
    for (name, patch) in FAMILY {
        let (low, top) = patch.range();
        let n = ((low + top) / 2.0).round();
        let mut b = Brass::new(R, patch, 3);
        b.play(Breath::Long, hz(n), 0.6, (2.0 * R) as u64);
        let first = take((0.5 * R) as usize, || b.run());
        b.play(Breath::Long, hz(n), 0.6, (2.0 * R) as u64);
        // The least breath in the hundredth of a second after.
        let mut least = f32::MAX;
        let mut again = Vec::new();
        for _ in 0..(0.012 * R) as usize {
            again.push(b.run());
            least = least.min(b.breath());
        }
        again.extend(take((0.6 * R) as usize, || b.run()));
        let full = b.breath();
        assert!(
            least < 0.1 * full,
            "{name}: the breath only falls to {least} of {full}"
        );
        // What is heard dips and comes back to where it was, and it
        // is one player: no louder than the note was.
        let (was, back) = (level(&first, 0.3, 0.5), level(&again, 0.4, 0.6));
        // (Over 80 ms: down a tuba's tube the gap itself takes 16 to come out.)
        let dip = (0..14).map(|k| level(&again, k as f32 * 0.005, k as f32 * 0.005 + 0.01));
        let dip = dip.fold(f32::MAX, f32::min);
        assert!(dip < was - 3.0, "{name}: {was} dB dips only to {dip} dB");
        assert!((back - was).abs() < 1.5, "{name}: {was} dB, then {back} dB");
    }
}

/// A slur asked after a choke, of a note that was to last for ever, is a
/// tongued note and nothing worse.
#[test]
fn a_slur_after_a_choke_is_a_tongued_note() {
    for (name, patch) in FAMILY {
        let (low, top) = patch.range();
        let f = hz(((low + top) / 2.0).round());
        let mut b = Brass::new(R, patch, 3);
        b.play(Breath::Long, f, 0.7, u64::MAX);
        let _ = take(4000, || b.run());
        b.choke();
        let _ = take((0.5 * R) as usize, || b.run());
        b.play(Breath::Slur, f, 0.7, (0.5 * R) as u64);
        let slurred = take((0.5 * R) as usize, || b.run());
        assert_finite(&slurred);
        assert!(cents(span(&slurred, 0.3, 0.5), f).abs() < 10.0, "{name}");
        // (And at once after the choke: the same breath goes on.)
        let mut b = Brass::new(R, patch, 3);
        b.play(Breath::Long, f, 0.7, u64::MAX);
        let _ = take(4000, || b.run());
        b.choke();
        b.play(Breath::Slur, f, 0.7, u64::MAX);
        assert_finite(&take(4000, || b.run()));
    }
}

/// A note sung (cantabile): begun gently and blown up to the note, then
/// held with vibrato; a plain note is straight.
#[test]
fn a_sung_note_swells_in_and_has_vibrato_once_held() {
    // How far the pitch of a held note wanders, over 80 ms every 40 ms,
    // once it has been held two seconds: read on the strongest of its
    // first six harmonics (little of a low note's first gets out of the
    // bell).
    let wander = |x: &[f32], n: f32| {
        let whole = span(x, 2.0, 2.9);
        let strongest = (1..=6).max_by(|a, b| {
            let of = |k: &usize| tone(whole, R, hz(n) * *k as f32);
            of(a).total_cmp(&of(b))
        });
        let f = hz(n) * strongest.unwrap_or(1) as f32;
        let pitches: Vec<f32> = (0..20)
            .map(|k| {
                let at = 2.0 + k as f32 * 0.04;
                let s = span(x, at, at + 0.08);
                1200.0 * (loudest(s, R, f * 0.97, f * 1.03) / f).log2()
            })
            .collect();
        let high = pitches.iter().copied().fold(f32::MIN, f32::max);
        high - pitches.iter().copied().fold(f32::MAX, f32::min)
    };
    for (name, patch) in FAMILY {
        let (low, top) = patch.range();
        let n = ((low + top) / 2.0).round();
        let sung = note(patch, Breath::Sung, n, 0.7, 3.0, 3.0);
        let plain = note(patch, Breath::Long, n, 0.7, 3.0, 3.0);
        // About an eighth of a semitone either side, and a plain note
        // under half of that.
        let (rocked, straight) = (wander(&sung, n), wander(&plain, n));
        assert!(
            rocked > 10.0 && rocked < 50.0,
            "{name}: sung, the pitch wanders {rocked} cents"
        );
        assert!(
            straight < 0.5 * rocked,
            "{name}: plain, it wanders {straight} cents"
        );
        // It begins softer than a tongued note, is at the note's level
        // by half a second, and is the note from the start.
        let (gentle, tongued) = (level(&sung, 0.05, 0.15), level(&plain, 0.05, 0.15));
        assert!(
            gentle < tongued - 3.0,
            "{name}: begun at {gentle} dB, tongued {tongued} dB"
        );
        let (arrived, held) = (level(&sung, 0.5, 0.9), level(&plain, 0.5, 0.9));
        assert!(
            (arrived - held).abs() < 1.5,
            "{name}: {arrived} dB against {held} dB"
        );
        let early = cents(span(&sung, 0.1, 0.25), hz(n));
        // (Begun at under half the breath, it is up to a quarter of a
        // semitone under until the ear has it.)
        assert!(early.abs() < 25.0, "{name}: {early} cents off as it begins");
    }
}

/// A short note is blown until it has spoken, on the lowest notes too,
/// where a note takes longest to speak.
#[test]
fn a_short_note_speaks_at_the_bottom_of_the_range() {
    for (name, patch) in FAMILY {
        let low = patch.range().0;
        for n in [low, low + 2.0, low + 5.0] {
            let long = note(patch, Breath::Long, n, 0.7, 1.0, 1.0);
            let short = note(patch, Breath::Staccato, n, 0.7, 1.0, 1.0);
            let most = (0..40).map(|k| level(&short, k as f32 * 0.01, k as f32 * 0.01 + 0.01));
            let most = most.fold(-200.0, f32::max);
            let held = level(&long, 0.5, 1.0);
            assert!(
                most > held - 6.0,
                "{name} note {n}: {most} dB at the most, held {held} dB"
            );
            assert!(level(&short, 0.6, 1.0) < held - 40.0, "{name} note {n}");
        }
    }
}

/// A quick note in a horn's tune (an ornament: 0.14 s at the fastest a
/// dungeon synth song goes, a little softer than its note) speaks and
/// is its pitch before it is over, all over the register the horn sings
/// that theme in.
#[test]
fn a_horns_quick_note_speaks_and_is_its_pitch() {
    for n in (41..=77).step_by(3).map(|n| n as f32) {
        let x = note(BrassPatch::HORN, Breath::Long, n, 0.55, 0.14, 0.14);
        let held = note(BrassPatch::HORN, Breath::Long, n, 0.55, 1.0, 1.0);
        let most = (0..14).map(|k| level(&x, k as f32 * 0.01, k as f32 * 0.01 + 0.01));
        let most = most.fold(-200.0, f32::max);
        let steady = level(&held, 0.5, 1.0);
        assert!(
            most > steady - 6.0,
            "note {n}: {most} dB at the most, held {steady} dB"
        );
        // (Its last 60 ms, or all of what a low note has by then.)
        let off = cents(span(&x, 0.08, 0.14), hz(n));
        assert!(off.abs() < 35.0, "note {n}: {off} cents off");
    }
}

/// What is heard is what the bell lets out: none of the standing
/// pressure the breath puts in the tube; and a hard low note, whose
/// wave steepens most, is still only its harmonics (no part of the wave
/// has come before the part ahead of it).
#[test]
fn what_is_heard_is_what_the_bell_lets_out() {
    for (name, patch) in FAMILY {
        let low = patch.range().0;
        for (n, vel) in [(low + 1.0, 1.0), (low + 12.0, 1.0), (low + 12.0, 0.3)] {
            let x = still(patch, n, vel, 3.5);
            // (Once the ear has settled: a pitch still moving by a hair is
            // no whole multiple of itself.)
            let s = span(&x, 2.5, 3.5);
            let f = loudest(s, R, hz(n) * 0.97, hz(n) * 1.03);
            let whole = rms(s);
            assert!(
                mean(s).abs() < 0.01 * whole,
                "{name} note {n}: a standing {} of {whole}",
                mean(s)
            );
            let count = ((0.45 * R / f) as usize).min(120);
            let harmonics: f32 = (1..=count)
                .map(|k| 0.5 * tone(s, R, f * k as f32).powi(2))
                .sum();
            assert!(
                harmonics > 0.97 * whole * whole,
                "{name} note {n} at {vel}: {} of it is harmonics",
                harmonics / (whole * whole)
            );
        }
    }
}

#[test]
fn the_same_seed_is_the_same_sound_at_any_rate_and_nonsense_stays_finite() {
    let render = |rate: f32, seed: u32| {
        let mut b = Brass::new(rate, BrassPatch::HORN, seed);
        b.play(Breath::Long, hz(55.0), 0.7, rate as u64);
        take(rate as usize, || b.run())
    };
    assert_eq!(render(R, 5), render(R, 5));
    assert_ne!(render(R, 5), render(R, 6));
    for rate in RATES {
        let x = render(rate, 5);
        let s = &x[(0.5 * rate) as usize..];
        let off = 1200.0 * (loudest(s, rate, hz(55.0) * 0.9, hz(55.0) * 1.1) / hz(55.0)).log2();
        assert!(off.abs() < 10.0, "at {rate} Hz: {off} cents off");
    }
    // A rate that is no rate, and notes that are no notes.
    for rate in [f32::NAN, f32::INFINITY, -1.0, 0.0, 1e12] {
        let mut b = Brass::new(rate, BrassPatch::TRUMPET, 1);
        b.play(Breath::Long, 440.0, 0.8, 4000);
        assert_finite(&take(4000, || b.run()));
    }
    let mut rand = Rand::new(9);
    let mut b = Brass::new(R, BrassPatch::TUBA, 2);
    let breaths = [
        Breath::Long,
        Breath::Staccato,
        Breath::Swell,
        Breath::Fall,
        Breath::Rip,
        Breath::Slur,
        Breath::Sung,
    ];
    for _ in 0..300 {
        let hold = rand.wild(1.0, 20_000.0);
        let hold = if hold.is_finite() {
            hold.max(0.0) as u64
        } else {
            u64::MAX
        };
        b.play(
            breaths[rand.below(7)],
            rand.wild(30.0, 400.0),
            rand.wild(0.0, 1.0),
            hold,
        );
        assert_finite(&take(600, || b.run()));
        if rand.below(5) == 0 {
            b.choke();
        }
    }
}

/// The bell's cutoff, on what is heard: of the wave that reaches the
/// bell, little of what is under 250 Hz gets out (the bell sends it
/// back) and most of what is over 2.5 kHz does; what lies between is
/// between.
#[test]
fn the_bell_lets_out_the_top_of_a_note_and_little_of_its_bottom() {
    for (name, patch) in FAMILY {
        // A hard low note: harmonics from under 100 Hz to over 5 kHz.
        let n = patch.range().0 + 2.0;
        let mut b = Brass::new(R, patch, 7);
        b.play(Breath::Long, hz(n), 1.0, (1.5 * R) as u64);
        let (mut heard, mut reaching) = (Vec::new(), Vec::new());
        for _ in 0..(1.5 * R) as usize {
            heard.push(b.run());
            reaching.push(b.reaching());
        }
        // How much of a band of what reaches the bell is heard.
        let let_out = |band: [Biquad; 2]| {
            let through = |x: &[f32]| {
                let [mut first, mut second] = band;
                let y: Vec<f32> = x.iter().map(|v| second.run(first.run(*v))).collect();
                rms(span(&y, 0.5, 1.5))
            };
            through(&heard) / through(&reaching)
        };
        let low = let_out([Biquad::lowpass(R, 250.0, 0.7); 2]);
        let high = let_out([Biquad::highpass(R, 2500.0, 0.7); 2]);
        let middle = let_out([Biquad::bandpass(R, 900.0, 2.0); 2]);
        assert!(
            high > 3.0 * low,
            "{name}: {low} of the bottom gets out, {high} of the top"
        );
        assert!(
            low < middle && middle < 1.5 * high,
            "{name}: {low}, {middle}, {high}"
        );
    }
}

/// Louder is brighter, and brassier: from velocity 0.25 to 1 the share
/// of a note's power over 1.5 kHz grows by 6 dB and more, and the middle
/// of its power rises by two fifths and more, on a middle note of each
/// size (the lips shut harder, and the wave steepens down the tube).
#[test]
fn pp_to_ff_brings_up_the_upper_partials() {
    for ((name, patch), n) in FAMILY.into_iter().zip([67.0, 55.0, 58.0, 43.0]) {
        let read = |vel: f32| {
            let x = note(patch, Breath::Long, n, vel, 1.5, 1.5);
            spectrum(span(&x, 0.5, 1.25), R, 1500.0)
        };
        let ((soft, soft_top), (hard, hard_top)) = (read(0.25), read(1.0));
        let up = 10.0 * (hard_top / soft_top.max(1e-12)).log10();
        assert!(
            up > 6.0 && hard > 1.4 * soft,
            "{name} {n}: over 1.5 kHz {up:+} dB, the middle {soft} to {hard} Hz"
        );
    }
}

/// A held note with the player doing `turns` from its start.
fn turned(patch: BrassPatch, n: f32, vel: f32, turns: BrassTurns, seconds: f32) -> Vec<f32> {
    let mut b = Brass::new(R, patch, 7);
    b.turn(turns);
    // (The hand is where it is asked before the note.)
    let _ = take((0.1 * R) as usize, || b.run());
    b.play(Breath::Long, hz(n), vel, (seconds * R) as u64);
    take((seconds * R) as usize, || b.run())
}

/// How much of a sine of `f` Hz the bell sends back with the player doing
/// `turns`.
fn sent_back(patch: BrassPatch, turns: BrassTurns, f: f32) -> f32 {
    let mut b = Brass::new(R, patch, 1);
    b.turn(turns);
    let _ = take((0.1 * R) as usize, || b.run());
    let [taps, _] = b.bell();
    let (mut re, mut im) = (0.0f32, 0.0f32);
    for (i, t) in taps.iter().enumerate() {
        let w = std::f32::consts::TAU * f * i as f32 / R;
        re += t * w.cos();
        im += t * w.sin();
    }
    re.hypot(im)
}

/// Dell and others 2010, after Backus: with no hand in its bell a horn's
/// resonances over 450 Hz are far weaker and over 750 Hz gone; with a hand
/// there they go on. And nothing that stands in a bell sends back more than
/// reaches it.
#[test]
fn a_hand_in_the_horns_bell_keeps_its_high_resonances() {
    let with = |hand: f32| BrassTurns {
        hand,
        ..BrassTurns::default()
    };
    for (f, more) in [(600.0, 1.05), (750.0, 1.1), (900.0, 1.15)] {
        let (out, own, shut) = (
            sent_back(BrassPatch::HORN, with(-1.0), f),
            sent_back(BrassPatch::HORN, with(0.0), f),
            sent_back(BrassPatch::HORN, with(1.0), f),
        );
        assert!(
            own > more * out && shut > 0.95 * own,
            "{f} Hz: {out} with no hand, {own} with one, {shut} stopped"
        );
    }
    for (name, patch) in FAMILY {
        for hand in [-1.0, 0.0, 0.5, 1.0] {
            for (mute, cup, harmon) in [
                (0.0, 0.0, 0.0),
                (1.0, 0.0, 0.0),
                (0.0, 1.0, 0.0),
                (0.0, 0.0, 1.0),
                (0.5, 0.5, 0.5),
            ] {
                let turns = BrassTurns {
                    hand,
                    mute,
                    cup,
                    harmon,
                    ..BrassTurns::default()
                };
                for f in [50.0, 120.0, 300.0, 700.0, 1500.0, 4000.0] {
                    let back = sent_back(patch, turns, f);
                    assert!(back < 1.01, "{name} {turns:?}: {back} of {f} Hz comes back");
                }
            }
        }
    }
}

/// Every turn at either end is heard, stays a sound, and is still the note
/// where the pitch is not what it changes.
#[test]
fn what_a_player_turns_is_heard_and_stays_a_sound() {
    let own = BrassTurns::default();
    for (name, patch) in FAMILY {
        let (low, top) = patch.range();
        let n = ((low + top) / 2.0).round();
        let plain = turned(patch, n, 0.7, own, 1.0);
        let turns = [
            ("mute", BrassTurns { mute: 1.0, ..own }),
            ("cup", BrassTurns { cup: 1.0, ..own }),
            ("harmon", BrassTurns { harmon: 1.0, ..own }),
            ("hand", BrassTurns { hand: 1.0, ..own }),
            ("away", BrassTurns { away: 1.0, ..own }),
            ("air", BrassTurns { air: 6.0, ..own }),
            (
                "unsteady",
                BrassTurns {
                    unsteady: 4.0,
                    ..own
                },
            ),
            (
                "flutter",
                BrassTurns {
                    flutter: 1.0,
                    ..own
                },
            ),
            ("growl", BrassTurns { growl: 1.0, ..own }),
            ("sing", BrassTurns { sing: 1.0, ..own }),
            ("tongue", BrassTurns { tongue: 0.0, ..own }),
            ("tongue 2", BrassTurns { tongue: 2.0, ..own }),
        ];
        for (what, turns) in turns {
            let x = turned(patch, n, 0.7, turns, 1.0);
            assert_finite(&x);
            assert!(peak(&x) < 2.0, "{name} {what}: peak {}", peak(&x));
            let heard = level(&x, 0.5, 1.0);
            let was = level(&plain, 0.5, 1.0);
            assert!(heard > was - 40.0, "{name} {what}: {heard} dB from {was}");
            let other: Vec<f32> = x.iter().zip(&plain).map(|(a, b)| a - b).collect();
            assert!(
                level(&other, 0.0, 1.0) > was - 30.0,
                "{name} {what}: nothing of it is heard"
            );
            if !matches!(what, "flutter" | "growl" | "sing" | "hand") {
                let off = cents(span(&x, 0.5, 1.0), hz(n));
                assert!(off.abs() < 30.0, "{name} {what}: {off} cents off");
            }
        }
    }
}

/// Measured on a trombone sung into (Velut and others 2016): tones appear
/// that neither the lips nor the voice makes, at their sum and difference.
#[test]
fn a_voice_sung_into_it_makes_tones_of_its_own_with_the_note() {
    let n = 53.0;
    let own = BrassTurns::default();
    let plain = turned(BrassPatch::TROMBONE, n, 0.7, own, 1.5);
    let sung = turned(
        BrassPatch::TROMBONE,
        n,
        0.7,
        BrassTurns { sing: 1.0, ..own },
        1.5,
    );
    let f = hz(n);
    // (A fifth over the note: half the note, once and a half, two and a half.)
    let voice = 2f32.powf(7.0 / 12.0) * f;
    for between in [voice - f, voice, voice + f] {
        // (Tapered at both ends, or the note itself, a hundred times as
        // strong, spills over what lies beside it.)
        let near = |x: &[f32]| {
            let held = span(x, 0.5, 1.5);
            let turn = std::f32::consts::TAU / held.len() as f32;
            let x: Vec<f32> = (held.iter().enumerate())
                .map(|(i, v)| v * (1.0 - (turn * i as f32).cos()))
                .collect();
            tone(&x, R, loudest(&x, R, between * 0.98, between * 1.02))
        };
        assert!(
            near(&sung) > 4.0 * near(&plain),
            "{between} Hz: {} sung, {} not",
            near(&sung),
            near(&plain)
        );
    }
}

/// A slide goes through every pitch between two notes on one resonance: no
/// step in it, the breath never stopping.
#[test]
fn a_trombones_slide_goes_through_what_lies_between() {
    let (from, to) = (hz(46.0), hz(50.0));
    let mut b = Brass::new(R, BrassPatch::TROMBONE, 7);
    b.turn(BrassTurns {
        slide: 0.6,
        ..BrassTurns::default()
    });
    b.play(Breath::Long, to, 0.7, (2.0 * R) as u64);
    let _ = take((0.6 * R) as usize, || b.run());
    b.play(Breath::Slur, from, 0.7, (2.0 * R) as u64);
    let x = take((1.2 * R) as usize, || b.run());
    let pitches: Vec<f32> = (0..7)
        .map(|k| {
            let at = 0.02 + k as f32 * 0.1;
            let s = span(&x, at, at + 0.09);
            let near = loudest(s, R, 1.9 * from, 2.1 * to) / 2.0;
            12.0 * (near / from).log2()
        })
        .collect();
    assert!(
        pitches
            .windows(2)
            .all(|p| p[1] < p[0] + 0.3 && p[0] - p[1] < 1.6),
        "semitones over the note it goes to: {pitches:?}"
    );
    assert!(cents(span(&x, 0.9, 1.2), from).abs() < 12.0);
}

/// Vibrato asked for rocks any note, begun with it or held already, as
/// quick as is asked; none asked, a plain note does not rock.
#[test]
fn vibrato_asked_for_rocks_a_plain_note() {
    // How much of the pitch's wander is at `speed`, in cents: the pitch
    // every 20 ms, over two seconds.
    let rocks = |x: &[f32], f: f32, speed: f32| {
        let pitches: Vec<f32> = (0..100)
            .map(|k| {
                let at = 1.0 + k as f32 * 0.02;
                let s = span(x, at, at + 0.06);
                1200.0 * (loudest(s, R, f * 2.0 * 0.96, f * 2.0 * 1.04) / (2.0 * f)).log2()
            })
            .collect();
        let middle = mean(&pitches);
        let about: Vec<f32> = pitches.iter().map(|p| p - middle).collect();
        tone(&about, 50.0, speed)
    };
    for (name, patch) in FAMILY {
        let (low, top) = patch.range();
        let n = ((low + top) / 2.0).round();
        let play = |vibrato: f32, rock: f32| {
            let mut b = Brass::new(R, patch, 7);
            b.turn(BrassTurns {
                rock,
                unsteady: 0.0,
                ..BrassTurns::default()
            });
            b.play(Breath::Long, hz(n), 0.6, (3.1 * R) as u64);
            // (Asked half a second into the note.)
            let mut x = take((0.5 * R) as usize, || b.run());
            b.express(1.0, 0.0, vibrato, 1.0);
            x.extend(take((2.6 * R) as usize, || b.run()));
            x
        };
        let near = |x: &[f32], hertz: f32| {
            (-4..=4)
                .map(|k| rocks(x, hz(n), hertz * (1.0 + k as f32 * 0.02)))
                .fold(0.0, f32::max)
        };
        let (still, wide, quick) = (play(1.0, 1.0), play(4.0, 1.0), play(4.0, 1.5));
        assert!(
            near(&wide, 5.0) > 10.0 && near(&wide, 5.0) > 6.0 * near(&still, 5.0),
            "{name}: {} cents asked, {} not",
            near(&wide, 5.0),
            near(&still, 5.0)
        );
        assert!(
            near(&quick, 7.5) > 2.0 * near(&quick, 5.0),
            "{name}: half as quick again, {} cents at 7.5 a second, {} at 5",
            near(&quick, 7.5),
            near(&quick, 5.0)
        );
    }
}

/// As recorded: of Iowa's horn, 32 notes each, 0.4 to 6 hundredths of the
/// power lie over 1 kHz played mf (the middle note 1.7), 2 to 21 played ff
/// (the middle one 7). Ours is held to that band, so it cannot drift back to
/// the bright horn it was (over 20 hundredths at mf).
#[test]
fn a_horn_is_dark_until_it_is_blown_hard() {
    let over = |n: f32, vel: f32| {
        let x = note(BrassPatch::HORN, Breath::Long, n, vel, 1.5, 1.5);
        spectrum(span(&x, 0.5, 1.25), R, 1000.0).1
    };
    let read = [42.0, 47.0, 52.0, 57.0, 62.0, 67.0].map(|n| (n, over(n, 0.5), over(n, 1.0)));
    println!("{read:?}");
    for (n, middling, hard) in read {
        assert!(
            middling < 0.09 && hard < 0.25 && hard > middling,
            "note {n}: {middling} of it over 1 kHz, {hard} blown hard"
        );
    }
    let middle = |mut x: [f32; 6]| {
        x.sort_by(f32::total_cmp);
        0.5 * (x[2] + x[3])
    };
    let (middling, hard) = (middle(read.map(|r| r.1)), middle(read.map(|r| r.2)));
    assert!(
        (0.004..0.05).contains(&middling) && (0.02..0.21).contains(&hard),
        "the middle notes: {middling} over 1 kHz, {hard} blown hard"
    );
}

/// A mute mutes: every note a little at the least (it takes more of one than
/// of another), and all of them together plainly. One taken out of the bell
/// in a held note leaves that note, in tune and near as loud: the player
/// follows with tube and lips.
#[test]
fn a_mute_is_softer_and_comes_out_again() {
    let own = BrassTurns::default();
    for (name, patch) in FAMILY {
        let (low, top) = patch.range();
        let mut taken = [0.0f32; 3];
        for n in [low + 7.0, ((low + top) / 2.0).round(), top - 6.0] {
            let open = level(&turned(patch, n, 0.6, own, 1.0), 0.5, 1.0);
            for (which, (what, turns)) in [
                ("mute", BrassTurns { mute: 1.0, ..own }),
                ("cup", BrassTurns { cup: 1.0, ..own }),
                ("harmon", BrassTurns { harmon: 1.0, ..own }),
            ]
            .into_iter()
            .enumerate()
            {
                let mut b = Brass::new(R, patch, 7);
                b.turn(turns);
                let _ = take((0.1 * R) as usize, || b.run());
                b.play(Breath::Long, hz(n), 0.6, (3.0 * R) as u64);
                let muted = level(&take(R as usize, || b.run()), 0.5, 1.0);
                if let Some(taken) = taken.get_mut(which) {
                    *taken += (open - muted) / 3.0;
                }
                assert!(
                    muted < open - 1.0,
                    "{name} note {n}: {open} dB open, {muted} dB with a {what}"
                );
                b.turn(own);
                let x = take((1.5 * R) as usize, || b.run());
                let after = level(&x, 1.0, 1.5);
                let off = cents(span(&x, 1.0, 1.5), hz(n));
                assert!(
                    (after - open).abs() < 2.5 && off.abs() < 10.0,
                    "{name} note {n}: {open} dB open, {after} dB with the {what} out again, {off} cents off"
                );
            }
        }
        println!("{name}: straight, cup and harmon take {taken:?} dB");
        assert!(taken.iter().all(|t| *t > 3.0), "{name}: {taken:?}");
    }
}

/// A mute or a hand anywhere on its way in leaves a note a note: it speaks, in
/// tune, softer than the open one by no more than would lose it.
#[test]
fn a_mute_half_in_leaves_every_note() {
    // (A player who does not drift: what is read is the note's own.)
    let own = BrassTurns {
        unsteady: 0.0,
        ..BrassTurns::default()
    };
    for (name, patch) in FAMILY {
        for n in notes(&patch, 5) {
            let open = level(&turned(patch, n, 0.6, own, 0.8), 0.4, 0.8);
            for x in [0.25, 0.5, 0.75, 1.0] {
                for (what, turns) in [
                    ("mute", BrassTurns { mute: x, ..own }),
                    ("cup", BrassTurns { cup: x, ..own }),
                    ("harmon", BrassTurns { harmon: x, ..own }),
                    ("hand", BrassTurns { hand: x, ..own }),
                ] {
                    // (Behind a half-shut plunger a low note swells: its wah.)
                    let more = if what == "hand" { 6.0 } else { 4.0 };
                    let y = turned(patch, n, 0.6, turns, 0.8);
                    let s = span(&y, 0.4, 0.8);
                    let heard = level(&y, 0.4, 0.8);
                    // (On the strongest of its harmonics: a mute can take
                    // nearly all of the first.)
                    let of = |k: usize| tone(s, R, hz(n) * k as f32);
                    let most = (1..=8).max_by(|a, b| of(*a).total_cmp(&of(*b)));
                    let f = hz(n) * most.unwrap_or(1) as f32;
                    let off = 1200.0 * (loudest(s, R, f * 0.97, f * 1.03) / f).log2();
                    // Heard in its octave: its odd harmonics are there.
                    let sum = |from: usize| {
                        let all = (from..=12).step_by(2).map(|k| of(k).powi(2));
                        all.sum::<f32>().sqrt()
                    };
                    let odd = amp_db(sum(1) / sum(2).max(1e-9));
                    assert!(
                        what == "hand" || odd > -18.0,
                        "{name} note {n}, {what} {x}: its odd harmonics are {odd} dB"
                    );
                    assert!(
                        heard > open - 26.0 && heard < open + more && off.abs() < 20.0,
                        "{name} note {n}, {what} {x}: {heard} dB, {open} open, {off} cents off"
                    );
                }
            }
        }
    }
}
