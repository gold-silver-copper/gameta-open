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
    for (genre, number) in GENRES
        .into_iter()
        .flat_map(|g| (0..40).map(move |n| (g, n)))
    {
        let p = piece(genre, number).unwrap();
        sent(&p);
        assert!(
            p.score == piece(genre, number).unwrap().score,
            "{genre} {number}"
        );
        let end = p.score.chart.end.to_f64();
        let lines: Vec<&str> = p.page.lines().collect();
        assert!(p.lit.iter().any(|l| l.who.is_some()));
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
        let on: Vec<usize> = e
            .char_indices()
            .filter(|c| c.1 == 'x')
            .map(|c| c.0)
            .collect();
        let mut gaps: Vec<usize> = on.windows(2).map(|w| w[1] - w[0]).collect();
        gaps.push(on[0] + n as usize - on[on.len() - 1]);
        let (lo, hi) = (gaps.iter().min().unwrap(), gaps.iter().max().unwrap());
        assert!(hi - lo <= 1, "{e}");
    }
    let golden: Vec<f64> = (0..8).map(|k| chance::golden(f64::from(k))).collect();
    let mut fifths: Vec<usize> = golden.iter().map(|g| (g * 5.0) as usize).collect();
    assert!(
        fifths.windows(2).all(|w| w[0] != w[1]),
        "never twice running"
    );
    fifths.sort_unstable();
    fifths.dedup();
    assert_eq!(fifths.len(), 5);
    for x in 0..200 {
        let (a, b) = (
            chance::drift(3, f64::from(x) / 20.0),
            chance::drift(3, f64::from(x + 1) / 20.0),
        );
        assert!(a.abs() <= 1.0 && (a - b).abs() < 0.2);
    }
}

#[test]
fn a_name_for_itself_is_a_fault_and_an_evaluator_lets_go_of_its_names() {
    let f = write(1, "(phrase a a)", "(lead (tease a))").unwrap_err();
    assert!(f.said.contains("name for itself"), "{f}");
    let here = Here {
        names: Rc::new(Names::default()),
        world: Rc::new(World::default()),
    };
    let held = Rc::downgrade(&here.names);
    let mut ev = Eval::new(Box::new(|_| None));
    ev.learn(WORDS, &here).unwrap();
    ev.text(
        "t",
        "(phrase a (tune 1)) (op b (n) here (phrase c (tune 2)) c)",
        &here,
    )
    .unwrap();
    drop(here);
    drop(ev);
    assert!(held.upgrade().is_none(), "the word book outlived its song");
}

/// Every note of a written tune: its degree and beats.
fn sung(text: &str) -> Vec<(i64, f64)> {
    let node = read("t", text).unwrap().remove(0);
    (node.list().unwrap().iter().skip(1))
        .map(|n| match n.list() {
            Some(l) => (
                l[0].to_string().parse().unwrap(),
                l[1].to_string().parse().unwrap(),
            ),
            None => (n.to_string().parse().unwrap(), 1.0),
        })
        .collect()
}

#[test]
fn an_invented_tune_says_its_idea_twice_climbs_and_comes_home() {
    for number in 0..300u64 {
        let mut k = 0;
        let mut dice = || {
            k += 1;
            chance::dice(number, k)
        };
        let roots = [[1, 3, 6, 7, 1, 6, 3, 5], [1, 1, 6, 6, 4, 4, 5, 5]][number as usize % 2];
        let tune = sung(&tunes::invent(&roots, &mut dice));
        let total: f64 = tune.iter().map(|n| n.1).sum();
        assert_eq!(total, 32.0, "{number}: {tune:?}");
        let bars = |from: f64, to: f64| -> Vec<(i64, f64)> {
            let mut at = 0.0;
            let mut out = Vec::new();
            for n in &tune {
                if at >= 4.0 * from && at < 4.0 * to {
                    out.push(*n);
                }
                at += n.1;
            }
            out
        };
        let (call, again) = (bars(0.0, 2.0), bars(2.0, 4.0));
        assert_eq!(call.len(), again.len());
        let by = again[0].0 - call[0].0;
        assert!(
            call.iter()
                .zip(&again)
                .all(|(a, b)| b.0 == a.0 + by && a.1 == b.1)
        );
        let climb = bars(4.0, 6.0);
        assert!(
            climb
                .windows(2)
                .take(climb.len() - 2)
                .all(|w| w[1].0 > w[0].0),
            "{climb:?}"
        );
        assert_eq!(tune.last().unwrap().1, 4.0);
        assert!(
            tune.iter().all(|n| (-5..=14).contains(&n.0)),
            "{number}: {tune:?}"
        );
    }
}

