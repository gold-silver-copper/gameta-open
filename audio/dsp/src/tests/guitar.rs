//! The guitar chain: oversampling, the amp, the cab, a rig of both, and
//! the guitar that plays through them.

use super::*;
use crate::guitar::{STRINGS, rig};
use crate::*;

/// A guitar with no amp and one take: the strings themselves.
const CLEAN: GuitarPatch = GuitarPatch {
    voicing: None,
    double: 0.0,
    ..GuitarPatch::RHYTHM
};

/// A guitar played as a song's node plays it, the one way there is: each
/// note an occurrence of its own ([`Guitar::start`]), let go `hold`
/// samples after it is struck (its written `Off`, [`Guitar::release`]),
/// each take through a rig of the patch's voicing after it (none: dry), the
/// first take on the left and the second on the right.
struct Hand {
    guitar: Guitar,
    rigs: [Option<Rig>; 2],
    next: u64,
    /// Each note held, and the samples until its `Off`.
    due: Vec<(u64, u64)>,
}

impl Hand {
    fn new(rate: f32, patch: GuitarPatch, lowest: f32, seed: u32) -> Hand {
        let rig = patch.voicing.map(|v| rig(rate, v));
        Hand {
            rigs: [rig.clone(), rig],
            ..Hand::dry(rate, patch, lowest, seed)
        }
    }

    /// The same guitar heard with no rig after it: its strings as its
    /// pickup or its body hears them.
    fn dry(rate: f32, patch: GuitarPatch, lowest: f32, seed: u32) -> Hand {
        Hand {
            guitar: Guitar::for_node(rate, patch, lowest, seed, STRINGS),
            rigs: [None, None],
            next: 0,
            due: Vec::new(),
        }
    }

    /// A note picked (or slid to, `legato`): its occurrence.
    fn note(&mut self, hz: f32, vel: f32, hold: u64, legato: bool) -> u64 {
        self.start(Touch::Picked, hz, vel, hold, legato)
    }

    /// A note played with `touch`: its occurrence.
    fn play(&mut self, touch: Touch, hz: f32, vel: f32, hold: u64) -> u64 {
        self.start(touch, hz, vel, hold, false)
    }

    /// A note played with `touch` over `hold` samples (a bend's time, a
    /// palm's hint) and let go `held` samples on: its occurrence.
    fn play_for(&mut self, touch: Touch, hz: f32, vel: f32, (hold, held): (u64, u64)) -> u64 {
        self.next += 1;
        let owner = self.next;
        self.guitar.start(owner, touch, (hz, vel), hold, false, 0);
        self.due.push((owner, held.max(1)));
        owner
    }

    fn start(&mut self, touch: Touch, hz: f32, vel: f32, hold: u64, legato: bool) -> u64 {
        self.next += 1;
        let owner = self.next;
        self.guitar.start(owner, touch, (hz, vel), hold, legato, 0);
        self.due.push((owner, hold.max(1)));
        owner
    }

    /// Note `owner` let go now.
    fn release(&mut self, owner: u64) {
        self.guitar.release(owner);
        self.due.retain(|(o, _)| *o != owner);
    }

    /// One sample: left and right.
    fn run(&mut self) -> (f32, f32) {
        let ended: Vec<u64> = (self.due.iter())
            .filter(|(_, left)| *left == 0)
            .map(|(o, _)| *o)
            .collect();
        for owner in ended {
            self.release(owner);
        }
        let [a, b] = self.guitar.run_takes();
        for (_, left) in &mut self.due {
            *left -= 1;
        }
        let [ra, rb] = &mut self.rigs;
        let through = |rig: &mut Option<Rig>, x: f32| rig.as_mut().map_or(x, |r| r.run(x));
        (through(ra, a), through(rb, b))
    }

    fn level(&self) -> f32 {
        self.guitar.level()
    }

    fn patch(&self) -> &GuitarPatch {
        self.guitar.patch()
    }

    fn choke(&mut self) {
        self.guitar.choke();
        self.due.clear();
    }
}

fn play(guitar: &mut Hand, n: usize) -> (Vec<f32>, Vec<f32>) {
    take2(n, || guitar.run())
}

/// The amp's and the cab's parameters by name, as places in their values.
const GAIN: usize = Amp::GAIN.index() as usize;
const TIGHT: usize = Amp::TIGHT.index() as usize;
const BOOST: usize = Amp::BOOST.index() as usize;
const BASS: usize = Amp::BASS.index() as usize;
const MID: usize = Amp::MID.index() as usize;
const TREBLE: usize = Amp::TREBLE.index() as usize;
const PRESENCE: usize = Amp::PRESENCE.index() as usize;
const MASTER: usize = Amp::MASTER.index() as usize;
const LEVEL: usize = Amp::LEVEL.index() as usize;

/// An amp at `rate` set to its defaults as `knobs` changes them.
fn amp_at(rate: f32, knobs: impl FnOnce(&mut [f32; 9])) -> Amp {
    let mut v = [0.0f32; 9];
    for (x, p) in v.iter_mut().zip(Amp::TABLE.slice()) {
        *x = p.default;
    }
    knobs(&mut v);
    let mut amp = Amp::new(rate);
    amp.set(&v);
    amp
}

fn amp(knobs: impl FnOnce(&mut [f32; 9])) -> Amp {
    amp_at(RATE, knobs)
}

/// A cab set to `mic`, `cone` and `low`.
fn cab(mic: f32, cone: f32, low: f32) -> Cab {
    let mut cab = Cab::new(RATE);
    cab.set(&[mic, cone, low]);
    cab
}

/// Ten times louder, clipped at full scale: what aliases when it is not
/// oversampled.
#[derive(Clone, Debug, Default)]
struct Clipper;

impl Part for Clipper {
    type Frame = f32;
    const PARAMS: Table = Table::EMPTY;

    fn set(&mut self, _: &[f32]) {}

    fn run(&mut self, v: f32) -> f32 {
        (10.0 * v).clamp(-1.0, 1.0)
    }

    fn reset(&mut self) {}

    fn quiet(&self) -> bool {
        true
    }
}

#[test]
fn oversampling_keeps_the_sound_and_drops_what_would_fold_back() {
    // With nothing done at the high rate, what goes in comes out, late by
    // the resampler's whole frames.
    let mut over = Oversampled::<4, Identity<f32>>::new(Identity::default());
    let steady = take(500, || over.run(0.5));
    assert_near(steady[499], 0.5, 1.01);
    for (freq, least) in [
        (100.0, 0.99),
        (1000.0, 0.99),
        (4000.0, 0.99),
        (16000.0, 0.95),
    ] {
        let mut over = Oversampled::<4, Identity<f32>>::new(Identity::default());
        let y: Vec<f32> = sine(RATE, freq, 9600)
            .iter()
            .map(|v| over.run(*v))
            .collect();
        let passed = tone(&y[4800..], RATE, freq);
        assert!(
            passed > least && passed < 1.01,
            "{freq} Hz passed at {passed}"
        );
    }
    // A 5 kHz sine clipped hard: its 9th harmonic (45 kHz) folds to 3 kHz
    // at 48 kHz. Clipped at four times the rate, it is filtered out.
    let x = sine(RATE, 5000.0, 9600);
    let naive: Vec<f32> = x.iter().map(|v| Clipper.run(*v)).collect();
    let mut over = Oversampled::<4, Clipper>::new(Clipper);
    let clean: Vec<f32> = x.iter().map(|v| over.run(*v)).collect();
    assert!(tone(&naive, RATE, 3000.0) > 0.05);
    assert!(tone(&clean[4800..], RATE, 3000.0) < 0.1 * tone(&naive, RATE, 3000.0));
    // The note itself is still there.
    assert_near(
        tone(&clean[4800..], RATE, 5000.0),
        tone(&naive, RATE, 5000.0),
        1.1,
    );
}

#[test]
fn an_amp_distorts_within_its_level_whatever_its_knobs() {
    let mut rand = Rand::new(20);
    for rate in RATES {
        let mut amp = Amp::new(rate);
        // Nothing in, nothing out: no hum, no offset.
        assert!(take(1000, || amp.run(0.0)).iter().all(|v| *v == 0.0));
        let mut noise = White::new(4);
        let mut level = 0.5;
        for i in 0..40_000 {
            if i % 2000 == 0 {
                let v: Vec<f32> = Amp::TABLE
                    .slice()
                    .iter()
                    .map(|p| rand.in_(p.lo, p.hi))
                    .collect();
                level = v[LEVEL];
                amp.set(&v);
            }
            let size = if i % 4000 < 2000 { 1.0 } else { 100.0 };
            let y = amp.run(size * noise.sample());
            assert!(
                y.abs() <= level * 1.000_001,
                "sample {i}: {y} over level {level}"
            );
        }
    }
    // Setting the knobs again where they are changes nothing: the filters
    // keep their state.
    let x = sine(RATE, 196.0, 4800);
    let (mut a, mut b) = (Amp::new(RATE), Amp::new(RATE));
    let d = Amp::TABLE.defaults();
    assert!(x.iter().enumerate().all(|(i, v)| {
        if i % 100 == 0 {
            b.set(&d);
        }
        a.run(0.1 * v) == b.run(0.1 * v)
    }));
}

#[test]
fn more_gain_is_louder_and_richer_and_tight_cuts_the_lows_first() {
    let through = |gain: f32, tight: f32, freq: f32| {
        let mut amp = amp(|v| (v[GAIN], v[TIGHT]) = (gain, tight));
        let y: Vec<f32> = sine(RATE, freq, 19_200)
            .iter()
            .map(|v| amp.run(0.005 * v))
            .collect();
        y[9600..].to_vec()
    };
    // Clean at no gain: the note, hardly anything above it. Saturated at
    // full gain: louder, with strong harmonics.
    let (clean, driven) = (through(0.0, 0.5, 200.0), through(1.0, 0.5, 200.0));
    let harmonics = |x: &[f32]| {
        (2..8).map(|k| tone(x, RATE, 200.0 * k as f32)).sum::<f32>() / tone(x, RATE, 200.0)
    };
    assert!(harmonics(&clean) < 0.05, "{}", harmonics(&clean));
    assert!(harmonics(&driven) > 0.5, "{}", harmonics(&driven));
    assert!(rms(&driven) > 3.0 * rms(&clean));
    // Tight takes the low string down before the drive, more than a high one.
    let cut = |freq: f32| rms(&through(0.0, 1.0, freq)) / rms(&through(0.0, 0.0, freq));
    assert!(cut(60.0) < 0.3 && cut(60.0) < 0.3 * cut(2000.0));
}

/// Under full gain the power amp leaves the tone stack's work alone: a held
/// note keeps some crest on every distorted rig (a square wave has none; a
/// Marshall JVM keeps 7 dB, the loosest rig here 2.5), the mid knob still scoops, and the master all the way up squares it.
#[test]
fn the_power_amp_leaves_what_the_tone_stack_shaped() {
    let x: Vec<f32> = (0..24_000)
        .map(|i| {
            let t = i as f32 / RATE;
            (1..20).map(|k| (std::f32::consts::TAU * 110.0 * k as f32 * t).sin() / k as f32).sum::<f32>() * 0.3
        })
        .collect();
    let through = |v: Voicing| {
        let mut amp = Amp::new(RATE);
        amp.set(&v.values()[..9]);
        let y: Vec<f32> = x.iter().map(|s| amp.run(*s)).collect();
        y[12_000..].to_vec()
    };
    let crest = |y: &[f32]| 20.0 * (peak(y) / rms(y)).log10();
    for v in [
        Voicing::RHYTHM,
        Voicing::HEAVY,
        Voicing::LOW,
        Voicing::WIDE,
        Voicing::TIGHT,
        Voicing::LOOSE,
        Voicing::SCOOPED,
        Voicing::LEAD,
    ] {
        let (kept, flat) = (crest(&through(v)), crest(&through(Voicing { master: 1.0, ..v })));
        assert!(kept > 2.0 && kept > flat + 2.0, "{v:?}: {kept} dB, {flat} flat out");
    }
    let mids = |mid: f32| {
        let y = through(Voicing { mid, ..Voicing::SCOOPED });
        band(&y, 400.0, 900.0) / rms(&y)
    };
    assert!(mids(1.0) > 1.6 * mids(0.0), "{} {}", mids(1.0), mids(0.0));
}

/// The gain of `run` at `freq` Hz: a quiet sine through it, read once it
/// has settled.
fn response(mut run: impl FnMut(f32) -> f32, freq: f32) -> f32 {
    let y: Vec<f32> = sine(RATE, freq, 19_200).iter().map(|v| run(*v)).collect();
    tone(&y[9600..], RATE, freq)
}

#[test]
fn a_cab_is_a_speaker_in_a_box_not_a_wire() {
    let through = |mic: f32, cone: f32, low: f32, freq: f32| {
        let mut cab = cab(mic, cone, low);
        response(|x| cab.run(x), freq)
    };
    let db = |a: f32, b: f32| 20.0 * (a / b).log10();
    for mic in [0.0, 0.5, 1.0] {
        let at = |freq: f32| through(mic, 1.0, 90.0, freq);
        // Under the box it falls 12 dB an octave; at its resonance a bump,
        // never a boom over the mids.
        assert!(at(40.0) < 0.3 * at(150.0), "mic {mic}");
        let bump = [80.0, 90.0, 100.0, 120.0]
            .map(at)
            .into_iter()
            .fold(0.0, f32::max);
        let mids = [500.0, 1000.0, 2000.0, 3000.0].map(at).iter().sum::<f32>() / 4.0;
        assert!(db(bump, mids) < 3.0, "mic {mic}: {} dB", db(bump, mids));
        // The pick's 1.5 to 4 kHz is there; above 5 kHz it beams and
        // falls steeply: an octave over 5 kHz is 18 dB or more under 2 kHz.
        assert!(at(3000.0) > 0.6 * at(1000.0), "mic {mic}");
        assert!(db(at(2000.0), at(10_000.0)) > 18.0, "mic {mic}");
        assert!(db(at(2000.0), at(14_000.0)) > 30.0, "mic {mic}");
    }
    // On the cone's centre it is brighter than at its edge: a pair of
    // takes miked a little apart is a pair.
    assert!(through(1.0, 1.0, 90.0, 6000.0) > 1.5 * through(0.0, 1.0, 90.0, 6000.0));
    // The cone's upper-mid peak: all of it, none, or a dip.
    let (peak, flat, dip) = (
        through(0.5, 1.0, 90.0, 2400.0),
        through(0.5, 0.0, 90.0, 2400.0),
        through(0.5, -1.0, 90.0, 2400.0),
    );
    assert!(peak > 1.3 * flat && flat > 1.3 * dip);
    // A bass's big box goes down to its low string.
    assert!(through(0.5, 1.0, 45.0, 45.0) > 3.0 * through(0.5, 1.0, 110.0, 45.0));
    // Silence in, silence out.
    let mut cab = Cab::new(RATE);
    assert!(take(1000, || cab.run(0.0)).iter().all(|v| *v == 0.0));
}

