//! Songs that rewrite their own phrases as they go.

use super::super::books::shelf;
use super::super::music::What;
use super::super::play::Song;
use super::super::read::Fault;
use super::super::read::{Node, page, read};
use super::super::{Lit, Piece, Sound, piece_of, song};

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
            "(pulse \"X-x-x---\" theme)",
            "(pulse \"X-X-X---X---X-X-\" theme)"
        ]
    );
    assert_eq!(versions_of(&p, "beat").len(), 1);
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

fn sections(trees: &[Node]) -> Vec<Node> {
    let song = trees.iter().find(|t| t.head() == Some("song")).unwrap();
    let lines = song.list().unwrap().iter();
    lines
        .filter(|l| l.head() == Some("section"))
        .cloned()
        .collect()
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
fn unheard(p: &Piece) -> (usize, Vec<String>) {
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

#[test]
fn a_living_song_goes_somewhere_and_comes_home() {
    let mut journeys = std::collections::BTreeSet::new();
    let mut kinds = std::collections::BTreeSet::new();
    for n in 0..40 {
        let p = living(n);
        assert!(!p.page.contains("other-"), "{n}: a way prepared in advance");
        let trees = read("page", &p.page).unwrap();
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
        // (It fills four bars or eight, however it is written.)
        for t in &theme {
            let long = beats(&read("t", t).unwrap()[0]);
            assert!(long == 16.0 || long == 32.0, "{n}: {long} beats: {t}");
        }
        // (Every hard section lands: a kick, and a low end, on its one.)
        let mut at = 0.0;
        for s in sections(&trees) {
            let s = s.list().unwrap();
            if s[2].word() == Some("full") {
                let there = |hit: &dyn Fn(&Sound) -> bool| {
                    (p.beats.iter()).any(|b| (b.at - at).abs() < 0.02 && hit(&b.what))
                };
                assert!(there(&|w| *w == Sound::Kick), "{n}: no kick at bar {at}");
                let low = |w: &Sound| matches!(w, Sound::Note(p) if *p < 48.0);
                assert!(there(&low), "{n}: no low end at bar {at}");
            }
            at += s[1].to_string().parse::<f64>().unwrap();
        }
        journeys.insert(theme.concat());
        let style = p.page.split("(style ").nth(1).unwrap();
        kinds.insert(style.split(')').next().unwrap().to_owned());
        if n % 4 == 0 {
            let (edits, idle) = unheard(&p);
            assert!(idle.is_empty(), "{n}: nobody hears {idle:#?}");
            assert!(edits >= 5, "{n}: {edits} edits are heard");
        }
    }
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
