//! Bench only (never merged): what a row may sound like, drawn as for songs, through a page.
use compose::vau;
use synth::instruments::node::sounds::{Draw, of};
const RATE: f32 = 44_100.0;
/// The law's own ear (vau::tests::sounds), its floor at 50 dB.
fn ear(audio: &[f32]) -> Vec<f64> {
    let hz = |i: usize| ((10f64.powf((1.4253 + 37.8742 * i as f64 / 24.0) / 21.4) - 1.0) / 0.004_37) as f32;
    let bands: Vec<(f32, f32)> = (0..24).map(|i| (hz(i), hz(i + 1))).collect();
    let mono: Vec<f32> = audio.chunks(2).map(|c| c.iter().sum()).collect();
    let power = dsp::measure::band_power(&mono, RATE, 4_096, 2_048, &bands);
    let all: f64 = power.iter().map(|p| f64::from(*p)).sum();
    power.iter().map(|p| (10.0 * (f64::from(*p) / all).max(1e-20).log10()).max(-50.0)).collect()
}
fn main() {
    let edges = [(25.0, 50.0), (50.0, 80.0), (80.0, 120.0), (120.0, 180.0), (180.0, 270.0), (270.0, 400.0), (400.0, 600.0), (600.0, 900.0), (900.0, 1350.0), (1350.0, 2000.0), (2000.0, 3000.0), (3000.0, 4500.0), (4500.0, 6500.0), (6500.0, 10000.0), (10000.0, 16000.0)];
    let mut dice = dsp::White::new(5);
    for row in ["wobble", "noise", "long-808", "808-bass", "808-spinz", "808-zay", "808-glide", "808-screw", "808-blown", "darkpad", "pad", "dark-pads", "air-pads", "supersaw-pad", "air-raid-siren", "rave-siren", "smooth-growl", "smooth-wobble", "deep-bass", "yoi-bass", "talking-bass", "metallic-bass", "hollow-bass", "wide-reese", "torn-bass", "bell-bass", "pluck-bass", "underwater-bass", "broken-radio", "grinder-bass", "horn-bass", "plain-bass", "bright-bass"] {
        let mut settings: Vec<(String, String)> = vec![("as it was".into(), String::new())];
        for draw in of(row) {
            if let Draw::Of(all) = draw {
                for (name, line) in all.iter() {
                    for _ in 0..2 {
                        let t = 0.5 + 0.5 * dice.sample();
                        let mut say: Vec<String> = line.iter().map(|(w, a, b)| format!("({w} {:.3})", a + (b - a) * t)).collect();
                        for d in of(row) {
                            if let Draw::Word(w, a, b) = d {
                                say.push(format!("({w} {:.3})", a + (b - a) * (0.5 + 0.5 * dice.sample())));
                            }
                        }
                        settings.push(((*name).to_string(), say.join(" ")));
                    }
                }
            }
        }
        let mut ears: Vec<(String, Vec<f64>)> = Vec::new();
        let mut heard: Vec<(String, Vec<f32>, f32)> = Vec::new();
        for (k, (name, say)) in settings.iter().enumerate() {
            let part = match row {
                "noise" | "air-raid-siren" | "rave-siren" => "(rise 1)",
                _ if row.contains("pad") => "(low (chords (1 2) (5 2)))",
                _ if row.contains("808") => "(low (low (tune (1 1) (5 1/2) (4 1/2) (1 1) (3 1))))",
                _ => "(wobbled (rates 4) (low (low (tune (1 1) (1 1) (5 1) (4 1)))))",
            };
            let page = |part: &str| format!("(song t (bpm 120) (key d minor) (players (v {row} {say})) (section 1 full (v {part})))");
            let song = vau::song("t", &page(part), |_| None).or_else(|_| vau::song("t", &page("(tune (d1 1) (f1 1/2) (d1 1/2) (c1 1) (a1 1/2) (d2 1/2))"), |_| None));
            let song = match song { Ok(s) => s, Err(e) => { println!("REFUSED {row} {name} {say}: {e}"); continue } };
            let score = match vau::play::score(&song) { Ok(s) => s.0, Err(e) => { println!("REFUSED {row} {name} {say}: {}", e.0); continue } };
            let x = compose::pattern::measure::render(&score, 0.0).unwrap_or_else(|e| panic!("{}", e.0));
            let mid: Vec<f32> = x.as_chunks::<2>().0.iter().map(|[l, r]| 0.5 * (l + r)).collect();
            let p = dsp::measure::band_power(&mid, RATE, 8192, 2048, &edges);
            let most = p.iter().copied().fold(1e-20, f32::max);
            let b: Vec<f32> = p.iter().map(|v| (10.0 * (v / most).max(1e-6).log10()).max(-45.0)).collect();
            let l = dsp::measure::loudness(&x, RATE);
            println!("DRAW {row} {k:02} {name} | {l:.1} LUFS peak {:.2} | {} | {say}", x.iter().fold(0.0f32, |a, b| a.max(b.abs())), b.iter().map(|v| format!("{v:.0}")).collect::<Vec<_>>().join(" "));
            synth::play::wav::write(std::path::Path::new(&format!("{row}-{k:02}-{}.wav", name.replace([' ', ','], "-"))), &x).unwrap();
            ears.push((name.clone(), ear(&x)));
            heard.push((name.clone(), b, l));
        }
        for (i, (name, b, _)) in heard.iter().enumerate() {
            let near = heard.iter().enumerate().filter(|(j, o)| *j != i && o.0 != *name).map(|(_, o)| {
                let d: Vec<f32> = b.iter().zip(&o.1).map(|(x, y)| x - y).collect();
                let m = d.iter().sum::<f32>() / d.len() as f32;
                ((d.iter().map(|v| (v - m).powi(2)).sum::<f32>() / d.len() as f32).sqrt(), o.0.clone())
            }).min_by(|a, b| a.0.total_cmp(&b.0));
            println!("NEAR {row} {i:02} {name}: {near:.1?}");
        }
        let mut pairs: Vec<(f64, String)> = Vec::new();
        for (i, a) in ears.iter().enumerate().skip(1) { for b in &ears[i + 1..] { if a.0 != b.0 {
            let d = (a.1.iter().zip(&b.1).map(|(x, y)| (x - y).powi(2)).sum::<f64>() / 24.0).sqrt();
            pairs.push((d, format!("{} ~ {}", a.0, b.0)));
        } } }
        pairs.sort_by(|a, b| a.0.total_cmp(&b.0));
        println!("EAR {row}: mean {:.1}, nearest {}", pairs.iter().map(|p| p.0).sum::<f64>() / pairs.len() as f64, pairs.iter().take(6).map(|p| format!("{:.1} {}", p.0, p.1)).collect::<Vec<_>>().join("; "));
    }
}
