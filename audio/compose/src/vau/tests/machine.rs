//! What a breakcore song of the book does with its tape, over many of them:
//! drops that are not one another, air soon after the first, builds and
//! handovers never said twice the same, strokes that stay strokes, hands on
//! the tape, and stairs. (The marks were fixed before any result:
//! ~/code/notes/gameta-open/vau/better/machine.md.)

use crate::pattern::time::Q;
use crate::vau::music::{Event, What};
use crate::vau::read::{Form, Node, read};
use crate::vau::tape::{How, Read, heads};
use crate::vau::{books, told};
use std::collections::{BTreeMap, BTreeSet};
use synth::tape::Speed;

/// The worlds whose tape the book's own editor still writes. (One that writes
/// itself has laws of its own, and leaves this list.)
const EDITED: [&str; 1] = ["witch"];

/// How many of their songs are asked.
const MANY: usize = 24;

/// Songs nobody shaped the book on: theirs from this number on.
const SONGS: u64 = 7_000;

struct Heard {
    number: u64,
    piece: crate::vau::Piece,
    song: crate::vau::play::Song,
}

/// Songs for the stairs, which are followed on the tape itself.
const FLOWN: u64 = 50_000;

fn heard() -> Vec<Heard> {
    edited(SONGS)
}

fn edited(from: u64) -> Vec<Heard> {
    some_edited(from, MANY)
}

fn some_edited(from: u64, many: usize) -> Vec<Heard> {
    let own = (from..).filter(|n| {
        crate::vau::style("breakcore", *n).is_some_and(|is| EDITED.contains(&is.as_str()))
    });
    heard_of(own.take(many))
}

fn heard_of(songs: impl Iterator<Item = u64>) -> Vec<Heard> {
    songs
        .map(|number| {
            let piece = crate::vau::piece("breakcore", number)
                .unwrap_or_else(|e| panic!("breakcore {number}: {e}"));
            let song = crate::vau::song("page", &piece.page, books::shelf)
                .unwrap_or_else(|e| panic!("breakcore {number}: {e}"));
            Heard {
                number,
                piece,
                song,
            }
        })
        .collect()
}

/// The edits a step put on its tape, `from to how` each, without the tape.
fn placed(wrote: &str) -> Vec<String> {
    fn walk(n: &Node, bar: &str, out: &mut Vec<String>) {
        let Form::List(all) = &n.form else { return };
        if n.head() == Some("on")
            && let [_, a, b, how, rest @ ..] = &all[..]
        {
            if !matches!(how.head(), Some("borrowed")) {
                out.push(format!("{bar} {a} {b} {how}"));
            }
            for r in rest {
                walk(r, bar, out);
            }
            return;
        }
        for (k, c) in all.iter().enumerate() {
            let own = if n.head() == Some("seq") {
                format!("{}", all.len() - k)
            } else {
                bar.to_owned()
            };
            walk(c, &own, out);
        }
    }
    let mut out = Vec::new();
    for n in read("step", wrote).unwrap_or_default() {
        walk(&n, "", &mut out);
    }
    out
}

fn steps<'a>(h: &'a Heard, word: &'a str) -> impl Iterator<Item = &'a crate::vau::Step> {
    let open = format!("({word} ");
    let who = |s: &&crate::vau::Step| s.who.as_deref() == Some("drums");
    (h.piece.steps.iter()).filter(move |s| who(s) && s.said.starts_with(&open))
}

/// Strokes under a twenty-fifth of a second apart are a tone: there are none
/// but those tuned to the key's own root, or three at the most.
#[test]
fn strokes_stay_strokes() {
    let mut bad = Vec::new();
    for h in heard() {
        let bar = 240.0 / f64::from(h.song.bpm);
        let root = 41.2034 * 2f64.powf(f64::from((h.song.key - 4).rem_euclid(12)) / 12.0);
        let reads: Vec<_> = (h.song.music.events.iter())
            .filter(|e| e.part.as_deref() == Some("drums"))
            .cloned()
            .collect();
        let all = heads(&reads).unwrap();
        let (mut run, mut last) = (0, 0.0);
        for w in all.windows(2) {
            let [(at, len, a), (next, more, b)] = w else {
                continue;
            };
            let near = at.plus(*len).unwrap() == *next
                && a.cue == b.cue
                && a.reel.name == b.reel.name
                && a.start(*len).unwrap() == b.start(*more).unwrap();
            let secs = more.to_f64() * bar;
            let tuned = (0..4).any(|o| {
                let hz = root * 2f64.powi(o);
                (1200.0 * (1.0 / secs / hz).log2()).abs() < 60.0
            });
            run = if near && secs < 0.040 && !tuned {
                run + 1
            } else {
                0
            };
            if run == 3 {
                bad.push(format!(
                    "{} bar {:.2}, {:.0} ms, {} {:?}",
                    h.number,
                    at.to_f64() + 1.0,
                    1000.0 * secs,
                    b.said(),
                    (h.piece.steps.iter())
                        .filter(|s| s.from <= at.to_f64() && at.to_f64() < s.to)
                        .filter(|s| s.who.as_deref() == Some("drums"))
                        .map(|s| s.said.chars().take(60).collect::<String>())
                        .collect::<Vec<_>>()
                ));
            }
            last = secs;
        }
        assert!(last >= 0.0);
    }
    assert!(bad.len() <= 1, "{bad:?}");
}

