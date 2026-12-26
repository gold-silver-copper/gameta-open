//! Ear-near acoustic diversity audit of trap's drums across all 5 trap styles
//! (`atlanta`, `ukdrill`, `pluggnb`, `phonk`, `rage`):
//! 1. Calibration: 24-ERB spectral distance, centroid, T20 decay, crest, and
//!    stereo S/M width across our 5 acoustic kits and 4 machine kits.
//! 2. Per-piece (kick, clap, hat) timbre across 10 consecutive seeds x 5 trap
//!    styles (50 songs): within-style consecutive distance vs cross-style
//!    distance vs calibration references.
//! 3. Full drum-bus (first `full` scene, 8 bars, drum players only) across 4
//!    consecutive seeds x 5 trap styles (20 songs): within-style consecutive
//!    distance vs cross-style distance.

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
    // Glasberg & Moore ERB-rate scale from 40 Hz to 14000 Hz.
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

    // Crest factor & S/M stereo width.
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

    // T20 decay time (ms) from peak 5 ms RMS window to -20 dB below peak.
    let win = (RATE as usize / 200).max(1); // 5 ms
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
    let thresh = pk_v * 0.1; // -20 dB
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

/// Mean absolute dB difference across the 24 ERB bands (perceptual timbre distance).
fn erb_dist_db(a: &Feat, b: &Feat) -> f64 {
    let mut sum = 0.0;
    for i in 0..ERB_N {
        sum += (a.erb_db[i] - b.erb_db[i]).abs();
    }
    sum / ERB_N as f64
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

fn render_hit(kit: &str, piece: &str, skins: [f32; 4], room_db: f32, wide: f32) -> Feat {
    let page = format!(
        r#"(use "forms")
(song t (bpm 120) (key d minor) (swing 50) (seed 1)
  (players (d {kit} (skins {} {} {} {}) (wide {wide}) (room {room_db})))
  (section 1 full (d (grid ({piece} "X---------------")))))"#,
        skins[0], skins[1], skins[2], skins[3]
    );
    let song = vau::song("p", &page, vau::shelf).expect("hit song");
    let (sc, _) = score(&song).expect("hit score");
    let audio = render(&sc, 0.5).expect("hit render");
    // Take first 0.7 s (covers kick/clap/hat decay cleanly).
    let cap = (RATE as usize * 7 / 10 * 2).min(audio.len());
    analyze(&audio[..cap])
}

fn render_trap_drum_bus(style: &str, seed: u64) -> (Feat, String, usize) {
    let page = vau::page_as("trap", style, seed).expect("page");
    let mut song = vau::song("p", &page, vau::shelf).expect("song");

    let mut desc = Vec::new();
    let keep: Vec<String> = song
        .players
        .iter()
        .filter(|p| matches!(p.instrument, Instrument::Kit(_)))
        .map(|p| {
            if let Instrument::Kit(k) = p.instrument {
                desc.push(format!(
                    "{}={}({:.0},{:.0},{:.0})",
                    p.name,
                    kit_word(k.sound),
                    p.skins[0],
                    p.skins[1],
                    p.skins[3]
                ));
            }
            p.name.to_string()
        })
        .collect();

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

    let hits_in_win = song
        .music
        .events
        .iter()
        .filter(|e| {
            matches!(e.what, What::Hit { .. })
                && e.at.to_f64() >= first_full_bar as f64
                && e.at.to_f64() < (first_full_bar + 8) as f64
        })
        .count();

    let (sc, _) = score(&song).expect("score");
    let audio = render(&sc, 0.5).expect("render");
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
    (analyze(slice), desc.join(" "), hits_in_win)
}

fn mean(xs: &[f64]) -> f64 {
    xs.iter().sum::<f64>() / xs.len().max(1) as f64
}

fn std_dev(xs: &[f64]) -> f64 {
    let m = mean(xs);
    (xs.iter().map(|x| (x - m) * (x - m)).sum::<f64>() / xs.len().max(1) as f64).sqrt()
}

fn main() {
    println!("=== 1. CALIBRATION: ACOUSTIC KITS vs MACHINE KITS (dry, skins 0) ===");
    let acoustic = ["kit", "tight-kit", "metal-kit", "garage-kit", "studio-kit"];
    let machines = ["tr808", "tr909", "low-clap", "dull-hat"];
    for (piece_name, piece_word) in [
        ("KICK", "kick"),
        ("CLAP/SNARE", "clap"),
        ("SNARE", "snare"),
        ("HAT", "hats"),
    ] {
        let ac_feats: Vec<(&str, Feat)> = acoustic
            .iter()
            .map(|&k| {
                (
                    k,
                    render_hit(
                        k,
                        if piece_word == "clap" {
                            "snare"
                        } else {
                            piece_word
                        },
                        [0.0; 4],
                        -30.0,
                        1.0,
                    ),
                )
            })
            .collect();
        let ma_feats: Vec<(&str, Feat)> = machines
            .iter()
            .map(|&k| (k, render_hit(k, piece_word, [0.0; 4], -30.0, 1.0)))
            .collect();
        let mut ac_d = Vec::new();
        for i in 0..ac_feats.len() {
            for j in (i + 1)..ac_feats.len() {
                ac_d.push(erb_dist_db(&ac_feats[i].1, &ac_feats[j].1));
            }
        }
        let mut ma_d = Vec::new();
        for i in 0..ma_feats.len() {
            for j in (i + 1)..ma_feats.len() {
                ma_d.push(erb_dist_db(&ma_feats[i].1, &ma_feats[j].1));
            }
        }
        println!(
            "  {piece_name:10} | 5 acoustic kits pairwise ERB dist: mean={:.2} dB (min={:.2}, max={:.2}) | 4 machines: mean={:.2} dB (808vs909={:.2} dB)",
            mean(&ac_d),
            ac_d.iter().copied().fold(f64::INFINITY, f64::min),
            ac_d.iter().copied().fold(0.0, f64::max),
            mean(&ma_d),
            erb_dist_db(&ma_feats[0].1, &ma_feats[1].1),
        );
        for (k, f) in &ma_feats {
            println!(
                "    machine {k:9}: cent={:6.0}Hz T20={:4.0}ms cr={:4.1}dB | <60={:4.1}% 60-120={:4.1}% 120-400={:4.1}% 400-2k={:4.1}% 2-6k={:4.1}% >6k={:4.1}%",
                f.centroid_hz,
                f.t20_ms,
                f.crest_db,
                f.bands6[0],
                f.bands6[1],
                f.bands6[2],
                f.bands6[3],
                f.bands6[4],
                f.bands6[5]
            );
        }
    }

    println!(
        "\n=== 2. PER-PIECE TRAP DIVERSITY ACROSS 5 STYLES x 10 CONSECUTIVE SEEDS (93040..93050) ==="
    );
    let styles = ["atlanta", "ukdrill", "pluggnb", "phonk", "rage"];
    let mut all_kick: Vec<(&str, Feat)> = Vec::new();
    let mut all_clap: Vec<(&str, Feat)> = Vec::new();
    let mut all_hat: Vec<(&str, Feat)> = Vec::new();

    for &style in &styles {
        let mut ks = Vec::new();
        let mut cs = Vec::new();
        let mut hs = Vec::new();
        let mut k808 = 0usize;
        let mut k909 = 0usize;
        for seed in 93040..93050u64 {
            let page = vau::page_as("trap", style, seed).expect("page");
            let song = vau::song("p", &page, vau::shelf).expect("song");
            for p in &song.players {
                let Instrument::Kit(k) = p.instrument else {
                    continue;
                };
                let kw = kit_word(k.sound);
                let room = -20.0; // isolate timbre + skins + width first, bus includes real room
                match &*p.name {
                    "kick" => {
                        if kw == "tr808" {
                            k808 += 1;
                        } else if kw == "tr909" {
                            k909 += 1;
                        }
                        let f = render_hit(kw, "kick", p.skins, room, p.channel.width);
                        ks.push(f.clone());
                        all_kick.push((style, f));
                    }
                    "clap" => {
                        let f = render_hit(kw, "clap", p.skins, room, p.channel.width);
                        cs.push(f.clone());
                        all_clap.push((style, f));
                    }
                    "hats" => {
                        let f = render_hit(kw, "hats", p.skins, room, p.channel.width);
                        hs.push(f.clone());
                        all_hat.push((style, f));
                    }
                    _ => {}
                }
            }
        }
        let consec = |xs: &[Feat]| -> Vec<f64> {
            xs.windows(2).map(|w| erb_dist_db(&w[0], &w[1])).collect()
        };
        let kc = consec(&ks);
        let cc = consec(&cs);
        let hc = consec(&hs);
        println!(
            "{style:8} (kick 808={k808} 909={k909}) | KICK consec={:.2}dB (cent={:.0}±{:.0}Hz T20={:.0}±{:.0}ms) | CLAP consec={:.2}dB (cent={:.0}±{:.0}Hz) | HAT consec={:.2}dB (cent={:.0}±{:.0}Hz)",
            mean(&kc),
            mean(&ks.iter().map(|f| f.centroid_hz).collect::<Vec<_>>()),
            std_dev(&ks.iter().map(|f| f.centroid_hz).collect::<Vec<_>>()),
            mean(&ks.iter().map(|f| f.t20_ms).collect::<Vec<_>>()),
            std_dev(&ks.iter().map(|f| f.t20_ms).collect::<Vec<_>>()),
            mean(&cc),
            mean(&cs.iter().map(|f| f.centroid_hz).collect::<Vec<_>>()),
            std_dev(&cs.iter().map(|f| f.centroid_hz).collect::<Vec<_>>()),
            mean(&hc),
            mean(&hs.iter().map(|f| f.centroid_hz).collect::<Vec<_>>()),
            std_dev(&hs.iter().map(|f| f.centroid_hz).collect::<Vec<_>>()),
        );
    }

    let cross_dist = |xs: &[(&str, Feat)]| -> (f64, f64) {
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
    };
    let (ks, kd) = cross_dist(&all_kick);
    let (cs, cd) = cross_dist(&all_clap);
    let (hs, hd) = cross_dist(&all_hat);
    println!(
        "OVERALL PIECE PAIRWISE ERB DIST | KICK within={ks:.2}dB between={kd:.2}dB | CLAP within={cs:.2}dB between={cd:.2}dB | HAT within={hs:.2}dB between={hd:.2}dB"
    );

    println!(
        "\n=== 3. FULL DRUM-BUS (8-BAR FIRST FULL SCENE, REAL ROOMS/LEVELS/PATTERNS) x 4 CONSECUTIVE SEEDS ==="
    );
    let mut all_bus: Vec<(&str, Feat)> = Vec::new();
    for &style in &styles {
        let mut bs = Vec::new();
        for seed in 93040..93044u64 {
            let (f, desc, hits) = render_trap_drum_bus(style, seed);
            println!(
                "  {style:8} #{seed} hits={hits:3} cent={:5.0}Hz cr={:4.1}dB S/M={:5.1}dB | <60={:4.1}% 60-120={:4.1}% 120-400={:4.1}% 400-2k={:4.1}% 2-6k={:4.1}% >6k={:4.1}% | {desc}",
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
            all_bus.push((style, f));
        }
        let consec: Vec<f64> = bs.windows(2).map(|w| erb_dist_db(&w[0], &w[1])).collect();
        println!(
            "  -> {style:8} CONSECUTIVE DRUM-BUS ERB DIST: mean={:.2} dB ({:?})",
            mean(&consec),
            consec
                .iter()
                .map(|x| (x * 100.0).round() / 100.0)
                .collect::<Vec<_>>()
        );
    }
    let (bs_same, bs_diff) = cross_dist(&all_bus);
    println!(
        "OVERALL FULL DRUM-BUS ERB DIST: within-style={bs_same:.2} dB | between-style={bs_diff:.2} dB"
    );
}
