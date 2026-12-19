//! The transport: what its words promise of a motor, a flywheel, a head,
//! a tape and a groove, measured on signals made here.

use super::*;
use crate::read::cubic;
use crate::transport::{
    Disc, Drive, FOLDED, Flaws, Format, HISS, Head, MOST_DRIVE, Motor, Oxide, Splice, Stylus,
    Transport,
};

/// The machines the module names.
const MACHINES: [(&str, Drive); 3] = [
    ("cassette", Drive::CASSETTE),
    ("reel", Drive::REEL),
    ("turntable", Drive::TURNTABLE),
];

/// A machine with no flaws, at rest.
fn machine(rate: f32, drive: Drive) -> Transport {
    Transport::new(rate, drive, Flaws::NONE, 1)
}

/// Seconds from `how` (a brake, or the power cut) to rest: the speed never
/// rising on the way, and at rest exactly.
#[track_caller]
fn run_down(mut t: Transport, how: Motor, rate: f32) -> f32 {
    t.motor(how);
    let mut before = t.speed();
    for i in 0..(40.0 * rate) as usize {
        t.run();
        let now = t.speed();
        assert!(now <= before, "the speed rose in a stop: {before} to {now}");
        if now == 0.0 {
            return i as f32 / rate;
        }
        before = now;
    }
    panic!("it never came to rest");
}

/// The speed of a machine over `seconds`, a sample each.
fn speeds(t: &mut Transport, seconds: f32, rate: f32) -> Vec<f32> {
    take((seconds * rate) as usize, || {
        t.run();
        t.speed()
    })
}

fn db(x: f32) -> f32 {
    20.0 * x.max(1e-12).log10()
}

/// The frequency of each cycle of `x` (Hz): between the places it rises
/// through zero, each found on the line between two samples.
fn cycles(x: &[f32], rate: f32) -> Vec<f32> {
    let rises: Vec<f32> = (x.windows(2).enumerate())
        .filter(|(_, w)| w[0] < 0.0 && w[1] >= 0.0)
        .map(|(i, w)| i as f32 + w[0] / (w[0] - w[1]))
        .collect();
    rises.windows(2).map(|w| rate / (w[1] - w[0])).collect()
}

/// A stop: the speed falls to rest and never rises; the brake stops it
/// sooner than its bearing does; it takes longer the more inertia it has
/// and less the harder the brake; and at rest the head stays where it is.
/// The same seconds at any rate.
#[test]
fn a_stop_falls_to_rest_and_takes_what_its_inertia_and_brake_give() {
    for (name, drive) in MACHINES {
        let braked = run_down(machine(RATE, drive).rolling(), Motor::Brake, RATE);
        let coasted = run_down(machine(RATE, drive).rolling(), Motor::Coast, RATE);
        assert!(
            (0.02..2.0).contains(&braked),
            "{name}: braked in {braked} s"
        );
        assert!(
            coasted > 3.0 * braked,
            "{name}: {coasted} s freewheeling, {braked} s braked"
        );
        let heavy = Drive {
            inertia: 2.0 * drive.inertia,
            ..drive
        };
        let heavier = run_down(machine(RATE, heavy).rolling(), Motor::Brake, RATE);
        assert!(heavier > 1.8 * braked, "{name}: {heavier} s with twice the inertia");
        let hard = Drive {
            brake: 2.0 * drive.brake,
            ..drive
        };
        let harder = run_down(machine(RATE, hard).rolling(), Motor::Brake, RATE);
        assert!(harder < 0.65 * braked, "{name}: {harder} s with twice the brake");
        for rate in RATES {
            let at = run_down(machine(rate, drive).rolling(), Motor::Brake, rate);
            assert_near(at, braked, 1.02);
        }
    }
    let mut t = machine(RATE, Drive::CASSETTE).rolling();
    t.motor(Motor::Brake);
    for _ in 0..RATE as usize {
        t.run();
    }
    let rest = t.run();
    let after = t.run();
    assert_eq!((rest.speed, after.speed), (0.0, 0.0));
    assert_eq!(rest.at, after.at);
}

