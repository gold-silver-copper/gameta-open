//! Every edit of the language does something to what it is an edit of: one
//! that silently does nothing is named here, and so is a new one nobody asks.

use super::super::super::books::shelf;
use super::super::super::piece_of;
use super::super::super::read::{Node, read};
use std::collections::BTreeSet;

/// What there is to edit.
const TUNE: &str = "(seq (tune (1 1) (2 1) (3 1) (5 1)) (tune (5 2) (4 2)) \
                    (tune (3 1) (4 1) (5 2)) (tune (2 1) (1 3)))";
const BAR: &str = "(tune (1 1) (2 1) (3 1) (5 1))";
const BEAT: &str = "(grid (kick \"X-----X---------\") (snare \"----X--X--------\") \
                    (hats (join \"x---\" \"x---\" \"x---\" \"x---\")))";
const LINE: &str = "(pulse \"X---X-----------\" (roots (low way)))";
const RIFF: &str = "(join \"X..\" \"XX...\" \"X.\")";
const CUT: &str = "(razor groove \"abcd\" \"efgh\" \"ijkl\" \"mnop\")";
const BREAK: &str = "(seq run run run run)";
const CHORDS: &str = "(chords (1 1) (4 1) (6 1) (5 1))";
const RULE: &str = "(then (in-bar 2 (stuttered 2)) (in-bar 3 (rolled 4)))";
const SCENE: &str = "(section 8 full 0.6 (over way) (drums (loop groove)) (lead (loop theme)))";
const HALVED: &str = "(section 8 full 0.6 (drums (half-time (seq (loop groove)))) (lead theme))";

/// Each edit as it is said, and what it is done to.
const EDITS: &[(&str, &str)] = &[
    ("(strokes-by 'add 1)", LINE),
    ("(strokes-by 'turn 1)", BEAT),
    ("(lifted 1)", TUNE),
    ("(lifted 1)", BAR),
    ("(lifted 3)", LINE),
    ("(moved 1)", TUNE),
    ("(moved -2)", BAR),
    ("(moved-by 1)", TUNE),
    ("crowned", TUNE),
    ("crowned", BEAT),
    ("mirrored", TUNE),
    ("mirrored", LINE),
    ("fuller", TUNE),
    ("fuller", LINE),
    ("emptier", TUNE),
    ("emptier", LINE),
    ("turned-round", TUNE),
    ("turned-round", BAR),
    ("turned-round", RIFF),
    ("turned-round", RULE),
    ("bare", TUNE),
    ("quicker", "(arp 1 way)"),
    ("(in-bar 2 mirrored)", TUNE),
    ("(climbing 1)", TUNE),
    ("replied", TUNE),
    ("(back-to other)", TUNE),
    ("(home-in 2 other)", TUNE),
    ("(harmonised theme 2)", CHORDS),
    ("brought-home", CHORDS),
    ("homeward", CHORDS),
    ("(against way)", TUNE),
    ("(struck-like theme)", LINE),
    ("(kicked-like theme)", BEAT),
    ("(kicked-as '(tune (1 1) (2 3)))", BEAT),
    ("(in-line hats (rolled 2))", BEAT),
    ("(the-rhythm-of theme)", RIFF),
    ("half-timed", BEAT),
    ("full-timed", BEAT),
    ("(filled 1)", BEAT),
    ("(snared \"X---\")", BEAT),
    ("(piece-at 2 \"aaaa\")", CUT),
    ("(stuttered 3)", CUT),
    ("(flipped 2)", CUT),
    ("(hiccuped 2)", CUT),
    ("(rolled 4)", CUT),
    ("(stopped 4)", CUT),
    ("(traded 2 3)", CUT),
    ("(said-twice 1)", RIFF),
    ("(without 2)", RIFF),
    ("(and-a \"X.\")", RIFF),
    ("(and-then crowned)", RULE),
    ("moved-on", RULE),
    ("(given-to lead upper)", SCENE),
    ("(window 0 2)", BAR),
    ("(paced 2)", BAR),
    ("augmented", TUNE),
    ("diminished", TUNE),
    ("inverted", TUNE),
    ("inverted", BAR),
    ("(turned-about 1)", BAR),
    ("retrograde", TUNE),
    ("retrograde", BAR),
    ("last-first", TUNE),
    ("(late-by 1)", TUNE),
    ("(on-roots way)", TUNE),
    ("holes", RIFF),
    ("(anew (moved 0) (moved 1))", TUNE),
    ("longer", SCENE),
    ("shorter", SCENE),
    ("(form-heated 0.8)", SCENE),
    ("(form-of 4 'quiet 0.3)", SCENE),
    ("(hotter 0.1)", SCENE),
    ("(cooler 0.1)", SCENE),
    ("(hotter-with-time 0.3 0.9)", SCENE),
    ("the-finale", SCENE),
    ("(as-a still)", SCENE),
    ("(joined-by (upper (loop theme)))", SCENE),
    ("(left-by drums)", SCENE),
    ("(half-paced drums)", SCENE),
    ("(full-paced drums)", HALVED),
    ("(welcoming guests)", SCENE),
    ("let-go", SCENE),
    ("(recut blades)", BREAK),
];

