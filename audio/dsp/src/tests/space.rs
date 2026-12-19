//! The room: what its words promise of distance, surfaces, microphones
//! and a tail, measured on clicks, tones and noise made here.

use super::*;
use crate::space::{AIR, BANDS, Heard, LEAST, Mic, OPEN, Room, SOUND, Space, Surface};
use crate::{Biquad, Part, White};

/// The middle band.
const MID: usize = 1;
/// Where each band is read (Hz): well inside it.
const READ: [f32; BANDS] = [100.0, 866.0, 8_000.0];
/// The tone levels are read with (Hz): a whole number of periods in a
/// tenth of a second at every rate.
const TONE: f32 = 1_000.0;

/// A room of `size` with one surface all round.
fn room(size: [f32; 3], wall: Surface) -> Room {
    Room {
        size,
        walls: [wall; 6],
        air: AIR,
    }
}

/// A room nothing comes back from, in still air that takes nothing.
fn dead() -> Room {
    Room {
        size: [6.0, 5.0, 3.0],
        walls: [OPEN; 6],
        air: [0.0; BANDS],
    }
}

/// A spaced pair in a room 6 m wide: 0.4 m apart about its middle line.
fn pair() -> [Mic; 2] {
    Mic::spaced([3.0, 1.0, 1.5], 0.4)
}

fn far(a: [f32; 3], b: [f32; 3]) -> f32 {
    a.iter()
        .zip(b)
        .map(|(p, q)| (p - q).powi(2))
        .sum::<f32>()
        .sqrt()
}

/// What the microphones hear of `x` played by the first player, then of
/// silence: `n` samples in all.
fn hear(space: &mut Space, x: &[f32], n: usize) -> Vec<Heard> {
    (0..n)
        .map(|i| space.heard(&[x.get(i).copied().unwrap_or(0.0)]))
        .collect()
}

/// One part of what was heard, a side each.
fn sides(heard: &[Heard], part: impl Fn(&Heard) -> [f32; 2]) -> (Vec<f32>, Vec<f32>) {
    heard
        .iter()
        .map(|h| {
            let [l, r] = part(h);
            (l, r)
        })
        .unzip()
}

/// The sample `x` is loudest at.
fn loudest_at(x: &[f32]) -> usize {
    (0..x.len())
        .max_by(|a, b| x[*a].abs().total_cmp(&x[*b].abs()))
        .unwrap()
}

fn db(ratio: f32) -> f32 {
    20.0 * ratio.max(1e-20).log10()
}

/// How loud a steady tone played by the first player is in one part of
/// what each microphone hears.
fn level(space: &mut Space, rate: f32, part: impl Fn(&Heard) -> [f32; 2]) -> [f32; 2] {
    let n = (0.5 * rate) as usize;
    let heard = hear(space, &sine(rate, TONE, n), n);
    let (l, r) = sides(&heard, part);
    let last = n - (0.1 * rate) as usize;
    [tone(&l[last..], rate, TONE), tone(&r[last..], rate, TONE)]
}

/// `x` through a band two thirds of an octave wide about `hz`.
fn band(x: &[f32], rate: f32, hz: f32) -> Vec<f32> {
    let mut filters = [Biquad::bandpass(rate, hz, 2.0); 2];
    x.iter()
        .map(|v| filters.iter_mut().fold(*v, |v, f| f.run(v)))
        .collect()
}

/// A click and then silence, `n` samples in all.
fn click(n: usize) -> Vec<f32> {
    let mut x = vec![0.0; n];
    x[0] = 1.0;
    x
}

/// What came straight and off the surfaces, without the tail.
fn straight(h: &Heard) -> [f32; 2] {
    [h.direct[0] + h.early[0], h.direct[1] + h.early[1]]
}

/// The energy of `x`.
fn energy(x: &[f32]) -> f64 {
    x.iter().map(|v| f64::from(*v).powi(2)).sum()
}

/// What is left of the energy of the two sides from each sample on
/// (Schroeder's backward integral).
fn left_from(l: &[f32], r: &[f32]) -> Vec<f64> {
    let mut sum = 0.0;
    let mut curve: Vec<f64> = l
        .iter()
        .zip(r)
        .rev()
        .map(|(a, b)| {
            sum += 0.5 * (f64::from(*a).powi(2) + f64::from(*b).powi(2));
            sum
        })
        .collect();
    curve.reverse();
    curve
}

/// Seconds a decay curve takes to fall 60 dB, read from its fall from 5
/// to 25 dB under its start.
fn fall_time(curve: &[f64], rate: f32) -> f32 {
    let under = |db: f64| {
        let level = curve[0] * 10f64.powf(-db / 10.0);
        curve.iter().position(|e| *e <= level).unwrap()
    };
    3.0 * (under(25.0) - under(5.0)) as f32 / rate
}

/// The decay time of `room` in each band, measured from a click heard
/// across it.
fn measured(rate: f32, room: Room, order: usize) -> [f32; BANDS] {
    let [w, d, _] = room.size;
    let mics = Mic::spaced([0.5 * w, 0.2 * d, 1.5], 0.4);
    let mut space = Space::new(rate, room, mics, &[[0.2 * w, 0.75 * d, 1.2]], order);
    let longest = room.decay().iter().fold(0.0f32, |a, b| a.max(*b));
    let n = ((1.6 * longest + 0.3) * rate) as usize;
    let heard = hear(&mut space, &[1.0], n);
    let (l, r) = sides(&heard, Heard::all);
    READ.map(|hz| {
        let curve = left_from(&band(&l, rate, hz), &band(&r, rate, hz));
        fall_time(&curve, rate)
    })
}

