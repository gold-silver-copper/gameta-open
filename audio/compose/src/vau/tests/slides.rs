//! What `slides` does for any genre: an 808 that is there on time, whatever
//! its scale, its chords and how fast it slides.

use super::music::What;
use super::turned::own;
use super::{books, song};

const BPM: f64 = 140.0;
const WAY: &str = "(chords (1 4) (6 4) (4 4) (1 4) (3 4) (7 4) (4 4) (1 4))";

/// A note of the 808: when it sets out and ends (bars), its pitch, whether it
/// slides there, and how slowly it says it does (seconds).
#[derive(Debug, PartialEq)]
struct Low {
    from: f64,
    to: f64,
    pitch: f32,
    joined: bool,
    slow: Option<f32>,
}

/// Eight bars of an 808 that is brought in by `landing-in`, bar `onto` of them
/// slid onto (0: none).
fn low(scale: &str, seconds: f64, onto: usize, way: &str) -> Result<Vec<Low>, String> {
    let edit = match onto {
        0 => String::new(),
        _ => format!("(rewrite line (slid-onto {onto}))"),
    };
    let page = format!(
        "(use \"rewriting\") (use \"trapping\") (use \"slides\")
(phrase way {way})
(phrase line (seq (tune (^1 4)) (tune (^1 3) (^5 1)) (tune (^1 2) (^1 2)) (tune (^3 4))
  (tune (^1 4)) (tune (^1 4)) (tune (^1 3) (^8 1)) (tune (^1 4))))
(song slides (bpm {BPM}) (key e minor) (players (low808 808-glide))
(section 8 full 0.7 (over way) {edit} (low808 (landing-in {seconds} {scale} line way))))"
    );
    let played = song("page", &page, books::shelf).map_err(|e| e.to_string())?;
    let events = &played.music.events;
    let mut low: Vec<Low> = (events.iter())
        .filter_map(|e| match e.what {
            What::Note { pitch, joined, .. } => Some(Low {
                from: e.at.to_f64(),
                to: e.at.to_f64() + e.len.to_f64(),
                pitch,
                joined,
                slow: (events.iter().flat_map(own)).find_map(|t| match &t.what {
                    What::Turn { word, to, .. } if &**word == "slide" && t.at == e.at => {
                        to.map(|t| t.0)
                    }
                    _ => None,
                }),
            }),
            _ => None,
        })
        .collect();
    low.sort_by(|a, b| a.from.total_cmp(&b.from));
    Ok(low)
}

#[test]
fn an_808_is_there_on_the_blow_however_fast_it_slides() {
    let struck = low("minor", 0.35, 0, WAY).unwrap();
    assert_eq!(struck.len(), 11);
    for seconds in [0.2, 0.35, 0.9] {
        // (Out of a root, out of a fifth, and onto a third.)
        for (bar, whole) in [(2, false), (3, false), (4, true), (7, false)] {
            let slid = low("minor", seconds, bar, WAY).unwrap();
            assert_eq!(slid.len(), struck.len(), "bar {bar}");
            let k = slid.iter().position(|n| n.joined).expect("nobody slides");
            assert_eq!(slid.iter().filter(|n| n.joined).count(), 1);
            let far = f64::from((slid[k].pitch - slid[k - 1].pitch).abs());
            // (Where there is little room it says that it is faster.)
            let slow = slid[k].slow.map_or(seconds, f64::from);
            let there = slid[k].from * 240.0 / BPM + slow / 20f64.ln() * (2.0 * far).ln();
            // (A whole bar of it is met two beats in.)
            let blow = struck[k].from + if whole { 0.5 } else { 0.0 };
            let off = there - blow * 240.0 / BPM;
            assert!(off.abs() < 0.03, "{seconds} s, bar {bar}: {off:.3} s off");
            // Nobody else is moved.
            for (i, (a, b)) in slid.iter().zip(&struck).enumerate() {
                assert_eq!(a.pitch, b.pitch, "bar {bar}, note {i}");
                assert!(i == k || a.from == b.from, "bar {bar}, note {i}");
                assert!(i + 1 == k || a.to == b.to, "bar {bar}, note {i}");
            }
        }
    }
}

#[test]
fn it_goes_down_with_the_chords() {
    let above = low("minor", 0.35, 3, WAY).unwrap();
    let mut under = low("minor", 0.35, 3, &format!("(fallen {WAY})")).unwrap();
    assert_ne!(above, under);
    for n in &mut under {
        n.pitch += 1.0;
    }
    assert_eq!(above, under);
}

#[test]
fn a_scale_it_does_not_know_is_refused() {
    for scale in ["minor", "phrygian", "harmonic", "locrian"] {
        low(scale, 0.35, 3, WAY).unwrap();
    }
    let said = low("dorian", 0.35, 3, WAY).unwrap_err();
    assert!(said.contains("no-808-knows-this-scale"), "{said}");
}

