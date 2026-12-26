//! What later work on the living songs has to keep: that they go on growing
//! where it is heard, and are whole songs while they do. Each law is asked of
//! forty songs, and of a page it was broken in on purpose.

use super::super::books::shelf;
use super::super::music::{Event, What};
use super::super::read::{Node, read};
use super::super::{Beat, Piece, as_written, piece_of, play, score};
use crate::pattern::time::Q;
use std::collections::BTreeMap;

/// The forty.
const SONGS: std::ops::Range<u64> = 80500..80540;

/// What a law says is wrong with a song, if anything is.
type Wrong = Option<String>;

/// The law holds in all forty; if it does not, every one that breaks it.
fn hold(law: impl Fn(&Piece) -> Wrong) {
    let wrong: Vec<String> = SONGS
        .filter_map(|n| {
            let p = super::super::piece("living", n).unwrap();
            law(&p).map(|w| format!("living {n}: {w}"))
        })
        .collect();
    assert!(
        wrong.is_empty(),
        "{} of 40:\n{}",
        wrong.len(),
        wrong.join("\n")
    );
}

/// A small living song that keeps every law here, and is broken by hand for
/// each to catch: whatever the book comes to write, this stays.
const WHOLE: &str = "(use \"rewriting\")
(phrase way (chords (1 4) (4 4)))
(phrase theme (tune (1 1) (2 1) (3 1) (4 1)))
(phrase rule (then (lifted 2) turned-round))
(song whole (bpm 120) (key d minor) (players (lead cello) (held pad))
(section 8 open 0.3 (over way) (lead (loop theme)))
(section 8 full 0.7 (over way) (rewrite theme rule) (held (loop way)) (lead (loop theme)))
(section 8 full 0.8 (over way) (rewrite theme rule) (held (loop way)) (lead (loop theme)))
(section 8 quiet 0.4 (over way) (rewrite theme rule) (held (loop way)) (lead (loop theme)))
(section 8 full 0.9 (over way) (rewrite theme rule) (held (loop way)) (lead (loop theme)))
(section 8 close 0.3 (over way) (rewrite theme rule) (lead (loop theme))))";

fn by_hand(page: String) -> Piece {
    piece_of("living", 0, page).unwrap_or_else(|e| panic!("{e}"))
}

/// The small song broken: the first of `what` is `other`.
fn broken(what: &str, other: &str) -> Piece {
    assert!(WHOLE.contains(what), "nothing to break");
    by_hand(WHOLE.replacen(what, other, 1))
}

#[test]
fn a_small_song_keeps_every_law_until_it_is_broken() {
    let p = by_hand(WHOLE.into());
    for law in [
        five_rewrites_are_heard,
        no_version_follows_itself,
        nothing_is_prepared,
        every_part_is_in_reach,
        it_ends_by_itself,
        nobody_is_named_and_silent,
    ] {
        assert_eq!(law(&p), None);
    }
}

/// The phrases as the page first says them.
fn phrases(p: &Piece) -> BTreeMap<String, Node> {
    (read("page", &p.page).unwrap().iter())
        .filter(|t| t.head() == Some("phrase"))
        .map(|t| match t.list().unwrap() {
            [_, name, body, ..] => (name.to_string(), body.clone()),
            other => panic!("not a phrase: {other:?}"),
        })
        .collect()
}

/// The expression at a place of a page put another way.
fn put(page: &str, (line, col): (u32, u32), other: &str) -> String {
    let before: usize = (page.split_inclusive('\n'))
        .take(line as usize - 1)
        .map(str::len)
        .sum();
    let from = before + col as usize - 1;
    let mut deep = 0;
    let len = page[from..]
        .find(|c| {
            deep += i32::from(c == '(') - i32::from(c == ')');
            deep == 0
        })
        .unwrap();
    format!("{}{other}{}", &page[..from], &page[from + len + 1..])
}

/// Every `(rewrite phrase edits...)` of a page made one that moves nothing.
fn idle(page: &str) -> String {
    let mut out = String::new();
    let mut left = page;
    while let Some(at) = left.find("(rewrite ") {
        let end = at + "(rewrite ".len();
        let name = left[end..].find(' ').unwrap();
        let whole = put(&left[at..], (1, 1), "");
        out += &format!("{}{} (lifted 0))", &left[..at], &left[at..end + name]);
        left = &left[left.len() - whole.len()..];
    }
    out + left
}

/// Who sounds what from one bar to another, before anyone's hands are in it:
/// not how hard, so that a tune said louder is not another tune.
fn heard(page: &str, from: f64, to: f64) -> Vec<(Q, String, String)> {
    let song = as_written("page", page, shelf).unwrap_or_else(|f| panic!("{f}"));
    let mut all: Vec<_> = (song.music.events.iter())
        .filter(|e| from <= e.at.to_f64() && e.at.to_f64() < to)
        .filter_map(|e| {
            let what = match &e.what {
                What::Note { pitch, .. } => format!("{pitch} for {:?}", e.len),
                What::Hit { drum, .. } => format!("{drum:?}"),
                What::Read(r) => format!("{:?}", r.reel.music),
                _ => return None,
            };
            Some((e.at, format!("{:?}", e.part), what))
        })
        .collect();
    all.sort();
    all
}

