//! What hands keep to: the chord named is the chord heard, and it is gone to
//! by the nearest good way. Counted in songs of every style, as the page has
//! them and as they are held; and of a chord button, which has to fail.

use super::super::books::shelf;
use super::super::ground::Chord;
use super::super::hands::{Asked, Hand, Manner, muddy, pair, staying, voiced};
use super::super::music::{Event, Music, Pull, What};
use super::super::play::{Song, held};
use super::super::{as_written, page_as, song, style};
use super::count::{Count, Tone, mean, share};
use crate::pattern::time::Q;
use std::collections::{BTreeMap, BTreeSet};

/// (A hundred: how far the hands of twelve songs of a style step is a matter of
/// which twelve. Void's went from 1.97 to 2.52 half steps, and are at 2.30.)
const SONGS: std::ops::Range<u64> = 98100..98200;

fn tones(m: &Music) -> Vec<Tone> {
    let lines = lines(m);
    let note = |e: &Event| match (&e.what, &e.part) {
        (What::Note { pitch, .. }, Some(who)) => Some(Tone {
            who: who.to_string(),
            at: e.at.to_f64(),
            end: e.at.plus(e.len).unwrap().to_f64(),
            pitch: pitch.round() as i32,
            chord: e.pull == Pull::Chord,
            scene: lines.partition_point(|l| *l <= e.at),
        }),
        _ => None,
    };
    m.events.iter().filter_map(note).collect()
}

/// A page's song as it is written, and its music once it is in their hands.
fn both(page: &str) -> (Song, Music) {
    let s = as_written("page", page, shelf).unwrap_or_else(|f| panic!("{f}"));
    let mut m = s.music.clone();
    held(&mut m, &s).unwrap();
    (s, m)
}

/// Who holds chords in a song, and is not told to move them as a block.
fn with_hands(s: &Song) -> Vec<String> {
    let all = tones(&s.music);
    (s.players.iter())
        .filter(|p| p.hands != Manner::Block)
        .map(|p| p.name.to_string())
        .filter(|p| all.iter().any(|t| t.who == *p && t.chord))
        .collect()
}

/// The page's chords and the held ones: the same strikes, each note of one
/// there for as long as it is written, under the same name, whatever octave
/// it is in; what there is more of are notes of that chord once again, up to
/// four of them; and nobody else is touched. (Of hands that hold two, two of them.)
fn same_chords(s: &Song, m: &Music) -> Result<(), String> {
    type Struck = BTreeMap<(String, Q, String), Vec<(Q, i32)>>;
    let hands = with_hands(s);
    let in_two = |who: &str| {
        let mut all = s.players.iter();
        all.any(|p| &*p.name == who && p.hands == Manner::Two)
    };
    let read = |m: &Music| -> (Struck, Vec<Event>) {
        let (mut chords, mut rest) = (Struck::new(), Vec::new());
        for e in &m.events {
            let who = e.part.as_deref().unwrap_or("");
            match e.what {
                What::Note { pitch, .. }
                    if e.pull == Pull::Chord && hands.iter().any(|h| h == who) =>
                {
                    let at = (who.to_owned(), e.at, e.by.to_string());
                    let class = (pitch as i32).rem_euclid(12);
                    chords.entry(at).or_default().push((e.len, class));
                }
                _ => rest.push(e.clone()),
            }
        }
        (chords, rest)
    };
    let (page, mut heard) = (read(&s.music), read(m));
    for (at, notes) in &page.0 {
        let is = heard.0.remove(at).unwrap_or_default();
        let set = |n: &[(Q, i32)]| n.iter().copied().collect::<BTreeSet<_>>();
        if in_two(&at.0) {
            if is.len() != 2 || !set(&is).is_subset(&set(notes)) {
                return Err(format!("{at:?}: two of {notes:?} is {is:?}"));
            }
            continue;
        }
        if set(&is) != set(notes) {
            return Err(format!("{at:?}: {notes:?} is {is:?}"));
        }
        if ![notes.len(), notes.len().max(4)].contains(&is.len()) {
            return Err(format!("{at:?}: {} notes for {notes:?}", is.len()));
        }
    }
    if let Some(more) = heard.0.keys().next() {
        return Err(format!("{more:?}: a chord nobody wrote"));
    }
    (page.1 == heard.1)
        .then_some(())
        .ok_or_else(|| "somebody else's notes were moved".into())
}

