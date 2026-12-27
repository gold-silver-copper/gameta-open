//! Songs that rewrite their own phrases as they go.

mod edits;
mod shapes;
mod wobble;

use super::super::books::shelf;
use super::super::music::What;
use super::super::play::Song;
use super::super::read::Fault;
use super::super::read::{Node, page, read};
use super::super::{Lit, Piece, Sound, facts, piece_of, song};

const TUNE: &str = "(phrase theme (tune (1 1) (2 1) (3 1) (4 1)))";

fn text(before: &str, sections: &str) -> String {
    format!(
        "(use \"rewriting\") {before} (song t (bpm 120) (key d minor) \
         (players (lead cello) (drums tight-kit) (deck tape-deck)) {sections})"
    )
}

fn write(before: &str, sections: &str) -> Result<Song, Fault> {
    song("page", &text(before, sections), shelf)
}

/// The same as a listener has it, its page laid out.
fn shown(before: &str, sections: &str) -> Piece {
    let page = page(&read("page", &text(before, sections)).unwrap());
    piece_of("test", 0, page).unwrap()
}

/// What opens at a line and column of a text.
fn opens(text: &str, line: u32, col: u32) -> Node {
    fn at(n: &Node, line: u32, col: u32) -> Option<Node> {
        if (n.at.line, n.at.col) == (line, col) {
            return Some(n.clone());
        }
        n.list()?.iter().find_map(|x| at(x, line, col))
    }
    let trees = read("t", text).unwrap();
    let found = trees.iter().find_map(|t| at(t, line, col));
    found.unwrap_or_else(|| panic!("nothing opens at {line}:{col} of\n{text}"))
}

/// What is lit there, in the text it is lit in.
fn lit(p: &Piece, l: &Lit) -> String {
    let text = l.version.map_or(&p.page, |v| &p.versions[v as usize].text);
    opens(text, l.line, l.col).to_string()
}

/// Every note sung, and what is lit for just as long as it sounds: the
/// version and the expression.
fn sung(p: &Piece) -> Vec<(f32, Option<u32>, String)> {
    let mut out = Vec::new();
    for b in &p.beats {
        let Sound::Note(pitch) = b.what else { continue };
        // (A quarter each: what is lit longer is what the note is in.)
        let own: Vec<&Lit> = (p.lit.iter())
            .filter(|l| (l.from - b.at).abs() < 1e-9 && l.to - l.from < 0.26)
            .collect();
        assert_eq!(own.len(), 1, "bar {}: {own:?}", b.at);
        out.push((pitch, own[0].version, lit(p, own[0])));
    }
    out
}

#[test]
fn a_note_of_a_version_is_lit_where_it_stands_in_it() {
    let p = shown(
        TUNE,
        "(section 1 full (lead theme))
         (section 1 full (rewrite theme (lifted 1)) (lead theme))
         (section 1 full (lead theme))
         (section 1 full (rewrite theme turned-round) (lead theme))",
    );
    let note = |pitch, v, said: &str| (pitch, v, said.to_owned());
    assert_eq!(
        sung(&p),
        [
            note(62.0, None, "(1 1)"),
            note(64.0, None, "(2 1)"),
            note(65.0, None, "(3 1)"),
            note(67.0, None, "(4 1)"),
            note(62.0, Some(0), "(1 1)"),
            note(64.0, Some(0), "(2 1)"),
            note(67.0, Some(0), "(4 1)"),
            note(69.0, Some(0), "(5 1)"),
            note(62.0, Some(0), "(1 1)"),
            note(64.0, Some(0), "(2 1)"),
            note(67.0, Some(0), "(4 1)"),
            note(69.0, Some(0), "(5 1)"),
            note(64.0, Some(1), "(2 1)"),
            note(67.0, Some(1), "(4 1)"),
            note(69.0, Some(1), "(5 1)"),
            note(62.0, Some(1), "(1 1)"),
        ]
    );
    let of = |v: usize| {
        let v = &p.versions[v];
        (v.phrase.as_str(), v.from, v.text.as_str())
    };
    assert_eq!(of(0), ("theme", 1.0, "(tune (1 1) (2 1) (4 1) (5 1))"));
    assert_eq!(of(1), ("theme", 3.0, "(tune (2 1) (4 1) (5 1) (1 1))"));
    assert_eq!(p.versions.len(), 2);
    for v in &p.versions {
        assert_eq!(
            opens(&p.page, v.line, v.col).to_string(),
            "(tune (1 1) (2 1) (3 1) (4 1))"
        );
        assert_eq!(v.within, None);
        assert_eq!(opens(&p.page, v.by.0, v.by.1).to_string(), v.said);
    }
}

#[test]
fn a_version_said_by_another_phrase_is_lit_in_its_own_text() {
    let p = shown(
        &format!("{TUNE} (phrase twice (seq theme theme))"),
        "(section 2 full (rewrite theme turned-round) (lead twice))",
    );
    let all = sung(&p);
    assert_eq!(all.len(), 8);
    assert!(all.iter().all(|(_, v, _)| *v == Some(0)), "{all:?}");
    let said: Vec<&str> = all.iter().map(|n| n.2.as_str()).collect();
    assert_eq!(said[..4], ["(2 1)", "(3 1)", "(4 1)", "(1 1)"]);
    assert_eq!(said[..4], said[4..]);
    // (The phrase it is said by is on the page still.)
    let on_page = |l: &&Lit| l.version.is_none() && lit(&p, l) == "(seq theme theme)";
    assert!(p.lit.iter().any(|l| on_page(&l)));
}

#[test]
fn a_rule_has_versions_too_and_they_are_in_time() {
    let p = shown(
        &format!("{TUNE} (phrase rule (then (lifted 1)))"),
        "(section 1 full (rewrite theme rule) (lead theme))
         (section 1 full (rewrite rule (and-then turned-round)) (rewrite theme rule) (lead theme))",
    );
    let all: Vec<(&str, f64, &str)> = (p.versions.iter())
        .map(|v| (v.phrase.as_str(), v.from, v.text.as_str()))
        .collect();
    assert_eq!(
        all,
        [
            ("theme", 0.0, "(tune (1 1) (2 1) (4 1) (5 1))"),
            ("rule", 1.0, "(then (lifted 1) turned-round)"),
            ("theme", 1.0, "(tune (2 1) (5 1) (6 1) (1 1))"),
        ]
    );
}

#[test]
fn every_light_of_a_living_song_opens_an_expression() {
    for n in 0..12 {
        let p = living(n);
        assert_eq!(
            p.versions.len(),
            (p.steps.iter().filter(|s| s.said.starts_with("(rewrite "))).count(),
            "{n}"
        );
        for v in &p.versions {
            assert!(
                v.text.lines().all(|l| l.chars().count() <= 90),
                "{}",
                v.text
            );
            let step = (p.steps.iter())
                .find(|s| s.from == v.from && s.said == v.said)
                .unwrap_or_else(|| panic!("{n}: no step at {}", v.from));
            let trees = read("t", &v.text).unwrap();
            assert_eq!(trees[0].to_string(), step.wrote);
            opens(&p.page, v.line, v.col);
        }
        assert!(p.lit.iter().any(|l| l.version.is_some()));
        for l in &p.lit {
            lit(&p, l);
            let from = l.version.map_or(0.0, |v| p.versions[v as usize].from);
            assert!(
                l.from >= from - 1e-9,
                "{n}: lit before it was written: {l:?}"
            );
        }
    }
}

fn pitches(s: &Song) -> Vec<f32> {
    let of = |e: &super::super::music::Event| match e.what {
        What::Note { pitch, .. } => Some(pitch),
        _ => None,
    };
    s.music.events.iter().filter_map(of).collect()
}

#[test]
fn a_phrase_rewritten_stays_rewritten() {
    let s = write(
        TUNE,
        "(section 1 full (lead theme))
         (section 1 full (rewrite theme (lifted 1)) (lead theme))
         (section 1 full (lead theme))
         (section 1 full (rewrite theme (lifted 1)) (lead theme))",
    );
    assert_eq!(
        pitches(&s.unwrap()),
        [
            62.0, 64.0, 65.0, 67.0, // As it was written.
            62.0, 64.0, 67.0, 69.0, // Its second half a step up,
            62.0, 64.0, 67.0, 69.0, // and so it stays,
            62.0, 64.0, 69.0, 70.0, // until it is edited again.
        ]
    );
}

#[test]
fn whoever_says_a_phrase_says_what_it_has_become() {
    let before = format!("{TUNE} (phrase twice (seq theme theme))");
    let s = write(
        &before,
        "(section 2 full (lead twice)) (section 2 full (rewrite theme turned-round) (lead twice))",
    );
    let p = pitches(&s.unwrap());
    assert_eq!(p[..4], [62.0, 64.0, 65.0, 67.0]);
    assert_eq!(p[8..], [64.0, 65.0, 67.0, 62.0, 64.0, 65.0, 67.0, 62.0]);
}

#[test]
fn a_rule_is_a_phrase_and_can_be_rewritten() {
    let before = format!("{TUNE} (phrase rule (then (lifted 1)))");
    let s = write(
        &before,
        "(section 1 full (rewrite theme rule) (lead theme))
         (section 1 full (rewrite rule (and-then turned-round)) (rewrite theme rule) (lead theme))",
    );
    let p = pitches(&s.unwrap());
    assert_eq!(p[..4], [62.0, 64.0, 67.0, 69.0]);
    // (Lifted again, and then begun one further on.)
    assert_eq!(p[4..], [64.0, 69.0, 70.0, 62.0]);
}

