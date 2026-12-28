//! Bench only (never merged): a tune against its band, scene by scene: as the rules are, with a
//! far tune no softer for being far, and with half of what a cool scene takes off it given back.
use compose::{pattern::{lower::RATE, measure}, vau};
use vau::music::What;
const TUNE: &[&str] = &["lead", "upper", "second", "horn", "singer", "soprano"];
#[allow(dead_code)]
/// The player `who` of a page is `with` from here on.
fn seated(page: &str, who: &str, with: &str) -> String {
    let players = page.find("(players").expect("players");
    let at = players + page[players..].find(&format!("({who} ")).expect("their seat") + who.len() + 2;
    let end = if page[at..].starts_with('(') { let mut d = 0; at + page[at..].char_indices().find(|(_, c)| { d += i32::from(*c == '(') - i32::from(*c == ')'); d == 0 }).unwrap().0 + 1 } else { at + page[at..].find([' ', ')', '\n']).unwrap() };
    format!("{}{with}{}", &page[..at], &page[end..])
}
fn main() {
    let page = |g: &str, n| vau::page(g, n).unwrap();
    let songs: [(&str, String, Vec<&str>); 2] = [
        ("witch-34", page("witch house", 34), vec![]),
        ("war-36", page("breakcore", 36), vec![]),
    ];
    for (name, page, more) in songs {
        let song = match vau::song("page", &page, vau::shelf) { Ok(s) => s, Err(e) => { println!("NOT {name}: {e}"); continue } };
        let tune = |p: Option<&str>| p.is_some_and(|p| TUNE.contains(&p) || more.contains(&p));
        let heats: Vec<(f64, f64, f64)> = song.music.events.iter().filter_map(|e| match &e.what { What::Section { heat, .. } => Some((e.at.to_f64(), e.at.to_f64() + e.len.to_f64(), f64::from(*heat))), _ => None }).collect();
        let top = heats.iter().map(|h| h.2).fold(0.0, f64::max);
        for p in &song.players {
            let of: Vec<_> = song.music.events.iter().filter(|e| e.part.as_deref() == Some(&*p.name)).filter_map(|e| match &e.what { What::Note { air, .. } => Some(air.room > 6.0), _ => None }).collect();
            println!("SEAT {name} {} {} | {} notes, {} far | {}", p.name, if tune(Some(&p.name)) { "TUNE" } else { "band" }, of.len(), of.iter().filter(|f| **f).count(), format!("{:?}", p.instrument).chars().take(90).collect::<String>());
        }
        let way = |k: usize| { let mut s = song.clone(); for e in &mut s.music.events {
            if !tune(e.part.as_deref()) { continue }
            let at = e.at.to_f64();
            let heat = heats.iter().rev().find(|h| h.0 <= at && at < h.1).map_or(top, |h| h.2);
            if let What::Note { vel, air, .. } = &mut e.what {
                let mut by = 1.0f64;
                if k >= 1 && air.room > 6.0 { by *= 10f64.powf(4.0 / 20.0); }
                if k >= 2 { by *= ((0.62 + 0.42 * top) / (0.62 + 0.42 * heat)).sqrt(); }
                *vel = (f64::from(*vel) * by).min(1.0) as f32;
            }
        } s };
        let _ = &more;
        let k = usize::from(std::env::args().nth(1).as_deref() == Some("new"));
        {
            let score = vau::play::score(&way(k)).unwrap_or_else(|e| panic!("{name}: {}", e.0)).0;
            let x = measure::render(&score, 5.0).unwrap_or_else(|e| panic!("{name}: {}", e.0));
            println!("PAIR {name} {k} {:.1} LUFS", dsp::measure::loudness(&x, RATE as f32));
            { for c in &score.chart.sections { let bpm = score.chart.bpm.get(); println!("AT {name} {} {:.0} to {:.0} s heat {:.2}", c.name, c.span.from().to_f64() * 240.0 / bpm, c.span.to().to_f64() * 240.0 / bpm, c.energy); } }
            synth::play::wav::write(std::path::Path::new(&format!("{name}-{k}.wav")), &x).unwrap();
        }
    }
}
