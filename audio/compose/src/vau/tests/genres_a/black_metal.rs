//! What black metal that writes itself has to keep: one tune worn, taken
//! elsewhere and brought home, that is heard as it is written; the other
//! guitars and the chords written from it again each time; and a string that
//! guitars, feet and bass all read.

use crate::vau::eval::version_file;
use crate::vau::music::What;
use crate::vau::play;
use crate::vau::prims::{mode, tonic};
use crate::vau::read::{Node, read};
use crate::vau::tests::rewriting::{never_said, unheard};
use crate::vau::tests::{Scene, scenes, shape};
use crate::vau::turned;
use crate::vau::{Beat, Piece, Sound, books, page_as, piece_of, styled};
use std::collections::{BTreeMap, BTreeSet};

/// The songs asked.
const FORTY: std::ops::Range<u64> = 93_300..93_340;

/// A song, and what is asked of it more than once.
pub(super) struct Asked<'a> {
    p: &'a Piece,
    page: Vec<Node>,
    pub(super) scenes: Vec<Scene>,
    /// How much of a bar of four is kept.
    pub(super) keep: f64,
}

pub(super) fn asked(p: &Piece) -> Asked<'_> {
    let page = read("page", &p.page).unwrap();
    let song = page.iter().find(|t| t.head() == Some("song")).unwrap();
    let mut meter = song.list().unwrap().iter();
    let meter = meter.rfind(|l| l.head() == Some("meter"));
    let keep = meter.map_or(1.0, |m| match m.list().unwrap()[1].to_string().as_str() {
        "1" => 1.0,
        "3/4" | "0.75" => 0.75,
        "7/8" | "0.875" => 0.875,
        other => panic!("a metre of {other}"),
    });
    Asked {
        p,
        scenes: scenes(&p.page),
        page,
        keep,
    }
}

impl Asked<'_> {
    fn song(&self) -> &[Node] {
        let song = self.page.iter().find(|t| t.head() == Some("song"));
        song.unwrap().list().unwrap()
    }

    /// What a phrase is as the page has it, a name for another followed.
    pub(super) fn first(&self, name: &str) -> Option<Node> {
        let is =
            |t: &&Node| t.head() == Some("phrase") && t.list().unwrap()[1].word() == Some(name);
        let body = self.page.iter().find(is)?.list().unwrap()[2].clone();
        match body.word() {
            Some(other) => self.first(other),
            None => Some(body),
        }
    }

    /// What it has become by the bar `at`.
    fn now(&self, name: &str, at: f64) -> Option<Node> {
        let mut all = self.p.versions.iter();
        let last = all.rfind(|v| v.phrase == name && v.from <= at + 1e-6);
        match last {
            Some(v) => Some(read("v", &v.text).unwrap().remove(0)),
            None => self.first(name),
        }
    }

    pub(super) fn end(&self, s: &Scene) -> f64 {
        s.from + s.bars * self.keep
    }

    pub(super) fn within(&self, from: f64, to: f64) -> impl Iterator<Item = &Beat> {
        let beats = self.p.beats.iter();
        beats.filter(move |b| from - 1e-6 <= b.at && b.at < to - 1e-6)
    }

    /// The pitch classes a tune goes through in this song's key, as often as
    /// it moves: what is written where a short bar has no time is not there.
    fn classes(&self, tune: &Node) -> Vec<Vec<i32>> {
        let key = self.song().iter().find(|l| l.head() == Some("key"));
        let key = key.unwrap().list().unwrap();
        let mode = mode(key[2].word().unwrap()).unwrap();
        let home = tonic(key[1].word().unwrap()).unwrap();
        let steps: Vec<i32> = mode.steps().to_vec();
        let bars = tune.list().unwrap().iter().skip(1);
        bars.map(|bar| {
            let mut at = 0.0;
            let mut out = Vec::new();
            for n in bar.list().unwrap().iter().skip(1) {
                let (what, long) = match n.list() {
                    Some([what, long, ..]) => (what, long.to_string()),
                    _ => (n, "1".to_owned()),
                };
                if at < 4.0 * self.keep - 1e-6
                    && let Ok(d) = what.to_string().parse::<i32>()
                {
                    out.push((home + steps[(d - 1).rem_euclid(steps.len() as i32) as usize]) % 12);
                }
                at += beats(&long);
            }
            out
        })
        .collect()
    }
}

