//! Scratch: hand drums for the listener. The same two bars four times by each of seven,
//! alone and equally loud; and the first loud scene of one deep dubstep, without and with
//! each, through that song's own hall and master.
use compose::pattern::form::Placed;
use compose::pattern::score::{Part, Score, Sounding, Strip, Vel, Voiced};
use compose::pattern::{lower::RATE, measure, score::Role, time::Q};
use compose::vau;
use synth::fx::desk::Track;
use synth::instruments::Model;
use synth::instruments::node::{ModelKit, Piece};

/// Two bars: t tone, s slap, m mute, p tap; one hand's stroke at a time.
const LINE: &str = "---t--t-p-pt--s---pt-s-p-pt--t-s";
/// Which of its own strokes each of the four is, by its place.
const ALL: [(Model, [u8; 4]); 7] = [
    (Model::Conga, [0, 1, 2, 4]),
    (Model::Bongo, [0, 1, 2, 4]),
    (Model::Repinique, [0, 1, 0, 1]),
    (Model::Kendang, [3, 1, 0, 2]),
    (Model::Tabla, [0, 4, 6, 7]),
    (Model::Guiro, [0, 0, 1, 1]),
    (Model::Palmas, [0, 0, 1, 1]),
];

fn hand((model, is): (Model, [u8; 4]), from: i64, bars: i64, level: f32) -> Part {
    let mut notes = Vec::new();
    for lap in 0..bars / 2 {
        for (k, c) in LINE.chars().enumerate() {
            let (word, vel) = match c {
                't' => (0, 0.8),
                's' => (1, 0.9),
                'm' => (2, 0.6),
                'p' => (3, 0.4),
                _ => continue,
            };
            notes.push(Placed {
                at: Q::sixteenths(16 * (from + 2 * lap) + k as i64),
                len: Q::sixteenths(1),
                v: Sounding {
                    hit: Piece {
                        piece: is[word],
                        tune: 0.0,
                    },
                    vel: Vel::new(vel).unwrap(),
                    glide: None,
                },
            });
        }
    }
    let mut track = Track::PLAIN;
    (track.level, track.pan, track.room) = (level, 0.3, Some(-10.0));
    Part::Voiced {
        voice: Box::new(Voiced {
            recipe: ModelKit::new(model),
            notes,
            pitch: None,
        }),
        out: Strip::plain(track),
    }
}
fn write(name: &str, audio: &[f32]) {
    let mut f = synth::play::wav::Writer::create_new(std::path::Path::new(name)).unwrap();
    f.push(audio).and_then(|()| f.finish()).unwrap();
}
fn main() {
    let page = vau::styled("dubstep", "deep", 93_040).unwrap().page;
    let song = vau::song("page", &page, vau::shelf).unwrap();
    let full = vau::play::score(&song).unwrap().0;
    let (rate, bpm) = (RATE as f32, full.chart.bpm.get());
    let hard = full
        .chart
        .sections
        .iter()
        .find(|s| s.role == Role::Hard)
        .unwrap();
    let (a, b) = (
        hard.span.from().to_f64().round() as i64,
        hard.span.to().to_f64().round() as i64,
    );
    let b = b.min(a + 16);
    let part = |score: &Score, a: i64, b: i64| {
        let at = |bar: i64| measure::frame(bar as f64, bpm, rate);
        let mut out = measure::first(score, at(b)).unwrap();
        out.split_off(2 * at(a))
    };
    let from = (a - 4).max(0);
    let loud = |x: &[f32]| dsp::measure::loudness(x, rate);
    let bare = part(&full, from, b);
    let there = loud(&part(&full, a, b));
    println!("PAGE bpm {bpm} bars {from}..{b}, loud from {a}, {there:.1} LUFS");
    write("song-without.wav", &bare);
    for (k, m) in ALL.into_iter().enumerate() {
        let kit = ModelKit::new(m.0);
        let n = k + 1;
        // Alone, in the song's hall; and how loud that is at a level of 0.
        let mut alone = Score::new(full.chart.clone());
        alone.push("hand", hand(m, a, 8, 0.0)).unwrap();
        let mut x = part(&alone, a, a + 8);
        let is = loud(&x);
        let peak = x.iter().fold(0.0f32, |p, v| p.max(v.abs()));
        let gain = 10f32.powf((-23.0 - is) / 20.0);
        x.iter_mut().for_each(|v| *v *= gain);
        write(&format!("alone-{n}.wav"), &x);
        // In the song: ten under it, as it is measured alone.
        let level = there - 10.0 - is;
        let mut with = full.clone();
        with.push("hand", hand(m, a, b - a, level)).unwrap();
        write(&format!("song-{n}.wav"), &part(&with, from, b));
        println!(
            "HAND {n} {:?} pieces {:?} words {:?} alone at 0 {is:.1} LUFS, peak {peak:.2} (then {:.2}), level in the song {level:.1}",
            m.0,
            kit.pieces(),
            m.1.map(|i| kit.pieces()[usize::from(i)]),
            peak * gain
        );
    }
}