/// A tone read through a stop falls in pitch all the way and never rises:
/// a turntable braked, its cycles counted 40 ms at a time.
#[test]
fn a_tone_read_through_a_stop_falls_in_pitch() {
    let reel = sine(RATE, 1000.0, 2 * RATE as usize);
    let mut t = machine(RATE, Drive::TURNTABLE).rolling();
    t.motor(Motor::Brake);
    let heard = take(RATE as usize, || cubic(&reel, t.run().at));
    let counts: Vec<usize> = (heard.chunks(1920))
        .map(|c| c.windows(2).filter(|w| w[0] < 0.0 && w[1] >= 0.0).count())
        .collect();
    assert!((39..=41).contains(&counts[0]), "{counts:?}");
    for w in counts.windows(2) {
        assert!(w[1] <= w[0] + 1, "the pitch rose: {counts:?}");
    }
    let low = counts.iter().position(|c| *c <= counts[0] / 4);
    assert!(low.is_some_and(|i| i >= 5), "{counts:?}");
    assert_eq!(counts.last(), Some(&0), "{counts:?}");
}

/// A start takes time and overshoots a little: it reaches 99.5 % of its
/// speed in 1 to 1.5 times what its motor's torque and its inertia give
/// ([`Drive::rise`]), passes it by under 4 %, and from twice that on is
/// within 0.3 % of it. The same seconds at any rate.
#[test]
fn a_start_takes_its_time_overshoots_a_little_and_settles() {
    for (name, drive) in MACHINES {
        let rise = drive.rise();
        let mut first = None;
        for rate in RATES {
            let mut t = machine(rate, drive);
            assert_eq!(t.run().speed, 0.0, "{name}: it moved with the power cut");
            t.motor(Motor::Run);
            let v = speeds(&mut t, 3.0 * rise, rate);
            let reached = v.iter().position(|s| *s >= 0.995).unwrap() as f32 / rate;
            assert!(
                reached >= rise && reached <= 1.5 * rise,
                "{name} at {rate}: up in {reached} s, its motor alone gives {rise} s"
            );
            let most = peak(&v);
            assert!((1.002..1.04).contains(&most), "{name}: its peak is {most}");
            let settled = &v[(2.0 * rise * rate) as usize..];
            assert!(
                settled.iter().all(|s| (s - 1.0).abs() < 0.003),
                "{name} at {rate}: not settled by {} s",
                2.0 * rise
            );
            assert_near(reached, *first.get_or_insert(reached), 1.02);
        }
    }
}

/// With the power cut and no brake the speed only decays; a hand slows
/// it, and taken away, the servo brings it back to the same speed: a
/// light hand it rides through, a hand stronger than its motor stops it.
#[test]
fn a_hand_slows_it_and_taken_away_it_comes_back_to_its_speed() {
    for (name, drive) in MACHINES {
        let rise = drive.rise();
        let mut t = machine(RATE, drive).rolling();
        t.hand(0.5 * drive.torque);
        let held = speeds(&mut t, 2.0 * rise, RATE);
        let least = held.iter().copied().fold(1.0, f32::min);
        assert!((0.9..0.99).contains(&least), "{name}: a light hand: {least}");
        t.hand(0.0);
        let back = speeds(&mut t, 3.0 * rise, RATE);
        assert!((back[back.len() - 1] - 1.0).abs() < 0.003, "{name}");

        t.hand(2.0 * drive.torque);
        let stopped = speeds(&mut t, 4.0 * rise, RATE);
        assert!(
            stopped.windows(2).all(|w| w[1] <= w[0]),
            "{name}: it sped up under a hand"
        );
        assert_eq!(stopped[stopped.len() - 1], 0.0, "{name}: a heavy hand");
        t.hand(0.0);
        let back = speeds(&mut t, 3.0 * rise, RATE);
        let end = back[back.len() - 1];
        assert!((end - 1.0).abs() < 0.005, "{name}: back to {end}");
    }
}

