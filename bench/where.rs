//! Scratch. GENRE:N..: where the time of a song goes, node by node, as TSV.
use compose::pattern::lower::{RATE, lower};
use std::time::Instant;
use synth::mixer::{Config, Host, Render, SPENT};
use synth::song::{EngineFrame, SongFrame};

fn main() {
    let mut args = std::env::args().skip(1).peekable();
    let plain = args.next_if(|a| a == "--plain").is_some();
    for song in args {
        let (genre, n) = song.split_once(':').expect("GENRE:N");
        let piece = compose::vau::piece(&genre.replace('-', " "), n.parse().expect("N")).expect("a piece");
        let secs = piece.score.chart.end.to_f64() * 240.0 / piece.score.chart.bpm.get();
        let made = lower(&piece.score).expect("lowered");
        let cfg = Config { rate: RATE, channels: made.channels().max(2), ..Config::default() };
        let (mut host, engine) = Host::new(&cfg).expect("a host");
        host.seek_at(&made, EngineFrame(0), SongFrame(0)).expect("sought");
        let mut render = Render::new(engine);
        let mut second = vec![0.0f32; 2 * RATE as usize];
        SPENT.lock().unwrap().clear();
        let mut each = Vec::new();
        for _ in 0..secs.ceil() as usize {
            let began = Instant::now();
            render.pull(&mut second, 2);
            let took = began.elapsed().as_nanos() as u64;
            host.drain();
            each.push((took, std::mem::take(&mut *SPENT.lock().unwrap())));
        }
        if plain { continue; }
        let worst = (0..each.len()).max_by_key(|&k| each[k].0).expect("a second");
        let all: u64 = each.iter().map(|e| e.0).sum();
        println!("SONG\t{song}\t{}\t{:.1}\t{:.1}\t{worst}", each.len(), all as f64 / each.len() as f64 / 1e6, each[worst].0 as f64 / 1e6);
        for (i, (name, _)) in piece.score.parts().iter().enumerate() { println!("PART\t{song}\t{i}\t{name}"); }
        for (i, (name, _)) in piece.score.buses().iter().enumerate() { println!("BUS\t{song}\t{i}\t{name}"); }
        let mut sums = std::collections::BTreeMap::<(u32, &str), (u64, u64)>::new();
        for (_, m) in &each { for (k, v) in m { let e = sums.entry(*k).or_default(); e.0 += v.0; e.1 += v.1; } }
        for ((id, kind), (ns, runs)) in sums {
            let w = each[worst].1.get(&(id, kind)).map_or(0, |v| v.0);
            println!("NODE\t{song}\t{}\t{}\t{kind}\t{:.3}\t{:.3}\t{runs}", id >> 12, id & 0xfff, ns as f64 / each.len() as f64 / 1e6, w as f64 / 1e6);
        }
    }
}
