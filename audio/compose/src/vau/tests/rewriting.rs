//! Songs that rewrite their own phrases as they go.

use super::super::books::shelf;
use super::super::music::What;
use super::super::play::Song;
use super::super::read::Fault;
use super::super::{Piece, song};

const TUNE: &str = "(phrase theme (tune (1 1) (2 1) (3 1) (4 1)))";

fn write(before: &str, sections: &str) -> Result<Song, Fault> {
    let text = format!(
        "(use \"rewriting\") {before} (song t (bpm 120) (key d minor) \
         (players (lead cello) (drums tight-kit) (deck tape-deck)) {sections})"
    );
    song("page", &text, shelf)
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