#[test]
fn what_becomes_keeps_its_place() {
    // The bass is low the first time round and every time after.
    let up = "(op round (k) here (become '(round ,(+ k 1))) (tune (1 4)))";
    let s = write(4, up, "(lead (loop (low (low (round 1)))))").unwrap();
    let pitches: Vec<f32> = notes(&s).iter().map(|n| n.1).collect();
    assert_eq!(pitches, [38.0; 4]);
}

/// A page's sections: bars, kind, and the lines that play.
fn shape(page: &str) -> Vec<(String, Vec<String>)> {
    let trees = read("page", page).unwrap();
    let song = trees.iter().find(|n| n.head() == Some("song")).unwrap();
    (song.list().unwrap().iter())
        .filter(|n| n.head() == Some("section"))
        .map(|n| {
            let l = n.list().unwrap();
            let who = l[4..].iter().map(|x| match x.head() {
                Some("at") => x.list().unwrap()[2].head().unwrap_or("").to_owned(),
                h => h.unwrap_or("").to_owned(),
            });
            let mut who: Vec<String> = who
                .filter(|w| !matches!(&**w, "breath" | "silence"))
                .collect();
            who.sort();
            (l[1].to_string(), who)
        })
        .collect()
}

#[test]
fn a_form_is_unfolded_and_never_dealt_twice() {
    for genre in GENRES {
        let mut shapes = Vec::new();
        for n in 0..40 {
            let s = shape(&piece(genre, n).unwrap().page);
            assert!((5..=30).contains(&s.len()), "{genre} {n}: {}", s.len());
            // Every switch changes the band, or there was none.
            for w in s.windows(2) {
                assert_ne!(w[0].1, w[1].1, "{genre} {n}");
            }
            // The Fibonacci word: never two short ones running.
            let short: Vec<bool> = s.iter().map(|x| x.0 == "4").collect();
            assert!(!short.windows(2).any(|w| w[0] && w[1]), "{genre} {n}");
            shapes.push(s);
        }
        let all = shapes.len();
        shapes.sort();
        shapes.dedup();
        assert_eq!(shapes.len(), all, "{genre}");
    }
}

#[test]
fn a_band_is_not_the_last_one_and_rarely_sings() {
    const VOICES: [&str; 8] = [
        "dark-choir",
        "choir",
        "choir-pads",
        "monks",
        "chant",
        "witch-voice",
        "howl",
        "diva",
    ];
    for genre in GENRES {
        let band = |n: u64| -> Vec<String> {
            let page = piece(genre, n).unwrap().page;
            let trees = read("page", &page).unwrap();
            let song = trees.iter().find(|x| x.head() == Some("song")).unwrap();
            let players = song
                .list()
                .unwrap()
                .iter()
                .find(|x| x.head() == Some("players"))
                .unwrap();
            // (Name, instrument and tuning.)
            let who = players.list().unwrap()[1..].iter();
            who.map(|p| {
                p.list().unwrap()[..]
                    .iter()
                    .map(|x| x.to_string())
                    .collect::<Vec<_>>()
                    .join(" ")
            })
            .collect()
        };
        let bands: Vec<Vec<String>> = (0..40).map(band).collect();
        for w in bands.windows(2) {
            let same = w[0].iter().filter(|p| w[1].contains(p)).count();
            assert!(same * 2 <= w[0].len(), "{genre}: {:?} {:?}", w[0], w[1]);
        }
        let sings = |b: &Vec<String>| {
            b.iter()
                .any(|p| VOICES.iter().any(|v| p.split(' ').nth(1) == Some(v)))
        };
        let sung = bands.iter().filter(|b| sings(b)).count();
        assert!(sung <= 12, "{genre}: {sung} of 40 sing");
    }
}