/// How alike two signals are, -1..1.
fn alike(a: &[f32], b: &[f32]) -> f32 {
    let dot: f64 = a.iter().zip(b).map(|(x, y)| f64::from(x * y)).sum();
    (dot / (energy(a) * energy(b)).sqrt().max(1e-30)) as f32
}

/// "Fed silence long enough, every part of it is exactly zero and it
/// rests": and before anything is played it is silent too.
#[test]
fn space_is_silent_until_played_in_and_comes_to_exact_rest_after() {
    let wall = [0.3, 0.4, 0.5];
    let mut space = Space::new(RATE, room([5.0, 4.0, 3.0], wall), pair(), &[[1.0, 3.0, 1.2]], 2);
    assert!(space.quiet());
    assert!((0..2000).all(|_| space.run(&[0.0]) == [0.0, 0.0]));
    // A burst, then silence: the tail falls under the reverb's floor, the
    // filters run out, and it is zero exactly and says so.
    let mut noise = White::new(3);
    let burst: Vec<f32> = (0..2000).map(|_| noise.sample()).collect();
    let n = 3 * RATE as usize;
    let heard = hear(&mut space, &burst, n);
    let (l, r) = sides(&heard, Heard::all);
    assert!(rms(&l[..4800]) > 1e-3 && rms(&r[..4800]) > 1e-3);
    assert!(l[n - 4800..].iter().chain(&r[n - 4800..]).all(|v| *v == 0.0));
    assert!(space.quiet());
    // From there it answers as one never played in does, at the same frame.
    let mut fresh = Space::new(RATE, room([5.0, 4.0, 3.0], wall), pair(), &[[1.0, 3.0, 1.2]], 2);
    fresh.clock(n as u64 + 2000);
    for v in &burst {
        assert_eq!(space.run(&[*v]), fresh.run(&[*v]));
    }
}

/// The README's promises: the same sound for the same input, and nothing
/// allocated while it runs (eight players, one of them walking).
#[test]
fn space_repeats_itself_and_allocates_nothing_while_it_runs() {
    let places: Vec<[f32; 3]> = (0..8)
        .map(|k| [0.6 + 0.6 * k as f32, 2.0 + 0.3 * k as f32, 1.0])
        .collect();
    let make = || Space::new(RATE, Room::LIVE, pair(), &places, 2);
    let (mut a, mut b) = (make(), make());
    assert_eq!((a.sources(), a.paths()), (8, 25));
    let mut noise = White::new(9);
    let mut sum = 0.0;
    let before = assert_no_alloc::violation_count();
    assert_no_alloc::assert_no_alloc(|| {
        for i in 0..20_000 {
            if i == 3000 {
                a.place(2, [5.0, 4.0, 2.0]);
                b.place(2, [5.0, 4.0, 2.0]);
            }
            let x: [f32; 8] = std::array::from_fn(|_| noise.sample());
            let (ya, yb) = (a.run(&x), b.run(&x));
            assert!(ya == yb);
            sum += ya[0] + ya[1];
        }
    });
    assert_eq!(
        assert_no_alloc::violation_count(),
        before,
        "the room allocated while it ran"
    );
    assert!(sum.is_finite() && sum != 0.0);
}

/// The players add up: what the microphones hear of two is what they hear
/// of each alone, added. One of them is silent for longer than the longest
/// path first ("costs nothing until it plays again"), and is heard from
/// its first sample when it does.
#[test]
fn space_players_add_up_and_one_long_silent_is_heard_when_it_plays() {
    let places = [[1.0, 3.0, 1.2], [4.5, 2.5, 1.0]];
    let n = (0.8 * RATE) as usize;
    let mut noise = White::new(13);
    let first: Vec<f32> = (0..n).map(|_| noise.sample()).collect();
    let second: Vec<f32> = (0..n)
        .map(|i| if i < n / 2 { 0.0 } else { noise.sample() })
        .collect();
    let none = vec![0.0; n];
    let play = |a: &[f32], b: &[f32]| -> Vec<[f32; 2]> {
        let mut space = Space::new(RATE, Room::LIVE, pair(), &places, 2);
        a.iter().zip(b).map(|(a, b)| space.run(&[*a, *b])).collect()
    };
    let (both, one, other) = (play(&first, &second), play(&first, &none), play(&none, &second));
    let loudest = both.iter().fold(0.0f32, |m, y| m.max(y[0].abs()));
    for (i, ((both, one), other)) in both.iter().zip(&one).zip(&other).enumerate() {
        for ((both, one), other) in both.iter().zip(one).zip(other) {
            let off = (both - one - other).abs();
            assert!(off < 1e-3 * loudest, "sample {i}: {off} of {loudest}");
        }
    }
    // (And the second player alone was heard: by the distance's delay.)
    // (It stands nearer the right microphone.)
    let due = n / 2 + (far(places[1], pair()[1].at) / SOUND * RATE) as usize;
    assert!(other[..due - 2].iter().all(|y| *y == [0.0, 0.0]));
    assert!(other[due - 2..due + 3].iter().any(|y| y[1] != 0.0));
}

