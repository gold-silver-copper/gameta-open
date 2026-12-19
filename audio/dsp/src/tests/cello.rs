//! The physical cello and its family: what its words promise of strings,
//! a bridge, a body, a bow and a hand, measured, on each size it is made
//! in. One law, four instruments: where a law must ask a size something
//! of its own (how light is too light, which string rings with which),
//! that is a figure of the size's, beside it.

use super::*;
use crate::cello::{Ask, Bow, Cellist, Cello, Hand, STRINGS, Size, Stop, one_slip, player};

/// The instrument's own rate: twice what is listened to.
const R: f32 = 88_200.0;

/// A size, and what the laws ask of it that they do not ask of every
/// size alike.
struct Of {
    size: Size,
    /// Weights far too light for its third string, as the newtons they
    /// would be on a cello's (they are scaled by the string's impedance).
    light: [f32; 2],
    /// How far a bow far too heavy drags its third string off its note
    /// at the least (cents).
    dragged: f32,
    /// The open string that is to ring with a note (its octave, played on
    /// the string above it), and how many times more that note must leave
    /// ringing than the semitone under it.
    rung: usize,
    more: f32,
}

const VIOLIN: Of = Of {
    size: Size::VIOLIN,
    light: [0.03, 0.06],
    dragged: 100.0,
    rung: 1,
    more: 2.0,
};
/// (A viola's third string still holds its one slip under a lighter bow
/// than a cello's does; its box rings on after either note, so the open
/// string's share of what is left is smaller.)
const VIOLA: Of = Of {
    size: Size::VIOLA,
    light: [0.015, 0.03],
    dragged: 100.0,
    rung: 1,
    more: 1.5,
};
const CELLO: Of = Of {
    size: Size::CELLO,
    light: [0.03, 0.06],
    dragged: 100.0,
    rung: 1,
    more: 2.0,
};
/// (A semitone under the octave of a bass's second string lies on its
/// box's strongest resonance, which rings on by itself: its third string
/// is the one listened for. And a bass's string under a bow far too heavy
/// is a roar with no one pitch: what is asked is that it is not its note
/// by a quarter tone or more.)
const BASS: Of = Of {
    size: Size::BASS,
    light: [0.03, 0.06],
    dragged: 50.0,
    rung: 2,
    more: 1.5,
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

/// A string under a well-drawn bow sounds its note and lets go of the hair
/// once a period (Helmholtz's motion): every string, open and stopped a
/// third up, at the weight its impedance, the bow's speed and its place
/// ask for. (Its note within 40 cents: a bowed string does not sound quite
/// what its length says, which is what a player's ear is for.)
fn a_string_under_a_well_drawn_bow_sounds_its_note_and_slips_once_a_period(of: &Of) {
    for string in 0..STRINGS {
        for up in [0.0f32, 4.0] {
            let hz = of.size.hz(string) * 2f32.powf(up / 12.0);
            let mut cello = of.cello(1);
            let (pull, slid, _) = stroke(&mut cello, string, hz, of.plain(string, up), 1.2);
            let got = pitch(last(&pull, 0.3), hz);
            assert!(
                cents(got, hz).abs() < 40.0,
                "string {string} +{up}: {got} Hz for {hz}"
            );
            assert!(
                one_slip(last(&slid, 0.3), R / got),
                "string {string} +{up}: not one slip a period"
            );
        }
    }
}

/// The weights a string takes are bounded both ways (Schelleng): under a
/// bow far too light the string lets go more than once a period, and
/// under one far too heavy the note is dragged off its pitch (by a
/// semitone or more, on every size but the bass), or never starts.
fn a_bow_too_light_or_too_heavy_loses_the_note(of: &Of) {
    let hz = of.size.hz(2);
    let (speed, place) = (of.speed(0.2), of.place(0.11));
    for weight in of.light.map(|w| of.newtons(2, w)) {
        let mut cello = of.cello(1);
        let (_, slid, _) = stroke(&mut cello, 2, hz, of.bow(2.0, weight, speed, place), 1.0);
        assert!(
            !one_slip(last(&slid, 0.3), R / hz),
            "{weight} N: one slip a period"
        );
    }
    for weight in [9.0f32, 14.0].map(|w| of.newtons(2, w)) {
        let mut cello = of.cello(1);
        let (pull, ..) = stroke(&mut cello, 2, hz, of.bow(2.0, weight, speed, place), 1.0);
        let off = cents(pitch(last(&pull, 0.3), hz), hz);
        // (Or it is held so hard that it does not sound at all.)
        assert!(
            off.is_nan() || off.abs() > of.dragged,
            "{weight} N: {off} cents off"
        );
    }
}

/// The strings share a bridge: a note that has a partial of an open string
/// leaves that string ringing when the bow and the finger have gone. On
/// the cello, G3 on the D string (the open G's octave) leaves 6 dB more,
/// from 0.2 s to 0.6 s after, than F sharp a semitone under it, which no
/// open string shares; on each size, the octave of one open string played
/// on the string above it, against the semitone under. And what is left
/// is that open string: it goes on pulling the bridge three times as hard
/// after the note it shares as after the other.
fn an_open_string_rings_with_a_note_that_shares_its_partial(of: &Of) {
    let on = of.rung + 1;
    let rung = |hz: f32| {
        let mut cello = of.cello(1);
        let up = 12.0 * (hz / of.size.hz(on)).log2();
        let (pull, _, heard) = stroke(&mut cello, on, hz, of.plain(on, up), 1.0);
        let (level, pulled) = (rms(last(&heard, 0.3)), rms(last(&pull, 0.3)));
        // (The bow lifts; the finger rests on its string a moment, which
        // stills it, and lifts.)
        let mut hand = stopped(&cello, on, hz);
        hand.stops[on][0].firm = 0.3;
        left(&mut cello, &hand, 0.05);
        let (rest, open) = take2((0.6 * R) as usize, || {
            let heard = cello.run(&Bow::UP, &Hand::OFF)[0];
            (heard, cello.felt(of.rung).2)
        });
        let after = (0.15 * R) as usize;
        (rms(&rest[after..]) / level, rms(&open[after..]) / pulled)
    };
    let octave = 2.0 * of.size.hz(of.rung);
    let (shared, alone) = (rung(octave), rung(octave * 2f32.powf(-1.0 / 12.0)));
    assert!(
        shared.0 > of.more * alone.0,
        "the octave leaves {shared:?}, the semitone under it {alone:?}"
    );
    assert!(
        shared.1 > 3.0 * alone.1,
        "the octave leaves {shared:?}, the semitone under it {alone:?}"
    );
}

/// Nothing in it makes energy: with the bow off the strings, what is heard
/// only dies away (each fifth of a second no louder than the one before),
/// and the instrument comes to rest.
fn left_alone_it_only_dies_away(of: &Of) {
    let mut cello = of.cello(1);
    stroke(&mut cello, 1, of.size.hz(1), of.plain(1, 0.0), 0.8);
    let rest = left(&mut cello, &Hand::OFF, 3.0);
    let levels: Vec<f32> = rest.chunks((0.2 * R) as usize).map(rms).collect();
    for pair in levels[1..].windows(2) {
        assert!(pair[1] <= 1.02 * pair[0], "it grew: {levels:?}");
    }
    assert!(levels[levels.len() - 1] < 0.5 * levels[1], "{levels:?}");
    assert!(cello.sounds());
    cello.still();
    assert!(!cello.sounds());
    assert!(left(&mut cello, &Hand::OFF, 0.01).iter().all(|v| *v == 0.0));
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
    let mut cello = of.cello(1);
    let both = of.bow(1.5, 4.0 * heavier * of.speed(1.0), of.speed(0.25), of.place(0.105));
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

/// The same seed is the same instrument, sample for sample; another seed
/// is another body. Nothing allocates while it plays, and hands that ask
/// for what is no number, or no arm's, break nothing.
fn it_is_its_seed_allocates_nothing_and_takes_any_hands(of: &Of) {
    let hz = 2.0 * of.size.hz(1);
    let drawn = of.bow(2.0, of.newtons(2, 1.2), of.speed(0.25), of.place(0.105));
    let play = |seed: u32| {
        let mut cello = of.cello(seed);
        stroke(&mut cello, 2, hz, drawn, 0.2).2
    };
    assert_eq!(play(3), play(3));
    assert_ne!(play(3), play(4));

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
    let (mut cellist, _) = Cellist::rehearsed_of(size, R, 1, &scale, 1);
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
        assert!(cents(got, want).abs() < 30.0, "{}: {got} Hz", a.pitch);
        clean += usize::from(one_slip(&slid, R / got));
    }
    assert!(clean >= 4, "{clean} of 8 notes cleanly bowed");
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

/// A cello made the old way is the cello of the family, sample for sample,
/// and its player the family's player on it: nothing of it changed when
/// its figures became a [`Size`].
#[test]
fn a_cello_is_the_family_s_cello() {
    assert_eq!(Size::named("cello"), Some(Size::CELLO));
    assert_eq!(Size::named("lute"), None);
    for (s, hz) in [65.406, 97.999, 146.832, 220.0].into_iter().enumerate() {
        assert_eq!(Cello::open(s), hz);
        assert_eq!(Size::CELLO.midi(s), 36.0 + 7.0 * s as f32);
    }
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
