//! The pipe organ: what the module's words promise of pipes on a wind.

use super::*;
use crate::measure::amp_db;
use crate::*;

const R: f32 = 44_100.0;

/// One rank drawn at a pitch, on the manual's keys (C2 to C7), or from
/// C1 for the pedal's.
fn alone(rank: Rank, feet: f32) -> Registration {
    let stops: &'static [Stop] = Box::leak(Box::new([Stop {
        rank,
        feet,
        drawn: 1.0,
    }]));
    Registration {
        stops,
        low: 24.0,
        top: 96.0,
        gain: 1.0,
    }
}

/// The flue ranks, flute to string, and the reed.
const FLUES: [Rank; 4] = [Rank::GEDACKT, Rank::SUBBASS, Rank::PRINCIPAL, Rank::STRING];

/// An organ's pipes themselves, without the key's action, the trunks' wind and
/// its wandering.
fn still(registration: Registration) -> Organ {
    let mut organ = Organ::new(R, registration);
    organ.loft(Loft {
        knock: 0.0,
        air: 0.0,
        ..Loft::PLAIN
    });
    organ
}

/// `seconds` of a key of MIDI `note` held `held` seconds.
fn note(registration: Registration, press: Press, note: f32, held: f32, seconds: f32) -> Vec<f32> {
    let mut organ = still(registration);
    organ.play(press, hz(note), (held * R) as u64);
    take((seconds * R) as usize, || organ.run())
}

use super::span;

use super::span_level as level;

fn cents(x: &[f32], f: f32) -> f32 {
    super::cents_within(x, f, 0.8, 1.25)
}

use super::harmonic_bright as bright;

use super::harmonic_db as harmonic;

/// The periods of `f` a note takes to come within 6 dB of the level it
/// is held at (in steps of two).
fn spoken(x: &[f32], f: f32, held: f32) -> usize {
    let p = 1.0 / f;
    let at = |k: usize| level(x, k as f32 * 2.0 * p, (k + 1) as f32 * 2.0 * p);
    2 * (0..100).find(|k| at(*k) > held - 6.0).unwrap_or(100)
}

/// How much of `x` is its fast part: the level of the change from one
/// sample to the next against its own level.
fn edge(x: &[f32]) -> f32 {
    let steps: Vec<f32> = x.windows(2).map(|w| w[1] - w[0]).collect();
    rms(&steps) / rms(x).max(1e-9)
}

/// Every third key of every rank: in tune within 3 cents (a pipe is a
/// cent or so off by its own make), spoken within 24 periods (a reed
/// within 8), and then dead steady: once it has sounded two and a half
/// seconds, the same level half a second on within a fifth of a
/// decibel.
#[test]
fn a_pipe_speaks_is_in_tune_and_holds_dead_steady() {
    for (which, rank) in FLUES.iter().chain(&[Rank::TRUMPET]).enumerate() {
        let low = if which == 1 || which == 4 { 24 } else { 36 };
        for n in (low..=96).step_by(3).map(|n| n as f32) {
            let f = hz(n);
            let x = note(alone(*rank, 8.0), Press::Note, n, 4.0, 3.5);
            // (Its pitch in two windows: in tune, and the same in both.)
            let (off, later) = (cents(span(&x, 1.5, 2.5), f), cents(span(&x, 2.5, 3.5), f));
            assert!(off.abs() < 3.0, "{which}: key {n} is {off} cents off");
            // (A reed's ear goes on bringing its tongue and its cone
            // together: it may still move most of a cent.)
            let moves = if rank.kind == Pipe::Reed { 1.0 } else { 0.5 };
            assert!(
                (later - off).abs() < moves,
                "{which}: key {n} moves from {off} to {later} cents"
            );
            let held = level(&x, 2.5, 3.0);
            assert!(held > -45.0, "{which}: key {n} at {held} dB");
            let most = if rank.kind == Pipe::Reed { 8 } else { 24 };
            let took = spoken(&x, f, held);
            assert!(
                took <= most,
                "{which}: key {n} took {took} periods to speak"
            );
            let drift = level(&x, 3.0, 3.5) - held;
            assert!(drift.abs() < 0.2, "{which}: key {n} drifts {drift} dB");
        }
    }
}

/// A bellows' wind is not quite steady: a held pipe wavers, by the mean of a
/// twentieth to half a decibel (recorded ones: 0.1 to 0.4), and does not where
/// no air is asked for.
#[test]
fn a_held_pipe_wavers_a_little_on_its_wind() {
    let wavers = |mut organ: Organ| {
        organ.play(Press::Note, hz(60.0), (4.0 * R) as u64);
        let x = take((4.0 * R) as usize, || organ.run());
        let l: Vec<f32> = (10..38)
            .map(|k| level(&x, k as f32 * 0.1, k as f32 * 0.1 + 0.05))
            .collect();
        let mean = l.iter().sum::<f32>() / l.len() as f32;
        (l.iter().map(|x| (x - mean).powi(2)).sum::<f32>() / l.len() as f32).sqrt()
    };
    let registration = alone(Rank::PRINCIPAL, 8.0);
    let (own, none) = (
        wavers(Organ::new(R, registration)),
        wavers(still(registration)),
    );
    assert!((0.05..=0.5).contains(&own), "{own} dB");
    assert!(none < 0.5 * own, "{none} dB with no air, {own} with");
}