/// "One that is no number is silence, and none is taken louder than a
/// million"; a place that is no number is ignored.
#[test]
fn space_given_wild_input_and_places_stays_finite() {
    let mut rand = Rand::new(5);
    let wild_room = Room {
        size: [f32::NAN, -3.0, 1e9],
        walls: [[f32::NAN, 7.0, -1.0]; 6],
        air: [f32::INFINITY, f32::NAN, -1.0],
    };
    for room in [Room::LIVE, Room::BOOTH, wild_room] {
        let mics = [
            Mic::cardioid([f32::NAN, 1.0, 1.0], [0.0, 0.0, 0.0]),
            Mic::omni([1e9, -1e9, 0.5]),
        ];
        let places = [[1.0, 1.0, 1.0], [f32::NAN, 9e9, -4.0], [0.5, 0.5, 0.5]];
        let mut space = Space::new(RATE, room, mics, &places, 2);
        for i in 0..30_000 {
            if i % 500 == 0 {
                let at = [rand.wild(0.0, 6.0), rand.wild(0.0, 5.0), rand.wild(0.0, 3.0)];
                space.place(rand.below(4), at);
            }
            let x = [rand.wild(-1.0, 1.0), rand.wild(-1.0, 1.0), rand.wild(-1.0, 1.0)];
            let [l, r] = space.run(&x);
            assert!(l.is_finite() && r.is_finite(), "sample {i}: {l} {r}");
        }
    }
}

/// "Later by the distance over the speed of sound": within a sample, at
/// every rate, wherever the player stands.
#[test]
fn space_direct_sound_arrives_when_the_distance_says() {
    for rate in RATES {
        let mut rand = Rand::new(11);
        for _ in 0..6 {
            let at = [rand.in_(0.5, 5.5), rand.in_(1.5, 4.5), rand.in_(0.5, 2.5)];
            let mics = pair();
            let mut space = Space::new(rate, Room::LIVE, mics, &[at], 2);
            let heard = hear(&mut space, &[1.0], (0.05 * rate) as usize);
            let (l, r) = sides(&heard, |h| h.direct);
            for (mic, side) in mics.iter().zip([&l, &r]) {
                let due = far(at, mic.at) / SOUND * rate;
                let came = loudest_at(side) as f32;
                assert!(
                    (came - due).abs() <= 1.0,
                    "at {rate}: due at sample {due}, came at {came}"
                );
            }
        }
    }
}

/// "Quieter by one over the distance": a player twice as far is 6.02 dB
/// down, within a twentieth of a dB, and one at a metre is heard as it
/// played.
#[test]
fn space_direct_sound_falls_6_db_for_twice_the_distance() {
    for rate in RATES {
        let heard_at = |away: f32| {
            let mics = pair();
            let at = [mics[0].at[0], mics[0].at[1] + away, mics[0].at[2]];
            let mut space = Space::new(rate, dead(), mics, &[at], 2);
            assert!(space.decay().is_none());
            level(&mut space, rate, Heard::all)[0]
        };
        let (half, one, two) = (heard_at(0.5), heard_at(1.0), heard_at(2.0));
        assert!((one - 1.0).abs() < 0.01, "at {rate}: {one} at a metre");
        for (near, further) in [(half, one), (one, two)] {
            let fell = db(near / further);
            assert!((fell - 6.02).abs() < 0.05, "at {rate}: fell {fell} dB");
        }
    }
}

/// "A player nearer a microphone than this is heard as from here": at
/// the microphone's own place it is 20 dB over one at a metre, no more.
#[test]
fn space_player_at_the_microphone_is_no_louder_than_the_least_distance() {
    let mics = pair();
    let mut space = Space::new(RATE, dead(), mics, &[mics[0].at], 2);
    let [here, _] = level(&mut space, RATE, Heard::all);
    assert!((here * LEAST - 1.0).abs() < 0.01, "{here}");
}

/// "The same sound by way of the floor": it arrives when the image's
/// distance says, as loud as that distance and the floor leave it.
#[test]
fn space_first_reflection_is_the_image_behind_the_floor() {
    let floor = [0.36; BANDS];
    let room = Room {
        walls: [OPEN, OPEN, OPEN, OPEN, floor, OPEN],
        ..dead()
    };
    let at = [2.0, 3.0, 1.2];
    for rate in RATES {
        let mics = pair();
        let mut space = Space::new(rate, room, mics, &[at], 2);
        let heard = hear(&mut space, &[1.0], (0.05 * rate) as usize);
        let (l, r) = sides(&heard, |h| h.early);
        let mut space = Space::new(rate, room, mics, &[at], 2);
        let loud = level(&mut space, rate, |h| h.early);
        for ((mic, side), loud) in mics.iter().zip([&l, &r]).zip(loud) {
            let image = far([at[0], at[1], -at[2]], mic.at);
            let (due, came) = (image / SOUND * rate, loudest_at(side) as f32);
            assert!((came - due).abs() <= 1.0, "at {rate}: due {due}, came {came}");
            // (The floor keeps 0.64 of the power: 0.8 of the pressure.)
            let wanted = 0.8 / image;
            assert!((loud / wanted - 1.0).abs() < 0.01, "{loud} for {wanted}");
        }
    }
}