/// A sample that is no number is silence to a string: what follows it is
/// heard as if it had not come. And a rate that is no rate builds an amp, a
/// cab and a string that sound.
#[test]
fn nonsense_in_is_silence_to_a_string_and_a_nonsense_rate_is_a_rate() {
    let x = sine(RATE, 110.0, 4800);
    for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        let mut string = KsString::new(RATE, 40.0, 110.0, 2.0, 0.9, 3);
        string.stiffen(1e-4);
        string.pulse(1.0, 0.13, 0.9);
        for _ in 0..100 {
            string.run(bad);
        }
        string.pick(bad, 0.1, 0.5);
        assert_finite(&take(4800, || string.run(0.0)));
        string.pulse(1.0, 0.13, 0.9);
        assert_finite(&take(4800, || {
            string.run(0.0);
            string.pickup(0.1)
        }));
    }
    for rate in [0.0, -44_100.0, f32::NAN, f32::INFINITY] {
        let (mut amp, mut cab) = (Amp::new(rate), Cab::new(rate));
        let y: Vec<f32> = x.iter().map(|s| cab.run(amp.run(0.3 * s))).collect();
        assert_finite(&y);
        assert!(rms(&y[2400..]) > 1e-3, "{rate}: silent");
        let mut string = KsString::new(rate, 40.0, 110.0, 2.0, 0.9, 3);
        string.stiffen(1e-4);
        string.pulse(1.0, 0.13, 0.9);
        let y = take(4800, || {
            string.run(0.0);
            string.pickup(0.1)
        });
        assert_finite(&y);
        assert!(rms(&y) > 1e-3, "{rate}: silent string");
    }
}

#[test]
fn a_rig_is_an_amp_into_a_cab_set_by_its_voicing() {
    let x = sine(RATE, 110.0, 9600);
    for v in [Voicing::RHYTHM, Voicing::HEAVY, Voicing::LOW, Voicing::LEAD] {
        let mut rig = crate::guitar::rig(RATE, v);
        let mut amp = amp(|a| {
            (a[GAIN], a[TIGHT], a[BASS], a[MID]) = (v.gain, v.tight, v.bass, v.mid);
            (a[TREBLE], a[PRESENCE], a[LEVEL]) = (v.treble, v.presence, v.level);
            a[MASTER] = v.master;
            a[BOOST] = v.boost;
        });
        let mut cab = cab(v.mic, v.cone, 45.0 + 90.0 * v.tight);
        let y: Vec<f32> = x.iter().map(|s| rig.run(0.3 * s)).collect();
        assert!(
            x.iter()
                .zip(&y)
                .all(|(s, y)| cab.run(amp.run(0.3 * s)) == *y)
        );
        // A distorted guitar: loud, bounded, no offset.
        assert_finite(&y);
        assert!(rms(&y[4800..]) > 0.05 && peak(&y) < 3.0 && mean(&y[4800..]).abs() < 0.01);
        // Voiced again mid-note it goes on without a jump; voiced
        // otherwise, it sounds otherwise.
        let mut twin = rig.clone();
        twin.set(&v.values());
        assert_eq!(rig.run(0.2), twin.run(0.2));
        twin.set(
            &Voicing {
                gain: 1.0,
                mid: 1.0,
                ..v
            }
            .values(),
        );
        let (a, b) = (take(2000, || rig.run(0.01)), take(2000, || twin.run(0.01)));
        assert!(a != b);
    }
}

fn a_clean_guitar_plays_the_note_and_rings_out_to_silence() {
    for rate in RATES {
        let mut guitar = Hand::new(rate, CLEAN, 40.0, 1);
        assert_eq!(*guitar.patch(), CLEAN);
        assert!(guitar.level() == 0.0 && play(&mut guitar, 100).0.iter().all(|v| *v == 0.0));
        let held = rate as usize / 2;
        guitar.note(196.0, 0.9, held as u64, false);
        let (l, r) = play(&mut guitar, held);
        // One take sits in the middle.
        assert_eq!(l, r);
        assert_finite(&l);
        assert!(peak(&l) > 0.1 && peak(&l) < 2.0);
        let found = loudest(&l[..held / 2], rate, 180.0, 212.0);
        assert!(
            (found - 196.0).abs() < 1.5,
            "196 Hz sounded at {found} at {rate}"
        );
        // Held, it rings (3 s): still there half a second on.
        assert!(guitar.level() > 0.001);
        // The hand lets go: damped, then nothing at all.
        let (tail, _) = play(&mut guitar, 4 * held);
        assert!(rms(&tail[held / 2..held]) < 0.01 * rms(&l[held / 2..]));
        assert!(guitar.level() < 1e-6 && tail[3 * held..].iter().all(|v| *v == 0.0));
    }
}

fn short_notes_are_palm_muted() {
    // Held just under and just over the patch's 0.2 s, heard while both
    // are still held: the muted one is softer and dies much sooner.
    let hear = |hold: u64| {
        let mut guitar = Hand::new(RATE, CLEAN, 40.0, 1);
        guitar.note(110.0, 1.0, hold, false);
        play(&mut guitar, 8000).0
    };
    let (muted, open) = (hear(9000), hear(10_000));
    assert!(peak(&muted[..1000]) < 0.9 * peak(&open[..1000]));
    assert!(rms(&muted[4000..]) < 0.2 * rms(&open[4000..]));
    // Darker too: less of it up high.
    let top = |x: &[f32]| {
        let mut hp = Biquad::highpass(RATE, 6000.0, 0.7);
        rms(&x[..2000].iter().map(|v| hp.run(*v)).collect::<Vec<_>>()) / rms(&x[..2000])
    };
    assert!(top(&muted) < top(&open));
}

fn two_takes_differ_one_a_side() {
    let hear = |patch: GuitarPatch| {
        let mut guitar = Hand::new(RATE, patch, 40.0, 2);
        guitar.note(146.8, 0.9, 20_000, false);
        play(&mut guitar, 24_000)
    };
    let onset = |x: &[f32]| x.iter().position(|v| v.abs() > 1e-6).unwrap();
    // Hard apart: each side is one take, the second late (7 ms, give or
    // take a third) and a few cents off.
    let wide = GuitarPatch {
        double: 12.0,
        ..CLEAN
    };
    let (l, r) = hear(wide);
    let late = (onset(&r) - onset(&l)) as f32 / RATE;
    assert!(
        late > 0.007 * 0.69 && late < 0.007 * 1.31,
        "the second take is {late} s late"
    );
    let (a, b) = (
        loudest(&l[2400..], RATE, 140.0, 153.0),
        loudest(&r[2400..], RATE, 140.0, 153.0),
    );
    let cents = 1200.0 * (b / a).log2();
    assert!(
        (cents - 12.0).abs() < 4.0,
        "the takes are {cents} cents apart"
    );
    // With no second take there is one, the same on both sides.
    let (l, r) = hear(GuitarPatch {
        double: 0.0,
        ..wide
    });
    assert_eq!(l, r);
    // Through rigs: each take has its own amp, so the sides still differ.
    let (l, r) = hear(GuitarPatch::RHYTHM);
    assert!(l != r && rms(&l) > 0.01 && rms(&r) > 0.01);
}

fn chords_strum_octaves_double_and_a_new_strike_chokes_the_last() {
    // Notes struck in the same sample strum: low string first, each
    // `strum` after the last, and all of them sound.
    let mut guitar = Hand::new(
        RATE,
        GuitarPatch {
            strum: 0.01,
            ..CLEAN
        },
        40.0,
        3,
    );
    for hz in [110.0, 164.8, 220.0] {
        guitar.note(hz, 0.9, 48_000, false);
    }
    let mut levels = Vec::new();
    let (l, _) = take2(24_000, || {
        levels.push(guitar.level());
        guitar.run()
    });
    assert!(
        levels[1] > 0.8 && levels[1] < 1.0,
        "one string is picked at once: {}",
        levels[1]
    );
    assert!(levels[470] < 1.0 && levels[490] > 1.3 && levels[950] < 2.0 && levels[970] > 2.0);
    for hz in [110.0, 164.8, 220.0] {
        assert!((loudest(&l, RATE, hz * 0.96, hz * 1.04) - hz).abs() < 1.0);
        assert!(tone(&l, RATE, hz) > 0.01);
    }
    // More notes than strings: the oldest give way, nothing breaks.
    for i in 0..30 {
        guitar.note(80.0 + 17.0 * i as f32, 0.9, 10_000, false);
    }
    let (l, _) = play(&mut guitar, 30_000);
    assert_finite(&l);
    assert!(peak(&l) < 8.0 && guitar.level() <= 8.5);
    // An octave string: a second string an octave up, at its level (picked
    // as much harder as any string off a body that high: its register).
    let octave = 0.5 * crate::guitar::register(220.0) / crate::guitar::register(110.0);
    let level = |patch: GuitarPatch| {
        let mut guitar = Hand::new(RATE, patch, 40.0, 3);
        guitar.note(110.0, 0.8, 48_000, false);
        guitar.run();
        guitar.level()
    };
    assert_near(level(CLEAN), 0.8, 1.01);
    assert_near(
        level(GuitarPatch {
            octave: 0.5,
            ..CLEAN
        }),
        0.8 * (1.0 + octave),
        1.01,
    );
    assert_near(
        level(GuitarPatch {
            octave: 0.5,
            double: 5.0,
            late: 0.0,
            ..CLEAN
        }),
        0.8 * 2.0 * (1.0 + octave),
        1.01,
    );
    // With `choke`, a new strike stops what the last left ringing; without,
    // each note rings out its hold. The same note struck again re-picks
    // its string either way.
    let after = |choke: bool, second: f32| {
        let mut guitar = Hand::new(RATE, GuitarPatch { choke, ..CLEAN }, 40.0, 3);
        guitar.note(110.0, 0.9, 96_000, false);
        play(&mut guitar, 4800);
        guitar.note(second, 0.9, 96_000, false);
        let (l, _) = play(&mut guitar, 24_000);
        (tone(&l[9600..], RATE, 110.0), guitar.level())
    };
    assert!(after(true, 185.0).0 < 0.1 * after(false, 185.0).0);
    assert!(after(false, 185.0).1 > 1.5 * after(true, 185.0).1);
    assert_near(after(false, 110.0).1, after(true, 110.0).1, 1.01);
}

fn a_stop_silences_every_string() {
    for patch in [
        CLEAN,
        GuitarPatch {
            voicing: Some(Voicing::LOW),
            octave: 0.4,
            ..GuitarPatch::RHYTHM
        },
    ] {
        let mut guitar = Hand::new(RATE, patch, 30.0, 4);
        for hz in [41.2, 61.7, 82.4] {
            guitar.note(hz, 1.0, 480_000, false);
        }
        let (l, r) = play(&mut guitar, 24_000);
        assert_finite(&l);
        assert_finite(&r);
        assert!(rms(&l) > 0.01 && peak(&l) < 4.0 && peak(&r) < 4.0);
        // Strings waiting to be picked (the strum, the late take) are
        // stopped too.
        guitar.note(55.0, 1.0, 480_000, false);
        guitar.choke();
        let (l, r) = play(&mut guitar, 96_000);
        assert!(guitar.level() < 1e-4);
        assert!(
            l[68_000..].iter().chain(&r[68_000..]).all(|v| *v == 0.0),
            "it never rests"
        );
        // And it plays again afterwards.
        guitar.note(82.4, 1.0, 10_000, false);
        assert!(rms(&play(&mut guitar, 10_000).0) > 0.01);
    }
}

fn a_held_note_can_slide_tremolo_and_wobble() {
    // Legato with a glide: the held string slides to the new note instead
    // of a second string being picked.
    let glide = GuitarPatch {
        glide: 0.03,
        double: 3.0,
        ..CLEAN
    };
    let mut guitar = Hand::new(RATE, glide, 40.0, 5);
    guitar.note(110.0, 0.9, 96_000, false);
    play(&mut guitar, 9600);
    let before = guitar.level();
    guitar.note(146.8, 0.9, 96_000, true);
    guitar.run();
    assert!(guitar.level() <= before * 1.05, "a slide picks nothing");
    let (l, _) = play(&mut guitar, 24_000);
    assert!((loudest(&l[9600..], RATE, 100.0, 160.0) - 146.8).abs() < 1.5);
    // With nothing held, or no glide, a legato note is just a note.
    let mut guitar = Hand::new(RATE, glide, 40.0, 5);
    guitar.note(146.8, 0.9, 96_000, true);
    guitar.run();
    assert!(guitar.level() > 0.5);
    let mut guitar = Hand::new(RATE, CLEAN, 40.0, 5);
    guitar.note(110.0, 0.9, 96_000, false);
    play(&mut guitar, 9600);
    let before = guitar.level();
    guitar.note(146.8, 0.9, 96_000, true);
    guitar.run();
    assert!(guitar.level() > before + 0.5);

    // Tremolo picking keeps a short string sounding for as long as held.
    let level_after_a_second = |touch: Touch| {
        let mut guitar = Hand::new(RATE, GuitarPatch { ring: 0.3, ..CLEAN }, 40.0, 5);
        guitar.play(touch, 196.0, 1.0, 96_000);
        play(&mut guitar, 43_000);
        // (At its loudest in the tenth of a second after: a stroke's
        // worth.)
        let levels = (0..4800).map(|_| {
            guitar.run();
            guitar.level()
        });
        levels.fold(0.0f32, f32::max)
    };
    assert!(level_after_a_second(Touch::Picked) < 0.05);
    assert!(level_after_a_second(Touch::Tremolo) > 0.4);

    // Vibrato comes in after a third of a second held, and stays within
    // its depth of the note.
    let hear = |vibrato: (f32, f32)| {
        let mut guitar = Hand::new(RATE, GuitarPatch { vibrato, ..CLEAN }, 40.0, 5);
        guitar.note(440.0, 1.0, 96_000, false);
        play(&mut guitar, 96_000).0
    };
    let (plain, wobbly) = (hear((0.0, 0.0)), hear((6.0, 0.5)));
    assert_eq!(plain[..16_000], wobbly[..16_000]);
    assert!(plain[48_000..] != wobbly[48_000..]);
    assert_finite(&wobbly);
    let pitches: Vec<f32> = wobbly[48_000..]
        .chunks(1920)
        .map(|w| loudest(w, RATE, 400.0, 480.0))
        .collect();
    let (low, high) = pitches
        .iter()
        .fold((f32::MAX, 0.0f32), |(l, h), p| (l.min(*p), h.max(*p)));
    let depth = 440.0 * (2f32.powf(0.5 / 12.0) - 1.0);
    assert!(
        low > 440.0 - 1.3 * depth && high < 440.0 + 1.3 * depth,
        "it wobbles from {low} to {high}"
    );
    assert!(
        high - low > 0.5 * depth,
        "it barely wobbles: {low} to {high}"
    );
}

