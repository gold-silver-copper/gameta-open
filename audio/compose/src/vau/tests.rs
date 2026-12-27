use super::music::What;
use super::read::{page, read};
use super::*;
use crate::pattern::time::Q;

mod alike;
mod count;
mod editor;
mod engine;
mod engines;
mod forms;
mod genres_a;
mod genres_b;
mod growing;
mod hands;
mod heard;
mod machine;
mod neurofunk;
mod raggacore;
mod rewriting;
mod ringing;
mod shelf;
mod sound;
mod splicing;
mod sung;
mod tape;
mod worlds;
mod worlds_a;
mod worlds_b;

use heard::{Heard, Of};

const HYMN: &str = include_str!("../../songs/hymn.vau");
const SONGS: [(&str, &str); 2] = [
    (
        "drowned-signal",
        include_str!("../../songs/drowned-signal.vau"),
    ),
    ("sunken-keep", include_str!("../../songs/sunken-keep.vau")),
];

fn books(name: &str) -> Option<String> {
    super::books::shelf(name)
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
        ("(lead (tune (h4 1)))", "not a note"),
    ] {
        let f = write(4, "", body).unwrap_err();
        assert!(f.said.contains(said), "{body}: {f}");
    }
    let f = write(1, "(phrase low (tune 1))", "(lead low)").unwrap_err();
    assert!(f.said.contains("a word already"), "{f}");
    let f = write(1, "(op round () here (round))", "(lead (round))").unwrap_err();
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
    // played something else may bow it otherwise): every note of everybody;
    // but hands that have just held another chord may come to the next ones
    // from there. Those are the same chords, struck when they were and for as
    // long, on whatever octaves; and by the end of the next scene they are the
    // same hands.
    let next = (a.chart.sections.iter()).find(|s| s.span.from() == second.to());
    let next = next.unwrap().span.to();
    type Same = (
        Vec<music::Event>,
        BTreeMap<(Q, Q, String), std::collections::BTreeSet<i32>>,
    );
    let after = |text: &str| -> Same {
        let s = song(name, text, books).unwrap();
        let by_hand = |e: &music::Event| {
            let own = |p: &&play::Player| e.part.as_ref() == Some(&p.name);
            let hands = s.players.iter().find(own).map(|p| p.hands);
            e.pull == music::Pull::Chord && hands.is_some_and(|h| h != super::hands::Manner::Block)
        };
        let mut chords = Same::default().1;
        let mut rest = Vec::new();
        for e in s.music.events.iter().filter(|e| e.at >= second.to()) {
            match e.what {
                What::Note { pitch, .. } if by_hand(e) && e.at < next => {
                    let who = e.part.as_deref().unwrap_or_default().to_owned();
                    let struck = chords.entry((e.at, e.len, who)).or_default();
                    struck.insert((pitch as i32).rem_euclid(12));
                }
                // (Where it is written is another line of another page.)
                _ => rest.push(music::Event {
                    by: s.players[0].at.clone(),
                    light: None,
                    line: None,
                    ..e.clone()
                }),
            }
        }
        (rest, chords)
    };
    let same = |a: &str, b: &str| after(a) == after(b);
    assert!(same(text, edit));
    // (One chord changed after it is caught, in the next scene and later; and
    // so is one octave of anybody's who holds none.)
    for (was, is) in [
        (
            "still (choir hymn-chords)",
            "still (choir (chords (1 1) (3 1) (6 1) (7 1) (1 1) (6 1) (3 1) (4 1)))",
        ),
        (
            "(choir (low hymn-chords))",
            "(choir (low (chords (1 1) (3 1) (6 1) (7 1) (1 1) (6 1) (3 1) (4 1))))",
        ),
        (
            "(lead (far hymn)) (breath 1)",
            "(lead (far (high hymn))) (breath 1)",
        ),
    ] {
        assert_eq!(edit.matches(was).count(), 1, "{was}");
        assert!(!same(text, &edit.replace(was, is)), "{is}");
    }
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
        assert!(p.lit.iter().any(|l| l.who.is_some()));
        for l in &p.lit {
            assert!(l.from >= 0.0 && l.to <= end + 1e-9, "{l:?}");
            // (What stands in a version of a phrase has its place in that text.)
            let text = l.version.map_or(&p.page, |v| &p.versions[v as usize].text);
            let line = text.lines().nth(l.line as usize - 1).unwrap();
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

#[test]
fn an_invented_tune_can_be_sung_and_remembered() {
    let (mut steps, mut leaps, mut moves, mut held, mut notes) = (0, 0, 0, 0, 0);
    let mut peaks = [0; 8];
    let mut attacks: Vec<std::collections::BTreeSet<i64>> = Vec::new();
    for number in 0..400u64 {
        let mut k = 0;
        let mut dice = || {
            k += 1;
            chance::dice(number, k)
        };
        let mut roots = Vec::new();
        for (d, n) in tunes::progress(false, &mut dice) {
            roots.extend(std::iter::repeat_n(d, n as usize));
        }
        let text = tunes::invent(&roots, tunes::Hand::Plain, None, &mut dice);
        // (Leant on once, or not at all.)
        assert!(text.matches("hard").count() <= 1, "{text}");
        let trees = read("tune", &text).unwrap();
        let mut at = 0.0;
        let mut tune: Vec<(f64, i64, f64)> = Vec::new();
        for n in &trees[0].list().unwrap()[1..] {
            let words = n.list().map_or(vec![n.to_string()], |l| {
                l.iter().map(ToString::to_string).collect()
            });
            let len: f64 = words.get(1).map_or(1.0, |l| l.parse().unwrap());
            if words[0] != "-" {
                tune.push((at, words[0].parse().unwrap(), len));
            }
            at += len;
        }
        assert_eq!(at, 32.0, "{number}: {text}");
        assert!(tune.iter().all(|n| (-5..=14).contains(&n.1)), "{text}");
        // Its idea: some bar comes back, moved but the same.
        let bar = |b: i64| -> Vec<(i64, i64, i64)> {
            let of = tune.iter().filter(|n| (n.0 / 4.0) as i64 == b);
            let all: Vec<_> = of.collect();
            let first = all.first().map_or(0, |n| n.1);
            all.iter()
                .map(|n| ((n.0 * 4.0) as i64 % 16, (n.2 * 4.0) as i64, n.1 - first))
                .collect()
        };
        let all: Vec<_> = (0..8).map(bar).filter(|b| b.len() > 1).collect();
        let again = |i: usize| all[..i].contains(&all[i]);
        assert!((0..all.len()).any(again), "{number}: {text}");
        for w in tune.windows(2) {
            let by = (w[1].1 - w[0].1).abs();
            moves += 1;
            steps += i32::from(by <= 1);
            leaps += i32::from(by >= 3);
        }
        notes += tune.len();
        held += tune.iter().filter(|n| n.2 >= 2.0).count();
        let peak = tune.iter().max_by_key(|n| n.1).unwrap();
        peaks[(peak.0 / 4.0) as usize] += 1;
        attacks.push(tune.iter().map(|n| (n.0 * 4.0) as i64).collect());
    }
    println!("steps {steps} leaps {leaps} of {moves}; held {held} of {notes}; {peaks:?}");
    assert!(2 * steps >= moves, "it goes by step");
    assert!(4 * leaps <= moves, "and leaps now and then");
    assert!(4 * held >= notes, "with notes to land on");
    assert!(
        peaks.iter().all(|p| *p <= 160),
        "the top is anywhere: {peaks:?}"
    );
    let mut like = 0.0;
    for w in attacks.windows(2) {
        let both = w[0].intersection(&w[1]).count() as f64;
        like += both / ((w[0].len() * w[1].len()) as f64).sqrt();
    }
    println!("rhythms alike {:.2}", like / 399.0);
    // (One plan for every tune made this 0.69.)
    assert!(like / 399.0 < 0.6);
}

#[test]
fn what_becomes_keeps_its_place() {
    // The bass is low the first time round and every time after.
    let up = "(op round (k) here (become '(round ,(+ k 1))) (tune (1 4)))";
    let s = write(4, up, "(lead (loop (low (low (round 1)))))").unwrap();
    let pitches: Vec<f32> = notes(&s).iter().map(|n| n.1).collect();
    assert_eq!(pitches, [38.0; 4]);
}

/// A section as it is played: its bars, kind and heat as they came out, however
/// they were written, and its lines.
struct Scene {
    from: f64,
    bars: f64,
    role: String,
    heat: f64,
    lines: Vec<read::Node>,
    written: read::Node,
}

/// The sections of a song as it is played, one after another, each as it was
/// written when it was: on the page, or in what a phrase had become by then.
fn scenes(page: &str) -> Vec<Scene> {
    scenes_of(&told("page", page, books, true).unwrap().0, page)
}

/// The same of a song evaluated already.
fn scenes_of(song: &Song, page: &str) -> Vec<Scene> {
    fn find(n: &read::Node, at: &read::At) -> Option<read::Node> {
        if n.at == *at && n.head() == Some("section") {
            return Some(n.clone());
        }
        n.list()?.iter().find_map(|x| find(x, at))
    }
    let mut texts = read("page", page).unwrap();
    for (k, v) in song.versions.iter().enumerate() {
        texts.extend(read(&eval::version_file("page", k), &v.text).unwrap());
    }
    let mut on: Vec<_> = (song.music.events.iter())
        .filter(|e| matches!(e.what, What::Section { .. }))
        .collect();
    on.sort_by_key(|e| e.at);
    let node = |by: &read::At| texts.iter().find_map(|n| find(n, by));
    let scene = |e: &&music::Event| {
        let What::Section { role, heat } = &e.what else {
            panic!("no section: {e:?}")
        };
        let written = node(&e.by).unwrap_or_else(|| panic!("no section at {}", e.by));
        let rest = &written.list().unwrap()[3..];
        // (A heat is a number, 3/4 as well as 0.75; without one it is its
        // kind's.)
        let (heat, lines) = match rest {
            [n, lines @ ..] if n.list().is_none() => match &n.form {
                read::Form::Num(q, _) => (q.to_f64(), lines),
                _ => (f64::from(*heat), rest),
            },
            _ => (f64::from(*heat), rest),
        };
        Scene {
            from: e.at.to_f64(),
            // (Counted as they are written, where each is cut short.)
            bars: (e.len.to_f64() / song.meter.to_f64()).round(),
            role: role.to_string(),
            heat,
            lines: lines.to_vec(),
            written: written.clone(),
        }
    };
    on.iter().map(scene).collect()
}

/// The scenes a song's own lines ask for, in order: a section by its place on
/// the page, a phrase that is one by its name; and whether that is all of
/// them (an `until` plays what is in it as often as it has to).
fn asked_for(page: &str) -> (Vec<String>, bool) {
    let trees = read("page", page).unwrap();
    // (A phrase that only names another is what that one is.)
    let body = |w: &str| -> Option<&read::Node> {
        let is =
            |t: &&read::Node| t.head() == Some("phrase") && t.list().unwrap()[1].word() == Some(w);
        trees.iter().find(is)?.list()?.get(2)
    };
    let phrase = |t: &&read::Node| {
        let mut said = (t.head() == Some("phrase")).then(|| &t.list().unwrap()[2]);
        for _ in 0..trees.len() {
            match said.and_then(read::Node::word) {
                Some(w) => said = body(w),
                None => break,
            }
        }
        said.is_some_and(|b| b.head() == Some("section"))
    };
    let named: Vec<&str> = (trees.iter().filter(phrase))
        .filter_map(|t| t.list().unwrap()[1].word())
        .collect();
    let song = trees.iter().find(|t| t.head() == Some("song")).unwrap();
    let song = &song.list().unwrap()[2..];
    let of = |l: &read::Node| match l.word() {
        Some(w) => named.contains(&w).then(|| w.to_owned()),
        None => (l.head() == Some("section")).then(|| l.at.to_string()),
    };
    let whole = !song.iter().any(|l| l.head() == Some("until"));
    (song.iter().filter_map(of).collect(), whole)
}

/// What is wrong with how a song's scenes are found, if anything is: that they
/// are not those its lines ask for, or do not follow on one another to its end.
fn scenes_astray(page: &str) -> Option<String> {
    let song = told("page", page, books, true).unwrap().0;
    let trees = read("page", page).unwrap();
    // (By the phrase it is or has become a version of, if it is of one.)
    let called = |s: &Scene| -> String {
        let at = &s.written.at;
        let body = |t: &&read::Node| {
            t.head() == Some("phrase") && t.list().unwrap().get(2).is_some_and(|b| b.at == *at)
        };
        if let Some(k) = eval::version_of(at) {
            return song.versions[k].phrase.clone();
        }
        let phrase = trees.iter().find(body);
        phrase.map_or_else(|| at.to_string(), |t| t.list().unwrap()[1].to_string())
    };
    let played = scenes_of(&song, page);
    let names: Vec<String> = played.iter().map(called).collect();
    let (asked, whole) = asked_for(page);
    let mut left = names.iter();
    if (whole && names != asked) || !asked.iter().all(|a| left.any(|n| n == a)) {
        return Some(format!("asked for {asked:?}, played {names:?}"));
    }
    let mut at = 0.0;
    for (s, name) in played.iter().zip(&names) {
        if (s.from - at).abs() > 1e-6 {
            return Some(format!("{name} begins at {}, not {at}", s.from));
        }
        at += s.bars * song.meter.to_f64();
    }
    let end = song.music.len.0.to_f64();
    ((end - at).abs() > 1e-6).then(|| format!("scenes to {at} in a song of {end}"))
}

#[test]
fn the_sections_played_are_the_sections_written() {
    let (mut all, mut named) = (0, 0);
    for genre in GENRES {
        for n in 0..40 {
            let page = super::page(genre, n).unwrap();
            assert_eq!(scenes_astray(&page), None, "{genre} {n}");
            // (Written out where they are played, they are the very same.)
            let trees = read("page", &page).unwrap();
            let song = trees.iter().find(|n| n.head() == Some("song")).unwrap();
            let written: Vec<_> = (song.list().unwrap().iter())
                .filter(|n| n.head() == Some("section"))
                .cloned()
                .collect();
            let (asked, whole) = asked_for(&page);
            if !whole || asked.len() != written.len() {
                named += 1;
                continue;
            }
            all += written.len();
            let played = scenes(&page);
            assert!(
                played.iter().map(|s| &s.written).eq(&written),
                "{genre} {n}"
            );
            // (And what comes out is what stands there.)
            for s in &played {
                let l = s.written.list().unwrap();
                assert_eq!(beats_in(&l[1]), s.bars, "{genre} {n}");
                assert_eq!(l[2].to_string(), s.role, "{genre} {n}");
                assert_eq!(
                    (beats_in(&l[3]), &l[4..]),
                    (s.heat, &s.lines[..]),
                    "{genre} {n}"
                );
            }
        }
    }
    println!("{all} sections written out; {named} songs say some by name");
    // And one said by name is there as often as it is played, as it then is.
    let page = "(use \"forms\")
(phrase drop (section 1 full 0.5 (lead (tune (1 4)))))
(song t (bpm 120) (key d minor) (players (lead cello))
  drop
  (section 2 quiet 0.2 (lead (tune (1 4))))
  (rewrite drop longer (hotter 1/4))
  drop)";
    let said: Vec<_> = (scenes(page).into_iter())
        .map(|s| (s.bars, s.role, s.heat, s.lines.len()))
        .collect();
    let of = |bars, role: &str, heat| (bars, role.to_owned(), heat, 1);
    assert_eq!(
        said,
        [
            of(1.0, "full", 0.5),
            of(2.0, "quiet", 0.2),
            of(2.0, "full", 0.75)
        ]
    );
    assert_eq!(scenes_astray(page), None);
    // So is a phrase that is another name for one, and has become its own.
    let other = page
        .replace("(song t", "(phrase other drop)\n(song t")
        .replace(
            "longer (hotter 1/4))\n  drop)",
            "longer (hotter 1/4))\n  drop (rewrite other (hotter 1/4)) other)",
        );
    assert_eq!(
        asked_for(&other).0.last().map(String::as_str),
        Some("other")
    );
    assert_eq!(scenes_astray(&other), None);
    // In an `until` too; and a hole between two scenes is found out.
    let until = page.replace(
        "  drop\n  (section",
        "  (until 20 seconds drop)\n  (section",
    );
    assert!(until != page && scenes_astray(&until).is_none());
    assert_eq!(asked_for(&until).0.last().map(String::as_str), Some("drop"));
    assert!(scenes(&until).len() > scenes(page).len());
    let hole = page.replace("  (rewrite drop", "  (rest 4)\n  (rewrite drop");
    let said = scenes_astray(&hole).unwrap();
    assert!(said.contains("begins at"), "{said}");
}

/// The players a line of a scene gives something to, whatever phrases it says
/// them by: each as it was when the scene began, at bar `from`.
fn voices(song: &Song, page: &[read::Node], line: &read::Node, from: f64) -> Vec<String> {
    let mut out = Vec::new();
    let mut todo = vec![(line.clone(), 0)];
    while let Some((n, deep)) = todo.pop() {
        if let Some(name) = n.word() {
            let is = |t: &&read::Node| {
                t.head() == Some("phrase") && t.list().unwrap()[1].word() == Some(name)
            };
            let was = |v: &&super::Version| v.phrase == name && v.from <= from + 1e-6;
            let now = match song.versions.iter().rfind(was) {
                Some(v) => read("version", &v.text).unwrap().first().cloned(),
                None => page.iter().find(is).map(|t| t.list().unwrap()[2].clone()),
            };
            todo.extend(now.filter(|_| deep < 8).map(|n| (n, deep + 1)));
        } else if song.players.iter().any(|p| n.head() == Some(&*p.name)) {
            out.extend(n.head().map(str::to_owned));
        } else {
            let inner = n.list().unwrap_or_default().iter().skip(1);
            todo.extend(inner.map(|x| (x.clone(), deep)));
        }
    }
    out.sort();
    out.dedup();
    out
}

/// Whether a line of a section only rewrites something: nobody plays it.
fn edits(line: &str) -> bool {
    line.contains("(rewrite ")
}

/// Of songs `0..n` of a genre, those whose pages have ready whatever they
/// say: a law that reads such a page asks it of these, and what is played of
/// all of them. (A page that writes itself has nothing ready to be read.)
fn ready(genre: &str, n: u64) -> Vec<u64> {
    let ready = |n: &u64| !edits(&super::page(genre, *n).unwrap());
    (0..n).filter(ready).collect()
}

/// A mark set for so many songs, for the `n` of them that are asked.
fn mark(least: usize, of: usize, n: usize) -> usize {
    least * n / of
}

/// Whether a player has nothing in a scene but the beat its line before arrives
/// on: a soloist who lands as the band comes in is not one of the band, and that
/// peak has no more in it than it had.
fn only_lands(line: &read::Node) -> bool {
    matches!(line.list(), Some([_, what]) if what.head() == Some("lands-on"))
}

/// A page's sections: bars, kind, and the lines that play.
fn shape(page: &str) -> Vec<(String, Vec<String>)> {
    let song = told("page", page, books, true).unwrap().0;
    let trees = read("page", page).unwrap();
    (scenes_of(&song, page).iter())
        .map(|s| {
            // (A line that is a phrase of everyone's is whoever is in it.)
            let said = s.lines.iter().filter(|x| x.word().is_some());
            let within: Vec<String> = said
                .flat_map(|x| voices(&song, &trees, x, s.from))
                .collect();
            let played = (s.lines.iter())
                .filter(|x| x.word().is_none())
                .filter(|x| !edits(&x.to_string()) && !only_lands(x));
            let who = played.map(|x| match x.head() {
                Some("at" | "enters") => x.list().unwrap()[2].head().unwrap_or("").to_owned(),
                h => h.unwrap_or("").to_owned(),
            });
            let mut who: Vec<String> = who
                .chain(within)
                .filter(|w| !matches!(&**w, "breath" | "silence" | "out" | "over"))
                .collect();
            who.sort();
            (s.bars.to_string(), who)
        })
        .collect()
}

#[test]
fn a_form_is_unfolded_and_never_dealt_twice() {
    for genre in GENRES {
        let mut shapes = Vec::new();
        for n in 0..40 {
            let page = super::page(genre, n).unwrap();
            let s = shape(&page);
            assert!((4..=30).contains(&s.len()), "{genre} {n}: {}", s.len());
            // Every switch changes the band, unless all of it plays.
            let mut all: Vec<String> = s.iter().flat_map(|x| x.1.clone()).collect();
            all.sort();
            all.dedup();
            let everyone = |b: &[String]| (all.iter()).all(|p| b.contains(p));
            // (Now and then it goes on as it was. Where a style has scenes of
            // its own nearly all of its band may play in each, and what they
            // play is what changes.)
            let goes_on = if matches!(genre, "trap" | "dubstep" | "breakcore") {
                (s.windows(2))
                    .filter(|w| w[0].1 == w[1].1 && !everyone(&w[0].1))
                    .count()
            } else if edits(&page) {
                // (Its lines may be the same words, and what they say not.)
                Heard::of(genre, n).goes_on()
            } else {
                let said = sections(genre, n);
                said.windows(2).filter(|w| w[0].1 == w[1].1).count()
            };
            assert!(
                goes_on * 5 <= s.len(),
                "{genre} {n}: {goes_on} of {}",
                s.len()
            );
            shapes.push(s);
        }
        let all = shapes.len();
        shapes.sort();
        shapes.dedup();
        println!("{genre}: {} forms in {all} songs", shapes.len());
        // (A style with a few forms of its own deals one again now and then.)
        let least = match genre {
            "baroque" => all / 2,
            _ => all * 9 / 10,
        };
        assert!(shapes.len() >= least, "{genre}: {} of {all}", shapes.len());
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
        "(lead (skip 1/2 (chords (1 1) (5 1))))",
        "(lead (pulse \"x-x.\" (tune (1 4))))",
        "(lead (roots (seq (chords (1 1)) (tune (5 2)))))",
        "(lead (arp 1/2 (chords (1 1))))",
        "(lead (recoil 2 1 (grid (kick \"x-x-\")) (tune 1 2 (3 1/4) (4 1/4) 5 (6 1/4) 7)))",
    ] {
        let text = format!(
            "(song t (bpm 120) (key d minor) (players (lead cello)) (section 4 full {body}))"
        );
        let (song, told) = told("t", &text, books, false).unwrap();
        let mut heard: Vec<(Q, Q, u32)> = (song.music.events.iter())
            .filter(|e| matches!(e.what, What::Note { .. }) && &*e.by.file == "t")
            .map(|e| (e.at, e.len, e.by.col))
            .collect();
        // (Every note written on the page, heard or not.)
        let mut written = Vec::new();
        let mut todo = read("t", &text).unwrap();
        while let Some(n) = todo.pop() {
            let Some(l) = n.list() else { continue };
            if matches!(n.head(), Some("tune" | "chords")) {
                written.extend(l[1..].iter().map(|x| x.at.col));
            }
            todo.extend(l.iter().cloned());
        }
        let mut lit: Vec<(Q, Q, u32)> = (told.iter())
            .filter(|t| t.wrote.is_none() && written.contains(&t.site.col))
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
        let began = web_time::Instant::now();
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
    let (_, told) = told("t", text, books, false).unwrap();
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

/// Who plays in song `n` of a genre, by instrument.
fn instruments_of(genre: &str, n: u64) -> Vec<(String, String)> {
    let trees = read("page", &piece(genre, n).unwrap().page).unwrap();
    let song = trees.iter().find(|x| x.head() == Some("song")).unwrap();
    let part = song.list().unwrap().iter();
    let players = part.clone().find(|x| x.head() == Some("players")).unwrap();
    (players.list().unwrap()[1..].iter())
        .map(|p| {
            (
                p.list().unwrap()[0].to_string(),
                p.list().unwrap()[1].to_string(),
            )
        })
        .collect()
}

#[test]
fn two_genres_do_not_share_a_band_because_they_share_a_number() {
    // Chairs filled from the same list in these four.
    let genres = ["breakcore", "trap", "dubstep", "thall"];
    for chair in ["held", "keys"] {
        let who = |g: &str, n: u64| {
            let all = instruments_of(g, n);
            all.into_iter().find(|p| p.0 == chair).map(|p| p.1)
        };
        let alike = (0..40).filter(|n| {
            let first = who(genres[0], *n);
            first.is_some() && genres.iter().all(|g| who(g, *n) == first)
        });
        assert!(alike.count() <= 3, "{chair}");
    }
}

/// In a hand of sixteen songs a choice comes to every sixteenth of its range
/// once, and never near where it was a song ago.
#[test]
fn a_choice_does_not_come_round_again_a_few_songs_on() {
    for which in 0..300u64 {
        for hand in 0..12u64 {
            let of = |k: u64| chance::share(which, 16 * hand + k);
            let mut places: Vec<i64> = (0..16).map(|k| (16.0 * of(k)) as i64).collect();
            for w in places.windows(2) {
                let off = (w[0] - w[1]).rem_euclid(16);
                assert!((3..=13).contains(&off), "{which} {hand}: {places:?}");
            }
            places.sort_unstable();
            assert!(
                places.iter().copied().eq(0..16),
                "{which} {hand}: {places:?}"
            );
        }
        // Nor where one hand is over and the next begins.
        for number in 0..12 * 16 {
            let at = |n: u64| (16.0 * chance::share(which, n)) as i64;
            let off = (at(number) - at(number + 1)).rem_euclid(16);
            assert!((3..=13).contains(&off), "{which}: {number} and the next");
        }
    }
}

/// No two songs near each other are twins: at every distance up to fifteen, two
/// songs of one hand agree in their choices no oftener than by dice of their own.
/// (By steps of 5, 7, 9 and 11, which it was, they did at 3, 7, 9 and 13.)
#[test]
fn no_distance_between_two_songs_makes_them_twins() {
    let oftener = |share: &dyn Fn(u64, u64) -> f64, d: u64| -> f64 {
        let (mut same, mut all) = (0.0, 0.0);
        for which in 0..400u64 {
            let of = 2 + which % 7;
            for hand in 0..20u64 {
                for k in 0..16 - d {
                    let at = |k: u64| (share(which, 16 * hand + k) * of as f64) as u64;
                    same += f64::from(u8::from(at(k) == at(k + d)));
                    all += 1.0 / of as f64;
                }
            }
        }
        same / all
    };
    let steps = |which: u64, number: u64| {
        let (hand, k) = (number / 16, number % 16);
        let deal = seed::mix(which, seed::mix(0x5EED, hand));
        let step = [5, 7, 9, 11][(deal & 3) as usize];
        (((k * step + (deal >> 2)) % 16) as f64 + chance::dice(deal, k)) / 16.0
    };
    for d in 1..16 {
        let (was, is) = (oftener(&steps, d), oftener(&chance::share, d));
        println!("{d} apart: {was:.2} by steps, {is:.2} now");
        assert!(is < 1.12, "{d} apart: {is:.2}");
        if [3, 7, 9, 13].contains(&d) {
            assert!(was > 1.3, "the old way is caught: {d} apart {was:.2}");
        }
    }
}

/// How many of these pairs of choices are tied: among the songs where the
/// first falls in one tenth of its range (as the songs of one style do), the
/// second is in one quarter of its own more than half the time.
fn tied(share: &dyn Fn(u64, u64) -> f64) -> usize {
    let mut tied = 0;
    for a in 0..40u64 {
        for b in (0..40u64).filter(|b| *b != a) {
            let mut quarters = [0usize; 4];
            for n in (0..640).filter(|n| share(a, *n) < 0.1) {
                quarters[((4.0 * share(b, n)) as usize).min(3)] += 1;
            }
            let all: usize = quarters.iter().sum();
            tied += usize::from(2 * quarters.iter().max().unwrap() > all);
        }
    }
    tied
}

/// The style a song is of says nothing of its other choices. (It did: each
/// choice went round evenly for ever by a step of its own, there were few
/// different steps, and two near each other went round together: one style
/// drew the same one of its four tunes twenty times in twenty.)
#[test]
fn one_choice_does_not_tie_another() {
    let round = |which: u64, number: u64| {
        let mix = seed::mix(which, 2) >> 9;
        let step = (0..7).fold(chance::golden(1.0), |x, k| {
            1.0 / ((1 + (mix >> k & 1)) as f64 + x)
        });
        (chance::dice(which, 1) + step * number as f64).rem_euclid(1.0)
    };
    let (was, is) = (tied(&round), tied(&chance::share));
    assert!(was > 40, "the old way is caught: {was} of 1560");
    assert!(is < 10, "{is} of 1560");
}

#[test]
fn nobody_sits_in_two_chairs() {
    for genre in GENRES {
        for n in 0..40 {
            let mut who: Vec<String> = instruments_of(genre, n).into_iter().map(|p| p.1).collect();
            who.retain(|w| {
                !matches!(
                    &**w,
                    "kit"
                        | "tight-kit"
                        | "metal-kit"
                        | "garage-kit"
                        | "studio-kit"
                        | "tr808"
                        | "tr909"
                )
            });
            let all = who.len();
            who.sort();
            who.dedup();
            assert_eq!(who.len(), all, "{genre} {n}: {who:?}");
        }
    }
}

/// Dungeon synth sends for another where one cannot reach: he is hired too.
#[test]
fn who_stands_in_for_another_has_no_other_chair() {
    let mut twice = Vec::new();
    for n in 0..800 {
        let mut who: Vec<String> = (instruments_of("dungeon synth", n).into_iter())
            .map(|p| p.1)
            .collect();
        who.sort();
        if who.windows(2).any(|w| w[0] == w[1]) {
            twice.push(format!("{n}: {who:?}"));
        }
    }
    assert!(twice.is_empty(), "{} of 800: {twice:#?}", twice.len());
}

#[test]
fn a_take_longer_than_the_phrase_goes_round_again() {
    let s = write(4, "", "(lead (take 3 (tune (1 4))))").unwrap();
    let on: Vec<Q> = notes(&s).iter().map(|n| n.0).collect();
    assert_eq!(on, [Q::ZERO, Q::bars(1), Q::bars(2)]);
}

/// Discriminator for the refractory-pocket law: requires non-trivial peak
/// eruptions, a sharp post-peak energy shadow, and a post-peak laid-back
/// microtiming shift.
fn passes_refractory_pocket_law(energy: &[f64], micro: &[f64], is_peak: &[bool]) -> bool {
    let peaks: Vec<usize> = is_peak
        .iter()
        .enumerate()
        .filter_map(|(i, &p)| p.then_some(i))
        .collect();
    if peaks.len() < 10 || peaks.len() > 96 {
        return false;
    }
    let mut pre_e = Vec::new();
    let mut post_e = Vec::new();
    let mut pre_dt = Vec::new();
    let mut post_dt = Vec::new();
    for i in peaks {
        for k in 1..=2 {
            if let Some(j) = i.checked_sub(k) {
                pre_e.push(energy[j]);
                pre_dt.push(micro[j]);
            }
            if i + k < energy.len() {
                post_e.push(energy[i + k]);
                post_dt.push(micro[i + k]);
            }
        }
    }
    let mean = |v: &[f64]| v.iter().sum::<f64>() / v.len().max(1) as f64;
    let energy_drop = mean(&pre_e) - mean(&post_e);
    let timing_lag = mean(&post_dt) - mean(&pre_dt);
    energy_drop >= 0.20 && timing_lag >= 0.04
}

#[test]
fn recoil_law_keeps_its_dynamical_properties() {
    use super::recoil::{Params, Response, State, cue_drive, perform, step};

    // 1. Alpha-synapse cue kernel: inhibitory at coincidence, positive rebound
    //    peaking at d = 1.5 sixteenths.
    let cues = [(0.0, 1.0)];
    assert!(cue_drive(&cues, 0.0) < -0.2);
    let peak = cue_drive(&cues, 1.5);
    assert!(peak > 0.9 && peak > cue_drive(&cues, 0.5) && peak > cue_drive(&cues, 3.5));
    assert_eq!(cue_drive(&cues, 10.0), 0.0);

    // 2. Timescale separation: w decays faster than u during rest.
    let hot = State {
        v: 0.2,
        w: 1.0,
        u: 1.0,
    };
    let after = step(
        hot,
        4.0,
        0.5,
        0.0,
        Params {
            gain: 1.0,
            rest: 1.0,
            heat: 0.5,
        },
    )
    .next;
    assert!(after.w < after.u, "w={:.3} u={:.3}", after.w, after.u);

    // 3. Flat 16-bar pulse + Euclidean 7/64 cue produces non-repeating bars,
    //    emergent bursts/open-hats/breaths, refractory drop and heat bifurcation.
    let make = |heat: f64, cue_pat: &str| {
        let text = format!(
            "(song t (bpm 138) (key f minor) (seed 7)
               (players (hats tr808))
               (section 16 full {heat:.2}
                 (hats (pocket 1.05 1 (loop (grid (kick \"{cue_pat}\")))
                               (loop (grid (hats \"xxxxxxxxxxxxxxxx\")))))))"
        );
        song("t", &text, books).unwrap()
    };
    let cue_a = chance::euclid(7, 64, 0);
    let cue_b = chance::euclid(5, 32, 0);
    let cool = make(0.22, &cue_a);
    let hot_a = make(0.85, &cue_a);
    let hot_b = make(0.85, &cue_b);

    let hits = |s: &Song| -> Vec<(Q, synth::instruments::node::Drum, f32, f32)> {
        s.music
            .events
            .iter()
            .filter_map(|e| match e.what {
                What::Hit {
                    drum, vel, tune, ..
                } => Some((e.at, drum, vel, tune)),
                _ => None,
            })
            .collect()
    };
    let ha = hits(&hot_a);
    let hb = hits(&hot_b);
    let hc = hits(&cool);
    // Bounds: every hit strictly inside [0, 16 bars).
    assert!(ha.iter().all(|h| h.0 >= Q::ZERO && h.0 < Q::bars(16)));
    // Emergent open hats and multi-stroke bursts (multiple hits in one sixteenth).
    assert!(
        ha.iter()
            .any(|h| h.1 == synth::instruments::node::Drum::OpenHat)
    );
    let bursts_in = |v: &[(Q, synth::instruments::node::Drum, f32, f32)]| -> usize {
        let mut counts = std::collections::BTreeMap::<i64, usize>::new();
        for h in v {
            *counts.entry(h.0.times(16).unwrap().floor()).or_insert(0) += 1;
        }
        counts.values().filter(|&&c| c >= 2).count()
    };
    assert!(bursts_in(&ha) >= 6, "expected emergent ratchets");
    // Cue sensitivity: changing only the kick cue changes the performed hats.
    assert_ne!(ha, hb);
    // Heat bifurcation: higher heat drives more open/accented peak releases.
    let opens = |v: &[(Q, synth::instruments::node::Drum, f32, f32)]| {
        v.iter()
            .filter(|h| h.1 == synth::instruments::node::Drum::OpenHat)
            .count()
    };
    assert!(
        opens(&ha) > opens(&hc),
        "hot={} cool={}",
        opens(&ha),
        opens(&hc)
    );
    // Non-repetition: at least 12 of 16 bars differ in stroke signature.
    let mut bar_sigs: Vec<Vec<(i64, u8)>> = vec![Vec::new(); 16];
    for h in &ha {
        let b = h.0.floor() as usize;
        let step16 = h.0.times(16).unwrap().floor() % 16;
        let tag = match h.1 {
            synth::instruments::node::Drum::OpenHat => 2,
            _ if h.2 < 0.45 => 0,
            _ => 1,
        };
        bar_sigs[b].push((step16, tag));
    }
    bar_sigs.sort();
    bar_sigs.dedup();
    assert!(bar_sigs.len() >= 12, "only {} unique bars", bar_sigs.len());

    // 4. Structural anchors (kick/snare/clap) are never dropped.
    let anchor_song = write(
        8,
        "",
        "(drums (hand 1.2 1.2 (loop (grid (kick \"X---\") (clap \"--------X-------\")))))",
    )
    .unwrap();
    let kicks = anchor_song
        .music
        .events
        .iter()
        .filter(|e| {
            matches!(
                e.what,
                What::Hit {
                    drum: synth::instruments::node::Drum::Kick,
                    ..
                }
            )
        })
        .count();
    let claps = anchor_song
        .music
        .events
        .iter()
        .filter(|e| {
            matches!(
                e.what,
                What::Hit {
                    drum: synth::instruments::node::Drum::Clap,
                    ..
                }
            )
        })
        .count();
    assert!(kicks >= 32 && claps >= 8, "kicks={kicks} claps={claps}");

    // 5. Empty music passes through safely.
    let empty = perform(
        &music::Music::rest(Q::ZERO),
        &music::Music::rest(Q::ZERO),
        Params {
            gain: 1.0,
            rest: 1.0,
            heat: 0.5,
        },
    )
    .unwrap();
    assert!(empty.events.is_empty());

    // 6. Trap book wires `answer` / `hand` into every song with distinct results.
    let mut pages = Vec::new();
    for n in 0..20u64 {
        let p = piece("trap", n).unwrap();
        assert!(
            p.page.contains("(pocket ") || p.page.contains("(hand "),
            "trap {n} missing law"
        );
        pages.push(p.page);
    }
    pages.sort();
    pages.dedup();
    assert_eq!(pages.len(), 20);

    // 7. Showcase song songs/laws/n1.vau parses, scores cleanly and is 90..180 s.
    let n1 = include_str!("../../songs/laws/n1.vau");
    let (sc, said) = score("n1.vau", n1, books::shelf).unwrap();
    assert!(said.is_empty(), "n1 warnings: {said:?}");
    let secs = sc.chart.end.to_f64() * 4.0 * 60.0 / sc.chart.bpm.get();
    assert!((90.0..=180.0).contains(&secs), "n1 duration={secs:.1}s");

    // 8. Pure step trace satisfies the refractory-pocket law directly.
    let cue_str = chance::euclid(7, 64, 0);
    let cue_pts: Vec<(f64, f64)> = (0..256)
        .filter(|&i| cue_str.as_bytes()[i % 64] == b'x')
        .map(|i| (i as f64, 0.85))
        .collect();
    let mut st = State::default();
    let params = Params {
        gain: 1.05,
        rest: 1.0,
        heat: 0.85,
    };
    let (mut energy, mut micro, mut is_peak) = (Vec::new(), Vec::new(), Vec::new());
    for i in 0..256 {
        let dt = if i == 0 { 0.0 } else { 1.0 };
        let ic = cue_drive(&cue_pts, i as f64);
        let s = step(st, dt, 0.8, ic, params);
        st = s.next;
        energy.push(if s.kind == Response::Drop {
            0.0
        } else {
            0.8 * s.vel_scale
        });
        micro.push(s.micro_six);
        is_peak.push(matches!(s.kind, Response::Burst(_) | Response::Open));
    }
    assert!(passes_refractory_pocket_law(&energy, &micro, &is_peak));
}

#[test]
fn recoil_fails_if_replaced_by_constant_or_random_picks() {
    use super::recoil::{Params, Response, State, cue_drive, step};

    // Real law passes.
    let cue_str = chance::euclid(7, 64, 0);
    let cue_pts: Vec<(f64, f64)> = (0..256)
        .filter(|&i| cue_str.as_bytes()[i % 64] == b'x')
        .map(|i| (i as f64, 0.85))
        .collect();
    let mut st = State::default();
    let params = Params {
        gain: 1.05,
        rest: 1.0,
        heat: 0.85,
    };
    let (mut energy, mut micro, mut is_peak) = (Vec::new(), Vec::new(), Vec::new());
    for i in 0..256 {
        let dt = if i == 0 { 0.0 } else { 1.0 };
        let s = step(st, dt, 0.8, cue_drive(&cue_pts, i as f64), params);
        st = s.next;
        energy.push(if s.kind == Response::Drop {
            0.0
        } else {
            0.8 * s.vel_scale
        });
        micro.push(s.micro_six);
        is_peak.push(matches!(s.kind, Response::Burst(_) | Response::Open));
    }
    assert!(
        passes_refractory_pocket_law(&energy, &micro, &is_peak),
        "real law must pass"
    );

    // Constant replacement (flat or always-peak) fails.
    assert!(!passes_refractory_pocket_law(
        &[0.64; 256],
        &[0.0; 256],
        &[false; 256]
    ));
    assert!(!passes_refractory_pocket_law(
        &[0.8; 256],
        &[0.05; 256],
        &[true; 256]
    ));

    // Plain i.i.d. random replacement with matched peak/drop rates fails across 20 seeds.
    let peak_rate = is_peak.iter().filter(|&&p| p).count() as f64 / 256.0;
    let drop_rate = energy.iter().filter(|&&e| e == 0.0).count() as f64 / 256.0;
    for seed in 1..=20u64 {
        let mut r_e = Vec::with_capacity(256);
        let mut r_dt = Vec::with_capacity(256);
        let mut r_pk = Vec::with_capacity(256);
        for i in 0..256u64 {
            let u1 = chance::dice(seed, i * 4);
            let u2 = chance::dice(seed, i * 4 + 1);
            let u3 = chance::dice(seed, i * 4 + 2);
            let pk = u1 < peak_rate;
            let drop = !pk && u1 < peak_rate + drop_rate;
            r_pk.push(pk);
            r_e.push(if drop { 0.0 } else { 0.20 + 0.65 * u2 });
            r_dt.push(-0.08 + 0.30 * u3);
        }
        assert!(
            !passes_refractory_pocket_law(&r_e, &r_dt, &r_pk),
            "random seed {seed} unexpectedly passed refractory pocket law"
        );
    }
}

#[test]
fn the_turns_of_a_heptagon_are_a_group_acting_on_the_degrees() {
    use super::walk::Turn;
    let all: Vec<Turn> = (0..14).map(|i| Turn::new(i % 7, i >= 7)).collect();
    for a in &all {
        assert_eq!(a.then(Turn::HOME), *a);
        assert_eq!(Turn::HOME.then(*a), *a);
        assert_eq!(a.then(a.inverse()), Turn::HOME);
        for b in &all {
            for x in 0..7 {
                assert_eq!(a.then(*b).apply(x), b.apply(a.apply(x)));
            }
            for c in &all {
                assert_eq!(a.then(*b).then(*c), a.then(b.then(*c)));
            }
        }
    }
    // Two mirrors make a turn: the song moves though it only ever flips.
    let (m, n) = (Turn::new(0, true), Turn::new(1, true));
    assert!(!m.then(n).flip && m.then(n).t != 0);
    // The world plays it: a mirrored, shifted degree is the turned degree.
    for (t, flip) in [(3, false), (-2, true), (0, true)] {
        let w = eval::World {
            shift: t,
            flip,
            ..Default::default()
        };
        let plain = eval::World::default();
        for d in -9..12 {
            let x = Turn::new(t, flip).apply(d - 1);
            let p = w.degree(d).unwrap() - plain.degree(x + 1).unwrap();
            assert_eq!(p.rem_euclid(12), 0, "{t} {flip} {d}");
        }
    }
}

#[test]
fn a_walk_goes_out_by_its_switch_ups_and_comes_home_only_at_the_end() {
    use super::walk::{Turn, closed, nearest, symmetric};
    let sets = [
        [Turn::new(3, false), Turn::new(0, true)],
        [Turn::new(0, true), Turn::new(1, true)],
        [Turn::new(2, false), Turn::new(3, false)],
        [Turn::new(1, false), Turn::new(3, true)],
        [Turn::new(2, false), Turn::new(2, false)],
    ];
    for gens in sets {
        let steps = symmetric(&gens);
        for (len, order) in (4..18).zip(0..) {
            let Some(p) = nearest(&gens, len, order) else {
                panic!("{gens:?} has no walk near {len}");
            };
            assert_eq!(p.first(), Some(&Turn::HOME));
            assert_eq!(p.last(), Some(&Turn::HOME));
            assert!(p[1..p.len() - 1].iter().all(|g| *g != Turn::HOME));
            for w in p.windows(2) {
                assert!(steps.contains(&w[0].inverse().then(w[1])), "{gens:?} {p:?}");
            }
            for w in p.windows(3) {
                assert_ne!(w[0], w[2], "never straight back");
            }
        }
    }
    // Two mirrors only go round: no closed walk shorter than the 14-gon.
    let m = [Turn::new(0, true), Turn::new(1, true)];
    assert!(closed(&m, 12, 0).is_none());
    assert_eq!(closed(&m, 14, 0).map(|p| p.len()), Some(15));
}

/// Each section of a page as a turn, if it has pitched lines to say it.
fn turns(page: &str) -> Vec<Option<super::walk::Turn>> {
    let trees = read("page", page).unwrap();
    let song = trees.iter().find(|n| n.head() == Some("song")).unwrap();
    (song.list().unwrap().iter())
        .filter(|n| n.head() == Some("section"))
        .map(|n| {
            let s = n.to_string();
            if let Some(at) = s.find("(with (shift ") {
                let rest = &s[at + 13..];
                let close = rest.find(')').unwrap();
                let t: i64 = rest[..close].parse().unwrap();
                let f = rest[close..].starts_with(") (flip 1)");
                Some(super::walk::Turn::new(t, f))
            } else {
                let pitched = n.list().unwrap()[4..].iter().any(|x| {
                    let h = match x.head() {
                        Some("at" | "enters") => x.list().unwrap()[2].head(),
                        h => h,
                    };
                    !matches!(h, Some("drums" | "breath" | "silence"))
                });
                pitched.then_some(super::walk::Turn::HOME)
            }
        })
        .collect()
}

#[test]
fn black_metal_is_a_closed_walk_by_few_switch_ups() {
    let mut forms = Vec::new();
    let asked = ready("black metal", 30);
    for &n in &asked {
        let page = piece("black metal", n).unwrap().page;
        let t = turns(&page);
        let home = Some(super::walk::Turn::HOME);
        assert_eq!(t.first(), Some(&home), "{n}: starts home");
        assert_eq!(t.last(), Some(&home), "{n}: comes home");
        let mid = &t[1..t.len() - 1];
        assert!(!mid.contains(&home), "{n}: home only at the ends {t:?}");
        let mut seen: Vec<_> = t.iter().flatten().collect();
        seen.sort_by_key(|g| g.index());
        seen.dedup();
        assert!(seen.len() >= 4, "{n}: it goes somewhere");
        // Every switch-up is one of a few, and their undoings.
        let mut steps = Vec::new();
        for w in t.windows(2) {
            if let [Some(a), Some(b)] = w {
                let s = a.inverse().then(*b);
                // (A place is held for two sections.)
                if a != b && !steps.contains(&s) {
                    steps.push(s);
                }
            }
        }
        assert!(steps.len() <= 4, "{n}: {steps:?}");
        forms.push(steps);
    }
    forms.sort_by_key(|s| s.iter().map(|g| g.index()).collect::<Vec<_>>());
    forms.dedup();
    let least = mark(5, 30, asked.len());
    assert!(forms.len() >= least, "songs switch up in ways of their own");
    // As it is heard: mostly home at the end. (A page may walk home and leave
    // its bridge's chords there.) And in four places: five of a hundred may
    // have three, and none fewer. A tune worn to its bones often bears one
    // chord only, and three held long are black metal too. Of 750 songs of
    // other numbers (95000 on, 250 of each style) 16 had three and none had
    // two; so a hundred have more than five such by chance about one time in
    // fifty.
    let all = Heard::all("black metal", 100);
    let mut closed = 0;
    let mut three = Vec::new();
    for (n, h) in all.iter().enumerate() {
        let (places, home) = heard::places(h);
        assert!(places >= 3, "{n}: {places} places");
        if places == 3 {
            three.push(n);
        }
        closed += usize::from(home && n < 30);
    }
    println!("only three places in {three:?}");
    assert!(three.len() <= 5, "only three places in {three:?}");
    println!("{closed} of 30 end where they began");
    assert!(closed >= 15, "{closed} of 30 end where they began");
}

/// The last beats of a bar are the last that are heard, however short the
/// metre's bars are.
#[test]
fn a_breath_is_as_long_in_any_metre() {
    for (meter, keep) in [("1", 4.0), ("7/8", 3.5), ("3/4", 3.0)] {
        for beats in [1.0, 2.0, 3.0, 4.0] {
            for stop in [format!("(breath {beats})"), format!("(out {beats} lead)")] {
                let text = format!(
                    "(song t (bpm 120) (key d minor) (meter {meter}) (players (lead cello))
  (section 8 quiet (lead (loop (tune (1 1/2)))) {stop})
  (section 8 quiet (lead (loop (tune (1 1/2))))))"
                );
                let s = song("t", &text, books).unwrap();
                // (A breath is there until the score is made; whoever is out
                // is out already: a note every half beat, the last one before
                // it, and the first after.)
                let end = 8.0 * keep;
                let hush = s.music.events.iter().find(|e| e.what == What::Hush);
                let from = match hush {
                    Some(e) => {
                        let (at, len) = (4.0 * e.at.to_f64(), 4.0 * e.len.to_f64());
                        assert!((at + len - end).abs() < 1e-6, "{meter} {stop}: {at} {len}");
                        at
                    }
                    None => {
                        let at = (s.music.events.iter())
                            .filter(|e| matches!(e.what, What::Note { .. }))
                            .map(|e| 4.0 * e.at.to_f64());
                        0.5 + at.filter(|t| *t < end - 1e-6).fold(0.0, f64::max)
                    }
                };
                assert_eq!(hush.is_some(), stop.starts_with("(breath"));
                assert!(
                    (from - (end - beats)).abs() < 1e-6,
                    "{meter} {stop}: {from}"
                );
            }
        }
    }
}

/// An edit of one stretch loses no note held into it or out of it.
#[test]
fn an_edit_of_a_stretch_keeps_what_is_held_there() {
    let text = "(song t (bpm 120) (key d minor) (players (lead cello))
  (section 8 quiet (lead (on 3 4 (transpose 12) (tune (1 8) (5 8) (1 16))))))";
    let s = song("t", text, books).unwrap();
    let all: Vec<(f64, f64, f32)> = (s.music.events.iter())
        .filter_map(|e| match e.what {
            What::Note { pitch, .. } => Some((e.at.to_f64(), e.len.to_f64(), pitch)),
            _ => None,
        })
        .collect();
    // (Something sounds at every moment, and an octave up in the fourth bar.)
    let at = |t: f64| all.iter().find(|n| n.0 <= t && t < n.0 + n.1).map(|n| n.2);
    let low = at(2.5).unwrap();
    assert_eq!(at(3.5), Some(low + 12.0), "{all:?}");
    assert!(
        (0..32).all(|k| at(f64::from(k) / 4.0 + 0.01).is_some()),
        "{all:?}"
    );
}

/// A canon said round and round stays in time: its first voice is where the
/// tune alone would be.
#[test]
fn a_canon_comes_round_when_its_tune_does() {
    let played = |how: &str| -> Vec<(i64, i64)> {
        let text = format!(
            "(song t (bpm 120) (key d minor) (players (lead cello))
  (section 16 quiet (lead (loop {how}))))"
        );
        let s = song("t", &text, books).unwrap();
        let note = |e: &super::music::Event| match e.what {
            What::Note { pitch, .. } => {
                Some(((e.at.to_f64() * 64.0).round() as i64, pitch.round() as i64))
            }
            _ => None,
        };
        s.music.events.iter().filter_map(note).collect()
    };
    let tune = "(tune (1 2) (2 2) (3 2) (5 2) (4 2) (3 2) (2 2) (1 2))";
    let alone = played(tune);
    for late in ["1/2", "1", "2"] {
        let two = played(&format!("(canon {late} 12 {tune})"));
        assert!(alone.iter().all(|n| two.contains(n)), "{late}: {two:?}");
        assert!(two.len() * 4 > alone.len() * 5, "{late}");
    }
}

/// A bass walks into the next chord in any metre: in three as many of its
/// steps are heard as in four, each a beat before the bar line.
#[test]
fn a_bass_walks_in_three_as_in_four() {
    let steps = |meter: &str, keep: f64| {
        let text = format!(
            "(song t (bpm 120) (key d minor) (meter {meter}) (players (bass double-bass))
  (section 64 quiet (bass (loop (bottom (low (chords (1 1) (4 1) (6 1) (5 1) (2 1) (7 1) (3 1) (5 1))))))))"
        );
        let s = song("t", &text, books).unwrap();
        let before = |t: f64| (4.0 * t).rem_euclid(4.0 * keep);
        (s.music.events.iter())
            .filter(|e| matches!(e.what, What::Note { .. }))
            .filter(|e| (before(e.at.to_f64()) - (4.0 * keep - 1.0)).abs() < 1e-6)
            .map(|e| match e.what {
                What::Note { pitch, .. } => pitch.round() as i64,
                _ => 0,
            })
            .collect::<Vec<_>>()
    };
    let four = steps("1", 1.0);
    // (The same steps, whatever the metre: none is pulled back on its chord.)
    assert!(four.len() >= 5, "{four:?}");
    assert_eq!(steps("3/4", 0.75), four);
    assert_eq!(steps("7/8", 0.875), four);
}

/// What sounds in four bars from `from` of a song: who plays, when in
/// them, how long and what (what is held over from before sounds on); and
/// the chords they stand on.
fn four_bars(s: &Song, from: i64) -> Vec<String> {
    let (a, b) = (Q::bars(from), Q::bars(from + 4));
    let mut out: Vec<String> = (s.music.events.iter())
        .filter(|e| matches!(e.what, What::Note { .. } | What::Stands(_)))
        .filter_map(|e| {
            let what = match &e.what {
                What::Note { pitch, .. } => format!("{pitch}"),
                What::Stands(c) => format!("on {c}"),
                _ => return None,
            };
            let e = e.within(a, b).unwrap()?;
            let at = e.at.minus(a).unwrap().to_f64();
            Some(format!("{at:.4} {:.4} {:?} {what}", e.len.to_f64(), e.part))
        })
        .collect();
    out.sort();
    out
}

/// A tune of eight bars in a section of twelve is sung, and its second half
/// again: tune, bass and chords all say it, though a chord is held across
/// the middle.
#[test]
fn a_section_ends_where_its_tune_does() {
    let before = "(phrase way (chords (1 2) (6 1) (4 3) (5 2)))
(phrase theme (tune (1 3) 2 (3 2) (5 2) (1 3) 2 (3 2) (5 2) (5 4) (6 4) (8 2) 7 6 (5 2) (1 2)))";
    let of = |bars: i64, lead: &str| {
        let text = format!(
            "{before}\n(song t (bpm 120) (key d minor) (players (lead cello) (bass double-bass) (held cello))
  (section {bars} full (over way) (lead {lead}) (bass (loop (roots (low way))))
    (held (loop way))))"
        );
        song("t", &text, books).unwrap()
    };
    for bars in [12, 20] {
        let s = of(bars, "(loop theme)");
        let last = four_bars(&s, bars - 4);
        assert!(last.iter().any(|x| x.contains("lead")), "{last:?}");
        assert!(last.iter().any(|x| x.contains("on ")), "{last:?}");
        assert_eq!(last, four_bars(&s, 4), "{bars}");
        // (And who holds the chords holds the one that began before.)
        let held = |x: &&String| x.contains("held") && x.starts_with("0.0000");
        assert!(last.iter().filter(held).count() >= 3, "{last:?}");
    }
    // At half the speed it is sixteen: all of it, eight, and its last four.
    let (short, long) = (
        of(28, "(loop (half-time theme))"),
        of(32, "(loop (half-time theme))"),
    );
    let sung = |s: &Song, from: i64| -> Vec<String> {
        (four_bars(s, from).into_iter())
            .filter(|x| x.contains("lead"))
            .collect()
    };
    for (a, b) in [(0, 0), (16, 16), (20, 20), (24, 28)] {
        assert_eq!(sung(&short, a), sung(&long, b), "{a}");
    }
    // Only what has been said whole is ended so: in four bars it begins at
    // its beginning, as its chords do, and as whoever takes four bars of it.
    let four = four_bars(&of(4, "(loop theme)"), 0);
    assert_eq!(four, four_bars(&of(8, "(loop theme)"), 0));
    assert_eq!(four, four_bars(&of(4, "(take 4 theme)"), 0));
    // A riff goes round as ever.
    let riff = of(6, "(loop (tune (1 4) (2 4) (3 4) (4 4)))");
    let sung: Vec<f32> = (riff.music.events.iter())
        .filter(|e| e.part.as_deref() == Some("lead"))
        .filter_map(|e| match e.what {
            What::Note { pitch, .. } if e.at >= Q::bars(4) => Some(pitch),
            _ => None,
        })
        .collect();
    assert_eq!(sung.len(), 2);
}

/// A phrase that rewrites itself says the end of what it has become, and
/// what listens to somebody in it hears them where they are.
#[test]
fn the_end_said_again_is_this_rounds() {
    let before = "(op up (k 'm) here (become '(up ,(+ k 7) ,m)) (step '(with (shift ,k) ,m) here))
(phrase theme (tune (1 4) (2 4) (3 4) (4 4) (5 4) (6 4) (7 4) (8 4)))";
    let s = write(12, before, "(lead (loop (up 0 theme)))").unwrap();
    let all: Vec<f32> = notes(&s).iter().map(|n| n.1).collect();
    assert_eq!(all.len(), 12, "{all:?}");
    for k in 0..4 {
        assert_eq!(all[8 + k], all[4 + k] + 12.0, "{all:?}");
    }
    // (A drum in bar 11 only is heard in bar 11.)
    let drums = "(drums (at 11 (grid (kick \"X---------------\"))))";
    let s = write(
        12,
        before,
        &format!("{drums} (lead (loop (pulse (struck kick (their drums)) theme)))"),
    )
    .unwrap();
    let at: Vec<f64> = notes(&s).iter().map(|n| n.0.to_f64()).collect();
    assert_eq!(at, [10.0]);
}

/// Whether a section is in fours, or is a build; or an ending that has one bar more
/// for its last blow to ring in: everybody is done on the first beat of the bar
/// before it, and somebody holds what was struck there to the end.
fn in_fours(song: &Song, s: &Scene) -> bool {
    let bars = s.bars as i64;
    if bars % 4 == 0 || (s.role == "rise" && bars <= 6) {
        return true;
    }
    let bar = song.meter.to_f64();
    let end = s.from + s.bars * bar;
    let blow = end - 2.0 * bar;
    let played = |e: &&music::Event| {
        !matches!(
            e.what,
            What::Section { .. } | What::Stands(_) | What::Hush | What::Out(_)
        )
    };
    let all = || song.music.events.iter().filter(played);
    let to = |e: &music::Event| e.at.to_f64() + e.len.to_f64();
    // (A tape is struck all the while it runs.)
    let after = |e: &music::Event| {
        let from = e.at.to_f64();
        let runs = matches!(e.what, What::Read(_)) && to(e) > blow + 1e-6;
        from < end - 1e-6 && (from > blow + 1e-6 || runs)
    };
    let rings = |e: &music::Event| {
        matches!(e.what, What::Note { .. })
            && (e.at.to_f64() - blow).abs() < 1e-6
            && to(e) > end - 1e-6
    };
    s.role == "close" && bars % 4 == 1 && bars > 1 && !all().any(after) && all().any(rings)
}

/// Every section of the books that time theirs by seconds is in fours: none
/// breaks its tune off after six bars. (The others choose their own bars.)
#[test]
fn sections_come_in_fours() {
    for genre in ["breakcore", "thall"] {
        for n in 62100..62106 {
            let page = super::page(genre, n).unwrap();
            let song = told("page", &page, books, true).unwrap().0;
            let all = scenes_of(&song, &page);
            assert!(all.len() >= 3, "{genre} {n}: {} sections", all.len());
            for s in all {
                assert!(in_fours(&song, &s), "{genre} {n}: {}", s.written);
            }
        }
    }
}

#[test]
fn only_an_ending_that_rings_has_a_bar_more() {
    let fours = |role: &str, lead: &str, bass: &str| {
        let page = format!(
            "(phrase line (tune (1 1) (2 1) (3 1) (4 1)))
(song t (bpm 120) (key d minor) (players (lead cello) (bass double-bass) (drums tight-kit))
  (section 9 {role} (lead {lead}) (bass {bass})))"
        );
        let song = told("page", &page, books, true).unwrap().0;
        in_fours(&song, &scenes_of(&song, &page)[0])
    };
    let rings = "(seq (take 7 (loop line)) (tune (1 8)))";
    let stops = "(seq (take 7 (loop line)) (tune (1 1) (- 7)))";
    assert!(fours("close", rings, stops) && fours("close", rings, rings));
    // A new stroke while it rings, in the last bar or before.
    let anew = |at: &str| format!("(seq (take 7 (loop line)) (tune (1 1) {at}))");
    assert!(!fours("close", rings, &anew("(- 3) (1 4)")));
    assert!(!fours("close", rings, &anew("(- 5) (1 2)")));
    assert!(!fours("close", rings, &anew("(- 1) (1 6)")));
    // A tune broken off, with nobody else or while somebody holds a note; a blow
    // that nobody holds; and what is no ending.
    assert!(!fours("close", "(loop line)", "(loop line)"));
    assert!(!fours("close", "(loop line)", rings));
    assert!(!fours("close", stops, stops));
    assert!(!fours("full", rings, stops));
}

/// Who comes in at a bar comes in at that bar, in the middle of a held note
/// if need be.
#[test]
fn whoever_enters_enters_then() {
    for bar in [2, 3, 5, 6] {
        let text = format!(
            "(song t (bpm 120) (key d minor) (players (bass double-bass))
  (section 8 quiet (bass (enters {bar} (loop (tune (1 8) (4 12) (5 12)))))))"
        );
        let s = song("t", &text, books).unwrap();
        let first = (s.music.events.iter())
            .filter(|e| matches!(e.what, What::Note { .. }))
            .map(|e| e.at)
            .min();
        assert_eq!(first, Some(Q::bars(bar - 1)));
    }
}

/// What comes nearer or goes away goes on as it does so: the same notes at
/// the same times as if it stood still, only nearer or further.
#[test]
fn what_comes_and_goes_does_not_begin_again() {
    let played = |how: &str| -> Vec<(i64, i64)> {
        let text = format!(
            "(phrase line (tune (1 2) (2 2) (3 2) (4 2) (5 2) (4 2) (3 2) (2 2) (1 2) (3 2) (5 2) (6 2) (7 2) (5 2) (2 2) (1 2)))
(song t (bpm 120) (key d minor) (players (lead cello))
  (section 8 quiet (lead {how}))
  (section 4 quiet (lead (loop line))))"
        );
        let s = song("t", &text, books).unwrap();
        let mut all: Vec<(i64, i64)> = (s.music.events.iter())
            .filter_map(|e| match e.what {
                What::Note { pitch, .. } if e.at < Q::bars(8) => {
                    Some(((e.at.to_f64() * 64.0).round() as i64, pitch.round() as i64))
                }
                _ => None,
            })
            .collect();
        all.sort_unstable();
        all
    };
    let still = played("(loop line)");
    assert_eq!(still.len(), 16);
    for how in [
        "(build 4 (loop line))",
        "(leave 4 (loop line))",
        "(leave 2 line)",
    ] {
        assert_eq!(played(how), still, "{how}");
    }
}

#[test]
fn no_song_is_cut_short() {
    for genre in GENRES {
        for n in 0..40 {
            let p = piece(genre, n).unwrap();
            let seconds = p.score.chart.end.to_f64() * 240.0 / p.score.chart.bpm.get();
            assert!(
                (85.0..=230.0).contains(&seconds),
                "{genre} {n}: {seconds:.0} s"
            );
        }
    }
}

#[test]
fn a_drummer_holds_back_where_the_song_does() {
    let text = "(phrase b (grid (kick \"X---x---\") (snare \"----X---\") (hats \"x-x-x-x-\")))
(song t (bpm 120) (key d minor) (players (drums tight-kit) (tape tight-kit (tape 120 0.2)))
(section 4 quiet 0.2 (drums (loop b)))
(section 4 full 1.0 (drums (loop b)))
(section 4 quiet 0.2 (tape (mangle 0.5 b)))
(section 4 full 1.0 (tape (mangle 0.5 b))))";
    let s = song("t", text, books).unwrap();
    let mean = |v: Vec<f32>| v.iter().sum::<f32>() / v.len() as f32;
    let force = |from: i64| {
        let mut all = Vec::new();
        for e in &s.music.events {
            if e.at < Q::bars(from) || e.at >= Q::bars(from + 4) {
                continue;
            }
            let hits = |e: &super::music::Event| match e.what {
                What::Hit { vel, .. } => Some(vel),
                _ => None,
            };
            match &e.what {
                What::Read(r) => all.extend(r.reel.music.events.iter().filter_map(hits)),
                _ => all.extend(hits(e)),
            }
        }
        mean(all)
    };
    assert!(force(0) < 0.6 * force(4), "live: {} {}", force(0), force(4));
    assert!(
        force(8) < 0.7 * force(12),
        "tape: {} {}",
        force(8),
        force(12)
    );
}

#[test]
fn two_drummers_never_play_at_once() {
    use super::play::Player;
    for genre in GENRES {
        for n in 0..40 {
            let page = piece(genre, n).unwrap().page;
            // (They trade before a bar loses its end: counted in four.)
            if page.contains("(meter 7/8)") || page.contains("(meter 3/4)") {
                continue;
            }
            let (song, _) = told("page", &page, books::shelf, false).unwrap();
            let people: Vec<&Player> = (song.players.iter())
                .filter(|p| p.sits_at_a_kit())
                .collect();
            let mut who: std::collections::BTreeMap<i64, std::collections::BTreeSet<&str>> =
                Default::default();
            let mut kicks = who.clone();
            for e in &song.music.events {
                let Some(p) = people.iter().find(|p| Some(&p.name) == e.part.as_ref()) else {
                    continue;
                };
                let half = |k: i64| (2.0 * e.at.to_f64() + 1e-6) as i64 + k;
                match &e.what {
                    What::Read(_) => {
                        for of in [&mut who, &mut kicks] {
                            of.entry(half(0)).or_default().insert(&p.name);
                        }
                    }
                    What::Hit { drum, .. } => {
                        who.entry(half(0)).or_default().insert(&p.name);
                        if *drum == synth::instruments::node::Drum::Kick {
                            kicks.entry(half(0)).or_default().insert(&p.name);
                        }
                    }
                    _ => {}
                }
            }
            assert!(kicks.values().all(|w| w.len() <= 1), "{genre} {n}");
        }
    }
}

/// What one expression comes to, the word book known.
fn value(text: &str) -> Result<eval::Value, read::Fault> {
    let here = Here {
        names: Rc::new(Names::default()),
        world: Rc::new(World::default()),
    };
    let mut ev = Eval::new(Box::new(|_| None));
    ev.learn(WORDS, &here)?;
    let node = read("t", text)?.remove(0);
    ev.eval(&node, &here)
}

#[test]
fn what_would_be_written_out_for_ever_is_refused_where_it_is_asked() {
    for body in [
        "(lead (take 1 (tune (1 1/1000000000))))",
        "(lead (arp 1/1000000000 (tune (1 4))))",
        "(drums (with (bars 1000000000) (mangle 1 (grid (kick \"x---\")))))",
        "(lead (pulse \"x\" (rest 400000000)))",
        "(lead (with (bars 1000000000000) (every 1)))",
    ] {
        let began = web_time::Instant::now();
        let f = write(4, "", body).unwrap_err();
        assert!(began.elapsed().as_secs() < 5, "{body}");
        assert!(f.said.contains("more than a song"), "{body}: {f}");
        assert_eq!(f.at.line, 4, "{body}: {f}");
    }
}

#[test]
fn a_pitch_out_of_all_reason_is_refused() {
    for body in [
        "(lead (with (shift 9223372036854775807) (tune 2)))",
        "(lead (with (flip 1) (tune -9223372036854775808)))",
        "(lead (with (octave 9223372036854775807) (tune 1)))",
        "(lead (with (octave 20) (tune 1)))",
        "(lead (chords (9223372036854775806 1)))",
        "(lead (with (octave 9) (chords (7 1 open))))",
        "(lead (tune c2147483647))",
    ] {
        let f = write(1, "", body).unwrap_err();
        assert!(f.said.contains("pitch"), "{body}: {f}");
    }
}

#[test]
fn a_form_of_sections_longer_than_any_song_is_refused() {
    let f =
        value("(unfold 8 9223372036854775807 9223372036854775807 (walk (1 0)) (0 lead (tune 1)))");
    assert!(f.is_err());
}

#[test]
fn a_tape_brake_cropped_away_stops_nothing() {
    let text = "(phrase b (grid (kick \"X---\") (snare \"--------X-------\")))
        (song t (bpm 120) (key d minor) (players (drums tight-kit) (sub 808-bass))
        (section 1 full (drums (take 1/2 (chop b \"abcdefghijkl>___\"))) (sub (tune (d2 4)))))";
    let (s, _) = score("t", text, books).unwrap();
    let sub = s.parts().iter().find(|p| p.0 == "sub").unwrap();
    let crate::pattern::score::Part::Voiced { voice, .. } = &sub.1 else {
        panic!()
    };
    let end = voice.placed().iter().map(|n| n.0.plus(n.1).unwrap()).max();
    assert!(end.unwrap() > Q::sixteenths(12), "{end:?}");
}

#[test]
fn songs_far_along_still_draw_apart() {
    let at = |number: u64| {
        let mut ev = Eval::new(Box::new(|_| None));
        ev.number = number;
        (0..4).map(|_| ev.draw_as("x")).collect::<Vec<f64>>()
    };
    let far = 1u64 << 55;
    let all: Vec<Vec<f64>> = (far..far + 6).map(at).collect();
    for w in all.windows(2) {
        assert!((w[0][0] - w[1][0]).abs() > 1e-6, "{all:?}");
    }
}

#[test]
fn a_walk_is_found_however_long_the_form_and_never_from_nothing() {
    use super::walk::Turn;
    let voices = [unfold::Voice {
        from: 0.0,
        name: "lead".into(),
        ways: vec!["(tune 1)".into()],
    }];
    let s = unfold::unfold(60, (1, 1), &voices, 0.3, 1, &[Turn::new(1, false)], &[]).unwrap();
    assert!(s.iter().any(|x| x.contains("(with (shift")), "{s:?}");
    assert!(unfold::unfold(60, (4, 8), &voices, 0.3, 1, &[Turn::HOME], &[]).is_err());
    let f = value("(unfold 60 4 8 (walk (0 0)) (0 lead (tune 1)))");
    assert!(f.is_err());
}

#[test]
fn a_line_goes_on_or_moves_on() {
    use super::walk::Turn;
    let voices = [
        unfold::Voice {
            from: 0.0,
            name: "lead".into(),
            ways: vec!["(tune 1)".into(), "(tune 2)".into(), "(tune 3)".into()],
        },
        unfold::Voice {
            from: 0.0,
            name: "pad".into(),
            ways: vec!["(rest 1)".into()],
        },
    ];
    let (mut stays, mut of) = (0, 0);
    for k in 0..40 {
        let turn = f64::from(k) / 40.0;
        let gens = [Turn::new(1, false), Turn::new(0, true)];
        let s = unfold::unfold(88, (4, 8), &voices, turn, 3 + k as u64, &gens, &[]).unwrap();
        let ways: Vec<usize> = (s.iter())
            .filter_map(|x| voices[0].ways.iter().position(|w| x.contains(w.as_str())))
            .collect();
        stays += ways.windows(2).filter(|w| w[0] == w[1]).count();
        of += ways.len() - 1;
    }
    println!("stays {stays} of {of}");
    assert!(4 * stays > of, "it may go on: {stays} of {of}");
    assert!(3 * stays < 2 * of, "and does not always: {stays} of {of}");
}

#[test]
fn when_everyone_is_wanted_everyone_plays() {
    let voices: Vec<unfold::Voice> = ["drums", "bass", "lead"]
        .map(|n| unfold::Voice {
            from: 0.0,
            name: n.into(),
            ways: vec!["(rest 1)".into()],
        })
        .into();
    for k in 0..10 {
        let s = unfold::unfold(88, (4, 8), &voices, f64::from(k) / 10.0, 5, &[], &[]).unwrap();
        // (A song may begin, or end, with one of them alone.)
        for x in &s[1..s.len() - 1] {
            assert!(
                ["(drums ", "(bass ", "(lead "]
                    .iter()
                    // (A tune is not given away on the way up.)
                    .all(|v| x.contains(v) || (*v == "(lead " && x.contains(" rise "))),
                "{x}"
            );
        }
    }
}

#[test]
fn huge_whole_numbers_wander_as_small_ones_do() {
    assert_eq!(
        chance::euclid(3, 7, i64::MAX),
        chance::euclid(3, 7, i64::MAX.rem_euclid(7))
    );
    let Ok(eval::Value::List(l)) = value("(each k 8 (between 0 9223372036854775807))") else {
        panic!()
    };
    let n: Vec<Q> = (l.iter())
        .map(|v| match v {
            eval::Value::Num(q) => *q,
            _ => panic!(),
        })
        .collect();
    assert!(n.iter().all(|q| *q >= Q::ZERO), "{n:?}");
    assert!(n.iter().any(|q| *q > Q::bars(1 << 40)), "{n:?}");
}

#[test]
fn a_cue_is_heard_only_near_it() {
    use super::recoil::cue_drive;
    let cues: Vec<(f64, f64)> = (0..300u32)
        .map(|i| {
            (
                f64::from(i) * 0.75,
                0.2 + 0.6 * chance::dice(9, u64::from(i)),
            )
        })
        .collect();
    for k in 0..900 {
        let t = f64::from(k) * 0.25 - 3.0;
        let mut plain = 0.0;
        for &(tc, ac) in &cues {
            let d = t - tc;
            if (-1e-6..=8.0).contains(&d) {
                plain += if d < 1e-6 {
                    -0.30 * ac
                } else {
                    ac * d / 1.5 * (1.0 - d / 1.5).exp()
                };
            }
        }
        assert!(
            (cue_drive(&cues, t) - plain.clamp(-0.45, 1.20)).abs() < 1e-12,
            "{t}"
        );
    }
}

#[test]
fn a_walk_home_at_the_end_is_not_a_repeat() {
    use super::walk::{Turn, repeats};
    let (a, b) = (Turn::new(1, false), Turn::new(2, false));
    assert_eq!(repeats(&[Turn::HOME, a, b, Turn::HOME]), 0);
    assert_eq!(repeats(&[Turn::HOME, a, b, a, Turn::HOME]), 1);
    assert_eq!(repeats(&[Turn::HOME, a, Turn::HOME, b]), 1);
}

/// What a page's phrase of that name first is; or whose page has none.
fn phrase_of(page: &str, name: &str, whose: &str) -> read::Node {
    let is =
        |t: &&read::Node| t.head() == Some("phrase") && t.list().unwrap()[1].word() == Some(name);
    let trees = read("page", page).unwrap();
    let found = trees.iter().find(is);
    let found = found.unwrap_or_else(|| panic!("{whose}: no phrase `{name}` on its page"));
    found.list().unwrap()[2].clone()
}

/// The chord (its degree) in each of a song's eight bars.
fn loop_of(genre: &str, n: u64) -> Vec<String> {
    let page = super::page(genre, n).unwrap();
    let way = phrase_of(&page, "way", &format!("{genre} {n}"));
    let mut out = Vec::new();
    for c in &way.list().unwrap()[1..] {
        let c = c.list().unwrap();
        let bars: usize = c[1].to_string().parse().unwrap();
        out.extend(std::iter::repeat_n(c[0].to_string(), bars));
    }
    out
}

/// What is wrong with the chords of so many songs of a genre: too few loops, or
/// two songs too often on one chord in the same bar.
fn alike_in_chords(genre: &str, how: &str, loops: &[Vec<String>]) -> Vec<String> {
    let staged = matches!(genre, "thall" | "black metal" | "dungeon synth");
    let least = if staged { 20 } else { 30 };
    // (Eight loops for every song made this 0.32; thall stays at home, and
    // trap and riddim go back there every other bar.)
    let most = match genre {
        "thall" => 0.42,
        "trap" => 0.29,
        "breakcore" => 0.24,
        _ => 0.27,
    };
    assert!(loops.iter().all(|l| l.len() == 8), "{genre} {how}");
    let all: std::collections::BTreeSet<_> = loops.iter().collect();
    let (share, of) = (heard::on_one_chord(loops), loops.len());
    println!(
        "{genre}, {how}: {share:.3}, {} loops in {of} songs",
        all.len()
    );
    let mut wrong = Vec::new();
    if all.len() < mark(least, 40, of) {
        wrong.push(format!("{genre}, {how}: {} loops in {of} songs", all.len()));
    }
    if share >= most {
        wrong.push(format!(
            "{genre}, {how}: two of {of} songs are on one chord in {share:.3} of their bars"
        ));
    }
    wrong
}

/// So many songs with their chords ready on the page are enough to be asked. (Of
/// four of breakcore's, one set of dice in five is too alike by chance; of
/// fifteen one in a hundred, and of the nineteen among its first two hundred one
/// in a hundred too, counted with all that has fewer loops: 594 songs, drawn
/// from again and again.)
const ENOUGH_READY: usize = 15;

/// The songs of a genre whose written chords are asked: of its first forty, or
/// its first two hundred if that is too few. None if those are too few as well:
/// its pages write themselves, and what is heard of them is asked alone.
fn asked_as_written(genre: &str) -> Vec<u64> {
    let forty = ready(genre, 40);
    if forty.is_empty() || forty.len() >= ENOUGH_READY {
        return forty;
    }
    let more = ready(genre, 200);
    if more.len() < ENOUGH_READY {
        return Vec::new();
    }
    more
}

#[test]
fn songs_have_chords_of_their_own() {
    let mut missed = Vec::new();
    // (A fugue stands on its subject, a concerto on its ritornello.)
    for genre in GENRES.into_iter().filter(|g| *g != "baroque") {
        let written: Vec<_> = (asked_as_written(genre).iter())
            .map(|n| loop_of(genre, *n))
            .collect();
        if written.is_empty() {
            println!("{genre}: its pages write themselves, and are asked as they are heard");
        } else {
            missed.extend(alike_in_chords(genre, "written", &written));
        }
        let heard: Vec<Vec<String>> = (Heard::all(genre, 40).iter())
            .map(|h| h.home().iter().map(ToString::to_string).collect())
            .collect();
        missed.extend(alike_in_chords(genre, "heard", &heard));
    }
    assert!(missed.is_empty(), "{missed:?}");
}

/// Forty songs on one loop are caught by what is heard, and forty on two by turns;
/// forty that each have their own are not.
#[test]
fn songs_that_share_their_chords_are_caught() {
    let of = |song: usize, loops: usize| -> Vec<String> {
        let k = song % loops;
        (0..8)
            .map(|b| (1 + (k * (b + 1) + k / 7 + b) % 7).to_string())
            .collect()
    };
    for genre in GENRES {
        let wrong = |loops: usize| {
            let all: Vec<Vec<String>> = (0..40).map(|n| of(n, loops)).collect();
            alike_in_chords(genre, "planted", &all)
        };
        assert_eq!(wrong(1).len(), 2, "{genre}: one loop for all");
        assert_eq!(wrong(2).len(), 2, "{genre}: two loops by turns");
        assert!(wrong(40).is_empty(), "{genre}: {:?}", wrong(40));
    }
}

#[test]
fn a_loop_of_chords_moves_and_comes_home() {
    let mut famous = 0;
    for seed in 0..20_000u64 {
        let mut k = 0;
        let mut dice = || {
            k += 1;
            chance::dice(seed, k)
        };
        let l = super::tunes::progress(false, &mut dice);
        assert_eq!(l.iter().map(|c| c.1).sum::<i64>(), 8);
        assert!(l.iter().any(|c| c.0 == 1), "{l:?}");
        assert!(l.windows(2).all(|w| w[0].0 != w[1].0), "{l:?}");
        assert_ne!(l[0].0, l[l.len() - 1].0, "{l:?}");
        famous += usize::from(l == [(1, 2), (6, 2), (3, 2), (7, 2)]);
    }
    assert!(famous > 0, "the loop everyone knows is one of them");
}

/// Each `(drum "pattern")` written in a song's phrases.
fn patterns(genre: &str, n: u64, drum: &str) -> Vec<String> {
    let page = piece(genre, n).unwrap().page;
    let key = format!("({drum} \"");
    let head = page.split("(song ").next().unwrap();
    head.split(&key)
        .skip(1)
        .map(|p| p.split('"').next().unwrap().to_owned())
        .collect()
}

#[test]
fn songs_have_beats_of_their_own() {
    // (What is written, all of it; and the two bars a song's drummers play
    // oftenest, one to a song.)
    for (genre, drum, what, least, apart) in [
        ("breakcore", "kick", Sound::Kick, 60, 30),
        ("breakcore", "snare", Sound::Snare, 24, 20),
        ("dubstep", "kick", Sound::Kick, 55, 30),
        ("dubstep", "snare", Sound::Snare, 20, 20),
        ("thall", "kick", Sound::Kick, 45, 18),
    ] {
        let asked = ready(genre, 40);
        let mut all: Vec<String> = (asked.iter())
            .flat_map(|n| patterns(genre, *n, drum))
            .collect();
        let of = all.len();
        all.sort();
        all.dedup();
        println!("{genre} {drum}: {} different of {of}", all.len());
        let least = mark(least, 40, asked.len());
        assert!(all.len() >= least, "{genre} {drum}: {} of {of}", all.len());
        let heard = heard::beats_apart(&Heard::all(genre, 40), what);
        println!("{genre} {drum}: {heard} main beats in 40 songs");
        assert!(
            heard >= apart,
            "{genre} {drum}: {heard} main beats in 40 songs"
        );
    }
}

#[test]
fn a_beat_is_a_beat() {
    use super::beats::{Feel, kicks, snares, ticks};
    for seed in 0..2_000u64 {
        let mut k = 0;
        let mut dice = || {
            k += 1;
            chance::dice(seed, k)
        };
        for feel in [Feel::Back, Feel::Half] {
            let (k, s) = (kicks(3, feel, &mut dice), snares(feel, &mut dice));
            let hits = |t: &str| -> Vec<usize> {
                let t: Vec<char> = t.chars().filter(|c| *c != '|').collect();
                (0..t.len()).filter(|i| t[*i] != '-').collect()
            };
            let (kick, snare) = (hits(&k), hits(&s));
            assert!((5..=8).contains(&kick.len()), "{k}");
            // The first bar's backbeat is where it is looked for, and no
            // kick is under it.
            let home: &[usize] = if feel == Feel::Back { &[4, 12] } else { &[8] };
            assert!(home.iter().all(|h| snare.contains(h)), "{s}");
            assert!(home.iter().all(|h| !kick.contains(h)), "{k} {s}");
            assert_ne!(k.split('|').next(), k.split('|').nth(1), "{k}");
        }
        let t = ticks(&mut dice);
        assert!(t.chars().filter(|c| *c != '-').count() >= 4, "{t}");
    }
}

/// Whether so many of these songs do it as `least` to `most` of forty would.
fn a_share(so_many: usize, of: usize, least: usize, most: usize) -> bool {
    (least * of..=most * of).contains(&(40 * so_many))
}

/// One in twenty at least begins, or ends, with one player alone, and eleven in
/// twenty at the most.
fn some_alone(alone: usize, of: usize) -> bool {
    a_share(alone, of, 2, 22)
}

/// How many songs a genre is asked for. (Breakcore is ten worlds, and eight of
/// them never leave one player alone: 13 of 200 ended so when this was written,
/// and 17 with a way of dark's own. Two of forty are too much to ask of that: one
/// set of dice in four has fewer, or one in seven. Of two hundred it is ten, the
/// same share: then one set in six has fewer, or one in 46.)
fn asked_how_it_ends(genre: &str) -> u64 {
    if genre == "breakcore" { 200 } else { 40 }
}

/// Ten worlds by turns, of which one now and then ends with somebody alone: that
/// is not enough, and two of them that do it every other time are.
#[test]
fn one_world_alone_now_and_then_is_too_few() {
    let of = asked_how_it_ends("breakcore") as usize;
    let alone = |worlds: usize, every: usize| {
        (0..of)
            .filter(|n| n % 10 < worlds && n / 10 % every == 0)
            .count()
    };
    assert!(!some_alone(alone(1, 3), of) && !some_alone(0, of));
    assert!(some_alone(alone(2, 2), of));
    assert!(!some_alone(alone(6, 1), of));
    assert!(!some_alone(1, 40) && some_alone(2, 40) && some_alone(22, 40) && !some_alone(23, 40));
}

#[test]
fn songs_begin_and_end_in_ways_of_their_own() {
    // (All that is wrong, in every genre: the first one hides no other.)
    let mut wrong = Vec::new();
    // (A fugue begins with one voice and ends with all, every time.)
    for genre in GENRES.into_iter().filter(|g| *g != "baroque") {
        let mut first = Vec::new();
        let mut last = Vec::new();
        for n in 0..asked_how_it_ends(genre) {
            let page = piece(genre, n).unwrap().page;
            let of = scenes(&page);
            let end = |s: &Scene| {
                // (A held breath is nobody.)
                let who = s.lines.iter().filter(|x| {
                    let text = x.to_string();
                    !text.starts_with("(breath")
                        && !text.starts_with("(out")
                        && !text.starts_with("(over")
                        && !edits(&text)
                        && !text.contains("(silence")
                });
                ((s.heat * 100.0) as i64, who.count())
            };
            first.push(end(&of[0]));
            last.push(end(&of[of.len() - 1]));
        }
        for (what, ends) in [("begin", first), ("end", last)] {
            let (alone, of) = (ends.iter().filter(|e| e.1 == 1).count(), ends.len());
            let hot = ends.iter().filter(|e| e.0 >= 62).count();
            let mut heats: Vec<i64> = ends.iter().map(|e| e.0).collect();
            heats.sort_unstable();
            heats.dedup();
            println!(
                "{genre} {what}: hot {hot}, alone {alone} of {of}, {} heats",
                heats.len()
            );
            // (A deathcore song ends in its slam, a concerto in its tutti.)
            let most = if matches!(genre, "thall" | "baroque") {
                26
            } else {
                18
            };
            let mut law = |is_so: bool, had: String| {
                if !is_so {
                    wrong.push(format!("{genre} {what}: {had}"));
                }
            };
            law(a_share(hot, of, 3, most), format!("{hot} hot of {of}"));
            law(some_alone(alone, of), format!("{alone} alone of {of}"));
            // (Five times the songs have not five times the heats: sets of forty
            // had 18 to 25, the two hundred 39 and 48. Twelve is three in five of
            // the 20 a set of forty ends with, and 24 three in five of 39.)
            let least = if of == 200 { 24 } else { 12 };
            law(heats.len() >= least, format!("{heats:?}"));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn peaks_and_the_way_into_them_are_not_all_alike() {
    for genre in GENRES {
        let (mut full, mut whole, mut small) = (0, 0, 0);
        let (mut into, mut stopped, mut partly) = (0, 0, 0);
        for n in 0..40 {
            let page = piece(genre, n).unwrap().page;
            let s = shape(&page);
            let most = s.iter().map(|x| x.1.len()).max().unwrap();
            let all = scenes(&page);
            for (k, x) in all.iter().enumerate() {
                if x.role == "full" {
                    full += 1;
                    whole += usize::from(s[k].1.len() == most);
                    small += usize::from(s[k].1.len() + 2 <= most);
                }
                if all.get(k + 1).is_some_and(|y| y.heat - x.heat > 0.12) {
                    into += 1;
                    stopped += usize::from(x.lines.iter().any(|y| y.head() == Some("breath")));
                    partly += usize::from(x.lines.iter().any(|y| y.head() == Some("out")));
                }
            }
        }
        println!(
            "{genre}: {full} peaks, {whole} whole, {small} small; into {into}, {stopped} stop, {partly} partly"
        );
        // (Without its guitars, its low end and its drums thall is not thall:
        // there is little to leave out.)
        // (And a band that is small already has fewer to spare.)
        let some = genre == "thall" || 10 * small > full;
        // (Five players in a crypt all play in its vault.)
        let some = some || matches!(genre, "dungeon synth" | "baroque");
        let whole = if genre == "dungeon synth" { 0 } else { whole };
        assert!(
            10 * whole < 7 * full && some,
            "{genre}: {whole} {small} of {full}"
        );
        assert!(3 * stopped < into && 10 * partly > into, "{genre}");
    }
}

#[test]
fn whoever_is_out_is_out_and_the_others_go_on() {
    let text = "(phrase b (grid (kick \"X---x---\")))
(song t (bpm 120) (key d minor) (players (drums tight-kit (tape 120 0.2)) (lead cello) (bass double-bass))
(section 2 full (drums (chop b \"abcdefghijklmnop|abcdefghijklmnop\")) (lead (tune (1 8))) (bass (loop (tune (1 1)))) (out 2 drums bass)))";
    let s = song("t", text, books).unwrap();
    let edge = Q::sixteenths(24);
    for e in &s.music.events {
        let end = e.at.plus(e.len).unwrap();
        match (e.part.as_deref(), &e.what) {
            (Some("lead"), _) => assert_eq!(end, Q::bars(2)),
            (Some("bass"), _) => assert!(end <= edge),
            (Some("drums"), What::Read(_)) => assert!(end <= edge),
            _ => {}
        }
    }
    let none =
        "(song t (bpm 120) (key d minor) (players (lead cello)) (section 1 full (out 2 nobody)))";
    assert!(song("t", none, books).is_err());
}

#[test]
fn the_feet_follow_the_riff() {
    let mut riffs = std::collections::BTreeSet::new();
    let asked = ready("thall", 40);
    for &n in &asked {
        let page = piece("thall", n).unwrap().page;
        let of = |key: &str| -> Vec<char> {
            let t = page.split(key).nth(1).and_then(|t| t.split('"').nth(1));
            let t = t.unwrap_or_else(|| panic!("thall {n}: no {key} \"...\") on its page"));
            t.chars().filter(|c| *c != '|').collect()
        };
        let (riff, kick) = (of("(phrase riff"), of("(phrase stomp"));
        assert_ne!(16 % riff.len(), 0, "{n}");
        assert_eq!(kick.len(), 128, "{n}");
        for (i, k) in kick.iter().enumerate() {
            let r = riff[i % riff.len()];
            assert!(*k == '-' || r != '.', "{n}: a kick at {i} the riff has not");
            assert!(r != 'X' || *k == 'X', "{n}: the lean at {i} is missed");
        }
        riffs.insert(riff);
    }
    let least = mark(36, 40, asked.len());
    assert!(riffs.len() >= least, "{} riffs", riffs.len());
    // And as they are played, whatever they are read from. (Of what is played
    // in the big scenes, kicks fall while a stroke rings, too, and in fills:
    // half of them on a stroke, and under a fifth on another song's.)
    let all = Heard::all("thall", 40);
    let on = |k: usize, by: usize| heard::feet_on(&all[k], &all[(k + by) % 40]).unwrap();
    let middle = |by: usize| {
        let mut v: Vec<f64> = (0..40).map(|k| on(k, by)).collect();
        v.sort_by(f64::total_cmp);
        println!(
            "kicks on a guitar's stroke, {by} songs on: {:.2} {:.2} {:.2}",
            v[0], v[20], v[39]
        );
        v[20]
    };
    let (own, next) = (middle(0), middle(1));
    assert!(
        own >= 0.4 && own - next >= 0.2,
        "{own:.2}, and {next:.2} on another's"
    );
    let riffs = heard::drops_apart(&all, Of::Guitars);
    assert!(riffs >= 36, "{riffs} riffs heard");
}

#[test]
fn a_guitar_sings_in_black_metal() {
    let sings = |n: &u64| {
        let page = piece("black metal", *n).unwrap().page;
        let song = page.split("(song ").nth(1).unwrap().to_owned();
        song.contains("sung")
    };
    // (It is always among its parts; a short song may not come to it.)
    let asked = ready("black metal", 40);
    let least = mark(36, 40, asked.len());
    assert!(asked.iter().filter(|n| sings(n)).count() >= least);
    let all = Heard::all("black metal", 40);
    let heard = all.iter().filter(|h| heard::a_guitar_sings(h)).count();
    println!("a guitar is heard to sing in {heard}");
    // (Nor does every one that picks the tune pick it long enough to be told.)
    assert!(heard >= 30, "a guitar is heard to sing in {heard} of 40");
}

#[test]
fn a_drop_is_not_the_last_songs() {
    for (genre, name, by) in [
        ("dubstep", "call", Of::Lows),
        ("dubstep", "answer", Of::Lows),
        // (What its drummers play, whatever its world calls it.)
        ("breakcore", "(grid", Of::Drums),
        ("black metal", "tremolo", Of::Guitars),
    ] {
        let asked = ready(genre, 40);
        let mut all: Vec<String> = (asked.iter())
            .map(|n| {
                let page = piece(genre, *n).unwrap().page;
                if name.starts_with('(') {
                    let drums = page.split("(phrase ").filter(|p| p.contains(name));
                    return drums.map(|p| p.split_once(' ').unwrap().1).collect();
                }
                let of = page.split(&format!("(phrase {name}")).nth(1);
                let of = of.unwrap_or_else(|| panic!("{genre} {n}: no phrase `{name}`"));
                of.split("(phrase").next().unwrap().to_owned()
            })
            .collect();
        all.sort();
        all.dedup();
        let least = mark(30, 40, asked.len());
        assert!(all.len() >= least, "{genre} {name}: {} of 40", all.len());
        let heard = heard::drops_apart(&Heard::all(genre, 40), by);
        println!(
            "{genre} {name}: {} written, {heard} heard ({by:?})",
            all.len()
        );
        assert!(heard >= 30, "{genre} {by:?}: {heard} drops in 40 songs");
    }
}

#[test]
fn a_bass_goes_somewhere_and_stays_in_its_key() {
    let text = |m: &str| {
        format!(
            "(phrase way (chords (1 1) (4 1) (6 1) (5 1) (3 1) (7 1) (1 1) (6 1)))
(song t (bpm 120) (key d minor) (seed 5) (players (lead cello)) (section 8 full (lead ({m} (low (low way))))))"
        )
    };
    let of = |m: &str| notes(&song("t", &text(m), books).unwrap());
    let (plain, walks) = (of("roots"), of("bottom"));
    assert_eq!(plain.len(), 8);
    assert!(walks.len() > 9 && walks.len() < 15, "{}", walks.len());
    // Every chord still begins on its root.
    assert!(
        plain
            .iter()
            .all(|p| walks.iter().any(|w| w.0 == p.0 && w.1 == p.1))
    );
    let key = [2, 4, 5, 7, 9, 10, 0];
    let inside = |p: f32| key.contains(&(p as i32).rem_euclid(12));
    assert!(walks.iter().all(|w| inside(w.1)), "{walks:?}");
}

#[test]
fn a_song_goes_somewhere_else_and_mostly_comes_back() {
    for genre in GENRES {
        let mut back = 0;
        // (The second way a page has ready; and then what is heard of all.)
        let asked = ready(genre, 40);
        for &n in &asked {
            let page = piece(genre, n).unwrap().page;
            let trees = read("page", &page).unwrap();
            let song = trees.iter().find(|t| t.head() == Some("song")).unwrap();
            let away: Vec<bool> = (song.list().unwrap().iter())
                .filter(|t| t.head() == Some("section"))
                // (Where a section says what it stands on, a finale may
                // quote the bridge at home.)
                .map(|t| match t.to_string() {
                    said if genre == "breakcore" => said.contains("(over other-way)"),
                    said => said.contains("other-"),
                })
                .collect();
            let first = away.iter().position(|x| *x);
            let last = away.iter().rposition(|x| *x);
            if let (Some(a), Some(b)) = (first, last) {
                let home = b + 1 < away.len();
                back += usize::from(home);
                assert!(a > 0 && (!home || b - a < 3), "{genre} {n}: {away:?}");
            }
            let of = |name: &str| phrase_of(&page, name, &format!("{genre} {n}")).to_string();
            assert_ne!(of("way"), of("other-way"), "{genre} {n}");
        }
        let there = asked.iter().filter(|n| {
            let page = piece(genre, **n).unwrap().page;
            page.split("(song ").nth(1).unwrap().contains("other-")
        });
        let of = asked.len();
        let there = there.count();
        assert!(there >= mark(36, 40, of), "{genre}");
        assert!(
            back >= mark(20, 40, of),
            "{genre}: {back} of {of} come back"
        );
        let all = Heard::all(genre, 40);
        let gone = all.iter().filter(|h| h.goes().0).count();
        let home = all.iter().filter(|h| h.goes().1).count();
        println!("{genre}: written {there} go and {back} come back; heard {gone} and {home}");
        assert!(
            gone >= 36 && home >= 20,
            "{genre}: heard, {gone} go and {home} come back"
        );
    }
}

#[test]
fn quick_hands_are_quick_and_broad_ones_broad() {
    use super::tunes::{Hand, invent};
    let notes = |hand: Hand| -> f64 {
        let mut all = 0;
        for seed in 0..200u64 {
            let mut k = 0;
            let mut dice = || {
                k += 1;
                chance::dice(seed, k)
            };
            let t = invent(&[1, 1, 6, 6, 4, 4, 5, 5], hand, None, &mut dice);
            let tree = read("t", &t).unwrap();
            let beats: f64 = (tree[0].list().unwrap()[1..].iter())
                .map(|n| n.list().map_or(1.0, |l| l[1].to_string().parse().unwrap()))
                .sum();
            assert_eq!(beats, 32.0, "{t}");
            all += tree[0].list().unwrap().len() - 1;
        }
        f64::from(all as u32) / 200.0
    };
    let (quick, plain, broad) = (notes(Hand::Quick), notes(Hand::Plain), notes(Hand::Broad));
    assert!(
        quick > 1.15 * plain && broad < 0.8 * plain,
        "{quick} {plain} {broad}"
    );
}

/// What a page says of its tether, and the page without that.
fn untethered(page: &str, n: u64) -> (String, String) {
    let from = page.find("(tether ");
    let from = from.unwrap_or_else(|| panic!("black metal {n}: no (tether ...) on its page"));
    let to = from + page[from..].find(')').unwrap() + 1;
    let without = format!("{}{}", &page[..from], &page[to..]);
    (page[from..to].to_owned(), without)
}

#[test]
fn tether_law_mathematics_and_black_metal_integration() {
    use super::tether::{Params, State, advance, drum_lock, strike, trace_half_bars};

    // 1. Spontaneous symmetry breaking from identical initial phases (0, 0, 0):
    //    frustrated coupling repels guitars and wall into anti-phase.
    let mut st = State::default();
    let params = Params {
        coupling: 0.65,
        lock: 0.24,
    };
    let mut g_cos = Vec::new();
    let mut w_cos = Vec::new();
    for s in 0..512 {
        st = advance(st, 0.25, params.coupling);
        if s % 2 == 0 {
            st = drum_lock(st, 0.85, params.lock);
        }
        st = strike(st, 0, 0.8);
        if s % 16 == 0 {
            st = strike(st, 1, 0.8);
        }
        if s % 2 == 0 {
            st = strike(st, 2, 0.8);
        }
        if s % 8 == 7 {
            g_cos.push(st.theta[0].cos());
            w_cos.push(st.theta[1].cos());
        }
    }
    let mean = |v: &[f64]| v.iter().sum::<f64>() / v.len() as f64;
    let (mg, mw) = (mean(&g_cos), mean(&w_cos));
    let cov: f64 = g_cos
        .iter()
        .zip(&w_cos)
        .map(|(a, b)| (a - mg) * (b - mw))
        .sum();
    let sg = g_cos.iter().map(|a| (a - mg).powi(2)).sum::<f64>().sqrt();
    let sw = w_cos.iter().map(|b| (b - mw).powi(2)).sum::<f64>().sqrt();
    let anti = cov / (sg * sw);
    assert!(
        anti < -0.80,
        "guitars and wall must repel into anti-phase: {anti:.3}"
    );

    // 2. Fatigue rises faster when surging forward (cos=+1) than recessed (cos=-1)
    //    and decays exponentially across rests.
    let fwd = strike(
        State {
            theta: [0.0; 3],
            fatigue: [0.0; 3],
        },
        0,
        0.9,
    );
    let rec = strike(
        State {
            theta: [std::f64::consts::PI, 0.0, 0.0],
            fatigue: [0.0; 3],
        },
        0,
        0.9,
    );
    assert!(fwd.fatigue[0] > 3.0 * rec.fatigue[0]);
    let rested = advance(fwd, 9.0, params.coupling);
    assert!(rested.fatigue[0] < 0.2 * fwd.fatigue[0]);

    // 3. Adler drum locking pulls a fresh hand closer to 0 than a fatigued hand.
    let fresh = drum_lock(
        State {
            theta: [0.6, 0.0, 0.0],
            fatigue: [0.0; 3],
        },
        1.0,
        params.lock,
    );
    let tired = drum_lock(
        State {
            theta: [0.6, 0.0, 0.0],
            fatigue: [0.9, 0.0, 0.0],
        },
        1.0,
        params.lock,
    );
    assert!(fresh.theta[0] < tired.theta[0] && tired.theta[0] < 0.6);

    // 4. Black metal book wires each song's own `(tether coupling lock)` into every
    //    song, removing that single line yields the exact same written notes/pitches,
    //    never deletes notes, never brightens `air.dark`, and keeps still/quiet
    //    sections at unity gain.
    let mut tether_lines = Vec::new();
    for n in 1..=12u64 {
        let page = piece("black metal", n).unwrap().page;
        let (line, stripped) = untethered(&page, n);
        tether_lines.push(line);
        assert_ne!(page, stripped);
        if n <= 6 {
            let s_on = song("on", &page, books::shelf).unwrap();
            let s_off = song("off", &stripped, books::shelf).unwrap();
            assert_eq!(s_on.music.events.len(), s_off.music.events.len());
            let params_n = s_on.tether.unwrap();
            let trace = trace_half_bars(&s_off.music, params_n);
            // (Two half bars a bar, of the shortest song a style writes.)
            assert!(trace.len() >= 80, "{n}: {}", trace.len());
            for (a, b) in s_on.music.events.iter().zip(&s_off.music.events) {
                assert_eq!(a.part, b.part);
                if let (
                    What::Note {
                        pitch: p1, air: a1, ..
                    },
                    What::Note {
                        pitch: p2, air: a2, ..
                    },
                ) = (&a.what, &b.what)
                {
                    assert_eq!(p1, p2);
                    assert!(a1.dark + 1e-5 >= a2.dark, "song {n} brightened a note");
                }
            }
            let rides = s_on.tether_rides.as_ref().unwrap();
            for ev in &s_off.music.events {
                if let What::Section { heat, .. } = ev.what
                    && f64::from(heat) <= 0.38
                {
                    let end = ev.at.plus(ev.len).unwrap();
                    for hand in &rides.hands {
                        for &(t, g, d) in hand {
                            if t >= ev.at && t < end {
                                assert_eq!(g, 0.0, "song {n} moved quiet gain");
                                assert_eq!(d, 0.0, "song {n} moved quiet dark");
                            }
                        }
                    }
                }
            }
        }
    }
    tether_lines.sort();
    tether_lines.dedup();
    assert!(
        tether_lines.len() >= 5,
        "songs should pick varied tether parameters: {tether_lines:?}"
    );
}

#[test]
fn tether_fails_if_replaced_by_constant_or_random_picks() {
    use super::tether::{Params, State, advance, drum_lock, strike};

    let params = Params {
        coupling: 0.65,
        lock: 0.24,
    };
    let mut st = State::default();
    let (mut g_cos, mut w_cos, mut g_sin, mut lag) =
        (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for s in 0..512 {
        st = advance(st, 0.25, params.coupling);
        if s % 2 == 0 {
            st = drum_lock(st, 0.85, params.lock);
        }
        st = strike(st, 0, 0.8);
        if s % 16 == 0 {
            st = strike(st, 1, 0.8);
        }
        if s % 2 == 0 {
            st = strike(st, 2, 0.8);
        }
        if s % 8 == 7 {
            let th0 = st.theta[0];
            g_cos.push(th0.cos());
            w_cos.push(st.theta[1].cos());
            g_sin.push(th0.sin());
            lag.push(th0.sin().max(0.0) * (0.35 + 0.65 * st.fatigue[0]));
        }
    }
    assert!(
        passes_tether_law(&g_cos, &w_cos, &g_sin, &lag),
        "real tether law must pass"
    );

    // Constant replacement (even stream, both guitars as one) fails.
    assert!(!passes_tether_law(
        &[1.0; 64], &[1.0; 64], &[0.0; 64], &[0.0; 64]
    ));
    assert!(!passes_tether_law(
        &[0.5; 64],
        &[-0.5; 64],
        &[0.5; 64],
        &[0.2; 64]
    ));

    // Matched-rate IID random picks fail across all 20 seeds.
    for seed in 1..=20u64 {
        let mut rg = Vec::with_capacity(64);
        let mut rw = Vec::with_capacity(64);
        let mut rs = Vec::with_capacity(64);
        let mut rl = Vec::with_capacity(64);
        for k in 0..64u64 {
            let th_g = chance::dice(seed, k * 4) * std::f64::consts::TAU;
            let th_w = chance::dice(seed, k * 4 + 1) * std::f64::consts::TAU;
            let f_g = chance::dice(seed, k * 4 + 2) * 0.55;
            rg.push(th_g.cos());
            rw.push(th_w.cos());
            rs.push(th_g.sin());
            rl.push(th_g.sin().max(0.0) * (0.35 + 0.65 * f_g));
        }
        assert!(
            !passes_tether_law(&rg, &rw, &rs, &rl),
            "random seed {seed} unexpectedly passed tether law"
        );
    }
}

#[test]
fn tether_gives_equal_turns_varied_song_speeds_and_never_chokes_sustains() {
    use super::tether::{Params, State, advance, drum_lock, strike};

    // 1. Different song `(coupling, lock)` settings yield distinct swell speeds.
    let flips_for = |coupling: f64, lock: f64| -> (usize, f64, f64) {
        let mut st = State::default();
        let mut g_pos = 0usize;
        let mut w_pos = 0usize;
        let mut prev_sign = 0i8;
        let mut flips = 0usize;
        for s in 0..1024 {
            st = advance(st, 0.25, coupling);
            if s % 2 == 0 {
                st = drum_lock(st, 0.85, lock);
            }
            st = strike(st, 0, 0.8);
            if s % 16 == 0 {
                st = strike(st, 1, 0.8);
            }
            if s % 2 == 0 {
                st = strike(st, 2, 0.8);
            }
            if s % 8 == 7 {
                let c0 = st.theta[0].cos();
                let c1 = st.theta[1].cos();
                if c0 > 0.0 {
                    g_pos += 1;
                }
                if c1 > 0.0 {
                    w_pos += 1;
                }
                let sign = if c0 >= c1 { 1 } else { -1 };
                if prev_sign != 0 && sign != prev_sign {
                    flips += 1;
                }
                prev_sign = sign;
            }
        }
        (flips, g_pos as f64 / 128.0, w_pos as f64 / 128.0)
    };
    let (flips_slow, g_slow, w_slow) = flips_for(0.48, 0.20);
    let (flips_fast, g_fast, w_fast) = flips_for(1.00, 0.20);
    assert!(
        flips_fast > flips_slow + 4,
        "higher coupling must swell faster: slow={flips_slow} fast={flips_fast}"
    );
    // Equal turns: both guitars spend ~42-58% of half-bars in the forward half-cycle.
    for (g, w) in [(g_slow, w_slow), (g_fast, w_fast)] {
        assert!((0.40..=0.60).contains(&g), "guitars forward share {g:.2}");
        assert!((0.40..=0.60).contains(&w), "wall forward share {w:.2}");
    }

    // 2. Across songs 7..=12, held chords (`len > 1/16`) and bass are never newly
    //    choked to `short = true`, and bass gain ride is identically 0.0 dB.
    for n in 7..=12u64 {
        let page = piece("black metal", n).unwrap().page;
        let (_, bare) = untethered(&page, n);
        let s_on = song("on", &page, books::shelf).unwrap();
        let s_off = song("off", &bare, books::shelf).unwrap();
        let rides = s_on.tether_rides.as_ref().unwrap();
        assert!(
            rides.hands[2].iter().all(|&(_, g, _)| g == 0.0),
            "song {n} bass gain ride must stay 0 dB"
        );
        for (a, b) in s_on.music.events.iter().zip(&s_off.music.events) {
            if let (What::Note { short: s1, .. }, What::Note { short: s0, .. }) = (&a.what, &b.what)
            {
                if b.part.as_deref() == Some("bass") {
                    assert_eq!(s1, s0, "song {n} altered bass short flag");
                } else if b.len > Q::sixteenths(1) {
                    assert!(!(*s1 && !*s0), "song {n} choked a held note {:?}", b.part);
                }
            }
        }
    }
    let _ = Params {
        coupling: 0.6,
        lock: 0.24,
    };
}

/// Discriminator for the coupled picking-hands law (`tether`): requires
/// (1) coherent multi-half-bar stereo swells (`std(L-R) * lag1(L-R) >= 0.70`),
/// (2) anti-phase opposition between guitars and wall (`corr(L, R) <= -0.70`),
/// and (3) larger slip drag while guitars are in the slip half-cycle.
fn passes_tether_law(g_cos: &[f64], w_cos: &[f64], g_sin: &[f64], lag: &[f64]) -> bool {
    let n = g_cos.len().min(w_cos.len()).min(g_sin.len()).min(lag.len());
    if n < 16 {
        return false;
    }
    let diff: Vec<f64> = (0..n).map(|i| g_cos[i] - w_cos[i]).collect();
    let mean = |v: &[f64]| v.iter().sum::<f64>() / v.len() as f64;
    let std = |v: &[f64], m: f64| {
        (v.iter().map(|x| (x - m).powi(2)).sum::<f64>() / v.len() as f64).sqrt()
    };
    let corr = |a: &[f64], b: &[f64]| {
        let (ma, mb) = (mean(a), mean(b));
        let (sa, sb) = (std(a, ma), std(b, mb));
        if sa < 1e-9 || sb < 1e-9 {
            return 0.0;
        }
        a.iter()
            .zip(b)
            .map(|(x, y)| (x - ma) * (y - mb))
            .sum::<f64>()
            / (a.len() as f64 * sa * sb)
    };
    let md = mean(&diff);
    let sd = std(&diff, md);
    let lag1 = corr(&diff[..n - 1], &diff[1..]);
    let swell = sd * lag1.max(0.0);
    let anti = corr(&g_cos[..n], &w_cos[..n]);
    let slip_lags: Vec<f64> = (0..n)
        .filter(|&i| g_sin[i] > 0.25)
        .map(|i| lag[i])
        .collect();
    let lock_lags: Vec<f64> = (0..n)
        .filter(|&i| g_sin[i] < -0.25)
        .map(|i| lag[i])
        .collect();
    if slip_lags.is_empty() || lock_lags.is_empty() {
        return false;
    }
    let lag_contrast = mean(&slip_lags) - mean(&lock_lags);
    swell >= 0.70 && anti <= -0.70 && lag_contrast >= 0.05
}

/// The sections of a song: their kind, and each line's words.
fn sections(genre: &str, n: u64) -> Vec<(String, Vec<String>)> {
    let page = piece(genre, n).unwrap().page;
    (scenes(&page).into_iter())
        .map(|s| {
            let lines = s.lines.iter().map(ToString::to_string).collect();
            (s.role, lines)
        })
        .collect()
}

#[test]
fn the_tune_is_heard_as_it_is_and_a_genre_keeps_what_it_is_made_of() {
    for (genre, who, tune) in [
        ("breakcore", "lead", "hook"),
        ("trap", "lead", "hook"),
        ("dubstep", "lead", "voice"),
        ("thall", "lead", "line"),
        ("black metal", "bow", "theme"),
        ("dungeon synth", "lead", "theme"),
    ] {
        for n in ready(genre, 40) {
            let mut all = sections(genre, n);
            // (A world of breakcore says its theme on whoever it likes, and
            // its name is the same in every one.)
            let page = super::page(genre, n).unwrap();
            let world = genre == "breakcore" && page.contains("(phrase theme");
            // (Thall's stands on its own feet: that is as it is, too.)
            for l in all.iter_mut().flat_map(|s| &mut s.1) {
                *l = l.replace("(free line)", "line");
                *l = l.replace("(free other-line)", "other-line");
            }
            let full: Vec<_> = all.iter().filter(|s| s.0 == "full").collect();
            let plain = format!("({who} (loop {tune}))");
            let away = format!("({who} (loop other-{tune}))");
            let turned = |l: &String| {
                l.contains(&format!("({who} (with"))
                    && (l.contains(&format!("(loop {tune})"))
                        || l.contains(&format!("(loop other-{tune})")))
            };
            // (Black metal picks its tune as fast as it can, on the guitars.)
            let picked = |l: &String| {
                let says = |t: &str| l.contains(&format!("(loop {t})"));
                genre == "black metal"
                    && ["sung", "other-sung", "(tide theme)", "(tide other-theme)"]
                        .into_iter()
                        .any(says)
            };
            let anyone = |l: &String| {
                let who = l.strip_prefix('(').and_then(|l| l.split_once(' '));
                world
                    && who.is_some_and(|(_, what)| {
                        matches!(
                            what,
                            "(loop theme))"
                                | "(loop other-theme))"
                                | "(loop tape))"
                                | "theme)"
                                | "tape)"
                        )
                    })
            };
            let heard = (full.iter()).filter(|s| {
                (s.1.iter()).any(|l| {
                    l.contains(&plain) || l.contains(&away) || turned(l) || picked(l) || anyone(l)
                })
            });
            let heard = heard.count();
            assert!(
                heard >= 1 && 4 * heard >= full.len(),
                "{genre} {n}: {heard} of {}",
                full.len()
            );
            if matches!(genre, "thall" | "black metal") {
                let with =
                    |s: &&&(String, Vec<String>)| s.1.iter().any(|l| l.contains("(guitars "));
                assert!(
                    full.iter().filter(with).count() + 1 >= full.len(),
                    "{genre} {n}"
                );
            }
            if genre == "thall" {
                // The low end is one.
                for s in &all {
                    let of = |who: &str| {
                        let line = s.1.iter().find(|l| l.contains(who));
                        line.map(|l| l.replace(who, ""))
                    };
                    assert_eq!(of("(bass "), of("(sub "), "{n}");
                }
            }
        }
    }
    // As it is played, of every song that writes itself: a quarter of its big
    // scenes say its tune, at least half of it as it was first said. (All that
    // is wrong, in every genre: the first one hides no other.)
    let mut wrong = Vec::new();
    for genre in GENRES {
        let all = Heard::all(genre, 40);
        let (mut shares, mut told) = (Vec::new(), [0; 3]);
        for (n, h) in all.iter().enumerate() {
            let [as_first, says, of] = heard::says_its_tune(h);
            for (sum, x) in told.iter_mut().zip([as_first, says, of]) {
                *sum += x;
            }
            shares.push(says as f64 / of.max(1) as f64);
            let (walls, full) = heard::walls(h);
            if matches!(genre, "thall" | "black metal") && walls + 1 < full {
                wrong.push(format!("{genre} {n}: guitars in {walls} of {full}"));
            }
            if genre == "thall" {
                let one = heard::as_one(h, "bass", "sub");
                if one < 0.95 {
                    wrong.push(format!("{genre} {n}: the low end is one in {one:.2}"));
                }
            }
            if h.rewrites() && (says < 1 || 4 * says < of) {
                wrong.push(format!("{genre} {n}: the tune in {says} of {of}"));
            }
        }
        shares.sort_by(f64::total_cmp);
        let [as_first, says, of] = told;
        println!(
            "{genre}: the tune in {:.2} {:.2} of the big scenes; {as_first} of {of} as first said, {says} from any step",
            shares[0], shares[20]
        );
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn who_comes_in_late_is_on_the_others_chord() {
    let text = |x: &str| {
        format!(
            "(phrase way (chords (1 1) (4 1) (6 1) (5 1) (3 1) (7 1) (1 1) (6 1)))
(song t (bpm 120) (key d minor) (players (lead cello)) (section 8 full {x}))"
        )
    };
    let of = |x: &str| notes(&song("t", &text(x), books).unwrap());
    let all = of("(lead (loop (roots way)))");
    let late = of("(enters 5 (lead (loop (roots way))))");
    assert_eq!(late, all[4..]);
}

#[test]
fn a_rise_rises() {
    let text = "(song t (bpm 120) (key d minor) (players (lead cello)) (section 4 rise (lead (loop (tune 1)))))";
    let n = notes(&song("t", text, books).unwrap());
    assert!(n.windows(2).all(|w| w[1].2 > w[0].2));
    assert!(n[0].2 < 0.5 * n[n.len() - 1].2);
}

#[test]
fn a_bar_can_lose_its_end_and_a_song_its_haste() {
    let text = |how: &str| {
        format!(
            "(song t (bpm 120) (key d minor) {how} (players (lead cello) (drums tight-kit))
(section 8 full (lead (loop (tune 1 2 3 4))) (drums (loop (grid (kick \"X-------x-------\"))))))"
        )
    };
    let of = |how: &str| song("t", &text(how), books).unwrap();
    let (four, three) = (of(""), of("(meter 3/4)"));
    assert_eq!(three.music.len.0, Q::bars(6));
    assert_eq!(notes(&four).len(), 32);
    // Three of every four beats are left, as they were, and touch.
    let left: Vec<f32> = notes(&three).iter().map(|n| n.1).collect();
    let was: Vec<f32> = notes(&four).iter().map(|n| n.1).collect();
    let kept: Vec<f32> = (was.iter().enumerate())
        .filter(|(i, _)| i % 4 != 3)
        .map(|x| *x.1)
        .collect();
    assert_eq!(left, kept);
    assert_eq!(notes(&of("(meter 7/8)")).len(), 32);
    let slow = of("(slows 1)");
    assert_eq!(slow.music.len.0, Q::bars(9));
    let at: Vec<f64> = notes(&slow).iter().map(|n| n.0.to_f64()).collect();
    let gaps: Vec<f64> = at.windows(2).map(|w| w[1] - w[0]).collect();
    assert!(gaps[..23].iter().all(|g| (g - 0.25).abs() < 1e-9));
    assert!(gaps[24..].windows(2).all(|w| w[1] > w[0]), "{gaps:?}");
    assert!(song("t", &text("(meter 5/4)"), books).is_err());
}

#[test]
fn some_songs_are_not_in_four() {
    for (genre, least, most) in [
        ("dungeon synth", 6, 24),
        ("black metal", 4, 20),
        ("thall", 4, 20),
        ("breakcore", 2, 14),
        ("trap", 0, 0),
    ] {
        let odd = (0..40).filter(|n| {
            let page = piece(genre, *n).unwrap().page;
            page.contains("(meter ") && !page.contains("(meter 1)")
        });
        let odd = odd.count();
        assert!((least..=most).contains(&odd), "{genre}: {odd}");
    }
}

#[test]
fn whatever_is_done_to_a_tune_it_is_on_its_chord() {
    use super::ground::Ground;
    let way = "(chords (1 1) (4 1) (6 1) (5 1) (3 1) (7 1) (1 1) (6 1))";
    let hook = "(tune (5 2) (4 1) (3 1) (6 1.5) (5 0.5) (4 2) (8 3) (7 1) (5 4) (3 1) 4 5 6 (7 3) (6 1) (1 4) (3 4))";
    for how in [
        "hook",
        "(mirror hook)",
        "(backwards hook)",
        "(half-time hook)",
        "(canon 1 7 hook)",
        "(canon 3/2 -5 hook)",
        "(dream 21 1)",
        "(answered hook)",
        "(after 3/2 hook)",
        "(transpose 1 hook)",
    ] {
        let text = format!(
            "(phrase way {way})\n(phrase hook {hook})
(song t (bpm 120) (key d minor) (players (lead cello (hands block))) (section 8 full (over way) (lead (loop {how}))))"
        );
        let s = song("t", &text, books).unwrap();
        // (The chords by themselves, to look the notes up in.)
        let alone = text.replace(&format!("(lead (loop {how}))"), "(lead way)");
        let chords = song("t", &alone, books).unwrap().music;
        let ground =
            Ground::of(&chords, Q::ZERO, 2, crate::pattern::tower::Scale::Aeolian).unwrap();
        let mut leant = 0;
        for e in &s.music.events {
            let What::Note { pitch, .. } = e.what else {
                continue;
            };
            let class = (pitch as i32).rem_euclid(12);
            let chord = ground.at(e.at).unwrap();
            if Ground::leans(e.at, e) {
                leant += 1;
                assert!(chord.tones & 1 << class != 0, "{how}: {e:?}");
            } else {
                assert!((ground.key | chord.tones) & 1 << class != 0, "{how}: {e:?}");
            }
        }
        assert!(leant >= 5, "{how}");
    }
    // What stands on its own feet is let be; and without a ground nothing moves.
    let of = |line: &str, over: &str| {
        let text = format!(
            "(phrase way {way})\n(song t (bpm 120) (key d minor) (players (lead cello (hands block))) (section 8 full {over} (lead {line})))"
        );
        notes(&song("t", &text, books).unwrap())
    };
    assert_eq!(
        of("(free (loop (tune (2 4))))", "(over way)"),
        of("(loop (tune (2 4)))", "")
    );
    assert_ne!(
        of("(loop (tune (2 4)))", "(over way)"),
        of("(loop (tune (2 4)))", "")
    );
    // A note can be the chord's own.
    let roots: Vec<f32> = of("(loop (tune (^1 4)))", "(over way)")
        .iter()
        .map(|n| n.1)
        .collect();
    let written: Vec<f32> = of("(loop (roots way))", "").iter().map(|n| n.1).collect();
    // (And stays so where the section is turned: its chords are already.)
    let turned = "(with (shift 2) (flip 1) way)";
    let low = of(
        "(with (shift 2) (flip 1) (loop (tune (^1 4))))",
        &format!("(over {turned})"),
    );
    let sounding = of(&format!("(loop {turned})"), "");
    assert_eq!(low.len(), 8);
    for (at, p, _) in low {
        let bass = (sounding.iter().filter(|n| n.0 == at))
            .map(|n| n.1)
            .fold(f32::MAX, f32::min);
        assert_eq!(
            (p as i32).rem_euclid(12),
            (bass as i32).rem_euclid(12),
            "bar {at:?}"
        );
    }
    let class = |v: &[f32]| {
        v.iter()
            .map(|p| (*p as i32).rem_euclid(12))
            .collect::<Vec<_>>()
    };
    assert_eq!(class(&roots), class(&written));
}

#[test]
fn a_plain_thall_tune_is_let_be_and_the_rest_is_settled() {
    let (mut plain, mut moved) = (0, 0);
    // (One that is always here: what is free of its chords, and what is not.)
    let mut pages = vec![
        "(phrase way (chords (1 1) (4 1) (6 1) (5 1)))
(phrase line (tune (2 1) (4 1) (7 1) (3 1)))
(song t (bpm 120) (key d minor) (meter 1) (players (lead cello) (upper violin))
(section 64 full 0.9 (over way) (lead (loop (free line))) (upper (loop line))))"
            .to_owned(),
    ];
    let asked = ready("thall", 16);
    pages.extend(asked.iter().map(|n| super::page("thall", *n).unwrap()));
    let mut first = (0, 0);
    for (n, page) in pages.into_iter().enumerate() {
        if n == 1 {
            first = (plain, moved);
        }
        // (Where bars are cut short, sections are not where they are written.)
        if !page.contains("(meter 1)") {
            continue;
        }
        let trees = read("page", &page).unwrap();
        let tree = trees.iter().find(|t| t.head() == Some("song")).unwrap();
        let mut bare = page.clone();
        let mut free = Vec::new();
        let mut from = 0i64;
        for s in tree
            .list()
            .unwrap()
            .iter()
            .filter(|t| t.head() == Some("section"))
        {
            let l = s.list().unwrap();
            let len: i64 = l[1].to_string().parse().unwrap();
            for x in &l[4..] {
                let text = x.to_string();
                if x.head() == Some("over") {
                    bare = bare.replace(&text, "");
                } else if x.head() == Some("lead") && text.contains("(free") {
                    free.push((from, from + len));
                }
            }
            from += len;
        }
        assert!(!bare.contains("(over"), "{n}");
        let of = |t: &str| {
            let mut all = song("page", t, books::shelf).unwrap().music.events;
            all.retain(|e| !matches!(e.what, What::Stands(_)));
            all
        };
        let (a, b) = (of(&bare), of(&page));
        assert_eq!(a.len(), b.len(), "{n}");
        for (x, y) in a.iter().zip(&b) {
            let here = free.iter().any(|s| (s.0..s.1).contains(&x.at.floor()));
            if x.part.as_deref() == Some("lead") && here {
                assert_eq!(x.what, y.what, "{n} at {:?}", x.at);
                plain += 1;
            } else {
                moved += usize::from(x.what != y.what);
            }
        }
    }
    // (The page that is always here, by itself; then the old songs, while there
    // are any.)
    if asked.is_empty() {
        first = (plain, moved);
    }
    println!("{first:?} on the page; {plain} let be and {moved} settled in all");
    assert!(first.0 > 50 && first.1 > 50, "{first:?}");
    let least = mark(50, 16, asked.len());
    let (plain, moved) = (plain - first.0, moved - first.1);
    assert!(plain >= least && moved >= least, "{plain} {moved}");
}

#[test]
fn a_song_is_read_without_playing_it_and_planted_faults_are_found() {
    use super::facts::{facts, judge};
    let page = |over: &str, second: &str, meter: &str| {
        format!(
            "(phrase way (chords (1 1) (4 1) (6 1) (5 1)))
(phrase hook (tune (5 2) (3 2) (4 2) (6 2) (8 2) (6 2) (5 2) (7 2)))
(song t (bpm 120) (key d minor) {meter} (players (lead cello) (bass bassgtr))
  (section 4 full (over way) (lead (loop hook)) (bass (loop (roots (low way)))))
  (section 4 full {over} (lead {second}) (enters 3 (bass (loop (roots (low way)))))))"
        )
    };
    let of = |t: &str| facts("t", t, books).unwrap();
    let held = |t: &str| -> Vec<bool> {
        (judge(super::CLAIMS, of(t)).unwrap().iter())
            .map(|c| c.holds)
            .collect()
    };
    for meter in ["", "(meter 7/8)", "(meter 3/4)"] {
        let good = page("(over way)", "(loop (mirror hook))", meter);
        let f = of(&good);
        assert_eq!(f.sections.len(), 2);
        let (a, b) = (&f.sections[0], &f.sections[1]);
        assert_eq!((a.from, a.to, b.from, b.to), (0, 4, 4, 8));
        assert_eq!(b.chords.len(), 4, "{meter}");
        let (first, then) = (&a.lines[0], &b.lines[0]);
        assert!(first.plain() && first.heard.is_none() && first.notes > 0);
        assert_eq!(then.how, ["mirror"]);
        assert_eq!((then.heard, then.same), (Some(0), None));
        assert_eq!(b.lines[1].who, "bass");
        assert_eq!(b.lines[1].same, Some(0));
        assert!(held(&good).iter().all(|h| *h), "{meter} {f}");
    }
    // The chords are not the ones it says it stands on: it is seen, and
    // where it was written.
    let astray = page("(over (chords (2 4)))", "(loop (free hook))", "");
    let l = of(&astray).sections[1].lines[0].clone();
    assert!(l.free && l.leans == 0 && l.off.is_empty());
    // Nothing is ever done to the tune.
    let dull = page("(over way)", "(loop hook)", "");
    assert_eq!(
        held(&dull).iter().filter(|h| !**h).count(),
        2,
        "{:?}",
        held(&dull)
    );
    // The words of a judge are no song's.
    assert!(song("t", "(song t (often full 1))", books).is_err());
}

#[test]
fn what_is_known_and_what_does_nothing_is_told_from_what_is_not() {
    use super::weigh::{known, worth};
    let page = |g: &str, n: u64| super::page(g, n).unwrap();
    let trap: Vec<String> = (1..=6).map(|n| page("trap", n)).collect();
    // The same again, another of its kind, and another kind.
    let again = known(&trap[2], &trap);
    let kin = known(&page("trap", 30), &trap);
    let other = known(&page("black metal", 30), &trap);
    assert!(
        again > 0.95 && again > kin && kin > other,
        "{again} {kin} {other}"
    );
    assert!(known(&trap[0], &[]).abs() < 1e-9);
    let text = "(phrase hook (tune (1 4) (3 4)))
(song t (bpm 120) (key d minor) (players (lead cello))
  (section 2 full (lead (loop (half-time hook))))
  (section 2 full (lead (loop (transpose 0 hook))))
  (section 2 full (lead (loop (far hook)))))";
    let all = worth(text, books).unwrap();
    let of = |head: &str| {
        let w = all.iter().find(|w| w.head == head).unwrap();
        (w.notes > 0.0, w.touch > 0.0)
    };
    assert_eq!(of("half-time"), (true, true));
    assert_eq!(of("transpose"), (false, false));
    assert_eq!(of("far"), (false, true));
}

#[test]
fn whatever_is_done_to_a_tune_is_heard_in_four_bars() {
    use super::weigh::worth;
    for how in [
        "(answered hook)",
        "(bend -12 hook)",
        "(mirror hook)",
        "(backwards hook)",
        "(half-time hook)",
        "(far hook)",
        "(tide hook)",
        "(canon 1 7 hook)",
        "(pulse \"X--X--X-X--X-X--\" hook)",
    ] {
        let text = format!(
            "(phrase hook (tune (5 2) (4 1) (3 1) (6 1.5) (5 0.5) (4 2) (8 3) (7 1) (5 4) (3 1) 4 5 6 (7 3) (6 1) (1 4) (3 4)))
(song t (bpm 120) (key d minor) (players (lead cello)) (section 4 full (lead (loop {how}))))"
        );
        let all = worth(&text, books).unwrap();
        assert!(all[0].touch > 0.0, "{how}: {all:?}");
    }
}

#[test]
fn songs_written_by_hand_are_judged_as_any_other() {
    for (name, text) in [
        (
            "glass-apartment",
            include_str!("../../songs/hand/glass-apartment.vau"),
        ),
        (
            "paper-lungs",
            include_str!("../../songs/hand/paper-lungs.vau"),
        ),
        (
            "debt-collector",
            include_str!("../../songs/hand/debt-collector.vau"),
        ),
        (
            "event-horizon",
            include_str!("../../songs/hand/event-horizon.vau"),
        ),
        (
            "nine-winters",
            include_str!("../../songs/hand/nine-winters.vau"),
        ),
        (
            "the-toll-road",
            include_str!("../../songs/hand/the-toll-road.vau"),
        ),
    ] {
        let facts = super::facts::facts(name, text, books).unwrap();
        for c in super::facts::judge(super::CLAIMS, facts).unwrap() {
            assert!(c.holds, "{name}: {}", c.said);
        }
    }
}

#[test]
fn a_rise_lands_and_nobody_leaves_the_room_empty() {
    for genre in GENRES {
        for n in 0..60 {
            for (role, lines) in sections(genre, n) {
                let sound: Vec<_> = (lines.iter())
                    .filter(|l| {
                        !l.starts_with("(over")
                            && !l.starts_with("(out")
                            && !edits(l)
                            && !l.starts_with("(breath")
                    })
                    .collect();
                if sound.len() <= 2 {
                    let rests = sound.iter().all(|l| l.contains("(rest "));
                    assert!(sound.is_empty() || !rests, "{genre} {n} {role}: {sound:?}");
                }
                for l in lines.iter().filter(|l| l.contains("(rise ")) {
                    let whole = (1..=8).any(|k| l.contains(&format!("(last {k} (rise {k}))")));
                    assert!(whole, "{genre} {n}: {l}");
                }
            }
        }
    }
}

#[test]
fn what_gave_them_all_away_no_longer_does() {
    use std::collections::BTreeSet;
    let mut falls = 0;
    for genre in GENRES {
        let (mut bands, mut b_wins, mut asked) = (BTreeSet::new(), 0, 0);
        for n in 0..40 {
            let page = super::page(genre, n).unwrap();
            // (The top held three beats, leant on, and a step down.)
            let words: Vec<&str> = page.split_whitespace().collect();
            falls += usize::from(words.windows(4).any(|w| {
                let of = |s: &str| s.trim_matches(['(', ')']).parse::<i64>().ok();
                let high = w[0].starts_with('(') && w[1] == "3" && w[2] == "hard)";
                high && of(w[0]).zip(of(w[3])).is_some_and(|(a, b)| b == a - 1)
            }));
            let facts = super::facts::facts("page", &page, books).unwrap();
            let who: BTreeSet<String> = (facts.sections.iter().flat_map(|s| &s.lines))
                .map(|l| l.who.clone())
                .collect();
            bands.insert(who);
            let last = page.rsplit("(over ").next().unwrap_or_default();
            if edits(&page) {
                b_wins += usize::from(heard::ends_away(&Heard::of(genre, n)));
            } else {
                asked += 1;
                b_wins += usize::from(last.lines().next().is_some_and(|l| l.contains("other-way")));
            }
            let mut seen: BTreeSet<String> = BTreeSet::new();
            for s in &facts.sections {
                if matches!(s.role.as_str(), "quiet" | "still") {
                    assert!(
                        s.lines.len() <= 6,
                        "{genre} {n}: {} in a quiet place",
                        s.lines.len()
                    );
                }
                for l in s
                    .lines
                    .iter()
                    .filter(|l| matches!(l.who.as_str(), "lead" | "bow"))
                {
                    let new = l.phrase.clone().is_some_and(|p| seen.insert(p));
                    assert!(
                        !(new && s.role == "rise" && s.lines.len() > 3),
                        "{genre} {n} bar {}",
                        s.from
                    );
                }
            }
        }
        println!("{genre}: {} bands, B wins {b_wins}", bands.len());
        assert!(bands.len() >= 3, "{genre}: {} bands", bands.len());
        // (A fugue and a concerto end at home, and so may a song that writes
        // itself.)
        let least = if genre == "baroque" {
            0
        } else {
            mark(3, 40, asked)
        };
        assert!((least..=20).contains(&b_wins), "{genre}: {b_wins}");
    }
    assert!(falls < 60, "{falls} of 240 tunes fall from the same top");
}

/// A song of one section with a cello and a bass in it.
fn small(key: &str, lines: &str) -> String {
    format!("(song t (bpm 120) (key {key}) (players (lead cello) (bass bassgtr)) {lines})")
}

fn pitches_of(text: &str) -> Vec<f32> {
    notes(&song("t", text, books).unwrap())
        .iter()
        .map(|n| n.1)
        .collect()
}

#[test]
fn a_note_of_the_chord_is_that_of_the_chord_it_sounds_over() {
    let two = |line: &str| {
        let over = "(over (chords (1 1) (4 1)))";
        let p = pitches_of(&small(
            "c major",
            &format!("(section 2 full {over} (lead {line}))"),
        ));
        p.iter()
            .map(|p| (*p as i32).rem_euclid(12))
            .collect::<Vec<_>>()
    };
    assert_eq!(two("(half-time (tune (^1 2) (^1 2)))"), [0, 5]);
    assert_eq!(two("(take 2 (tune (^1 4)))"), [0, 5]);
    let third = "(section 1 full (over (chords (1 1 minor))) (lead (tune (^3 1/2))))";
    assert_eq!(pitches_of(&small("c major", third)), [63.0]);
    assert!(
        song(
            "t",
            &small("c major", "(section 1 full (lead (tune ^2)))"),
            books
        )
        .is_err()
    );
}

#[test]
fn free_is_what_is_in_it_and_nothing_else() {
    let of = |line: &str| {
        let over = "(over (chords (1 1)))";
        pitches_of(&small(
            "c major",
            &format!("(section 1 full {over} {line})"),
        ))
    };
    let both = of("(lead (free (tune (2 2))) (tune (2 2)))");
    assert!(both[0] == 62.0 && both[1] != 62.0, "{both:?}");
    assert_eq!(of("(lead (far (free (hold 2))))"), [62.0]);
    assert_eq!(of("(lead (bass (free (hold 2))))"), [62.0]);
    // As high as there are notes, and no higher.
    let top = small(
        "ab major",
        "(section 1 full (over (chords (1 1))) (lead (hold g9)))",
    );
    assert!(pitches_of(&top)[0] <= 127.0);
}

#[test]
fn a_line_is_told_by_what_is_heard_of_it() {
    use super::facts::{facts, judge};
    let of = |line: &str| {
        let over = "(over (chords (1 1)))";
        facts(
            "t",
            &small("c major", &format!("(section 1 full {over} {line})")),
            books,
        )
        .unwrap()
    };
    let two = of("(lead (free (hold 2))) (lead (hold 1))");
    let lines = &two.sections[0].lines;
    assert_eq!(lines.iter().map(|l| l.notes).collect::<Vec<_>>(), [1, 1]);
    assert!(judge(super::CLAIMS, two).unwrap()[0].holds);
    let plays = |line: &str| of(line).sections[0].lines.len();
    assert_eq!(plays("(lead (rest 4))"), 0);
    assert_eq!(plays("(enters 2 (lead (hold 1)))"), 0);
    assert_eq!(plays("(par (lead (hold 1)) (bass (hold 1)))"), 2);
    // Chords that are nothing of the kind, and a note on none of them.
    let text = small(
        "c major",
        "(section 1 full (lead (hold 2)) (over (chords (1 1))))",
    );
    let settled = facts("t", &text, books).unwrap();
    assert!(settled.sections[0].lines[0].off.is_empty());
}

#[test]
fn a_page_gone_wrong_is_refused_and_not_worked_through() {
    let bad = |lines: &str| song("t", &small("c major", lines), books).is_err();
    assert!(bad(
        "(tether 1 1) (after -1000000000 (bass (tune 1))) (rest 4000000000)"
    ));
    assert!(bad(
        "(section 1 full (over (take 1 (tune (1 1/10000)))) (lead (hold 1)))"
    ));
    assert!(bad(
        "(meter 600000000000000001/600000000000000003) (section 1 full (lead (hold 1)))"
    ));
}

#[test]
fn few_players_neither_fall_silent_nor_repeat_themselves() {
    let way = |w: &[&str]| unfold::Voice {
        from: 0.0,
        name: "lead".into(),
        ways: w.iter().map(ToString::to_string).collect(),
    };
    for seed in 0..60 {
        let turn = seed as f64 / 60.0;
        let voices = [way(&["(hold 1)", "(hold 3)", "(seq (hold 2) (rest 1))"])];
        let s = unfold::unfold(48, (4, 4), &voices, turn, seed, &[], &[]).unwrap();
        assert!(
            s.iter()
                .all(|x| x.contains("(lead ") && !x.contains("(rest")),
            "{s:?}"
        );
        let said: Vec<bool> = s.iter().map(|x| x.contains("(hold 1)")).collect();
        assert!(
            !said.windows(3).any(|w| w[0] == w[1] && w[1] == w[2]),
            "{s:?}"
        );
    }
}

/// The lines of a song nobody is heard in, though they name somebody.
fn named_and_silent(page: &str) -> Vec<String> {
    let mut silent = Vec::new();
    let song = told("page", page, books, true).unwrap().0;
    let trees = read("page", page).unwrap();
    let facts = super::facts::facts("page", page, books).unwrap();
    for (s, scene) in facts.sections.iter().zip(scenes_of(&song, page)) {
        let lines = scene.lines.iter().map(|l| (l, l.to_string()));
        // (Who is sent out before a rise may have had only that.)
        let sent = (lines.clone()).any(|(_, l)| l.starts_with("(out") || l.starts_with("(breath"));
        for (line, l) in lines {
            let mut missed = Vec::new();
            if line.word().is_some() {
                // (A phrase of everyone's: each who is in it.)
                let who = voices(&song, &trees, line, scene.from);
                let heard = |w: &String| s.lines.iter().any(|h| h.who == *w);
                missed.extend(who.iter().filter(|w| !heard(w)).cloned());
                if who.is_empty() {
                    missed.push("nobody in it".into());
                }
            } else {
                let heard = s.lines.iter().any(|h| l.contains(&h.said));
                let nobody = ["(over", "(out", "(breath", "(at"]
                    .iter()
                    .any(|h| l.starts_with(h))
                    || edits(&l);
                if !heard && !nobody && !(sent && l.contains("(rest ")) {
                    missed.push(l.clone());
                }
            }
            let (from, bars) = (s.from + 1, s.to - s.from);
            for who in missed {
                silent.push(format!(
                    "bar {from} {} {bars} bars: {who} in {l}",
                    scene.role
                ));
            }
        }
    }
    silent
}

#[test]
fn a_voice_named_by_a_phrase_and_silent_is_caught() {
    let page = |alto: &str| {
        format!(
            "(use \"rewriting\")
(phrase tune-of (tune (1 1) (2 1) (3 1) (4 1)))
(phrase weave (par (lead tune-of) (alto {alto})))
(song t (bpm 120) (key d minor) (players (lead cello) (alto viola))
(section 1 full 0.8 weave)
(section 1 full 0.8 (rewrite tune-of turned-round) weave))"
        )
    };
    let sound = page("(tune (3 2) (5 2))");
    assert!(named_and_silent(&sound).is_empty());
    assert_eq!(shape(&sound)[0].1, ["alto", "lead"]);
    // Who only lands in a scene is not in it; who lands and plays on is, in one
    // line or in two; and a scene that all play in is as full as it was.
    let land = "(lands-on theme way reach minor)";
    let with_solo = |solo: &str| {
        format!(
            "(use \"rewriting\") (use \"baroque-concerto\")
(phrase theme (tune (1 1) (2 1) (3 1) (4 1))) (phrase way (chords (1 1)))
(phrase reach (from-to 40 80))
(song t (bpm 120) (key d minor) (players (solo cello) (alto viola))
(section 1 full 0.8 (alto theme) {solo}))"
        )
    };
    for (solo, who) in [
        (format!("(solo {land})"), &["alto"][..]),
        (format!("(solo (seq {land} theme))"), &["alto", "solo"]),
        (format!("(solo {land}) (solo theme)"), &["alto", "solo"]),
        ("(solo theme)".to_owned(), &["alto", "solo"]),
    ] {
        assert_eq!(shape(&with_solo(&solo))[0].1, who, "{solo}");
    }
    // (The same words twice, and not the same music.)
    assert_eq!(Heard::read(sound.clone()).goes_on(), 0);
    let same = sound.replace("(rewrite tune-of turned-round) ", "");
    assert_eq!(Heard::read(same).goes_on(), 1);
    let mute = named_and_silent(&page("(rest 4)"));
    assert_eq!(mute.len(), 2, "{mute:?}");
    assert!(mute.iter().all(|m| m.contains("alto in weave")), "{mute:?}");
}

#[test]
fn whoever_a_section_names_is_heard_in_it() {
    let mut silent = Vec::new();
    for genre in GENRES {
        for n in 0..60 {
            let page = super::page(genre, n).unwrap();
            let found = named_and_silent(&page);
            silent.extend(found.into_iter().map(|s| format!("{genre} {n} {s}")));
        }
    }
    for s in silent.iter().take(25) {
        println!("SILENT {s}");
    }
    assert!(silent.is_empty(), "{}", silent.len());
}

/// A length as it is written: 3/4 as well as 0.75.
fn beats_in(n: &read::Node) -> f64 {
    match &n.form {
        read::Form::Num(q, _) => q.to_f64(),
        _ => panic!("no length: {n}"),
    }
}

/// The tunes written out in a phrase's source.
fn tunes_in(n: &read::Node) -> Vec<read::Node> {
    if n.head() == Some("tune") {
        return vec![n.clone()];
    }
    n.list()
        .unwrap_or_default()
        .iter()
        .flat_map(tunes_in)
        .collect()
}

/// The notes of a tune (not its rests) that begin after what is left of their
/// bar, where only the first `keep` beats of each are.
fn past_the_bar(tune: &read::Node, keep: f64) -> Vec<read::Node> {
    let mut at = 0.0f64;
    let mut late = Vec::new();
    for x in &tune.list().unwrap()[1..] {
        let rest = x.word() == Some("-") || x.head() == Some("-");
        if !rest && at % 4.0 >= keep - 1e-9 {
            late.push(x.clone());
        }
        let long = x.list().and_then(|l| l.get(1));
        at += long.map_or(1.0, beats_in);
    }
    late
}

/// A note that is lost in a song that writes itself: past the end of its short
/// bar and never lit, in a tune that is. (One that is only written for an edit
/// to make something of is not heard at all, and loses nothing.)
fn lost_past_the_bar(genre: &str, n: u64, keep: f64) -> Option<String> {
    let p = piece(genre, n).unwrap();
    let mut texts = vec![(None, p.page.clone())];
    let versions = p.versions.iter().enumerate();
    texts.extend(versions.map(|(k, v)| (Some(k as u32), v.text.clone())));
    for (version, text) in texts {
        let lit = |x: &read::Node| {
            let here =
                |l: &&super::Lit| (l.version, l.line, l.col) == (version, x.at.line, x.at.col);
            p.lit.iter().any(|l| here(&l))
        };
        for tune in read("t", &text).unwrap().iter().flat_map(tunes_in) {
            let notes = &tune.list().unwrap()[1..];
            let late = past_the_bar(&tune, keep);
            if notes.iter().any(lit)
                && let Some(x) = late.iter().find(|x| !lit(x))
            {
                return Some(format!("{x} is never heard in {tune}"));
            }
        }
    }
    None
}

#[test]
fn a_note_past_a_short_bars_end_is_told() {
    let tune = |t: &str| read("t", t).unwrap().remove(0);
    let late = |t: &str| past_the_bar(&tune(t), 3.0).len();
    assert_eq!(late("(tune (1 1) (2 1) (3 1) (- 1) (5 3) (- 1))"), 0);
    assert_eq!(late("(tune (1 1) (2 1) (3 1) (4 1))"), 1);
    assert_eq!(late("(tune (1 3/2) (2 3/2) (3 1/2) (4 1/2))"), 2);
    let two = tune("(phrase a (seq (tune 1 2) (loop (tune 3))))");
    assert_eq!(tunes_in(&two).len(), 2);
}

#[test]
fn nothing_is_written_where_there_is_no_time_for_it() {
    let mut odd = 0;
    for genre in GENRES {
        for n in 0..60 {
            let page = super::page(genre, n).unwrap();
            let keep = match page
                .split("(meter ")
                .nth(1)
                .and_then(|m| m.split(')').next())
            {
                Some("3/4") => 3.0,
                Some("7/8") => 3.5,
                _ => continue,
            };
            odd += 1;
            if edits(&page) {
                assert_eq!(lost_past_the_bar(genre, n, keep), None, "{genre} {n}");
                continue;
            }
            for t in read("page", &page).unwrap() {
                if t.head() != Some("phrase") {
                    continue;
                }
                let tune = &t.list().unwrap()[2];
                if tune.head() != Some("tune") {
                    continue;
                }
                let mut at = 0.0f64;
                for x in &tune.list().unwrap()[1..] {
                    assert!(at % 4.0 < keep - 1e-9, "{genre} {n}: {tune}");
                    let long = x.list().and_then(|l| l.get(1));
                    at += long.map_or(1.0, beats_in);
                }
                assert!((at % 4.0).abs() < 1e-9, "{genre} {n}: {at}");
            }
        }
    }
    assert!(odd > 20, "{odd}");
}

#[test]
fn music_breathes_where_it_is_told_to() {
    let of = |line: &str| {
        let text = small("c major", &format!("(section 8 full (lead {line}))"));
        song("t", &text, books).map(|s| notes(&s))
    };
    let tune = "(tune (c4 4) (d4 4) (e4 4) (f4 4))";
    // Half as fast from the second bar, and as written again from the third.
    let slow = of(&format!("(pace ((1 1/2) (2 1)) {tune})")).unwrap();
    let at: Vec<f64> = slow.iter().map(|n| n.0.to_f64()).collect();
    assert_eq!(at, [0.0, 1.0, 3.0, 4.0]);
    // Evenly from one to the next, then a sudden change that stays.
    let plain = of(tune).unwrap();
    let loud = of(&format!("(dynamics ((0 -12) (2 0) (2 -6)) {tune})")).unwrap();
    let db: Vec<f64> = (loud.iter().zip(&plain))
        .map(|(a, b)| 20.0 * f64::from(a.2 / b.2).log10())
        .collect();
    for (got, want) in db.iter().zip([-12.0, -6.0, -6.0, -6.0]) {
        assert!((got - want).abs() < 0.01, "{db:?}");
    }
    assert!(
        loud.iter()
            .zip(&plain)
            .all(|(a, b)| a.0 == b.0 && a.1 == b.1)
    );
    for bad in [
        "(pace ((0 0)) hold)",
        "(pace ((2 1) (1 1)) (hold 1))",
        "(dynamics () (hold 1))",
    ] {
        assert!(of(bad).is_err(), "{bad}");
    }
}

#[test]
fn a_bow_and_a_breath_play_softly_when_asked() {
    use super::play::{Song, swells};
    let of = |who: &str, line: &str| -> Option<Vec<f32>> {
        let text = format!(
            "(song t (bpm 120) (key c major) (players (a {who})) (section 4 full (a {line})))"
        );
        let s: Song = song("t", &text, books).unwrap();
        let ride = swells(s.players[0].instrument, &s.music.events).unwrap()?;
        let at = |b| ride.points().iter().find(|p| p.0 == Q::bars(b)).unwrap().1;
        Some((0..4).map(at).collect())
    };
    let line = "(dynamics ((0 0) (1 0) (1 -6) (2 -6) (2 -12)) (tune (c4 4) (c4 4) (c4 4) (c4 4)))";
    let violin = of("violin", line).unwrap();
    let flute = of("flute", line).unwrap();
    // As much softer as was asked, less what its own touch gives.
    let steps = |v: &[f32]| (v[1] - v[0], v[2] - v[0], v[3] - v[2]);
    let (a, b, c) = steps(&violin);
    assert!(
        (a + 4.8).abs() < 0.1 && (b + 9.6).abs() < 0.1 && c.abs() < 0.1,
        "{violin:?}"
    );
    let (a, b, _) = steps(&flute);
    assert!((a + 2.7).abs() < 0.1 && (b + 5.4).abs() < 0.1, "{flute:?}");
    // What answers by itself is let be, and an organ has no softer.
    for who in ["grand", "pipes", "harpsichord", "long-808", "thall"] {
        assert!(of(who, line).is_none(), "{who}");
    }
}