/// Wow is the machine's: an eccentric capstan sways a read tone's pitch
/// once a turn, by the share of the speed that was set, and at half the
/// speed at half the rate.
#[test]
fn wow_is_at_the_rate_of_turning_and_as_deep_as_the_machine_is_flawed() {
    let flaws = Flaws {
        once: 0.004,
        ..Flaws::NONE
    };
    let drive = Drive::CASSETTE;
    for pitch in [1.0f32, 0.5] {
        let mut t = Transport::new(RATE, drive, flaws, 1);
        t.pitch(pitch);
        let mut t = t.rolling();
        // (A 1 kHz tone on the tape, read exactly where the head is.)
        let heard = take(3 * RATE as usize, || {
            (TAU * 1000.0 * t.run().at / f64::from(RATE)).sin() as f32
        });
        let hz = cycles(&heard, RATE);
        let middle = mean(&hz);
        assert_near(middle, 1000.0 * pitch, 1.001);
        let (low, high) = hz
            .iter()
            .fold((f32::MAX, 0.0f32), |(l, h), f| (l.min(*f), h.max(*f)));
        let deep = 0.5 * (high - low) / middle;
        assert_near(deep, 0.004, 1.1);
        let sway: Vec<f32> = hz.iter().map(|f| f / middle - 1.0).collect();
        let turns = drive.turns() * pitch;
        let rate = loudest(&sway, middle, 1.0, 12.0);
        assert_near(rate, turns, 1.04);
    }
    // (A record's hole 0.2 mm off: 0.2 % 10 cm out, more toward the centre.)
    assert_near(Flaws::off_centre(2.0e-4, 0.1), 0.002, 1.001);
    assert!(Flaws::off_centre(2.0e-4, 0.06) > Flaws::off_centre(2.0e-4, 0.1));
}

/// How much of a steady tone at `hz` a head lets through, the tape
/// passing at `speed`.
fn through(head: &Head, rate: f32, hz: f32, speed: f32, seconds: f32) -> f32 {
    let mut head = head.clone();
    let n = (seconds * rate) as usize;
    let heard: Vec<f32> = (sine(rate, hz, n).iter())
        .map(|x| head.run(*x, speed))
        .collect();
    tone(&heard[n / 2..], rate, hz)
}

/// The gap's loss is in the wavelength: the frequency it takes 3 dB from
/// is where the gap is 0.443 of a wavelength, and doubles when the speed
/// doubles. At any rate.
#[test]
fn the_gap_loss_moves_with_the_speed() {
    let wide = Format {
        gap: 6.0e-6,
        ..Format::CASSETTE
    };
    for rate in RATES {
        let head = Head::new(rate, wide, 1).quiet();
        let corner = |speed: f32| {
            let whole = through(&head, rate, 300.0 * speed, speed, 0.2);
            let (mut low, mut high) = (500.0f32, 20_000.0f32);
            for _ in 0..14 {
                let mid = (low * high).sqrt();
                let kept = through(&head, rate, mid, speed, 0.05) / whole;
                if kept > std::f32::consts::FRAC_1_SQRT_2 {
                    low = mid;
                } else {
                    high = mid;
                }
            }
            low
        };
        let (half, own, twice) = (corner(0.5), corner(1.0), corner(2.0));
        assert_near(own, wide.gap_loss(1.0), 1.04);
        assert_near(own / half, 2.0, 1.04);
        assert_near(twice / own, 2.0, 1.04);
    }
}

/// The head's low bump is in the wavelength too: it stands over the
/// middle at the place the format gives, and at twice the speed it is an
/// octave up, with what was at the old place now under the fall.
#[test]
fn the_head_bump_moves_with_the_speed() {
    let format = Format::CASSETTE;
    let head = Head::new(RATE, format, 1).quiet();
    let at = |hz: f32, speed: f32| db(through(&head, RATE, hz, speed, 0.6));
    for speed in [1.0f32, 2.0] {
        let bump = at(format.bump_at(speed), speed);
        let middle = at(1000.0, speed);
        assert!(
            bump > middle + 0.4 * format.lift,
            "at {speed}: {bump} dB at the bump, {middle} dB at 1 kHz"
        );
    }
    let (old, new) = (at(format.bump_at(1.0), 2.0), at(format.bump_at(2.0), 2.0));
    assert!(old < new - 1.0, "at twice the speed: {old} dB, {new} dB");
    // And it is loudest where the format says, within a tenth: a
    // cassette's and a studio reel's, at their own speed and at twice.
    for format in [Format::CASSETTE, Format::REEL_38] {
        let head = Head::new(RATE, format, 1).quiet();
        for speed in [1.0f32, 2.0] {
            let said = format.bump_at(speed);
            let found = (-12..=12)
                .map(|k| said * 2f32.powf(k as f32 / 24.0))
                .map(|hz| (hz, through(&head, RATE, hz, speed, 0.6)))
                .fold((0.0, 0.0), |best, now| if now.1 > best.1 { now } else { best })
                .0;
            assert_near(found, said, 1.1);
        }
    }
}