#[test]
fn nothing_much_is_left_unplayed() {
    for genre in GENRES {
        for n in 0..12 {
            let page = piece(genre, n).unwrap().page;
            let (_, said) = score("page", &page, books::shelf).unwrap();
            for s in said.iter().filter(|s| s.contains("could not play")) {
                let numbers: Vec<usize> = s.split(' ').filter_map(|w| w.parse().ok()).collect();
                assert!(numbers[0] * 12 <= numbers[1], "{genre} {n}: {s}");
            }
        }
    }
}

#[test]
fn bells_and_cells_and_the_series_keep_their_laws() {
    // The hunt: fourteen rows of eight bells, the first fixed, none twice.
    let rows = chance::changes(0, 14);
    let mut all: Vec<&str> = rows.split('|').collect();
    assert!(all.iter().all(|r| {
        let mut l: Vec<char> = r.chars().collect();
        l.sort_unstable();
        r.starts_with("ab") && l == ('a'..='p').collect::<Vec<_>>()
    }));
    all.sort_unstable();
    all.dedup();
    assert_eq!(all.len(), 14);
    // Every second of the infinity series is all of it upside down.
    for n in 0..500 {
        assert_eq!(chance::infinity(2 * n), -chance::infinity(n));
        assert_eq!(chance::infinity(2 * n + 1), chance::infinity(n) + 1);
    }
    // Rule 90 from one cell: each row is what its neighbours were not both.
    let rows = chance::cells(90, 16, 6, 1 << 8);
    let rows: Vec<Vec<bool>> = rows
        .split('|')
        .map(|r| r.chars().map(|c| c != '-').collect())
        .collect();
    for w in rows.windows(2) {
        for i in 0..16 {
            assert_eq!(w[1][i], w[0][(i + 15) % 16] != w[0][(i + 1) % 16]);
        }
    }
}

#[test]
fn a_quiet_song_is_a_song() {
    let text =
        "(song t (bpm 60) (key d minor) (players (lead cello)) (section 2 quiet (lead (hold 1))))";
    assert!(score("t", text, books).is_ok());
}

