//! Bench only (never merged): how loud a bodhran is in the demos' own player.
use synth::score::{Instrument, Sound};
fn main() {
    for (inst, words) in [("bodhran", &["bom", "boom", "tap", "rim"][..]), ("tapan", &["boom", "switch"][..]), ("darbuka", &["doum", "tek"][..])] {
        let i = Instrument::named(inst).unwrap();
        for w in words {
            let Some(d) = i.drum(w) else { continue };
            let mut v = i.voice();
            v.strike(Sound::Drum(d), 0.6, 24_000);
            let mut x = vec![0.0f32; 48_000];
            v.render(&mut x);
            let db = |v: f32| 20.0 * v.max(1e-9).log10();
            let most = x.chunks(4_410).map(|c| (c.iter().map(|v| v * v).sum::<f32>() / c.len() as f32).sqrt()).fold(0.0, f32::max);
            println!("LOUD {inst} {w} loudest 50 ms {:.1} peak {:.1}", db(most), db(x.iter().fold(0.0, |a, b| a.max(b.abs()))));
        }
    }
}
