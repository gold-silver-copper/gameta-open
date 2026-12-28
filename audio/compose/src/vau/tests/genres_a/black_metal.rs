//! What black metal that writes itself has to keep: one tune worn, taken
//! elsewhere and brought home, that is heard as it is written; the other
//! guitars and the chords written from it again each time; and a string that
//! guitars, feet and bass all read.

use crate::pattern::tower::genre::Sound as Voice;
use crate::vau::music::What;
use crate::vau::play::Instrument;
use crate::vau::prims::{mode, tonic};
use crate::vau::read::{Node, read};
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
    pub(super) fn now(&self, name: &str, at: f64) -> Option<Node> {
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

/// What is wrong with a song that is to write itself, if anything is, besides
/// what every style is asked (`growing`).
fn not_itself(p: &Piece) -> Vec<String> {
    let a = asked(p);
    let mut wrong = Vec::new();
    let mut say = |holds: bool, what: String| {
        if !holds {
            wrong.push(what);
        }
    };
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
    // home.
    let back = p.versions.iter().rfind(|v| v.phrase == "theme").unwrap();
    let way = |at: f64| a.now("way", at).unwrap().to_string();
    say(
        way(back.from) == way(0.0),
        format!("bar {}: home, over other chords", back.from + 1.0),
    );
    wrong.extend(ends_at_home(p, false));
    wrong
}

/// Whether the last chord there is stands at home, and, asked, whether the last
/// thing heard is home and its fifth, and nothing else.
pub(super) fn ends_at_home(p: &Piece, heard: bool) -> Vec<String> {
    let song = crate::vau::song("page", &p.page, books::shelf).unwrap();
    let up = |pitch: i32| (pitch - song.key).rem_euclid(12);
    let stands = song.music.events.iter().filter_map(|e| match e.what {
        What::Stands(c) => Some((e.at, up(c.root))),
        _ => None,
    });
    let mut wrong = Vec::new();
    let last = stands.max_by_key(|x| x.0).map(|x| x.1);
    if last != Some(0) {
        wrong.push(format!("its last chord is {last:?} over home"));
    }
    let notes: Vec<(f64, i32)> = (p.beats.iter())
        .filter_map(|b| match b.what {
            Sound::Note(pitch) => Some((b.at, up(pitch.round() as i32))),
            _ => None,
        })
        .collect();
    let at = notes.iter().map(|x| x.0).fold(0.0, f64::max);
    // (A hand is a hair early or late.)
    let last: Vec<i32> = (notes.iter().filter(|x| x.0 > at - 0.05))
        .map(|x| x.1)
        .collect();
    if heard && !(last.contains(&0) && last.iter().all(|up| matches!(up, 0 | 7))) {
        wrong.push(format!("the last blow is {last:?} over home"));
    }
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
        ("(free theme)", "theme", true, "not the page's"),
        (
            "(pulse wrist (free line))",
            "(pulse \"-x--\" (free line))",
            false,
            "strikes",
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

/// What is wrong with how a lament is bowed. Sighs are slurred, and weight,
/// finger and slide are turned, by a bow and by nobody else. The finger slides
/// only down, a fifth at the most, into a note under the same bow; while all of
/// the tune is there, in one bar of four to one of two; and once for long
/// wherever next to nobody is left, with nobody else in the way before the end.
fn ill_bowed(p: &Piece) -> Vec<String> {
    ill_bowed_by(p, is_bowed(bower(&p.page)))
}

/// What plays the bow's part, whatever name it goes by on the page.
fn bower(page: &str) -> Option<Instrument> {
    let song = crate::vau::song("page", page, books::shelf).unwrap();
    let bow = song.players.iter().find(|p| &*p.name == "bow");
    bow.map(|p| p.instrument)
}

fn is_cello(i: Option<Instrument>) -> bool {
    matches!(i, Some(Instrument::Sound(Voice::Cello)))
}

fn is_bowed(i: Option<Instrument>) -> bool {
    is_cello(i) || matches!(i, Some(Instrument::Sound(Voice::Viola | Voice::Violin)))
}

fn ill_bowed_by(p: &Piece, bowed: bool) -> Vec<String> {
    let a = asked(p);
    let song = crate::vau::song("page", &p.page, books::shelf).unwrap();
    let mut notes = Vec::new();
    let mut words = BTreeSet::new();
    let mut slides = Vec::new();
    let mut beside = Vec::new();
    let mut wrong = Vec::new();
    // (What a note says of itself stands on the note.)
    let all = song.music.events.iter();
    for e in all.flat_map(|e| std::iter::once(e.clone()).chain(turned::own(e))) {
        let (from, to) = (e.at.to_f64(), e.at.plus(e.len).unwrap().to_f64());
        match (e.part.as_deref(), &e.what) {
            (Some("bow"), What::Note { pitch, joined, .. }) => {
                notes.push((from, to, *pitch, *joined));
            }
            (Some("upper"), What::Note { .. }) => beside.push((from, to)),
            (Some("bow"), What::Turn { word, to, .. }) => {
                words.insert(word.to_string());
                let long = to.map_or(0.0, |(a, b)| a.max(b));
                if &**word == "slide" && long > 0.0 {
                    slides.push((from, long));
                }
            }
            (who, What::Turn { word, .. }) if &**word == "slide" => {
                wrong.push(format!("bar {:.2}: {who:?} slides", from + 1.0));
            }
            _ => {}
        }
    }
    notes.sort_by(|a, b| a.0.total_cmp(&b.0));
    let slurred = notes.iter().any(|n| n.3);
    if !bowed {
        if slurred || !words.is_empty() {
            wrong.push(format!("a guitar bows: {words:?}"));
        }
        return wrong;
    }
    if !slurred
        || !["bow-force", "vibrato", "slide"]
            .iter()
            .all(|w| words.contains(*w))
    {
        wrong.push(format!("a bow only turns {words:?}"));
    }
    let last = a.scenes.iter().rposition(|s| s.role == "full").unwrap();
    for (from, long) in &slides {
        let into = notes.iter().position(|n| (n.0 - from).abs() < 1e-6);
        let Some([before, note]) = into.and_then(|k| notes.get(k.checked_sub(1)?..=k)) else {
            wrong.push(format!("bar {:.2}: a slide into nothing", from + 1.0));
            continue;
        };
        let fall = before.2 - note.2;
        if !note.3 || before.1 < from - 1e-6 || !(0.5..=7.5).contains(&fall) {
            wrong.push(format!(
                "bar {:.2}: a slide over {fall} half steps",
                from + 1.0
            ));
        }
        let returns = a.scenes[last].from;
        if *long > 0.3 && (a.scenes[last - 1].from..returns).contains(from) {
            let under = |n: &(f64, f64)| n.0 < note.1 - 0.02 && n.1 > from + 0.02;
            if beside.iter().any(under) {
                wrong.push(format!("bar {:.2}: notes under the long sigh", from + 1.0));
            }
        }
    }
    for (k, s) in a.scenes.iter().enumerate() {
        let within = |t: f64| (s.from..a.end(s)).contains(&t);
        let here = || slides.iter().filter(|x| within(x.0));
        let long = here().filter(|x| x.1 > 0.3).count();
        let sighs = notes.iter().any(|n| within(n.0) && n.3);
        let share = here().count() as f64 / s.bars;
        if s.role != "close" && long != usize::from(s.role == "still" && sighs)
            || k == last && !(0.25..=0.5).contains(&share)
        {
            let bar = s.from + 1.0;
            wrong.push(format!(
                "bar {bar}: {long} long slides, in {share:.2} of its bars"
            ));
        }
    }
    wrong
}

/// Where the riff guitar has the tune over D5 (from which bar): one note of a torn
/// amp up there is an ice-pick. (A chord picked apart goes by there and is gone.)
fn squeals(p: &Piece) -> Option<f64> {
    let a = asked(p);
    let has_it = |s: &&Scene| {
        s.written.to_string().contains("(guitars") && !s.written.to_string().contains("(arp ")
    };
    let over = |b: &&Beat| b.who == "guitars" && matches!(b.what, Sound::Note(m) if m > 74.5);
    (a.scenes.iter().filter(has_it))
        .find_map(|s| a.within(s.from, a.end(s)).find(over).map(|b| b.at + 1.0))
}

/// The amp the riff guitar plays.
fn amp(p: &Piece) -> String {
    let mut words = (p
        .page
        .split(|c: char| c.is_whitespace() || "()".contains(c)))
    .filter(|w| !w.is_empty())
    .skip_while(|w| *w != "sound-of-guitars");
    words.nth(1).unwrap_or_default().to_owned()
}

/// Amps whose fast strokes ring open; the others are played under the palm, and may
/// have a tune up there in raw. (How low is low enough was heard, not measured: a
/// listener passed raw 16, 29 and 35 an octave down, though one line from 1.4 to
/// 3.2 kHz is only 6 to 10 dB under all the guitar there in its worst tenth.)
const OPEN: [&str; 3] = ["guitar", "scooped", "sludge"];

/// Where a palmed riff guitar has a note over D5 that is long enough to ring (the hand
/// lies by itself only on what is shorter than a fifth of a second) and no hand on it.
fn rings_open(p: &Piece) -> Option<f64> {
    let song = crate::vau::song("page", &p.page, books::shelf).unwrap();
    let bar = 240.0 / p.score.chart.bpm.get();
    let own = || (song.music.events.iter()).filter(|e| e.part.as_deref() == Some("guitars"));
    let hand = |t: f64| {
        own().any(|e| match &e.what {
            What::Turn { word, to, .. } if &**word == "palm" => {
                let (a, b) = (e.at.to_f64(), e.at.plus(e.len).unwrap().to_f64());
                (a - 1e-6..b + 1e-6).contains(&t) && to.is_some_and(|(x, y)| x.min(y) >= 0.5)
            }
            _ => false,
        })
    };
    own()
        .filter(|e| matches!(e.what, What::Note { pitch, .. } if pitch > 74.5))
        .map(|e| (e.at.to_f64(), e.len.to_f64()))
        .find(|(at, len)| len * bar >= 0.2 && !(hand(*at) && hand(at + 0.9 * len)))
        .map(|(at, _)| at + 1.0)
}

#[test]
fn no_riff_guitar_carries_a_tune_where_it_squeals() {
    let mut wrong = Vec::new();
    for style in ["atmospheric", "depressive"] {
        for n in FORTY {
            let p = styled("black metal", style, n).unwrap();
            wrong.extend(squeals(&p).map(|bar| format!("{style} {n}: bar {bar:.1}")));
        }
    }
    let (mut open, mut up, mut caught) = (0, 0, 0);
    for n in 0..42 {
        let p = styled("black metal", "raw", n).unwrap();
        let (amp, high) = (amp(&p), squeals(&p));
        if OPEN.contains(&&*amp) {
            open += 1;
            wrong.extend(high.map(|bar| format!("raw {n}, {amp}: bar {bar:.1}")));
            continue;
        }
        up += usize::from(high.is_some());
        let rings = rings_open(&p);
        wrong.extend(rings.map(|bar| format!("raw {n}, {amp}, no hand: bar {bar:.1}")));
        // (Planted: the hand comes off.)
        let off = (p.page).replacen("palm (shape 0.5)", "palm (shape 0)", 1);
        assert_ne!(off, p.page, "raw {n}");
        let off = piece_of("black metal", 0, off).unwrap();
        caught += usize::from(rings_open(&off).is_some());
    }
    assert!(wrong.is_empty(), "{}: {wrong:#?}", wrong.len());
    println!("{open} open, {up} up there under the palm, {caught} of them ring without it");
    assert!(open > 9 && up > 9 && caught > 2, "{open} {up} {caught}");
    // As it was: the tune where it is written.
    let page = page_as("black metal", "atmospheric", FORTY.start).unwrap();
    let was = page.replacen(
        "(pulse wrist (low (free theme)))",
        "(pulse wrist (free theme))",
        1,
    );
    assert_ne!(page, was);
    assert!(squeals(&piece_of("black metal", 0, was).unwrap()).is_some());
}

#[test]
fn a_lament_is_bowed_as_a_bow_would() {
    let pages = FORTY.map(|n| page_as("black metal", "depressive", n).unwrap());
    let pages: Vec<String> = pages.collect();
    let asked = |page: &str| ill_bowed(&piece_of("black metal", 0, page.into()).unwrap());
    let wrong: Vec<_> = pages
        .iter()
        .map(|p| asked(p))
        .filter(|w| !w.is_empty())
        .collect();
    assert!(wrong.is_empty(), "{wrong:#?}");
    let of_cellos = pages.iter().filter(|p| is_cello(bower(p)));
    let of_cellos: Vec<&String> = of_cellos.collect();
    let cellos = of_cellos.len();
    assert!((7..=20).contains(&cellos), "{cellos} cellos in forty songs");
    // (He is known by what he plays, by its name or by the name of his sound; and
    // with somebody else in his chair the same music is told to be no guitar's.)
    for (plays, bowed) in [("cello", true), ("viola", true), ("guitar", false)] {
        for page in [
            format!(
                "(song t (bpm 90) (key e minor) (players (bow {plays})) (section 1 full (bow (tune (1 4)))))"
            ),
            format!(
                "(phrase sound-of-bow ({plays})) (song t (bpm 90) (key e minor) (players (bow sound-of-bow)) (section 1 full (bow (tune (1 4)))))"
            ),
        ] {
            assert_eq!(is_bowed(bower(&page)), bowed, "{page}");
        }
    }
    let missing = ill_bowed_by(
        &piece_of("black metal", 0, of_cellos[0].clone()).unwrap(),
        false,
    );
    assert!(
        missing.iter().any(|w| w.contains("a guitar bows")),
        "{missing:?}"
    );
    // The tune upside down at the end, its marks where they were; and the other
    // one playing on under the long sigh.
    let home = "(rewrite theme (back-to motif))";
    for (was, is, said) in [
        (
            home,
            "(rewrite theme (back-to motif) turned-under)",
            "half steps",
        ),
        ("(out-of-its-way fingers)", "fingers", "under the long sigh"),
    ] {
        let page = of_cellos.iter().find(|p| p.contains(was));
        let found = asked(&page.unwrap().replacen(was, is, 1));
        assert!(found.iter().any(|w| w.contains(said)), "{was}: {found:?}");
    }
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
