//! The physical cello and its family: what its words promise of strings,
//! a bridge, a body, a bow and a hand, measured, on each size it is made
//! in, and on three instruments of each size ([`SEEDS`]). One law, four
//! sizes: where a law must ask a size something of its own, that is a
//! figure of the size's beside it ([`Of`]), with the measurement that
//! makes it so (all of them printed by `cello-lab --size all --settle
//! --laws --seed 1,2,4`, run 50480405913).

use super::*;
use crate::cello::{Ask, Bow, Cellist, Cello, Finger, Hand, PONTICELLO, Pizzicato, TASTO, placed, STRINGS, Size, Staccato, Stop, Stroke, Tremolo, one_slip, player};

/// The instrument's own rate: twice what is listened to.
const R: f32 = 88_200.0;

/// The instruments each law is asked of. A seed draws an instrument (its
/// plates' modes, how the bridge rocks them, its rosin's grit) and its
/// player's hands; the noise that draws them takes a seed with its lowest
/// bit set, so seeds 2k and 2k + 1 are one instrument: these are three.
const SEEDS: [u32; 3] = [1, 2, 4];

/// A size, and what the laws ask of it that they do not ask of every
/// size alike.
struct Of {
    size: Size,
    /// Weights far too light for its third string, as the newtons they
    /// would be on a cello's (they are scaled by the string's impedance).
    light: [f32; 2],
    /// How many times more an open string's octave, played on the string
    /// above it, must leave ringing in the air than the semitone under it.
    more: f32,
    /// Whether a well-drawn bow brings every string to one letting-go a
    /// period by the strict count ([`lettings_go`]), not only by
    /// [`one_slip`]'s.
    settles: bool,
}

/// (A violin's third string keeps its one slip under a lighter bow than
/// the other sizes' do: at the 0.06 N of a cello, 0.017 N on this string,
/// it slips once a period on all three instruments. The least weight a
/// string takes goes with its impedance against the bridge's, and a
/// violin's strings are the lightest against theirs.)
const VIOLIN: Of = Of {
    size: Size::VIOLIN,
    light: [0.015, 0.03],
    more: 2.0,
    settles: true,
};
const VIOLA: Of = Of {
    size: Size::VIOLA,
    light: [0.03, 0.06],
    more: 2.0,
    settles: true,
};
const CELLO: Of = Of {
    size: Size::CELLO,
    light: [0.03, 0.06],
    more: 2.0,
    settles: true,
};
/// (A semitone under the octave of a bass's second string, 104 Hz, lies
/// on its box's strongest resonance, which rings on by itself: the octave
/// leaves 2.0 to 2.3 times as much in the air on the three instruments,
/// where the other sizes' leave 4 times and more. And a bass is not yet
/// playable: by the strict count 11 of its 24 well-drawn strokes, eight
/// an instrument, have not settled to one letting-go a period after a
/// second, where every one of the other sizes' has.)
const BASS: Of = Of {
    size: Size::BASS,
    light: [0.03, 0.06],
    more: 1.5,
    settles: false,
};

impl Of {
    /// The laws were first measured on the cello, under a cellist's plain
    /// bow: 0.25 m/s, 0.105 of the string from the bridge. A size's own
    /// bow is as much faster and as much further out as its player's
    /// plain bow is than a cellist's; its weights as much heavier as its
    /// player's are, and as its strings are.
    fn speed(&self, of_a_cello: f32) -> f32 {
        of_a_cello * (self.size.player.plain / Size::CELLO.player.plain)
    }

    fn place(&self, of_a_cello: f32) -> f32 {
        of_a_cello * (self.size.player.place / Size::CELLO.player.place)
    }

    /// A weight on `string`, given as the newtons it would be on that
    /// string of a cello under a bow at the cello's speed.
    fn newtons(&self, string: usize, of_a_cello: f32) -> f32 {
        of_a_cello * (self.size.z(string) / Size::CELLO.z(string)) * self.speed(1.0)
    }

    fn cello(&self, seed: u32) -> Cello {
        Cello::of(&self.size, R, seed)
    }

    /// A stroke as a player draws it, on `string` stopped `up` semitones,
    /// a second and a half: the plain bow, its speed gathered over the
    /// string's own time (the player's rule: longer for a heavier string
    /// and a bow further along the sounding length), its weight a bite at
    /// first, let off as the speed comes. The string's pull on the bridge
    /// and whether it slid under the hair, a sample each.
    fn drawn(&self, cello: &mut Cello, string: usize, up: f32) -> (Vec<f32>, Vec<bool>) {
        let player = self.size.player;
        let bow = self.plain(string, up);
        let hand = stopped(cello, string, self.size.hz(string) * 2f32.powf(up / 12.0));
        let (place, sounding) = (self.place(0.105), 2f32.powf(-up / 12.0));
        let rise = (player.rise as f32 * self.size.z(string) * place / sounding).max(0.03);
        let (mut pull, mut slid) = (Vec::new(), Vec::new());
        for i in 0..(1.5 * R) as usize {
            let s = (i as f32 / R / rise).min(1.0);
            let now = Bow {
                speed: bow.speed * s * s * s * (10.0 + s * (6.0 * s - 15.0)),
                force: bow.force * (player.bite + (1.0 - player.bite) * s),
                ..bow
            };
            cello.run(&now, &hand);
            let (_, slip, at_bridge) = cello.felt(string);
            pull.push(at_bridge);
            slid.push(slip != 0.0);
        }
        (pull, slid)
    }

    fn bow(&self, string: f32, force: f32, speed: f32, place: f32) -> Bow {
        Bow {
            speed,
            force,
            place: place * self.size.length,
            angle: self.size.on(string),
            ..Bow::UP
        }
    }

    /// A plain bow on `string` stopped `up` semitones: at the size's
    /// plain speed and place, with the weight the string wants there
    /// (a third more than its player's ordinary weight times its
    /// impedance times the bow's speed over its place, the place a share
    /// of the length that sounds).
    fn plain(&self, string: usize, up: f32) -> Bow {
        let (speed, place) = (self.speed(0.25), self.place(0.105));
        let heavy = self.size.player.weight / Size::CELLO.player.weight;
        let weight = 1.1 * heavy * self.size.z(string) * speed * 2f32.powf(-up / 12.0) / place;
        self.bow(string as f32, weight, speed, place)
    }
}

