//! Every edit of the language does something to what it is an edit of: one
//! that silently does nothing is named here, and so is a new one nobody asks.

use super::super::super::books::shelf;
use super::super::super::metre::fitted;
use super::super::super::piece_of;
use super::super::super::prims::written_out;
use super::super::super::read::{Node, page, read};
use std::collections::BTreeSet;

/// What there is to edit.
const TUNE: &str = "(seq (tune (1 1) (2 1) (3 1) (5 1)) (tune (5 2) (4 2)) \
                    (tune (3 1) (4 1) (5 2)) (tune (2 1) (1 3)))";
const BAR: &str = "(tune (1 1) (2 1) (3 1) (5 1))";
const BEAT: &str = "(grid (kick \"X-----X---------\") (snare \"----X--X--------\") \
                    (hats (join \"x---\" \"x---\" \"x---\" \"x---\")))";
const LINE: &str = "(pulse \"X---X-----------\" (roots (low way)))";
const RIFF: &str = "(join \"X..\" \"XX...\" \"X.\")";
const STEPS: &str = "\"X-----X--x------\"";
const RATES: &str = "(rates 1 1 2 4 (3 1/2) 0 -)";
const SHAPE: &str = "(shape 0.6 1 1.6 - (1.6 0.6))";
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
    ("(strokes-by 'add 1)", STEPS),
    ("turned-round", RATES),
    ("(traded 3 4)", RATES),
    ("(said-twice 2)", RATES),
    ("(piece-at 4 8)", RATES),
    ("(without 1)", RATES),
    ("(and-a 3)", RATES),
    ("(lifted 3)", STEPS),
    ("fuller", STEPS),
    ("emptier", STEPS),
    ("mirrored", STEPS),
    ("turned-round", STEPS),
    ("holes", STEPS),
    ("landed", "\"----X--X--X-----\""),
    ("(as (quote (tune (1 4))))", TUNE),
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
    ("wider", SHAPE),
    ("narrower", SHAPE),
    ("(shape-spread 2)", SHAPE),
    ("turned-round", SHAPE),
    ("(traded 1 3)", SHAPE),
    ("(said-twice 2)", SHAPE),
    ("(harmonised theme 2)", CHORDS),
    ("(harmonised-in-triads theme 2)", CHORDS),
    ("(harmonised-closely theme 2)", CHORDS),
    ("(dread theme 2)", CHORDS),
    ("(harmonised-over 2 theme 2)", CHORDS),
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
    ("turned-round", CUT),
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
    (
        "(and-another (these (in-bar 2 (stuttered 2)) (flipped 2)))",
        RULE,
    ),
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

/// Asked where there is a past to go back to, or a player to listen to: in
/// `rewriting`.
const ELSEWHERE: [&str; 2] = ["as-before", "accident"];

