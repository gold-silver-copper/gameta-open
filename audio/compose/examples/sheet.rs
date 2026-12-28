//! Scratch: how far each gaze's first four bars lie under its first full scene, as it
//! is and with whoever sings in the opening 5 dB softer; and where that is under 8,
//! how loud each player is in both. `FROM COUNT`
use compose::pattern::{lower::RATE, measure};
use compose::vau::{self, music::What};
use std::sync::atomic::Ordering;
static SHUT: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// The opening, the full scene (LUFS), and who plays in the opening.
fn heard(page: &str, only: Option<&str>) -> Option<(f32, f32, Vec<String>)> {
    let mut song = vau::song("page", page, vau::shelf).unwrap();
    let bar = song.meter.to_f64();
    let mut who: Vec<String> = (song.music.events.iter())
        .filter(|e| matches!(e.what, What::Note { .. } | What::Hit { .. } | What::Read(_)))
        .filter(|e| e.at.to_f64() < 4.0 * bar - 1e-6)
        .filter_map(|e| e.part.as_deref().map(String::from))
        .collect();
    who.sort();
    who.dedup();
    if SHUT.load(Ordering::Relaxed) {
        for p in &mut song.players {
            (p.channel.room, p.channel.echo) = (Some(-90.0), Some(-90.0));
        }
    }
    if let Some(p) = only {
        song.music
            .events
            .retain(|e| e.part.as_deref().is_none_or(|x| x == p));
        song.press = (0.0, 0.0);
    }
    let score = vau::play::score(&song).unwrap().0;
    let (chart, rate) = (&score.chart, RATE as f32);
    let full = chart
        .sections
        .iter()
        .find(|s| s.role == compose::pattern::score::Role::Hard)?;
    let (from, bpm) = (full.span.from().to_f64(), chart.bpm.get());
    let to = from + 8.0 * bar;
    let out = measure::first(&score, measure::frame(to, bpm, rate)).unwrap();
    let loud = |b| measure::loudness(&out, rate, bpm, b);
    Some((loud((0.0, 4.0 * bar)), loud((from, to)), who))
}
/// `GENRE:FROM:COUNT` (a space in it as `_`) or `NUMBER` for a gaze.
fn main() {
    for a in std::env::args().skip(1) {
        let (genre, from, count) = match a.split(':').collect::<Vec<_>>()[..] {
            [g, f, c] => (
                g.replace('_', " "),
                f.parse::<u64>().unwrap(),
                c.parse().unwrap(),
            ),
            _ => ("gaze".to_string(), a.parse::<u64>().unwrap(), 1),
        };
        for n in from..from + count {
            let page = if genre == "gaze" {
                vau::styled("breakcore", "gaze", n).unwrap().page
            } else {
                vau::page(&genre, n).unwrap()
            };
            let style = vau::style(&genre, n).unwrap_or_default();
            for floor in [13, 14] {
                vau::play::SCRATCH.store(13, Ordering::Relaxed);
                SHUT.store(floor == 14, Ordering::Relaxed);
                println!("SONG {genre} {style} {n} floor {floor}");
                match heard(&page, None) {
                    Some((x, y, who)) => println!(
                        "REAL {genre} {style} {n} floor {floor} {:.1} ({x:.1} under {y:.1}) {}",
                        y - x,
                        who.join("+")
                    ),
                    None => println!("REAL {genre} {style} {n} no hard scene"),
                }
            }
        }
    }
}