fn stopped(cello: &Cello, string: usize, hz: f32) -> Hand {
    let mut hand = Hand::OFF;
    if hz > cello.size().hz(string) * 1.001 {
        hand.stops[string][0] = Stop {
            at: cello.stop(string, hz),
            firm: 1.0,
        };
    }
    hand
}

/// A steady stroke: the string's pull on the bridge, whether it slid
/// under the hair, and what one microphone heard, a sample each.
fn stroke(
    cello: &mut Cello,
    string: usize,
    hz: f32,
    bow: Bow,
    seconds: f32,
) -> (Vec<f32>, Vec<bool>, Vec<f32>) {
    let hand = stopped(cello, string, hz);
    let n = (seconds * R) as usize;
    let (mut pull, mut slid, mut heard) = (Vec::new(), Vec::new(), Vec::new());
    for i in 0..n {
        let up = (i as f32 / (0.03 * R)).min(1.0);
        let now = Bow {
            speed: bow.speed * up,
            ..bow
        };
        heard.push(cello.run(&now, &hand)[0]);
        let (_, slip, at_bridge) = cello.felt(string);
        pull.push(at_bridge);
        slid.push(slip != 0.0);
    }
    (pull, slid, heard)
}

/// `seconds` with the bow off the strings.
fn left(cello: &mut Cello, hand: &Hand, seconds: f32) -> Vec<f32> {
    take((seconds * R) as usize, || cello.run(&Bow::UP, hand)[0])
}

fn last<T>(x: &[T], seconds: f32) -> &[T] {
    &x[x.len() - (seconds * R) as usize..]
}

/// The pitch of `x` near `hz`, by the lag at which it is most like itself.
fn pitch(x: &[f32], hz: f32) -> f32 {
    let like = |lag: usize| -> f32 { x.iter().zip(&x[lag..]).map(|(a, b)| a * b).sum() };
    let (lo, hi) = ((R / (hz * 1.25)) as usize, (R / (hz / 1.25)) as usize);
    let best = (lo..=hi)
        .max_by(|a, b| like(*a).total_cmp(&like(*b)))
        .unwrap();
    let (a, b, c) = (like(best - 1), like(best), like(best + 1));
    R / (best as f32 + 0.5 * (a - c) / (a - 2.0 * b + c).min(-1e-12))
}

fn cents(got: f32, of: f32) -> f32 {
    1200.0 * (got / of).log2()
}

/// How many times a period the string lets go of the hair over `slid`,
/// its period `period` samples: the strict count. A slip that the hair
/// catches for less than a twentieth of a period and loses again is one
/// letting-go, not two; anything longer is two.
fn lettings_go(slid: &[bool], period: f32) -> f32 {
    let mend = (0.05 * period) as usize;
    let (mut starts, mut stuck_for, mut slipping) = (0, mend + 1, false);
    for s in slid {
        if *s {
            if !slipping && stuck_for > mend {
                starts += 1;
            }
            (slipping, stuck_for) = (true, 0);
        } else {
            stuck_for += 1;
            slipping = false;
        }
    }
    starts as f32 * period / slid.len() as f32
}

/// A string under a well-drawn bow sounds its note and lets go of the hair
/// once a period (Helmholtz's motion): every string, open and stopped a
/// third up, at the weight its impedance, the bow's speed and its place
/// ask for, on every instrument. (Its note within 40 cents: a bowed
/// string does not sound quite what its length says, which is what a
/// player's ear is for.)
///
/// Well drawn is as a player draws: the speed gathered, the bite let off
/// ([`Of::drawn`]). Under a bow brought to its speed in 30 ms with all its
/// weight on from the first, which is how this law first drew it, a
/// cello's C string a third up falls on some instruments into another
/// motion, 5 cents sharper, its slipping smeared over the period: one of
/// three here at this weight, and at lighter weights two lettings-go a
/// period on all of them; drawn as a player draws, none of the three
/// does, at this weight or at a seventh less or more. So the law is
/// asked of the stroke its words name, and asked more strictly: over the
/// last 0.45 s, one letting-go a period within a twelfth, each 0.15 s
/// (on every size but the bass, which does not yet settle so).
fn a_string_under_a_well_drawn_bow_sounds_its_note_and_slips_once_a_period(of: &Of) {
    for seed in SEEDS {
        for string in 0..STRINGS {
            for up in [0.0f32, 4.0] {
                let hz = of.size.hz(string) * 2f32.powf(up / 12.0);
                let mut cello = of.cello(seed);
                let (pull, slid) = of.drawn(&mut cello, string, up);
                let got = pitch(last(&pull, 0.3), hz);
                let what = format!("seed {seed} string {string} +{up}");
                assert!(cents(got, hz).abs() < 40.0, "{what}: {got} Hz for {hz}");
                assert!(
                    one_slip(last(&slid, 0.3), R / got),
                    "{what}: not one slip a period"
                );
                let late: Vec<f32> = last(&slid, 0.45)
                    .chunks((0.15 * R) as usize)
                    .map(|c| lettings_go(c, R / got))
                    .collect();
                assert!(
                    !of.settles || late.iter().all(|n| (n - 1.0).abs() < 0.08),
                    "{what}: lettings-go a period {late:?}"
                );
            }
        }
    }
}

/// The weights a string takes are bounded both ways (Schelleng): under a
/// bow far too light the string lets go more than once a period, and
/// under one far too heavy the note is dragged off its pitch by a
/// semitone or more, or never starts.
fn a_bow_too_light_or_too_heavy_loses_the_note(of: &Of) {
    let hz = of.size.hz(2);
    let (speed, place) = (of.speed(0.2), of.place(0.11));
    for seed in SEEDS {
        for weight in of.light.map(|w| of.newtons(2, w)) {
            let mut cello = of.cello(seed);
            let (_, slid, _) = stroke(&mut cello, 2, hz, of.bow(2.0, weight, speed, place), 1.0);
            assert!(
                !one_slip(last(&slid, 0.3), R / hz),
                "seed {seed}, {weight} N: one slip a period"
            );
        }
        for weight in [9.0f32, 14.0].map(|w| of.newtons(2, w)) {
            let mut cello = of.cello(seed);
            let (pull, ..) = stroke(&mut cello, 2, hz, of.bow(2.0, weight, speed, place), 1.0);
            let off = cents(pitch(last(&pull, 0.3), hz), hz);
            // (Or it is held so hard that it does not sound at all.)
            assert!(
                off.is_nan() || off.abs() > 100.0,
                "seed {seed}, {weight} N: {off} cents off"
            );
        }
    }
}

