//! Scratch: how loud a hall and an echo come back, against the dry line, for a send
//! of 0 dB. One player alone, one scene (so its hall rings 0.8 of its length, and the
//! sends are leant by -3 and -6).
use compose::pattern::{lower::RATE, measure};
use compose::vau;
use std::sync::atomic::{AtomicUsize, Ordering};
fn loud(row: &str, tune: &str, bpm: u32, hall: &str, room: f32, echo: f32, level: i32) -> f64 {
    let page = format!(
        "(song t (bpm {bpm}) (key d minor) (hall {hall}) (players (v {row} (level {level}) (hands block) \
         (room {room}) (echo {echo}))) (section 8 full 0.8 (v (loop (tune {tune})))))"
    );
    let mut song = vau::song("page", &page, vau::shelf).unwrap_or_else(|e| panic!("{e:?}\n{page}"));
    song.press = (0.0, 0.0);
    let score = vau::play::score(&song).unwrap().0;
    let out = measure::render(&score, 0.5).unwrap();
    f64::from(measure::loudness(
        &out,
        RATE as f32,
        f64::from(bpm),
        (2.0, 8.0),
    ))
}
fn main() {
    let mut jobs = vec![];
    let tunes = ["(1 2) (3 1) (5 1)", "(1 1/2) (- 1/2) (5 1/2) (- 5/2)"];
    for row in ["oboe", "lead-guitar", "choir-pads"] {
        for (t, tune) in tunes.iter().enumerate() {
            for decay in ["1.2", "1.8", "2.6", "3.4", "5"] {
                for size in ["0.7", "1", "1.4"] {
                    jobs.push((row, t, *tune, 160, format!("{decay} {size}"), 0.0, -90.0, 0));
                }
            }
            jobs.push((row, t, *tune, 160, "1.8 1".into(), 6.0, -90.0, 0));
            jobs.push((row, t, *tune, 160, "1.8 1".into(), -10.0, -90.0, 0));
            jobs.push((row, t, *tune, 160, "1.8 1".into(), 0.0, -90.0, -8));
            for bpm in [90, 140, 180] {
                jobs.push((row, t, *tune, bpm, "1.8 1".into(), -90.0, 0.0, 0));
            }
        }
    }
    let next = AtomicUsize::new(0);
    std::thread::scope(|all| {
        for _ in 0..4 {
            all.spawn(|| {
                while let Some((row, t, tune, bpm, hall, room, echo, level)) =
                    jobs.get(next.fetch_add(1, Ordering::Relaxed))
                {
                    let dry = loud(row, tune, *bpm, hall, -90.0, -90.0, *level);
                    let wet = loud(row, tune, *bpm, hall, *room, *echo, *level);
                    let back = 10.0 * (10f64.powf(wet / 10.0) - 10f64.powf(dry / 10.0)).max(1e-9).log10();
                    let send = if *room > -80.0 { room - 3.0 } else { echo - 6.0 };
                    println!(
                        "WET {row} tune {t} bpm {bpm} hall {} room {room} echo {echo} level {level} dry {dry:.1} wet {wet:.1} back {:.1}",
                        hall.replace(' ', "x"), back - dry - f64::from(send)
                    );
                }
            });
        }
    });
}