/// How far a voice of a style's hands goes from chord to chord, at the most:
/// 2.5 half steps on the whole. Counted over a thousand songs of each that comes
/// near it, a hundred at a time, void is at 2.31 (and a hundred of it .05 from
/// there, one time with another) and night at 2.25: that is far enough under.
/// Three are not, and have what they are at and three times that much more, to
/// the next tenth: weight (2.37, .06) and hammer (2.34, .07), whose pads hold
/// three notes wide and stand on the root where no bass is (in four parts the
/// same chords go 1.4), and melodeath (2.37, .10), whose keys have three notes
/// under one hand and few chords in a song to count.
fn farthest(name: &str) -> f64 {
    match name {
        "weight" | "hammer" => 2.6,
        "melodeath" => 2.7,
        _ => 2.5,
    }
}

/// What is wrong with how a style's hands move, if anything is.
fn slid(name: &str, c: &Count) -> Option<String> {
    let wrong = c.changes > 0
        && (share(c.one_way, c.changes) > 0.25
            || mean(&c.led) > farthest(name)
            || share(c.mud, c.strikes) > 0.02);
    wrong.then(|| c.to_string())
}

/// Whether they cover the tune, with its own note or one close over it, more
/// than the chords as they are written do.
fn covers(old: &Count, new: &Count) -> bool {
    let over = |c: &Count| (c.doubled + c.masked) / c.sung.max(1e-9);
    new.sung > 8.0 && over(new) > over(old) + 0.1
}

/// Whether they go under the bass, or stand on another note than the root
/// where there is none.
fn falls(c: &Count) -> bool {
    (c.based > 8.0 && c.under > 0.02 * c.based)
        || (c.bare > 8 && share(c.rooted, c.bare) < 0.9)
        || c.first_rooted < c.first
        || share(c.turned, c.strikes) > 0.02
}

fn hold_well(genre: &str, name: &str, songs: impl Iterator<Item = u64>) {
    let (mut old, mut new) = (Count::default(), Count::default());
    for n in songs {
        let page = page_as(genre, name, n).unwrap();
        let (s, m) = both(&page);
        same_chords(&s, &m).unwrap_or_else(|e| panic!("{genre} {name} {n}: {e}"));
        let bar = s.meter.to_f64();
        let (page, heard) = (tones(&s.music), tones(&m));
        let hands = with_hands(&s);
        for who in hands.clone() {
            old.add(&Count::of(&page, &page, &hands, &who, bar));
            new.add(&Count::of(&heard, &page, &hands, &who, bar));
        }
    }
    println!("{name}\n  was {old}\n  is  {new}");
    assert_eq!(slid(name, &new), None, "{name} was {old}");
    assert!(
        !covers(&old, &new),
        "{name} covers its tune: was {old}, is {new}"
    );
    assert!(!falls(&new), "{name} loses its feet: was {old}, is {new}");
    // (And the count sees a chord button where there was one, by how far it goes
    // alone.)
    assert!(
        old.changes < 10 || slid(name, &old).is_some() && mean(&old.led) > farthest(name) + 1.0,
        "{name}: a block of chords passes: {old}"
    );
}

macro_rules! hold_well {
    ($($name:ident: ($genre:literal, $style:literal),)*) => {$(
        #[test]
        fn $name() {
            hold_well($genre, $style, SONGS);
        }
    )*};
}

