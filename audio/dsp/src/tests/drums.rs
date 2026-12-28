//! Drums: "each is hit, then run until done".

use super::*;
use crate::*;

/// Any of the drums, so one test can ask all of them the same things.
#[derive(Clone)]
enum Any {
    Kick(Kick),
    Struck(Box<Drum>),
    Cymbal(Cymbal),
}

impl Any {
    fn all(rate: f32, seed: u32) -> [(&'static str, Any); 7] {
        [
            ("kick", Any::Kick(Kick::new(rate, seed))),
            (
                "snare",
                Any::Struck(Box::new(Drum::new(rate, seed, DrumTone::SNARE))),
            ),
            (
                "tom",
                Any::Struck(Box::new(Drum::new(rate, seed, DrumTone::TOM))),
            ),
            (
                "head kick",
                Any::Struck(Box::new(Drum::new(rate, seed, DrumTone::KICK))),
            ),
            ("hat", Any::Cymbal(Cymbal::hat(rate, seed))),
            ("crash", Any::Cymbal(Cymbal::crash(rate, seed))),
            ("ride", Any::Cymbal(Cymbal::ride(rate, seed))),
        ]
    }

    fn hit(&mut self, vel: f32) {
        match self {
            Any::Kick(d) => d.hit(vel),
            Any::Struck(d) => d.hit(vel),
            Any::Cymbal(d) => d.hit(vel),
        }
    }

    fn done(&self) -> bool {
        match self {
            Any::Kick(d) => d.done(),
            Any::Struck(d) => d.done(),
            Any::Cymbal(d) => d.done(),
        }
    }

    fn run(&mut self) -> f32 {
        match self {
            Any::Kick(d) => d.run(),
            Any::Struck(d) => d.run(),
            Any::Cymbal(d) => d.run(),
        }
    }

    /// Runs it until it says it is done; the samples it made.
    fn ring(&mut self) -> Vec<f32> {
        let mut x = Vec::new();
        while !self.done() {
            x.push(self.run());
            assert!(x.len() < 2_000_000, "it never ends");
        }
        x
    }

    fn play(&mut self, vel: f32) -> Vec<f32> {
        self.hit(vel);
        self.ring()
    }
}

/// A renewed drum is a new drum: one struck and still ringing (its way to
/// the microphones overhead full), renewed, sounds bit for bit as one made
/// new with the same seed and tone, close and overhead.
#[test]
fn a_renewed_drum_is_a_new_drum() {
    let mut used = Drum::new(RATE, 1, DrumTone::SNARE);
    used.hit(1.0);
    for _ in 0..500 {
        used.run_stereo(0.3);
    }
    used.renew(9, DrumTone::TOM);
    let mut new = Drum::new(RATE, 9, DrumTone::TOM);
    used.hit(0.8);
    new.hit(0.8);
    let heard: Vec<(f32, f32)> = (0..4_000).map(|_| used.run_stereo(-0.2)).collect();
    let fresh: Vec<(f32, f32)> = (0..4_000).map(|_| new.run_stereo(-0.2)).collect();
    assert_eq!(heard, fresh);
}

#[test]
fn every_drum_is_silent_until_hit_sounds_then_ends() {
    for (name, mut drum) in Any::all(RATE, 3) {
        // (A crash rings for seconds; a short one will do here.)
        if let Any::Cymbal(cymbal) = &mut drum {
            cymbal.ring = cymbal.ring.min(0.3);
        }
        assert!(drum.done(), "{name} starts done");
        assert!(take(100, || drum.run()).iter().all(|v| *v == 0.0));
        let x = drum.play(1.0);
        assert_finite(&x);
        assert!(
            peak(&x) > 0.2 && peak(&x) < 2.5,
            "{name} peaks at {}",
            peak(&x)
        );
        assert!(
            take(100, || drum.run()).iter().all(|v| *v == 0.0),
            "{name} is silent once done"
        );
        // The same seed is the same drum, another seed another (but the
        // same length); a velocity out of range is the nearest in range.
        let mut same = drum.clone();
        let again = drum.play(1.0);
        assert_eq!(again, same.play(1.0));
        // (No two strokes on a head are quite alike, nor quite as long.)
        assert_near(drum.play(7.0).len() as f32, again.len() as f32, 1.05);
        // A softer hit is quieter, and no hit at all is silence.
        let soft = drum.play(0.3);
        assert!(
            rms(&soft) < 0.6 * rms(&again[..soft.len().min(again.len())]),
            "{name} hit softly"
        );
        assert!(drum.play(0.0).iter().all(|v| *v == 0.0));
        assert!(drum.play(-1.0).iter().all(|v| *v == 0.0));
        // Hit again while it rings, it starts again from the new hit.
        drum.hit(0.8);
        take(200, || drum.run());
        drum.hit(0.8);
        assert!(!drum.done());
        let rehit = drum.ring();
        assert_finite(&rehit);
        assert!(peak(&rehit) > 0.1);
    }
    for ((name, mut a), (_, mut b)) in Any::all(RATE, 3).into_iter().zip(Any::all(RATE, 4)) {
        let (a, b) = (a.play(1.0), b.play(1.0));
        assert!(a != b, "{name} with another seed");
        assert_near(a.len() as f32, b.len() as f32, 1.05);
    }
}

/// The README's first promise, for drums: as long at any rate.
#[test]
fn every_drum_lasts_as_long_at_every_rate() {
    for i in 0..7 {
        let seconds: Vec<f32> = RATES
            .iter()
            .map(|rate| {
                let (_, mut drum) = Any::all(*rate, 3).into_iter().nth(i).unwrap();
                // (A tenth of a crash's ring is as good a measure as all of it.)
                if let Any::Cymbal(cymbal) = &mut drum {
                    cymbal.ring = cymbal.ring.min(0.3);
                }
                drum.play(1.0).len() as f32 / rate
            })
            .collect();
        assert_near(seconds[0], seconds[1], 1.02);
        assert_near(seconds[2], seconds[1], 1.02);
    }
}

#[test]
fn a_kick_drops_to_its_note_and_rings_for_its_decay() {
    let mut rand = Rand::new(19);
    for round in 0..12 {
        let mut kick = Kick::new(RATE, round);
        kick.tune = rand.in_(60.0, 200.0);
        kick.decay = rand.in_(0.5, 0.8);
        // Knobs past their range are the nearest in range.
        kick.punch = rand.in_(-0.5, 1.5);
        kick.click = rand.in_(-0.5, 1.5);
        kick.drive = rand.in_(-0.5, 1.5);
        let vel = rand.in_(0.3, 1.0);
        kick.hit(vel);
        let mut x = Vec::new();
        while !kick.done() {
            x.push(kick.run());
        }
        assert_finite(&x);
        // Its level follows the velocity (the drive never adds much over).
        assert!(
            peak(&x) > 0.5 * vel && peak(&x) < 1.3 * vel,
            "vel {vel} peaked at {}",
            peak(&x)
        );
        // 60 dB down after `decay`: silent (-80 dB) a third of that later.
        assert_near(x.len() as f32 / RATE, kick.decay * 4.0 / 3.0, 1.05);
        // The punch is over in a tenth of a second: the body is at `tune`.
        let body = &x[7200..16_800];
        let found = loudest(body, RATE, kick.tune * 0.75, kick.tune * 1.35);
        assert!(
            (found - kick.tune).abs() < 0.06 * kick.tune,
            "tuned to {} it sounds at {found}",
            kick.tune
        );
    }
    // A harder hit starts higher above the note: more of its start is up
    // there.
    let punch = |vel: f32, punch: f32| {
        let mut kick = Kick::new(RATE, 1);
        (kick.tune, kick.click, kick.punch) = (50.0, 0.0, punch);
        kick.hit(vel);
        let x = take(1200, || kick.run());
        let mut hp = Biquad::highpass(RATE, 200.0, 0.7);
        rms(&x.iter().map(|v| hp.run(*v)).collect::<Vec<_>>()) / rms(&x)
    };
    assert!(punch(1.0, 0.7) > 1.1 * punch(0.2, 0.7));
    assert!(punch(1.0, 1.0) > 2.0 * punch(1.0, 0.0));
}

#[test]
fn a_snare_has_a_head_and_wires() {
    // Softer hits are shorter, not just quieter: the wires settle sooner.
    let lasts = |vel: f32| {
        let tone = DrumTone {
            rattle: 1.0,
            ..DrumTone::SNARE
        };
        let mut snare = Drum::new(RATE, 2, tone);
        snare.hit(vel);
        let mut n = 0;
        while !snare.done() {
            snare.run();
            n += 1;
        }
        n as f32 / RATE
    };
    assert_near(lasts(1.0), 4.0 / 3.0, 1.05);
    assert!(lasts(0.2) < 0.7 * lasts(1.0));
    // More wires against the head is more of it up high; a drum with no
    // wires has next to nothing there once the stick has left.
    let top = |wires: f32, hz: f32| {
        let tone = DrumTone {
            wires,
            hz,
            ..DrumTone::SNARE
        };
        let mut snare = Drum::new(RATE, 2, tone);
        snare.hit(1.0);
        let x = take(4800, || snare.run());
        let mut hp = Biquad::highpass(RATE, 3000.0, 0.7);
        let high: Vec<f32> = x.iter().map(|v| hp.run(*v)).collect();
        (rms(&high[960..]) / rms(&x[960..]), x)
    };
    assert!(top(1.0, 190.0).0 > 1.5 * top(0.3, 190.0).0);
    assert!(top(0.0, 190.0).0 < 0.05, "a head alone has no wires' hiss");
    // The head sounds at its tuning.
    for hz in [160.0, 240.0] {
        let x = top(0.0, hz).1;
        let found = loudest(&x[2400..], RATE, hz * 0.8, hz * 1.2);
        assert!(
            (found - hz).abs() < 0.05 * hz,
            "tuned to {hz} it sounds at {found}"
        );
    }
}

/// The pitch of `x`'s wave period by period: when each ends (seconds) and
/// the pitch it had.
fn periods(x: &[f32], rate: f32) -> Vec<(f32, f32)> {
    let mut out = Vec::new();
    let mut last: Option<f32> = None;
    for (k, w) in x.windows(2).enumerate() {
        if w[0] < 0.0 && w[1] >= 0.0 {
            let at = k as f32 - w[0] / (w[1] - w[0]);
            if let Some(before) = last {
                out.push((at / rate, rate / (at - before)));
            }
            last = Some(at);
        }
    }
    out
}

/// What the owner heard as a laser: a drum whose pitch falls a long way
/// after the stroke. A head is only a little sharp while it is pushed
/// far, and the head under it, tuned a little off it, leans its pitch a
/// little either way as the two beat. So: never more than three hundredths
/// under its note, never more than its `bend` and as much over it (and
/// that is small), less sharp for a softer stroke, and at its note once
/// it has settled.
#[test]
fn a_struck_head_stays_by_its_note() {
    for (name, tone) in [
        ("snare", DrumTone::SNARE),
        ("tom", DrumTone::TOM),
        ("kick", DrumTone::KICK),
    ] {
        assert!(
            tone.bend <= 0.07,
            "{name}: a head stretched {} is no head",
            tone.bend
        );
        // Its lowest mode alone, so that a period is that mode's.
        let alone = DrumTone {
            dull: 1e4,
            stick: 0.0,
            wires: 0.0,
            ring: 1.0,
            ..tone
        };
        let sharpest = |vel: f32| {
            let mut drum = Drum::new(RATE, 1, alone);
            drum.hit(vel);
            let x = take((0.4 * RATE) as usize, || drum.run());
            let read = periods(&x, RATE);
            let early: Vec<f32> = read
                .iter()
                .filter(|(at, _)| *at < 0.1)
                .map(|(_, hz)| *hz / tone.hz)
                .collect();
            assert!(early.len() >= 3, "{name}: {} periods read", early.len());
            // (The first period has the stick in it.)
            let early = &early[1..];
            let (low, high) = early
                .iter()
                .fold((f32::MAX, 0.0f32), |(l, h), r| (l.min(*r), h.max(*r)));
            assert!(
                low > 0.97 && high < 1.0 + tone.bend + 0.03,
                "{name} at {vel}: its first 100 ms are {low} to {high} times its note"
            );
            let late = read.iter().filter(|(at, _)| *at > 0.3);
            for (at, hz) in late {
                assert!(
                    (hz / tone.hz - 1.0).abs() < 0.01,
                    "{name}: {hz} Hz at {at} s"
                );
            }
            high
        };
        assert!(
            sharpest(1.0) > sharpest(0.3),
            "{name}: a soft stroke stretches the head less"
        );
    }
}

/// A kick's punch: a full stroke drives its head far over its note, so
/// its first swing is over in under 60% of the time its note takes (a
/// softer stroke's later), and from 40 ms on it is at its note: a thump,
/// not a laser. No other drum's head drops.
#[test]
fn a_kicks_head_drops_to_its_note_at_once() {
    let first = |tone: DrumTone, vel: f32| {
        let alone = DrumTone {
            dull: 1e4,
            stick: 0.0,
            beater: 0.0,
            ring: 1.0,
            ..tone
        };
        let mut drum = Drum::new(RATE, 1, alone);
        drum.hit(vel);
        let x = take((0.3 * RATE) as usize, || drum.run());
        let up = x.windows(2).position(|w| w[0] < 0.0 && w[1] >= 0.0);
        let swing = up.map_or(f32::MAX, |k| k as f32 / RATE * tone.hz);
        for (at, hz) in periods(&x, RATE).into_iter().filter(|(at, _)| *at > 0.04) {
            let off = hz / tone.hz - 1.0;
            assert!(
                (-0.03..tone.bend + 0.03).contains(&off),
                "{hz} Hz at {at} s, tuned {}",
                tone.hz
            );
        }
        swing
    };
    let (hard, soft) = (first(DrumTone::KICK, 1.0), first(DrumTone::KICK, 0.3));
    assert!(
        hard < 0.6 && soft > hard,
        "the first swing: {hard} full, {soft} soft"
    );
    for tone in [DrumTone::SNARE, DrumTone::TOM] {
        assert_eq!(tone.drop, 0.0);
    }
}

/// A drum made at a rate that is no rate (none, less than none, not a
/// number) or too low to carry it breaks nothing and sounds no sample
/// that is not a number.
#[test]
fn a_drum_at_any_rate_breaks_nothing() {
    for rate in [0.0, -44_100.0, f32::NAN, f32::INFINITY, 1.0, 30.0, 3000.0] {
        for tone in [DrumTone::SNARE, DrumTone::TOM, DrumTone::KICK] {
            let mut drum = Drum::new(rate, 1, tone);
            drum.hit(1.0);
            assert_finite(&take(2000, || drum.run()));
            drum.set(tone.tuned(f32::NAN).sized(f32::NAN));
            drum.hit(f32::NAN);
            assert_finite(&take(2000, || drum.run()));
        }
    }
}

/// A drum has a thump and no clear note: its partials are a membrane's,
/// not a string's whole numbers.
#[test]
fn a_struck_heads_partials_are_no_harmonic_series() {
    for (name, tone) in [("snare", DrumTone::SNARE), ("tom", DrumTone::TOM)] {
        let bare = DrumTone {
            stick: 0.0,
            wires: 0.0,
            bend: 0.0,
            ring: 1.0,
            damp: 0.0,
            ..tone
        };
        let mut drum = Drum::new(RATE, 1, bare);
        drum.hit(1.0);
        let x = take(RATE as usize, || drum.run());
        let mut found = 0;
        for ratio in MEMBRANE.into_iter().skip(1).take(4) {
            let hz = tone.hz * ratio;
            let at = loudest(&x, RATE, hz * 0.96, hz * 1.04);
            assert!(
                (at / hz - 1.0).abs() < 0.01,
                "{name}: no partial at {ratio} times its note (nearest {at} Hz)"
            );
            let whole = (ratio - ratio.round()).abs();
            if whole > 0.1 {
                found += 1;
            }
        }
        assert!(found >= 3, "{name}: its partials are whole numbers");
    }
}

#[test]
fn cymbals_ring_for_their_time_and_can_be_choked() {
    let lasts = |mut cymbal: Cymbal, choke_at: Option<usize>| {
        cymbal.hit(1.0);
        let mut n = 0;
        while !cymbal.done() {
            if choke_at == Some(n) {
                cymbal.choke();
            }
            cymbal.run();
            n += 1;
        }
        n as f32 / RATE
    };
    // `ring` is the seconds to fall 60 dB; done is 80 dB down.
    let (hat, crash, ride) = (
        Cymbal::hat(RATE, 5),
        Cymbal::crash(RATE, 5),
        Cymbal::ride(RATE, 5),
    );
    for cymbal in [&hat, &crash, &ride] {
        assert_near(lasts(cymbal.clone(), None), cymbal.ring * 4.0 / 3.0, 1.03);
    }
    assert!(hat.ring < 0.2 && hat.ring < ride.ring && ride.ring < crash.ring);
    // An open hat rings eight times as long; the pedal closing stops it,
    // and so does a hand on a crash.
    let mut open = hat.clone();
    open.open = true;
    assert_near(
        lasts(open.clone(), None),
        8.0 * lasts(hat.clone(), None),
        1.03,
    );
    assert!(lasts(open, Some(4800)) < 0.1 + 0.1);
    assert!(lasts(crash.clone(), Some(24_000)) < 0.5 + 0.1);
    // The next hit is not choked.
    let mut crash = crash;
    crash.hit(1.0);
    crash.choke();
    assert_near(lasts(crash, None), 2.2 * 4.0 / 3.0, 1.03);
    // A hat is all top; a ride has more below it.
    let low = |mut cymbal: Cymbal| {
        cymbal.hit(1.0);
        let x = take(2400, || cymbal.run());
        let mut lp = Biquad::lowpass(RATE, 4000.0, 0.7);
        rms(&x.iter().map(|v| lp.run(*v)).collect::<Vec<_>>()) / rms(&x)
    };
    assert!(low(hat) < 0.2 && low(ride) > 2.0 * low(Cymbal::hat(RATE, 5)));
}

#[test]
fn a_kicks_click_and_drive_are_knobs() {
    let hit = |click: f32, drive: f32| {
        let mut kick = Kick::new(RATE, 1);
        (kick.tune, kick.punch, kick.click, kick.drive) = (100.0, 0.0, click, drive);
        kick.hit(1.0);
        take(4800, || kick.run())
    };
    // The beater's click: a few milliseconds of top on the front of the hit.
    let top = |x: &[f32]| {
        let mut hp = Biquad::highpass(RATE, 2500.0, 0.7);
        rms(&x[..240].iter().map(|v| hp.run(*v)).collect::<Vec<_>>())
    };
    assert!(top(&hit(1.0, 0.0)) > 5.0 * top(&hit(0.0, 0.0)));
    // Drive thickens: with no punch and no click the body is a sine at the
    // note, and driving it adds its odd harmonics.
    let third = |x: &[f32]| tone(x, RATE, 300.0) / tone(x, RATE, 100.0);
    assert!(
        third(&hit(0.0, 0.0)) < 0.08
            && third(&hit(0.0, 1.0)) > 2.0 * third(&hit(0.0, 0.0)).max(0.06),
        "{} and {}",
        third(&hit(0.0, 0.0)),
        third(&hit(0.0, 1.0))
    );
}

/// The plates a kit can have: every kind, small, as named and large.
fn cymbals() -> Vec<(String, MetalTone)> {
    let kinds = [
        ("hat", MetalTone::HAT),
        ("ride", MetalTone::RIDE),
        ("crash", MetalTone::CRASH),
        ("china", MetalTone::CHINA),
    ];
    let mut all = Vec::new();
    for (name, tone) in kinds {
        for size in [0.7, 1.0, 1.4] {
            all.push((format!("{name} x{size}"), tone.sized(size)));
        }
    }
    all
}

/// What makes a cowbell a cowbell is two steady partials holding nearly
/// all of it (the 808's: 540 and 800 Hz). No cymbal is that, of any kind,
/// size or seed, closed or open: after the stick its strongest partial
/// (20 Hz across) holds under a twentieth of the ring and its five
/// strongest under a sixth.
#[test]
fn no_cymbal_has_a_pitch() {
    let bell: Vec<f32> = (0..RATE as usize)
        .map(|i| {
            let t = i as f64 / f64::from(RATE);
            (((TAU * 540.0 * t).sin() + (TAU * 800.0 * t).sin()) * (-4.0 * t).exp()) as f32
        })
        .collect();
    assert!(crate::measure::strongest(&bell, RATE, 20.0, 2) > 0.8);
    assert!(crate::measure::strongest(&bell, RATE, 20.0, 1) > 0.3);
    let noise = {
        let mut white = White::new(3);
        take(RATE as usize, || white.sample())
    };
    assert!(crate::measure::strongest(&noise, RATE, 20.0, 5) < 0.02);
    for (name, tone) in cymbals() {
        for seed in 1..=4 {
            for open in [false, true] {
                let tone = if open { tone.open() } else { tone };
                let mut cymbal = Metal::new(RATE, seed, tone);
                cymbal.hit(1.0);
                let x = take(RATE as usize, || cymbal.run());
                assert_finite(&x);
                let ring = &x[RATE as usize / 20..];
                let (one, five) = (
                    crate::measure::strongest(ring, RATE, 20.0, 1),
                    crate::measure::strongest(ring, RATE, 20.0, 5),
                );
                assert!(
                    one < 0.05 && five < 0.16,
                    "{name}, seed {seed}, open {open}: {one} in one partial, {five} in five"
                );
            }
        }
    }
}

/// "Its top dies first and its low modes last", and a bigger plate is
/// lower and rings longer.
#[test]
fn a_cymbals_top_dies_first_and_a_bigger_one_is_lower_and_longer() {
    let ring = |tone: MetalTone, seed: u32| {
        let mut cymbal = Metal::new(RATE, seed, tone);
        cymbal.hit(1.0);
        take(3 * RATE as usize, || cymbal.run())
    };
    // How much of a stretch of the ring is above `hz`.
    let top = |x: &[f32], hz: f32| {
        let bands = [(hz, 20_000.0), (100.0, 20_000.0)];
        let p = crate::measure::band_power(x, RATE, 4096, 1024, &bands);
        p[0] / p[1]
    };
    let at = |seconds: f32| (seconds * RATE) as usize;
    for (name, tone) in cymbals() {
        if tone.ring < 0.8 {
            continue;
        }
        for seed in 1..=3 {
            // Above its shimmer, early in the ring and later in it.
            let x = ring(tone, seed);
            let later = tone.ring * 0.4;
            let (early, late) = (
                top(&x[at(0.05)..at(0.3)], tone.shimmer),
                top(&x[at(later)..at(later + 0.25)], tone.shimmer),
            );
            assert!(
                late < 0.8 * early,
                "{name}, seed {seed}: {early} then {late}"
            );
        }
    }
    for tone in [MetalTone::RIDE, MetalTone::CRASH, MetalTone::CHINA] {
        let (small, big) = (tone.sized(0.8), tone.sized(1.25));
        assert!(big.ring > small.ring && big.shimmer < small.shimmer && big.low < small.low);
        let (a, b) = (ring(small, 2), ring(big, 2));
        assert!(top(&b[at(0.05)..at(0.4)], 5000.0) < top(&a[at(0.05)..at(0.4)], 5000.0));
    }
    // A size past the range is the end of the range; one that is no
    // number is the cymbal as it is.
    assert_eq!(MetalTone::CRASH.sized(1e9), MetalTone::CRASH.sized(4.0));
    assert_eq!(MetalTone::CRASH.sized(-2.0), MetalTone::CRASH.sized(0.25));
    assert_eq!(MetalTone::CRASH.sized(f32::NAN), MetalTone::CRASH);
    // It rings for its time, an open hat eight times a closed one, and a
    // hand on it stops it.
    let lasts = |tone: MetalTone, choke: bool| {
        let mut plate = Metal::new(RATE, 5, tone);
        plate.hit(1.0);
        let mut n = 0;
        while !plate.done() {
            if choke && n == 4800 {
                plate.choke();
            }
            plate.run();
            n += 1;
        }
        n as f32 / RATE
    };
    for tone in [MetalTone::HAT, MetalTone::HAT.open(), MetalTone::CHINA] {
        assert_near(lasts(tone, false), tone.ring * 4.0 / 3.0, 1.03);
    }
    assert_eq!(MetalTone::HAT.open().ring, 8.0 * MetalTone::HAT.ring);
    assert!(lasts(MetalTone::CRASH, true) < 0.2);
    // Pitched far up, its modes past what the rate carries are left out:
    // a small plate is quieter up there, never folded back down.
    let tiny = MetalTone::HAT.sized(0.25);
    let mut plate = Metal::new(RATE, 5, tiny);
    plate.hit(1.0);
    assert_finite(&take(4800, || plate.run()));
    assert!(tiny.shimmer > 0.45 * RATE);
}

/// What every voice of this crate's drums does.
trait Voice {
    fn hit(&mut self, vel: f32);
    fn done(&self) -> bool;
    fn run(&mut self) -> f32;
}

macro_rules! voices {
    ($($kind:ty),*) => {$(
        impl Voice for $kind {
            fn hit(&mut self, vel: f32) {
                <$kind>::hit(self, vel)
            }
            fn done(&self) -> bool {
                <$kind>::done(self)
            }
            fn run(&mut self) -> f32 {
                <$kind>::run(self)
            }
        }
    )*};
}

voices!(
    Drum, Metal, Kick808, Snare808, Tom808, Hat808, Cymbal808, Cowbell808, Clap808, Kick909,
    Snare909, Tom909, Hat909, Ride909, Clap909
);

/// Every voice of the two machines, by name.
fn machines(rate: f32, seed: u32) -> Vec<(&'static str, Box<dyn Voice>)> {
    let mut open808 = Hat808::new(rate, seed);
    open808.open = true;
    let mut open909 = Hat909::new(rate, seed);
    open909.open = true;
    vec![
        ("808 kick", Box::new(Kick808::new(rate, seed))),
        ("808 snare", Box::new(Snare808::new(rate, seed))),
        ("808 tom", Box::new(Tom808::new(rate, seed))),
        ("808 hat", Box::new(Hat808::new(rate, seed))),
        ("808 open hat", Box::new(open808)),
        ("808 cymbal", Box::new(Cymbal808::new(rate, seed))),
        ("808 cowbell", Box::new(Cowbell808::new(rate, seed))),
        ("808 clap", Box::new(Clap808::new(rate, seed))),
        ("909 kick", Box::new(Kick909::new(rate, seed))),
        ("909 snare", Box::new(Snare909::new(rate, seed))),
        ("909 tom", Box::new(Tom909::new(rate, seed))),
        ("909 hat", Box::new(Hat909::new(rate, seed))),
        ("909 open hat", Box::new(open909)),
        ("909 ride", Box::new(Ride909::new(rate, seed))),
        ("909 clap", Box::new(Clap909::new(rate, seed))),
    ]
}

/// A stroke at `vel`, run until it is done.
fn stroke(voice: &mut dyn Voice, vel: f32) -> Vec<f32> {
    voice.hit(vel);
    let mut x = Vec::new();
    while !voice.done() {
        x.push(voice.run());
        assert!(x.len() < 2_000_000, "it never ends");
    }
    x
}

/// Where the middle of `x`'s power lies, Hz.
fn centre(x: &[f32]) -> f32 {
    let (mut at, mut all) = (0.0f64, 0.0f64);
    crate::measure::spectra(x, 2048, 512, |bins| {
        for (k, power) in bins.iter().enumerate() {
            at += k as f64 * f64::from(RATE) / 2048.0 * f64::from(*power);
            all += f64::from(*power);
        }
    });
    (at / all.max(1e-30)) as f32
}

/// The power of `x` between `low` and `high` Hz, dB.
fn band_db(x: &[f32], low: f32, high: f32) -> f32 {
    crate::measure::db(crate::measure::band_power(x, RATE, 128, 32, &[(low, high)])[0])
}

/// Seconds until `x` is `down` dB under its loudest twentieth of a second
/// for good.
fn falls(x: &[f32], down: f32, window: usize) -> f32 {
    let levels: Vec<f32> = x
        .chunks(window)
        .map(|c| crate::measure::amp_db(rms(c)))
        .collect();
    let top = levels.iter().copied().fold(f32::MIN, f32::max);
    let last = levels.iter().rposition(|l| *l > top - down);
    last.map_or(0.0, |k| (k + 1) as f32 * window as f32 / RATE)
}

fn at(seconds: f32) -> usize {
    (seconds * RATE) as usize
}

/// A snare's wires are heard with its head, not far under it, at every
/// setting of them (nothing switches them in); and a harder stroke is a
/// brighter one, on a snare by a third at the least.
#[test]
fn a_snares_wires_sit_by_its_head_and_a_harder_stroke_is_brighter() {
    let stroke = |tone: DrumTone, vel: f32, seed: u32| {
        let mut drum = Drum::new(RATE, seed, tone);
        drum.hit(vel);
        take(at(0.4), || drum.run())
    };
    for seed in 1..=4 {
        for vel in [0.8, 1.0] {
            let x = stroke(DrumTone::SNARE, vel, seed);
            let first = &x[..at(0.05)];
            let (head, wires) = (
                band_db(first, 100.0, 1000.0),
                band_db(first, 3000.0, 8000.0),
            );
            assert!(
                (head - wires).abs() < 8.0,
                "seed {seed} at {vel}: head {head} dB, wires {wires} dB"
            );
        }
        let (soft, hard) = (
            centre(&stroke(DrumTone::SNARE, 0.25, seed)[..at(0.2)]),
            centre(&stroke(DrumTone::SNARE, 1.0, seed)[..at(0.2)]),
        );
        assert!(
            hard > 1.35 * soft && hard < 2.5 * soft,
            "seed {seed}: {soft} Hz soft, {hard} Hz hard"
        );
        // A tom has no wires to brighten: its head and stick do.
        let (soft, hard) = (
            centre(&stroke(DrumTone::TOM, 0.25, seed)[..at(0.2)]),
            centre(&stroke(DrumTone::TOM, 1.0, seed)[..at(0.2)]),
        );
        assert!(hard > 1.03 * soft, "tom: {soft} Hz soft, {hard} Hz hard");
    }
    // More wires, more of them, every step of the way and by no leap.
    let wires = |amount: f32| {
        let tone = DrumTone {
            wires: amount,
            ..DrumTone::SNARE
        };
        let x = stroke(tone, 1.0, 2);
        band_db(&x[..at(0.05)], 3000.0, 8000.0)
    };
    let steps: Vec<f32> = (1..=14).map(|k| wires(0.1 * k as f32)).collect();
    for pair in steps.windows(2) {
        assert!(
            pair[1] > pair[0] && pair[1] < pair[0] + 6.5,
            "the wires step from {} to {} dB",
            pair[0],
            pair[1]
        );
    }
}

/// "No two strokes are alike" (a roll is no machine gun), "the same
/// strokes on the same seed are the same sound".
#[test]
fn no_two_strokes_of_a_drum_are_alike_and_the_same_seed_is_the_same_drum() {
    for tone in [DrumTone::SNARE, DrumTone::TOM, DrumTone::KICK] {
        let strokes = |seed: u32| {
            let mut drum = Drum::new(RATE, seed, tone);
            let all: Vec<Vec<f32>> = (0..6)
                .map(|_| {
                    drum.hit(0.8);
                    take(at(0.25), || drum.run())
                })
                .collect();
            all
        };
        let (a, b) = (strokes(5), strokes(5));
        assert_eq!(a, b);
        assert!(strokes(6) != a);
        // Each stroke its own: a little off the others in pitch (and never
        // far), and so in every sample.
        let pitches: Vec<f32> = a
            .iter()
            .map(|x| loudest(&x[at(0.05)..], RATE, tone.hz * 0.9, tone.hz * 1.1))
            .collect();
        for (k, (x, hz)) in a.iter().zip(&pitches).enumerate() {
            assert!((hz / tone.hz - 1.0).abs() < 0.02, "stroke {k} at {hz} Hz");
            for other in a.iter().skip(k + 1) {
                assert!(x != other);
                let apart = x.iter().zip(other).map(|(p, q)| p - q).collect::<Vec<_>>();
                assert!(rms(&apart) > 0.02 * rms(x), "two strokes are one");
            }
        }
        let (low, high) = pitches
            .iter()
            .fold((f32::MAX, 0.0f32), |(l, h), p| (l.min(*p), h.max(*p)));
        assert!(high > low, "every stroke at {low} Hz");
    }
}

/// [`Drum::run_stereo`]: the close microphone where it is panned, and the
/// pair overhead, later, softer, and not the same on both sides.
#[test]
fn a_drum_is_heard_close_and_from_overhead() {
    let heard = |pan: f32| {
        let mut drum = Drum::new(RATE, 3, DrumTone::SNARE);
        drum.hit(1.0);
        take2(at(0.3), || drum.run_stereo(pan))
    };
    let close = {
        let mut drum = Drum::new(RATE, 3, DrumTone::SNARE);
        drum.hit(1.0);
        take(at(0.3), || drum.run())
    };
    let (left, right) = heard(0.0);
    assert_finite(&left);
    assert_finite(&right);
    // In the middle it is as loud on both sides, and they are two sounds.
    assert_near(rms(&left), rms(&right), 1.1);
    let apart: Vec<f32> = left.iter().zip(&right).map(|(l, r)| l - r).collect();
    assert!(rms(&apart) > 0.05 * rms(&left));
    // Most of each side is the close microphone.
    let near = std::f32::consts::FRAC_1_SQRT_2;
    let rest: Vec<f32> = left.iter().zip(&close).map(|(l, c)| l - near * c).collect();
    assert!(rms(&rest) < 0.5 * near * rms(&close));
    assert!(rms(&rest) > 0.1 * near * rms(&close));
    // Nothing is heard overhead before the sound has got there.
    let first = close.iter().position(|v| v.abs() > 1e-3).unwrap();
    assert!(rest[..first + at(0.001)].iter().all(|v| v.abs() < 1e-3));
    // Panned, it is on its side, and still overhead on the other.
    let (left, right) = heard(-1.0);
    assert!(rms(&left) > 3.0 * rms(&right) && rms(&right) > 0.02 * rms(&left));
    let (left, right) = heard(f32::NAN);
    assert_near(rms(&left), rms(&right), 1.1);
}

/// A cymbal struck harder is brighter, not only louder: from a soft
/// stroke (0.25) to a full one its middle rises 1.5 to 3.5 kHz, on every
/// plate. A crash rings three to six seconds, and its top builds after
/// the stick: there is more of it 20 to 50 ms in than in the first 5.
#[test]
fn a_cymbal_struck_harder_is_brighter_and_a_crash_blooms() {
    let stroke = |tone: MetalTone, vel: f32, seed: u32, seconds: f32| {
        let mut plate = Metal::new(RATE, seed, tone);
        plate.hit(vel);
        take(at(seconds), || plate.run())
    };
    for (name, tone) in [
        ("hat", MetalTone::HAT),
        ("open hat", MetalTone::HAT.open()),
        ("ride", MetalTone::RIDE),
        ("crash", MetalTone::CRASH),
        ("china", MetalTone::CHINA),
    ] {
        for seed in 1..=4 {
            let (soft, hard) = (
                centre(&stroke(tone, 0.25, seed, 0.4)),
                centre(&stroke(tone, 1.0, seed, 0.4)),
            );
            assert!(
                (1500.0..3500.0).contains(&(hard - soft)),
                "{name}, seed {seed}: {soft} Hz soft, {hard} Hz hard"
            );
        }
    }
    for seed in 1..=3 {
        let x = stroke(MetalTone::CRASH, 1.0, seed, 7.0);
        let rings = falls(&x, 60.0, 2400);
        assert!((3.0..6.0).contains(&rings), "a crash rings {rings} s");
        let top = |from: f32, to: f32| band_db(&x[at(from)..at(to)], 6000.0, 14_000.0);
        let (stick, bloom) = (top(0.0, 0.005), top(0.02, 0.05));
        assert!(
            bloom > stick + 2.0,
            "seed {seed}: {stick} dB at the stick, {bloom} dB after"
        );
        // A soft stroke hardly bends the plate: its top builds less.
        let soft = stroke(MetalTone::CRASH, 0.25, seed, 0.1);
        let top = |from: f32, to: f32| band_db(&soft[at(from)..at(to)], 6000.0, 14_000.0);
        assert!(top(0.02, 0.05) - top(0.0, 0.005) < bloom - stick);
    }
    // A pair of hats: the pedal stops the open ones in under a tenth of a
    // second, and loose on each other they are not the sound of one
    // plate.
    let mut hats = Metal::new(RATE, 3, MetalTone::HAT.open());
    hats.hit(1.0);
    let mut x = take(at(0.1), || hats.run());
    hats.choke();
    x.extend(take(at(0.4), || hats.run()));
    assert!(falls(&x[at(0.1)..], 60.0, 240) < 0.1);
    let one = MetalTone {
        sizzle: 0.0,
        ..MetalTone::HAT.open()
    };
    assert!(stroke(one, 1.0, 3, 0.3) != stroke(MetalTone::HAT.open(), 1.0, 3, 0.3));
    assert_eq!(MetalTone::RIDE.open().sizzle, 0.0);
}

/// Each machine voice: silent until hit, then sounds, then ends; as loud
/// as its stroke and never past full scale; the same for the same seed;
/// as long at every rate; and no sample that is no number, whatever the
/// stroke or the rate.
#[test]
fn every_machine_voice_is_silent_until_hit_sounds_then_ends() {
    for (k, (name, mut voice)) in machines(RATE, 3).into_iter().enumerate() {
        assert!(voice.done(), "{name} starts done");
        assert!(take(100, || voice.run()).iter().all(|v| *v == 0.0));
        let full = stroke(voice.as_mut(), 1.0);
        assert_finite(&full);
        assert!(
            peak(&full) > 0.4 && peak(&full) < 1.2,
            "{name} peaks at {}",
            peak(&full)
        );
        assert!(take(100, || voice.run()).iter().all(|v| *v == 0.0));
        for vel in [0.05, 0.25, 0.6] {
            let x = stroke(voice.as_mut(), vel);
            assert_finite(&x);
            assert!(
                peak(&x) > 0.3 * vel * peak(&full) && peak(&x) < 1.6 * vel.sqrt() * peak(&full),
                "{name} at {vel} peaks at {}",
                peak(&x)
            );
        }
        assert!(stroke(voice.as_mut(), 0.0).iter().all(|v| *v == 0.0));
        assert!(stroke(voice.as_mut(), f32::NAN).iter().all(|v| *v == 0.0));
        // Struck again as it rings, it starts again.
        voice.hit(0.8);
        take(300, || voice.run());
        voice.hit(0.8);
        let again: Vec<f32> = std::iter::from_fn(|| (!voice.done()).then(|| voice.run())).collect();
        assert_finite(&again);
        assert!(peak(&again) > 0.2);
        // The same seed is the same voice.
        let twice = [(); 2].map(|()| {
            let (_, mut voice) = machines(RATE, 9).into_iter().nth(k).unwrap();
            let mut x = stroke(voice.as_mut(), 0.9);
            x.extend(stroke(voice.as_mut(), 0.4));
            x
        });
        assert_eq!(twice[0], twice[1], "{name}");
        // As long at any rate, and whole at a rate that is none.
        let seconds = RATES.map(|rate| {
            let (_, mut voice) = machines(rate, 3).into_iter().nth(k).unwrap();
            stroke(voice.as_mut(), 1.0).len() as f32 / rate
        });
        assert_near(seconds[0], seconds[1], 1.1);
        assert_near(seconds[2], seconds[1], 1.1);
        for rate in [0.0, -1.0, f32::NAN, f32::INFINITY, 30.0, 3000.0] {
            let (_, mut voice) = machines(rate, 3).into_iter().nth(k).unwrap();
            voice.hit(1.0);
            assert_finite(&take(2000, || voice.run()));
        }
    }
}

/// The README's second promise, for what this file tries: nothing
/// allocates while it runs.
#[test]
fn no_drum_allocates_while_it_runs() {
    let mut voices = machines(RATE, 4);
    voices.push(("snare", Box::new(Drum::new(RATE, 4, DrumTone::SNARE))));
    voices.push(("crash", Box::new(Metal::new(RATE, 4, MetalTone::CRASH))));
    voices.push(("hats", Box::new(Metal::new(RATE, 4, MetalTone::HAT.open()))));
    let mut wide = Drum::new(RATE, 5, DrumTone::TOM);
    let mut plate = Metal::new(RATE, 5, MetalTone::CHINA);
    let mut sum = 0.0;
    let mut played = || {
        let before = assert_no_alloc::violation_count();
        assert_no_alloc::assert_no_alloc(|| {
            for round in 0..3 {
                for (_, voice) in &mut voices {
                    voice.hit(0.3 + 0.3 * round as f32);
                }
                wide.hit(0.9);
                plate.hit(0.9);
                for i in 0..4000 {
                    for (_, voice) in &mut voices {
                        sum += voice.run();
                    }
                    sum += wide.run_stereo(-0.4).0 + plate.run();
                    if i == 3000 {
                        wide.choke();
                        plate.choke();
                    }
                }
            }
        });
        assert_no_alloc::violation_count() - before
    };
    // (Another test shows that the count counts, by allocating once where
    // it may not: if that fell in this run, the next is clean.)
    assert!(played() == 0 || played() == 0, "a drum allocated as it ran");
    assert!(sum.is_finite());
}

/// "Settles on the note asked", with hardly a click: what of it is above
/// 1 kHz is 25 dB and more under the drum.
#[test]
fn the_808_kick_settles_on_its_note_with_hardly_a_click() {
    for tune in [45.0, 50.0, 55.0, 80.0] {
        let mut kick = Kick808::new(RATE, 1);
        kick.tune = tune;
        let x = stroke(&mut kick, 1.0);
        let body = &x[at(0.15)..at(0.45)];
        let found = loudest(body, RATE, 0.7 * tune, 1.4 * tune);
        assert!(
            (found / tune - 1.0).abs() < 0.03,
            "tuned to {tune} it settles at {found}"
        );
        // It starts above its note: the pulse knocks it up, and the leak
        // after it holds it there a little.
        let early = periods(&x[..at(0.08)], RATE);
        assert!(early.iter().any(|(_, hz)| *hz > 1.04 * tune));
        let mut hp = Biquad::highpass(RATE, 1000.0, 0.7);
        let click: Vec<f32> = x.iter().map(|v| hp.run(*v)).collect();
        let under = crate::measure::amp_db(rms(&click) / rms(&x));
        assert!(under < -25.0, "tuned to {tune}: its click is {under} dB");
    }
    // `decay` is how long it rings.
    let lasts = |decay: f32| {
        let mut kick = Kick808::new(RATE, 1);
        kick.decay = decay;
        falls(&stroke(&mut kick, 1.0), 40.0, 480)
    };
    assert!(lasts(1.2) > 1.6 * lasts(0.4));
}

/// "There is no noise in it": an 808 hat is lines (the odd multiples of
/// the six squares' pitches, and their sums and differences out of the
/// swinging amplifier), the strongest of them one of the squares' own,
/// and between them it is 28 dB and more under that; a hat with noise in
/// it has a floor there, 20 dB higher.
#[test]
fn an_808_hat_is_six_squares_and_no_noise() {
    // How much of it its sixty strongest lines hold, and how far under
    // its strongest line the middle one of all its bins lies, dB.
    let lines = |x: &[f32]| {
        let mut mean = vec![0.0f64; 4096];
        crate::measure::spectra(x, 8192, 2048, |bins| {
            for (m, b) in mean.iter_mut().zip(bins) {
                *m += f64::from(*b);
            }
        });
        let band = &mean[(5000.0 * 8192.0 / RATE) as usize..(12_000.0 * 8192.0 / RATE) as usize];
        let mut sorted = band.to_vec();
        sorted.sort_by(|a, b| b.total_cmp(a));
        let strongest = band
            .iter()
            .position(|p| *p == sorted[0])
            .map_or(0.0, |k| 5000.0 + k as f32 * RATE / 8192.0);
        let floor = 10.0 * (sorted[sorted.len() / 2] / sorted[0]).log10();
        (
            crate::measure::strongest(x, RATE, 12.0, 60),
            floor as f32,
            strongest,
        )
    };
    for seed in 1..=3 {
        let mut hat = Hat808::new(RATE, seed);
        (hat.open, hat.long) = (true, 4.0);
        hat.hit(1.0);
        let x = take(at(1.0), || hat.run());
        let (held, floor, strongest) = lines(&x[at(0.05)..]);
        assert!(
            held > 0.55 && floor < -28.0,
            "seed {seed}: {held} in sixty lines, the floor {floor} dB under"
        );
        let odd = |hz: f32| {
            let n = (strongest / hz).round();
            n % 2.0 == 1.0 && (strongest - n * hz).abs() < 8.0
        };
        assert!(
            [205.3, 304.4, 369.6, 522.7, 540.0, 800.0]
                .into_iter()
                .any(odd),
            "its strongest line is at {strongest} Hz"
        );
        // The six-square cymbal with noise mixed in, by the same measure.
        let mut noisy = Cymbal::hat(RATE, seed);
        (noisy.open, noisy.ring) = (true, 0.5);
        noisy.hit(1.0);
        let y = take(at(1.0), || noisy.run());
        let (held, floor, _) = lines(&y[at(0.05)..]);
        assert!(held < 0.2 && floor > -15.0, "{held}, {floor} dB");
    }
    // The cymbal and the cowbell are the same squares: no noise either.
    let mut cymbal = Cymbal808::new(RATE, 2);
    cymbal.decay = 6.0;
    cymbal.hit(1.0);
    let x = take(at(1.0), || cymbal.run());
    let (held, floor, _) = lines(&x[at(0.05)..]);
    assert!(held > 0.5 && floor < -22.0, "{held}, {floor} dB");
    let mut bell = Cowbell808::new(RATE, 2);
    let x = stroke(&mut bell, 1.0);
    assert!(crate::measure::strongest(&x, RATE, 20.0, 8) > 0.8);
    let found = loudest(&x[..at(0.1)], RATE, 2300.0, 2800.0);
    assert!(
        [2400.0, 2700.0]
            .iter()
            .any(|hz| (found / hz - 1.0).abs() < 0.01),
        "a cowbell at {found} Hz"
    );
    // A closed hat is over in a tenth of a second, an open one rings on,
    // and the closed one cuts it.
    let mut hat = Hat808::new(RATE, 1);
    let closed = stroke(&mut hat, 1.0).len();
    hat.open = true;
    let open = stroke(&mut hat, 1.0).len();
    assert!(falls(&stroke(&mut hat, 1.0), 40.0, 240) > 0.3);
    hat.hit(1.0);
    take(at(0.05), || hat.run());
    hat.choke();
    let cut = take(at(0.5), || hat.run());
    assert!(open > 3 * closed && falls(&cut, 40.0, 240) < 0.06);
}

/// "Dry": a 909 snare is 30 dB down in about a tenth of a second (a
/// room's worth of ring would be 60 dB down in over 220 ms: it is not),
/// and its body is at its note.
#[test]
fn the_snares_of_the_machines_are_dry_and_at_their_notes() {
    for seed in 1..=4 {
        let mut snare = Snare909::new(RATE, seed);
        let x = stroke(&mut snare, 1.0);
        let (thirty, sixty) = (falls(&x, 30.0, 240), falls(&x, 60.0, 240));
        assert!(
            thirty < 0.11 && sixty < 0.22,
            "seed {seed}: 30 dB down in {thirty} s, 60 in {sixty} s"
        );
    }
    let mut snare = Snare909::new(RATE, 1);
    snare.snappy = 0.0;
    let x = stroke(&mut snare, 1.0);
    let found = loudest(&x[at(0.03)..at(0.1)], RATE, 150.0, 230.0);
    assert!((found / 185.0 - 1.0).abs() < 0.06, "its body is at {found}");
    // The 808's two shells are at 180 and 330 Hz, and its snappy is all
    // of its top.
    let shells = |snappy: f32| {
        let mut snare = Snare808::new(RATE, 1);
        snare.snappy = snappy;
        stroke(&mut snare, 1.0)
    };
    let x = shells(0.0);
    for hz in [180.0, 330.0] {
        let found = loudest(&x[..at(0.1)], RATE, 0.85 * hz, 1.15 * hz);
        assert!((found / hz - 1.0).abs() < 0.04, "a shell at {found} Hz");
    }
    let top = |x: &[f32]| band_db(&x[..at(0.1)], 3000.0, 10_000.0);
    assert!(top(&shells(0.8)) > top(&shells(0.0)) + 20.0);
    assert!(falls(&shells(0.6), 60.0, 240) < 0.5);
}

/// A clap is hands landing one after another: the 808's three bursts
/// 10 ms apart before its tail. A 909 kick starts far above its note and
/// lands on it; a harder stroke on a 909 hat is a brighter one.
#[test]
fn the_claps_burst_and_the_909s_drums_sweep() {
    let mut clap = Clap808::new(RATE, 2);
    let x = stroke(&mut clap, 1.0);
    let loud = |from: f32| rms(&x[at(from)..at(from + 0.002)]);
    for burst in [0.01, 0.02, 0.03] {
        assert!(
            loud(burst + 0.0005) > 1.5 * loud(burst - 0.0025),
            "no burst at {burst} s"
        );
    }
    assert!(falls(&x, 40.0, 240) > 0.1);
    let found = loudest(&x, RATE, 600.0, 2400.0);
    assert!((800.0..1600.0).contains(&found), "a clap around {found} Hz");
    let mut clap = Clap909::new(RATE, 2);
    let y = stroke(&mut clap, 1.0);
    assert!(falls(&y, 40.0, 240) < falls(&x, 40.0, 240));
    for (name, tune, mut drum) in [
        (
            "kick",
            55.0,
            Box::new(Kick909::new(RATE, 1)) as Box<dyn Voice>,
        ),
        ("tom", 130.0, Box::new(Tom909::new(RATE, 1))),
    ] {
        let x = stroke(drum.as_mut(), 1.0);
        let found = loudest(&x[at(0.15)..at(0.35)], RATE, 0.7 * tune, 1.4 * tune);
        assert!((found / tune - 1.0).abs() < 0.05, "909 {name} at {found}");
        let early = periods(&x[..at(0.05)], RATE);
        assert!(early.iter().any(|(_, hz)| *hz > 1.3 * tune), "909 {name}");
    }
    for seed in 1..=3 {
        let bright = |vel: f32| {
            let mut hat = Hat909::new(RATE, seed);
            centre(&stroke(&mut hat, vel))
        };
        assert!(bright(1.0) > bright(0.25) + 200.0);
    }
}

/// Rates and knobs that are none: nothing, less than nothing, no number,
/// no end.
const NONE: [f32; 4] = [0.0, -48_000.0, f32::NAN, f32::INFINITY];
/// A rate low enough that the longest ring a knob can ask is soon run.
const SLOW: f32 = 16_000.0;

/// A cymbal, and the kick and cymbals before it, made at a rate that is
/// none: every sample a number, and done in the end.
#[test]
fn a_cymbal_at_a_rate_that_is_none_is_whole_and_ends() {
    for rate in NONE {
        for (name, tone) in cymbals() {
            let mut plate = Metal::new(rate, 2, tone);
            assert!(plate.done(), "{name} at {rate}");
            for vel in [1.0, f32::NAN, 0.3] {
                assert_finite(&stroke(&mut plate, vel));
            }
            plate.hit(1.0);
            plate.choke();
            let choked: Vec<f32> =
                std::iter::from_fn(|| (!plate.done()).then(|| plate.run())).collect();
            assert_finite(&choked);
        }
        for (name, mut drum) in Any::all(rate, 2) {
            drum.hit(f32::NAN);
            assert!(drum.ring().iter().all(|v| *v == 0.0), "{name} at {rate}");
            assert_finite(&drum.play(1.0));
            assert!(drum.done(), "{name} at {rate}");
        }
    }
}

/// A drum or cymbal with a knob that is no number, or has no end, still
/// sounds numbers and still ends; and the drum, set right again, sounds.
#[test]
fn a_tone_with_a_knob_that_is_none_is_whole_and_ends() {
    let bad = [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, 0.0];
    for bad in bad {
        let b = DrumTone::SNARE;
        let drums = [
            DrumTone { hz: bad, ..b },
            DrumTone { ring: bad, ..b },
            DrumTone { damp: bad, ..b },
            DrumTone { dull: bad, ..b },
            DrumTone { bend: bad, ..b },
            DrumTone { contact: bad, ..b },
            DrumTone { stick: bad, ..b },
            DrumTone { knock: bad, ..b },
            DrumTone { wires: bad, ..b },
            DrumTone { rattle: bad, ..b },
            DrumTone { under: bad, ..b },
            DrumTone { place: bad, ..b },
        ];
        for tone in drums {
            let mut drum = Drum::new(SLOW, 4, tone);
            assert_finite(&stroke(&mut drum, 1.0));
            drum.set(DrumTone::SNARE);
            let right = stroke(&mut drum, 1.0);
            assert_finite(&right);
            assert!(peak(&right) > 0.2, "{tone:?} then peaks {}", peak(&right));
            // (Set wrong as it rings, too.)
            drum.hit(1.0);
            take(200, || drum.run());
            drum.set(tone);
            assert_finite(&stroke(&mut drum, 0.7));
        }
        let c = MetalTone::CRASH;
        let plates = [
            MetalTone { low: bad, ..c },
            MetalTone { shimmer: bad, ..c },
            MetalTone { wash: bad, ..c },
            MetalTone { clang: bad, ..c },
            MetalTone { trash: bad, ..c },
            MetalTone { stick: bad, ..c },
            MetalTone { bloom: bad, ..c },
            MetalTone { ring: bad, ..c },
            MetalTone { sizzle: bad, ..c },
        ];
        for tone in plates {
            let mut plate = Metal::new(SLOW, 4, tone);
            assert_finite(&stroke(&mut plate, 1.0));
            assert_finite(&stroke(&mut plate, 0.4));
        }
    }
}

/// A machine voice with every knob no number, or with no end, sounds
/// numbers and ends; and with its knobs back, it is as loud as ever (no
/// filter in it is left holding what is no number).
#[test]
fn a_machine_voice_with_knobs_that_are_none_is_whole_and_comes_back() {
    macro_rules! spoiled {
        ($($kind:ident { $($knob:ident),* }),*) => {$(
            for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
                let good = $kind::new(SLOW, 3);
                let asked = peak(&stroke(&mut good.clone(), 1.0));
                let mut voice = good;
                $(voice.$knob = bad;)*
                assert_finite(&stroke(&mut voice, 1.0));
                // (And set wrong as it rings.)
                $(voice.$knob = good.$knob;)*
                voice.hit(1.0);
                take(200, || voice.run());
                $(voice.$knob = bad;)*
                assert_finite(&take(2000, || voice.run()));
                assert_finite(&stroke(&mut voice, 0.6));
                $(voice.$knob = good.$knob;)*
                let back = stroke(&mut voice, 1.0);
                assert_finite(&back);
                assert!(
                    peak(&back) > 0.5 * asked,
                    "{} with {bad}, then right: peaks {} for {asked}",
                    stringify!($kind),
                    peak(&back)
                );
            }
        )*};
    }
    spoiled!(
        Kick808 {
            tune,
            decay,
            tone,
            attack,
            sigh,
            drive
        },
        Tom808 {
            tune,
            decay,
            attack
        },
        Snare808 {
            tune,
            tone,
            decay,
            snappy
        },
        Hat808 {
            tune,
            tone,
            decay,
            long
        },
        Cymbal808 { tune, tone, decay },
        Cowbell808 {
            tune,
            decay,
            band_hz,
            upper
        },
        Clap808 { tone, decay },
        Kick909 {
            tune,
            decay,
            punch,
            click,
            drive
        },
        Tom909 { tune, decay },
        Snare909 { tune, tone, snappy },
        Hat909 { tune, decay, long },
        Ride909 { tune, decay },
        Clap909 { tone, decay }
    );
    // The kick before them, the same.
    let good = Kick::new(SLOW, 3);
    for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        let mut kick = good.clone();
        (kick.tune, kick.punch, kick.decay) = (bad, bad, bad);
        (kick.click, kick.drive) = (bad, bad);
        kick.hit(1.0);
        let x: Vec<f32> = std::iter::from_fn(|| (!kick.done()).then(|| kick.run())).collect();
        assert_finite(&x);
        assert!(x.len() < 2_000_000);
    }
}