fn a_seed_is_a_take() {
    let hear = |seed: u32| {
        let mut guitar = Hand::new(RATE, GuitarPatch::RHYTHM, 40.0, seed);
        guitar.note(82.4, 0.3, 48_000, false);
        play(&mut guitar, 12_000).0
    };
    // The same seed is the same take; another is another.
    assert_eq!(hear(1), hear(1));
    assert!(hear(2) != hear(1));
}

/// "Each knob moves what the others do": a passive stack, not three
/// filters. A quiet sine through a clean amp (gain 0, nothing cut).
#[test]
fn the_tone_stacks_knobs_move_each_other_and_level_scales_the_lot() {
    let at = |bass: f32, mid: f32, treble: f32, freq: f32| {
        let mut amp = amp(|a| {
            (a[GAIN], a[TIGHT], a[PRESENCE]) = (0.0, 0.0, 0.0);
            (a[BASS], a[MID], a[TREBLE]) = (bass, mid, treble);
        });
        response(|x| amp.run(0.001 * x), freq)
    };
    let db = |a: f32, b: f32| 20.0 * (a / b).log10();
    // Each knob does its own: bass at 60 Hz, mid at 700, treble at 5 kHz.
    assert!(db(at(1.0, 0.5, 0.5, 60.0), at(0.0, 0.5, 0.5, 60.0)) > 4.0);
    assert!(db(at(0.5, 1.0, 0.5, 700.0), at(0.5, 0.0, 0.5, 700.0)) > 6.0);
    assert!(db(at(0.5, 0.5, 1.0, 5000.0), at(0.5, 0.5, 0.0, 5000.0)) > 6.0);
    // And the mid moves the bass's and the treble's bands too (three
    // shelves would leave them where they were), and the treble the
    // mids.
    assert!(db(at(0.5, 1.0, 0.5, 4000.0), at(0.5, 0.0, 0.5, 4000.0)) > 2.0);
    assert!(db(at(0.5, 1.0, 0.5, 200.0), at(0.5, 0.0, 0.5, 200.0)).abs() > 0.3);
    assert!(db(at(0.5, 0.5, 1.0, 800.0), at(0.5, 0.5, 0.0, 800.0)) > 1.0);
    // The mid sets how deep the notch between bass and treble is, and the
    // bass where it is.
    let notch = |bass: f32, mid: f32| {
        let freqs: Vec<f32> = (0..=32).map(|k| 60.0 * 2f32.powf(k as f32 / 6.0)).collect();
        let gains: Vec<f32> = freqs.iter().map(|f| at(bass, mid, 0.5, *f)).collect();
        let deepest = gains.iter().copied().fold(f32::MAX, f32::min);
        let k = gains.iter().position(|g| *g == deepest).unwrap();
        let rim = gains[0].max(gains[32]);
        (freqs[k], db(rim, deepest))
    };
    // (Where it is, Hz, and how deep, dB.)
    let (scooped, full) = (notch(0.5, 0.0), notch(0.5, 1.0));
    assert!(
        scooped.1 > full.1 + 4.0 && scooped.0 > 1.2 * full.0,
        "{scooped:?} {full:?}"
    );
    let (low, high) = (notch(0.0, 0.3), notch(1.0, 0.3));
    assert!(high.1 > low.1 + 3.0, "{low:?} {high:?}");
    // And `level` scales the lot.
    let level = |level: f32| {
        let mut amp = amp(|a| a[LEVEL] = level);
        sine(RATE, 200.0, 2400)
            .iter()
            .map(|v| amp.run(0.1 * v))
            .collect::<Vec<f32>>()
    };
    let (half, full) = (level(0.25), level(0.5));
    assert!(
        rms(&full) > 0.05
            && half
                .iter()
                .zip(&full)
                .all(|(h, f)| (2.0 * h - f).abs() < 1e-6)
    );
}

fn a_patch_sets_the_tone_the_ring_and_the_level() {
    let play_note = |patch: GuitarPatch| {
        let mut guitar = Hand::new(RATE, patch, 40.0, 1);
        guitar.note(110.0, 0.9, 96_000, false);
        let x = play(&mut guitar, 36_000).0;
        (x, guitar.level())
    };
    // `bright`: a dull guitar has far less above 2 kHz than a bright one.
    let top = |x: &[f32]| {
        let mut hp = Biquad::highpass(RATE, 2000.0, 0.7);
        rms(&x[..9600].iter().map(|v| hp.run(*v)).collect::<Vec<_>>()) / rms(&x[..9600])
    };
    let (dull, bright) = (
        play_note(GuitarPatch {
            bright: 0.0,
            ..CLEAN
        })
        .0,
        play_note(GuitarPatch {
            bright: 1.0,
            ..CLEAN
        })
        .0,
    );
    assert!(
        top(&bright) > 3.0 * top(&dull),
        "{} and {}",
        top(&bright),
        top(&dull)
    );
    // `ring`: the seconds an open note rings. Three quarters of a second
    // in, a string that rings a quarter second has long gone, and one that
    // rings three seconds has not.
    let (short, long) = (
        play_note(GuitarPatch {
            ring: 0.25,
            ..CLEAN
        })
        .1,
        play_note(CLEAN).1,
    );
    assert!(short < 1e-4 && long > 0.001, "{short} and {long}");
    // `gain`: twice is twice, sample for sample.
    let (one, two) = (
        play_note(CLEAN).0,
        play_note(GuitarPatch { gain: 2.0, ..CLEAN }).0,
    );
    assert!(
        rms(&one) > 0.01
            && one
                .iter()
                .zip(&two)
                .all(|(a, b)| (2.0 * a - b).abs() < 1e-5)
    );
}

fn a_doubled_rhythm_guitar_is_wide() {
    // Two takes that differ don't sum to the middle: what the sides do
    // not share is within 10 dB of what they share.
    let mut guitar = Hand::new(RATE, GuitarPatch::RHYTHM, 30.0, 4);
    let (mut mid, mut side) = (Vec::new(), Vec::new());
    for i in 0..48_000 {
        if i % 12_000 == 0 {
            for note in [40.0, 47.0, 52.0] {
                guitar.note(hz(note), 0.9, 4800, false);
            }
        }
        let (l, r) = guitar.run();
        mid.push(l + r);
        side.push(l - r);
    }
    assert_finite(&mid);
    assert!(
        rms(&mid) > 0.05 && rms(&side) > 0.316 * rms(&mid),
        "side {} mid {}",
        rms(&side),
        rms(&mid)
    );
}

fn a_note_let_go_stops_whenever_it_is_let_go() {
    let energy = |x: &[f32]| x.iter().map(|v| v * v).sum::<f32>();
    // A palm mute against an open note, half a second on: 30 dB down or more.
    let hear = |patch: GuitarPatch, hold: u64, n: usize| {
        let mut guitar = Hand::new(RATE, patch, 30.0, 6);
        guitar.note(110.0, 0.9, hold, false);
        play(&mut guitar, n).0
    };
    let (muted, open) = (hear(CLEAN, 4800, 48_000), hear(CLEAN, 96_000, 48_000));
    assert!(energy(&muted[24_000..]) < 1e-3 * energy(&open[24_000..]));
    // Let go on the very sample a vibrato retune falls on (every 32nd),
    // the string is still damped: the retune does not bring its ring back.
    let wobbly = GuitarPatch {
        palm: 0.0,
        vibrato: (5.0, 0.3),
        ring: 6.0,
        ..CLEAN
    };
    for hold in [3199, 3200, 3201, 3232] {
        let x = hear(wobbly, hold, 28_000);
        assert!(
            energy(&x[24_000..27_000]) < 1e-4 * energy(&x[..3000]),
            "held {hold} samples"
        );
    }
    // Picked and let go at once, a note still sounds: a fresh pick is
    // never skipped as rung out.
    let x = hear(CLEAN, 1, 2400);
    assert!(energy(&x) > 0.1, "{}", energy(&x));
}

/// How loud `x` is in `low..high` Hz, as an amplitude.
fn band(x: &[f32], low: f32, high: f32) -> f32 {
    crate::measure::band_power(x, RATE, 2048, 512, &[(low, high)])[0].sqrt()
}

/// "A pulse as wide as the pick is far from the bridge": no harmonic
/// where the pick sits on a node, and the rest falling away above
/// 1 / (2 position), as a plucked string's speed does (a noise burst is
/// level all the way up). Whatever the seed.
#[test]
fn a_pickup_hears_a_pick_as_a_pulse() {
    for seed in 1..=6 {
        let mut string = KsString::new(RATE, 40.0, 100.0, 6.0, 1.0, seed);
        string.pulse(1.0, 0.25, 1.0);
        let x = take(RATE as usize / 2, || string.run(0.0));
        assert_finite(&x);
        let harmonic = |n: usize| tone(&x, RATE, 100.0 * n as f32);
        // Picked a quarter of the way along: no fourth harmonic, no eighth.
        for node in [4, 8] {
            assert!(
                harmonic(node) < 0.1 * harmonic(node - 1),
                "seed {seed}: harmonic {node} is {} of the one under it",
                harmonic(node) / harmonic(node - 1)
            );
        }
        // Six dB an octave: the harmonics round the 22nd are about a
        // tenth of the first three.
        let low = (1..=3).map(harmonic).sum::<f32>() / 3.0;
        let high = [21, 22, 23].map(harmonic).iter().sum::<f32>() / 3.0;
        assert!(
            high < 0.25 * low && high > 0.02 * low,
            "seed {seed}: the top is {} of the bottom",
            high / low
        );
        // No two picks are the same pick.
        let mut other = KsString::new(RATE, 40.0, 100.0, 6.0, 1.0, seed + 100);
        other.pulse(1.0, 0.25, 1.0);
        assert!(take(1000, || other.run(0.0)) != x[..1000]);
    }
    // A pick of nothing, or of nonsense, is silence or a note: never a NaN.
    let mut string = KsString::new(RATE, 40.0, 100.0, 1.0, 0.5, 1);
    string.pulse(0.0, 0.1, 0.5);
    assert!(take(1000, || string.run(0.0)).iter().all(|v| *v == 0.0));
    for (amp, at, hard) in [
        (f32::NAN, 0.1, 0.5),
        (1.0, f32::NAN, f32::NAN),
        (1.0, -3.0, 9.0),
    ] {
        string.pulse(amp, at, hard);
        assert_finite(&take(1000, || string.run(0.0)));
    }
}

/// A string wears off its top: so many dB a second at 1 kHz whatever the note,
/// four times as many at 2 kHz, next to nothing of the lows, and in tune.
#[test]
fn a_string_loses_the_more_the_higher_and_as_much_on_every_note() {
    for freq in [41.2f32, 55.0, 110.0, 196.0] {
        let ring = |db: f32| {
            let mut string = KsString::new(RATE, 40.0, freq, 9.0, 1.0, 3);
            string.wear(db);
            // (No partial asked for stands on a node of 0.07.)
            string.pulse(1.0, 0.07, 0.9);
            take(RATE as usize, || string.run(0.0))
        };
        let (plain, worn) = (ring(0.0), ring(8.0));
        assert_finite(&worn);
        let half = RATE as usize / 2;
        // (What half a second takes of the partial next to `hz`, beside what
        // it takes of a string that wears nothing.)
        let lost = |hz: f32| {
            let near = freq * (hz / freq).round();
            let fall = |x: &[f32]| tone(&x[..half / 2], RATE, near) / tone(&x[half..half + half / 2], RATE, near);
            40.0 * (fall(&worn) / fall(&plain)).log10() * (near / hz).powi(-2)
        };
        let (low, one, two) = (lost(2.0 * freq), lost(1000.0), lost(2000.0));
        assert!((6.0..10.0).contains(&one), "{freq}: {one} dB a second at 1 kHz");
        assert!((20.0..38.0).contains(&two), "{freq}: {two} at 2 kHz");
        assert!(low < 3.0, "{freq}: {low} at its octave");
        let heard = loudest(&worn, RATE, 0.95 * freq, 1.05 * freq);
        assert!((heard / freq - 1.0).abs() < 0.003, "{freq} sounds {heard}");
    }
}

/// A plectrum rounds what it lets go, a soft one more than a hard one; the
/// low partials are the plain pulse's, and the wave closes on itself.
#[test]
fn a_plectrum_slips_off_and_a_soft_one_slower() {
    for freq in [82.4, 330.0] {
        let started = std::cell::Cell::new(0.0f32);
        let tops = |go: &dyn Fn(&mut KsString)| {
            let mut string = KsString::new(RATE, 40.0, freq, 6.0, 1.0, 3);
            go(&mut string);
            let x = take(9600, || string.run(0.0));
            assert_finite(&x);
            let steepest = x.windows(2).fold(0.0f32, |m, w| m.max((w[1] - w[0]).abs()));
            started.set(x[0].abs() / steepest);
            band(&x, 2000.0, 5000.0) / band(&x, 60.0, 700.0)
        };
        let pulse = tops(&|s| s.pulse(1.0, 0.1, 0.9));
        let [hard, soft] =
            [0.9, 0.4].map(|h| tops(&move |s: &mut KsString| s.plectrum(1.0, 0.1, h, 1.0, false)));
        // From rest it starts from rest: its first sample is no greater a
        // step than any in the wave (the soft one, heard last).
        assert!(started.get() <= 1.0, "starts at {}", started.get());
        assert!(hard < 0.8 * pulse && soft < 0.6 * hard, "{pulse} {hard} {soft}");
    }
    // Nonsense is no NaN.
    let mut string = KsString::new(RATE, 40.0, 100.0, 1.0, 0.5, 1);
    string.plectrum(1.0, f32::NAN, f32::NAN, 1.0, false);
    assert_finite(&take(1000, || string.run(0.0)));
}