hold_well! {
    metal_holds_its_chords: ("breakcore", "metal"),
    gaze_holds_its_chords: ("breakcore", "gaze"),
    war_holds_its_chords: ("breakcore", "war"),
    witch_holds_its_chords: ("breakcore", "witch"),
    dark_holds_its_chords: ("breakcore", "dark"),
    melodic_holds_its_chords: ("breakcore", "melodic"),
    mashcore_holds_its_chords: ("breakcore", "mashcore"),
    lolicore_holds_its_chords: ("breakcore", "lolicore"),
    neurofunk_holds_its_chords: ("breakcore", "neurofunk"),
    raggacore_holds_its_chords: ("breakcore", "raggacore"),
    depressive_holds_its_chords: ("black metal", "depressive"),
    atmospheric_holds_its_chords: ("black metal", "atmospheric"),
    raw_holds_its_chords: ("black metal", "raw"),
    void_holds_its_chords: ("thall", "void"),
    doom_holds_its_chords: ("thall", "doom"),
    deathcore_holds_its_chords: ("thall", "deathcore"),
    melodeath_holds_its_chords: ("thall", "melodeath"),
    procession_holds_its_chords: ("dungeon synth", "procession"),
    crypt_holds_its_chords: ("dungeon synth", "crypt"),
    fugue_holds_its_chords: ("baroque", "fugue"),
    concerto_holds_its_chords: ("baroque", "concerto"),
    brostep_holds_its_chords: ("dubstep", "brostep"),
    riddim_holds_its_chords: ("dubstep", "riddim"),
    tearout_holds_its_chords: ("dubstep", "tearout"),
    deep_holds_its_chords: ("dubstep", "deep"),
    colorbass_holds_its_chords: ("dubstep", "colorbass"),
    atlanta_holds_its_chords: ("trap", "atlanta"),
    ukdrill_holds_its_chords: ("trap", "ukdrill"),
    phonk_holds_its_chords: ("trap", "phonk"),
    pluggnb_holds_its_chords: ("trap", "pluggnb"),
    rage_holds_its_chords: ("trap", "rage"),
    drag_holds_its_chords: ("witch house", "drag"),
    chapel_holds_its_chords: ("witch house", "chapel"),
    static_holds_its_chords: ("witch house", "static"),
    hex_holds_its_chords: ("witch house", "hex"),
}

#[test]
fn living_songs_hold_their_chords() {
    let mut kinds: BTreeMap<String, Vec<u64>> = BTreeMap::new();
    // (As many of each of its eight kinds as of any style.)
    for n in 98100..98900 {
        let kind = style("living", n).unwrap();
        kinds.entry(kind).or_default().push(n);
    }
    std::thread::scope(|s| {
        for (kind, songs) in kinds {
            s.spawn(move || hold_well("living", &kind, songs.into_iter()));
        }
    });
}

/// A chord on degree `d` of the natural minor of c, with a seventh or not.
fn minor(d: usize, seven: bool) -> Chord {
    let scale = [0, 2, 3, 5, 7, 8, 10];
    let up = |k: usize| scale[(d - 1 + k) % 7];
    let tones = [0, 2, 4, 6].iter().take(if seven { 4 } else { 3 });
    Chord {
        at: Q::ZERO,
        tones: tones.fold(0, |t, k| t | 1 << up(*k)),
        root: up(0),
    }
}

fn asked(chord: Chord) -> Asked {
    Asked {
        chord,
        notes: 3,
        tune: Vec::new(),
        bottom: vec![(30, 1.0)],
        bare: false,
    }
}

const HANDS: [Manner; 3] = [Manner::Close, Manner::Wide, Manner::Four];

fn hand(manner: Manner) -> Hand {
    Hand {
        manner,
        reach: (36, 84),
        middle: 60.0,
        down: 10.0,
        key: 0,
    }
}

#[test]
fn every_chord_there_is_is_held_whole_and_in_reach() {
    for manner in HANDS {
        for middle in [48.0, 55.0, 60.0, 67.0] {
            let h = Hand {
                middle,
                ..hand(manner)
            };
            let way: Vec<Chord> = (1..=7)
                .flat_map(|d| [minor(d, false), minor(d, true)])
                .collect();
            let all: Vec<Asked> = way.iter().map(|c| asked(*c)).collect();
            let held = voiced(&all, &h, None);
            assert_eq!(held.len(), way.len());
            for (c, v) in way.iter().zip(held) {
                let has = v.iter().fold(0u16, |t, p| t | 1 << p.rem_euclid(12));
                assert_eq!(has, c.tones, "{manner:?} at {middle}: {v:?}");
                let clean = v.windows(2).all(|w| w[0] < w[1] && !muddy(w[0], w[1]));
                assert!(clean, "{manner:?} at {middle}: {v:?}");
                assert!(v[0] >= 36 && v[v.len() - 1] <= 84);
            }
        }
    }
}