/// Where a player is heard (bars), which is not where it is written if it swings.
fn heard(p: &super::Piece, who: &str) -> Vec<f64> {
    (p.score.parts().iter())
        .filter(|(name, _)| name.split(' ').next() == Some(who))
        .filter_map(|(_, part)| match part {
            crate::pattern::score::Part::Voiced { voice, .. } => Some(voice.placed()),
            _ => None,
        })
        .flatten()
        .map(|n| n.0.to_f64())
        .collect()
}

/// The long glides of a trap song: when each sets out, as the band swings, and
/// lands (seconds), and how far down it goes (half steps).
fn long_glides(p: &super::Piece) -> Vec<(f64, f64, f32)> {
    let played = song("page", &p.page, books::shelf).unwrap();
    let bar = 240.0 / f64::from(played.bpm);
    let heard = heard(p, "low808");
    let mut low: Vec<(f64, f32, bool, f64)> = Vec::new();
    for e in &played.music.events {
        let What::Note { pitch, joined, .. } = e.what else {
            continue;
        };
        if e.part.as_deref() != Some("low808") {
            continue;
        }
        let slow = (played.music.events.iter().flat_map(own)).find_map(|t| match &t.what {
            What::Turn { word, to, .. } if &**word == "slide" && t.at == e.at => to.map(|t| t.0),
            _ => None,
        });
        let at = e.at.to_f64();
        let off = |x: &f64| (x - at).abs();
        let seat = heard
            .iter()
            .copied()
            .min_by(|a, b| off(a).total_cmp(&off(b)));
        low.push((
            seat.filter(|x| off(x) < 1.0 / 16.0).unwrap_or(at) * bar,
            pitch,
            joined,
            slow.map_or(0.9, f64::from),
        ));
    }
    low.sort_by(|a, b| a.0.total_cmp(&b.0));
    (low.windows(2).filter(|w| w[1].2))
        .map(|w| {
            let down = w[0].1 - w[1].1;
            let way = w[1].3 / 20f64.ln() * (2.0 * f64::from(down.abs())).ln();
            (w[1].0, w[1].0 + way, down)
        })
        .collect()
}

/// Whether it falls too little for a long glide, or too quickly.
fn is_none(&(from, to, down): &(f64, f64, f32)) -> bool {
    down < 5.0 || to - from < 1.2
}

/// Whether the scene with the glide leads into a rise, or is the only breath
/// between drops that would be three on end without it.
fn leads_on(scenes: &[&str], k: usize) -> bool {
    let is_drop = |s: &&&str| s.starts_with("full");
    let before = scenes[..k].iter().rev().take_while(is_drop).count();
    let after = scenes[k + 1..].iter().take_while(is_drop).count();
    let rises = scenes.get(k + 1).is_some_and(|s| s.starts_with("rise"));
    rises || before > 0 && after > 0 && before + after >= 3
}

/// A glide that could have stood before the rise and does not is found.
#[test]
fn a_glide_that_leads_nowhere_is_heard() {
    let at = |form: &str| {
        let scenes: Vec<&str> = form.split(' ').collect();
        let k = scenes.iter().position(|s| *s == "still").unwrap();
        leads_on(&scenes, k)
    };
    assert!(at("open full full quiet full still rise full close"));
    assert!(at("open full full still full quiet rise full close"));
    assert!(!at("open full full still quiet full rise full close"));
    assert!(!at("open full still full quiet rise full close"));
    assert!(!at("open full full full still quiet rise full close"));
    assert!(!at("open rise full full still"));
}

/// How long a glide takes is what its note says, and only where it says nothing
/// what its 808 is made with: told another time it is another glide, and told a
/// quick one it is no long one.
#[test]
fn a_glide_told_another_time_is_another_glide() {
    let told = |slide: &str| {
        let page = format!(
            "(song slides (bpm {BPM}) (key e minor) (players (low808 808-glide))
(section 4 still 0.4 (low808 (low (low (tune (8 4 hard) (1 8 joined {slide}) (- 4)))))))"
        );
        let p = super::piece_of("trap", 0, page).unwrap_or_else(|e| panic!("{slide}: {e}"));
        let all = long_glides(&p);
        assert_eq!(all.len(), 1, "{slide}: {all:?}");
        assert_eq!(all[0].2, 12.0, "{slide}");
        all[0]
    };
    let long = |g: (f64, f64, f32)| g.1 - g.0;
    let (slow, slower, quick, own) = (
        told("(slide 1.5)"),
        told("(slide 3)"),
        told("(slide 0.3)"),
        told(""),
    );
    assert!((long(slower) / long(slow) - 2.0).abs() < 1e-3);
    assert!((long(slow) / long(own) - 1.5 / 0.9).abs() < 1e-3);
    assert!(!is_none(&slow) && !is_none(&slower));
    assert!(is_none(&quick), "{quick:?}");
}

