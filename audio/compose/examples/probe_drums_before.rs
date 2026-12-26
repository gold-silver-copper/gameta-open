//! Equal-loudness BEFORE clips for `kit` and `tight-kit` on SHA A (`0416ee25`),
//! matching the exact Vau phrase of `probe_drums.rs` for Step 7 A/B listening.

use compose::pattern::lower::{RATE, lower};
use compose::pattern::measure::frame;
use compose::vau;
use std::fs::File;
use std::io::Write;
use synth::mixer::{Config, Host, Render};
use synth::song::{EngineFrame, Song};

const RATE_F: f32 = RATE as f32;
const BLOCK_FRAMES: usize = 256;

fn render_song(song: &Song, frames: usize) -> Vec<f32> {
    let mut r = Render::new(
        song.clone(),
        Config {
            rate: RATE,
            block: BLOCK_FRAMES as u32,
            channels: 2,
            host: Host::Offline,
            ..Config::default()
        },
    )
    .expect("render");
    let mut out = Vec::with_capacity(frames * 2);
    let mut block = vec![0.0f32; BLOCK_FRAMES * 2];
    let mut done = 0usize;
    while done < frames {
        let n = BLOCK_FRAMES.min(frames - done);
        r.render(EngineFrame(done as i64), &mut block[..n * 2]);
        out.extend_from_slice(&block[..n * 2]);
        done += n;
    }
    out
}

fn write_wav_equal_lufs(path: &str, stereo: &[f32], target_lufs: f64) -> (f64, f64) {
    let raw_lufs = f64::from(dsp::measure::loudness(stereo, RATE_F));
    let raw_pk = f64::from(dsp::measure::true_peak(stereo)).max(1e-9);
    let g = 10.0f64
        .powf((target_lufs - raw_lufs) / 20.0)
        .min(10.0f64.powf(-1.0 / 20.0) / raw_pk) as f32;
    let scaled: Vec<f32> = stereo.iter().map(|&x| (x * g).clamp(-1.0, 1.0)).collect();
    let out_lufs = f64::from(dsp::measure::loudness(&scaled, RATE_F));
    let mut f = File::create(path).expect("wav");
    let n = scaled.len() as u32;
    let bytes = n * 2;
    f.write_all(b"RIFF").unwrap();
    f.write_all(&(36 + bytes).to_le_bytes()).unwrap();
    f.write_all(b"WAVEfmt ").unwrap();
    f.write_all(&16u32.to_le_bytes()).unwrap();
    f.write_all(&1u16.to_le_bytes()).unwrap();
    f.write_all(&2u16.to_le_bytes()).unwrap();
    f.write_all(&RATE.to_le_bytes()).unwrap();
    f.write_all(&(RATE * 4).to_le_bytes()).unwrap();
    f.write_all(&4u16.to_le_bytes()).unwrap();
    f.write_all(&16u16.to_le_bytes()).unwrap();
    f.write_all(b"data").unwrap();
    f.write_all(&bytes.to_le_bytes()).unwrap();
    for &x in &scaled {
        let s = (x * 32767.0).round() as i16;
        f.write_all(&s.to_le_bytes()).unwrap();
    }
    (raw_lufs, out_lufs)
}

fn render_vau_kit(name: &str, wav_name: &str) {
    let src = format!(
        r#"(phrase p1 (grid
  (kick  "X-----x---X-----")
  (snare "----X-------X---")
  (ghost "--x---x---x---x-")
  (hats  "x-x-x-x-x-x-o-x-")
  (crash "X---------------")))
(phrase p2 (grid
  (kick  "X---X-----X-X---")
  (snare "----X-------X---")
  (ride  "x-x-x-x-x-x-x-x-")
  (tom1  "----------X-----")
  (tom2  "------------X---")
  (tom3  "--------------X-")
  (china "--------X-------")))
(song probe (bpm 118) (key d minor) (seed 7)
  (players (drums {name} (level 0)))
  (section 4 full (drums (loop p1)))
  (section 4 full (drums (loop p2))))"#
    );
    let parsed = vau::song("probe", &src, vau::shelf).expect("vau song");
    let (score, _) = vau::play::score(&parsed).expect("score");
    let song = lower(&score).expect("lower");
    let frames = (frame(score.chart.end.to_f64(), score.chart.bpm.get(), RATE_F) + RATE as usize)
        .min(RATE as usize * 20);
    let late = song.latency() as usize;
    let all = render_song(&song, frames + late);
    let audio = all.get(late * 2..).unwrap_or(&[]).to_vec();
    let (raw, out) = write_wav_equal_lufs(wav_name, &audio, -18.0);
    println!("BEFORE CLIP {name}: raw_LUFS={raw:.2} out_LUFS={out:.2} wav={wav_name}");
}

fn main() {
    render_vau_kit("kit", "before_kit.wav");
    render_vau_kit("tight-kit", "before_tight_kit.wav");
}