#[test]
fn hands_keep_what_is_common_and_a_seventh_falls() {
    for manner in HANDS {
        // i VI: two notes of three are the same, and stay where they are.
        let v = voiced(
            &[asked(minor(1, false)), asked(minor(6, false))],
            &hand(manner),
            None,
        );
        let stay = v[0].iter().filter(|p| v[1].contains(p)).count();
        assert!(stay >= 2, "{manner:?}: {v:?}");
        // iv7 VII: its seventh, e flat, is their d or is still there.
        let v = voiced(
            &[asked(minor(4, true)), asked(minor(7, false))],
            &hand(manner),
            None,
        );
        for p in v[0].iter().filter(|p| p.rem_euclid(12) == 3) {
            let falls = v[1].iter().any(|q| (0..=2).contains(&(p - q)));
            assert!(falls, "{manner:?}: {v:?}");
        }
    }
}

#[test]
fn home_is_come_to_on_its_root() {
    for manner in HANDS {
        let way = [1, 6, 4, 5, 1].map(|d| asked(minor(d, false)));
        let v = voiced(&way, &hand(manner), None);
        assert_eq!(v[4][0].rem_euclid(12), 0, "{manner:?}: {v:?}");
    }
}

#[test]
fn hands_keep_under_the_tune() {
    let way = [1, 6, 4, 5].map(|d| Asked {
        tune: vec![(63, 0.5), (65, 0.5)],
        ..asked(minor(d, false))
    });
    let alone = [1, 6, 4, 5].map(|d| asked(minor(d, false)));
    let h = hand(Manner::Close);
    let above = |v: Vec<Vec<i32>>| v.iter().flatten().filter(|p| **p >= 63).count();
    let (with, without) = (
        above(voiced(&way, &h, None)),
        above(voiced(&alone, &h, None)),
    );
    assert!(
        with < without && with <= 1,
        "{with} over the tune, {without}"
    );
}

const PAGE: &str = "(song t (bpm 120) (key c minor)
(players (lead cello) (keys epiano HANDS) (bass double-bass))
(section 4 full (over WAY) (keys WAY) (bass (roots (low (low WAY)))) (lead (loop (tune (5 2) (3 2)))))
(section 4 close (over WAY) (keys WAY) (lead (loop (tune (5 2) (3 2))))))";

fn page(hands: &str, way: &str) -> String {
    PAGE.replace("HANDS", hands).replace("WAY", way)
}

#[test]
fn a_hand_on_the_tune_covers_it() {
    let tone = |who: &str, pitch, chord| Tone {
        who: who.into(),
        at: 0.0,
        end: 16.0,
        pitch,
        chord,
        scene: 0,
    };
    let song = |hand: [i32; 3]| {
        let mut all = vec![tone("lead", 67, false)];
        all.extend(hand.map(|p| tone("keys", p, true)));
        Count::of(&all, &all, &["keys".to_owned()], "keys", 1.0)
    };
    let under = song([55, 60, 63]);
    assert!(!covers(&under, &song([51, 55, 60])));
    assert!(covers(&under, &song([60, 63, 67])));
    assert!(covers(&under, &song([60, 63, 72])));
}

/// Two of a chord: its third and what is over that, where somebody has the root;
/// and where nobody has, the root and the third.
#[test]
fn two_of_a_chord_are_the_two_that_tell_it() {
    let is = |c: Chord, bare: bool, all: &[i32]| {
        let tones = all.iter().fold(0u16, |t, p| t | 1 << p);
        assert_eq!(pair(c, bare).tones, tones, "{c:?} {bare}");
    };
    is(minor(1, false), false, &[3, 7]);
    is(minor(1, true), false, &[3, 10]);
    is(minor(2, false), false, &[5, 8]);
    is(minor(1, true), true, &[0, 3]);
    let open = Chord {
        tones: 1 | 1 << 7,
        ..minor(1, false)
    };
    is(open, false, &[0, 7]);
    // In a song: with a bass, and then without.
    let page =
        "(song t (bpm 120) (key c minor) (players (keys cello (hands two)) (under double-bass))
  (section 2 full (keys (chords (1 1) (4 1 seven))) (under (low (low (tune (1 4) (4 4))))))
  (section 2 open (keys (chords (1 1) (4 1 seven)))))";
    let mut keys = tones(&song("t", page, shelf).unwrap().music);
    keys.retain(|t| t.who == "keys");
    keys.sort_by(|a, b| a.at.total_cmp(&b.at).then(a.pitch.cmp(&b.pitch)));
    let heard: Vec<BTreeSet<i32>> = (keys.chunk_by(|a, b| a.at == b.at))
        .map(|c| c.iter().map(|t| t.pitch.rem_euclid(12)).collect())
        .collect();
    assert_eq!(keys.len(), 8, "{keys:?}");
    let want = [[3, 7], [3, 8], [0, 3], [5, 8]].map(BTreeSet::from);
    assert_eq!(heard, want, "{keys:?}");
}

