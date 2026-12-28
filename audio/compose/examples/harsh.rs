//! Scratch: each player of a song alone (the others 60 dB down), in its first two drops and its opening: how loud, how much of it between 1.5 and 4.5 kHz, and its peaks. `solo STYLE:N...`
use compose::pattern::{lower::RATE, measure};
use compose::vau;
fn balanced(s: &str, at: usize) -> usize { let mut d = 0; for (i, c) in s[at..].char_indices() { match c { '(' => d += 1, ')' => { d -= 1; if d == 0 { return at + i + 1 } } _ => {} } } s.len() }
#[allow(dead_code)]
fn players(page: &str) -> Vec<(String, usize, usize)> {
    let a = page.find("(players").unwrap(); let end = balanced(page, a); let mut i = a + 8; let mut out = Vec::new();
    while let Some(k) = page[i..end].find('(') { let b = i + k; let e = balanced(page, b); out.push((page[b + 1..e].split_whitespace().next().unwrap().to_owned(), b, e)); i = e; }
    out
}
#[allow(dead_code)]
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
fn set(page: &str, word: &str, by: &dyn Fn(f64) -> f64) -> String {
    let at = page.find("(phrase sound-of-clap").unwrap(); let l = at + page[at..].find(&format!("({word} ")).unwrap() + word.len() + 2; let e = l + page[l..].find(')').unwrap();
    format!("{}{:.2}{}", &page[..l], by(page[l..e].parse().unwrap()), &page[e..])
}
fn main() {
    let jobs: Vec<(&str, u64, &str)> = [(93_085u64), 93_043].iter().flat_map(|n| ["as it is", "both -3", "both -5", "clap -4", "snare -4", "drive 0", "level -2", "both -3 drive 1"].map(|v| ("ukdrill", *n, v))).collect();
    let (next, out) = (std::sync::atomic::AtomicUsize::new(0), std::sync::Mutex::new(()));
    std::thread::scope(|t| for _ in 0..4 { t.spawn(|| loop {
        let Some(&(st, n, v)) = jobs.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) else { break };
        let page = vau::styled("trap", st, n).unwrap().page; let less = |x: f64| move |y: f64| y - x;
        let text = match v {
            "both -3" => set(&set(&page, "clap-tune", &less(3.0)), "snare-tune", &less(3.0)), "both -5" => set(&set(&page, "clap-tune", &less(5.0)), "snare-tune", &less(5.0)),
            "clap -4" => set(&page, "clap-tune", &less(4.0)), "snare -4" => set(&page, "snare-tune", &less(4.0)), "drive 0" => set(&page, "drive", &|_| 0.0),
            "both -3 drive 1" => set(&set(&set(&page, "clap-tune", &less(3.0)), "snare-tune", &less(3.0)), "drive", &|_| 1.0),
            "level -2" => { let a = page.find("(clap sound-of-clap").unwrap(); let l = a + page[a..].find("(level ").unwrap() + 7; let e = l + page[l..].find(')').unwrap(); format!("{}{}{}", &page[..l], page[l..e].parse::<i32>().unwrap() - 2, &page[e..]) }
            _ => page.clone(),
        };
        let (score, _) = vau::score("page", &text, vau::shelf).unwrap(); let bpm = score.chart.bpm.get(); let fr = |b: f64| measure::frame(b, bpm, RATE as f32);
        let x = measure::first(&score, fr(score.chart.end.to_f64())).unwrap();
        let d: Vec<String> = score.chart.sections.iter().filter(|s| s.name.starts_with("full")).map(|s| { let c = &x[2 * fr(s.span.from().to_f64())..(2 * fr(s.span.to().to_f64())).min(x.len())]; let (a, b, e) = (ring(c, 1100.0), ring(c, 1550.0), ring(c, 2200.0)); format!("{b:.1} ({:+.1})", b - (a + e) / 2.0) }).collect();
        let k = 1.0 / band(&[0.0, 0.0], 0.0, 90.0).len() as f64; let _ = k;
        let sound = page[page.find("(phrase sound-of-clap").unwrap()..].split_whitespace().nth(2).unwrap().to_owned();
        let _g = out.lock().unwrap(); println!("HARSH {st} {n} {sound} {v}: 1.55 kHz and how far over its neighbours: {}", d.join("  "));
    }); });
}