/// A player to the left of the pair reaches the left microphone first and
/// louder; mirrored, the right one, and what came straight and off the
/// walls is the same sound on the other side.
#[test]
fn space_player_to_one_side_is_sooner_and_louder_there_and_mirrors() {
    let at = [1.2, 3.4, 1.1];
    let mirrored = [6.0 - at[0], at[1], at[2]];
    let clicked = |at: [f32; 3]| {
        let mut space = Space::new(RATE, Room::LIVE, pair(), &[at], 2);
        hear(&mut space, &[1.0], (0.08 * RATE) as usize)
    };
    let (here, there) = (clicked(at), clicked(mirrored));
    let (l, r) = sides(&here, |h| h.direct);
    assert!(loudest_at(&l) + 10 < loudest_at(&r));
    let (l, r) = sides(&here, straight);
    let (ml, mr) = sides(&there, straight);
    for (a, b) in [(&l, &mr), (&r, &ml)] {
        let off = a.iter().zip(b.iter()).map(|(x, y)| (x - y).abs());
        let worst = off.fold(0.0f32, f32::max);
        assert!(worst < 1e-3 * peak(a), "{worst} of {}", peak(a));
    }
    // Louder by what the two distances say, within a hundredth.
    let mics = pair();
    let mut space = Space::new(RATE, Room::LIVE, mics, &[at], 2);
    let [left, right] = level(&mut space, RATE, |h| h.direct);
    let wanted = far(at, mics[1].at) / far(at, mics[0].at);
    assert!(wanted > 1.05 && (left / right / wanted - 1.0).abs() < 0.01);
    // The tail is the room's, as strong on either side.
    let (l, r) = sides(&here, |h| h.late);
    assert!(db(rms(&l) / rms(&r)).abs() < 1.5);
}

/// "A cardioid: in front in full, to the side half, behind nothing."
#[test]
fn space_cardioid_turned_away_hears_the_direct_sound_less() {
    let (mic, at) = ([3.0, 1.0, 1.5], [3.0, 3.0, 1.5]);
    let heard = |aim: [f32; 3]| {
        let mics = [Mic::cardioid(mic, aim), Mic::omni(mic)];
        let mut space = Space::new(RATE, dead(), mics, &[at], 2);
        level(&mut space, RATE, Heard::all)
    };
    let [toward, all_round] = heard([0.0, 2.0, 0.0]);
    let [sideways, _] = heard([1.0, 0.0, 0.0]);
    let [away, _] = heard([0.0, -1.0, 0.0]);
    assert!((toward / all_round - 1.0).abs() < 0.01);
    assert!((db(toward / sideways) - 6.02).abs() < 0.05);
    assert!(db(toward / away) > 60.0, "{}", db(toward / away));
}

/// "Seconds its sound takes to fall 60 dB, by band: Eyring's": the fall
/// measured from a click is within a fifth of it in every band.
#[test]
fn space_decay_measured_from_a_click_is_eyrings_in_every_band() {
    for room in [room([5.0, 4.0, 3.0], [0.15, 0.20, 0.30]), Room::LIVE] {
        let (wanted, got) = (room.decay(), measured(RATE, room, 2));
        for ((hz, wanted), got) in READ.iter().zip(wanted).zip(got) {
            assert!(
                (got / wanted - 1.0).abs() < 0.2,
                "{:?} at {hz} Hz: {got} s for {wanted} s",
                room.size
            );
        }
    }
}

/// The same room at every rate, and however many reflections are followed.
#[test]
fn space_decay_is_the_rooms_at_every_rate_and_order() {
    let room = room([5.0, 4.0, 3.0], [0.15, 0.20, 0.30]);
    let wanted = room.decay()[MID];
    for (rate, order) in [(44_100.0, 2), (96_000.0, 2), (RATE, 1), (RATE, 0)] {
        let got = measured(rate, room, order)[MID];
        assert!(
            (got / wanted - 1.0).abs() < 0.2,
            "at {rate}, order {order}: {got} s for {wanted} s"
        );
    }
}

/// A more absorbent room decays faster; a larger one of the same surfaces
/// slower.
#[test]
fn space_absorbent_room_decays_faster_and_a_larger_one_slower() {
    let wall = [0.15, 0.20, 0.30];
    let plain = measured(RATE, room([5.0, 4.0, 3.0], wall), 2)[MID];
    let soft = measured(RATE, room([5.0, 4.0, 3.0], [0.30, 0.40, 0.50]), 2)[MID];
    let large = measured(RATE, room([7.5, 6.0, 4.5], wall), 2)[MID];
    assert!(soft < 0.75 * plain, "{soft} s against {plain} s");
    assert!(large > 1.25 * plain, "{large} s against {plain} s");
}

/// How many places an average is taken over.
const PLACES: u8 = 6;

