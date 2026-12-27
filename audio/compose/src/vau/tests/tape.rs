//! What a deck is told to play, whatever was done to the tape on the way.

use super::*;
use crate::pattern::score::{Edit, Out, Part, Score, Tape};

/// One bar's band: a kit on tape at the song's own speed.
fn page(before: &str, bars: i64, body: &str) -> String {
    format!(
        "(phrase b (grid (kick \"X-------X-------\") (snare \"----X-------X---\") (hats \"x-x-x-x-x-x-x-x-\")))
{before}
(song t (bpm 120) (key d minor) (players (drums tight-kit (tape 120 0.2)) (sub 808-bass))
(section {bars} full {body}))"
    )
}

pub fn decks(s: &Score) -> Vec<&Tape> {
    (s.parts().iter())
        .filter_map(|p| match &p.1 {
            Part::Tape { tape, .. } => Some(&**tape),
            _ => None,
        })
        .collect()
}

/// Every play of a deck that sounds: when, how long, the slice it starts
/// on, and what is done to it.
pub fn plays(t: &Tape) -> Vec<(Q, Q, usize, Vec<Edit>)> {
    let mut out = Vec::new();
    for c in &t.phrases {
        let mut i = 0;
        while i < c.ground.len() {
            let own = c.plays.iter().find(|p| p.step as usize == i);
            let steps = own.map_or(1, |p| p.steps);
            let edits = own.map_or(Vec::new(), |p| p.edits.clone());
            if !edits.contains(&Edit::Rest) {
                out.push((
                    c.at.plus(c.step.times(i as i64).unwrap()).unwrap(),
                    c.step.times(i64::from(steps)).unwrap(),
                    c.ground[i],
                    edits,
                ));
            }
            i += steps as usize;
        }
    }
    out
}

fn deck(bars: i64, body: &str) -> Vec<(Q, Q, usize, Vec<Edit>)> {
    let (s, _) = score("t", &page("", bars, body), books).unwrap();
    decks(&s).first().map(|t| plays(t)).unwrap_or_default()
}

const BAR: &str = "abcdefghijklmnop";

#[test]
fn a_bar_of_tape_is_entered_in_its_middle() {
    let all = deck(1, &format!("(drums (skip 1/2 (chop b \"{BAR}|{BAR}\")))"));
    let first: Vec<_> = all.iter().take(8).map(|p| (p.0, p.2)).collect();
    let want: Vec<_> = (0..8).map(|i| (Q::sixteenths(i as i64), 8 + i)).collect();
    assert_eq!(first, want);
}

#[test]
fn a_tape_backwards_is_heard_backwards() {
    let all = deck(1, &format!("(drums (backwards (chop b \"{BAR}\")))"));
    let want: Vec<_> = (0..16)
        .map(|i| {
            let (at, len) = (Q::sixteenths(i as i64), Q::sixteenths(1));
            (at, len, 15 - i, vec![Edit::Reverse])
        })
        .collect();
    assert_eq!(all, want);
}

// ---- The algebra -------------------------------------------------------

use crate::vau::eval::Value;
use crate::vau::music::{Event, Music};
use crate::vau::tape::{Read, heads};
use synth::instruments::node::Drum;

/// A reel whose offbeats are late, four bars of it.
const REEL: &str = "(reel 140 0.3 (grid (kick \"X--x----X-x-----\") (snare \"----X--x-x--X--x\") (hats \"xxxxxxxxxxxxxxxx\")))";

fn music(text: &str) -> Music {
    match value(text) {
        Ok(Value::Music(m)) => (*m).clone(),
        Ok(other) => panic!("{text} is {}", other.kind()),
        Err(e) => panic!("{text}: {e}"),
    }
}

/// What a deck's heads do, a line each.
fn on_deck(m: &Music) -> Vec<String> {
    (heads(&m.events).unwrap().iter())
        .map(|(at, len, r)| told_of(*at, *len, r))
        .collect()
}

/// Every read as it stands.
fn reads(m: &Music) -> Vec<String> {
    (m.events.iter())
        .filter_map(|e| match &e.what {
            What::Read(r) => Some(told_of(e.at, e.len, r)),
            _ => None,
        })
        .collect()
}

fn told_of(at: Q, len: Q, r: &Read) -> String {
    let said = r.said();
    let own = said.strip_prefix(&*r.reel.name).unwrap();
    let speed = r.reel.reel.map_or(0, |x| x.0);
    format!(
        "{}/{} for {}/{}: reel {speed}{own}",
        at.num(),
        at.den(),
        len.num(),
        len.den()
    )
}

fn joined(a: &Music, b: &Music) -> Music {
    let mut all = a.clone();
    all.then(b).unwrap();
    all
}

/// Whole numbers without end from a seed.
struct Dice(u64);

impl Dice {
    fn below(&mut self, n: u64) -> u64 {
        self.0 = seed::mix(self.0, 0x7A9E);
        self.0 % n
    }

