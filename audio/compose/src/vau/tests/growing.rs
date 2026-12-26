//! What songs that write themselves have to keep: that they go on growing
//! where it is heard, and are whole songs while they do. Each law is asked of
//! forty songs, and of a page it was broken in on purpose.

use super::super::books::shelf;
use super::super::eval::{Eval, Here, Names, R, Value, version_of};
use super::super::music::{Event, Pull, What};
use super::super::read::{Form, Node, read};
use super::super::{
    Beat, Piece, Sound, WORDS, as_written, piece_of, play, prims, score, song, sounds, styled,
};
use crate::pattern::time::Q;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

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
    let skip = if n.head() == Some("rewrite") { 2 } else { 0 };
    for x in n.list().unwrap_or_default().iter().skip(skip) {
        words(x, out);
    }
}

/// Nothing is prepared: the page has no second way of anything ready.
fn nothing_is_prepared(p: &Piece) -> Wrong {
    let mut pending = Vec::new();
    let mut left = phrases(p);
    if let Some(other) = left.keys().find(|w| w.starts_with("other-")) {
        return Some(format!("`{other}` is on the page"));
    }
    for t in read("page", &p.page).unwrap() {
        if t.head() == Some("song") {
            words(&t, &mut pending);
        }
    }
    // Rewriting a spare phrase does not count as playing it.
    while let Some(name) = pending.pop() {
        if name.starts_with("other-") {
            return Some(format!("`{name}` is on the page"));
        }
        if let Some(body) = left.remove(&name) {
            words(&body, &mut pending);
            // A player in a rewritten weave may be the first to name a
            // counter-subject. Follow only versions of reachable phrases.
            for v in p.versions.iter().filter(|v| v.phrase == name) {
                words(&read("version", &v.text).unwrap()[0], &mut pending);
            }
        }
    }
    left.keys()
        .next()
        .map(|w| format!("`{w}` prepared but never used"))
}

