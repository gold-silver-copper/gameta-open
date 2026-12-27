//! Scratch renderer for variety/drums blind listening pairs (8 bars, -18.0 LUFS,
//! true peak <= -1.0 dBTP): ukdrill, pluggnb, witch house/static, living/night.

use compose::pattern::lower::RATE;
use compose::pattern::measure::{frame, render};
use compose::pattern::time::Q;
use compose::vau;
use compose::vau::music::What;
use compose::vau::play::{Instrument, score};
use std::path::Path;
use synth::instruments::node::kit::KitSound;

const RATE_F: f32 = RATE as f32;
const TARGET_LUFS: f64 = -18.0;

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

fn first_full_bar(song: &vau::play::Song) -> i64 {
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

fn render_clip(fname: &str, genre: &str, style: &str, seed: u64) {
    let page = if genre == "living" {
        vau::page("living", seed).expect("living page")
    } else {
        vau::page_as(genre, style, seed).expect("page_as")
    };
    let song = vau::song("p", &page, vau::shelf).expect("song");
    let start = first_full_bar(&song);
    let mut kits = Vec::new();
    for p in &song.players {
        if let Instrument::Kit(k) = p.instrument {
            kits.push(format!("{}={}", p.name, kit_word(k.sound)));
        }
    }
    let mut sc = score(&song).expect("score").0;
    sc.chart.end = sc.chart.end.min(Q::bars(start + 8));
    let audio = render(&sc, 0.35).expect("render");
    let total_frames = audio.len() / 2;
    let i0 = frame(start as f64, f64::from(song.bpm), RATE_F).min(total_frames);
    let i1 = frame((start + 8) as f64, f64::from(song.bpm), RATE_F)
        .min(total_frames)
        .max(i0);
    let mut clip = audio[2 * i0..2 * i1].to_vec();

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
    let tag = std::env::args().nth(1).unwrap_or_else(|| "vd".to_string());
    let night_seed = (93040..93300u64)
        .find(|&s| vau::style("living", s).as_deref() == Some("night"))
        .expect("living/night seed");
    render_clip(
        &format!("{tag}_ukdrill_93040.wav"),
        "trap",
        "ukdrill",
        93040,
    );
    render_clip(
        &format!("{tag}_pluggnb_93040.wav"),
        "trap",
        "pluggnb",
        93040,
    );
    render_clip(
        &format!("{tag}_static_93040.wav"),
        "witch house",
        "static",
        93040,
    );
    render_clip(
        &format!("{tag}_night_{night_seed}.wav"),
        "living",
        "night",
        night_seed,
    );
}
