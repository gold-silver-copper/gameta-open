//! Scratch: how loud every row that plays notes comes off a tape, at three wears.
use compose::pattern::{lower::RATE, measure};
use compose::vau::{self, play::{Instrument, instrument, instruments}};
use std::sync::atomic::{AtomicUsize, Ordering};
fn main() {
    let rows: Vec<String> = instruments().into_iter()
        .filter(|n| matches!(instrument(n), Some((Instrument::Sound(_) | Instrument::Brass(_), _)))).collect();
    let next = AtomicUsize::new(0);
    std::thread::scope(|s| for _ in 0..4 { s.spawn(|| while let Some(who) = rows.get(next.fetch_add(1, Ordering::Relaxed)) {
        let loud = |line: &str| -> String {
            let page = format!("(use \"forms\") (phrase theme (seq (tune (3 1) (2 1) (1 2)) (tune (4 2) (5 1) (4 1)) (tune (3 1) (2 1) (1 2)) (tune (4 1) (2 1) (1 2))))
(song tape (bpm 118) (key g phrygian) (press 0 0) (players (lead {who} (level -8)) (deck tape-deck))
(section 4 full {line}))");
            match vau::score("page", &page, vau::shelf).and_then(|s| measure::render(&s.0, 0.5).map_err(|e| e.0)) {
                Ok(a) => format!("{:.1}", dsp::measure::loudness(&a, RATE as f32)), Err(e) => format!("ERR[{}]", &e[..e.len().min(90)]) }
        };
        let mut out = format!("OFF {who} live {}", loud("(lead (loop (low (free theme))))"));
        for w in ["0.3", "0.6", "0.85"] { out += &format!(" {}", loud(&format!("(deck (loop (reel 118 {w} (lead (low (free theme))))))"))); }
        println!("{out}");
    }); });
}
