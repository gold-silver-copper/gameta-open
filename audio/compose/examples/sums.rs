//! Scratch. GENRE:N..: a hash over every sample of a song, and what it costs.
use compose::pattern::lower::{RATE, lower};
use std::time::Instant;
use synth::mixer::{Config, Host, Render};
use synth::song::{EngineFrame, SongFrame};

fn main() {
    let cpu = std::fs::read_to_string("/proc/cpuinfo").unwrap_or_default();
    println!("CPU {}", cpu.lines().find(|l| l.starts_with("model name")).unwrap_or("?"));
    for song in std::env::args().skip(1) {
        let (genre, n) = song.split_once(':').expect("GENRE:N");
        let piece = match compose::vau::piece(&genre.replace('-', " "), n.parse().expect("N")) {
            Ok(p) => p,
            Err(e) => { println!("{song} refused {e:?}"); continue; }
        };
        let secs = piece.score.chart.end.to_f64() * 240.0 / piece.score.chart.bpm.get() + 2.0;
        let made = lower(&piece.score).expect("lowered");
        let mut seen = Vec::new();
        for _ in 0..2 {
            let cfg = Config { rate: RATE, channels: made.channels().max(2), ..Config::default() };
            let (mut host, engine) = Host::new(&cfg).expect("a host");
            host.seek_at(&made, EngineFrame(0), SongFrame(0)).expect("sought");
            let mut render = Render::new(engine);
            let wide = usize::from(cfg.channels);
            let mut second = vec![0.0f32; wide * RATE as usize];
            let (mut hash, mut spent) = (0xcbf2_9ce4_8422_2325u64, 0.0);
            for _ in 0..secs.ceil() as usize {
                let began = Instant::now();
                render.pull(&mut second, wide);
                spent += began.elapsed().as_secs_f64();
                host.drain();
                for x in &second {
                    hash = (hash ^ u64::from(x.to_bits())).wrapping_mul(0x0100_0000_01b3);
                }
            }
            seen.push((hash, 1000.0 * spent / secs.ceil(), host.read().map(|r| (r.faults, r.steals))));
        }
        let least = seen.iter().map(|s| s.1).fold(f64::MAX, f64::min);
        println!("{song} {:016x} again {} {least:.2} ms/s {:?}", seen[0].0, seen[0].0 == seen[1].0, seen[0].2);
    }
}
