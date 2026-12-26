//! What a thall that writes itself has to keep. Each law is asked of forty
//! songs and names every one that breaks it.

use crate::pattern::score::{Part, Voiced};
use crate::vau::music::{Pull, What};
use crate::vau::read::{Form, Node, read};
use crate::vau::{Piece, Sound, Version, piece_of, shelf, song, styled};
use std::collections::BTreeSet;
use synth::instruments::node;

const SONGS: std::ops::Range<u64> = 94_000..94_040;

type Wrong = Option<String>;

fn hold(style: &str, law: impl Fn(&Piece) -> Wrong) {
    let wrong: Vec<String> = SONGS
        .filter_map(|n| match styled("thall", style, n) {
            Ok(p) => law(&p).map(|w| format!("{style} {n}: {w}")),
            Err(e) => Some(e),
        })
        .collect();
    assert!(
        wrong.is_empty(),
        "{} of 40:\n{}",
        wrong.len(),
        wrong.join("\n")
    );
}

/// The bars of a riff: where each is on the neck, the sixteenths it is struck
/// on, and how many it is long.
type Bar = (i64, Vec<i64>, i64);

fn bars(riff: &Node) -> Vec<Bar> {
    let whole = |n: &Node| n.to_string().parse::<i64>().unwrap();
    let one = |bar: &Node| {
        let l = bar.list().unwrap();
        let (mut at, mut struck) = (0, Vec::new());
        for s in &l[2..] {
            let long = whole(s.list().unwrap().last().unwrap());
            match s.head() {
                Some("hole") => {}
                Some("run" | "run-at") => struck.extend(at..at + long),
                _ => struck.push(at),
            }
            at += long;
        }
        (whole(&l[1]), struck, at)
    };
    riff.list().unwrap().iter().skip(1).map(one).collect()
}

fn phrase(p: &Piece, name: &str) -> Node {
    let trees = read("page", &p.page).unwrap();
    let is = |t: &&Node| {
        t.head() == Some("phrase") && t.list().is_some_and(|l| l[1].word() == Some(name))
    };
    trees.iter().find(is).unwrap().list().unwrap()[2].clone()
}

/// What the riff was at first, and what it became.
fn lives(p: &Piece) -> (Vec<Bar>, Vec<(&Version, Vec<Bar>)>) {
    let became = (p.versions.iter())
        .filter(|v| v.phrase == "riff")
        .map(|v| (v, bars(&read("v", &v.text).unwrap()[0])))
        .collect();
    (bars(&phrase(p, "first-riff")), became)
}

struct Scene {
    from: f64,
    to: f64,
    role: String,
}

fn scenes(p: &Piece) -> Vec<Scene> {
    let s = song("page", &p.page, shelf).unwrap();
    (s.music.events.iter())
        .filter_map(|e| match &e.what {
            What::Section { role, .. } => Some(Scene {
                from: e.at.to_f64(),
                to: e.at.to_f64() + e.len.to_f64(),
                role: role.to_string(),
            }),
            _ => None,
        })
        .collect()
}

/// The sixteenths of a scene somebody strikes (hands are a little late).
fn struck(p: &Piece, s: &Scene, who: &str, what: fn(&Sound) -> bool) -> BTreeSet<i64> {
    (p.beats.iter())
        .filter(|b| b.who == who && what(&b.what) && b.at + 0.002 >= s.from && b.at < s.to)
        .map(|b| ((b.at - s.from) * 16.0 - 0.02).round() as i64)
        .collect()
}

fn a_note(s: &Sound) -> bool {
    matches!(s, Sound::Note(_))
}

/// Every bar of the riff is as long as the song's, struck somewhere, and it
/// begins on the one; until the first breakdown the first bar and the third
/// are as they were; and nothing it is told leaves it as it is.
fn a_riff_is_written_whole(p: &Piece) -> Wrong {
    let (first, became) = lives(p);
    let room = first[0].2;
    let mut was = phrase(p, "first-riff").to_string();
    let mut ruined = false;
    for (v, riff) in &became {
        let bad = riff.len() != 4 || riff.iter().any(|b| b.2 != room || b.1.is_empty());
        if bad || riff[0].1[0] != 0 {
            return Some(format!("{}: {riff:?}", v.said));
        }
        ruined |= ["gutted", "drawn-out", "slammed", "sung-with"]
            .iter()
            .any(|e| v.said.contains(e));
        if !ruined && [0, 2].iter().any(|k| riff[*k].1 != first[*k].1) {
            return Some(format!("bar {}: {} breaks all of it", v.from + 1.0, v.said));
        }
        let now = v.text.split_whitespace().collect::<Vec<_>>().join(" ");
        if now == was {
            return Some(format!("bar {}: {} changes nothing", v.from + 1.0, v.said));
        }
        was = now;
    }
    None
}