/// What is left of a click's energy from each moment on, on average over
/// places, against what the room's formula leaves (dB): at the moments
/// asked for (s).
fn left_against_formula(room: Room, at: &[f32]) -> Vec<f32> {
    let mut rand = Rand::new(17);
    let [w, d, h] = room.size;
    let (time, power) = (room.decay()[MID], room.reverberant()[MID]);
    let whole = f64::from(power / (1.0 - room.absorbs()[MID]));
    let n = ((time + 0.2) * RATE) as usize;
    let smooth = |x: &[f32]| -> Vec<f32> {
        let mut filters = [Biquad::lowpass(RATE, 2_500.0, 0.707); 2];
        x.iter()
            .map(|v| filters.iter_mut().fold(*v, |v, f| f.run(v)))
            .collect()
    };
    let passed = energy(&smooth(&click(2000)));
    let mut mean = vec![0.0f64; n];
    for _ in 0..PLACES {
        let at = [
            rand.in_(0.7, w - 0.7),
            rand.in_(0.7, d - 0.7),
            rand.in_(0.7, h - 0.7),
        ];
        let mut space = Space::new(RATE, room, Mic::spaced([0.5 * w, 1.0, 1.5], 0.4), &[at], 2);
        let heard = hear(&mut space, &[1.0], n);
        let (l, r) = sides(&heard, |h| [h.early[0] + h.late[0], h.early[1] + h.late[1]]);
        for (m, e) in mean.iter_mut().zip(left_from(&smooth(&l), &smooth(&r))) {
            *m += e / (passed * f64::from(PLACES));
        }
    }
    at.iter()
        .map(|t| {
            let formula = whole * (-13.8155 * f64::from(*t) / f64::from(time)).exp();
            (10.0 * (mean[(t * RATE) as usize] / formula).log10()) as f32
        })
        .collect()
}

/// "It continues what the images began": from the first reflections to
/// well into the tail, what is left of a click's energy stays within 3 dB
/// of what Eyring's count of images leaves, so nowhere, and not where the
/// tail takes over, does it step by more.
#[test]
fn space_energy_left_follows_the_formula_with_no_step_where_the_tail_begins() {
    for room in [
        room([6.0, 5.0, 3.0], [0.25; BANDS]),
        room([9.0, 7.0, 4.0], [0.15; BANDS]),
    ] {
        let time = room.decay()[MID];
        let first = room.mean_free() / SOUND;
        let moments: Vec<f32> = (0..40)
            .map(|k| first + (0.6 * time - first) * k as f32 / 39.0)
            .collect();
        let off = left_against_formula(room, &moments);
        for (t, off) in moments.iter().zip(&off) {
            assert!(off.abs() < 3.0, "{:?}: {off} dB off at {t} s", room.size);
        }
        for (pair, t) in off.windows(2).zip(&moments) {
            let step = pair[1] - pair[0];
            assert!(step.abs() < 1.5, "{:?}: a step of {step} dB at {t} s", room.size);
        }
    }
}

/// `x` with what is over 180 Hz taken out: the lows, where a wall less
/// than a quarter of a wavelength away is in step with the player.
fn lows(x: &[f32]) -> Vec<f32> {
    let mut filters = [Biquad::lowpass(RATE, 180.0, 0.707); 2];
    x.iter()
        .map(|v| filters.iter_mut().fold(*v, |v, f| f.run(v)))
        .collect()
}

/// One place's reflected energy in band `k` (the lows or the middle)
/// against the formula's: all of it (dB), and the step across where the
/// tail takes over (dB): how much more or less arrives within a mean free
/// time either side of it than the formula says.
fn place_against_formula(room: Room, mics: [Mic; 2], at: [f32; 3], k: usize) -> (f32, f32) {
    let (time, power) = (room.decay()[k], room.reverberant()[k]);
    let whole = f64::from(power / (1.0 - room.absorbs()[k]));
    let mut space = Space::new(RATE, room, mics, &[at], 2);
    let from = space.late_from().unwrap();
    let n = ((1.2 * time + 0.2) * RATE) as usize;
    let heard = hear(&mut space, &[1.0], n);
    let (l, r) = sides(&heard, |h| [h.early[0] + h.late[0], h.early[1] + h.late[1]]);
    let filter = |x: &[f32]| if k == 0 { lows(x) } else { band(x, RATE, READ[MID]) };
    let alone = energy(&filter(&click(8000)));
    let curve = left_from(&filter(&l), &filter(&r));
    let off = |t: f32| {
        let formula = whole * (-13.8155 * f64::from(t) / f64::from(time)).exp();
        (10.0 * (curve[(t * RATE) as usize] / alone / formula).log10()) as f32
    };
    let first = room.mean_free() / SOUND;
    (off(first), off(from + first) - off((from - first).max(first)))
}

