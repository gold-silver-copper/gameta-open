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
    // Two songs of each genre, and of the first hundred of all genres the four whose drums are sent most into a room of their own.
    let mut songs: Vec<(&str, u64)> = compose::vau::GENRES.iter().flat_map(|g| [(*g, 1), (*g, 2)]).collect();
    let mut roomy = Vec::new();
    for g in compose::vau::GENRES {
        for n in 1..=12u64 {
            let page = compose::vau::page(g, n).expect("a page");
            for part in page.split("(mics ").skip(1) {
                let v: Vec<f64> = part.split(')').next().unwrap_or("").split_whitespace().filter_map(|x| x.parse().ok()).collect();
                if let [room, tail, ..] = v[..] { roomy.push((room + 4.0 * tail, g, n, room, tail)); }
            }
        }
    }
    roomy.sort_by(|a, b| b.0.total_cmp(&a.0));
    for (_, g, n, room, tail) in roomy.into_iter() {
        if songs.len() >= 22 { break; }
        if !songs.contains(&(g, n)) { songs.push((g, n)); say(&format!("ROOM {g}:{n} drums' room {room} dB, tail {tail} s")); }
    }
    for (genre, n) in songs {
        let piece = compose::vau::piece(genre, n).expect("a piece");
        let secs = (piece.score.chart.end.to_f64() * 240.0 / piece.score.chart.bpm.get()).ceil() as usize + 3;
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