/// A stopped pipe has the odd harmonics (its even ones 25 dB under its
/// third) and is half as long as an open pipe of its note: as long as
/// the open pipe an octave over it, within a twentieth.
#[test]
fn a_stopped_pipe_has_the_odd_harmonics_and_sounds_an_octave_under_its_length() {
    for rank in [Rank::GEDACKT, Rank::SUBBASS] {
        for n in (36..=78).step_by(6).map(|n| n as f32) {
            let x = note(alone(rank, 8.0), Press::Note, n, 2.0, 2.0);
            let s = span(&x, 1.0, 2.0);
            let h = [1.0, 2.0, 3.0, 4.0].map(|k| harmonic(s, hz(n), k));
            assert!(
                h[1] < h[2] - 25.0 && h[3] < h[2] - 25.0 && h[2] > h[0] - 20.0,
                "key {n}: harmonics 1 to 4 at {h:.0?} dB"
            );
        }
        let stopped = Organ::new(R, alone(rank, 8.0));
        let open = Organ::new(
            R,
            alone(
                Rank {
                    kind: Pipe::Open,
                    ..rank
                },
                4.0,
            ),
        );
        for n in [36.0, 48.0, 60.0] {
            let ratio = stopped.length(0, n) / open.length(0, n);
            assert!((ratio - 1.0).abs() < 0.05, "key {n}: {ratio}");
        }
    }
    // An open pipe has the even ones too.
    for n in [36.0, 48.0, 60.0, 72.0] {
        let x = note(alone(Rank::PRINCIPAL, 8.0), Press::Note, n, 2.0, 2.0);
        let s = span(&x, 1.0, 2.0);
        let h = [1.0, 2.0, 3.0].map(|k| harmonic(s, hz(n), k));
        assert!(
            h[1] > h[0] - 6.0 && h[2] > h[0] - 14.0,
            "key {n}: {h:.0?} dB"
        );
    }
}

/// A rank's scale is its colour: the stopped flute is the dullest, the
/// principal between, the string the keenest, on every C to C5; on C6,
/// whose pipes are short and lose their top alike, the flute is still
/// the dullest.
#[test]
fn flute_principal_and_string_are_duller_to_keener() {
    for n in [36.0, 48.0, 60.0, 72.0, 84.0] {
        let of = |rank: Rank| {
            let x = note(alone(rank, 8.0), Press::Note, n, 2.0, 2.0);
            bright(span(&x, 1.0, 2.0), hz(n))
        };
        let (flute, principal, string) = (of(Rank::GEDACKT), of(Rank::PRINCIPAL), of(Rank::STRING));
        let keener = n > 80.0 || principal < string - 0.1;
        assert!(
            flute < principal - 0.05 && flute < string - 0.05 && keener,
            "key {n}: flute {flute}, principal {principal}, string {string}"
        );
    }
}

/// A stop is a rank at a pitch: 4' an octave over 8', 2' two, 16' one
/// under; a stop that would sound over the highest pipe there is breaks
/// back an octave.
#[test]
fn a_stop_is_a_rank_at_a_pitch() {
    for (feet, times) in [
        (16.0, 0.5),
        (8.0, 1.0),
        (4.0, 2.0),
        (2.0, 4.0),
        (4.0 / 3.0, 6.0),
    ] {
        let x = note(alone(Rank::PRINCIPAL, feet), Press::Note, 60.0, 1.5, 1.5);
        let off = cents(span(&x, 1.0, 1.5), hz(60.0) * times);
        assert!(
            off.abs() < 3.0,
            "{feet}': {off} cents from {times} times the key"
        );
    }
    // The top key of a 1' stop would be 16.7 kHz: its pipe is two
    // octaves back.
    let x = note(alone(Rank::PRINCIPAL, 1.0), Press::Note, 96.0, 1.0, 1.0);
    let off = cents(span(&x, 0.5, 1.0), hz(96.0) * 2.0);
    assert!(off.abs() < 3.0, "{off}");
}

/// The registrations, on one chord: the pads are the softest and the
/// dullest, the full organ louder and brighter; and the full organ is
/// a chorus: its 8', 4', 2' and mixture pipes are all in it.
#[test]
fn registrations_are_ordered_by_loudness_and_brightness() {
    let chord = |registration: Registration| {
        let mut organ = Organ::new(R, registration);
        for n in [48.0, 55.0, 60.0, 64.0] {
            organ.play(Press::Note, hz(n), (2.0 * R) as u64);
        }
        take((2.0 * R) as usize, || organ.run())
    };
    let (pads, organ) = (chord(Registration::PADS), chord(Registration::ORGAN));
    let (soft, loud) = (level(&pads, 1.0, 2.0), level(&organ, 1.0, 2.0));
    assert!(loud > soft + 3.0, "pads {soft} dB, organ {loud}");
    let top = |x: &[f32]| edge(span(x, 1.0, 2.0));
    assert!(
        top(&organ) > 1.5 * top(&pads),
        "{} against {}",
        top(&organ),
        top(&pads)
    );
    let one = note(Registration::ORGAN, Press::Note, 48.0, 2.0, 2.0);
    let s = span(&one, 1.0, 2.0);
    let f = hz(48.0);
    for (times, what) in [
        (1.0, "8'"),
        (2.0, "4'"),
        (4.0, "2'"),
        (6.0, "1 1/3'"),
        (8.0, "1'"),
    ] {
        let there = harmonic(s, f, times);
        assert!(there > harmonic(s, f, 1.0) - 18.0, "{what}: {there} dB");
    }
    // The pedal has its weight at 16': the key's own note is its
    // strongest, and it is there on the lowest key.
    let low = note(Registration::PEDAL, Press::Note, 24.0, 2.5, 2.5);
    let s = span(&low, 1.5, 2.5);
    let f = hz(24.0);
    assert!(cents(s, f).abs() < 3.0, "{}", cents(s, f));
    // (Against its loudest overtone, whichever that is.)
    let over = (2..=12)
        .map(|k| harmonic(s, f, k as f32))
        .fold(f32::MIN, f32::max);
    assert!(
        harmonic(s, f, 1.0) > over,
        "the 16' at {} dB, an overtone at {over}",
        harmonic(s, f, 1.0)
    );
    assert!(
        harmonic(s, f, 1.0) > harmonic(s, f, 2.0) - 3.0,
        "{} {}",
        harmonic(s, f, 1.0),
        harmonic(s, f, 2.0)
    );
}

