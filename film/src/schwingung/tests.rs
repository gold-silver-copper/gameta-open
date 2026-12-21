use super::*;
use synth::play::Render;

/// Each scene's length in the film (bars of 2 s), from movies/schwingung.film.
const BARS: [u32; 12] = [8, 10, 8, 12, 10, 10, 10, 10, 10, 10, 12, 14];

fn set(scene: usize) -> String {
    format!("schwing.{}", crate::sets::schwing::NAMES.get(scene).copied().unwrap_or("titel"))
}

/// Every voice is finite, and its phase moves between 10 ms steps by what
/// its frequency says (the integral of a frequency between the two ends'),
/// never jumping: through the scene and the cross-fade after it.
#[test]
fn schwingung_voices_are_finite_and_their_phase_never_jumps() {
    let dt = 0.01f32;
    for (scene, bars) in BARS.iter().enumerate() {
        let len = *bars as f32 * 2.0;
        let mut before = voices(scene, 0.0, len);
        for step in 1..=((len + 1.0) / dt) as u32 {
            let t = step as f32 * dt;
            let now = voices(scene, t, len);
            for (i, (a, b)) in before.iter().zip(&now).enumerate() {
                for x in [b.freq, b.amp, b.phase, b.param] {
                    assert!(x.is_finite(), "scene {scene} voice {i} at {t}: {b:?}");
                }
                assert!((0.0..=1.0).contains(&b.amp), "scene {scene} voice {i} at {t}: amp {}", b.amp);
                let moved = b.phase - a.phase;
                let slack = 1e-3 + 4.0 * f32::EPSILON * b.phase.abs();
                let (lo, hi) = (a.freq.min(b.freq) * dt - slack, a.freq.max(b.freq) * dt + slack);
                assert!(moved >= lo && moved <= hi, "scene {scene} voice {i} at {t}: phase moved {moved}, freq {} to {}", a.freq, b.freq);
            }
            before = now;
        }
    }
}

/// The first 4 s of every scene, as the score plays it alone: sound,
/// finite and within full scale.
#[test]
fn schwingung_every_scene_sounds_within_full_scale() {
    for (scene, bars) in BARS.iter().enumerate() {
        let mut score = synth::score::Score::new(120.0, &[(*bars, set(scene))]);
        let mut out = vec![0.0f32; 2 * 4 * synth::play::SR as usize];
        score.render(&mut out);
        assert!(out.iter().all(|x| x.is_finite() && x.abs() <= 1.0), "scene {scene}: a sample past full scale");
        let rms = (out.iter().map(|x| x * x).sum::<f32>() / out.len() as f32).sqrt();
        assert!(rms > 0.005, "scene {scene}: silent (rms {rms})");
    }
}

/// The atom's photons are hydrogen's lines: f ∝ 1/n₁² − 1/n₂², so the
/// Balmer lines stand as 5/36 : 3/16 : 21/100 : 8/36.
#[test]
fn schwingung_the_atom_sings_hydrogen() {
    let level = |code: f32| (code / 100.0).floor() as i32;
    let mut balmer = Vec::new();
    for b in 0..12 {
        let [state, jump, ..] = voices(10, b as f32 * 2.0 + 1.0, 24.0);
        let (n1, n2) = (level(state.param), level(jump.param));
        assert!(n1 != n2 && (1..=6).contains(&n1) && (1..=6).contains(&n2), "bar {b}: {n1} to {n2}");
        let rungs = (1.0 / (n1 * n1) as f32 - 1.0 / (n2 * n2) as f32).abs();
        let k = jump.freq / rungs;
        assert!((k / RYDBERG as f32 - 1.0).abs() < 1e-4, "bar {b}: {n1} to {n2} sounds {} Hz", jump.freq);
        if n1.min(n2) == 2 {
            balmer.push((n1.max(n2), jump.freq));
        }
    }
    let alpha = balmer.iter().find(|l| l.0 == 3).map_or(0.0, |l| l.1);
    for (n, f) in &balmer {
        let want = (0.25 - 1.0 / (n * n) as f32) / (0.25 - 1.0 / 9.0);
        assert!((f / alpha - want).abs() < 1e-4, "Balmer {n}: {f} Hz");
    }
    assert!(balmer.iter().any(|l| l.0 == 6), "the Balmer series reaches n = 6: {balmer:?}");
}

/// Chladni's notes are the plate's modes: f ∝ (n + 2m)².
#[test]
fn schwingung_chladni_plays_the_plates_modes() {
    for b in 0..12 {
        let [v, ..] = voices(3, b as f32 * 2.0 + 1.0, 24.0);
        let (n, m) = CHLADNI.get(v.param as usize).copied().unwrap_or((0, 0));
        let want = CHLADNI_BASE as f32 * ((n + 2 * m) as f32).powi(2) / 25.0;
        assert!((v.freq / want - 1.0).abs() < 1e-5, "bar {b}: mode {n},{m} at {} Hz", v.freq);
    }
}

/// Writes the whole score to ~/.cache/gameta/film/schwingung/score.wav,
/// to listen to (not a check).
#[test]
#[ignore]
fn schwingung_score_to_wav() {
    let shots: Vec<(u32, String)> = BARS.iter().enumerate().map(|(i, b)| (*b, set(i))).collect();
    let mut score = synth::score::Score::new(120.0, &shots);
    let seconds = BARS.iter().sum::<u32>() as usize * 2 + 2;
    let mut out = vec![0.0f32; 2 * seconds * synth::play::SR as usize];
    score.render(&mut out);
    let dir = std::path::PathBuf::from(std::env::var("HOME").unwrap_or_default()).join(".cache/gameta/film/schwingung");
    std::fs::create_dir_all(&dir).ok();
    synth::play::wav::write(&dir.join("score.wav"), &out).ok();
}