#[test]
fn no_two_builds_of_a_song_are_one_and_no_build_is_everybodys() {
    let mut all: BTreeMap<Vec<String>, usize> = BTreeMap::new();
    let (mut n, mut same) = (0, Vec::new());
    for h in heard() {
        let mut own = BTreeSet::new();
        let mut at = BTreeSet::new();
        for s in steps(&h, "tightening") {
            // (A tape listened to is stepped again: a place counts once.)
            if !at.insert((s.from * 16.0) as i64) {
                continue;
            }
            let way = placed(&s.wrote);
            if !own.insert(way.clone()) {
                same.push(h.number);
            }
            *all.entry(way).or_default() += 1;
            n += 1;
        }
    }
    let most = all.values().max().copied().unwrap_or(0);
    assert!(same.is_empty(), "{same:?}");
    assert!(
        all.len() >= 6 && most * 100 <= 35 * n,
        "{} ways, {most} of {n}",
        all.len()
    );
}

#[test]
fn a_way_out_of_a_section_comes_back_changed() {
    let (mut again, mut same) = (0, Vec::new());
    for h in heard() {
        let mut ways: Vec<Vec<String>> = Vec::new();
        let mut at = BTreeSet::new();
        for s in steps(&h, "handing") {
            if !at.insert((s.from * 16.0) as i64) {
                continue;
            }
            let way = placed(&s.wrote);
            again += usize::from(!ways.is_empty());
            if ways.contains(&way) {
                same.push(h.number);
            }
            ways.push(way);
        }
    }
    assert!(again >= 24, "{again}");
    assert!(same.len() * 10 <= again, "{same:?} of {again}");
}

/// Two songs in five are about a staircase: said plainly first, then
/// otherwise three times over; and a player climbs with it.
#[test]
fn some_songs_are_about_a_staircase() {
    const WAYS: [&str; 5] = [
        "stairs-climbing",
        "stairs-falling",
        "stairs-doubled",
        "stairs-broken",
        "stairs-in-stairs",
    ];
    let mut about = Vec::new();
    for h in heard() {
        let mut said: Vec<(i64, String)> = Vec::new();
        for s in steps(&h, "on") {
            let on = read("step", &s.said).unwrap();
            let Some(how) = on.first().and_then(|n| n.list()).and_then(|l| l.get(3)) else {
                continue;
            };
            let word = how.head().or(how.word()).unwrap_or("").to_owned();
            if word == "staircase" || WAYS.contains(&&*word) {
                said.push(((s.from * 16.0) as i64, word));
            }
        }
        said.sort();
        let plain = said.iter().position(|s| s.1 == "staircase");
        let ways: BTreeSet<&str> = (said.iter().skip(plain.unwrap_or(said.len())))
            .map(|s| &*s.1)
            .filter(|w| *w != "staircase")
            .collect();
        if ways.len() >= 3 {
            about.push(h.number);
        }
    }
    let n = MANY;
    assert!(about.len() * 5 >= n * 2, "{about:?} of {n}");
}

/// The drums' heads, each on the tape from when to when (bars).
fn drum_heads(h: &Heard) -> Vec<(Q, Q, Read)> {
    let reads: Vec<Event> = (h.song.music.events.iter())
        .filter(|e| e.part.as_deref() == Some("drums"))
        .cloned()
        .collect();
    heads(&reads).unwrap()
}

/// The reel, and where on it (sixteenths) the head put down at each eighth
/// from `from` to `to` begins; none where no head is put down there.
fn stairs_at(all: &[(Q, Q, Read)], from: f64, to: f64) -> Option<(String, Vec<f64>)> {
    let n = ((to - from) * 8.0).round() as i64;
    let mut on = None;
    let mut out = Vec::new();
    for k in 0..n {
        let at = from + k as f64 / 8.0;
        let (_, len, r) = (all.iter()).find(|x| (x.0.to_f64() - at).abs() < 1e-6)?;
        let reel = r.reel.name.to_string();
        if on.get_or_insert_with(|| reel.clone()) != &reel {
            return None;
        }
        out.push(r.cue as f64 + 16.0 * r.start(*len).unwrap().to_f64());
    }
    on.map(|on| (on, out))
}

/// A stair: the sixteenth of the reel it is from, whether the tape runs
/// onward there, and by how many cents it is raised.
type Stair = (i64, bool, i32);

/// Whether each stair is begun a sixteenth of tape past the last, or each a
/// sixteenth before it.
fn a_flight(stairs: &[f64]) -> bool {
    let by = |d: f64| (stairs.windows(2)).all(|w| (w[1] - w[0] - d).abs() < 0.01);
    // (In a bar of three beats there is room for two.)
    stairs.len() >= 2 && (by(1.0) || by(-1.0))
}

