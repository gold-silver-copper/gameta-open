//! Scratch renderer + spectral crack/body diagnostic for revised ukdrill, pluggnb,
//! and witch house/static drum lines on SOUNDS.

use compose::pattern::lower::RATE;
use compose::pattern::measure::{frame, render};
use compose::pattern::time::Q;
use compose::vau;
use compose::vau::music::What;
use compose::vau::play::{Instrument, Player, Song, score};
use std::path::Path;
use synth::instruments::node::kit::KitSound;

const RATE_F: f32 = RATE as f32;
const TARGET_LUFS: f64 = -18.0;

fn db(x: f64) -> f64 {
    10.0 * x.max(1e-24).log10()
}

fn kit_word(s: KitSound) -> &'static str {
    match s {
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

fn first_full_bar(song: &Song) -> i64 {
    song.music
        .events
        .iter()
        .filter_map(|e| match &e.what {
            What::Section { role, .. } if &**role == "full" => Some(e.at.to_f64().round() as i64),
            _ => None,
        })
        .min()
        .unwrap_or(8)
}

fn only(s: &Song, keep: &dyn Fn(&Player) -> bool) -> Song {
    let mut t = s.clone();
    t.players.retain(|p| keep(p));
    let names: Vec<_> = t.players.iter().map(|p| p.name.clone()).collect();
    t.music.events.retain(|e| {
        e.part
            .as_deref()
            .is_none_or(|n| names.iter().any(|k| &**k == n))
    });
    t
}

fn render_slice(song: &Song, start: i64, bars: i64) -> Vec<f32> {
    let mut sc = score(song).expect("score").0;
    sc.chart.end = sc.chart.end.min(Q::bars(start + bars));
    let audio = render(&sc, 0.25).expect("render");
    let total = audio.len() / 2;
    let i0 = frame(start as f64, f64::from(song.bpm), RATE_F).min(total);
    let i1 = frame((start + bars) as f64, f64::from(song.bpm), RATE_F)
        .min(total)
        .max(i0);
    audio[2 * i0..2 * i1].to_vec()
}

fn bands() -> Vec<(f32, f32)> {
    let erb_hz =
        |i| ((10.0f64.powf((1.4253 + 37.8742 * i as f64 / 24.0) / 21.4) - 1.0) / 0.00437) as f32;
    let mut b = vec![
        (20.0, 20_000.0),   // 0: total
        (20.0, 60.0),       // 1: sub
        (65.0, 130.0),      // 2: kick body
        (120.0, 400.0),     // 3: snare/clap body
        (800.0, 2500.0),    // 4: snare/clap crack
        (2000.0, 6000.0),   // 5: 2-6 kHz
        (6000.0, 20_000.0), // 6: >6 kHz
        (3000.0, 10_000.0), // 7: click / hats
    ];
    b.extend((0..24).map(|i| (erb_hz(i), erb_hz(i + 1))));
    b
}

struct Metrics {
    sub_pct: f64,
    body_db: f64,
    crack_over_body_db: f64,
    crack_pct: f64,
    s13_pct: f64,
    pct_26: f64,
    pct_hi6: f64,
    clk_db: f64,
    hats_pow: f64,
    erb: Vec<f64>,
}

fn measure_seg(audio: &[f32], b: &[(f32, f32)]) -> Metrics {
    let mono: Vec<f32> = audio.chunks(2).map(|c| 0.5 * (c[0] + c[1])).collect();
    let p = dsp::measure::band_power(&mono, RATE_F, 4096, 2048, b);
    let tot = f64::from(p[0]).max(1e-24);
    let etot = p[9..].iter().map(|&v| f64::from(v)).sum::<f64>().max(1e-24);
    let erb = p[9..]
        .iter()
        .map(|&v| db((f64::from(v) / etot).max(1e-5)))
        .collect();
    Metrics {
        sub_pct: 100.0 * f64::from(p[1]) / tot,
        body_db: db(f64::from(p[2])),
        crack_over_body_db: db(f64::from(p[4]) / f64::from(p[3]).max(1e-24)),
        crack_pct: 100.0 * f64::from(p[4]) / tot,
        s13_pct: 100.0 * f64::from(p[8]) / tot,
        pct_26: 100.0 * f64::from(p[5]) / tot,
        pct_hi6: 100.0 * f64::from(p[6]) / tot,
        clk_db: db(f64::from(p[7]) / f64::from(p[2]).max(1e-24)),
        hats_pow: f64::from(p[7]),
        erb,
    }
}

fn erb_dist(a: &[f64], b: &[f64]) -> f64 {
    (a.iter().zip(b).map(|(x, y)| (x - y).powi(2)).sum::<f64>() / 24.0).sqrt()
}

fn check_style(genre: &str, style: &str, b: &[(f32, f32)]) {
    let kicks = |p: &Player| matches!(&*p.name, "kick" | "clap" | "hats" | "drums");
    let mut buses = Vec::new();
    let mut c_cracks = Vec::new();
    let mut k_subs = Vec::new();
    let mut k_clks = Vec::new();
    let mut lifts = Vec::new();
    for seed in 93040..93046u64 {
        let page = vau::page_as(genre, style, seed).expect("page_as");
        let song = vau::song("p", &page, vau::shelf).expect("song");
        let s0 = first_full_bar(&song);
        let bus = measure_seg(&render_slice(&only(&song, &kicks), s0, 8), b);
        let no_hats = measure_seg(
            &render_slice(&only(&song, &|p| kicks(p) && &*p.name != "hats"), s0, 8),
            b,
        );
        lifts.push(db(bus.hats_pow / no_hats.hats_pow.max(1e-24)));
        let crack_who = if song.players.iter().any(|p| &*p.name == "clap") {
            "clap"
        } else {
            "drums"
        };
        let cm = measure_seg(
            &render_slice(&only(&song, &|p| &*p.name == crack_who), s0, 4),
            b,
        );
        let cname = song
            .players
            .iter()
            .find(|p| &*p.name == crack_who)
            .and_then(|p| match p.instrument {
                Instrument::Kit(k) => Some(kit_word(k.sound)),
                _ => None,
            })
            .unwrap_or("?");
        c_cracks.push((
            seed,
            cname,
            cm.crack_over_body_db,
            cm.crack_pct,
            cm.s13_pct,
            cm.pct_hi6,
        ));
        if song.players.iter().any(|p| &*p.name == "kick") {
            let km = measure_seg(
                &render_slice(&only(&song, &|p| &*p.name == "kick"), s0, 4),
                b,
            );
            k_subs.push(km.sub_pct);
            k_clks.push(km.clk_db);
        }
        buses.push(bus);
    }
    let min_erb = buses
        .windows(2)
        .map(|w| erb_dist(&w[0].erb, &w[1].erb))
        .fold(99.0, f64::min);
    let mean_26 = buses.iter().map(|m| m.pct_26).sum::<f64>() / 6.0;
    let mean_hi6 = buses.iter().map(|m| m.pct_hi6).sum::<f64>() / 6.0;
    let mean_bus_crack = buses.iter().map(|m| m.crack_over_body_db).sum::<f64>() / 6.0;
    let min_clap_crack = c_cracks.iter().map(|x| x.2).fold(99.0, f64::min);
    let mean_clap_crack = c_cracks.iter().map(|x| x.2).sum::<f64>() / 6.0;
    let min_lift = lifts.iter().copied().fold(99.0, f64::min);
    let min_ksub = k_subs.iter().copied().fold(99.0, f64::min);
    let max_kclk = k_clks.iter().copied().fold(-99.0, f64::max);
    println!(
        "DIAG {genre}/{style:8} | min_erb={min_erb:.2} 2-6={mean_26:.2}% >6={mean_hi6:.2}% | bus_crk={mean_bus_crack:+.1}dB clap_crk={mean_clap_crack:+.1}dB(min {min_clap_crack:+.1}) | lift_min={min_lift:.1}dB ksub_min={min_ksub:.1}% kclk_max={max_kclk:.1}dB"
    );
    for (seed, cname, crk, cpct, s13, hi6) in c_cracks {
        println!(
            "  #{seed} ({cname:8}): clap crk/body={crk:+.1}dB 0.8-2.5k={cpct:.1}% 1-3k={s13:.1}% >6k={hi6:.2}%"
        );
    }
}

fn render_clip(fname: &str, genre: &str, style: &str, seed: u64) {
    let page = vau::page_as(genre, style, seed).expect("page_as");
    let song = vau::song("p", &page, vau::shelf).expect("song");
    let start = first_full_bar(&song);
    let mut kits = Vec::new();
    for p in &song.players {
        if let Instrument::Kit(k) = p.instrument {
            kits.push(format!("{}={}", p.name, kit_word(k.sound)));
        }
    }
    let mut clip = render_slice(&song, start, 8);
    let n_frames = clip.len() / 2;
    let fi = ((0.015 * f64::from(RATE_F)) as usize).min(n_frames);
    for i in 0..fi {
        let g = (i as f32) / (fi.max(1) as f32);
        clip[2 * i] *= g;
        clip[2 * i + 1] *= g;
    }
    let fo = ((0.150 * f64::from(RATE_F)) as usize).min(n_frames);
    for i in 0..fo {
        let idx = n_frames - 1 - i;
        let g = (i as f32) / (fo.max(1) as f32);
        clip[2 * idx] *= g;
        clip[2 * idx + 1] *= g;
    }
    let cur_lufs = f64::from(dsp::measure::loudness(&clip, RATE_F));
    let mut gain = 10.0f64.powf((TARGET_LUFS - cur_lufs) / 20.0);
    let pk = f64::from(dsp::measure::true_peak(&clip)).max(1e-9);
    let max_gain = 10.0f64.powf(-1.0 / 20.0) / pk;
    if gain > max_gain {
        gain = max_gain;
    }
    let gf = gain as f32;
    for s in &mut clip {
        *s *= gf;
    }
    let post_lufs = f64::from(dsp::measure::loudness(&clip, RATE_F));
    let post_tp = 20.0 * f64::from(dsp::measure::true_peak(&clip)).max(1e-9).log10();
    synth::play::wav::write(Path::new(fname), &clip).expect("write wav");
    println!(
        "CLIP {fname:28} | {genre}/{style} #{seed} \"{}\" bpm={} start={} | lufs={post_lufs:6.2} tp={post_tp:5.2}dB | {}",
        song.name,
        song.bpm,
        start,
        kits.join(" ")
    );
}

fn main() {
    let b = bands();
    check_style("trap", "ukdrill", &b);
    check_style("trap", "pluggnb", &b);
    check_style("witch house", "static", &b);
    render_clip("vd4_ukdrill_93040.wav", "trap", "ukdrill", 93040);
    render_clip("vd4_pluggnb_93040.wav", "trap", "pluggnb", 93040);
    render_clip("vd4_static_93040.wav", "witch house", "static", 93040);
}
