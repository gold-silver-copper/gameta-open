//! Baseline ear-near drum diversity probe on `origin/feral/trap-glide` (b0639f61):
//! 1. Trap (5 styles x 6 consecutive seeds 93040..93046): full 8-bar drum-bus
//!    24-ERB consecutive / within / between distances + exact 2-6 kHz & >6 kHz
//!    dark bounds per style.
//! 2. Rule 5 baseline (no changes): witch house (4 styles), living, and dubstep
//!    (5 styles) x 4 consecutive seeds 93040..93044 measured the exact same way.
//! 3. Machine knob sensitivity matrix on `tr808`, `tr909`, `low-clap`, `dull-hat`
//!    to calibrate dark, high-contrast per-style trap palettes.

use compose::pattern::lower::RATE;
use compose::pattern::measure::render;
use compose::vau;
use compose::vau::music::What;
use compose::vau::play::{Instrument, score};
use synth::instruments::node::kit::KitSound;

const RATE_F: f32 = RATE as f32;
const ERB_N: usize = 24;

#[derive(Clone)]
struct Feat {
    centroid_hz: f64,
    t20_ms: f64,
    crest_db: f64,
    sm_db: f64,
    bands6: [f64; 6],
    erb_db: [f64; ERB_N],
}

fn mono(stereo: &[f32]) -> Vec<f32> {
    stereo
        .chunks_exact(2)
        .map(|c| 0.5 * (c[0] + c[1]))
        .collect()
}

fn erb_edges() -> [f64; ERB_N + 1] {
    let to_erb = |f: f64| 21.4 * (0.00437 * f + 1.0).log10();
    let from_erb = |e: f64| (10f64.powf(e / 21.4) - 1.0) / 0.00437;
    let lo = to_erb(40.0);
    let hi = to_erb(14_000.0);
    let mut edges = [0.0; ERB_N + 1];
    for (i, slot) in edges.iter_mut().enumerate() {
        let e = lo + (hi - lo) * (i as f64 / ERB_N as f64);
        *slot = from_erb(e);
    }
    edges
}

fn analyze(stereo: &[f32]) -> Feat {
    let m = mono(stereo);
    let n = 4096usize;
    let hop = 2048usize;
    let bin_hz = f64::from(RATE_F) / n as f64;
    let edges = erb_edges();
    let mut erb = [0.0f64; ERB_N];
    let mut b6 = [0.0f64; 6];
    let (mut num_c, mut den_c, mut tot) = (0.0f64, 0.0f64, 0.0f64);

    let src = if m.len() < n {
        let mut p = vec![0.0f32; n];
        p[..m.len()].copy_from_slice(&m);
        p
    } else {
        m.clone()
    };
    dsp::measure::spectra(&src, n, hop, |bins| {
        for (k, &p) in bins.iter().enumerate().skip(1) {
            let hz = k as f64 * bin_hz;
            let pf = f64::from(p);
            tot += pf;
            num_c += hz * pf;
            den_c += pf;
            let idx = if hz < 60.0 {
                0
            } else if hz < 120.0 {
                1
            } else if hz < 400.0 {
                2
            } else if hz < 2000.0 {
                3
            } else if hz < 6000.0 {
                4
            } else {
                5
            };
            b6[idx] += pf;
            if hz >= edges[0] && hz < edges[ERB_N] {
                for i in 0..ERB_N {
                    if hz >= edges[i] && hz < edges[i + 1] {
                        erb[i] += pf;
                        break;
                    }
                }
            }
        }
    });

    let mut bands6 = [0.0; 6];
    for i in 0..6 {
        bands6[i] = 100.0 * b6[i] / tot.max(1e-20);
    }
    let erb_tot: f64 = erb.iter().sum::<f64>().max(1e-20);
    let mut erb_db = [0.0; ERB_N];
    for i in 0..ERB_N {
        erb_db[i] = 10.0 * (erb[i] / erb_tot).max(1e-8).log10();
    }

    let (mut m2, mut s2, mut pk, mut st2) = (0.0f64, 0.0f64, 0.0f64, 0.0f64);
    for c in stereo.chunks_exact(2) {
        let l = f64::from(c[0]);
        let r = f64::from(c[1]);
        let mid = 0.5 * (l + r);
        let side = 0.5 * (l - r);
        m2 += mid * mid;
        s2 += side * side;
        st2 += 0.5 * (l * l + r * r);
        pk = pk.max(l.abs()).max(r.abs());
    }
    let rms = (st2 / (stereo.len() / 2).max(1) as f64).sqrt();
    let crest_db = 20.0 * (pk.max(1e-10) / rms.max(1e-10)).log10();
    let sm_db = 10.0 * (s2.max(1e-16) / m2.max(1e-16)).log10();

    let win = (RATE as usize / 200).max(1);
    let mut env = Vec::new();
    for ch in m.chunks(win) {
        let e = (ch.iter().map(|&x| f64::from(x) * f64::from(x)).sum::<f64>()
            / ch.len().max(1) as f64)
            .sqrt();
        env.push(e);
    }
    let (pk_i, pk_v) = env
        .iter()
        .copied()
        .enumerate()
        .max_by(|a, b| a.1.total_cmp(&b.1))
        .unwrap_or((0, 0.0));
    let thresh = pk_v * 0.1;
    let mut end_i = pk_i;
    for (i, &v) in env.iter().enumerate().skip(pk_i) {
        if v >= thresh {
            end_i = i;
        }
    }
    let t20_ms = ((end_i - pk_i + 1) * 5) as f64;

    Feat {
        centroid_hz: num_c / den_c.max(1e-20),
        t20_ms,
        crest_db,
        sm_db,
        bands6,
        erb_db,
    }
}