/// What the coils put on a string hear is, to the bit, the mean of what a
/// pickup at each place hears, however the string is retuned under them, and
/// on one put back as it was made.
#[test]
fn coils_on_a_string_hear_what_a_pickup_there_would() {
    let places = [0.05, 0.08];
    let mut string = KsString::new(RATE, 40.0, 110.0, 6.0, 0.9, 3);
    string.listen(places);
    let made = string.clone();
    for round in 0..2 {
        string.pulse(1.0, 0.11, 0.9);
        for i in 0..24_000 {
            match i {
                3_000 => string.stiffen(1e-4),
                6_000 => string.palm_on(Some(900.0)),
                9_000 => string.palm_on(None),
                12_000 => string.set_bright(0.4),
                15_000 => string.damp(1.0),
                16_000 => string.tune(f32::NAN, 1.0),
                17_000.. if i % 32 == 0 => string.retune(30.0 + 0.4 * (i - 17_000) as f32),
                _ => {}
            }
            string.run(0.0);
            let [a, b] = places.map(|at| string.pickup(at));
            assert_eq!(string.heard().to_bits(), (0.5 * (a + b)).to_bits(), "{round}: {i}");
        }
        string.restore(&made);
    }
}

/// "The top of the note is gone in a few passes and its low partials ring
/// on, in tune": on low strings and middle ones, a heavy palm and a light.
#[test]
fn a_palm_takes_the_top_of_a_note_first_and_leaves_it_in_tune() {
    for freq in [41.2, 110.0] {
        for palm in [250.0, 800.0] {
            let ring = |palm: Option<f32>| {
                let mut string = KsString::new(RATE, 30.0, freq, 3.0, 0.9, 3);
                string.palm(palm);
                string.pulse(1.0, 0.12, 0.9);
                take(RATE as usize / 2, || string.run(0.0))
            };
            let (open, muted) = (ring(None), ring(Some(palm)));
            assert_finite(&muted);
            let at = |ms: usize| ms * RATE as usize / 1000;
            // Struck, both have their top; a tenth of a second on, the
            // muted one has lost at least 20 dB of it and the open one
            // has not, while under 250 Hz the muted one still rings.
            let top = |x: &[f32], from: usize| band(&x[at(from)..at(from + 50)], 1500.0, 8000.0);
            let low = |x: &[f32], from: usize| band(&x[at(from)..at(from + 50)], 30.0, 250.0);
            assert!(
                top(&muted, 100) < 0.1 * top(&muted, 0),
                "{freq} Hz under {palm}: the top fell to {}",
                top(&muted, 100) / top(&muted, 0)
            );
            assert!(top(&open, 100) > 0.5 * top(&open, 0));
            assert!(
                low(&muted, 100) > 0.3 * low(&muted, 0),
                "{freq} Hz under {palm}: the bottom fell to {}",
                low(&muted, 100) / low(&muted, 0)
            );
            // In tune: its fundamental within a third of a percent (the
            // partials above go a little sharp, as under a real palm).
            let heard = loudest(&muted[..at(250)], RATE, 0.95 * freq, 1.05 * freq);
            assert!(
                (heard / freq - 1.0).abs() < 0.0035,
                "{freq} Hz under {palm} sounds {heard}"
            );
            let second = loudest(&muted[..at(250)], RATE, 1.9 * freq, 2.1 * freq);
            assert!((second / (2.0 * freq) - 1.0).abs() < 0.01);
        }
    }
    // The hand lifted, the string is as it was.
    let mut string = KsString::new(RATE, 30.0, 82.4, 3.0, 0.9, 3);
    let mut twin = string.clone();
    string.palm(Some(300.0));
    string.palm(None);
    string.pulse(1.0, 0.12, 0.9);
    twin.pulse(1.0, 0.12, 0.9);
    assert_eq!(take(4800, || string.run(0.0)), take(4800, || twin.run(0.0)));
    // A palm of nonsense is no palm; none of it is a NaN.
    for hz in [f32::NAN, -5.0, 0.0, 1e9] {
        string.palm(Some(hz));
        string.pulse(1.0, 0.12, 0.9);
        assert_finite(&take(4800, || string.run(0.0)));
    }
}

/// An overdrive pedal in front of the amp lifts what is over its corner
/// (720 Hz) so many dB above the rest, 6 dB an octave: the pick's top by
/// nearly all of it, a low string's fundamental by next to none. With no
/// pedal nothing is lifted. And into the drive, a muted low string keeps
/// its edge against its low end: the pedal's rig has more at 2 to 5 kHz
/// against 40 to 200 Hz than the same rig with none, on every low string.
fn a_pedal_in_front_lifts_the_pick_over_the_low_end_before_the_drive() {
    let through = |boost: f32, freq: f32| {
        let mut amp = amp(|a| (a[GAIN], a[TIGHT], a[BOOST]) = (0.0, 0.0, boost));
        let y: Vec<f32> = sine(RATE, freq, 19_200)
            .iter()
            .map(|v| amp.run(0.002 * v))
            .collect();
        rms(&y[9600..])
    };
    let lift = |boost: f32, freq: f32| through(boost, freq) / through(0.0, freq);
    assert!(lift(12.0, 60.0) < 1.2, "{}", lift(12.0, 60.0));
    assert!(
        (3.4..4.1).contains(&lift(12.0, 5000.0)),
        "{}",
        lift(12.0, 5000.0)
    );
    assert!(lift(6.0, 5000.0) > 1.7 && lift(6.0, 5000.0) < lift(12.0, 5000.0));
    for freq in [41.2, 46.25, 61.7] {
        let edge = |boost: f32| {
            let patch = GuitarPatch {
                voicing: Some(Voicing {
                    boost,
                    ..Voicing::HEAVY
                }),
                pickup: true,
                double: 0.0,
                palm: 0.22,
                ..GuitarPatch::RHYTHM
            };
            let mut guitar = Hand::new(RATE, patch, 30.0, 9);
            let step = RATE as usize / 5;
            let mut x = Vec::new();
            for _ in 0..8 {
                guitar.note(freq, 0.9, (step as f32 * 0.6) as u64, false);
                x.extend(take(step, || guitar.run().0));
            }
            assert_finite(&x);
            band(&x, 2000.0, 5000.0) / band(&x, 40.0, 200.0)
        };
        let (with, without) = (edge(12.0), edge(0.0));
        assert!(
            with > 1.25 * without,
            "{freq} Hz: {with} with the pedal, {without} without"
        );
    }
}

/// A palm-muted chug is over before the next one, at any tempo the riffs
/// are written at: sixteenths at 90 to 140 beats a minute, each held 0.6
/// of its step, on every rhythm rig and every low string; the level just
/// before a stroke is 20 dB or more under the stroke before it, both read
/// where they arrive, the rig's latency late. (The loose rig is left out:
/// slow to stop is what it is.)
fn a_chug_is_over_before_the_next_on_every_rhythm_rig() {
    let rigs = [
        ("rhythm", Voicing::RHYTHM),
        ("heavy", Voicing::HEAVY),
        ("low", Voicing::LOW),
        ("tight", Voicing::TIGHT),
        ("scooped", Voicing::SCOOPED),
    ];
    for (name, voicing) in rigs {
        for bpm in [90.0, 115.0, 140.0] {
            for freq in [41.2, 46.25, 61.7] {
                let patch = GuitarPatch {
                    voicing: Some(voicing),
                    pickup: true,
                    double: 0.0,
                    palm: 0.22,
                    ..GuitarPatch::RHYTHM
                };
                let mut guitar = Hand::new(RATE, patch, 30.0, 9);
                let step = (15.0 / bpm * RATE) as usize;
                let window = RATE as usize / 200;
                let mut x = Vec::new();
                for _ in 0..8 {
                    guitar.note(freq, 0.9, (step as f32 * 0.6) as u64, false);
                    x.extend(take(step, || guitar.run().0));
                }
                assert_finite(&x);
                // (The strokes as they arrive: the rig's latency late.)
                let x = &x[<Rig as Part>::LATENCY..];
                for stroke in x.chunks_exact(step).skip(2) {
                    let loud = stroke.chunks(window).map(rms).fold(0.0f32, f32::max);
                    let last = rms(&stroke[step - window..]);
                    assert!(
                        last < 0.1 * loud,
                        "{name} at {bpm} on {freq} Hz: {} dB between strokes",
                        20.0 * (loud / last).log10()
                    );
                }
            }
        }
    }
}

fn a_dead_stroke_is_a_pick_and_no_note() {
    // The same stroke held and dead, on a clean guitar and on a rig heard
    // by a pickup: the pick is there, and nothing rings after it.
    let rig = GuitarPatch {
        pickup: true,
        double: 0.0,
        ..GuitarPatch::RHYTHM
    };
    for patch in [CLEAN, rig] {
        let hear = |touch: Touch| {
            let mut guitar = Hand::new(RATE, patch, 40.0, 3);
            guitar.play(touch, 82.4, 0.9, 24_000);
            play(&mut guitar, 24_000).0
        };
        let (open, dead) = (hear(Touch::Picked), hear(Touch::Dead));
        assert_finite(&dead);
        assert!(peak(&dead[..2400]) > 0.3 * peak(&open[..2400]));
        // A tenth of a second on, the open note rings and the dead one
        // is gone, though both are written as long.
        assert!(rms(&dead[4800..9600]) < 0.01 * rms(&open[4800..9600]));
    }
}

fn a_harmonic_rings_what_stands_still_under_the_finger() {
    // A harmonic at 440: the string two octaves under (110), touched a
    // quarter of the way along. 440 and its multiples ring; 110, 220 and
    // 330 move where the finger is and are gone.
    let hear = |touch: Touch, hz: f32| {
        let mut guitar = Hand::new(RATE, CLEAN, 40.0, 4);
        guitar.play(touch, hz, 0.9, 48_000);
        play(&mut guitar, 24_000).0
    };
    let (harmonic, open) = (hear(Touch::Harmonic, 440.0), hear(Touch::Picked, 110.0));
    for under in [110.0, 220.0, 330.0] {
        let kept = tone(&harmonic[2400..], RATE, under) / tone(&open[2400..], RATE, under);
        assert!(kept < 0.1, "{under} Hz kept at {kept}");
    }
    assert!(tone(&harmonic[2400..], RATE, 440.0) > 0.3 * tone(&open[2400..], RATE, 440.0));
    // It rings like an open string, not like a note of its own height.
    assert!(rms(&harmonic[19_200..]) > 0.3 * rms(&harmonic[2400..7200]));
    // Too low for this guitar's strings (40 Hz) to be under it by two
    // octaves, it is on the string an octave under; under that, a note.
    let low = hear(Touch::Harmonic, 110.0);
    assert!(tone(&low[2400..], RATE, 55.0) < 0.1 * tone(&low[2400..], RATE, 110.0));
    assert_eq!(hear(Touch::Harmonic, 60.0), hear(Touch::Picked, 60.0));
}

fn a_hard_note_on_a_leads_hand_rises_into_it() {
    // A lead's hand scoops: struck hard (over 0.75) a note starts two
    // semitones under and rises into it in the glide's time, struck firmly
    // (over 0.55) one; struck softly, or by a hand that does not scoop, it
    // starts where it is. A quarter second on, each is at its note.
    let lead = GuitarPatch {
        scoop: true,
        glide: 0.033,
        ..CLEAN
    };
    let hear = |patch: GuitarPatch, vel: f32| {
        let mut guitar = Hand::new(RATE, patch, 30.0, 6);
        guitar.play(Touch::Picked, 880.0, vel, 96_000);
        let (early, _) = play(&mut guitar, 1_200);
        play(&mut guitar, 10_800);
        let (late, _) = play(&mut guitar, 4_800);
        (
            loudest(&early, RATE, 700.0, 1_000.0),
            loudest(&late, RATE, 700.0, 1_000.0),
        )
    };
    let under = |semitones: f32| 880.0 * 2f32.powf(-semitones / 12.0);
    for (patch, vel, from) in [
        (lead, 0.9, 2.0),
        (lead, 0.65, 1.0),
        (lead, 0.4, 0.0),
        (CLEAN, 0.9, 0.0),
    ] {
        let (early, late) = hear(patch, vel);
        assert!(
            (late / 880.0).ln().abs() < 0.01,
            "{vel} at {from}: came to {late}"
        );
        if from > 0.0 {
            // (Still under the note, and under half way from where it
            // started, in its first 25 ms.)
            assert!(
                early < under(from / 2.0) && early > under(from + 0.5),
                "{vel}: {early}"
            );
        } else {
            assert!(
                (early / 880.0).ln().abs() < 0.015,
                "{vel}: started at {early}"
            );
        }
    }
    // The lead guitar's hand: one course (two pitches struck on one sample
    // sound as the later one alone); a note entered late (after a seek, 0.6 s
    // on) is not scooped again; a legato note with nothing to slide is a
    // pick of its own, and scooped; a note's pitch expression is there from
    // its first sample (+12 semitones: it sounds an octave up at once).
    let one = GuitarPatch {
        single: true,
        choke: true,
        vibrato: (5.5, 0.25),
        vibrato_in: (0.25, 0.33),
        ..lead
    };
    let mut guitar = Hand::new(RATE, one, 30.0, 6);
    guitar.play(Touch::Picked, 440.0, 0.5, 96_000);
    guitar.play(Touch::Picked, 660.0, 0.5, 96_000);
    let (l, _) = play(&mut guitar, 24_000);
    assert!(
        tone(&l[4_800..], RATE, 440.0) < 0.05 * tone(&l[4_800..], RATE, 660.0),
        "two notes on one course"
    );
    let early = |late: u64, legato: bool, push: f32| {
        let mut guitar = Hand::new(RATE, one, 30.0, 6);
        guitar
            .guitar
            .start(1, Touch::Picked, (880.0, 0.9), 96_000, legato, late);
        for k in 0..guitar.guitar.strings_total() {
            if guitar.guitar.held_by(k) == Some(1) {
                guitar.guitar.express_string(k, push, 1.0);
            }
        }
        let (l, _) = play(&mut guitar, 1_200);
        // (Not its second partial, but an octave up when it is pushed one.)
        let high = if push > 0.0 { 2_000.0 } else { 1_200.0 };
        loudest(&l, RATE, 700.0, high)
    };
    let at = early(28_800, false, 0.0);
    assert!(at > under(0.5), "entered late, scooped again: {at}");
    let at = early(0, true, 0.0);
    assert!(
        at < under(1.0),
        "a legato pick with nothing to slide, not scooped: {at}"
    );
    let up = early(0, false, 12.0);
    assert!(
        up > 2.0 * under(2.5),
        "an octave up from its first sample: {up}"
    );
    // (From its first sample, not a correction a retune later: the string
    // is loaded a period of the octave long, so its first two periods
    // repeat at the octave's period from the start.)
    let mut guitar = Hand::new(RATE, one, 30.0, 6);
    guitar
        .guitar
        .start(1, Touch::Picked, (880.0, 0.9), 96_000, false, 0);
    for k in 0..guitar.guitar.strings_total() {
        if guitar.guitar.held_by(k) == Some(1) {
            guitar.guitar.express_string(k, 12.0, 1.0);
        }
    }
    let (l, _) = play(&mut guitar, 2_000);
    let from = l.iter().position(|v| v.abs() > 1e-4).unwrap_or(0);
    let x = &l[from..from + 64];
    let alike = |lag: usize| {
        let (a, b) = (&x[..lag], &x[lag..2 * lag]);
        let dot: f32 = a.iter().zip(b).map(|(p, q)| p * q).sum();
        let pow = |v: &[f32]| v.iter().map(|p| p * p).sum::<f32>().sqrt();
        dot / (pow(a) * pow(b)).max(1e-12)
    };
    // (A fractional period and the loop's own smoothing keep two periods
    // from repeating exactly; a string loaded at 880 Hz would set the two
    // halves of one pulse side by side here, its high side and its low,
    // which do not correlate.)
    let best = (20..=32).map(alike).fold(f32::MIN, f32::max);
    assert!(best > 0.8, "its first periods, the octave's: {best}");
}