#[test]
fn a_page_can_ask_for_the_block() {
    let way = "(chords (1 1) (6 1) (7 1) (1 1))";
    let struck = |page: &str| tones(&song("t", page, shelf).unwrap().music);
    let is = |all: &[Tone]| format!("{all:?}");
    let block = struck(&page("(hands block)", way));
    let written = tones(&as_written("t", &page("", way), shelf).unwrap().music);
    assert_eq!(is(&block), is(&written));
    assert_ne!(is(&struck(&page("", way))), is(&written));
    // (`free` says so of the chords themselves.)
    let own = |all: Vec<Tone>| -> Vec<(i32, f64)> {
        let keys = all.into_iter().filter(|t| t.who == "keys");
        keys.map(|t| (t.pitch, t.at)).collect()
    };
    let free = PAGE.replace("(keys WAY)", "(keys (free WAY))");
    let free = free.replace("HANDS", "").replace("WAY", way);
    assert_eq!(own(struck(&free)), own(written));
    let why = song("t", &page("(hands wild)", way), shelf).unwrap_err();
    assert!(why.to_string().contains("hands"), "{why}");
}

#[test]
fn who_sounds_last_can_be_asked() {
    let s = song("t", &page("", "(chords (1 2) (5 2))"), shelf).unwrap();
    let named = |k: usize| match s.music.events[k].what {
        What::Note { pitch, .. } => pitch as i32,
        _ => -1,
    };
    let last = |line: i64, on| -> Vec<i32> {
        let all = staying(&s.music, "keys", Q::bars(line), on);
        all.into_iter().map(named).collect()
    };
    let is = last(4, None);
    assert!(
        is.len() == 3 && is.windows(2).all(|w| w[0] < w[1]),
        "{is:?}"
    );
    let classes: BTreeSet<i32> = is.iter().map(|p| p.rem_euclid(12)).collect();
    assert_eq!(
        classes,
        BTreeSet::from([2, 7, 10]),
        "the chord on the fifth"
    );
    // Over i only its g stays; over VI, which has none of it, the highest.
    let stay = last(4, Some(minor(1, false)));
    assert!(
        !stay.is_empty() && stay.iter().all(|p| p % 12 == 7),
        "{stay:?}"
    );
    assert_eq!(last(4, Some(minor(6, false))), is[2..]);
    assert!(last(0, None).is_empty());
}

fn kept(page: &str) {
    let (s, m) = both(page);
    same_chords(&s, &m).unwrap_or_else(|e| panic!("{e}"));
}

#[test]
fn who_is_named_first_is_nothing_to_the_hands() {
    let page = |players: &str| {
        format!(
            "(song t (bpm 120) (key c major) (players {players})
               (section 2 full (aa (chords (1 2))) (bb (chords (1 2 open)))))"
        )
    };
    let (a, b) = ("(aa epiano (hands wide))", "(bb epiano (hands wide))");
    let is = |page: String| -> BTreeSet<(String, i32)> {
        let all = tones(&song("t", &page, shelf).unwrap().music);
        all.into_iter().map(|t| (t.who, t.pitch)).collect()
    };
    assert_eq!(is(page(&format!("{a} {b}"))), is(page(&format!("{b} {a}"))));
}

#[test]
fn two_chords_at_once_are_two_chords() {
    kept(
        "(song t (bpm 120) (key c major) (players (keys epiano (hands wide)))
           (section 2 full (keys (par (chords (1 1 open)) (chords (1 2))))))",
    );
    kept(
        "(song t (bpm 120) (key c major) (players (keys epiano) (held pad) (organ pipes))
           (section 4 full (keys (par (chords (1 2) (4 2)) (chords (5 1) (2 3))))
             (held (canon 1 0 (chords (1 1) (6 1) (4 1) (5 1))))
             (organ (par (chords (1 4)) (transpose 12 (chords (1 4)))))))",
    );
}