/// A page with a phrase that is edited, and what the lead plays on it.
fn page_of(edit: &str, of: &str, meter: &str, lead: &str) -> String {
    format!(
        "(use \"forms\")
         (phrase way (chords (1 1) (4 1) (6 1) (5 1)))
         (phrase theme (seq (tune (1 2) (3 2)) (tune (5 4)) (tune (4 1) (2 3)) (tune (1 4))))
         (phrase other (seq (tune (5 4)) (tune (1 4)) (tune (5 4)) (tune (1 4))))
         (phrase groove (grid (kick \"X-------X-------\")))
         (phrase run {CUT})
         (phrase blades (then (stuttered 2) (rolled 4)))
         (phrase guests (then (keys (loop (arp 1 way)))))
         (phrase it {of})
         (song t (bpm 120) (meter {meter}) (key d minor) (players (lead cello))
           (section 8 full (lead (loop {lead})) (rewrite it {edit})))"
    )
}

/// A phrase that nobody plays, on a page fitted to its metre, and what an edit
/// makes of it.
fn made(edit: &str, of: &str, meter: &str) -> Result<(String, String), String> {
    let text = page_of(edit, of, meter, "(rest 32)");
    let trees = fitted(read("page", &text).unwrap());
    let it = |t: &&Node| t.list().unwrap()[1].word() == Some("it");
    let was = written_out(&trees.iter().find(it).unwrap().list().unwrap()[2]).to_string();
    let p = piece_of("test", 0, page(&trees))?;
    let step = p.steps.iter().find(|s| s.said.starts_with("(rewrite it"));
    step.map(|s| (was, s.wrote.clone()))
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
    // (A bar of three or of seven eighths is fitted, and has notes with no
    // length written; a page may have them in four as well.)
    let short = |of: &str| {
        of.replace(" 1)", ")")
            .replace("(3)", "3")
            .replace("(-)", "-")
    };
    for meter in ["1", "3/4", "7/8"] {
        for (edit, of) in EDITS {
            let mut all = vec![(*of).to_owned()];
            if of.contains("(tune") {
                all.push(short(of));
            }
            for of in all {
                match made(edit, &of, meter) {
                    Ok((was, now)) if now == was => {
                        wrong.push(format!("in {meter}, {edit} does nothing to {of}"));
                    }
                    Ok(_) => {}
                    Err(e) => wrong.push(format!("in {meter}, {edit} of {of}: {e}")),
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{}: {wrong:#?}", wrong.len());
    // (And one that does nothing is seen to.)
    let (was, now) = made("(moved 0)", "(tune 1 2 (3 1) 5)", "1").unwrap();
    assert_eq!((was.as_str(), now.as_str()), (BAR, BAR));
}

/// What is said of it bare is what is said of it written out, and home is what
/// the page says.
#[test]
fn a_note_alone_lasts_a_beat_for_an_edit_too() {
    let bare = "(tune 1 (2) (3 hard) - (5 2) 4)";
    let out = "(tune (1 1) (2 1) (3 1 hard) (- 1) (5 2) (4 1))";
    for (edit, _) in EDITS.iter().filter(|e| e.1 == BAR) {
        assert_eq!(made(edit, bare, "1"), made(edit, out, "1"), "{edit}");
    }
    let (_, home) = made("(moved 1) as-written", bare, "1").unwrap();
    assert_eq!(home, bare);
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

/// In a bar of three and in one of seven eighths too, every note an edit has
/// made is played, and lit while it is.
#[test]
fn every_note_an_edit_makes_is_heard_in_any_metre() {
    let mut wrong = Vec::new();
    let tunes = |of: &str| of.contains("(tune") && !of.contains("section");
    for meter in ["1", "3/4", "7/8"] {
        for (edit, of) in EDITS.iter().filter(|e| tunes(e.1)) {
            let text = page_of(edit, of, meter, "(free it)");
            let trees = fitted(read("page", &text).unwrap());
            let p = match piece_of("test", 0, page(&trees)) {
                Ok(p) => p,
                Err(e) => {
                    wrong.push(format!("in {meter}, {edit}: {e}"));
                    continue;
                }
            };
            let made = p.versions.iter().position(|v| v.phrase == "it").unwrap();
            let lit: BTreeSet<(u32, u32)> = (p.lit.iter())
                .filter(|l| l.version == Some(made as u32) && l.to > l.from)
                .map(|l| (l.line, l.col))
                .collect();
            let text = &p.versions[made].text;
            let mut notes = Vec::new();
            sung(&read("v", text).unwrap()[0], &mut notes);
            assert!(!notes.is_empty(), "{edit}: {text}");
            for n in notes {
                if !lit.contains(&(n.at.line, n.at.col)) {
                    wrong.push(format!("in {meter}, {edit}: {n} of {text} is never heard"));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{}: {wrong:#?}", wrong.len());
}

/// The notes of the tunes in it, but rests.
fn sung(n: &Node, out: &mut Vec<Node>) {
    let l = n.list().unwrap_or_default();
    if n.head() == Some("tune") {
        let rest = |x: &&Node| x.head().or(x.word()) != Some("-");
        out.extend(l.iter().skip(1).filter(rest).cloned());
        return;
    }
    l.iter().for_each(|x| sung(x, out));
}

/// A page may call its phrases what it likes, also what an operator of its
/// books is called: every edit does what it does, though each such name is
/// taken at once.
#[test]
fn a_phrase_takes_no_operator_from_a_book() {
    let mut taken = String::new();
    let mut many = 0;
    for book in ["rewriting", "forms"] {
        for op in read(book, &shelf(book).unwrap()).unwrap() {
            let ours = |n: &str| {
                [
                    "way", "theme", "other", "groove", "run", "blades", "guests", "it",
                ]
                .contains(&n)
            };
            if let Some([head, name, ..]) = op.list()
                && head.word() == Some("op")
                && let Some(name) = name.word().filter(|n| !ours(n))
            {
                taken += &format!("(phrase {name} (tune (1 4)))");
                many += 1;
            }
        }
    }
    assert!(many > 60, "{many}");
    let mut wrong = Vec::new();
    for (edit, of) in EDITS {
        let text = page_of(edit, of, "1", "(rest 32)");
        let of_page = |text: &str| -> Result<String, String> {
            let p = piece_of("test", 0, page(&read("page", text).unwrap()))?;
            let v = p.versions.iter().find(|v| v.phrase == "it");
            v.map(|v| v.text.clone()).ok_or_else(|| "no version".into())
        };
        let was = of_page(&text).unwrap();
        let use_it = "(use \"forms\")";
        assert!(text.contains(use_it));
        match of_page(&text.replacen(use_it, &format!("{use_it} {taken}"), 1)) {
            Ok(now) if now == was => {}
            Ok(now) => wrong.push(format!("{edit}: {was} is now {now}")),
            Err(e) => wrong.push(format!("{edit}: {e}")),
        }
    }
    assert!(
        wrong.is_empty(),
        "{} of {}: {wrong:#?}",
        wrong.len(),
        EDITS.len()
    );
}

/// What the engine has not is refused on the page, where it stands, with what
/// there is; and the ends themselves are played.
#[test]
fn what_the_engine_cannot_play_is_refused_on_the_page() {
    let page_with = |set: &str, lead: &str, line: &str| {
        format!(
            "(song t {set} (key d minor) (players (lead viola {lead}) (wub wobble) (wind noise))
               (section 4 full {line}))"
        )
    };
    let (set, line) = ("(bpm 120)", "(lead (loop (tune (1 4))))");
    let bent = |by: &str| format!("(wub (loop (low (low (tune (1 4 (bend {by})))))))");
    for (text, at, said) in [
        (
            page_with("(bpm 120) (hall 2 2.1)", "", line),
            "2.1",
            "0.1 to 2 times",
        ),
        (
            page_with("(bpm 120) (hall 31 1)", "", line),
            "31",
            "0.1 to 30 seconds",
        ),
        (page_with("(bpm 401)", "", line), "401", "20 to 400 beats"),
        (
            page_with("(bpm 120) (press 3 1.5)", "", line),
            "1.5",
            "0 to 1",
        ),
        (page_with(set, "(level 60)", line), "60", "lead's level is"),
        (page_with(set, "(room 25)", line), "25", "-96 to 24 dB"),
        (page_with(set, "(echo -97)", line), "-97", "-96 to 24 dB"),
        (
            page_with(set, "", &bent("25")),
            "25",
            "-24 to 24 half steps",
        ),
        (
            page_with(set, "", "(wind (rise 0))"),
            "(rise 0)",
            "lasts no time",
        ),
    ] {
        let said_so = piece_of("test", 0, text.clone()).err().unwrap_or_default();
        assert!(said_so.contains(said), "{text}: {said_so}");
        // (Where it stands: `test 0: page:LINE:COLUMN: ...`.)
        let place: Vec<usize> = said_so
            .split(':')
            .filter_map(|x| x.trim().parse().ok())
            .collect();
        let there = text
            .lines()
            .nth(place[0] - 1)
            .unwrap()
            .get(place[1] - 1..)
            .unwrap();
        assert!(there.starts_with(at), "{said_so}: {there}");
    }
    // An instrument bends as far as it can, and is refused by name beyond.
    for (who, far) in [
        ("horn", 2_i32),
        ("flute", 2),
        ("vibes", 12),
        ("choir", 12),
        ("oud", 12),
        ("viola", 24),
    ] {
        for by in [far, -far, far + 1, -far - 1] {
            let line = format!("(lead (loop (tune (1 4 (bend {by})))))");
            let text = page_with(set, "", &line).replace("(lead viola )", &format!("(lead {who})"));
            assert!(text.contains(who), "{text}");
            match piece_of("test", 0, text) {
                Ok(p) => {
                    assert!(by.abs() <= far, "{who} bends by {by}");
                    crate::pattern::lower::lower(&p.score)
                        .unwrap_or_else(|e| panic!("{who} {by}: {e}"));
                }
                Err(e) => {
                    assert!(
                        by.abs() > far && e.contains("half steps"),
                        "{who} {by}: {e}"
                    );
                    assert!(e.contains("page:"), "{e}");
                }
            }
        }
    }
    for text in [
        page_with("(bpm 120) (hall 30 2) (press 24 1)", "", line),
        page_with("(bpm 400) (hall 0.1 0.1)", "(room 24) (echo -96)", line),
        page_with("(bpm 20)", "", &bent("-24")),
        page_with(set, "", &bent("24")),
    ] {
        let p = piece_of("test", 0, text.clone()).unwrap_or_else(|e| panic!("{text}: {e}"));
        crate::pattern::lower::lower(&p.score).unwrap_or_else(|e| panic!("{text}: {e}"));
    }
}

/// And a phrase that is an edit itself is still that one, whatever its name.
#[test]
fn a_rule_may_be_called_what_an_edit_is_called() {
    let of = |phrases: &str, edit: &str| -> String {
        let text = page_of(edit, BAR, "1", "(rest 32)");
        let use_it = "(use \"forms\")";
        let text = text.replacen(use_it, &format!("{use_it} {phrases}"), 1);
        let p = piece_of("test", 0, page(&read("page", &text).unwrap())).unwrap();
        let v = p.versions.iter().find(|v| v.phrase == "it");
        v.unwrap().text.clone()
    };
    let up = of("", "(moved 1)");
    assert_ne!(up, of("", "mirrored"));
    assert_eq!(of("(phrase mirrored (moved 1))", "mirrored"), up);
    assert_eq!(of("(phrase mirrored (then (moved 1)))", "mirrored"), up);
    assert_eq!(
        of("(phrase mirrored (tune (1 4)))", "mirrored"),
        of("", "mirrored")
    );
}

/// A phrase that is only another's name is edited as that one is, and leaves
/// it alone.
#[test]
fn a_name_for_strokes_is_edited_as_strokes() {
    let text = page_of("fuller", "stumble", "1", "(rest 32)").replacen(
        "(use \"forms\")",
        "(use \"forms\") (phrase stumble \"X-----X--x------\")",
        1,
    );
    let p = piece_of("test", 0, page(&read("page", &text).unwrap())).unwrap();
    let of = |name: &str| p.versions.iter().filter(|v| v.phrase == name).count();
    assert_eq!((of("it"), of("stumble")), (1, 0));
    let text = page_of("fuller", STEPS, "1", "(rest 32)");
    let own = piece_of("test", 0, page(&read("page", &text).unwrap())).unwrap();
    assert_eq!(p.versions[0].text, own.versions[0].text);
}

/// Asked besides [`EDITS`] of what each edit makes: with other numbers.
const BESIDES: &[(&str, &str)] = &[
    ("(harmonised-over 1 theme 4)", CHORDS),
    ("(harmonised-over 4 theme 3)", CHORDS),
    ("(dread theme 5)", CHORDS),
    ("(kicked-like theme)", BEAT),
    ("(late-by 3/2)", TUNE),
];

/// What each edit makes of three drawn tunes, held against `edits.txt`, a line
/// for each. Songs were drawn with these: whoever changes what an edit makes
/// changes its line there and says so; who only writes one anew changes none.
/// (A kick once moved in 33 songs, and every other test had passed.)
#[test]
fn every_edit_makes_what_it_made() {
    const LONG: [&[&str]; 8] = [
        &["1", "1", "1", "1"],
        &["2", "2"],
        &["3/2", "1/2", "2"],
        &["1/2", "1/2", "1", "2"],
        &["4"],
        &["1", "1/4", "3/4", "2"],
        &["3", "1"],
        &["3/4", "3/4", "1/2", "1", "1"],
    ];
    let mut state = 77_u64;
    let mut roll = |n: u64| {
        state = state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1);
        (state >> 33) % n
    };
    let mut tune = || -> String {
        let mut bars = Vec::new();
        for _ in 0..4 {
            let long = LONG[roll(8) as usize];
            let notes: Vec<String> = (long.iter())
                .map(|b| match roll(12) {
                    0 => format!("(- {b})"),
                    1 => format!("(^5 {b})"),
                    d => {
                        let hard = if roll(6) == 0 { " hard" } else { "" };
                        format!("({} {b}{hard})", d as i64 - 3)
                    }
                })
                .collect();
            // (Chords are found by a bar's degrees: each has one.)
            let mut notes = notes;
            if !notes
                .iter()
                .any(|n| n[1..].starts_with(|c: char| c.is_ascii_digit()))
            {
                notes[0] = format!("(1 {})", long[0]);
            }
            bars.push(format!("(tune {})", notes.join(" ")));
        }
        format!("(seq {})", bars.join(" "))
    };
    let mut now = Vec::new();
    for round in 0..3 {
        let (theme, other) = (tune(), tune());
        for (edit, of) in EDITS.iter().chain(BESIDES) {
            for meter in if round == 0 {
                &["1", "3/4"][..]
            } else {
                &["1"]
            } {
                let of = if *of == TUNE { &other } else { *of };
                let text = page_of(edit, of, meter, "(rest 32)");
                let i = text.find("(phrase theme ").unwrap();
                let j = i + text[i..].find('\n').unwrap();
                let text = format!("{}(phrase theme {theme}){}", &text[..i], &text[j..]);
                let said = match piece_of("test", 0, page(&fitted(read("page", &text).unwrap()))) {
                    Ok(p) => {
                        let made = p.versions.iter().find(|v| v.phrase == "it");
                        let words = made.map(|v| v.text.split_whitespace().collect::<Vec<_>>());
                        words.unwrap_or_default().join(" ")
                    }
                    Err(e) => panic!("{round} in {meter}: {edit} is refused: {e}"),
                };
                now.push(format!("{round} in {meter}: {edit} => {said}"));
            }
        }
    }
    let was: Vec<&str> = include_str!("edits.txt").lines().collect();
    let gone = was
        .iter()
        .filter(|l| !now.iter().any(|n| n == *l))
        .map(|l| format!("- {l}"));
    let new = now
        .iter()
        .filter(|l| !was.contains(&l.as_str()))
        .map(|l| format!("+ {l}"));
    let apart: Vec<String> = gone.chain(new).collect();
    assert!(
        apart.is_empty(),
        "edits.txt has other lines:\n{}",
        apart.join("\n")
    );
    assert_eq!(was.len(), now.len());
}