fn erb_dist_db(a: &Feat, b: &Feat) -> f64 {
    (0..ERB_N)
        .map(|i| (a.erb_db[i] - b.erb_db[i]).abs())
        .sum::<f64>()
        / ERB_N as f64
}

fn kit_word(sound: KitSound) -> &'static str {
    match sound {
        KitSound::Stage => "kit",
        KitSound::Tight => "tight-kit",
        KitSound::Metal => "metal-kit",
        KitSound::Garage => "garage-kit",
        KitSound::Studio => "studio-kit",
        KitSound::Tr808 => "tr808",
        KitSound::Tr909 => "tr909",
        KitSound::LowClap => "low-clap",
        KitSound::DullHat => "dull-hat",
    }
}

fn mean(xs: &[f64]) -> f64 {
    xs.iter().sum::<f64>() / xs.len().max(1) as f64
}

fn cross_dist(xs: &[(&str, Feat)]) -> (f64, f64) {
    let (mut same, mut diff) = (Vec::new(), Vec::new());
    for i in 0..xs.len() {
        for j in (i + 1)..xs.len() {
            let d = erb_dist_db(&xs[i].1, &xs[j].1);
            if xs[i].0 == xs[j].0 {
                same.push(d);
            } else {
                diff.push(d);
            }
        }
    }
    (mean(&same), mean(&diff))
}

fn render_drum_bus(genre: &str, style: Option<&str>, seed: u64) -> Option<(Feat, String)> {
    let page = match style {
        Some(s) => vau::page_as(genre, s, seed).ok()?,
        None => vau::piece(genre, seed).ok()?.page,
    };
    let mut song = vau::song("p", &page, vau::shelf).ok()?;
    let mut desc = Vec::new();
    let keep: Vec<String> = song
        .players
        .iter()
        .filter(|p| matches!(p.instrument, Instrument::Kit(_)))
        .map(|p| {
            if let Instrument::Kit(k) = p.instrument {
                desc.push(format!("{}={}", p.name, kit_word(k.sound)));
            }
            p.name.to_string()
        })
        .collect();
    if keep.is_empty() {
        return None;
    }

    let first_full_bar = song
        .music
        .events
        .iter()
        .filter_map(|e| match &e.what {
            What::Section { role, .. } if &**role == "full" => Some(e.at.to_f64().round() as i64),
            _ => None,
        })
        .min()
        .unwrap_or(8);

    song.players.retain(|p| keep.iter().any(|k| k == &*p.name));
    song.music.events.retain(|e| match e.part.as_deref() {
        None => true,
        Some(who) => keep.iter().any(|k| k == who),
    });

    let (sc, _) = score(&song).ok()?;
    let audio = render(&sc, 0.4).ok()?;
    let sec_per_bar = 240.0 / f64::from(song.bpm);
    let s0 =
        ((first_full_bar as f64 * sec_per_bar * f64::from(RATE_F)) as usize * 2).min(audio.len());
    let s1 = (((first_full_bar + 8) as f64 * sec_per_bar * f64::from(RATE_F)) as usize * 2)
        .min(audio.len());
    let slice = if s1 > s0 + 2000 {
        &audio[s0..s1]
    } else {
        &audio[..]
    };
    Some((analyze(slice), desc.join(" ")))
}

fn render_cfg(kit: &str, grid: &str, settings: &str) -> Feat {
    let page = format!(
        r#"(use "forms")
(song t (bpm 120) (key d minor) (swing 50) (seed 1)
  (players (d {kit} {settings} (room -24)))
  (section 1 full (d (grid {grid}))))"#
    );
    let song = vau::song("p", &page, vau::shelf).expect("cfg song");
    let (sc, _) = score(&song).expect("cfg score");
    let audio = render(&sc, 0.4).expect("cfg render");
    let cap = (RATE as usize * 7 / 10 * 2).min(audio.len());
    analyze(&audio[..cap])
}

