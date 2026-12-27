//! Scratch. `--who GENRE:N..`: who plays in each; `--cost GENRE:N`: what each second of it takes to make (ms).
use compose::pattern::lower::{RATE, lower};
use synth::mixer::{Config, Host, Render};
use synth::song::{EngineFrame, SongFrame};
use std::time::Instant;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (mode, songs) = args.split_first().expect("a mode");
    for song in songs {
        let (genre, n) = song.split_once(':').expect("GENRE:N");
        let genre = genre.replace('-', " ");
        let n: u64 = n.parse().expect("a number");
        if mode == "--who" {
            let page = match compose::vau::page(&genre, n) { Ok(p) => p, Err(e) => { eprintln!("{song}: {e}"); continue; } };
            let at = page.find("(players").expect("players");
            let (mut deep, mut end) = (0i32, page.len());
            for (i, c) in page[at..].char_indices() {
                deep += i32::from(c == '(') - i32::from(c == ')');
                if deep == 0 { end = at + i; break; }
            }
            println!("{song}\t{}", page[at..end].split_whitespace().collect::<Vec<_>>().join(" "));
            continue;
        }
        let piece = compose::vau::piece(&genre, n).expect("a piece");
        let secs = piece.score.chart.end.to_f64() * 240.0 / piece.score.chart.bpm.get();
        let made = lower(&piece.score).expect("lowered");
        let cfg = Config { rate: RATE, channels: made.channels().max(2), ..Config::default() };
        let (mut host, engine) = Host::new(&cfg).expect("a host");
        host.seek_at(&made, EngineFrame(0), SongFrame(0)).expect("sought");
        let mut render = Render::new(engine);
        let mut second = vec![0.0f32; 2 * RATE as usize];
        let (mut took, mut peak, mut mark) = (Vec::new(), 0.0f32, 0xcbf2_9ce4_8422_2325u64);
        for _ in 0..secs.ceil() as usize {
            let began = Instant::now();
            render.pull(&mut second, 2);
            took.push(format!("{:.2}", began.elapsed().as_secs_f64() * 1000.0));
            peak = second.iter().fold(peak, |p, x| p.max(x.abs()));
            if let Ok(to) = std::env::var("DUMP") {
                use std::io::Write;
                let bytes: Vec<u8> = second.iter().flat_map(|x| x.to_le_bytes()).collect();
                std::fs::OpenOptions::new().create(true).append(true).open(to).unwrap().write_all(&bytes).unwrap();
            }
            for x in &second { mark = (mark ^ u64::from(x.to_bits())).wrapping_mul(0x100_0000_01b3); }
            host.drain();
        }
        println!("{{\"song\":\"{song}\",\"peak\":{peak:.3},\"mark\":\"{mark:016x}\",\"ms\":[{}]}}", took.join(","));
    }
}
