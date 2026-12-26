//! The two kinds of living song in `songs/living-engines.vau`: whole songs,
//! each unlike the others, on a page of forty lines.

use super::super::books::{self, shelf};
use super::super::eval::{Eval, Here, Names, Value, World};
use super::super::metre::fitted;
use super::super::read::{Node, page, read};
use super::super::{Piece, WORDS, piece_of};
use super::{scenes, shape};
use std::collections::BTreeSet;
use std::rc::Rc;

const SONGS: std::ops::Range<u64> = 80_200..80_240;
const KINDS: [&str; 2] = ["a-hammer", "an-engine"];

/// The page of song `number` of a kind, as its op writes it.
fn written(kind: &str, number: u64) -> String {
    let mut ev = Eval::new(Box::new(shelf));
    ev.song.seed = seed::mix(seed::from_text("living"), number);
    ev.number = number;
    ev.book = seed::from_text("living");
    let here = Here {
        names: Rc::new(Names::default()),
        world: Rc::new(World::default()),
    };
    ev.learn(WORDS, &here).unwrap();
    let text = "(use \"living\") (use \"living-engines\")";
    ev.text("engines", text, &here).unwrap();
    let call = read("engines", &format!("({kind})")).unwrap();
    match ev.eval(&call[0], &here) {
        Ok(Value::Code(c)) => {
            let all = &c.list().unwrap()[1..];
            page(&fitted(all.iter().map(|n| books::hired(n, all)).collect()))
        }
        Ok(other) => panic!("{kind} {number} wrote {}", other.kind()),
        Err(f) => panic!("{kind} {number}: {f}"),
    }
}

fn each(kind: &str) -> Vec<(u64, Piece)> {
    SONGS
        .map(|n| {
            let page = written(kind, n);
            let p = piece_of("living", n, page.clone());
            (n, p.unwrap_or_else(|e| panic!("{kind} {e}\n{page}")))
        })
        .collect()
}

/// What a phrase of the page is at first.
fn first(p: &Piece, name: &str) -> String {
    let trees = read("page", &p.page).unwrap();
    let is = |t: &&Node| t.head() == Some("phrase") && t.list().unwrap()[1].word() == Some(name);
    trees.iter().find(is).unwrap().list().unwrap()[2].to_string()
}

/// What it has become, one after another, each from its bar.
fn became(p: &Piece, name: &str) -> Vec<(f64, String)> {
    let of = p.versions.iter().filter(|v| v.phrase == name);
    of.map(|v| (v.from, read("v", &v.text).unwrap()[0].to_string()))
        .collect()
}

#[test]
fn a_page_of_forty_lines_is_a_whole_song() {
    let mut wrong = Vec::new();
    for kind in KINDS {
        let (mut most, mut all, mut long) = (0, 0, Vec::new());
        for (n, p) in each(kind) {
            let lines = p.page.lines().filter(|l| !l.is_empty()).count();
            (most, all) = (most.max(lines), all + lines);
            let seconds = p.score.chart.end.to_f64() * 240.0 / p.score.chart.bpm.get();
            long.push(seconds as i64);
            let mut say = |holds: bool, what: String| {
                if !holds {
                    wrong.push(format!("{kind} {n}: {what}"));
                }
            };
            say(lines <= 40, format!("{lines} lines"));
            say((90.0..=225.0).contains(&seconds), format!("{seconds:.0} s"));
            // One finale, the hottest, and something after it.
            let heats: Vec<f64> = (scenes(&p.page).iter())
                .map(|s| s.list().unwrap()[3].to_string().parse().unwrap())
                .collect();
            let hot = heats.iter().position(|h| *h == 1.0);
            say(
                hot == Some(heats.len() - 2),
                format!("no finale before its end: {heats:?}"),
            );
            // What moves the band is said plainly before it is changed, and
            // comes home for the finale.
            let bars = |k: usize| -> f64 {
                (scenes(&p.page)[..k].iter())
                    .map(|s| s.list().unwrap()[1].to_string().parse::<f64>().unwrap())
                    .sum()
            };
            let finale = bars(heats.len() - 2);
            let home: &[&str] = match kind {
                "a-hammer" => &["theme", "picking"],
                _ => &["theme"],
            };
            for name in home {
                let (first, all) = (first(&p, name), became(&p, name));
                let ways: BTreeSet<&String> = all.iter().map(|v| &v.1).collect();
                say(ways.len() >= 3, format!("{name}: {} ways", ways.len()));
                let last = all.last().unwrap();
                say(last.1 == first, format!("{name} never comes home"));
                say(last.0 <= finale, format!("{name} comes home late"));
                let away = all.iter().any(|v| v.1 != first);
                say(away, format!("{name} never leaves"));
                say(
                    all[0].0 >= 4.0,
                    format!("{name} changes at bar {}", all[0].0),
                );
            }
            // Nothing is rewritten to what it was.
            for name in [
                "theme", "picking", "cuts", "rule", "pit", "rush", "air", "stomp",
            ] {
                let mut was = None;
                for (from, now) in became(&p, name) {
                    let before = was.replace(now.clone());
                    let before = before.unwrap_or_else(|| first(&p, name));
                    say(before != now, format!("bar {from}: {name} changes nothing"));
                }
            }
        }
        long.sort_unstable();
        println!(
            "{kind}: at most {most} lines, {} on average; {} to {} s, {} in the middle",
            all / 40,
            long[0],
            long[39],
            long[20]
        );
    }
    assert!(wrong.is_empty(), "{}: {wrong:#?}", wrong.len());
}

#[test]
fn no_two_of_a_kind_are_alike() {
    for kind in KINDS {
        let all = each(kind);
        let unlike = |of: &dyn Fn(&Piece) -> String| -> usize {
            let ways: BTreeSet<String> = all.iter().map(|(_, p)| of(p)).collect();
            ways.len()
        };
        let forms = unlike(&|p| format!("{:?}", shape(&p.page)));
        let ways = unlike(&|p| first(p, "way"));
        let tunes = unlike(&|p| first(p, "theme"));
        let strings = match kind {
            "a-hammer" => unlike(&|p| first(p, "picking")),
            _ => unlike(&|p| first(p, "groove") + &first(p, "rule")),
        };
        let edits = unlike(&|p| {
            let said: Vec<&str> = p.versions.iter().map(|v| v.said.as_str()).collect();
            said.join(" ")
        });
        println!(
            "{kind}: of 40, {forms} forms, {ways} chords, {tunes} tunes, {strings} strings, {edits} ways of editing"
        );
        assert!(forms >= 36, "{kind}: {forms} forms");
        assert!(tunes >= 36, "{kind}: {tunes} tunes");
        assert!(edits >= 36, "{kind}: {edits} ways of editing");
    }
}