fn a_bend_or_a_slide_struck_moves_its_string_in_its_time() {
    // A bend struck is its own string, picked and moved `by` semitones over
    // its length: half way in time it is half way in pitch; then it is
    // there, and stays.
    for by in [2i8, -5] {
        let mut guitar = Hand::new(RATE, CLEAN, 30.0, 6);
        guitar.play_for(Touch::Bend(by), 110.0, 0.9, (48_000, 96_000));
        let to = 110.0 * 2f32.powf(f32::from(by) / 12.0);
        let half = 110.0 * 2f32.powf(f32::from(by) / 24.0);
        let (low, high) = (0.95 * to.min(110.0), 1.05 * to.max(110.0));
        play(&mut guitar, 21_600);
        let (l, _) = play(&mut guitar, 4800);
        let mid = loudest(&l, RATE, low, high);
        assert!((mid / half).ln().abs() < 0.03, "{mid} Hz half way to {to}");
        let (l, _) = play(&mut guitar, 36_000);
        let there = loudest(&l[24_000..], RATE, low, high);
        assert!((there / to).ln().abs() < 0.01, "{there} Hz for {to}");
    }
    // A slide goes fret by fret: four tenths of the way up five frets,
    // it is on the second.
    let mut guitar = Hand::new(RATE, CLEAN, 30.0, 6);
    guitar.play(Touch::Slide(5), 110.0, 0.9, 48_000);
    play(&mut guitar, 19_200 + 480);
    let (l, _) = play(&mut guitar, 9000);
    let fret = loudest(&l, RATE, 100.0, 150.0);
    assert!((fret / (110.0 * 2f32.powf(2.0 / 12.0))).ln().abs() < 0.01);
    // Picked and then bent an octave down, held for as long as the bend
    // takes.
    let mut guitar = Hand::new(RATE, CLEAN, 30.0, 6);
    guitar.play(Touch::Bend(-12), 110.0, 0.9, 96_000);
    guitar.run();
    assert!(guitar.level() > 0.5);
    play(&mut guitar, 81_600);
    let (l, _) = play(&mut guitar, 9600);
    // (Nine tenths of the way down the octave: 59 Hz.)
    let low = loudest(&l, RATE, 45.0, 90.0);
    assert!(
        (low / 59.0).ln().abs() < 0.06,
        "an octave down came to {low}"
    );
}

fn a_fall_goes_as_far_under_a_guitars_lowest_note_as_it_is_written() {
    // A guitar whose lowest note is 28 Hz, as the rack's are. A power
    // chord near that (34.6 and 51.9 Hz) falls seven semitones: both
    // strings get there (23.1 and 34.6 Hz), and the chord is a fifth still.
    let mut guitar = Hand::new(RATE, CLEAN, 28.0, 6);
    for hz in [34.65, 51.91] {
        guitar.play_for(Touch::Bend(-7), hz, 0.9, (24_000, 480_000));
    }
    play(&mut guitar, 24_100);
    let (l, _) = play(&mut guitar, 96_000);
    let (root, fifth) = (loudest(&l, RATE, 20.0, 27.0), loudest(&l, RATE, 31.0, 38.0));
    assert!((root / 23.12).ln().abs() < 0.015, "the root fell to {root}");
    assert!(
        (fifth / 34.65).ln().abs() < 0.015,
        "the fifth fell to {fifth}"
    );
    // The lowest note itself, bent as far as a bend goes: an octave.
    let mut guitar = Hand::new(RATE, CLEAN, 28.0, 6);
    guitar.play_for(Touch::Bend(-Touch::FAR), 28.0, 0.9, (24_000, 480_000));
    play(&mut guitar, 24_100);
    let (l, _) = play(&mut guitar, 192_000);
    let low = loudest(&l, RATE, 11.0, 18.0);
    assert!(
        (low / 14.0).ln().abs() < 0.02,
        "28 Hz an octave down is {low}"
    );
    // A bend asked further than that goes that far.
    let hear = |by: i8| {
        let mut guitar = Hand::new(RATE, CLEAN, 28.0, 6);
        guitar.play(Touch::Bend(by), 110.0, 0.9, 4800);
        play(&mut guitar, 9600)
    };
    assert_eq!(hear(-40), hear(-12));
}

fn a_bend_or_a_slide_held_just_its_length_is_there_when_it_is_let_go() {
    // Picked and moved an octave in half a second, and held no longer:
    // what rings on as the hand lets go is the octave, not a fret short.
    for touch in [Touch::Slide(12), Touch::Bend(12), Touch::Slide(-12)] {
        let mut guitar = Hand::new(RATE, CLEAN, 30.0, 6);
        let from = if touch == Touch::Slide(-12) {
            880.0
        } else {
            220.0
        };
        let to = 440.0;
        guitar.play(touch, from, 0.9, 24_000);
        play(&mut guitar, 24_001);
        let (l, _) = play(&mut guitar, 1920);
        let there = loudest(&l, RATE, to * 0.89, to * 1.06);
        assert!((there / to).ln().abs() < 0.02, "{touch:?} ended at {there}");
    }
}

fn a_legato_note_during_a_bend_slides_from_where_the_string_is() {
    // A bend of two semitones over two seconds; a second in, a legato
    // note a fifth up. The string goes there in the patch's glide time
    // (0.05 s), from where it was: a quarter of a second on it is there,
    // not still on its way at the bend's pace.
    let glide = GuitarPatch {
        glide: 0.05,
        ..CLEAN
    };
    let mut guitar = Hand::new(RATE, glide, 40.0, 5);
    guitar.note(110.0, 0.9, 480_000, false);
    play(&mut guitar, 4800);
    guitar.play(Touch::Bend(2), 110.0, 0.9, 96_000);
    let (l, _) = play(&mut guitar, 48_000);
    let half = loudest(&l[43_200..], RATE, 100.0, 130.0);
    assert!((half / 116.5).ln().abs() < 0.02, "half way it is at {half}");
    guitar.note(164.8, 0.9, 480_000, true);
    play(&mut guitar, 9600);
    let (l, _) = play(&mut guitar, 4800);
    let there = loudest(&l, RATE, 120.0, 180.0);
    assert!(
        (there / 164.8).ln().abs() < 0.02,
        "the legato note at {there}"
    );
}

fn a_note_that_is_only_picked_is_the_note_it_was() {
    // Every rig plays `play(Picked)` as it plays `note`.
    for patch in [CLEAN, GuitarPatch::RHYTHM] {
        let hear = |touched: bool| {
            let mut guitar = Hand::new(RATE, patch, 40.0, 9);
            for (k, hz) in [82.4f32, 123.5, 82.4, 110.0].into_iter().enumerate() {
                let hold = if k % 2 == 0 { 3000 } else { 12_000 };
                if touched {
                    guitar.play(Touch::Picked, hz, 0.8, hold);
                } else {
                    guitar.note(hz, 0.8, hold, false);
                }
                play(&mut guitar, 6000);
            }
            play(&mut guitar, 6000)
        };
        assert_eq!(hear(true), hear(false));
    }
}

/// A clean guitar as a pickup hears it: a pick is a pulse, which has a
/// way round.
const PICKUP: GuitarPatch = GuitarPatch {
    pickup: true,
    ..CLEAN
};

/// How much of `x` is above 3 kHz, against what is under 1 kHz.
fn top(x: &[f32]) -> f32 {
    band(x, 3000.0, 12_000.0) / band(x, 60.0, 1000.0)
}

/// "The downstroke's turned over, softer and sharper": the same note,
/// within 3 dB of the downstroke's level, on every string voice; and as
/// a pickup hears it, sharper and the wave the other way up.
fn an_upstroke_is_the_downstroke_turned_over_softer_and_sharper() {
    for hz in [41.2f32, 82.4, 110.0, 196.0, 329.6] {
        for patch in [PICKUP, CLEAN, GuitarPatch::RHYTHM] {
            let hear = |touch: Touch| {
                let mut guitar = Hand::new(RATE, patch, 40.0, 4);
                guitar.play(touch, hz, 0.9, 48_000);
                play(&mut guitar, 24_000).0
            };
            let (down, up) = (hear(Touch::Picked), hear(Touch::Up));
            assert_finite(&up);
            let what = format!(
                "{hz} Hz, pickup {}, rig {}",
                patch.pickup,
                patch.voicing.is_some()
            );
            // The same note, as the strings play it (through an amp flat
            // out, the strongest partial near it is no pitch).
            let strings = |touch: Touch| {
                let mut guitar = Hand::dry(RATE, patch, 40.0, 4);
                guitar.play(touch, hz, 0.9, 48_000);
                play(&mut guitar, 24_000).0
            };
            let pitch = |x: &[f32]| loudest(x, RATE, 0.9 * hz, 1.1 * hz);
            let (a, b) = (pitch(&strings(Touch::Up)), pitch(&strings(Touch::Picked)));
            assert!((a / b).ln().abs() < 0.01, "{what}: up {a} down {b}");
            // Softer, by no more than 3 dB (an amp flat out evens the
            // two: there it is no louder).
            let softer = rms(&up) / rms(&down);
            let most = if patch.voicing.is_some() { 1.02 } else { 0.97 };
            assert!(softer < most && softer > 0.7, "{what}: {softer}");
            if patch == PICKUP {
                // Sharper: more of it is top in its first 50 ms.
                let (a, b) = (top(&up[..2400]), top(&down[..2400]));
                assert!(a > b, "{what}: an upstroke's top {a}, a downstroke's {b}");
                // Turned over: where the one goes up the other goes down.
                let with: f32 = down.iter().zip(&up).map(|(d, u)| d * u).sum();
                let whole: f32 = down.iter().map(|d| d * d).sum();
                assert!(with < -0.5 * whole, "{what}: {with} of {whole}");
            }
        }
    }
}

/// "Each string waits its turn, the lowest first on the way down and the
/// highest first on the way up": in whatever order a chord is written.
fn a_strum_strikes_the_strings_in_their_order_down_and_up() {
    // (No string on a harmonic of another.)
    let strings = [110.0f32, 138.6, 185.0, 233.1];
    let orders: [[usize; 4]; 4] = [[0, 1, 2, 3], [3, 2, 1, 0], [2, 0, 3, 1], [1, 3, 0, 2]];
    for written in orders {
        for (touch, up) in [(Touch::Picked, false), (Touch::Up, true)] {
            for patch in [CLEAN, PICKUP] {
                let patch = GuitarPatch {
                    strum: 0.2,
                    ..patch
                };
                let mut guitar = Hand::new(RATE, patch, 40.0, 3);
                for k in written {
                    guitar.play(touch, strings[k], 0.9, 96_000);
                }
                let (l, _) = play(&mut guitar, 48_000);
                // (A slow strum, to hear each string apart.) Each comes
                // in in the fifth of a second that is its turn: where
                // its note grows the most.
                let heard = |hz: f32| {
                    let levels: Vec<f32> = l.chunks(9600).map(|w| tone(w, RATE, hz)).collect();
                    let grown = |k: usize| levels[k] - if k == 0 { 0.0 } else { levels[k - 1] };
                    (0..levels.len()).max_by(|a, b| grown(*a).total_cmp(&grown(*b)))
                };
                let turns: Vec<Option<usize>> = strings.iter().map(|hz| heard(*hz)).collect();
                let want: Vec<Option<usize>> =
                    (0..4).map(|k| Some(if up { 3 - k } else { k })).collect();
                assert_eq!(turns, want, "written {written:?}, up {up}");
            }
        }
    }
}

/// Where the picking hand's strokes of a tremolo fall, and which way
/// each goes: a downstroke lets the string go as a narrow pulse of speed
/// up and a wide one down each period, an upstroke the other way round.
/// A pickup hears that from a little way along the string, a pulse and
/// its echo turned over; their running sum (the string's place there) is a
/// narrow hump each period, up after a downstroke and down after an
/// upstroke, so it leans one way after each (the sign of its mean cube
/// over a period), and a stroke is where that turns over.
fn strokes(x: &[f32], period: usize) -> Vec<(usize, bool)> {
    let mut sum = 0.0;
    let x: Vec<f32> = x
        .iter()
        .map(|v| {
            sum = 0.999 * sum + v;
            sum
        })
        .collect();
    let lean = |w: &[f32]| {
        let mid = mean(w);
        w.iter().map(|v| (v - mid).powi(3)).sum::<f32>() > 0.0
    };
    let mut found: Vec<(usize, bool)> = Vec::new();
    for at in (0..x.len().saturating_sub(2 * period)).step_by(period / 4) {
        let down = lean(&x[at..at + 2 * period]);
        if found.last().is_none_or(|(_, last)| *last != down) {
            found.push((at, down));
        }
    }
    found
}

