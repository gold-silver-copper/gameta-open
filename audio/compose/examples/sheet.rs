//! Scratch: hand drums for the listener. The same two bars four times by each of five,
//! alone and equally loud; and one deep dubstep whole, without and with each in its loud
//! scenes, through that song's own hall and master.
use compose::pattern::form::Placed;
use compose::pattern::score::{Part, Score, Sounding, Strip, Vel, Voice, Voiced};
use compose::pattern::{lower::RATE, measure, score::Role, time::Q};
use compose::vau;
use synth::fx::desk::Track;
use synth::instruments::node::{Machine, ModelKit, Word};

/// Two bars: t tone, s slap, m mute, p tap; one hand's stroke at a time.
const LINE: &str = "---t--t-p-pt--s---pt-s-p-pt--t-s";
/// Which of its own strokes each of the four is.
const ALL: [(&str, [&str; 4]); 5] = [
    ("struck darbuka", ["doum", "tek", "ka", "ka"]),
    ("tapan", ["boom", "switch", "switch", "switch"]),
    ("surdo", ["open", "open", "muted", "muted"]),
    ("bodhran", ["bom", "rim", "tap", "tap"]),
    ("bongo", ["open", "slap", "muted", "tip"]),
];

fn line<H>(
    words: [&str; 4],
    scenes: &[(i64, i64)],
    hit: impl Fn(&str) -> H,
) -> Vec<Placed<Sounding<H>>> {
    let mut notes = Vec::new();
    for from in scenes.iter().flat_map(|(a, b)| (*a..b - 1).step_by(2)) {
        for (k, c) in LINE.chars().enumerate() {
            let (word, vel) = match c {
                't' => (0, 0.8),
                's' => (1, 0.9),
                'm' => (2, 0.6),
                'p' => (3, 0.4),
                _ => continue,
            };
            notes.push(Placed {
                at: Q::sixteenths(16 * from + k as i64),
                len: Q::sixteenths(1),
                v: Sounding {
                    hit: hit(words[word]),
                    vel: Vel::new(vel).unwrap(),
                    glide: None,
                },
            });
        }
    }
    notes
}
fn hand((name, words): (&str, [&str; 4]), scenes: &[(i64, i64)], level: f32) -> Part {
    let mut track = Track::PLAIN;
    (track.level, track.pan, track.room) = (level, 0.3, Some(-10.0));
    let voice: Box<dyn Voice> = if name == "bodhran" {
        // (It has no model of its own: a row of the old drum machine.)
        Box::new(Voiced {
            recipe: Machine::named(name).unwrap(),
            notes: line(words, scenes, |w| Word::named(w).unwrap()),
            pitch: None,
        })
    } else {
        let kit = ModelKit::named(name).unwrap();
        Box::new(Voiced {
            recipe: kit,
            notes: line(words, scenes, |w| kit.piece(w).unwrap()),
            pitch: None,
        })
    };
    Part::Voiced {
        voice,
        out: Strip::plain(track),
    }
}
fn write(name: &str, audio: &[f32]) {
    let mut f = synth::play::wav::Writer::create_new(std::path::Path::new(name)).unwrap();
    f.push(audio).and_then(|()| f.finish()).unwrap();
}
/// How far under the master's ceiling a drum is measured (dB).
const UNDER: f32 = -14.0;
fn main() {
    let page = vau::styled("dubstep", "deep", 93_040).unwrap().page;
    let song = vau::song("page", &page, vau::shelf).unwrap();
    let full = vau::play::score(&song).unwrap().0;
    let (rate, bpm) = (RATE as f32, full.chart.bpm.get());
    let bar = |x: Q| x.to_f64().round() as i64;
    let hard: Vec<(i64, i64)> = (full.chart.sections.iter())
        .filter(|s| s.role == Role::Hard)
        .map(|s| (bar(s.span.from()), bar(s.span.to())))
        .collect();
    let loud = |x: &[f32]| dsp::measure::loudness(x, rate);
    let at = |bar: i64| 2 * measure::frame(bar as f64, bpm, rate);
    let bare = measure::render(&full, 3.0).unwrap();
    let there = loud(&bare[at(hard[0].0)..at(hard[0].1)]);
    println!("PAGE bpm {bpm} loud scenes {hard:?}, the first {there:.1} LUFS");
    write("song-without.wav", &bare);
    let mut alone = vec![];
    for (k, m) in ALL.into_iter().enumerate() {
        let n = k + 1;
        let mut by_itself = Score::new(full.chart.clone());
        by_itself.push("hand", hand(m, &[(0, 8)], UNDER)).unwrap();
        let x = measure::first(&by_itself, at(8) / 2 + RATE as usize).unwrap();
        let is = loud(&x[..at(8)]);
        let peak = x.iter().fold(0.0f32, |p, v| p.max(v.abs()));
        let level = UNDER + there - 10.0 - is;
        let mut with = full.clone();
        with.push("hand", hand(m, &hard, level)).unwrap();
        write(
            &format!("song-{n}.wav"),
            &measure::render(&with, 3.0).unwrap(),
        );
        println!(
            "HAND {n} {} at {UNDER} {is:.1} LUFS, peak {peak:.2}, level in the song {level:.1}",
            m.0
        );
        alone.push((n, is, peak, x));
    }
    // All as loud as each other, and as loud as the most pointed of them can be.
    let to = (alone.iter())
        .map(|(_, is, peak, _)| is + 20.0 * (0.85 / peak).log10())
        .fold(-18.0f32, f32::min);
    println!("ALONE at {to:.1} LUFS");
    for (n, is, _, mut x) in alone {
        x.iter_mut()
            .for_each(|v| *v *= 10f32.powf((to - is) / 20.0));
        write(&format!("alone-{n}.wav"), &x);
    }
}