/// A length as it is spelt: `2`, `1.5` or `3/2`.
fn beats(spelt: &str) -> f64 {
    match spelt.split_once('/') {
        Some((a, b)) => beats(a) / beats(b),
        None => spelt.parse().unwrap(),
    }
}

/// The first of each run of the same.
fn moves(all: impl IntoIterator<Item = i32>) -> Vec<i32> {
    let mut all: Vec<i32> = all.into_iter().collect();
    all.dedup();
    all
}

/// Whoever says the tune says it as it is written, in every bar: the bars
/// asked, and those that were otherwise.
fn sung(a: &Asked) -> (usize, Vec<String>) {
    let (mut of, mut wrong) = (0, Vec::new());
    for s in &a.scenes {
        // (Who leaves is cut into steps, and struck again at each.)
        if s.role == "close" {
            continue;
        }
        for l in &s.lines {
            let said = l.to_string();
            let Some(who) = l.head() else { continue };
            if !said.contains("(loop sung)") && !said.contains("(free theme)") {
                continue;
            }
            for k in 0..s.bars as usize {
                let (from, to) = (s.from + k as f64 * a.keep, s.from + (k + 1) as f64 * a.keep);
                // (Told to be out, or to hold their breath: it breaks off.)
                let last = k + 1 == s.bars as usize;
                let hushed = |l: &Node| matches!(l.head(), Some("out" | "breath"));
                if last && s.lines.iter().any(hushed) {
                    continue;
                }
                let tune = a.classes(&a.now("theme", from).unwrap());
                let written = moves(tune[k % tune.len()].iter().copied());
                let heard =
                    moves(a.within(from, to).filter(|b| b.who == who).filter_map(
                        |b| match b.what {
                            Sound::Note(p) => Some((p.round() as i32).rem_euclid(12)),
                            _ => None,
                        },
                    ));
                of += 1;
                if heard != written {
                    wrong.push(format!(
                        "bar {}: {who} plays {heard:?} for {written:?}",
                        from / a.keep + 1.0
                    ));
                }
            }
        }
    }
    (of, wrong)
}

