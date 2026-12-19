//! Bowed strings: what the module's words promise of a string under a
//! bow, measured at the bridge and after the body.

use super::*;
use crate::measure::amp_db;
use crate::*;

const R: f32 = 44_100.0;
const FAMILY: [(&str, BowedPatch); 4] = [
    ("violin", BowedPatch::VIOLIN),
    ("viola", BowedPatch::VIOLA),
    ("cello", BowedPatch::CELLO),
    ("double bass", BowedPatch::BASS),
];

/// A patch whose finger stays still, so a pitch can be read.
fn still(patch: BowedPatch) -> BowedPatch {
    BowedPatch {
        vibrato: 0.0,
        scoop: 0.0,
        ..patch
    }
}

/// `seconds` of a note of MIDI `note` held `held` seconds: what the
/// strings give the bridge, and what the body gives the air.
fn note(
    patch: BowedPatch,
    bowing: Bowing,
    note: f32,
    vel: f32,
    held: f32,
    seconds: f32,
) -> (Vec<f32>, Vec<f32>) {
    let n = (seconds * R) as usize;
    let mut at_bridge = Bowed::new(R, patch, 7);
    at_bridge.play(bowing, hz(note), vel, (held * R) as u64, None);
    let mut whole = Bowed::new(R, patch, 7);
    whole.play(bowing, hz(note), vel, (held * R) as u64, None);
    (take(n, || at_bridge.strings()), take(n, || whole.run()))
}

fn span(x: &[f32], from: f32, to: f32) -> &[f32] {
    &x[(from * R) as usize..((to * R) as usize).min(x.len())]
}

fn cents(x: &[f32], near: f32) -> f32 {
    1200.0 * (loudest(x, R, near * 0.9, near * 1.1) / near).log2()
}

/// How far harmonic `k` of `f` in `x` is from a sawtooth's (1/k of the
/// first), in dB.
fn from_saw(x: &[f32], f: f32, k: usize) -> f32 {
    amp_db(tone(x, R, f * k as f32) / tone(x, R, f).max(1e-9)) + amp_db(k as f32)
}

#[test]
fn the_four_sizes_have_their_strings_and_their_ranges() {
    let lowest = FAMILY.map(|(_, p)| p.range().0);
    // G3, C3, C2 and E1.
    assert_eq!(lowest, [55.0, 48.0, 36.0, 28.0]);
    for (name, patch) in FAMILY {
        let [a, b, c, d] = patch.strings;
        let (low, high) = patch.range();
        assert!(a < b && b < c && c < d, "{name}");
        assert_eq!((low, high), (a, d + 24.0), "{name}");
        // Tuned in fifths, but the double bass in fourths.
        let step = if name == "double bass" { 5.0 } else { 7.0 };
        assert_eq!([b - a, c - b, d - c], [step; 3], "{name}");
    }
    // A viola is a fifth under a violin, a cello an octave under a viola.
    assert_eq!(
        BowedPatch::VIOLIN.strings.map(|s| s - 7.0),
        BowedPatch::VIOLA.strings
    );
    assert_eq!(
        BowedPatch::VIOLA.strings.map(|s| s - 12.0),
        BowedPatch::CELLO.strings
    );
    // The fiddle is the violin.
    assert_eq!(BowedPatch::FIDDLE.strings, BowedPatch::VIOLIN.strings);
    assert_eq!(BowedPatch::FIDDLE.body, BowedPatch::VIOLIN.body);
}

#[test]
fn a_bowed_note_is_in_tune_and_holds_its_level_for_its_length() {
    for (name, patch) in FAMILY {
        let (low, high) = patch.range();
        for at in [low, low + 7.0, low + 16.0, low + 31.0, high - 12.0] {
            for vel in [0.15, 0.5, 1.0] {
                let (bridge, air) = note(still(patch), Bowing::Long, at, vel, 2.0, 2.5);
                assert_finite(&air);
                let off = cents(span(&bridge, 0.5, 1.5), hz(at));
                assert!(off.abs() < 15.0, "{name} {at} at {vel}: {off} cents off");
                // From half a second in to its end, no quarter
                // second is 4 dB from the one before: a bow, not a pluck.
                let levels: Vec<f32> = (2..8)
                    .map(|i| amp_db(rms(span(&air, 0.25 * i as f32, 0.25 * (i + 1) as f32))))
                    .collect();
                for pair in levels.windows(2) {
                    assert!(
                        (pair[0] - pair[1]).abs() < 4.0,
                        "{name} {at} at {vel}: {levels:?}"
                    );
                }
                // Heard at every velocity, and under full scale.
                assert!(
                    levels[2] > -55.0 && peak(&air) < 1.0,
                    "{name} {at} at {vel}: {levels:?}"
                );
                // The bow lifted, it is gone.
                assert!(
                    amp_db(rms(span(&air, 2.35, 2.5))) < levels[2] - 6.0,
                    "{name} {at}"
                );
            }
        }
    } // A tremolo is in tune through its strokes, soft or hard, on every
    // note: where it has a pitch, that is its note's (within 30 cents,
    // 80 times in a hundred, the rest each stroke's bite: a string pressed
    // past what it takes grinds flat, one pressed too little slips twice a
    // period, an octave up). It has a pitch for a quarter of the time it
    // sounds and more (the rest is the bow turning), but on the double
    // bass, whose low strokes are too few periods long to read. So too a
    // tremolo written a stroke at a time (85 times in a hundred).
    for (name, patch) in FAMILY {
        let (low, high) = patch.range();
        for at in (low as i32..=high as i32 - 6).map(|n| n as f32) {
            for vel in [0.25, 1.0] {
                let (shaken, _) = note(still(patch), Bowing::Tremolo, at, vel, 1.4, 1.4);
                let (tuned, pitched) = in_tune(span(&shaken, 0.3, 1.3), hz(at), 30.0);
                assert!(tuned > 0.8, "{name} {at} at {vel}: {tuned} in tune");
                assert!(
                    pitched > 0.25 || name == "double bass",
                    "{name} {at} at {vel}: a pitch {pitched} of the time"
                );
                // Written stroke by stroke, sixteenths at 170 bpm.
                let mut strings = Bowed::new(R, still(patch), 7);
                let mut written = Vec::new();
                while written.len() < (1.4 * R) as usize {
                    let step = (R * 60.0 / 170.0 / 4.0) as u64;
                    strings.play(Bowing::Tremolo, hz(at), vel, step, None);
                    written.extend(take(step as usize, || strings.strings()));
                }
                let (tuned, _) = in_tune(span(&written, 0.3, 1.3), hz(at), 30.0);
                assert!(
                    tuned > 0.85,
                    "{name} {at} at {vel}, written: {tuned} in tune"
                );
            }
        }
    }
}