/// The breakdown leaves less than half of it, or, where it is only slower, two
/// strokes in three; it comes back as it was, and ends on one blow at home.
fn a_riff_comes_home(p: &Piece) -> Wrong {
    let (first, became) = lives(p);
    let count = |r: &[Bar]| r.iter().map(|b| b.1.len()).sum::<usize>();
    let least = became.iter().map(|b| count(&b.1)).min().unwrap_or(99);
    let slow = became.iter().any(|b| b.0.said.contains("drawn-out"));
    let left = if slow {
        3 * least > 2 * count(&first)
    } else {
        2 * least >= count(&first)
    };
    // (Where it is broken by the tune, it is the tune: see below.)
    if left && !p.page.contains("sung-with") {
        return Some(format!("{least} of {} strokes left", count(&first)));
    }
    // (As it was first heard, where on the neck too; and after that it is only
    // turned to where the song is at home, and ended.)
    let Some(k) = became
        .iter()
        .rposition(|b| b.0.said.contains("(back-to first-riff)"))
    else {
        return Some("it never comes back".into());
    };
    let mut after = became[k + 1..].iter();
    if became[k].1 != first
        || !after.all(|b| b.0.said.contains("ended") || b.0.said.contains("(upon way)"))
    {
        return Some(format!("bar {}: that is not home", became[k].0.from + 1.0));
    }
    let blow = &became.last().unwrap().1;
    let tune = p.versions.iter().rfind(|v| v.phrase == "theme").unwrap();
    let tune = read("v", &tune.text).unwrap()[0].to_string();
    if tune != phrase(p, "motif").to_string() {
        return Some("the tune ends as another".into());
    }
    (blow[3].1 != [0] || blow[3].0 != 1).then(|| format!("ends on {:?}", blow[3]))
}

/// Where the tune breaks the riff, every stroke of it is a note of the tune as
/// it is sung just then, and every note a stroke.
fn a_riff_is_sung(p: &Piece) -> Wrong {
    let Some(k) = (p.versions.iter()).position(|v| v.said.contains("sung-with")) else {
        return Some("it never is".into());
    };
    let v = &p.versions[k];
    let tune = (p.versions[..k].iter())
        .rfind(|o| o.phrase == "theme")
        .unwrap();
    let mut notes = Vec::new();
    for bar in &read("v", &tune.text).unwrap()[0].list().unwrap()[1..] {
        let (mut at, mut on) = (0.0, Vec::new());
        for n in &bar.list().unwrap()[1..] {
            let n = n.list().unwrap();
            if n[0].word() != Some("-") {
                on.push((at * 4.0) as i64);
            }
            at += match &n[1].form {
                Form::Num(q, _) => q.to_f64(),
                other => panic!("{other:?}"),
            };
        }
        notes.push(on);
    }
    let struck: Vec<_> = (bars(&read("v", &v.text).unwrap()[0]).into_iter())
        .map(|b| b.1)
        .collect();
    (struck != notes).then(|| format!("bar {}: {struck:?}, not {notes:?}", v.from + 1.0))
}

/// The strokes of the riff as it was at first, over the bars of a scene.
fn whole(p: &Piece, s: &Scene) -> BTreeSet<i64> {
    let (first, _) = lives(p);
    let long: i64 = first.iter().map(|b| b.2).sum();
    let mut one = Vec::new();
    let mut from = 0;
    for b in &first {
        one.extend(b.1.iter().map(|x| from + x));
        from += b.2;
    }
    let end = ((s.to - s.from) * 16.0).round() as i64;
    (0..=end / long)
        .flat_map(|k| one.iter().map(move |x| k * long + x))
        .filter(|x| *x < end)
        .collect()
}