/// What is wrong with a song that is to write itself, if anything is.
fn not_itself(p: &Piece) -> Vec<String> {
    let a = asked(p);
    let mut wrong = Vec::new();
    let mut say = |holds: bool, what: String| {
        if !holds {
            wrong.push(what);
        }
    };
    say(!p.page.contains("other-"), "a way ready in advance".into());
    let never = never_said(&a.page);
    say(never.is_empty(), format!("never said: {never:?}"));
    let (bars, off) = sung(&a);
    say(bars >= 24, format!("{bars} bars of a tune"));
    say(
        off.is_empty(),
        format!(
            "{} of {bars} bars are not the page's: {:?}",
            off.len(),
            off.first()
        ),
    );
    // It sets out from home, is in four other places at least, and is home
    // again at the end: the tune, or the chords under it.
    let place = |at: f64| {
        let of = |name| a.now(name, at).unwrap().to_string();
        (
            of("theme"),
            of("way"),
            a.now("riff", at).map(|n| n.to_string()),
        )
    };
    let end = p.score.chart.end.to_f64();
    let all: BTreeSet<_> = (p.versions.iter().map(|v| place(v.from))).collect();
    say(
        all.len() >= 5,
        format!("it is only ever in {} places", all.len()),
    );
    let home = a.first("motif").unwrap().to_string();
    say(
        place(0.0).0 == home,
        "it does not set out from its tune".into(),
    );
    say(place(end).0 == home, "the tune never comes home".into());
    // Nothing is rewritten to what it was, and all of it is heard.
    let mut now: BTreeMap<&str, String> = BTreeMap::new();
    for v in &p.versions {
        let text = read("v", &v.text).unwrap()[0].to_string();
        let was = (now.insert(&v.phrase, text.clone()))
            .or_else(|| a.first(&v.phrase).map(|n| n.to_string()));
        say(
            was != Some(text),
            format!("bar {}: {} changes nothing", v.from + 1.0, v.said),
        );
    }
    // Every note is written where its player has it: none is moved an octave.
    // (A test has a process of its own: nobody else writes here.)
    play::REACHED.lock().unwrap().clear();
    let song = crate::vau::song("page", &p.page, books::shelf).unwrap();
    play::score(&song).map_err(|e| e.0).unwrap();
    for (who, (lo, hi), _, line) in std::mem::take(&mut *play::REACHED.lock().unwrap()) {
        let out = line.iter().filter(|n| !(lo..=hi).contains(&n.2)).count();
        say(
            out == 0,
            format!("{who} has {out} notes outside {lo} to {hi}"),
        );
    }
    let (edits, idle) = unheard(p);
    say(edits >= 8, format!("{edits} edits"));
    say(idle.is_empty(), format!("nobody hears {idle:?}"));
    // The guitars at either hand and whoever sings strike where the first
    // guitar does.
    for s in a.scenes.iter().filter(|s| s.role == "full") {
        let on = |who: &str| -> BTreeSet<i64> {
            (a.within(s.from, a.end(s)).filter(|b| b.who == who))
                .map(|b| ((b.at - s.from) * 16.0 + 0.3).floor() as i64)
                .collect()
        };
        let first = on("guitars");
        for who in ["wall", "mate", "bow"] {
            let stray = on(who).difference(&first).count();
            say(
                stray == 0,
                format!("bar {}: {who} strikes {stray} times alone", s.from + 1.0),
            );
        }
    }
    // The hands are even: of eight bars the first seven have the same kicks
    // and snares (told in sixteenths), and only the eighth spills over; but
    // for a beat that the page itself has rewritten there.
    for s in a
        .scenes
        .iter()
        .filter(|s| s.role == "full" || s.role == "quiet")
    {
        let beat = |k: usize| -> Vec<(i64, bool)> {
            let from = s.from + k as f64 * a.keep;
            let bar = a.within(from, from + a.keep);
            (bar.filter(|b| matches!(b.what, Sound::Kick | Sound::Snare)))
                .map(|b| {
                    let step = ((b.at - from) * 16.0 + 0.3).floor() as i64;
                    (step, b.what == Sound::Snare)
                })
                .collect::<BTreeSet<_>>()
                .into_iter()
                .collect()
        };
        let hushed = |l: &Node| matches!(l.head(), Some("out" | "breath" | "at"));
        if s.lines.iter().any(hushed) && s.role != "full" {
            continue;
        }
        let told = |k: usize| {
            a.now("beat", s.from + k as f64 * a.keep)
                .map(|n| n.to_string())
        };
        // (Where it stops dead half way, two bars are the guitars' alone.)
        let stops = s
            .lines
            .iter()
            .any(|l| l.to_string().contains("stopped-dead"));
        for k in (0..s.bars as usize).filter(|k| k % 8 != 7) {
            let even = match k {
                8 | 9 if stops => beat(k).is_empty(),
                _ if stops && k > 9 => beat(k) == beat(10),
                _ => told(k) != told(k - k % 8) || beat(k) == beat(k - k % 8),
            };
            say(
                even,
                format!(
                    "bar {}: the beat stumbles",
                    s.from / a.keep + k as f64 + 1.0
                ),
            );
        }
    }
    let bpm = p.score.chart.bpm.get();
    let secs = |bars: f64| bars * 240.0 / bpm;
    let long = secs(end);
    say((90.0..=215.0).contains(&long), format!("{long:.0} s"));
    let second = a.scenes.get(1).map_or(f64::MAX, |s| s.from);
    let change = p.versions.first().map_or(f64::MAX, |v| v.from);
    let early = secs(second.min(change));
    say(early <= 25.0, format!("nothing happens for {early:.0} s"));
    // No scene is another again, and whoever plays in the last four bars of
    // one plays all of them.
    let mut played = BTreeSet::new();
    for s in &a.scenes {
        let step = |b: f64| ((b - s.from) * 16.0 + 0.1).floor() as i64;
        let mut all: Vec<String> = (a.within(s.from, a.end(s)))
            .map(|b| format!("{} {} {:?}", step(b.at), b.who, b.what))
            .collect();
        all.sort();
        say(
            played.insert(all),
            format!("bar {}: said again as it was", s.from + 1.0),
        );
        let mut there: BTreeMap<&str, BTreeSet<i64>> = BTreeMap::new();
        for b in a.within(s.from, a.end(s)) {
            let bar = ((b.at - s.from) / a.keep) as i64;
            there.entry(&b.who).or_default().insert(bar);
        }
        for (who, bars) in there {
            // (A chord is held for two bars or more; and the drums go first,
            // half way through a close.)
            let last = bars.iter().next_back().copied().unwrap_or(0);
            let left = s.bars as i64 - last;
            let may = match who {
                "held" => 8,
                "drums" if s.role == "close" => s.bars as i64 / 2 + 1,
                _ => 2,
            };
            say(
                left <= may,
                format!("bar {}: {who} stops after {last}", s.from + 1.0),
            );
        }
    }
    // The tune comes home over the chords it set out on, and all of it ends at
    // home: its chords, or whoever sings the tune alone.
    let back = p.versions.iter().rfind(|v| v.phrase == "theme").unwrap();
    say(
        place(back.from).1 == place(0.0).1,
        format!("bar {}: home, over other chords", back.from + 1.0),
    );
    let song = crate::vau::as_written("page", &p.page, books::shelf).unwrap();
    let home = |pitch: i32| (pitch - song.key).rem_euclid(12) == 0;
    let last = song.music.events.iter().rev().find_map(|e| match e.what {
        What::Stands(c) => Some(c.root),
        _ => None,
    });
    let close = a.scenes.last().unwrap();
    let sung = p.beats.iter().rev().find_map(|b| match b.what {
        Sound::Note(p) => Some(p.round() as i32),
        _ => None,
    });
    let alone = !close.lines.iter().any(|l| {
        let said = l.to_string();
        said.contains("way") && !said.starts_with("(over")
            // (A tune an octave down, `(low (free theme))`, is still a tune.)
            || ["low-end", "fingers", "axe"].iter().any(|w| said.contains(w))
    });
    say(
        last.is_some_and(home) || alone && sung.is_some_and(home),
        format!("ends on {sung:?} over {last:?}"),
    );
    // From its second minute most of what is played stands in what has been
    // rewritten.
    let news: BTreeSet<&str> = p.versions.iter().map(|v| v.phrase.as_str()).collect();
    let (mut old, mut new) = (0, 0);
    for e in song
        .music
        .events
        .iter()
        .filter(|e| secs(e.at.to_f64()) >= 60.0)
    {
        if matches!(e.what, What::Note { .. } | What::Hit { .. }) {
            let by = (0..p.versions.len()).any(|k| *e.by.file == *version_file("page", k));
            // (A tune written while it is played stands nowhere: it is told by
            // the line it is in.)
            match by || &*e.by.file != "page" {
                true => new += 1,
                false => old += 1,
            }
        }
    }
    let share = f64::from(new) / f64::from((old + new).max(1));
    say(
        share >= 0.5 && news.len() >= 5,
        format!("{share:.2} of it from what {news:?} became"),
    );
    wrong
}