#[test]
fn a_note_that_lasts_longer_is_the_same_note() {
    let page = "(song t (bpm 120) (key c major) (players (keys epiano (hands wide)))
        (section 2 full (keys (chords (1 1)))))";
    for class in [0, 4, 7] {
        let mut s = as_written("t", page, shelf).unwrap();
        for e in &mut s.music.events {
            if matches!(e.what, What::Note { pitch, .. } if pitch as i32 % 12 == class) {
                e.len = Q::bars(2);
            }
        }
        let mut m = s.music.clone();
        held(&mut m, &s).unwrap();
        same_chords(&s, &m).unwrap_or_else(|e| panic!("{e}"));
        let long: BTreeSet<i32> = (tones(&m).iter())
            .filter(|t| t.end > 1.5)
            .map(|t| t.pitch.rem_euclid(12))
            .collect();
        assert_eq!(long, BTreeSet::from([class]));
    }
}

/// The longest song there is, a chord a sixteenth.
#[test]
fn a_long_song_is_held_in_no_time() {
    let page = "(song t (bpm 120) (key c major) (players (keys epiano) (lead cello))
        (section 1000 full (keys (loop (chords (1 1/16) (2 1/16)))) (lead (loop (tune (5 1/4))))))";
    let s = as_written("t", page, shelf).unwrap();
    let mut m = s.music.clone();
    let clock = std::time::Instant::now();
    held(&mut m, &s).unwrap();
    let took = clock.elapsed().as_secs_f64();
    println!("{} notes in {took:.2} s", m.events.len());
    same_chords(&s, &m).unwrap_or_else(|e| panic!("{e}"));
    assert!(took < 1.0, "{took:.2} s");
}

/// Every instrument with hands holds its chords where it can play them: asked
/// of it as the song is given to it, and nothing of it moved there again.
#[test]
fn hands_reach_what_the_instrument_does() {
    use super::super::play::{self, REACHED, seated};
    let mut asked = 0;
    for word in play::instruments() {
        for where_ in ["way", "(low way)", "(low (low way))", "(high way)"] {
            let page = format!(
                "(phrase way (chords (1 1) (6 1 seven) (4 1) (5 1 major)))
                 (song t (bpm 120) (key d minor) (players (v {word})) (section 4 full (v {where_})))"
            );
            // (What is no player of notes says so when it is asked to play.)
            let Ok(s) = song("t", &page, shelf) else {
                continue;
            };
            if s.players[0].hands == Manner::Block {
                continue;
            }
            REACHED.lock().unwrap().clear();
            let Ok((_, said)) = play::score(&s) else {
                continue;
            };
            assert!(said.is_empty(), "{word} {where_}: {said:?}");
            for (_, reach, low, line) in REACHED.lock().unwrap().iter() {
                // (Under an octave and a half there is no way to hold every
                // chord: a tam-tam has them as they are written.)
                if reach.1 - reach.0 < 19.0 {
                    continue;
                }
                asked += 1;
                let free = vec![false; line.len()];
                let (at, _) = seated(line, &free, &[Q::ZERO], *reach, *low);
                let is: Vec<f32> = line.iter().map(|n| n.2).collect();
                assert_eq!(at, is, "{word} {where_}: {reach:?}");
            }
        }
    }
    assert!(asked > 100, "{asked}");
}

#[test]
fn a_chord_there_is_no_way_to_hold_is_left_as_it_is() {
    let small = Hand {
        reach: (60, 65),
        ..hand(Manner::Close)
    };
    let v = voiced(
        &[asked(minor(1, false)), asked(minor(4, true))],
        &small,
        None,
    );
    assert_eq!(v, [Vec::<i32>::new(), Vec::new()]);
}

