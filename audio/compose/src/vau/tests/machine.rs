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

/// Songs nobody shaped the book on.
const SONGS: std::ops::Range<u64> = 7_000..7_024;

struct Heard {
    number: u64,
    piece: crate::vau::Piece,
    song: crate::vau::play::Song,
}

/// Songs for the stairs, which are followed on the tape itself.
const FLOWN: std::ops::Range<u64> = 50_000..50_024;

fn heard() -> Vec<Heard> {
    heard_of(SONGS)
}

fn heard_of(songs: std::ops::Range<u64>) -> Vec<Heard> {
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
                bad.push(format!("{} bar {:.2}", h.number, at.to_f64() + 1.0));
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
    let n = SONGS.count();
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

/// Whether each stair is begun a sixteenth of tape past the last, or each a
/// sixteenth before it.
fn a_flight(stairs: &[f64]) -> bool {
    let by = |d: f64| (stairs.windows(2)).all(|w| (w[1] - w[0] - d).abs() < 0.01);
    stairs.len() >= 3 && (by(1.0) || by(-1.0))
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
            let at = |q: &Q| ((s.from + q.to_f64()) * 16.0).round() as i64;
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
    for h in heard_of(FLOWN) {
        let all = drum_heads(&h);
        for (from, to) in flights_written(&h) {
            let stairs = stairs_at(&all, from as f64 / 16.0, to as f64 / 16.0);
            if stairs.as_ref().is_some_and(|s| a_flight(&s.1)) {
                heard += 1;
            } else {
                lost.push(format!(
                    "{} bar {:.2}: {:?}",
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
        assert!(of * 100 >= 15 * SONGS.count(), "{kind}: {songs:?}");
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
    assert!(late.len() * 10 <= SONGS.count(), "{late:?}");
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

/// A written list spliced into another leaves its first word behind; one
/// that begins with no word is refused, not robbed of its first line.
#[test]
fn a_spliced_list_begins_with_a_word() {
    let text = |list: &str| {
        format!(
            "(op more () here '(ways ,@'{list}))\n(song t (players (lead cello)) (section 2 full (lead (hold (count (more))))))"
        )
    };
    assert!(crate::vau::song("page", &text("(lines (a 1) (b 2))"), books::shelf).is_ok());
    let e = crate::vau::song("page", &text("((a 1) (b 2))"), books::shelf).unwrap_err();
    assert!(e.said.contains("begins with a word"), "{e}");
}
