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
