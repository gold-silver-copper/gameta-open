//! Scratch: who can be a haze: how wide and how dark each is, four songs' chords long.
use compose::pattern::measure;
use compose::vau;
fn main() {
    let rate = compose::pattern::lower::RATE as f32;
    for who in std::env::args().skip(1) {
        // (Each three times, as three songs would draw it.)
        for n in 0..3u32 {
            let page = format!(
                "(use \"forms\") (use \"witching\")
(phrase way (chords (1 4 open) (4 4) (2 4) (1 4 open)))
(song haze (bpm 109) (key {} phrygian) (seed {n}) (hall 7 2 0.85) (press 0 0)
(players (held {who} (hands close) (pump 0 0) (cut 240) (room -4)))
(section 8 still 0.4 (over way) (held (loop (low way)))))",
                ["e", "g", "c#"][n as usize]
            );
            let made = vau::song("page", &page, vau::shelf)
                .map_err(|e| e.to_string())
                .and_then(|s| vau::play::score(&s).map_err(|e| e.0))
                .and_then(|s| measure::render(&s.0, 1.0).map_err(|e| e.0));
            let a = match made {
                Ok(a) => a,
                Err(e) => {
                    println!("HAZE {who} {n} refused {e}");
                    continue;
                }
            };
            let (mut m, mut s) = ([0.0f64; 4], 0.0f64);
            let k = |f: f32| 1.0 - (-std::f32::consts::TAU * f / rate).exp();
            let (ka, kb, kc) = (k(110.0), k(350.0), k(2500.0));
            let mut z = [0.0f32; 6];
            for x in a.chunks_exact(2) {
                let (mid, side) = ((x[0] + x[1]) / 2.0, (x[0] - x[1]) / 2.0);
                s += f64::from(side * side);
                let mut at = 0;
                let mut low = [0.0; 3];
                for (i, k) in [ka, kb, kc].into_iter().enumerate() {
                    z[at] += k * (mid - z[at]);
                    z[at + 1] += k * (z[at] - z[at + 1]);
                    low[i] = z[at + 1];
                    at += 2;
                }
                for (i, v) in [low[0], low[1] - low[0], low[2] - low[1], mid - low[2]]
                    .into_iter()
                    .enumerate()
                {
                    m[i] += f64::from(v * v);
                }
            }
            let all: f64 = m.iter().sum::<f64>().max(1e-12);
            let db = |x: f64| 10.0 * (x / all).max(1e-9).log10();
            println!(
                "HAZE {who} {n} loud {:.1} wide {:.2} under110 {:.1} to350 {:.1} to2500 {:.1} over {:.1}",
                dsp::measure::loudness(&a, rate),
                (s / all).sqrt(),
                db(m[0]),
                db(m[1]),
                db(m[2]),
                db(m[3])
            );
        }
    }
}