/// The hard sections' flights over the second half of a bar, as the editor
/// wrote them: from when to when.
fn flights_written(h: &Heard) -> BTreeSet<(i64, i64)> {
    let full = |at: f64| {
        (h.song.music.events.iter()).any(|e| {
            matches!(&e.what, What::Section { role, .. } if &**role == "full")
                && e.at.to_f64() <= at
                && at < e.at.to_f64() + e.len.to_f64()
        })
    };
    let mut out = BTreeSet::new();
    for s in steps(h, "on") {
        let on = read("step", &s.said).unwrap();
        let Some([_, a, b, how, _]) = on.first().and_then(|n| n.list()) else {
            continue;
        };
        let word = how.head().or(how.word()).unwrap_or("");
        let whole = matches!(
            word,
            "staircase" | "stairs-climbing" | "stairs-falling" | "stairs-doubled"
        );
        let (Form::Num(a, _), Form::Num(b, _)) = (&a.form, &b.form) else {
            continue;
        };
        if whole && a.to_f64() == 0.5 && full(s.from) {
            // (No further than its bar goes.)
            let bar = h.song.meter.to_f64();
            let at = |q: &Q| ((s.from + q.to_f64().min(bar)) * 16.0).round() as i64;
            out.insert((at(a), at(b)));
        }
    }
    out
}

/// A flight that is written is heard: nothing is laid over it, in no kind of
/// drop. (Told by where the heads are put down, not by the page.)
#[test]
fn a_flight_of_stairs_is_not_cut_over() {
    let (mut heard, mut lost) = (0, Vec::new());
    for h in edited(FLOWN) {
        let all = drum_heads(&h);
        // (A break rung like bells has its eighths in another order: a flight
        // over that is no flight on the reel.)
        let rung: Vec<(f64, f64)> = steps(&h, "ring").map(|s| (s.from, s.to)).collect();
        for (from, to) in flights_written(&h) {
            let at = from as f64 / 16.0;
            if rung.iter().any(|r| r.0 <= at && at < r.1) {
                continue;
            }
            let stairs = stairs_at(&all, from as f64 / 16.0, to as f64 / 16.0);
            if stairs.as_ref().is_some_and(|s| a_flight(&s.1)) {
                heard += 1;
            } else {
                // (What was said there, for whoever has to find out.)
                let said: Vec<String> = (h.piece.steps.iter())
                    .filter(|s| s.who.as_deref() == Some("drums"))
                    .filter(|s| s.from <= at + 1e-6 && at < s.to - 1e-6)
                    .map(|s| s.said.chars().take(70).collect())
                    .collect();
                lost.push(format!(
                    "{} bar {:.2}: {:?} {said:?}",
                    h.number,
                    from as f64 / 16.0 / h.song.meter.to_f64() + 1.0,
                    stairs.map(|s| s.1)
                ));
            }
        }
    }
    println!("{heard} flights heard, {} lost", lost.len());
    assert!(
        heard >= 40 && lost.is_empty(),
        "{heard} heard, lost {lost:#?}"
    );
}

