//! Scratch: each player of a song alone (the others 60 dB down), in its first two drops and its opening: how loud, how much of it between 1.5 and 4.5 kHz, and its peaks. `solo STYLE:N...`
use compose::pattern::{lower::RATE, measure};
use compose::vau;
fn balanced(s: &str, at: usize) -> usize { let mut d = 0; for (i, c) in s[at..].char_indices() { match c { '(' => d += 1, ')' => { d -= 1; if d == 0 { return at + i + 1 } } _ => {} } } s.len() }
fn players(page: &str) -> Vec<(String, usize, usize)> {
    let a = page.find("(players").unwrap(); let end = balanced(page, a); let mut i = a + 8; let mut out = Vec::new();
    while let Some(k) = page[i..end].find('(') { let b = i + k; let e = balanced(page, b); out.push((page[b + 1..e].split_whitespace().next().unwrap().to_owned(), b, e)); i = e; }
    out
}
fn only(page: &str, who: Option<&str>, but: Option<&str>) -> String {
    let mut out = String::new(); let mut last = 0;
    for (name, b, e) in players(page) {
        let mute = who.is_some_and(|w| w != name) || but == Some(&name);
        if !mute { continue }
        let line = &page[b..e]; let l = line.find("(level ").unwrap(); let le = balanced(line, l);
        out += &page[last..b + l]; out += "(level -60)"; last = b + le;
    }
    out + &page[last..]
}
fn band(x: &[f32], lo: f64, hi: f64) -> Vec<f64> {
    let k = |f: f64| 1.0 - (-2.0 * std::f64::consts::PI * f / RATE as f64).exp();
    let (h, l) = (k(lo), k(hi)); let (mut a, mut b, mut c, mut d) = (0.0, 0.0, 0.0, 0.0);
    x.chunks(2).map(|f| { let v = f64::from(f[0] + f[1]) / 2.0; let z = if lo > 0.0 { a += h * (v - a); let y = v - a; b += h * (y - b); y - b } else { v }; c += l * (z - c); d += l * (c - d); d }).collect()
}
fn ring(x: &[f32], hz: f64) -> f64 {
    let w = 2.0 * std::f64::consts::PI * hz / RATE as f64; let q = 6.0; let al = w.sin() / (2.0 * q); let a0 = 1.0 + al; let (b0, a1, a2) = (al / a0, -2.0 * w.cos() / a0, (1.0 - al) / a0);
    let (mut x1, mut x2, mut y1, mut y2, mut e) = (0.0, 0.0, 0.0, 0.0, 0.0f64);
    for f in x.chunks(2) { let v = f64::from(f[0] + f[1]) / 2.0; let y = b0 * (v - x2) - a1 * y1 - a2 * y2; x2 = x1; x1 = v; y2 = y1; y1 = y; e += y * y; }
    db(e / (x.len() / 2).max(1) as f64)
}
fn db(x: f64) -> f64 { 10.0 * x.max(1e-12).log10() }
fn main() {
    for w in std::env::args().skip(1) {
        let (st, n) = w.split_once(':').unwrap(); let n: u64 = n.parse().unwrap();
        let page = vau::styled("trap", st, n).unwrap().page;
        for s in ["kick", "low808", "growl", "rasp", "clap"] { if let Some(i) = page.find(&format!("(phrase sound-of-{s} ")) { println!("SOUND {st} {n} {}", page[i..balanced(&page, i)].split_whitespace().collect::<Vec<_>>().join(" ")); } }
        let b = page.find("(players").unwrap(); println!("BAND {st} {n} {}", page[b..balanced(&page, b)].split_whitespace().collect::<Vec<_>>().join(" "));
        let mut jobs: Vec<(String, String)> = vec![("ALL".into(), page.clone())];
        for (p, ..) in players(&page) { jobs.push((format!("solo {p}"), only(&page, Some(&p), None))); if n == 93_085 { jobs.push((format!("without {p}"), only(&page, None, Some(&p)))); } }
        for (what, text) in jobs {
            let (score, _) = vau::score("page", &text, vau::shelf).unwrap();
            let bpm = score.chart.bpm.get(); let fr = |b: f64| measure::frame(b, bpm, RATE as f32);
            let x = measure::first(&score, fr(score.chart.end.to_f64())).unwrap();
            let d: Vec<String> = score.chart.sections.iter().filter(|s| s.name.starts_with("full")).map(|s| { let c = &x[2 * fr(s.span.from().to_f64())..(2 * fr(s.span.to().to_f64())).min(x.len())]; let sub = band(c, 0.0, 90.0); format!("sub {:.1} peak {:.1} r1.55k {:.1}", db(sub.iter().map(|v| v * v).sum::<f64>() / sub.len() as f64), 20.0 * f64::from(c.iter().fold(1e-6f32, |m, v| m.max(v.abs()))).log10(), ring(c, 1550.0)) }).collect();
            let at = |t: usize| ring(&x[(2 * t * RATE as usize).min(x.len())..(2 * (t + 4) * RATE as usize).min(x.len())], 1550.0);
            println!("SOLO2 {st} {n} {what} | {} | 1:43 {:.1}", d.join(" | "), at(103));
        }
    }
}