    fn word(&mut self) -> String {
        let mut w = String::new();
        while w.len() < 16 {
            let slice = b'a' + self.below(16) as u8;
            match self.below(9) {
                0 => w.push(slice.to_ascii_uppercase() as char),
                1 => w.push('-'),
                2 => w.push('!'),
                3 if w.len() <= 12 => w.push_str("#___"),
                4 if w.len() <= 12 => w.push_str(">___"),
                5 if w.len() <= 14 => w.push_str(&format!("{}_", slice as char)),
                _ => w.push(slice as char),
            }
        }
        w
    }

    /// Some cut of the reel, one to so many edits deep.
    fn cut(&mut self, deep: u64) -> String {
        if deep == 0 {
            return match self.below(3) {
                0 => REEL.to_owned(),
                _ => format!("(chop {REEL} \"{}|{}\")", self.word(), self.word()),
            };
        }
        let m = self.cut(deep - 1);
        let n = 1 + self.below(5);
        match self.below(9) {
            0 => format!("(backwards {m})"),
            1 => format!("(stretch {}/{} {m})", 1 + self.below(4), 1 + self.below(4)),
            2 => format!("(transpose {} {m})", self.below(15) as i64 - 7),
            3 => format!("(take {n}/6 {m})"),
            4 => format!("(skip {n}/24 {m})"),
            5 => format!("(within 1/2 (stutter {n} {m}))"),
            6 => format!("(on 1/4 5/16 (again 1/{}) (take 1 {m}))", 32 + n),
            7 => format!("(within 1/2 (gate {n} 1/2 {m}))"),
            _ => format!("(seq (take 1/3 {m}) (take 1/4 {}))", self.cut(0)),
        }
    }
}

fn cuts() -> impl Iterator<Item = (String, Music, Dice)> {
    (0..240).map(|k| {
        let mut dice = Dice(k);
        let text = dice.cut(k % 5);
        let m = music(&text);
        (text, m, dice)
    })
}

#[test]
fn what_is_taken_and_what_is_skipped_are_the_whole() {
    for (text, m, mut dice) in cuts() {
        let at = m.len.0.times(dice.below(97) as i64).unwrap();
        let at = at.over(Q::bars(97)).unwrap();
        let (a, b) = (m.slice(Q::ZERO, at), m.slice(at, m.len.0));
        let both = joined(&a.unwrap(), &b.unwrap());
        assert_eq!(on_deck(&both), on_deck(&m), "{text} at {at:?}");
    }
}

#[test]
fn turned_round_twice_it_is_itself() {
    for (text, m, _) in cuts() {
        let twice = m.backwards().unwrap().backwards().unwrap();
        assert_eq!(reads(&twice), reads(&m), "{text}");
    }
}

#[test]
fn a_sequence_backwards_is_its_parts_backwards_last_first() {
    for (text, a, mut dice) in cuts() {
        let b = music(&dice.cut(2));
        let one = joined(&a, &b).backwards().unwrap();
        let two = joined(&b.backwards().unwrap(), &a.backwards().unwrap());
        assert_eq!(reads(&one), reads(&two), "{text}");
    }
}

#[test]
fn a_cut_of_a_cut_is_one_cut() {
    for (text, m, mut dice) in cuts() {
        let mut at = |n: u64| {
            let q = m.len.0.times(dice.below(n) as i64).unwrap();
            q.over(Q::bars(60)).unwrap()
        };
        // (From a to b of it, and from c to d of that.)
        let (a, more, c, d) = (at(20), at(40), at(10), at(10));
        let b = a.plus(more).unwrap();
        let c = c.min(more);
        let d = c.plus(d).unwrap().min(more);
        let twice = m.slice(a, b).unwrap().slice(c, d).unwrap();
        let once = m.slice(a.plus(c).unwrap(), a.plus(d).unwrap()).unwrap();
        assert_eq!(reads(&twice), reads(&once), "{text}");
    }
    // And in letters: a bar cut by another is the bar their letters make.
    let mut dice = Dice(7);
    for _ in 0..40 {
        let mut bar = || -> Vec<usize> { (0..16).map(|_| dice.below(16) as usize).collect() };
        let (a, b) = (bar(), bar());
        let word =
            |v: &[usize]| -> String { v.iter().map(|i| (b'a' + *i as u8) as char).collect() };
        let both: Vec<usize> = b.iter().map(|i| a[*i]).collect();
        let twice = music(&format!(
            "(chop (chop {REEL} \"{}\") \"{}\")",
            word(&a),
            word(&b)
        ));
        let once = music(&format!("(chop {REEL} \"{}\")", word(&both)));
        assert_eq!(on_deck(&twice), on_deck(&once));
    }
}

#[test]
fn slowed_and_sped_up_again_it_is_itself() {
    for (text, m, mut dice) in cuts() {
        let by = Q::bars(1 + dice.below(7) as i64)
            .over(Q::bars(1 + dice.below(5) as i64))
            .unwrap();
        let there = m.stretch(by).unwrap();
        assert_eq!(there.len.0, m.len.0.scale(by).unwrap());
        let back = there.stretch(Q::BAR.over(by).unwrap()).unwrap();
        assert_eq!(reads(&back), reads(&m), "{text} by {by:?}");
    }
}