/// The song without what joins its scenes: that is neither of them.
fn seamless(p: &Piece) -> Piece {
    let page = crate::vau::tests::seams::without(&p.page, None).0;
    piece_of(p.genre, p.number, page).unwrap()
}

/// Where two scenes meet the feet and the hand are one too: from where both are
/// there, in the last bar before a line or in the first after it, until one of
/// them goes, each strikes where the other does. Either may come first, or stay,
/// or strike a single blow.
fn one_string_joins_the_scenes(p: &Piece) -> Wrong {
    let keep = song("page", &p.page, shelf).unwrap().meter.to_f64();
    // (Where the guitars hang on their chords and the feet go on, they do.)
    let plain = seamless(p);
    let bar = (16.0 * keep).round() as i64;
    for s in scenes(p) {
        let end = ((s.to - s.from) * 16.0).round() as i64;
        // (A climb has its own drums, until its last bar is the coming scene's.)
        let first = (s.role != "rise").then_some(0);
        for from in first.into_iter().chain([end - bar]) {
            let of = |p: &Piece| {
                let here = |x: BTreeSet<i64>| -> BTreeSet<i64> {
                    x.into_iter()
                        .filter(|k| (from..from + bar).contains(k))
                        .collect()
                };
                let feet = struck(p, &s, "drums", |x| *x == Sound::Kick);
                let mut hand = struck(p, &s, "guitars", a_note);
                if p.page.contains("the-missing") {
                    hand.extend(struck(p, &s, "twin", a_note));
                }
                (here(hand), here(feet))
            };
            let (hand, feet) = of(p);
            if hand.is_empty() || feet.is_empty() || (hand.clone(), feet.clone()) == of(&plain) {
                continue;
            }
            let one = |a: &BTreeSet<i64>, b: &BTreeSet<i64>| a.len() == 1 && a.is_subset(b);
            if one(&hand, &feet) || one(&feet, &hand) {
                continue;
            }
            let both_from = hand.first().max(feet.first());
            let both_to = hand.last().min(feet.last());
            let alone: Vec<_> = (hand.symmetric_difference(&feet))
                .filter(|x| Some(*x) >= both_from && Some(*x) <= both_to)
                .collect();
            if !alone.is_empty() {
                return Some(format!(
                    "bar {}: at the line the feet {feet:?} and the hand {hand:?}",
                    s.from + from as f64 / 16.0 + 1.0
                ));
            }
        }
    }
    None
}

/// Wherever the feet play the riff they strike what the guitars do, no more
/// and no less, and the bass strikes nothing they do not.
fn one_string_moves_the_band(p: &Piece) -> Wrong {
    for s in scenes(p).iter().filter(|s| s.role != "rise") {
        let mut hand = struck(p, s, "guitars", a_note);
        // (Where the second guitar has the riff at another pace, or sings, the
        // feet are the first's.)
        if p.page.contains("the-missing") {
            hand.extend(struck(p, s, "twin", a_note));
        }
        let feet = struck(p, s, "drums", |x| *x == Sound::Kick);
        let low = struck(p, s, "bass", a_note);
        if feet.is_empty() || hand.is_empty() {
            if s.role == "full" {
                return Some(format!(
                    "bar {}: full, and somebody is missing",
                    s.from + 1.0
                ));
            }
            continue;
        }
        // (Where the guitars hang on their chords and the feet alone remember
        // the riff, they remember all of it.)
        if p.page.contains("(stomped first-riff)") && feet == whole(p, s) {
            continue;
        }
        if feet != hand || !low.is_subset(&hand) {
            let odd: Vec<_> = feet.symmetric_difference(&hand).take(6).collect();
            return Some(format!(
                "bar {}: feet and hand part at {odd:?}",
                s.from + 1.0
            ));
        }
    }
    None
}

/// When the feet strike as the drummer plays it, who is late or early and may
/// leave out what he has no time for. (`Piece::beats` is what is written.)
fn feet_played(p: &Piece) -> Vec<f64> {
    let mut all = Vec::new();
    for (name, part) in p.score.parts() {
        if name.split_whitespace().next() == Some("drums")
            && let Part::Voiced { voice, .. } = part
            && let Some(kit) = voice.any().downcast_ref::<Voiced<node::Kit>>()
        {
            let kicks = (kit.notes.iter()).filter(|n| n.v.hit.drum == node::Drum::Kick);
            all.extend(kicks.map(|n| n.at.to_f64()));
        }
    }
    all
}

