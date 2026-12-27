//! The two kinds of living song in `songs/living-engines.vau`: whole songs,
//! each unlike the others, on a page of forty lines.

use super::super::books::{self, shelf};
use super::super::eval::{Eval, Here, Names, Value, World};
use super::super::prims::{mode, tonic};
use super::super::read::{Form, Node, page, read};
use super::super::sounds::Song;
use super::super::{Piece, Sound, WORDS, piece_of};
use super::{scenes, shape};
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

const SONGS: std::ops::Range<u64> = 80_200..80_240;
const KINDS: [&str; 3] = ["a-hammer", "an-engine", "a-stumble"];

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
            let book = ev.book;
            books::finished(&c, Song { book, number }).unwrap()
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
    let first = trees.iter().find(is).unwrap().list().unwrap()[2].clone();
    // (`(phrase theme motif)` is what the motif is.)
    match first.word() {
        Some(other) => self::first(p, other),
        None => first.to_string(),
    }
}

/// The page as its book wrote it: each player on the instrument they were hired
/// with, and none of the sounds drawn for them.
fn as_hired(p: &Piece) -> Vec<Node> {
    fn back(n: &Node, sounds: &BTreeMap<String, Node>) -> Node {
        match n.list() {
            Some(l) => n.saying(Form::List(l.iter().map(|x| back(x, sounds)).collect())),
            None => (n.word().and_then(|w| sounds.get(w)).cloned()).unwrap_or_else(|| n.clone()),
        }
    }
    let (mut sounds, mut theirs) = (BTreeMap::new(), Vec::new());
    for n in read("page", &p.page).unwrap() {
        let name = n.list().and_then(|l| l.get(1)?.word()).unwrap_or_default();
        if n.head() == Some("phrase") && name.starts_with("sound-of-") {
            let of = n.list().unwrap()[2].list().unwrap()[0].clone();
            sounds.insert(name.to_owned(), of);
        } else {
            theirs.push(n);
        }
    }
    theirs.iter().map(|n| back(n, &sounds)).collect()
}

/// What it has become, one after another, each from its bar.
fn became(p: &Piece, name: &str) -> Vec<(f64, String)> {
    let of = p.versions.iter().filter(|v| v.phrase == name);
    of.map(|v| (v.from, read("v", &v.text).unwrap()[0].to_string()))
        .collect()
}