/// "The picking hand goes down and up through the string as fast as it
/// goes, no two strokes quite as far apart": for as long as the note is
/// held, on low strings and high.
fn tremolo_picking_goes_down_and_up_unevenly_for_as_long_as_it_is_held() {
    use crate::guitar::{TREMOLO, UNEVEN};
    for (hz, seed) in [(82.4f32, 2), (146.8, 5), (196.0, 9), (329.6, 12)] {
        let mut guitar = Hand::new(RATE, PICKUP, 40.0, seed);
        guitar.play(Touch::Tremolo, hz, 0.9, 96_000);
        let (l, _) = play(&mut guitar, 120_000);
        assert_finite(&l);
        let period = (RATE / hz) as usize;
        let found = strokes(&l[..96_000], period);
        // It starts on a downstroke and every stroke goes the other way
        // to the last (that is what a turn of the wave is): two seconds
        // of them, at the hand's speed.
        assert!(found[0].1, "{hz} Hz starts {found:?}");
        let many = found.len() as f32;
        assert!(
            (many / (2.0 * TREMOLO)).ln().abs() < 0.1,
            "{hz} Hz: {many} strokes in two seconds"
        );
        // Each as far from the last as the hand goes, give or take its
        // unevenness (and the two periods this reads over), and not all
        // as far.
        let between = RATE / TREMOLO;
        let slack = UNEVEN * between + 2.0 * period as f32;
        let gaps: Vec<f32> = found.windows(2).map(|w| (w[1].0 - w[0].0) as f32).collect();
        for gap in &gaps {
            assert!(
                (gap - between).abs() <= slack,
                "{hz} Hz: {gap} of {between}"
            );
        }
        let (least, most) = gaps
            .iter()
            .fold((f32::MAX, 0.0f32), |(l, m), g| (l.min(*g), m.max(*g)));
        assert!(most - least > 0.02 * between, "{hz} Hz: all {least} apart");
        // It keeps sounding while held, and is let go with the note.
        assert!(rms(&l[90_000..96_000]) > 0.3 * rms(&l[..6000]));
        assert!(rms(&l[110_000..]) < 0.05 * rms(&l[..6000]));
    }
    // Two takes of a chord, the second late and each string in its turn:
    // every string of both is let go when the note is, however many
    // strokes it had (a stroke on its way to a string holds nothing up).
    let doubled = GuitarPatch {
        voicing: None,
        pickup: true,
        ..GuitarPatch::RHYTHM
    };
    let mut guitar = Hand::new(RATE, doubled, 40.0, 7);
    for hz in [110.0, 138.6, 185.0] {
        guitar.play(Touch::Tremolo, hz, 0.9, 96_000);
    }
    let (l, r) = play(&mut guitar, 120_000);
    for (side, x) in [("left", &l), ("right", &r)] {
        let held = rms(&x[90_000..96_000]);
        // (From 40 ms after: a take let go late is still heard there.)
        let after = rms(&x[96_000 + 1920..96_000 + 12_000]);
        assert!(held > 0.01, "the {side} take is picked to the end: {held}");
        assert!(
            after < 0.05 * held,
            "the {side} take rings on: {after} of {held}"
        );
    }
    // One hand picks: a chord held so is strummed down and up, its
    // strings never struck by different strokes.
    let mut guitar = Hand::new(RATE, PICKUP, 40.0, 7);
    for hz in [110.0, 164.8] {
        guitar.play(Touch::Tremolo, hz, 0.9, 48_000);
    }
    let (l, _) = play(&mut guitar, 48_000);
    let found = strokes(&l, (RATE / 110.0) as usize);
    assert!(found.len() >= 10, "{found:?}");
}

/// "A fingertip is wide and soft where a pick is narrow and hard, and
/// plucks further from the bridge": the same note about as loud, with
/// less top, on every string voice.
fn a_fingertip_is_rounder_than_a_pick() {
    for hz in [41.2f32, 55.0, 110.0, 220.0] {
        for patch in [PICKUP, CLEAN] {
            let hear = |touch: Touch| {
                let mut guitar = Hand::new(RATE, patch, 30.0, 4);
                guitar.play(touch, hz, 0.9, 48_000);
                play(&mut guitar, 24_000).0
            };
            let (pick, finger) = (hear(Touch::Picked), hear(Touch::Finger));
            assert_finite(&finger);
            let pitch = |x: &[f32]| loudest(x, RATE, 0.9 * hz, 1.1 * hz);
            assert!((pitch(&finger) / pitch(&pick)).ln().abs() < 0.01);
            assert_near(rms(&finger), rms(&pick), 2.0);
            let (a, b) = (top(&finger[..4800]), top(&pick[..4800]));
            assert!(a < 0.7 * b, "{hz} Hz: a finger's top {a}, a pick's {b}");
        }
    }
}

/// "When the strokes fall is the player's: a tremolo is a row of such
/// notes, each lasting to the next": sixteen strokes written as fast as
/// a blast at 150 BPM (ten a second) and at 215 (fourteen and a third),
/// neither the hand's own speed. Each lands a little after its place and
/// what is uneven does not add up: the last is as near its place as the
/// first; they go down and up in turn from a downstroke; there are as
/// many as were written (the hand adds none of its own); the string is
/// open and rings from one to the next, where plain notes so short are
/// muted and have died; and it is let go after the last.
fn a_tremolo_written_stroke_by_stroke_keeps_the_songs_time() {
    use crate::guitar::UNEVEN;
    let hz = 196.0f32;
    let period = (RATE / hz) as usize;
    for bpm in [150.0f32, 215.0] {
        let between = (RATE * 60.0 / bpm / 4.0) as usize;
        for double in [0.0, 4.0] {
            let patch = GuitarPatch { double, ..PICKUP };
            let hear = |touch: Touch| {
                let mut guitar = Hand::new(RATE, patch, 40.0, 11);
                let mut out = Vec::new();
                for _ in 0..16 {
                    guitar.play(touch, hz, 0.9, between as u64);
                    out.extend(play(&mut guitar, between).0);
                }
                out.extend(play(&mut guitar, 24_000).0);
                out
            };
            let (picked, muted) = (hear(Touch::Tremolo), hear(Touch::Picked));
            assert_finite(&picked);
            let what = format!("{bpm} BPM, double {double}");
            let found = strokes(&picked[..16 * between], period);
            assert_eq!(found.len(), 16, "{what}: {found:?}");
            // (A stroke is read to a quarter of a period, two periods
            // long; a pickup's player is up to 4 ms off the grid.)
            let slack = UNEVEN * between as f32 + 2.5 * period as f32 + 0.004 * RATE;
            for (k, (at, down)) in found.iter().enumerate() {
                assert_eq!(*down, k % 2 == 0, "{what}: stroke {k} of {found:?}");
                let off = *at as f32 - (k * between) as f32;
                assert!(
                    off.abs() <= slack,
                    "{what}: stroke {k} is {off} off its place"
                );
            }
            // Open, and ringing up to the next stroke.
            let ends = |x: &[f32]| -> Vec<f32> {
                let last = x[..16 * between]
                    .chunks(between)
                    .map(|w| &w[between * 3 / 4..]);
                last.flatten().copied().collect()
            };
            let (a, b) = (rms(&ends(&picked)), rms(&ends(&muted)));
            assert!(a > 2.0 * b, "{what}: {a} tremolo picked, {b} muted");
            let gone = rms(&picked[16 * between + 7200..]);
            assert!(gone < 0.05 * a, "{what}: rings on at {gone} of {a}");
        }
    }
}

fn touch_muted_damps_upper_partials_regardless_of_note_length() {
    for patch in [PICKUP, CLEAN] {
        let hear = |touch: Touch| {
            let mut guitar = Hand::new(RATE, patch, 40.0, 5);
            // Held 0.5 s (well over `patch.palm = 0.2 s`), so only `Touch::Muted` mutes it.
            guitar.play(touch, 82.41, 0.9, (0.5 * RATE) as u64);
            play(&mut guitar, (0.4 * RATE) as usize).0
        };
        let (open, muted) = (hear(Touch::Picked), hear(Touch::Muted));
        assert_finite(&muted);
        // Shorter sustain on the muted stroke.
        let tail_open = rms(&open[(0.18 * RATE) as usize..]);
        let tail_muted = rms(&muted[(0.18 * RATE) as usize..]);
        assert!(
            tail_muted < 0.45 * tail_open,
            "pickup={}: muted tail {tail_muted} vs open {tail_open}",
            patch.pickup
        );
        // Fast high-frequency decay: 60..180 ms has far less >1 kHz energy than open.
        let hi_ratio = |x: &[f32]| {
            let b =
                crate::measure::band_power(x, RATE, 2048, 512, &[(60.0, 400.0), (1000.0, 8000.0)]);
            b[1] / b[0].max(1e-12)
        };
        let late = (0.06 * RATE) as usize..(0.18 * RATE) as usize;
        assert!(
            hi_ratio(&muted[late.clone()]) < 0.35 * hi_ratio(&open[late]),
            "pickup={}: muted did not damp upper partials faster than open",
            patch.pickup
        );
    }
}

/// The spectral centroid of `x`, Hz: the mean of its magnitude spectrum's
/// frequencies.
fn centroid(x: &[f32]) -> f32 {
    centroid_under(x, RATE / 2.0)
}

/// [`centroid`] of what is under `top` Hz.
fn centroid_under(x: &[f32], top: f32) -> f32 {
    let (mut weighted, mut all) = (0.0f64, 0.0f64);
    let bins = (top / RATE * 2048.0) as usize;
    crate::measure::spectra(x, 2048, 1024, |spectrum| {
        for (k, p) in spectrum.iter().enumerate().take(bins) {
            let m = f64::from(p.sqrt());
            weighted += k as f64 * m;
            all += m;
        }
    });
    (weighted / all.max(1e-30)) as f32 * RATE / 2048.0
}

/// The inharmonicity B that fits `partials` (number, Hz) best:
/// f_k² = f² k² (1 + B k²) by least squares.
fn inharmonicity(partials: &[(f32, f32)]) -> f32 {
    let (mut k4, mut k6, mut k8, mut fk2, mut fk4) = (0.0f64, 0.0, 0.0, 0.0, 0.0);
    for (k, f) in partials {
        let (k2, f2) = (f64::from(*k).powi(2), f64::from(*f).powi(2));
        (k4, k6, k8) = (k4 + k2 * k2, k6 + k2 * k2 * k2, k8 + k2 * k2 * k2 * k2);
        (fk2, fk4) = (fk2 + f2 * k2, fk4 + f2 * k2 * k2);
    }
    let det = k4 * k8 - k6 * k6;
    let a = (fk2 * k8 - fk4 * k6) / det;
    let c = (k4 * fk4 - k6 * fk2) / det;
    (c / a) as f32
}

/// The partials 1..=`count` of a string at `f` Hz stiff by `b`, where
/// they are heard in `x`.
fn partials_of(x: &[f32], f: f32, b: f32, count: usize) -> Vec<(f32, f32)> {
    (1..=count)
        .map(|k| {
            let k = k as f32;
            let want = k * f * ((1.0 + b * k * k) / (1.0 + b)).sqrt();
            (k, loudest(x, RATE, want - 0.25 * f, want + 0.25 * f))
        })
        .collect()
}

/// "The note in tune, the partials above it ever sharper": from E1 to E5,
/// a guitar's stiffness and a bass's, the fundamental within 5 cents and
/// the partials where a stiff string's are.
#[test]
fn a_stiff_string_is_in_tune_and_its_partials_run_sharp() {
    for b in [0.0f32, 2e-5, 1e-4, 3e-4] {
        for midi in [28.0f32, 40.0, 52.0, 64.0, 76.0] {
            let f = hz(midi);
            let mut string = KsString::new(RATE, 30.0, f, 6.0, 0.9, 3);
            string.stiffen(b);
            string.pulse(1.0, 0.13, 0.9);
            let x = take(RATE as usize, || string.run(0.0));
            assert_finite(&x);
            let heard = loudest(&x, RATE, 0.97 * f, 1.03 * f);
            let cents = 1200.0 * (heard / f).log2();
            assert!(cents.abs() < 5.0, "B {b} at {f} Hz: {cents} cents");
            // (Up to the eighth partial, or 5 kHz.)
            let count = ((5000.0 / f) as usize).clamp(4, 8);
            let fit = inharmonicity(&partials_of(&x, f, b, count));
            if b == 0.0 {
                assert!(fit.abs() < 1e-5, "a slack string at {f} Hz: B {fit}");
            } else if b >= 1e-4 {
                assert!(
                    fit > 0.5 * b && fit < 2.0 * b && (1e-5..4e-4).contains(&fit),
                    "B {b} at {f} Hz measures {fit}"
                );
            }
        }
    }
    // Stiffness of nonsense is none.
    let mut string = KsString::new(RATE, 30.0, 110.0, 2.0, 0.9, 3);
    for b in [f32::NAN, -1.0, f32::INFINITY, 1e9] {
        string.stiffen(b);
        string.pulse(1.0, 0.13, 0.9);
        assert_finite(&take(4800, || string.run(0.0)));
    }
}

/// A guitar's strings are steel: its partials measure a B in a steel
/// string's range, a bass's lower.
fn a_guitars_strings_are_steel() {
    for (f, least, most) in [
        (41.2f32, 2e-5, 1.5e-4),
        (110.0, 5e-5, 2e-4),
        (329.6, 8e-5, 4e-4),
    ] {
        let mut guitar = Hand::new(RATE, CLEAN, 30.0, 2);
        guitar.note(f, 0.9, 96_000, false);
        let (x, _) = play(&mut guitar, 48_000);
        let b = 1e-4 * (f / 110.0).sqrt();
        let fit = inharmonicity(&partials_of(&x, f, b, ((5000.0 / f) as usize).clamp(4, 8)));
        assert!(fit > least && fit < most, "{f} Hz: B {fit}");
    }
}

