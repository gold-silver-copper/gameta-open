//! The editor's words (`songs/editor.vau`): laws of what they write, and the
//! marks of `~/code/notes/gameta-open/vau/better/editor.md` measured on a
//! trial book against a control that edits at the same rate at random.

use super::*;
use crate::vau::eval::{Eval, Here, Names, Value, World};
use crate::vau::music::{Music, Told};
use crate::vau::read::Node;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

const EDITOR: &str = include_str!("../../../songs/editor.vau");
const CRAFT: &str = include_str!("../../../songs/craft.vau");
const TRIAL: &str = include_str!("editor-trial.vau");

/// The control: the same kinds of edit from the same hand at the same rate
/// a bar, put anywhere at any length, drawn afresh by the song's bar; nobody
/// listening.
const CONTROL: &str = "
(op cut-up-at-random ('hand 'm) here
  (let n (floor (the bars here)))
  (let whole (played m here))
  (let h (eval hand here))
  (step '(seq ,@(each i n (ed-over-moves (random-moves h i here) 1 '(skip ,(- i 1) (take ,i ,whole)) whole (ed-bar-at here i)))) here))
(op random-moves (hand i there) here
  (let key (* 977 (floor (+ (the now there) i))))
  (let q (mod (- i 1) 4))
  (let c (if (ed-hot-role (the role there)) (floor (+ 1.3 (ed-lot key))) (if (= q 3) 1 0)))
  (if (< c 1) '(moves)
    (if (< c 2) '(moves ,(at-random hand key i))
      '(moves ,(at-random hand key i) ,(at-random hand (+ key 500) i)))))
(op at-random (hand key i) here
  (let p (ed-placed (ed-of hand (ed-lot (+ key 1))) 8 8 0 (+ key 2) (if (< 1 i) (- i 2) -1)))
  (let len (+ 1 (floor (* 8 (ed-lot (+ key 3))))))
  '(mv ,(nth p 1) ,(floor (* (- 17 len) (ed-lot (+ key 4)))) ,len ,(nth p 4) ,(nth p 5) ,(nth p 6)))
(op kick-blind ('who 'feel 'notes) here
  (eval (if (is feel 'gallop) '(pulse \"X--xX--xX--xX--x\" ,notes) '(pulse \"X---X---X---X---\" ,notes)) here))
(op deaf ('who 'm) here (eval m here))
(op deck-at-random ('...decks) here (step '(loop ,(nth decks (+ 1 (floor (* 2 (ed-lot (floor (the now here)))))))) here))
(op plain-drums ('hand 'm) here (eval m here))
(op no-stabs ('who 'print) here (rest (* 4 (the bars here))))
(op stabs-blind ('who 'print) here (where \"x--x----x-x-----\" stab (eval print here)))
";

#[derive(Clone, Copy, Debug, PartialEq)]
enum Book {
    Editor,
    Control,
    /// The editor, every song with one hand.
    OneHand,
    /// Nobody edits and nobody listens: what the editor costs.
    Plain,
    /// The drums cut up, and nobody listening.
    CutsOnly,
}

fn trial(b: Book) -> String {
    let words = match b {
        Book::Editor => ["cut-up", "kick-under", "sub-under", "band-under", "stabs"],
        Book::OneHand => ["cut-up", "kick-under", "sub-under", "band-under", "stabs"],
        Book::CutsOnly => ["cut-up", "kick-blind", "deaf", "deaf", "no-stabs"],
        Book::Plain => ["plain-drums", "kick-blind", "deaf", "deaf", "no-stabs"],
        Book::Control => [
            "cut-up-at-random",
            "kick-blind",
            "deaf",
            "deaf",
            "stabs-blind",
        ],
    };
    let mut text = TRIAL.to_owned();
    if b == Book::Control {
        text = text.replace("(by-round ", "(deck-at-random ");
    }
    if b == Book::OneHand {
        text = text.replace(
            "',(a-hand)",
            "'(ways stutter stutter roll roll threes loop backwards staircase pitched smear brake gate crush cut swap barrage)",
        );
    }
    for (from, to) in ["DRUMS", "KICK", "SUB", "BAND", "STABS"].iter().zip(words) {
        text = text.replace(&format!("({from} "), &format!("({to} "));
    }
    text
}

fn shelf(name: &str) -> Option<String> {
    let page_control = format!("{EDITOR}\n{CONTROL}");
    match name {
        "craft" => Some(CRAFT.to_owned()),
        "editor" => Some(page_control),
        _ => None,
    }
}

/// The page of song `n` of a book, as `books::write` writes one.
fn page_of(book: &str, n: u64) -> Result<String, String> {
    let mut ev = Eval::new(Box::new(shelf));
    ev.song.seed = seed::mix(seed::from_text("breakcore"), n);
    ev.number = n;
    ev.book = seed::from_text("breakcore");
    let here = Here {
        names: Rc::new(Names::default()),
        world: Rc::new(World::default()),
    };
    let f = |e: read::Fault| format!("{n}: {e}");
    ev.learn(WORDS, &here).map_err(f)?;
    ev.text("trial", book, &here).map_err(f)?;
    let call = read("trial", "(write)").map_err(f)?;
    let call = call.first().ok_or("no call")?;
    match ev.eval(call, &here).map_err(f)? {
        Value::Code(c) => {
            let all: Vec<Node> = c
                .list()
                .unwrap_or_default()
                .iter()
                .skip(1)
                .cloned()
                .collect();
            Ok(page(&crate::vau::metre::fitted(all)))
        }
        other => Err(format!("{n}: wrote {}", other.kind())),
    }
}

/// A song of the trial: its page, what it plays, and what was told.
struct Trial {
    n: u64,
    /// Seconds to write the page, and to play it.
    took: (f64, f64),
    page: String,
    song: Song,
    told: Vec<Told>,
    secs: Vec<Sec>,
}

#[derive(Clone, Debug)]
struct Sec {
    from: i64,
    to: i64,
    role: String,
    next: String,
    round: usize,
}

fn trial_song(b: Book, n: u64) -> Result<Trial, String> {
    let clock = std::time::Instant::now();
    let page = page_of(&trial(b), n)?;
    let wrote = clock.elapsed().as_secs_f64();
    let (song, told) = told("page", &page, shelf, false).map_err(|e| format!("{n}: {e}"))?;
    let mut starts: Vec<(i64, String)> = Vec::new();
    for e in &song.music.events {
        if let What::Section { role, .. } = &e.what {
            starts.push((sx(e.at), role.to_string()));
        }
    }
    starts.sort();
    let end = sx(song.music.len.0);
    let mut secs: Vec<Sec> = Vec::new();
    for (k, (at, role)) in starts.iter().enumerate() {
        let to = starts.get(k + 1).map_or(end, |s| s.0);
        let next = starts
            .get(k + 1)
            .map_or("nothing".to_owned(), |s| s.1.clone());
        let round = 1 + secs.iter().filter(|s| s.role == *role).count();
        secs.push(Sec {
            from: *at,
            to,
            role: role.clone(),
            next,
            round,
        });
    }
    let played = clock.elapsed().as_secs_f64() - wrote;
    Ok(Trial {
        took: (wrote, played),
        n,
        page,
        song,
        told,
        secs,
    })
}

/// Sixteenths from the start.
fn sx(q: Q) -> i64 {
    (q.to_f64() * 16.0).round() as i64
}

fn of_part(s: &Song, who: &str) -> Music {
    Music {
        len: s.music.len,
        events: (s.music.events.iter())
            .filter(|e| e.part.as_deref() == Some(who))
            .cloned()
            .collect(),
        told: Vec::new(),
    }
}

/// A pattern of `tape::edits` as spans of sixteenths.
fn spans(pattern: &str) -> Vec<(i64, i64)> {
    let mut out: Vec<(i64, i64)> = Vec::new();
    let mut open: Option<i64> = None;
    let cs: Vec<char> = pattern.chars().filter(|c| *c != '|').collect();
    for (i, c) in cs.iter().enumerate() {
        let i = i as i64;
        match c {
            'x' => {
                if let Some(s) = open {
                    out.push((s, i));
                }
                open = Some(i);
            }
            '-' => {}
            _ => {
                if let Some(s) = open.take() {
                    out.push((s, i));
                }
            }
        }
    }
    if let Some(s) = open {
        out.push((s, cs.len() as i64));
    }
    out
}

fn edits_of(m: &Music, kind: &str) -> Vec<(i64, i64)> {
    spans(&crate::vau::tape::edits(kind, m).unwrap())
}

/// Onsets of a part's notes: sixteenth, pitch, bend; and where they sound.
fn notes(m: &Music) -> Vec<(f64, f64, f32, f32)> {
    (m.events.iter())
        .filter_map(|e| match e.what {
            What::Note { pitch, bend, .. } => Some((
                e.at.to_f64() * 16.0,
                (e.at.to_f64() + e.len.to_f64()) * 16.0,
                pitch,
                bend,
            )),
            _ => None,
        })
        .collect()
}

// ---- What the editor wrote, from the page's own steps -------------------

#[derive(Clone, Debug, PartialEq)]
struct Move {
    /// The song's bar, and sixteenths of it.
    bar: i64,
    from: i64,
    to: i64,
    kind: &'static str,
    how: String,
}

/// How much of a hand each kind of edit is.
type Kinds = BTreeMap<&'static str, f64>;

/// The kinds of edit, as a listener would name them.
const KINDS: [&str; 19] = [
    "stutter",
    "roll",
    "threes",
    "loop",
    "backwards",
    "staircase",
    "pitched",
    "smear",
    "brake",
    "gate",
    "crush",
    "cut",
    "swap",
    "barrage",
    "nest",
    "scratch",
    "slide",
    "grains",
    "mask",
];

fn kind_of(how: &Node, len: f64) -> &'static str {
    let head = how.head().or_else(|| how.word()).unwrap_or("");
    let num = |k: usize| match how.list().and_then(|l| l.get(k)).map(|n| &n.form) {
        Some(read::Form::Num(q, _)) => q.to_f64(),
        _ => f64::NAN,
    };
    match head {
        "roll" if num(2) == 1.0 => {
            if len / num(1) < 1.0 {
                "stutter"
            } else {
                "loop"
            }
        }
        "roll" | "tuned-roll" => "roll",
        "threes" => "threes",
        "backwards" => "backwards",
        "staircase" | "stairs-climbing" | "stairs-falling" | "stairs-doubled" | "stairs-broken" => {
            "staircase"
        }
        "scratch" | "tear" => "scratch",
        "dive" | "swoop" => "slide",
        "dust" | "freeze" => "grains",
        "mask" => "mask",
        "transpose" => "pitched",
        "smear" => "smear",
        "brake" => "brake",
        "gate" => "gate",
        "crush" => "crush",
        "taken-out" => "cut",
        "cleared" => "barrage",
        "borrowed" => "swap",
        "stairs-in-stairs" | "stutters-slowing" | "crushes-deepening" => "nest",
        _ => "other",
    }
}

fn q_of(n: &Node) -> f64 {
    match &n.form {
        read::Form::Num(q, _) => q.to_f64(),
        _ => f64::NAN,
    }
}

/// The moves of one bar as written: `(on from to how inner)`, outermost first.
fn bar_moves(n: &Node, bar: i64, out: &mut Vec<Move>) {
    let mut at = n.clone();
    while let (Some("on"), Some([_, f, t, how, inner])) = (at.head(), at.list()) {
        let (from, to) = (
            (q_of(f) * 16.0).round() as i64,
            (q_of(t) * 16.0).round() as i64,
        );
        out.push(Move {
            bar,
            from,
            to,
            kind: kind_of(how, (to - from) as f64),
            how: how.to_string(),
        });
        at = inner.clone();
    }
}

/// Every step the drums' words wrote: which word, at what bar, its bars'
/// moves.
fn steps(t: &Trial, words: &[&str]) -> Vec<(String, i64, Vec<Vec<Move>>)> {
    let mut out = Vec::new();
    for told in &t.told {
        let (Some((said, wrote)), Some("break")) = (&told.wrote, told.who.as_deref()) else {
            continue;
        };
        let Some(word) = words.iter().find(|w| said.starts_with(&format!("({w} "))) else {
            continue;
        };
        let Ok(nodes) = read("w", wrote) else {
            continue;
        };
        let Some(seq) = nodes.first().filter(|n| n.head() == Some("seq")) else {
            continue;
        };
        let at = sx(told.at) / 16;
        let bars: Vec<Vec<Move>> = (seq.list().unwrap_or_default().iter().skip(1))
            .enumerate()
            .map(|(k, b)| {
                let mut m = Vec::new();
                bar_moves(b, at + k as i64, &mut m);
                m
            })
            .collect();
        out.push((word.to_string(), at, bars));
    }
    out.sort_by_key(|s| s.1);
    out.dedup_by(|a, b| a.0 == b.0 && a.1 == b.1);
    out
}

const DRUM_WORDS: [&str; 5] = [
    "cuts",
    "handing",
    "tightening",
    "unwinding",
    "cut-up-at-random",
];

fn all_moves(t: &Trial) -> Vec<Move> {
    steps(t, &DRUM_WORDS)
        .into_iter()
        .flat_map(|s| s.2.into_iter().flatten())
        .collect()
}

/// The laws a move keeps in a bar `short` sixteenths under four beats, or why
/// not. (What is after the half of a shorter bar comes so much sooner.)
fn broken(m: &Move, short: i64) -> Option<&'static str> {
    let (f, t, k) = (m.from, m.to, m.kind);
    let end = 16 - short;
    let on_beat = |at: i64| at % 4 == 0 || (at > 8 && (at + short) % 4 == 0);
    if t > end || f < 0 || t <= f {
        return Some("past its bar");
    }
    if matches!(k, "roll" | "backwards" | "brake") && !on_beat(t) {
        return Some("ends off the beat");
    }
    if k == "brake" && t != end {
        return Some("a brake not at the bar's end");
    }
    if matches!(k, "gate" | "crush" | "loop" | "barrage") && !on_beat(f) {
        return Some("starts off the beat");
    }
    if k == "stutter" && t - f > 4 {
        return Some("flutter for more than a beat");
    }
    None
}

/// How many sixteenths a song's bars are short of four beats.
fn short_of(s: &Song) -> i64 {
    16 - (16.0 * s.meter.to_f64()).round() as i64
}

// ---- Laws on small pages -------------------------------------------------

/// A section of the editor's words over a kit on tape, one page.
fn small(role: &str, next: &str, bars: i64, body: &str) -> String {
    format!(
        "(use \"editor\")
(phrase groove (grid (kick \"X-----X---X-----\") (snare \"----X-------X---\") (hats \"x-x-x-x-x-x-x-x-\")))
(phrase amen (reel 150 0.3 groove))
(phrase cutting '(ways stutter roll threes loop backwards staircase pitched smear brake gate crush cut swap barrage
  scratch tear dive swoop dust freeze mask))
(phrase way (chords (1 2) (6 2) (4 2) (5 2)))
(song t (bpm 170) (key d minor) (seed 7)
  (players (break tight-kit) (kick gabber-kick) (sub 808-bass) (lead cello) (deck tape-deck))
  (section 4 quiet (break (loop amen)))
  (section {bars} {role} {body})
  (section 4 {next} (break (loop amen))))"
    )
}

#[test]
fn every_kind_of_cut_keeps_its_laws_whatever_the_song() {
    let mut kinds = BTreeSet::new();
    for seed in 1..40 {
        for role in ["full", "rise", "quiet"] {
            let body = "(break (cut-up cutting amen)) (kick (loop (low (roots way))))";
            let text = small(role, "full", 8, body).replace("(seed 7)", &format!("(seed {seed})"));
            let (s, told) = told("page", &text, shelf, false).unwrap_or_else(|e| panic!("{e}"));
            let t = Trial {
                took: (0.0, 0.0),
                n: 0,
                page: text,
                song: s,
                told,
                secs: Vec::new(),
            };
            for m in all_moves(&t) {
                assert_eq!(broken(&m, short_of(&t.song)), None, "{role} {seed}: {m:?}");
                kinds.insert(m.kind);
            }
        }
    }
    assert!(kinds.len() >= 12, "{kinds:?}");
}

/// The chords are eight bars; the kick under a drop of sixteen plays to its
/// end, each bar on the root there is.
#[test]
fn the_kick_does_not_leave_a_long_drop() {
    for feel in ["four", "gallop", "layer"] {
        let body =
            format!("(break (loop amen)) (kick (kick-under break {feel} (low (low (roots way)))))");
        let s = song("page", &small("full", "full", 16, &body), shelf).unwrap();
        let kick = notes(&of_part(&s, "kick"));
        let bar = |b: i64| -> Vec<i64> {
            (kick.iter())
                .filter(|n| (n.0 / 16.0).floor() as i64 == 4 + b)
                .map(|n| n.2 as i64)
                .collect()
        };
        for b in 0..8 {
            assert!(!bar(b).is_empty(), "{feel}: bar {b}");
            assert_eq!(bar(b), bar(b + 8), "{feel}: bar {b}");
        }
        assert_ne!(bar(0), bar(2), "{feel}: another chord");
    }
}

/// The break is cleared for a kick that is there; with none it goes on.
#[test]
fn nothing_is_cleared_for_a_kick_nobody_plays() {
    for (kick, clears) in [("", false), ("(kick (loop (low (roots way))))", true)] {
        let mut cleared = 0;
        for seed in 1..12 {
            let body = format!(
                "(break (cut-up cutting (loop amen))) (sub (pulse (struck kick (their break)) (roots (low way)))) {kick}"
            );
            let text = small("full", "full", 8, &body)
                .replace("(seed 7)", &format!("(seed {seed})"))
                .replace(
                    "'(ways stutter roll",
                    "'(ways barrage barrage barrage barrage stutter roll",
                );
            let (_, told) = told("page", &text, shelf, false).unwrap_or_else(|e| panic!("{e}"));
            cleared += (told.iter().filter_map(|t| t.wrote.as_ref()))
                .filter(|(_, wrote)| wrote.contains("cleared"))
                .count();
        }
        assert_eq!(cleared > 0, clears, "{kick}: {cleared}");
    }
}

/// A break pitched from end to end is still there: whoever listens hears it
/// cleared, whatever the kick follows otherwise.
#[test]
fn a_break_that_is_all_edit_is_still_listened_to() {
    for feel in ["four", "layer"] {
        let body = format!(
            "(break (on 1/2 1 cleared (transpose 5 (take 1 amen))))
        (kick (kick-under break {feel} (low (low (roots way)))))"
        );
        let s = song("page", &small("full", "full", 1, &body), shelf).unwrap();
        let alone: BTreeSet<i64> = notes(&of_part(&s, "kick"))
            .iter()
            .map(|n| n.0 as i64 - 64)
            .filter(|t| (8..16).contains(t))
            .collect();
        assert_eq!(alone.len(), 8, "{feel}: {alone:?}");
    }
}

#[test]
fn the_kick_is_silent_where_the_tape_stops_and_alone_where_it_is_cleared() {
    let body = "(break (on 3/4 1 brake (on 0 1/2 cleared (skip 1 (take 2 (loop amen))))))
        (kick (kick-under break four (low (low (roots way)))))";
    let text = small("full", "full", 1, body);
    let s = song("page", &text, shelf).unwrap_or_else(|e| panic!("{e}"));
    let kick: Vec<f64> = notes(&of_part(&s, "kick"))
        .iter()
        .map(|n| n.0 - 64.0)
        .filter(|t| (0.0..16.0).contains(t))
        .collect();
    assert_eq!(
        kick,
        [0.0, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0],
        "a barrage, four on the floor again, silent in the stop"
    );
    let pitches: Vec<f32> = (notes(&of_part(&s, "kick")).iter())
        .filter(|n| (64.0..72.0).contains(&n.0))
        .map(|n| n.2)
        .collect();
    assert!(
        pitches.windows(2).all(|w| w[0] <= w[1]) && pitches.first() < pitches.last(),
        "{pitches:?}"
    );
}

#[test]
fn the_sub_falls_with_a_brake_and_is_out_where_the_tape_is_cut() {
    let body = "(break (on 1/2 3/4 taken-out (on 3/4 1 brake (skip 1 (take 2 (loop amen))))))
        (sub (sub-under break (hold 1)))";
    let s = song("page", &small("full", "full", 1, body), shelf).unwrap_or_else(|e| panic!("{e}"));
    let sub: Vec<_> = notes(&of_part(&s, "sub"))
        .into_iter()
        .filter(|n| n.0 >= 64.0 && n.0 < 80.0)
        .collect();
    assert!(sub.iter().all(|n| !(72.0..76.0).contains(&n.0)), "{sub:?}");
    assert!(
        sub.iter().any(|n| n.0 == 76.0 && n.3 < 0.0),
        "dives with the brake: {sub:?}"
    );
    // And what is done on top of the editor's cuts is heard too.
    let body = "(break (on 0 1/4 brake (cuts cutting (skip 1 (take 2 (loop amen))))))
        (sub (sub-under break (hold 1)))";
    let s = song("page", &small("full", "full", 1, body), shelf).unwrap_or_else(|e| panic!("{e}"));
    let sub = notes(&of_part(&s, "sub"));
    assert!(sub.iter().any(|n| n.0 == 64.0 && n.3 < 0.0), "{sub:?}");
}

/// The one bar of a hard section as `kind` is told of its break.
fn told_of(kind: &str, line: &str) -> String {
    let body = format!("(break {line})");
    let s = song("page", &small("full", "full", 1, &body), shelf).unwrap_or_else(|e| panic!("{e}"));
    let drums = of_part(&s, "break");
    let bar = drums.slice(Q::bars(4), Q::bars(5)).unwrap();
    crate::vau::tape::edits(kind, &bar).unwrap()
}

/// A bar cut four ways, and a copy of it on worse tape.
const CUT: &str = "(on 1/4 1/2 (roll 8 1 0) (on 1/2 3/4 taken-out (on 3/4 1 brake (within 1 (take 1 (skip 1 (take 2 (loop amen))))))))";

/// What was done to a break before it was copied is on the copy: whoever
/// listens is told of it, wherever the head that plays the copy lets it be
/// heard, and only there.
#[test]
fn what_was_done_to_a_copy_is_heard() {
    let copy = format!("(dub 0.7 {CUT})");
    for kind in [
        "brake",
        "stutter",
        "roll",
        "backwards",
        "pitched",
        "hole",
        "dust",
        "moved",
    ] {
        assert_eq!(told_of(kind, &copy), told_of(kind, CUT), "{kind}");
    }
    assert_eq!(told_of("hole", &copy), "........x---....");
    assert_eq!(told_of("brake", &copy), "............x---");
    assert_eq!(told_of("stutter", &copy), "....xxxx........");
    // A copy of the copy.
    let twice = format!("(dub 0.4 {copy})");
    assert_eq!(told_of("hole", &twice), "........x---....");
    // Its second half played in place of its first: cut out there too, and
    // stopped there too.
    let moved = format!("(on 0 1/2 (borrowed (skip 1/2 {copy})) {copy})");
    assert_eq!(told_of("hole", &moved), "x---....x---....");
    assert_eq!(told_of("brake", &moved), "....x---....x---");
    // Struck again and again on nothing, it is nothing; pitched, it still
    // stops; a stop turned round is none; and what is cut away is not heard.
    let struck = format!("(on 1/4 1/2 (borrowed (again 1/16 (skip 1/2 {copy}))) {copy})");
    assert_eq!(told_of("hole", &struck), "....x-------....");
    let pitched = format!("(on 3/4 1 (transpose -12) {copy})");
    assert!(told_of("brake", &pitched).contains('x'));
    let turned = format!("(on 3/4 1 backwards {copy})");
    assert!(!told_of("brake", &turned).contains('x'));
    assert_eq!(told_of("backwards", &turned), "............xxxx");
    let gone = format!("(on 3/4 1 taken-out {copy})");
    assert!(!told_of("brake", &gone).contains('x'));
    assert_eq!(told_of("hole", &gone), "........x-------");
    // And so the bass is out with the one and falls with the other.
    let body = format!("(break {copy}) (sub (sub-under break (hold 1)))");
    let s = song("page", &small("full", "full", 1, &body), shelf).unwrap_or_else(|e| panic!("{e}"));
    let sub: Vec<_> = (notes(&of_part(&s, "sub")).into_iter())
        .filter(|n| (64.0..80.0).contains(&n.0))
        .collect();
    assert!(sub.iter().all(|n| !(72.0..76.0).contains(&n.0)), "{sub:?}");
    assert!(sub.iter().any(|n| n.0 == 76.0 && n.3 < 0.0), "{sub:?}");
}

/// Where the tape hangs in the air as dust or as a tone, so does the band:
/// its first notes there last four times as long.
#[test]
fn the_band_hangs_in_the_air_with_the_tape() {
    let strikes = |how: &str| -> Vec<(f64, f64)> {
        let body = format!(
            "(break (on 1/2 1 {how} (take 1 (loop amen)))) (lead (band-under break (loop (pulse \"x\" (hold 1)))))"
        );
        let s =
            song("page", &small("full", "full", 1, &body), shelf).unwrap_or_else(|e| panic!("{e}"));
        (notes(&of_part(&s, "lead")).into_iter())
            .filter(|n| (72.0..80.0).contains(&n.0))
            .map(|n| (n.0 - 72.0, n.1 - n.0))
            .collect()
    };
    let hung = [(0.0, 4.0), (4.0, 4.0)];
    assert_eq!(strikes("dust"), hung);
    assert_eq!(strikes("freeze"), hung);
    // (A smear goes on at the tape's own pace, and so do they.)
    assert_eq!(strikes("smear").len(), 8);
}

#[test]
fn a_return_is_the_same_cuts_with_one_thing_more() {
    let body = "(break (cuts cutting (loop amen)))";
    let text = format!(
        "(use \"editor\")
(phrase groove (grid (kick \"X-----X---X-----\") (snare \"----X-------X---\") (hats \"x-x-x-x-x-x-x-x-\")))
(phrase amen (reel 150 0.3 groove))
(phrase cutting '(ways stutter roll threes loop backwards pitched smear brake gate crush cut))
(song t (bpm 170) (key d minor) (seed 3)
  (players (break tight-kit))
  (section 4 full {body}) (section 4 quiet {body}) (section 4 full {body}))"
    );
    let (s, told) = told("page", &text, shelf, false).unwrap();
    let t = Trial {
        took: (0.0, 0.0),
        n: 0,
        page: text,
        song: s,
        told,
        secs: Vec::new(),
    };
    let st = steps(&t, &["cuts"]);
    let full: Vec<&Vec<Vec<Move>>> = st.iter().filter(|s| s.1 != 4).map(|s| &s.2).collect();
    assert_eq!(full.len(), 2);
    let mut changed = 0;
    for (a, b) in full[0].iter().zip(full[1]) {
        let key = |m: &Move| (m.from, m.to, m.kind);
        let kept = a
            .iter()
            .filter(|m| b.iter().any(|n| key(n) == key(m)))
            .count();
        assert!(kept + 1 >= a.len(), "{a:?} {b:?}");
        changed += usize::from(a != b);
    }
    assert!(changed >= 1, "{full:?}");
}

#[test]
fn an_idea_is_said_twice_and_then_changed_one_more_way_each_time() {
    let text = "(use \"editor\")
(phrase changing '(ways backwards displace raise fragment))
(phrase hook (tune (1 1) (3 1) (5 1) (4 1) (2 1) (6 1) (5 2)))
(song t (bpm 120) (key d minor) (players (lead cello))
  (section 12 full (lead (loop (developing changing 1 2 hook)))))";
    let s = song("page", text, shelf).unwrap_or_else(|e| panic!("{e}"));
    let lead = notes(&of_part(&s, "lead"));
    let pass = |k: i64| -> Vec<(f64, f32)> {
        (lead.iter())
            .filter(|n| n.0 >= (32 * k) as f64 && n.0 < (32 * (k + 1)) as f64)
            .map(|n| (n.0 - (32 * k) as f64, n.2))
            .collect()
    };
    assert!(!pass(0).is_empty());
    assert_eq!(pass(0), pass(1), "said plainly twice");
    let pitches = |v: Vec<(f64, f32)>| -> Vec<f32> { v.into_iter().map(|n| n.1).collect() };
    let mut back = pitches(pass(0));
    back.reverse();
    assert_eq!(pitches(pass(2)), back, "then backwards");
    assert_ne!(pass(3), pass(2), "then backwards and moved on");
    assert_ne!(pass(4), pass(3));
}

/// Who answers the drums plays the notes they would have played, struck
/// otherwise, or on a staircase those of the scale a few steps above:
/// none out of the key, or far from where the line was.
#[test]
fn an_answer_is_in_the_notes_of_the_line() {
    for n in 500..506 {
        let (a, b) = (
            trial_song(Book::Editor, n).unwrap(),
            trial_song(Book::Plain, n).unwrap(),
        );
        for who in ["sub", "growl", "lead", "upper", "held", "keys"] {
            let plain: BTreeSet<i64> = notes(&of_part(&b.song, who))
                .iter()
                .map(|x| x.2 as i64)
                .collect();
            for x in notes(&of_part(&a.song, who)) {
                let scale = a.song.mode.pitch_classes(a.song.key);
                let near = |p: &i64| (0..=6).contains(&(x.2 as i64 - p));
                let stepped = scale & 1 << (x.2 as i64).rem_euclid(12) != 0;
                assert!(
                    plain.contains(&(x.2 as i64)) || stepped && plain.iter().any(near),
                    "{n} {who}: {x:?} is none of {plain:?}"
                );
                assert!(x.3 >= -2.0, "{n} {who}: {x:?} falls too far");
            }
        }
    }
}

/// A roll whose last strokes are too fast to be a beat ends on a buzz at the
/// key's root, in the bass's octave or another: so many strokes a second as
/// the root vibrates, within fifty cents.
#[test]
fn a_roll_too_fast_to_be_a_beat_lands_on_the_root() {
    use crate::pattern::score::Edit;
    let mut found = 0;
    for seed in 1..30 {
        let text = format!(
            "(use \"editor\")
(phrase groove (grid (kick \"X-----X---X-----\") (snare \"----X-------X---\") (hats \"x-x-x-x-x-x-x-x-\")))
(phrase amen (reel 150 0.3 groove))
(phrase cutting '(ways roll))
(song t (bpm 170) (key d minor) (seed {seed}) (players (break tight-kit))
  (section 8 quiet (break (cuts cutting (loop amen)))))"
        );
        let (s, _) = score("page", &text, shelf).unwrap_or_else(|e| panic!("{e}"));
        for d in super::tape::decks(&s) {
            for (_, len, _, edits) in super::tape::plays(d) {
                for e in edits {
                    if let Edit::Strike { n, ratio: None, .. } = e {
                        let hz = f64::from(n) / (len.to_f64() * 240.0 / 170.0);
                        let cents = 1200.0 * (hz / 73.416).log2();
                        let off = cents - 1200.0 * (cents / 1200.0).round();
                        assert!(
                            off.abs() < 50.0,
                            "{seed}: {n} strokes in {len:?}: {hz:.1} Hz"
                        );
                        found += 1;
                    }
                }
            }
        }
    }
    assert!(found >= 5, "{found} buzzes");
}

/// A cool opening teases the break at half speed; one that starts hot
/// states it and cuts it.
#[test]
fn only_a_cool_opening_is_teased() {
    for (heat, teased) in [("0.4", true), ("0.8", false)] {
        let text = format!(
            "(use \"editor\")
(phrase groove (grid (kick \"X-----X---X-----\") (snare \"----X-------X---\")))
(phrase amen (reel 150 0.3 groove))
(phrase cutting '(ways stutter roll))
(song t (bpm 170) (key d minor) (players (break tight-kit))
  (section 4 open {heat} (break (cut-up cutting (loop amen)))))"
        );
        let (_, told) = told("page", &text, shelf, false).unwrap_or_else(|e| panic!("{e}"));
        let tease = (told.iter()).any(|t| {
            t.wrote
                .as_ref()
                .is_some_and(|w| w.0.starts_with("(teasing "))
        });
        assert_eq!(tease, teased, "heat {heat}");
    }
}

#[test]
fn the_trial_writes_its_songs() {
    for n in 500..503 {
        // (The control's random cuts may brake what is not running: it is
        // refused, and that is the control's own fault.)
        for b in [Book::Editor, Book::OneHand] {
            let t = trial_song(b, n).unwrap_or_else(|e| panic!("{b:?} {e}"));
            let (score, _) = play::score(&t.song).unwrap_or_else(|e| panic!("{b:?} {n}: {}", e.0));
            crate::pattern::lower::lower(&score).unwrap_or_else(|e| panic!("{b:?} {n}: {e}"));
            assert!(!all_moves(&t).is_empty(), "{b:?} {n}");
        }
    }
}

// ---- The marks, on songs 500..559 ----------------------------------------

#[derive(Default, Debug)]
struct Count {
    yes: usize,
    of: usize,
}

impl Count {
    fn add(&mut self, yes: bool) {
        self.of += 1;
        self.yes += usize::from(yes);
    }
    fn share(&self) -> f64 {
        self.yes as f64 / self.of.max(1) as f64
    }
    fn said(&self) -> String {
        format!("{:.2} ({}/{})", self.share(), self.yes, self.of)
    }
}

fn hard(role: &str) -> bool {
    matches!(role, "full" | "rise")
}

/// What one song gives each mark.
#[derive(Default)]
struct Marks {
    songs: usize,
    failed: Vec<String>,
    seconds: Vec<f64>,
    writing: Vec<f64>,
    playing: Vec<f64>,
    page_lines: Vec<usize>,
    kinds: Vec<usize>,
    edits_a_hard_bar: (usize, usize),
    lawful: Count,
    kick_in_stops: (usize, usize),
    barrage: Count,
    kick_rolls: Count,
    sub_in_holes: (usize, usize),
    sub_dives: Count,
    band_in_brakes: (usize, usize),
    sub_sounds: Count,
    returns_small: Count,
    returns_some: Count,
    handover_busier: Count,
    handover_same: Count,
    decks_turn: Count,
    cell_turns: Count,
    hands: Vec<BTreeMap<&'static str, f64>>,
    halves: Vec<(Kinds, Kinds)>,
    nests: Count,
    builds: Count,
    unwinds: Count,
    downbeats: Count,
    examples: Vec<String>,
    own_hands: Vec<BTreeMap<&'static str, f64>>,
    kind_count: BTreeMap<&'static str, usize>,
    diffs: [usize; 4],
    sounds: Count,
}

/// The hand a page writes, as shares of its kinds.
fn hand_of(page: &str) -> BTreeMap<&'static str, f64> {
    let mut h = BTreeMap::new();
    let Some(at) = page.find("(phrase cutting") else {
        return h;
    };
    let Some(end) = page.get(at..).and_then(|s| s.find(')')) else {
        return h;
    };
    let words: Vec<&str> = page[at..at + end].split_whitespace().collect();
    let kinds: Vec<&'static str> = (words.iter())
        .filter_map(|w| {
            KINDS
                .iter()
                .find(|k| **k == w.trim_matches(|c| c == '(' || c == '\''))
                .copied()
        })
        .collect();
    for k in &kinds {
        *h.entry(*k).or_insert(0.0) += 1.0 / kinds.len().max(1) as f64;
    }
    h
}

fn histogram(ms: &[&Move]) -> BTreeMap<&'static str, f64> {
    let mut h = BTreeMap::new();
    for m in ms {
        *h.entry(m.kind).or_insert(0.0) += 1.0 / ms.len().max(1) as f64;
    }
    h
}

fn l1(a: &BTreeMap<&'static str, f64>, b: &BTreeMap<&'static str, f64>) -> f64 {
    KINDS
        .iter()
        .map(|k| (a.get(k).unwrap_or(&0.0) - b.get(k).unwrap_or(&0.0)).abs())
        .sum()
}

/// Per sixteenth of a bar, what the tape's heads do there.
fn bar_heads(m: &Music, bar: i64) -> Vec<BTreeSet<String>> {
    let mut out = vec![BTreeSet::new(); 16];
    for e in &m.events {
        let What::Read(r) = &e.what else { continue };
        let (a, b) = (
            e.at.to_f64() * 16.0,
            (e.at.to_f64() + e.len.to_f64()) * 16.0,
        );
        for (i, slot) in out.iter_mut().enumerate() {
            let s = (bar * 16 + i as i64) as f64;
            if a < s + 1.0 && b > s {
                slot.insert(format!("{} {:.4} {:.4}", r.said(), a - s, b - s));
            }
        }
    }
    out
}

fn reel_of(m: &Music, from: i64, to: i64) -> Option<String> {
    let mut count: BTreeMap<String, usize> = BTreeMap::new();
    for e in &m.events {
        if let What::Read(r) = &e.what
            && sx(e.at) >= from
            && sx(e.at) < to
        {
            *count.entry(r.reel.name.to_string()).or_default() += 1;
        }
    }
    count.into_iter().max_by_key(|c| c.1).map(|c| c.0)
}

fn measure(b: Book, songs: std::ops::Range<u64>) -> Marks {
    let mut k = Marks::default();
    for n in songs {
        let clock = std::time::Instant::now();
        let t = match trial_song(b, n) {
            Ok(t) => t,
            Err(e) => {
                k.failed.push(e);
                continue;
            }
        };
        if let Err(e) = play::score(&t.song) {
            k.failed.push(format!("{n}: {}", e.0));
            continue;
        }
        k.seconds.push(clock.elapsed().as_secs_f64());
        k.writing.push(t.took.0);
        k.playing.push(t.took.1);
        k.page_lines.push(t.page.lines().count());
        k.songs += 1;
        song_marks(&t, &mut k);
    }
    k
}

fn song_marks(t: &Trial, k: &mut Marks) {
    let drums = of_part(&t.song, "break");
    let moves = all_moves(t);
    let has_tape = |from: i64, to: i64| {
        drums
            .events
            .iter()
            .any(|e| matches!(e.what, What::Read(_)) && sx(e.at) >= from && sx(e.at) < to)
    };
    let kinds: BTreeSet<&str> = moves.iter().map(|m| m.kind).collect();
    k.kinds.push(kinds.len());
    for m in &moves {
        *k.kind_count.entry(m.kind).or_default() += 1;
        if m.kind == "other" && k.examples.len() < 3 {
            k.examples.push(format!("{} other: {}", t.n, m.how));
        }
    }
    for m in &moves {
        k.lawful.add(broken(m, short_of(&t.song)).is_none());
    }
    let mut hard_bars = 0;
    for s in t
        .secs
        .iter()
        .filter(|s| hard(&s.role) && has_tape(s.from, s.to))
    {
        hard_bars += ((s.to - s.from) / 16) as usize;
    }
    let hard_moves = (moves.iter())
        .filter(|m| {
            t.secs
                .iter()
                .any(|s| hard(&s.role) && m.bar * 16 >= s.from && m.bar * 16 < s.to)
        })
        .count();
    k.edits_a_hard_bar.0 += hard_moves;
    k.edits_a_hard_bar.1 += hard_bars;
    // The hand: the song's, and its two halves.
    let owned: Vec<Move> = (steps(t, &["cuts", "cut-up-at-random"]).into_iter())
        .flat_map(|s| s.2.into_iter().flatten())
        .collect();
    let between: Vec<&Move> = owned.iter().collect();
    k.hands.push(histogram(&between));
    k.own_hands.push(hand_of(&t.page));
    let mid = t.song.music.len.0.to_f64() / 2.0;
    let (a, b): (Vec<&Move>, Vec<&Move>) = between.iter().partition(|m| (m.bar as f64) < mid);
    k.halves.push((histogram(&a), histogram(&b)));
    k.nests.add(kinds.contains("nest"));
    // Listening, on the tape as it was cut.
    let brakes = edits_of(&drums, "brake");
    // (A hole is an edit where the editor cut there; elsewhere it is the
    // section holding its breath, or no drums at all.)
    let cut_at: BTreeSet<i64> = (moves.iter())
        .filter(|m| matches!(m.kind, "cut" | "barrage" | "gate"))
        .flat_map(|m| (m.bar * 16 + m.from)..(m.bar * 16 + m.to))
        .collect();
    let holes: Vec<(i64, i64)> = edits_of(&drums, "hole")
        .into_iter()
        .filter(|h| (h.0..h.1).all(|i| cut_at.contains(&i)))
        .collect();
    let rolls = edits_of(&drums, "roll");
    let in_hard = |a: i64, b: i64| {
        t.secs
            .iter()
            .any(|s| hard(&s.role) && a >= s.from && b <= s.to && has_tape(s.from, s.to))
    };
    let kick = notes(&of_part(&t.song, "kick"));
    let sounds_in = |ns: &[(f64, f64, f32, f32)], a: i64, b: i64| {
        ns.iter().any(|n| n.0 >= a as f64 && n.0 < b as f64)
    };
    let onsets = |ns: &[(f64, f64, f32, f32)], a: i64, b: i64| {
        ns.iter()
            .filter(|n| n.0 >= a as f64 && n.0 < b as f64)
            .count()
    };
    let kick_here = |a: i64, b: i64| {
        t.secs
            .iter()
            // (Who comes in halfway through is not silent before that.)
            .any(|s| a >= s.from && b <= s.to && sounds_in(&kick, s.from, a.max(s.from + 1)))
    };
    for &(a, b) in brakes.iter().chain(holes.iter().filter(|h| h.1 - h.0 < 8)) {
        if in_hard(a, b) && kick_here(a, b) {
            let o = onsets(&kick, a, b);
            if o > 0 {
                k.examples
                    .push(format!("{} kick in stop {}..{}", t.n, a, b));
            }
            k.kick_in_stops.0 += o;
            k.kick_in_stops.1 += (b - a) as usize;
        }
    }
    for &(a, b) in holes.iter().filter(|h| (8..=16).contains(&(h.1 - h.0))) {
        if in_hard(a, b) && kick_here(a, b) {
            let inside: Vec<_> = kick
                .iter()
                .filter(|n| n.0 >= a as f64 && n.0 < b as f64)
                .collect();
            let every = (a..b).all(|s| {
                inside
                    .iter()
                    .any(|n| n.0 >= s as f64 && n.0 < (s + 1) as f64)
            });
            let pitches: BTreeSet<i64> = inside.iter().map(|n| n.2 as i64).collect();
            if !(every && pitches.len() >= 3) {
                k.examples.push(format!(
                    "{} barrage {}..{}: {} onsets {} pitches, {:?}",
                    t.n,
                    a,
                    b,
                    inside.len(),
                    pitches.len(),
                    (moves.iter())
                        .filter(|m| m.bar == a / 16)
                        .map(|m| (m.from, m.to, &m.how))
                        .collect::<Vec<_>>()
                ));
            }
            k.barrage.add(every && pitches.len() >= 3);
        }
    }
    for &(a, b) in rolls.iter().filter(|r| r.1 - r.0 >= 4) {
        if in_hard(a, b) && kick_here(a, b) {
            let inside: Vec<f32> = kick
                .iter()
                .filter(|n| n.0 >= a as f64 && n.0 < b as f64)
                .map(|n| n.2)
                .collect();
            k.kick_rolls
                .add(inside.len() >= 3 && inside.windows(2).all(|w| w[0] <= w[1]));
        }
    }
    let sub = notes(&of_part(&t.song, "sub"));
    let sub_here = |a: i64, b: i64| {
        t.secs
            .iter()
            .any(|s| a >= s.from && b <= s.to && sounds_in(&sub, s.from, s.to))
    };
    for &(a, b) in holes.iter().filter(|h| h.1 - h.0 <= 16) {
        if in_hard(a, b) && sub_here(a, b) {
            let o = onsets(&sub, a, b);
            if o > 0 {
                k.examples.push(format!("{} sub in hole {}..{}", t.n, a, b));
            }
            k.sub_in_holes.0 += o;
            k.sub_in_holes.1 += (b - a) as usize;
        }
    }
    for &(a, b) in &brakes {
        let into = sub.iter().any(|n| n.0 < a as f64 && n.1 > a as f64);
        if in_hard(a, b) && (into || sounds_in(&sub, a, a + 1)) {
            let before = sub
                .iter()
                .filter(|n| n.0 < a as f64)
                .map(|n| n.2)
                .next_back();
            let falls = sub.iter().any(|n| {
                n.0 >= a as f64 && n.0 < b as f64 && (n.3 < 0.0 || before.is_some_and(|p| n.2 < p))
            });
            k.sub_dives.add(falls);
        }
    }
    for who in ["lead", "upper", "held", "keys"] {
        let ns = notes(&of_part(&t.song, who));
        for &(a, b) in &brakes {
            if in_hard(a, b)
                && t.secs
                    .iter()
                    .any(|s| a >= s.from && b <= s.to && sounds_in(&ns, s.from, s.to))
            {
                k.band_in_brakes.0 += onsets(&ns, a, b);
                k.band_in_brakes.1 += (b - a) as usize;
            }
        }
    }
    let any = crate::vau::tape::edits("any", &drums)
        .unwrap()
        .replace('|', "");
    let any: Vec<char> = any.chars().collect();
    for s in t
        .secs
        .iter()
        .filter(|s| hard(&s.role) && has_tape(s.from, s.to) && sounds_in(&sub, s.from, s.to))
    {
        for i in s.from..s.to {
            if any.get(i as usize) == Some(&'.') {
                k.sub_sounds
                    .add(sub.iter().any(|n| n.0 <= i as f64 && n.1 > i as f64));
            }
        }
    }
    // Quality: the downbeat kept, the tape sounding.
    let edited = crate::vau::tape::edited(&drums).unwrap().replace('|', "");
    let edited: Vec<char> = edited.chars().collect();
    let hole_at: Vec<bool> = {
        let mut v = vec![false; any.len()];
        for (a, b) in &holes {
            for i in *a..*b {
                if let Some(x) = v.get_mut(i as usize) {
                    *x = true;
                }
            }
        }
        v
    };
    for s in t
        .secs
        .iter()
        .filter(|s| hard(&s.role) && has_tape(s.from, s.to))
    {
        for bar in (s.from / 16)..(s.to / 16) {
            if has_tape(bar * 16, bar * 16 + 16) {
                k.downbeats
                    .add(matches!(edited.get((bar * 16) as usize), Some('=' | 'X')));
            }
        }
        for i in s.from..s.to {
            k.sounds
                .add(!hole_at.get(i as usize).copied().unwrap_or(true));
        }
    }
    // Returns: full sections of one deck against the first of them.
    let mut first: BTreeMap<String, &Sec> = BTreeMap::new();
    for s in t
        .secs
        .iter()
        .filter(|s| s.role == "full" && has_tape(s.from, s.to))
    {
        let Some(reel) = reel_of(&drums, s.from, s.to) else {
            continue;
        };
        match first.get(&reel) {
            None => {
                first.insert(reel, s);
            }
            Some(f) if f.to - f.from == s.to - s.from => {
                let bars = (f.to - f.from) / 16;
                for i in 0..bars {
                    let (x, y) = (
                        bar_heads(&drums, f.from / 16 + i),
                        bar_heads(&drums, s.from / 16 + i),
                    );
                    // (Where the tape is not there at all, there is nothing to compare.)
                    // (Nor where the song's staircase is: that is another flight
                    // each time, all of it.)
                    let stairs = |bar: i64| {
                        (moves.iter()).any(|m| {
                            m.bar == bar && (m.kind == "staircase" || m.how.contains("stairs"))
                        })
                    };
                    if stairs(f.from / 16 + i) || stairs(s.from / 16 + i) {
                        continue;
                    }
                    let empty =
                        |v: &Vec<BTreeSet<String>>| v.iter().filter(|s| s.is_empty()).count();
                    if empty(&x) >= 8 || empty(&y) >= 8 {
                        continue;
                    }
                    let differ = x.iter().zip(&y).filter(|(a, b)| a != b).count();
                    let slot = match differ {
                        0 => 0,
                        1..=6 => 1,
                        7..=12 => 2,
                        _ => 3,
                    };
                    k.diffs[slot] += 1;
                    k.returns_small.add(differ <= 6);
                    k.returns_some.add((1..=6).contains(&differ));
                }
            }
            Some(_) => {}
        }
    }
    // Decks: the second full section on another tape than the first.
    let fulls: Vec<&Sec> = t
        .secs
        .iter()
        .filter(|s| s.role == "full" && s.round <= 2 && has_tape(s.from, s.to))
        .collect();
    if let [a, b] = fulls[..] {
        k.decks_turn
            .add(reel_of(&drums, a.from, a.to) != reel_of(&drums, b.from, b.to));
    }
    // Handovers.
    let any_bar = |bar: i64| {
        (0..16)
            .filter(|i| any.get((bar * 16 + i) as usize).is_some_and(|c| *c != '.'))
            .count()
    };
    type Ways<'a> = (BTreeSet<Vec<&'a str>>, usize);
    let mut ways: BTreeMap<(String, String), Ways> = BTreeMap::new();
    for s in t
        .secs
        .iter()
        .filter(|s| s.to - s.from >= 32 && has_tape(s.to - 16, s.to))
    {
        let bars: Vec<usize> = ((s.from / 16)..(s.to / 16)).map(any_bar).collect();
        let mut sorted = bars.clone();
        sorted.sort_unstable();
        let median = sorted[sorted.len() / 2];
        k.handover_busier
            .add(bars.last().copied().unwrap_or(0) > median);
        let last = s.to / 16 - 1;
        // (What a way out ends on: the rest of its bar is another each time.)
        let fill: Vec<&str> = (moves.iter())
            .filter(|m| m.bar == last)
            .max_by_key(|m| (m.to, -m.from))
            .map(|m| m.kind)
            .into_iter()
            .collect();
        let w = ways.entry((s.role.clone(), s.next.clone())).or_default();
        w.0.insert(fill);
        w.1 += 1;
    }
    for (_, (w, n)) in ways {
        if n >= 2 {
            k.handover_same.add(w.len() == 1);
        }
    }
    // Cells: the second bar of each full section, against the one before.
    let cell_of = |s: &Sec| -> Option<Vec<Move>> {
        let bar = s.from / 16 + 1;
        let ms: Vec<Move> = moves.iter().filter(|m| m.bar == bar).cloned().collect();
        (!ms.is_empty() && has_tape(s.from, s.to)).then_some(ms)
    };
    let heard: Vec<(usize, Vec<Move>)> = (t.secs.iter())
        .filter(|s| s.role == "full" && s.to - s.from >= 32)
        .filter_map(|s| cell_of(s).map(|c| (s.round, c)))
        .collect();
    for w in heard.windows(2) {
        let ((r0, a), (r1, b)) = (&w[0], &w[1]);
        if *r1 != r0 + 1 || *r1 >= 7 {
            continue;
        }
        let ok = if *r1 == 2 {
            same_cell(a, b)
        } else {
            one_turn(a, b)
        };
        k.cell_turns.add(ok);
    }
    // Builds and endings.
    for s in t
        .secs
        .iter()
        .filter(|s| s.role == "rise" && has_tape(s.to - 32, s.to))
    {
        let ms: Vec<&Move> = moves
            .iter()
            .filter(|m| m.bar * 16 >= s.to - 32 && m.bar * 16 < s.to)
            .collect();
        k.builds.add(closing(&ms, s.to / 16 - 1));
    }
    for s in t
        .secs
        .iter()
        .filter(|s| s.role == "close" && s.next == "nothing" && has_tape(s.to - 16, s.to))
    {
        let ms: Vec<&Move> = moves
            .iter()
            .filter(|m| m.bar * 16 >= s.to - 48 && m.bar * 16 < s.to)
            .collect();
        let stops = ms.last().is_some_and(|m| m.kind == "brake" && m.to == 16);
        k.unwinds
            .add(stops && shortening(&ms[..ms.len().saturating_sub(1)]));
    }
}

/// More is done in the bar that lands than in the one before it, and more
/// often.
fn closing(ms: &[&Move], last: i64) -> bool {
    let of = |bar: i64| ms.iter().filter(move |m| m.bar == bar);
    let done = |bar: i64| of(bar).map(|m| m.to - m.from).sum::<i64>();
    of(last).count() > of(last - 1).count() && done(last) >= done(last - 1).min(12)
}

/// The laps of the repeats among `ms`, in time, never longer and shorter
/// at the end.
fn shortening(ms: &[&Move]) -> bool {
    let mut laps: Vec<(i64, i64, f64)> = Vec::new();
    for m in ms {
        let Ok(n) = read("m", &m.how) else { continue };
        let Some(how) = n.first() else { continue };
        if how.head() == Some("roll") && how.list().and_then(|l| l.get(2)).map(q_of) == Some(1.0) {
            let strokes = how.list().and_then(|l| l.get(1)).map(q_of).unwrap_or(1.0);
            laps.push((m.bar, m.from, (m.to - m.from) as f64 / strokes));
        }
    }
    laps.sort_by_key(|a| (a.0, a.1));
    laps.len() >= 2
        && laps.windows(2).all(|w| w[1].2 <= w[0].2)
        && laps.last().map(|l| l.2) < laps.first().map(|l| l.2)
}

fn same_cell(a: &[Move], b: &[Move]) -> bool {
    let key = |m: &Move| (m.from, m.to, m.how.clone());
    a.iter().map(key).eq(b.iter().map(key))
}

/// `b` is `a` turned once more: moved two, mirrored in the bar, raised,
/// or cut to its first move.
fn one_turn(a: &[Move], b: &[Move]) -> bool {
    let spans = |ms: &[Move]| -> Vec<(i64, i64)> { ms.iter().map(|m| (m.from, m.to)).collect() };
    let hows = |ms: &[Move]| -> Vec<String> { ms.iter().map(|m| m.how.clone()).collect() };
    let moved = |by: i64| {
        a.iter()
            .map(|m| (m.from + by, m.to + by))
            .collect::<Vec<_>>()
    };
    let mirrored: Vec<(i64, i64)> = a.iter().map(|m| (16 - m.to, 16 - m.from)).collect();
    let same_hows = hows(a) == hows(b);
    let displaced = same_hows && (spans(b) == moved(2) || spans(b) == moved(-2));
    let retro = same_hows && spans(b) == mirrored;
    let raised = spans(a) == spans(b) && hows(a) != hows(b);
    let fragment = b.len() == 1 && a.len() > 1 && same_cell(&a[..1], b);
    displaced || retro || raised || fragment
}

fn report(b: Book, k: &Marks) -> String {
    let mut kinds = k.kinds.clone();
    kinds.sort_unstable();
    let median = |v: &[f64]| {
        let mut v = v.to_vec();
        v.sort_by(f64::total_cmp);
        v.get(v.len() / 2).copied().unwrap_or(0.0)
    };
    let share =
        |x: (usize, usize)| format!("{:.3} ({}/{})", x.0 as f64 / x.1.max(1) as f64, x.0, x.1);
    // (Each song's kinds, of the kinds a hand names, nearer its own hand
    // than the next song's.)
    let only = |h: &BTreeMap<&'static str, f64>| -> BTreeMap<&'static str, f64> {
        let named = [
            "stutter",
            "roll",
            "threes",
            "loop",
            "backwards",
            "staircase",
            "pitched",
            "smear",
            "brake",
            "gate",
            "crush",
            "cut",
            "swap",
            "barrage",
        ];
        let total: f64 = h.iter().filter(|x| named.contains(x.0)).map(|x| x.1).sum();
        (h.iter())
            .filter(|x| named.contains(x.0))
            .map(|(a, b)| (*a, b / total.max(1e-9)))
            .collect()
    };
    // (A song's first half nearer its own second half than the next
    // song's second half: its hand is its own.)
    let pairs: Vec<bool> = (1..k.halves.len())
        .map(|i| {
            let a = only(&k.halves[i - 1].0);
            l1(&a, &only(&k.halves[i - 1].1)) < l1(&a, &only(&k.halves[i].1))
        })
        .collect();
    let hand = pairs.iter().filter(|x| **x).count() as f64 / pairs.len().max(1) as f64;
    format!(
        "{b:?}: {} songs written, {} failed {:?}
  seconds a song median {:.3} mean {:.3} max {:.3} (writing the page {:.3}, playing it {:.3}, the rest scoring); page lines median {}
  M3 kinds a song median {} (min {} max {}); edits a hard bar {:.2}; lawful {}
  M1 kick onsets in stops/short cuts {}; barrages {}; under rolls {}
  M2 sub onsets in cuts {}; sub falls with brakes {}; band onsets in brakes {}; sub sounds where untouched {}
  M4 returns <=6 {}; in 1..6 {}
  M5 last bar busier {}; same way into the same {}
  M7 second full on another tape {}
  M9 cell turns {}
  M10 songs' hands apart {:.2}
  M11 songs with a nest {}
  M12 builds tightening {}; unwinding endings {}
  Q downbeats kept {}; tape sounding {}
  kinds {:?}
  return diffs 0 / 1-6 / 7-12 / more {:?}
  examples {:?}",
        k.songs,
        k.failed.len(),
        k.failed.iter().take(3).collect::<Vec<_>>(),
        median(&k.seconds),
        k.seconds.iter().sum::<f64>() / k.seconds.len().max(1) as f64,
        k.seconds.iter().copied().fold(0.0, f64::max),
        median(&k.writing),
        median(&k.playing),
        k.page_lines.get(k.page_lines.len() / 2).copied().unwrap_or(0),
        kinds.get(kinds.len() / 2).copied().unwrap_or(0),
        kinds.first().copied().unwrap_or(0),
        kinds.last().copied().unwrap_or(0),
        k.edits_a_hard_bar.0 as f64 / k.edits_a_hard_bar.1.max(1) as f64,
        k.lawful.said(),
        share(k.kick_in_stops),
        k.barrage.said(),
        k.kick_rolls.said(),
        share(k.sub_in_holes),
        k.sub_dives.said(),
        share(k.band_in_brakes),
        k.sub_sounds.said(),
        k.returns_small.said(),
        k.returns_some.said(),
        k.handover_busier.said(),
        k.handover_same.said(),
        k.decks_turn.said(),
        k.cell_turns.said(),
        hand,
        k.nests.said(),
        k.builds.said(),
        k.unwinds.said(),
        k.downbeats.said(),
        k.sounds.said(),
        k.kind_count,
        k.diffs,
        k.examples.iter().take(14).collect::<Vec<_>>(),
    )
}

fn hand_apart(k: &Marks) -> f64 {
    let only = |h: &BTreeMap<&'static str, f64>| -> BTreeMap<&'static str, f64> {
        let total: f64 = h.iter().filter(|x| *x.0 != "nest").map(|x| x.1).sum();
        (h.iter())
            .filter(|x| *x.0 != "nest")
            .map(|(a, b)| (*a, b / total.max(1e-9)))
            .collect()
    };
    let pairs: Vec<bool> = (1..k.halves.len())
        .map(|i| {
            let a = only(&k.halves[i - 1].0);
            l1(&a, &only(&k.halves[i - 1].1)) < l1(&a, &only(&k.halves[i].1))
        })
        .collect();
    pairs.iter().filter(|x| **x).count() as f64 / pairs.len().max(1) as f64
}

fn ratio(x: (usize, usize)) -> f64 {
    x.0 as f64 / x.1.max(1) as f64
}

/// The marks of the notes that the editor keeps on songs 500..559, its
/// numbers said when one is missed.
#[test]
fn the_editor_keeps_its_marks() {
    let k = measure(Book::Editor, 500..560);
    let said = report(Book::Editor, &k);
    let mut kinds = k.kinds.clone();
    kinds.sort_unstable();
    let checks = [
        ("all written", k.songs == 60),
        ("lawful", k.lawful.share() == 1.0),
        (
            "kinds a song",
            kinds.get(kinds.len() / 2).is_some_and(|x| *x >= 10),
        ),
        ("kick in stops", ratio(k.kick_in_stops) <= 0.02),
        ("barrages", k.barrage.share() >= 0.9),
        ("kick under rolls", k.kick_rolls.share() >= 0.8),
        ("sub in cuts", ratio(k.sub_in_holes) <= 0.02),
        ("sub falls with brakes", k.sub_dives.share() >= 0.8),
        ("band in brakes", ratio(k.band_in_brakes) <= 0.02),
        ("sub sounds", k.sub_sounds.share() >= 0.5),
        ("last bar busier", k.handover_busier.share() >= 0.7),
        ("same way into the same", k.handover_same.share() >= 0.75),
        ("decks turn", k.decks_turn.share() >= 0.9),
        ("cells", k.cell_turns.share() >= 0.9),
        // (A song about a staircase has one on each landing of another.)
        ("nests", (0.05..=0.7).contains(&k.nests.share())),
        ("builds", k.builds.share() >= 0.6),
        ("unwinds", k.unwinds.share() >= 0.6),
        ("downbeats", k.downbeats.share() >= 0.85),
        ("tape sounds", k.sounds.share() >= 0.7),
        (
            "returns changed a little",
            k.returns_some.share() >= 0.7 && k.returns_small.share() >= 0.85,
        ),
    ];
    let missed: Vec<&str> = checks.iter().filter(|c| !c.1).map(|c| c.0).collect();
    assert!(missed.is_empty(), "missed {missed:?}\n{said}");
}

/// The same marks are missed by an editor as busy as this one that cuts
/// anywhere and has nobody listen: the marks see what they claim to.
#[test]
fn a_random_editor_misses_them() {
    let k = measure(Book::Control, 500..560);
    let said = report(Book::Control, &k);
    let checks = [
        ("lawful", k.lawful.share() < 0.8),
        ("kick in stops", ratio(k.kick_in_stops) > 0.1),
        ("barrages", k.barrage.share() < 0.5),
        ("sub falls with brakes", k.sub_dives.share() < 0.5),
        ("band in brakes", ratio(k.band_in_brakes) > 0.1),
        ("same way into the same", k.handover_same.share() < 0.5),
        ("cells", k.cell_turns.share() < 0.1),
        ("builds", k.builds.share() < 0.3),
        ("unwinds", k.unwinds.share() < 0.3),
    ];
    let kept: Vec<&str> = checks.iter().filter(|c| !c.1).map(|c| c.0).collect();
    assert!(kept.is_empty(), "the control kept {kept:?}\n{said}");
}

/// Numbers for the notes: the hand, the cost of each part, the returns.
/// They print and pass.
#[test]
#[ignore]
fn numbers_for_the_notes() {
    for b in [Book::Editor, Book::OneHand, Book::CutsOnly, Book::Plain] {
        let k = measure(b, 500..560);
        println!("{}\n  hand apart {:.2}", report(b, &k), hand_apart(&k));
    }
}

#[test]
fn scratch_five_o_two() {
    let mut out = Vec::new();
    let (a, b) = (trial_song(Book::Editor, 502).unwrap(), trial_song(Book::Plain, 502).unwrap());
    for (name, s) in [("EDITED", &a), ("PLAIN", &b)] {
        let end = s.song.music.len.0.to_f64();
        out.push(format!("{name} 502 key {} {:?} end {end}", s.song.key, s.song.mode));
        for x in notes(&of_part(&s.song, "lead")).iter().filter(|x| x.0 > 16.0 * (end - 12.0)) {
            out.push(format!("{name} 502 {x:?}"));
        }
    }
    let page = page_of(&trial(Book::Editor), 502).unwrap();
    out.push(page);
    panic!("{}", out.join("\n"));
}

#[test]
fn scratch_five_o_five() {
    let mut out = Vec::new();
    for n in 500..540u64 {
        let (a, b) = (trial_song(Book::Editor, n).unwrap(), trial_song(Book::Plain, n).unwrap());
        let chords: Vec<(f64, f64, i32, u16)> = (a.song.music.events.iter())
            .filter_map(|e| match &e.what {
                What::Stands(c) => { let f = e.at.to_f64() * 16.0; Some((f, f + e.len.to_f64() * 16.0, c.root, c.tones)) }
                _ => None,
            }).collect();
        for who in ["sub", "growl", "lead", "upper", "held", "keys"] {
            let line = notes(&of_part(&b.song, who));
            let plain: BTreeSet<i64> = line.iter().map(|x| x.2 as i64).collect();
            let scale = a.song.mode.pitch_classes(a.song.key);
            for x in notes(&of_part(&a.song, who)) {
                let p = x.2 as i64;
                let near = plain.iter().any(|q| (0..=6).contains(&(p - q)));
                let stepped = scale & 1 << p.rem_euclid(12) != 0;
                if plain.contains(&p) || stepped && near { continue; }
                let c = chords.iter().find(|c| c.0 <= x.0 && x.0 < c.1);
                let around: Vec<_> = line.iter().filter(|l| l.0 < x.1 + 8.0 && l.1 > x.0 - 8.0).map(|l| (l.0, l.1, l.2)).collect();
                let reads: Vec<String> = (a.song.music.events.iter()).filter(|e| e.part.as_deref() == Some("break") && e.at.to_f64() * 16.0 <= x.0 && (e.at.to_f64() + e.len.to_f64()) * 16.0 > x.0)
                    .filter_map(|e| match &e.what { What::Read(r) => Some(r.said().chars().take(90).collect()), _ => None }).collect();
                out.push(format!("FAR {n} {who} {x:?} key {} {:?} chord {c:?} plain near {around:?} line {plain:?} tape {reads:?}", a.song.key, a.song.mode));
            }
        }
    }
    panic!("{}", out.join("\n"));
}