/// What takes an expression last and is no edit: a question about it.
const QUESTIONS: [&str; 6] = [
    "tuneful",
    "barred",
    "strokes-of",
    "form-bars",
    "form-heat",
    "form-players",
];

/// Asked where there is a past to go back to: in `rewriting`.
const ELSEWHERE: [&str; 1] = ["as-before"];

/// What an edit makes of a phrase that nobody plays.
fn made(edit: &str, of: &str) -> Result<String, String> {
    let page = format!(
        "(use \"forms\")
         (phrase way (chords (1 1) (4 1) (6 1) (5 1)))
         (phrase theme (seq (tune (1 2) (3 2)) (tune (5 4)) (tune (4 1) (2 3)) (tune (1 4))))
         (phrase other (seq (tune (5 4)) (tune (1 4)) (tune (5 4)) (tune (1 4))))
         (phrase groove (grid (kick \"X-------X-------\")))
         (phrase run {CUT})
         (phrase blades (then (stuttered 2) (rolled 4)))
         (phrase guests (then (keys (loop (arp 1 way)))))
         (phrase it {of})
         (song t (bpm 120) (key d minor) (players (lead cello))
           (section 4 full (lead (rest 16)) (rewrite it {edit})))"
    );
    let p = piece_of("test", 0, page)?;
    let step = p.steps.iter().find(|s| s.said.starts_with("(rewrite it"));
    step.map(|s| s.wrote.clone())
        .ok_or_else(|| "the page is not told".into())
}

/// The operators of a book that take what they are done to last, as an edit
/// does: `(op name (... m) here ...)`.
fn taking_one(book: &str) -> Vec<String> {
    let trees = read(book, &shelf(book).unwrap()).unwrap();
    let of = |t: &Node| -> Option<String> {
        let l = t.list().filter(|_| t.head() == Some("op"))?;
        let last = l.get(2)?.list()?.last()?.to_string();
        matches!(&*last, "m" | "...tries").then(|| l[1].to_string())
    };
    trees.iter().filter_map(of).collect()
}

#[test]
fn every_edit_changes_what_it_is_done_to() {
    let mut wrong = Vec::new();
    for (edit, of) in EDITS {
        let was = read("t", of).unwrap()[0].to_string();
        match made(edit, of) {
            Ok(now) if now == was => wrong.push(format!("{edit} does nothing to {of}")),
            Ok(_) => {}
            Err(e) => wrong.push(format!("{edit} of {of}: {e}")),
        }
    }
    assert!(wrong.is_empty(), "{}: {wrong:#?}", wrong.len());
    // (And one that does nothing is seen to.)
    assert_eq!(made("(moved 0)", BAR).unwrap(), BAR);
}

#[test]
fn every_edit_there_is_is_asked() {
    let asked: BTreeSet<String> = (EDITS.iter())
        .map(|(e, _)| read("t", e).unwrap()[0].clone())
        .map(|e| e.head().map_or_else(|| e.to_string(), str::to_owned))
        .collect();
    let known = |name: &String| {
        asked.contains(name)
            || QUESTIONS.contains(&name.as_str())
            || ELSEWHERE.contains(&name.as_str())
    };
    let new: Vec<String> = (["rewriting", "forms"].iter())
        .flat_map(|b| taking_one(b))
        .filter(|name| !known(name))
        .collect();
    assert!(
        new.is_empty(),
        "say in EDITS what these are done to: {new:?}"
    );
}