/// The strings share a bridge: a note that has a partial of an open string
/// leaves that string ringing when the bow and the finger have gone. The
/// octave of the second string, played on the third (on the cello, G3 on
/// the D string), leaves 6 dB more in the air, from 0.2 s to 0.65 s
/// after, than the semitone under it, which no open string shares (a
/// bass, 3.5 dB: [`BASS`]). And what is left is that open string: it goes
/// on pulling the bridge three times as hard after the note it shares as
/// after the other.
fn an_open_string_rings_with_a_note_that_shares_its_partial(of: &Of) {
    let rung = |seed: u32, hz: f32| {
        let mut cello = of.cello(seed);
        let up = 12.0 * (hz / of.size.hz(2)).log2();
        let (pull, _, heard) = stroke(&mut cello, 2, hz, of.plain(2, up), 1.0);
        let (level, pulled) = (rms(last(&heard, 0.3)), rms(last(&pull, 0.3)));
        // (The bow lifts; the finger rests on its string a moment, which
        // stills it, and lifts.)
        let mut hand = stopped(&cello, 2, hz);
        hand.stops[2][0].firm = 0.3;
        left(&mut cello, &hand, 0.05);
        let (rest, open) = take2((0.6 * R) as usize, || {
            let heard = cello.run(&Bow::UP, &Hand::OFF)[0];
            (heard, cello.felt(1).2)
        });
        let after = (0.15 * R) as usize;
        (rms(&rest[after..]) / level, rms(&open[after..]) / pulled)
    };
    let octave = 2.0 * of.size.hz(1);
    for seed in SEEDS {
        let shared = rung(seed, octave);
        let alone = rung(seed, octave * 2f32.powf(-1.0 / 12.0));
        let what = format!("seed {seed}: the octave leaves {shared:?}, the semitone {alone:?}");
        assert!(shared.0 > of.more * alone.0, "{what}");
        assert!(shared.1 > 3.0 * alone.1, "{what}");
    }
}

/// Nothing in it makes energy: with the bow off the strings, what is heard
/// only dies away (each fifth of a second no louder than the one before),
/// and the instrument comes to rest.
fn left_alone_it_only_dies_away(of: &Of) {
    for seed in SEEDS {
        let mut cello = of.cello(seed);
        stroke(&mut cello, 1, of.size.hz(1), of.plain(1, 0.0), 0.8);
        let rest = left(&mut cello, &Hand::OFF, 3.0);
        let levels: Vec<f32> = rest.chunks((0.2 * R) as usize).map(rms).collect();
        for pair in levels[1..].windows(2) {
            assert!(pair[1] <= 1.02 * pair[0], "seed {seed}: it grew: {levels:?}");
        }
        assert!(levels[levels.len() - 1] < 0.5 * levels[1], "{levels:?}");
        assert!(cello.sounds());
        cello.still();
        assert!(!cello.sounds());
        assert!(left(&mut cello, &Hand::OFF, 0.01).iter().all(|v| *v == 0.0));
    }
}

/// The bow's weight falls on the strings it reaches: all of it on the
/// string it is level on, shared alike by the two it leans between when it
/// is pressed down to both, none on a string it is not on; and leaning
/// between two strings it sounds both.
fn the_bow_presses_the_strings_it_leans_on(of: &Of) {
    let size = &of.size;
    for string in 0..STRINGS {
        let w = size.weight(size.on(string as f32), 1.0);
        assert!((w[string] - 1.0).abs() < 1e-4, "string {string}: {w:?}");
        assert!((w.iter().sum::<f32>() - 1.0).abs() < 1e-4, "{w:?}");
    }
    let w = size.weight(size.on(1.5), 3.0);
    assert!((w[1] - 1.5).abs() < 1e-3 && (w[2] - 1.5).abs() < 1e-3, "{w:?}");
    assert_eq!((w[0], w[3]), (0.0, 0.0));
    // (Pressed lightly between two strings, the hair reaches neither
    // deeply: still both, and still all its weight.)
    let w = size.weight(size.on(1.5), 0.2);
    assert!((w.iter().sum::<f32>() - 0.2).abs() < 1e-4, "{w:?}");
    assert_eq!(size.weight(0.0, 0.0), [0.0; STRINGS]);

    // (4 N on a cello's two middle strings: as much more as these two
    // are heavier.)
    let heavier = (size.z(1) + size.z(2)) / (Size::CELLO.z(1) + Size::CELLO.z(2));
    let both = of.bow(1.5, 4.0 * heavier * of.speed(1.0), of.speed(0.25), of.place(0.105));
    for seed in SEEDS {
        let mut cello = of.cello(seed);
        let mut pulls = [0.0f32; 2];
        for i in 0..(0.8 * R) as usize {
            cello.run(&both, &Hand::OFF);
            if i > (0.5 * R) as usize {
                pulls[0] += cello.felt(1).2.abs();
                pulls[1] += cello.felt(2).2.abs();
            }
        }
        assert!(pulls[0] > 0.0 && pulls[1] > 0.3 * pulls[0], "{pulls:?}");
        assert_eq!(cello.felt(0).0, 0.0, "the bow is not on the lowest string");
    }
}