fn main() {
    println!(
        "=== TRAP DRUMS EVAL ON feral/trap-drums (5 styles x 8 consecutive seeds 93040..93048) ==="
    );
    let trap_styles = ["atlanta", "ukdrill", "pluggnb", "phonk", "rage"];
    let base_26k = [3.36, 2.67, 2.06, 7.32, 1.99];
    let base_6p = [2.78, 2.20, 1.57, 0.28, 1.65];
    let mut trap_all: Vec<(&str, Feat)> = Vec::new();
    let mut per_style: Vec<(&str, Vec<Feat>)> = Vec::new();
    for (si, &st) in trap_styles.iter().enumerate() {
        let mut bs = Vec::new();
        for seed in 93040..93048u64 {
            if let Some((f, desc)) = render_drum_bus("trap", Some(st), seed) {
                println!(
                    "  trap/{st:7} #{seed} cent={:5.0}Hz cr={:4.1} S/M={:5.1} | <60={:4.1}% 60-120={:4.1}% 120-400={:4.1}% 400-2k={:4.1}% 2-6k={:4.1}% >6k={:4.1}% | {desc}",
                    f.centroid_hz,
                    f.crest_db,
                    f.sm_db,
                    f.bands6[0],
                    f.bands6[1],
                    f.bands6[2],
                    f.bands6[3],
                    f.bands6[4],
                    f.bands6[5]
                );
                bs.push(f.clone());
                trap_all.push((st, f));
            }
        }
        let consec: Vec<f64> = bs.windows(2).map(|w| erb_dist_db(&w[0], &w[1])).collect();
        let b26 = mean(&bs.iter().map(|f| f.bands6[4]).collect::<Vec<_>>());
        let b6p = mean(&bs.iter().map(|f| f.bands6[5]).collect::<Vec<_>>());
        let cstr: Vec<String> = consec.iter().map(|d| format!("{d:.2}")).collect();
        println!(
            "  => trap/{st:7} consec={:.2}dB (min={:.2}, [{}]) | 2-6k={b26:.2}% (base {:.2}%) >6k={b6p:.2}% (base {:.2}%)",
            mean(&consec),
            consec.iter().copied().fold(f64::INFINITY, f64::min),
            cstr.join(", "),
            base_26k[si],
            base_6p[si],
        );
        per_style.push((st, bs));
    }
    let (tw, tb) = cross_dist(&trap_all);
    println!(
        "\nTRAP OVERALL 5-STYLE BUS: within-style={tw:.2} dB | between-style={tb:.2} dB (ratio={:.2}x)",
        tb / tw.max(1e-6)
    );
    let non_phonk: Vec<(&str, Feat)> = trap_all
        .iter()
        .filter(|(s, _)| *s != "phonk")
        .cloned()
        .collect();
    let (nw, nb) = cross_dist(&non_phonk);
    println!(
        "TRAP 4-STYLE (NO PHONK):  within-style={nw:.2} dB | between-style={nb:.2} dB (ratio={:.2}x)",
        nb / nw.max(1e-6)
    );
    println!("\n5x5 STYLE PAIRWISE ERB DIST MATRIX (dB):");
    for (i, (si, fi)) in per_style.iter().enumerate() {
        let mut row = Vec::new();
        for (j, (_, fj)) in per_style.iter().enumerate() {
            let mut ds = Vec::new();
            for (a_idx, a) in fi.iter().enumerate() {
                for (b_idx, b) in fj.iter().enumerate() {
                    if i == j && a_idx >= b_idx {
                        continue;
                    }
                    ds.push(erb_dist_db(a, b));
                }
            }
            row.push(format!("{:5.2}", mean(&ds)));
        }
        println!("  {si:8}: {}", row.join("  "));
    }

    // Kick T20 check under glides (ukdrill, pluggnb vs atlanta, rage)
    println!("\n=== KICK T20 SAMPLE CHECK (generated songs #93040..93046) ===");
    for &st in &["ukdrill", "pluggnb", "atlanta", "rage"] {
        let mut t20s = Vec::new();
        for seed in 93040..93046u64 {
            let page = vau::page_as("trap", st, seed).expect("page_as");
            let mut song = vau::song("k", &page, vau::shelf).expect("song");
            let k_player = song
                .players
                .iter()
                .find(|p| &*p.name == "kick")
                .cloned()
                .expect("kick");
            // Measure lone kick hit using the exact generated kick player settings!
            song.players = vec![k_player];
            song.music.events.clear();
            let hit = vau::song(
                "one",
                r#"(use "forms") (song t (bpm 120) (key d minor) (swing 50) (seed 1) (players (kick tr808)) (section 1 full (kick (grid (kick "X---------------")))))"#,
                vau::shelf,
            ).expect("hit");
            song.music = hit.music;
            song.bpm = 120;
            let (sc, _) = score(&song).expect("kscore");
            let audio = render(&sc, 0.4).expect("krender");
            let cap = (RATE as usize * 7 / 10 * 2).min(audio.len());
            let f = analyze(&audio[..cap]);
            t20s.push(f.t20_ms);
        }
        println!(
            "  {st:8} kick T20 ms: {:?} (mean={:.0}ms, max={:.0}ms)",
            t20s,
            mean(&t20s),
            t20s.iter().copied().fold(0.0f64, f64::max)
        );
    }
}
