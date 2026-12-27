//! What every brass and every woodwind promises alike, whatever its mouth is
//! on: a row each, with how near it keeps to it.

use super::*;
use crate::*;

const R: f32 = CD_RATE;

#[derive(Clone, Copy)]
enum Of {
    Brass(BrassPatch),
    Wood(WindPatch),
}

/// One of them, played.
enum Blown {
    Brass(Box<Brass>),
    Wood(Box<Wind>),
}

macro_rules! each {
    ($it:expr, $b:ident => $do:expr) => {
        match $it {
            Blown::Brass($b) => $do,
            Blown::Wood($b) => $do,
        }
    };
}

impl Blown {
    fn play(&mut self, breath: Breath, n: f32, vel: f32, held: f32) {
        self.asked(breath, hz(n), vel, (held * R) as u64);
    }
    fn asked(&mut self, breath: Breath, hz: f32, vel: f32, hold: u64) {
        each!(self, b => b.play(breath, hz, vel, hold));
    }
    fn hear(&mut self, seconds: f32) -> Vec<f32> {
        take((seconds * R) as usize, || each!(self, b => b.run()))
    }
    fn choke(&mut self) {
        each!(self, b => b.choke());
    }
    fn breath(&self) -> f32 {
        each!(self, b => b.breath())
    }
    /// What is heard in `seconds`, and the least breath in them.
    fn least(&mut self, seconds: f32) -> (Vec<f32>, f32) {
        let mut least = f32::MAX;
        let heard = take((seconds * R) as usize, || {
            let y = each!(self, b => b.run());
            least = least.min(self.breath());
            y
        });
        (heard, least)
    }
}

struct Row {
    name: &'static str,
    of: Of,
    /// The softest velocity it is held to.
    soft: f32,
    /// How far it may be off a note (cents), how long it may take to speak
    /// (s), how far a held note's level may move, a line's notes lie from its
    /// middle one, and a short note stay under a held one (dB).
    off: f32,
    soon: f32,
    moves: f32,
    even: f32,
    short: f32,
}

/// (A tuba or a low horn takes longer to speak than a trumpet.)
const fn brass(name: &'static str, patch: BrassPatch, soon: f32) -> Row {
    Row {
        name,
        of: Of::Brass(patch),
        soft: 0.15,
        off: 10.0,
        soon,
        moves: 1.5,
        even: 8.0,
        short: 6.0,
    }
}

const fn wood(name: &'static str, patch: WindPatch) -> Row {
    Row {
        name,
        of: Of::Wood(patch),
        soft: 0.0,
        off: 5.0,
        soon: 0.25,
        moves: 1.0,
        even: 3.0,
        short: 9.0,
    }
}

/// (The chanter last: its breath is the bag's, no player's.)
const ROWS: [Row; 11] = [
    brass("trumpet", BrassPatch::TRUMPET, 0.12),
    brass("trombone", BrassPatch::TROMBONE, 0.12),
    brass("horn", BrassPatch::HORN, 0.16),
    brass("tuba", BrassPatch::TUBA, 0.16),
    // (Its softest grow into themselves: of Iowa's recorded pp the middle one
    // moves 0.6 dB, one in ten 1.9 and more.)
    Row {
        moves: 2.0,
        ..wood("clarinet", WindPatch::CLARINET)
    },
    // (Its highest, softest notes come a little later than the rest.)
    Row {
        soon: 0.3,
        ..wood("oboe", WindPatch::OBOE)
    },
    wood("flute", WindPatch::FLUTE),
    wood("bansuri", WindPatch::BANSURI),
    wood("ney", WindPatch::NEY),
    wood("shakuhachi", WindPatch::SHAKUHACHI),
    wood("chanter", WindPatch::CHANTER),
];

fn tongued() -> impl Iterator<Item = &'static Row> {
    ROWS.iter().filter(|r| r.name != "chanter")
}

