use compose::{
    pattern::{
        lower::RATE,
        measure::{frame, render},
        score::Part,
        tower::cello::PerformedCello,
    },
    vau,
};
use dsp::measure::{db, power};
fn main() {
    for (g, n) in [
        ("breakcore", 61030),
        ("baroque", 61003),
        ("baroque", 61001),
        ("dungeon synth", 61000),
        ("dungeon synth", 61001),
        ("thall", 61005),
        ("trap", 61003),
        ("dubstep", 61000),
        ("black metal", 61003),
    ] {
        let piece = vau::piece(g, n).unwrap();
        let style = vau::style(g, n).unwrap();
        let s = &piece.score;
        let bpm = s.chart.bpm.get();
        let end = s.chart.end.to_f64();
        let last = 2 * frame(end, bpm, RATE as f32);
        let audio = render(s, 12.).unwrap();
        let power_at = |sec: f64| {
            let at = last
                .checked_add_signed((2. * sec * f64::from(RATE)).round() as isize)
                .unwrap();
            db(power(&audio[at..at + RATE as usize / 2]))
        };
        let tail = [-0.25, 0., 1., 1.75, 2.25, 2.5, 4., 6., 8., 11.5].map(power_at);
        println!("decay {style} {n} bpm={bpm} end={end} {tail:?}");
        for (who, part) in s.parts() {
            if let Part::Voiced { voice, .. } = part
                && let Some(c) = voice.any().downcast_ref::<PerformedCello>()
            {
                let slips = c
                    .asks()
                    .windows(2)
                    .filter(|w| w[1].slur && w[1].pitch - w[0].pitch == -2.)
                    .collect::<Vec<_>>();
                if !slips.is_empty() {
                    println!(
                        "slur {style} {n} {who} count={} first={:?}",
                        slips.len(),
                        slips
                            .first()
                            .map(|w| (w[0].at * bpm / 240., w[0].pitch, w[1].pitch))
                    );
                }
            }
        }
    }
}