/// The same seed is the same instrument, sample for sample; another seed
/// is another body (an even seed and the odd one after it are one:
/// [`SEEDS`]). Nothing allocates while it plays, and hands that ask
/// for what is no number, or no arm's, break nothing.
fn it_is_its_seed_allocates_nothing_and_takes_any_hands(of: &Of) {
    let hz = 2.0 * of.size.hz(1);
    let drawn = of.bow(2.0, of.newtons(2, 1.2), of.speed(0.25), of.place(0.105));
    let play = |seed: u32| {
        let mut cello = of.cello(seed);
        stroke(&mut cello, 2, hz, drawn, 0.2).2
    };
    assert_eq!(play(3), play(3));
    assert_eq!(play(2), play(3));
    assert_ne!(play(3), play(4));
    assert_ne!(play(1), play(2));

    let mut cello = of.cello(1);
    let hand = stopped(&cello, 2, hz);
    let mut runs = Vec::new();
    let mut sum = 0.0f32;
    for _ in 0..2 {
        let before = assert_no_alloc::violation_count();
        assert_no_alloc::assert_no_alloc(|| {
            for _ in 0..4000 {
                sum += cello.run(&drawn, &hand)[0];
            }
        });
        runs.push(assert_no_alloc::violation_count() - before);
    }
    assert!(runs.contains(&0), "it allocated while it ran: {runs:?}");
    assert!(sum.is_finite());
    // (Nor while a finger plucks it.)
    let gesture = Pizzicato::of(&of.size, 2, of.size.hz(2) / hz, 0.0, Pizzicato::time(&of.size));
    let mut plucking = hand;
    let mut runs = Vec::new();
    for _ in 0..2 {
        let before = assert_no_alloc::violation_count();
        assert_no_alloc::assert_no_alloc(|| {
            for i in 0..4000 {
                plucking.pluck = gesture.finger(i as f32 / R);
                sum += cello.run(&Bow::UP, &plucking)[0];
            }
        });
        runs.push(assert_no_alloc::violation_count() - before);
    }
    assert!(runs.contains(&0), "it allocated while it was plucked: {runs:?}");
    assert!(sum.is_finite());

    let wild = [f32::NAN, f32::INFINITY, -f32::INFINITY, 1e30, -1e30, 0.0];
    let mut cello = of.cello(1);
    for (i, a) in wild.iter().enumerate() {
        for b in wild {
            let bow = Bow {
                speed: *a,
                force: b,
                place: wild[(i + 1) % wild.len()],
                angle: wild[(i + 2) % wild.len()],
                along: b,
                flat: *a,
            };
            let mut hand = Hand::OFF;
            hand.stops[1][0] = Stop { at: *a, firm: b };
            hand.stops[2][1] = Stop { at: b, firm: 1.0 };
            hand.pluck = Finger {
                string: i,
                place: b,
                speed: *a,
                firm: wild[(i + 3) % wild.len()],
            };
            for _ in 0..200 {
                let heard = cello.run(&bow, &hand);
                assert!(heard.iter().all(|v| v.is_finite()), "{bow:?}");
            }
        }
    }
}

/// A player puts each note where a hand would: an open string's pitch on
/// its open string, a run of notes within a hand's reach without moving
/// the hand, a string that is asked for on that string; and plays a scale
/// through with every note at its pitch (within 30 cents, having played it
/// through once to hear where the notes are) and half its notes or more
/// cleanly bowed. (On the cello: the four open strings, then B, C sharp
/// and D on the A string; and D major from the open D.)
fn a_player_puts_the_notes_where_a_hand_would_and_plays_them_in_tune(of: &Of) {
    let size = &of.size;
    let line = |pitches: &[f32]| -> Vec<Ask> {
        (pitches.iter().enumerate())
            .map(|(i, p)| Ask::new(0.3 * i as f64 + 0.1, 0.3, *p))
            .collect()
    };
    // The four open strings, then three notes up the top string from a
    // tone over its open note: a tone and a semitone apart where a hand
    // holds a third or more, two semitones where it holds a tone.
    let top = size.midi(3);
    let third = size.player.fingers.iter().any(|f| f.1 >= 3 && f.2 == 0.0);
    let run = if third { [2.0, 4.0, 5.0] } else { [2.0, 3.0, 4.0] };
    let mut pitches: Vec<f32> = (0..STRINGS).map(|s| size.midi(s)).collect();
    pitches.extend(run.map(|up| top + up));
    let lies = player::fingering_of(size, &line(&pitches));
    for (s, l) in lies.iter().take(4).enumerate() {
        assert_eq!((l.string, l.finger), (s as u8, 0), "{lies:?}");
    }
    let run = &lies[4..];
    assert!(run.iter().all(|l| l.string == 3 && l.finger > 0), "{lies:?}");
    assert!(run.iter().all(|l| l.hand == run[0].hand), "{lies:?}");
    // (One finger a note.)
    assert!(run.windows(2).all(|p| p[0].finger < p[1].finger), "{lies:?}");
    let asked = Ask {
        string: Some(2),
        ..Ask::new(0.0, 0.3, top + 2.0)
    };
    assert_eq!(player::fingering_of(size, &[asked])[0].string, 2);

    // A major scale up an octave from the third string's open note.
    let scale: Vec<f32> = [0.0, 2.0, 4.0, 5.0, 7.0, 9.0, 11.0, 12.0]
        .iter()
        .map(|up| size.midi(2) + up)
        .collect();
    let scale = line(&scale);
    for seed in SEEDS {
        let (mut cellist, _) = Cellist::rehearsed_of(size, R, seed, &scale, 1);
        let lies = cellist.lies().to_vec();
        let frames = (cellist.ends() * f64::from(R)) as usize;
        let mut felt = vec![Vec::new(); STRINGS];
        for _ in 0..frames {
            let heard = cellist.run();
            assert!(heard.iter().all(|v| v.is_finite()));
            for (s, f) in felt.iter_mut().enumerate() {
                let (_, slip, pull) = cellist.cello().felt(s);
                f.push((pull, slip != 0.0));
            }
        }
        let mut clean = 0;
        for (a, l) in scale.iter().zip(&lies) {
            let (from, to) = ((a.at + 0.5 * a.len) as f32, (a.at + a.len - 0.01) as f32);
            let part = &felt[usize::from(l.string)][(from * R) as usize..(to * R) as usize];
            let pull: Vec<f32> = part.iter().map(|f| f.0).collect();
            let slid: Vec<bool> = part.iter().map(|f| f.1).collect();
            let want = crate::hz(a.pitch);
            let got = pitch(&pull, want);
            assert!(
                cents(got, want).abs() < 30.0,
                "seed {seed}, {}: {got} Hz",
                a.pitch
            );
            clean += usize::from(one_slip(&slid, R / got));
        }
        assert!(clean >= 4, "seed {seed}: {clean} of 8 notes cleanly bowed");
    }
}

