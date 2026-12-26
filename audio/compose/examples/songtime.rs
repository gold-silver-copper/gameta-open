//! Bench only (never merged): whole songs: what they cost second by second,
//! and how loud each band is.
use synth::mixer::{Config, Host, Render};
use synth::song::{EngineFrame, SongFrame};

fn main() {
    let tag = std::env::args().nth(1).unwrap_or_default();
    // (Trap 1 has no strings: the machine's own speed.)
    for (genre, n) in [("trap", 1u64), ("baroque", 1), ("dungeon synth", 2), ("trap", 1), ("baroque", 1), ("dungeon synth", 2)] {
        let text = compose::vau::page(genre, n).unwrap();
        let (score, _) = compose::vau::score("song", &text, compose::vau::shelf).unwrap();
        let song = compose::pattern::lower::lower(&score).unwrap();
        let end = compose::pattern::measure::frame(score.chart.end.to_f64(), score.chart.bpm.get(), 48_000.0);
        let channels = usize::from(song.channels()).max(2);
        let cfg = Config { rate: song.rate(), channels: channels as u16, ..Config::default() };
        let (mut host, engine) = Host::new(&cfg).unwrap();
        host.seek_at(&song, EngineFrame(0), SongFrame(0)).unwrap();
        let mut r = Render::new(engine);
        let (mut out, mut block, mut took) = (Vec::with_capacity(end * 2), vec![0.0f32; 256 * channels], Vec::new());
        for _ in 0..end / 256 {
            let from = std::time::Instant::now();
            r.pull(&mut block, channels);
            took.push(from.elapsed().as_secs_f64() * 1e3);
            out.extend(block.chunks_exact(channels).flat_map(|f| [f[0], f[1]]));
        }
        // (Milliseconds for each second of sound: 187.5 blocks.)
        let each: Vec<f64> = took.chunks(188).filter(|c| c.len() == 188).map(|c| c.iter().sum::<f64>() * 187.5 / 188.0).collect();
        let worst = each.iter().fold(0.0f64, |m, v| m.max(*v));
        println!("COST {tag} {genre}#{n} mean {:.0} worst {worst:.0} ms a second", each.iter().sum::<f64>() / each.len() as f64);
        let mono: Vec<f32> = out.chunks(2).map(|c| 0.5 * (c[0] + c[1])).collect();
        let edges = [30.0f32, 60.0, 120.0, 250.0, 500.0, 1000.0, 2000.0, 4000.0, 8000.0, 16_000.0];
        let mut p = [1e-20f64; 9];
        dsp::measure::spectra(&mono, 8192, 4096, |b| {
            for (k, v) in b.iter().enumerate() {
                let hz = k as f32 * 48_000.0 / 8192.0;
                if let Some(j) = (0..9).find(|j| hz >= edges[*j] && hz < edges[*j + 1]) {
                    p[j] += f64::from(*v);
                }
            }
        });
        let row: Vec<String> = p.iter().map(|v| format!("{:.2}", 10.0 * v.log10())).collect();
        println!("SOUND {tag} {genre}#{n} {:.2} LUFS bands {}", dsp::measure::loudness(&out, 48_000.0), row.join(" "));
    }
}