impl Row {
    fn made(&self, rate: f32, seed: u32) -> Blown {
        match self.of {
            Of::Brass(p) => Blown::Brass(Box::new(Brass::new(rate, p, seed))),
            Of::Wood(p) => Blown::Wood(Box::new(Wind::new(rate, p, seed))),
        }
    }
    fn range(&self) -> (f32, f32) {
        match self.of {
            Of::Brass(p) => p.range(),
            Of::Wood(p) => p.range(),
        }
    }
    /// A note of its line: a brass's in the middle, a woodwind's low, where
    /// the notes over it are on the same resonance.
    fn line(&self) -> f32 {
        let (low, top) = self.range();
        match self.of {
            Of::Brass(_) => ((low + top) / 2.0).round(),
            Of::Wood(_) => low + 3.0,
        }
    }
    fn note(&self, breath: Breath, n: f32, vel: f32, held: f32, seconds: f32) -> Vec<f32> {
        let mut b = self.made(R, 7);
        b.play(breath, n, vel, held);
        b.hear(seconds)
    }
    fn tuned(&self, x: &[f32], from: f32, to: f32, n: f32, what: &str) {
        let off = cents_within(span(x, from, to), hz(n), 0.8, 1.25);
        assert!(off.abs() < self.off, "{}: {what}: {off} cents", self.name);
    }
}

/// The loudest hundredth of a second of `x` from `from` to `to`.
fn loudest_part(x: &[f32], from: f32, to: f32) -> f32 {
    let count = ((to - from) * 100.0).round() as usize;
    let at = |k: usize| span_level(x, from + k as f32 * 0.01, from + (k + 1) as f32 * 0.01);
    (0..count).map(at).fold(f32::MIN, f32::max)
}

/// Every second note, soft, middling and hard: spoken soon, in tune, and held
/// at one level.
#[test]
fn a_note_speaks_soon_is_in_tune_and_holds_its_level() {
    for row in &ROWS {
        let (low, top) = row.range();
        for n in (low as i32..=top as i32).step_by(2).map(|n| n as f32) {
            for vel in [row.soft, 0.55, 1.0] {
                let x = row.note(Breath::Long, n, vel, 1.0, 1.0);
                let what = format!("{} note {n} at {vel}", row.name);
                assert!(x.iter().all(|y| y.abs() < 1.0), "{what}");
                row.tuned(&x, 0.6, 1.0, n, &what);
                let held = span_level(&x, 0.8, 1.0);
                assert!(held > -45.0, "{what}: held at {held} dB");
                let moves = span_level(&x, 0.5, 0.7) - held;
                assert!(moves.abs() < row.moves, "{what}: moves {moves} dB");
                let spoken = loudest_part(&x, 0.0, row.soon + 0.01);
                assert!(spoken > held - 6.0, "{what}: {spoken} dB by then, {held}");
            }
        }
    }
}

/// At one velocity every note of its range is about as loud.
#[test]
fn a_line_is_even_from_note_to_note() {
    for row in &ROWS {
        let (low, top) = row.range();
        let loud = |n: i32| span_level(&row.note(Breath::Long, n as f32, 0.6, 0.8, 0.8), 0.5, 0.8);
        let all: Vec<f32> = (low as i32..=top as i32).map(loud).collect();
        let mut sorted = all.clone();
        sorted.sort_by(f32::total_cmp);
        let middle = sorted[sorted.len() / 2];
        let even = all.iter().all(|l| (l - middle).abs() < row.even);
        assert!(even, "{}: middle {middle}: {all:?}", row.name);
    }
}