#[test]
fn a_tape_of_a_phrase_rewritten_is_another_tape() {
    let before = format!("{TUNE} (phrase tape (reel 120 0.2 (lead theme)))");
    let names = |edit: &str| {
        let sections = format!("(section 4 full (deck tape)) (section 4 full {edit} (deck tape))");
        let s = write(&before, &sections).unwrap();
        let mut on: Vec<_> = (s.music.events.iter())
            .filter_map(|e| match &e.what {
                What::Read(r) => Some((r.reel.name.clone(), r.reel.music.clone())),
                _ => None,
            })
            .collect();
        on.dedup_by(|a, b| a.0 == b.0);
        on
    };
    let two = names("(rewrite theme (lifted 1))");
    assert_eq!(two.len(), 2);
    assert_ne!(two[0].1, two[1].1);
}

#[test]
fn an_edit_that_cannot_be_is_refused_where_it_stands() {
    for (line, said) in [
        ("(rewrite nothing-there (lifted 1))", "no phrase"),
        ("(rewrite theme)", "(rewrite phrase edit...)"),
        ("(rewrite theme count)", "gives back an expression"),
        ("(rewrite theme strokes-of)", "gives back an expression"),
        ("(rewrite theme rule)", "without end"),
    ] {
        let before = format!("{TUNE} (phrase rule (then rule))");
        let f = write(&before, &format!("(section 1 full {line} (lead theme))")).unwrap_err();
        assert!(f.said.contains(said), "{line}: {f}");
    }
    let f = write(TUNE, "(section 1 full (lead (rewrite theme (lifted 1))))").unwrap_err();
    assert!(f.said.contains("a line of a section"), "{f}");
}

fn living(n: u64) -> Piece {
    super::super::living(n).unwrap_or_else(|e| panic!("{e}"))
}

#[test]
fn a_note_that_is_no_degree_stays_where_it_is() {
    let p = shown(
        "(phrase theme (seq (tune (1 2) (^5 1) (eb5 1)) (tune (- 2) (3 2))))",
        "(section 2 full (rewrite theme (moved 1) mirrored) (lead theme))",
    );
    assert_eq!(
        versions_of(&p, "theme"),
        ["(seq (tune (4 2) (^5 1) (eb5 1)) (tune (- 2) (2 2)))"]
    );
}