/// The pitch of `x` period by period, every 2.5 ms: the lag near the
/// note's period at which two periods best match the next two, in cents
/// from `near`, with the window's level and how well it matched.
fn periods(x: &[f32], near: f32) -> Vec<(f32, f32, f32)> {
    let p = R / near;
    let w = (2.0 * p) as usize;
    let (lo, hi) = ((0.75 * p) as usize, (1.25 * p) as usize + 2);
    let mut out = Vec::new();
    let mut at = 0;
    while at + w + hi < x.len() {
        let a = &x[at..at + w];
        let aa: f32 = a.iter().map(|v| v * v).sum();
        let like = |lag: usize| -> f32 {
            let b = &x[at + lag..at + lag + w];
            let ab: f32 = a.iter().zip(b).map(|(u, v)| u * v).sum();
            let bb: f32 = b.iter().map(|v| v * v).sum();
            ab / (aa * bb).sqrt().max(1e-20)
        };
        let c: Vec<f32> = (lo - 1..=hi).map(like).collect();
        let best = (1..c.len() - 1)
            .max_by(|i, j| c[*i].total_cmp(&c[*j]))
            .unwrap();
        let (l, m, r) = (c[best - 1], c[best], c[best + 1]);
        let bend = l - 2.0 * m + r;
        let between = if bend < -1e-6 {
            (0.5 * (l - r) / bend).clamp(-0.5, 0.5)
        } else {
            0.0
        };
        let lag = (lo - 1 + best) as f32 + between;
        out.push((1200.0 * (p / lag).log2(), amp_db((aa / w as f32).sqrt()), m));
        at += (0.0025 * R) as usize;
    }
    out
}

/// Of the time `x` sounds (its windows within 10 dB of its loudest)
/// with a pitch (periodic), the share within `cents` of `near` (all of
/// it, if none has a pitch), and the share with a pitch.
fn in_tune(x: &[f32], near: f32, cents: f32) -> (f32, f32) {
    let all = periods(x, near);
    let top = all.iter().fold(f32::MIN, |m, (_, l, _)| m.max(*l));
    let loud: Vec<_> = all.iter().filter(|(_, l, _)| *l > top - 10.0).collect();
    let pitched: Vec<f32> = loud
        .iter()
        .filter(|(_, _, m)| *m > 0.9)
        .map(|(c, _, _)| *c)
        .collect();
    let off = pitched.iter().filter(|c| c.abs() >= cents).count();
    (
        1.0 - off as f32 / pitched.len().max(1) as f32,
        pitched.len() as f32 / loud.len().max(1) as f32,
    )
}

/// The energy of `x` within 15 Hz of `f` (a tremolo's turns split each
/// harmonic into sidebands a stroke's rate either side).
fn around(x: &[f32], f: f32) -> f32 {
    (-15..=15).map(|d| tone(x, R, f + d as f32).powi(2)).sum()
}

/// Harmonics 2, 3 and 4 of `x` against its fundamental `f0` (dB), each as
/// heard: under 4 kHz, and no lower than -30 dB (under that, the bow's
/// hiss, not a tone).
fn balance(x: &[f32], f0: f32) -> [Option<f32>; 3] {
    let first = around(x, f0).max(1e-30);
    [2.0, 3.0, 4.0].map(|k| {
        (f0 * k < 4_000.0).then(|| (10.0 * (around(x, f0 * k) / first).log10()).max(-30.0))
    })
}

/// A tremolo sounds as a long bow does, its strokes aside: on a violin, a
/// viola and a cello, soft and hard, at every note, its harmonics 2 to 4
/// stand over its fundamental within 3 dB of where a long bow's do on
/// three notes in four, and its octave stands over its fundamental on
/// hardly more notes than a long bow's does (a string restarted too
/// lightly, or too far from the bridge, takes up its octave).
#[test]
fn a_tremolo_has_the_long_bows_tone() {
    for (name, patch) in FAMILY.into_iter().take(3) {
        let (low, high) = patch.range();
        let (mut near, mut notes, mut octave, mut octave_long) = (0, 0, 0, 0);
        for at in (low as i32..=high as i32 - 6).map(|n| n as f32) {
            for vel in [0.25, 1.0] {
                let (_, long) = note(still(patch), Bowing::Long, at, vel, 1.4, 1.4);
                let (_, shaken) = note(still(patch), Bowing::Tremolo, at, vel, 1.4, 1.4);
                let (a, b) = (
                    balance(span(&long, 0.3, 1.3), hz(at)),
                    balance(span(&shaken, 0.3, 1.3), hz(at)),
                );
                let over = (a.iter().zip(&b))
                    .filter_map(|(a, b)| Some(b.as_ref()? - a.as_ref()?))
                    .fold(0.0f32, f32::max);
                near += usize::from(over <= 3.0);
                notes += 1;
                octave += usize::from(b[0].is_some_and(|d| d > 0.0));
                octave_long += usize::from(a[0].is_some_and(|d| d > 0.0));
            }
        }
        assert!(
            4 * near >= 3 * notes,
            "{name}: the long bow's tone on {near} of {notes}"
        );
        assert!(
            octave <= octave_long + 6,
            "{name}: the octave over the note on {octave} (a long bow's: {octave_long})"
        );
    }
}

#[test]
fn the_bridge_is_pulled_in_a_sawtooth_brighter_for_a_harder_bow() {
    for (name, patch) in FAMILY {
        let (low, _) = patch.range();
        for at in [low, low + 9.0, low + 19.0] {
            let (bridge, _) = note(still(patch), Bowing::Long, at, 0.6, 1.5, 1.5);
            let x = span(&bridge, 0.5, 1.25);
            let f = loudest(x, R, hz(at) * 0.95, hz(at) * 1.05);
            // Harmonics 2 to 10 fall as 1/k (Helmholtz motion): 6 dB an
            // octave, within 3 dB on the whole.
            let off = (2..=10).map(|k| from_saw(x, f, k).abs()).sum::<f32>() / 9.0;
            assert!(off < 3.0, "{name} {at}: {off} dB from a sawtooth");
        }
        // The same bow speed pressed lightly and hard: the harmonics
        // past the string's own rounding come up.
        let top = |press: f32| {
            let pressed = BowedPatch {
                press,
                ..still(patch)
            };
            let at = hz(low + 7.0);
            let (bridge, _) = note(pressed, Bowing::Long, low + 7.0, 0.5, 1.5, 1.5);
            let x = span(&bridge, 0.5, 1.25);
            let f = loudest(x, R, at * 0.95, at * 1.05);
            let power = |from: usize, to: usize| -> f32 {
                (from..to).map(|k| tone(x, R, f * k as f32).powi(2)).sum()
            };
            amp_db((power(16, 40) / power(1, 5)).sqrt())
        };
        let (light, hard) = (top(0.55), top(0.8));
        assert!(
            hard > light + 1.5,
            "{name}: {light} dB lightly, {hard} dB hard"
        );
    }
}

#[test]
fn a_louder_note_is_a_louder_one() {
    for (name, patch) in FAMILY {
        let at = patch.range().0 + 12.0;
        let level = |vel: f32| {
            let (_, air) = note(still(patch), Bowing::Long, at, vel, 1.5, 1.5);
            amp_db(rms(span(&air, 0.5, 1.25)))
        };
        let levels = [0.1, 0.4, 0.7, 1.0].map(level);
        for pair in levels.windows(2) {
            assert!(pair[1] > pair[0] + 2.0, "{name}: {levels:?}");
        }
    }
}

/// The pitch of `x` over time: in windows of 40 ms, cents from `near`.
fn pitches(x: &[f32], near: f32) -> Vec<f32> {
    // (Windowed, so a whole number of periods need not fit; six periods
    // at the least.)
    let window = crate::measure::hann((0.04 * R).max(6.0 * R / near) as usize);
    x.chunks_exact(window.len())
        .map(|w| {
            let shaped: Vec<f32> = w.iter().zip(&window).map(|(v, h)| v * h).collect();
            cents(&shaped, near)
        })
        .collect()
}