/// A short note, however long it is written, speaks (at the bottom of the
/// range too, where that takes longest), is no louder than a held one, and is
/// over.
#[test]
fn a_short_note_speaks_and_is_over_while_a_long_one_is_blown() {
    for row in tongued() {
        let low = row.range().0;
        for n in [low, low + 2.0, low + 5.0, row.line()] {
            let long = row.note(Breath::Long, n, 0.7, 1.0, 1.4);
            let short = row.note(Breath::Staccato, n, 0.7, 10.0, 1.4);
            let (held, most) = (span_level(&long, 0.5, 1.0), loudest_part(&short, 0.0, 0.4));
            let what = format!("{} note {n}: {most} dB, held {held}", row.name);
            assert!(most > held - row.short, "{what}");
            assert!(most < loudest_part(&long, 0.0, 1.0) + 1.0, "{what}");
            assert!(span_level(&short, 0.6, 1.0) < held - 40.0, "{what}");
            assert!(span_level(&long, 1.25, 1.4) < held - 20.0, "{what}");
        }
    }
}

/// A slur is one breath, and a tongued note a new one; with nobody sounding a
/// slur is a tongued note.
#[test]
fn a_slur_is_one_breath_and_a_tongued_note_a_new_one() {
    for row in tongued() {
        let n = row.line();
        let second = |breath: Breath| {
            let mut b = row.made(R, 7);
            b.play(Breath::Long, n, 0.7, 0.5);
            let mut x = b.hear(0.5);
            b.play(breath, n + 2.0, 0.7, 0.5);
            let (joined, least) = b.least(0.02);
            x.extend(joined);
            x.extend(b.hear(0.47));
            row.tuned(&x, 0.3, 0.5, n, "before");
            row.tuned(&x, 0.8, 0.99, n + 2.0, "after");
            least / b.breath()
        };
        let (kept, anew) = (second(Breath::Slur), second(Breath::Long));
        assert!(kept > 0.8, "{}: a slur's breath falls to {kept}", row.name);
        assert!(anew < 0.2, "{}: tongued, it starts at {anew}", row.name);
        let alone = row.note(Breath::Slur, n, 0.7, 0.5, 0.5);
        assert_eq!(alone, row.note(Breath::Long, n, 0.7, 0.5, 0.5));
    }
}

/// The same note again is the same player's: the tongue shuts the breath off
/// before it lets it go, so the note dips and comes back as loud as it was.
#[test]
fn a_note_played_again_is_tongued_again() {
    for row in tongued() {
        let n = row.line();
        let mut b = row.made(R, 3);
        b.play(Breath::Long, n, 0.6, 2.0);
        let was = span_level(&b.hear(0.5), 0.3, 0.5);
        b.play(Breath::Long, n, 0.6, 2.0);
        let (mut again, least) = b.least(0.012);
        again.extend(b.hear(0.6));
        let left = least / b.breath();
        assert!(left < 0.1, "{}: {left} of the breath is left", row.name);
        // (Down a tuba's tube the gap itself takes 16 ms to come out.)
        let dip = (0..14).map(|k| k as f32 * 0.005);
        let dip = dip.map(|at| span_level(&again, at, at + 0.01));
        let (dip, back) = (dip.fold(f32::MAX, f32::min), span_level(&again, 0.4, 0.6));
        let what = format!("{}: {was} dB, {dip}, then {back}", row.name);
        assert!(dip < was - 3.0 && (back - was).abs() < 1.5, "{what}");
    }
}