/// C major held for a beat over F: the c stays, and is a c, however the hands
/// have it. (Kept with the seams: there `(held-over 1 keys)` between the two
/// sections does what is done by hand here.)
#[test]
fn a_c_held_over_f_is_a_c() {
    for how in ["close", "wide", "four", "block"] {
        let page = format!(
            "(song t (bpm 120) (key c major) (players (keys epiano (hands {how})))
               (section 1 full (keys (chords (1 1))))
               (section 1 quiet (over (chords (4 1)))))"
        );
        let mut m = song("t", &page, shelf).unwrap().music;
        let line = Q::BAR;
        let over = m.events.iter().find_map(|e| match e.what {
            What::Stands(c) if e.at == line => Some(c),
            _ => None,
        });
        assert!(over.is_some());
        for k in staying(&m, "keys", line, over) {
            let e = &mut m.events[k];
            e.len = line.plus(Q::ratio::<1, 4>()).unwrap().minus(e.at).unwrap();
        }
        let after: Vec<i32> = (tones(&m).iter())
            .filter(|t| t.end > 1.0)
            .map(|t| t.pitch.rem_euclid(12))
            .collect();
        assert!(
            !after.is_empty() && after.iter().all(|c| *c == 0),
            "{how}: {after:?}"
        );
    }
}

/// Whoever holds chords beside a bass is over him, whatever he plays; and his
/// fourth part is the first to go.
#[test]
fn hands_keep_over_the_bass() {
    for manner in HANDS {
        for bass in [36, 43, 48, 52, 55] {
            let under = |low: Vec<(i32, f32)>| {
                let way = [1, 6, 4, 5, 1].map(|d| Asked {
                    bottom: low.clone(),
                    ..asked(minor(d, false))
                });
                let v = voiced(&way, &hand(manner), None);
                v.iter().filter(|v| v[0] < bass).count()
            };
            assert_eq!(under(vec![(bass, 1.0)]), 0, "{manner:?} over {bass}");
            // (Not told of him, they go there: this is what it was.)
            if manner == Manner::Four && bass == 55 {
                assert!(under(vec![(30, 1.0)]) > 0);
            }
        }
    }
}

/// With nobody at the bottom a chord stands on its root; so it does at the
/// very beginning, whoever plays.
#[test]
fn a_chord_without_a_bass_stands_on_its_root() {
    let roots = [0, 8, 5, 7, 0];
    for manner in HANDS {
        let held = |low: Vec<(i32, f32)>| {
            let way = [1, 6, 4, 5, 1].map(|d| Asked {
                bottom: low.clone(),
                bare: low.is_empty(),
                ..asked(minor(d, false))
            });
            let v = voiced(&way, &hand(manner), None);
            v.iter().map(|v| v[0].rem_euclid(12)).collect::<Vec<_>>()
        };
        assert_eq!(held(Vec::new()), roots, "{manner:?}");
        let over = held(vec![(30, 1.0)]);
        assert_eq!(over[0], 0, "{manner:?}: it begins");
        // (Over a bass they are free of it: that is what the rule is for.)
        assert_ne!(over, roots, "{manner:?}");
    }
}

/// Monks on low fifths under a cello are the bass, and he is not theirs: they
/// stand on their roots; and an organ over both keeps over the cello.
#[test]
fn a_hand_under_everybody_is_the_bass() {
    let page = "(use \"rewriting\") (phrase way (chords (1 1) (6 1) (4 1) (5 1)))
        (song t (bpm 90) (key d minor)
          (players (organ pipes) (bass cello) (monks tuba))
          (section 8 full (over way) (organ (loop way)) (bass (loop (low (low (roots way)))))
            (monks (loop (fifths (low (low (low way))))))))";
    let (s, m) = both(page);
    same_chords(&s, &m).unwrap_or_else(|e| panic!("{e}"));
    let (page, heard, hands) = (tones(&s.music), tones(&m), with_hands(&s));
    let c = |who: &str| Count::of(&heard, &page, &hands, who, 1.0);
    let (monks, organ) = (c("monks"), c("organ"));
    assert!(monks.bare == 8 && monks.rooted == 8, "{monks}");
    assert!(organ.based > 7.0 && organ.under == 0.0, "{organ}");
}

