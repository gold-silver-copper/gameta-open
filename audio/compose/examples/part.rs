//! Bench only (never merged): where the plain row gets louder than reckoned:
//! the part a page hands a player, dry, beside the finished page.
use compose::vau;
use dsp::cello::{Cellist, player::EXACT};
const RATE: f32 = 88_200.0;

fn heard(word: &str, key: &str, set: &str, extra: &str) -> (f64, f64, String) {
    let text = format!("(song t (bpm 120) (key {key} minor) {extra}(players (v {word}{set})) (section 1 full (v (tune (1 1) (3 1/2) (5 1/2) (8 1) (5 1)))))");
    let (score, _) = vau::score("song", &text, vau::shelf).unwrap_or_else(|e| panic!("{text}: {e:?}"));
    EXACT.with_borrow_mut(Vec::clear);
    let _ = compose::pattern::lower::lower(&score).unwrap();
    let given = EXACT.with_borrow_mut(std::mem::take);
    let (size, seed, asks, turns) = given.into_iter().next().unwrap();
    let out = compose::pattern::measure::render(&score, 0.5).unwrap();
    let song = f64::from(dsp::measure::loudness(&out, compose::pattern::lower::RATE as f32));
    let (mut p, _) = Cellist::rehearsed_turned(&size, RATE, seed, &asks, 0, &turns);
    let mut dry = Vec::new();
    for _ in 0..((p.ends() + 0.5) * f64::from(RATE) / 2.0) as usize { for x in p.run_pair() { dry.extend(x); } }
    let said = format!("seed {seed} turns body {:?} age {:?} place {:?} | {}", turns.body, turns.age, turns.place, asks.iter().map(|a| format!("{:.2}+{:.2}:{:.0} {:.1}dB v{:.2} t{:.2}", a.at, a.len, a.pitch, a.loud, a.vibrato, a.tone)).collect::<Vec<_>>().join(", "));
    (song, f64::from(dsp::measure::loudness(&dry, RATE)), said)
}

fn main() {
    let sets = [("own-again", " (box 0) (box-bright 0)"), ("small-worn", " (box -0.325) (age 0.8) (box-bright -0.15)"), ("small-bright", " (box -0.425) (age -0.05) (box-bright 0.6)"), ("veiled", " (box 0.115) (box-bright -0.85) (box-ring -0.9)"), ("box-only", " (box 0.05)")];
    std::thread::scope(|s| for word in ["cello", "violin", "viola"] { for key in ["d", "g#", "b"] {
        std::thread::Builder::new().stack_size(64 << 20).spawn_scoped(s, move || {
            let plain = heard(word, key, "", "");
            println!("PLAIN {word} {key} song {:.1} dry {:.1} {}", plain.0, plain.1, plain.2);
            for (name, set) in sets {
                let k = heard(word, key, set, "");
                println!("PARTS {word} {key} {name}: song {:+.1} dry {:+.1}", k.0 - plain.0, k.1 - plain.1);
                if name == "small-worn" { println!("GIVEN {word} {key} {name} {}", k.2); }
            }
        }).unwrap();
    } });
}
