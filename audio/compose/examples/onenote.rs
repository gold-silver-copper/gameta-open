//! Scratch: a page that finds its own song, with one or another to sing it.
use compose::pattern::{lower::RATE, measure};
use compose::vau::music::What;
fn main() {
    let page = include_str!("one-note.vau");
    for (what, from, to) in [("clarinet", "", "")] {
        let mut page = page.to_owned();
        if !from.is_empty() {
            page = page.replace(from, to);
        }
        if what == "low" {
            page = page
                .replace("(far hook)", "(far (low hook))")
                .replace("(answered hook)", "(answered (low hook))")
                .replace("(lead (tune (1 16)))", "(lead (low (tune (1 16))))");
        }
        let song = match compose::vau::song("one-note", &page, compose::vau::shelf) {
            Ok(s) => s,
            Err(e) => {
                println!("ONE {what} refused: {e}");
                continue;
            }
        };
        if what == "clarinet" {
            for v in &song.versions {
                println!(
                    "ONE bar {:.1}: {} -> {}",
                    v.from + 1.0,
                    v.said,
                    v.text.replace('\n', " ")
                );
            }
        }
        for e in &song.music.events {
            let (at, len) = (e.at.to_f64(), e.len.to_f64());
            let who = e.part.as_deref().unwrap_or("-");
            match &e.what {
                What::Note { pitch, vel, .. } if what == "clarinet" || who == "lead" => {
                    println!("NOTE-{what} {at:.4} {len:.4} {who} {pitch} {vel:.2}")
                }
                What::Section { role, heat, .. } if what == "clarinet" => {
                    println!("SECT-{what} {at:.4} {len:.4} {role} {heat:.2}")
                }
                _ => {}
            }
        }
        let (score, said) = compose::vau::play::score(&song).unwrap();
        println!("ONE {what} said {said:?}");
        let audio = measure::render(&score, 8.0).unwrap();
        let bpm = score.chart.bpm.get();
        for s in &score.chart.sections {
            let bars = (s.span.from().to_f64(), s.span.to().to_f64());
            println!(
                "ONE {what} {:<9} {:>4}..{:<4} {:>6.1} LUFS",
                s.name,
                bars.0,
                bars.1,
                measure::loudness(&audio, RATE as f32, bpm, bars)
            );
        }
        println!(
            "ONE {what} whole {:.1} s, {:.1} LUFS",
            audio.len() as f32 / 2.0 / RATE as f32,
            dsp::measure::loudness(&audio, RATE as f32)
        );
        synth::play::wav::write(std::path::Path::new(&format!("one-{what}.wav")), &audio).unwrap();
    }
}