/// The two songs these were heard in.
#[test]
fn the_harpsichord_is_over_the_cello_and_the_organ_begins_on_its_root() {
    for (genre, n) in [("baroque", 20), ("dungeon synth", 31)] {
        let (s, m) = both(&super::super::page(genre, n).unwrap());
        let (page, heard) = (tones(&s.music), tones(&m));
        let hands = with_hands(&s);
        for who in hands.clone() {
            let c = Count::of(&heard, &page, &hands, &who, s.meter.to_f64());
            println!("{genre} {n} {who}: {c}");
            assert!(c.under <= 0.02 * c.based, "{genre} {n} {who}: {c}");
            assert_eq!(c.first_rooted, c.first, "{genre} {n} {who}: {c}");
        }
    }
}

/// Whoever holds no chords plays the scene in the middle of a song an octave
/// lower: nobody holds a chord otherwise in a scene before it.
#[test]
fn an_edit_moves_no_chord_before_it() {
    let (mut wrong, mut asked) = (Vec::new(), 0);
    for genre in super::super::GENRES {
        for n in 0..40 {
            let page = super::super::page(genre, n).unwrap();
            let s = as_written("page", &page, shelf).unwrap_or_else(|f| panic!("{f}"));
            let (hands, lines) = (with_hands(&s), lines(&s.music));
            let (from, to) = match &lines[..] {
                l if l.len() < 3 => continue,
                l => (l[l.len() / 2], l.get(l.len() / 2 + 1).copied()),
            };
            let mut edit = s.music.clone();
            for e in &mut edit.events {
                let there = e.at >= from && to.is_none_or(|t| e.at < t);
                let holds = e
                    .part
                    .as_deref()
                    .is_some_and(|w| hands.iter().any(|h| h == w));
                if let What::Note { pitch, .. } = &mut e.what
                    && there
                    && !holds
                    && *pitch >= 24.0
                {
                    *pitch -= 12.0;
                }
            }
            if edit == s.music {
                continue;
            }
            asked += 1;
            let before = |m: &Music| -> Vec<(Q, String, i32)> {
                let mut m = m.clone();
                held(&mut m, &s).unwrap();
                let own = |e: &Event| match (&e.what, &e.part) {
                    (What::Note { pitch, .. }, Some(w)) => {
                        Some((e.at, w.to_string(), *pitch as i32))
                    }
                    _ => None,
                };
                (m.events.iter().filter(|e| e.at < from))
                    .filter_map(own)
                    .collect()
            };
            if before(&s.music) != before(&edit) {
                wrong.push(format!("{genre} {n}"));
            }
        }
    }
    assert!(asked > 300, "{asked}");
    assert!(wrong.is_empty(), "{} of {asked}: {wrong:?}", wrong.len());
}

/// Where the sections of a song begin.
fn lines(m: &Music) -> Vec<Q> {
    let begins = |e: &&Event| matches!(e.what, What::Section { .. });
    m.events.iter().filter(begins).map(|e| e.at).collect()
}

/// Somebody who holds chords in one scene and has the bottom in another is
/// the bass there, whatever he does elsewhere; and one who is low in one scene
/// is not the bass of all of them.
#[test]
fn who_is_the_bass_is_asked_scene_by_scene() {
    let page = |second: &str| {
        format!(
            "(phrase way (chords (1 1) (6 1) (4 1) (5 1)))
             (song t (bpm 90) (key d minor) (players (organ pipes) (lead cello))
               (section 4 full (over way) (organ way) (lead (tune (8 8) (7 8))))
               (section 12 full (over way) (organ (loop way)) (lead {second})))"
        )
    };
    let first = |second: &str| -> Vec<(f64, i32)> {
        let all = tones(&song("t", &page(second), shelf).unwrap().music);
        let own = all.iter().filter(|t| t.who == "organ" && t.at < 4.0);
        own.map(|t| (t.at, t.pitch)).collect()
    };
    // (A cello that goes down to the roots later on.)
    let deep = "(loop (roots (low (low way))))";
    assert_eq!(first("(loop (tune (8 8) (7 8)))"), first(deep));
    let s = song("t", &page(deep), shelf).unwrap();
    let all = tones(&s.music);
    for t in all.iter().filter(|t| t.who == "organ" && t.at >= 4.0) {
        let bass = |b: &&Tone| b.who == "lead" && b.at <= t.at && b.end > t.at;
        let under = all.iter().find(bass).unwrap();
        assert!(t.pitch > under.pitch, "{t:?} is under {under:?}");
    }
}