/// A pipe speaks: its first 80 ms are not its steady tone. The wind
/// arrives, the jet hisses before the tube answers (more of the sound
/// is its fast part), and the tone is still growing.
#[test]
fn a_notes_start_is_the_pipe_speaking() {
    for (which, rank) in FLUES.iter().enumerate() {
        for n in [48.0, 60.0] {
            let x = note(alone(*rank, 8.0), Press::Note, n, 2.0, 2.0);
            let (start, steady) = (edge(span(&x, 0.0, 0.02)), edge(span(&x, 1.0, 2.0)));
            assert!(
                start > 1.5 * steady,
                "{which}: key {n}: starts at {start}, steady {steady}"
            );
            let (first, held) = (level(&x, 0.0, 0.08), level(&x, 1.0, 2.0));
            assert!(
                first < held - 3.0 && first > held - 40.0,
                "{which}: key {n}: {first} dB of {held}"
            );
        }
    }
}

/// No two pipes are quite alike, and a pipe is always the same pipe:
/// the keys of a rank are each a little off their notes, not all by the
/// same, none by two cents; and an organ made again plays the same
/// sound to the sample.
#[test]
fn pipes_differ_and_the_same_pipe_is_always_the_same() {
    let mut offs = Vec::new();
    for n in (48..72).map(|n| n as f32) {
        let x = note(alone(Rank::PRINCIPAL, 8.0), Press::Note, n, 3.0, 3.0);
        let f = hz(n);
        offs.push(1200.0 * (loudest(span(&x, 1.0, 3.0), R, f * 0.97, f * 1.03) / f).log2());
    }
    let (least, most) = offs
        .iter()
        .fold((f32::MAX, f32::MIN), |(l, m), o| (l.min(*o), m.max(*o)));
    assert!(most - least > 0.8 && least > -2.0 && most < 2.0, "{offs:?}");
    let again = |n: f32| note(Registration::ORGAN, Press::Note, n, 1.0, 1.0);
    assert_eq!(again(57.0), again(57.0));
    // (The speech too: one pipe's wind arrives sooner than another's.)
    let speech = |n: f32| {
        let x = note(alone(Rank::GEDACKT, 8.0), Press::Note, n, 1.0, 1.0);
        (0..400)
            .find(|k| level(&x, *k as f32 * 0.001, *k as f32 * 0.001 + 0.004) > -50.0)
            .unwrap_or(400)
    };
    let times: Vec<usize> = [60.0, 61.0, 62.0, 63.0, 64.0, 65.0].map(speech).to_vec();
    assert!(times.iter().any(|t| *t != times[0]), "{times:?}");
}

/// A key let go at once is short; a key held sounds until it lifts,
/// then the pipe rings out in a few periods.
#[test]
fn a_key_sounds_while_it_is_down() {
    for registration in [Registration::ORGAN, Registration::PADS, Registration::PEDAL] {
        let n = registration.low + 24.0;
        let long = note(registration, Press::Note, n, 1.0, 1.5);
        let short = note(registration, Press::Staccato, n, 1.0, 1.5);
        let held = level(&long, 0.5, 1.0);
        assert!(
            level(&long, 1.2, 1.5) < held - 50.0,
            "{}",
            level(&long, 1.2, 1.5)
        );
        assert!(
            level(&short, 0.4, 1.0) < held - 50.0,
            "{}",
            level(&short, 0.4, 1.0)
        );
        assert!(
            level(&short, 0.0, 0.15) > held - 20.0,
            "{}",
            level(&short, 0.0, 0.15)
        );
    }
}

/// The swell box: a note with it starts with a quarter of the sound and
/// little of its top, and is the plain note two thirds through. The
/// tremulant rocks the wind five and a half times a second; a plain
/// note is steady.
#[test]
fn the_swell_box_opens_and_the_tremulant_rocks_the_wind() {
    let n = 60.0;
    let plain = note(Registration::ORGAN, Press::Note, n, 3.0, 3.0);
    let swell = note(Registration::ORGAN, Press::Swell, n, 3.0, 3.0);
    let (early, late) = (level(&swell, 0.3, 0.6), level(&swell, 2.2, 3.0));
    assert!(early < late - 6.0, "a swell from {early} to {late} dB");
    assert!((late - level(&plain, 2.2, 3.0)).abs() < 0.5, "{late}");
    let (boxed, open) = (edge(span(&swell, 0.3, 0.6)), edge(span(&plain, 0.3, 0.6)));
    assert!(boxed < 0.6 * open, "in the box {boxed}, out of it {open}");
    // (One rank, so that nothing beats.)
    let rocked = note(alone(Rank::GEDACKT, 8.0), Press::Tremulant, n, 3.5, 3.0);
    let steady = note(alone(Rank::GEDACKT, 8.0), Press::Note, n, 3.5, 3.0);
    let levels = |x: &[f32]| -> Vec<f32> {
        (0..100)
            .map(|k| level(x, 1.0 + k as f32 * 0.02, 1.02 + k as f32 * 0.02))
            .collect()
    };
    let swing = |l: &[f32]| {
        l.iter().fold(f32::MIN, |a, b| a.max(*b)) - l.iter().fold(f32::MAX, |a, b| a.min(*b))
    };
    // (A plain note's level, read every fiftieth of a second, moves a
    // little with its jet's noise: the tremulant's rocking is three
    // times that and more.)
    let (r, s) = (levels(&rocked), levels(&steady));
    assert!(
        swing(&r) > 0.8 && swing(&r) > 3.0 * swing(&s),
        "{} against {}",
        swing(&r),
        swing(&s)
    );
    let mid = r.iter().sum::<f32>() / r.len() as f32;
    let crossings = r
        .windows(2)
        .filter(|w| (w[0] - mid) * (w[1] - mid) < 0.0)
        .count();
    assert!(
        (18..=26).contains(&crossings),
        "{crossings} crossings in two seconds"
    );
}