/// Of the strokes of the feet, and of those a scene begins with: how many are
/// written, and how many nobody plays; and how far off the others are (ms).
#[derive(Default)]
struct Feet {
    all: [usize; 2],
    first: [usize; 2],
    off: Vec<f64>,
}

impl Feet {
    fn hear(&mut self, p: &Piece, played: &[f64]) {
        let ms = 240_000.0 / p.score.chart.bpm.get();
        for s in scenes(p) {
            let written = (p.beats.iter())
                .filter(|b| b.who == "drums" && b.what == Sound::Kick)
                .filter(|b| b.at + 0.002 >= s.from && b.at + 0.002 < s.to);
            for b in written {
                let near = (played.iter())
                    .map(|k| ((k - b.at) * ms).abs())
                    .fold(f64::MAX, f64::min);
                let gone = usize::from(near > 40.0);
                let first = usize::from((b.at - s.from).abs() < 0.002);
                self.all[0] += 1;
                self.all[1] += gone;
                self.first[0] += first;
                self.first[1] += first * gone;
                if gone == 0 {
                    self.off.push(near);
                }
            }
        }
    }

    /// `most`: the share of all that may be left out, and of the first ones.
    fn wrong(&mut self, most: [f64; 2]) -> Wrong {
        let share = |x: [usize; 2]| x[1] as f64 / x[0].max(1) as f64;
        self.off.sort_by(f64::total_cmp);
        let late = |x: f64| self.off[((self.off.len() - 1) as f64 * x) as usize];
        let said = format!(
            "{} of {} kicks left out, {} of {} at the start of a scene; off by {:.1} ms, one in twenty by {:.1}, at most {:.1}",
            self.all[1],
            self.all[0],
            self.first[1],
            self.first[0],
            late(0.5),
            late(0.95),
            late(1.0)
        );
        println!("{said}");
        let bad = share(self.all) > most[0]
            || share(self.first) > most[1]
            || late(0.95) > 12.0
            || late(1.0) > 30.0;
        bad.then_some(said)
    }
}

/// The feet are the riff as they are played, not only as they are written. (The
/// drummer leaves out what he has no time for: of 200 songs of each, nothing in
/// void and doom, one kick in 39 and one scene's first in 115 in deathcore, one
/// in 14 and one in 68 in melodeath. When he no longer does, these come down to
/// nothing.)
#[test]
fn the_feet_are_heard_where_the_riff_is() {
    for (style, most) in [
        ("void", [0.0, 0.0]),
        ("doom", [0.0, 0.0]),
        ("deathcore", [0.04, 0.02]),
        ("melodeath", [0.08, 0.03]),
    ] {
        let mut feet = Feet::default();
        for n in SONGS {
            let p = styled("thall", style, n).unwrap();
            feet.hear(&p, &feet_played(&p));
        }
        assert!(feet.all[0] > 1000, "{style}: hardly a kick is written");
        assert_eq!(feet.wrong(most), None, "{style}");
    }
}

#[test]
fn feet_that_are_late_or_missing_are_caught() {
    let p = styled("thall", "doom", SONGS.start).unwrap();
    let played = feet_played(&p);
    let heard = |played: &[f64]| {
        let mut feet = Feet::default();
        feet.hear(&p, played);
        feet.wrong([0.0, 0.0])
    };
    assert_eq!(heard(&played), None);
    let late = 0.035 * p.score.chart.bpm.get() / 240.0;
    let dragged: Vec<f64> = played.iter().map(|k| k + late).collect();
    assert!(heard(&dragged).is_some());
    let fewer: Vec<f64> = played.iter().skip(1).copied().collect();
    assert!(heard(&fewer).is_some());
    // And a full scene for which nobody wrote any.
    let page = p.page.replacen("(drums stomp)", "(drums (loop hands))", 1);
    assert_ne!(page, p.page);
    let still = piece_of("thall", SONGS.start, page).unwrap();
    let wrong = one_string_moves_the_band(&still).unwrap();
    assert!(wrong.contains("somebody is missing"), "{wrong}");
}

