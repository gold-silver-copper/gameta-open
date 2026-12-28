//! The physical cello and its family: what its words promise of strings,
//! a bridge, a body, a bow and a hand, measured, on each size it is made
//! in, and on three instruments of each size ([`SEEDS`]). One law, four
//! sizes: where a law must ask a size something of its own, that is a
//! figure of the size's beside it ([`Of`]), with the measurement that
//! makes it so (all of them printed by `cello-lab --size all --settle
//! --laws --seed 1,2,4`, run 50480405913).

use super::*;
use crate::Restore as _;
use crate::cello::size::{OUT, node_by};
use crate::cello::{
    Ask, Body, Bow, Bowing, Cellist, Cello, Hand, STRINGS, Section, Size, Stop, Turns, one_slip,
    player,
};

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
    /// How far flat a bow far too heavy drags its note, at least (cents).
    drags: f32,
    /// How many times more an open string's octave, played on the string
    /// above it, must leave ringing in the air than the semitone under it.
    more: f32,
    /// Whether a well-drawn bow brings every string to one letting-go a
    /// period by the strict count ([`lettings_go`]), not only by
    /// [`one_slip`]'s.
    settles: bool,
    /// Held notes that went over to letting go twice a period under one bow or
    /// the other before this one ([`held_as_songs_ask_a_string_stays_itself`]):
    /// string, half steps up it, dB, the page's place and weight, slid into.
    strays: [(usize, f32, f32, f32, f32, bool); 12],
}

