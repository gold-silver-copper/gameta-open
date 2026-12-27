//! Bench only (never merged): by the bridge and over the board, as the law hears them.
use dsp::{Bowing, stroke_knobs::KNOBS};
use std::sync::atomic::Ordering::SeqCst;
use synth::instruments::node::cello::{self, Drawn, PRESETS};
use synth::song::{Beat, Note, SongBuilder, SongFrame, Tempo, TempoMap};

fn hear(preset: synth::instruments::node::CelloPreset, hit: Drawn) -> Vec<f32> {
    let held = Tempo::hold(120_000).unwrap();
    let map = TempoMap::anchored(48_000, (Beat::ZERO, SongFrame(0)), &[(Beat::ZERO, held)]).unwrap();
    let mut s = SongBuilder::new(map);
    let n = s.add(synth::instruments::node::Cello::new(preset));
    s.output(n, 0, 0);
    s.output(n, 1, 1);
    s.note(n, Note::new(Beat::ZERO, Beat::ratio(2, 1).unwrap(), hit.vibrato(0.0)).velocity(0.7));
    let song = s.build().unwrap();
    synth::mixer::render(&song, 48_000, 2).unwrap().chunks(2).map(|c| c[0]).collect()
}

/// How bright (the law's measure), how loud (dB), how far off pitch it seems.
fn of(preset: synth::instruments::node::CelloPreset, bowing: Bowing) -> (f32, f32) {
    let pitch = preset.size.midi(1) + 5.0;
    let mut v: Vec<(f32, f32)> = [-2.0f32, -1.0, 0.0, 1.0, 2.0, 4.0, 5.0]
        .iter()
        .map(|up| {
            let x = hear(preset, Drawn::at(pitch + up).bowing(bowing));
            let y = &x[19_200..45_600];
            let p = dsp::measure::band_power(y, 48_000.0, 4_096, 1_024, &[(5.0 * dsp::hz(pitch), 12_000.0), (20.0, 12_000.0)]);
            let loud = 10.0 * (y.iter().map(|v| v * v).sum::<f32>() / y.len() as f32 + 1e-12).log10();
            ((p[0] / p[1]).sqrt(), loud)
        })
        .collect();
    let loud = v.iter().map(|x| x.1).sum::<f32>() / 7.0;
    v.sort_by(|a, b| a.0.total_cmp(&b.0));
    (v[3].0, loud)
}

fn main() {
    let set = |k: usize, v: f32| KNOBS[k].store(v.to_bits(), SeqCst);
    let show = |what: String, bowing: Bowing| {
        let row: Vec<String> = std::thread::scope(|s| {
            let all: Vec<_> = PRESETS.iter().map(|p| s.spawn(move || of(*p, bowing))).collect();
            all.into_iter().map(|h| { let (b, l) = h.join().unwrap(); format!("{b:.3}@{l:.0}") }).collect()
        });
        println!("GLASS {what}: {}", row.join(" "));
    };
    let _ = cello::VIOLIN;
    show("long".into(), Bowing::Long);
    for place in [1.35f32, 1.7] {
        for weight in [0.6f32, 0.9] {
            for flat in [0.6f32, 1.0, 1.6, 2.4] {
                (set(3, place), set(4, weight), set(5, flat));
                show(format!("tasto {place} {weight} flat {flat}"), Bowing::Tasto);
            }
        }
    }
    for place in [0.35f32, 0.5] {
        for weight in [0.25f32, 0.5, 0.8, 1.2] {
            for flat in [0.2f32, 0.5, 1.0] {
                (set(0, place), set(1, weight), set(2, flat));
                show(format!("ponticello {place} {weight} flat {flat}"), Bowing::Ponticello);
            }
        }
    }
}
