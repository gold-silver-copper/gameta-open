use super::music::What;
use super::read::{page, read};
use super::*;
use crate::pattern::time::Q;

const HYMN: &str = include_str!("../../songs/hymn.vau");
const SONGS: [(&str, &str); 2] = [
    (
        "drowned-signal",
        include_str!("../../songs/drowned-signal.vau"),
    ),
    ("sunken-keep", include_str!("../../songs/sunken-keep.vau")),
];

fn books(name: &str) -> Option<String> {
    (name == "hymn").then(|| HYMN.to_owned())
}

/// The song `body` makes in one full section of `bars`, a cello its lead.
fn write(bars: i64, before: &str, body: &str) -> Result<Song, read::Fault> {
    let text = format!(
        "{before}\n(song t (bpm 120) (key d minor)\n(players (lead cello) (drums tight-kit))\n(section {bars} full {body}))"
    );
    song("t", &text, books)
}

fn notes(s: &Song) -> Vec<(Q, f32, f32)> {
    (s.music.events.iter())
        .filter_map(|e| match e.what {
            What::Note { pitch, vel, .. } => Some((e.at, pitch, vel)),
            _ => None,
        })
        .collect()
}

#[test]
fn an_unplayed_phrase_is_performed_anew_each_time() {
    let s = write(4, "", "(lead (build 4 (hold 1)))").unwrap();
    let n = notes(&s);
    assert_eq!(n.len(), 4);
    assert!(n.windows(2).all(|w| w[0].2 < w[1].2), "each hotter: {n:?}");
    // Played before it is handed over, it is one performance four times.
    let played = "(op flat (n m) here (for k n (eval m (under here (heat (/ k n))))))";
    let s = write(4, played, "(lead (flat 4 (with (bars 1) (hold 1))))").unwrap();
    assert!(notes(&s).windows(2).all(|w| w[0].2 == w[1].2));
}

#[test]
fn an_operator_reads_how_its_operand_was_written() {
    let s = write(
        4,
        "(phrase p (seq 1 (tune 2 3) (tune 5)))",
        "(lead (tease p))",
    );
    assert!(s.is_err(), "a number is no music");
    let s = write(
        4,
        "(phrase p (seq (tune 1) (tune 2 3) (tune 5)))",
        "(lead (tease p))",
    );
    let pitches: Vec<f32> = notes(&s.unwrap()).iter().map(|n| n.1).collect();
    assert_eq!(pitches, [62.0, 64.0, 65.0]);
}

