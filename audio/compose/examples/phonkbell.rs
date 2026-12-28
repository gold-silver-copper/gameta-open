//! Scratch: phonk with the 808's cowbell in front, against its dark bell.
use compose::pattern::{lower::RATE, measure};
use compose::vau;
use std::io::Write as _;
fn balanced(s: &str, at: usize) -> usize { let mut d = 0; for (i, c) in s[at..].char_indices() { match c { '(' => d += 1, ')' => { d -= 1; if d == 0 { return at + i + 1 } } _ => {} } } s.len() }
fn without(page: &str, head: &str) -> String { let mut p = page.to_owned(); while let Some(a) = p.find(head) { let e = balanced(&p, a); p = format!("{}{}", &p[..a], &p[e..]); } p }

fn belled(page: &str) -> String {
    let p = without(&without(page, "(phrase sound-of-lead "), "(rewrite sound-of-lead ");
    let a = p.find("(players").unwrap(); let a = a + p[a..].find("(lead ").unwrap(); let who = p[a + 6..].split_whitespace().next().unwrap().to_owned();
    format!("{}(lead 808-cowbell{}", &p[..a], &p[a + 6 + who.len()..])
}
/// Its hook struck again and again: every note of a beat or more, in halves and threes.
fn clanked(page: &str) -> String {
    let a = page.find("(phrase motif ").unwrap(); let e = balanced(page, a); let (mut out, mut rest) = (page[..a].to_owned(), &page[a..e]);
    while let Some(k) = rest.find("(tune") { let end = balanced(rest, k); out += &rest[..k]; let inside = &rest[k + 5..end - 1]; out += "(tune"; let mut at = 0;
        while let Some(i) = inside[at..].find('(') { let i = at + i; let j = balanced(inside, i); let w: Vec<&str> = inside[i + 1..j - 1].split_whitespace().collect(); at = j;
            let long = match w.get(1).and_then(|l| l.split_once('/')) { Some((x, y)) => x.parse::<f64>().unwrap() / y.parse::<f64>().unwrap(), None => w.get(1).and_then(|l| l.parse().ok()).unwrap_or(0.0) };
            let parts: &[&str] = if w[0] == "-" || w.len() != 2 { &[] } else if long == 1.0 { &["1/2", "1/2"] } else if long == 1.5 { &["1/2", "1/2", "1/2"] } else if long == 2.0 { &["3/4", "3/4", "1/2"] } else if long == 2.25 { &["3/4", "3/4", "3/4"] } else if long == 3.0 { &["3/4", "3/4", "1/2", "1/2", "1/2"] } else { &[] };
            if parts.is_empty() { out += &format!(" {}", &inside[i..j]); } else { for l in parts { out += &format!(" ({} {l})", w[0]); } } }
        out += ")"; rest = &rest[end..]; }
    out + rest + &page[e..]
}
/// Its lead so many dB softer.
fn softer(page: &str, by: f64) -> String {
    let a = page.find("(players").unwrap(); let a = a + page[a..].find("(lead ").unwrap(); let l = a + page[a..].find("(level ").unwrap() + 7; let l = if page[l..].starts_with("(+ ") { l + 3 } else { l };
    let e = l + page[l..].find(|c: char| c == ' ' || c == ')').unwrap(); format!("{}{:.1}{}", &page[..l], page[l..e].parse::<f64>().unwrap() - by, &page[e..])
}
fn alone(page: &str) -> f32 {
    let (score, _) = vau::score("page", page, vau::shelf).unwrap(); let mut s = compose::pattern::score::Score::new(score.chart.clone());
    for (k, (w, part)) in score.parts().iter().enumerate() { if w.split(' ').next() == Some("lead") { s.push(w, part.clone()).unwrap(); s.turn(&score.turned(k)); } }
    dsp::measure::loudness(&measure::render(&s, 1.0).unwrap(), RATE as f32)
}
/// Softer until it is a little over `to` (LUFS) by itself.
fn fitted(page: &str, to: f32) -> String { let mut by = 0.0; for _ in 0..3 { by += f64::from(alone(&softer(page, by)) - to - 1.5); } println!("SOFTER by {by:.1} dB"); softer(page, by) }
fn main() {
    let style = "phonk"; let mut done = 0;
    for n in 93_130..93_190u64 {
        let own = vau::styled("trap", style, n).unwrap(); let page = own.page.lines().map(|l| l.split(';').next().unwrap()).collect::<Vec<_>>().join(" ").split_whitespace().collect::<Vec<_>>().join(" "); let players = &page[page.find("(players").unwrap()..]; let lead = players[players.find("(lead ").unwrap() + 6..].split_whitespace().next().unwrap().to_owned();
        let who = if lead == "sound-of-lead" { page[page.find("(phrase sound-of-lead (").unwrap() + 23..].split_whitespace().next().unwrap().to_owned() } else { lead };
        if who.trim_end_matches(')') != "dark-bell" { continue }
        done += 1; if done > 3 { break }
        let motif = |p: &str| { let a = p.find("(phrase motif ").unwrap(); p[a..balanced(p, a)].split_whitespace().collect::<Vec<_>>().join(" ") };
        let to = alone(&page); let bell = belled(&page); let busy = clanked(&bell); let (bell, busy) = (fitted(&bell, to), fitted(&busy, to)); println!("MOTIF {n} {}\nMOTIF {n} {}", motif(&bell), motif(&busy));
        for (side, p) in [("own", &page), ("bell", &bell), ("busy", &busy)] {
            let name = &own.name; let (score, _) = match vau::score("page", p, vau::shelf) { Ok(s) => s, Err(e) => { println!("REFUSED {n} {side} {e:?}"); continue } };
            let solo = { let mut s = compose::pattern::score::Score::new(score.chart.clone()); for (k, (w, part)) in score.parts().iter().enumerate() { if w.split(' ').next() == Some("lead") { s.push(w, part.clone()).unwrap(); s.turn(&score.turned(k)); } } s };
            let x = measure::render(&solo, 1.0).unwrap(); println!("LEAD {n} {side}: alone {:.1} LUFS, peak {:.1}", dsp::measure::loudness(&x, RATE as f32), 20.0 * dsp::measure::true_peak(&x).max(1e-9).log10());
        let audio = measure::render(&score, 2.0).unwrap();
        let rate = RATE as usize;
        let a = 0usize;
        let b = audio.len();
        let mut cut: Vec<f32> = audio[a..b].to_vec();
        let frames = cut.len() / 2;
        for (k, x) in cut.iter_mut().enumerate() {
            let k = k / 2;
            let into = (k as f32 / (0.4 * rate as f32)).min(1.0);
            let out = ((frames - k) as f32 / (1.5 * rate as f32)).min(1.0);
            *x *= into * out;
        }
        let was = dsp::measure::loudness(&cut, rate as f32);
        let gain = 10f32.powf((-18.0 - was) / 20.0);
        for x in &mut cut { *x *= gain; }
        let now = dsp::measure::loudness(&cut, rate as f32);
        println!("MINUTE {} {style} {n} {} whole: {:.1} s, {was:.2} to {now:.2} LUFS, true peak {:.2} dBTP", side, name, frames as f64 / rate as f64, dsp::measure::true_peak(&cut).max(1e-9).log10() * 20.0);
        let mut f = std::io::BufWriter::new(std::fs::File::create(format!("{}-{style}-{n}.wav", side)).unwrap());
        let bytes = (cut.len() * 2) as u32;
        f.write_all(b"RIFF").unwrap(); f.write_all(&(36 + bytes).to_le_bytes()).unwrap(); f.write_all(b"WAVEfmt ").unwrap();
        f.write_all(&16u32.to_le_bytes()).unwrap(); f.write_all(&1u16.to_le_bytes()).unwrap(); f.write_all(&2u16.to_le_bytes()).unwrap();
        f.write_all(&(RATE as u32).to_le_bytes()).unwrap(); f.write_all(&(RATE as u32 * 4).to_le_bytes()).unwrap(); f.write_all(&4u16.to_le_bytes()).unwrap(); f.write_all(&16u16.to_le_bytes()).unwrap();
        f.write_all(b"data").unwrap(); f.write_all(&bytes.to_le_bytes()).unwrap();
        for x in &cut { f.write_all(&((x.clamp(-1.0, 1.0) * 32767.0).round() as i16).to_le_bytes()).unwrap(); }
        }
    }
}