/// A head reads change: a tape stopped on a loud sample gives silence,
/// with no envelope drawn, and its hiss stops with it.
#[test]
fn a_stopped_tape_is_silent() {
    for mut head in [
        Head::new(RATE, Format::CASSETTE, 1),
        Head::new(RATE, Format::REEL_38, 1).quiet(),
    ] {
        let heard = take(RATE as usize, || head.run(0.8, 0.0));
        let end = &heard[heard.len() / 2..];
        assert!(peak(end) < 1e-4, "{} after half a second", peak(end));
    }
    let mut stylus = Stylus::new(RATE, Disc::INNER, 1);
    let heard = take(RATE as usize, || stylus.run(0.8, 0.0));
    assert!(peak(&heard[heard.len() / 2..]) < 1e-4);
}

/// Hiss is the tape's: 3 dB less for each doubling of the track's width
/// and of the speed; what a head gives of it is near what its format
/// says; and it falls in pitch when the tape is slowed.
#[test]
fn hiss_follows_the_track_the_speed_and_the_tape() {
    assert_eq!(Format::CASSETTE.hiss(), HISS);
    let wide = Format {
        track: 2.0 * Format::CASSETTE.track,
        ..Format::CASSETTE
    };
    let fast = Format {
        speed: 2.0 * Format::CASSETTE.speed,
        ..Format::CASSETTE
    };
    assert!((wide.hiss() - (HISS - 3.01)).abs() < 0.01);
    assert!((fast.hiss() - (HISS - 3.01)).abs() < 0.01);
    assert!(Format::REEL_38.hiss() < Format::REEL_19.hiss());
    let heard = |speed: f32| {
        let mut head = Head::new(RATE, Format::CASSETTE, 7);
        take(RATE as usize, || head.run(0.0, speed))
    };
    let (own, slow) = (heard(1.0), heard(0.5));
    let level = db(rms(&own));
    assert!(
        (level - HISS).abs() < 5.0,
        "{level} dB of hiss, the format's is {HISS}"
    );
    let (bright, _) = spectrum(&own, RATE, 6000.0);
    let (dull, _) = spectrum(&slow, RATE, 6000.0);
    assert!(dull < 0.75 * bright, "{dull} Hz slowed, {bright} Hz at speed");
}

/// A tape lifted off the head loses its top first (the spacing loss).
#[test]
fn a_dropout_takes_the_top_first() {
    let head = Head::new(RATE, Format::CASSETTE, 1).quiet();
    let mut lifted = head.clone();
    lifted.lift(5.0e-6);
    let kept = |hz: f32| through(&lifted, RATE, hz, 1.0, 0.2) / through(&head, RATE, hz, 1.0, 0.2);
    assert!(kept(200.0) > 0.8, "{} of 200 Hz", kept(200.0));
    assert!(kept(8000.0) < 0.3, "{} of 8 kHz", kept(8000.0));
}

/// The first five harmonics of what a tape gives of a steady tone at
/// `hz`, `level` loud (1: the level it saturates at).
fn recorded(rate: f32, speed: f32, bias: f32, hz: f32, level: f32) -> [f32; 5] {
    let mut tape = Oxide::new(rate, speed, 0.0, bias);
    let n = (0.5 * rate) as usize;
    let heard: Vec<f32> = (sine(rate, hz, n).iter())
        .map(|x| tape.run(level * x))
        .collect();
    let late = &heard[n / 2..];
    [1.0f32, 2.0, 3.0, 4.0, 5.0].map(|k| tone(late, rate, hz * k))
}