/// What a switch adds to the hand's own cuts leaves whatever stairs those have
/// where they are: its middle comes later, and if there are stairs all the way
/// it has none. (Asked of many hands that love stairs; and where it is put in
/// the middle whatever is there, they are lost, and it is seen.)
#[test]
fn a_switch_does_not_cut_over_stairs() {
    let flights = |line: &str, kinds: &str, seed: u64| -> Vec<usize> {
        let page = format!(
            "(use \"editor\") (use \"scene\")
(phrase amen (reel 150 0.3 (grid (kick \"X-----X---X-----\") (snare \"----X-------X---\") (hats \"x-x-x-x-x-x-x-x-\"))))
(phrase cutting '(ways {kinds}))
(song t (bpm 170) (key d minor) (seed {seed}) (players (drums tight-kit) (lead cello))
  (section 8 full (drums {line})))"
        );
        let piece = crate::vau::piece_of("breakcore", seed, page)
            .unwrap_or_else(|e| panic!("{seed} {line}: {e}"));
        let song = crate::vau::song("page", &piece.page, books::shelf).unwrap();
        let all = drum_heads(&Heard {
            number: seed,
            piece,
            song,
        });
        let there = |k: &usize| {
            let end = *k as f64 + 1.0;
            stairs_at(&all, end - 0.5, end).is_some_and(|s| a_flight(&s.1))
        };
        (0..8).filter(there).collect()
    };
    let cuts = "(cuts cutting (loop amen))";
    let (mut had, mut cut_over, mut wrong) = (0, 0, Vec::new());
    for (kinds, seeds) in [("staircase stutter", 1..25), ("staircase", 25..33)] {
        for seed in seeds {
            let own = flights(cuts, kinds, seed);
            had += own.len();
            let kept = |line: &str| {
                let now = flights(line, kinds, seed);
                own.iter().filter(|k| now.contains(k)).count()
            };
            let now = kept(&format!("(develop switch (stutter 2) {cuts})"));
            if now < own.len() {
                wrong.push(format!("{kinds} {seed}: {now} of {own:?}"));
            }
            let planted = format!("(on 7/2 4 (eased (stutter 2)) {cuts})");
            cut_over += usize::from(kept(&planted) < own.len());
        }
    }
    println!("{had} flights, {cut_over} hands with one in the middle");
    assert!(had >= 40 && cut_over >= 4, "{had} {cut_over}");
    assert!(wrong.is_empty(), "{wrong:#?}");
    // It is cut elsewhere, not left out: a hand without stairs, in its middle.
    let edits = |line: &str| {
        let text = format!(
            "(use \"editor\") (use \"scene\")
(phrase amen (reel 150 0.3 (grid (kick \"X-----X---X-----\") (snare \"----X-------X---\"))))
(phrase cutting '(ways backwards))
(song t (bpm 170) (key d minor) (seed 3) (players (drums tight-kit)) (section 8 full (drums {line})))"
        );
        let s = crate::vau::song("page", &text, books::shelf).unwrap();
        let tape = |e: &&Event| matches!(e.what, What::Read(_));
        let own = s.music.events.iter().filter(tape);
        own.map(|e| (e.at, e.len, format!("{:?}", e.what)))
            .collect::<Vec<_>>()
    };
    let (with, without) = (
        edits(&format!("(develop switch (stutter 2) {cuts})")),
        edits(&format!("(on 7 8 (eased (stutter 2)) {cuts})")),
    );
    assert_ne!(with, without, "a switch has a middle");
}

/// In a song about stairs one flight can be followed: by the end of the first
/// drop it is said plainly, nothing else cut in its bar, the bass a step up
/// with every stair; and late in the song the very same tape comes back,
/// climbing, falling or doubled, and the bass goes with that.
#[test]
fn one_flight_is_said_plainly_and_comes_back() {
    let (mut about, mut ways, mut wrong) = (0, BTreeMap::new(), Vec::new());
    for h in some_edited(FLOWN, 2 * MANY) {
        let bar = h.song.meter.to_f64();
        let ends = |which: &str| -> Option<f64> {
            let open = format!("(flown {which} ");
            let s = (h.piece.steps.iter()).find(|s| s.said.starts_with(&open))?;
            Some(s.from + 4.0 * bar)
        };
        let (Some(first), Some(again)) = (ends("first"), ends("again")) else {
            continue;
        };
        about += 1;
        let all = drum_heads(&h);
        // The stretch of tape under each stair, and which way it goes.
        let stairs = |end: f64| -> Option<(String, Vec<Stair>)> {
            let (reel, starts) = stairs_at(&all, end - 0.5, end)?;
            let at = |k: usize| end - 0.5 + k as f64 / 8.0;
            let of = (starts.iter().enumerate())
                .filter_map(|(k, s)| {
                    let near = |x: &&(Q, Q, Read)| (x.0.to_f64() - at(k)).abs() < 1e-6;
                    let (_, _, r) = all.iter().find(near)?;
                    let low = if r.onward() { *s } else { s - 2.0 };
                    Some((low.round() as i64, r.onward(), r.cents))
                })
                .collect();
            Some((reel, of))
        };
        let bass = |end: f64| -> Vec<f32> {
            let mut out: Vec<(f64, f32)> = (h.song.music.events.iter())
                .filter(|e| e.part.as_deref() == Some("bass"))
                .filter_map(|e| match e.what {
                    What::Note { pitch, .. } => Some((e.at.to_f64(), pitch)),
                    _ => None,
                })
                .filter(|n| n.0 > end - 0.5 - 1e-6 && n.0 < end - 1e-6)
                .collect();
            out.sort_by(|a, b| a.0.total_cmp(&b.0));
            let mut out: Vec<f32> = out.into_iter().map(|n| n.1).collect();
            out.dedup();
            out
        };
        let drums = crate::vau::music::Music {
            len: h.song.music.len,
            events: (h.song.music.events.iter())
                .filter(|e| e.part.as_deref() == Some("drums"))
                .cloned()
                .collect(),
            told: Vec::new(),
        };
        // (What is done to the bar before its flight.)
        let before = |end: f64| -> String {
            let q = |t: f64| Q::sixteenths((t * 16.0).round() as i64);
            let own = drums.slice(q(end - bar), q(end - 0.5)).unwrap();
            crate::vau::tape::edits("any", &own).unwrap()
        };
        let mut drop_ends = f64::MAX;
        for e in &h.song.music.events {
            if let What::Section { role, .. } = &e.what
                && &**role == "full"
            {
                drop_ends = drop_ends.min(e.at.to_f64() + e.len.to_f64());
            }
        }
        let (a, b) = (stairs(first), stairs(again));
        let (Some((ra, a)), Some((rb, b))) = (a, b) else {
            wrong.push(format!("{}: no flight", h.number));
            continue;
        };
        let place = |v: &[Stair]| v.iter().map(|x| x.0).collect::<Vec<_>>();
        let mut back = place(&b);
        let falls = b.iter().all(|x| !x.1);
        if falls {
            back.reverse();
        }
        let plain = a.iter().all(|x| x.1 && x.2 == 0) && a.windows(2).all(|w| w[1].0 == w[0].0 + 1);
        let doubled = {
            let n = |end: f64| {
                let on =
                    |x: &&(Q, Q, Read)| (end - 0.5..end - 1e-6).contains(&(x.0.to_f64() + 1e-7));
                let of = all.iter().filter(on);
                of.map(|x| (16.0 * x.2.start(x.1).unwrap().to_f64()) as i64 + x.2.cue)
                    .collect::<Vec<_>>()
            };
            n(again).windows(2).filter(|w| w[0] == w[1]).count() == 4
        };
        let way = match () {
            () if falls => "falling",
            () if b.windows(2).all(|w| w[1].2 > w[0].2) => "climbing",
            () if doubled => "doubled",
            () => "plain",
        };
        *ways.entry(way).or_insert(0) += 1;
        let (up, then) = (bass(first), bass(again));
        let rises = |v: &[f32]| v.len() == 4 && v.windows(2).all(|w| w[1] > w[0]);
        let sinks = |v: &[f32]| v.len() == 4 && v.windows(2).all(|w| w[1] < w[0]);
        println!(
            "{} {ra}: bar {:.0} tape {a:?} bass {up:?}; bar {:.0} of {:.0} {way} {b:?} bass {then:?}",
            h.number,
            first / bar,
            again / bar,
            h.song.music.len.0.to_f64() / bar
        );
        let late = again > 0.6 * h.song.music.len.0.to_f64();
        for (ok, what) in [
            (plain, "not plain"),
            (first <= drop_ends + 1e-6, "after the first drop"),
            (
                !before(first).contains(['x', '-']),
                "another cut in its bar",
            ),
            (rises(&up), "the bass does not climb"),
            (late, "not late"),
            (ra == rb && place(&a) == back, "other tape"),
            (way != "plain", "the same again"),
            (
                if falls { sinks(&then) } else { rises(&then) },
                "the bass stays",
            ),
        ] {
            if !ok {
                wrong.push(format!("{} {what}: {}", h.number, before(first)));
            }
        }
    }
    println!("{about} of {} songs, {ways:?}", 2 * MANY);
    // (Of three ways dealt to so few songs one may be missing: twice as many are asked.)
    assert!(about >= 20 && ways.len() == 3, "{about} {ways:?}");
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// Each new thing done to tape is done in a good few songs.
#[test]
fn a_hand_is_on_the_tape() {
    let mut songs: BTreeMap<&str, usize> = BTreeMap::new();
    for h in heard() {
        let mut own = BTreeSet::new();
        for e in &h.song.music.events {
            let What::Read(r) = &e.what else { continue };
            match r.how {
                How::Moves(Speed::Bend(_)) => _ = own.insert("scratch"),
                How::Moves(_) => _ = own.insert("slide"),
                How::Smears(c) if c != synth::tape::Cloud::SMEAR => _ = own.insert("grains"),
                _ => {}
            }
            let copy = |e: &Event| matches!(e.what, What::Read(_));
            if r.reel.music.events.iter().any(copy) {
                own.insert("copy");
            }
        }
        for o in own {
            *songs.entry(o).or_default() += 1;
        }
    }
    for kind in ["scratch", "slide", "grains", "copy"] {
        let of = songs.get(kind).copied().unwrap_or(0);
        assert!(of * 100 >= 15 * MANY, "{kind}: {songs:?}");
    }
}

/// Air within eighty seconds, after a drop; and no song all of one drop.
#[test]
fn air_comes_soon_after_the_first_drop() {
    let mut late = Vec::new();
    for h in heard() {
        let bar = 240.0 / f64::from(h.song.bpm);
        let mut hot = false;
        let mut air = None;
        for s in &h.piece.score.chart.sections {
            hot |= s.name == "full" || s.name.starts_with("full");
            let calm = s.name.starts_with("still") || s.name.starts_with("quiet");
            if hot && calm {
                air = Some(s.span.from().to_f64() * bar);
                break;
            }
        }
        if air.is_none_or(|a| a > 80.0) {
            late.push((h.number, air));
        }
    }
    assert!(late.len() * 10 <= MANY, "{late:?}");
}

/// In a metre of less than four a bar's last edit is still at its end: the
/// bar is shorter, not cut off.
#[test]
fn a_shorter_bar_keeps_the_edit_at_its_end() {
    for (meter, end) in [("3/4", 12), ("7/8", 14)] {
        let text = format!(
            "(use \"editor\")
(phrase amen (reel 150 0.3 (grid (kick \"X-----X---X-----\") (snare \"----X-------X---\"))))
(phrase cutting '(ways roll))
(song t (bpm 170) (key d minor) (meter {meter}) (players (drums tight-kit))
  (section 8 rise (drums (cut-up cutting (loop amen))))
  (section 8 full (drums (loop amen))))"
        );
        for seed in 1..12 {
            let text = text.replace("(bpm 170)", &format!("(bpm 170) (seed {seed})"));
            let (_, told) = told("page", &text, books::shelf, false).unwrap();
            let ends: BTreeSet<i64> = (told.iter())
                .filter_map(|t| t.wrote.as_ref())
                .filter(|(said, _)| said.starts_with("(tightening "))
                .flat_map(|(_, wrote)| placed(wrote))
                .filter_map(|p| p.split_whitespace().nth(2).map(str::to_owned))
                .map(|q| match q.split_once('/') {
                    Some((a, b)) => 16 * a.parse::<i64>().unwrap() / b.parse::<i64>().unwrap(),
                    None => 16 * q.parse::<i64>().unwrap(),
                })
                .collect();
            assert_eq!(ends.last(), Some(&end), "{meter} {seed}: {ends:?}");
        }
    }
}

/// Whoever drops out before a hotter scene was playing in it.
#[test]
fn nobody_leaves_who_was_not_there() {
    let mut edges = 0;
    for h in edited(FLOWN) {
        let trees = read("page", &h.piece.page).unwrap();
        let song = trees.iter().find(|t| t.head() == Some("song")).unwrap();
        for s in song
            .list()
            .unwrap()
            .iter()
            .filter(|n| n.head() == Some("section"))
        {
            let lines = s.list().unwrap();
            for out in lines.iter().filter(|l| l.head() == Some("out")) {
                edges += 1;
                for who in out.list().unwrap().iter().skip(2) {
                    assert!(
                        lines.iter().any(|l| l.head() == who.word()),
                        "{}: {who} in {s}",
                        h.number
                    );
                }
            }
        }
    }
    assert!(edges >= 10, "{edges}");
}

/// How many of a part's notes and heads begin from bar `from` to bar `to`.
fn begun(song: &crate::vau::play::Song, who: &str, from: f64, to: f64) -> usize {
    (song.music.events.iter())
        .filter(|e| e.part.as_deref() == Some(who))
        .filter(|e| matches!(e.what, What::Note { .. } | What::Read(_)))
        .filter(|e| (from - 1e-6..to - 1e-6).contains(&e.at.to_f64()))
        .count()
}

/// A tune on tape is eight bars and a section may be sixteen: whoever listens
/// to the drums there still plays in its last quarter.
#[test]
fn whoever_listens_plays_to_the_end_of_a_long_section() {
    let text = "(use \"editor\") (use \"scene\")
(phrase cutting '(ways roll stutter))
(phrase hook (tune (1 4) (3 4) (5 4) (4 4) (2 4) (3 4) (6 4) (5 4)))
(phrase way (chords (1 2) (6 2) (4 2) (5 2)))
(phrase tape (reel 170 0.3 (lead hook)))
(phrase amen (reel 150 0.3 (grid (kick \"X-----X---X-----\") (snare \"----X-------X---\"))))
(song t (bpm 170) (key d minor) (seed 7)
  (players (drums tight-kit) (kick gabber-kick) (bass 808-bass) (lead cello) (deck tape-deck) (other tape-deck))
  (section 16 full
    (drums (loop amen))
    (kick (kick-under drums four (low (low (roots way)))))
    (bass (sub-under drums (loop (low (low (roots way))))))
    (lead (band-under drums (loop hook)))
    (deck (scene-stabbed tape))
    (other (scene-chopped tape))))";
    let s = crate::vau::song("page", text, books::shelf).unwrap_or_else(|e| panic!("{e}"));
    for who in ["kick", "bass", "lead", "deck", "other"] {
        for quarter in 0..4 {
            let from = f64::from(4 * quarter);
            assert!(
                begun(&s, who, from, from + 4.0) > 0,
                "{who} from bar {from}"
            );
        }
    }
}

/// The stabs are where the drums strike and nowhere else: not before a first
/// stroke that comes late, and not at all where nothing is struck.
#[test]
fn a_stab_waits_for_a_stroke() {
    for (kick, first) in [
        ("----------------|------X---------", Some(1.375)),
        ("----------------", None),
    ] {
        let text = format!(
            "(use \"editor\")
(phrase hook (tune (1 4) (3 4) (5 4) (4 4)))
(phrase tape (reel 170 0.3 (lead hook)))
(song t (bpm 170) (key d minor) (players (drums tight-kit) (lead cello) (deck tape-deck))
  (section 8 full
    (drums (reel 150 0.3 (grid (kick \"{kick}\") (hats \"x-x-x-x-x-x-x-x-\"))))
    (lead (loop hook))
    (deck (stabs drums tape))))"
        );
        let s = crate::vau::song("page", &text, books::shelf).unwrap_or_else(|e| panic!("{e}"));
        let mut at: Vec<f64> = (s.music.events.iter())
            .filter(|e| e.part.as_deref() == Some("deck"))
            .filter(|e| matches!(e.what, What::Read(_)))
            .map(|e| e.at.to_f64())
            .collect();
        at.sort_by(f64::total_cmp);
        assert_eq!(at.first().copied(), first, "{kick}: {at:?}");
        assert!(at.iter().all(|t| t.rem_euclid(2.0) == 1.375), "{at:?}");
    }
}

/// And in the songs: whoever has a line in a drop of twelve bars or more is
/// not gone by its last quarter.
#[test]
fn nobody_leaves_a_long_drop_early() {
    let (mut lines, mut gone) = (0, Vec::new());
    for h in edited(FLOWN) {
        let bar = h.song.meter.to_f64();
        for e in &h.song.music.events {
            let What::Section { role, .. } = &e.what else {
                continue;
            };
            let (at, len) = (e.at.to_f64(), e.len.to_f64());
            if &**role != "full" || len < 12.0 * bar - 1e-6 {
                continue;
            }
            for p in &h.song.players {
                if begun(&h.song, &p.name, at, at + len) == 0 {
                    continue;
                }
                lines += 1;
                let from = at + 0.75 * len;
                // (Or is still sounding there: a drone need not begin again.)
                let rings = (h.song.music.events.iter())
                    .filter(|e| e.part.as_deref() == Some(&*p.name))
                    .any(|e| {
                        let on = e.at.to_f64();
                        on < from && on + e.len.to_f64() > from + 1e-6
                    });
                if !rings && begun(&h.song, &p.name, from, at + len) == 0 {
                    gone.push(format!("{} {} bar {:.0}", h.number, p.name, at / bar + 1.0));
                }
            }
        }
    }
    println!("{lines} lines, {} gone", gone.len());
    assert!(lines >= 100 && gone.is_empty(), "{lines}: {gone:#?}");
}

/// In a finale everyone stands on the same chords, whether the bridge before
/// it came back from its own or not.
#[test]
fn a_finale_stands_on_one_ground() {
    let mut heard = BTreeMap::new();
    for (world, a, b) in [("gaze", "wall", "held"), ("war", "saw", "drone")] {
        let own = (50_000..50_400)
            .filter(|n| crate::vau::style("breakcore", *n).as_deref() == Some(world));
        for n in own.take(10) {
            let h = heard_of(n..n + 1).remove(0);
            let last = (h.song.music.events.iter())
                .filter(|e| matches!(&e.what, What::Section { role, .. } if &**role == "full"))
                .max_by_key(|e| e.at)
                .unwrap();
            let classes = |who: &str, from: f64, to: f64| -> BTreeSet<i64> {
                (h.song.music.events.iter())
                    .filter(|e| e.part.as_deref() == Some(who))
                    .filter(|e| e.at.to_f64() < to - 1e-6)
                    .filter(|e| e.at.to_f64() + e.len.to_f64() > from + 1e-6)
                    .filter_map(|e| match e.what {
                        What::Note { pitch, .. } => Some((pitch.round() as i64).rem_euclid(12)),
                        _ => None,
                    })
                    .collect()
            };
            let bar = h.song.meter.to_f64();
            let bars = (last.len.to_f64() / bar).round() as i64;
            for k in 0..bars {
                let from = last.at.to_f64() + k as f64 * bar;
                let (x, y) = (classes(a, from, from + bar), classes(b, from, from + bar));
                if x.is_empty() || y.is_empty() {
                    continue;
                }
                assert!(
                    x.is_subset(&y) || y.is_subset(&x),
                    "{world} {n} bar {k} of its finale: {x:?} {y:?}"
                );
                *heard.entry(world).or_insert(0) += 1;
            }
        }
    }
    assert!(
        heard.len() == 2 && heard.values().all(|n| *n > 40),
        "{heard:?}"
    );
}

/// Nobody plays for no longer than a breath, but where a song has ended.
#[test]
fn a_song_does_not_fall_silent() {
    let mut silent = Vec::new();
    for h in edited(FLOWN).into_iter().chain(heard_of(59_100..59_120)) {
        let bar = h.song.meter.to_f64();
        let mut on: Vec<(f64, f64)> = (h.song.music.events.iter())
            .filter(|e| {
                matches!(
                    e.what,
                    What::Note { .. } | What::Read(_) | What::Hit { .. } | What::Sweep { .. }
                )
            })
            .map(|e| (e.at.to_f64(), e.at.to_f64() + e.len.to_f64()))
            .collect();
        on.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut to = 0.0f64;
        for (a, b) in on {
            if a - to > 1.5 * bar {
                silent.push(format!(
                    "{} bars {:.1} to {:.1}",
                    h.number,
                    to / bar + 1.0,
                    a / bar + 1.0
                ));
            }
            to = to.max(b);
        }
        let end = h.song.music.len.0.to_f64();
        if end - to > 2.0 * bar {
            silent.push(format!("{} after bar {:.1}", h.number, to / bar + 1.0));
        }
    }
    assert!(silent.is_empty(), "{silent:#?}");
}

/// A build's last edit and an ending's stop are heard in any metre: neither
/// is written where a shorter bar is over already.
#[test]
fn a_build_and_an_ending_are_whole_in_any_metre() {
    for (meter, keep) in [("1", 16), ("7/8", 14), ("3/4", 12)] {
        let text = format!(
            "(use \"editor\") (use \"scene\")
(phrase amen (reel 150 0.3 (grid (kick \"X-----X---X-----\") (snare \"----X-------X---\"))))
(phrase cutting '(ways roll))
(song t (bpm 150) (key d minor) (meter {meter}) (players (drums tight-kit) (lead cello))
  (section 8 full (drums (develop build (stutter 2) (loop amen))))
  (section 8 close (drums (unwinding (loop amen)))))"
        );
        let s = crate::vau::song("page", &text, books::shelf).unwrap_or_else(|e| panic!("{e}"));
        let drums = crate::vau::music::Music {
            len: s.music.len,
            events: (s.music.events.iter())
                .filter(|e| e.part.as_deref() == Some("drums"))
                .cloned()
                .collect(),
            told: Vec::new(),
        };
        let bar = |k: i64| {
            let own = drums.slice(Q::sixteenths(keep * k), Q::sixteenths(keep * (k + 1)));
            own.unwrap()
        };
        let of = |kind: &str, k: i64| crate::vau::tape::edits(kind, &bar(k)).unwrap();
        let end = keep as usize;
        let build = of("stutter", 7) + &of("moved", 7);
        let last = |t: &str| {
            t.get(end - 4..end - 2)
                .is_some_and(|x| x.contains(['x', '-']))
        };
        assert!(last(&build) || last(&build[end..]), "{meter}: {build}");
        assert_eq!(of("brake", 15).get(end - 4..), Some("x---"), "{meter}");
    }
}

/// A written list spliced into another leaves its first word behind; one
/// that begins with no word is refused, not robbed of its first line.
#[test]
fn a_spliced_list_begins_with_a_word() {
    let text = |list: &str| {
        format!(
            "(op two-of () here '(ways ,@'{list}))\n(song t (bpm 120) (key d minor) (players (lead cello)) (section 2 full (lead (for k (count (two-of)) (hold 1)))))"
        )
    };
    crate::vau::song("page", &text("(lines (a 1) (b 2))"), books::shelf)
        .unwrap_or_else(|e| panic!("{e}"));
    let e = crate::vau::song("page", &text("((a 1) (b 2))"), books::shelf).unwrap_err();
    assert!(e.said.contains("begins with a word"), "{e}");
}

/// A song saves its strength: nothing in it is as hot as its finale.
#[test]
fn the_finale_is_the_hottest() {
    for h in edited(FLOWN) {
        // (The last hard section is the finale, whoever plays in it.)
        let hot: Vec<(String, f64)> = (h.song.music.events.iter())
            .filter_map(|e| match &e.what {
                What::Section { role, heat } => Some((role.to_string(), f64::from(*heat))),
                _ => None,
            })
            .collect();
        let last = hot.iter().rposition(|x| x.0 == "full").unwrap();
        let finale = hot[last].1;
        let others = (hot.iter().enumerate())
            .filter(|(k, _)| *k != last)
            .fold(0.0f64, |m, x| m.max(x.1.1));
        assert!(finale > others, "{}: {finale} after {others}", h.number);
    }
}

/// A drop may stop dead on its last bar, now and then: not one in four does.
#[test]
fn a_drop_seldom_stops_for_its_last_bar() {
    let (mut drops, mut stopped) = (0, Vec::new());
    for h in edited(FLOWN) {
        let bar = h.song.meter.to_f64();
        for e in &h.song.music.events {
            let What::Section { role, .. } = &e.what else {
                continue;
            };
            if &**role != "full" {
                continue;
            }
            drops += 1;
            let to = e.at.to_f64() + e.len.to_f64();
            let drums = begun(&h.song, "drums", to - bar, to);
            if drums == 0 {
                stopped.push(format!("{} bar {:.0}", h.number, to / bar));
            }
        }
    }
    assert!(
        drops >= 60 && stopped.len() * 4 <= drops,
        "{drops}: {stopped:?}"
    );
}

/// A finale lands on one: there is a kick there.
#[test]
fn a_finale_begins_with_a_kick() {
    let mut bare = Vec::new();
    let songs = edited(FLOWN).into_iter().chain(heard_of(67_071..67_072));
    for h in songs.chain(heard_of(67_086..67_087)) {
        // (The hard sections it ends in: a finale may be two.)
        let mut at = None;
        for e in &h.song.music.events {
            let What::Section { role, .. } = &e.what else {
                continue;
            };
            match (&**role, at) {
                ("full", None) => at = Some(e.at.to_f64()),
                ("full" | "close", _) => {}
                _ => at = None,
            }
        }
        let Some(at) = at else {
            continue;
        };
        let world = crate::vau::style("breakcore", h.number).unwrap_or_default();
        // (These four draw grooves that may begin with a rest.)
        if ["neurofunk", "melodic", "raggacore", "lolicore"].contains(&&*world) {
            continue;
        }
        let lands = (h.piece.beats.iter())
            .any(|b| matches!(b.what, crate::vau::Sound::Kick) && (b.at - at).abs() < 0.04);
        if !lands {
            bare.push(format!(
                "{} {world:?} bar {:.1}",
                h.number,
                at / h.song.meter.to_f64() + 1.0
            ));
        }
    }
    assert!(bare.is_empty(), "{bare:?}");
}

/// Nobody waits long for the next drop, in any of the ten worlds: seconds
/// without one, between a song's first and its last.
#[test]
fn the_next_drop_is_never_far() {
    const MOST: f64 = 32.0;
    let mut songs: BTreeMap<String, usize> = BTreeMap::new();
    let mut far = Vec::new();
    for n in 50_000..50_600 {
        let world = crate::vau::style("breakcore", n).unwrap();
        let had = songs.entry(world.clone()).or_default();
        if *had >= 20 {
            continue;
        }
        *had += 1;
        let trees = read("page", &crate::vau::page("breakcore", n).unwrap()).unwrap();
        let song = trees.iter().find(|t| t.head() == Some("song")).unwrap();
        let of = |n: &Node, k: usize| match n.list().and_then(|l| l.get(k)).map(|x| &x.form) {
            Some(Form::Num(q, _)) => q.to_f64(),
            other => panic!("{other:?}"),
        };
        let said = |head: &str| {
            let all = song.list().unwrap();
            of(all.iter().find(|x| x.head() == Some(head)).unwrap(), 1)
        };
        let bar = 240.0 * said("meter") / said("bpm");
        let (mut gap, mut dropped) = (0.0, false);
        for s in song
            .list()
            .unwrap()
            .iter()
            .filter(|x| x.head() == Some("section"))
        {
            if s.list().unwrap()[2].word() == Some("full") {
                if dropped && gap > MOST {
                    far.push(format!("{world} {n}: {gap:.0} s"));
                }
                (gap, dropped) = (0.0, true);
            } else {
                gap += of(s, 1) * bar;
            }
        }
    }
    assert!(
        songs.len() == 10 && songs.values().all(|n| *n == 20),
        "{songs:?}"
    );
    assert!(far.is_empty(), "{far:?}");
}