/// Where a lament is forgotten the ear counts less as well: the storm before
/// its return has fewer strokes than the first and than the return, the hand
/// that picks it and everybody together, and nobody is at either side.
fn forgets(p: &Piece) -> Vec<String> {
    let a = asked(p);
    let storms: Vec<_> = a.scenes.iter().filter(|s| s.role == "full").collect();
    let [first, .., faded, back] = storms.as_slice() else {
        return vec![format!("{} storms", storms.len())];
    };
    let mut wrong = Vec::new();
    for (what, who) in [("the guitars", Some("guitars")), ("everybody", None)] {
        let strokes = |s: &Scene| {
            let all = a.within(s.from, a.end(s));
            let all = all.filter(|b| who.is_none_or(|w| b.who == w));
            all.count() as f64 / s.bars
        };
        let (was, now, then) = (strokes(first), strokes(faded), strokes(back));
        if now > 0.75 * was || now > 0.75 * then {
            wrong.push(format!(
                "{what}: {was:.1} strokes a bar, then {now:.1}, then {then:.1}"
            ));
        }
    }
    for s in &a.scenes {
        let beside = |b: &&Beat| b.who == "wall" || b.who == "mate";
        if s.from < back.from && a.within(s.from, a.end(s)).any(|b| beside(&b)) {
            wrong.push(format!("bar {}: a wall before the return", s.from + 1.0));
        }
    }
    wrong
}

