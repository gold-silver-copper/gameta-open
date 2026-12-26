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
    println!("=== 1. TRAP BASELINE ON b0639f61 (5 styles x 6 consecutive seeds 93040..93046) ===");
    let trap_styles = ["atlanta", "ukdrill", "pluggnb", "phonk", "rage"];
    let mut trap_all: Vec<(&str, Feat)> = Vec::new();
    for &st in &trap_styles {
        let mut bs = Vec::new();
        for seed in 93040..93046u64 {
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
        println!(
            "  => trap/{st:7} consec={:.2}dB (min={:.2}) | mean 2-6k={b26:.2}% >6k={b6p:.2}%",
            mean(&consec),
            consec.iter().copied().fold(f64::INFINITY, f64::min)
        );
    }
    let (tw, tb) = cross_dist(&trap_all);
    println!("TRAP OVERALL BUS: within-style={tw:.2} dB | between-style={tb:.2} dB");

    println!(
        "\n=== 2. RULE 5 BASELINE: WITCH HOUSE, LIVING, DUBSTEP (4 seeds 93040..93044 each) ==="
    );
    for (family, list) in [
        (
            "witch house",
            vec![
                ("witch house", Some("chapel")),
                ("witch house", Some("drag")),
                ("witch house", Some("hex")),
                ("witch house", Some("static")),
            ],
        ),
        ("living", vec![("living", None)]),
        (
            "dubstep",
            vec![
                ("dubstep", Some("deep")),
                ("dubstep", Some("brostep")),
                ("dubstep", Some("tearout")),
                ("dubstep", Some("riddim")),
                ("dubstep", Some("colorbass")),
            ],
        ),
    ] {
        let mut fam_all: Vec<(&str, Feat)> = Vec::new();
        for (genre, st) in list {
            let label = st.unwrap_or(genre);
            let mut bs = Vec::new();
            let mut kits_seen = Vec::new();
            for seed in 93040..93044u64 {
                if let Some((f, desc)) = render_drum_bus(genre, st, seed) {
                    bs.push(f.clone());
                    fam_all.push((label, f));
                    kits_seen.push(desc);
                }
            }
            if bs.len() >= 2 {
                let consec: Vec<f64> = bs.windows(2).map(|w| erb_dist_db(&w[0], &w[1])).collect();
                let b26 = mean(&bs.iter().map(|f| f.bands6[4]).collect::<Vec<_>>());
                let cent = mean(&bs.iter().map(|f| f.centroid_hz).collect::<Vec<_>>());
                println!(
                    "  {genre:11}/{label:9} n={} consec={:.2}dB (min={:.2}) cent={:5.0}Hz 2-6k={b26:4.1}% | ex0: {}",
                    bs.len(),
                    mean(&consec),
                    consec.iter().copied().fold(f64::INFINITY, f64::min),
                    cent,
                    kits_seen.first().map(String::as_str).unwrap_or("")
                );
            }
        }
        let (fw, fb) = cross_dist(&fam_all);
        println!("  => {family:11} OVERALL: within={fw:.2} dB | between={fb:.2} dB");
    }

    println!("\n=== 3. MACHINE KNOB SENSITIVITY MATRIX (DARK VARIATION CALIBRATION) ===");
    let kick_cfgs = [
        ("808-base", "tr808", "(skins -4 0 0 0)"),
        (
            "808-short",
            "tr808",
            "(skins -4 0 0 0) (ring 0.35) (damp 0.45) (hammer 0.7)",
        ),
        (
            "808-punch",
            "tr808",
            "(skins -2 0 0 0) (ring 0.45) (damp 0.3) (drive 8) (strike 0.5)",
        ),
        (
            "808-sub",
            "tr808",
            "(skins -7 0 0 0) (ring 0.9) (hammer 0.4) (drive 4)",
        ),
        ("909-base", "tr909", "(skins -4 0 0 0)"),
        (
            "909-dark",
            "tr909",
            "(skins -5 0 0 0) (ring 0.5) (damp 0.3) (hammer 0.45) (drive 6)",
        ),
        (
            "909-tight",
            "tr909",
            "(skins -2 0 0 0) (ring 0.35) (damp 0.5) (hammer 0.7) (drive 10)",
        ),
    ];
    println!("-- KICK configs (vs 808-base) --");
    let k0 = render_cfg(
        kick_cfgs[0].1,
        r#"(kick "X---------------")"#,
        kick_cfgs[0].2,
    );
    for &(name, kit, cfg) in &kick_cfgs {
        let f = render_cfg(kit, r#"(kick "X---------------")"#, cfg);
        println!(
            "  {name:10} dist={:4.2}dB cent={:4.0}Hz T20={:3.0}ms cr={:4.1} | <60={:4.1}% 60-120={:4.1}% 120-400={:4.1}% 400-2k={:4.1}% 2-6k={:4.1}%",
            erb_dist_db(&k0, &f),
            f.centroid_hz,
            f.t20_ms,
            f.crest_db,
            f.bands6[0],
            f.bands6[1],
            f.bands6[2],
            f.bands6[3],
            f.bands6[4]
        );
    }

    let clap_cfgs = [
        ("lc-base", "low-clap", "(skins 0 -5 0 0)"),
        (
            "lc-dry",
            "low-clap",
            "(skins 0 -6 0 0) (hammer 0.45) (damp 0.5) (ring 0.5) (wires 0.25)",
        ),
        (
            "lc-grit",
            "low-clap",
            "(skins 0 -3 0 0) (hammer 0.65) (wires 0.6) (drive 9)",
        ),
        (
            "lc-deep",
            "low-clap",
            "(skins 0 -9 0 0) (hammer 0.4) (ring 1.3) (wires 0.15) (drive 5)",
        ),
        (
            "909-dark",
            "tr909",
            "(skins 0 -6 0 0) (hammer 0.4) (damp 0.4) (ring 0.55) (wires 0.3) (drive 5)",
        ),
        (
            "909-dry",
            "tr909",
            "(skins 0 -4 0 0) (hammer 0.5) (damp 0.55) (ring 0.45) (wires 0.45) (drive 8)",
        ),
        (
            "808-dark",
            "tr808",
            "(skins 0 -7 0 0) (hammer 0.35) (damp 0.4) (ring 0.6) (wires 0.25) (drive 6)",
        ),
    ];
    println!("-- CLAP+SNARE configs (vs lc-base) --");
    let c0 = render_cfg(
        clap_cfgs[0].1,
        r#"(clap "X---------------") (snare "X---------------")"#,
        clap_cfgs[0].2,
    );
    for &(name, kit, cfg) in &clap_cfgs {
        let f = render_cfg(
            kit,
            r#"(clap "X---------------") (snare "X---------------")"#,
            cfg,
        );
        println!(
            "  {name:10} dist={:4.2}dB cent={:4.0}Hz T20={:3.0}ms cr={:4.1} | 120-400={:4.1}% 400-2k={:4.1}% 2-6k={:4.1}% >6k={:4.1}%",
            erb_dist_db(&c0, &f),
            f.centroid_hz,
            f.t20_ms,
            f.crest_db,
            f.bands6[2],
            f.bands6[3],
            f.bands6[4],
            f.bands6[5]
        );
    }

    let hat_cfgs = [
        ("dh-base", "dull-hat", "(skins 0 0 0 0)"),
        (
            "dh-dark",
            "dull-hat",
            "(skins 0 0 0 -5) (hammer 0.35) (damp 0.55) (ring 0.5) (strike -0.7)",
        ),
        (
            "dh-wood",
            "dull-hat",
            "(skins 0 0 0 -7) (hammer 0.4) (damp 0.3) (ring 0.8) (strike 0.7) (drive 7)",
        ),
        (
            "dh-tight",
            "dull-hat",
            "(skins 0 0 0 2) (hammer 0.5) (damp 0.7) (ring 0.35) (strike 0.6)",
        ),
        (
            "dh-wide",
            "dull-hat",
            "(skins 0 0 0 -3) (hammer 0.6) (damp 0.2) (ring 1.4) (strike -0.5) (drive 4)",
        ),
        (
            "808-dark",
            "tr808",
            "(skins 0 0 0 -8) (hammer 0.25) (damp 0.6) (ring 0.4) (drive 6)",
        ),
    ];
    println!("-- HAT configs (vs dh-base) --");
    let h0 = render_cfg(hat_cfgs[0].1, r#"(hats "X---------------")"#, hat_cfgs[0].2);
    for &(name, kit, cfg) in &hat_cfgs {
        let f = render_cfg(kit, r#"(hats "X---------------")"#, cfg);
        println!(
            "  {name:10} dist={:4.2}dB cent={:4.0}Hz T20={:3.0}ms cr={:4.1} | 400-2k={:4.1}% 2-6k={:4.1}% >6k={:4.1}%",
            erb_dist_db(&h0, &f),
            f.centroid_hz,
            f.t20_ms,
            f.crest_db,
            f.bands6[3],
            f.bands6[4],
            f.bands6[5]
        );
    }
}