/// A tape saturates: what it gives grows with what it is given, a quiet
/// sound comes back as it went in, the last 6 dB in give under 3 dB out,
/// and what it adds is odd harmonics. At any rate.
#[test]
fn a_tape_saturates_smoothly_and_in_odd_harmonics() {
    let speed = Format::CASSETTE.speed;
    for rate in RATES {
        let out: Vec<f32> = (-6..=2)
            .map(|k| {
                let level = 10f32.powf(k as f32 * 6.0 / 20.0);
                db(recorded(rate, speed, 1.0, 400.0, level)[0])
            })
            .collect();
        for w in out.windows(2) {
            assert!(w[1] > w[0], "louder in, not louder out: {out:?}");
        }
        assert!((out[0] + 36.0).abs() < 0.2, "a quiet sound: {out:?}");
        assert!((out[1] - out[0] - 6.0).abs() < 0.1, "{out:?}");
        let last = out[out.len() - 1] - out[out.len() - 2];
        assert!(last < 3.0, "the last 6 dB gave {last} dB");
        let [first, second, third, fourth, _] = recorded(rate, speed, 1.0, 400.0, 1.0);
        assert!(third > 0.01 * first, "a third harmonic of {third}");
        assert!(third > 100.0 * second && third > 100.0 * fourth);
    }
}

/// Bias: without enough of it a quiet sound comes back weak and bent
/// (the hysteresis), and odd still; more of it straightens that and
/// costs the top.
#[test]
fn bias_straightens_the_tape_at_the_cost_of_its_top() {
    let speed = Format::CASSETTE.speed;
    let [under, even, bent, ..] = recorded(RATE, speed, 0.4, 400.0, 0.2);
    let [right, _, straight, ..] = recorded(RATE, speed, 1.0, 400.0, 0.2);
    assert!(
        bent / under > 3.0 * straight / right,
        "third harmonic: {} under-biased, {} biased",
        bent / under,
        straight / right
    );
    assert!(bent > 100.0 * even, "an even harmonic of {even}");
    let quiet = |bias: f32| recorded(RATE, speed, bias, 400.0, 0.01)[0] / 0.01;
    assert!(quiet(0.4) < 0.7, "under-biased, a quiet sound: {}", quiet(0.4));
    assert!(quiet(1.0) > 0.98, "biased, a quiet sound: {}", quiet(1.0));
    let top = |bias: f32| {
        db(recorded(RATE, speed, bias, 12_000.0, 0.01)[0])
            - db(recorded(RATE, speed, bias, 400.0, 0.01)[0])
    };
    let (less, right, more) = (top(0.6), top(1.0), top(1.4));
    assert!(less > right + 0.5 && right > more + 1.5, "{less} {right} {more}");
}

/// Highs saturate sooner the slower the tape ran: the same loud 6 kHz
/// tone is squashed more at half a cassette's speed, and hardly at a
/// studio machine's.
#[test]
fn a_slow_tape_saturates_its_highs_sooner() {
    let squashed = |speed: f32| {
        let quiet = recorded(RATE, speed, 1.0, 6000.0, 0.003)[0] / 0.003;
        let loud = recorded(RATE, speed, 1.0, 6000.0, 0.3)[0] / 0.3;
        db(quiet) - db(loud)
    };
    let cassette = Format::CASSETTE.speed;
    let (half, own, studio) = (
        squashed(0.5 * cassette),
        squashed(cassette),
        squashed(Format::REEL_38.speed),
    );
    assert!(half > own + 0.5, "{half} dB at half speed, {own} dB at speed");
    assert!(own > studio + 0.5, "{own} dB a cassette, {studio} dB a studio reel");
}