#[test]
fn one_edit_does_for_a_tune_a_beat_and_a_line() {
    let p = shown(
        "(phrase theme (tune (1 1) (2 1) (3 1) (4 1))) (phrase line (pulse \"X---x---\" theme))
         (phrase beat (seq (grid (kick \"X---X---\")) (grid (kick \"X-------\"))))",
        "(section 1 full (rewrite theme fuller) (rewrite line fuller) (rewrite beat fuller)
          (rewrite line (struck-like theme)) (lead line) (drums beat))",
    );
    assert_eq!(
        versions_of(&p, "line"),
        [
            // (Of the places as far from the others, the last.)
            "(pulse \"X---x-x-\" theme)",
            "(pulse \"X-X-X---X---X-X-\" theme)"
        ]
    );
    assert_eq!(versions_of(&p, "beat").len(), 1);
}

#[test]
fn a_rule_moves_on_and_a_line_is_given_to_another() {
    let p = shown(
        "(use \"forms\") (phrase theme (tune (1 4)))
         (phrase habit (then (in-bar 1 (stuttered 2)) (in-bar 4 (rolled 4))))
         (phrase drop (section 1 full 0.8 (lead theme)))",
        "drop (rewrite habit moved-on) (rewrite drop (given-to lead drums)) (section 1 full (lead theme))",
    );
    let text = |phrase: &str| versions_of(&p, phrase).concat();
    assert_eq!(
        text("habit"),
        "(then (in-bar 1 (hiccuped 3)) (in-bar 2 (rolled 2)))"
    );
    assert_eq!(text("drop"), "(section 1 full 0.8 (drums theme))");
}

/// What a tune's versions do that no song may: say the same twice running,
/// or come back to what it was, but for the last coming home to where it set
/// out from. (Two edits that undo each other swing between two tunes.)
fn swings(first: &str, versions: &[&str]) -> Option<String> {
    let all: Vec<&str> = std::iter::once(first)
        .chain(versions.iter().copied())
        .collect();
    all.iter().enumerate().find_map(|(k, now)| {
        let was = all.iter().take(k).position(|x| x == now)?;
        let home = was == 0 && k > 1 && k + 1 == all.len();
        (!home).then(|| format!("version {k} is version {was} again: {now}"))
    })
}

fn versions_of<'a>(p: &'a Piece, phrase: &str) -> Vec<&'a str> {
    let said = format!("(rewrite {phrase} ");
    (p.steps.iter())
        .filter(|s| s.said.starts_with(&said))
        .map(|s| s.wrote.as_str())
        .collect()
}

#[test]
fn a_rule_that_undoes_itself_is_caught() {
    let again = "(section 1 full (rewrite theme (then (lifted 2) mirrored)) (lead theme))";
    let p = shown(TUNE, &again.repeat(6));
    let versions = versions_of(&p, "theme");
    assert_eq!(versions.len(), 6);
    let first = "(tune (1 1) (2 1) (3 1) (4 1))";
    assert!(swings(first, &versions).is_some(), "{versions:#?}");
    // (Another goes on, and one that goes home and stays has done both.)
    assert_eq!(swings("a", &["b", "c", "d", "a"]), None);
    assert!(swings("a", &["b", "a", "c"]).is_some());
    assert!(swings("a", &["b", "b", "a"]).is_some());
    assert!(swings("a", &["b", "c", "b", "a"]).is_some());
}

/// The degrees a tune is written in, its rests left out.
fn degrees(tune: &Node) -> Vec<i64> {
    let parts = tune.list().unwrap().iter().skip(1);
    if tune.head() == Some("seq") {
        return parts.flat_map(degrees).collect();
    }
    (parts.map(|n| n.list().unwrap()[0].to_string()))
        .filter(|d| d != "-")
        .map(|d| d.parse().unwrap())
        .collect()
}

/// Where the tune heard is not the tune written, if it is anywhere: it goes up
/// where the page does, down where it does and stays where it does; and
/// nothing it holds for a beat or more, on the first beat or the third, is a
/// semitone from the chord there and none of it.
fn sung_otherwise(p: &Piece, set_out: &Node) -> Option<String> {
    let song = song("page", &p.page, shelf).unwrap();
    let mut chords = Vec::new();
    let mut notes = Vec::new();
    for e in &song.music.events {
        let at = e.at.to_f64();
        match e.what {
            What::Stands(c) => chords.push((at, c)),
            What::Note { pitch, .. } => {
                notes.push((at, e.len.to_f64(), e.part.as_deref().unwrap_or(""), pitch));
            }
            _ => {}
        }
    }
    notes.sort_by(|a, b| a.0.total_cmp(&b.0));
    chords.sort_by(|a, b| a.0.total_cmp(&b.0));
    let ways = |all: &[f64]| -> Vec<bool> {
        (all.windows(2))
            .flat_map(|w| [w[1] > w[0], w[1] < w[0]])
            .collect()
    };
    for s in facts::facts("page", &p.page, shelf).unwrap().sections {
        let from = s.from as f64;
        let mut versions = p.versions.iter().filter(|v| v.phrase == "theme");
        let now = versions.rfind(|v| v.from <= from);
        let now = now.map_or(set_out.clone(), |v| read("t", &v.text).unwrap()[0].clone());
        // (What goes away is cut into steps, and struck again at each.)
        let lines = s.lines.iter().filter(|_| s.role != "close");
        for l in lines.filter(|l| l.said.contains("(free theme)")) {
            let of = notes.iter().filter(|n| n.2 == l.who);
            let sung: Vec<f64> = of
                .filter(|n| from <= n.0 && n.0 < from + 4.0)
                .map(|n| f64::from(n.3))
                .collect();
            let written: Vec<f64> = degrees(&now).iter().map(|d| *d as f64).collect();
            if ways(&sung) != ways(&written) {
                return Some(format!("bar {from}: {} sings {sung:?}, not {now}", l.who));
            }
        }
    }
    let strong = |at: f64| (at * 2.0 - (at * 2.0).round()).abs() < 1e-6;
    let clash = notes.iter().find(|(at, long, who, pitch)| {
        let there = chords.iter().take_while(|c| c.0 <= at + 1e-9).last();
        let pitch = pitch.round() as i32;
        let beside = |c: super::super::ground::Chord| {
            !c.has_class(pitch) && (c.has_class(pitch + 1) || c.has_class(pitch - 1))
        };
        matches!(*who, "lead" | "upper")
            && *long >= 0.25
            && strong(*at)
            && there.is_some_and(|c| beside(c.1))
    });
    clash.map(|n| format!("{n:?} is a semitone from its chord"))
}

/// The phrases of a page that come to nothing: that the song does not say, nor
/// anything it says. (To rewrite one is not to say it.)
pub(super) fn never_said(trees: &[Node]) -> Vec<String> {
    fn words(n: &Node, out: &mut Vec<String>) {
        out.extend(n.word().map(str::to_owned));
        let named = if n.head() == Some("rewrite") { 2 } else { 0 };
        for x in n.list().unwrap_or_default().iter().skip(named) {
            words(x, out);
        }
    }
    let named = |t: &Node| Some((t.list()?.get(1)?.word()?.to_owned(), t.clone()));
    let phrases: std::collections::BTreeMap<String, Node> = (trees.iter())
        .filter(|t| t.head() == Some("phrase"))
        .filter_map(named)
        .collect();
    let mut left = Vec::new();
    for t in trees.iter().filter(|t| t.head() == Some("song")) {
        words(t, &mut left);
    }
    let mut said = std::collections::BTreeSet::new();
    while let Some(w) = left.pop() {
        if let Some(p) = phrases.get(&w)
            && said.insert(w)
        {
            words(&p.list().unwrap()[2], &mut left);
        }
    }
    (phrases.keys().filter(|p| !said.contains(*p)))
        .cloned()
        .collect()
}

#[test]
fn a_phrase_only_rewritten_is_never_said() {
    let of = |song: &str| {
        let text =
            format!("(phrase a (tune (1 1))) (phrase b (seq a a)) (phrase c b) (song t {song})");
        never_said(&read("t", &text).unwrap())
    };
    assert_eq!(of("(rewrite c fuller) (lead b)"), ["c"]);
    assert_eq!(of("(rewrite a fuller) (lead c)"), Vec::<String>::new());
}

/// A page without the expression that opens at a line and column.
fn without(n: &Node, at: (u32, u32)) -> Node {
    use super::super::read::Form;
    let form = match n.list() {
        Some(l) => Form::List(
            (l.iter().filter(|x| (x.at.line, x.at.col) != at))
                .map(|x| without(x, at))
                .collect(),
        ),
        None => n.form.clone(),
    };
    Node {
        at: n.at.clone(),
        form,
    }
}

/// The edits of a song, and those nobody hears: it is played the same without.
pub(super) fn unheard(p: &Piece) -> (usize, Vec<String>) {
    let trees = read("page", &p.page).unwrap();
    let idle = (p.versions.iter())
        .filter(|v| v.within.is_none())
        .filter(|v| {
            let less: Vec<Node> = trees.iter().map(|t| without(t, v.by)).collect();
            piece_of("living", p.number, page(&less)).is_ok_and(|q| q.beats == p.beats)
        })
        .map(|v| format!("bar {}: {}", v.from + 1.0, v.said))
        .collect();
    (p.versions.len(), idle)
}

/// All that is asked of living song `n`: what its tune became, and its kind.
fn asked_of(n: u64) -> (String, String) {
    let p = living(n);
    assert!(!p.page.contains("other-"), "{n}: a way prepared in advance");
    let trees = read("page", &p.page).unwrap();
    assert_eq!(never_said(&trees), Vec::<String>::new(), "{n}");
    let phrase = |name: &str| {
        let is =
            |t: &&Node| t.head() == Some("phrase") && t.list().unwrap()[1].word() == Some(name);
        trees.iter().find(is).unwrap().list().unwrap()[2].clone()
    };
    let motif = phrase("motif");
    let set_out = match phrase("theme") {
        t if t.word() == Some("motif") => motif.clone(),
        t => t,
    };
    let theme = versions_of(&p, "theme");
    assert!((3..=8).contains(&theme.len()), "{n}: {theme:#?}");
    assert_eq!(
        swings(&set_out.to_string(), &theme),
        None,
        "{n}: {theme:#?}"
    );
    let motif = motif.to_string();
    assert_eq!(theme.last(), Some(&motif.as_str()), "{n}: never home");
    assert_eq!(sung_otherwise(&p, &set_out), None, "{n}");
    // (Said as it is by somebody near, before anything is done to it.)
    let facts = facts::facts("page", &p.page, shelf).unwrap();
    let first = p.versions.iter().find(|v| v.phrase == "theme").unwrap();
    let plain = |l: &facts::Line| l.said == format!("({} (loop (free theme)))", l.who);
    assert!(
        (facts.sections.iter())
            .take_while(|s| (s.from as f64) < first.from)
            .any(|s| s.lines.iter().any(plain)),
        "{n}: {} before the tune is said",
        first.said
    );
    // (And come home to on its first bar.)
    let bar = |t: &str| read("t", t).unwrap()[0].list().unwrap()[1].to_string();
    let [.., away, home] = theme.as_slice() else {
        panic!("{n}: no way home");
    };
    assert_ne!(bar(away), bar(home), "{n}: home, and nobody can tell");
    // (It fills four bars or eight, however it is written.)
    for t in &theme {
        let long = beats(&read("t", t).unwrap()[0]);
        assert!(long == 16.0 || long == 32.0, "{n}: {long} beats: {t}");
    }
    // (Every hard section lands: a kick, and a low end, on its one.)
    // (Its first drop, or its tune's first change, is by its thirteenth bar; no scene of it is an earlier
    // one again, and its last chord is home.)
    let way = versions_of(&p, "way");
    assert!(way.last().unwrap().ends_with(" (1 1))"), "{n}: {way:?}");
    for w in &way {
        let chords = read("t", w).unwrap()[0].clone();
        let chords: std::collections::BTreeSet<String> = (chords.list().unwrap().iter())
            .skip(1)
            .map(|c| c.list().unwrap()[0].to_string())
            .collect();
        assert!(chords.len() >= 3, "{n}: it stands still on {w}");
    }
    let scenes = sections(&song("page", &p.page, shelf).unwrap());
    let first = scenes.iter().take_while(|s| s.1 != "full").map(|s| s.0);
    let change = p.versions.iter().find(|v| v.phrase == "theme").unwrap();
    assert!(
        change.from.min(first.sum::<f64>()) <= 12.0,
        "{n}: {scenes:?}"
    );
    let mut played = std::collections::BTreeSet::new();
    let mut at = 0.0;
    for (long, kind, _) in scenes {
        let step = |b: f64| ((b - at) * 16.0 + 0.1).floor() as i64;
        let mut all: Vec<String> = (p.beats.iter())
            .filter(|b| at <= b.at && b.at < at + long)
            .map(|b| format!("{} {} {:?}", step(b.at), b.who, b.what))
            .collect();
        // (All of them: three strokes in one sixteenth are three.)
        all.sort();
        assert!(
            played.insert(all),
            "{n}: bar {} is said again as it was",
            at + 1.0
        );
        if kind == "full" {
            let there = |hit: &dyn Fn(&Sound) -> bool| {
                (p.beats.iter()).any(|b| (b.at - at).abs() < 0.02 && hit(&b.what))
            };
            assert!(there(&|w| *w == Sound::Kick), "{n}: no kick at bar {at}");
            let low = |w: &Sound| matches!(w, Sound::Note(p) if *p < 48.0);
            assert!(there(&low), "{n}: no low end at bar {at}");
        }
        at += long;
    }
    let journey = theme.concat();
    // (Its page begins with what kind it is.)
    let kind = p.page.split(':').next().unwrap().to_owned();
    let (edits, idle) = unheard(&p);
    assert!(idle.is_empty(), "{n}: nobody hears {idle:#?}");
    assert!(edits >= 5, "{n}: {edits} edits are heard");
    (journey, kind)
}

#[test]
fn a_living_song_goes_somewhere_and_comes_home() {
    let mut journeys = std::collections::BTreeSet::new();
    let mut kinds = std::collections::BTreeSet::new();
    // (Every one that breaks a law, not the first: each has said why.)
    let mut wrong = Vec::new();
    for n in 0..40 {
        match std::panic::catch_unwind(|| asked_of(n)) {
            Ok((journey, kind)) => {
                journeys.insert(journey);
                kinds.insert(kind);
            }
            Err(_) => wrong.push(n),
        }
    }
    assert!(wrong.is_empty(), "{} of 40: {wrong:?}", wrong.len());
    assert!(journeys.len() >= 36, "{} ways of 40", journeys.len());
    assert!(kinds.len() >= 4, "{kinds:?}");
}

fn beats(tune: &Node) -> f64 {
    use super::super::read::Form;
    let parts = tune.list().unwrap().iter().skip(1);
    if tune.head() == Some("seq") {
        return parts.map(beats).sum();
    }
    parts
        .map(|n| match &n.list().unwrap()[1].form {
            Form::Num(q, _) => q.to_f64(),
            other => panic!("{other:?}"),
        })
        .sum()
}

#[test]
fn a_style_by_its_name_is_the_one_drawn() {
    use super::super::{page, page_as, style};
    // (The kinds of living songs are ops of one book: none is on the shelf.)
    let named = super::super::GENRES.into_iter().filter(|g| *g != "living");
    for genre in named {
        for n in 0..6 {
            // (Whoever is drawn, asked for by name, writes the same song.)
            let drawn = style(genre, n).unwrap_or_else(|| panic!("{genre} {n}: no style said"));
            let (drawn, asked) = (page(genre, n), page_as(genre, &drawn, n));
            assert_eq!(drawn, asked, "{genre} {n}");
        }
        assert!(page_as(genre, "nobody's", 0).is_err(), "{genre}");
    }
}

#[test]
fn a_phrase_is_told_from_an_operators_own_of_the_same_name() {
    let p = shown(
        "(op own () here (phrase theme (tune (5 4)))
           (section 1 full (rewrite theme fuller) (lead theme)))
         (phrase theme (tune (1 1) (2 1) (3 1) (4 1)))",
        "(own) (section 1 full (rewrite theme (lifted 1)) (lead theme))",
    );
    for v in &p.versions {
        let first = opens(&p.page, v.line, v.col).to_string();
        assert!(first.starts_with("(tune "), "{v:?} was {first}");
    }
    let last = p.versions.last().unwrap();
    let first = opens(&p.page, last.line, last.col).to_string();
    assert_eq!(first, "(tune (1 1) (2 1) (3 1) (4 1))");
}

