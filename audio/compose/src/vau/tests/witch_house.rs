//! Marks of witch house, read off what is played: each asked of forty songs
//! of a style, and of a song it was broken in on purpose.

use super::{Piece, Sound, styled};
use std::collections::BTreeSet;

const STYLES: &[&str] = &["drag", "chapel", "static", "hex"];
const SONGS: std::ops::Range<u64> = 96000..96040;

type Wrong = Option<String>;

fn seconds(p: &Piece, bars: f64) -> f64 {
    bars * 240.0 / p.score.chart.bpm.get()
}

/// A blow: a kick and an 808 within a sixty-fourth of each other. How many
/// kicks have the 808 under them, of how many where it plays at all.
fn blows(p: &Piece) -> (usize, usize) {
    let low: Vec<f64> = (p.beats.iter())
        .filter(|b| b.who == "low808")
        .map(|b| b.at)
        .collect();
    let near = |at: f64, by: f64| low.iter().any(|l| (l - at).abs() < by);
    let kicks = p.beats.iter().filter(|b| b.what == Sound::Kick);
    let with: Vec<f64> = kicks.map(|b| b.at).filter(|at| near(*at, 1.0)).collect();
    let both = with.iter().filter(|at| near(**at, 1.0 / 64.0)).count();
    (both, with.len())
}

/// The kick and the 808 are one blow, nine times in ten.
fn one_blow(p: &Piece) -> Wrong {
    let (both, of) = blows(p);
    (of < 20 || both * 10 < of * 9).then(|| format!("{both} of {of} kicks have an 808"))
}

/// The first blow falls within 25 s, and it is as long as a song is.
fn it_begins(p: &Piece) -> Wrong {
    let first = p.beats.iter().find(|b| b.what == Sound::Kick);
    let at = first.map_or(f64::MAX, |b| seconds(p, b.at));
    let long = seconds(p, p.score.chart.end.to_f64());
    (at > 25.0 || !(90.0..=180.0).contains(&long))
        .then(|| format!("first blow at {at:.0} s of {long:.0}"))
}

/// It is low: half of what the lead sings is under the E over middle C.
fn low_down(p: &Piece) -> Wrong {
    let mut sung: Vec<f32> = (p.beats.iter())
        .filter(|b| b.who == "lead")
        .filter_map(|b| match b.what {
            Sound::Note(m) => Some(m),
            _ => None,
        })
        .collect();
    sung.sort_by(f32::total_cmp);
    let middle = sung.get(sung.len() / 2).copied().unwrap_or(127.0);
    (middle > 64.0).then(|| format!("its lead sings about {middle}"))
}

/// The page is there to be read.
fn short_enough(p: &Piece) -> Wrong {
    let lines = p.page.lines().count();
    (lines > 100).then(|| format!("a page of {lines} lines"))
}

/// Every law of every song of a style: all that is wrong at once.
fn hold(style: &str) {
    let laws = [one_blow, it_begins, low_down, short_enough];
    let mut wrong = Vec::new();
    let mut forms = BTreeSet::new();
    for n in SONGS {
        match styled("witch house", style, n) {
            Err(e) => wrong.push(e),
            Ok(p) => {
                let form = p.score.chart.sections.iter().map(|s| {
                    let (a, b) = (s.span.from().to_f64(), s.span.to().to_f64());
                    let own = p.beats.iter().filter(|x| a <= x.at && x.at < b);
                    let who: BTreeSet<&str> = own.map(|x| x.who.as_str()).collect();
                    format!("{} {who:?}", b - a)
                });
                forms.insert(form.collect::<Vec<_>>());
                wrong.extend(
                    laws.iter()
                        .filter_map(|law| law(&p))
                        .map(|w| format!("{style} {n}: {w}")),
                );
            }
        }
    }
    println!("{style}: {} forms of 40", forms.len());
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    assert!(forms.len() >= 36, "{style}: {} forms", forms.len());
}

#[test]
fn drag_is_witch_house() {
    hold("drag");
}

#[test]
fn chapel_is_witch_house() {
    hold("chapel");
}

#[test]
fn static_is_witch_house() {
    hold("static");
}

#[test]
fn hex_is_witch_house() {
    hold("hex");
}

/// Each mark catches the song that has not got it.
#[test]
fn a_mark_is_missed_where_it_is_not() {
    for style in STYLES {
        let p = styled("witch house", style, SONGS.start).unwrap();
        let but = |f: &dyn Fn(&mut Piece)| {
            let mut q = p.clone();
            f(&mut q);
            q
        };
        // Its 808 an eighth late; no blow for a minute; an octave up; padded out.
        let late = but(&|q| {
            let low = q.beats.iter_mut().filter(|b| b.who == "low808");
            low.for_each(|b| b.at += 1.0 / 8.0);
        });
        assert!(one_blow(&late).is_some(), "{style}");
        let slow = but(&|q| q.beats.retain(|b| b.what != Sound::Kick || b.at > 40.0));
        assert!(it_begins(&slow).is_some(), "{style}");
        let up = but(&|q| {
            for b in &mut q.beats {
                if let Sound::Note(m) = &mut b.what {
                    *m += 24.0;
                }
            }
        });
        assert!(low_down(&up).is_some(), "{style}");
        let long = but(&|q| q.page += &"\n;".repeat(100));
        assert!(short_enough(&long).is_some(), "{style}");
    }
}

/// The engine takes the song: its first bar, played. (A score can be whole and
/// its room still be larger than there is.)
fn sounds_at_all(score: &crate::pattern::score::Score) -> Wrong {
    let mut first = score.clone();
    first.chart.end = crate::pattern::time::Q::bars(1);
    crate::pattern::measure::render(&first, 0.0)
        .err()
        .map(|e| e.0)
}

#[test]
fn the_engine_plays_every_style() {
    for style in STYLES {
        for n in SONGS.take(3) {
            let p = styled("witch house", style, n).unwrap();
            assert_eq!(sounds_at_all(&p.score), None, "{style} {n}");
        }
    }
    // A room larger than the largest is refused, by the page or by the engine,
    // and that is seen here.
    let page = styled("witch house", "drag", SONGS.start).unwrap().page;
    let at = page.find("(hall ").unwrap();
    let end = at + page[at..].find(')').unwrap();
    let vast = format!("{}(hall 6 2.2{}", &page[..at], &page[end..]);
    let vast = super::piece_of("witch house", 0, vast);
    assert!(vast.is_err() || sounds_at_all(&vast.unwrap().score).is_some());
}