/// A mode set with what is no number is a silent one, and a mode leaned
/// off its pitch never rings longer for it.
#[test]
fn a_mode_that_is_no_number_is_silent_and_a_leaned_one_never_grows() {
    for (hz, t60, amp) in [
        (f32::INFINITY, 1.0, f32::INFINITY),
        (f32::NAN, 1.0, 1.0),
        (440.0, f32::NAN, 1.0),
        (440.0, 1.0, f32::INFINITY),
    ] {
        let mut bank = crate::modal::Modal::<2>::new(RATE, [(440.0, 1.0, 1.0), (hz, t60, amp)]);
        bank.strike(0.0);
        assert_finite(&take(100, || bank.run(0.0)));
        bank.strike(1.0);
        assert_finite(&take(100, || bank.run(1.0)));
        assert!(bank.level().is_finite());
    }
    let mut bank = crate::modal::Modal::<1>::new(RATE, [(22_000.0, 1e6, 1.0)]);
    bank.strike(1.0);
    bank.lean(0, 0.05);
    take(10 * RATE as usize, || bank.run(0.0));
    assert!(bank.level() <= 1.0, "it grew to {}", bank.level());
}

/// A cymbal's body is there with the stroke and gone while the top still
/// rings, and one without is the plate it always was.
#[test]
fn a_cymbals_body_is_soon_gone_and_its_top_rings_on() {
    use crate::drum::{Metal, MetalTone};
    let ring = |tone: MetalTone| -> Vec<f32> {
        let mut m = Metal::new(48_000.0, 7, tone);
        m.hit_tuned(0.9, 1.0);
        (0..48_000).map(|_| m.run()).collect()
    };
    let low = |x: &[f32]| {
        let mut f = crate::Biquad::lowpass(48_000.0, 1000.0, 0.7);
        x.iter().map(|x| f.run(*x).powi(2)).sum::<f32>()
    };
    let (bare, full) = (
        ring(MetalTone::CRASH),
        ring(MetalTone::CRASH.with_body(1.2, 0.55)),
    );
    let (early, late) = (0..9_600, 38_400..48_000);
    assert!(low(&full[early.clone()]) > 4.0 * low(&bare[early.clone()]));
    let fallen = low(&full[late.clone()]) / low(&full[early.clone()]);
    let all = |x: &[f32]| x.iter().map(|x| x * x).sum::<f32>();
    let top = all(&full[late]) / all(&full[early]);
    assert!(fallen < 0.2 * top, "body {fallen}, all {top}");
}

