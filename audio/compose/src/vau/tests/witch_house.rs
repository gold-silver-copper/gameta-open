//! Marks of witch house, read off what is played: each asked of forty songs
//! of a style, and of a song it was broken in on purpose.

use super::music::What;
use super::read::page;
use super::tests::as_hired;
use super::turned::own;
use super::{Piece, Sound, books, song, styled};
use std::collections::BTreeSet;
use synth::instruments::node::EightPreset;

const STYLES: &[&str] = &["drag", "chapel", "static", "hex"];
/// Those whose 808 slides.
const SLIDING: &[&str] = &["drag", "chapel"];
const SONGS: std::ops::Range<u64> = 96000..96040;

type Wrong = Option<String>;

fn seconds(p: &Piece, bars: f64) -> f64 {
    bars * 240.0 / p.score.chart.bpm.get()
}

/// A slide of the 808: when it sets out and ends (bars), how far it goes (half
/// steps), and how slow it says it is (seconds; none: as the 808 is made). It
/// rings on out of the note before it, or it is no slide.
struct Slide {
    from: f64,
    to: f64,
    far: f32,
    slow: Option<f32>,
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
    let says = |at: f64| {
        (played.music.events.iter().flat_map(own)).find_map(|e| match &e.what {
            What::Turn { word, to, .. }
                if &**word == "slide"
                    && e.part.as_deref() == Some("low808")
                    && (e.at.to_f64() - at).abs() < 1e-6 =>
            {
                to.map(|t| t.0)
            }
            _ => None,
        })
    };
    low.sort_by(|a, b| a.0.total_cmp(&b.0));
    (low.windows(2))
        .filter(|w| w[1].3 && (w[1].0 - w[0].1).abs() < 1e-6)
        .map(|w| Slide {
            from: w[1].0,
            to: w[1].1,
            far: w[1].2 - w[0].2,
            slow: says(w[1].0),
        })
        .collect()
}

/// Seconds until an 808, sliding so many half steps, is there: within half of
/// one, or, as one hears it longer that an octave still moves, within a fifth.
/// The way left falls to a twentieth in the seconds the note says, or in those
/// `808-screw` is made with.
fn arrives(s: &Slide) -> f64 {
    let screw = EightPreset::named("808 screw").unwrap();
    let far = f64::from(s.far.abs());
    let parts = if far < 12.0 { 2.0 } else { 5.0 };
    f64::from(s.slow.unwrap_or(screw.tone.slide)) / 20f64.ln() * (parts * far).ln()
}

/// How far off a kick and an arrival may be and are still one.
const AS_ONE: f64 = 0.06;

/// Its 808 slides, now and then: three half steps at the least, long enough to
/// arrive and to rest there; nothing low is struck until it has; and the kick
/// comes down as it arrives, or nowhere near. An octave is there before its
/// kick, and still is when the next blow comes.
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
        let there = arrives(s);
        let rests = seconds(p, s.to - s.from) - there;
        // (An octave's has its bar, and the next blow is a beat after the kick.)
        let least = if s.far.abs() < 12.0 { 0.8 } else { 0.4 };
        if rests < least {
            return Some(format!("bar {bar:.2}: a slide rests {rests:.2} s"));
        }
        p.beats.iter().find_map(|b| {
            let kick = b.what == Sound::Kick;
            let after = seconds(p, b.at - s.from);
            if !(kick || matches!(&*b.who, "low808" | "growl")) || after < 0.03 {
                return None;
            }
            let off = after - there;
            let (from, to) = if s.far.abs() < 12.0 {
                (-AS_ONE, AS_ONE)
            } else {
                (0.0, 0.2)
            };
            (off < from || kick && (to..0.4).contains(&off)).then(|| {
                let by = 1000.0 * off;
                format!("bar {bar:.2}: {} {by:.0} ms off its arrival", b.who)
            })
        })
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

/// What a book writes is there to be read. (The sounds drawn for its players are
/// not its own.)
fn short_enough(p: &Piece) -> Wrong {
    let lines = page(&as_hired(&p.page)).lines().count();
    (lines > 100).then(|| format!("a page of {lines} lines"))
}