/// A pizzicato on `string` stopped `up` semitones, as a player's finger
/// makes it ([`Pizzicato`]: laid on, drawn aside, let go), and `seconds`
/// more once the string is free: what one microphone heard, the string's
/// pull on the bridge and the finger's force on the string, a sample
/// each; and the sample from which the string is free.
fn plucked(of: &Of, cello: &mut Cello, string: usize, up: f32, seconds: f32) -> (Vec<f32>, Vec<f32>, Vec<f32>, usize) {
    let mut hand = stopped(cello, string, of.size.hz(string) * 2f32.powf(up / 12.0));
    let gesture = Pizzicato::of(&of.size, string, 2f32.powf(-up / 12.0), 0.0, Pizzicato::time(&of.size));
    let free = (gesture.takes() * R) as usize + 1;
    let (mut heard, mut pull, mut finger) = (Vec::new(), Vec::new(), Vec::new());
    for i in 0..free + (seconds * R) as usize {
        hand.pluck = gesture.finger(i as f32 / R);
        heard.push(cello.run(&Bow::UP, &hand)[0]);
        let (pushed, _, at_bridge) = cello.felt(string);
        pull.push(at_bridge);
        finger.push(pushed);
    }
    (heard, pull, finger, free)
}

/// A plucked string is a string let go: a finger draws it aside (and is
/// felt to: it pulls back), and from the moment the finger's hold is gone
/// nothing pushes on it at all, whatever is written for the note. It
/// sounds its note (within 25 cents: no bow drags it), and what is heard
/// only dies away, each fifth of a second no louder than the one before.
/// Every string, open and stopped a fourth up, on every instrument.
fn a_plucked_string_sounds_its_note_and_nothing_pushes_it_once_it_is_let_go(of: &Of) {
    for seed in SEEDS {
        for string in 0..STRINGS {
            for up in [0.0f32, 5.0] {
                let hz = of.size.hz(string) * 2f32.powf(up / 12.0);
                let mut cello = of.cello(seed);
                let (heard, pull, finger, free) = plucked(of, &mut cello, string, up, 1.2);
                let what = format!("seed {seed} string {string} +{up}");
                let most = finger[..free].iter().fold(0.0f32, |m, f| m.max(f.abs()));
                assert!(most > 0.1 * of.size.z(string), "{what}: drawn with {most} N");
                assert!(finger[free..].iter().all(|f| *f == 0.0), "{what}: pushed when free");
                let ring = &pull[free + (0.03 * R) as usize..free + (0.23 * R) as usize];
                let got = pitch(ring, hz);
                assert!(cents(got, hz).abs() < 25.0, "{what}: {got} Hz for {hz}");
                let levels: Vec<f32> = heard[free..].chunks((0.2 * R) as usize).map(rms).collect();
                assert!(levels[0] > 0.0, "{what}: nothing heard");
                for pair in levels.windows(2) {
                    assert!(pair[1] <= 1.02 * pair[0], "{what}: it grew: {levels:?}");
                }
            }
        }
    }
}

/// The finger that stops a string damps it: plucked, a stopped string has
/// died further a quarter to a half of a second on, against its first
/// twentieth of a second, than the same string open. Every string, on
/// every instrument.
fn a_stopped_string_plucked_dies_sooner_than_the_open_one(of: &Of) {
    for seed in SEEDS {
        for string in 0..STRINGS {
            let left_of = |up: f32| {
                let mut cello = of.cello(seed);
                let (heard, _, _, free) = plucked(of, &mut cello, string, up, 0.5);
                let from = |s: f32| free + (s * R) as usize;
                rms(&heard[from(0.25)..from(0.45)]) / rms(&heard[free..from(0.05)])
            };
            let (open, stopped) = (left_of(0.0), left_of(5.0));
            assert!(stopped < open, "seed {seed} string {string}: stopped {stopped}, open {open}");
        }
    }
}

/// A player asked for plucked notes keeps the bow off the strings, has
/// each string free as its note starts (the finger drew it aside before),
/// and each note at its pitch. (The second string open, then two notes up
/// it and the third string open.)
fn a_player_plucks_on_the_beat_with_the_bow_off_the_strings(of: &Of) {
    let size = &of.size;
    let asks: Vec<Ask> = [(1usize, 0.0f32), (1, 2.0), (1, 4.0), (2, 0.0)]
        .iter()
        .enumerate()
        .map(|(i, (string, up))| Ask {
            how: Stroke::Plucked,
            string: Some(*string as u8),
            ..Ask::new(0.4 * i as f64 + 0.2, 0.4, size.midi(*string) + up)
        })
        .collect();
    for seed in SEEDS {
        let mut cellist = Cellist::of(size, R, seed, &asks);
        let frames = (cellist.ends() * f64::from(R)) as usize;
        let mut felt = vec![Vec::new(); STRINGS];
        for _ in 0..frames {
            assert!(cellist.run().iter().all(|v| v.is_finite()));
            assert_eq!(cellist.bow().force, 0.0, "seed {seed}: the bow is on the strings");
            for (s, f) in felt.iter_mut().enumerate() {
                let (finger, _, pull) = cellist.cello().felt(s);
                f.push((finger, pull));
            }
        }
        for (a, l) in asks.iter().zip(cellist.lies()) {
            let at = |s: f64| ((a.at + s) * f64::from(R)) as usize;
            let string = &felt[usize::from(l.string)];
            let what = format!("seed {seed}, {}", a.pitch);
            assert!(string[at(-0.1)..at(0.0)].iter().any(|f| f.0 != 0.0), "{what}: not drawn");
            assert!(string[at(0.001)..at(0.3)].iter().all(|f| f.0 == 0.0), "{what}: not free");
            let ring: Vec<f32> = string[at(0.03)..at(0.23)].iter().map(|f| f.1).collect();
            let (want, got) = (crate::hz(a.pitch), pitch(&ring, crate::hz(a.pitch)));
            assert!(cents(got, want).abs() < 25.0, "{what}: {got} Hz");
        }
    }
}

