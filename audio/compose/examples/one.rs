//! Scratch: metre, bars and scenes of some mashcores.
use compose::vau::{self, music::What};
fn main() {
    for n in 58_000..58_020u64 {
        let p = vau::styled("breakcore", "mashcore", n).unwrap();
        let s = vau::song("page", &p.page, vau::shelf).unwrap();
        let at: Vec<String> = s.music.events.iter().filter_map(|e| match &e.what { What::Section { role, .. } => Some(format!("{role}@{:.2}", e.at.to_f64())), _ => None }).take(7).collect();
        println!("METRE {n} {} {}", s.meter.to_f64(), at.join(" "));
    }
}