/// The smallest case a read of a place and a speed alone gets wrong.
#[test]
fn a_head_put_down_again_is_not_a_head_running_on() {
    // (Drums straight from the drummer: a reel is running a slice at a time.)
    let drums = "(grid (hats \"xxxx\"))";
    let two = music(&format!("(chop {drums} \"ab{}\")", "-".repeat(14)));
    let one = music(&format!("(chop {drums} \"a_{}\")", "-".repeat(14)));
    assert_eq!((on_deck(&two).len(), on_deck(&one).len()), (2, 1));
    // Cut on the same line, what was one head is one again.
    let half = Q::sixteenths(1);
    let cut = joined(
        &one.slice(Q::ZERO, half).unwrap(),
        &one.slice(half, one.len.0).unwrap(),
    );
    assert_eq!(on_deck(&cut), on_deck(&one));
}

#[test]
fn the_letters_are_the_words() {
    // (The reel's snare is on its fifth slice.)
    let rest = "-".repeat(12);
    let snare = format!("(skip 1/4 {REEL})");
    for (letters, words) in [
        (
            "e!__",
            format!(
                "(seq (take 1/16 {snare}) (within 3/16 (stutter 2 (chop {REEL} \"e___{rest}\"))))"
            ),
        ),
        (
            "#___",
            format!("(within 1/4 (roll 7 0.86 1.3 (take 1/16 {snare})))"),
        ),
        ("DCBA", format!("(backwards (take 1/4 {REEL}))")),
        (">___", format!("(brake (take 1/4 {REEL}))")),
        ("ab--", format!("(seq (take 1/8 {REEL}) (rest 1/2))")),
    ] {
        let a = music(&format!("(take 1/4 (chop {REEL} \"{letters}{rest}\"))"));
        let head = |m: &Music| -> Vec<_> {
            (heads(&m.events).unwrap().into_iter())
                .map(|(at, len, r)| {
                    let start = r.start(len).unwrap();
                    (at, len, r.cue, start, r.speed, r.cents, r.how, r.back)
                })
                .collect()
        };
        assert_eq!(head(&a), head(&music(&words)), "{letters}");
    }
}

// ---- On the deck -------------------------------------------------------

/// A full section of tape under the sub, and its deck.
fn edit(bars: i64, how: &str) -> Vec<(Q, Q, usize, Vec<Edit>)> {
    let before = format!("(phrase amen {REEL})");
    let (s, _) = score("t", &page(&before, bars, &format!("(drums {how})")), books).unwrap();
    crate::pattern::lower::lower(&s).unwrap_or_else(|e| panic!("{how}: {e}"));
    decks(&s).first().map(|t| plays(t)).unwrap_or_default()
}

#[test]
fn what_is_struck_again_inside_a_sixteenth_is_the_decks_own_strike() {
    let strike = |n| Edit::Strike {
        n,
        ratio: None,
        fall: 0.0,
    };
    for (size, n) in [("1/32", 2), ("1/64", 4), ("1/48", 3)] {
        let all = edit(1, &format!("(on 1/4 1/2 (again {size}) (take 1 amen))"));
        let edited: Vec<_> = all.iter().filter(|p| !p.3.is_empty()).collect();
        assert_eq!(edited.len(), 4, "{size}: {all:?}");
        assert!(
            edited.iter().all(|p| p.2 == 4 && p.3 == [strike(n)]),
            "{size}"
        );
    }
    // A roll is one play however uneven, and its strokes climb.
    let all = edit(1, "(on 1/4 1/2 (roll 7 0.86 1.3) (take 1 amen))");
    let roll = Edit::Strike {
        n: 7,
        ratio: Some(0.86),
        fall: 1.3,
    };
    assert!(
        all.iter()
            .any(|p| p.1 == Q::ratio::<1, 4>() && p.3 == [roll]),
        "{all:?}"
    );
    // Cut on the sixteenths, it is slices and no strike.
    let all = edit(1, "(on 1/4 3/4 (again 3/16) (take 1 amen))");
    let slices: Vec<usize> = all.iter().map(|p| p.2).collect();
    assert_eq!(slices, [0, 1, 2, 3, 4, 5, 6, 4, 5, 6, 4, 5, 12, 13, 14, 15]);
}

#[test]
fn a_tape_slowed_sinks_and_an_edit_of_any_kind_can_be_played() {
    let all = edit(2, "(stretch 2 (take 1 amen))");
    assert!(all.iter().all(|p| p.3 == [Edit::Pitch(-12.0)]), "{all:?}");
    for how in [
        "(stutter 5)",
        "threes",
        "staircase",
        "backwards",
        "(gate 4 1/3)",
        "brake",
        "(roll 5 3/4 -2)",
        "smear",
        "(crush 5 8)",
        "(transpose 7)",
        "(stretch 1)",
        "(vau ('m) here (backwards (brake (eval m here))))",
        "(vau ('m) here (smear (stretch 8 (take 1/16 (eval m here)))))",
        "(vau ('m) here (take 1/3 (brake (backwards (eval m here)))))",
        "(vau ('m) here (loop (take 5/96 (transpose 3 (skip 1/40 (eval m here))))))",
    ] {
        for (from, to) in [("1/4", "3/4"), ("5/32", "1"), ("1/3", "3/2"), ("0", "2")] {
            let all = edit(2, &format!("(on {from} {to} {how} amen)"));
            assert!(
                all.windows(2)
                    .all(|w| w[0].0.plus(w[0].1).unwrap() <= w[1].0),
                "{how}"
            );
            assert!(!all.is_empty(), "{how}");
        }
    }
    let other = "(reel 100 0.6 (grid (kick \"X-------\") (snare \"----X---\")))";
    assert!(!edit(4, &format!("(swap 1 2 {other} amen)")).is_empty());
}

