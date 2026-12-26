//! Whole-song drum+bass mix probe (40-100 Hz mud, 2-4 kHz small-speaker click)
//! and equal-loudness before/after groove + song renderer for `feral/sound`.

use compose::pattern::lower::RATE;
use compose::pattern::measure::render;
use compose::vau;
use dsp::Part as _;
use std::fs::File;
use std::io::Write;

const RATE_F: f32 = RATE as f32;

fn mono(stereo: &[f32]) -> Vec<f32> {
    stereo.chunks_exact(2).map(|c| 0.5 * (c[0] + c[1])).collect()
}

fn amp_db(x: f64) -> f64 {
    20.0 * x.max(1e-10).log10()
}

struct BandProfile {
    lt60: f64,
    b60_120: f64,
    b120_400: f64,
    b400_2k: f64,
    b2k_6k: f64,
    gt6k: f64,
    b40_100: f64,
    b50_90: f64,
    b2k_4k: f64,
    cent: f64,
    crest_40_100: f64,
    crest_2k_4k: f64,
}

fn band_profile(m: &[f32]) -> BandProfile {
    let n = 8192usize;
    let hop = 4096usize;
    let bin_hz = f64::from(RATE_F) / n as f64;
    let mut b = [0.0f64; 6];
    let (mut b40_100, mut b50_90, mut b2k_4k, mut tot, mut mf, mut ms) =
        (0.0, 0.0, 0.0, 0.0, 0.0, 0.0);
    let src = if m.len() < n {
        let mut p = vec![0.0f32; n];
        p[..m.len()].copy_from_slice(m);
        p
    } else {
        m.to_vec()
    };
    dsp::measure::spectra(&src, n, hop, |bins| {
        for (k, &p) in bins.iter().enumerate().skip(1) {
            let hz = k as f64 * bin_hz;
            let pf = f64::from(p);
            tot += pf;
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
            b[idx] += pf;
            if (40.0..100.0).contains(&hz) {
                b40_100 += pf;
            }
            if (50.0..90.0).contains(&hz) {
                b50_90 += pf;
            }
            if (2000.0..4000.0).contains(&hz) {
                b2k_4k += pf;
            }
            let mag = pf.sqrt();
            mf += hz * mag;
            ms += mag;
        }
    });
    let pct = |v: f64| 100.0 * v / tot.max(1e-20);

    // Measure crest factor inside 40-100 Hz (mud indicator: lower crest = smeared sub)
    // and inside 2-4 kHz (small-speaker click punch: higher crest = crisp transients)
    let band_crest = |lo: f32, hi: f32| -> f64 {
        let mut hp = dsp::Biquad::highpass(RATE_F, lo, 0.707);
        let mut lp = dsp::Biquad::lowpass(RATE_F, hi, 0.707);
        let (mut sum2, mut pk) = (0.0f64, 0.0f64);
        for &x in m {
            let y = f64::from(lp.run(hp.run(x)));
            sum2 += y * y;
            pk = pk.max(y.abs());
        }
        let rms = (sum2 / m.len().max(1) as f64).sqrt();
        amp_db(pk) - amp_db(rms)
    };

    BandProfile {
        lt60: pct(b[0]),
        b60_120: pct(b[1]),
        b120_400: pct(b[2]),
        b400_2k: pct(b[3]),
        b2k_6k: pct(b[4]),
        gt6k: pct(b[5]),
        b40_100: pct(b40_100),
        b50_90: pct(b50_90),
        b2k_4k: pct(b2k_4k),
        cent: mf / ms.max(1e-20),
        crest_40_100: band_crest(40.0, 100.0),
        crest_2k_4k: band_crest(2000.0, 4000.0),
    }
}

fn write_wav_lufs(path: &str, stereo: &[f32], target_lufs: f64) -> (f64, f64) {
    let raw_lufs = f64::from(dsp::measure::loudness(stereo, RATE_F));
    let mut gain = if raw_lufs.is_finite() && raw_lufs > -60.0 {
        10f64.powf((target_lufs - raw_lufs) / 20.0) as f32
    } else {
        1.0
    };
    let pk = stereo.iter().map(|x| x.abs()).fold(0.0f32, f32::max);
    if pk * gain > 0.891 {
        gain = 0.891 / pk.max(1e-6);
    }
    let scaled: Vec<f32> = stereo.iter().map(|&x| (x * gain).clamp(-1.0, 1.0)).collect();
    let out_lufs = f64::from(dsp::measure::loudness(&scaled, RATE_F));
    let mut f = File::create(path).expect("create wav");
    let data_bytes = (scaled.len() * 2) as u32;
    f.write_all(b"RIFF").unwrap();
    f.write_all(&(36 + data_bytes).to_le_bytes()).unwrap();
    f.write_all(b"WAVEfmt ").unwrap();
    f.write_all(&16u32.to_le_bytes()).unwrap();
    f.write_all(&1u16.to_le_bytes()).unwrap();
    f.write_all(&2u16.to_le_bytes()).unwrap();
    f.write_all(&RATE.to_le_bytes()).unwrap();
    f.write_all(&(RATE * 4).to_le_bytes()).unwrap();
    f.write_all(&4u16.to_le_bytes()).unwrap();
    f.write_all(&16u16.to_le_bytes()).unwrap();
    f.write_all(b"data").unwrap();
    f.write_all(&data_bytes.to_le_bytes()).unwrap();
    for s in scaled {
        let v = (s * 32767.0).round().clamp(-32768.0, 32767.0) as i16;
        f.write_all(&v.to_le_bytes()).unwrap();
    }
    (raw_lufs, out_lufs)
}