/// At least five rewrites are heard: with that one line editing nothing, and
/// the rest of the page as it is, something else sounds before its phrase is
/// rewritten again. (What a rule becomes is heard in what it is a rule for,
/// and is not counted.)
fn five_rewrites_are_heard(p: &Piece) -> Wrong {
    let end = p.score.chart.end.to_f64();
    let mut count = 0;
    for (k, v) in p.versions.iter().enumerate() {
        if count == 5 {
            return None;
        }
        // (Nor one said in a phrase that was itself rewritten: it is not on the
        // page to be taken out.)
        if v.text.starts_with("(then") || v.within.is_some() {
            continue;
        }
        let next = p.versions[k + 1..].iter().find(|o| o.phrase == v.phrase);
        let until = next.map_or(end, |o| o.from);
        let without = put(&p.page, v.by, &format!("(rewrite {} (then))", v.phrase));
        count += usize::from(heard(&p.page, v.from, until) != heard(&without, v.from, until));
    }
    (count < 5).then(|| format!("{count} of {} rewrites are heard", p.versions.len()))
}

#[test]
fn a_living_song_is_heard_to_change() {
    hold(five_rewrites_are_heard);
    let still = by_hand(idle(WHOLE));
    assert!(!still.versions.is_empty());
    assert_eq!(
        five_rewrites_are_heard(&still),
        Some(format!("0 of {} rewrites are heard", still.versions.len()))
    );
}

/// What a phrase becomes is never what it was.
fn no_version_follows_itself(p: &Piece) -> Wrong {
    let mut now: BTreeMap<String, String> = (phrases(p).into_iter())
        .map(|(name, body)| (name, body.to_string()))
        .collect();
    for v in &p.versions {
        let text = read("version", &v.text).unwrap().remove(0).to_string();
        if now.insert(v.phrase.clone(), text.clone()) == Some(text) {
            return Some(format!("bar {}: {} changes nothing", v.from + 1.0, v.said));
        }
    }
    None
}

#[test]
fn a_living_phrase_is_never_rewritten_to_what_it_was() {
    hold(no_version_follows_itself);
    let once = broken("(rewrite theme rule)", "(rewrite theme (then))");
    assert!(no_version_follows_itself(&once).is_some());
}

fn words(n: &Node, out: &mut Vec<String>) {
    out.extend(n.word().map(str::to_owned));
    for x in n.list().unwrap_or_default() {
        words(x, out);
    }
}

/// Nothing is prepared: the page has no second way of anything ready.
fn nothing_is_prepared(p: &Piece) -> Wrong {
    let mut all = Vec::new();
    for t in read("page", &p.page).unwrap() {
        words(&t, &mut all);
    }
    let other = all.iter().find(|w| w.starts_with("other-"));
    other.map(|w| format!("`{w}` is on the page"))
}

#[test]
fn a_living_page_has_nothing_ready_in_advance() {
    hold(nothing_is_prepared);
    let two = broken("(phrase ", "(phrase other-theme (tune 1))\n(phrase ");
    assert!(nothing_is_prepared(&two).is_some());
}

/// Nobody is given what they cannot reach, however far the rule has carried
/// it: no note is left out, and the tune is written where its player has it.
fn every_part_is_in_reach(p: &Piece) -> Wrong {
    // (A test has a process of its own: nobody else writes here.)
    play::REACHED.lock().unwrap().clear();
    let (_, said) = score("page", &p.page, shelf).unwrap();
    let parts = std::mem::take(&mut *play::REACHED.lock().unwrap());
    if let Some(s) = said.iter().find(|s| s.contains("could not play")) {
        return Some(s.clone());
    }
    if parts.is_empty() {
        return Some("nobody's reach is known".into());
    }
    let of = |(who, (lo, hi), _, line): &play::Written| {
        let out: Vec<f32> = (line.iter().map(|n| n.2))
            .filter(|n| !(lo..=hi).contains(&n))
            .collect();
        (!out.is_empty()).then(|| {
            format!(
                "{who} reaches {lo} to {hi}, and is given {} of {} notes outside it, {:?} first",
                out.len(),
                line.len(),
                out[0]
            )
        })
    };
    let all: Vec<String> = parts.iter().filter_map(of).collect();
    (!all.is_empty()).then(|| all.join("; "))
}

#[test]
fn a_living_tune_stays_where_it_can_be_played() {
    hold(every_part_is_in_reach);
    let up = "(high (high (high (high (loop theme)))))";
    let far = broken("(lead (loop theme))", &format!("(lead {up})"));
    assert!(every_part_is_in_reach(&far).is_some());
}

