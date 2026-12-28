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
    let page = vau::styled("breakcore", "raggacore", 93_086).unwrap().page;
    for l in page[page.find("\n(song ").unwrap()..].lines() { println!("PAGE {l}"); }
    let mut jobs: Vec<(String, String)> = vec![("ALL".into(), page.clone())];
    for (p, b, e) in players(&page) { if page[b..e].contains("(level ") { jobs.push((format!("solo {p}"), only(&page, Some(&p), None))); jobs.push((format!("without {p}"), only(&page, None, Some(&p)))); } }
    let next = std::sync::atomic::AtomicUsize::new(0);
    std::thread::scope(|t| for _ in 0..4 { t.spawn(|| loop {
        let Some((what, text)) = jobs.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) else { break };
        let (score, _) = vau::score("page", text, vau::shelf).unwrap();
        let x = measure::first(&score, 125 * RATE as usize).unwrap();
        // Low end, low middle, and the break's bite (the loudest hundredth of five milliseconds).
        let of = |a: usize, b: usize| { let c = &x[(2 * a * RATE as usize).min(x.len())..(2 * b * RATE as usize).min(x.len())]; let p = |lo, hi| { let v = band(c, lo, hi); db(v.iter().map(|y| y * y).sum::<f64>() / v.len().max(1) as f64) }; let v = band(c, 1000.0, 6000.0); let mut w: Vec<f64> = v.chunks(RATE as usize / 200).map(|c| c.iter().map(|y| y * y).sum::<f64>() / c.len() as f64).collect(); w.sort_by(f64::total_cmp); format!("{:.1}/{:.1}/{:.1}", p(0.0, 90.0), p(150.0, 600.0), db(w[w.len() * 99 / 100])) };
        println!("RAG {what} | 0-4 {} | 54-56 {} | 66-76 {} | 76-88 {} | 112-121 {}", of(0, 4), of(54, 56), of(66, 76), of(76, 88), of(112, 121));
    }); });
}
