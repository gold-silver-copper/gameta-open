//! Bench only (never merged): songs with a violin in them, she alone and the rest.
use compose::{pattern::measure, vau};
fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    std::thread::scope(|s| for n in &args[1..] { let tag = args[0].clone(); s.spawn(move || {
        let n: u64 = n.parse().unwrap();
        let text = vau::page_as("breakcore", "gaze", n).unwrap_or_else(|e| panic!("{e}"));
        println!("PAGE {n} {}", text.lines().filter(|l| l.contains("violin")).collect::<Vec<_>>().join(" / ").chars().take(700).collect::<String>());
        let (score, _) = vau::score("song", &text, vau::shelf).unwrap();
        let parts: Vec<&str> = score.parts().iter().map(|p| p.0).collect();
        let who = Some("lead".to_owned()).filter(|_| text.contains("sound-of-lead (violin"));
        println!("PARTS {n} {parts:?} violin {who:?}");
        let full = measure::render(&score, 2.0).unwrap();
        let write = |w: &str, x: &[f32]| synth::play::wav::write(std::path::Path::new(&format!("{tag}-{n}{w}.wav")), x).unwrap();
        write("", &full);
        if let Some(who) = who { let rest = measure::render(&score.silenced(&who).unwrap(), 2.0).unwrap(); write("-own", &full.iter().zip(&rest).map(|(a, b)| a - b).collect::<Vec<_>>()); }
    }); });
}