/// The forty of a style, each asked everything, and how unlike they are.
fn hold(style: &str) {
    let mut wrong = Vec::new();
    let mut unlike: BTreeMap<&str, BTreeSet<String>> = BTreeMap::new();
    let mut band: BTreeMap<String, (usize, usize)> = BTreeMap::new();
    let (mut waltzes, mut bars) = (0, 0.0);
    for n in FORTY {
        let p = match styled("black metal", style, n) {
            Ok(p) => p,
            Err(e) => {
                wrong.push(e);
                continue;
            }
        };
        let a = asked(&p);
        for name in ["motif", "wrist", "way"] {
            let first = a.first(name).unwrap().to_string();
            unlike.entry(name).or_default().insert(first);
        }
        let form = format!("{:?}", shape(&p.page));
        unlike.entry("form").or_default().insert(form);
        let mut all = not_itself(&p);
        if style == "depressive" {
            all.extend(forgets(&p));
        }
        let all = all.into_iter();
        wrong.extend(all.map(|w| format!("{n}: {w}")));
        // Who is in it, and in how much of it (a held chord sounds on).
        waltzes += usize::from(a.keep < 1.0);
        bars += p.score.chart.end.to_f64() / a.keep;
        let song = crate::vau::as_written("page", &p.page, books::shelf).unwrap();
        let mut there: BTreeMap<String, BTreeSet<i64>> = BTreeMap::new();
        for e in &song.music.events {
            let (from, long) = (e.at.to_f64() / a.keep, e.len.to_f64() / a.keep);
            if let Some(who) = e.part.as_deref() {
                let to = (from + long - 1e-3).max(from).floor() as i64;
                let own = there.entry(who.to_owned()).or_default();
                own.extend((from + 1e-3).floor() as i64..=to);
            }
        }
        for (who, own) in there {
            let of = band.entry(who).or_default();
            *of = (of.0 + 1, of.1 + own.len());
        }
    }
    println!("{style}: {waltzes} of 40 are in three");
    for (who, (songs, own)) in &band {
        let share = 100.0 * *own as f64 / bars;
        println!("{style}: {who} in {songs} songs, {share:.0} % of all bars");
    }
    for (what, least) in [("form", 36), ("motif", 36), ("wrist", 24), ("way", 20)] {
        let n = unlike.get(what).map_or(0, BTreeSet::len);
        println!("{style}: of 40, {n} unlike by their {what}");
        if n < least {
            wrong.push(format!("{n} of 40 unlike by their {what}"));
        }
    }
    assert!(wrong.is_empty(), "{style}, {}: {wrong:#?}", wrong.len());
}

#[test]
fn atmospheric_black_metal_writes_itself_and_comes_home() {
    hold("atmospheric");
}

#[test]
fn depressive_black_metal_writes_itself_and_comes_home() {
    hold("depressive");
}

#[test]
fn raw_black_metal_writes_itself_and_comes_home() {
    hold("raw");
}

#[test]
fn a_black_metal_song_that_does_not_is_caught() {
    let page = page_as("black metal", "atmospheric", FORTY.start).unwrap();
    let broken = |was: &str, is: &str, all: bool| {
        let other = page.replacen(was, is, if all { usize::MAX } else { 1 });
        assert_ne!(page, other, "no `{was}` to break");
        not_itself(&piece_of("black metal", 0, other).unwrap())
    };
    for (was, is, all, said) in [
        ("(back-to motif)", "(moved-by 1)", true, "never comes home"),
        ("(free theme)", "theme", true, "not the page's"),
        (
            "(pulse wrist (free line))",
            "(pulse \"-x--\" (free line))",
            false,
            "strikes",
        ),
        (
            "(rewrite wrist quickened)",
            "(rewrite wrist (then))",
            false,
            "changes nothing",
        ),
        (
            "(eight beat spill)",
            "(seq beat beat beat spill)",
            true,
            "stumbles",
        ),
    ] {
        let found = broken(was, is, all);
        assert!(found.iter().any(|w| w.contains(said)), "{was}: {found:?}");
    }
}