/// Where the tape is cut the sub is out; where it runs again the sub lands.
#[test]
fn the_sub_dodges_what_is_done_to_the_tape() {
    let before = format!(
        "(phrase amen {REEL}) (phrase cuts (on 7/4 2 (again 1/32) (on 1/2 3/4 brake amen)))"
    );
    let body = "(drums cuts) (sub (dodge cuts (tune (d2 16))))";
    let s = song("t", &page(&before, 4, body), books).unwrap();
    let sub: Vec<(Q, Q)> = (s.music.events.iter())
        .filter(|e| e.part.as_deref() == Some("sub"))
        .map(|e| (e.at, e.len))
        .collect();
    assert_eq!(
        sub,
        [
            (Q::ZERO, Q::ratio::<1, 2>()),
            (Q::ratio::<3, 4>(), Q::BAR),
            (Q::bars(2), Q::bars(2)),
        ]
    );
}

/// Every edit of the word book is seen turning into what it does.
#[test]
fn the_page_shows_each_edit_rewriting_itself() {
    for (said, how) in [
        ("(on ", "(on 1 2 backwards amen)"),
        ("(again ", "(again 1/32 amen)"),
        ("(stutter ", "(stutter 8 amen)"),
        ("(threes ", "(threes amen)"),
        ("(staircase ", "(within 1 (staircase amen))"),
        ("(gate ", "(gate 16 1/2 amen)"),
        ("(swap ", "(swap 1 2 (reel 90 0.5 b) amen)"),
        ("(roll ", "(roll 7 0.86 1.3 amen)"),
        ("(dodge ", "(dodge amen amen)"),
    ] {
        let page = page(
            &format!("(phrase amen {REEL})"),
            4,
            &format!("(drums {how})"),
        );
        let (_, told) = told("page", &page, books, false).unwrap();
        let wrote = |t: &super::Told| {
            (t.wrote.as_ref()).is_some_and(|(a, b)| a.starts_with(said) && a != b)
        };
        assert!(told.iter().any(wrote), "{how}: {told:?}");
    }
}

/// A song whose drums are one figure of cuts: say one of its lines another
/// way, and the break is cut otherwise, the sub answers otherwise, and
/// nobody else plays a note differently.
#[test]
fn one_edit_changes_the_break_and_the_sub_that_answers_it() {
    let of = |text: &str| {
        let (s, said) = score("razor-psalm", text, books).unwrap_or_else(|e| panic!("{e}"));
        assert!(said.is_empty(), "{said:?}");
        crate::pattern::lower::lower(&s).unwrap();
        s
    };
    let a = of(include_str!("../../../songs/hand/razor-psalm.vau"));
    let b = of(include_str!("../../../songs/edits/razor-psalm.vau"));
    assert_eq!(a.parts().len(), b.parts().len());
    // (How far each section is turned down goes by how loud all of it is: that
    // is the desk's, and no player's.)
    let played = |p: &Part| {
        let mut p = p.clone();
        let out = match &mut p {
            Part::Voiced { out, .. } | Part::Tape { out, .. } => out,
            Part::Pads(p) => &mut p.out,
            Part::Wobble(w) => &mut w.out,
            Part::Guitars(g) => &mut g.out,
        };
        if let Out::Strip(strip) = out {
            strip.fader = Default::default();
        }
        p
    };
    for ((name, x), (_, y)) in a.parts().iter().zip(b.parts()) {
        let (x, y) = (played(x), played(y));
        let answers = name.starts_with("break") || *name == "sub";
        assert!(answers || x == y, "{name}");
        assert!(*name != "sub" || x != y);
    }
}

/// The page is told of a phrase once, not once for every piece an edit
/// makes of it: edits in edits do not multiply.
#[test]
fn edits_in_edits_are_told_once_each() {
    let told_of = |deep: usize| {
        let edits = "(on 7/4 2 (again 1/32) ".repeat(deep);
        let cuts = format!("{edits} amen{}", ")".repeat(deep));
        let page = page(
            &format!("(phrase amen {REEL})"),
            4,
            &format!("(drums {cuts})"),
        );
        told("page", &page, books, false).unwrap().1.len()
    };
    let (three, six, twelve) = (told_of(3), told_of(6), told_of(12));
    assert_eq!(twelve - six, 2 * (six - three), "{three} {six} {twelve}");
}

// ---- Listening ---------------------------------------------------------

