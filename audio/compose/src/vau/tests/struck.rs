//! A note that is struck has no way into it: neither its slur nor its slide.

use crate::vau::books;
use crate::vau::music::{Event, What};

/// What `lead` plays of a line, in four bars of four.
fn played(line: &str) -> Vec<Event> {
    let page = format!(
        "(use \"forms\") (song t (bpm 60) (key d minor) (players (lead horn))
         (section 12 full (lead {line})))"
    );
    let song = crate::vau::song("page", &page, books::shelf).unwrap();
    let mine = |e: &Event| e.part.as_deref() == Some("lead") && matches!(e.what, What::Note { .. });
    song.music.events.into_iter().filter(mine).collect()
}

/// Whether a note is slurred, and what it says of itself.
fn says(e: &Event) -> (bool, Vec<&str>) {
    let What::Note { joined, marks, .. } = &e.what else {
        panic!("no note: {e:?}")
    };
    let words = marks.iter().flat_map(|all| all.iter()).map(|m| &*m.word);
    (*joined, words.collect())
}

/// The notes that are struck and yet slid into.
fn slid_and_struck(all: &[Event]) -> usize {
    let wrong = |e: &&Event| matches!(says(e), (false, words) if words.contains(&"slide"));
    all.iter().filter(wrong).count()
}

const SIGH: &str = "(tune (2 2) (1 2 joined (slide 0.2) (vibrato 2)))";

#[test]
fn a_stroke_takes_the_slur_and_the_slide_and_nothing_else() {
    // (The third stroke is in the middle of the note that is slid into.)
    let all = played(&format!("(pulse \"x-------x---x---\" {SIGH})"));
    let told: Vec<_> = all.iter().map(says).collect();
    let rocked = (false, vec!["vibrato"]);
    assert_eq!(told, [(false, vec![]), rocked.clone(), rocked]);
    assert_eq!(slid_and_struck(&all), 0);
}

#[test]
fn the_musics_own_notes_keep_both() {
    let own = (true, vec!["slide", "vibrato"]);
    for line in [
        SIGH.to_owned(),
        format!("(pulse \"================\" {SIGH})"),
    ] {
        let all = played(&line);
        let told: Vec<_> = all.iter().map(says).collect();
        assert_eq!(told, [(false, vec![]), own.clone()], "{line}");
    }
}

#[test]
fn a_long_note_taken_again_after_a_breath_is_struck() {
    let all = played("(tune (2 1) (1 44 joined (slide 0.2) (vibrato 2)))");
    let long: Vec<_> = all.iter().skip(1).map(says).collect();
    assert!(long.len() >= 2, "one breath is enough for it: {long:?}");
    assert!(long.iter().all(|n| n.1.contains(&"vibrato")), "{long:?}");
    assert!(long.iter().skip(1).all(|n| !n.0), "{long:?}");
    assert_eq!(slid_and_struck(&all), 0, "{long:?}");
}

#[test]
fn a_struck_note_that_kept_its_slide_is_caught() {
    let mut all = played(SIGH);
    assert_eq!(slid_and_struck(&all), 0);
    for e in &mut all {
        if let What::Note { joined, .. } = &mut e.what {
            *joined = false;
        }
    }
    assert_eq!(slid_and_struck(&all), 1);
}