/// (A violin's third string keeps its one slip under a lighter bow than
/// the other sizes' do: at the 0.06 N of a cello, 0.017 N on this string,
/// it slips once a period on all three instruments. The least weight a
/// string takes goes with its impedance against the bridge's, and a
/// violin's strings are the lightest against theirs.)
const VIOLIN: Of = Of {
    size: Size::VIOLIN,
    light: [0.015, 0.03],
    drags: 100.0,
    more: 2.0,
    settles: true,
    strays: [
        (1, 3.0, -5.0, -0.6, 0.7, false),
        (3, 3.0, 0.0, -0.6, 1.4, false),
        (3, 3.0, -5.0, 0.0, 1.0, false),
        (3, 9.0, 0.0, -0.6, 1.8, true),
        (3, 9.0, 0.0, 0.0, 1.8, true),
        (3, 9.0, 0.0, 0.5, 1.8, true),
        (2, 5.0, 0.0, -0.6, 1.8, true),
        (2, 5.0, 0.0, 0.0, 1.8, true),
        (2, 5.0, 0.0, 0.5, 1.8, true),
        (1, 3.0, 0.0, 0.0, 1.8, true),
        (1, 3.0, 0.0, 0.5, 1.8, true),
        (3, 3.0, 0.0, -0.6, 1.8, true),
    ],
};
const VIOLA: Of = Of {
    size: Size::VIOLA,
    light: [0.03, 0.06],
    drags: 100.0,
    more: 2.0,
    settles: true,
    strays: [
        (1, 3.0, 0.0, -0.6, 0.7, true),
        (1, 3.0, 0.0, -0.6, 1.0, true),
        (2, 5.0, -5.0, -0.6, 0.7, true),
        (2, 5.0, -5.0, -0.6, 0.7, false),
        (2, 5.0, -5.0, -0.6, 1.0, false),
        (1, 3.0, 0.0, -0.6, 0.7, false),
        (3, 9.0, 0.0, -0.6, 1.8, true),
        (3, 9.0, 0.0, 0.0, 1.8, true),
        (3, 9.0, 0.0, 0.5, 1.8, true),
        (1, 3.0, 0.0, -0.6, 1.4, false),
        (2, 5.0, 0.0, -0.6, 1.8, true),
        (2, 5.0, 0.0, 0.0, 1.8, true),
    ],
};
const CELLO: Of = Of {
    size: Size::CELLO,
    light: [0.03, 0.06],
    drags: 100.0,
    more: 2.0,
    settles: true,
    strays: [
        (3, 3.0, -5.0, -0.6, 0.7, false),
        (1, 3.0, 0.0, -0.6, 1.4, true),
        (1, 3.0, 0.0, -0.6, 1.4, false),
        (1, 3.0, -5.0, -0.6, 1.8, false),
        (3, 9.0, -5.0, -0.6, 1.8, false),
        (1, 3.0, 0.0, -0.6, 1.8, true),
        (3, 3.0, -5.0, 0.0, 0.7, false),
        (1, 3.0, 0.0, 0.0, 1.8, true),
        (3, 9.0, 0.0, -0.6, 1.8, true),
        (3, 9.0, 0.0, 0.0, 1.8, true),
        (3, 9.0, 0.0, 0.5, 1.8, true),
        (3, 3.0, 0.0, -0.6, 1.8, true),
    ],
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
    drags: 20.0,
    more: 1.5,
    settles: false,
    strays: [
        (2, 5.0, -5.0, 0.5, 0.7, false),
        (1, 3.0, -5.0, -0.6, 1.8, true),
        (1, 3.0, -5.0, -0.6, 1.8, false),
        (1, 3.0, -5.0, -0.6, 1.4, false),
        (1, 3.0, 0.0, -0.6, 1.0, false),
        (2, 5.0, -5.0, -0.6, 1.0, false),
        (1, 3.0, -5.0, -0.6, 1.0, true),
        (1, 3.0, -5.0, -0.6, 1.0, false),
        (2, 5.0, -5.0, 0.0, 0.7, false),
        (2, 5.0, 0.0, -0.6, 1.8, true),
        (2, 5.0, 0.0, 0.0, 1.8, true),
        (2, 5.0, 0.0, 0.5, 1.8, true),
    ],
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
        // (And its hair tilted, its arm feeling the string, as a player's.)
        let mut feel = crate::cello::Feel::NEW;
        let period = 2f32.powf(-up / 12.0) / self.size.hz(string);
        for i in 0..(1.5 * R) as usize {
            let s = (i as f32 / R / rise).min(1.0);
            let now = Bow {
                speed: bow.speed * s * s * s * (10.0 + s * (6.0 * s - 15.0)),
                force: bow.force * (player.bite + (1.0 - player.bite) * s),
                flat: player.tilted(1.0, sounding),
                ..bow
            };
            cello.run(&player.leaning(now, &feel, || (1.0, 0.0)), &hand);
            let (_, slip, at_bridge) = cello.felt(string);
            feel.step(slip != 0.0, period, player.feels.2, 1.0 / R);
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
///
/// (One stroke of the twenty-four may keep a second, slight letting-go: a
/// string as stiff as a real one has motions beside Helmholtz's that last.
/// The note is asked of all of them.)
fn a_string_under_a_well_drawn_bow_sounds_its_note_and_slips_once_a_period(of: &Of) {
    let mut strays = Vec::new();
    for seed in SEEDS {
        for string in 0..STRINGS {
            for up in [0.0f32, 4.0] {
                let hz = of.size.hz(string) * 2f32.powf(up / 12.0);
                let mut cello = of.cello(seed);
                let (pull, slid) = of.drawn(&mut cello, string, up);
                let got = pitch(last(&pull, 0.3), hz);
                let what = format!("seed {seed} string {string} +{up}");
                assert!(cents(got, hz).abs() < 40.0, "{what}: {got} Hz for {hz}");
                let late: Vec<f32> = last(&slid, 0.45)
                    .chunks((0.15 * R) as usize)
                    .map(|c| lettings_go(c, R / got))
                    .collect();
                let once = one_slip(last(&slid, 0.3), R / got);
                // (A count over few periods is no finer than one of them.)
                let fine = (1.5 / (0.15 * got)).max(0.08);
                if !once || (of.settles && late.iter().any(|n| (n - 1.0).abs() >= fine)) {
                    strays.push(format!("{what}: lettings-go a period {late:?}"));
                }
            }
        }
    }
    let most = if of.settles { 1 } else { 3 };
    assert!(strays.len() <= most, "{strays:#?}");
}

/// The weights a string takes are bounded both ways (Schelleng): under a
/// bow far too light the string lets go more than once a period, and
/// under one far too heavy the note is dragged off its pitch by a
/// semitone or more (a bass, by a fifth of one: its heavy strings hold their
/// pitch longest, 22 to 45 cents under ten times a plain weight), breaks up,
/// or never starts.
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
            let (pull, slid, _) = stroke(&mut cello, 2, hz, of.bow(2.0, weight, speed, place), 1.0);
            let off = cents(pitch(last(&pull, 0.3), hz), hz);
            // (Or it is held so hard that it does not sound at all, or breaks
            // up near its pitch, letting go no more once a period.)
            let broken = !one_slip(last(&slid, 0.3), R / hz);
            assert!(
                off.is_nan() || off.abs() > of.drags || broken,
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
            assert!(
                pair[1] <= 1.02 * pair[0],
                "seed {seed}: it grew: {levels:?}"
            );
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
    assert!(
        (w[1] - 1.5).abs() < 1e-3 && (w[2] - 1.5).abs() < 1e-3,
        "{w:?}"
    );
    assert_eq!((w[0], w[3]), (0.0, 0.0));
    // (Pressed lightly between two strings, the hair reaches neither
    // deeply: still both, and still all its weight.)
    let w = size.weight(size.on(1.5), 0.2);
    assert!((w.iter().sum::<f32>() - 0.2).abs() < 1e-4, "{w:?}");
    assert_eq!(size.weight(0.0, 0.0), [0.0; STRINGS]);

    // (4 N on a cello's two middle strings: as much more as these two
    // are heavier.)
    let heavier = (size.z(1) + size.z(2)) / (Size::CELLO.z(1) + Size::CELLO.z(2));
    let both = of.bow(
        1.5,
        4.0 * heavier * of.speed(1.0),
        of.speed(0.25),
        of.place(0.105),
    );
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
    let run = if third {
        [2.0, 4.0, 5.0]
    } else {
        [2.0, 3.0, 4.0]
    };
    let mut pitches: Vec<f32> = (0..STRINGS).map(|s| size.midi(s)).collect();
    pitches.extend(run.map(|up| top + up));
    let lies = player::fingering_of(size, &line(&pitches));
    for (s, l) in lies.iter().take(4).enumerate() {
        assert_eq!((l.string, l.finger), (s as u8, 0), "{lies:?}");
    }
    let run = &lies[4..];
    assert!(
        run.iter().all(|l| l.string == 3 && l.finger > 0),
        "{lies:?}"
    );
    assert!(run.iter().all(|l| l.hand == run[0].hand), "{lies:?}");
    // (One finger a note.)
    assert!(
        run.windows(2).all(|p| p[0].finger < p[1].finger),
        "{lies:?}"
    );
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

/// A player who comes in in the middle of a note finds the string singing
/// ([`Cello::sing`]): from its first hundredths of a second it pulls the
/// bridge as hard as it goes on to (within 4 dB), and it goes on in the same
/// motion, one slip a period, at its note.
/// (One of the six may fall out of it: see the law of a well-drawn bow.)
fn a_string_set_singing_goes_on_as_it_was_set(of: &Of) {
    let mut falls = 0;
    for seed in SEEDS {
        for (string, up) in [(1, 4.0f32), (3, 7.0)] {
            let hz = of.size.hz(string) * 2f32.powf(up / 12.0);
            let mut cello = of.cello(seed);
            let bow = of.plain(string, up);
            let hand = stopped(&cello, string, hz);
            cello.sing(string, hz, &bow);
            let felt = take2((0.4 * R) as usize, || {
                cello.run(&bow, &hand);
                let (_, slip, pull) = cello.felt(string);
                (pull, if slip == 0.0 { 0.0 } else { 1.0 })
            });
            let what = format!("seed {seed} string {string}");
            let (first, last_) = (rms(&felt.0[..(0.04 * R) as usize]), rms(last(&felt.0, 0.1)));
            assert!(
                first > 0.63 * last_ && first < 1.6 * last_,
                "{what}: {first} N then {last_}"
            );
            let got = pitch(last(&felt.0, 0.2), hz);
            assert!(cents(got, hz).abs() < 45.0, "{what}: {got} Hz for {hz}");
            let slid: Vec<bool> = last(&felt.1, 0.2).iter().map(|s| *s != 0.0).collect();
            falls += usize::from(!one_slip(&slid, R / got));
        }
    }
    assert!(
        falls <= if of.settles { 1 } else { 3 },
        "{falls} of 6 fall out of it"
    );
}

/// What `size`'s player gives the bridge on its third string for `notes`, each
/// (seconds, dB, semitones up the string, slurred on), from 0.2 s; whether the
/// string slides, and the bow's speed.
fn phrased(
    size: &Size,
    seed: u32,
    notes: &[(f64, f32, f32, bool)],
) -> (Vec<f32>, Vec<bool>, Vec<f32>) {
    let mut at = 0.2;
    let asks: Vec<Ask> = (notes.iter())
        .map(|&(len, loud, up, slur)| {
            at += len;
            Ask {
                slur,
                loud,
                vibrato: 0.6,
                string: Some(2),
                ..Ask::new(at - len, len, size.midi(2) + up)
            }
        })
        .collect();
    let mut player = Cellist::of(size, R, seed, &asks);
    let (mut pull, mut slid, mut speed) = (Vec::new(), Vec::new(), Vec::new());
    for _ in 0..((at + 0.1) * f64::from(R)) as usize {
        player.run();
        let (_, slip, force) = player.cello().felt(2);
        pull.push(force);
        slid.push(slip != 0.0);
        speed.push(player.bow().speed);
    }
    (pull, slid, speed)
}

/// What is longer than a bow does not starve, one note or a slur: a note leaned
/// on twice within its slur (portato), and the same again after it, is as loud
/// as the note held as long, within 1.5 dB, from its start; so is a slur over
/// three notes as they are bowed apart, within 2; and the held note is as loud
/// to its end, within 3, and never sinks more than 3 dB on the way: the bow
/// neither turns nor drops to half its pace in it (a turn lost a lone C4 of a
/// cello 12 dB of its fundamental for a tenth of a second). A shorter note is
/// drawn as fast as a long one, the first of all and after it, within a fifth.
/// Each lean swells 3 dB at least, and 3 more under a note 6 dB louder. About a lean the bow neither stops nor turns, the string does
/// not stay at its octave (one lean of the twelve may, six on a bass), and the
/// hand goes on rocking, half as wide at least.
fn a_phrase_longer_than_a_bow_sings_to_its_end(of: &Of) {
    let at = |t: f32| (t * R) as usize;
    let power = |x: &[f32], from: f32, to: f32| rms(&x[at(from)..at(to)]).powi(2);
    let hz = crate::hz(of.size.midi(2) + 2.0);
    let of_three = |ups: [f32; 3], slur: bool, last: f32| {
        [
            (2.7, -3.0, ups[0], false),
            (2.7, -3.0, ups[1], slur),
            (1.8, last, ups[2], slur),
        ]
    };
    let held = [(7.2, -3.0, 2.0, false); 2];
    let leaned = [of_three([2.0; 3], true, -3.0); 2].concat();
    // (Whole, first two seconds and second time, of held and leaned; slurred
    // and apart; the held note's start and end; a soft last lean and a loud.)
    let (mut long, mut slurs, mut ends, mut last) =
        ([[0.0f32; 2]; 3], [0.0f32; 2], [0.0f32; 2], [0.0f32; 2]);
    let (mut swells, mut strays, mut rocks, mut sinks) = ([0.0f32; 2], 0, [0.0f32; 2], 0.0f32);
    for seed in SEEDS {
        let played = [&held[..], &leaned[..]].map(|notes| phrased(&of.size, seed, notes));
        for (k, (pull, ..)) in played.iter().enumerate() {
            for (sum, (from, to)) in long.iter_mut().zip([(0.5, 7.2), (0.5, 2.5), (7.7, 14.4)]) {
                sum[k] += power(pull, from, to);
            }
        }
        let mut levels: Vec<f32> = (0..160)
            .map(|k| {
                10.0 * power(&played[0].0, 0.6 + 0.04 * k as f32, 0.66 + 0.04 * k as f32).log10()
            })
            .collect();
        levels.sort_by(f32::total_cmp);
        sinks = sinks.max(levels[80] - levels[0]);
        let drawn = &played[0].2[at(0.6)..at(7.2)];
        let pace = drawn.iter().sum::<f32>() / drawn.len() as f32;
        assert!(
            drawn.iter().all(|v| v / pace > 0.5),
            "seed {seed}: the bow turns within a note"
        );
        let mixed = [
            (2.7, -3.0, 2.0, false),
            (7.2, -3.0, 2.0, false),
            (2.7, -3.0, 2.0, false),
        ];
        let (.., speed) = phrased(&of.size, seed, &mixed);
        let [before, held, after] = [1.5, 6.5, 11.4].map(|t| speed[at(t)].abs());
        assert!(
            [before, after].iter().all(|v| (v / held - 1.0).abs() < 0.2),
            "seed {seed}: {before} m/s, {held} held, then {after}"
        );
        for (sum, from) in ends.iter_mut().zip([0.5, 5.2]) {
            *sum += power(&played[0].0, from, from + 2.0);
        }
        for (sum, slur) in slurs.iter_mut().zip([true, false]) {
            *sum += power(
                &phrased(&of.size, seed, &of_three([2.0, 4.0, 5.0], slur, -3.0)).0,
                0.5,
                7.2,
            );
        }
        for (sum, loud) in last.iter_mut().zip([-6.0, 0.0]) {
            *sum += power(
                &phrased(&of.size, seed, &of_three([2.0; 3], true, loud)).0,
                5.7,
                6.1,
            );
        }
        let (pull, slid, speed) = &played[1];
        let level = |t: f32| 10.0 * power(pull, t, t + 0.05).log10();
        let steps = |from: f32, n: usize| (0..n).map(move |k| from + 0.02 * k as f32);
        for (k, on) in [2.9f32, 5.6, 10.1, 12.8].into_iter().enumerate() {
            let low = steps(on - 0.25, 15).map(level).fold(f32::MAX, f32::min);
            swells[k % 2] += (steps(on, 17).map(level).fold(f32::MIN, f32::max) - low) / 6.0;
            let drawn = &speed[at(on - 0.2)..at(on + 0.35)];
            assert!(
                drawn.iter().all(|v| v * drawn[0] > 0.0),
                "seed {seed}, {on} s: the bow stops"
            );
            let octave = |t: &f32| lettings_go(&slid[at(*t)..at(t + 0.08)], R / hz) > 1.4;
            strays += usize::from(steps(on - 0.1, 35).filter(octave).count() > 8);
            // (A reading a semitone off is of a string that slips twice; its
            // pitch is read over eight periods at least.)
            for (sum, from) in rocks.iter_mut().zip([on - 0.5, on + 0.05]) {
                let heard = (0..16).map(|j| at(from + 0.0125 * j as f32));
                let heard =
                    heard.map(|t| cents(pitch(&pull[t..t + at((8.0 / hz).max(0.06))], hz), hz));
                let ends = heard
                    .filter(|c| c.abs() < 100.0)
                    .fold((f32::MAX, f32::MIN), |m, c| (m.0.min(c), m.1.max(c)));
                *sum += ends.1 - ends.0;
            }
        }
    }
    let over = |p: [f32; 2]| 10.0 * (p[1] / p[0]).log10();
    let (long, slurs, ends, last) = (long.map(over), over(slurs), over(ends), over(last));
    let said = format!(
        "leaned against held {long:.1?} dB, apart against slurred {slurs:.1}, held to its end {ends:.1}, sinking {sinks:.1}, \
         a louder lean {last:.1}, swells {swells:.1?}, {strays} strays, rocked {rocks:.0?}"
    );
    println!("{} {said}", of.size.name);
    assert!(
        long.iter().all(|d| d.abs() < 1.5) && slurs.abs() < 2.0 && ends.abs() < 3.0,
        "{said}"
    );
    assert!(sinks < 3.0, "{said}");
    assert!(swells.iter().all(|d| *d > 3.0) && last > 3.0, "{said}");
    assert!(
        strays <= if of.settles { 1 } else { 6 } && rocks[1] > 0.5 * rocks[0],
        "{said}"
    );
}

/// What `player`'s string `s` gives the bridge from second `from` to `to`, and
/// whether it slides, drawn two samples at a time as in a song.
fn held(player: &mut Cellist, s: usize, from: f32, to: f32) -> (Vec<f32>, Vec<bool>) {
    let (mut pull, mut slid) = (Vec::new(), Vec::new());
    for k in 0..(to * R / 2.0) as usize {
        player.run_pair();
        if 2.0 * k as f32 >= from * R {
            let (_, slip, force) = player.cello().felt(s);
            pull.push(force);
            slid.push(slip != 0.0);
        }
    }
    (pull, slid)
}

/// The share of `slid` (every second sample) in which a string of this pitch
/// lets go of the hair another number of times than once a period, eight
/// periods at a time.
fn astray(slid: &[bool], hz: f32) -> f32 {
    let period = 0.5 * R / hz;
    let goes: Vec<f32> = slid
        .chunks_exact((8.0 * period) as usize)
        .map(|c| lettings_go(c, period))
        .collect();
    goes.iter().filter(|g| !(0.7..=1.4).contains(*g)).count() as f32 / goes.len() as f32
}

/// A held note stays itself at the weights and places songs ask for, slid into
/// or begun anew: the string goes over to letting go twice a period (its odd
/// partials gone, a whistle an octave and two over it) in none of them for
/// half its length, and in two of twelve at most for a fifth.
fn held_as_songs_ask_a_string_stays_itself(of: &Of) {
    let mut wrong = Vec::new();
    for (string, up, loud, place, force, slid) in of.strays {
        let note = of.size.midi(string) + up;
        let one = |at: f64, len: f64, pitch: f32| Ask {
            loud,
            vibrato: 0.46,
            string: Some(string as u8),
            ..Ask::new(at, len, pitch)
        };
        let slide = if slid { 0.3 } else { 0.0 };
        let asks = [
            one(0.1, 1.0, note + 2.0),
            Ask {
                slur: slid,
                slide,
                ..one(1.1, 1.9, note)
            },
        ];
        let turns = Turns {
            force: vec![(0.0, force)],
            place: vec![(0.0, place)],
            ..Turns::default()
        };
        let (mut player, _) = Cellist::rehearsed_turned(&of.size, R, 7, &asks, 0, &turns);
        let share = astray(&held(&mut player, string, 1.5, 2.9).1, crate::hz(note));
        if share > 0.2 {
            wrong.push((share, string, up, loud, place, force, slid));
        }
    }
    println!("{}: {wrong:?}", of.size.name);
    assert!(
        wrong.len() <= 2 && wrong.iter().all(|w| w.0 < 0.5),
        "{}: {wrong:?}",
        of.size.name
    );
}

/// However hard or lightly a page asks a bow to lean, a held note lets go of the
/// hair once a period: at twice the weight it was every second one, an octave's
/// creak under the note.
fn a_bow_asked_to_lean_keeps_the_note(of: &Of) {
    let mut wrong = Vec::new();
    for string in 1..STRINGS {
        let note = of.size.midi(string) + 5.0;
        let ask = Ask {
            string: Some(string as u8),
            ..Ask::new(0.1, 2.0, note)
        };
        for force in [0.5, 1.4, 2.0, 2.2] {
            let turns = Turns {
                force: vec![(0.0, force)],
                ..Turns::default()
            };
            let (mut player, _) = Cellist::rehearsed_turned(&of.size, R, 1, &[ask], 0, &turns);
            let slid = held(&mut player, string, 0.5, 1.9).1;
            let goes = lettings_go(&slid, 0.5 * R / crate::hz(note));
            println!("{} {string} at {force}: {goes:.2}", of.size.name);
            if (goes - 1.0).abs() > 0.1 {
                wrong.push((string, force, goes));
            }
        }
    }
    assert!(wrong.is_empty(), "{}: {wrong:.2?}", of.size.name);
}

/// A chord's cellos move one body, and every note comes out as loud as from a cello of
/// its own: the first partial of each, where nothing else of the chord lies near, over
/// two seconds. (Two bows on one bridge passed for as loud together, and slipping once
/// a period, with one note 19 dB down.)
#[test]
fn every_note_of_a_chord_comes_out() {
    let mut wrong = Vec::new();
    for (size, chord) in [
        (Size::CELLO, [42.0f32, 52.0, 57.0, 66.0]),
        (Size::VIOLA, [52.0, 59.0, 68.0, 71.0]),
        (Size::LOW, [36.0, 43.0, 52.0, 55.0]),
    ] {
        let rate = 44_100.0 * size.over as f32;
        let lines: Vec<Vec<Ask>> = (chord.iter())
            .map(|p| vec![Ask::new(0.1, 3.0, *p)])
            .collect();
        let mut together = Section::planned(&size, rate, 1, &lines, &Turns::default());
        let mut alone: Vec<Section> = (lines.iter())
            .map(|l| Section::planned(&size, rate, 1, std::slice::from_ref(l), &Turns::default()))
            .collect();
        let (mut one, mut four) = (Vec::new(), Vec::new());
        for k in 0..(2.9 * rate) as usize / 2 {
            let mut sum = [0.0f32; 2];
            for s in &mut alone {
                for (sum, x) in sum.iter_mut().zip(s.run_pair()) {
                    *sum += x[0] + x[1];
                }
            }
            let own = together.run_pair().map(|x| x[0] + x[1]);
            if 2.0 * k as f32 > 0.8 * rate {
                one.extend(own);
                four.extend(sum);
            }
        }
        let bands: Vec<(f32, f32)> = (chord.iter())
            .map(|p| (0.97 * crate::hz(*p), 1.03 * crate::hz(*p)))
            .chain([(20.0, 12_000.0)])
            .collect();
        let [own, was] =
            [&one, &four].map(|x| crate::measure::band_power(x, rate, 16_384, 4096, &bands));
        let by: Vec<f32> = own
            .iter()
            .zip(&was)
            .map(|(a, b)| 10.0 * (a / b).log10())
            .collect();
        println!("{}: {by:.1?} dB (each note, all)", size.name);
        if by.iter().any(|d| d.abs() > 3.0) {
            wrong.push((size.name, by));
        }
    }
    assert!(wrong.is_empty(), "{wrong:.1?}");
}

/// Each way a note is sounded is what its name says, of a player who has read the line.
/// A tremolo turns the bow as often as an arm does, and sounds; a short stroke is over
/// long before its note; a plucked note is loudest at its start, dies away in tune with no
/// bow on any string, and stops with its note; a slide lands where it goes; and a long
/// note after any of them sings as if it stood alone, within 3 dB.
fn every_way_to_sound_a_note_is_what_it_is_called(of: &Of) {
    let pitch = of.size.midi(2) + 4.0;
    let at = |t: f32| (t * R) as usize;
    let level = |x: &[f32], from: f32, to: f32| rms(&x[at(from)..at(to)]);
    let play = |bowing: Bowing| -> (Vec<f32>, Vec<Bow>) {
        let (string, vibrato) = (Some(2), 0.0);
        let first = Ask {
            bowing,
            string,
            vibrato,
            ..Ask::new(0.2, 1.0, pitch)
        };
        let then = Ask {
            string,
            vibrato,
            ..Ask::new(1.5, 1.0, pitch)
        };
        let mut player = Cellist::of(&of.size, R, 1, &[first, then]);
        (0..at(2.6))
            .map(|_| {
                player.run();
                (player.cello().felt(2).2, player.bow())
            })
            .unzip()
    };
    let name = of.size.name;
    let long = play(Bowing::Long);
    for bowing in [
        Bowing::Tremolo,
        Bowing::Staccato,
        Bowing::Pizzicato,
        Bowing::Slide(3),
        Bowing::Ponticello,
        Bowing::Tasto,
    ] {
        let (pull, bow) = play(bowing);
        let after = level(&pull, 1.9, 2.4) / level(&long.0, 1.9, 2.4);
        assert!(
            after > 0.7 && after < 1.42,
            "{name}: a long bow after {bowing:?}: {after}"
        );
        let held = level(&pull, 0.6, 1.1) / level(&long.0, 0.6, 1.1);
        let off = |from: f32, to: f32, pitch: f32| {
            let hz = crate::hz(pitch);
            cents(self::pitch(&pull[at(from)..at(to)], hz), hz)
        };
        match bowing {
            Bowing::Tremolo => {
                // (Of a bow that moves: where it turns it stands, and its speed is
                // nothing, or as good as nothing either way.)
                let mut ways: Vec<bool> = (bow[at(0.25)..at(1.15)].iter())
                    .filter(|b| b.speed.abs() > 1e-3)
                    .map(|b| b.speed > 0.0)
                    .collect();
                ways.dedup();
                let turns = ways.len() - 1;
                let asked = 0.9 * Bowing::turns(crate::hz(pitch));
                assert!(
                    (turns as f32 - asked).abs() < 2.5,
                    "{name}: {turns} turns, {asked:.0} asked"
                );
                assert!(held > 0.15 && held < 3.0, "{name}: a tremolo {held}");
            }
            Bowing::Staccato => {
                let left = level(&pull, 0.8, 1.1) / level(&pull, 0.22, 0.3);
                assert!(left < 0.3, "{name}: a short stroke goes on: {left}");
            }
            Bowing::Pizzicato => {
                let [struck, later, stopped] =
                    [(0.2, 0.26), (0.5, 0.65), (1.35, 1.42)].map(|(a, b)| level(&pull, a, b));
                assert!(
                    later < 0.6 * struck && stopped < 0.12 * struck,
                    "{name}: plucked {struck}, {later}, {stopped}"
                );
                assert!(
                    bow[at(0.21)..at(1.2)].iter().all(|b| b.force < 1e-3),
                    "{name}: plucked under the bow"
                );
                assert!(
                    off(0.3, 0.6, pitch).abs() < 40.0,
                    "{name}: plucked {:.0} cents off",
                    off(0.3, 0.6, pitch)
                );
            }
            Bowing::Slide(by) => {
                let there = off(1.12, 1.19, pitch + f32::from(by));
                assert!(
                    there.abs() < 40.0,
                    "{name}: a slide lands {there:.0} cents off"
                );
            }
            _ => assert!(held > 0.2 && held < 3.0, "{name}: {bowing:?} {held}"),
        }
    }
}

/// A fiddler's finger lands under its note and slides up into it; a violinist's lands
/// on it.
#[test]
fn a_fiddler_scoops() {
    let early = |size: &Size| {
        let pitch = size.midi(2) + 4.0;
        let hz = crate::hz(pitch);
        let ask = Ask {
            string: Some(2),
            vibrato: 0.0,
            ..Ask::new(0.2, 0.8, pitch)
        };
        let mut player = Cellist::of(size, R, 1, &[ask]);
        let pull = take(R as usize, || {
            player.run();
            player.cello().felt(2).2
        });
        [0.21f32, 0.6].map(|t| {
            let at = (t * R) as usize;
            cents(self::pitch(&pull[at..at + (0.05 * R) as usize], hz), hz)
        })
    };
    let ([low, there], [plain, _]) = (early(&Size::FIDDLE), early(&Size::VIOLIN));
    assert!(
        low < plain - 15.0 && there.abs() < 25.0,
        "{low:.0} then {there:.0}, a violin {plain:.0}"
    );
}

/// Where the nodes are, as the bow finds them: on a cello's open A a bow left at
/// one place (34 tried, three hands) was found to let high partials take over at
/// 0.084, 0.105 and 0.139 of the string, half way between two nodes, and at 0.092
/// and 0.120 none: those are the nodes of the seventh and the sixth.
#[test]
fn the_nodes_are_where_a_bow_finds_them() {
    let nodes = Cello::of(&Size::CELLO, R, 1)
        .nodes(3, 220.0)
        .map(|n| n / Size::CELLO.length);
    println!("nodes at {nodes:.4?}");
    assert!(
        (nodes[5] - 0.092).abs() < 0.004 && (nodes[4] - 0.120).abs() < 0.004,
        "{nodes:?}"
    );
    for (k, found) in [(5, 0.084), (4, 0.105), (3, 0.139)] {
        let middle = 0.5 * (nodes[k] + nodes[k + 1]);
        assert!((middle - found).abs() < 0.006, "{middle} for {found}");
    }
}

/// A bow on the node nearest to its player's place lets no high partial grow and
/// no second slip, where one half way to the next node does: one note on every
/// string of every size, a steady stroke. Wrong is a partial from the fourth up
/// 8 dB over what an ideal bowed string has of it, or another count of slips than
/// one a period. (Found: 4 of 20 on the node, 11 between.)
#[test]
fn on_a_node_no_partial_grows_and_between_two_they_do() {
    let mut wrong = [0; 2];
    for size in [
        Size::VIOLIN,
        Size::VIOLA,
        Size::CELLO,
        Size::BASS,
        Size::LOW,
    ] {
        let (rate, how) = (44_100.0 * size.over as f32, size.player);
        for string in 0..4 {
            let hz = crate::hz(size.midi(string) + 4.0);
            let made = Cello::of(&size, rate, 1);
            let (sounding, z) = (made.sounding(string, hz), made.z(string));
            let nodes = made.nodes(string, hz).map(|n| n / (sounding * size.length));
            let on = node_by(&nodes, how.place, OUT * how.place);
            let middles: Vec<f32> = nodes.windows(2).map(|n| 0.5 * (n[0] + n[1])).collect();
            let between = node_by(&middles, how.place, 2.0 * how.place);
            for (wrong, near) in wrong.iter_mut().zip([on, between]) {
                let speed = how.pace(z, sounding, -4.0, 2.0) * near;
                let bow = Bow {
                    force: how.weight * z * speed / near,
                    place: near * sounding * size.length,
                    angle: size.on(string as f32),
                    flat: how.tilted(0.63, sounding),
                    ..Bow::UP
                };
                let (mut cello, mut hand) = (made.clone(), Hand::OFF);
                hand.stops[string][0] = Stop {
                    at: made.stop(string, hz),
                    firm: 1.0,
                };
                let (mut pull, mut slid) = (Vec::new(), Vec::new());
                for k in 0..(2.2 * rate) as usize {
                    let gathers = (k as f32 / (0.08 * rate)).min(1.0);
                    cello.run(
                        &Bow {
                            speed: speed * gathers,
                            ..bow
                        },
                        &hand,
                    );
                    let (_, slip, at_bridge) = cello.felt(string);
                    pull.push(at_bridge);
                    slid.push(slip != 0.0);
                }
                let from = (1.6 * rate) as usize;
                let bands: Vec<(f32, f32)> = (1..15)
                    .map(|k| ((k as f32 - 0.4) * hz, (k as f32 + 0.4) * hz))
                    .collect();
                let power = crate::measure::band_power(&pull[from..], rate, 16_384, 4096, &bands);
                let over = (3..14).map(|k| {
                    10.0 * (power[k] / power[0]).log10() + 20.0 * (k as f32 + 1.0).log10()
                });
                let grown = over.fold(f32::MIN, f32::max) > 8.0;
                *wrong += usize::from(
                    grown || !(0.8..1.3).contains(&lettings_go(&slid[from..], rate / hz)),
                );
            }
        }
    }
    println!(
        "wrong of 20: {} on a node, {} between two",
        wrong[0], wrong[1]
    );
    assert!(wrong[0] <= 6 && wrong[1] >= 9, "{wrong:?}");
}

/// A box answers one semitone about as loudly as the next: over the two octaves
/// from its lowest string, three boxes of each size, 3 dB apart on average at
/// most. (With its lowest modes twice as sharp, as they were, 3.3 to 5.4: one
/// semitone in four stood 5 dB and more from its neighbour, and a listener heard
/// it boom.)
#[test]
fn a_box_is_even_from_one_semitone_to_the_next() {
    for size in [
        Size::VIOLIN,
        Size::VIOLA,
        Size::CELLO,
        Size::BASS,
        Size::LOW,
    ] {
        let rate = 44_100.0 * size.over as f32;
        let steps = |sharper: f64| -> f64 {
            let mut wood = size.body;
            wood.signature.iter_mut().for_each(|mode| mode.1 *= sharper);
            let mut all = Vec::new();
            for seed in [1, 5, 9] {
                let body = Body::of(&wood, rate, size.strings.map(|s| s.z), seed);
                let loud = |up: u32| {
                    let note = size.midi(0) + up as f32;
                    let string = (0..4)
                        .rev()
                        .find(|s| size.midi(*s) <= note + 0.1)
                        .unwrap_or(0);
                    10.0 * body.loud(rate, &[(string, crate::hz(note), 1.0)]).log10()
                };
                all.extend((0..24).map(|up| (loud(up + 1) - loud(up)).abs()));
            }
            all.iter().sum::<f64>() / all.len() as f64
        };
        let (now, sharp) = (steps(1.0), steps(2.0));
        println!(
            "{}: {now:.2} dB from one semitone to the next, {sharp:.2} with sharper modes",
            size.name
        );
        assert!(
            now < 3.0 && sharp > 3.2,
            "{}: {now:.2}, {sharp:.2}",
            size.name
        );
    }
}

/// A phrase of a song as its page asks for it (depressive black metal, 3): an
/// open D, then a D and a C slurred to it, softly and far over the
/// fingerboard. A listener heard a thin C two octaves over the last of them:
/// its odd partials were gone, its fourth 28 dB over its first. Both notes let
/// go once a period, and the first partial leads the fourth, on every hand.
#[test]
fn a_soft_phrase_over_the_fingerboard_does_not_whistle() {
    let soft = |at: f64, pitch: f32| Ask {
        loud: -4.6,
        vibrato: 0.46,
        tone: 0.93,
        ..Ask::new(at, 1.5, pitch)
    };
    let asks = [
        Ask {
            loud: 0.3,
            vibrato: 0.8,
            tone: 1.2,
            ..Ask::new(0.1, 3.0, 50.0)
        },
        soft(3.1, 62.0),
        Ask {
            slur: true,
            slide: 0.4,
            ..soft(4.6, 60.0)
        },
        Ask {
            len: 2.25,
            ..soft(6.1, 57.0)
        },
    ];
    let turns = Turns {
        force: vec![(0.0, 1.8), (3.05, 1.2), (3.1, 1.0)],
        place: vec![(0.0, 0.0), (3.05, 0.0), (3.1, -0.6)],
        vibrato: vec![(0.0, 2.0), (3.05, 1.25), (3.1, 0.0), (5.35, 0.8)],
        ..Turns::default()
    };
    let mut wrong = Vec::new();
    for seed in [1, 2, 4, 456_182_813] {
        let (mut player, _) = Cellist::rehearsed_turned(&Size::CELLO, R, seed, &asks, 0, &turns);
        let (pull, slid) = held(&mut player, 3, 0.0, 6.1);
        for (from, to, note) in [(3.5f32, 4.1f32, 62.0f32), (4.8, 6.0, 60.0)] {
            let at = |t: f32| (t * R / 2.0) as usize;
            let hz = crate::hz(note);
            let near = |k: f32| (hz * k * 0.96, hz * k * 1.04);
            let power = crate::measure::band_power(
                &pull[at(from)..at(to)],
                R / 2.0,
                8192,
                2048,
                &[near(1.0), near(4.0)],
            );
            let (share, leads) = (
                astray(&slid[at(from)..at(to)], hz),
                10.0 * (power[0] / power[1]).log10(),
            );
            println!("seed {seed}, {note}: astray {share:.2}, the first leads by {leads:.1} dB");
            if share > 0.2 || leads < 3.0 {
                wrong.push((seed, note, share, leads));
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:?}");
}

/// A player who leans on the bow brightens the note, and one who draws it
/// lightly keeps it: at half a plain weight, at a plain one and at a third
/// more the string lets go once a period; what it pulls the bridge with over
/// its eighth partial is greater under the hard bow than under the light, and
/// no less than a tenth under the plain one's: a string brightens under
/// weight until its own losses, not the hair, round its corner. (The plain
/// is not asked to lie between: an arm that brings a light note round draws
/// nearer the bridge, which brightens it as well.) (A stroke that
/// starts lightly falls into letting go twice, an octave's whistle that
/// measures brighter than a firm one: so a stroke starts with weight whatever
/// is asked of the rest of it.)
fn a_harder_bow_is_brighter_and_a_light_one_keeps_the_note(of: &Of) {
    // (Over twelve hands. Of 24, two at a time, this held on the cello for 69 pairs in
    // a hundred: which two were asked decided it.)
    const HANDS: usize = 12;
    let (mut over, mut strays, mut held) = ([0.0f32; 3], 0, 0.0f32);
    for (seed, string) in (1..=HANDS as u32).flat_map(|seed| (1..STRINGS).map(move |s| (seed, s))) {
        let pitch = of.size.midi(string) + 5.0;
        let hz = crate::hz(pitch);
        let before = strays;
        let bright = [0.5f32, 1.0, 1.35].map(|tone| {
            let ask = Ask {
                tone,
                string: Some(string as u8),
                ..Ask::new(0.1, 1.2, pitch)
            };
            let mut player = Cellist::of(&of.size, R, seed, &[ask]);
            let felt = take2((1.25 * R) as usize, || {
                player.run();
                let (_, slip, pull) = player.cello().felt(string);
                (pull, if slip == 0.0 { 0.0 } else { 1.0 })
            });
            let (pull, slid) = (last(&felt.0, 0.5), last(&felt.1, 0.5));
            let slid: Vec<bool> = slid.iter().map(|s| *s != 0.0).collect();
            let goes = lettings_go(&slid, R / self::pitch(pull, hz));
            strays += usize::from((goes - 1.0).abs() > 0.12);
            let bands = [(8.5 * hz, 40.0 * hz), (0.5 * hz, 40.0 * hz)];
            let power = crate::measure::band_power(pull, R, 16_384, 4096, &bands);
            (power[0] / power[1]).sqrt()
        });
        // (A note that lets go twice is an octave's whistle, and brighter.)
        if strays == before {
            held += 1.0;
            for (o, b) in over.iter_mut().zip(bright) {
                *o += b;
            }
        }
    }
    assert!(
        strays <= if of.settles { 3 } else { 6 } * HANDS / 2,
        "{strays} of {} notes do not hold",
        9 * HANDS
    );
    let grows = over[2] > 1.05 * over[0] && over[2] > 0.9 * over[1];
    println!("{}: {held} notes, {over:.2?}", of.size.name);
    assert!(held >= HANDS as f32 && grows, "{held} notes: {over:?}");
}

/// A string is as stiff as what is left of it is short: its partial near 2 kHz
/// lies as far over its place as a stiff string's does (n f sqrt(1 + B n^2),
/// B as one over the length squared), open and stopped up to two octaves,
/// within a quarter and a cent.
fn a_stopped_string_is_as_stiff_as_its_length_makes_it(of: &Of) {
    let cello = of.cello(1);
    for (string, made) in of.size.strings.iter().enumerate() {
        for up in [0.0f32, 7.0, 12.0, 19.0, 24.0] {
            let hz = of.size.hz(string) * 2f32.powf(up / 12.0);
            let k = (2000.0 / hz).round().clamp(3.0, 24.0);
            let b = made.stiff * 2f32.powf(up / 6.0);
            let want = 1200.0 * ((1.0 + b * k * k) / (1.0 + b)).sqrt().log2();
            let got = 1200.0 * cello.stretched(string, hz, k).log2();
            assert!(
                (got - want).abs() < 0.25 * want + 1.0,
                "string {string} +{up}, partial {k}: {got} cents over for {want}"
            );
        }
    }
}

/// Of a player's separate notes, every third semitone up every string, plain
/// and loud, six in seven or more let go of the hair once a period, and sing
/// their note and not its octave. (Not all: a stiff string has two motions
/// that last, and the bench has 90 to 96 in a hundred fall into the right one.)
fn a_players_notes_are_well_bowed(of: &Of) {
    let (mut clean, mut all) = (0, 0);
    let mut bad = Vec::new();
    for string in 0..STRINGS {
        let ups = (0..=of.size.player.up.min(18)).step_by(3);
        let asks: Vec<Ask> = ups
            .flat_map(|up| [0.0f32, 4.0].map(|loud| (up, loud)))
            .enumerate()
            .map(|(i, (up, loud))| Ask {
                loud,
                string: Some(string as u8),
                ..Ask::new(
                    0.1 + 1.0 * i as f64,
                    0.8,
                    of.size.midi(string) + f32::from(up),
                )
            })
            .collect();
        let mut player = Cellist::of(&of.size, R, 1, &asks);
        let mut slid = vec![Vec::new(); asks.len()];
        for i in 0..(player.ends() * f64::from(R)) as usize {
            player.run();
            let t = i as f64 / f64::from(R) - 0.1;
            if (0.45..0.76).contains(&t.rem_euclid(1.0)) && t > 0.0 {
                slid[t as usize].push(player.cello().felt(string).1 != 0.0);
            }
        }
        for (a, s) in asks.iter().zip(&slid) {
            let goes = lettings_go(s, R / crate::hz(a.pitch));
            all += 1;
            if (goes - 1.0).abs() < 0.12 {
                clean += 1;
            } else {
                bad.push((a.pitch, a.loud, goes));
            }
        }
    }
    let share = if of.settles { 6.0 / 7.0 } else { 0.75 };
    assert!(
        f64::from(clean) >= share * f64::from(all),
        "{clean} of {all}; {bad:?}"
    );
}

/// A mute is weight on the bridge: the heavier, the less comes through above
/// the bridge's resonance (a heavy one a third or less of the level that
/// came through without), while what is far under it goes on as it was.
fn a_mute_takes_the_top_off(of: &Of) {
    let hz = of.size.hz(2);
    let bridge = of.size.body.bridge as f32;
    let heard = |on: f32| {
        let mut cello = of.cello(1);
        cello.mute(on);
        let (_, _, heard) = stroke(&mut cello, 2, hz, of.plain(2, 0.0), 1.0);
        let bands = [(20.0, 0.25 * bridge), (1.5 * bridge, 6.0 * bridge)];
        let power = crate::measure::band_power(last(&heard, 0.6), R, 8192, 2048, &bands);
        [power[0].sqrt(), power[1].sqrt()]
    };
    let (open, half, heavy) = (heard(0.0), heard(0.5), heard(1.0));
    assert!(heavy[1] < 0.36 * open[1], "{open:?} {heavy:?}");
    assert!(
        heavy[1] < half[1] && half[1] < open[1],
        "{open:?} {half:?} {heavy:?}"
    );
    let low = heavy[0] / open[0];
    assert!(low > 0.7 && low < 1.4, "under the bridge's resonance {low}");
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
                a_string_set_singing_goes_on_as_it_was_set,
                a_mute_takes_the_top_off,
                a_stopped_string_is_as_stiff_as_its_length_makes_it,
                a_players_notes_are_well_bowed,
                a_phrase_longer_than_a_bow_sings_to_its_end,
                held_as_songs_ask_a_string_stays_itself,
                a_bow_asked_to_lean_keeps_the_note,
                every_way_to_sound_a_note_is_what_it_is_called,
                a_harder_bow_is_brighter_and_a_light_one_keeps_the_note,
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

/// The old names still mean the cello. (Its bridge and its strings' top are
/// not held here: they were guesses, and have moved to where recordings of a
/// real cello have them.) That `Cello::new` and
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
    let strung = [
        (65.406, 1.44),
        (97.999, 1.0),
        (146.832, 0.67),
        (220.0, 0.56),
    ];
    for (s, (hz, z)) in strung.into_iter().enumerate() {
        assert_eq!((Cello::open(s), cello.z(s)), (hz, z));
        assert_eq!(cello.midi(s), 36.0 + 7.0 * s as f32);
        assert_eq!(cello.strings[s].twist, 3.3);
    }
    assert_eq!((cello.length, cello.apart, cello.hair), (0.69, 0.25, 0.65));
    assert_eq!(cello.body.signature[3], (192.0, 11.0, 2.4, 2.43));
    assert_eq!((cello.body.from, cello.body.apart), (360.0, 17.0));
    let p = cello.player;
    assert_eq!(
        (p.plain, p.place, p.weight, p.bite, p.rise),
        (3.2, 0.105, 0.85, 1.4, 0.7)
    );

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
    assert_eq!(
        player::fingering(&asks),
        player::fingering_of(&Size::CELLO, &asks)
    );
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
        assert!(
            p.fingers
                .windows(2)
                .all(|f| (f[0].0, f[0].1) < (f[1].0, f[1].1))
        );
        assert!(1 <= p.low && p.low < p.high && p.high < p.top && p.top <= p.up);
        assert!(p.hair < size.hair && 2.0 * p.ends < p.hair);
    }
    for pair in Size::ALL.windows(2) {
        let (small, big) = (&pair[0], &pair[1]);
        let names = (small.name, big.name);
        assert!(small.length < big.length, "{names:?}");
        assert!(small.bow < big.bow, "{names:?}");
        assert!(
            small.body.signature[0].0 > big.body.signature[0].0,
            "{names:?}"
        );
        assert!(small.body.apart > big.body.apart, "{names:?}");
        assert!(small.body.large > big.body.large, "{names:?}");
        for s in 0..STRINGS {
            assert!(small.hz(s) > big.hz(s), "{names:?} string {s}");
            assert!(small.z(s) < big.z(s), "{names:?} string {s}");
        }
    }
}

/// `size`'s first player under `turns`, at eight notes far apart or going up
/// twenty half steps: how loud (dB), how much of it lies more than three
/// octaves over the third string (dB), and in each half octave from 60 Hz.
fn scaled(size: &Size, far: bool, turns: &Turns) -> (f32, f32, Vec<f32>) {
    let open = |s: usize, up: f32| size.midi(s) + up;
    let notes = match far {
        true => vec![
            open(0, 2.0),
            open(1, 0.0),
            open(1, 5.0),
            open(2, 2.0),
            open(2, 7.0),
            open(3, 0.0),
            open(3, 5.0),
            open(3, 12.0),
        ],
        false => (0..20).map(|k| open(1, k as f32)).collect(),
    };
    let asks: Vec<Ask> = (notes.iter().enumerate())
        .map(|(k, n)| Ask::new(0.1 + 0.4 * k as f64, 0.38, *n))
        .collect();
    let mut player = Cellist::planned(size, R, 1, &asks, size.ear, turns);
    let heard = take(((0.1 + 0.4 * asks.len() as f32) * R) as usize, || {
        player.run()[0]
    });
    let top = 8.0 * crate::hz(size.midi(2));
    let half = |k: i32| 60.0 * 2f32.powf(0.5 * k as f32);
    let bands: Vec<(f32, f32)> = ([(top, 12_000.0), (40.0, 12_000.0)].into_iter())
        .chain((0..14).map(|k| (half(k), half(k + 1))))
        .collect();
    let mut shares = crate::measure::band_power(&heard, R, 8192, 2048, &bands);
    let all = shares[1];
    shares
        .iter_mut()
        .for_each(|p| *p = 10.0 * (*p / all).max(1e-9).log10());
    (20.0 * rms(&heard).log10(), shares[0], shares.split_off(2))
}

/// Strings grow old while a note is held, from new to dead, and its pitch is
/// kept, on every size; over a scale dead strings are darker than new ones, and
/// a smaller box and a larger are other instruments than the size's own and
/// than each other: 3 dB apart in the half octaves that are heard.
#[test]
fn old_strings_are_darker_and_other_boxes_other_instruments() {
    let mut wrong = Vec::new();
    for size in &Size::ALL {
        let note = size.midi(2) + 5.0;
        let hz = crate::hz(note);
        let asks = [Ask {
            string: Some(2),
            ..Ask::new(0.1, 3.0, note)
        }];
        let grows = Turns {
            age: vec![(0.0, -1.0), (1.0, -1.0), (2.2, 1.0)],
            ..Turns::default()
        };
        let mut player = Cellist::planned(size, R, 1, &asks, size.ear, &grows);
        let pull = take((3.1 * R) as usize, || {
            player.run();
            player.cello().felt(2).2
        });
        let off = [0.5f32, 2.3].map(|from| {
            cents(
                pitch(&pull[(from * R) as usize..((from + 0.7) * R) as usize], hz),
                hz,
            )
        });
        let ages = [-1.0, 0.0, 1.0].map(|age| {
            scaled(
                size,
                false,
                &Turns {
                    age: vec![(0.0, age)],
                    ..Turns::default()
                },
            )
            .1
        });
        let [small, own, large] = [-0.5, 0.0, 0.5].map(|by| {
            scaled(
                size,
                false,
                &Turns {
                    body: [by, 0.0, 0.0],
                    ..Turns::default()
                },
            )
            .2
        });
        let apart = |a: &[f32], b: &[f32]| {
            let heard: Vec<f32> = (a.iter().zip(b))
                .filter(|(x, y)| x.max(**y) > -45.0)
                .map(|(x, y)| x - y)
                .collect();
            rms(&heard)
        };
        let boxes = [
            apart(&small, &own),
            apart(&own, &large),
            apart(&small, &large),
        ];
        let said = format!(
            "{}: new to dead {off:.1?} cents, top {ages:.1?} dB; boxes {boxes:.1?} dB apart",
            size.name
        );
        println!("{said}");
        if off.iter().any(|c| c.abs() > 12.0)
            || ages[0] < ages[2] + 1.0
            || boxes.iter().any(|d| *d < 3.0)
        {
            wrong.push(said);
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// Another body under the same hands is as loud as the size's own, within 2 dB
/// over a scale and 3 over a few notes far apart, on every size: a larger box or a smaller, a
/// bridge harder or softer, wood that rings or is dry.
#[test]
fn another_body_is_as_loud() {
    let mut wrong = Vec::new();
    for size in &Size::ALL {
        for (far, most) in [(false, 2.0), (true, 3.0)] {
            let level = |body: [f32; 3]| {
                scaled(
                    size,
                    far,
                    &Turns {
                        body,
                        ..Turns::default()
                    },
                )
                .0
            };
            let own = level([0.0; 3]);
            let bodies = [
                [-0.5, 0.0, 0.0],
                [-0.2, 0.0, 0.0],
                [0.2, 0.0, 0.0],
                [0.5, 0.0, 0.0],
                [0.0, -1.0, 0.0],
                [0.0, 1.0, 0.0],
                [0.0, 0.0, -1.3],
                [0.0, 0.0, 1.3],
            ];
            let off = bodies.map(|b| level(b) - own);
            let said = format!("{}, far apart {far}: {off:.1?} dB", size.name);
            println!("{said}");
            if off.iter().any(|d| d.abs() > most) {
                wrong.push(said);
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// What another body is made louder by is reckoned from its modes: that is what is
/// heard of it when it is played, note by note, within 1 dB on every size; and it
/// is not nothing.
#[test]
fn a_body_is_reckoned_as_loud_as_it_is_played() {
    let (mut wrong, mut most) = (Vec::new(), 0.0f64);
    for size in &Size::ALL {
        let z = size.strings.map(|s| s.z);
        let body = |by| crate::cello::Body::of(&size.built(by).body, R, z, 1);
        let notes: Vec<(usize, f32, f64)> = (0..24)
            .map(|k| {
                (
                    k % STRINGS,
                    crate::hz(size.midi(k % STRINGS) + (k / STRINGS * 2) as f32),
                    0.2 + 0.1 * (k % 5) as f64,
                )
            })
            .collect();
        // (A quarter of a second each, once its modes have gathered.)
        let played = |body: &crate::cello::Body| -> f64 {
            let one = |&(s, hz, held): &(usize, f32, f64)| {
                let (mut body, mut phase, mut power) = (body.clone(), 0.0f32, 0.0);
                for k in 0..(0.4 * R) as usize {
                    phase = (phase + hz / R).fract();
                    let (_, heard) = body.run(std::array::from_fn(|k| {
                        if k == s { 1.0 - 2.0 * phase } else { 0.0 }
                    }));
                    if k as f32 > 0.15 * R {
                        power += heard.iter().map(|x| f64::from(*x).powi(2)).sum::<f64>();
                    }
                }
                power * held
            };
            notes.iter().map(one).sum()
        };
        let own = body([0.0; 3]);
        for by in [
            [-0.5, 0.0, 0.0],
            [0.5, 0.0, 0.0],
            [0.0, -1.0, 0.0],
            [0.0, 1.0, 0.0],
            [0.0, 0.0, -1.3],
            [0.0, 0.0, 1.3],
        ] {
            let other = body(by);
            let db = |own: f64, other: f64| 10.0 * (own / other).log10();
            let (reckoned, heard) = (
                db(own.loud(R, &notes), other.loud(R, &notes)),
                db(played(&own), played(&other)),
            );
            println!(
                "{} {by:?}: {reckoned:.2} dB reckoned, {heard:.2} played",
                size.name
            );
            most = most.max(heard.abs());
            if (reckoned - heard).abs() > 1.0 {
                wrong.push(format!(
                    "{} {by:?}: {reckoned:.2} against {heard:.2}",
                    size.name
                ));
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
    assert!(most > 1.5, "{most}");
}

/// A finger slides into a note it is slurred to, late in the note before, and
/// the string sings all the way: half way it is between the two (within a
/// semitone and a half: it is on its way), no more than 9 dB under the note it
/// left, and it arrives on time and in tune. Under a new bow it does not slide:
/// that is the piece without it, sample for sample.
#[test]
fn a_finger_slides_into_a_slurred_note() {
    for size in &Size::ALL {
        let (from, to) = (size.midi(2) + 7.0, size.midi(2) + 2.0);
        let line = |slur: bool, slide: f32| {
            let string = Some(2);
            let asks = [
                Ask {
                    string,
                    ..Ask::new(0.1, 1.0, from)
                },
                Ask {
                    string,
                    slur,
                    slide,
                    ..Ask::new(1.1, 0.9, to)
                },
            ];
            let mut player = Cellist::of(size, R, 1, &asks);
            take((2.0 * R) as usize, || {
                player.run();
                player.cello().felt(2).2
            })
        };
        let at =
            |x: &[f32], t: f32, long: f32| x[(t * R) as usize..((t + long) * R) as usize].to_vec();
        let (hz, low) = (crate::hz(from), crate::hz(to));
        // (Half way along the string.)
        let half = 2.0 / (1.0 / hz + 1.0 / low);
        let (slid, plain) = (line(true, 0.5), line(true, 0.0));
        let said = |what: &str, x: &[f32], hz: f32, within: f32| {
            let off = cents(pitch(x, hz), hz);
            assert!(
                off.abs() < within,
                "{}: {what} {off:.0} cents off",
                size.name
            );
        };
        said("before it", &at(&slid, 0.35, 0.22), hz, 40.0);
        said("half way", &at(&slid, 0.81, 0.08), half, 150.0);
        said("arrived", &at(&slid, 1.5, 0.4), low, 40.0);
        said("without it, then", &at(&plain, 0.81, 0.08), hz, 60.0);
        let (sings, sang) = (rms(&at(&slid, 0.75, 0.2)), rms(&at(&slid, 0.35, 0.2)));
        assert!(
            sings > 0.35 * sang,
            "{}: {sings} on the way, {sang} before",
            size.name
        );
        assert_eq!(line(false, 0.5), line(false, 0.0), "{}", size.name);
    }
}

/// A piece begun again (a seek to its start, the same song played twice) is
/// the piece: a player put back as it was made plays what it played at first,
/// sample for sample, with everything a player turns moving all through it,
/// from wherever it was stopped.
#[test]
fn a_player_put_back_plays_the_piece_as_at_first() {
    let line = |a: f32, b: f32| vec![(0.0, a), (0.2, b), (0.5, a), (0.8, b)];
    let turns = Turns {
        force: line(0.6, 1.8),
        place: line(-0.5, 0.5),
        vibrato: line(0.0, 3.0),
        mute: line(0.0, 1.0),
        rock: line(0.6, 1.5),
        unsteady: line(0.0, 3.0),
        attack: line(-1.0, 1.0),
        age: line(-1.0, 1.0),
        body: [0.3, -0.5, 0.5],
    };
    // (Stopped notes, the first too: an open string has no finger to rock.)
    let asks = [(0.02, 52.0), (0.3, 54.0), (0.6, 59.0)].map(|(at, pitch)| Ask {
        vibrato: 1.0,
        ..Ask::new(at, 0.29, pitch)
    });
    let of = &Size::CELLO;
    let (made, _) = Cellist::rehearsed_turned(of, R, 1, &asks, 0, &turns);
    let frames = (0.8 * R) as usize;
    let first = {
        let mut player = made.clone();
        take(frames, || player.run()[0])
    };
    for stopped in [0.1, 0.45, 0.9] {
        let mut player = made.clone();
        for _ in 0..(stopped * R) as usize {
            player.run();
        }
        player.restore(&made);
        let again = take(frames, || player.run()[0]);
        let parts = first.iter().zip(&again).position(|(a, b)| a != b);
        assert_eq!(
            parts, None,
            "stopped at {stopped} s, it differs from sample"
        );
    }
}