fn print_row(tag: &str, stereo: &[f32]) {
    let m = mono(stereo);
    let lufs = f64::from(dsp::measure::loudness(stereo, RATE_F));
    let tp = amp_db(f64::from(dsp::measure::true_peak(stereo)));
    let rms = amp_db(f64::from(dsp::measure::rms(&m)));
    let bp = band_profile(&m);
    println!(
        "{tag:<30} LUFS={lufs:6.2} pk={tp:5.1} cr={:4.1} | <60={:4.1}% 60-120={:4.1}% 120-400={:4.1}% 400-2k={:4.1}% 2-6k={:4.1}% >6k={:4.1}% | 40-100={:4.1}%(cr{:4.1}) 50-90={:4.1}% 2-4k={:4.1}%(cr{:4.1}) cent={:4.0}",
        tp - rms,
        bp.lt60,
        bp.b60_120,
        bp.b120_400,
        bp.b400_2k,
        bp.b2k_6k,
        bp.gt6k,
        bp.b40_100,
        bp.crest_40_100,
        bp.b50_90,
        bp.b2k_4k,
        bp.crest_2k_4k,
        bp.cent
    );
}

fn solo_drums(page: &str) -> Option<Vec<f32>> {
    let mut song = vau::song("page", page, vau::shelf).ok()?;
    let mut any = false;
    for p in &mut song.players {
        if p.sits_at_a_kit() {
            any = true;
        } else {
            p.channel.level = -90.0;
            p.channel.room = None;
            p.channel.echo = None;
        }
    }
    if !any {
        return None;
    }
    let (sc, _) = vau::play::score(&song).ok()?;
    render(&sc, 0.0).ok()
}

fn render_groove(kit_name: &str, wav_path: &str) {
    let src = format!(
        r#"(phrase g1 (grid
  (kick  "X-----x---X---x-")
  (snare "----X-------X---")
  (ghost "--x---x---x---x-")
  (hats  "x-x-x-x-x-x-o-x-")
  (crash "X---------------")))
(phrase g2 (grid
  (kick  "X---X-----X-X---")
  (snare "----X-------X---")
  (ride  "x-x-x-x-x-x-x-x-")
  (tom1  "----------X-----")
  (tom2  "------------X---")
  (tom3  "--------------X-")
  (china "--------X-------")))
(song groove (bpm 116) (key d minor) (seed 7)
  (players (drums {kit_name} (level 0)))
  (section 2 full (drums (loop g1)))
  (section 2 full (drums (loop g2))))"#
    );
    let song = vau::song("groove", &src, vau::shelf).expect("groove song");
    let (sc, _) = vau::play::score(&song).expect("groove score");
    let audio = render(&sc, 0.5).expect("groove render");
    print_row(&format!("GROOVE {kit_name}"), &audio);
    let (raw, out) = write_wav_lufs(wav_path, &audio, -18.0);
    println!("  WAV {wav_path} raw={raw:.2} out={out:.2} LUFS");
}

fn measure_real_song(label: &str, page: &str, wav_path: Option<&str>) {
    let song = vau::song("page", page, vau::shelf).expect("song");
    let kits: Vec<String> = song
        .players
        .iter()
        .filter(|p| p.sits_at_a_kit())
        .map(|p| format!("{}:{:?}", p.name, p.instrument))
        .collect();
    println!("\n=== SONG {label} (bpm={} kits={kits:?}) ===", song.bpm);
    let (sc, _) = vau::play::score(&song).expect("score");
    let audio = render(&sc, 0.0).expect("render");
    print_row(&format!("{label} MIX"), &audio);
    if let Some(drums) = solo_drums(page) {
        print_row(&format!("{label} DRUMS"), &drums);
    }
    if let Some(path) = wav_path {
        let (raw, out) = write_wav_lufs(path, &audio, -14.0);
        println!("  WAV {path} raw={raw:.2} out={out:.2} LUFS");
    }
}

fn main() {
    let is_new = vau::play::instruments().iter().any(|n| n == "metal-kit");
    let tag = if is_new { "after" } else { "before" };
    println!("=== MODE: {tag} (is_new={is_new}) ===");

    // 1. Identical 4-bar groove across kits
    render_groove("kit", &format!("kit_{tag}.wav"));
    render_groove("tight-kit", &format!("tight_kit_{tag}.wav"));
    if is_new {
        render_groove("metal-kit", "metal_kit_new.wav");
        render_groove("garage-kit", "garage_kit_new.wav");
        render_groove("studio-kit", "studio_kit_new.wav");
    }

    // 2. Whole songs with acoustic drums + bass across 4 genres: thall, raw, living, brostep
    let thall_page = vau::page_as("thall", "deathcore", 93046).expect("thall");
    measure_real_song(
        "thall-deathcore-93046",
        &thall_page,
        Some(&format!("song_thall_{tag}.wav")),
    );

    let raw_page = vau::page_as("black metal", "raw", 93042).expect("raw");
    measure_real_song(
        "bm-raw-93042",
        &raw_page,
        Some(&format!("song_raw_{tag}.wav")),
    );

    // Find first living song that hires kit or tight-kit
    for n in 93040..93080u64 {
        if let Ok(p) = vau::piece("living", n)
            && (p.page.contains(" kit") || p.page.contains("tight-kit"))
        {
            measure_real_song(&format!("living-{n}"), &p.page, None);
            break;
        }
    }

    // Find first brostep song that hires kit or tight-kit
    for n in 93040..93080u64 {
        if let Ok(page) = vau::page_as("dubstep", "brostep", n)
            && (page.contains(" kit") || page.contains("tight-kit"))
        {
            measure_real_song(&format!("brostep-{n}"), &page, None);
            break;
        }
    }
}