#[test]
fn a_living_page_has_nothing_ready_in_advance() {
    hold(nothing_is_prepared);
    let two = broken("(phrase ", "(phrase other-theme (tune 1))\n(phrase ");
    assert!(nothing_is_prepared(&two).is_some());
    let spare = broken("(phrase ", "(phrase spare (tune 1))\n(phrase ");
    assert!(nothing_is_prepared(&spare).is_some());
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
    println!(
        "REACH {:?}",
        parts
            .iter()
            .map(|(w, _, _, l)| (w, l.len()))
            .collect::<Vec<_>>()
    );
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
    // Sweeps and a deck playing a recorded tune need not leave any beats.
    let played = super::super::song("page", &p.page, shelf).unwrap();
    let sounds: Vec<_> = (played.music.events.iter())
        .filter(|e| matches!(e.what, What::Sweep { .. } | What::Read(_)))
        .collect();
    // Count the span actually played, including short metres and a slowing close.
    let mut spans = played
        .music
        .events
        .iter()
        .filter(|e| matches!(e.what, What::Section { .. }));
    let mut end = 0.0;
    for s in super::scenes(&p.page) {
        let Some(span) = spans.next() else {
            return Some("section not played".into());
        };
        let from = span.at.to_f64();
        let to = from + span.len.to_f64();
        let mut named = Vec::new();
        for line in s.lines.iter().filter(|x| !super::edits(&x.to_string())) {
            given(line, &mut named);
        }
        for who in players.iter().filter(|w| named.iter().any(|n| n == *w)) {
            let heard = |b: &Beat| b.who == *who && from <= b.at && b.at < to;
            let sounded = |e: &&Event| {
                let at = e.at.to_f64();
                e.part.as_deref() == Some(*who) && from <= at && at < to
            };
            if !p.beats.iter().any(heard) && !sounds.iter().any(sounded) {
                return Some(format!("bar {}: {who} is silent to bar {to}", from + 1.0));
            }
        }
        end = to;
    }
    let long = p.score.chart.end.to_f64();
    ((long - end).abs() > 1e-9).then(|| format!("sections of {end} bars in a song of {long}"))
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
fn a_deck_must_read_in_the_section_that_names_it() {
    let tape = "(deck (loop (reel 120 0.2 (lead theme))))";
    let page = WHOLE
        .replace("(held pad)", "(held pad) (deck tape-deck)")
        .replace(
            "(lead (loop theme))",
            &format!("(lead (loop theme)) {tape}"),
        );
    let playing = by_hand(page.clone());
    assert_eq!(nobody_is_named_and_silent(&playing), None);
    let idle = by_hand(page.replacen(tape, "(deck (rest 32))", 1));
    assert!(
        nobody_is_named_and_silent(&idle)
            .unwrap()
            .contains("deck is silent")
    );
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

// A second reading of the same page. No rewriting the page as text: a
// repeated section, even a rewritten section, must still have all its turns.
fn read_through(
    p: &Piece,
    page: &[Node],
    omit: Option<usize>,
    scenes: Option<&[Node]>,
) -> R<play::Song> {
    let mut ev = Eval::new(Box::new(shelf));
    ev.page = "page".into();
    let words = Here {
        names: Rc::default(),
        world: Rc::default(),
    };
    ev.learn(WORDS, &words)?;
    if let Some(k) = omit {
        words
            .names
            .set("leave-out".into(), Value::Num(Q::bars(k as i64)));
        // The next voice and the cast that hands it the subject are one
        // decision. Changing either alone can leave an empty cast.
        let v = &p.versions[k];
        if p.genre == "baroque"
            && matches!(v.phrase.as_str(), "cast" | "order")
            && let Some(j) = p.versions.iter().position(|w| {
                w.from == v.from
                    && w.phrase != v.phrase
                    && matches!(w.phrase.as_str(), "order" | "cast")
            })
        {
            words
                .names
                .set("leave-pair".into(), Value::Num(Q::bars(j as i64)));
        }
        words.names.set("keep-one".into(), Value::Prim(keep_one));
        words.names.set("section".into(), Value::Prim(section));
    } else if scenes.is_none() {
        words.names.set("tune".into(), Value::Prim(free_tune));
    }
    let here = Here {
        names: Names::under(&words.names),
        ..words
    };
    for n in page {
        if n.head() == Some("song")
            && let Some(lines) = scenes
        {
            let mut prefix = n.clone();
            prefix.form = Form::List(lines.to_vec().into());
            if omit.is_some() {
                mark(&mut prefix);
            }
            ev.eval(&prefix, &here)?;
        } else {
            ev.eval(n, &here)?;
        }
    }
    Ok(std::mem::take(&mut ev.song))
}

// Append a last edit to each rewrite, only where it is about to be done.
// A phrase that contains a section must not itself be changed by the test.
fn mark(n: &mut Node) {
    let head = n.head();
    if !matches!(head, Some("rewrite" | "song" | "until" | "at" | "every")) {
        return;
    }
    let mut l = n.list().unwrap().to_vec();
    if head == Some("rewrite") {
        let op = Node {
            at: n.at.clone(),
            form: Form::Word("keep-one".into()),
        };
        let mut args = vec![op, l[1].clone()];
        // With order held still, passed-on would drop the only singer
        // before the last edit could restore the cast. Defer that call.
        if l.len() == 3 && l[1].word() == Some("cast") && l[2].head() == Some("passed-on") {
            args.push(l.pop().unwrap());
        }
        l.push(Node {
            at: n.at.clone(),
            form: Form::List(args.into()),
        });
    } else {
        l.iter_mut().for_each(mark);
    }
    n.form = Form::List(l.into());
}

fn section(ev: &mut Eval, call: &Node, x: &[Node], here: &Here) -> R<Value> {
    let mut lines = x.to_vec();
    lines.iter_mut().for_each(mark);
    prims::named("section").unwrap()(ev, call, &lines, here)
}

fn keep_one(ev: &mut Eval, call: &Node, x: &[Node], here: &Here) -> R<Value> {
    let [name, deferred @ .., edited] = x else {
        return call.fault("expected a name and source");
    };
    let Some(Value::Num(k)) = here.names.get("leave-out") else {
        return call.fault("which edit?");
    };
    let at = ev.song.versions.len();
    let paired =
        matches!(here.names.get("leave-pair"), Some(Value::Num(n)) if n.floor() as usize == at);
    if paired || at == k.floor() as usize {
        let Some(Value::Phrase(old)) = name.word().and_then(|w| here.names.get(w)) else {
            return name.fault("not a phrase");
        };
        return Ok(Value::Code(old.0.clone()));
    }
    if let [edit] = deferred {
        return ev.eval(&prims::given_last(edit, edited.clone()), here);
    }
    ev.eval(edited, here)
}

// An until may take back a batch of edits if omitting one makes the
// next scene too long. The same index can then be a different edit.
fn left_out(p: &Piece, k: usize, other: &play::Song) -> bool {
    let v = &p.versions[k];
    other.versions.get(k).is_some_and(|w| {
        w.phrase == v.phrase
            && w.by == v.by
            && p.versions[..k]
                .iter()
                .rev()
                .find(|u| u.phrase == v.phrase)
                .is_none_or(|u| w.text == u.text)
    })
}

fn scene_ends(s: &play::Song) -> Vec<Q> {
    s.music
        .events
        .iter()
        .filter(|e| matches!(e.what, What::Section { .. }))
        .map(|e| e.at.plus(e.len).unwrap())
        .collect()
}

// A whole scene in three-four can end partway through a chart bar.
// Finish that bar in silence for the planner. No player's line is extended.
fn finish_bar(s: &mut play::Song) {
    let end = s.music.len.0;
    if end.den() != 1
        && let Some(last) = s
            .music
            .events
            .iter_mut()
            .rev()
            .find(|e| matches!(e.what, What::Section { .. }))
    {
        s.music.len.0 = Q::bars(end.floor() + 1);
        last.len = s.music.len.0.minus(last.at).unwrap();
    }
}

fn compare_scenes(mut a: play::Song, mut b: play::Song, count: usize) -> Option<bool> {
    for s in [&mut a, &mut b] {
        let end = *scene_ends(s).get(count.checked_sub(1)?)?;
        if end < s.music.len.0 {
            s.music = s.music.slice(Q::ZERO, end).ok()?;
        }
        finish_bar(s);
    }
    Some(play::score(&a).ok()?.0.parts() != play::score(&b).ok()?.0.parts())
}

// Several omissions can need the same original prefix. Keep its reading
// per song, distinguishing the ordinary and extended until below.
#[derive(Default)]
struct Originals {
    prefixes: BTreeMap<(usize, bool), play::Song>,
    whole: std::cell::OnceCell<play::Song>,
}

impl Originals {
    fn prefix(
        &mut self,
        p: &Piece,
        page: &[Node],
        lines: &[Node],
        extended: bool,
    ) -> R<play::Song> {
        let entry = self.prefixes.entry((lines.len(), extended));
        Ok(match entry {
            std::collections::btree_map::Entry::Occupied(e) => e.into_mut(),
            std::collections::btree_map::Entry::Vacant(e) => {
                e.insert(read_through(p, page, None, Some(lines))?)
            }
        }
        .clone())
    }
}

// Closing a shortened ritornello with its seventh and eighth bars can
// fail before we get a score. Stop both readings after the last scene
// both can play, never before the edit we mean to hear.
fn through_last_scene(
    p: &Piece,
    page: &[Node],
    k: usize,
    original: &mut Originals,
) -> Option<bool> {
    let song = page.iter().find(|n| n.head() == Some("song"))?.list()?;
    for end in (2..song.len()).rev() {
        let scene = &song[end - 1];
        if scene.word().is_none() && !matches!(scene.head(), Some("section" | "until")) {
            continue;
        }
        let Ok(written) = original.prefix(p, page, &song[..end], false) else {
            continue;
        };
        if written.versions.len() <= k || written.music.len.0.to_f64() <= p.versions[k].from {
            break;
        }
        let count = scene_ends(&written).len();
        if let Ok(other) = read_through(p, page, Some(k), Some(&song[..end]))
            && left_out(p, k, &other)
            && scene_ends(&other).len() == count
            && let Some(changed) = compare_scenes(written, other, count)
        {
            return Some(changed);
        }
        // A longer tutti may not fit before the until. Give BOTH readings
        // headroom, retaining the pass number, then stop at the original
        // number of whole scenes, not at the original number of bars.
        if scene.head() == Some("until")
            && let Some([_, limit, unit, ..]) = scene.list()
            && unit.word() == Some("bars")
            && let Form::Num(n, _) = limit.form
        {
            let mut lines = song[..end].to_vec();
            let mut args = scene.list()?.to_vec();
            let longer = n.plus(Q::bars(8)).ok()?;
            args[1].form = Form::Num(longer, longer.floor().to_string().into());
            lines[end - 1].form = Form::List(args.into());
            let a = original.prefix(p, page, &lines, true).ok()?;
            let b = read_through(p, page, Some(k), Some(&lines)).ok()?;
            if left_out(p, k, &b)
                && let Some(changed) = compare_scenes(a, b, count)
            {
                return Some(changed);
            }
        }
    }
    None
}

// Only for interdependent baroque lines with no playable alternative.
// Compare the first sounding of the new version with the last of the old
// one. A light alone, or a change in another player's part, is not enough.
fn heard_by_sight(p: &Piece, k: usize, original: &Originals) -> bool {
    let v = &p.versions[k];
    let old = p.versions[..k].iter().rposition(|u| u.phrase == v.phrase);
    let lights = |version: Option<usize>| {
        p.lit.iter().filter(move |l| {
            l.version == version.map(|i| i as u32)
                && l.to > l.from
                && (l.line, l.col)
                    == if version.is_some() {
                        (1, 1)
                    } else {
                        (v.line, v.col)
                    }
        })
    };
    let Some(now) = lights(Some(k)).find(|l| l.from >= v.from) else {
        return false;
    };
    let Some(was) = lights(old)
        .rev()
        .find(|l| l.from < v.from && l.who == now.who)
    else {
        return false;
    };
    let ticks = |x: f64| (x * 960.).round() as i64;
    if matches!(v.phrase.as_str(), "ground" | "way") {
        let s = original
            .whole
            .get_or_init(|| song("page", &p.page, shelf).unwrap());
        let chords = |l: &super::super::Lit| {
            s.music
                .events
                .iter()
                .filter_map(|e| {
                    let at = e.at.to_f64();
                    if let What::Stands(c) = e.what
                        && (l.from..l.to).contains(&at)
                    {
                        Some((ticks(at - l.from), c.root, c.tones))
                    } else {
                        None
                    }
                })
                .collect::<Vec<_>>()
        };
        let (a, b) = (chords(was), chords(now));
        !a.is_empty() && !b.is_empty() && a != b
    } else {
        let notes = |l: &super::super::Lit| {
            p.beats
                .iter()
                .filter_map(|b| {
                    if let Sound::Note(x) = b.what
                        && (l.from..l.to).contains(&b.at)
                        && l.who.as_ref().is_none_or(|w| *w == b.who)
                    {
                        Some((ticks(b.at - l.from), b.who.as_str(), x))
                    } else {
                        None
                    }
                })
                .collect::<Vec<_>>()
        };
        let (a, b) = (notes(was), notes(now));
        !a.is_empty() && !b.is_empty() && a != b
    }
}

// A rate can change the score even in a rest. Look only at the beats
// changed by this omission, not the entire span of a list of rates.
fn sway_over_a_note(p: &Piece, k: usize, written: &play::Song, other: &play::Song) -> bool {
    use crate::pattern::score::{Out, Part};

    let from = p.versions[k].from;
    let until = p.versions[k + 1..]
        .iter()
        .find(|v| v.phrase == p.versions[k].phrase)
        .map_or(f64::INFINITY, |v| v.from);
    let rates = |s: &play::Song| {
        s.music
            .events
            .iter()
            .filter_map(|e| {
                if let What::Sway { period, depth } = e.what
                    && let Some(who) = &e.part
                    && (from..until).contains(&e.at.to_f64())
                {
                    Some(((who.clone(), e.at, e.len), (period, depth)))
                } else {
                    None
                }
            })
            .collect::<BTreeMap<_, _>>()
    };
    let before = rates(other);
    // An answering growl may be the only player to sound the changed beat.
    rates(written).into_iter().any(|(beat, rate)| {
        if before.get(&beat) == Some(&rate) { return false; }
        let (who, at, len) = beat;
        let end = at.plus(len).unwrap();
        p.score.parts().iter().any(|(name, part)| {
            let Part::Wobble(w) = part else { return false };
            if *name != &*who { return false; }
            w.notes.iter().any(|n| {
                let a = at.max(n.at);
                let b = end.min(n.at.plus(n.len).unwrap());
                a < b && !matches!(&w.out, Out::Strip(s) if s.silent.iter().any(|cut| cut.from() <= a && b <= cut.to()))
            })
        })
    })
}

fn every_edit_is_heard(p: &Piece) -> Wrong {
    // The score in p is our reference for every omission. Parse and mark
    // the page once; only the evaluator's changing names need a fresh start.
    let page = read("page", &p.page).unwrap();
    let mut marked = page.clone();
    marked.iter_mut().for_each(mark);
    let mut original = Originals::default();
    let mut faults = Vec::new();
    for (k, v) in p.versions.iter().enumerate() {
        // In the fugue the subject and counter bring their ground with
        // them. Both voices are checked independently below: a silent
        // change to one of them still fails, as does a silent ground alone.
        if v.phrase == "ground"
            && p.genre == "baroque"
            && p.page.contains("(style fugue)")
            && p.versions.iter().any(|other| {
                other.from == v.from && matches!(other.phrase.as_str(), "subject" | "counter")
            })
        {
            continue;
        }
        let at = || format!("bar {} L{} {}", v.from + 1., v.by.0, v.said);
        let mut fallback = |reason: &str| {
            if !matches!(p.genre, "baroque" | "breakcore") {
                faults.push(format!("{}: {reason}", at()));
                return;
            }
            let heard = match through_last_scene(p, &page, k, &mut original) {
                Some(changed) => {
                    eprintln!(
                        "{} {k} through last scene: {} {changed}",
                        p.number, v.phrase
                    );
                    changed
                }
                // (Breakcore is not judged by sight: it has to be compared.)
                None if p.genre != "baroque" => {
                    faults.push(format!("{}: {reason}", at()));
                    return;
                }
                None => {
                    let changed = heard_by_sight(p, k, &original);
                    eprintln!("{} {k} judged by sight: {} {changed}", p.number, v.phrase);
                    changed
                }
            };
            if !heard {
                faults.push(format!("{} is not heard ({reason})", at()));
            }
        };
        let mut other = match read_through(p, &marked, Some(k), None) {
            Ok(s) if p.genre == "baroque" && !left_out(p, k, &s) => {
                fallback("omission missed");
                continue;
            }
            Ok(s) => s,
            Err(e) => {
                fallback(&format!("cannot isolate: {e}"));
                continue;
            }
        };
        // Omitting the rewrite of a final rise into a close leaves an
        // illegal last rise. Keep only the label needed by the planner;
        // the alternative still has to sound different, not just end sooner.
        let mut relabelled = false;
        if v.text.starts_with("(section ")
            && read("scene", &v.text).unwrap()[0]
                .list()
                .and_then(|l| l.get(2))
                .and_then(Node::word)
                == Some("close")
            && let Some(last) = other
                .music
                .events
                .iter_mut()
                .rfind(|e| matches!(e.what, What::Section { .. }))
            && last.at.to_f64() == v.from
            && let What::Section { role, .. } = &mut last.what
            && &**role == "rise"
        {
            *role = "close".into();
            relabelled = true;
        }
        if p.genre == "baroque" && other.music.len.0.den() != 1 {
            finish_bar(&mut other);
            relabelled = true;
        }
        let Ok((s, _)) = play::score(&other) else {
            fallback("cannot score without it");
            continue;
        };
        // Compare whole parts: editing sway changes the wobble's mouth
        // (periods and depth), not the notes it plays.
        if s.parts() == p.score.parts() && (relabelled || s.chart.end == p.score.chart.end) {
            faults.push(format!("{} is not heard", at()));
        } else if v.text.starts_with("(rates ") || (p.genre == "dubstep" && v.phrase == "sway") {
            let written = original
                .whole
                .get_or_init(|| song("page", &p.page, shelf).unwrap());
            if !sway_over_a_note(p, k, written, &other) {
                faults.push(format!("{} changes rates only in rests", at()));
            }
        }
    }
    if !faults.is_empty() {
        return Some(faults.join("; "));
    }
    (p.versions.len() < 5).then(|| format!("only {} edits", p.versions.len()))
}

/// Before the player settles notes onto chords. Explicit chord degrees keep
/// their meaning; only the default pull of a tune is turned off.
fn free_tune(ev: &mut Eval, call: &Node, x: &[Node], here: &Here) -> R<Value> {
    let mut value = prims::named("tune").unwrap()(ev, call, x, here)?;
    if let Value::Music(m) = &mut value {
        for e in &mut Rc::make_mut(m).events {
            if e.pull == Pull::Settles {
                e.pull = Pull::Free;
            }
        }
    }
    Ok(value)
}

fn contour(p: &Piece, who: &str) -> Wrong {
    let raw = read_through(p, &read("page", &p.page).unwrap(), None, None).unwrap();
    let bars = |beats: &[Beat]| {
        let mut out = BTreeMap::<i64, Vec<i32>>::new();
        for b in beats {
            if b.who == who
                && let Sound::Note(pitch) = b.what
            {
                let bar = (b.at / raw.meter.to_f64() + 1e-8).floor() as i64;
                out.entry(bar).or_default().push(pitch.round() as i32);
            }
        }
        if p.genre == "black metal" && who == "guitars" {
            out.values_mut().for_each(Vec::dedup);
        }
        out
    };
    let written = bars(&sounds(&raw).unwrap());
    let played = bars(&p.beats);
    let shape = |a: &[i32]| a.windows(2).map(|w| w[1].cmp(&w[0])).collect::<Vec<_>>();
    for k in written.keys().chain(played.keys()) {
        let a = written.get(k).map_or(&[][..], Vec::as_slice);
        let b = played.get(k).map_or(&[][..], Vec::as_slice);
        if a.len() != b.len() || shape(a) != shape(b) {
            return Some(format!("bar {}: {who} {a:?} became {b:?}", k + 1));
        }
    }
    None
}

/// The share after one minute. Count attacks, not lines. A note's source,
/// or the player's call which gave it the note, may have been rewritten.
/// A stroke on a tape comes from the read head covering it.
fn after_one_minute(p: &Piece, played: &play::Song) -> (usize, usize, usize, usize) {
    let mut by = 0;
    let mut line = 0;
    let mut either = 0;
    let mut total = 0;
    let mut attacks = BTreeMap::new();
    let mut reads = Vec::new();
    for e in &played.music.events {
        let Some(who) = e.part.as_deref() else {
            continue;
        };
        let at = e.at.to_f64();
        match e.what {
            What::Read(_) => reads.push((who, at, at + e.len.to_f64(), e)),
            What::Hit { .. } | What::Note { .. } => attacks
                .entry((who, at.to_bits()))
                .or_insert_with(Vec::new)
                .push(e),
            _ => (),
        }
    }
    for b in p
        .beats
        .iter()
        .filter(|b| b.at * 240. >= 60. * p.score.chart.bpm.get())
    {
        total += 1;
        let event = attacks
            .get_mut(&(b.who.as_str(), b.at.to_bits()))
            .and_then(Vec::pop)
            .or_else(|| {
                reads
                    .iter()
                    .find(|(who, a, z, _)| *who == b.who && *a <= b.at && b.at < *z)
                    .map(|r| r.3)
            });
        if let Some(e) = event {
            let direct = version_of(&e.by).is_some();
            let call = e.line.as_ref().and_then(version_of).is_some();
            by += usize::from(direct);
            line += usize::from(call);
            either += usize::from(direct || call);
        }
    }
    (by, line, either, total)
}

fn mostly_rewritten(p: &Piece) -> Wrong {
    let s = song("page", &p.page, shelf).unwrap();
    let (by, line, either, total) = after_one_minute(p, &s);
    (2 * either <= total)
        .then(|| format!("after 1:00 {either}/{total} rewritten ({by} directly, {line} by line)"))
}

#[derive(Clone, Copy)]
struct Call {
    plain: bool,
    first_break: bool,
}

/// The calls of a phrase (including in scenes rewritten at play time).
/// Looking at the call rather than the scene lets us follow, for example,
/// the subject passed between players in a rewritten weave.
fn calls(n: &Node, phrase: &str, player: &str, plain: bool, out: &mut BTreeMap<(u32, u32), Call>) {
    let site = (n.at.line, n.at.col);
    let arg = |k: usize| n.list()?.get(k)?.word();
    let first_break = phrase == "break" && n.word() == Some("first-break");
    if n.word() == Some(phrase) || first_break {
        out.insert(site, Call { plain, first_break });
    }
    // These words read SOURCE rather than evaluating their argument. Their
    // own light is the span of the music actually given to the player.
    match (phrase, n.head()) {
        ("front", Some("pulse")) if arg(1) == Some(phrase) => {
            out.insert(
                site,
                Call {
                    plain: true,
                    first_break: false,
                },
            );
            return;
        }
        ("theme", Some("pulse"))
            if player.split('|').any(|w| w == "guitars")
                && arg(1) == Some("wrist")
                && n.list().and_then(|l| l.get(2)).is_some_and(|m| {
                    matches!(
                        m.to_string().as_str(),
                        "(free theme)" | "(low (free theme))"
                    )
                }) =>
        {
            out.insert(
                site,
                Call {
                    plain: true,
                    first_break: false,
                },
            );
            return;
        }
        ("riff", Some("bass-of" | "on-roots"))
            if n.list().and_then(|l| l.last()).and_then(Node::word) == Some(phrase) =>
        {
            out.insert(
                site,
                Call {
                    plain,
                    first_break: false,
                },
            );
            return;
        }
        ("theme", Some("spliced")) | ("break", Some("only-cut" | "by-turns"))
            if arg(1) == Some(phrase) || arg(2) == Some(phrase) =>
        {
            out.insert(
                site,
                Call {
                    plain: false,
                    first_break: false,
                },
            );
            return;
        }
        _ => (),
    }
    let plain = match n.head() {
        Some(
            "free" | "loop" | "low" | "high" | "far" | "with" | "enters" | "dark" | "loud" | "bend"
            | "wobbled",
        ) => plain,
        Some("seq") if n.list().is_some_and(|l| l.len() == 2) => plain,
        Some("phrase") => phrase == "riff" && arg(1) == Some("wall"),
        Some(h) => player.split('|').any(|w| w == h),
        None => false,
    };
    for x in n.list().unwrap_or_default() {
        calls(x, phrase, player, plain, out);
    }
}

/// Each flight quotes two bars, then spins its figure once per bar.
/// Compare its first saying, not how far it travels or in which key.
fn solo_figures(p: &Piece, meter: f64) -> Wrong {
    let mut previous = None;
    let mut solos = 0;
    for v in p.versions.iter().filter(|v| v.phrase == "flight") {
        let start = v.from + 2. * meter;
        let mut figure: Vec<_> = p
            .beats
            .iter()
            .filter_map(|b| {
                if b.who == "solo"
                    && (start..start + meter).contains(&b.at)
                    && let Sound::Note(x) = b.what
                {
                    Some((((b.at - start) * 960.).round() as i64, x.round() as i32))
                } else {
                    None
                }
            })
            .collect();
        let at = || format!("bar {} L{}", (start / meter).round() + 1., v.by.0);
        let Some(&(_, first)) = figure.first() else {
            return Some(format!("{}: no solo figure", at()));
        };
        for (_, note) in &mut figure {
            *note -= first;
        }
        if previous.as_ref() == Some(&figure) {
            return Some(format!("{}: repeated solo figure", at()));
        }
        previous = Some(figure);
        solos += 1;
    }
    (solos < 2).then(|| format!("only {solos} solo figures"))
}

#[test]
fn moving_the_solo_up_an_octave_does_not_make_a_new_figure() {
    let page = r#"(use "rewriting")
    (phrase flight (tune (-6 1) (-5 1) (-4 1) (-3 1)))
    (phrase passage (section 4 quiet (solo (loop (free flight)))))
    (song t (bpm 120) (key d minor) (players (solo cello))
      (rewrite flight turned-round) passage
      (rewrite flight (moved-by 7)) passage)"#;
    assert!(
        solo_figures(&by_hand(page.into()), 1.)
            .unwrap()
            .contains("repeated")
    );
    assert_eq!(
        solo_figures(&by_hand(page.replace("(moved-by 7)", "turned-round")), 1.),
        None
    );
}

/// After a whole ritornello, the concerto may repeat bars 1–2 and 7–8
/// without the middle, then add its own cadence. Compare seated attacks,
/// not the names of the edits. The last pair marks the end of the call.
fn short_ritornello(home: &[(i64, i32)], close: &[(i64, i32)], bar: i64, key: i32) -> bool {
    let Some((end, body)) = home.split_last() else {
        return false;
    };
    let Some((_, notes)) = close.split_last() else {
        return false;
    };
    if end.0 != 8 * bar || notes.is_empty() {
        return false;
    }
    let kept = body.iter().filter_map(|&(t, pitch)| {
        if t < 2 * bar {
            Some((t, pitch))
        } else if t >= 6 * bar {
            Some((t - 4 * bar, pitch))
        } else {
            None
        }
    });
    let boundary = notes.partition_point(|n| n.0 < 4 * bar);
    kept.eq(notes[..boundary].iter().copied())
        && (boundary == notes.len() || (notes.last().unwrap().1 - key).rem_euclid(12) == 0)
}

#[test]
fn the_concerto_may_leave_out_the_middle_but_not_move_the_tail() {
    let home = [
        (0, 2),
        (1, 4),
        (2, 6),
        (4, 9),
        (6, 7),
        (7, 2),
        (8, i32::MIN),
    ];
    let mut close = [
        (0, 2),
        (1, 4),
        (2, 7),
        (3, 2),
        (4, 9),
        (5, 2),
        (6, i32::MIN),
    ];
    assert!(short_ritornello(&home, &close, 1, 2));
    close[2].1 += 7;
    close[3].1 += 7;
    assert!(!short_ritornello(&home, &close, 1, 2));
}

/// The last guitar stroke, not an arpeggio or three separate notes.
fn tonic_blow(strokes: &[(f64, i32)], key: i32) -> bool {
    let &[(a, low), (b, fifth), (c, high)] = strokes else {
        return false;
    };
    a == b && b == c && (low - key).rem_euclid(12) == 0 && fifth == low + 7 && high == low + 12
}

#[test]
fn only_one_tonic_power_chord_may_end_the_riff() {
    let mut chord = [(4., 37), (4., 44), (4., 49)];
    assert!(tonic_blow(&chord, 1));
    assert!(!tonic_blow(&chord, 2));
    chord[1].0 = 4.5;
    assert!(!tonic_blow(&chord, 1));
}

/// Follow both the written states (A B A C A is fine; A B A B isn't)
/// and what the player actually gives us, once per sounding call.
fn journey(p: &Piece, phrase: &str, player: &str) -> Wrong {
    let first = phrases(p);
    let Some(body) = first.get(phrase) else {
        return Some(format!("no {phrase}"));
    };
    let resolve = |mut text: String| {
        for _ in 0..first.len() {
            let Some(n) = first.get(&text) else { break };
            text = n.to_string();
        }
        text
    };
    let seed = resolve(body.to_string());
    let song = song("page", &p.page, shelf).unwrap();
    let bar = |at: f64| (at / song.meter.to_f64() + 1e-8).floor() as usize + 1;
    let late = song.music.len.0.to_f64() * 2. / 3.;
    let mut sites = BTreeMap::new();
    for n in read("page", &p.page).unwrap() {
        calls(&n, phrase, player, false, sites.entry(None).or_default());
    }
    let mut changes = Vec::new();
    let mut seen = BTreeSet::new();
    for (i, v) in p.versions.iter().enumerate() {
        let n = &read("v", &v.text).unwrap()[0];
        calls(
            n,
            phrase,
            player,
            false,
            sites.entry(Some(i as u32)).or_default(),
        );
        if v.phrase == phrase {
            let state = resolve(n.to_string());
            if phrase != "subject" && state != seed && !seen.insert(state.clone()) {
                return Some(format!(
                    "bar {} L{}: {phrase} repeats a departure",
                    bar(v.from),
                    v.by.0
                ));
            }
            changes.push((v.from, state));
        }
    }
    if p.genre == "living"
        && let Some(((_, last), earlier)) = changes.split_last()
        && (last != &seed || earlier.iter().any(|(_, v)| v == &seed))
    {
        return Some(format!("{phrase} must come home once, at its last change"));
    }
    let concerto =
        phrase == "ritornello" && p.genre == "baroque" && p.page.contains("(style concerto)");
    if concerto && let Some(fault) = solo_figures(p, song.meter.to_f64()) {
        return Some(fault);
    }
    let required = if concerto { 1 } else { 2 };
    let entry = matches!(phrase, "subject" | "ritornello");
    let mut entering: BTreeSet<_> = first
        .get("order")
        .and_then(Node::list)
        .unwrap_or_default()
        .iter()
        .skip(1)
        .filter_map(Node::word)
        .collect();
    let mut subject_states = BTreeSet::new();
    let mut checked = BTreeSet::new();
    let mut opening: Option<Vec<(i64, i32)>> = None;
    let mut span = 0.;
    let mut heard = BTreeSet::new();
    let mut away = BTreeSet::new();
    let handoff = p.genre == "dungeon synth" && phrase == "theme" && player == "lead|second";
    let picked = phrase == "theme" && player.split('|').any(|w| w == "guitars");
    let depressive = picked && p.genre == "black metal" && p.page.contains("(style depressive)");
    let mut first_singer = None;
    let mut first_chords = Vec::new();
    let mut coda = None;
    let mut back = false;
    let mut kit_until = 0.;
    for l in &p.lit {
        let Some(who) = l
            .who
            .as_deref()
            .filter(|who| player.split('|').any(|w| w == *who))
        else {
            continue;
        };
        let Some(call) = sites.get(&l.version).and_then(|m| m.get(&(l.line, l.col))) else {
            continue;
        };
        let start = p.beats.partition_point(|b| b.at < l.from);
        // The cut deck and the uncut kit may be heard together. Follow each
        // player's strokes separately: one does not replace the other.
        let mut notes: Vec<_> = p.beats[start..]
            .iter()
            .take_while(|b| b.at < l.to)
            .filter_map(|b| {
                if phrase == "break" && b.who == who {
                    let stroke = match b.what {
                        Sound::Kick => 0,
                        Sound::Snare => 1,
                        Sound::Drum => 2,
                        Sound::Note(_) => return None,
                    };
                    Some((((b.at - l.from) * 960.).round() as i64, stroke))
                } else if phrase != "break"
                    && b.who == who
                    && let Sound::Note(x) = b.what
                {
                    let at = if entry || phrase == "front" {
                        ((b.at - l.from) * 960.).round() as i64
                    } else {
                        0
                    };
                    let pitch = if phrase == "front" {
                        0
                    } else {
                        x.round() as i32
                    };
                    Some((at, pitch))
                } else {
                    None
                }
            })
            .collect();
        if notes.is_empty() {
            continue;
        }
        // The wrist strikes one note many times. A single changed stroke
        // inside a run makes two extra turns, not a different picking rate.
        // War's front is a rhythm: the saw strikes a chord as one blow.
        if picked || phrase == "front" {
            notes.dedup();
        }
        // A subject can be handed to another desk. Move a whole entry,
        // never individual notes, and retain its rhythm and last release.
        if entry {
            let octave = notes[0].1.div_euclid(12) * 12;
            for (_, pitch) in &mut notes {
                *pitch -= octave;
            }
            notes.push((((l.to - l.from) * 960.).round() as i64, i32::MIN));
        }
        let k = changes.partition_point(|(at, _)| *at <= l.from);
        if phrase == "subject" && checked.insert(k) {
            // During the exposition everyone gets the subject or answer
            // once. After it distinguish key, transformation and singer.
            let opening_voice = entering.remove(who);
            if !opening_voice && k > 0 && changes[k - 1].1 != seed {
                let state = &changes[k - 1].1;
                let n = &read("subject", state).unwrap()[0];
                let abroad = n.head() == Some("with")
                    && n.list()
                        .and_then(|l| l.last())
                        .is_some_and(|t| t.to_string() == seed);
                let company = if abroad {
                    p.versions
                        .iter()
                        .rev()
                        .find(|v| v.phrase == "cast" && v.from <= l.from)
                        .map(|v| &v.text)
                } else {
                    None
                };
                if !subject_states.insert((who, state.clone(), company)) {
                    return Some(format!(
                        "bar {} L{}: {who} repeats a departure of the subject",
                        bar(l.from),
                        l.line
                    ));
                }
            }
        }
        // A thall riff can keep its pitches over different chords. Compare
        // the actual chord changes in the statement, not the name of way.
        let mut chords = Vec::new();
        if p.genre == "thall" && phrase == "riff" {
            for e in &song.music.events {
                let at = e.at.to_f64();
                if let What::Stands(c) = e.what
                    && at >= l.from
                    && at < l.to
                {
                    chords.push((((at - l.from) * 960.).round() as i64, c.root, c.tones));
                }
            }
            chords.sort_unstable();
        }
        if k == 0 && call.plain {
            // A breath can silence the last note without shortening the
            // call. Before the first rewrite, let a plain repeat finish it.
            if opening.as_ref().is_none_or(|head| {
                // Depressive can open with half a statement on guitar,
                // then give the whole unedited tune to a lower bow.
                phrase == "theme"
                    && notes.len() > head.len()
                    && (notes.starts_with(head)
                        || (depressive
                            && who == "bow"
                            && first_singer == Some("guitars")
                            && notes.iter().zip(head).all(|(n, h)| n.1 == h.1 - 12)))
            }) {
                first_chords = chords;
                opening = Some(notes);
                first_singer = Some(who);
                span = l.to - l.from;
            }
            continue;
        }
        let Some(home) = &mut opening else { continue };
        if k == 0 {
            continue;
        }
        // A four-bar opening may introduce only half the tune. Only a
        // statement of the seed itself may complete that opening for us.
        let seed_call = changes[k - 1].1 == seed || call.first_break;
        let completes =
            !entry && seed_call && l.to - l.from > span + 1e-6 && notes.starts_with(home);
        let shift = notes[0].1 - home[0].1;
        let octave = shift.abs() == 12
            && notes.len() == home.len()
            && notes
                .iter()
                .zip(home.iter())
                .all(|(n, h)| n.1 - h.1 == shift);
        let handed_on = octave
            && ((handoff && Some(who) != first_singer)
                || (depressive && who == "guitars" && shift == -12));
        if (notes == *home || completes || handed_on)
            && chords == first_chords
            && (!matches!(phrase, "front" | "break") || seed_call)
        {
            if l.from >= late && away.len() >= required {
                // An earlier refrain is not the last return. Only what
                // follows the last complete statement has to be a coda.
                coda = None;
                back = true;
                if phrase == "break" && who == "drums" {
                    kit_until = l.to;
                }
                if completes {
                    *home = notes;
                    span = l.to - l.from;
                }
            }
        } else if back && !(phrase == "break" && who == "deck" && l.from < kit_until) {
            // After home, a second voice can keep the octave doubling alone.
            // An echo neither establishes home nor erases an earlier fault.
            if octave
                && seed_call
                && phrase == "theme"
                && matches!(p.genre, "black metal" | "dungeon synth")
            {
                continue;
            }
            if concerto
                && l.to >= song.music.len.0.to_f64() - 1e-6
                && short_ritornello(
                    home,
                    &notes,
                    (song.meter.to_f64() * 960.).round() as i64,
                    song.key,
                )
            {
                continue;
            }
            // On the last blow the fifth and octave reinforce one note.
            if matches!(p.genre, "thall" | "black metal") && who == "guitars" && notes.len() >= 3 {
                let mut last = p.beats[start..]
                    .iter()
                    .rev()
                    .filter_map(|b| {
                        if b.who == who
                            && let Sound::Note(x) = b.what
                        {
                            Some((b.at, x.round() as i32))
                        } else {
                            None
                        }
                    })
                    .peekable();
                if let Some(&(at, _)) = last.peek()
                    && at < l.to
                {
                    let mut blow: Vec<_> = last.take_while(|n| n.0 == at).collect();
                    blow.reverse();
                    if tonic_blow(&blow, song.key) {
                        notes.truncate(notes.len() - 2);
                    }
                }
            }
            // Only the final sounding note may turn to the tonic. It
            // replaces a note; it cannot be appended to a complete tune.
            let mut rest = home.iter();
            let thinned = notes.iter().enumerate().all(|(i, n)| {
                if i + 1 == notes.len()
                    && !matches!(phrase, "front" | "break")
                    && (n.1 - song.key).rem_euclid(12) == 0
                {
                    rest.next().is_some()
                } else {
                    rest.any(|x| x == n)
                }
            });
            if entry || !thinned {
                coda.get_or_insert_with(|| {
                    format!(
                        "bar {} L{}: new {phrase} after its return by {who}",
                        bar(l.from),
                        l.line
                    )
                });
            }
        } else if !seed_call
            && (!concerto || changes[k - 1].1.starts_with("(with (key "))
            && heard.insert(k)
        {
            away.insert(notes);
        }
    }
    if coda.is_some() {
        return coda;
    }
    if opening.is_none() {
        return Some(format!(
            "{player} never says {phrase} plainly before it changes"
        ));
    }
    if away.len() < required {
        return Some(format!(
            "{phrase}: only {} different departures heard",
            away.len()
        ));
    }
    (!back).then(|| format!("{phrase}: {player} never comes home from bar {}", bar(late)))
}

#[test]
fn a_silent_rise_cannot_become_an_audible_close_by_name_alone() {
    // A sounding rise swells before scoring, so even an unchanged tune
    // would sound different. Use a rest to isolate the label.
    let page = WHOLE
        .replace(
            "(use \"rewriting\")",
            "(use \"forms\") (phrase last-scene (section 8 rise 0.3 (lead (rest 32))))",
        )
        .replace(
            "(section 8 close 0.3 (over way) (rewrite theme rule) (lead (loop theme)))",
            "(rewrite last-scene (as-a close)) last-scene",
        );
    let still = by_hand(page.clone());
    assert!(
        every_edit_is_heard(&still)
            .unwrap()
            .contains("is not heard")
    );
    let changed =
        by_hand(page.replace("(as-a close)", "(as-a close) (joined-by (held (loop way)))"));
    assert_eq!(every_edit_is_heard(&changed), None);
}

#[test]
fn one_edit_of_many_can_be_silent() {
    let still = broken("(rewrite theme rule)", "(rewrite theme (then))");
    assert!(every_edit_is_heard(&still).unwrap().contains("not heard"));
    let page = "(use \"rewriting\") (phrase theme (tune (1 1) (2 1) (3 1) (4 1)))
    (phrase verse (section 8 full (lead (loop (free theme))) (every 2 (rewrite theme turned-round))))
    (song t (bpm 120) (key d minor) (players (lead cello)) verse (rewrite verse as-written) verse)";
    let p = by_hand(page.replace("(rewrite verse as-written)", ""));
    assert_eq!(p.versions.len(), 6);
    assert_eq!(every_edit_is_heard(&p), None);
    let p = by_hand(page.into());
    assert!(every_edit_is_heard(&p).unwrap().contains("rewrite verse"));
}

#[test]
fn neither_a_shorter_reading_nor_a_light_excuses_a_silent_edit() {
    let page = r#"(use "rewriting")
    (phrase theme (tune (1 1) (2 1) (3 1) (4 1)))
    (phrase verse (section 4 full (lead (loop (free theme)))))
    (song t (bpm 120) (key d minor) (players (lead cello))
        verse (rewrite theme turned-round) verse (rewrite theme turned-round) verse
        (section 4 close (lead (loop (free theme)))))"#;
    let piece =
        |edit: &str| piece_of("baroque", 0, page.replace("turned-round) verse\n", edit)).unwrap();
    for (p, changed) in [
        (piece("turned-round) verse\n"), true),
        (piece("(then)) verse\n"), false),
    ] {
        let mut original = Originals::default();
        let page = read("page", &p.page).unwrap();
        assert_eq!(
            through_last_scene(&p, &page, 1, &mut original),
            Some(changed)
        );
        assert_eq!(heard_by_sight(&p, 1, &original), changed);
    }
}

#[test]
fn the_ground_cannot_change_silently_on_its_own() {
    let page = WHOLE
        .replace("(song whole", "(song whole (style fugue)")
        .replace("theme", "subject")
        .replace("(held (loop way))", "")
        .replace("way", "ground")
        .replace("(loop subject)", "(loop (free subject))");
    let change = "(rewrite ground (back-to (chords (6 4) (2 4))))";
    let check = |what: &str| {
        let song = page.replacen("(rewrite subject rule)", what, 1);
        every_edit_is_heard(&piece_of("baroque", 0, song).unwrap())
    };
    assert_eq!(check(&format!("{change} (rewrite subject rule)")), None);
    assert!(check(change).unwrap().contains("is not heard"));
}

#[test]
fn a_tune_can_be_lost_to_its_chords() {
    let p = broken("(1 1) (2 1)", "(2 1) (2 1)");
    assert!(contour(&p, "lead").unwrap().contains("bar 1:"));
    let free = by_hand(p.page.replace("(loop theme)", "(loop (free theme))"));
    assert_eq!(contour(&free, "lead"), None);
}

#[test]
fn going_home_is_not_going_back_and_forth() {
    let page = "(use \"rewriting\") (phrase seed-line (tune (1 1) (2 1) (3 1) (4 1))) (phrase theme seed-line)
    (phrase verse (section 8 full (lead (loop (free theme)))))
    (song t (bpm 120) (key d minor) (players (lead cello)) verse
      (rewrite theme (back-to seed-line) turned-round) verse
      (rewrite theme as-written) verse)";
    let check = |page: String| journey(&piece_of("trap", 0, page).unwrap(), "theme", "lead");
    assert!(check(page.into()).unwrap().contains("only 1"));
    let refrain = page.replace("as-written)","as-written) verse (rewrite theme (back-to seed-line) (lifted 2)) verse (rewrite theme (back-to seed-line))");
    assert_eq!(check(refrain.clone()), None);
    assert!(
        check(refrain.replace("(lifted 2)", "turned-round"))
            .unwrap()
            .contains("repeats")
    );
    assert!(
        check(refrain.replacen("verse\n      (rewrite", "\n      (rewrite", 1))
            .unwrap()
            .contains("plainly")
    );
    let coda = |t: &str| {
        refrain.replace(
            "verse)",
            &format!("verse (rewrite theme (back-to (tune {t}))) verse)"),
        )
    };
    assert_eq!(check(coda("(1 2) (3 2)")), None);
    assert!(
        check(coda("(1 2) (5 2)"))
            .unwrap()
            .contains("after its return")
    );
    assert_eq!(check(coda("(1 1) (3 1) (8 2)")), None);
    assert!(
        check(coda("(1 1) (7 1) (8 2)"))
            .unwrap()
            .contains("after its return")
    );
    let short = refrain
        .replace("(1 1) (2 1) (3 1) (4 1)", "(1 2) (2 2) (3 2) (4 2)")
        .replacen(
            "verse\n      (rewrite",
            "(section 1 open (lead (free theme)))\n      (rewrite",
            1,
        );
    assert_eq!(check(short), None);
    let breath = refrain.replacen(
        "verse\n      (rewrite",
        "(section 1 open (lead (free theme)) (breath 1)) verse\n      (rewrite",
        1,
    );
    assert_eq!(check(breath.clone()), None);
    let wrong = breath.replace(
        "(back-to seed-line)) verse)",
        "(back-to (tune (1 1) (2 1) (3 1) (5 1)))) verse)",
    );
    assert!(check(wrong).is_some());
    let late = refrain.replace("verse)", "verse (section 24 close (lead (hold 1))))");
    assert!(check(late).unwrap().contains("never comes home"));
    let handed_on = refrain
        .replace("(song t", "(song t (style procession)")
        .replace(
            "(players (lead cello))",
            "(players (lead cello) (second cello))",
        )
        .replace(
            "verse)",
            "(section 8 full (second (loop (low (free theme))))))",
        );
    let march = |page: String| {
        journey(
            &piece_of("dungeon synth", 0, page).unwrap(),
            "theme",
            "lead|second",
        )
    };
    assert_eq!(march(handed_on.clone()), None);
    let crypt = handed_on.replace("(style procession)", "(style crypt)");
    assert_eq!(march(crypt.clone()), None);
    assert!(march(crypt.replace("(second (loop", "(lead (loop")).is_some());
    // The opening is sung by the second, not the lead in the next room.
    let from_far = refrain
        .replace("(song t", "(song t (style crypt)")
        .replace(
            "(players (lead cello))",
            "(players (lead cello) (second cello))",
        )
        .replacen(
            "verse\n      (rewrite",
            "(section 8 open (second (far (seq (loop (low (free theme)))))))\n      (rewrite",
            1,
        );
    assert_eq!(march(from_far), None);
    let fugue = refrain
        .replace("theme", "subject")
        .replace("lead", "treble");
    assert_eq!(
        journey(
            &piece_of("baroque", 0, fugue.clone()).unwrap(),
            "subject",
            "treble"
        ),
        None
    );
    let last = |what: &str| {
        let page = fugue.replace("verse)", &format!("{what} verse)"));
        journey(&piece_of("baroque", 0, page).unwrap(), "subject", "treble")
    };
    assert_eq!(
        last("(rewrite subject (back-to (tune (-6 1) (-5 1) (-4 1) (-3 1))))"),
        None
    );
    for body in [
        "(1 1) (2 1) (10 1) (11 1)",
        "(5 1) (6 1) (7 1) (8 1)",
        "(1 1/2) (2 3/2) (3 1) (4 1)",
    ] {
        let change = format!("(rewrite subject (back-to (tune {body})))");
        assert!(last(&change).unwrap().contains("never comes home"));
    }
    let mirror = fugue
        .replace("turned-round", "mirrored")
        .replace("(lifted 2)", "mirrored");
    assert!(
        journey(
            &piece_of("baroque", 0, mirror).unwrap(),
            "subject",
            "treble"
        )
        .unwrap()
        .contains("repeats")
    );
    // The alias put back by as-written still points at the original notes.
    // Copying the notes into the version makes the same music from new source.
    let long = page.replace("verse)", "verse verse verse)");
    let alias = by_hand(long.clone());
    let copy = by_hand(long.replace("as-written", "(back-to seed-line)"));
    assert_eq!(alias.beats, copy.beats);
    assert!(mostly_rewritten(&alias).is_some());
    assert_eq!(mostly_rewritten(&copy), None);
}

/// A wrapper that reads its argument as source, as bass-of does, leaves
/// no light at the name. The same riff over different roots is not home.
#[test]
fn a_riff_comes_home_in_the_players_hands() {
    let page = r#"(use "rewriting")
    (phrase riff (tune (1 1) (2 1) (3 1) (4 1)))
    (phrase wall (bend -1 (low (low riff))))
    (phrase verse (section 4 full (guitars (loop wall))))
    (song t (bpm 120) (key d minor) (players (guitars cello)) verse
        (rewrite riff turned-round) verse
        (rewrite riff (lifted 2)) verse
        (rewrite riff as-written) verse)"#;
    let check =
        |page: String, player| journey(&piece_of("thall", 0, page).unwrap(), "riff", player);
    assert_eq!(check(page.into(), "guitars"), None);
    assert!(check(page.replace("(low riff)", "(low (tune (1 4)))"), "guitars").is_some());
    let reharmonised = page
        .replace("(low riff)", "(low (free riff))")
        .replace("(section 4 full", "(section 4 full (over (chords (1 4)))")
        .replace(
            "verse)",
            "(section 4 full (over (chords (3 4))) (guitars (loop wall))))",
        );
    assert!(
        check(reharmonised, "guitars")
            .unwrap()
            .contains("never comes home")
    );
    let bass = page
        .replace("guitars", "wub")
        .replace(
            "(phrase wall (bend -1 (low (low riff))))",
            "(op bass-of ('line) here (step '(free ,(source line here)) here))",
        )
        .replace("loop wall", "loop (bass-of riff)");
    assert_eq!(check(bass.clone(), "wub"), None);
    let shifted = bass.replace(
        "verse)",
        "(section 4 full (wub (loop (high (bass-of riff))))))",
    );
    assert!(check(shifted, "wub").unwrap().contains("never comes home"));
}

#[test]
fn a_wobble_can_change_in_a_rest_or_under_one_held_note() {
    for (notes, heard) in [("(1 1) (- 2) (1 1)", false), ("(1 4)", true)] {
        let page = format!(
            r#"(use "forms") (phrase sway (rates 1 2 4 1))
            (song t (bpm 120) (key d minor) (players (wub wobble))
                (section 1 full (wub (wobbled sway (low (low (tune (1 4)))))))
                (rewrite sway (traded 2 3))
                (section 1 full (wub (wobbled sway (low (low (tune {notes})))))))"#
        );
        let p = piece_of("dubstep", 0, page).unwrap();
        let written = song("page", &p.page, shelf).unwrap();
        let mut marked = read("page", &p.page).unwrap();
        marked.iter_mut().for_each(mark);
        let other = read_through(&p, &marked, Some(0), None).unwrap();
        assert_ne!(p.score.parts(), play::score(&other).unwrap().0.parts());
        assert_eq!(sway_over_a_note(&p, 0, &written, &other), heard);
        let fault = every_edit_is_heard(&p).unwrap();
        if heard {
            assert_eq!(fault, "only 1 edits");
        } else {
            assert!(fault.contains("changes rates only in rests"), "{fault}");
        }
    }
}

#[test]
fn a_wobble_leaves_the_riff_as_plain_as_it_was() {
    let plain = |music: &str| {
        let line = format!("(wub (loop (wobbled sway (low (low (free {music}))))))");
        let mut sites = BTreeMap::new();
        calls(
            &read("test", &line).unwrap()[0],
            "riff",
            "wub",
            false,
            &mut sites,
        );
        assert_eq!(sites.len(), 1);
        sites.values().next().unwrap().plain
    };
    assert!(plain("riff"));
    assert!(!plain("(moved 2 riff)"));
}

#[test]
fn a_spliced_theme_is_heard_but_not_plain() {
    let page = r#"(use "rewriting")
    (op spliced ('line) here (step '(free ,(source line here)) here))
    (phrase theme (tune (1 1) (2 1) (3 1) (4 1)))
    (phrase singing (spliced theme))
    (phrase verse (section 4 full (lead (dark 0.4 (loop singing)))))
    (song t (bpm 120) (key d minor) (players (lead cello))
        (section 4 open (lead (dark 0.4 (loop (free theme)))))
        (rewrite theme turned-round) verse
        (rewrite theme (lifted 2)) verse
        (rewrite theme as-written) verse)"#;
    let check = |page: String| journey(&piece_of("breakcore", 0, page).unwrap(), "theme", "lead");
    assert_eq!(check(page.into()), None);
    assert!(
        check(page.replace("loop (free theme)", "loop singing"))
            .unwrap()
            .contains("plainly")
    );
}

#[test]
fn the_break_is_what_the_kit_and_deck_strike() {
    let page = r#"(use "rewriting")
    (phrase first-break (grid (kick "X-------X-------")))
    (phrase break first-break)
    (phrase verse (section 4 full (drums (dark 0.4 (loop break)))))
    (song t (bpm 120) (key d minor) (players (drums tight-kit)) verse
        (rewrite break (back-to (grid (kick "X---X-----------")))) verse
        (rewrite break (back-to (grid (kick "X-----------X---")))) verse
        (section 4 full (drums (loop first-break))))"#;
    let check = |page: String| {
        journey(
            &piece_of("breakcore", 0, page).unwrap(),
            "break",
            "drums|deck",
        )
    };
    assert_eq!(check(page.into()), None);
    let overlaid = page
        .replace("(drums tight-kit)", "(drums tight-kit) (deck tape-deck)")
        .replace(
            "(drums (loop first-break))",
            "(drums (loop first-break)) (deck (loop (reel 120 0.2 (drums break))))",
        );
    assert_eq!(check(overlaid), None);
    let unheard = page.replace(
        ")))) verse\n        (section",
        ")))) (section 4 full (drums (loop first-break)))\n        (section",
    );
    assert!(check(unheard).unwrap().contains("only 1"));
}

#[test]
fn only_the_depressive_guitars_may_bring_the_whole_theme_down_an_octave() {
    let page = r#"(use "rewriting")
    (phrase theme (tune (1 1) (2 1) (3 1) (4 1)))
    (phrase wrist "xxxxxxxxxxxxxxxx")
    (phrase sung (pulse wrist (low (free theme))))
    (phrase verse (section 4 full (bow (loop (free theme)))))
    (song t (style depressive) (bpm 120) (key d minor) (players (bow cello) (guitars cello))
        verse (rewrite theme turned-round) verse (rewrite theme (lifted 2)) verse
        (rewrite theme as-written) (section 4 full (guitars (loop sung))))"#;
    let check = |page: String| {
        journey(
            &piece_of("black metal", 0, page).unwrap(),
            "theme",
            "bow|upper|guitars",
        )
    };
    assert_eq!(check(page.into()), None);
    for style in ["atmospheric", "raw"] {
        assert!(
            check(page.replace("depressive", style))
                .unwrap()
                .contains("never comes home")
        );
    }
    let echo = page
        .replace("depressive", "atmospheric")
        .replace("as-written) (section 4", "as-written) verse (section 2");
    assert_eq!(check(echo.clone()), None);
    let mut wrong = piece_of("black metal", 0, echo).unwrap();
    if let Sound::Note(x) = &mut wrong.beats.last_mut().unwrap().what {
        *x += 1.;
    }
    assert!(
        journey(&wrong, "theme", "bow|upper|guitars")
            .unwrap()
            .contains("new theme")
    );
    let mut partial = piece_of("black metal", 0, page.into()).unwrap();
    let mut first = None;
    for beat in &mut partial.beats {
        if beat.who == "guitars"
            && let Sound::Note(x) = &mut beat.what
            && *x == *first.get_or_insert(*x)
        {
            *x += 12.;
        }
    }
    assert!(journey(&partial, "theme", "bow|upper|guitars").is_some());
}

#[test]
fn one_false_stroke_in_a_run_is_a_turn() {
    let page = r#"(use "rewriting")
    (phrase theme (tune (1 1) (2 1) (3 1) (4 1)))
    (phrase wrist "xxxxxxxxxxxxxxxx")
    (phrase sung (pulse wrist (free theme)))
    (phrase verse (section 4 full (guitars (loop sung))))
    (song t (bpm 120) (key d minor) (players (guitars cello)) verse
        (rewrite theme turned-round) verse
        (rewrite theme (lifted 2)) verse
        (rewrite theme as-written) verse)"#;
    let mut p = piece_of("black metal", 0, page.into()).unwrap();
    assert_eq!(journey(&p, "theme", "guitars"), None);
    assert_eq!(contour(&p, "guitars"), None);
    let bad = p.beats.iter_mut().rev().nth(1).unwrap();
    if let Sound::Note(x) = &mut bad.what {
        *x += 1.;
    }
    assert!(journey(&p, "theme", "guitars").is_some());
    assert!(contour(&p, "guitars").is_some());
}

/// Where the tune writes its chords, one chord under the whole song is
/// not an answer. Judge what was played, not the length of the progression.
fn more_than_one_chord(p: &Piece) -> Wrong {
    let s = song("page", &p.page, shelf).unwrap();
    let mut chords = s.music.events.iter().filter_map(|e| match e.what {
        What::Stands(c) => Some((c.root.rem_euclid(12), c.tones, e.by.line)),
        _ => None,
    });
    let Some((root, tones, line)) = chords.next() else {
        return Some("no chords".into());
    };
    chords
        .all(|(r, t, _)| (r, t) == (root, tones))
        .then(|| format!("bar 1 L{line}: one chord throughout"))
}

#[test]
fn repeating_a_chord_is_not_a_change() {
    assert_eq!(more_than_one_chord(&by_hand(WHOLE.into())), None);
    let still = broken("(4 4)", "(1 4)");
    assert!(more_than_one_chord(&still).unwrap().contains("one chord"));
}

// Deal the forty songs round eight tests so expensive omissions can run
// on different nextest workers and shards. Each song is still asked every law.
fn growing(genre: &str, style: &str, phrase: &str, player: &str, hand: usize) {
    let start = std::time::Instant::now();
    let mut wrong = Vec::new();
    for n in (93040..93080).skip(hand).step_by(8) {
        let result = if genre == "living" {
            super::super::living(n)
        } else {
            styled(genre, style, n)
        };
        let p = match result {
            Ok(p) => p,
            Err(e) => {
                wrong.push(format!("{n}: {e}"));
                continue;
            }
        };
        audit(&p, n);
        let faults = [
            no_version_follows_itself(&p),
            nothing_is_prepared(&p),
            every_part_is_in_reach(&p),
            it_ends_by_itself(&p),
            nobody_is_named_and_silent(&p),
            journey(&p, phrase, player),
            match style {
                "mashcore" | "dark" => journey(&p, "break", "drums|deck"),
                "neurofunk" => journey(&p, "theme", "lead"),
                "metal" => journey(&p, "break", "drums"),
                _ if matches!(genre, "dubstep" | "thall") => journey(&p, "theme", "lead"),
                _ => None,
            },
            (matches!(genre, "trap" | "witch house" | "breakcore")
                || matches!(style, "procession" | "crypt" | "atmospheric"))
            .then(|| more_than_one_chord(&p))
            .flatten(),
            (matches!(genre, "dubstep" | "thall") || style == "neurofunk")
                .then(|| contour(&p, "lead"))
                .flatten(),
            player.split('|').find_map(|who| contour(&p, who)),
            mostly_rewritten(&p),
            every_edit_is_heard(&p),
        ];
        for w in faults.into_iter().flatten() {
            wrong.push(format!("{n}: {w}"));
        }
    }
    eprintln!(
        "{genre} {style} hand {}: {:.3}s",
        hand + 1,
        start.elapsed().as_secs_f64()
    );
    assert!(wrong.is_empty(), "{genre} {style}:\n{}", wrong.join("\n"));
}

macro_rules! converted {
    ($($name:ident: ($genre:literal,$style:literal,$phrase:literal,$player:literal),)*) => {
        $(mod $name {
            fn hand(i: usize) { super::growing($genre, $style, $phrase, $player, i); }
            #[test] fn first() { hand(0); }
            #[test] fn second() { hand(1); }
            #[test] fn third() { hand(2); }
            #[test] fn fourth() { hand(3); }
            #[test] fn fifth() { hand(4); }
            #[test] fn sixth() { hand(5); }
            #[test] fn seventh() { hand(6); }
            #[test] fn eighth() { hand(7); }
        })*
    };
}

converted! {
    living: ("living", "all", "theme", "lead|upper"),
    mashcore: ("breakcore", "mashcore", "theme", "lead"),
    raggacore: ("breakcore", "raggacore", "theme", "lead"),
    neurofunk: ("breakcore", "neurofunk", "snarl", "growl"),
    metal: ("breakcore", "metal", "theme", "lead"),
    dark: ("breakcore", "dark", "theme", "lead"),
    crypt: ("dungeon synth", "crypt", "theme", "lead|second"),
    procession: ("dungeon synth", "procession", "theme", "lead|second"),
    fugue: ("baroque", "fugue", "subject", "treble|alto|tenor|bass"),
    concerto: ("baroque", "concerto", "ritornello", "violins"),
    atlanta: ("trap", "atlanta", "theme", "lead"),
    pluggnb: ("trap", "pluggnb", "theme", "lead"),
    ukdrill: ("trap", "ukdrill", "theme", "lead"),
    phonk: ("trap", "phonk", "theme", "lead"),
    rage: ("trap", "rage", "theme", "lead"),
    drag: ("witch house", "drag", "theme", "lead"),
    chapel: ("witch house", "chapel", "theme", "lead"),
    r#static: ("witch house", "static", "theme", "lead"),
    hex: ("witch house", "hex", "theme", "lead"),
    riddim: ("dubstep", "riddim", "riff", "wub"),
    tearout: ("dubstep", "tearout", "riff", "growl"),
    brostep: ("dubstep", "brostep", "riff", "wub"),
    deep: ("dubstep", "deep", "riff", "sub"),
    colorbass: ("dubstep", "colorbass", "way", "held"),
    void: ("thall", "void", "riff", "guitars"),
    doom: ("thall", "doom", "riff", "guitars"),
    deathcore: ("thall", "deathcore", "riff", "guitars"),
    melodeath: ("thall", "melodeath", "riff", "guitars"),
    raw: ("black metal", "raw", "theme", "bow|upper|guitars"),
    atmospheric: ("black metal", "atmospheric", "theme", "bow|upper|guitars"),
    depressive: ("black metal", "depressive", "theme", "bow|upper|guitars"),
    melodic: ("breakcore", "melodic", "theme", "lead"),
    lolicore: ("breakcore", "lolicore", "theme", "lead"),
    gaze: ("breakcore", "gaze", "theme", "lead"),
    war: ("breakcore", "war", "front", "saw"),
}

mod window {
    use super::*;
    fn in_force(p: &Piece, k: usize) -> std::ops::Range<f64> {
        let v = &p.versions[k];
        let until = p.versions[k + 1..]
            .iter()
            .find(|next| next.phrase == v.phrase)
            .map_or(p.score.chart.end.to_f64(), |next| next.from);
        v.from..until
    }

    // Keep the planner's sections and the players' clock. A stroke at the next
    // edit belongs to that edit; a note held into this one can still be changed.
    fn differs_while_in_force(p: &Piece, k: usize, a: &play::Song, b: &play::Song) -> Option<bool> {
        let span = in_force(p, k);
        if span.is_empty() {
            return Some(false);
        }
        let during = |s: &play::Song| {
            let mut part = s.clone();
            part.music.events.retain(|e| {
                matches!(e.what, What::Section { .. })
                    || (e.at.to_f64() < span.end && e.at.plus(e.len).unwrap().to_f64() > span.start)
            });
            play::score(&part).ok().map(|(score, _)| score)
        };
        Some(during(a)?.parts() != during(b)?.parts())
    }

    fn compare_scenes(
        p: &Piece,
        k: usize,
        mut a: play::Song,
        mut b: play::Song,
        count: usize,
    ) -> Option<bool> {
        for s in [&mut a, &mut b] {
            let end = *scene_ends(s).get(count.checked_sub(1)?)?;
            if end < s.music.len.0 {
                s.music = s.music.slice(Q::ZERO, end).ok()?;
            }
            finish_bar(s);
        }
        Some(
            play::score(&a).ok()?.0.parts() != play::score(&b).ok()?.0.parts()
                && differs_while_in_force(p, k, &a, &b)?,
        )
    }

    // Several omissions can need the same original prefix. Keep its reading
    // per song, distinguishing the ordinary and extended until below.
    #[derive(Default)]
    struct Originals {
        prefixes: BTreeMap<(usize, bool), play::Song>,
        whole: std::cell::OnceCell<play::Song>,
    }

    impl Originals {
        fn prefix(
            &mut self,
            p: &Piece,
            page: &[Node],
            lines: &[Node],
            extended: bool,
        ) -> R<play::Song> {
            let entry = self.prefixes.entry((lines.len(), extended));
            Ok(match entry {
                std::collections::btree_map::Entry::Occupied(e) => e.into_mut(),
                std::collections::btree_map::Entry::Vacant(e) => {
                    e.insert(read_through(p, page, None, Some(lines))?)
                }
            }
            .clone())
        }
    }

    // Closing a shortened ritornello with its seventh and eighth bars can
    // fail before we get a score. Stop both readings after the last scene
    // both can play, never before the edit we mean to hear.
    fn through_last_scene(
        p: &Piece,
        page: &[Node],
        k: usize,
        original: &mut Originals,
    ) -> Option<bool> {
        let song = page.iter().find(|n| n.head() == Some("song"))?.list()?;
        for end in (2..song.len()).rev() {
            let scene = &song[end - 1];
            if scene.word().is_none() && !matches!(scene.head(), Some("section" | "until")) {
                continue;
            }
            let Ok(written) = original.prefix(p, page, &song[..end], false) else {
                continue;
            };
            if written.versions.len() <= k || written.music.len.0.to_f64() <= p.versions[k].from {
                break;
            }
            let count = scene_ends(&written).len();
            if let Ok(other) = read_through(p, page, Some(k), Some(&song[..end]))
                && left_out(p, k, &other)
                && scene_ends(&other).len() == count
                && let Some(changed) = compare_scenes(p, k, written, other, count)
            {
                return Some(changed);
            }
            // A longer tutti may not fit before the until. Give BOTH readings
            // headroom, retaining the pass number, then stop at the original
            // number of whole scenes, not at the original number of bars.
            if scene.head() == Some("until")
                && let Some([_, limit, unit, ..]) = scene.list()
                && unit.word() == Some("bars")
                && let Form::Num(n, _) = limit.form
            {
                let mut lines = song[..end].to_vec();
                let mut args = scene.list()?.to_vec();
                let longer = n.plus(Q::bars(8)).ok()?;
                args[1].form = Form::Num(longer, longer.floor().to_string().into());
                lines[end - 1].form = Form::List(args.into());
                let a = original.prefix(p, page, &lines, true).ok()?;
                let b = read_through(p, page, Some(k), Some(&lines)).ok()?;
                if left_out(p, k, &b)
                    && let Some(changed) = compare_scenes(p, k, a, b, count)
                {
                    return Some(changed);
                }
            }
        }
        None
    }

    // Only for interdependent baroque lines with no playable alternative.
    // Compare the first sounding of the new version with the last of the old
    // one. A light alone, or a change in another player's part, is not enough.
    fn heard_by_sight(p: &Piece, k: usize, original: &Originals) -> bool {
        let v = &p.versions[k];
        let old = p.versions[..k].iter().rposition(|u| u.phrase == v.phrase);
        let lights = |version: Option<usize>| {
            p.lit.iter().filter(move |l| {
                l.version == version.map(|i| i as u32)
                    && l.to > l.from
                    && (l.line, l.col)
                        == if version.is_some() {
                            (1, 1)
                        } else {
                            (v.line, v.col)
                        }
            })
        };
        let span = in_force(p, k);
        let Some(now) = lights(Some(k)).find(|l| span.contains(&l.from)) else {
            return false;
        };
        let Some(was) = lights(old)
            .rev()
            .find(|l| l.from < v.from && l.who == now.who)
        else {
            return false;
        };
        let mut now = now.clone();
        now.to = now.to.min(span.end);
        let ticks = |x: f64| (x * 960.).round() as i64;
        if matches!(v.phrase.as_str(), "ground" | "way") {
            let s = original
                .whole
                .get_or_init(|| song("page", &p.page, shelf).unwrap());
            let chords = |l: &crate::vau::Lit| {
                s.music
                    .events
                    .iter()
                    .filter_map(|e| {
                        let at = e.at.to_f64();
                        if let What::Stands(c) = e.what
                            && (l.from..l.to).contains(&at)
                        {
                            Some((ticks(at - l.from), c.root, c.tones))
                        } else {
                            None
                        }
                    })
                    .collect::<Vec<_>>()
            };
            let (a, b) = (chords(was), chords(&now));
            !a.is_empty() && !b.is_empty() && a != b
        } else {
            let notes = |l: &crate::vau::Lit| {
                p.beats
                    .iter()
                    .filter_map(|b| {
                        if let Sound::Note(x) = b.what
                            && (l.from..l.to).contains(&b.at)
                            && l.who.as_ref().is_none_or(|w| *w == b.who)
                        {
                            Some((ticks(b.at - l.from), b.who.as_str(), x))
                        } else {
                            None
                        }
                    })
                    .collect::<Vec<_>>()
            };
            let (a, b) = (notes(was), notes(&now));
            !a.is_empty() && !b.is_empty() && a != b
        }
    }

    // A rate can change the score even in a rest. Look only at the beats
    // changed by this omission, not the entire span of a list of rates.
    fn sway_over_a_note(p: &Piece, k: usize, written: &play::Song, other: &play::Song) -> bool {
        use crate::pattern::score::{Out, Part};

        let span = in_force(p, k);
        let rates = |s: &play::Song| {
            s.music
                .events
                .iter()
                .filter_map(|e| {
                    if let What::Sway { period, depth } = e.what
                        && let Some(who) = &e.part
                        && span.contains(&e.at.to_f64())
                    {
                        Some(((who.clone(), e.at, e.len), (period, depth)))
                    } else {
                        None
                    }
                })
                .collect::<BTreeMap<_, _>>()
        };
        let before = rates(other);
        // An answering growl may be the only player to sound the changed beat.
        rates(written).into_iter().any(|(beat, rate)| {
        if before.get(&beat) == Some(&rate) { return false; }
        let (who, at, len) = beat;
        let end = at.plus(len).unwrap();
        p.score.parts().iter().any(|(name, part)| {
            let Part::Wobble(w) = part else { return false };
            if *name != &*who { return false; }
            w.notes.iter().any(|n| {
                let a = at.max(n.at);
                let b = end.min(n.at.plus(n.len).unwrap());
                a < b && a.to_f64() < span.end && !matches!(&w.out, Out::Strip(s) if s.silent.iter().any(|cut| cut.from() <= a && b <= cut.to()))
            })
        })
    })
    }

    pub(super) fn every_edit_is_heard(p: &Piece) -> Wrong {
        // The score in p is our reference for every omission. Parse and mark
        // the page once; only the evaluator's changing names need a fresh start.
        let page = read("page", &p.page).unwrap();
        let mut marked = page.clone();
        marked.iter_mut().for_each(mark);
        let mut original = Originals::default();
        let mut faults = Vec::new();
        for (k, v) in p.versions.iter().enumerate() {
            // In the fugue the subject and counter bring their ground with
            // them. Both voices are checked independently below: a silent
            // change to one of them still fails, as does a silent ground alone.
            if v.phrase == "ground"
                && p.genre == "baroque"
                && p.page.contains("(style fugue)")
                && p.versions.iter().any(|other| {
                    other.from == v.from && matches!(other.phrase.as_str(), "subject" | "counter")
                })
            {
                continue;
            }
            let at = || format!("bar {} L{} {}", v.from + 1., v.by.0, v.said);
            let mut fallback = |reason: &str| {
                if p.genre != "baroque" {
                    faults.push(format!("{}: {reason}", at()));
                    return;
                }
                let heard = match through_last_scene(p, &page, k, &mut original) {
                    Some(changed) => {
                        eprintln!(
                            "{} {k} through last scene: {} {changed}",
                            p.number, v.phrase
                        );
                        changed
                    }
                    None => {
                        let changed = heard_by_sight(p, k, &original);
                        eprintln!("{} {k} judged by sight: {} {changed}", p.number, v.phrase);
                        changed
                    }
                };
                if !heard {
                    faults.push(format!("{} is not heard ({reason})", at()));
                }
            };
            let mut other = match read_through(p, &marked, Some(k), None) {
                Ok(s) if p.genre == "baroque" && !left_out(p, k, &s) => {
                    fallback("omission missed");
                    continue;
                }
                Ok(s) => s,
                Err(e) => {
                    fallback(&format!("cannot isolate: {e}"));
                    continue;
                }
            };
            // Omitting the rewrite of a final rise into a close leaves an
            // illegal last rise. Keep only the label needed by the planner;
            // the alternative still has to sound different, not just end sooner.
            let mut relabelled = false;
            if v.text.starts_with("(section ")
                && read("scene", &v.text).unwrap()[0]
                    .list()
                    .and_then(|l| l.get(2))
                    .and_then(Node::word)
                    == Some("close")
                && let Some(last) = other
                    .music
                    .events
                    .iter_mut()
                    .rfind(|e| matches!(e.what, What::Section { .. }))
                && last.at.to_f64() == v.from
                && let What::Section { role, .. } = &mut last.what
                && &**role == "rise"
            {
                *role = "close".into();
                relabelled = true;
            }
            if p.genre == "baroque" && other.music.len.0.den() != 1 {
                finish_bar(&mut other);
                relabelled = true;
            }
            let Ok((s, _)) = play::score(&other) else {
                fallback("cannot score without it");
                continue;
            };
            // Compare whole parts: editing sway changes the wobble's mouth
            // (periods and depth), not the notes it plays.
            if s.parts() == p.score.parts() && (relabelled || s.chart.end == p.score.chart.end) {
                faults.push(format!("{} is not heard", at()));
                continue;
            }
            let written = original
                .whole
                .get_or_init(|| song("page", &p.page, shelf).unwrap());
            if (v.text.starts_with("(rates ") || (p.genre == "dubstep" && v.phrase == "sway"))
                && !sway_over_a_note(p, k, written, &other)
            {
                faults.push(format!("{} changes rates only in rests", at()));
                continue;
            }
            match differs_while_in_force(p, k, written, &other) {
                None => faults.push(format!("{} cannot score its interval", at())),
                Some(false) => faults.push(format!("{} is not heard while in force", at())),
                Some(true) => {}
            }
        }
        if !faults.is_empty() {
            return Some(faults.join("; "));
        }
        (p.versions.len() < 5).then(|| format!("only {} edits", p.versions.len()))
    }
}
fn audit(p: &Piece, n: u64) {
    use crate::pattern::score::{Part, Voiced};
    use crate::vau;
    use synth::instruments::node;
    let style = "dark";
    let song = vau::song("page", &p.page, vau::shelf).unwrap();
    let meter = song.meter.to_f64();
    let end = p.score.chart.end.to_f64();
    let mut scenes = Vec::new();
    let mut chords = Vec::new();
    for e in &song.music.events {
        match &e.what {
            What::Section { role, heat, .. } => {
                scenes.push((e.at.to_f64(), role.to_string(), *heat))
            }
            What::Stands(ch) => {
                chords.push((e.at.to_f64(), (ch.root - song.key).rem_euclid(12), ch.tones))
            }
            _ => (),
        }
    }
    scenes.sort_by(|a, b| a.0.total_cmp(&b.0));
    chords.sort_by(|a, b| a.0.total_cmp(&b.0));
    let (from, _, heat) = scenes.last().unwrap();
    let mut hot = 0;
    let mut peak = 0;
    let mut strict = 0;
    let mut full = 0;
    for (_, r, h) in &scenes {
        full = if r == "full" { full + 1 } else { 0 };
        strict = strict.max(full);
        hot = if r == "full" || (r == "close" && *h >= 0.62) {
            hot + 1
        } else {
            0
        };
        peak = peak.max(hot);
    }
    println!(
        "CASE {style} {n} {meter} {end} {from} {heat} {strict} {peak} {} {} {:?}",
        song.key,
        song.bpm,
        chords.last().unwrap()
    );
    println!("SCENES {:?}", scenes);
    println!(
        "BAND {:?}",
        song.players
            .iter()
            .map(|p| p.name.as_ref())
            .collect::<Vec<_>>()
    );
    println!(
        "SHADOW {:?}",
        p.versions
            .iter()
            .filter(|v| v.phrase == "shadow")
            .map(|v| (v.from, v.said.contains("(back-to figure)") as u8))
            .collect::<Vec<_>>()
    );
    for e in &song.music.events {
        if e.at.to_f64() >= end - 2.03 {
            if let What::Hit { drum, .. } = e.what {
                println!("HIT {:?} {}", drum, e.at.to_f64());
            }
        }
    }
    let lines: Vec<_> = song
        .music
        .events
        .iter()
        .filter_map(|e| {
            let who = e.part.as_deref()?;
            if let What::Note { pitch, .. } = e.what {
                if matches!(who, "upper" | "lead" | "bows" | "toll") {
                    return Some((who, e.at.to_f64(), e.len.to_f64(), pitch));
                }
            }
            None
        })
        .collect();
    for a in lines.chunks(90) {
        println!("LINE {a:?}");
    }
    let notes: Vec<_> = p
        .beats
        .iter()
        .filter(|b| b.at >= end - 2.25)
        .map(|b| {
            (
                &b.who,
                b.at,
                match b.what {
                    Sound::Note(x) => x.round() as i32,
                    Sound::Kick => -1,
                    Sound::Snare => -2,
                    Sound::Drum => -3,
                },
            )
        })
        .collect();
    println!("FINAL {notes:?}");
    for (name, part) in p.score.parts() {
        let mut hits = Vec::new();
        match part {
            Part::Voiced { voice, .. } => {
                if let Some(kit) = voice.any().downcast_ref::<Voiced<node::Kit>>() {
                    for q in &kit.notes {
                        hits.push((
                            q.at.to_f64(),
                            q.len.to_f64(),
                            if q.v.hit.drum == node::Drum::Snare {
                                -2
                            } else if q.v.hit.drum == node::Drum::Kick {
                                -1
                            } else {
                                -3
                            },
                        ));
                    }
                } else {
                    for (at, len, _) in voice.placed() {
                        hits.push((at.to_f64(), len.to_f64(), 0));
                    }
                }
            }
            Part::Wobble(w) => {
                for q in &w.notes {
                    hits.push((q.at.to_f64(), q.len.to_f64(), q.v.pitch.get()));
                }
            }
            Part::Pads(w) => {
                for q in &w.notes {
                    hits.push((q.at.to_f64(), q.len.to_f64(), q.v.pitch.get()));
                }
            }
            Part::Tape { tape, .. } => {
                for c in &tape.phrases {
                    hits.push((c.at.to_f64(), c.step.to_f64() * c.ground.len() as f64, -4));
                }
            }
            Part::Guitars(g) => {
                for q in &g.notes {
                    hits.push((q.at.to_f64(), q.len.to_f64(), q.v.pitch.get()));
                }
            }
            _ => println!("OTHER {name}"),
        };
        hits.retain(|(a, l, _)| {
            a + l >= end - 2.25
                || name.starts_with("lead")
                || name.starts_with("upper")
                || name.starts_with("bows")
        });
        if !hits.is_empty() {
            for h in hits.chunks(90) {
                println!("PART {name}|{h:?}");
            }
        }
    }
}
fn dark_other_worlds(hand: usize) {
    use crate::vau::books;
    for &(style, _) in books::WORLDS.iter().skip(hand).step_by(4) {
        if style == "dark" {
            continue;
        }
        let mut bad = Vec::new();
        for n in 93040..93080 {
            let prior = move |name: &str| match name {
                "splicing" => Some(include_str!("old_splicing.vau").to_string()),
                "world-dark" => Some(include_str!("old_dark.vau").to_string()),
                "worlds" => Some(format!("(let dialect '{style})")),
                _ => shelf(name),
            };
            let page = books::written("breakcore", n, prior).unwrap();
            let original = song("page", &page, prior).unwrap();
            let now = styled("breakcore", style, n).unwrap();
            if page != now.page
                || sounds(&original).unwrap() != now.beats
                || play::score(&original).unwrap().0 != now.score
            {
                bad.push(n);
            }
        }
        println!("COMPARE {style} {bad:?}");
    }
}
fn dark_window(hand: usize) {
    for n in (93040..93080).skip(hand).step_by(8) {
        let p = styled("breakcore", "dark", n).unwrap();
        if let Some(why) = window::every_edit_is_heard(&p) {
            println!("DEFER {n} {why}");
        }
    }
}
#[test]
fn dark_audit_worlds0() {
    dark_other_worlds(0);
}
#[test]
fn dark_audit_worlds1() {
    dark_other_worlds(1);
}
#[test]
fn dark_audit_worlds2() {
    dark_other_worlds(2);
}
#[test]
fn dark_audit_worlds3() {
    dark_other_worlds(3);
}
#[test]
fn dark_audit_window0() {
    dark_window(0);
}
#[test]
fn dark_audit_window1() {
    dark_window(1);
}
#[test]
fn dark_audit_window2() {
    dark_window(2);
}
#[test]
fn dark_audit_window3() {
    dark_window(3);
}
#[test]
fn dark_audit_window4() {
    dark_window(4);
}
#[test]
fn dark_audit_window5() {
    dark_window(5);
}
#[test]
fn dark_audit_window6() {
    dark_window(6);
}
#[test]
fn dark_audit_window7() {
    dark_window(7);
}