/// Every law of every song of a style: all that is wrong at once.
fn hold(style: &str) {
    let mut laws = vec![one_blow, it_begins, low_down, short_enough];
    if SLIDING.contains(&style) {
        laws.extend([it_slides, it_falls_in_time]);
    }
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

/// How it falls, as a listener chose blind: five to nine half steps in some
/// 0.7 to 0.9 s and all of it after the snare in the middle of the bar; an
/// octave and more in about a second. And the second 808 stops for it on a
/// half of the bar, and is no blip before that.
fn it_falls_in_time(p: &Piece) -> Wrong {
    let played = song("page", &p.page, books::shelf).unwrap();
    let growl: Vec<(f64, f64)> = (played.music.events.iter())
        .filter(|e| e.part.as_deref() == Some("growl") && matches!(e.what, What::Note { .. }))
        .map(|e| (e.at.to_f64(), e.at.to_f64() + e.len.to_f64()))
        .collect();
    slides(p).iter().find_map(|s| {
        let (bar, takes) = (s.from + 1.0, arrives(s));
        let meets = s.from + takes / seconds(p, 1.0);
        let (least, most) = match s.far.abs() {
            far if far < 5.0 => (0.0, 0.7),
            far if far < 10.0 => (0.65, 0.9),
            far if far < 12.0 => (0.85, 1.0),
            _ => (1.1, 1.5),
        };
        if !(least..=most).contains(&takes) {
            return Some(format!("bar {bar:.2}: {} in {takes:.2} s", s.far));
        }
        let middle = (meets - 0.5 - 0.01).floor() + 0.5;
        if (5.0..10.0).contains(&s.far.abs()) && s.from < middle - 1e-6 {
            return Some(format!("bar {bar:.2}: {} through the snare", s.far));
        }
        let (at, end) = *(growl
            .iter()
            .filter(|g| g.0 < meets - 0.05 && g.1 > s.from - 0.5))
        .max_by(|a, b| a.0.total_cmp(&b.0))?;
        let halves = 2.0 * end;
        let blip = end - at < 0.125 - 1e-6 || (halves - halves.round()).abs() > 1e-6;
        (end - at < 0.5 - 1e-6 && blip)
            .then(|| format!("bar {:.2}: the second 808 is chopped", at + 1.0))
    })
}

#[test]
fn a_fall_that_is_out_of_time_is_heard() {
    // A second 808 that is all blips.
    let mut p = styled("witch house", "drag", SONGS.start).unwrap();
    p.page = p.page.replace(
        "(growling tread)",
        "(pulse \"X.-.X.-.X.-.X.-.\" (roots way))",
    );
    assert!(it_falls_in_time(&p).is_some());
}

#[test]
fn a_slide_that_is_none_is_heard() {
    // One that only strikes, and one whose slides are struck through.
    let still = styled("witch house", "static", SONGS.start).unwrap();
    assert!(it_slides(&still).is_some());
    let p = styled("witch house", "drag", SONGS.start).unwrap();
    let mut busy = p;
    let extra: Vec<_> = (slides(&busy).iter())
        .map(|s| super::Beat {
            at: s.from + 1.0 / 16.0,
            who: "growl".into(),
            what: Sound::Kick,
        })
        .collect();
    // 96006's fall as it was, there on the third beat with the kick and half a
    // step sharp; and as it is.
    let fall = |hangs: &str, falls: &str, kick: &str| {
        let page = format!(
            "(song slides (bpm 110) (key e minor) (players (kick tr808) (low808 808-screw))
(section 16 full 0.7 (kick (loop (grid (kick \"{kick}|X---------------|X---------------|X---------------\"))))
  (low808 (loop (low (low (tune (8 {hangs} hard) (1 {falls} joined) (1 4) (1 4) (1 4))))))))"
        );
        it_slides(&super::piece_of("witch house", 0, page).unwrap())
    };
    assert!(fall("1/4", "15/4", "X-------X-------").is_some());
    assert_eq!(fall("1/2", "7/2", "X-----------X---"), None);
    let mut late = busy.clone();
    busy.beats.extend(extra);
    assert!(it_slides(&busy).is_some());
    for b in late.beats.iter_mut().filter(|b| b.what == Sound::Kick) {
        b.at += 0.05;
    }
    assert!(it_slides(&late).is_some());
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

#[test]
fn lawscan_rows() {
    for c in super::chairs::CHAIRS {
        let all: Vec<String> = super::chairs::who_can(c, None, (0, 0)).iter().map(|r| format!("{} {} {:?}", r.name, r.kin, r.reach.unwrap_or((0.0, 0.0)))).collect();
        println!("CHAIR {}: {}", c.0, all.join("; "));
    }
    panic!("counted");
}