fn band(before: &str, body: &str) -> Result<Song, read::Fault> {
    let text = format!(
        "(phrase amen {REEL}) {before}
(song t (bpm 160) (key d minor) (players (break tight-kit) (sub 808-bass) (lead cello) (stabs tape-deck))
(section 4 rise (lead (hold 5))) (section 4 full {body}) (section 4 full {body}))"
    );
    song("t", &text, books)
}

fn starts(s: &Song, who: &str, from: i64) -> Vec<Q> {
    (s.music.events.iter())
        .filter(|e| e.part.as_deref() == Some(who) && e.at >= Q::bars(from))
        .map(|e| e.at.minus(Q::bars(from)).unwrap())
        .filter(|t| *t < Q::bars(4))
        .collect()
}

#[test]
fn a_player_hears_another_and_answers_where_they_struck() {
    let body =
        |cuts: &str| format!("(sub (pulse (struck snare (their break)) (hold 1))) (break {cuts})");
    let a = band("", &body("amen")).unwrap();
    let want: Vec<Q> = (0..4)
        .flat_map(|b| [4, 7, 9, 12, 15].map(|i| Q::sixteenths(16 * b + i)))
        .collect();
    assert_eq!(starts(&a, "sub", 4), want);
    // Cut the tape otherwise and the answer is otherwise, there and nowhere else.
    let b = band("", &body("(on 1 5/4 (again 1/16) amen)")).unwrap();
    let kept: Vec<Q> = (want.iter().copied())
        .filter(|t| *t < Q::BAR || *t >= Q::ratio::<5, 4>())
        .collect();
    assert_eq!(
        starts(&b, "sub", 4),
        kept,
        "bar two's first beat is all kick"
    );
}

#[test]
fn two_who_wait_for_each_other_are_told_so() {
    let f = band(
        "",
        "(sub (dodge (their lead) (hold 1))) (lead (dodge (their sub) (hold 1)))",
    );
    assert!(f.unwrap_err().said.contains("waiting to hear"));
    assert!(band("", "(sub (dodge (their nobody) (hold 1)))").is_err());
}

#[test]
fn an_edit_is_done_where_another_was() {
    let cuts = "(on 1 5/4 brake (on 5/2 3 (again 1/32) amen))";
    let s = band(
        "",
        &format!(
            "(break {cuts}) (sub (where (edits brake (their break)) (transpose -12) (hold 1)))"
        ),
    )
    .unwrap();
    let of = |s: &Song| -> Vec<(Q, Q, f32)> {
        (s.music.events.iter())
            .filter(|e| e.part.as_deref() == Some("sub") && e.at >= Q::bars(4) && e.at < Q::bars(8))
            .filter_map(|e| match e.what {
                What::Note { pitch, .. } => Some((e.at.minus(Q::bars(4)).unwrap(), e.len, pitch)),
                _ => None,
            })
            .collect()
    };
    let n = of(&s);
    assert_eq!(
        n.iter().map(|x| x.0).collect::<Vec<_>>(),
        [Q::ZERO, Q::BAR, Q::ratio::<5, 4>()]
    );
    assert_eq!(n[1].2, n[0].2 - 12.0);
    assert_eq!(n[2].2, n[0].2);
    let kinds = music(&format!(
        "(on 1 5/4 brake (on 5/2 3 (again 1/32) (take 4 {REEL})))"
    ));
    let of = |k: &str| crate::vau::tape::edits(k, &kinds).unwrap().replace('|', "");
    assert_eq!(of("brake").find('x'), Some(16));
    assert_eq!(of("stutter").find('x'), Some(40));
    assert!(!of("roll").contains('x') && !of("hole").contains('x'));
}

/// Anyone can be put on tape, and is cut like a drum.
#[test]
fn a_tune_is_put_on_tape_and_struck_with_the_snare() {
    let before =
        "(phrase hook (tune (1 2) (3 2) (5 2) (4 2))) (phrase print (reel 130 0.3 (lead hook)))";
    let s = band(
        before,
        "(break amen) (stabs (chop print \"aaaa-bbb----cccc\"))",
    )
    .unwrap();
    let (score, said) = play::score(&s).unwrap();
    // (The sub has nothing to do in this one.)
    assert!(
        said.iter().all(|w| w.contains("sub never plays")),
        "{said:?}"
    );
    let tapes = decks(&score);
    assert_eq!(tapes.len(), 2);
    let tone = |t: &&Tape| {
        t.take
            .marks
            .iter()
            .any(|m| m.1 == crate::pattern::score::Mark::Tone)
    };
    assert_eq!(tapes.iter().filter(|t| tone(t)).count(), 1);
    crate::pattern::lower::takes_play(&score).unwrap();
    let f = band(
        "(phrase hook (tune 1)) (phrase print (reel 130 0.3 hook))",
        "(stabs print)",
    );
    assert!(f.unwrap_err().said.contains("needs its player"));
}