#[test]
fn a_lament_that_only_the_page_forgets_is_caught() {
    let page = page_as("black metal", "depressive", FORTY.start).unwrap();
    let asked = |page: String| forgets(&piece_of("black metal", 0, page).unwrap());
    assert_eq!(asked(page.clone()), Vec::<String>::new());
    for (was, is, said) in [
        ("(rewrite wrist in-eighths)", "", "the guitars"),
        (
            "(joined-by (drums (loop beat)))",
            "(joined-by (wall (loop tremolo)))",
            "a wall",
        ),
    ] {
        let other = page.replacen(was, is, 1);
        assert_ne!(page, other, "no `{was}` to break");
        let found = asked(other);
        assert!(found.iter().any(|w| w.contains(said)), "{was}: {found:?}");
    }
}

/// Who plays where a bow might, and what is wrong with how it is drawn: its
/// sighs are slurred, and its weight and its finger are turned.
fn drawn(p: &Piece) -> (String, Vec<String>) {
    let page = read("page", &p.page).unwrap();
    let song = page.iter().find(|t| t.head() == Some("song")).unwrap();
    let players = (song.list().unwrap().iter())
        .find(|l| l.head() == Some("players"))
        .unwrap();
    let bow = (players.list().unwrap().iter())
        .find(|l| l.head() == Some("bow"))
        .unwrap();
    let who = bow.list().unwrap()[1].to_string();
    let bowed = matches!(who.as_str(), "cello" | "viola");
    let song = crate::vau::song("page", &p.page, books::shelf).unwrap();
    let mut slurred = 0;
    let mut turned = BTreeSet::new();
    let events = song.music.events.iter();
    for e in events.flat_map(|e| std::iter::once(e.clone()).chain(turned::own(e))) {
        let bow = e.part.as_deref() == Some("bow");
        match &e.what {
            What::Note { joined: true, .. } if bow => slurred += 1,
            What::Turn { word, .. } if bow => {
                turned.insert(word.to_string());
            }
            _ => {}
        }
    }
    let mut wrong = Vec::new();
    if bowed != (slurred > 0) {
        wrong.push(format!("a {who} slurs {slurred} notes"));
    }
    let all = (["bow-force", "vibrato", "slide"].iter()).all(|w| turned.contains(*w));
    if bowed && !all || !bowed && !turned.is_empty() {
        wrong.push(format!("a {who} turns {turned:?}"));
    }
    (who, wrong)
}

#[test]
fn a_lament_is_bowed_as_a_bow_would() {
    let (mut cellos, mut wrong) = (0, Vec::new());
    for n in FORTY {
        let (who, faults) = drawn(&styled("black metal", "depressive", n).unwrap());
        cellos += usize::from(who == "cello");
        wrong.extend(faults.into_iter().map(|w| format!("{n}: {w}")));
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
    assert!((7..=20).contains(&cellos), "{cellos} cellos in forty songs");
}

#[test]
fn a_stroke_is_struck_whatever_it_is_slurred_to() {
    let slurred = |line: &str| {
        let page = format!(
            "(use \"forms\") (song t (bpm 120) (key d minor) (players (lead cello))
             (section 1 full (lead {line})))"
        );
        let song = crate::vau::song("page", &page, books::shelf).unwrap();
        let joined =
            |e: &&crate::vau::music::Event| matches!(e.what, What::Note { joined: true, .. });
        song.music.events.iter().filter(joined).count()
    };
    assert_eq!(slurred("(tune (2 2) (1 2 joined))"), 1);
    assert_eq!(
        slurred("(pulse \"x-x-x-x-x-x-x-x-\" (tune (2 2) (1 2 joined)))"),
        0
    );
    // Under `=` the notes are the music's own, and stay slurred.
    assert_eq!(
        slurred("(pulse \"================\" (tune (2 2) (1 2 joined)))"),
        1
    );
}