#[test]
fn the_low_end_stops_with_the_tape() {
    let text = "(phrase b (grid (kick \"X---\") (snare \"--------X-------\")))
        (song t (bpm 120) (key d minor) (players (drums tight-kit) (sub 808-bass))
        (section 1 full (drums (chop b \"abcdefghijkl>___\")) (sub (tune (d2 1) (d2 1) (d2 1) (d2 1)))))";
    let (s, _) = score("t", text, books).unwrap();
    let sub = s.parts().iter().find(|p| p.0 == "sub").unwrap();
    let crate::pattern::score::Part::Voiced { voice, .. } = &sub.1 else {
        panic!()
    };
    let last = voice.placed().iter().map(|n| n.0).max().unwrap();
    assert!(last < Q::sixteenths(12), "{last:?}");
}

#[test]
fn the_page_says_what_is_heard() {
    // Each note's light starts and ends with the note, whatever was done to
    // the music it is in.
    for body in [
        "(lead (take 1/2 (tune 1 2 3 4)))",
        "(lead (skip 1 (tune (1 4) (5 4))))",
        "(lead (backwards (tune 1 (2 2))))",
        "(lead (half-time (tune 1 2)))",
        "(lead (tune - 1 - 3))",
        "(lead (after 1 (tune 1 2)))",
        "(at 2 (lead (loop (tune 1 (2 1/2)))))",
        "(lead (loop (wander 1 (tune (1 2) (4 2)))))",
    ] {
        let text = format!(
            "(song t (bpm 120) (key d minor) (players (lead cello)) (section 4 full {body}))"
        );
        let (song, told) = told("t", &text, books).unwrap();
        let mut heard: Vec<(Q, Q, u32)> = (song.music.events.iter())
            .filter(|e| matches!(e.what, What::Note { .. }))
            .map(|e| (e.at, e.len, e.by.col))
            .collect();
        let notes: Vec<u32> = heard.iter().map(|h| h.2).collect();
        let mut lit: Vec<(Q, Q, u32)> = (told.iter())
            .filter(|t| t.wrote.is_none() && notes.contains(&t.site.col))
            .map(|t| (t.at, t.len, t.site.col))
            .collect();
        heard.sort();
        lit.sort();
        lit.dedup();
        heard.dedup();
        assert_eq!(heard, lit, "{body}");
    }
}

#[test]
fn no_page_hangs_or_falls_over() {
    let deep = "(seq ".repeat(5_000);
    for body in [
        "(lead (transpose 1073741824 (tune 1)))",
        "(lead (tune c1 c1) (transpose 60 (tune 1)))",
        "(section 9223372036854775807 full)",
        "(lead (for k 9000000000 (seq)))",
        "(lead (stretch 1/9000000000000 (tune 1)))",
        "(lead (loop (tune (1 1/100000000))))",
        "(lead (every 9223372036854775807 (tune 1)))",
        "(at -3 (lead (tune 1)))",
        "(lead (build 0 (tune 1)))",
        "(lead (euclid 3 8))",
        "(drums (loop (mangle 1 (grid (kick \"9\")))))",
        &deep,
    ] {
        // Refused or played: either way it comes back, and soon.
        let began = std::time::Instant::now();
        if let Ok(s) = write(2, "", body) {
            let _ = play::score(&s);
        }
        assert!(began.elapsed().as_secs() < 5, "{body:.40}");
    }
}

#[test]
fn neighbours_are_not_alike() {
    for genre in GENRES {
        let lines = |n: u64| -> Vec<String> {
            let page = piece(genre, n).unwrap().page;
            page.lines()
                .map(|l| l.trim().to_owned())
                .filter(|l| l.len() > 12)
                .collect()
        };
        for n in 0..12 {
            let (a, b) = (lines(n), lines(n + 1));
            let same = a.iter().filter(|l| b.contains(l)).count();
            assert!(
                same * 100 < a.len() * 62,
                "{genre} {n}: {same} of {} lines",
                a.len()
            );
        }
    }
}

#[test]
fn what_is_on_tape_is_not_lit_as_if_it_were_played() {
    let text = "(phrase b (grid (kick \"X---\")))
(song t (bpm 120) (key d minor) (players (drums tight-kit) (lead cello))
(section 2 quiet (lead (hold 1)))
(section 4 full (drums (mangle 1 b))))";
    let (_, told) = told("t", text, books).unwrap();
    assert!(told.iter().any(|t| t.site.line == 4), "the cutting is");
    let taped: Vec<_> = (told.iter())
        .filter(|t| t.site.line == 1)
        .map(|t| (t.at, t.site.col))
        .collect();
    assert!(taped.is_empty(), "{taped:?}");
}

#[test]
fn no_two_songs_near_each_other_share_a_name() {
    for genre in GENRES {
        let mut names: Vec<String> = (0..60).map(|n| piece(genre, n).unwrap().name).collect();
        names.sort();
        names.dedup();
        assert_eq!(names.len(), 60, "{genre}");
    }
}

/// Checks whether a 48-bar sequence of chords and bass obeys the Tonnetz
/// parsimonious harmony law (and rejects constant chords, fixed diatonic loops,
/// and plain random chord picks).
fn obeys_tonnetz_law(
    bars: &[harmony::BarState],
    home_scale: crate::pattern::tower::Scale,
) -> Result<(), &'static str> {
    if bars.len() < 32 {
        return Err("too short");
    }
    let home_mask = home_scale.pitch_classes(0);
    let mut distinct = std::collections::BTreeSet::new();
    let mut chromatic_bars = 0usize;
    let mut chord_changes = 0usize;
    let mut held_inversions = 0usize;
    let mut returns_home = 0usize;
    let mut away_run = 0usize;
    let mut max_away = 0usize;

    for (i, b) in bars.iter().enumerate() {
        distinct.insert((b.triad.root_pc(), b.triad.major));
        if (b.triad.mask() & !home_mask) != 0 {
            chromatic_bars += 1;
        }
        if b.dist == 0 {
            if away_run > 0 {
                returns_home += 1;
                away_run = 0;
            }
        } else {
            away_run += 1;
            max_away = max_away.max(away_run);
        }
        if !b.bass_attack && !b.triad.contains_pc(b.bass) {
            return Err("held bass clashes with triad");
        }
        if i > 0 {
            let prev = bars[i - 1];
            if prev.triad != b.triad {
                chord_changes += 1;
                let a = prev.triad.sorted();
                let c = b.triad.sorted();
                let shared = a.iter().filter(|p| c.contains(p)).count();
                if shared != 2 {
                    return Err("chord change is not parsimonious (must keep 2 exact voices)");
                }
                let diff: i32 = a.iter().sum::<i32>() - c.iter().sum::<i32>();
                if !matches!(diff.abs(), 1 | 2) {
                    return Err("moving voice shifted by more than 2 semitones");
                }
                if !b.bass_attack && b.bass.rem_euclid(12) != i32::from(b.triad.root_pc()) {
                    held_inversions += 1;
                }
            }
        }
    }
    if distinct.len() < 6 {
        return Err("too few distinct triads (constant or tiny cycle)");
    }
    if chromatic_bars == 0 {
        return Err("never leaves the home diatonic scale");
    }
    if chord_changes < 12 {
        return Err("too few chord changes");
    }
    if returns_home < 2 || max_away > 16 {
        return Err("fails periodic geodesic homing");
    }
    if held_inversions < 3 || held_inversions * 8 < chord_changes {
        return Err("no emergent inertial bass inversions");
    }
    Ok(())
}

#[test]
fn tonnetz_involutions_and_closed_stars() {
    use harmony::{Op, Triad};
    for pc in 0..12i32 {
        for major in [false, true] {
            let t = Triad {
                pitches: if major {
                    [pc, pc + 4, pc + 7]
                } else {
                    [pc, pc + 3, pc + 7]
                },
                major,
            };
            for op in Op::ALL {
                let next = t.apply(op);
                assert_eq!(next.apply(op), t, "exact pitch-space involution failed");
                let [r, th, fi] = next.pitches;
                assert_eq!(
                    (th - r).rem_euclid(12),
                    if next.major { 4 } else { 3 },
                    "invalid third"
                );
                assert_eq!((fi - r).rem_euclid(12), 7, "invalid fifth");
                let s = next.sorted();
                assert!((7..=9).contains(&(s[2] - s[0])), "not closed position: {s:?}");
                let shared = t.pitches.iter().filter(|p| next.pitches.contains(p)).count();
                assert_eq!(shared, 2);
                assert_eq!((next.sum() - t.sum()).abs(), op.cost());
            }
        }
    }
    // Zero-drift closed 6-cycles: hexatonic (LP)^3 and vertex stars (LRP)^2, (RLP)^2, (LPR)^2.
    let dm = Triad::home(false);
    for cycle in [
        [Op::L, Op::P, Op::L, Op::P, Op::L, Op::P],
        [Op::L, Op::R, Op::P, Op::L, Op::R, Op::P],
        [Op::R, Op::L, Op::P, Op::R, Op::L, Op::P],
        [Op::L, Op::P, Op::R, Op::L, Op::P, Op::R],
    ] {
        let mut cur = dm;
        for op in cycle {
            cur = cur.apply(op);
        }
        assert_eq!(cur, dm, "cycle {cycle:?} drifted in pitch space");
    }
}

#[test]
fn tonnetz_walk_mathematical_laws_hold_for_every_state() {
    use crate::pattern::tower::Scale;
    use harmony::{Params, walk};
    for major in [false, true] {
        for orbit in 2..=3 {
            for reach in 2..=4 {
                for wing in 0..12 {
                    let params = Params {
                        orbit,
                        reach,
                        wing,
                        major,
                    };
                    let bars = walk(params, 80);
                    assert_eq!(bars.len(), 80);
                    let mut last_move = None;
                    let mut max_dist = 0u8;
                    let mut bass_attacks = 0usize;
                    let mut inversions = 0usize;
                    let mut excursion_firsts = Vec::new();
                    for (i, b) in bars.iter().enumerate() {
                        let s = b.triad.sorted();
                        assert!(
                            s[0] >= -14 && s[2] <= 22,
                            "register creep for {params:?} at bar {i}: {s:?}"
                        );
                        max_dist = max_dist.max(b.dist);
                        if b.bass_attack {
                            bass_attacks += 1;
                        } else {
                            assert!(b.triad.contains_pc(b.bass), "held bass clashed");
                            if b.bass.rem_euclid(12) != i32::from(b.triad.root_pc()) {
                                inversions += 1;
                            }
                        }
                        if let Some(op) = b.op {
                            assert_ne!(last_move, Some(op), "backtracked on {params:?} bar {i}");
                            if i > 0 && bars[i - 1].dist == 0 {
                                excursion_firsts.push((op, b.triad.root_pc(), b.pivot));
                            }
                            last_move = Some(op);
                        }
                    }
                    assert!(max_dist >= reach, "{params:?} never reached {reach}");
                    assert!(
                        excursion_firsts.len() >= 3,
                        "{params:?} had too few excursions: {excursion_firsts:?}"
                    );
                    assert!(
                        excursion_firsts.windows(2).all(|w| w[0] != w[1]),
                        "{params:?} repeated consecutive excursions: {excursion_firsts:?}"
                    );
                    assert!(
                        inversions >= 4,
                        "{params:?} produced too few inversions ({inversions})"
                    );
                    let avg_bass_len = 80.0 / bass_attacks.max(1) as f64;
                    assert!(
                        avg_bass_len > 1.5,
                        "{params:?} bass too choppy: {avg_bass_len:.2} bars"
                    );
                    if reach >= 3 {
                        let scale = if major { Scale::Major } else { Scale::Aeolian };
                        assert_eq!(
                            obeys_tonnetz_law(&bars[..48], scale),
                            Ok(()),
                            "law check failed for {params:?}"
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn tonnetz_law_rejects_constant_fixed_loop_and_random_picks() {
    use crate::pattern::tower::Scale;
    use harmony::{BarState, Params, Triad, walk};

    // 1. Real Tonnetz law passes.
    let real = walk(
        Params {
            orbit: 2,
            reach: 3,
            wing: 0,
            major: false,
        },
        48,
    );
    assert_eq!(obeys_tonnetz_law(&real, Scale::Aeolian), Ok(()));

    // 2. Constant tonic chord fails.
    let dm = Triad::home(false);
    let constant: Vec<BarState> = (0..48)
        .map(|i| BarState {
            triad: dm,
            op: None,
            dist: 0,
            pivot: 0,
            bass: 0,
            bass_attack: i == 0,
        })
        .collect();
    assert!(
        obeys_tonnetz_law(&constant, Scale::Aeolian).is_err(),
        "constant chord must fail"
    );

    // 3. Fixed 8-bar diatonic `a-way` loop (root-position triads, root bass) fails.
    let loop_specs = [
        (0, false),
        (0, false),
        (8, true),
        (8, true),
        (5, false),
        (5, false),
        (7, false),
        (7, false),
    ];
    let fixed_loop: Vec<BarState> = (0..48)
        .map(|i| {
            let (r, maj) = loop_specs[i % 8];
            let triad = Triad {
                pitches: if maj { [r, r + 4, r + 7] } else { [r, r + 3, r + 7] },
                major: maj,
            };
            BarState {
                triad,
                op: None,
                dist: u8::from(r != 0),
                pivot: r,
                bass: if r > 6 { r - 12 } else { r },
                bass_attack: i % 2 == 0,
            }
        })
        .collect();
    assert!(
        obeys_tonnetz_law(&fixed_loop, Scale::Aeolian).is_err(),
        "fixed diatonic loop must fail"
    );

    // 4. Plain random triad picks (20 seeds) all fail.
    for seed in 1..=20u64 {
        let mut random_bars = Vec::with_capacity(48);
        for i in 0..48u64 {
            let r = (chance::dice(seed, i * 3) * 12.0) as i32;
            let maj = chance::dice(seed, i * 3 + 1) >= 0.5;
            let triad = Triad {
                pitches: if maj { [r, r + 4, r + 7] } else { [r, r + 3, r + 7] },
                major: maj,
            };
            let bass = if r > 6 { r - 12 } else { r };
            random_bars.push(BarState {
                triad,
                op: None,
                dist: u8::from(!(r == 0 && !maj)),
                pivot: r,
                bass,
                bass_attack: true,
            });
        }
        assert!(
            obeys_tonnetz_law(&random_bars, Scale::Aeolian).is_err(),
            "random picks (seed {seed}) must fail"
        );
    }
}

#[test]
fn tonnetz_primitives_tie_common_tones_and_attune_melody() {
    let text = "(phrase way (tonnetz 2 3 0))
(phrase hook (tune (1 2) (3 1) (4 1) (5 2) (3 1) (2 1)))
(song t (bpm 72) (key d minor)
  (players (organ pipes) (bass double-bass) (lead viola))
  (section 16 full
    (organ way)
    (bass (low (low (pedal way))))
    (lead (attune way (loop hook)))))";
    let s = song("t", text, books).unwrap();
    let states = harmony::walk(
        harmony::Params {
            orbit: 2,
            reach: 3,
            wing: 0,
            major: false,
        },
        16,
    );
    let organ_notes: Vec<_> = s
        .music
        .events
        .iter()
        .filter(|e| e.part.as_deref() == Some("organ"))
        .collect();
    // Tied common tones mean organ notes sustain strictly longer than 1 bar on average.
    let avg_organ_len: f64 =
        organ_notes.iter().map(|e| e.len.to_f64()).sum::<f64>() / organ_notes.len().max(1) as f64;
    assert!(avg_organ_len > 1.5, "organ voices not tied: {avg_organ_len:.2}");

    let bass_notes: Vec<_> = s
        .music
        .events
        .iter()
        .filter(|e| e.part.as_deref() == Some("bass"))
        .collect();
    let avg_bass_len: f64 =
        bass_notes.iter().map(|e| e.len.to_f64()).sum::<f64>() / bass_notes.len().max(1) as f64;
    assert!(avg_bass_len > 1.5, "bass not sustained: {avg_bass_len:.2}");

    // Every strong note of lead lands on the live Tonnetz triad pitch classes.
    let mut chromatic_lead_notes = 0usize;
    let home_mask = crate::pattern::tower::Scale::Aeolian.pitch_classes(0);
    for e in s
        .music
        .events
        .iter()
        .filter(|e| e.part.as_deref() == Some("lead"))
    {
        if let What::Note { pitch, .. } = e.what {
            let bar = e.at.floor() as usize;
            let rel_pc = (pitch.round() as i32 - s.key).rem_euclid(12);
            let in_bar = e.at.minus(Q::bars(e.at.floor())).unwrap();
            let strong = in_bar == Q::ZERO || in_bar == Q::ratio::<1, 2>() || e.len >= Q::ratio::<1, 2>();
            if strong {
                assert!(
                    states[bar].triad.contains_pc(rel_pc),
                    "strong lead note at bar {bar} (pc {rel_pc}) not in triad {:?}",
                    states[bar].triad
                );
            } else {
                let scale_mask = harmony::local_scale_mask(states[bar].triad, s.mode);
                assert_ne!(
                    scale_mask & (1u16 << rel_pc),
                    0,
                    "passing lead note at bar {bar} (pc {rel_pc}) not in local scale"
                );
            }
            if (home_mask & (1u16 << rel_pc)) == 0 {
                chromatic_lead_notes += 1;
            }
        }
    }
    assert!(
        chromatic_lead_notes > 0,
        "attuned hook never followed the chromatic Tonnetz excursion"
    );
}
