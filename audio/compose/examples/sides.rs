//! Scratch: on which side a player is heard, by themselves and dry.
use compose::pattern::{lower::RATE, measure};
fn main() {
    for (name, page, from, to) in [
        (
            "horizon",
            include_str!("../songs/hand/event-horizon.vau"),
            24.0,
            32.0,
        ),
        (
            "debt",
            include_str!("../songs/hand/debt-collector.vau"),
            32.0,
            40.0,
        ),
    ] {
        let song = compose::vau::song(name, page, compose::vau::shelf).unwrap();
        for p in &song.players {
            let mut alone = song.clone();
            alone
                .music
                .events
                .retain(|e| e.part.is_none() || e.part.as_ref() == Some(&p.name));
            for q in &mut alone.players {
                (q.channel.room, q.channel.echo) = (None, None);
            }
            let score = compose::vau::play::score(&alone).unwrap().0;
            let bpm = score.chart.bpm.get();
            let (a, b) = (
                measure::frame(from, bpm, RATE as f32),
                measure::frame(to, bpm, RATE as f32),
            );
            let audio = measure::first(&score, b).unwrap();
            let db = |k: usize| {
                10.0 * (audio[2 * a..]
                    .iter()
                    .skip(k)
                    .step_by(2)
                    .map(|x| f64::from(*x).powi(2))
                    .sum::<f64>()
                    / (b - a) as f64
                    + 1e-12)
                    .log10()
            };
            println!(
                "SIDE {name} {}: left {:.1}, right {:.1}, pan {}",
                p.name,
                db(0),
                db(1),
                p.channel.pan
            );
        }
    }
}