/// What is wrong with where a bow's finger slides: it does so only down, a
/// fifth at the most, into a note under the same bow; and while all of the tune
/// is there, in one bar of four to one of two. How many slides there are, too.
fn slides(p: &Piece) -> (usize, Vec<String>) {
    let song = crate::vau::song("page", &p.page, books::shelf).unwrap();
    let mine = |e: &&crate::vau::music::Event| e.part.as_deref() == Some("bow");
    let mut notes: Vec<(f64, f64, f32, bool)> = (song.music.events.iter().filter(mine))
        .filter_map(|e| match e.what {
            What::Note { pitch, joined, .. } => Some((
                e.at.to_f64(),
                e.at.plus(e.len).unwrap().to_f64(),
                pitch,
                joined,
            )),
            _ => None,
        })
        .collect();
    notes.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut wrong = Vec::new();
    let mut at = Vec::new();
    let slid = |e: &crate::vau::music::Event| matches!(&e.what, What::Turn { word, .. } if &**word == "slide");
    let others = song.music.events.iter().filter(|e| !mine(e));
    let others = others.flat_map(turned::own).filter(slid).count();
    if others > 0 {
        wrong.push(format!("{others} notes of the others are slid into"));
    }
    // (What a note says of itself stands on the note.)
    let bow = song.music.events.iter().filter(mine);
    for e in bow.flat_map(|e| std::iter::once(e.clone()).chain(turned::own(e))) {
        let What::Turn { word, to, .. } = &e.what else {
            continue;
        };
        if &**word != "slide" || to.is_none_or(|(a, b)| a.max(b) <= 0.0) {
            continue;
        }
        let from = e.at.to_f64();
        at.push((from, to.map_or(0.0, |(a, b)| a.max(b))));
        let Some(k) = notes.iter().position(|n| (n.0 - from).abs() < 1e-6) else {
            wrong.push(format!("bar {:.2}: a slide into nothing", from + 1.0));
            continue;
        };
        let (_, _, pitch, joined) = notes[k];
        let before = k.checked_sub(1).map(|j| notes[j]);
        let fall = before.map_or(0.0, |b| b.2 - pitch);
        if !joined || before.is_none_or(|b| b.1 < from - 1e-6) || !(0.5..=7.5).contains(&fall) {
            wrong.push(format!(
                "bar {:.2}: a slide over {fall} half steps",
                from + 1.0
            ));
        }
    }
    let a = asked(p);
    let last = a.scenes.iter().rfind(|s| s.role == "full").unwrap();
    let there = at
        .iter()
        .filter(|x| (last.from..a.end(last)).contains(&x.0));
    let share = there.count() as f64 / last.bars;
    if !(0.25..=0.5).contains(&share) {
        wrong.push(format!("it slides in {share:.2} of the last storm's bars"));
    }
    // One long one wherever the bow is left with next to nobody and has a sigh
    // to give, and none where the band is.
    for s in &a.scenes {
        let within = |t: f64| (s.from..a.end(s)).contains(&t);
        let long = at.iter().filter(|x| within(x.0) && x.1 > 0.3).count();
        let sighs = notes.iter().any(|n| within(n.0) && n.3);
        let due = usize::from(s.role == "still" && sighs);
        if s.role != "close" && long != due {
            wrong.push(format!(
                "bar {}: {long} long slides for {due}",
                s.from + 1.0
            ));
        }
    }
    // Before all of it returns nobody is in the way of the long one: whoever
    // plays with the bow there rests under it.
    if let Some(s) = a.scenes.iter().rfind(|s| s.from < last.from) {
        for (from, _) in at
            .iter()
            .filter(|x| x.1 > 0.3 && (s.from..last.from).contains(&x.0))
        {
            let end = notes
                .iter()
                .find(|n| (n.0 - from).abs() < 1e-6)
                .map_or(*from, |n| n.1);
            let under = song.music.events.iter().filter(|e| {
                let there = (e.at.to_f64(), e.at.plus(e.len).unwrap().to_f64());
                e.part.as_deref() == Some("upper")
                    && matches!(e.what, What::Note { .. })
                    && there.0 < end - 0.02
                    && there.1 > from + 0.02
            });
            let under = under.count();
            if under > 0 {
                wrong.push(format!(
                    "bar {:.2}: {under} notes under the long sigh",
                    from + 1.0
                ));
            }
        }
    }
    (at.len(), wrong)
}

