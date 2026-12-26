//! Hearing what comes: `(into-next 4 (their lead))`.

use super::super::music::{Event, What};
use super::super::{GENRES, page as page_of, shelf};
use super::*;
use synth::instruments::node::Drum;

/// A riff of two bars, the second with a hole at its end, and another.
const RIFF: &str = "(phrase riff (seq (tune (1 1/4) (- 1/4) (1 1/4) (1 1/4) (- 3)) (tune (1 1/4) (- 3/4) (5 1/4) (- 11/4))))
    (op other (m) here '(seq (tune (3 1/4) (- 1/2) (4 1/4) (- 3)) (tune (3 1/4) (- 15/4))))
    (phrase beat (grid (kick \"X---\")))";
const CHANGED: &str = "(lead (loop riff)) (at 5 (rewrite riff other))";
const HEARS: &str = "(drums (par (loop beat) (into-next 4 (their lead))))";

fn toms(s: &Song) -> Vec<&Event> {
    let tom = |e: &&Event| {
        matches!(
            e.what,
            What::Hit {
                drum: Drum::HighTom | Drum::MidTom | Drum::FloorTom | Drum::Snare,
                ..
            }
        )
    };
    s.music.events.iter().filter(tom).collect()
}

fn played_by<'a>(s: &'a Song, who: &str) -> Vec<&'a Event> {
    let theirs = |e: &&Event| e.part.as_deref() == Some(who);
    s.music.events.iter().filter(theirs).collect()
}

#[test]
fn a_drummer_fills_into_a_riff_as_it_will_be() {
    let s = write(8, RIFF, &format!("{CHANGED} {HEARS}")).unwrap();
    // The one place where something else comes than came last time: the end
    // of the fourth bar, with what the fifth begins with.
    let fill = toms(&s);
    let at: Vec<f64> = fill.iter().map(|e| e.at.to_f64()).collect();
    assert_eq!(at, [3.5, 3.0 + 11.0 / 16.0]);
    let comes: Vec<&Event> = (played_by(&s, "lead").into_iter())
        .filter(|e| (4.0..4.5).contains(&e.at.to_f64()))
        .collect();
    assert_eq!(comes.len(), 2);
    for (tom, note) in fill.iter().zip(&comes) {
        assert_eq!(tom.part.as_deref(), Some("drums"));
        assert_eq!(tom.at.plus(Q::ratio::<1, 2>()), Ok(note.at));
        // Its light is the note's own place, for the drums, before it sounds.
        assert_eq!(tom.by, note.by);
        let lit = |t: &music::Told| t.site == note.by && t.who.as_deref() == Some("drums");
        let lights = s.music.told.iter().chain(&s.music.lights()).any(lit);
        assert!(lights, "{} is lit for the drums", note.by);
    }
    // Where a bar is cut short, so is the hole: the fill is all before the cut.
    let short = format!(
        "{RIFF} (song t (bpm 120) (key d minor) (meter 7/8) (players (lead cello) (drums tight-kit)) (section 8 full {CHANGED} {HEARS}))"
    );
    assert_eq!(toms(&song("t", &short, books).unwrap()).len(), 2);
    // A riff that only goes round has no news in it.
    let s = write(8, RIFF, &format!("(lead (loop riff)) {HEARS}")).unwrap();
    assert!(toms(&s).is_empty());
}

#[test]
fn what_a_listener_plays_is_rewritten_with_the_rest() {
    let more = "(op doubled (m) here '(grid (kick \"X-\")))";
    let both = format!("{CHANGED} (at 5 (rewrite beat doubled))");
    let kicks = |drums: &str| -> Vec<Q> {
        let s = write(8, &format!("{RIFF} {more}"), &format!("{both} {drums}")).unwrap();
        (played_by(&s, "drums").iter())
            .filter(|e| {
                matches!(
                    e.what,
                    What::Hit {
                        drum: Drum::Kick,
                        ..
                    }
                )
            })
            .map(|e| e.at)
            .collect()
    };
    let plain = kicks("(drums (loop beat))");
    assert_eq!(plain.len(), 4 * 4 + 4 * 8);
    assert_eq!(kicks(HEARS), plain);
}

#[test]
fn nobody_listens_to_whoever_hears_what_comes() {
    let listens = "(lead (loop (pulse (struck kick (their drums)) (tune (1 4)))))";
    write(4, RIFF, &format!("{listens} (drums (loop beat))")).unwrap();
    let refused = |body: &str| {
        let e = write(4, RIFF, body).map(|s| s.music.events.len());
        let e = e.expect_err("refused").to_string();
        assert!(e.contains("hears what comes"), "{e}");
    };
    refused(&format!("{listens} {HEARS}"));
    // Nor one of them to another, nor by another name for it.
    refused(
        "(lead (loop (tune 1 (- 3)))) (lead (into-next 4 (their drums))) (drums (into-next 4 (their lead)))",
    );
    let named = format!("{RIFF} (phrase fills (into-next 4 (their lead)))");
    let e = write(
        4,
        &named,
        &format!("{listens} (drums (par (loop beat) fills))"),
    );
    let e = e.map(|_| ()).expect_err("refused").to_string();
    assert!(e.contains("hears what comes"), "{e}");
    // Nor to what they are playing while they play it.
    let book = format!("(use \"rewriting\") {RIFF}");
    let now =
        format!("(lead (loop riff)) (at 3 (rewrite beat (as (just-struck drums kick 1)))) {HEARS}");
    let e = write(4, &book, &now).map(|_| ()).expect_err("refused");
    assert!(e.to_string().contains("hears what comes"), "{e}");
}

/// What a page comes to, note for note and light for light.
fn all_of(text: &str) -> Song {
    song("page", text, shelf).unwrap_or_else(|f| panic!("{f}"))
}

fn moved(a: &Song, b: &Song) -> bool {
    a.music != b.music || a.versions != b.versions
}

#[test]
fn nothing_moves_in_a_song_that_does_not_say_the_word() {
    for genre in GENRES {
        let text = page_of(genre, 1).unwrap();
        // (Said where nobody plays it: every line is asked, and none hears.)
        let said = format!("{text}\n(op never-played () here (into-next 4 (their nobody)))");
        assert!(!moved(&all_of(&text), &all_of(&said)), "{genre}");
    }
    // And it is seen where one does.
    let page = |drums: &str| {
        format!(
            "{RIFF} (song t (bpm 120) (key d minor) (players (lead cello) (drums tight-kit)) (section 8 full {CHANGED} {drums}))"
        )
    };
    let hears = page("(drums (par (loop beat) (into-next 4 (their lead))))");
    let deaf = page("(drums (par (loop beat) (into-next 4 (rest 32))))");
    let plain = page("(drums (par (loop beat) (rest 32)))");
    assert!(moved(&all_of(&hears), &all_of(&deaf)));
    let strokes = |t: &str| toms(&all_of(t)).len();
    assert_eq!((strokes(&deaf), strokes(&plain)), (0, 0));
}