/// Pressed, a full stroke has less of a peak for what it rings, and a ghost
/// note is still a ghost.
#[test]
fn a_pressed_drum_is_thicker_and_its_ghosts_stay_soft() {
    let hit = |press: f32, vel: f32| {
        let mut d = Drum::new(
            48_000.0,
            3,
            DrumTone {
                press,
                ..DrumTone::SNARE
            },
        );
        d.hit(vel);
        let x: Vec<f32> = (0..9_600).map(|_| d.run()).collect();
        let level = (x.iter().map(|x| x * x).sum::<f32>() / x.len() as f32).sqrt();
        (level, x.iter().fold(0.0f32, |m, x| m.max(x.abs())) / level)
    };
    let (bare, pressed) = (hit(0.0, 1.0), hit(2.0, 1.0));
    assert!(pressed.0 > 1.3 * bare.0, "{pressed:?} {bare:?}");
    assert!(pressed.1 < 0.9 * bare.1, "{pressed:?} {bare:?}");
    let (bare, pressed) = (hit(0.0, 0.25), hit(2.0, 0.25));
    assert!(pressed.0 < 1.2 * bare.0, "{pressed:?} {bare:?}");
}

/// Live acoustic cymbals vary from stroke to stroke, while steady (machine)
/// plates keep fixed gain and modal weights across equal strokes.
#[test]
fn a_live_cymbal_varies_per_stroke_while_a_steady_plate_stays_even() {
    use crate::drum::{Metal, MetalTone};
    let tone = MetalTone {
        wash: 0.0,
        sizzle: 0.0,
        stick: 0.0,
        bloom: 0.0,
        ring: 0.12,
        ..MetalTone::HAT
    };
    let hit_rms = |steady: bool| -> Vec<f32> {
        let mut m = Metal::new(RATE, 11, tone);
        if steady {
            m = m.steady();
        }
        (0..8)
            .map(|_| {
                m.hit(0.8);
                let x = take((0.15 * RATE) as usize, || m.run());
                rms(&x)
            })
            .collect()
    };
    let spread_db = |v: &[f32]| -> f32 {
        let hi = v.iter().copied().fold(0.0f32, f32::max);
        let lo = v.iter().copied().fold(f32::MAX, f32::min);
        20.0 * (hi / lo.max(1e-12)).log10()
    };
    let live_rng = spread_db(&hit_rms(false));
    let steady_rng = spread_db(&hit_rms(true));
    assert!(
        live_rng > 0.8 && live_rng < 4.5 && live_rng > 2.0 * steady_rng,
        "live hat stroke range {live_rng:.2} dB vs steady {steady_rng:.2} dB"
    );
    assert!(
        steady_rng < 0.5,
        "steady hat stroke range {steady_rng:.2} dB should stay tight"
    );
}