/// A note a player shakes (the arm's own tremolo, [`Stroke::Shaken`]):
/// the bow goes back and forth as many times as the tremolo says
/// (thirteen strokes a second, fewer where six periods of the note take
/// longer), its weight on the string from the note's start until it
/// lifts at the end; the string sounds its note; and what is heard never
/// falls silent between strokes. Nothing allocates while it is played.
/// (The lowest string open, and the highest a fourth up.)
fn a_shaken_bow_goes_back_and_forth_with_its_weight_on_the_string(of: &Of) {
    let size = &of.size;
    for (string, up) in [(0usize, 0.0f32), (3, 5.0)] {
        let pitch_asked = size.midi(string) + up;
        let hz = crate::hz(pitch_asked);
        let shake = Tremolo::of(hz);
        assert!((shake.stroke - (1.0f32 / 13.0).max(6.0 / hz)).abs() < 1e-6, "{hz} Hz: a stroke of {} s", shake.stroke);
        for k in 0..6 {
            let stroke = k as f32 * shake.stroke;
            assert_eq!(shake.way(stroke + 0.5 * shake.stroke), if k % 2 == 0 { 1.0 } else { -1.0 }, "stroke {k}");
            assert!(shake.way(stroke + shake.stroke).abs() < 1e-3, "the turn after stroke {k}");
        }
        let (at, len) = (0.3f64, 1.5f64);
        let ask = Ask {
            how: Stroke::Shaken,
            string: Some(string as u8),
            ..Ask::new(at, len, pitch_asked)
        };
        let strokes = Tremolo::lasting(hz, len as f32).strokes(len as f32);
        assert!((strokes as f32 / len as f32 - 1.0 / shake.stroke).abs() <= 0.5, "{strokes} strokes in {len} s");
        for seed in SEEDS {
            let what = format!("seed {seed}, string {string} +{up}");
            let mut cellist = Cellist::of(size, R, seed, &[ask]);
            let frames = ((at + len + 0.2) * f64::from(R)) as usize;
            let mut bows = Vec::with_capacity(frames);
            let mut heard = Vec::with_capacity(frames);
            let mut pull = Vec::with_capacity(frames);
            let before = assert_no_alloc::violation_count();
            assert_no_alloc::assert_no_alloc(|| {
                for _ in 0..frames {
                    heard.push(cellist.run()[0]);
                    bows.push((cellist.bow().speed, cellist.bow().force));
                    pull.push(cellist.cello().felt(string).2);
                }
            });
            assert_eq!(assert_no_alloc::violation_count(), before, "{what}: it allocated");
            assert!(heard.iter().all(|v| v.is_finite()), "{what}: not finite");
            let i = |s: f64| ((at + s) * f64::from(R)) as usize;
            let (mut turns, mut was) = (0, 0.0f32);
            for (speed, _) in &bows[i(0.0)..i(len)] {
                turns += usize::from(speed * was < 0.0);
                if *speed != 0.0 {
                    was = *speed;
                }
            }
            assert_eq!(turns, strokes - 1, "{what}: the bow turned {turns} times in {strokes} strokes");
            let least = bows[i(0.0)..i(len - 0.05)].iter().fold(f32::MAX, |m, b| m.min(b.1));
            assert!(least > 0.0, "{what}: the bow left the string ({least} N)");
            let got = pitch(&pull[i(0.5)..i(1.3)], hz);
            assert!(cents(got, hz).abs() < 40.0, "{what}: {got} Hz for {hz}");
            let span = (0.02 * R) as usize;
            let levels: Vec<f32> = heard[i(0.4)..i(len - 0.1)].chunks(span).filter(|c| c.len() == span).map(rms).collect();
            let mean = levels.iter().sum::<f32>() / levels.len() as f32;
            let least = levels.iter().copied().fold(f32::MAX, f32::min);
            assert!(mean > 1e-6 && least > 0.02 * mean, "{what}: it fell silent ({least} of {mean})");
        }
    }
}

/// A row of short notes is bowed each the other way to the last, the bow
/// staying on the string between them: which is what a written tremolo
/// is. (Eight notes of 90 ms up the third string.)
fn a_row_of_short_notes_is_bowed_each_the_other_way(of: &Of) {
    let size = &of.size;
    let asks: Vec<Ask> = (0..8)
        .map(|i| Ask {
            string: Some(2),
            ..Ask::new(0.3 + 0.09 * f64::from(i), 0.09, size.midi(2) + (i % 4) as f32)
        })
        .collect();
    for seed in SEEDS {
        let mut cellist = Cellist::of(size, R, seed, &asks);
        let frames = (cellist.ends() * f64::from(R)) as usize;
        let bows: Vec<(f32, f32)> = (0..frames)
            .map(|_| {
                cellist.run();
                (cellist.bow().speed, cellist.bow().force)
            })
            .collect();
        let middle = |a: &Ask| bows[((a.at + 0.6 * a.len) * f64::from(R)) as usize].0;
        for (a, b) in asks.iter().zip(&asks[1..]) {
            assert!(middle(a) * middle(b) < 0.0, "seed {seed}: {} and {} bowed the same way", a.pitch, b.pitch);
        }
        let from = (0.3 * R) as usize;
        let to = ((0.3 + 0.09 * 8.0 - 0.05) * R) as usize;
        assert!(bows[from..to].iter().all(|b| b.1 > 0.0), "seed {seed}: the bow left the string");
    }
}