#[test]
fn the_finger_rocks_a_held_stopped_note_a_fifth_of_a_semitone_each_way() {
    for (name, patch) in FAMILY {
        let at = patch.range().0 + 14.0;
        let (bridge, _) = note(patch, Bowing::Long, at, 0.6, 2.0, 2.0);
        // Not at once: the note is found first.
        let first = pitches(span(&bridge, 0.1, 0.18), hz(at));
        let wide = |p: &[f32]| {
            p.iter().fold(f32::MIN, |a, b| a.max(*b)) - p.iter().fold(f32::MAX, |a, b| a.min(*b))
        };
        assert!(wide(&first) < 20.0, "{name}: {first:?}");
        // Then 20 cents either side, five to six times a second.
        let later = pitches(span(&bridge, 1.0, 2.0), hz(at));
        let width = wide(&later);
        assert!((28.0..52.0).contains(&width), "{name}: {width} cents wide");
        // Either side of the note, not a drift away from it: over it and
        // under it by 10 cents and more, crossing it ten to fourteen
        // times a second (five to seven turns of the finger).
        let (over, under) = (
            later.iter().fold(f32::MIN, |a, b| a.max(*b)),
            later.iter().fold(f32::MAX, |a, b| a.min(*b)),
        );
        assert!(over > 10.0 && under < -10.0, "{name}: {under} to {over}");
        let middle = 0.5 * (over + under);
        let turns = later
            .windows(2)
            .filter(|p| (p[0] > middle) != (p[1] > middle))
            .count();
        assert!((10..=14).contains(&turns), "{name}: {turns} crossings");
        // An open string has no finger on it.
        let (open, _) = note(patch, Bowing::Long, patch.range().0, 0.6, 2.0, 2.0);
        let open: Vec<f32> = span(&open, 1.0, 2.0)
            .as_chunks::<11_025>()
            .0
            .iter()
            .map(|w| cents(w, hz(patch.range().0)))
            .collect();
        assert!(wide(&open) < 20.0, "{name}: {open:?}");
    }
    // A fiddler's finger is still, and comes up into the note.
    let (bridge, _) = note(BowedPatch::FIDDLE, Bowing::Long, 76.0, 0.6, 1.0, 1.0);
    let start = cents(span(&bridge, 0.0, 0.03), hz(76.0));
    assert!(
        (-90.0..-10.0).contains(&start),
        "the fiddle starts {start} cents off"
    );
    let held = pitches(span(&bridge, 0.5, 1.0), hz(76.0));
    assert!(held.iter().all(|c| c.abs() < 12.0), "{held:?}");
}

/// How fast the finger rocks is the player's to ask ([`Bowed::rock`]): on
/// every size a note asked for half the speed crosses its pitch about half
/// as often as the player's own vibrato does, as wide as ever; on the
/// violin one asked for half as fast again crosses it a quarter more often
/// and more. A speed of 1 is the note as it always was, as is one that is
/// no number, sample for sample.
#[test]
fn the_finger_rocks_as_fast_as_it_is_asked() {
    let n = (2.0 * R) as usize;
    for (name, patch) in FAMILY {
        let at = hz(patch.range().0 + 14.0);
        let held = |speed: Option<f32>| {
            let mut strings = Bowed::new(R, patch, 7);
            if let Some(speed) = speed {
                strings.rock(speed);
            }
            strings.play(Bowing::Long, at, 0.6, n as u64, None);
            take(n, || strings.strings())
        };
        // How often it crosses the middle of its swing in its second
        // second, and how wide the swing is (cents).
        let rocks = |x: &[f32]| {
            let later = pitches(span(x, 1.0, 2.0), at);
            let over = later.iter().fold(f32::MIN, |a, b| a.max(*b));
            let under = later.iter().fold(f32::MAX, |a, b| a.min(*b));
            let middle = 0.5 * (over + under);
            let crossed = |p: &[f32]| (p[0] > middle) != (p[1] > middle);
            (later.windows(2).filter(|p| crossed(p)).count() as f32, over - under)
        };
        let plain = held(None);
        assert_eq!(held(Some(1.0)), plain, "{name}: a speed of 1");
        assert_eq!(held(Some(f32::NAN)), plain, "{name}: a speed of no number");
        let ((own, wide), (slow, as_wide)) = (rocks(&plain), rocks(&held(Some(0.5))));
        assert!(
            slow > 0.35 * own && slow < 0.7 * own,
            "{name}: {slow} crossings at half speed, {own} at its own"
        );
        assert!(
            as_wide > 0.7 * wide && as_wide < 1.4 * wide,
            "{name}: {as_wide} cents wide at half speed, {wide} at its own"
        );
        if name == "violin" {
            let (fast, _) = rocks(&held(Some(1.5)));
            assert!(fast > 1.25 * own, "{name}: {fast} crossings at 1.5, {own} at 1");
        }
    }
}

/// Louder is brighter: a stroke of velocity 1 is drawn faster, pressed
/// harder and nearer the bridge than one of a quarter, and the middle of
/// its power, as the body gives it to the air, lies a sixth and more
/// higher (and not twice as high), on a stopped note of each size.
#[test]
fn a_louder_stroke_is_a_brighter_one() {
    for ((name, patch), at) in FAMILY.into_iter().zip([66.0, 66.0, 54.0, 45.0]) {
        let bright = |vel: f32| {
            let (_, air) = note(patch, Bowing::Long, at, vel, 1.5, 1.5);
            spectrum(span(&air, 0.5, 1.25), R, 1500.0).0
        };
        let (soft, loud) = (bright(0.25), bright(1.0));
        assert!(
            loud > 1.15 * soft && loud < 2.0 * soft,
            "{name} {at}: {soft} Hz at a quarter, {loud} Hz at the hardest"
        );
    }
}

/// The strings are stiff: plucked, a note's tenth partial runs sharper of
/// ten times the note, against its second, by some cents more than on a
/// string with no stiffness (whose loop's losses hold its low partials
/// back a little more than its high ones too).
#[test]
fn a_plucked_string_has_its_partials_stretched() {
    let stretch = |stiff: f32| {
        let patch = BowedPatch {
            stiff,
            ..still(BowedPatch::VIOLIN)
        };
        let (bridge, _) = note(patch, Bowing::Pizzicato, 71.0, 0.8, 1.0, 0.5);
        let x = span(&bridge, 0.02, 0.4);
        let f = loudest(x, R, hz(71.0) * 0.97, hz(71.0) * 1.03);
        let off = |k: f32| {
            let at = loudest(x, R, k * f * 0.99, k * f * 1.01);
            1200.0 * (at / (k * f)).log2()
        };
        off(10.0) - off(2.0)
    };
    let (stiff, limp) = (stretch(BowedPatch::VIOLIN.stiff), stretch(0.0));
    assert!(
        stiff > limp + 2.0,
        "the tenth partial {stiff} cents over the second, {limp} with no stiffness"
    );
}

