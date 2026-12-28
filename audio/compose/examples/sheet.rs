//! Scratch: how much softer each row is when it is played softer: one line, alone, as
//! written and `(loud -4)` and `(loud -9)`. What is missing of it is what a desk that
//! goes by the strokes believes and nobody hears.
use compose::pattern::{lower::RATE, measure};
use compose::vau;
use std::sync::atomic::{AtomicUsize, Ordering};
fn main() {
    let rows = vau::play::instruments();
    let next = AtomicUsize::new(0);
    std::thread::scope(|all| {
        for _ in 0..4 {
            all.spawn(|| {
                while let Some(row) = rows.get(next.fetch_add(1, Ordering::Relaxed)) {
                    let mut by = vec![];
                    for db in [0, -4, -9] {
                        let page = format!(
                            "(song t (bpm 90) (key d minor) (players (v {row} (hands block))) \
                             (section 4 full 0.8 (v (loud {db} (loop (tune (1 2) (3 1) (5 1)))))))"
                        );
                        let Ok(mut song) = vau::song("page", &page, vau::shelf) else {
                            break;
                        };
                        song.press = (0.0, 0.0);
                        let Ok((score, _)) = vau::play::score(&song) else {
                            break;
                        };
                        let Ok(out) = measure::render(&score, 0.5) else {
                            break;
                        };
                        by.push(measure::loudness(&out, RATE as f32, 90.0, (0.0, 4.0)));
                    }
                    if let [a, b, c] = by[..] {
                        println!(
                            "SOFT {row} {a:.1} asked 4 got {:.1} asked 9 got {:.1}",
                            a - b,
                            a - c
                        );
                    }
                }
            });
        }
    });
}
