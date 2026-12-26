//! How often a long note of the tune lies a true half step over a held chord.
use compose::vau::{self, Piece, Sound};
use std::collections::BTreeMap;
const TUNES: [&str; 6] = ["lead", "upper", "bow", "second", "other", "singing"];
#[derive(Default)]
struct Count { bars: usize, sour: usize, seventh: usize, songs: usize, touched: usize, worst: (usize, u64) }
fn count(p: &Piece, n: u64, meter: f64, all: &mut BTreeMap<(String, String), Count>) {
    let mut by: BTreeMap<&str, Vec<(f64, i32)>> = BTreeMap::new();
    for b in &p.beats { if let Sound::Note(x) = b.what { by.entry(&b.who).or_default().push((b.at, x.round() as i32)); } }
    // Who strikes three notes or more at once, most of the time, is a chord.
    let mut chords: BTreeMap<&str, Vec<(f64, Vec<i32>)>> = BTreeMap::new();
    for (who, notes) in &by {
        let mut c: Vec<(f64, Vec<i32>)> = Vec::new();
        for (at, x) in notes { match c.last_mut() { Some(l) if at - l.0 < 0.02 => l.1.push(*x), _ => c.push((*at, vec![*x])) } }
        if c.iter().filter(|x| x.1.len() >= 3).count() * 2 > c.len() { chords.insert(who, c); }
    }
    let ends: Vec<(f64, f64)> = p.score.chart.sections.iter().map(|s| (s.span.from().to_f64(), s.span.to().to_f64())).collect();
    for tune in TUNES {
        let Some(t) = by.get(tune).filter(|_| !chords.contains_key(tune)) else { continue };
        for (who, c) in &chords {
            let (mut bars, mut sour, mut sev) = (std::collections::BTreeSet::new(), std::collections::BTreeSet::new(), std::collections::BTreeSet::new());
            for (k, (at, x)) in t.iter().enumerate() {
                let Some((from, to)) = ends.iter().find(|e| e.0 - 1e-6 <= *at && *at < e.1 - 1e-6) else { continue };
                let next = t[k + 1..].iter().find(|y| y.0 > at + 0.02).map_or(*to, |y| y.0.min(*to));
                if next - at < 0.17 { continue; }
                let i = c.partition_point(|y| y.0 <= at + 0.02);
                if i == 0 { continue; }
                let (on, notes) = &c[i - 1];
                if *on < from - 1e-6 || at - on > 2.0 { continue; }
                let bar = (at / meter + 1e-6).floor() as i64;
                bars.insert(bar);
                if notes.contains(&(x - 1)) { sour.insert(bar); if notes.iter().any(|y| (y - x).rem_euclid(12) == 0) { sev.insert(bar); } }
            }
            if bars.is_empty() { continue; }
            let e = all.entry((tune.into(), (*who).into())).or_default();
            e.bars += bars.len(); e.sour += sour.len(); e.seventh += sev.len(); e.songs += 1; e.touched += usize::from(!sour.is_empty()); e.worst = e.worst.max((sour.len(), n));
        }
    }
}
fn main() {
    let many: u64 = std::env::args().nth(1).and_then(|x| x.parse().ok()).unwrap_or(40);
    let styles = [("breakcore","melodic"),("breakcore","lolicore"),("breakcore","gaze"),("breakcore","witch"),("breakcore","dark"),("breakcore","neurofunk"),("breakcore","mashcore"),("breakcore","raggacore"),("breakcore","metal"),
        ("trap","pluggnb"),("trap","atlanta"),("trap","phonk"),("trap","rage"),("trap","ukdrill"),("witch house","drag"),("witch house","chapel"),("witch house","static"),("witch house","hex"),
        ("dubstep","deep"),("dubstep","colorbass"),("dubstep","brostep"),("dubstep","riddim"),("dubstep","tearout"),("dungeon synth","crypt"),("dungeon synth","procession"),
        ("thall","void"),("thall","doom"),("thall","deathcore"),("thall","melodeath"),("black metal","raw"),("black metal","atmospheric"),("black metal","depressive")];
    let say = |name: &str, all: BTreeMap<(String, String), Count>| for ((t, w), c) in all {
        println!("SOUR {name} | {t} over {w} | {} of {} bars | {:.1}% | sevenths {} | {} of {} songs | worst {:?}", c.sour, c.bars, 100.0 * c.sour as f64 / c.bars as f64, c.seventh, c.touched, c.songs, c.worst);
    };
    let meter = |p: &Piece| p.page.split("(meter ").nth(1).and_then(|x| x.split(')').next()).map_or(1.0, |x| { let mut y = x.split('/').map(|z| z.trim().parse::<f64>().unwrap_or(1.0)); let a = y.next().unwrap_or(1.0); y.next().map_or(a, |b| a / b) });
    for (genre, style) in styles {
        let mut all = BTreeMap::new();
        for n in 93040..93040 + many { match vau::styled(genre, style, n) { Ok(p) => count(&p, n, meter(&p), &mut all), Err(e) => println!("REFUSED {genre} {style} {n} {}", e.chars().take(120).collect::<String>()) } }
        say(style, all);
    }
    let mut kinds: BTreeMap<String, (u64, BTreeMap<(String, String), Count>)> = BTreeMap::new();
    for n in 0..many * 9 {
        let Ok(p) = vau::living(n) else { continue };
        let kind = p.page.trim_start_matches([';', ' ']).split(':').next().unwrap_or("").to_owned();
        let e = kinds.entry(kind).or_default();
        if e.0 < many { e.0 += 1; count(&p, n, meter(&p), &mut e.1); }
    }
    for (k, (n, all)) in kinds { say(&format!("living {k} ({n})"), all); }
}