#[test]
fn names_are_where_they_were_written_and_the_world_where_they_are_said() {
    // `riff` inside the operator is its own, not the caller's; the key it
    // is played in is the caller's.
    let before = "(phrase riff (tune 1))
        (op quoted (n) here (seq riff (tune 5)))
        (op shadow ('m) here (phrase riff (tune 3)) (eval m here))";
    let s = write(1, before, "(lead (with (key e) (shadow (quoted 1))))").unwrap();
    let pitches: Vec<f32> = notes(&s).iter().map(|n| n.1).collect();
    assert_eq!(pitches, [64.0, 71.0]);
}

#[test]
fn vary_changes_the_lines_it_names_and_no_others() {
    let before =
        "(phrase drop (section 4 full (lead (tune (1 16))) (drums (loop (grid (kick \"X---\"))))))";
    let of = |body: &str| {
        let text = format!(
            "{before} (song t (bpm 120) (key d minor) (players (lead cello) (drums tight-kit)) {body})"
        );
        song("t", &text, books)
    };
    let (a, b) = (
        of("drop").unwrap(),
        of("(vary drop (lead (tune (5 16))))").unwrap(),
    );
    let hits = |s: &Song| -> Vec<_> {
        (s.music.events.iter())
            .filter(|e| matches!(e.what, What::Hit { .. }))
            .map(|e| (e.at, e.what.clone()))
            .collect()
    };
    assert_eq!(hits(&a), hits(&b));
    assert_ne!(notes(&a), notes(&b));
    assert!(notes(&of("(vary drop (no lead))").unwrap()).is_empty());
    let wrong = of("(vary drop (no bass))").unwrap_err();
    assert!(wrong.said.contains("no `bass` line"), "{wrong}");
}

#[test]
fn a_fault_names_the_expression_and_the_word_meant() {
    let text = "(song t (bpm 120) (key d minor)\n  (players (lead cello))\n  (section 4 full\n    (lead (bulid 2 (hold 1)))))";
    let f = song("drop.vau", text, books).unwrap_err();
    assert_eq!(
        f.to_string(),
        "drop.vau:4:12: no word `bulid` (did you mean `build`?)"
    );
    for (body, said) in [
        ("(lead (loop (seq)))", "never fills"),
        ("(at 9 (lead (tune 1)))", "past the end"),
        (
            "(drums (loop (chop (grid (kick \"X---x---X---x---\")) \"abc\")))",
            "3 letters, not 16",
        ),
        (
            "(drums (half-time (mangle 1 (grid (kick \"X---x---X---x---\")))))",
            "stretch what is played",
        ),
        ("(lead (tune (h4 1)))", "not a note"),
    ] {
        let f = write(4, "", body).unwrap_err();
        assert!(f.said.contains(said), "{body}: {f}");
    }
    let f = write(1, "(phrase low (tune 1))", "(lead low)").unwrap_err();
    assert!(f.said.contains("a word already"), "{f}");
    let f = write(1, "(op again () here (again))", "(lead (again))").unwrap_err();
    assert!(f.said.contains("forever"), "{f}");
    let f = write(1, "", "(lead (tune 1)").unwrap_err();
    assert!(f.said.contains("never closed"), "{f}");
}

#[test]
fn silence_stops_everyone_and_their_tails() {
    let s = write(
        2,
        "",
        "(lead (hold 1)) (drums (loop (grid (kick \"X---\")))) (at 2 (silence 2))",
    );
    let (score, said) = play::score(&s.unwrap()).unwrap();
    assert!(said.is_empty(), "{said:?}");
    let audio = crate::pattern::measure::render(&score, 1.0).unwrap();
    let rate = crate::pattern::lower::RATE as usize;
    let level = |from: f64, to: f64| {
        let x = &audio[2 * (from * rate as f64) as usize..2 * (to * rate as f64) as usize];
        x.iter().fold(0f32, |m, v| m.max(v.abs()))
    };
    // (Bar 2 starts at 2 s; its first half is silent.)
    assert!(level(1.0, 1.9) > 0.05);
    assert!(level(2.1, 2.95) < 1e-3, "{}", level(2.1, 2.95));
    assert!(level(3.05, 3.9) > 0.05);
}

#[test]
fn a_page_is_laid_out_one_way_and_means_the_same() {
    for (name, text) in SONGS.into_iter().chain([("hymn", HYMN), ("words", WORDS)]) {
        let once = page(&read(name, text).unwrap());
        assert_eq!(page(&read(name, &once).unwrap()), once, "{name}");
        assert!(once.lines().all(|l| l.chars().count() < 100), "{name}");
        if name.contains('-') {
            let song = |t: &str| score(name, t, books).unwrap().0;
            assert!(song(text) == song(&once), "{name}");
        }
    }
}

#[test]
fn one_theme_is_two_songs_and_every_player_can_play_it() {
    let tunes: Vec<Vec<f32>> = (SONGS.iter())
        .map(|(name, text)| {
            let (a, said) = score(name, text, books).unwrap();
            assert!(said.is_empty(), "{name}: {said:?}");
            assert!(a == score(name, text, books).unwrap().0, "{name}");
            assert!(
                !text.contains("(op "),
                "{name}: a song uses words, a book makes them"
            );
            notes(&song(name, text, books).unwrap())
                .iter()
                .map(|n| n.1)
                .collect()
        })
        .collect();
    assert_ne!(tunes[0], tunes[1]);
}

/// Everything a score's parts play before bar `to`, a line each.
fn heard(s: &Score, to: Q) -> Vec<String> {
    use crate::pattern::score::Part;
    let mut out = Vec::new();
    for (name, p) in s.parts() {
        match p {
            Part::Tape { tape, .. } => {
                let cuts: Vec<_> = tape.phrases.iter().filter(|c| c.at < to).collect();
                if !cuts.is_empty() {
                    out.push(format!("{name} {:?} {cuts:?}", tape.take));
                }
            }
            Part::Voiced { voice, .. } => out.extend(
                (voice.placed().iter())
                    .filter(|n| n.0 < to)
                    .map(|n| format!("{name} {n:?}")),
            ),
            _ => {}
        }
    }
    out
}

#[test]
fn an_edit_is_heard_where_it_was_made_and_nowhere_before() {
    let (name, text) = SONGS[0];
    let edit = include_str!("../../songs/edits/drowned-signal.vau");
    let (a, b) = (
        score(name, text, books).unwrap().0,
        score(name, edit, books).unwrap().0,
    );
    let drop = a
        .chart
        .sections
        .iter()
        .filter(|s| s.name.starts_with("full"));
    let second = drop.map(|s| s.span).nth(1).unwrap();
    assert_eq!(heard(&a, second.from()), heard(&b, second.from()));
    assert_ne!(heard(&a, second.to()), heard(&b, second.to()));
    // What is written after it is the same too (a cellist who has just
    // played something else may bow it otherwise).
    let after = |text: &str| -> Vec<_> {
        let events = song(name, text, books).unwrap().music.events;
        (events.into_iter())
            .filter(|e| e.at >= second.to())
            .map(|e| (e.at, e.len, e.part, e.what))
            .collect()
    };
    assert!(after(text) == after(edit));
}

#[test]
fn a_piece_says_which_expressions_sound_and_when() {
    fn sent<T: Send + 'static>(_: &T) {}
    for (genre, number) in GENRES.into_iter().flat_map(|g| (0..40).map(move |n| (g, n))) {
        let p = piece(genre, number).unwrap();
        sent(&p);
        assert!(p.score == piece(genre, number).unwrap().score, "{genre} {number}");
        let end = p.score.chart.end.to_f64();
        let lines: Vec<&str> = p.page.lines().collect();
        assert!(p.lit.iter().any(|l| l.who.is_some()));
        // (What sounds is in a section, or is a phrase one called.)
        let grid = lines.iter().position(|l| l.contains("(grid")).map(|l| l as u32 + 1);
        let taped = p.page.contains("(mangle") && genre == "breakcore";
        assert!(!taped || p.lit.iter().all(|l| Some(l.line) != grid || l.from > 0.0), "{genre} {number}");
        for l in &p.lit {
            assert!(l.from >= 0.0 && l.to <= end + 1e-9, "{l:?}");
            let line = lines[l.line as usize - 1];
            let c = line.chars().nth(l.col as usize - 1).unwrap();
            assert!(!c.is_whitespace(), "{l:?}: {line}");
        }
    }
}

#[test]
fn a_loop_can_become_something_else() {
    let s = write(4, "", "(lead (loop (wander 0 (tune (1 4)))))").unwrap();
    let whole: Vec<Q> = notes(&s).iter().map(|n| n.0).collect();
    assert!(whole.len() >= 4, "{whole:?}");
    let up = "(op once (k) here (become '(once ,(+ k 1))) (step '(tune (,k 4)) here))";
    let s = write(4, up, "(lead (loop (once 1)))").unwrap();
    let pitches: Vec<f32> = notes(&s).iter().map(|n| n.1).collect();
    assert_eq!(pitches, [62.0, 64.0, 65.0, 67.0]);
}

#[test]
fn the_ways_of_wandering_are_what_they_say() {
    for (k, n) in [(3, 8), (5, 16), (7, 16), (5, 12)] {
        let e = chance::euclid(k, n, 0);
        assert_eq!(e.chars().filter(|c| *c == 'x').count() as i64, k);
        // As even as it goes: two gaps at most, one step apart.
        let on: Vec<usize> = e.char_indices().filter(|c| c.1 == 'x').map(|c| c.0).collect();
        let mut gaps: Vec<usize> = on.windows(2).map(|w| w[1] - w[0]).collect();
        gaps.push(on[0] + n as usize - on[on.len() - 1]);
        let (lo, hi) = (gaps.iter().min().unwrap(), gaps.iter().max().unwrap());
        assert!(hi - lo <= 1, "{e}");
    }
    let golden: Vec<f64> = (0..8).map(|k| chance::golden(f64::from(k))).collect();
    let mut fifths: Vec<usize> = golden.iter().map(|g| (g * 5.0) as usize).collect();
    assert!(fifths.windows(2).all(|w| w[0] != w[1]), "never twice running");
    fifths.sort_unstable();
    fifths.dedup();
    assert_eq!(fifths.len(), 5);
    for x in 0..200 {
        let (a, b) = (chance::drift(3, f64::from(x) / 20.0), chance::drift(3, f64::from(x + 1) / 20.0));
        assert!(a.abs() <= 1.0 && (a - b).abs() < 0.2);
    }
}
