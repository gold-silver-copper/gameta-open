//! Bench only (never merged): an erhu's kinds, each at both ends: how loud
//! against its plain self, in how many dB apart, and each word by itself.
use compose::vau;

fn hear(set: &str) -> (f32, Vec<f32>) {
    let mut lufs = Vec::new();
    let mut bands = vec![1e-12f32; 24];
    for key in ["d", "a"] {
        let text = format!(
            "(use \"forms\") (song t (bpm 120) (key {key} minor) (players (it erhu {set})) (section 4 full (it (tune (1 1) (3 1 joined) (5 2) (4 4) (8 2) (7 1) (5 1 joined) (1 4)))))"
        );
        let (score, _) = vau::score("song", &text, vau::shelf).unwrap_or_else(|e| panic!("{set}: {e:?}"));
        let out = compose::pattern::measure::render(&score, 0.5).unwrap();
        let rate = compose::pattern::lower::RATE as f32;
        lufs.push(dsp::measure::loudness(&out, rate));
        let mono: Vec<f32> = out.as_chunks::<2>().0.iter().map(|c| 0.5 * (c[0] + c[1])).collect();
        dsp::measure::spectra(&mono, 4096, 2048, |b| {
            for (k, p) in b.iter().enumerate().skip(1) {
                let j = ((k as f32 * rate / 4096.0 / 150.0).log2() * 3.6) as i32;
                if (0..24).contains(&j) { bands[j as usize] += *p; }
            }
        });
    }
    let all: f32 = bands.iter().sum();
    (lufs.iter().sum::<f32>() / 2.0, bands.iter().map(|b| 10.0 * (b / all).log10()).collect())
}

fn main() {
    let plain = hear("");
    println!("ERHU plain {:.1}", plain.0);
    for (w, ends) in [("box", [-0.5, 0.5]), ("box-bright", [-1.0, 1.0]), ("hair", [0.0, 6.0]), ("age", [-1.0, 1.0]), ("attack", [-1.0, 1.0]), ("unsteady", [0.0, 6.0]), ("vibrato", [0.0, 4.0])] {
        for x in ends {
            let h = hear(&format!("({w} {x})"));
            println!("ERHU word {w} {x}: level {:+.1}, apart {:.1}", h.0 - plain.0, far(&h.1, &plain.1));
        }
    }
    let row = synth::instruments::node::sounds::all().find(|r| r.0 == "erhu").unwrap();
    let mut all = Vec::new();
    for draw in row.1 {
        if let synth::instruments::node::sounds::Draw::Of(kinds) = draw {
            for (name, line) in *kinds {
                for end in [0, 1] {
                    let set: String = line.iter().map(|(w, a, b)| format!("({w} {})", [a, b][end])).collect();
                    let h = hear(&set);
                    println!("ERHU kind {name} {end}: level {:+.1}, from plain {:.1}", h.0 - plain.0, far(&h.1, &plain.1));
                    all.push((*name, end, h.1));
                }
            }
        }
    }
    for (k, a) in all.iter().enumerate() {
        for b in all[k + 1..].iter().filter(|b| b.0 != a.0) {
            println!("ERHU pair {:.1} {} {} ~ {} {}", far(&a.2, &b.2), a.0, a.1, b.0, b.1);
        }
    }
}

fn far(a: &[f32], b: &[f32]) -> f32 {
    let d: Vec<f32> = a.iter().zip(b).filter(|(x, y)| x.max(**y) > -45.0).map(|(x, y)| x - y).collect();
    dsp::measure::rms(&d)
}