/// A kind of place, the pair that hears it, and the place.
type Stood = (&'static str, [Mic; 2], [f32; 3]);

/// Every kind of place in `room`: six in the open, three 0.15 m from a
/// wall, two 0.15 m from a corner, each heard by a pair a metre from the
/// wall behind it (0.4 m in a room under 2 m deep); and one with the pair
/// in a corner too.
fn every_kind_of_place(room: Room, seed: u32) -> Vec<Stood> {
    let mut rand = Rand::new(seed);
    let [w, d, h] = room.size;
    let mut open = |side: f32| {
        let edge = 0.7f32.min(0.3 * side);
        rand.in_(edge, side - edge)
    };
    let near = 0.15;
    let mics = Mic::spaced([0.5 * w, 1.0f32.min(0.27 * d), 1.5], 0.1 * w.min(4.0));
    let mut all = Vec::new();
    for _ in 0..6 {
        all.push(("in the open", mics, [open(w), open(d), open(h)]));
    }
    all.push(("by a wall", mics, [near, open(d), open(h)]));
    all.push(("by a wall", mics, [open(w), d - near, open(h)]));
    all.push(("by a wall", mics, [open(w), open(d), near]));
    all.push(("in a corner", mics, [near, d - near, near]));
    all.push(("in a corner", mics, [w - near, d - near, h - near]));
    let cornered = Mic::spaced([0.45, 0.3, 0.3], 0.2);
    all.push(("both in a corner", cornered, [0.2, 0.25, 0.2]));
    all
}

/// "It continues what the images began", at every place and not only on
/// average: in a live room, a larger one and a hall, with the player in
/// the open, by a wall, in a corner, and with the pair in the corner too,
/// what arrives either side of where the tail takes over is within 3 dB of
/// what the formula says, in the lows and in the middle. All a place's
/// reflections together are within 3 dB of the formula in the middle. In
/// the lows they are within 3 dB of it in the open, in a room whose lows
/// are a diffuse field (its Schroeder frequency, `2000 sqrt(T / V)`,
/// under 90 Hz: the two large rooms here); by a wall or in a corner, where
/// the images add in step, and anywhere in a room whose lows are a few
/// modes (the two smaller ones, 150 and 130 Hz), up to 6 dB over it and
/// never 2 under.
#[test]
fn space_joins_its_tail_within_3_db_at_every_kind_of_place() {
    let rooms = [
        Room::LIVE,
        room([9.0, 7.0, 4.0], [0.15; BANDS]),
        room([20.0, 15.0, 8.0], [0.2; BANDS]),
        Room::HALL,
    ];
    let mut held_close = 0;
    for (room, seed) in rooms.into_iter().zip([37, 41, 53, 43]) {
        let diffuse = 2000.0 * (room.decay()[0] / room.volume()).sqrt() < 90.0;
        for (kind, mics, at) in every_kind_of_place(room, seed) {
            for (k, name) in ["lows", "middle"].into_iter().enumerate() {
                let (all, step) = place_against_formula(room, mics, at, k);
                let said = format!("{:?}, {kind} at {at:?}, the {name}", room.size);
                assert!(step.abs() < 3.0, "{said}: a step of {step} dB");
                let wide = k == 0 && (kind != "in the open" || !diffuse);
                held_close += usize::from(k == 0 && !wide);
                let allowed = if wide { -2.0..6.0 } else { -3.0..3.0 };
                assert!(allowed.contains(&all), "{said}: {all} dB off the formula");
            }
        }
    }
    // (The open places of the two large rooms were held to 3 dB.)
    assert_eq!(held_close, 12);
}

/// Where the laws stop: a booth (2 by 1.5 by 2.2 m, a mean free path of
/// 1.2 m). Its tail cannot begin soon enough nor its lows ring long enough
/// (the late reverb's limits), and under 180 Hz it is smaller than the
/// waves in it. The step where the tail takes over is within 7 dB at every
/// kind of place, not 3; the reflections are within 5 dB of the formula in
/// the middle, and in the lows from 3 dB under it to 12 over.
#[test]
fn space_booth_is_past_where_the_laws_hold_and_within_7_db() {
    // The furthest any place is off, each way: the step, then all of the
    // reflections in the lows and in the middle.
    let mut step = (0.0f32, 0.0f32);
    let mut all = [(0.0f32, 0.0f32); 2];
    for (_, mics, at) in every_kind_of_place(Room::BOOTH, 47) {
        for (k, all) in all.iter_mut().enumerate() {
            let (off, stepped) = place_against_formula(Room::BOOTH, mics, at, k);
            step = (step.0.min(stepped), step.1.max(stepped));
            *all = (all.0.min(off), all.1.max(off));
        }
    }
    let [lows, middle] = all;
    let said = format!("steps {step:?}, lows {lows:?}, middle {middle:?} dB");
    assert!(step.0 > -7.0 && step.1 < 7.0, "{said}");
    assert!(lows.0 > -3.0 && lows.1 < 12.0, "{said}");
    assert!(middle.0 > -5.0 && middle.1 < 5.0, "{said}");
    // (And it is past the laws: some place is over the 3 dB they keep.)
    assert!(step.0.min(-step.1) < -3.0 || lows.1 > 6.0, "{said}");
}

/// The pressure every path of at most two reflections would bring a
/// microphone if all arrived in step: each one over its distance times
/// what its surfaces keep (worked out here apart from the room: `keeps`
/// of the pressure a surface).
fn in_step(size: [f32; 3], keeps: f32, at: [f32; 3], mic: [f32; 3]) -> f32 {
    let ways = [
        (1.0, 0.0, 0),
        (-1.0, 0.0, 1),
        (-1.0, 2.0, 1),
        (1.0, 2.0, 2),
        (1.0, -2.0, 2),
    ];
    let mut sum = 0.0;
    for x in ways {
        for y in ways {
            for z in ways {
                let struck = x.2 + y.2 + z.2;
                if struck > 2 {
                    continue;
                }
                let image = [
                    x.0 * at[0] + x.1 * size[0],
                    y.0 * at[1] + y.1 * size[1],
                    z.0 * at[2] + z.1 * size[2],
                ];
                sum += keeps.powi(struck) / far(image, mic).max(LEAST);
            }
        }
    }
    sum
}

/// "The room adds no energy", where it is hardest: a player and a pair in
/// one hard corner. There the images add nearly in step with the direct
/// sound, and the microphone hears more than the direct sound alone: in
/// the lows several times its energy. That is the corner, not a gain: what
/// came straight and off the surfaces is never more than every path
/// arriving in step would bring, the tail is the room's (as much there as
/// in the open, within 1 dB), and all of it together is under the two
/// added in step.
#[test]
fn space_corner_gives_back_what_its_paths_add_up_to_and_no_more() {
    for absorbs in [0.02f32, 0.1, 0.3] {
        let room = Room {
            air: [0.0; BANDS],
            ..room([6.0, 5.0, 3.0], [absorbs; BANDS])
        };
        let mics = Mic::spaced([0.45, 0.3, 0.3], 0.2);
        let at = [0.2, 0.25, 0.2];
        let n = ((1.5 * room.decay()[MID] + 0.2) * RATE) as usize;
        let heard = hear(&mut Space::new(RATE, room, mics, &[at], 2), &[1.0], n);
        let (direct, _) = sides(&heard, |h| h.direct);
        let (straight, _) = sides(&heard, straight);
        let (late, _) = sides(&heard, |h| h.late);
        let (all, _) = sides(&heard, Heard::all);
        let most = f64::from(in_step(room.size, (1.0 - absorbs).sqrt(), at, mics[0].at));
        let came = energy(&straight);
        assert!(came <= most * most * 1.001, "{came} over {}", most * most);
        // In the lows it is in step: well over the direct sound alone, and
        // under what a corner of mirrors gives (seven paths as one: 49).
        let alone = energy(&lows(&click(8000)));
        let low = |x: &[f32]| energy(&lows(x)) / alone;
        let over = low(&straight) / low(&direct);
        assert!(over > 2.0 && over < 49.0, "absorbing {absorbs}: {over} times");
        // The tail there against the tail in the open.
        let open = hear(&mut Space::new(RATE, room, pair(), &[[4.0, 3.0, 1.0]], 2), &[1.0], n);
        let (open_late, _) = sides(&open, |h| h.late);
        let tails = 10.0 * (energy(&late) / energy(&open_late)).log10();
        assert!(tails.abs() < 1.0, "absorbing {absorbs}: tails {tails} dB apart");
        let whole = energy(&all);
        let bound = (most + energy(&late).sqrt()).powi(2);
        assert!(whole <= bound * 1.001, "absorbing {absorbs}: {whole} over {bound}");
    }
}

/// "It never passes more than the loudest of its three bands": one
/// reflection carries no more than its distance and its surface's best
/// band leave of a click, whatever the surface.
#[test]
fn space_reflection_carries_no_more_than_its_surface_leaves() {
    let mut rand = Rand::new(23);
    for _ in 0..12 {
        let floor = [rand.in_(0.0, 1.0), rand.in_(0.0, 1.0), rand.in_(0.0, 1.0)];
        let room = Room {
            walls: [OPEN, OPEN, OPEN, OPEN, floor, OPEN],
            ..dead()
        };
        let at = [rand.in_(0.5, 5.5), rand.in_(0.5, 4.5), rand.in_(0.3, 2.7)];
        let mics = pair();
        let mut space = Space::new(RATE, room, mics, &[at], 2);
        let heard = hear(&mut space, &[1.0], 4000);
        let (l, r) = sides(&heard, |h| h.early);
        let best = floor.iter().fold(1.0f32, |a, b| a.min(*b));
        for (mic, side) in mics.iter().zip([&l, &r]) {
            let image = far([at[0], at[1], -at[2]], mic.at);
            let most = f64::from((1.0 - best) / (image * image));
            let got = energy(side);
            assert!(got <= most * 1.001, "{got} over {most} off {floor:?}");
        }
    }
}

/// "The room adds no energy": a room that absorbs everything gives the
/// direct sound alone; a live one adds its reflections, on average over
/// places within 2 dB of what the formula says they come to, and never
/// more than 5 dB over it at any one place.
#[test]
fn space_gives_back_no_more_energy_than_its_surfaces_allow() {
    let mics = pair();
    let at = [4.0, 3.0, 1.0];
    let mut space = Space::new(RATE, dead(), mics, &[at], 2);
    let heard = hear(&mut space, &[1.0], 4000);
    let (l, _) = sides(&heard, Heard::all);
    let wanted = f64::from(far(at, mics[0].at).powi(-2));
    assert!(energy(&l) <= wanted * 1.001 && energy(&l) > 0.6 * wanted);
    assert!(heard.iter().all(|h| h.early == [0.0; 2] && h.late == [0.0; 2]));
    let mut rand = Rand::new(29);
    for wall in [0.5, 0.25, 0.12] {
        let room = room([6.0, 5.0, 3.0], [wall; BANDS]);
        let wanted = f64::from(room.reverberant()[MID]);
        let n = ((room.decay()[MID] * 1.5 + 0.1) * RATE) as usize;
        let mut mean = 0.0;
        for _ in 0..6 {
            let at = [rand.in_(0.7, 5.3), rand.in_(0.7, 4.3), rand.in_(0.7, 2.3)];
            let mut space = Space::new(RATE, room, mics, &[at], 2);
            let heard = hear(&mut space, &[1.0], n);
            let (l, r) = sides(&heard, |h| [h.early[0] + h.late[0], h.early[1] + h.late[1]]);
            // (A click's energy at 1 kHz, against a click's through the
            // same band.)
            let through = |x: &[f32]| energy(&band(x, RATE, TONE));
            let alone = through(&click(4000));
            let got = 0.5 * (through(&l) + through(&r)) / alone;
            assert!(got < 3.2 * wanted, "{got} for {wanted} at {at:?}");
            mean += got / 6.0;
        }
        let off = 10.0 * (mean / wanted).log10();
        assert!(off.abs() < 2.0, "absorbing {wall}: {off} dB off {wanted}");
    }
}

/// "A diffuse field: alike in both at low frequencies and unrelated at
/// high, crossing over where the spacing is about a third of a
/// wavelength."
#[test]
fn space_tail_is_alike_in_both_microphones_low_and_unrelated_high() {
    let room = room([20.0, 15.0, 8.0], [0.2; BANDS]);
    let read = |apart: f32, hz: f32| {
        let mics = Mic::spaced([10.0, 4.0, 2.0], apart);
        let mut space = Space::new(RATE, room, mics, &[[6.0, 11.0, 1.5]], 0);
        let mut noise = White::new(31);
        let n = 5 * RATE as usize;
        let heard: Vec<Heard> = (0..n).map(|_| space.heard(&[noise.sample()])).collect();
        let (l, r) = sides(&heard, |h| h.late);
        let from = RATE as usize;
        alike(&band(&l, RATE, hz)[from..], &band(&r, RATE, hz)[from..])
    };
    for apart in [0.17, 0.5] {
        let turn = 0.3016 * SOUND / apart;
        let (low, at, high) = (read(apart, turn / 5.0), read(apart, turn), read(apart, 5.0 * turn));
        assert!(low > 0.8, "{apart} m apart, at {} Hz: {low}", turn / 5.0);
        assert!((0.2..0.8).contains(&at), "{apart} m apart, at {turn} Hz: {at}");
        assert!(high.abs() < 0.25, "{apart} m apart, at {} Hz: {high}", 5.0 * turn);
    }
    // Nearer each other they are alike higher up.
    assert!(read(0.17, 300.0) > read(0.5, 300.0) + 0.2);
}

/// "It walks there, and each of its paths glides to its new delay and
/// level, so nothing clicks": a tone played while walking stays as smooth
/// as a tone is, and the player arrives.
#[test]
fn space_player_walks_to_a_new_place_with_no_click() {
    let (from, to) = ([1.0, 2.0, 1.0], [5.0, 4.0, 2.0]);
    let hz = 200.0;
    let mut space = Space::new(RATE, Room::LIVE, pair(), &[from], 2);
    let n = 3 * RATE as usize;
    let x = sine(RATE, hz, n);
    let mut heard = Vec::with_capacity(n);
    for (i, v) in x.iter().enumerate() {
        if i == n / 6 {
            space.place(0, to);
        }
        heard.push(space.heard(&[*v]));
    }
    assert_eq!(space.at(0), Some(to));
    let (all, _) = sides(&heard, Heard::all);
    let moving = &all[n / 6..n / 2];
    // The sharpest a sum of tones this loud near this pitch can turn.
    let turn = (std::f32::consts::TAU * hz * 1.02 / RATE).powi(2);
    let bends = moving.windows(3).map(|w| (w[0] - 2.0 * w[1] + w[2]).abs());
    let sharpest = bends.fold(0.0f32, f32::max);
    assert!(
        sharpest < 4.0 * turn * peak(moving),
        "{sharpest} against {}",
        turn * peak(moving)
    );
    // Arrived, what comes straight and off the walls is what it is from
    // a player who always stood there.
    let mut there = Space::new(RATE, Room::LIVE, pair(), &[to], 2);
    let stood = hear(&mut there, &sine(RATE, hz, 9600), 9600);
    let (stood, _) = sides(&stood, straight);
    let (walked, _) = sides(&heard, straight);
    let stood = tone(&stood[4800..], RATE, hz);
    let walked = tone(&walked[n - 4800..], RATE, hz);
    assert!((walked / stood - 1.0).abs() < 0.01, "{walked} for {stood}");
}

/// The planted fault: with the distance law taken out, the laws above
/// read what a send to a reverb gives, and say so. The direct sound is
/// there at once however far the player is, and no quieter for being
/// twice as far, and the same on both sides.
#[test]
fn space_without_its_distance_law_is_caught_by_the_laws() {
    let mics = pair();
    let read = |at: [f32; 3]| {
        let make = || Space::new(RATE, Room::LIVE, mics, &[at], 2).undistanced();
        let heard = hear(&mut make(), &[1.0], (0.05 * RATE) as usize);
        let (l, r) = sides(&heard, |h| h.direct);
        let loud = level(&mut make(), RATE, |h| h.direct);
        ([loudest_at(&l), loudest_at(&r)], loud)
    };
    let (near, further) = ([1.2, 2.0, 1.5], [1.2, 4.0, 1.5]);
    let (came, loud) = read(near);
    let (_, less) = read(further);
    let due = far(near, mics[0].at) / SOUND * RATE;
    assert!(due - came[0] as f32 > 100.0, "due {due}, came {}", came[0]);
    assert_eq!(came[0], came[1]);
    assert!(db(loud[0] / less[0]).abs() < 0.01 && db(loud[0] / loud[1]).abs() < 0.01);
}