/// No song may take more than 2,000,000 steps to write, and one that does is
/// refused: thall keeps well away from it. These are the dearest of 1,000 of each
/// style: where a tune finds no chords of its own the search goes on longest.
#[test]
fn no_thall_is_dear_to_write() {
    const HALF: u32 = 1_050_000;
    for (style, numbers) in [
        ("void", [538, 568, 336]),
        ("doom", [466, 133, 568]),
        ("deathcore", [526, 223, 474]),
        ("melodeath", [586, 826, 252]),
    ] {
        for n in numbers {
            let (_, steps) =
                super::written(&super::GENRES[0], super::Draw::Kind(style), n).unwrap();
            println!("{style} {n}: {steps} steps");
            assert!(
                (50_000..HALF).contains(&steps),
                "{style} {n}: {steps} steps"
            );
        }
    }
}

/// Of the bars the bass plays, how many have the root of their chord for its
/// lowest note.
fn on_its_chords(p: &Piece) -> (usize, usize) {
    let s = song("page", &p.page, shelf).unwrap();
    let chords: Vec<(f64, i32)> = (s.music.events.iter())
        .filter_map(|e| match e.what {
            What::Stands(c) => Some((e.at.to_f64(), c.root)),
            _ => None,
        })
        .collect();
    let (mut on, mut all) = (0, 0);
    for (k, (at, root)) in chords.iter().enumerate() {
        let end = chords.get(k + 1).map_or(f64::MAX, |c| c.0);
        let low = (p.beats.iter())
            .filter(|b| b.who == "bass" && b.at + 0.002 >= *at && b.at + 0.002 < end)
            .filter_map(|b| match b.what {
                Sound::Note(n) => Some(n.round() as i32),
                _ => None,
            })
            .min();
        if let Some(low) = low {
            all += 1;
            on += usize::from((low - root).rem_euclid(12) == 0);
        }
    }
    (on, all)
}

/// (A bar of a breakdown may have nothing left but a stroke up the neck.)
fn the_riff_walks_with_the_chords(p: &Piece) -> Wrong {
    let (on, all) = on_its_chords(p);
    (all < 8 || 10 * on < 8 * all).then(|| format!("{on} of {all} bars on their chord"))
}

/// What a void may do about its breakdown: two guitars, one of them, a bar at a
/// time, the feet, or nothing: it runs into the close.
fn ways_out(p: &Piece) -> [bool; 5] {
    let said = |w: &str| p.page.contains(w);
    [
        said("(rewrite stomp (with-also"),
        said("(phrase missing"),
        said("(home-in 3 first-riff)"),
        said("(phrase feet-alone"),
        !said("the-finale"),
    ]
}

/// Out of the breakdown, between them, the two guitars strike all that the
/// first riff did, where that is the way out.
fn two_guitars_make_it_whole(p: &Piece) -> Wrong {
    if !ways_out(p)[0] {
        return None;
    }
    let (first, _) = lives(p);
    let k = (p.versions.iter()).position(|v| v.said.contains("(rewrite stomp (with-also"));
    let k = k.unwrap();
    let v = (p.versions[..k].iter()).rfind(|v| v.said.contains("the-missing"));
    let v = v.unwrap();
    let all = scenes(p);
    let s = all.iter().find(|s| (s.from - v.from).abs() < 0.01).unwrap();
    let left = struck(p, s, "guitars", a_note);
    let right = struck(p, s, "twin", a_note);
    if right.is_empty() || !left.is_disjoint(&right) {
        return Some(format!("bar {}: they double each other", s.from + 1.0));
    }
    let (mut from, mut gone) = (0, Vec::new());
    for b in &first {
        let here = b.1.iter().map(|x| from + x);
        gone.extend(here.filter(|x| !left.contains(x) && !right.contains(x)));
        from += b.2;
    }
    (!gone.is_empty()).then(|| format!("bar {}: nobody plays {gone:?}", s.from + 1.0))
}

