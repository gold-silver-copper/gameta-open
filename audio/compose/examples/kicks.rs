//! Scratch: every bar's kick and snare of the living songs.
use compose::vau::{self, Sound};
use std::collections::BTreeMap;
fn main() {
    for n in 0..100u64 {
        let Ok(p) = vau::living(n) else { println!("KICK {n} refused"); continue };
        let bpm = p.page.split("(bpm ").nth(1).and_then(|t| t.split(')').next()).unwrap_or("?").to_owned();
        let keep: f64 = p.page.split("(meter ").nth(1).and_then(|t| t.split(')').next()).map_or(1.0, |m| match m.split_once('/') { Some((a, b)) => a.parse::<f64>().unwrap() / b.parse::<f64>().unwrap(), None => m.parse().unwrap_or(1.0) });
        let mut bars: BTreeMap<(i64, String), [[char; 16]; 2]> = BTreeMap::new();
        for b in &p.beats {
            let k = match b.what { Sound::Kick => 0, Sound::Snare => 1, _ => continue };
            let at = b.at / keep + 0.012;
            let bar = at.floor();
            let step = (((at - bar) * keep * 16.0) as usize).min(15);
            bars.entry((bar as i64 + 1, b.who.to_string())).or_insert([['-'; 16]; 2])[k][step] = 'x';
        }
        for ((bar, who), [k, s]) in &bars {
            println!("KICK {n} {} {bpm} {keep} {bar} {who} {} {}", vau::style("living", n).unwrap_or_default(), k.iter().collect::<String>(), s.iter().collect::<String>());
        }
    }
}