/// It is as long as a song is, and it is the song that ends: somebody still
/// plays in its last four bars, and nobody begins anything after them.
fn it_ends_by_itself(p: &Piece) -> Wrong {
    let end = p.score.chart.end.to_f64();
    let seconds = end * 240.0 / p.score.chart.bpm.get();
    if !(90.0..=225.0).contains(&seconds) {
        return Some(format!("{seconds:.0} s"));
    }
    let last = p.beats.last().map_or(0.0, |b| b.at);
    (last < end - 4.0 || last >= end).then(|| format!("last heard at bar {last:.1} of {end}"))
}

#[test]
fn a_living_song_comes_to_an_end_of_its_own() {
    hold(it_ends_by_itself);
    let last = WHOLE.rfind("(section ").unwrap();
    let short = by_hand(format!("{})", &WHOLE[..last]));
    assert!(it_ends_by_itself(&short).is_some());
    let trails = by_hand(format!(
        "{}(section 8 close 0.3 (lead (rest 32))))",
        &WHOLE[..last]
    ));
    let said = it_ends_by_itself(&trails).unwrap();
    assert!(said.starts_with("last heard"), "{said}");
}

/// Who has something to play in a line: not who is only sent out of it.
fn given(n: &Node, out: &mut Vec<String>) {
    if matches!(n.head(), Some("out" | "breath")) {
        return;
    }
    out.extend(n.word().map(str::to_owned));
    for x in n.list().unwrap_or_default() {
        given(x, out);
    }
}

/// Whoever a section gives a line to is heard in it.
fn nobody_is_named_and_silent(p: &Piece) -> Wrong {
    let trees = read("page", &p.page).unwrap();
    let song = trees.iter().find(|t| t.head() == Some("song")).unwrap();
    let song = song.list().unwrap();
    let players = song.iter().find(|l| l.head() == Some("players")).unwrap();
    let players: Vec<&str> = (players.list().unwrap().iter())
        .filter_map(Node::head)
        .collect();
    // (Noise swept up or down is heard, and is no beat.)
    let song = as_written("page", &p.page, shelf).unwrap();
    let sweeps: Vec<_> = (song.music.events.iter())
        .filter(|e| matches!(e.what, What::Sweep { .. }))
        .collect();
    let mut from = 0.0;
    for s in super::scenes(&p.page) {
        let l = s.list().unwrap();
        let to = from + l[1].to_string().parse::<f64>().unwrap();
        let mut named = Vec::new();
        for line in l[2..].iter().filter(|x| !super::edits(&x.to_string())) {
            given(line, &mut named);
        }
        for who in players.iter().filter(|w| named.iter().any(|n| n == *w)) {
            let heard = |b: &Beat| b.who == *who && from <= b.at && b.at < to;
            let swept = |e: &&Event| {
                let at = e.at.to_f64();
                e.part.as_deref() == Some(*who) && from <= at && at < to
            };
            if !p.beats.iter().any(heard) && !sweeps.iter().any(swept) {
                return Some(format!("bar {}: {who} is silent to bar {to}", from + 1.0));
            }
        }
        from = to;
    }
    let end = p.score.chart.end.to_f64();
    ((from - end).abs() > 1e-9).then(|| format!("sections of {from} bars in a song of {end}"))
}

#[test]
fn whoever_a_living_section_names_is_heard_in_it() {
    hold(nobody_is_named_and_silent);
    let mute = broken("(lead (loop theme))", "(lead (rest 32))");
    let said = nobody_is_named_and_silent(&mute).unwrap();
    assert!(said.contains("lead is silent"), "{said}");
    // Noise that sweeps is heard, and who is only sent out has no line; but
    // noise with nothing to do is caught as anyone is.
    let with = |line: &str| {
        let page = WHOLE.replacen("(held pad)", "(held pad) (wind noise)", 1);
        by_hand(page.replacen(
            "(lead (loop theme)))",
            &format!("(lead (loop theme)) {line})"),
            1,
        ))
    };
    let sweeping = with("(wind (last 4 (rise 4))) (out 1 held)");
    assert_eq!(nobody_is_named_and_silent(&sweeping), None);
    let said = nobody_is_named_and_silent(&with("(wind (rest 32))")).unwrap();
    assert!(said.contains("wind is silent"), "{said}");
}

#[test]
fn a_page_put_another_way_changes_only_there() {
    let text = "(song t\n  (a (b 1) (c 2))\n  (d))\n";
    assert_eq!(put(text, (2, 12), "x"), "(song t\n  (a (b 1) x)\n  (d))\n");
    assert_eq!(
        idle("(s (rewrite theme (lifted 2) rule) (lead theme))"),
        "(s (rewrite theme (lifted 0)) (lead theme))"
    );
}