/// All the pipes are on one wind: a full chord takes it down a little
/// (under a twentieth), one pipe hardly at all. Ten keys sound at once;
/// a key played again while it sounds is the same pipes; a choke lets
/// every key go.
#[test]
fn the_pipes_are_on_one_wind_and_ten_keys_sound_at_once() {
    // (One rank, so that nothing beats: the same key again is no
    // louder.)
    let mut pipe = Organ::new(R, alone(Rank::PRINCIPAL, 8.0));
    pipe.play(Press::Note, hz(60.0), (4.0 * R) as u64);
    let one = take(R as usize, || pipe.run());
    pipe.play(Press::Note, hz(60.0), (4.0 * R) as u64);
    let again = take(R as usize, || pipe.run());
    assert!((level(&again, 0.5, 1.0) - level(&one, 0.5, 1.0)).abs() < 0.3);
    let mut organ = Organ::new(R, Registration::ORGAN);
    organ.play(Press::Note, hz(60.0), (4.0 * R) as u64);
    take(R as usize, || organ.run());
    let alone = organ.wind();
    assert!(alone > 0.99 && alone < 1.0, "{alone}");
    let keys = [36.0, 43.0, 48.0, 52.0, 55.0, 64.0, 67.0, 72.0, 76.0];
    for n in keys {
        organ.play(Press::Note, hz(n), (4.0 * R) as u64);
    }
    let all = take(R as usize, || organ.run());
    let full = organ.wind();
    assert!(
        full < alone - 0.005 && full > 0.95,
        "{full} against {alone}"
    );
    let s = span(&all, 0.5, 1.0);
    // (Every key heard: at its note or its octave, where the pipes of
    // other keys that sound the same pitch may stand in another phase.)
    for n in keys.into_iter().chain([60.0]) {
        let heard = harmonic(s, hz(n), 1.0).max(harmonic(s, hz(n), 2.0));
        assert!(heard > -40.0, "key {n}: {heard}");
    }
    organ.choke();
    // (The largest pipes ring longest: a C2 pipe a second and more.)
    let tail = take(2 * R as usize, || organ.run());
    assert!(
        level(&tail, 1.5, 2.0) < -90.0,
        "{} dB after a choke",
        level(&tail, 1.5, 2.0)
    );
    assert!(level(&tail, 0.2, 0.4) < level(&all, 0.5, 1.0) - 20.0);
    assert!(organ.wind() > 0.999);
}

/// A reed pipe: a trumpet's falling row of harmonics, each of the first
/// five within 14 dB of the note, and brighter than any flue rank.
#[test]
fn a_reed_pipe_is_a_bright_falling_row_of_harmonics() {
    for n in [36.0, 48.0, 60.0, 72.0] {
        let x = note(alone(Rank::TRUMPET, 8.0), Press::Note, n, 2.0, 2.0);
        let s = span(&x, 1.0, 2.0);
        let f = hz(n);
        let h = [1.0, 2.0, 3.0, 4.0, 5.0].map(|k| harmonic(s, f, k));
        assert!(h.iter().all(|x| *x > h[0] - 14.0), "key {n}: {h:.0?}");
        let string = note(alone(Rank::STRING, 8.0), Press::Note, n, 2.0, 2.0);
        assert!(bright(s, f) > bright(span(&string, 1.0, 2.0), f), "key {n}");
    }
}

#[test]
fn any_rate_and_nonsense_stay_finite_and_in_tune() {
    for rate in [22_050.0, 48_000.0, 96_000.0] {
        for (registration, n) in [(Registration::PADS, 60.0), (Registration::PEDAL, 36.0)] {
            let mut organ = Organ::new(rate, registration);
            organ.play(Press::Note, hz(n), rate as u64 * 2);
            let x = take(rate as usize * 2, || organ.run());
            let s = &x[rate as usize..];
            let off = 1200.0 * (loudest(s, rate, hz(n) * 0.8, hz(n) * 1.25) / hz(n)).log2();
            assert!(off.abs() < 4.0, "{n} at {rate}: {off} cents");
        }
    }
    for rate in [f32::NAN, -1.0, 0.0, 1.0, f32::INFINITY] {
        for registration in [Registration::ORGAN, Registration::PADS, Registration::PEDAL] {
            let mut organ = Organ::new(rate, registration);
            organ.play(Press::Note, f32::NAN, 100);
            organ.play(Press::Swell, f32::INFINITY, 100);
            organ.play(Press::Tremulant, -440.0, 0);
            organ.play(Press::Swell, hz(registration.low + 5.0), 0);
            organ.play(Press::Tremulant, hz(registration.low + 9.0), u64::MAX);
            organ.play(Press::Staccato, hz(registration.top), u64::MAX);
            assert!(
                take(3000, || organ.run())
                    .iter()
                    .all(|y| y.is_finite() && y.abs() < 20.0)
            );
            organ.choke();
            assert!(take(3000, || organ.run()).iter().all(|y| y.is_finite()));
        }
    }
    // No stops drawn: nothing sounds, nothing breaks.
    let mut bare = Organ::new(
        R,
        Registration {
            stops: &[],
            low: 36.0,
            top: 96.0,
            gain: 1.0,
        },
    );
    bare.play(Press::Note, 440.0, 1000);
    assert!(take(2000, || bare.run()).iter().all(|y| *y == 0.0));
}