/// It is as long as a song is; something hard has begun by 0:25; nobody at all
/// sounds for two seconds nowhere before its last bar; and the tune is heard as
/// it is written.
fn it_is_a_song(p: &Piece) -> Wrong {
    let secs = 240.0 / p.score.chart.bpm.get();
    let long = p.score.chart.end.to_f64() * secs;
    if !(90.0..=215.0).contains(&long) {
        return Some(format!("{long:.0} s"));
    }
    let hard = scenes(p)
        .iter()
        .find(|s| s.role == "full")
        .map(|s| s.from * secs);
    if hard.is_none_or(|h| h > 25.0) {
        return Some(format!("nothing hard before {hard:?} s"));
    }
    let s = song("page", &p.page, shelf).unwrap();
    let bent = |e: &&crate::vau::music::Event| {
        e.part.as_deref() == Some("lead")
            && matches!(e.what, What::Note { .. })
            && e.pull != Pull::Free
    };
    if let Some(e) = s.music.events.iter().find(bent) {
        return Some(format!("bar {}: the tune is bent", e.at.to_f64() + 1.0));
    }
    let mut heard: Vec<(f64, f64)> = (s.music.events.iter())
        .filter(|e| matches!(e.what, What::Note { .. } | What::Hit { .. }))
        .map(|e| (e.at.to_f64(), e.at.to_f64() + e.len.to_f64()))
        .collect();
    heard.sort_by(|a, b| a.0.total_cmp(&b.0));
    let last = s.music.len.0.to_f64() - 1.0;
    let mut upto = 0.0f64;
    for (at, end) in heard {
        if (at.min(last) - upto) * secs > 2.0 {
            return Some(format!("bar {}: silence", upto + 1.0));
        }
        upto = upto.max(end);
    }
    None
}

#[test]
fn void_keeps_its_riff_until_it_breaks() {
    hold("void", a_riff_is_written_whole);
    hold("void", a_riff_comes_home);
}

#[test]
fn void_is_one_string_on_its_chords() {
    hold("void", |p| one_string_moves_the_band(&seamless(p)));
    hold("void", one_string_joins_the_scenes);
    // (Planted, in every place it can stand in: the guitars swell in by
    // themselves, and the feet otherwise.)
    let whole = "(closing-in 4 drums guitars twin bass sub)";
    let (mut planted, mut missed) = (0, Vec::new());
    for n in SONGS.take(20) {
        let page = styled("thall", "void", n).unwrap().page;
        for (at, _) in page.match_indices(whole) {
            let (before, after) = page.split_at(at);
            let after = after.replacen(whole, "(closing-in 4 drums) (swells 4 guitars)", 1);
            let p = piece_of("thall", n, format!("{before}{after}")).unwrap();
            planted += 1;
            if one_string_joins_the_scenes(&p).is_none() {
                let to = before.rfind("(seam ").map_or("", |k| &before[k..]);
                missed.push(format!("{n}: {to}"));
            }
        }
    }
    assert!(planted > 5 && missed.is_empty(), "{missed:#?} of {planted}");
    hold("void", the_riff_walks_with_the_chords);
    // (The fault that lost it a jury: chords that go, and a riff that stays.)
    let caught = (SONGS.take(20))
        .filter(|n| {
            let p = styled("thall", "void", *n).unwrap();
            let page = p.page.replace("(upon way)", "(then)");
            let stays = piece_of("thall", *n, page).unwrap();
            the_riff_walks_with_the_chords(&stays).is_some()
        })
        .count();
    assert!(
        caught >= 8,
        "only {caught} of 20 riffs that stay are caught"
    );
}

#[test]
fn void_is_made_whole_by_two() {
    hold("void", two_guitars_make_it_whole);
    let mut ways = [0; 5];
    for n in SONGS {
        let p = styled("thall", "void", n).unwrap();
        let said = ways_out(&p);
        assert!(said.contains(&true), "{n}: no way out");
        for (all, one) in ways.iter_mut().zip(said) {
            *all += usize::from(one);
        }
    }
    assert!(ways.iter().all(|w| *w >= 4), "ways out: {ways:?}");
}

#[test]
fn void_is_a_song() {
    hold("void", it_is_a_song);
}

/// Bars, kind and players of each scene: 36 ways of 40.
fn go_their_own_ways(style: &str) {
    let mut ways = BTreeSet::new();
    for n in SONGS {
        let p = styled("thall", style, n).unwrap();
        let way: Vec<String> = (scenes(&p).iter())
            .map(|s| {
                let who: BTreeSet<&str> = (p.beats.iter())
                    .filter(|b| b.at + 0.002 >= s.from && b.at < s.to)
                    .map(|b| &*b.who)
                    .collect();
                format!("{:.0} {} {who:?}", s.to - s.from, s.role)
            })
            .collect();
        ways.insert(way.join("|"));
    }
    assert!(ways.len() >= 36, "{style}: {} ways of 40", ways.len());
}

