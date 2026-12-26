//! How dark: of 40 songs of each style.
use compose::vau::{self, Sound};
use std::collections::BTreeMap;
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let (first, styles) = (a[0].parse::<u64>().unwrap(), &a[1..]);
    for style in styles {
        let (mut b2, mut third, mut songs) = (0, 0, 0);
        let (mut pitch, mut notes, mut bars, mut hats, mut hat_bars) = (0.0, 0usize, 0usize, 0usize, 0usize);
        let (mut both, mut kicks, mut lens) = (0, 0, 0.0);
        let mut modes: BTreeMap<String, usize> = BTreeMap::new();
        let mut tens = Vec::new();
        for n in first..first + 40 {
            let p = match vau::styled("trap", style, n) { Ok(p) => p, Err(e) => { println!("REFUSED {style} {n} {}", e.chars().take(300).collect::<String>()); continue } };
            let s = vau::song("page", &p.page, vau::shelf).unwrap();
            songs += 1;
            let steps = s.mode.steps();
            b2 += usize::from(steps.contains(&1));
            third += usize::from(steps.contains(&4));
            *modes.entry(format!("{:?}", s.mode)).or_default() += 1;
            let mut sung: BTreeMap<i64, Vec<f64>> = BTreeMap::new();
            let mut top: BTreeMap<i64, f64> = BTreeMap::new();
            let mut hatted: BTreeMap<i64, usize> = BTreeMap::new();
            let bar_s = 240.0 / f64::from(s.bpm);
            for b in &p.beats {
                match b.what {
                    Sound::Note(x) if b.who == "lead" => {
                        let t = top.entry((b.at * 96.0).round() as i64).or_insert(0.0);
                        *t = t.max(f64::from(x));
                    }
                    _ if b.who == "hats" => *hatted.entry(b.at.floor() as i64).or_default() += 1,
                    _ => {}
                }
            }
            for (t, x) in top { sung.entry(t / 96).or_default().push(x); }
            pitch += sung.values().flatten().sum::<f64>();
            notes += sung.values().map(Vec::len).sum::<usize>();
            bars += sung.len();
            hats += hatted.values().sum::<usize>();
            hat_bars += hatted.len();
            let at = |who: &str, kick: bool| -> Vec<f64> { p.beats.iter().filter(|b| b.who == who && (b.what == Sound::Kick) == kick).map(|b| b.at).collect() };
            let (k, l) = (at("kick", true), at("low808", false));
            kicks += k.len();
            both += k.iter().filter(|x| l.iter().any(|y| (**x - y).abs() < 0.02)).count();
            lens += s.music.len.0.to_f64() * bar_s;
            let mut who: Vec<String> = p.beats.iter().filter(|b| b.at * bar_s < 10.0).map(|b| b.who.to_string()).collect();
            who.sort(); who.dedup(); tens.push(who.join("+"));
        }
        let f = |a: usize, b: usize| a as f64 / b.max(1) as f64;
        println!("DARK {style}: {songs} songs; flat second {:.0} %, major third {:.0} %, {modes:?}; hook mean pitch {:.1}, {:.1} notes a bar sung; hats {:.1} a bar; kick with the 808 {:.0} %; {:.0} s", 100.0 * f(b2, songs), 100.0 * f(third, songs), pitch / notes.max(1) as f64, f(notes, bars), f(hats, hat_bars), 100.0 * f(both, kicks), lens / songs.max(1) as f64);
        let mut t: BTreeMap<String, usize> = BTreeMap::new();
        for x in tens { *t.entry(x).or_default() += 1; }
        println!("DARK   first ten seconds: {t:?}");
    }
}