/// What the acoustic instruments promise with the README: nothing
/// allocates while they play and run (a note played on each now and
/// then, every way of playing it, a choke). (The count is global and
/// one other test bumps it on purpose once: of two runs, one is clean
/// only if none of these allocates.)
#[test]
fn the_acoustic_instruments_allocate_nothing_while_they_play() {
    let r = RATE;
    let mut strings = Bowed::new(r, BowedPatch::CELLO, 1);
    let mut organ = Organ::new(r, Registration::ORGAN);
    let mut reed = Wind::new(r, WindPatch::OBOE, 2);
    let mut flute = Wind::new(r, WindPatch::FLUTE, 3);
    let mut horn = Brass::new(r, BrassPatch::HORN, 4);
    let mut choir = Singers::new(r, Choir::PADS, 5);
    let mut sum = 0.0f32;
    let mut runs = Vec::new();
    for _ in 0..2 {
        let before = assert_no_alloc::violation_count();
        assert_no_alloc::assert_no_alloc(|| {
            for i in 0..12_000u32 {
                if i % 3000 == 0 {
                    let step = (i / 3000) as f32;
                    strings.play(Bowing::Long, hz(48.0 + step), 0.7, 2500, None);
                    strings.play(Bowing::Pizzicato, hz(55.0), 0.5, 900, None);
                    organ.play(Press::Tremulant, hz(60.0 + step), 2500);
                    organ.play(Press::Note, hz(64.0), 2500);
                    reed.play(Blowing::Sung, hz(69.0 + step), 0.6, 2500);
                    flute.play(Blowing::Long, hz(76.0), 0.6, 2500);
                    horn.play(Breath::Long, hz(58.0 + step), 0.9, 2500);
                    choir.play(Sing::Note, hz(57.0 + step), 0.6, 2500);
                    choir.play(Sing::Legato, hz(64.0), 0.6, 2500);
                }
                if i == 10_000 {
                    strings.choke();
                    organ.choke();
                    horn.choke();
                    choir.choke();
                }
                sum += strings.run() + organ.run() + reed.run() + flute.run();
                sum += horn.run() + choir.run();
            }
        });
        runs.push(assert_no_alloc::violation_count() - before);
    }
    assert!(runs.contains(&0), "an instrument allocated: {runs:?}");
    assert!(sum.is_finite());
}

#[test]
fn pizzicato_is_the_string_let_go_and_decays() {
    for (name, patch) in FAMILY {
        let (low, high) = patch.range();
        for at in [low, low + 12.0, high - 14.0] {
            let (bridge, air) = note(patch, Bowing::Pizzicato, at, 0.8, 3.0, 3.0);
            assert_finite(&air);
            // No bow holds it up: it falls from the start, to nothing.
            let levels: Vec<f32> = (0..6)
                .map(|i| amp_db(rms(span(&air, 0.5 * i as f32, 0.5 * (i + 1) as f32))))
                .collect();
            assert!(levels[0] > -50.0, "{name} {at}: {levels:?}");
            assert!(
                levels[1] < levels[0] - 5.0 && levels[5] < levels[0] - 25.0,
                "{name} {at}: {levels:?}"
            );
            // The string alone is in tune to a few cents.
            let off = cents(span(&bridge, 0.02, 0.3), hz(at));
            assert!(off.abs() < 5.0, "{name} {at}: {off} cents");
        }
        // A lower string rings longer.
        let ring = |at: f32| {
            let (_, air) = note(patch, Bowing::Pizzicato, at, 0.8, 3.0, 3.0);
            let top = peak(&air);
            air.iter().rposition(|v| v.abs() > 0.03 * top).unwrap_or(0)
        };
        assert!(ring(low + 2.0) > ring(low + 26.0), "{name}");
        // The finger lifted, it stops.
        let (_, air) = note(patch, Bowing::Pizzicato, low + 5.0, 0.8, 0.2, 0.6);
        assert!(
            rms(span(&air, 0.45, 0.6)) < 0.03 * rms(span(&air, 0.0, 0.2)),
            "{name}"
        );
    }
}

#[test]
fn a_short_stroke_stops_however_long_the_note() {
    for (name, patch) in FAMILY {
        let at = patch.range().0 + 14.0;
        let (_, long) = note(patch, Bowing::Long, at, 0.7, 1.5, 1.5);
        let (_, short) = note(patch, Bowing::Staccato, at, 0.7, 1.5, 1.5);
        // It bites as hard as a long bow starts.
        let (a, b) = (peak(span(&short, 0.0, 0.2)), peak(span(&long, 0.0, 0.2)));
        assert!(a > 0.5 * b, "{name}: {a} against {b}");
        // And is over while the long bow is still drawn.
        let (a, b) = (rms(span(&short, 0.6, 1.4)), rms(span(&long, 0.6, 1.4)));
        assert!(a < 0.05 * b, "{name}: {a} against {b}");
    }
}

#[test]
fn a_tremolo_is_the_bow_back_and_forth_for_as_long_as_the_note() {
    for (name, patch) in FAMILY {
        let at = patch.range().0 + 14.0;
        let (_, air) = note(still(patch), Bowing::Tremolo, at, 0.7, 2.0, 2.0);
        // The level over 40 ms, every 5 ms: it comes round with each
        // stroke of the bow, 11 to 15 times a second.
        let levels: Vec<f32> = span(&air, 0.5, 1.72)
            .windows(1764)
            .step_by(220)
            .map(rms)
            .collect();
        let mean = levels.iter().sum::<f32>() / levels.len() as f32;
        let like = |lag: usize| -> f32 {
            let pairs = levels.iter().zip(levels.iter().skip(lag));
            pairs.map(|(a, b)| (a - mean) * (b - mean)).sum()
        };
        let lag = (8..=24)
            .max_by(|a, b| like(*a).total_cmp(&like(*b)))
            .unwrap();
        assert!(
            (13..=18).contains(&lag),
            "{name}: a stroke every {} ms",
            lag * 5
        );
        assert!(like(lag) > 0.3 * like(0), "{name}: no strokes in it");
        // Still sounding at the note's end, as loud.
        let (early, late) = (rms(span(&air, 0.3, 0.9)), rms(span(&air, 1.3, 1.9)));
        assert_near(late, early, 1.5);
    }
}

/// How much of `x` is above `freq`.
fn share_above(x: &[f32], freq: f32) -> f32 {
    let mut hp = Biquad::highpass(R, freq, 0.7);
    rms(&x.iter().map(|v| hp.run(*v)).collect::<Vec<_>>()) / rms(x)
}

#[test]
fn the_bow_by_the_bridge_is_brighter_and_over_the_fingerboard_duller() {
    for (name, patch) in FAMILY {
        let at = patch.range().0 + 5.0;
        let bright = |bowing: Bowing| {
            let (bridge, _) = note(still(patch), bowing, at, 0.5, 1.5, 1.5);
            share_above(span(&bridge, 0.5, 1.4), 20.0 * hz(at))
        };
        let (pont, long, tasto) = (
            bright(Bowing::Ponticello),
            bright(Bowing::Long),
            bright(Bowing::Tasto),
        );
        assert!(
            pont > 1.2 * long,
            "{name}: {pont} by the bridge, {long} drawn"
        );
        assert!(
            tasto < 0.85 * long,
            "{name}: {tasto} over the fingerboard, {long} drawn"
        );
    }
}