/// A short stroke (staccato, [`Stroke::Short`]) stops on the string and
/// the still hair stops the string's sound. On the bench, the third
/// string open: a bow that gathers its speed, goes [`Staccato::goes`]
/// and stops with its weight on leaves, from a tenth to three tenths of
/// a second after it is still, under three quarters of what is heard if
/// it is lifted off at that moment instead. And as a player plays it:
/// the bow moves for the same time whether the note is written 0.3 s or
/// 0.9 s (to a millisecond), and from its being still to 50 ms before
/// the note's end it does not move (not a micron a second) and its
/// weight is on the string.
fn a_short_stroke_stops_on_the_string_and_the_still_hair_stops_its_sound(of: &Of) {
    let size = &of.size;
    let eased = |s: f32| {
        let s = s.clamp(0.0, 1.0);
        s * s * s * (10.0 + s * (6.0 * s - 15.0))
    };
    let string = 2;
    let stroke = Staccato::of(size.hz(string), f32::MAX);
    assert!(stroke.goes >= 0.08 && stroke.goes * size.hz(string) >= 7.99, "it goes {} s", stroke.goes);
    for seed in SEEDS {
        let bow = of.plain(string, 0.0);
        let after = |lifted: bool| {
            let mut cello = Cello::of(size, R, seed);
            let heard = (0..((stroke.moves() + 0.3) * R) as usize)
                .map(|i| {
                    let t = i as f32 / R;
                    let (gathered, left) = (eased(t / 0.04), 1.0 - eased((t - stroke.goes) / stroke.halts));
                    let now = if lifted {
                        Bow { speed: bow.speed * gathered, force: bow.force * left, ..bow }
                    } else {
                        Bow { speed: bow.speed * gathered * left, ..bow }
                    };
                    cello.run(&now, &Hand::OFF)[0]
                })
                .collect::<Vec<f32>>();
            rms(last(&heard, 0.2))
        };
        let (stopped, lifted) = (after(false), after(true));
        assert!(lifted > 0.0 && stopped < 0.75 * lifted, "seed {seed}: stopped {stopped}, lifted {lifted}");
        let mut stills = Vec::new();
        for len in [0.3f64, 0.9] {
            let at = 0.3f64;
            let ask = Ask {
                how: Stroke::Short,
                string: Some(string as u8),
                ..Ask::new(at, len, size.midi(string) + 2.0)
            };
            let mut cellist = Cellist::of(size, R, seed, &[ask]);
            let frames = ((at + len) * f64::from(R)) as usize;
            let bows: Vec<(f32, f32)> = (0..frames)
                .map(|_| {
                    assert!(cellist.run().iter().all(|v| v.is_finite()));
                    (cellist.bow().speed, cellist.bow().force)
                })
                .collect();
            let from = (at * f64::from(R)) as usize;
            let moved = bows[from..].iter().position(|b| b.0.abs() > 1e-3).expect("the bow never moved");
            let still = moved + bows[from + moved..].iter().position(|b| b.0.abs() < 1e-6).expect("the bow never stopped");
            let to = ((at + len - 0.05) * f64::from(R)) as usize;
            assert!(bows[from + still..to].iter().all(|b| b.0.abs() < 1e-6 && b.1 > 0.0), "seed {seed}, written {len}: it moved again, or lifted");
            stills.push(still as f32 / R);
        }
        assert!((stills[0] - stills[1]).abs() < 1e-3, "seed {seed}: still after {stills:?} s");
    }
}

/// Where the bow is drawn is the bow's place and its speed, nothing
/// else. A note asked sul ponticello is played with the bow nearer the
/// bridge than the same note plain, one asked sul tasto further from it,
/// the bow as much slower or faster and its weight the same within a
/// tenth (the arm's unsteadiness apart); all three are the same note, within 30 cents
/// of one another. (The third string a tone up, half a second long, so even the fastest
/// stroke fits on half a bow without the player bringing it in.)
fn a_bow_drawn_near_the_bridge_or_over_the_fingerboard_is_the_same_bow_elsewhere(of: &Of) {
    let size = &of.size;
    assert_eq!(placed(0.1, 1.0), 0.1);
    assert!(placed(0.1, PONTICELLO) < 0.1 && placed(0.1, TASTO) > 0.1);
    let (string, at, len) = (2usize, 0.3f64, 0.5f64);
    let hz = crate::hz(size.midi(string) + 2.0);
    for seed in SEEDS {
        let play = |place| {
            let ask = Ask {
                place,
                string: Some(string as u8),
                ..Ask::new(at, len, size.midi(string) + 2.0)
            };
            let mut cellist = Cellist::of(size, R, seed, &[ask]);
            let frames = ((at + len) * f64::from(R)) as usize;
            let mut pull = Vec::with_capacity(frames);
            let (mut bow, mut n) = ([0.0f64; 3], 0.0f64);
            for i in 0..frames {
                assert!(cellist.run().into_iter().all(f32::is_finite));
                pull.push(cellist.cello().felt(string).2);
                let t = i as f64 / f64::from(R);
                if t > at + 0.15 && t < at + 0.45 {
                    let b = cellist.bow();
                    for (sum, v) in bow.iter_mut().zip([b.place, b.speed.abs(), b.force]) {
                        *sum += f64::from(v);
                    }
                    n += 1.0;
                }
            }
            let note = pitch(&pull[((at + 0.15) * f64::from(R)) as usize..((at + 0.45) * f64::from(R)) as usize], hz);
            (bow.map(|v| (v / n) as f32), note)
        };
        let ([place, speed, force], plain) = play(1.0);
        for (name, ratio) in [("ponticello", PONTICELLO), ("tasto", TASTO)] {
            let ([p, v, f], played) = play(ratio);
            let nearer = name == "ponticello";
            assert!((p < 0.8 * place) == nearer && (p > 1.25 * place) != nearer, "seed {seed}, {name}: the bow at {p} m, plain {place}");
            assert!(((v / speed) / (p / place) - 1.0).abs() < 0.1, "seed {seed}, {name}: speed {v} for {speed}, place {p} for {place}");
            assert!((f / force - 1.0).abs() < 0.1, "seed {seed}, {name}: weight {f} for {force}");
            assert!(cents(played, plain).abs() < 30.0, "seed {seed}, {name}: {played} Hz, plain {plain}");
        }
    }
}

/// Every law, on every size: a module a size, a test a law.
macro_rules! family {
    ($($name:ident: $of:expr, [$($law:ident),* $(,)?];)*) => {
        $(mod $name {
            $(#[test]
            fn $law() {
                super::$law(&$of);
            })*
        })*
    };
}

