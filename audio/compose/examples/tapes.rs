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
fn band(x: &[f32]) -> f64 {
    let hp = |f: f64| 1.0 - (-2.0 * std::f64::consts::PI * f / RATE as f64).exp();
    let (h, l) = (hp(1500.0), hp(4500.0)); let (mut a, mut b, mut c, mut d, mut e) = (0.0, 0.0, 0.0, 0.0, 0.0f64);
    for f in x.chunks(2) { let v = f64::from(f[0] + f[1]) / 2.0; a += h * (v - a); let y = v - a; b += h * (y - b); let z = y - b; c += l * (z - c); d += l * (c - d); e += d * d; }
    10.0 * (e / (x.len() / 2).max(1) as f64).max(1e-12).log10()
}
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let (from, to): (u64, u64) = (a[0].parse().unwrap(), a[1].parse().unwrap());
    for n in from..to {
        let page = vau::styled("trap", "phonk", n).unwrap().page;
        let i = page.find("(phrase sound-of-tape"); let said = i.map_or(String::new(), |i| page[i..balanced(&page, i)].split_whitespace().skip(2).collect::<Vec<_>>().join(" "));
        let mut out = Vec::new();
        for text in [page.clone(), only(&page, Some("tape"), None)] {
            let (score, _) = vau::score("page", &text, vau::shelf).unwrap(); let bpm = score.chart.bpm.get();
            let s = score.chart.sections.iter().find(|s| s.name.starts_with("full")).unwrap().span; let (f, t) = (s.from().to_f64(), s.to().to_f64());
            let x = measure::first(&score, measure::frame(t, bpm, RATE as f32)).unwrap(); let c = &x[2 * measure::frame(f, bpm, RATE as f32)..];
            out.push(format!("{:.1} LU band {:.1} peak {:.1}", measure::loudness(&x, RATE as f32, bpm, (f, t)), band(c), c.iter().fold(0f32, |m, v| m.max(v.abs())).max(1e-6).log10() * 20.0));
        }
        println!("TAPE {n} all {} | tape {} | {said}", out[0], out[1]);
    }
}