#[test]
fn a_slide_moves_the_finger_under_the_same_bow() {
    for (name, patch) in FAMILY {
        let at = patch.range().0 + 9.0;
        for by in [2i8, -2, 7, 12, -12] {
            let mut strings = Bowed::new(R, still(patch), 3);
            strings.play(Bowing::Long, hz(at), 0.6, (2.0 * R) as u64, None);
            let before = take((0.6 * R) as usize, || strings.strings());
            strings.play(Bowing::Slide(by), hz(at), 0.6, (0.3 * R) as u64, None);
            let moving = take((0.3 * R) as usize, || strings.strings());
            let after = take((0.6 * R) as usize, || strings.strings());
            assert!(cents(&before[8000..], hz(at)).abs() < 15.0, "{name}");
            // It ends that many semitones away, but never under the
            // open string (the finger has nowhere to go).
            let open = patch.string_under(hz(at));
            let to = (hz(at) * 2f32.powf(f32::from(by) / 12.0)).max(open);
            let off = cents(&after[8000..], to);
            assert!(off.abs() < 15.0, "{name} by {by}: {off} cents from there");
            // The bow never left: no gap, no second attack.
            let level = rms(&before[13_000..]);
            for w in moving
                .as_chunks::<882>()
                .0
                .iter()
                .chain(after.as_chunks::<882>().0)
            {
                assert!(
                    rms(w) > 0.4 * level && rms(w) < 2.5 * level,
                    "{name} by {by}"
                );
            }
        }
        // With nobody on the note, it is bowed and then moved.
        let mut strings = Bowed::new(R, still(patch), 3);
        strings.play(Bowing::Slide(2), hz(at), 0.6, (0.3 * R) as u64, None);
        let x = take((0.8 * R) as usize, || strings.strings());
        assert!(
            cents(span(&x, 0.45, 0.8), hz(at + 2.0)).abs() < 15.0,
            "{name}"
        );
    }
}

#[test]
fn as_many_notes_as_players_sound_at_once_and_a_choke_stops_them() {
    let mut strings = Bowed::new(R, still(BowedPatch::CELLO), 5);
    // Eight pitches of which none is a harmonic of another, so each is
    // heard for itself: with a note left out, its pitch is not there.
    let chord = [36.0, 41.4, 46.3, 50.7, 53.2, 57.8, 61.4, 64.6];
    for at in chord {
        strings.play(Bowing::Long, hz(at), 0.6, (3.0 * R) as u64, None);
    }
    let x = take((1.5 * R) as usize, || strings.strings());
    for at in chord {
        let mut without = Bowed::new(R, still(BowedPatch::CELLO), 5);
        for other in chord.into_iter().filter(|o| *o != at) {
            without.play(Bowing::Long, hz(other), 0.6, (3.0 * R) as u64, None);
        }
        let y = take((1.5 * R) as usize, || without.strings());
        let f = loudest(span(&x, 0.5, 1.5), R, hz(at) * 0.99, hz(at) * 1.01);
        let (here, gone) = (
            tone(span(&x, 0.5, 1.5), R, f),
            tone(span(&y, 0.5, 1.5), R, f),
        );
        assert!(
            here > 0.05 && here > 4.0 * gone,
            "{at}: {here} with it, {gone} without"
        );
    }
    // The same note again is the same player's: nothing doubles.
    let level = rms(span(&x, 0.5, 1.5));
    strings.play(Bowing::Long, hz(46.3), 0.6, (3.0 * R) as u64, None);
    let again = take((1.0 * R) as usize, || strings.strings());
    assert_near(rms(&again[22_050..]), level, 1.3);
    strings.choke();
    let tail = take((0.5 * R) as usize, || strings.run());
    assert!(rms(&tail[13_000..]) < 1e-3, "{}", rms(&tail[13_000..]));
}

#[test]
fn it_is_the_same_for_a_seed_at_any_rate_and_whatever_it_is_asked() {
    let play = |seed: u32| {
        let mut strings = Bowed::new(R, BowedPatch::VIOLA, seed);
        strings.play(Bowing::Tremolo, 220.0, 0.7, 20_000, None);
        take(20_000, || strings.run())
    };
    assert_eq!(play(4), play(4));
    assert_ne!(play(4), play(9));
    for rate in RATES {
        let mut strings = Bowed::new(rate, still(BowedPatch::VIOLIN), 1);
        strings.play(Bowing::Long, 440.0, 0.6, (rate * 1.0) as u64, None);
        let x = take(rate as usize, || strings.strings());
        let off = 1200.0 * (loudest(&x[x.len() / 2..], rate, 400.0, 480.0) / 440.0).log2();
        assert!(off.abs() < 15.0, "{off} cents at {rate}");
    }
    let mut rand = Rand::new(9);
    // (A rate that is no number once sized a buffer past what there is.)
    let rates = [
        0.0,
        -1.0,
        f32::NAN,
        f32::INFINITY,
        f32::NEG_INFINITY,
        1e30,
        44_100.0,
    ];
    for rate in rates {
        let mut strings = Bowed::new(rate, BowedPatch::BASS, 2);
        for _ in 0..40 {
            let bowing = match rand.below(7) {
                0 => Bowing::Long,
                1 => Bowing::Staccato,
                2 => Bowing::Tremolo,
                3 => Bowing::Pizzicato,
                4 => Bowing::Ponticello,
                5 => Bowing::Tasto,
                _ => Bowing::Slide(rand.in_(-128.0, 127.0) as i8),
            };
            strings.play(
                bowing,
                rand.wild(20.0, 5000.0),
                rand.wild(0.0, 1.0),
                rand.below(9000) as u64,
                None,
            );
            let x = take(700, || strings.run());
            assert_finite(&x);
            assert!(peak(&x) < 8.0, "{}", peak(&x));
        }
    }
}

#[test]
fn a_tremolo_written_stroke_by_stroke_keeps_the_songs_time() {
    // Sixteenth notes at 150 and at 215 BPM, each a stroke of a tremolo
    // lasting to the next: the level comes round with the strokes as
    // they are written, not at the arm's own 13 a second, and the bow
    // never leaves the string.
    for (name, patch) in FAMILY {
        for bpm in [150.0, 215.0] {
            let step = (60.0 / bpm / 4.0 * R) as usize;
            // (Two octaves up the instrument, where a stroke that short
            // has the periods to speak in.)
            let at = hz(patch.range().0 + 24.0);
            let mut strings = Bowed::new(R, still(patch), 3);
            let mut air = Vec::new();
            for _ in 0..(2.0 * R) as usize / step {
                strings.play(Bowing::Tremolo, at, 0.7, step as u64, None);
                air.extend(take(step, || strings.run()));
            }
            let levels: Vec<f32> = span(&air, 0.5, 1.9)
                .windows(1323)
                .step_by(147)
                .map(rms)
                .collect();
            let mean = levels.iter().sum::<f32>() / levels.len() as f32;
            let like = |lag: usize| -> f32 {
                let pairs = levels.iter().zip(levels.iter().skip(lag));
                pairs.map(|(a, b)| (a - mean) * (b - mean)).sum()
            };
            // (Lags in thirds of 10 ms, round the written one: a down
            // and an up stroke are not quite alike, so every second
            // stroke is alike too.)
            let written = step as f32 / 147.0;
            let near = (0.6 * written) as usize..=(1.4 * written) as usize;
            let lag = near.max_by(|a, b| like(*a).total_cmp(&like(*b))).unwrap();
            assert!(
                (lag as f32 - written).abs() < (0.15 * written).max(2.0) && like(lag) > 0.0,
                "{name} at {bpm}: a stroke every {} ms, written every {} ms",
                lag as f32 * 10.0 / 3.0,
                written * 10.0 / 3.0
            );
            let least = levels.iter().fold(f32::MAX, |a, b| a.min(*b));
            assert!(
                least > 0.15 * mean,
                "{name} at {bpm}: a gap ({least} of {mean})"
            );
        }
    }
}