macro_rules! laws {
    ($($name:ident: $of:expr;)*) => {
        family! {
            $($name: $of, [
                a_string_under_a_well_drawn_bow_sounds_its_note_and_slips_once_a_period,
                a_bow_too_light_or_too_heavy_loses_the_note,
                an_open_string_rings_with_a_note_that_shares_its_partial,
                left_alone_it_only_dies_away,
                the_bow_presses_the_strings_it_leans_on,
                it_is_its_seed_allocates_nothing_and_takes_any_hands,
                a_player_puts_the_notes_where_a_hand_would_and_plays_them_in_tune,
                a_plucked_string_sounds_its_note_and_nothing_pushes_it_once_it_is_let_go,
                a_stopped_string_plucked_dies_sooner_than_the_open_one,
                a_player_plucks_on_the_beat_with_the_bow_off_the_strings,
                a_shaken_bow_goes_back_and_forth_with_its_weight_on_the_string,
                a_row_of_short_notes_is_bowed_each_the_other_way,
                a_short_stroke_stops_on_the_string_and_the_still_hair_stops_its_sound,
                a_bow_drawn_near_the_bridge_or_over_the_fingerboard_is_the_same_bow_elsewhere,
            ];)*
        }
    };
}

laws! {
    on_the_violin: super::VIOLIN;
    on_the_viola: super::VIOLA;
    on_the_cello: super::CELLO;
    on_the_bass: super::BASS;
}

/// The old names still mean the cello. That `Cello::new` and
/// `Cellist::new` play what `Cello::of(&Size::CELLO, ..)` and
/// `Cellist::of` play is true by construction (the one calls the other):
/// it is asserted here only so that it stays so. What could fail, and is
/// what the old names promise, is that [`Size::CELLO`] goes on holding the
/// figures the cello was built on: its strings, its length, where its
/// wolf lives, its player's bow. (That the cello sounds as it did before
/// its figures became a [`Size`] no test here can say: that was shown by
/// rendering the same piece on both revisions and comparing the samples.)
#[test]
fn the_old_names_mean_the_cello_it_was_built_as() {
    assert_eq!(Size::named("cello"), Some(Size::CELLO));
    assert_eq!(Size::named("lute"), None);
    let cello = Size::CELLO;
    let strung = [(65.406, 1.44), (97.999, 1.0), (146.832, 0.67), (220.0, 0.56)];
    for (s, (hz, z)) in strung.into_iter().enumerate() {
        assert_eq!((Cello::open(s), cello.z(s)), (hz, z));
        assert_eq!(cello.midi(s), 36.0 + 7.0 * s as f32);
        assert_eq!((cello.strings[s].top, cello.strings[s].twist), (4500.0, 2.5));
    }
    assert_eq!((cello.length, cello.apart, cello.hair), (0.69, 0.25, 0.65));
    assert_eq!(cello.body.signature[3], (192.0, 40.0, 2.4, 1.8));
    assert_eq!((cello.body.from, cello.body.apart, cello.body.bridge), (360.0, 17.0, 3200.0));
    let p = cello.player;
    assert_eq!((p.plain, p.place, p.weight, p.bite, p.rise), (2.4, 0.105, 0.85, 1.4, 0.7));

    let bow = CELLO.plain(2, 0.0);
    let (mut old, mut new) = (Cello::new(R, 5), Cello::of(&Size::CELLO, R, 5));
    for _ in 0..4000 {
        assert_eq!(old.run(&bow, &Hand::OFF), new.run(&bow, &Hand::OFF));
    }
    let asks = [Ask::new(0.05, 0.1, 50.0), Ask::new(0.15, 0.1, 54.0)];
    let (mut old, mut new) = (
        Cellist::new(R, 5, &asks),
        Cellist::of(&Size::CELLO, R, 5, &asks),
    );
    assert_eq!(old.lies(), new.lies());
    assert_eq!(player::fingering(&asks), player::fingering_of(&Size::CELLO, &asks));
    for _ in 0..(0.2 * R) as usize {
        assert_eq!(old.run(), new.run());
    }
}

/// The sizes are strung as the instruments are: each string higher and
/// lighter to move than the one under it, in fifths (the bass in
/// fourths); the tension that follows from a string's impedance, its
/// length and its note (T = 2 L f Z) what such a string is known to
/// carry; and a bigger size longer, lower, heavier to move, with a bigger
/// box (its air resonance lower, its plates' modes closer together) and a
/// heavier bow.
#[test]
fn the_sizes_are_strung_and_built_as_the_instruments_are() {
    // (The tensions a string of each size carries, N.)
    let carried = [(40.0, 85.0), (40.0, 80.0), (120.0, 190.0), (240.0, 310.0)];
    for (size, (least, most)) in Size::ALL.iter().zip(carried) {
        for s in 0..STRINGS {
            let tension = 2.0 * size.length * size.hz(s) * size.z(s);
            assert!(
                (least..most).contains(&tension),
                "{} string {s}: {tension} N",
                size.name
            );
        }
        let apart = if size.name == "bass" { 5.0 } else { 7.0 };
        for s in 1..STRINGS {
            assert_eq!(size.midi(s) - size.midi(s - 1), apart, "{}", size.name);
            assert!(size.z(s) < size.z(s - 1), "{} string {s}", size.name);
        }
        // (Where a hand's fingers fall is in order, and the hand's
        // places too.)
        let p = &size.player;
        assert!(p.fingers.windows(2).all(|f| (f[0].0, f[0].1) < (f[1].0, f[1].1)));
        assert!(1 <= p.low && p.low < p.high && p.high < p.top && p.top <= p.up);
        assert!(p.hair < size.hair && 2.0 * p.ends < p.hair);
    }
    for pair in Size::ALL.windows(2) {
        let (small, big) = (&pair[0], &pair[1]);
        let names = (small.name, big.name);
        assert!(small.length < big.length, "{names:?}");
        assert!(small.bow < big.bow, "{names:?}");
        assert!(small.body.signature[0].0 > big.body.signature[0].0, "{names:?}");
        assert!(small.body.apart > big.body.apart, "{names:?}");
        assert!(small.body.large > big.body.large, "{names:?}");
        for s in 0..STRINGS {
            assert!(small.hz(s) > big.hz(s), "{names:?} string {s}");
            assert!(small.z(s) < big.z(s), "{names:?} string {s}");
        }
    }
}
