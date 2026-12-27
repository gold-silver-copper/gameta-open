//! Scratch: every note of a song, by whom, over what, written by which expression.
use compose::vau::music::What;
fn main() {
    let page = include_str!("one-note.vau");
    let song = compose::vau::song("one-note", page, compose::vau::shelf).unwrap();
    for e in &song.music.events {
        let (at, len) = (e.at.to_f64(), e.len.to_f64());
        let who = e.part.as_deref().unwrap_or("-");
        match &e.what {
            What::Note { pitch, vel, .. } => println!(
                "NOTE {at:.4} {len:.4} {who} {pitch} {vel:.2} {:?} by {:?} line {:?}",
                e.pull, e.by, e.line
            ),
            What::Section { role, heat, .. } => println!("SECT {at:.4} {len:.4} {role} {heat:.2}"),
            What::Stands(c) => println!("CHRD {at:.4} {len:.4} {c:?}"),
            _ => {}
        }
    }
    let (score, _) = compose::vau::play::score(&song).unwrap();
    println!("DUMP bpm {}", score.chart.bpm.get());
}