#[test]
fn a_note_under_its_strings_is_not_played_and_a_body_left_alone_is_still() {
    // A violin has no string for 40 Hz: nothing, not another pitch.
    let mut violin = Bowed::new(R, BowedPatch::VIOLIN, 1);
    violin.play(Bowing::Long, 40.0, 0.8, 20_000, None);
    violin.play(Bowing::Pizzicato, 40.0, 0.8, 20_000, None);
    assert!(take(20_000, || violin.run()).iter().all(|v| *v == 0.0));
    // A note, then nothing: a second after the last string has rung out
    // the body gives exactly nothing (its filters are at rest, not
    // turning over numbers too small to hear), and the next note is as
    // loud as the first was.
    let first = {
        violin.play(Bowing::Long, 440.0, 0.7, 30_000, None);
        rms(&take(30_000, || violin.run())[15_000..])
    };
    violin.choke();
    let tail = take((4.0 * R) as usize, || violin.run());
    assert!(tail[(3.5 * R) as usize..].iter().all(|v| *v == 0.0));
    violin.play(Bowing::Long, 440.0, 0.7, 30_000, None);
    let again = rms(&take(30_000, || violin.run())[15_000..]);
    assert_near(again, first, 1.2);
}

/// A long note slurred to the one before (it starts as that ends) is
/// the bow going on and the finger moving: the sound never drops out
/// between the two (no ten milliseconds of the change, nor three
/// periods of the lower note, 3 dB under the softer of them), nor bursts (what is over 4 kHz no more than 3 dB
/// over the brighter), on every size, a step up and a step down. A
/// short stroke after a long note still bites: it is as loud at once
/// as a short stroke started alone.
#[test]
fn a_note_slurred_to_the_last_goes_on_without_a_gap_or_a_bite() {
    let over = |x: &[f32], f: f32| {
        let mut hp = Biquad::highpass(R, f, 0.7);
        x.iter().map(|v| hp.run(*v)).collect::<Vec<f32>>()
    };
    for (name, patch) in FAMILY {
        let a = patch.range().0 + 14.0;
        for (b, vel) in [(a + 2.0, 0.6), (a - 2.0, 0.6), (a + 1.0, 0.4)] {
            let mut strings = Bowed::new(R, still(patch), 7);
            strings.play(Bowing::Long, hz(a), vel, (0.6 * R) as u64, None);
            let mut x = take((0.6 * R) as usize, || strings.run());
            strings.play(Bowing::Long, hz(b), vel, (0.8 * R) as u64, None);
            x.extend(take((0.8 * R) as usize, || strings.run()));
            // (Each window 10 ms, or three periods of the lower note.)
            let long = (0.01 * R).max(3.0 * R / hz(a.min(b))) as usize;
            let windows = |x: &[f32]| x.chunks(long).map(rms).collect::<Vec<f32>>();
            let (first, second) = (rms(span(&x, 0.3, 0.58)), rms(span(&x, 1.0, 1.3)));
            let change = windows(span(&x, 0.58, 0.8));
            let least = change.iter().fold(f32::MAX, |m, v| m.min(*v));
            let dip = amp_db(least / first.min(second));
            assert!(dip > -3.0, "{name} {a} to {b}: {dip:.1} dB");
            let high = over(&x, 4000.0);
            let steady = rms(span(&high, 0.3, 0.58)).max(rms(span(&high, 1.0, 1.3)));
            let burst = windows(span(&high, 0.6, 0.75));
            let most = burst.iter().fold(0.0f32, |m, v| m.max(*v));
            let burst = amp_db(most / steady);
            assert!(burst < 3.0, "{name} {a} to {b}: {burst:.1} dB over 4 kHz");
        }
        let at = patch.range().0 + 14.0;
        let mut strings = Bowed::new(R, patch, 7);
        strings.play(Bowing::Long, hz(at), 0.7, (0.5 * R) as u64, None);
        let _ = take((0.5 * R) as usize, || strings.run());
        strings.play(Bowing::Staccato, hz(at + 2.0), 0.7, (0.5 * R) as u64, None);
        let after = take((0.2 * R) as usize, || strings.run());
        let (_, alone) = note(patch, Bowing::Staccato, at + 2.0, 0.7, 0.5, 0.2);
        let (bite, own) = (peak(span(&after, 0.0, 0.06)), peak(span(&alone, 0.0, 0.06)));
        assert!(
            bite > 0.5 * own,
            "{name}: {bite} after a long note, {own} alone"
        );
    }
}

/// A note slurred on from one still held ([`Bowed::slur`]) is that note's
/// bow going on, however far the next note is and whichever string it is
/// on: on every size, more than an octave up and down onto the string
/// below, it lands in tune, never drops out through the change (no
/// window of it 6 dB under the softer of the two notes) and does not
/// burst (over 4 kHz, no more than 4 dB over the brighter). With no note
/// held it is a long note begun afresh, sample for sample.
#[test]
fn a_slur_takes_a_held_note_over_by_any_step_onto_any_string() {
    let over = |x: &[f32], f: f32| {
        let mut hp = Biquad::highpass(R, f, 0.7);
        x.iter().map(|v| hp.run(*v)).collect::<Vec<f32>>()
    };
    for (name, patch) in FAMILY {
        // (On the second string: an octave and a third over it is two
        // strings up, a fifth under it the open string below.)
        let a = patch.range().0 + 9.0;
        for b in [a + 16.0, a - 9.0] {
            let mut strings = Bowed::new(R, still(patch), 7);
            // (Held far longer than it is left to sound: the slur ends it.)
            strings.play(Bowing::Long, hz(a), 0.6, (5.0 * R) as u64, None);
            let mut x = take((0.6 * R) as usize, || strings.run());
            strings.slur(hz(b), 0.6, ((0.8 * R) as u64, 0), None);
            x.extend(take((0.8 * R) as usize, || strings.run()));
            let off = cents(span(&x, 1.0, 1.35), hz(b));
            assert!(off.abs() < 15.0, "{name} {a} to {b}: {off:.0} cents off");
            // (The first note is gone: the bow is on one string.)
            let left = tone(span(&x, 1.0, 1.35), R, hz(a)) / tone(span(&x, 1.0, 1.35), R, hz(b));
            assert!(left < 0.2, "{name} {a} to {b}: the first note still at {left:.2}");
            let long = (0.01 * R).max(3.0 * R / hz(a.min(b))) as usize;
            let windows = |x: &[f32]| x.chunks(long).map(rms).collect::<Vec<f32>>();
            let (first, second) = (rms(span(&x, 0.3, 0.58)), rms(span(&x, 1.0, 1.3)));
            let change = windows(span(&x, 0.58, 0.8));
            let least = change.iter().fold(f32::MAX, |m, v| m.min(*v));
            let dip = amp_db(least / first.min(second));
            assert!(dip > -6.0, "{name} {a} to {b}: {dip:.1} dB");
            let high = over(&x, 4000.0);
            let steady = rms(span(&high, 0.3, 0.58)).max(rms(span(&high, 1.0, 1.3)));
            let burst = windows(span(&high, 0.6, 0.75));
            let most = burst.iter().fold(0.0f32, |m, v| m.max(*v));
            let burst = amp_db(most / steady);
            assert!(burst < 4.0, "{name} {a} to {b}: {burst:.1} dB over 4 kHz");
        }
        let n = (0.3 * R) as usize;
        let mut slurred = Bowed::new(R, patch, 7);
        slurred.slur(hz(a), 0.6, ((0.2 * R) as u64, 0), None);
        let mut fresh = Bowed::new(R, patch, 7);
        fresh.play(Bowing::Long, hz(a), 0.6, (0.2 * R) as u64, None);
        assert_eq!(take(n, || slurred.run()), take(n, || fresh.run()), "{name}");
    }
}