#[test]
fn a_finger_slides_only_where_a_lament_falls() {
    let (mut wrong, mut bowed, mut parted) = (Vec::new(), None, None);
    for n in FORTY {
        let page = page_as("black metal", "depressive", n).unwrap();
        if !page.contains("bow-force") {
            assert!(
                !page.contains("(slide "),
                "{n}: a guitar that slides as a bow"
            );
            continue;
        }
        let (_, faults) = slides(&piece_of("black metal", 0, page.clone()).unwrap());
        wrong.extend(faults.into_iter().map(|w| format!("{n}: {w}")));
        if page.contains("(out-of-its-way ") {
            parted = Some(page.clone());
        }
        bowed = Some(page);
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
    // At the end the tune upside down, its marks where they were: it slides up.
    let page = bowed.expect("a lament with a bow");
    let home = "(rewrite theme (back-to motif))";
    let other = page.replacen(home, "(rewrite theme (back-to motif) turned-under)", 1);
    assert_ne!(page, other);
    let faults = piece_of("black metal", 0, other).map(|p| slides(&p).1);
    assert!(
        faults
            .as_ref()
            .is_ok_and(|f| f.iter().any(|w| w.contains("half steps"))),
        "{faults:?}"
    );
    // The other one playing on under the long sigh.
    let page = parted.expect("a bow with somebody beside it before all returns");
    let other = page.replacen("(out-of-its-way fingers)", "fingers", 1);
    assert_ne!(page, other);
    let (_, faults) = slides(&piece_of("black metal", 0, other).unwrap());
    assert!(
        faults.iter().any(|w| w.contains("under the long sigh")),
        "{faults:?}"
    );
}

/// Every time what is forgotten moves on, it is heard before it moves again:
/// how often it does in a song, and where nobody hears of it.
fn forgets_aloud(p: &Piece) -> (usize, Vec<String>) {
    const FURTHER: &str = "(rewrite loss further)";
    let mut at: Vec<f64> = (p.versions.iter())
        .filter(|v| v.phrase == "loss")
        .map(|v| v.from)
        .collect();
    at.push(p.score.chart.end.to_f64());
    let (mut of, mut unheard) = (0, Vec::new());
    for (from, _) in p.page.match_indices(FURTHER) {
        let mut less = p.page.clone();
        less.replace_range(from..from + FURTHER.len(), "");
        let less = piece_of("black metal", 0, less).unwrap();
        let there = |p: &Piece| -> Vec<Beat> {
            let on = |b: &&Beat| b.at >= at[of] - 0.05 && b.at < at[of + 1] - 0.05;
            p.beats.iter().filter(on).cloned().collect()
        };
        if there(p) == there(&less) {
            unheard.push(format!("bar {}: {FURTHER}", at[of] + 1.0));
        }
        of += 1;
    }
    assert_eq!(of + 1, at.len(), "an edit of `loss` that is not `further`");
    (of, unheard)
}

#[test]
fn a_lament_is_heard_to_forget_each_time() {
    // (Both had one that only the page knew of.)
    let mut wrong = Vec::new();
    for n in [93_062, 93_068].into_iter().chain(FORTY) {
        let page = page_as("black metal", "depressive", n).unwrap();
        let (of, unheard) = forgets_aloud(&piece_of("black metal", 0, page).unwrap());
        println!("{n}: {of} times further, {} unheard", unheard.len());
        assert!(of > 0, "{n}: it never moves on");
        wrong.extend(unheard.into_iter().map(|w| format!("{n}: {w}")));
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
    // One cut to four bars where what is forgotten lies past them is caught.
    let deaf = (FORTY.map(|n| page_as("black metal", "depressive", n).unwrap())).any(|page| {
        let other = page.replacen(
            "(rewrite loss further)",
            "(rewrite loss further) (rewrite loss further)",
            1,
        );
        !forgets_aloud(&piece_of("black metal", 0, other).unwrap())
            .1
            .is_empty()
    });
    assert!(deaf, "an edit undone at once is not noticed");
}
