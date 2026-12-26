//! Measure bar 1 of every machine-kick drop in dubstep: level (LUFS, RMS),
//! true peak, crest factor, and first-beat (first 100 ms) peak/RMS, plus
//! whole-song LUFS.

use compose::pattern::lower::RATE;
use compose::pattern::measure::render;
use compose::pattern::score::Role;
use compose::vau;

const RATE_F: f32 = RATE as f32;

fn amp_db(x: f64) -> f64 {
    20.0 * x.max(1e-10).log10()
}

fn rms_peak_crest(stereo: &[f32]) -> (f64, f64, f64) {
    let mut sum2 = 0.0f64;
    let mut pk = 0.0f64;
    for &x in stereo {
        let xf = f64::from(x);
        sum2 += xf * xf;
        pk = pk.max(xf.abs());
    }
    let rms = (sum2 / stereo.len().max(1) as f64).sqrt();
    (amp_db(rms), amp_db(pk), amp_db(pk) - amp_db(rms))
}

fn main() {
    let songs: &[(&str, u64)] = &[
        ("brostep", 93043),
        ("brostep", 93060),
        ("deep", 93040),
        ("deep", 93053),
        ("riddim", 93043),
        ("riddim", 93060),
        ("tearout", 93060),
        ("tearout", 93074),
        ("colorbass", 93060),
        ("colorbass", 93067),
    ];

    println!(
        "style\tseed\tbar\tbpm\twLUFS\tb1_LUFS\tb1_RMS\tb1_dBTP\tb1_crest\tbeat1_RMS\tbeat1_pk"
    );
    for &(style, seed) in songs {
        let page = vau::page_as("dubstep", style, seed).expect("page");
        let song = vau::song("dub", &page, vau::shelf).expect("song");
        let (sc, _) = vau::play::score(&song).expect("score");
        let audio = render(&sc, 0.0).expect("render");
        let bpm = f64::from(sc.chart.bpm.get());
        let bar_frames = ((240.0 / bpm) * f64::from(RATE_F)).round() as usize;
        let beat1_frames = ((0.100) * f64::from(RATE_F)).round() as usize;
        let w_lufs = f64::from(dsp::measure::loudness(&audio, RATE_F));

        for sec in &sc.chart.sections {
            if sec.role != Role::Hard {
                continue;
            }
            let bar = sec.span.from().to_f64();
            let f0 = ((bar * 240.0 / bpm) * f64::from(RATE_F)).round() as usize;
            let f1 = (f0 + bar_frames).min(audio.len() / 2);
            if f1 <= f0 {
                continue;
            }
            let b1 = &audio[2 * f0..2 * f1];
            let b1_lufs = f64::from(dsp::measure::loudness(b1, RATE_F));
            let b1_tp = amp_db(f64::from(dsp::measure::true_peak(b1)));
            let (b1_rms, _, b1_cr) = rms_peak_crest(b1);

            let fa = (f0 + beat1_frames).min(audio.len() / 2);
            let beat1 = &audio[2 * f0..2 * fa];
            let (bt_rms, bt_pk, _) = rms_peak_crest(beat1);

            println!(
                "{style}\t{seed}\t{bar:.0}\t{bpm:.0}\t{w_lufs:.2}\t{b1_lufs:.2}\t{b1_rms:.2}\t{b1_tp:.2}\t{b1_cr:.2}\t{bt_rms:.2}\t{bt_pk:.2}"
            );
        }
    }
}
