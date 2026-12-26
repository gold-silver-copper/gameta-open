//! Marks of witch house, read off what is played: each asked of forty songs
//! of a style, and of a song it was broken in on purpose.

use super::music::What;
use super::{Piece, Sound, books, song, styled};
use std::collections::BTreeSet;

const STYLES: &[&str] = &["drag", "chapel", "static", "hex"];
const SONGS: std::ops::Range<u64> = 96000..96040;

type Wrong = Option<String>;

fn seconds(p: &Piece, bars: f64) -> f64 {
    bars * 240.0 / p.score.chart.bpm.get()
}

/// A slide of the 808: when it sets out and ends (bars), and how far it goes
/// (half steps). It rings on out of the note before it, or it is no slide.
struct Slide {
    from: f64,
    to: f64,
    far: f32,
}

fn slides(p: &Piece) -> Vec<Slide> {
    let played = song("page", &p.page, books::shelf).unwrap();
    let mut low: Vec<(f64, f64, f32, bool)> = (played.music.events.iter())
        .filter(|e| e.part.as_deref() == Some("low808"))
        .filter_map(|e| match e.what {
            What::Note { pitch, joined, .. } => {
                let at = e.at.to_f64();
                Some((at, at + e.len.to_f64(), pitch, joined))
            }
            _ => None,
        })
        .collect();
    low.sort_by(|a, b| a.0.total_cmp(&b.0));
    (low.windows(2))
        .filter(|w| w[1].3 && (w[1].0 - w[0].1).abs() < 1e-6)
        .map(|w| Slide {
            from: w[1].0,
            to: w[1].1,
            far: w[1].2 - w[0].2,
        })
        .collect()
}

/// Seconds `808-screw` takes to slide.
const SLIDING: f64 = 0.9;

/// Its 808 slides, now and then: three half steps at the least, long enough to
/// arrive and to rest there; nothing low is struck until it has, and the first
/// kick over it comes down as it arrives, not a second later.
fn it_slides(p: &Piece) -> Wrong {
    let all = slides(p);
    let bars = p.score.chart.end.to_f64();
    if all.len() < 4 || all.len() as f64 > bars / 3.0 {
        return Some(format!("{} slides in {bars} bars", all.len()));
    }
    all.iter().find_map(|s| {
        let bar = s.from + 1.0;
        if s.far.abs() < 3.0 {
            return Some(format!("bar {bar:.2}: a slide of {}", s.far));
        }
        let long = seconds(p, s.to - s.from);
        if long < 2.0 * SLIDING {
            return Some(format!("bar {bar:.2}: a slide has {long:.2} s"));
        }
        let hit = p.beats.iter().find(|b| {
            let low = b.what == Sound::Kick || matches!(&*b.who, "low808" | "growl");
            let after = seconds(p, b.at - s.from);
            low && after > 0.03 && after < SLIDING - 0.05
        });
        if let Some(b) = hit {
            return Some(format!(
                "bar {:.2}: {} strikes in a slide",
                b.at + 1.0,
                b.who
            ));
        }
        let mut kicks = p.beats.iter().filter(|b| b.what == Sound::Kick);
        let lands = kicks.find(|b| s.from + 0.02 < b.at && b.at < s.to - 0.02)?;
        let late = seconds(p, lands.at - s.from) - SLIDING;
        (late > 0.35).then(|| format!("bar {bar:.2}: the kick is {late:.2} s after a slide"))
    })
}

/// A blow: a kick and an 808 within a sixty-fourth of each other, or a kick
/// where the 808 has slid to and rings. How many kicks have the 808 under
/// them, of how many where it plays at all.
fn blows(p: &Piece) -> (usize, usize) {
    let slid = slides(p);
    let low: Vec<f64> = (p.beats.iter())
        .filter(|b| b.who == "low808")
        .map(|b| b.at)
        .collect();
    let near = |at: f64, by: f64| low.iter().any(|l| (l - at).abs() < by);
    let kicks = p.beats.iter().filter(|b| b.what == Sound::Kick);
    let with: Vec<f64> = kicks.map(|b| b.at).filter(|at| near(*at, 1.0)).collect();
    let arrived = |at: f64| slid.iter().any(|s| s.from < at && at < s.to);
    let both = with.iter();
    let both = both.filter(|at| near(**at, 1.0 / 64.0) || arrived(**at));
    let both = both.count();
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
fn the_808_slides() {
    let mut wrong = Vec::new();
    for style in ["drag", "chapel"] {
        for n in SONGS {
            let p = styled("witch house", style, n).unwrap();
            wrong.extend(it_slides(&p).map(|w| format!("{style} {n}: {w}")));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    // One that only strikes, and one whose slides are struck through.
    let p = styled("witch house", "drag", SONGS.start).unwrap();
    let mut still = p.clone();
    still.page = p.page.replace(
        "(sliding slides toll way)",
        "(pulse toll (roots (low (low (low way)))))",
    );
    assert_ne!(still.page, p.page);
    assert!(it_slides(&still).is_some());
    let mut busy = p;
    let extra: Vec<_> = (slides(&busy).iter())
        .map(|s| super::Beat {
            at: s.from + 1.0 / 16.0,
            who: "growl".into(),
            what: Sound::Kick,
        })
        .collect();
    busy.beats.extend(extra);
    assert!(it_slides(&busy).is_some());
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