/// How a drawn stroke starts is the player's ([`Bowed::onset`]): on every
/// size, the gentler it is asked to start the later the string is at half
/// its level (laid on, a quarter: later than a half, later than a plain
/// stroke; bitten, twice: no later than plain). A plain onset is the stroke
/// as it always was, as is one that is no number, sample for sample; and a
/// slurred note, which has no start of its own, is the same whatever onset
/// is asked.
#[test]
fn a_stroke_starts_as_gently_or_as_hard_as_it_is_asked() {
    let n = (1.0 * R) as usize;
    for (name, patch) in FAMILY {
        let at = hz(patch.range().0 + 14.0);
        let stroke = |onset: Option<f32>| {
            let mut strings = Bowed::new(R, still(patch), 7);
            if let Some(onset) = onset {
                strings.onset(onset);
            }
            strings.play(Bowing::Long, at, 0.7, n as u64, None);
            take(n, || strings.strings())
        };
        // The seconds before a 5 ms window of it is at half its level.
        let speaks = |x: &[f32]| {
            let steady = rms(span(x, 0.5, 0.9));
            let window = (0.005 * R) as usize;
            let first = x.chunks(window).position(|w| rms(w) > 0.5 * steady);
            first.unwrap_or(usize::MAX / window) as f32 * 0.005
        };
        let plain = stroke(None);
        assert_eq!(stroke(Some(1.0)), plain, "{name}: an onset of 1");
        assert_eq!(stroke(Some(f32::NAN)), plain, "{name}: an onset of no number");
        let [laid, soft, hard] = [0.25, 0.5, 2.0].map(|o| speaks(&stroke(Some(o))));
        let own = speaks(&plain);
        assert!(
            laid > soft && soft > own && own >= hard,
            "{name}: at half level after {laid} (0.25), {soft} (0.5), {own} (1), {hard} (2) s"
        );
        assert!(laid > 2.0 * own, "{name}: laid on {laid} s, plain {own} s");
        let slurred = |onset: f32| {
            let mut strings = Bowed::new(R, still(patch), 7);
            strings.play(Bowing::Long, at, 0.7, n as u64, None);
            let mut x = take(n / 2, || strings.strings());
            strings.onset(onset);
            strings.slur(at * 1.5, 0.7, (n as u64, 0), None);
            x.extend(take(n / 2, || strings.strings()));
            x
        };
        assert_eq!(slurred(4.0), slurred(1.0), "{name}: a slur's onset");
    }
}

/// The open strings nobody plays ring with what is played, where a patch
/// says so: on every size, half a second after a note an octave over the
/// third string is let go (played on the top string, so the third is free),
/// that string's partial is still there, four times and more what a patch
/// with no sympathy leaves; after the note a semitone higher, which shares
/// no partial with it, a quarter of that at the most. Alone
/// ([`BowedSympathy`]), a string pulled at its own pitch never rings past
/// the patch's share of what pulls it, rings on when the pull stops, dying
/// away, and hardly answers a pull a tritone off; with nothing pulling it,
/// it gives nothing.
#[test]
fn the_open_strings_ring_with_a_note_that_shares_a_partial() {
    for (name, patch) in FAMILY {
        let open = patch.strings[2];
        let rings = BowedPatch {
            sympathy: 0.2,
            ..still(patch)
        };
        // What is left at the free string's octave after a note is let go.
        let left = |patch: BowedPatch, note: f32| {
            let mut strings = Bowed::new(R, patch, 7);
            strings.play(Bowing::Long, hz(note), 0.7, (0.5 * R) as u64, None);
            let x = take((1.6 * R) as usize, || strings.run());
            tone(span(&x, 1.0, 1.5), R, hz(open + 12.0))
        };
        let (rung, dry) = (left(rings, open + 12.0), left(still(patch), open + 12.0));
        assert!(rung > 4.0 * dry, "{name}: {rung} left ringing, {dry} without");
        let other = left(rings, open + 13.0);
        assert!(other < 0.25 * rung, "{name}: {other} after a semitone off, {rung} on");

        let at = hz(open);
        let pulled = |freq: f32| {
            let mut free = BowedSympathy::new(R, &rings);
            let mut phase = 0.0f32;
            let mut x = take((2.0 * R) as usize, || {
                phase = (phase + freq / R).fract();
                free.run((std::f32::consts::TAU * phase).sin())
            });
            x.extend(take((1.5 * R) as usize, || free.run(0.0)));
            x
        };
        let x = pulled(at);
        let most = peak(span(&x, 0.0, 2.0));
        assert!(most < 1.2 * rings.sympathy, "{name}: rings {most} of its pull");
        let (soon, late) = (rms(span(&x, 2.0, 2.2)), rms(span(&x, 3.2, 3.4)));
        assert!(soon > 0.02 && late < soon && late > 0.0, "{name}: {soon} then {late}");
        let off = rms(span(&pulled(at * std::f32::consts::SQRT_2), 2.0, 2.2));
        assert!(off < 0.2 * soon, "{name}: {off} a tritone off, {soon} on");
        let mut free = BowedSympathy::new(R, &rings);
        assert!(take(1000, || free.run(0.0)).iter().all(|v| *v == 0.0), "{name}");
        let mut none = BowedSympathy::new(R, &patch);
        assert!(take(1000, || none.run(1.0)).iter().all(|v| *v == 0.0), "{name}");
    }
}

/// A string sounds one note, and a player may say which string
/// ([`Bowed::on_string`]). On every size: an open string that is asked for
/// rings on when its bow has gone, three times and more what the same
/// pitch leaves stopped on the string below; what still rings on a string
/// stops when the next note is played on that string, and goes on when the
/// next is played on another; and a note that is not on the string asked
/// for is played as ever, sample for sample.
#[test]
fn a_string_sounds_one_note_and_an_open_string_asked_for_rings_on() {
    for (name, patch) in FAMILY {
        let patch = still(patch);
        let open = patch.strings[2];
        let left = |asked: Option<usize>| {
            let mut strings = Bowed::new(R, patch, 7);
            strings.on_string(asked);
            strings.play(Bowing::Long, hz(open), 0.7, (0.5 * R) as u64, None);
            let x = take((1.4 * R) as usize, || strings.strings());
            rms(span(&x, 1.0, 1.4))
        };
        let (rings, stops) = (left(Some(2)), left(None));
        assert!(rings > 3.0 * stops, "{name}: {rings} open, {stops} stopped");

        // A note on the third string, let go; then the same next note
        // either on that string or (as ever) on the one above: what is left
        // of the first.
        let (first, next) = (open + 3.0, open + 9.0);
        let after = |asked: Option<usize>| {
            let mut strings = Bowed::new(R, patch, 7);
            strings.play(Bowing::Long, hz(first), 0.7, (0.3 * R) as u64, None);
            let mut x = take((0.4 * R) as usize, || strings.strings());
            strings.on_string(asked);
            // (Softly: what is heard at the first note's pitch is then
            // what is left of the first, not the edge of the next.)
            strings.play(Bowing::Long, hz(next), 0.1, (0.5 * R) as u64, None);
            x.extend(take((0.5 * R) as usize, || strings.strings()));
            tone(span(&x, 0.5, 0.8), R, hz(first))
        };
        let (same, other) = (after(Some(2)), after(None));
        assert!(same < 0.5 * other, "{name}: {same} left under its own string's next note, {other} under another's");

        let plays = |asked: Option<usize>| {
            let mut strings = Bowed::new(R, patch, 7);
            strings.on_string(asked);
            strings.play(Bowing::Long, hz(open + 3.0), 0.7, (0.3 * R) as u64, None);
            take((0.4 * R) as usize, || strings.strings())
        };
        assert_eq!(plays(Some(3)), plays(None), "{name}: a string the note is not on");
    }
}