/// How late a glide is for the middle of the third bar of the scene it is in,
/// which begins at bar `from` (seconds).
fn late(glide: &(f64, f64, f32), from: f64, bar: f64) -> f64 {
    glide.1 - (from + 2.5) * bar
}

/// A band that swings takes a glide with it that sets out on an odd sixteenth,
/// and it is late; one that sets out on an eighth is not moved.
#[test]
fn a_glide_that_swings_is_late() {
    let bar = 240.0 / 118.0;
    let lands = |swing: u32, before: &str, after: &str| {
        let page = format!(
            "(use \"forms\") (song slides (bpm 118) (key e minor) (swing {swing}) (players (kick tr808) (low808 808-glide))
(section 4 still 0.4 (kick (loop (grid (kick \"X--X----X--X---X\"))))
  (low808 (low (low (tune (8 {before} hard) (1 {after} joined (slide 1.9))))))))"
        );
        let p = super::piece_of("trap", 0, page).unwrap_or_else(|e| panic!("{swing}: {e}"));
        let all = long_glides(&p);
        assert_eq!(all.len(), 1, "{swing}: {all:?}");
        late(&all[0], 0.0, bar)
    };
    // (Six tenths of a pair of sixteenths, not half: a fifth of one is late.)
    let odd = lands(60, "27/4", "37/4") - lands(50, "27/4", "37/4");
    assert!((odd - 0.2 * bar / 16.0).abs() < 2e-3, "{odd}");
    let even = lands(60, "13/2", "19/2") - lands(50, "13/2", "19/2");
    assert!(even.abs() < 1e-6, "{even}");
}

/// In a song that swings, a glide is there when the kick it meets is played;
/// one that sets out where it did before the band swung is late for it.
#[test]
fn a_glide_meets_the_kick_as_it_is_played() {
    let bar = 240.0 / 109.0;
    let off = |low: &str| {
        let page = format!(
            "(use \"rewriting\") (use \"trapping\") (use \"slides\")
(phrase way (chords (1 4) (1 4) (1 4) (1 4) (1 4) (1 4) (1 4) (1 4)))
(song slides (bpm 109) (key e minor) (swing 57) (players (kick tr808) (low808 808-glide))
(section 4 still 0.4 (over way) (kick (grid (kick \"X---------------|----------------|--------X-------|----------------\")))
  (low808 {low})))"
        );
        let p = super::piece_of("trap", 0, page).unwrap_or_else(|e| panic!("{low}: {e}"));
        let all = long_glides(&p);
        assert_eq!(all.len(), 1, "{low}: {all:?}");
        assert_eq!(all[0].2, 12.0, "{low}");
        let kicks = heard(&p, "kick");
        let blow = kicks.iter().find(|k| (**k - 2.5).abs() < 1.0 / 32.0);
        all[0].1 - blow.expect("nobody plays the kick") * bar
    };
    let now = off("(loop (one-long-glide 11/5 minor way))");
    assert!(now.abs() < 0.03, "{now:.3} s off");
    let then = off(
        "(free (low (low (low (tune (1 4 hard) (8 29/16) (1 99/16 joined hard (slide 2.2)) (1 4))))))",
    );
    assert!(then > 0.03, "{then:.3} s off");
}

/// How far a fall is from where it should be, nearly there (seconds): on a half
/// of a bar; one of an octave a sixteenth after a beat, before its kick.
fn off_its_blow(fall: &(f64, f64, f32), bar: f64) -> f64 {
    let parts = if fall.2.abs() < 12.0 { 2.0 } else { 16.0 };
    let at = parts * fall.1 / bar;
    (at - at.round()) * bar / parts
}

/// Drag swings, and its 808 falls by the second: it is there on the blow all the
/// same, in a scene at half its pace too.
#[test]
fn drags_falls_are_there_however_it_swings() {
    let (mut wrong, mut swung) = (Vec::new(), 0);
    // (The last four were 35 to 46 ms off.)
    for n in (96_000..96_040u64).chain([93_036, 93_058, 93_107, 93_113]) {
        let p = super::styled("witch house", "drag", n).unwrap_or_else(|e| panic!("{n}: {e}"));
        let bar = 240.0 / p.score.chart.bpm.get();
        swung += usize::from(!p.page.contains("(swing 50)"));
        for fall in long_glides(&p).iter().filter(|g| g.2.abs() >= 3.0) {
            let off = off_its_blow(fall, bar);
            if off.abs() > 0.03 {
                let at = fall.0 / bar + 1.0;
                wrong.push(format!("{n}, bar {at:.2}: {:.0} ms off", 1e3 * off));
            }
        }
    }
    println!("drag: {swung} of 44 swing");
    assert!(swung >= 15, "{swung} of 44 swing");
    assert!(wrong.is_empty(), "{wrong:#?}");
    // One that sets out where 93058's did.
    let page = "(song slides (bpm 109) (key e minor) (swing 57) (players (kick tr808) (low808 808-screw))
(section 2 full 0.7 (kick (loop (grid (kick \"X--X----X--X---X\")))) (low808 (low (low (tune (5 21/8 hard) (1 43/8 joined)))))))";
    let p = super::piece_of("witch house", 0, page.into()).unwrap();
    let all = long_glides(&p);
    assert_eq!(all.len(), 1, "{all:?}");
    assert_eq!(all[0].2, 7.0);
    let off = off_its_blow(&all[0], 240.0 / 109.0);
    assert!(off > 0.03, "{off:.3} s off");
}

/// One long glide, where the 808 is by itself, in about half of the slow songs
/// and a few of drill's; it falls far, it takes its time, nobody low is struck
/// on its way, and it is there on the beat, however the band swings. It leads
/// into a rise, if it is not the only breath between three drops.
#[test]
fn a_slow_trap_has_one_long_glide_or_none() {
    let mut wrong = Vec::new();
    for (style, some) in [
        ("pluggnb", 14..=30),
        ("ukdrill", 2..=14),
        ("atlanta", 0..=0),
        ("phonk", 0..=0),
        ("rage", 0..=0),
    ] {
        let mut gliding = 0;
        // (93044 swings, and was late by 36 ms.)
        for n in (500..540u64).chain([93_044]) {
            let p = super::styled("trap", style, n).unwrap_or_else(|e| panic!("{style} {n}: {e}"));
            let mut all = long_glides(&p);
            let bar = 240.0 / p.score.chart.bpm.get();
            let alone = |g: &(f64, f64, f32)| {
                (p.score.chart.sections.iter()).any(|s| {
                    let (from, to) = (s.span.from().to_f64() * bar, s.span.to().to_f64() * bar);
                    s.name.starts_with("still") && (from..to).contains(&g.0)
                })
            };
            // (An 808 that hangs over a seam and steps to the chords there is no long
            // glide. Where it is alone, each has to be one, if there is to be any.)
            all.retain(|g| !is_none(g) || *some.end() > 0 && alone(g));
            gliding += usize::from(n < 540 && !all.is_empty());
            if all.len() > 1 {
                wrong.push(format!("{style} {n}: {} glides", all.len()));
            }
            for glide in all {
                let (from, to, down) = glide;
                let scenes = &p.score.chart.sections;
                let there = |s: &crate::pattern::score::Section| {
                    let span = s.span;
                    span.from().to_f64() * bar <= from && from < span.to().to_f64() * bar
                };
                let names: Vec<&str> = scenes.iter().map(|s| s.name).collect();
                let k = scenes.iter().position(there).unwrap();
                let off = late(&glide, scenes[k].span.from().to_f64(), bar);
                if off.abs() > 0.03 {
                    wrong.push(format!("{style} {n}: it lands {:.0} ms off", 1e3 * off));
                }
                if !leads_on(&names, k) {
                    wrong.push(format!("{style} {n}: its glide leads into no rise"));
                }
                if is_none(&glide) {
                    let long = to - from;
                    wrong.push(format!("{style} {n}: {down} half steps in {long:.2} s"));
                }
                let in_the_way = (p.beats.iter())
                    .filter(|b| {
                        b.what == super::Sound::Kick || matches!(&*b.who, "low808" | "growl")
                    })
                    .filter(|b| (from + 0.05..to - 0.05).contains(&(b.at * bar)));
                if let Some(b) = in_the_way.into_iter().next() {
                    wrong.push(format!("{style} {n}: {} at {:.2} on its way", b.who, b.at));
                }
            }
        }
        println!("{style}: a long glide in {gliding} of 40");
        if !some.contains(&gliding) {
            wrong.push(format!("{style}: a long glide in {gliding} of 40"));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// In an atlanta a long glide is found, and a step at a seam is none.
#[test]
fn a_step_at_a_seam_is_no_long_glide() {
    let page = super::styled("trap", "atlanta", 500).unwrap().page;
    let with = |low: &str| {
        let line = format!("(low808 (low (low (tune {low}))))");
        let other = page.replacen("(low808 (loop deep))", &line, 1);
        assert_ne!(page, other, "nobody plays its low line");
        let p = super::piece_of("trap", 500, other).unwrap_or_else(|e| panic!("{low}: {e}"));
        let all = long_glides(&p);
        assert!(!all.is_empty(), "{low}: nothing slides");
        all.iter().any(|g| !is_none(g))
    };
    assert!(with("(8 4 hard) (1 8 joined (slide 1.9)) (- 4)"));
    assert!(!with("(3 4 hard) (1 8 joined (slide 0.5)) (- 4)"));
}