/// Nobody pounds on without a breath: after two full scenes on end, and after
/// one where a bar is slow, comes something else.
fn there_is_room_to_breathe(p: &Piece) -> Wrong {
    let most = if p.score.chart.bpm.get() < 100.0 {
        1
    } else {
        2
    };
    let mut on_end = 0;
    for s in scenes(p) {
        on_end = if s.role == "full" { on_end + 1 } else { 0 };
        if on_end > most {
            return Some(format!("bar {}: {on_end} full scenes on end", s.from + 1.0));
        }
    }
    None
}

#[test]
fn every_thall_has_room_to_breathe() {
    for style in ["void", "doom", "deathcore", "melodeath"] {
        hold(style, there_is_room_to_breathe);
    }
}

#[test]
fn void_songs_go_their_own_ways() {
    go_their_own_ways("void");
}

#[test]
fn doom_keeps_its_riff_until_it_slows() {
    hold("doom", a_riff_is_written_whole);
    hold("doom", a_riff_comes_home);
}

/// However deep it was buried it comes home once with everyone there: its last
/// full scene has the riff as it was at first, the feet and the hands under it.
fn it_comes_home_in_full(p: &Piece) -> Wrong {
    let all = scenes(p);
    let Some(last) = all.iter().rfind(|s| s.role == "full") else {
        return Some("nothing full in it".into());
    };
    let (first, became) = lives(p);
    let now = became.iter().rfind(|b| b.0.from < last.from + 0.01);
    let at = last.from + 1.0;
    if now.is_some_and(|b| b.1 != first) {
        return Some(format!("bar {at}: the last full scene is not home"));
    }
    if became
        .iter()
        .any(|b| b.0.from > last.from + 0.01 && b.0.from < last.to - 0.01)
    {
        return Some(format!("bar {at}: it does not stay as it was"));
    }
    let played = |who, what: fn(&Sound) -> bool| struck(p, last, who, what).len();
    let band = [
        played("drums", |s| *s == Sound::Kick),
        played("drums", |s| *s == Sound::Snare),
        played("guitars", a_note),
        played("bass", a_note),
    ];
    band.contains(&0)
        .then(|| format!("bar {at}: somebody is missing: {band:?}"))
}

#[test]
fn doom_comes_home_in_full() {
    hold("doom", it_comes_home_in_full);
    // (The fault as it was: from where it was buried straight into the close.)
    for n in SONGS.take(10) {
        let page = styled("thall", "doom", n).unwrap().page;
        let close = page.rfind("(section").unwrap();
        let home = page[..close].rfind("weight").unwrap();
        let without = format!("{}{}", &page[..home], &page[home + "weight".len()..]);
        let buried = piece_of("thall", n, without).unwrap();
        assert!(it_comes_home_in_full(&buried).is_some(), "{n}");
    }
}

#[test]
fn doom_is_one_string_on_its_chords() {
    hold("doom", one_string_moves_the_band);
    hold("doom", the_riff_walks_with_the_chords);
}

#[test]
fn doom_is_a_song_and_no_two_go_one_way() {
    hold("doom", it_is_a_song);
    go_their_own_ways("doom");
}

#[test]
fn deathcore_is_slammed_and_runs_again() {
    hold("deathcore", a_riff_is_written_whole);
    hold("deathcore", a_riff_comes_home);
}

#[test]
fn deathcore_is_one_string_on_its_chords() {
    hold("deathcore", one_string_moves_the_band);
    hold("deathcore", the_riff_walks_with_the_chords);
}

#[test]
fn deathcore_is_a_song_and_no_two_go_one_way() {
    hold("deathcore", it_is_a_song);
    go_their_own_ways("deathcore");
}

#[test]
fn melodeath_gallops_until_it_sings() {
    hold("melodeath", a_riff_is_written_whole);
    hold("melodeath", a_riff_comes_home);
    hold("melodeath", a_riff_is_sung);
}