/// What a hard-driven tape adds does not fold back under the tone: a
/// 9 kHz tone at the level the tape saturates at, and at the hardest
/// drive the promise is made for, leaves nothing under itself within
/// [`FOLDED`] dB of it. (A quarter of a second of it is read, in which
/// every hundred hertz has whole cycles: the tone leaks into none.) At
/// any rate.
#[test]
fn a_hard_driven_high_tone_leaves_nothing_folded_under_it() {
    for rate in RATES {
        for drive in [0.0, MOST_DRIVE] {
            let mut tape = Oxide::new(rate, Format::CASSETTE.speed, 0.0, 1.0);
            let n = (0.5 * rate) as usize;
            let level = 10f32.powf(drive / 20.0);
            let heard: Vec<f32> = (sine(rate, 9000.0, n).iter())
                .map(|x| tape.run(level * x))
                .collect();
            let late = &heard[n / 2..];
            let own = tone(late, rate, 9000.0);
            let under = (1..=80)
                .map(|k| tone(late, rate, 100.0 * k as f32))
                .fold(0.0, f32::max);
            let folded = db(under / own);
            assert!(own > 0.05, "at {rate}, {drive} dB: the tone is {own}");
            assert!(
                folded < FOLDED,
                "at {rate}, {drive} dB over: {folded} dB under the tone"
            );
        }
    }
}

/// A stylus traces a groove worse toward the centre and the louder it is
/// cut: the second harmonic of a tone at the end of a side is over three
/// times its share at the start, and grows with the level.
#[test]
fn a_stylus_traces_worse_toward_the_centre_and_with_level() {
    let bent = |disc: Disc, level: f32| {
        let mut stylus = Stylus::new(RATE, disc, 1).quiet();
        let n = RATE as usize / 2;
        let heard: Vec<f32> = (sine(RATE, 1000.0, n).iter())
            .map(|x| stylus.run(level * x, 1.0))
            .collect();
        let late = &heard[n / 2..];
        tone(late, RATE, 2000.0) / tone(late, RATE, 1000.0)
    };
    let (inner, outer, quiet) = (
        bent(Disc::INNER, 0.5),
        bent(Disc::OUTER, 0.5),
        bent(Disc::INNER, 0.25),
    );
    assert!(inner > 3.0 * outer, "{inner} at the centre, {outer} at the edge");
    assert!(inner > 1.6 * quiet, "{inner} loud, {quiet} quiet");
    assert!((0.01..0.3).contains(&inner), "{inner}");
    assert!(Disc::INNER.tracing() > 5.0 * Disc::OUTER.tracing());
}

/// A loud tone started through a splice of `splice` at `pitch` times the
/// machine's speed: the largest step between two samples, how many frames
/// the ramp took, and the tone's own largest step once it is all there.
fn started(rate: f32, splice: Splice, pitch: f32) -> (f32, usize, f32) {
    let cut = (0.1 * rate) as usize;
    // (A cosine at its crest on the cut: the worst place to start.)
    let reel: Vec<f32> = (0..3 * cut)
        .map(|i| (TAU * 1000.0 * (i as f64 - cut as f64) / f64::from(rate)).cos() as f32)
        .collect();
    let mut t = Transport::new(rate, Drive::REEL, Flaws::NONE, 1);
    t.pitch(pitch);
    let mut t = t.rolling();
    t.seek(cut as f64 - 0.02 * f64::from(rate));
    let mut ramp = 0;
    let heard = take((0.06 * rate) as usize, || {
        let read = t.run();
        let share = splice.share(read.at - cut as f64);
        ramp += usize::from(share > 0.0 && share < 1.0);
        share * cubic(&reel, read.at)
    });
    assert_eq!(heard[0], 0.0);
    assert!(peak(&heard) > 0.99);
    let most = |x: &[f32]| x.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0, f32::max);
    (most(&heard), ramp, most(&heard[2 * heard.len() / 3..]))
}