#[test]
fn a_section_knows_what_it_is_and_what_comes_after() {
    let ops = "(op at-first ('a 'b) here (eval (if (= (the round here) 1) a b) here))
        (op into-full ('a 'b) here (eval (if (is (the next here) 'full) a b) here))";
    let quick = "(op in-time (m) here (if (= (the bpm here) 160) m (rest 1)))";
    let ops = &format!("{ops} {quick}");
    let body = "(lead (in-time (at-first (hold 1) (hold 3)))) (sub (into-full (hold 1) (hold 5)))";
    let s = band(ops, body).unwrap();
    let pitch = |who: &str, bar: i64| {
        (s.music.events.iter())
            .find_map(|e| match e.what {
                What::Note { pitch, .. }
                    if e.part.as_deref() == Some(who) && e.at == Q::bars(bar) =>
                {
                    Some(pitch)
                }
                _ => None,
            })
            .unwrap()
    };
    assert_ne!(pitch("lead", 4), pitch("lead", 8));
    assert_ne!(pitch("sub", 4), pitch("sub", 8));
}

#[test]
fn a_book_s_name_can_be_drawn_and_a_song_says_its_style() {
    let text = "(use (pick \"hymn\")) (song t (bpm 100) (key d minor) (style quiet) (players (lead cello)) (section 1 full (lead (hold 1))))";
    assert!(song("t", text, books).is_ok());
    assert!(
        song("t", "(use (pick \"none\"))", books)
            .unwrap_err()
            .said
            .contains("no book")
    );
    let joined = text.replace("(pick \"hymn\")", "(pick 'hymn)");
    assert!(song("t", &joined, books).is_ok());
    // (A book that says none has none.)
    assert_eq!(super::super::style("no such genre", 1), None);
}

#[test]
fn texts_are_joined_to_texts_and_words_to_words() {
    let text = |t: &str| match value(t) {
        Ok(Value::Text(t)) => t.to_string(),
        Ok(Value::Code(c)) => format!("word {c}"),
        Ok(other) => other.kind().to_owned(),
        Err(f) => format!("fault {}", f.said),
    };
    assert_eq!(
        text("(join \"x-xx\" \"|\" (join \"..\" \"x\"))"),
        "x-xx|..x"
    );
    assert_eq!(text("(join \"\")"), "");
    assert_eq!(text("(join 'drowned 'signal)"), "word drowned-signal");
    assert!(text("(join 'drowned \"x\")").starts_with("fault"));
    assert!(text("(join \"x\" 'drowned)").starts_with("fault"));
}

#[test]
fn written_code_is_said_again_in_other_words() {
    let code = |t: &str| match value(t) {
        Ok(Value::Code(c)) => c.to_string(),
        Ok(Value::List(l)) => format!("{} of them", l.len()),
        Ok(other) => other.kind().to_owned(),
        Err(f) => format!("fault {}", f.said),
    };
    let lines = "'(lines (lead (loop theme)) (held (low way)) (say \"way\"))";
    assert_eq!(
        code(&format!("(reword {lines} (way other-way) (theme way))")),
        "(lines (lead (loop way)) (held (low other-way)) (say \"way\"))",
        "all at once, and no text is touched"
    );
    assert_eq!(code("(reword 'way (way other-way))"), "other-way");
    assert_eq!(
        code("(reword (each k 3 '(way ,k)) (way other-way))"),
        "3 of them"
    );
    assert!(code("(reword 4 (way other-way))").starts_with("fault"));
}

/// Any roll can be asked for anywhere, beside any other, and is one play.
#[test]
fn a_roll_of_any_ratio_fits_beside_another_and_is_one_strike() {
    for ratio in ["0.85", "0.86", "17/23", "0.7", "19/20"] {
        for n in 3..=9 {
            let roll = format!("(roll {n} {ratio} 0)");
            let cuts = format!(
                "(on 7/8 1 {roll} (on 1/4 1/2 (roll 8 0.85 1) (on 5/8 3/4 (roll 7 0.85 0) (take 1 amen))))"
            );
            let all = edit(1, &cuts);
            let strikes: Vec<u16> = (all.iter())
                .filter_map(|p| match p.3[..] {
                    [
                        Edit::Strike {
                            n, ratio: Some(_), ..
                        },
                    ] => Some(n),
                    _ => None,
                })
                .collect();
            assert_eq!(strikes, [8, 7, n as u16], "{roll}: {all:?}");
        }
        // Its strokes fill the time there is, to the last.
        let m = music(&format!(
            "(within 3/16 (roll 7 {ratio} 0 (take 1/16 {REEL})))"
        ));
        assert_eq!(m.len.0, Q::sixteenths(3));
    }
    // In any metre, on notes too.
    let text = page(
        "",
        4,
        "(sub (loop (within 1/8 (roll 8 0.85 0 (tune (d2 1))))))",
    );
    let odd = text.replace("(key d minor)", "(key d minor) (meter 7/8)");
    assert!(song("t", &odd, books).is_ok());
}

// ---- A hand on the tape ------------------------------------------------

/// Gestures of a hand, each over half a bar.
const HANDS: [&str; 7] = [
    "(by-hand 0 2 0 -2 0 X)",
    "(by-hand 1 3 -1 1 X)",
    "(slide 0 -12 X)",
    "(slide 12 0 X)",
    "(slide 0 -7 0 5 X)",
    "(scratch 2 X)",
    "(dive -24 X)",
];

#[test]
fn a_hand_on_the_tape_can_be_cut_and_turned_like_any_read() {
    for (k, hand) in HANDS.iter().enumerate() {
        for from in ["0", "1/4", "5/16"] {
            let text = hand.replace('X', &format!("(take 1/2 (skip {from} {REEL}))"));
            let m = music(&format!("(within 1/2 {text})"));
            for n in 1..24 {
                let at = m.len.0.times(n).unwrap().over(Q::bars(24)).unwrap();
                let (a, b) = (m.slice(Q::ZERO, at), m.slice(at, m.len.0));
                let both = joined(&a.unwrap(), &b.unwrap());
                assert_eq!(on_deck(&both), on_deck(&m), "{k} {text} at {at:?}");
            }
            let twice = m.backwards().unwrap().backwards().unwrap();
            assert_eq!(reads(&twice), reads(&m), "{text}");
            let there = m.stretch(Q::ratio::<7, 3>()).unwrap();
            let back = there.stretch(Q::ratio::<3, 7>()).unwrap();
            assert_eq!(reads(&back), reads(&m), "{text}");
        }
    }
}

/// A rub goes over the snare and back over it; a hand that stays there
/// never comes back, and one that pulls too far is refused.
#[test]
fn a_scratch_strikes_a_drum_on_the_way_there_and_on_the_way_back() {
    let snare = "(reel 120 0 (grid (snare \"-X--------------\")))";
    let struck = |how: &str| {
        crate::vau::tape::strokes(&music(&format!("(within 1/2 ({how} (take 1/2 {snare})))")))
            .unwrap()
            .len()
    };
    assert_eq!(struck("by-hand 0 2 0 -2 0"), 2);
    assert_eq!(struck("by-hand 0 2 0"), 1);
    assert!(value(&format!("(by-hand 0 -2 0 (take 1/2 {REEL}))")).is_err());
}

#[test]
fn a_dive_goes_over_less_tape_than_a_tape_that_runs() {
    let far = |how: &str| {
        let m = music(&format!("(within 1 ({how} (take 1 {REEL})))"));
        crate::vau::tape::strokes(&m).unwrap().len()
    };
    let runs = music(&format!("(within 1 {REEL})"));
    let runs = crate::vau::tape::strokes(&runs).unwrap().len();
    assert!(
        far("slide 0 -24") < runs,
        "{} of {runs}",
        far("slide 0 -24")
    );
    assert!(far("slide 0 12") > runs, "{} of {runs}", far("slide 0 12"));
}

#[test]
fn a_mask_is_open_where_it_says() {
    let m = music(&format!(
        "(within 1/2 (mask \"XX-xX--X\" (take 1/2 {REEL})))"
    ));
    let spans: Vec<(f64, f64)> = (heads(&m.events).unwrap().iter())
        .map(|(at, len, _)| (16.0 * at.to_f64(), 16.0 * len.to_f64()))
        .collect();
    let cell = |n: f64, l: f64| (n, l);
    let whole: f64 = spans.iter().map(|s| s.1).sum();
    assert_eq!(whole, 4.5);
    assert_eq!(spans.last().copied(), Some(cell(7.0, 1.0)));
}

/// Copied, a cut tape is one tape: its drums where the cuts put them, and
/// it can be cut again and copied again, and played.
#[test]
fn a_cut_tape_is_copied_cuts_and_all() {
    let cut = format!("(on 1/4 1/2 (stutter 4) (on 3/4 1 (scratch 2) {REEL}))");
    let copy = format!("(reel 120 0.6 {cut})");
    let struck = |t: &str| {
        crate::vau::tape::struck(&[Drum::Snare, Drum::Kick], &music(&format!("(take 1 {t})")))
            .unwrap()
    };
    assert_eq!(struck(&copy), struck(&cut));
    let twice = format!("(reel 90 0.8 (on 1/2 3/4 backwards {copy}))");
    for how in [&copy, &twice] {
        let body = format!("(drums (on 1/4 1/2 (dive -12) {how}))");
        let (s, _) = score("t", &page("", 2, &body), books).unwrap();
        crate::pattern::lower::takes_play(&s).unwrap();
        crate::pattern::lower::lower(&s).unwrap();
        assert_eq!(decks(&s).len(), 1);
    }
    assert_ne!(music(&copy), music(&twice));
}

/// What a hand does is heard, and never louder than a deck may be.
#[test]
fn a_hand_on_the_tape_sounds() {
    for hand in HANDS.into_iter().chain(["(backwards X)", "(brake X)"]) {
        let body = hand.replace('X', "(take 1/2 amen)");
        let body = format!("(drums (loop (seq (take 1/2 amen) (within 1/2 {body}))))");
        let before = format!("(phrase amen {REEL})");
        let (s, _) = score("t", &page(&before, 1, &body), books).unwrap();
        let audio = crate::pattern::measure::render(&s, 0.0).unwrap();
        let half = audio.len() / 2;
        let loud = |x: &[f32]| x.iter().map(|v| v * v).sum::<f32>() / x.len() as f32;
        let (plain, moved) = (loud(&audio[..half]), loud(&audio[half..]));
        assert!(audio.iter().all(|x| x.is_finite()), "{hand}");
        assert!(
            moved > plain * 0.02 && moved < plain * 12.0,
            "{hand}: {moved} of {plain}"
        );
    }
}

/// What a drummer does of their own to a take hangs on that take: no edit of
/// anything else moves it, and one stroke changed moves no other.
#[test]
fn a_take_is_played_by_its_own_hand() {
    let strokes = |before: &str, body: &str| -> Vec<Vec<(Q, Q, f32)>> {
        let page = format!(
            "(use \"rewriting\") (phrase theme (tune (1 1) (2 1) (3 2)))
             (phrase groove (grid (kick \"X-------X-------\") (snare \"----X-------X---\")))
             {before}
             (song t (bpm 120) (key d minor) (players (drums tight-kit (tape 120 0.2)) (lead cello))
               {body})"
        );
        let (s, _) = score("t", &page, books).unwrap_or_else(|e| panic!("{body}: {e}"));
        (decks(&s).iter())
            .flat_map(|t| t.take.players.iter().map(|p| p.placed()))
            .collect()
    };
    let cut = format!("(chop groove \"{BAR}\")");
    let song = |edit: &str, groove: &str| {
        format!(
            "(section 1 full (drums {cut}) (lead theme)) {edit}
             (rewrite groove {groove}) (section 1 full (drums {cut}) (lead theme))"
        )
    };
    let plain = strokes("", &song("", "(in-line kick (lifted 1))"));
    let edited = strokes(
        "",
        &song(
            "(rewrite theme (moved 1) (moved 2))",
            "(in-line kick (lifted 1))",
        ),
    );
    assert_eq!(plain.len(), 2, "two takes");
    assert_eq!(plain, edited);
    // (Nor does what the tape is called where it is cut.)
    let by = "(op spun (src) here (reel 120 0 src)) (op other-one (thing) here (reel 120 0 thing))";
    let reel = |edit: &str| {
        strokes(
            by,
            &format!(
                "(section 1 full (drums (spun groove)) (lead theme)) {edit} (section 1 full (drums (spun (grid (snare \"X---\")))) (lead theme))"
            ),
        )
    };
    assert_eq!(reel(""), reel("(rewrite theme (moved 1))"));
    // One stroke more: what was there is played as it was.
    let more = |kick: &str| {
        let own = format!("(as (quote (grid (kick \"{kick}\") (snare \"----X-------X---\"))))");
        strokes("", &song("", &own)).pop().unwrap()
    };
    let (few, many) = (more("X-----X---------"), more("X-----X-------X-"));
    let near = |a: &(Q, Q, f32)| {
        (many.iter()).any(|b| (a.0.to_f64() - b.0.to_f64()).abs() < 1e-6 && a.2 == b.2)
    };
    let kept = few.iter().filter(|a| near(a)).count();
    assert!(kept * 4 >= few.len() * 3, "{kept} of {} stay", few.len());
    // And another version of it is another take.
    assert_ne!(plain[0], plain[1]);
}

/// A rhythm can be let through where somebody else rests, by itself in every version
/// of what they play: what is held is struck as the rest begins, what is played in it
/// is played, and nothing where they sound.
#[test]
fn a_rhythm_goes_where_the_tune_breathes() {
    let struck = |tune: &str, riff: &str, more: &str| -> Vec<(f64, f64)> {
        let page = format!(
            "(use \"rewriting\") (phrase theme (tune {tune}))
             (song t (bpm 120) (key d minor) (players (lead cello) (sub long-808))
               {more} (section 2 full (lead theme) (sub (pulse (rests (their lead)) {riff}))))"
        );
        let s = song("t", &page, books).unwrap_or_else(|e| panic!("{riff}: {e}"));
        let last = s.music.len.0.minus(Q::bars(2)).unwrap();
        let theirs = |e: &&Event| e.part.as_deref() == Some("sub") && e.at >= last;
        let mut all: Vec<(f64, f64)> = (s.music.events.iter().filter(theirs))
            .filter(|e| matches!(e.what, What::Note { .. }))
            .map(|e| {
                (
                    4.0 * e.at.minus(last).unwrap().to_f64(),
                    4.0 * e.len.to_f64(),
                )
            })
            .collect();
        all.sort_by(|a, b| a.0.total_cmp(&b.0));
        all
    };
    let tune = "(1 2) (- 2) (5 1) (- 3)";
    assert_eq!(struck(tune, "(tune (d2 8))", ""), [(2.0, 2.0), (5.0, 3.0)]);
    let steps = "(tune (d2 1) (d2 1) (d2 1) (d2 1) (d2 1) (d2 1) (d2 1) (d2 1))";
    let at: Vec<f64> = struck(tune, steps, "").iter().map(|n| n.0).collect();
    assert_eq!(at, [2.0, 3.0, 5.0, 6.0, 7.0]);
    // Who is rewritten is heard as they are now; and nobody breathes: nothing.
    let more = "(section 2 full (lead theme)) (rewrite theme (moved 2))";
    assert_eq!(
        struck(tune, "(tune (d2 8))", more),
        [(2.0, 2.0), (5.0, 3.0)]
    );
    assert_eq!(struck("(1 8)", steps, ""), []);
}