/// Drum expressive controls (`place`, `damp`, `bright`, `wires_scale`,
/// `ring_scale`) move the sound cleanly with zero NaN, and center-to-rim
/// `place` brightens the snare as real positional recordings do.
#[test]
fn drum_and_metal_expressive_controls_move_sound_cleanly() {
    let run_drum = |tone: DrumTone, set: fn(&mut Drum)| -> Vec<f32> {
        let mut d = Drum::new(RATE, 13, tone);
        set(&mut d);
        d.hit(0.9);
        let x = take(at(0.35), || d.run());
        assert_finite(&x);
        x
    };
    let center = run_drum(DrumTone::SNARE, |d| d.place = Some(0.05));
    let rim = run_drum(DrumTone::SNARE, |d| d.place = Some(0.92));
    assert!(
        centre(&rim) > 1.15 * centre(&center),
        "snare rim {} Hz should be brighter than center {} Hz",
        centre(&rim),
        centre(&center)
    );
    let tone_center = run_drum(
        DrumTone {
            place: 0.05,
            under: 0.0,
            ..DrumTone::TOM
        },
        |_| {},
    );
    let tone_rim = run_drum(
        DrumTone {
            place: 0.92,
            under: 0.0,
            ..DrumTone::TOM
        },
        |_| {},
    );
    assert!(
        centre(&tone_rim) > 1.15 * centre(&tone_center),
        "open-backed rim {} Hz should be brighter than center {} Hz",
        centre(&tone_rim),
        centre(&tone_center)
    );
    let two_heads = run_drum(DrumTone::TOM, |_| {});
    let one_head = run_drum(
        DrumTone {
            under: 0.0,
            ..DrumTone::TOM
        },
        |_| {},
    );
    assert!(
        two_heads != one_head,
        "an open-backed single head should differ from two heads on a closed shell"
    );
    let open = run_drum(DrumTone::TOM, |_| {});
    let damped = run_drum(DrumTone::TOM, |d| d.damp = 0.85);
    assert!(
        rms(&damped[at(0.12)..]) < 0.5 * rms(&open[at(0.12)..]),
        "damped tom should decay much faster"
    );
    let snares_on = run_drum(DrumTone::SNARE, |d| d.wires_scale = 1.0);
    let snares_off = run_drum(DrumTone::SNARE, |d| d.wires_scale = 0.0);
    assert!(
        band_db(&snares_off[..at(0.1)], 2000.0, 9000.0)
            < band_db(&snares_on[..at(0.1)], 2000.0, 9000.0) - 4.0,
        "snares off should drop high wire rattle"
    );

    // Hi-hat continuous pedal: closed -> semi-open -> open grows ring & opens bronze body;
    // closing the pedal mid-ring damps the sounding plates cleanly.
    let hat_tone = MetalTone::HAT.with_body(0.09, 0.07);
    let run_hat = |pedal: f32| -> Vec<f32> {
        let mut m = Metal::new(RATE, 17, hat_tone);
        m.set_pedal(pedal);
        m.hit(0.9);
        let x = take(at(0.5), || m.run());
        assert_finite(&x);
        x
    };
    let h_closed = run_hat(0.0);
    let h_open = run_hat(1.0);
    assert!(
        rms(&h_open[at(0.12)..]) > 3.0 * rms(&h_closed[at(0.12)..]),
        "open pedal hat should ring far longer than closed"
    );
    // Mid-ring pedal close damps ringing open hat smoothly.
    let mut m = Metal::new(RATE, 17, hat_tone);
    m.set_pedal(1.0);
    m.hit(0.9);
    let mut closing = take(at(0.08), || m.run());
    m.set_pedal(0.0);
    closing.extend(take(at(0.25), || m.run()));
    assert_finite(&closing);
    assert!(
        rms(&closing[at(0.20)..]) < 0.25 * rms(&h_open[at(0.20)..at(0.33)]),
        "closing pedal mid-ring should damp open hat"
    );
    // Ride bell (place 0.0) vs edge (place 1.0)
    let mut bell = Metal::new(RATE, 21, MetalTone::RIDE.with_body(0.55, 0.9));
    bell.place = 0.0;
    bell.hit(0.9);
    let xb = take(at(0.35), || bell.run());
    let mut edge = Metal::new(RATE, 21, MetalTone::RIDE.with_body(0.55, 0.9));
    edge.place = 1.0;
    edge.hit(0.9);
    let xe = take(at(0.35), || edge.run());
    assert_finite(&xb);
    assert_finite(&xe);
    assert!(xb != xe, "ride bell and edge must differ");
}