/// A band that trips twice does not stand in the same hole again: no scene of
/// a stumble is played as one before it was.
#[test]
fn no_scene_of_a_stumble_is_played_again() {
    let (mut twice, mut wrong) = (0, Vec::new());
    for (n, p) in each("a-stumble") {
        twice += usize::from(p.page.matches("(accident break snare").count() == 2);
        let mut played = BTreeSet::new();
        for s in &p.score.chart.sections {
            let (from, to) = (s.span.from().to_f64(), s.span.to().to_f64());
            let here = |at: f64| ((at - from) * 16.0 + 0.1).floor() as i64;
            let mut all: Vec<String> = (p.beats.iter())
                .filter(|b| from <= b.at && b.at < to)
                .map(|b| format!("{} {} {:?}", here(b.at), b.who, b.what))
                .collect();
            all.sort();
            if !played.insert(all) {
                wrong.push(format!("{n} bar {}: {} again", from + 1.0, s.name));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    assert!(twice >= 3, "only {twice} of them trip twice");
}

#[test]
fn a_page_of_forty_lines_is_a_whole_song() {
    let mut wrong = Vec::new();
    for kind in KINDS {
        let (mut most, mut all, mut long) = (0, 0, Vec::new());
        for (n, p) in each(kind) {
            let lines = page(&as_hired(&p))
                .lines()
                .filter(|l| !l.is_empty())
                .count();
            (most, all) = (most.max(lines), all + lines);
            let seconds = p.score.chart.end.to_f64() * 240.0 / p.score.chart.bpm.get();
            long.push(seconds as i64);
            let mut say = |holds: bool, what: String| {
                if !holds {
                    wrong.push(format!("{kind} {n}: {what}"));
                }
            };
            // (Forty was asked of the first two.)
            let page = if kind == "a-stumble" { 56 } else { 40 };
            say(lines <= page, format!("{lines} lines"));
            say((90.0..=225.0).contains(&seconds), format!("{seconds:.0} s"));
            // One finale, the hottest, and something after it.
            let heats: Vec<f64> = (scenes(&p.page).iter()).map(|s| s.heat).collect();
            let hot = heats.iter().position(|h| *h == 1.0);
            say(
                hot == Some(heats.len() - 2),
                format!("no finale before its end: {heats:?}"),
            );
            // What moves the band is said plainly before it is changed, and
            // comes home for the finale.
            let bars = |k: usize| -> f64 { (scenes(&p.page)[..k].iter()).map(|s| s.bars).sum() };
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
                "theme", "picking", "cuts", "blades", "guests", "pit", "rush", "air", "way",
            ] {
                let mut was = None;
                for (from, now) in became(&p, name) {
                    let before = was.replace(now.clone());
                    let before = before.unwrap_or_else(|| first(&p, name));
                    say(before != now, format!("bar {from}: {name} changes nothing"));
                }
            }
            // No time round is like one before: nothing that is played is ever
            // again what it was, but for coming home.
            for name in ["theme", "picking", "pit", "rush"] {
                let mut all = became(&p, name);
                if home.contains(&name) {
                    all.pop();
                }
                let mut seen: BTreeSet<String> = BTreeSet::new();
                for (from, now) in all {
                    let again = !seen.insert(now.clone());
                    say(!again, format!("bar {from}: {name} is what it was: {now}"));
                }
            }
            // Two bars of a break of four stay whole.
            for (from, now) in became(&p, "cuts") {
                let whole = now.split(' ').filter(|w| w.trim_end_matches(')') == "run");
                say(whole.count() >= 2, format!("bar {from}: all cut: {now}"));
            }
            // Of its big scenes one at most is without the tune: the first.
            let bare: Vec<usize> = (scenes(&p.page).iter().enumerate())
                .filter(|(_, s)| s.role == "full")
                .filter(|(_, s)| !s.written.to_string().contains("(free theme)"))
                .map(|(k, _)| k)
                .collect();
            say(bare.len() <= 1, format!("no tune in scenes {bare:?}"));
            // In the finale there is another voice to the tune, on its chords.
            let shadow = became(&p, "shadow");
            let said = scenes(&p.page)[heats.len() - 2].written.to_string();
            let two = said.contains("(free theme)") && said.contains("(free shadow)");
            say(two && shadow.len() == 1, format!("one voice: {said}"));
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
            "a-stumble" => unlike(&|p| became(p, "stumble")[0].1.clone()),
            _ => unlike(&|p| first(p, "groove") + &first(p, "blades")),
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

/// Every note of a tune that is played is the degree that is lit for it, in
/// one octave or another, and one after another they go up where the text does
/// and down where it does. (Settled onto a chord they need not.)
pub(super) fn contour(p: &Piece) -> (usize, Vec<String>) {
    let trees = read("page", &p.page).unwrap();
    let song = trees.iter().find(|t| t.head() == Some("song")).unwrap();
    let line = |head: &str| {
        let all = song.list().unwrap();
        let of = all.iter().find(|l| l.head() == Some(head));
        of.unwrap().list().unwrap().to_vec()
    };
    let key = line("key");
    let mode = mode(key[2].word().unwrap()).unwrap();
    let steps: Vec<i64> = mode.steps().iter().map(|s| i64::from(*s)).collect();
    let tonic = i64::from(tonic(key[1].word().unwrap()).unwrap());
    let degree = |d: i64| {
        let n = steps.len() as i64;
        tonic + 12 * (d - 1).div_euclid(n) + steps[(d - 1).rem_euclid(n) as usize]
    };
    let (mut sung, mut wrong) = (0, Vec::new());
    let mut last: BTreeMap<&str, (f64, i64, f32)> = BTreeMap::new();
    for b in &p.beats {
        let Sound::Note(pitch) = b.what else { continue };
        if !matches!(&*b.who, "lead" | "upper" | "second") {
            continue;
        }
        // (What is lit for it: the shortest of a tune that begins with it.)
        let written = (p.lit.iter())
            .filter(|l| l.who.as_deref() == Some(&*b.who) && (l.from - b.at).abs() < 1e-6)
            .filter_map(|l| {
                let text = l.version.map_or(&p.page, |v| &p.versions[v as usize].text);
                let row = text.lines().nth(l.line as usize - 1)?;
                let at = row.char_indices().nth(l.col as usize - 1)?.0;
                let d = row[at..].strip_prefix('(')?.split(' ').next()?;
                Some((l.to - l.from, d.parse::<i64>().ok()?))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0));
        let Some((_, d)) = written else { continue };
        sung += 1;
        let off = (f64::from(pitch) - degree(d) as f64).rem_euclid(12.0);
        if off > 0.01 {
            wrong.push(format!(
                "bar {}: {} plays {pitch} for {d}",
                b.at + 1.0,
                b.who
            ));
        }
        // (Another scene may say it an octave up.)
        let scene = |at: f64| {
            let mut all = p.score.chart.sections.iter();
            all.rposition(|s| s.span.from().to_f64() <= at + 1e-6)
        };
        if let Some((at, was, before)) = last.insert(&b.who, (b.at, d, pitch))
            && b.at - at <= 1.0
            && scene(at) == scene(b.at)
            && (d - was).signum() != ((pitch - before) as i64).signum()
        {
            wrong.push(format!("bar {}: {was} {d} is {before} {pitch}", b.at + 1.0));
        }
    }
    (sung, wrong)
}

#[test]
fn the_tune_heard_is_the_tune_written_in_every_version() {
    let short = [
        include_str!("../../../songs/hand/glass-engine.vau"),
        include_str!("../../../songs/hand/iron-tide.vau"),
        include_str!("../../../songs/hand/lamp-river.vau"),
    ];
    let hand = short.map(|text| {
        let page = page(&read("page", text).unwrap());
        (0, piece_of("living", 0, page).unwrap())
    });
    let mut all = hand.to_vec();
    all.extend(KINDS.iter().flat_map(|k| each(k)));
    let mut wrong = Vec::new();
    for (n, p) in &all {
        let (sung, off) = contour(p);
        assert!(sung >= 20, "{n}: {sung} notes of a tune");
        if !off.is_empty() {
            wrong.push(format!(
                "{n} {}: {} of {sung}, {:?}",
                p.name,
                off.len(),
                off[0]
            ));
        }
    }
    assert!(wrong.is_empty(), "{}: {wrong:#?}", wrong.len());
    // Settled onto open chords, it is another tune, and is caught.
    let settled = short[1].replace("(free theme)", "theme");
    let p = piece_of("living", 0, settled).unwrap();
    let (sung, off) = contour(&p);
    println!("iron-tide settled: {} faults in {sung} notes", off.len());
    assert!(!off.is_empty());
}

#[test]
fn several_things_are_rewritten_at_once_every_so_often() {
    let page = "(use \"rewriting\") (phrase theme (tune (1 1) (2 1) (3 1) (4 1)))
        (phrase rule (then (lifted 1) (lifted 2)))
        (song t (bpm 120) (key d minor) (players (lead cello))
          (section 3 full 1 (lead (loop theme))
            (every 1 (rewrite theme rule) (rewrite rule turned-round))))";
    let p = piece_of("living", 0, page.to_owned()).unwrap();
    let all: Vec<(&str, f64)> = (p.versions.iter())
        .map(|v| (v.phrase.as_str(), v.from))
        .collect();
    let both = |at: f64| [("theme", at), ("rule", at)];
    assert_eq!(all, [both(1.0), both(2.0)].concat());
}

#[test]
fn a_section_has_so_many_rewritings_and_no_more() {
    let of = |lines: &str| {
        let page = format!(
            "(use \"rewriting\") (phrase theme (tune (1 1) (2 1) (3 1) (4 1)))
             (phrase other (tune (1 4)))
             (song t (bpm 120) (key d minor) (players (lead cello))
               (section 33 full 1 (lead (loop theme)) {lines}))"
        );
        piece_of("living", 0, page).map(|p| p.versions.len())
    };
    let one = "(every 1 (rewrite theme (lifted 1)))";
    let two = "(every 1 (rewrite theme (lifted 1)) (rewrite other (lifted 1)))";
    assert_eq!(of(one).unwrap(), 32);
    assert_eq!(of(two).unwrap(), 64);
    // However they are counted together: in one line, or in several.
    for more in [
        format!("{two} (at 2 (rewrite theme fuller))"),
        [one; 3].join(" "),
    ] {
        assert!(of(&more).unwrap_err().contains("more than 64"), "{more}");
    }
}

#[test]
fn a_style_of_any_genre_may_write_its_songs_wholly_itself() {
    use super::super::GENRES;
    // (What each genre draws its style by, and the style that is given.)
    let mut given = 0;
    for genre in GENRES.into_iter().filter(|g| *g != "living") {
        for n in 0..3 {
            let drawn = super::super::style(genre, n).unwrap();
            let book = genre.replace(' ', "-");
            let name = books::kind_book(&book, &drawn);
            assert!(shelf(&name).is_some(), "{genre}: {name}");
            // That style, with a song of its own; the others as they are.
            let own = "(op whole-song () here
              '(page (use \"forms\")
                (phrase theme (tune (1 4) (5 4)))
                (song ,(a-name) (style it-is-its-own) (bpm 120) (key d minor) (players (lead viola))
                  (section 8 full 1 (lead (loop (free theme)))))))";
            let books = move |asked: &str| {
                let text = shelf(asked)?;
                Some(if asked == name {
                    format!("{text}\n{own}")
                } else {
                    text
                })
            };
            let page = books::written(genre, n, books).unwrap();
            assert!(
                page.contains("(style it-is-its-own)"),
                "{genre} {n}: {page}"
            );
            piece_of("living", n, page).unwrap();
            given += 1;
        }
    }
    assert_eq!(given, 3 * (GENRES.len() - 1));
}

#[test]
fn a_stumble_is_on_no_page_and_its_song_is_made_of_it() {
    let (mut found, mut wrong) = (BTreeSet::new(), Vec::new());
    let (mut kits, mut when, mut answers) = (BTreeSet::new(), Vec::new(), 0);
    for (n, p) in each("a-stumble") {
        let mut say = |ok: bool, what: String| {
            if !ok {
                wrong.push(format!("{n}: {what}"));
            }
        };
        let all = became(&p, "stumble");
        let (from, figure) = &all[0];
        // (What the break fell over is not written anywhere before.)
        say(
            !p.page.contains(figure.as_str()),
            format!("{figure} is on the page"),
        );
        let struck = |who: &str, bar: f64, what: Sound| -> String {
            let at =
                |b: &&super::super::Beat| b.who == who && b.at >= bar - 0.02 && b.at < bar + 0.98;
            let mut steps = ['-'; 16];
            for b in p.beats.iter().filter(at).filter(|b| b.what == what) {
                steps[(((b.at - bar) * 16.0 + 0.3).floor().max(0.0) as usize).min(15)] = 'x';
            }
            steps.iter().collect()
        };
        let plain = figure.trim_matches('"').to_lowercase();
        // It keeps a straight face for eight bars and more: the backbeat, and
        // the same feet under it. Then it trips, once, in the last bar.
        let usual = "----x-------x---";
        let feet = struck("break", from - 2.0, Sound::Kick);
        for k in 2..=9 {
            let bar = from - f64::from(k);
            let snare = struck("break", bar, Sound::Snare);
            say(snare == usual, format!("bar {bar} is not plain: {snare}"));
            let kick = struck("break", bar, Sound::Kick);
            say(
                kick == feet,
                format!("bar {bar} has other feet: {kick}, {feet}"),
            );
        }
        let trip = struck("break", from - 1.0, Sound::Snare);
        say(
            trip == plain,
            format!("{figure} is not what it tripped on: {trip}"),
        );
        // It is no backbeat: something falls between two eighths.
        let apart = plain
            .chars()
            .zip(usual.chars())
            .filter(|(a, b)| a != b)
            .count();
        let between = plain.chars().skip(1).step_by(2).any(|c| c == 'x');
        say(apart > 1 && between, format!("{figure} is a backbeat"));
        // A bar of nobody; and what comes then is the snare, saying it again,
        // with the guitars there within six bars and not before.
        let in_the_air = (p.beats.iter()).filter(|b| b.at >= from - 0.02 && b.at < from + 0.98);
        say(in_the_air.count() == 0, format!("bar {from} is not silent"));
        let again = struck("break", from + 1.0, Sound::Snare);
        say(
            again == plain,
            format!("the snare says {again} and not {figure}"),
        );
        let guitars = p.beats.iter().find(|b| b.who == "guitars").unwrap().at;
        say(
            (from + 0.98..from + 6.0).contains(&guitars),
            format!("the guitars come at {guitars}, and it tripped before {from}"),
        );
        let with = struck("break", guitars.round(), Sound::Snare);
        say(
            with == plain,
            format!("beside the guitars the snare says {with}"),
        );
        // In the finale it is answered: its second bar is another.
        let reply = became(&p, "reply");
        say(!reply.is_empty(), "nothing answers it".into());
        // (Two strokes or more from it, at the last: else it only repeats.)
        if let Some((_, last)) = reply.last() {
            let steps = |s: &str| -> Vec<bool> {
                let s = s.trim_matches('"').to_lowercase();
                s.chars().map(|c| c == 'x').collect()
            };
            let (a, b) = (steps(figure), steps(last));
            let apart = a.iter().zip(&b).filter(|(a, b)| a != b).count();
            say(
                a.len() != b.len() || apart > 1,
                format!("{figure} is answered by {last}"),
            );
            answers += 1;
        }
        when.push(from / p.beats.iter().map(|b| b.at).fold(1.0, f64::max));
        let page = as_hired(&p);
        let song = page.iter().find(|t| t.head() == Some("song")).unwrap();
        let line = |head: &str| {
            let players = song
                .list()
                .unwrap()
                .iter()
                .find(|l| l.head() == Some("players"));
            let of = players
                .unwrap()
                .list()
                .unwrap()
                .iter()
                .find(|l| l.head() == Some(head));
            of.unwrap().list().unwrap()[1].to_string()
        };
        kits.insert(line("drums"));
        found.insert(plain);
    }
    when.sort_by(f64::total_cmp);
    println!(
        "{} stumbles of 40, {answers} answered; from {:.2} of the song to {:.2}, {:.2} in the middle",
        found.len(),
        when[0],
        when[39],
        when[20]
    );
    assert!(found.len() >= 30, "{} of 40: {found:?}", found.len());
    assert!(
        when[39] - when[0] > 0.2 && kits.len() > 1,
        "{when:?} {kits:?}"
    );
    assert!(wrong.is_empty(), "{}: {wrong:#?}", wrong.len());
}