/// A slice that starts is a splice passing the head: from silence into a
/// loud tone at its crest, the largest step between two samples is the
/// tone's own (no more than 1.05 times it), at the tape's speed and at
/// twice, through a millisecond's splice and a slanted cut's; a butt
/// splice steps by the whole peak, far more than the tone does. And the
/// ramp is in tape: twice as long at half the speed. At any rate.
#[test]
fn a_start_through_a_splice_steps_no_more_than_the_tone_does() {
    for rate in RATES {
        let short = Splice::of(0.001 * f64::from(rate));
        let slanted = Splice::cut(rate, Format::REEL_38, 60.0);
        for splice in [short, slanted] {
            for pitch in [1.0f32, 2.0] {
                let (step, _, own) = started(rate, splice, pitch);
                assert!(
                    step <= 1.05 * own,
                    "at {rate}, {pitch} times: a step of {step}, the tone's is {own}"
                );
                let (hard, none, _) = started(rate, Splice::of(0.0), pitch);
                assert!(
                    hard > 0.9 && hard > 2.0 * own && none == 0,
                    "at {rate}, {pitch} times: a hard edge steps {hard}, the tone {own}"
                );
            }
        }
        let (_, ramp, _) = started(rate, short, 1.0);
        let (_, slow, _) = started(rate, short, 0.5);
        assert!(
            slow.abs_diff(2 * ramp) <= 3,
            "at {rate}: {ramp} frames at speed, {slow} at half"
        );
    }
    // (A 2 mm track cut at 60 degrees: 1.15 mm of tape, 3 ms at 38 cm/s.)
    let cut = Splice::cut(RATE, Format::REEL_38, 60.0);
    assert_near(cut.frames() as f32, 0.00303 * RATE, 1.02);
    assert!(Splice::cut(RATE, Format::REEL_38, 90.0).frames() < 0.01);
}

/// One second of everything at once: a worn machine, started, slowed by
/// a hand and stopped, reading a tone through a tape, a head and a stylus.
fn played(seed: u32, rate: f32) -> Vec<f32> {
    let reel = sine(rate, 440.0, rate as usize);
    let mut t = Transport::new(rate, Drive::CASSETTE, Flaws::WORN, seed).rolling();
    let mut tape = Oxide::new(rate, Format::CASSETTE.speed, 6.0, 0.8);
    let mut head = Head::new(rate, Format::CASSETTE, seed.wrapping_add(1));
    let mut stylus = Stylus::new(rate, Disc::INNER, seed.wrapping_add(2));
    let n = rate as usize;
    (0..n)
        .map(|i| {
            if i == n / 4 {
                t.hand(1e-3);
            }
            if i == n / 2 {
                t.motor(Motor::Brake);
            }
            let read = t.run();
            let x = tape.run(cubic(&reel, read.at));
            head.run(x, read.speed) + stylus.run(x, read.speed)
        })
        .collect()
}

/// The README's promises: silence in gives silence out with the hiss and
/// the surface noise off; the same seed gives the same sound and another
/// seed another; nothing allocates while it runs; at any rate.
#[test]
fn it_is_silent_fed_silence_repeats_for_a_seed_and_allocates_nothing() {
    for rate in RATES {
        let mut t = Transport::new(rate, Drive::CASSETTE, Flaws::WORN, 3).rolling();
        let mut tape = Oxide::new(rate, Format::CASSETTE.speed, 6.0, 0.5);
        let mut head = Head::new(rate, Format::CASSETTE, 4).quiet();
        let mut stylus = Stylus::new(rate, Disc::INNER, 5).quiet();
        for _ in 0..4000 {
            let read = t.run();
            let x = tape.run(0.0);
            assert_eq!(x, 0.0);
            assert_eq!(head.run(x, read.speed), 0.0);
            assert_eq!(stylus.run(x, read.speed), 0.0);
        }
        let (a, b, c) = (played(1, rate), played(1, rate), played(9, rate));
        assert_finite(&a);
        assert!(a == b, "at {rate}: the same seed, another sound");
        assert!(a != c, "at {rate}: another seed, the same sound");
        assert!(rms(&a) > 0.01);
    }

    let reel = sine(RATE, 440.0, 8000);
    let mut t = Transport::new(RATE, Drive::TURNTABLE, Flaws::RECORD, 1);
    let mut tape = Oxide::new(RATE, Format::REEL_19.speed, 0.0, 0.7);
    let mut head = Head::new(RATE, Format::REEL_19, 2);
    let mut stylus = Stylus::new(RATE, Disc::OUTER, 3);
    let splice = Splice::cut(RATE, Format::REEL_19, 60.0);
    let mut runs = Vec::new();
    let mut sum = 0.0f32;
    for _ in 0..2 {
        let before = assert_no_alloc::violation_count();
        assert_no_alloc::assert_no_alloc(|| {
            for i in 0..4000 {
                match i {
                    0 => t.motor(Motor::Run),
                    1000 => t.hand(0.05),
                    2000 => head.lift(2.0e-6),
                    3000 => t.motor(Motor::Coast),
                    _ => {}
                }
                let read = t.run();
                let x = tape.run(splice.share(read.at - 100.0) * cubic(&reel, read.at));
                sum += head.run(x, read.speed) + stylus.run(x, read.speed);
            }
        });
        runs.push(assert_no_alloc::violation_count() - before);
    }
    assert!(runs.contains(&0), "it allocated while it ran: {runs:?}");
    assert!(sum.is_finite());
}