/// The mixture's ranks over their whole compass, breaks and all: each
/// pipe sounds the pitch its stop gives the key, or that pitch octaves
/// under where no pipe can be so small (the highest pipe there is),
/// within 4 cents.
#[test]
fn the_mixtures_ranks_are_in_tune_over_their_compass() {
    for feet in [4.0 / 3.0, 1.0] {
        for n in (36..=96).step_by(3).map(|n| n as f32) {
            let want = crate::organ::pitch(hz(n) * 8.0 / feet, Pipe::Open, R);
            let x = note(alone(Rank::MIXTURE, feet), Press::Note, n, 1.5, 1.5);
            let off = cents(span(&x, 0.8, 1.5), want);
            assert!(
                off.abs() < 4.0,
                "{feet}' key {n}: {off} cents from {want} Hz"
            );
        }
    }
    // (A break: the 1' rank's top octave is the octave under's pipes.)
    assert!(crate::organ::pitch(hz(96.0) * 8.0, Pipe::Open, R) < hz(96.0) * 8.0);
}

/// The top of every rank of every registration, at every kind of rate
/// an organ is made for: each pipe sounds the pitch its stop gives the
/// key, or that pitch octaves under where no pipe can be so small (the
/// highest pipe there is, or the shortest the rate can carry), within
/// 4 cents (6 at 8 kHz, where a pipe is a few samples long).
#[test]
fn every_rank_is_in_tune_to_its_top_at_every_rate() {
    // (The least and the most a rate can be, the usual ones, and one
    // either side of where a stopped C7 can first be its own pipe:
    // 14 samples of 2093 Hz, 29.3 kHz.)
    for rate in [
        8000.0, 22_050.0, 29_000.0, 29_600.0, 44_100.0, 96_000.0, 384_000.0,
    ] {
        for registration in [Registration::ORGAN, Registration::PADS, Registration::PEDAL] {
            for stop in registration.stops {
                for n in [registration.top, registration.top - 7.0, registration.low] {
                    let want = crate::organ::pitch(hz(n) * 8.0 / stop.feet, stop.rank.kind, rate);
                    let only: &'static [Stop] = Box::leak(Box::new([Stop {
                        drawn: 1.0,
                        ..*stop
                    }]));
                    let one = Registration {
                        stops: only,
                        gain: 1.0,
                        ..registration
                    };
                    let mut organ = Organ::new(rate, one);
                    organ.play(Press::Note, hz(n), 2 * rate as u64);
                    let x = take(2 * rate as usize, || organ.run());
                    let s = &x[rate as usize..];
                    let off = 1200.0 * (loudest(s, rate, want * 0.9, want * 1.1) / want).log2();
                    let most = if rate < 10_000.0 { 6.0 } else { 4.0 };
                    assert!(
                        off.abs() < most && amp_db(rms(s)) > -60.0,
                        "{rate} Hz, {}' {:?}, key {n}: {off} cents from {want} Hz at {} dB",
                        stop.feet,
                        stop.rank.kind,
                        amp_db(rms(s))
                    );
                }
            }
        }
    }
}

/// When `x`, a note of `f`, speaks, in seconds: each time its level,
/// read over two periods every quarter period, comes up through 3 dB
/// under `held` from 6 dB under it or lower.
fn speaks(x: &[f32], f: f32, held: f32) -> Vec<f32> {
    let p = 1.0 / f;
    let (mut times, mut down) = (Vec::new(), true);
    for k in 0..(4.0 * x.len() as f32 / R / p) as usize - 8 {
        let at = k as f32 * p / 4.0;
        let now = level(x, at, at + 2.0 * p);
        if now < held - 6.0 {
            down = true;
        } else if now > held - 3.0 && down {
            times.push(at);
            down = false;
        }
    }
    times
}