/// How bright a stroke is follows the patch: on every size, with the edge
/// up ([`BowedPatch::edge`]) a hard stroke is brighter against a soft one
/// than the model's own makes it, by a fifth and more (what is over the
/// note's eighth harmonic, as the body gives it); with each lower string duller
/// ([`BowedPatch::dull`]) a note on the lowest string loses of its top; and
/// a stopped string let go rings less long where the patch says a hand
/// moves on ([`BowedPatch::rings`]).
#[test]
fn a_patch_says_how_bright_hard_strokes_and_how_dull_low_strings_are() {
    for (name, patch) in FAMILY {
        let patch = still(patch);
        let at = patch.range().0 + 16.0;
        let top = |patch: BowedPatch, at: f32, vel: f32| {
            let (_, air) = note(patch, Bowing::Long, at, vel, 1.0, 1.0);
            share_above(span(&air, 0.4, 0.9), 8.0 * hz(at))
        };
        let gap = |edge: f32| {
            let patch = BowedPatch { edge, ..patch };
            top(patch, at, 0.9) / top(patch, at, 0.25).max(1e-12)
        };
        let (own, edged) = (gap(1.0), gap(2.5));
        assert!(edged > 1.2 * own, "{name}: hard over soft {edged} with the edge up, {own} without");

        let low = patch.range().0 + 3.0;
        let dulled = |dull: f32| top(BowedPatch { dull, edge: 2.0, ..patch }, low, 0.7);
        let (alike, apart) = (dulled(0.92), dulled(0.6));
        assert!(apart < 0.9 * alike, "{name}: the lowest string's top {apart} duller, {alike} alike");

        let rung = |rings: f32| {
            let (bridge, _) = note(BowedPatch { rings, ..patch }, Bowing::Long, at, 0.7, 0.4, 1.0);
            rms(span(&bridge, 0.6, 0.9))
        };
        let (long, short) = (rung(1.0), rung(0.3));
        assert!(short < 0.5 * long, "{name}: {short} left with a hand moving on, {long} with it down");
    }
}

/// Every player has a vibrato of their own: two violins (two seeds) on
/// one held note rock it each at their own speed and place in the
/// turn, so the pitch of the one does not follow the other's (their
/// correlation, over a second and a half, under 0.8); each still rocks
/// it 20 cents either side. One player is the same player every time.
#[test]
fn two_players_never_rock_a_note_in_step() {
    let curve = |seed: u32| {
        let at = 74.0;
        let mut strings = Bowed::new(R, BowedPatch::VIOLIN, seed);
        strings.play(Bowing::Long, hz(at), 0.6, (3.0 * R) as u64, None);
        let x = take((3.0 * R) as usize, || strings.strings());
        pitches(span(&x, 1.2, 2.8), hz(at))
    };
    let alike = |a: &[f32], b: &[f32]| {
        let mean = |x: &[f32]| x.iter().sum::<f32>() / x.len() as f32;
        let (ma, mb) = (mean(a), mean(b));
        let dot =
            |f: &dyn Fn(f32, f32) -> f32| a.iter().zip(b).map(|(x, y)| f(*x, *y)).sum::<f32>();
        let cov = dot(&|x, y| (x - ma) * (y - mb));
        cov / (dot(&|x, _| (x - ma).powi(2)) * dot(&|_, y| (y - mb).powi(2))).sqrt()
    };
    let one = curve(1);
    assert_eq!(one, curve(1));
    for seed in [2, 3, 4] {
        let other = curve(seed);
        let r = alike(&one, &other);
        assert!(r < 0.8, "seeds 1 and {seed}: {r:.2}");
        let wide = other.iter().fold(f32::MIN, |a, b| a.max(*b))
            - other.iter().fold(f32::MAX, |a, b| a.min(*b));
        assert!((28.0..56.0).contains(&wide), "seed {seed}: {wide} cents");
    }
}

/// A bend that is no number is no bend: on a bowed string, a guitar and
/// a lute alike it moves no finger, and the note goes on as its twin
/// that was never asked does (a bow's note, in tune).
#[test]
fn a_bend_that_is_no_number_moves_nothing() {
    for to in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        let mut bowed = Bowed::new(R, still(BowedPatch::VIOLIN), 3);
        bowed.play(Bowing::Long, 587.33, 0.7, 2 * R as u64, Tag::new(7));
        let mut guitar = Guitar::for_node(R, GuitarPatch::RHYTHM, 30.0, 6, 8);
        guitar.start(7, Touch::Picked, (110.0, 0.9), 2 * R as u64, false, 0);
        let mut lute = Plucked::new(R, Lute::OUD, 7);
        lute.play(Pluck::Note, hz(55.0), 0.7, 2 * R as u64, Some(7));
        assert!(lute.bend_note(7, 2.0, 64));
        let (mut b, mut g, mut l) = (bowed.clone(), guitar.clone(), lute.clone());
        let ran = |b: &mut Bowed, g: &mut Guitar, l: &mut Plucked| {
            let n = R as usize / 2;
            (
                take(n, || b.strings()),
                take(n, || g.run_takes()[0]),
                take(n, || l.run()),
            )
        };
        assert_eq!(
            ran(&mut bowed, &mut guitar, &mut lute),
            ran(&mut b, &mut g, &mut l)
        );
        assert!(
            !bowed.bend_note(named(7), to, 2000),
            "a bow's finger moved for {to}"
        );
        // (A guitar's note is bent by its own value, given its strings.)
        for k in 0..guitar.strings_total() {
            if guitar.held_by(k) == Some(7) {
                guitar.express_string(k, to, 1.0);
            }
        }
        assert!(
            !lute.bend_note(7, to, 2000),
            "a lute's finger moved for {to}"
        );
        let (bent, left) = (
            ran(&mut bowed, &mut guitar, &mut lute),
            ran(&mut b, &mut g, &mut l),
        );
        assert!(bent == left, "a note moved for a bend of {to}");
        for x in [&bent.0, &bent.1, &bent.2] {
            assert_finite(x);
        }
        let off = cents(&bent.0, 587.33);
        assert!(off.abs() < 15.0, "{off} cents after a bend of {to}");
    }
}