/// "The partials with a node over the pickup are not heard, and the ones
/// under 1 / (2 place) thinner the nearer it is to the bridge": a bridge
/// pickup is brighter than a neck one, and one a quarter of the way
/// along hears no fourth harmonic.
#[test]
fn a_pickup_hears_the_string_from_its_place() {
    let f = 110.0;
    let hear = |place: Option<f32>| {
        let mut string = KsString::new(RATE, 40.0, f, 3.0, 0.9, 5);
        string.pulse(1.0, 0.13, 0.9);
        take(RATE as usize / 2, || {
            let y = string.run(0.0);
            place.map_or(y, |at| string.pickup(at))
        })
    };
    let (bridge, neck, quarter, string) = (
        hear(Some(0.08)),
        hear(Some(0.28)),
        hear(Some(0.25)),
        hear(None),
    );
    assert_finite(&bridge);
    // (Under 2 kHz, where the comb's first teeth are.)
    let (b, n) = (
        centroid_under(&bridge, 2000.0),
        centroid_under(&neck, 2000.0),
    );
    assert!(b > 1.08 * n, "bridge {b} Hz, neck {n} Hz");
    let thin = |x: &[f32]| {
        let harmonics =
            |k: std::ops::RangeInclusive<u32>| k.map(|k| tone(x, RATE, k as f32 * f)).sum::<f32>();
        harmonics(5..=8) / harmonics(1..=2)
    };
    assert!(
        thin(&bridge) > 2.0 * thin(&neck),
        "bridge {}, neck {}",
        thin(&bridge),
        thin(&neck)
    );
    let fourth = |x: &[f32]| tone(x, RATE, 4.0 * f) / tone(x, RATE, 3.0 * f);
    assert!(
        fourth(&quarter) < 0.15 * fourth(&string),
        "{} against {}",
        fourth(&quarter),
        fourth(&string)
    );
    // Nonsense places are a place.
    let mut s = KsString::new(RATE, 40.0, f, 3.0, 0.9, 5);
    s.pulse(1.0, 0.13, 0.9);
    for at in [f32::NAN, -1.0, 9.0] {
        s.run(0.0);
        assert!(s.pickup(at).is_finite());
    }
}

/// "A harder stroke is a sharper, brighter one, never just a louder one":
/// from velocity 0.25 to 1, a clean guitar's centroid rises 15 to 45%,
/// off a body and heard by a pickup, on low strings and high.
fn a_harder_stroke_is_a_brighter_one() {
    for patch in [CLEAN, PICKUP] {
        for f in [82.4f32, 146.8, 246.9] {
            let hear = |vel: f32| {
                let mut guitar = Hand::new(RATE, patch, 40.0, 8);
                guitar.note(f, vel, 48_000, false);
                play(&mut guitar, 24_000).0
            };
            let (soft, hard) = (hear(0.25), hear(1.0));
            let rise = centroid(&hard) / centroid(&soft);
            assert!(
                (1.15..1.45).contains(&rise),
                "{f} Hz, pickup {}: the centroid rose {rise}",
                patch.pickup
            );
            assert!(rms(&hard) > 2.0 * rms(&soft));
        }
    }
}

/// The thall patch's riff: an 8-string's palm-muted chugs and a held
/// chord, through `voicing`.
fn thall_riff(voicing: Voicing, seed: u32) -> Vec<f32> {
    // (The rack's "thall", as one take.)
    let patch = GuitarPatch {
        voicing: Some(voicing),
        double: 0.0,
        pickup: true,
        choke: false,
        strum: 0.003,
        bright: 0.9,
        mute: 1500.0,
        palm: 0.22,
        ring: 3.5,
        ..GuitarPatch::RHYTHM
    };
    let mut guitar = Hand::new(RATE, patch, 28.0, seed);
    let step = RATE as usize / 8;
    let mut x = Vec::new();
    for k in 0..16 {
        let hold = if k % 4 == 3 { 3 * step } else { step / 2 };
        for f in [46.25, 69.3] {
            guitar.note(f, 0.9, hold as u64, false);
        }
        x.extend(take(step, || guitar.run().0));
    }
    x
}

/// "The bass and the kick own 35 to 100 Hz": thall's guitar has little
/// under 80 Hz, and its low mids (120 to 250 Hz) are within 3 dB of its
/// pick (1 to 4 kHz), not stacked over it.
fn thall_leaves_the_bottom_to_the_bass_and_its_low_mids_level_with_its_pick() {
    for seed in [1, 9] {
        let x = thall_riff(Voicing::HEAVY, seed);
        assert_finite(&x);
        let b = crate::measure::band_power(
            &x,
            RATE,
            2048,
            512,
            &[(20.0, 80.0), (120.0, 250.0), (1000.0, 4000.0)],
        );
        let db = |a: f32, b: f32| 10.0 * (a / b).log10();
        assert!(db(b[0], b[1]) < -9.0, "under 80 Hz: {} dB", db(b[0], b[1]));
        assert!(
            db(b[1], b[2]).abs() <= 3.0,
            "120-250 Hz is {} dB over 1-4 kHz",
            db(b[1], b[2])
        );
    }
}

/// "Played softly it is round; played hard it growls at 1.5 to 4 kHz over
/// a low end that stays where it was."
fn an_electric_bass_growls_when_played_hard_over_a_solid_low_end() {
    let patch = GuitarPatch {
        voicing: Some(Voicing::BASS),
        pickup: true,
        double: 0.0,
        bright: 0.5,
        ring: 2.0,
        palm: 0.15,
        ..GuitarPatch::RHYTHM
    };
    let hear = |vel: f32| {
        let mut guitar = Hand::new(RATE, patch, 30.0, 3);
        let mut x = Vec::new();
        for f in [41.2, 55.0, 73.4, 41.2] {
            guitar.note(f, vel, 16_000, false);
            x.extend(play(&mut guitar, 19_200).0);
        }
        x
    };
    let bands = |x: &[f32]| {
        crate::measure::band_power(x, RATE, 2048, 512, &[(40.0, 120.0), (1500.0, 4000.0)])
    };
    let (soft, hard) = (hear(0.3), hear(1.0));
    assert_finite(&hard);
    let (s, h) = (bands(&soft), bands(&hard));
    let grit = |b: &[f32]| 10.0 * (b[1] / b[0]).log10();
    assert!(
        grit(&h) > grit(&s) + 3.0,
        "grit {} dB hard, {} dB soft",
        grit(&h),
        grit(&s)
    );
    assert!(
        grit(&h) < -6.0,
        "the low end is under the grit: {} (soft {})",
        grit(&h),
        grit(&s)
    );
}

/// Chords on every rig at full heaviness, struck as hard as can be, bent
/// and slid as far as they go: never a NaN, never past the rig's level.
fn high_gain_chords_and_bends_stay_finite_on_every_rig() {
    for v in [
        Voicing::RHYTHM,
        Voicing::HEAVY,
        Voicing::LOW,
        Voicing::WIDE,
        Voicing::TIGHT,
        Voicing::LOOSE,
        Voicing::SCOOPED,
        Voicing::LEAD,
        Voicing::BASS,
    ] {
        let patch = GuitarPatch {
            voicing: Some(v),
            pickup: true,
            octave: 0.5,
            ..GuitarPatch::RHYTHM
        };
        let mut guitar = Hand::new(RATE, patch, 28.0, 4);
        for f in [28.0, 41.2, 55.0, 82.4, 330.0, 1319.0] {
            guitar.note(f, 5.0, 24_000, false);
        }
        let (l, r) = play(&mut guitar, 9600);
        guitar.play(Touch::Bend(12), 1319.0, 1.0, 9600);
        guitar.play(Touch::Slide(-12), 28.0, 1.0, 9600);
        let (l2, r2) = play(&mut guitar, 19_200);
        for x in [&l, &r, &l2, &r2] {
            assert_finite(x);
            assert!(peak(x) <= 4.0 * v.level, "{v:?}: {}", peak(x));
        }
    }
}

/// "No two strokes of a pick land in the same place": the same chug
/// over and over is never twice the same sound, and the same seed is the
/// same take, sample for sample.
fn repeated_chugs_are_never_copies_but_a_seed_is_a_take() {
    let x = thall_riff(Voicing::HEAVY, 5);
    let step = RATE as usize / 8;
    let chug = |k: usize| &x[k * step..k * step + step / 2];
    assert!(chug(4) != chug(5) && chug(5) != chug(6));
    assert_eq!(thall_riff(Voicing::HEAVY, 5), x);
}

// ---- The laws: a guitar played as a song's node plays it, its cases ---------

/// A note is its pitch, rung out and let go as written, as its touch strikes it (palm, dead, harmonic, upstroke, fingertip, muted, hard), its strings steel, its patch its tone, its seed its take.
#[test]
fn a_guitar_note_is_its_note_and_its_touch() {
    a_clean_guitar_plays_the_note_and_rings_out_to_silence();
    short_notes_are_palm_muted();
    a_note_let_go_stops_whenever_it_is_let_go();
    a_dead_stroke_is_a_pick_and_no_note();
    a_harmonic_rings_what_stands_still_under_the_finger();
    an_upstroke_is_the_downstroke_turned_over_softer_and_sharper();
    a_fingertip_is_rounder_than_a_pick();
    touch_muted_damps_upper_partials_regardless_of_note_length();
    a_guitars_strings_are_steel();
    a_harder_stroke_is_a_brighter_one();
    a_patch_sets_the_tone_the_ring_and_the_level();
    a_seed_is_a_take();
}

/// The hand: two takes a side, a chord strummed in the strings' order, a new strike choking the last, a stop, a legato slide, a tremolo, a vibrato, a bend or a slide struck moving its string in its time and as far as written, a lead's scoop.
#[test]
fn a_guitars_hand_strums_doubles_slides_and_chokes() {
    two_takes_differ_one_a_side();
    chords_strum_octaves_double_and_a_new_strike_chokes_the_last();
    a_stop_silences_every_string();
    a_held_note_can_slide_tremolo_and_wobble();
    a_doubled_rhythm_guitar_is_wide();
    a_bend_or_a_slide_struck_moves_its_string_in_its_time();
    a_hard_note_on_a_leads_hand_rises_into_it();
    a_fall_goes_as_far_under_a_guitars_lowest_note_as_it_is_written();
    a_bend_or_a_slide_held_just_its_length_is_there_when_it_is_let_go();
    a_legato_note_during_a_bend_slides_from_where_the_string_is();
    a_note_that_is_only_picked_is_the_note_it_was();
    a_strum_strikes_the_strings_in_their_order_down_and_up();
    tremolo_picking_goes_down_and_up_unevenly_for_as_long_as_it_is_held();
    a_tremolo_written_stroke_by_stroke_keeps_the_songs_time();
}

/// Through the rig its voicing makes: a pedal before the drive, a chug over before the next, thall's bottom left to the bass, a bass's growl, finite on every rig, no two chugs alike.
#[test]
fn a_rigged_guitar_sounds_as_its_voicing() {
    a_pedal_in_front_lifts_the_pick_over_the_low_end_before_the_drive();
    a_chug_is_over_before_the_next_on_every_rhythm_rig();
    thall_leaves_the_bottom_to_the_bass_and_its_low_mids_level_with_its_pick();
    an_electric_bass_growls_when_played_hard_over_a_solid_low_end();
    high_gain_chords_and_bends_stay_finite_on_every_rig();
    repeated_chugs_are_never_copies_but_a_seed_is_a_take();
}

/// Give opposite histories the same next stroke: what survives in their
/// difference is the moving string alone, not the new pick or its noise.
#[test]
fn contact_damps_but_does_not_erase_the_moving_string() {
    for pulse in [true, false] {
        let retained = |hardness| {
            let hear = |amp, again| {
                let mut s = KsString::new(RATE, 40.0, 100.0, 4.0, 0.8, 5);
                let stroke = |s: &mut KsString, a| {
                    if pulse {
                        s.pulse(a, 0.12, hardness);
                    } else {
                        s.pick(a, 0.12, hardness);
                    }
                };
                stroke(&mut s, amp);
                for _ in 0..4000 {
                    s.run(0.0);
                }
                if again {
                    stroke(&mut s, 1.0);
                }
                take(480, || s.run(0.0))
            };
            let energy = |again| {
                hear(1.0, again).iter().zip(hear(-1.0, again))
                    .map(|(a, b)| (a - b).powi(2)).sum::<f32>()
            };
            energy(true) / energy(false)
        };
        let (soft, hard) = (retained(0.2), retained(0.9));
        assert!(0.0 < soft && soft < hard && hard < 1.0, "{soft}, {hard}");
    }
}

#[test]
fn fretting_one_course_an_octave_up_quadruples_its_stiffness() {
    let measure = |hz, b| {
        let mut g = Guitar::for_node(RATE, PICKUP, 110.0, 3, 1);
        g.start(1, Touch::Picked, (hz, 0.9), 96_000, false, 0);
        let x = take(48_000, || g.run_takes()[0]);
        let partials = partials_of(&x, hz, b, 5);
        inharmonicity(&partials)
    };
    let open = measure(110.0, PICKUP.stiff);
    let stopped = measure(220.0, 4.0 * PICKUP.stiff);
    assert!((open / PICKUP.stiff - 1.0).abs() < 0.25, "{open}");
    assert!((stopped / open - 4.0).abs() < 0.8, "{stopped} / {open}");
}

#[test]
fn the_low_course_takes_over_and_a_fretting_finger_has_no_pick_attack() {
    let patch = GuitarPatch { choke: false, ..PICKUP };
    for (from, to) in [(46.25, 49.0), (49.0, 46.25)] {
        let attack = |legato| {
            let mut g = Guitar::for_node(RATE, patch, 46.25, 7, 8);
            g.start(1, Touch::Picked, (from, 0.9), 48_000, false, 0);
            // (The old note's own top has rung away: only the attack is left.)
            for _ in 0..72_000 {
                g.run_takes();
            }
            g.start(2, Touch::Picked, (to, 0.9), 48_000, legato, 0);
            assert_eq!(g.held_by(0), Some(2));
            assert!(!g.release(1));
            assert_eq!(g.steals(), u32::from(!legato));
            let x = take(1440, || g.run_takes()[0]);
            assert!(rms(&x) > 0.01);
            crate::measure::band_power(&x, RATE, 512, 128, &[(3000.0, 8000.0)])[0]
        };
        let (finger, pick) = (attack(true), attack(false));
        assert!(finger < pick, "{from} to {to}: {finger} vs {pick}");
    }
}

/// Follow a semitone bend in the time domain: a sideband moves with
/// the carrier, one retune frequency away. A Hann window excludes the
/// initial click. Even after high gain the sidebands stay under -40 dBc.
#[test]
fn a_slow_bend_does_not_whistle_at_the_retune_rate() {
    let patch = GuitarPatch { bright: 0.0, stiff: 0.0, ..PICKUP };
    let mut guitar = Guitar::for_node(RATE, patch, 82.4, 7, 6);
    guitar.start(1, Touch::Bend(1), (430.0, 0.8), 48_000, false, 0);
    let mut amp = rig(RATE, Voicing::HEAVY);
    let x = take(48_000, || amp.run(guitar.run_takes()[0]));
    let k = 2f64.ln() / 12.0;
    let amplitude = |shift: f64| {
        let (mut re, mut im) = (0.0, 0.0);
        for (i, sample) in x.iter().enumerate() {
            let t = i as f64 / f64::from(RATE);
            let w = 1.0 - (TAU * t).cos();
            let (s, c) = (TAU * (430.0 * (k * t).exp_m1() / k + shift * t)).sin_cos();
            re += w * c * f64::from(*sample);
            im += w * s * f64::from(*sample);
        }
        re.hypot(im)
    };
    let rate = f64::from(RATE) / 32.0;
    assert!(amplitude(rate).max(amplitude(-rate)) < 0.01 * amplitude(0.0));
}