/// A note that follows on the same key speaks again, on its beat. Four
/// notes of a beat each on one pedal key, back to back as a song writes
/// a tolled pedal (at 60 and at 120 beats a minute, from the lowest key
/// to the highest), are four speeches, each as long after its beat as
/// the first is after its own within 40 ms and never before it (the
/// finger lifts ahead of the beat, not after it); the same key held
/// four beats is one. A short note repeated on the lowest key sounds.
#[test]
fn a_key_played_again_speaks_again_on_its_beat() {
    for (n, beat) in [
        (24.0, 1.0),
        (28.0, 1.0),
        (36.0, 0.5),
        (45.0, 0.5),
        (60.0, 0.5),
    ] {
        let frames = (beat * R) as u64;
        let mut organ = Organ::new(R, Registration::PEDAL);
        let mut tolled = Vec::new();
        for _ in 0..4 {
            organ.play(Press::Note, hz(n), frames);
            tolled.extend(take(frames as usize, || organ.run()));
        }
        let one = note(Registration::PEDAL, Press::Note, n, 4.0 * beat, 4.0 * beat);
        let held = level(&one, 2.0 * beat, 3.0 * beat);
        let times = speaks(&tolled, hz(n), held);
        assert_eq!(times.len(), 4, "key {n}, a beat of {beat} s: {times:?}");
        for (k, at) in times.iter().enumerate() {
            let late = at - k as f32 * beat;
            assert!(
                late >= 0.0 && late < times[0] + 0.04,
                "key {n}: beat {k} speaks {late} s after it (the first {} s): {times:?}",
                times[0]
            );
        }
        assert_eq!(speaks(&one, hz(n), held).len(), 1, "key {n} held");
    }
    // (And on the manuals: a chord played again.)
    let mut organ = Organ::new(R, Registration::PADS);
    let mut twice = Vec::new();
    for _ in 0..2 {
        organ.play(Press::Note, hz(60.0), R as u64);
        twice.extend(take(R as usize, || organ.run()));
    }
    assert_eq!(speaks(&twice, hz(60.0), level(&twice, 0.5, 0.7)).len(), 2);
    // C1 a second, then at once C1 short (90 ms), and a sixteenth at
    // 120 beats a minute: each is heard, as loud in its time as the
    // same short note alone within 6 dB.
    for (press, long) in [(Press::Staccato, 0.5), (Press::Note, 0.125)] {
        let mut organ = Organ::new(R, Registration::PEDAL);
        organ.play(Press::Note, hz(24.0), R as u64);
        take(R as usize, || organ.run());
        organ.play(press, hz(24.0), (long * R) as u64);
        let x = take((0.4 * R) as usize, || organ.run());
        let alone = note(Registration::PEDAL, press, 24.0, long, 0.4);
        let (again, first) = (level(&x, 0.05, 0.2), level(&alone, 0.05, 0.2));
        assert!(
            again > first - 6.0,
            "{press:?}: {again} dB again, {first} alone"
        );
    }
    // One finger: every rank of a key is let go and comes back
    // together. C2 on the full organ for 8 ms, then again: all five
    // ranks are in the second note.
    let mut organ = Organ::new(R, Registration::ORGAN);
    organ.play(Press::Note, hz(36.0), (0.008 * R) as u64);
    take((0.008 * R) as usize, || organ.run());
    organ.play(Press::Note, hz(36.0), (2.0 * R) as u64);
    let x = take((1.5 * R) as usize, || organ.run());
    let plain = note(Registration::ORGAN, Press::Note, 36.0, 2.0, 1.5);
    for times in [1.0, 2.0, 4.0, 6.0, 8.0] {
        let (here, there) = (
            harmonic(span(&x, 1.0, 1.5), hz(36.0), times),
            harmonic(span(&plain, 1.0, 1.5), hz(36.0), times),
        );
        assert!(
            // (Within 9 dB: ranks whose harmonics fall on each other
            // add in another phase when they start at another moment,
            // and on another wind. A rank left out is far under.)
            (here - there).abs() < 9.0,
            "the rank at {times}: {here} dB, plain {there}"
        );
    }
    // A hush leaves nothing pending: a key played again, hushed, and
    // played at once for 30 ms sounds as that short note does alone.
    let mut organ = Organ::new(R, Registration::PADS);
    organ.play(Press::Note, hz(36.0), (0.5 * R) as u64);
    take((0.5 * R) as usize, || organ.run());
    organ.play(Press::Note, hz(36.0), R as u64);
    take((0.05 * R) as usize, || organ.run());
    organ.choke();
    organ.play(Press::Note, hz(36.0), (0.03 * R) as u64);
    let x = take((0.2 * R) as usize, || organ.run());
    let alone = note(Registration::PADS, Press::Note, 36.0, 0.03, 0.2);
    assert!(level(&x, 0.0, 0.1) > level(&alone, 0.0, 0.1) - 3.0);
}

