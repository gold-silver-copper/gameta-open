//! Scratch: what each second of a song takes to make, and a checksum of its sound; natively and in wasm (node).
use compose::pattern::lower::{RATE, lower};
use synth::mixer::{Config, Host, Render};
use synth::song::{EngineFrame, SongFrame};
use web_time::Instant;
#[cfg(target_family = "wasm")]
#[wasm_bindgen::prelude::wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_namespace = console, js_name = log)]
    fn say(s: &str);
}
#[cfg(not(target_family = "wasm"))]
fn say(s: &str) {
    println!("{s}");
}
fn main() {
    for (genre, n) in [("black metal", 1), ("baroque", 1), ("breakcore", 1), ("trap", 2), ("thall", 2)] {
        let piece = compose::vau::piece(genre, n).expect("a piece");
        let secs = (piece.score.chart.end.to_f64() * 240.0 / piece.score.chart.bpm.get()).ceil().min(45.0) as usize;
        let made = lower(&piece.score).expect("lowered");
        let cfg = Config { rate: RATE, channels: made.channels().max(2), ..Config::default() };
        let (mut host, engine) = Host::new(&cfg).expect("a host");
        host.seek_at(&made, EngineFrame(0), SongFrame(0)).expect("sought");
        let mut render = Render::new(engine);
        let mut second = vec![0.0f32; 2 * RATE as usize];
        let (mut took, mut sum) = (Vec::new(), 0xcbf2_9ce4_8422_2325u64);
        for _ in 0..secs {
            let began = Instant::now();
            render.pull(&mut second, 2);
            took.push(began.elapsed().as_secs_f64() * 1000.0);
            host.drain();
            for x in &second { sum = (sum ^ u64::from(x.to_bits())).wrapping_mul(0x100_0000_01b3); }
        }
        let mut order = took.clone();
        order.sort_by(f64::total_cmp);
        say(&format!("{genre}:{n}\t{secs}\t{:.1}\t{:.1}\t{:.1}\t{sum:016x}", took.iter().sum::<f64>() / secs as f64, order[secs / 2], order[secs - 1]));
    }
}