/// Whatever numbers a careless caller gives, in the machine's making or
/// while it runs, what comes out is a number.
#[test]
fn wild_controls_give_finite_output() {
    let mut r = Rand::new(11);
    for trial in 0..60 {
        let drive = Drive {
            inertia: r.wild(1e-6, 0.1),
            turn: r.wild(1.0, 100.0),
            torque: r.wild(0.0, 0.2),
            servo: r.wild(0.5, 10.0),
            damping: r.wild(0.2, 1.5),
            drag: r.wild(0.0, 0.01),
            friction: r.wild(0.0, 0.01),
            brake: r.wild(0.0, 0.2),
        };
        let flaws = Flaws {
            once: r.wild(0.0, 0.01),
            twice: r.wild(0.0, 0.01),
            roller: r.wild(0.0, 0.01),
            roller_turns: r.wild(0.1, 1.0),
            scrape: r.wild(0.0, 0.01),
            scrape_hz: r.wild(500.0, 8000.0),
        };
        let format = Format {
            speed: r.wild(0.02, 0.8),
            gap: r.wild(1e-6, 1e-5),
            bump: r.wild(1e-4, 1e-2),
            lift: r.wild(0.0, 4.0),
            track: r.wild(1e-4, 6e-3),
        };
        let disc = Disc {
            turn: r.wild(1.0, 8.0),
            radius: r.wild(0.05, 0.15),
            tip: r.wild(5e-6, 3e-5),
            cut: r.wild(0.0, 0.3),
            surface: r.wild(-80.0, -30.0),
            ring: r.wild(8000.0, 25_000.0),
            arm: r.wild(5.0, 20.0),
        };
        let rate = RATES[trial % RATES.len()];
        let mut t = Transport::new(rate, drive, flaws, trial as u32);
        let mut tape = Oxide::new(
            rate,
            r.wild(0.02, 0.8),
            r.wild(-12.0, 12.0),
            r.wild(0.0, 2.0),
        );
        let mut head = Head::new(rate, format, 1);
        let mut stylus = Stylus::new(rate, disc, 2);
        let splice = Splice::cut(rate, format, r.wild(30.0, 90.0));
        let other = Splice::of(f64::from(r.wild(0.0, 100.0)));
        let mut heard = Vec::new();
        for i in 0..600 {
            if i % 100 == 0 {
                t.motor([Motor::Run, Motor::Coast, Motor::Brake][r.below(3)]);
                t.pitch(r.wild(0.0, 2.0));
                t.hand(r.wild(0.0, 0.1));
                t.seek(f64::from(r.wild(0.0, 1e4)));
                head.lift(r.wild(0.0, 1e-5));
            }
            let read = t.run();
            assert!(read.at.is_finite() && read.speed.is_finite() && read.speed >= 0.0);
            let share = splice.share(read.at - 50.0) + other.share(f64::from(r.wild(-9.0, 9.0)));
            let x = tape.run(share * r.in_(-1.0, 1.0));
            let speed = if i % 7 == 0 {
                r.wild(0.0, 2.0)
            } else {
                read.speed
            };
            heard.push(head.run(x, speed));
            heard.push(stylus.run(x, speed));
        }
        assert_finite(&heard);
    }
}