/// A note and the one before it ringing out: two sound at once, each as it
/// does alone (the second a slur of what nobody has begun to blow: tongued). A
/// choke stops them, and what is slurred after it is tongued.
#[test]
fn two_notes_sound_at_once_and_a_choke_stops_them() {
    for row in tongued() {
        let chord = [row.line(), row.line() + 7.0];
        let mut b = row.made(R, 3);
        b.play(Breath::Long, chord[0], 0.6, 2.0);
        b.play(Breath::Slur, chord[1], 0.6, 2.0);
        let x = b.hear(1.0);
        for n in chord {
            let alone = row.note(Breath::Long, n, 0.6, 1.0, 1.0);
            let here = |x: &[f32]| {
                let s = span(x, 0.5, 1.0);
                tone(s, R, loudest(s, R, hz(n) * 0.985, hz(n) * 1.015))
            };
            let share = here(&x) / here(&alone);
            assert!(share > 0.5, "{} note {n}: {share} of it", row.name);
        }
        b.choke();
        let after = b.hear(1.0);
        assert!(span_level(&after, 0.5, 1.0) < span_level(&x, 0.5, 1.0) - 50.0);
        let choked = |breath: Breath| {
            let mut b = row.made(R, 3);
            b.asked(Breath::Long, hz(chord[0]), 0.7, u64::MAX);
            b.hear(0.1);
            b.choke();
            b.hear(0.5);
            b.play(breath, chord[0], 0.7, 0.5);
            b.hear(0.5)
        };
        let again = choked(Breath::Slur);
        row.tuned(&again, 0.3, 0.5, chord[0], "after a choke");
        assert_eq!(again, choked(Breath::Long), "{}", row.name);
    }
}

/// A quick note of a tune (an ornament: 0.14 s at the fastest a dungeon synth
/// song goes, a little softer than its note) speaks and is its pitch before it
/// is over, where the instruments that play that theme have it.
#[test]
fn a_quick_note_speaks_and_is_its_pitch() {
    for (name, vel, low, top) in [
        ("horn", 0.55, 41, 77),
        ("flute", 0.4, 60, 84),
        ("oboe", 0.4, 58, 84),
        ("ney", 0.4, 58, 84),
        ("clarinet", 0.4, 58, 82),
    ] {
        let row = ROWS.iter().find(|r| r.name == name).unwrap();
        for n in (low..=top).step_by(3).map(|n| n as f32) {
            let quick = row.note(Breath::Long, n, vel, 0.14, 0.3);
            let held = span_level(&row.note(Breath::Long, n, vel, 1.0, 1.0), 0.6, 1.0);
            let most = loudest_part(&quick, 0.0, 0.16);
            let off = cents_within(span(&quick, 0.07, 0.15), hz(n), 0.8, 1.25);
            let what = format!("{name} note {n}: {most} dB of {held}, {off} cents off");
            assert!(most > held - 6.0 && off.abs() < 35.0, "{what}");
        }
    }
}

#[test]
fn the_same_seed_is_the_same_sound_at_any_rate_and_nonsense_stays_finite() {
    let mut rand = Rand::new(9);
    for row in &ROWS {
        let (low, top) = row.range();
        for (rate, n) in [
            (22_050.0, low + 4.0),
            (48_000.0, row.line()),
            (96_000.0, top - 4.0),
        ] {
            let sound = |seed: u32| {
                let mut b = row.made(rate, seed);
                b.asked(Breath::Long, hz(n), 0.65, rate as u64);
                take(rate as usize, || each!(&mut b, b => b.run()))
            };
            let x = sound(5);
            assert_eq!(x, sound(5));
            assert_ne!(x, sound(6));
            let s = &x[(0.6 * rate) as usize..];
            let off = 1200.0 * (loudest(s, rate, hz(n) * 0.8, hz(n) * 1.25) / hz(n)).log2();
            assert!(off.abs() < 10.0, "{} at {rate} Hz: {off} cents", row.name);
        }
        for rate in [f32::NAN, f32::INFINITY, -1.0, 0.0, 1.0, 1e12, R] {
            let mut b = row.made(rate, 1);
            for _ in 0..20 {
                let hold = rand.wild(1.0, 20_000.0);
                let hold = if hold > 0.0 { hold as u64 } else { u64::MAX };
                let breath = [Breath::Long, Breath::Staccato, Breath::Slur][rand.below(3)];
                b.asked(breath, rand.wild(30.0, 900.0), rand.wild(0.0, 1.0), hold);
                let x = b.hear(0.01);
                assert!(
                    x.iter().all(|y| y.is_finite() && y.abs() < 10.0),
                    "{}",
                    row.name
                );
                if rand.below(5) == 0 {
                    b.choke();
                }
            }
        }
    }
}
