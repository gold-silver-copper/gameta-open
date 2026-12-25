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
fn a_living_song_is_never_done_writing_itself() {
    let (mut last, mut few) = (std::collections::BTreeSet::new(), Vec::new());
    for n in 0..40 {
        let p = living(n);
        assert!(!p.page.contains("other-"), "{n}: a way prepared in advance");
        let became = |phrase: &str| -> Vec<&str> {
            let said = format!("(rewrite {phrase} ");
            (p.steps.iter())
                .filter(|s| s.said.starts_with(&said))
                .map(|s| s.wrote.as_str())
                .collect()
        };
        let theme = became("theme");
        assert_eq!(theme.len(), 11, "{n}");
        assert!(theme.windows(2).all(|w| w[0] != w[1]), "{n}: {theme:#?}");
        assert_eq!(became("rule").len(), 3, "{n}");
        // (It still fills its four bars, and can still be sung.)
        for (what, beats) in theme.iter().map(|t| (t, beats(t))) {
            assert!((beats - 16.0).abs() < 1e-9, "{n}: {beats} beats: {what}");
        }
        // (And goes on: a rule that undoes itself says two tunes in turn.)
        let ways: std::collections::BTreeSet<&str> = theme.iter().copied().collect();
        println!("{n} {}: {} tunes of 11", p.name, ways.len());
        few.extend((ways.len() < 8).then_some((n, ways.len())));
        // (The bass keeps the one it began on.)
        for line in became("low-line") {
            assert!(line.contains("(pulse \"X"), "{n}: {line}");
        }
        last.insert(theme[10].to_owned());
    }
    assert!(few.is_empty(), "songs that go round: {few:?}");
    assert!(last.len() >= 36, "{} ends in 40 songs", last.len());
}

fn beats(tune: &str) -> f64 {
    let trees = super::super::read::read("t", tune).unwrap();
    (trees[0].list().unwrap().iter().skip(1))
        .map(|n| match &n.list().unwrap()[1].form {
            super::super::read::Form::Num(q, _) => q.to_f64(),
            other => panic!("{other:?}"),
        })
        .sum()
}

#[test]
fn a_style_by_its_name_is_the_one_drawn() {
    use super::super::{page, page_as, style};
    for genre in super::super::GENRES {
        for n in 0..6 {
            // (Whoever is drawn, asked for by name, writes the same song.)
            let drawn = style(genre, n).unwrap_or_else(|| panic!("{genre} {n}: no style said"));
            let (drawn, named) = (page(genre, n), page_as(genre, &drawn, n));
            assert_eq!(drawn, named, "{genre} {n}");
        }
        assert!(page_as(genre, "nobody's", 0).is_err(), "{genre}");
    }
}
