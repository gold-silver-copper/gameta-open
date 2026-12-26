//! Tape cut in its text: what each edit of `songs/splicing.vau` writes, and
//! that what is written is what is heard.

use super::super::books::shelf;
use super::super::music::What;
use super::super::play::Song;
use super::super::song;

const PAGE: &str = "(use \"editor\") (use \"rewriting\") (use \"splicing\")
(phrase amen (reel 150 0.3 (grid (kick \"X---------------\") (snare \"----X-------X---\"))))
(phrase rush (reel 150 0.3 (grid (kick \"XXXXXXXXXXXXXXXX\"))))
(phrase first-break (spliced amen (bar 1 2 3 4) (bar 1 2 3 4)))
(phrase break first-break)
(phrase theme (tune (1 1) (2 1) (3 1) (4 1) (5 4)))
(phrase singing (spliced theme (bar 1 2 3 4) (bar 1 2 3 4)))
(phrase rule (then (cut-at 1 4 (roll 2 1 0)) (swapped 2 2 3)))";

fn played(meter: &str, sections: &str) -> Song {
    let text = format!(
        "{PAGE} (song t (bpm 150) (key c major) (meter {meter}) \
         (players (drums tight-kit) (lead cello)) {sections})"
    );
    song("page", &text, shelf).unwrap_or_else(|e| panic!("{e}"))
}

/// What a phrase has become after these edits, as it is written.
fn became(meter: &str, phrase: &str, edits: &str) -> String {
    let lines = format!("(section 2 full (rewrite {phrase} {edits}) (drums (loop break)))");
    let text = format!(
        "{PAGE} (song t (bpm 150) (key c major) (meter {meter}) \
         (players (drums tight-kit) (lead cello)) {lines})"
    );
    let (_, told) = super::super::told("page", &text, shelf, false).unwrap();
    (told.iter())
        .filter_map(|t| t.wrote.as_ref())
        .find(|(said, _)| said.starts_with("(rewrite "))
        .map(|(_, wrote)| wrote.to_string())
        .unwrap()
}

/// The sixteenth of its tape each beat of the drums begins on.
fn cues(s: &Song) -> Vec<Option<i64>> {
    let beats = (s.music.len.0.to_f64() * 4.0) as usize;
    (0..beats)
        .map(|b| {
            s.music.events.iter().find_map(|e| match &e.what {
                What::Read(r) if (e.at.to_f64() - b as f64 / 4.0).abs() < 1e-9 => Some(r.cue % 16),
                _ => None,
            })
        })
        .collect()
}

#[test]
fn an_edit_writes_what_it_does_to_the_beat_it_does_it_to() {
    for (edit, wrote) in [
        (
            "(cut-at 1 4 (roll 2 1 0))",
            "(bar 1 2 3 (roll 2 1 0 4)) (bar 1 2 3 4)",
        ),
        (
            "(cut-at 2 3 backwards)",
            "(bar 1 2 3 4) (bar 1 2 (backwards 3) 4)",
        ),
        // (Cut again, it is the tape's own beat that is cut.)
        (
            "(cut-at 2 3 backwards) (cut-at 2 3 (again 1/8))",
            "(bar 1 2 3 4) (bar 1 2 (again 1/8 3) 4)",
        ),
        (
            "(cut-at 1 2 backwards) (swapped 1 2 4)",
            "(bar 1 4 3 (backwards 2)) (bar 1 2 3 4)",
        ),
        (
            "(let-in rush 2)",
            "(bar 1 2 3 4) (bar 1 2 (from rush 3) (from rush 4))",
        ),
        // (One beat of a bar is taken out, and no more.)
        (
            "(cut-at 1 2 taken-out) (cut-at 1 3 taken-out)",
            "(bar 1 (taken-out 2) 3 4) (bar 1 2 3 4)",
        ),
        ("rule", "(bar 1 2 3 (roll 2 1 0 4)) (bar 1 3 2 4)"),
    ] {
        assert_eq!(
            became("1", "break", edit),
            format!("(spliced amen {wrote})"),
            "{edit}"
        );
    }
    let worn = became("1", "break", "(worn-by 0.15)");
    assert!(worn.starts_with("(spliced (reel 150 0.45 "), "{worn}");
    let copy = became("1", "break", "(cut-at 1 2 backwards) (dubbed 0.6)");
    assert_eq!(
        copy,
        "(spliced (dub 0.6 (spliced amen (bar 1 (backwards 2) 3 4) (bar 1 2 3 4))) \
         (bar 1 2 3 4) (bar 1 2 3 4))"
    );
    // (There is no fourth beat in three: the third is cut.)
    let three = became("3/4", "break", "(cut-at 1 4 backwards) (swapped 2 3 4)");
    assert_eq!(
        three,
        "(spliced amen (bar 1 2 (backwards 3) 4) (bar 1 3 2 4))"
    );
}

#[test]
fn a_rule_moves_on_and_leaves_the_first_beat_alone() {
    let on = became("1", "rule", "(moved-on 7 1)");
    assert_eq!(on, "(then (cut-at 8 2 (roll 2 1 0)) (swapped 1 2 3))");
    let by = became("1", "rule", "(cut-by backwards)");
    assert_eq!(by, "(then (cut-at 1 4 backwards) (swapped 2 2 3))");
}

#[test]
fn what_is_written_is_what_is_heard() {
    let s = played(
        "1",
        "(section 2 full (drums (loop break)))
         (section 2 full (rewrite break (swapped 1 2 4)) (drums (loop break)))
         (section 2 full (drums (loop break)))
         (section 2 full (drums (loop first-break)))",
    );
    let c = cues(&s);
    let whole = [0, 4, 8, 12, 0, 4, 8, 12].map(Some);
    assert_eq!(c[..8], whole);
    let cut = [0, 12, 8, 4, 0, 4, 8, 12].map(Some);
    assert_eq!(c[8..16], cut);
    // (And it is so still; the first break is as it was.)
    assert_eq!(c[16..24], cut);
    assert_eq!(c[24..], whole);
}

/// A tune spliced and not yet cut is the tune: no note of it is struck again
/// at a beat it is held over. Cut, its beats change places as a drum's do.
#[test]
fn a_tune_is_cut_as_a_drum_is() {
    let notes = |s: &Song, from: f64| -> Vec<(f64, f64, f32)> {
        (s.music.events.iter())
            .filter(|e| (from..from + 2.0).contains(&e.at.to_f64()))
            .filter_map(|e| match e.what {
                What::Note { pitch, .. } => {
                    Some((4.0 * (e.at.to_f64() - from), 4.0 * e.len.to_f64(), pitch))
                }
                _ => None,
            })
            .collect()
    };
    let s = played(
        "1",
        "(section 2 full (lead (loop theme)))
         (section 2 full (lead (loop singing)))
         (section 2 full (rewrite singing (swapped 1 2 3)) (lead (loop singing)))",
    );
    assert_eq!(notes(&s, 0.0), notes(&s, 2.0));
    let pitches: Vec<f32> = notes(&s, 4.0).iter().map(|n| n.2).collect();
    assert_eq!(pitches, [60.0, 64.0, 62.0, 65.0, 67.0]);
}

#[test]
fn two_tapes_take_turns_by_two_bars() {
    let s = played(
        "1",
        "(section 8 full (rewrite break (swapped 1 2 3) (swapped 2 2 3))
           (drums (against first-break break)))",
    );
    let c = cues(&s);
    for (bar, own) in c.chunks(4).enumerate() {
        let want = if bar / 2 % 2 == 0 {
            [0, 4, 8, 12]
        } else {
            [0, 8, 4, 12]
        };
        assert_eq!(own, want.map(Some), "bar {}", bar + 1);
    }
}