/// Keys and their pipes. A key that is held is not taken for a new one
/// while pipes whose keys are up still ring; a short note on a key that
/// is held does not let it go early; and two notes a little under a
/// semitone apart are two pipes, each at its pitch.
#[test]
fn a_held_key_keeps_its_pipes() {
    // C2 held four seconds; nine keys a second each; then an eleventh
    // as the nine are let go and still ring.
    let mut organ = Organ::new(R, Registration::ORGAN);
    organ.play(Press::Note, hz(36.0), (4.0 * R) as u64);
    for n in [48.0, 50.0, 52.0, 53.0, 55.0, 57.0, 59.0, 60.0, 62.0] {
        organ.play(Press::Note, hz(n), R as u64);
    }
    take(R as usize + 1, || organ.run());
    organ.play(Press::Note, hz(64.0), (2.0 * R) as u64);
    let x = take((2.0 * R) as usize, || organ.run());
    let s = span(&x, 1.0, 2.0);
    assert!(
        harmonic(s, hz(36.0), 1.0) > -45.0,
        "C2 at {} dB",
        harmonic(s, hz(36.0), 1.0)
    );
    assert!(
        harmonic(s, hz(64.0), 1.0) > -45.0,
        "the new key at {} dB",
        harmonic(s, hz(64.0), 1.0)
    );
    // A quarter of a second of C4 a second into four seconds of it:
    // the held note has no dip in it (read every hundredth of a second
    // from before the second press to the note's end) and ends when
    // the long note does.
    let mut organ = still(alone(Rank::PRINCIPAL, 8.0));
    organ.play(Press::Note, hz(60.0), (4.0 * R) as u64);
    let mut x = take(R as usize, || organ.run());
    organ.play(Press::Note, hz(60.0), (0.25 * R) as u64);
    x.extend(take((3.5 * R) as usize, || organ.run()));
    let held = level(&x, 0.5, 1.0);
    let (most, least) = (0..280)
        .map(|k| level(&x, 0.9 + k as f32 * 0.01, 0.92 + k as f32 * 0.01))
        .fold((f32::MIN, f32::MAX), |(a, b), l| (a.max(l), b.min(l)));
    assert!(
        most < held + 0.5 && least > held - 0.5,
        "{least} to {most} dB of {held}"
    );
    assert!(level(&x, 4.3, 4.5) < held - 30.0);
    // An organ plays its keys: 60.4 is C4's key, the same pipe, and
    // moves its pitch by nothing; 60.6 is the key over it.
    let mut organ = Organ::new(R, alone(Rank::PRINCIPAL, 8.0));
    organ.play(Press::Note, hz(60.0), (2.0 * R) as u64);
    take((0.5 * R) as usize, || organ.run());
    organ.play(Press::Note, hz(60.4), (0.3 * R) as u64);
    let x = take(R as usize, || organ.run());
    let after = span(&x, 0.2, 1.0);
    assert!(
        cents(after, hz(60.0)).abs() < 3.0,
        "{}",
        cents(after, hz(60.0))
    );
    assert!(at(after, hz(60.4)) < 0.1 * at(after, hz(60.0)));
    let over = note(alone(Rank::PRINCIPAL, 8.0), Press::Note, 60.6, 1.5, 1.5);
    assert!(cents(span(&over, 0.8, 1.5), hz(61.0)).abs() < 3.0);
    let keys = Registration::ORGAN;
    assert_eq!(keys.key(hz(35.75)), Some(36.0));
    assert_eq!(
        (keys.key(hz(35.4)), keys.key(hz(96.4)), keys.key(hz(96.6))),
        (None, Some(96.0), None)
    );
    assert_eq!(keys.key(f32::NAN), None);
    for out in [35.4, 96.6] {
        let x = note(keys, Press::Note, out, 0.3, 0.3);
        assert!(x.iter().all(|y| *y == 0.0), "{out}");
    }
}

/// What of `x` is at `f` and nowhere else (through a window that falls
/// to nothing at both ends).
fn at(x: &[f32], f: f32) -> f32 {
    let n = x.len() as f64;
    let (mut re, mut im, mut all) = (0.0f64, 0.0f64, 0.0f64);
    for (i, y) in x.iter().enumerate() {
        let i = i as f64;
        let window = 0.5 - 0.5 * (std::f64::consts::TAU * i / n).cos();
        let turn = std::f64::consts::TAU * f64::from(f) * i / f64::from(R);
        re += f64::from(*y) * window * turn.cos();
        im += f64::from(*y) * window * turn.sin();
        all += window;
    }
    (2.0 * re.hypot(im) / all) as f32
}

/// The swell box moves at a shutter's speed. A swell note over a chord
/// that sounds does not drop the chord at once: no sample jumps more
/// than the chord's own largest step, and a twentieth of a second on
/// the chord is no more than 9 dB down. A second swell note the same.
/// And a hush opens the box at once: what is played straight after
/// one is not in the swell that was left.
#[test]
fn the_swell_box_moves_at_a_shutters_speed() {
    let mut organ = Organ::new(R, Registration::ORGAN);
    for n in [48.0, 55.0, 60.0] {
        organ.play(Press::Note, hz(n), (6.0 * R) as u64);
    }
    let chord = take(R as usize, || organ.run());
    let step = |x: &[f32]| {
        x.windows(2)
            .map(|w| (w[1] - w[0]).abs())
            .fold(0.0, f32::max)
    };
    let (largest, held) = (step(span(&chord, 0.5, 1.0)), level(&chord, 0.9, 1.0));
    let mut before = held;
    for n in [64.0, 67.0] {
        organ.play(Press::Swell, hz(n), (3.0 * R) as u64);
        let x = take((0.5 * R) as usize, || organ.run());
        assert!(
            step(&x) < 1.5 * largest,
            "a step of {} against {largest}",
            step(&x)
        );
        // (Against what sounded just before the note.)
        let now = level(&x, 0.0, 0.02);
        assert!(now > before - 6.0, "{now} dB of {before}");
        before = level(&x, 0.48, 0.5);
    }
    assert!(level(&take((0.2 * R) as usize, || organ.run()), 0.0, 0.2) < held - 3.0);
    // A swell left by a hush.
    let plain = note(Registration::PADS, Press::Note, 60.0, 1.0, 1.0);
    let mut organ = still(Registration::PADS);
    organ.play(Press::Swell, hz(67.0), (4.0 * R) as u64);
    take((0.1 * R) as usize, || organ.run());
    organ.choke();
    organ.play(Press::Note, hz(60.0), R as u64);
    let x = take(R as usize, || organ.run());
    // (At once: its first tenth of a second is the plain note's.)
    let (first, plainly) = (level(&x, 0.05, 0.15), level(&plain, 0.05, 0.15));
    assert!((first - plainly).abs() < 1.0, "{first} against {plainly}");
    assert!(
        (level(&x, 0.5, 1.0) - level(&plain, 0.5, 1.0)).abs() < 0.5,
        "{} against {}",
        level(&x, 0.5, 1.0),
        level(&plain, 0.5, 1.0)
    );
}