#[test]
fn a_playable_low_dyad_uses_both_courses_whatever_the_note_order() {
    for order in [[34.0, 35.0], [35.0, 34.0]] {
        let mut g = Guitar::for_node(RATE, PICKUP, hz(30.0), 7, 8);
        // Approach the cluster from the fourth fret: the hand alone would
        // prefer to reach for fret five rather than cross to the open B.
        g.start(1, Touch::Picked, (hz(34.0), 0.9), 48_000, false, 0);
        for _ in 0..4800 {
            g.run_takes();
        }
        g.release(1);
        for pitch in order {
            g.start(pitch as u64, Touch::Picked, (hz(pitch), 0.9), 48_000, false, 0);
        }
        g.run_takes();
        assert_eq!(g.held_by(0), Some(34));
        assert_eq!(g.held_by(1), Some(35));
        assert_eq!(g.steals(), 0);
    }
}

#[test]
fn refingering_and_finger_attacks_need_no_audio_thread_memory() {
    let mut g = Guitar::for_node(RATE, PICKUP, hz(30.0), 5, 8);
    let made = g.clone();
    let before = assert_no_alloc::violation_count();
    assert_no_alloc::assert_no_alloc(|| {
        g.start(1, Touch::Picked, (hz(34.0), 0.9), 48_000, false, 0);
        for _ in 0..4800 {
            g.run_takes();
        }
        g.release(1);
        g.start(2, Touch::Picked, (hz(35.0), 0.9), 48_000, false, 0);
        g.start(3, Touch::Picked, (hz(34.0), 0.9), 48_000, false, 0);
        for _ in 0..4800 {
            g.run_takes();
        }
        g.start(4, Touch::Picked, (hz(33.0), 0.9), 48_000, true, 0);
        g.start(5, Touch::Picked, (hz(34.0), 0.9), 48_000, true, 0);
        g.run_takes();
        g.restore(&made);
    });
    assert_eq!(before, assert_no_alloc::violation_count());
}

/// A pick laid on a ringing string takes from each partial by how far it
/// moves there: at the middle the odd ones go and the even, which stand
/// still there, stay. Held quite still there instead, the string is two
/// halves, each ringing an octave up, and neither loses anything.
#[test]
fn a_pick_on_a_ringing_string_dulls_what_moves_under_it() {
    for grip in [0.3, 0.6] {
        let part = |brushed: bool, n: f32| {
            let mut string = KsString::new(RATE, 40.0, 100.0, 6.0, 1.0, 3);
            string.plectrum(0.5, 0.21, 0.8, 1.0, true);
            for _ in 0..4_800 {
                string.run(0.0);
                if brushed {
                    string.brush(0.5, grip);
                }
            }
            let x: Vec<f32> = (0..9_600).map(|_| string.run(0.0)).collect();
            let turn = std::f32::consts::TAU * 100.0 * n / RATE;
            let (c, s) = x.iter().enumerate().fold((0.0, 0.0), |(c, s), (i, y)| {
                let at = turn * i as f32;
                (c + y * at.cos(), s + y * at.sin())
            });
            (c * c + s * s).sqrt()
        };
        for n in [2.0, 4.0] {
            let (with, without) = (part(true, n), part(false, n));
            assert!(
                (0.8..1.05).contains(&(with / without)),
                "grip {grip}, partial {n}: {with} of {without}"
            );
        }
        for n in [1.0, 3.0] {
            let (with, without) = (part(true, n), part(false, n));
            assert!(
                with < 0.1 * without,
                "grip {grip}, partial {n}: {with} of {without}"
            );
        }
    }
    let mut string = KsString::new(RATE, 40.0, 100.0, 6.0, 1.0, 3);
    string.plectrum(0.5, 0.21, 0.8, 1.0, true);
    let mut heard = |n: usize| -> Vec<f32> {
        let one = |_| {
            let y = string.run(0.0);
            string.brush(0.5, 1.0);
            y
        };
        (0..n).map(one).collect()
    };
    heard(4_800);
    let x = heard(9_600);
    let half = (RATE / 200.0) as usize;
    let apart: Vec<f32> = x.iter().zip(&x[half..]).map(|(a, b)| a - b).collect();
    assert!(rms(&x) > 0.05, "it rings: {}", rms(&x));
    let off = rms(&apart) / rms(&x);
    assert!(off < 0.35, "an octave up: {off}");
}

/// A finger's vibrato never takes a string under its note, and no two
/// notes' are alike; without a hand they are, and it does.
#[test]
fn a_hands_vibrato_leans_up_and_no_two_are_alike() {
    // The lowest partial turned back by the note's own pitch: how fast what
    // is left turns is how far off it is.
    let sway = |hand: f32| -> Vec<(f32, f32)> {
        let patch = GuitarPatch {
            hand,
            pickup: false,
            vibrato: (5.0, 0.5),
            vibrato_in: (0.1, 0.1),
            ..CLEAN
        };
        let mut guitar = Hand::new(RATE, patch, 40.0, 5);
        (0..5)
            .map(|_| {
                guitar.play(Touch::Picked, 220.0, 0.8, 60_000);
                let out = play(&mut guitar, 60_000).0;
                play(&mut guitar, 48_000);
                let turn = std::f32::consts::TAU * 220.0 / RATE;
                // (Two periods' mean, three times over: no other partial.)
                let two = (2.0 * RATE / 220.0) as usize;
                let mean = |x: Vec<f32>| -> Vec<f32> {
                    let mut sum = 0.0f64;
                    let sums: Vec<f64> = (x.iter())
                        .map(|v| {
                            sum += f64::from(*v);
                            sum
                        })
                        .collect();
                    let over = |w: &[f64]| ((w[two] - w[0]) / two as f64) as f32;
                    sums.windows(two + 1).map(over).collect()
                };
                let part = |of: fn(f32) -> f32| {
                    let turned = out.iter().enumerate();
                    let turned = turned.map(|(i, v)| v * of((turn * i as f32) % std::f32::consts::TAU));
                    mean(mean(mean(turned.collect())))
                };
                let (re, im) = (part(f32::cos), part(|x| -f32::sin(x)));
                let gap = 240;
                (2_400..40_000)
                    .step_by(120)
                    .map(|i| {
                        let ((a, b), (c, d)) = ((re[i], im[i]), (re[i + gap], im[i + gap]));
                        let by = (a * d - b * c).atan2(a * c + b * d) / gap as f32;
                        1200.0 * (1.0 + by / turn).log2()
                    })
                    .fold((f32::MAX, f32::MIN), |(lo, hi), c| (lo.min(c), hi.max(c)))
            })
            .collect()
    };
    let (machine, hand) = (sway(0.0), sway(1.0));
    let spread = |v: &[(f32, f32)]| {
        let highs = v.iter().map(|x| x.1);
        highs.clone().fold(f32::MIN, f32::max) - highs.fold(f32::MAX, f32::min)
    };
    // (Half a semitone each way, as it is set: read to within 7 cents.)
    let known = |x: &(f32, f32)| (x.0 + 50.0).abs() < 7.0 && (x.1 - 50.0).abs() < 7.0;
    assert!(machine.iter().all(known), "{machine:?}");
    assert!(hand.iter().all(|x| x.0 > -8.0 && x.1 > 15.0), "{hand:?}");
    assert!(spread(&hand) > 5.0 + spread(&machine), "{machine:?} {hand:?}");
}

/// What the hands are told to do they do, each as its word says, and told
/// nothing they play as they did.
#[test]
fn a_hand_does_what_it_is_told() {
    use crate::guitar::Pick;
    let second = RATE as usize;
    // (A note held two seconds; `turn` says what is done to it when.)
    let hear = |hz: f32, hold: u64, pick: Pick, turn: &dyn Fn(usize) -> (f32, f32, f32)| {
        let mut g = Guitar::for_node(RATE, PICKUP, 40.0, 5, 8);
        g.hold_pick(pick);
        g.start(1, Touch::Picked, (hz, 0.8), hold, false, 0);
        take(2 * second, {
            let mut i = 0;
            move || {
                let (palm, rock, feed) = turn(i);
                i += 1;
                for k in 0..g.strings_total() {
                    if g.held_by(k) == Some(1) {
                        g.handle_string(k, palm, rock, feed);
                    }
                }
                g.run_takes()[0]
            }
        })
    };
    let (long, short) = (1u64 << 40, 4_000);
    let own = |_: usize| (-1.0, 1.0, 0.0);
    let later = |x: &[f32]| rms(&x[second / 4..second / 2]) / rms(&x[..second / 20]);
    let bright = |x: &[f32]| band(&x[..second / 4], 1500.0, 6000.0) / band(&x[..second / 4], 60.0, 500.0);

    // Palm: none of it opens a short note; more of it is shorter and duller;
    // half of it is what habit lays on a short one.
    let at = |palm: f32, hold: u64| hear(82.4, hold, Pick::OWN, &move |_| (palm, 1.0, 0.0));
    let (none, half, all) = (at(0.0, short), at(0.5, long), at(1.0, long));
    let (open, muted) = (hear(82.4, long, Pick::OWN, &own), hear(82.4, short, Pick::OWN, &own));
    assert_near(later(&none), later(&open), 1.1);
    assert_near(later(&half), later(&muted), 1.1);
    assert!(later(&half) < 0.7 * later(&open) && later(&all) < 0.5 * later(&half));
    // (How much of its top gets out in the first 50 ms, the same stroke.)
    let [a, h, o] = [&all, &half, &open].map(|x| band(&x[..2_400], 1500.0, 6000.0));
    assert!(a < 0.9 * h && h < 0.8 * o, "{a} {h} {o}");
    // Laid on a string that rings, it takes it down; no step where it lands.
    let laid = hear(82.4, long, Pick::OWN, &|i| (if i < second / 2 { 0.0 } else { 1.0 }, 1.0, 0.0));
    let steepest = |x: &[f32]| x.windows(2).fold(0.0f32, |m, w| m.max((w[1] - w[0]).abs()));
    assert!(steepest(&laid[second / 2 - 50..]) < 1.5 * steepest(&open[second / 4..]));
    assert!(rms(&laid[second..]) < 0.2 * rms(&open[second..]));

    // The pick: by the bridge thin (little under the partials), over the neck
    // round; of metal brighter, of felt duller.
    let thin = |place: f32| {
        let x = hear(110.0, long, Pick { place, ..Pick::OWN }, &own);
        band(&x[..second / 4], 400.0, 6000.0) / band(&x[..second / 4], 60.0, 280.0)
    };
    let [bridge, its_own, neck] = [-1.0, 0.0, 1.0].map(thin);
    assert!(bridge > 1.5 * its_own && neck < 0.6 * its_own, "{bridge} {its_own} {neck}");
    let with = |hardness: f32| bright(&hear(110.0, long, Pick { hardness, ..Pick::OWN }, &own));
    assert!(with(1.0) > 1.2 * with(0.0) && with(-1.0) < 0.8 * with(0.0));

    // Feedback: the note grows where it would die, and stays within reach.
    let fed = hear(220.0, long, Pick::OWN, &|_| (-1.0, 1.0, 1.0));
    let plain = hear(220.0, long, Pick::OWN, &own);
    assert_finite(&fed);
    let end = 3 * second / 2;
    assert!(rms(&fed[end..]) > 2.0 * rms(&plain[end..]), "{} {}", rms(&fed[end..]), rms(&plain[end..]));
    assert!(peak(&fed) < 3.0 * peak(&plain));

    // Vibrato on a guitar that has none by itself: wide of the note, upward.
    let rocked = hear(220.0, long, Pick::OWN, &|_| (-1.0, 4.0, 0.0));
    let off = |x: &[f32]| tone(&x[second..], RATE, 220.0) / rms(&x[second..]);
    assert!(off(&rocked) < 0.9 * off(&plain), "{} {}", off(&rocked), off(&plain));

    // Drive: so many times as hard into what follows. Ring: longer, shorter.
    // Bright: more top, less.
    let set = |turn: &dyn Fn(&mut Guitar)| {
        let mut g = Guitar::for_node(RATE, PICKUP, 40.0, 5, 8);
        turn(&mut g);
        g.start(1, Touch::Picked, (110.0, 0.8), long, false, 0);
        take(2 * second, || g.run_takes()[0])
    };
    let itself = set(&|_| ());
    let driven = set(&|g| g.drive(2.0));
    assert_near(rms(&driven[second / 10..]), 2.0 * rms(&itself[second / 10..]), 1.02);
    let tail = |x: &[f32]| rms(&x[second..]) / rms(&x[..second / 10]);
    let ring = |by: f32| tail(&set(&move |g| g.voice(0.0, by, 1.0)));
    assert!(ring(0.3) < 0.5 * tail(&itself) && ring(3.0) > 1.3 * tail(&itself));
    let top = |by: f32| bright(&set(&move |g| g.voice(by, 1.0, 1.0)));
    assert!(top(-0.6) < 0.7 * bright(&itself) && top(0.2) > 1.05 * bright(&itself));

    // A slide is under way half through its time and there at the end; at 0 it
    // is there at once.
    let slid = |slide: f32| {
        let mut g = Guitar::for_node(RATE, PICKUP, 80.0, 5, 8);
        g.start(1, Touch::Picked, (220.0, 0.8), long, false, 0);
        take(second / 4, || g.run_takes()[0]);
        g.hold_pick(Pick { slide, ..Pick::OWN });
        g.start(2, Touch::Picked, (261.6, 0.8), long, true, 0);
        let x = take(second, || g.run_takes()[0]);
        let pitch = |a: usize, b: usize| loudest(&x[a..b], RATE, 200.0, 290.0);
        (pitch(second / 20, second / 8), pitch(second / 2, second))
    };
    let (way, there) = slid(0.4);
    assert!((225.0..258.0).contains(&way) && (there / 261.6 - 1.0).abs() < 0.01, "{way} {there}");
    let (hammered, _) = slid(0.0);
    assert!((hammered / 261.6 - 1.0).abs() < 0.02, "{hammered}");
}