#[test]
fn melodeath_is_one_string_on_its_chords() {
    hold("melodeath", one_string_moves_the_band);
    hold("melodeath", the_riff_walks_with_the_chords);
}

#[test]
fn melodeath_is_a_song_and_no_two_go_one_way() {
    hold("melodeath", it_is_a_song);
    go_their_own_ways("melodeath");
}

// (Scratch: at the lines, every stroke of the feet that no guitar has, and the
// other way about; a single blow apart. And the bass's root in the first beats.)
#[test]
fn fist_at_the_lines() {
    let (mut songs, mut lines, mut bad, mut silent) = (0, 0, 0, 0);
    let mut roots = 0;
    for n in 94_000..94_100 {
        let p = styled("thall", "void", n).unwrap();
        let plain = seamless(&p);
        let (all, at_first) = (scenes(&p), song("page", &p.page, shelf).unwrap());
        let bar = 16.0 * at_first.meter.to_f64();
        let bar = bar.round() as i64;
        let mut any = false;
        for (i, s) in all.iter().enumerate() {
            let end = ((s.to - s.from) * 16.0).round() as i64;
            let of = |p: &Piece, who: &[&str], kick: bool| -> BTreeSet<i64> {
                let what: fn(&Sound) -> bool = if kick { |x| *x == Sound::Kick } else { a_note };
                who.iter().flat_map(|w| struck(p, s, w, what)).collect()
            };
            for (side, from) in [("after", 0), ("before", end - bar)] {
                if s.role == "rise"
                    || (side == "after" && i == 0)
                    || (side == "before" && i + 1 == all.len())
                {
                    continue;
                }
                let cut = |x: BTreeSet<i64>| x.range(from..from + bar).copied().collect::<Vec<_>>();
                let hand = cut(of(&p, &["guitars", "twin"], false));
                let feet = cut(of(&p, &["drums"], true));
                let same = hand == cut(of(&plain, &["guitars", "twin"], false))
                    && feet == cut(of(&plain, &["drums"], true));
                lines += 1;
                if same {
                    silent += 1;
                    continue;
                }
                let lone: Vec<_> = feet.iter().filter(|x| !hand.contains(x)).collect();
                if lone.len() > 1 {
                    bad += 1;
                    any = true;
                    if bad <= 24 {
                        let seam = if side == "before" { i + 1 } else { i };
                        let names: Vec<&str> = (p.page.match_indices("(seam "))
                            .map(|(k, _)| p.page[k + 6..].split(" (").next().unwrap())
                            .collect();
                        println!(
                            "FISTNAME {n} {side} {:?} of {}",
                            names.get(seam - 1),
                            names.len()
                        );
                        println!(
                            "FIST {n} {side} the line into {} (scene {seam}) bar {:.2}: feet alone at {lone:?}; hand {hand:?}",
                            all[seam].role,
                            s.from + from as f64 / 16.0 + 1.0
                        );
                    }
                }
                // The bass in the first two beats after a line, off the chord.
                if side == "after" {
                    let root = (at_first.music.events.iter())
                        .filter_map(|e| match e.what {
                            What::Stands(c) if (e.at.to_f64() - s.from).abs() < 0.01 => {
                                Some(c.root)
                            }
                            _ => None,
                        })
                        .next_back();
                    let old = i.checked_sub(1).is_some();
                    let low: Vec<i32> = (p.beats.iter())
                        .filter(|b| {
                            b.who == "bass" && b.at + 0.002 >= s.from && b.at < s.from + 0.5
                        })
                        .filter_map(|b| match b.what {
                            Sound::Note(x) => Some(x.round() as i32),
                            _ => None,
                        })
                        .collect();
                    if let Some(root) = root
                        && old
                        && !low.is_empty()
                        && low.iter().all(|x| (x - root).rem_euclid(12) != 0)
                    {
                        roots += 1;
                        if roots <= 8 {
                            println!(
                                "ROOT {n} into {} bar {:.2}: bass {low:?} over {root}",
                                s.role,
                                s.from + 1.0
                            );
                        }
                    }
                }
            }
        }
        songs += usize::from(any);
    }
    println!(
        "FISTSUM {lines} sides of lines, {silent} as without seams; feet alone at {bad} in {songs} of 100 songs; bass off the new chord at {roots}"
    );
    panic!("printed");
}