/// The pipes share one chest of wind: a dense chord opening at once
/// takes it down several times as far as one key does, within a tenth
/// of a second (a few hundredths of the wind: a few cents flat on a flue
/// pipe), under where the chord then holds it; and the reservoir's
/// regulator brings it most of the way back to that within a further
/// tenth.
#[test]
fn a_dense_chord_sags_the_wind_and_it_comes_back() {
    let sag = |keys: &[f32]| {
        let mut organ = Organ::new(R, Registration::ORGAN);
        for k in keys {
            organ.play(Press::Note, hz(*k), R as u64);
        }
        let winds: Vec<f32> = (0..(0.4 * R) as usize)
            .map(|_| {
                organ.run();
                organ.wind()
            })
            .collect();
        let (at, least) = winds
            .iter()
            .enumerate()
            .fold((0, 1.0f32), |a, (i, w)| if *w < a.1 { (i, *w) } else { a });
        let after = winds.get(at + (0.1 * R) as usize).copied().unwrap_or(1.0);
        let held = winds.last().copied().unwrap_or(1.0);
        (1.0 - least, at as f32 / R, after - held, least - held)
    };
    let (one, ..) = sag(&[60.0]);
    let (chord, when, after, under) = sag(&[60.0, 64.0, 67.0, 72.0]);
    assert!(
        chord > 3.0 * one && (0.008..0.06).contains(&chord),
        "a chord takes {chord} of the wind, a key {one}"
    );
    assert!(when < 0.1, "the wind is lowest {when} s in");
    assert!(
        under < -0.003 && after.abs() < 0.4 * under.abs(),
        "{under} under where the chord holds it, {after} a tenth of a second later"
    );
}

/// A flue pipe chiffs: its jet is rough while it forms, so for its first
/// tens of milliseconds there is breath between its harmonics far over
/// what a steady note has, and by a tenth of a second the chiff is
/// gone (10 dB and more under where it was).
#[test]
fn a_flue_pipe_chiffs_for_its_first_tens_of_milliseconds() {
    for (which, rank) in [Rank::GEDACKT, Rank::PRINCIPAL, Rank::STRING]
        .iter()
        .enumerate()
    {
        let x = note(alone(*rank, 8.0), Press::Note, 60.0, 2.0, 2.0);
        let f = hz(60.0);
        // (What lies between the harmonics, against them, dB.)
        let rough = |from: f32, to: f32| {
            let s = span(&x, from, to);
            let tones: f32 = (1..=30).map(|k| tone(s, R, f * k as f32).powi(2)).sum();
            let between: f32 = (1..=30)
                .map(|k| tone(s, R, f * (k as f32 + 0.5)).powi(2))
                .sum();
            10.0 * (between / tones.max(1e-30)).log10()
        };
        let (chiff, later, steady) = (rough(0.015, 0.04), rough(0.1, 0.2), rough(1.0, 2.0));
        assert!(
            chiff > steady + 20.0 && chiff > later + 10.0,
            "{which}: {chiff} dB in its chiff, {later} at a tenth of a second, {steady} steady"
        );
    }
}

/// A stop that is in gives nothing, and speaks when it is drawn under a key
/// held down.
#[test]
fn a_stop_drawn_under_a_held_key_speaks() {
    let mut organ = Organ::new(R, Registration::ORGAN);
    organ.draw(&[0.0; crate::organ::STOPS]);
    organ.play(Press::Note, hz(48.0), 10 * R as u64);
    let none = take(R as usize, || organ.run());
    // (The flute alone, the sixth.)
    let mut levels = [0.0; crate::organ::STOPS];
    levels[5] = 1.0;
    organ.draw(&levels);
    let flute = take(R as usize, || organ.run());
    let steady = &flute[R as usize / 2..];
    assert!(rms(steady) > 20.0 * rms(&none[R as usize / 2..]));
    assert!(cents(steady, hz(48.0)).abs() < 4.0);
}

/// What is set for the whole organ is heard: the box shut is softer and
/// duller, the tremulant rocks, and nothing makes what is no number.
#[test]
fn the_loft_is_heard() {
    let with = |loft: Loft| {
        let mut organ = Organ::new(R, Registration::PADS);
        organ.loft(loft);
        organ.play(Press::Note, hz(60.0), 3 * R as u64);
        let x = take(2 * R as usize, || organ.run());
        super::assert_finite(&x);
        x
    };
    let plain = with(Loft::PLAIN);
    let shut = with(Loft {
        swell: 0.0,
        ..Loft::PLAIN
    });
    assert!(level(&shut, 1.0, 1.9) < level(&plain, 1.0, 1.9) - 8.0);
    let rocks = with(Loft {
        tremulant: 1.0,
        ..Loft::PLAIN
    });
    let sway = |x: &[f32]| {
        let each: Vec<f32> = (0..36)
            .map(|k| level(x, 1.0 + 0.025 * k as f32, 1.025 + 0.025 * k as f32))
            .collect();
        each.iter().copied().fold(f32::MIN, f32::max)
            - each.iter().copied().fold(f32::MAX, f32::min)
    };
    assert!(
        sway(&rocks) > sway(&plain) + 1.5,
        "{} {}",
        sway(&rocks),
        sway(&plain)
    );
    for end in [0.0, 100.0, f32::NAN] {
        let _ = with(Loft {
            swell: end,
            tremulant: end,
            speed: end,
            chiff: end,
            sag: end,
            air: end,
            knock: end,
        });
    }
}