/// A page with a section of its own that is said by name.
const DROP: &str = "(use \"forms\")
    (phrase theme (tune (1 1) (2 1) (3 1) (4 1)))
    (phrase beat (grid (kick \"X-------X-------\") (snare \"----X-------X---\")))
    (phrase drop (section 4 full 0.7 (drums (loop beat)) (lead (loop theme))))";

/// The sections of a song: bars, kind, heat.
fn sections(s: &Song) -> Vec<(f64, String, f32)> {
    let of = |e: &super::super::music::Event| match &e.what {
        What::Section { role, heat } => Some((e.len.to_f64(), role.to_string(), *heat)),
        _ => None,
    };
    s.music.events.iter().filter_map(of).collect()
}

/// Whether that player plays anything from one bar to another.
fn plays(s: &Song, who: &str, from: i64, to: i64) -> bool {
    use crate::pattern::time::Q;
    s.music
        .events
        .iter()
        .any(|e| e.part.as_deref() == Some(who) && e.at >= Q::bars(from) && e.at < Q::bars(to))
}

#[test]
fn a_song_rewrites_between_its_sections() {
    let s = write(
        TUNE,
        "(section 1 full (lead theme)) (rewrite theme (lifted 1)) (section 1 full (lead theme))",
    );
    assert_eq!(pitches(&s.unwrap())[4..], [62.0, 64.0, 67.0, 69.0]);
    let p = shown(
        TUNE,
        "(section 1 full (lead theme)) (rewrite theme (lifted 1)) (section 1 full (lead theme))",
    );
    let step = p.steps.iter().find(|s| s.said.starts_with("(rewrite"));
    let step = step.expect("the page is told");
    assert_eq!((step.from, step.to), (1.0, 2.0));
    assert_eq!(p.versions[0].from, 1.0);
    assert_eq!(sung(&p)[4].1, Some(0));
}

#[test]
fn a_section_is_a_phrase_and_is_rewritten() {
    let song = |edits: &str| write(DROP, &format!("drop (rewrite drop {edits}) drop")).unwrap();
    let second = |edits: &str| sections(&song(edits))[1].clone();
    let full = |bars, heat| (bars, "full".to_owned(), heat);
    assert_eq!(second("longer"), full(8.0, 0.7));
    assert_eq!(second("longer longer longer"), full(16.0, 0.7));
    assert_eq!(second("longer shorter"), full(4.0, 0.7));
    assert_eq!(second("shorter"), full(4.0, 0.7));
    assert_eq!(second("(hotter 0.1)"), full(4.0, 0.8));
    assert_eq!(second("(hotter 1)"), full(4.0, 0.95));
    assert_eq!(second("(cooler 1)"), full(4.0, 0.2));
    assert_eq!(second("the-finale"), full(4.0, 1.0));
    assert_eq!(second("(as-a still)"), (4.0, "still".to_owned(), 0.7));
    let s = song("(joined-by (deck (tune (1 4))))");
    assert!(!plays(&s, "deck", 0, 4) && plays(&s, "deck", 4, 8));
    let s = song("(left-by drums)");
    assert!(plays(&s, "drums", 0, 4) && !plays(&s, "drums", 4, 8));
    let s = song("(left-by drums) (left-by lead)");
    assert!(plays(&s, "lead", 4, 8), "somebody is left");
    // (A line that rewrites is nobody.)
    let s = song(
        "(joined-by (rewrite theme fuller)) (joined-by (every 2 (rewrite theme fuller))) (left-by drums) (left-by lead)",
    );
    assert!(plays(&s, "lead", 4, 8), "somebody is left");
    let count = |edits: &str| pitches(&song(edits)).len();
    assert_eq!(count("(half-paced lead)"), 16 + 8);
    assert_eq!(count("(half-paced lead) (half-paced lead)"), 16 + 8);
    assert_eq!(count("(half-paced lead) (full-paced lead)"), 32);
}

#[test]
fn a_section_can_rewrite_itself_for_the_next_time() {
    let before = DROP.replace("0.7 ", "0.7 (rewrite drop (hotter 0.1)) ");
    let s = write(&before, "drop drop drop").unwrap();
    let heats: Vec<f32> = sections(&s).iter().map(|s| s.2).collect();
    assert_eq!(heats, [0.7, 0.8, 0.9]);
    // (What the second says is said in the first version, and lit there.)
    let p = shown(&before, "drop drop drop");
    let drops: Vec<Option<u32>> = p.versions.iter().map(|v| v.within).collect();
    assert_eq!(drops, [None, Some(0), Some(1)]);
    for v in &p.versions {
        let text = v.within.map_or(&p.page, |w| &p.versions[w as usize].text);
        assert_eq!(opens(text, v.by.0, v.by.1).to_string(), v.said);
        assert_eq!(opens(&p.page, v.line, v.col).head(), Some("section"));
    }
    let late = p.lit.iter().filter(|l| l.from >= 4.0 && l.from < 8.0);
    assert!(late.clone().any(|l| l.version == Some(0)));
    for l in late {
        lit(&p, l);
    }
}

#[test]
fn a_song_goes_on_until_it_is_long_enough() {
    // 90 seconds at 120 are 45 bars: 11 fours are as near as it comes.
    let s = write(
        DROP,
        "(until 90 seconds drop (rewrite drop (hotter-with-time 0.3 0.9))) (section 4 close (lead theme))",
    );
    let all = sections(&s.unwrap());
    assert_eq!(all.len(), 12);
    assert_eq!(all[11].1, "close");
    assert!(all[1..11].windows(2).all(|w| w[0].2 < w[1].2), "{all:?}");
    let bars = |line: &str| -> f64 {
        let s = write(DROP, line).unwrap();
        sections(&s).iter().map(|s| s.0).sum()
    };
    assert_eq!(bars("(until 16 bars drop)"), 16.0);
    assert_eq!(bars("(until 20 bars drop (rewrite drop longer))"), 12.0);
    assert_eq!(bars("drop (until 4 bars drop)"), 4.0);
    // (Measured as it will be said, and rewritten only to be said.)
    let eight = DROP.replace("(section 4", "(section 8");
    let until = |before: &str, body: &str| {
        write(before, &format!("{body} (section 1 close (lead theme))")).unwrap()
    };
    let s = until(&eight, "(until 4 bars (rewrite drop shorter) drop)");
    assert_eq!((sections(&s)[0].0, sections(&s).len()), (4.0, 2));
    let s = until(
        DROP,
        "(until 4 bars (rewrite drop longer) (rewrite theme turned-round) drop)",
    );
    assert_eq!(sections(&s).len(), 1);
    assert!(s.versions.is_empty(), "rewritten, and never said");
    assert_eq!(pitches(&s), [62.0, 64.0, 65.0, 67.0]);
    // (And leaves no tape behind for a later one to find.)
    let tape = "(phrase tape (reel 120 0.2 (lead theme))) (phrase heard (seq (rest 0)))
        (op recorded (m) here (count (each k 1 (eval 'tape here))) m)";
    let of = |body: &str| {
        let s = write(&format!("{DROP} {tape}"), body).unwrap();
        let on = s.music.events.iter().filter_map(|e| match &e.what {
            What::Read(r) => Some(r.reel.music.clone()),
            _ => None,
        });
        on.collect::<Vec<_>>()
    };
    let end = "(rewrite theme turned-round) (section 4 full (deck tape))";
    let tried = of(&format!(
        "(until 4 bars drop (rewrite theme (lifted 1)) (rewrite heard recorded)) {end}"
    ));
    assert!(!tried.is_empty());
    assert_eq!(tried, of(&format!("drop {end}")));
    // What an edit asks of the clock is foreseen as it will be.
    let late = "(op by-time (m) here (if (< (the now here) 4) (as-a quiet m) (as-a still m)))
        (op last-round (m) here (if (is (the pass here) 1) (as-a still m) m))
        (op loud-before (kind 'm) here (if (is (the next here) kind) (eval m here) (rest 16)))
        (phrase one (section 4 full 0.7 (lead (loud-before 'still (loop theme)))))";
    for body in [
        "one (rewrite drop by-time) drop",
        "(until 8 bars (rewrite one last-round) one)",
    ] {
        let s = write(&format!("{DROP} {late}"), body).unwrap();
        assert_eq!(sections(&s)[1].1, "still", "{body}");
        assert!(plays(&s, "lead", 0, 4), "{body}: it knew what came next");
    }
    // (And one written in terms of itself is refused, not followed for ever.)
    let round = format!("{DROP} (phrase again-and-again (until 8 bars again-and-again))");
    assert!(write(&round, "(until 8 bars again-and-again)").is_err());
    // (Its sections know what comes next, the last what comes after.)
    let next =
        "(op loud-before (kind 'm) here (if (is (the next here) kind) (eval m here) (rest 16)))
        (phrase one (section 4 full 0.7 (lead (loud-before 'close (loop theme)))))";
    let s = write(
        &format!("{DROP} {next}"),
        "(until 12 bars one) (section 4 close (drums (loop beat)))",
    );
    let s = s.unwrap();
    assert!(!plays(&s, "lead", 0, 8) && plays(&s, "lead", 8, 12));
    for (line, said) in [
        (
            "(until 90 seconds (rewrite theme (lifted 1)))",
            "never gets any longer",
        ),
        ("(until 90 beats drop)", "seconds"),
        ("(until 90000 bars drop)", "more than"),
        (
            "(section 4 full (lead (until 8 bars theme)))",
            "a line of it",
        ),
    ] {
        let f = write(DROP, line).unwrap_err();
        assert!(f.said.contains(said), "{line}: {f}");
    }
}

#[test]
fn a_phrase_changes_inside_a_section_and_stays_so() {
    let s = write(
        TUNE,
        "(section 4 full (lead (loop theme)) (every 2 (rewrite theme (lifted 1))))
         (section 1 full (lead theme))",
    );
    let was = [62.0, 64.0, 65.0, 67.0];
    let is = [62.0, 64.0, 67.0, 69.0];
    assert_eq!(pitches(&s.unwrap()), [was, was, is, is, is].concat());
    // From a bar on, and everyone else plays on: the pad is one note.
    let line = "(section 4 full (lead (loop theme)) (deck (tune (1 16))) (at 4 (rewrite theme (lifted 1))))";
    let s = write(TUNE, line).unwrap();
    let held: Vec<f64> = (s.music.events.iter())
        .filter(|e| e.part.as_deref() == Some("deck"))
        .map(|e| e.len.to_f64())
        .collect();
    assert_eq!(held, [4.0]);
    // Each note is lit in the version it is a note of.
    let p = shown(
        TUNE,
        "(section 3 full (lead (loop theme)) (every 1 (rewrite theme (lifted 1))))",
    );
    let versions: Vec<Option<u32>> = sung(&p).iter().map(|n| n.1).collect();
    let four = |v| [v; 4];
    assert_eq!(
        versions,
        [four(None), four(Some(0)), four(Some(1))].concat()
    );
    let from: Vec<f64> = p.versions.iter().map(|v| v.from).collect();
    assert_eq!(from, [1.0, 2.0]);
}

#[test]
fn what_a_section_stands_on_can_change_inside_it() {
    let before = "(phrase way (chords (1 1))) (op to-the (d m) here '(chords (,d 1)))";
    let s = write(
        before,
        "(section 4 full (over way) (lead (loop way)) (at 3 (rewrite way (to-the 5))))",
    )
    .unwrap();
    let stands: Vec<(f64, f64, i32)> = (s.music.events.iter())
        .filter_map(|e| match e.what {
            What::Stands(c) => Some((e.at.to_f64(), e.len.to_f64(), c.root)),
            _ => None,
        })
        .collect();
    assert!(
        stands.iter().filter(|s| s.0 < 2.0).all(|s| s.2 == 2),
        "{stands:?}"
    );
    assert!(
        stands.iter().filter(|s| s.0 >= 2.0).all(|s| s.2 == 9),
        "{stands:?}"
    );
    let long: f64 = stands.iter().map(|s| s.1).sum();
    assert_eq!(long, 4.0);
}

#[test]
fn an_edit_asks_where_it_is_and_who_plays() {
    let asks = "(op if-hot (m) here (if (< 0.8 (the heat here)) (lifted 1 m) m))
        (op by-round (m) here (lifted (the round here) m))
        (op if-before (kind m) here (if (is (the next here) kind) (lifted 1 m) m))
        (op as-kicked (m) here '(pulse ,(struck kick (their drums)) (tune (1 4))))
        (phrase beat (grid (kick \"X--X------------\")))";
    let before = format!("{TUNE} {asks}");
    let up = [62.0, 64.0, 67.0, 69.0];
    let was = [62.0, 64.0, 65.0, 67.0];
    let of = |sections: &str| pitches(&write(&before, sections).unwrap());
    let hot = |h: &str| {
        of(&format!(
            "(section 1 full {h} (rewrite theme if-hot) (lead theme))"
        ))
    };
    assert_eq!((hot("0.9"), hot("0.5")), (up.to_vec(), was.to_vec()));
    let round =
        of("(section 1 full (lead theme)) (section 1 full (rewrite theme by-round) (lead theme))");
    assert_eq!(round[4..], [62.0, 64.0, 69.0, 70.0]);
    let next = of(
        "(section 1 full (rewrite theme (if-before 'still)) (lead theme)) (section 1 still (lead theme))",
    );
    assert_eq!(next[..4], up);
    let kicked = of("(section 1 full (drums beat) (rewrite theme as-kicked) (lead theme))");
    assert_eq!(kicked.len(), 2, "a note on each kick: {kicked:?}");
}

#[test]
fn a_song_of_phrases_keeps_whom_it_hires_and_can_be_read() {
    use super::super::{books, facts};
    let text = format!(
        "{DROP} (phrase entering (then (joined-by (bass (loop (low theme))))))
         (song t (bpm 120) (key d minor)
           (players (lead cello) (drums tight-kit) (bass deep-bass) (horn horn))
           drop (rewrite drop entering) drop)"
    );
    let trees = read("page", &format!("(use \"rewriting\") {text}")).unwrap();
    let kept: Vec<Node> = trees.iter().map(|n| books::hired(n, &trees)).collect();
    let page = page(&kept);
    let players = page.split("(players").nth(1).unwrap();
    assert!(
        players.contains("(bass ") && !players.contains("(horn "),
        "{page}"
    );
    let f = facts::facts("page", &page, shelf).unwrap();
    let said = |k: usize| -> Vec<String> {
        let mut all: Vec<String> = f.sections[k].lines.iter().map(|l| l.said.clone()).collect();
        all.sort();
        all
    };
    assert_eq!(said(0), ["(drums (loop beat))", "(lead (loop theme))"]);
    assert_eq!(
        said(1),
        [
            "(bass (loop (low theme)))",
            "(drums (loop beat))",
            "(lead (loop theme))"
        ]
    );
}

#[test]
fn the_same_words_of_other_music_are_another_tape() {
    let before = "(phrase one (tune (1 4))) (phrase two (tune (5 4)))
        (op record (m) here (reel 120 0.2 (lead m)))
        (op record-as-written ('m) here (reel 120 0.2 (lead (eval m here))))";
    for how in ["record", "record-as-written"] {
        let line = |said: &str| format!("(section 4 full (deck ({how} {said})))");
        let s = write(
            before,
            &format!("{} {} {}", line("one"), line("two"), line("one")),
        );
        let mut on: Vec<_> = (s.unwrap().music.events.iter())
            .filter_map(|e| match &e.what {
                What::Read(r) => Some(r.reel.name.clone()),
                _ => None,
            })
            .collect();
        on.dedup();
        assert_eq!(on.len(), 3, "{how}: {on:?}");
        assert_eq!(on[0], on[2]);
        assert_ne!(on[0], on[1]);
    }
}

/// Whole songs on a page of 25 lines.
const SHORT: [(&str, &str); 3] = [
    (
        "glass-engine",
        include_str!("../../../songs/hand/glass-engine.vau"),
    ),
    (
        "iron-tide",
        include_str!("../../../songs/hand/iron-tide.vau"),
    ),
    (
        "lamp-river",
        include_str!("../../../songs/hand/lamp-river.vau"),
    ),
];

#[test]
fn a_short_page_is_a_whole_song_and_comes_home() {
    let mut wrong = Vec::new();
    for (name, text) in SHORT {
        let trees = read("page", text).unwrap();
        let laid = page(&trees);
        let p = piece_of("test", 0, laid.clone()).unwrap_or_else(|e| panic!("{name}: {e}"));
        let lines = text.lines().filter(|l| !l.trim().is_empty()).count();
        let seconds = p.score.chart.end.to_f64() * 240.0 / p.score.chart.bpm.get();
        let ways = |phrase: &str| {
            let of = p.versions.iter().filter(|v| v.phrase == phrase);
            let all: Vec<&str> = of.map(|v| v.text.as_str()).collect();
            let unlike: std::collections::BTreeSet<&str> = all.iter().copied().collect();
            format!("{phrase} {} of {}", unlike.len(), all.len())
        };
        let phrases: std::collections::BTreeSet<&str> =
            p.versions.iter().map(|v| v.phrase.as_str()).collect();
        let said: Vec<String> = phrases.iter().map(|w| ways(w)).collect();
        println!(
            "{name}: {lines} lines ({} laid out), {seconds:.0} s, {} versions: {}",
            laid.lines().filter(|l| !l.is_empty()).count(),
            p.versions.len(),
            said.join(", ")
        );
        let s = song("page", &laid, shelf).unwrap();
        let all = sections(&s);
        println!("  {all:?}");
        for c in {
            let f = super::super::facts::facts("page", &laid, shelf).unwrap();
            super::super::facts::judge(super::super::CLAIMS, f).unwrap()
        } {
            if !c.holds {
                wrong.push(format!("{name}: not so: {}", c.said));
            }
        }
        let mut say = |holds: bool, what: &str| {
            if !holds {
                wrong.push(format!("{name}: {what}"));
            }
        };
        say(lines <= 25, "more than 25 lines");
        say(
            (120.0..=180.0).contains(&seconds),
            "not two to three minutes",
        );
        let hottest = all.iter().map(|s| s.2).fold(0.0, f32::max);
        let hot = all.iter().filter(|s| s.2 >= hottest).count();
        say(hot == 1 && all[all.len() - 2].2 == hottest, "no one finale");
        say(all[all.len() - 1].1 == "close", "no close");
        // (Home: the tune's last version is what the page says it is.)
        let v = p.versions.iter().rfind(|v| v.phrase == "theme").unwrap();
        let home = opens(&p.page, v.line, v.col).to_string();
        say(
            read("t", &v.text).unwrap()[0].to_string() == home,
            "never home",
        );
        let from: f64 = all[..all.len() - 2].iter().map(|s| s.0).sum();
        say(v.from <= from, "home after the finale has begun");
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn a_line_is_another_once_what_it_says_has_been_rewritten() {
    let before = format!("{TUNE} (phrase twice (seq theme theme)) (phrase low-line (tune (1 4)))");
    let sections = "(section 2 full (lead twice)) (section 2 full (lead twice))
        (section 2 full (rewrite low-line fuller) (lead twice))
        (section 2 full (rewrite theme fuller) (lead twice))
        (section 2 full (rewrite theme (lifted 0)) (lead twice))
        (section 2 full (rewrite theme as-written) (lead twice))";
    let f = super::super::facts::facts("page", &text(&before, sections), shelf).unwrap();
    let same: Vec<Option<usize>> = f.sections.iter().map(|s| s.lines[0].same).collect();
    // (Written anew as it was, it is the same; and come home, as it was then.)
    let was = [None, Some(0), Some(1), None, Some(3), Some(2)];
    assert_eq!(same, was);
}

#[test]
fn a_page_that_rewrites_itself_is_laid_out_close_and_says_the_same() {
    let living = (0..40).map(|n| (format!("living {n}"), living(n).page));
    let short = SHORT
        .iter()
        .map(|(n, t)| ((*n).to_owned(), (*t).to_owned()));
    for (name, text) in living.chain(short) {
        let trees = read("page", &text).unwrap();
        let laid = page(&trees);
        let again = read("page", &laid).unwrap();
        let said = |l: &[Node]| l.iter().map(Node::to_string).collect::<Vec<String>>();
        assert_eq!(said(&trees), said(&again), "{name}");
        assert_eq!(page(&again), laid, "{name}: once is enough");
        assert!(!laid.contains("\n\n\n"), "{name}");
        for l in laid.lines() {
            assert!(l.chars().count() <= 90, "{name}: {l}");
        }
        // (Every line of a section begins a line.)
        for s in trees.iter().flat_map(|t| t.list().unwrap_or_default()) {
            if s.head() != Some("section") || laid.contains(&s.to_string()) {
                continue;
            }
            for l in &s.list().unwrap()[4..] {
                let l = l.to_string();
                let start = l.get(..l.len().min(12)).unwrap_or(&l);
                let begins = |x: &str| x.trim_start().starts_with(start);
                let kept = l.starts_with("(over") || laid.lines().any(begins);
                assert!(kept, "{name}: {l}");
            }
        }
    }
    // Remarks stay remarks.
    let text = "; what it is\n(phrase a (tune 1)) ; the end\n(song t (until 1 bars a ; round\n a))";
    let laid = page(&read("t", text).unwrap());
    let again = read("t", &laid).unwrap();
    assert_eq!(page(&again), laid);
    assert!(laid.contains("; round\n"), "{laid}");
}

/// What an edit makes of a phrase, said once.
fn made_by(phrase: &str, edit: &str) -> String {
    let page = format!(
        "(use \"rewriting\") (phrase way (chords (1 1) (4 1) (6 1) (5 1))) (phrase it {phrase})
         (song t (bpm 120) (key d minor) (players (lead cello))
           (section 4 full (lead (rest 16)) (rewrite it {edit})))"
    );
    let p = piece_of("test", 0, page).unwrap_or_else(|e| panic!("{edit}: {e}"));
    let step = p.steps.iter().find(|s| s.said.starts_with("(rewrite it"));
    step.unwrap().wrote.clone()
}

#[test]
fn what_craftsmen_do_to_a_tune() {
    let bars = "(seq (tune (1 3) (3 1)) (tune (5 2) (- 1) (4 1)) (tune (2 4)) (tune (1 1) (0 3)))";
    for (edit, is) in [
        (
            "augmented",
            "(seq (tune (1 4)) (tune (1 2) (3 2)) (tune (5 4)) (tune (- 2) (4 2)))",
        ),
        (
            "diminished",
            "(seq (tune (1 3/2) (3 1/2) (5 1) (- 1/2) (4 1/2)) (tune (2 2) (1 1/2) (0 3/2)) \
             (tune (1 3/2) (3 1/2) (5 1) (- 1/2) (4 1/2)) (tune (2 2) (1 1/2) (0 3/2)))",
        ),
        (
            "retrograde",
            "(seq (tune (0 3) (1 1)) (tune (2 4)) (tune (4 1) (- 1) (5 2)) (tune (3 1) (1 3)))",
        ),
        (
            "(late-by 1)",
            "(seq (tune (- 1) (1 3)) (tune (3 1) (5 2) (- 1)) (tune (4 1) (2 3)) (tune (2 1) (1 1) (0 2)))",
        ),
        (
            "(on-roots way)",
            "(seq (tune (1 3) (3 1)) (tune (8 2) (- 1) (7 1)) (tune (7 4)) (tune (5 1) (4 3)))",
        ),
    ] {
        assert_eq!(made_by(bars, edit), is.replace("\\\n", ""), "{edit}");
    }
    // About its first note, every step as wide the other way.
    let steps = |t: &str| {
        let d = degrees(&read("t", t).unwrap()[0]);
        d.windows(2).map(|w| w[1] - w[0]).collect::<Vec<_>>()
    };
    let turned: Vec<_> = steps(&made_by(bars, "inverted"))
        .iter()
        .map(|d| -d)
        .collect();
    assert_eq!(turned, steps(bars));
    // (A bar of many short notes is no deeper than an evaluator goes.)
    let quick = format!("(seq {})", ["(tune (1 1/4) (2 1/4) (3 1/4) (4 1/4) (5 1/4) (4 1/4) (3 1/4) (2 1/4) (1 1/4) (2 1/4) (3 1/4) (4 1/4) (5 1/4) (4 1/4) (3 1/4) (2 1/4))"; 4].join(" "));
    assert!(made_by(&quick, "(late-by 3/2)").starts_with("(seq (tune (- 3/2) (1 1/4)"));
}

/// The kick strikes where the tune does, but not where the snare is: on the
/// second beat and the fourth, or on the third of a half-timed beat.
#[test]
fn a_kick_like_a_tune_leaves_the_backbeat_alone() {
    let beat = |snare: &str| format!("(grid (kick \"X---\") (snare \"{snare}\"))");
    let tune = "(kicked-like (tune (1 1/2) (2 1/2) (3 1) (4 3/2) (5 1/2)))";
    let full = made_by(&beat("----X-------X---"), tune);
    assert!(full.contains("(kick \"X-X-----X-----X-\")"), "{full}");
    let half = made_by(&beat("--------X-------"), tune);
    assert!(half.contains("(kick \"X-X-X---------X-\")"), "{half}");
}

#[test]
fn a_riff_is_made_of_another_ones_strokes() {
    assert_eq!(made_by("\"X..XX...\"", "holes"), "\"X.x...x.\"");
    assert_eq!(made_by("(join \"X..\" \"XX...\")", "holes"), "\"X.x...x.\"");
}

#[test]
fn a_rule_that_reads_its_past_goes_round_no_circle() {
    // Upside down twice is what it was: with its past before it, it never is.
    let song = |edit: &str| {
        let line = format!("(section 1 full (rewrite theme {edit}) (lead theme))");
        shown(TUNE, &line.repeat(8))
    };
    let first = "(tune (1 1) (2 1) (3 1) (4 1))";
    let round = song("mirrored");
    assert!(swings(first, &versions_of(&round, "theme")).is_some());
    let on = song("(anew mirrored turned-round (lifted 1) (lifted 2))");
    let all = versions_of(&on, "theme");
    assert_eq!(all.len(), 8);
    assert_eq!(swings(first, &all), None, "{all:#?}");
    // (The first that is new is taken, and what the theme is another name for
    // is in its past as well.)
    let p = shown(
        "(phrase motif (tune (1 1) (2 1) (3 1) (4 1))) (phrase theme motif)",
        "(section 1 full (rewrite theme (anew mirrored fuller)) (lead theme))
         (section 1 full (rewrite theme (anew mirrored (moved 1))) (lead theme))",
    );
    let all = versions_of(&p, "theme");
    assert_eq!(all[0], "(tune (5 1) (4 1) (3 1) (2 1))");
    assert_eq!(all[1], "(tune (6 1) (5 1) (4 1) (3 1))");
    // As it was before the last of them.
    let p = shown(
        TUNE,
        "(section 1 full (rewrite theme fuller) (lead theme))
         (section 1 full (rewrite theme mirrored) (lead theme))
         (section 1 full (rewrite theme (as-before 1)) (lead theme))",
    );
    let all = versions_of(&p, "theme");
    assert_eq!(all[2], all[0]);
    let f = write(TUNE, "(section 1 full (lead (past)))").unwrap_err();
    assert!(f.said.contains("being rewritten"), "{f}");
}

#[test]
fn the_chords_of_a_tune_have_every_note_it_rests_on() {
    // (Written by the bar: chance finds the bars nobody would think to try.)
    let mut dice = 7u64;
    let mut roll = |n: u64| {
        dice = seed::mix(dice, 1);
        (dice >> 33) % n
    };
    const LONG: [&[f64]; 9] = [
        &[0.5, 0.5, 0.5, 0.5, 0.5, 0.5, 0.5, 0.5],
        &[0.5, 2.5, 0.5, 0.5],
        &[2.0, 2.0],
        &[3.0, 1.0],
        &[1.0, 3.0],
        &[1.0, 1.0, 1.0, 1.0],
        &[1.5, 0.5, 2.0],
        &[1.0, 2.0, 1.0],
        &[0.5, 0.5, 1.0, 2.0],
    ];
    let mut seen = std::collections::BTreeMap::<usize, usize>::new();
    for n in 0..300 {
        // (By turns with sevenths where they must be, in triads alone, and closely.)
        let how = ["harmonised", "harmonised-in-triads", "harmonised-closely"][n % 3];
        let (plain, close) = (n % 3 == 1, n % 3 == 2);
        let mut bars = Vec::new();
        for _ in 0..4 {
            let long = LONG[roll(9) as usize];
            bars.push(
                long.iter()
                    .map(|b| (roll(9) as i64, *b))
                    .collect::<Vec<_>>(),
            );
        }
        let said: Vec<String> = (bars.iter())
            .map(|b| {
                let notes: Vec<String> = b.iter().map(|(d, l)| format!("({d} {l})")).collect();
                format!("(tune {})", notes.join(" "))
            })
            .collect();
        let edit = format!("({how} theme {})", 1 + n / 3 % 6);
        let page = format!(
            "(use \"rewriting\") (phrase theme (seq {})) (phrase way (chords (1 8)))
             (song t (bpm 120) (key d minor) (players (lead cello))
               (section 8 full (rewrite way {edit}) (lead (loop (free theme)))))",
            said.join(" ")
        );
        let p = piece_of("test", 0, page).unwrap();
        let way = read("t", versions_of(&p, "way")[0]).unwrap()[0].clone();
        // (Each chord from its beat on.)
        let mut under = Vec::new();
        let mut from = 0.0;
        for c in &way.list().unwrap()[1..] {
            let c = c.list().unwrap();
            let root: i64 = c[0].to_string().parse().unwrap();
            let long = if c[1].to_string() == "1/2" { 2.0 } else { 4.0 };
            assert!(!plain || c.len() == 2, "a seventh among triads: {way}");
            under.push((from, from + long, root, c.len() == 3));
            from += long;
        }
        assert_eq!(from, 32.0, "{way}");
        // (Home is where it is brought, and not before.)
        // (But for half a bar, in triads.)
        let last = under.last().unwrap();
        assert!(plain || last.2 != 1 || last.3, "{way}");
        for k in 0..8 {
            let mut at = 0.0;
            for (d, long) in &bars[k % 4] {
                let held = at < 2.0 && at + long >= 3.0;
                // (A short one has to be there only if it was asked for closely.)
                if (at == 0.0 || at == 2.0 || held) && (close || *long >= 1.0) {
                    // (One held over the third beat is rested on there.)
                    let heard = 4.0 * k as f64 + if at == 0.0 { at } else { 2.0 };
                    let c = under.iter().find(|c| c.0 <= heard && heard < c.1).unwrap();
                    let up = (d - c.2).rem_euclid(7);
                    let has = matches!(up, 0 | 2 | 4) || (up == 6 && c.3);
                    assert!(has, "bar {k}: {d} over {way} in {said:?}");
                }
                at += long;
            }
        }
        let roots: std::collections::BTreeSet<i64> = under.iter().map(|c| c.2).collect();
        *seen.entry(roots.len()).or_default() += 1;
    }
    println!("how many roots there are in eight bars: {seen:?}");
    assert!(!seen.contains_key(&1), "{seen:?}");
}

/// A tune of any length has chords as long as is said, to its end, and each has
/// what its every bar begins on.
#[test]
fn a_whole_tune_has_chords_as_long_as_is_said() {
    let mut state = 11_u64;
    let mut roll = |n: u64| {
        state = state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1);
        (state >> 33) % n
    };
    let (mut same, mut all) = (0, 0);
    for n in 0..240_u64 {
        let many = [4, 8, 8, 12][n as usize % 4];
        let span = [1, 2, 2, 4][n as usize / 4 % 4];
        let firsts: Vec<i64> = (0..many).map(|_| roll(9) as i64).collect();
        let tune: Vec<String> = (firsts.iter())
            .map(|d| format!("(tune ({d} 2) ({} 1) ({} 1))", roll(8) + 1, roll(8) + 1))
            .collect();
        let edit = format!("(harmonised-over {span} theme {})", 1 + n % 6);
        let page = format!(
            "(use \"rewriting\") (phrase theme (seq {})) (phrase way (chords (1 8)))
             (song t (bpm 120) (key d minor) (players (lead cello))
               (section 12 full (rewrite way {edit}) (lead (loop (free theme)))))",
            tune.join(" ")
        );
        let p = piece_of("test", 0, page).unwrap_or_else(|e| panic!("{edit}: {e}"));
        let way = read("t", versions_of(&p, "way")[0]).unwrap()[0].clone();
        let chords: Vec<(i64, bool)> = (way.list().unwrap()[1..].iter())
            .map(|c| {
                let c = c.list().unwrap();
                assert_eq!(c[1].to_string(), span.to_string(), "{edit}: {way}");
                (c[0].to_string().parse().unwrap(), c.len() == 3)
            })
            .collect();
        assert_eq!(chords.len(), many.max(8) / span, "{edit}: {way}");
        for (k, (root, seven)) in chords.iter().enumerate() {
            // (Four beginnings need not have a chord: the first of them has.)
            for b in 0..if span == 4 { 1 } else { span } {
                let up = (firsts[(k * span + b) % many] - root).rem_euclid(7);
                let has = matches!(up, 0 | 2 | 4) || (up == 6 && *seven);
                assert!(has, "{edit}: chord {k}, bar {b} of {way}, over {firsts:?}");
            }
        }
        all += chords.len() - 1;
        same += chords.windows(2).filter(|w| w[0].0 == w[1].0).count();
    }
    println!("{same} of {all} chords are the one before");
    assert!(20 * same < all, "{same} of {all}");
}

/// Two tunes that creep by half steps, which in sevenths are sweet: with
/// `dread` nothing over them is, in any mode, from wherever it looks.
#[test]
fn a_dark_tune_has_no_bright_chord() {
    const TUNES: [[&[(i64, f64)]; 4]; 2] = [
        [
            &[(5, 2.0), (6, 1.0), (5, 1.0)],
            &[(3, 1.0), (5, 1.0), (6, 2.0)],
            &[(5, 2.0), (6, 1.0), (5, 1.0)],
            &[(2, 1.5), (0, 0.5), (1, 2.0)],
        ],
        [
            &[(1, 2.0), (2, 1.0), (3, 1.0)],
            &[(2, 2.0), (1, 2.0)],
            &[(1, 1.0), (2, 1.0), (1, 2.0)],
            &[(5, 2.0), (4, 1.0), (1, 1.0)],
        ],
    ];
    // Who is bright: a major triad that is not on the fifth degree, or a
    // seventh a half step under its root. (How many bars are, of eight.)
    let bright = |edit: &str, tune: &[&[(i64, f64)]; 4], key: &str| -> (usize, String) {
        let bars: Vec<String> = (tune.iter())
            .map(|b| {
                let notes: Vec<String> = b.iter().map(|(d, l)| format!("({d} {l})")).collect();
                format!("(tune {})", notes.join(" "))
            })
            .collect();
        let page = format!(
            "(use \"rewriting\") (phrase theme (seq {})) (phrase way (chords (1 8)))
             (song t (bpm 120) (key {key}) (players (lead cello))
               (section 8 full (rewrite way {edit}) (lead way)))",
            bars.join(" ")
        );
        let s = song("page", &page, shelf).unwrap_or_else(|e| panic!("{edit}: {e}"));
        let said = piece_of("test", 0, page).unwrap();
        let way = versions_of(&said, "way")[0].to_owned();
        let tree = read("t", &way).unwrap()[0].clone();
        let mut many = 0;
        for (k, c) in tree.list().unwrap()[1..].iter().enumerate() {
            let root: i64 = c.list().unwrap()[0].to_string().parse().unwrap();
            let up: std::collections::BTreeSet<i32> = {
                let at = crate::pattern::time::Q::bars(k as i64);
                let all: Vec<f32> = (s.music.events.iter())
                    .filter(|e| e.at == at)
                    .filter_map(|e| match e.what {
                        What::Note { pitch, .. } => Some(pitch),
                        _ => None,
                    })
                    .collect();
                assert!(all.len() >= 3, "bar {k} of {way}: {all:?}");
                all.iter().map(|p| (p - all[0]) as i32 % 12).collect()
            };
            let major = up.contains(&4) && up.contains(&7) && root != 5;
            many += usize::from(major || up.contains(&11));
            // Where two neighbours are sung, the longer of them is in it.
            let bar = tune[k % 4];
            let beats = |d: i64| -> f64 {
                let same = |n: &&(i64, f64)| (n.0 - d).rem_euclid(7) == 0;
                bar.iter().filter(same).map(|n| n.1).sum()
            };
            if edit.starts_with("(dread") {
                let has = [0, 2, 4].map(|k| beats(root + k)).iter().sum::<f64>();
                assert!(has >= 2.0, "bar {k} of {way}: {bar:?}");
            }
        }
        (many, way)
    };
    let mut sweet = 0;
    for tune in &TUNES {
        for key in ["f harmonic", "f# locrian", "d minor", "e phrygian"] {
            for turn in 1..=6 {
                let (many, way) = bright(&format!("(dread theme {turn})"), tune, key);
                assert_eq!(many, 0, "{key}: {way}");
                sweet += bright(&format!("(harmonised-closely theme {turn})"), tune, key).0;
            }
        }
    }
    // (And that is what the other word makes of them.)
    println!("bright bars of 384 with `harmonised-closely`: {sweet}");
    assert!(sweet > 96, "{sweet}");
}

#[test]
fn a_free_tune_is_seated_whole() {
    use super::super::play::{gathered, seated};
    use crate::pattern::time::Q;
    let line = |bars: &[&[f32]]| -> Vec<(Q, Q, f32)> {
        let note = |k: usize, i: usize, p: f32| {
            let at = Q::bars(k as i64).plus(Q::sixteenths(4 * i as i64)).unwrap();
            (at, Q::sixteenths(4), p)
        };
        (bars.iter().enumerate())
            .flat_map(|(k, b)| b.iter().enumerate().map(move |(i, p)| note(k, i, *p)))
            .collect()
    };
    let reach = (50.0, 86.0);
    let ways = |l: &[f32]| -> Vec<i32> {
        l.windows(2)
            .map(|w| (w[1] - w[0]).signum() as i32)
            .collect()
    };
    let pitches = |l: &[(Q, Q, f32)]| l.iter().map(|n| n.2).collect::<Vec<f32>>();
    // One note of many too high, leapt to: it alone was folded, and the tune
    // went down where it goes up. Free, all of it is an octave lower.
    let low: &[f32] = &[64.0, 65.0, 67.0, 65.0];
    let tune = line(&[low, low, low, &[72.0, 87.0, 76.0, 72.0]]);
    let free = vec![true; tune.len()];
    let (at, wide) = seated(&tune, &free, &[Q::ZERO], reach, false);
    assert!(wide.is_empty());
    let down: Vec<f32> = pitches(&tune).iter().map(|p| p - 12.0).collect();
    assert_eq!(at, down);
    // What is not free is as it was, and so is a free tune that fits.
    let settled = vec![false; tune.len()];
    let (at, _) = seated(&tune, &settled, &[Q::ZERO], reach, false);
    assert_eq!(at, gathered(&tune, reach, false));
    let fits = line(&[low, low]);
    let (at, _) = seated(&fits, &[true; 8], &[Q::ZERO], reach, false);
    assert_eq!(at, pitches(&fits));
    // Two scenes that no octave has together have one each, and in each the
    // tune goes as it is written.
    let high: &[f32] = &[88.0, 90.0, 91.0, 88.0];
    let under: &[f32] = &[52.0, 50.0, 53.0, 52.0];
    let two = line(&[under, under, high, high]);
    let (at, wide) = seated(&two, &[true; 16], &[Q::ZERO, Q::bars(2)], reach, false);
    assert!(wide.is_empty(), "{wide:?}");
    assert_eq!(ways(&at[..8]), ways(&pitches(&two)[..8]));
    assert_eq!(ways(&at[8..]), ways(&pitches(&two)[8..]));
    // Four bars wider than the player are named, with what they span.
    let far = line(&[under, high, under, high]);
    let (_, wide) = seated(&far, &[true; 16], &[Q::ZERO], reach, false);
    assert_eq!(wide, [(Q::ZERO, 50.0, 91.0)]);
}

/// A page with a band that hears itself.
fn hearing(phrases: &str, sections: &str) -> Piece {
    let page = format!(
        "(use \"forms\") {phrases}
         (song t (bpm 120) (key d minor) (seed 7)
           (players (lead cello) (upper viola) (drums tight-kit) (deck tight-kit (tape 120 0.2)))
           {sections})"
    );
    piece_of("test", 0, page).unwrap_or_else(|e| panic!("{e}"))
}

/// What nobody heard is not quoted: a silence begun before the bars that are
/// asked for goes on in them, whoever was sent out stays out, and a note that
/// runs into a silence ends there.
#[test]
fn what_was_silenced_was_not_played() {
    let reply = "(phrase reply (tune (1 4)))";
    let written = |lines: &str| -> String {
        let p = hearing(
            reply,
            &format!(
                "(section 2 full {lines} (upper (loop (tune (3 4)))))
                 (section 1 full (rewrite reply (as (just-played lead 1))) (upper (free reply)))"
            ),
        );
        versions_of(&p, "reply")[0].to_owned()
    };
    let two = "(lead (tune (1 4) (5 2) (4 2)))";
    assert_eq!(written(two), "(tune (5 2) (4 2))");
    assert_eq!(written(&format!("(silence 8) {two}")), "(tune (- 4))");
    assert_eq!(written(&format!("(silence 6) {two}")), "(tune (- 2) (4 2))");
    assert_eq!(written(&format!("{two} (out 8 lead)")), "(tune (- 4))");
    assert_eq!(
        written(&format!("{two} (out 8 upper)")),
        "(tune (5 2) (4 2))"
    );
    // (The last beat of a held note is not heard, nor said.)
    let held = "(lead (tune (1 4) (5 4))) (out 1 lead)";
    assert_eq!(written(held), "(tune (5 3) (- 1))");
}

/// A player is who the page says, though an operator has the name: the page's
/// own, and one of a book, which goes on calling its own.
#[test]
fn a_player_is_not_swallowed_by_an_operator_of_its_name() {
    let of = |before: &str, who: &str, edit: &str| {
        let page = format!(
            "{before} (phrase theme (seq (tune (1 2) (3 2)) (tune (5 4))))
             (song t (bpm 120) (key d minor) (players ({who} cello))
               (section 2 full {edit} ({who} (loop (free theme)))))"
        );
        piece_of("test", 0, page).unwrap_or_else(|e| panic!("{who}: {e}"))
    };
    let own = of("(op soloist (x) here x)", "soloist", "");
    assert!(own.beats.len() == 3 && own.beats.iter().all(|b| &*b.who == "soloist"));
    // (`augmented` calls `paced`.)
    let slow = "(rewrite theme augmented)";
    let book = of("(use \"rewriting\")", "paced", slow);
    let plain = of("(use \"rewriting\")", "lead", slow);
    assert!(book.beats.iter().all(|b| &*b.who == "paced"));
    assert_eq!(versions_of(&book, "theme"), versions_of(&plain, "theme"));
    assert_eq!(book.beats.len(), plain.beats.len());
}

#[test]
fn what_was_just_played_is_written_down() {
    let call = "(phrase call (tune (1 1) (3 1/2) (- 1/2) (5 2)))
        (phrase reply (tune (- 4)))";
    // From the section before, and from inside one, as it is by then.
    let p = hearing(
        call,
        "(section 1 full (lead (free call)))
         (section 3 full (rewrite reply (as (just-played lead 1)))
           (upper (loop (free reply))) (lead (loop (free call)))
           (at 2 (rewrite call turned-round))
           (at 3 (rewrite reply (as (just-played lead 1)))))",
    );
    assert_eq!(
        versions_of(&p, "reply"),
        [
            "(tune (1 1) (3 1/2) (- 1/2) (5 2))",
            "(tune (3 1/2) (- 1/2) (5 2) (1 1))"
        ]
    );
    // What it is written down as sounds as it did.
    let of = |who: &str, bar: f64| -> Vec<(f64, f32)> {
        let on = |b: &&super::super::Beat| b.who == who && b.at >= bar && b.at < bar + 1.0;
        (p.beats.iter().filter(on))
            .filter_map(|b| match b.what {
                Sound::Note(n) => Some((((b.at - bar) * 16.0).round(), n)),
                _ => None,
            })
            .collect()
    };
    assert_eq!(of("lead", 0.0), of("upper", 1.0));
    assert_eq!(of("lead", 2.0), of("upper", 3.0));
    // Of several at once the highest; a note out of the key by its name; and a
    // silence is one, whether nobody had begun, or they were sent out.
    let p = hearing(
        "(phrase reply (tune (1 4)))",
        "(section 1 full (rewrite reply (as (just-played lead 1))) (lead (tune (1+f#5 2) (eb4 2))))
         (section 1 full (rewrite reply (as (just-played lead 1))) (lead (tune (1 4))) (upper (free reply)))
         (section 1 full (rewrite reply (as (just-played drums 1))) (lead (tune (1 4))) (out 4 lead))
         (section 1 full (rewrite reply (as (just-played lead 1))) (lead (tune (1 4))))",
    );
    assert_eq!(
        versions_of(&p, "reply"),
        [
            "(tune (- 4))",
            "(tune (f#5 2) (eb4 2))",
            "(tune (- 4))",
            "(tune (- 4))"
        ]
    );
    for (edit, said) in [
        ("(as (just-played nobody 1))", "no such player"),
        ("(as (just-played lead 40))", "sixteen at the most"),
        ("(as (just-struck drums cowbell 1))", "no drum"),
    ] {
        let line = format!("(section 1 full (rewrite theme {edit}) (lead theme))");
        let f = write(TUNE, &line).unwrap_err();
        assert!(f.said.contains(said), "{edit}: {f}");
    }
}

#[test]
fn an_accident_is_kept_and_a_dull_one_is_not() {
    let none = "\"X---------------\"";
    let usual = "\"----X-------X---\"";
    let taken = |snare: &str| {
        let p = hearing(
            &format!(
                "(phrase found {none})
                 (phrase groove (grid (kick \"X-------X-------\") (snare \"{snare}\")))"
            ),
            &format!(
                "(section 4 full (drums (loop groove)))
                 (section 1 full (rewrite found (accident drums snare {usual}))
                   (lead (pulse found (tune (1 4)))) (drums groove))"
            ),
        );
        versions_of(&p, "found")[0].to_owned()
    };
    let figure = taken("----X--X--X-----");
    assert_eq!(figure.to_lowercase(), "\"----x--x--x-----\"");
    // As the backbeat it is nothing new; on the beat, or once, no figure.
    // (And two that a cold listener took for a backbeat: a stroke more than
    // it, and one on the eighths alone.)
    for dull in [
        "----X-------X---",
        "X---X---X---X---",
        "----X-----------",
        "----X-------X-X-",
        "----X---X---X-X-",
    ] {
        assert_eq!(taken(dull), none, "{dull}");
    }
    // (Too few to be one alone, and one with the kick.)
    assert_eq!(
        taken("-------X--------").to_lowercase(),
        "\"x------xx-------\""
    );
    // A tape cut to pieces plays what is on no page, and it is found there.
    let p = hearing(
        &format!(
            "(phrase found {none})
             (phrase groove (grid (kick \"X-----X---------\") (snare {usual})))"
        ),
        &format!(
            "(section 8 full 1 (deck (loop (unravel 1 groove))))
             (section 1 full (rewrite found (accident deck snare {usual}))
               (lead (pulse found (tune (1 4)))))"
        ),
    );
    let found = versions_of(&p, "found")[0];
    println!("found: {found}");
    assert!(!p.page.contains(found), "{found}");
    // And the same number finds the same.
    let again = piece_of("test", 0, p.page.clone()).unwrap();
    assert_eq!(versions_of(&again, "found")[0], found);
}
