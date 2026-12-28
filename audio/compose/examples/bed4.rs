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
// Steep: four two-pole lows after one another at 160 Hz, and two highs at 20.
fn deep(x: &[f32]) -> Vec<f64> {
    let mut v: Vec<f64> = x.chunks(2).map(|f| f64::from(f[0] + f[1]) / 2.0).collect();
    for (hz, q, high) in [(160.0, 0.51, false), (160.0, 0.6, false), (160.0, 0.9, false), (160.0, 2.56, false), (20.0, 0.54, true), (20.0, 1.31, true)] {
        let w = 2.0 * std::f64::consts::PI * hz / RATE as f64; let al = w.sin() / (2.0 * q); let a0 = 1.0 + al; let c = w.cos();
        let (b0, b1) = if high { ((1.0 + c) / 2.0 / a0, -(1.0 + c) / a0) } else { ((1.0 - c) / 2.0 / a0, (1.0 - c) / a0) };
        let (mut x1, mut x2, mut y1, mut y2) = (0.0, 0.0, 0.0, 0.0);
        for s in &mut v { let y = b0 * (*s + x2) + b1 * x1 + 2.0 * c / a0 * y1 - (1.0 - al) / a0 * y2; x2 = x1; x1 = *s; y2 = y1; y1 = y; *s = y; }
    }
    v
}
fn beds() {
    let put = |page: &str, who: &str, what: &str| -> String { let a = page.find(&format!("({who} sound-of-{who} ")).unwrap_or_else(|| page.find(&format!("({who} ")).unwrap()); let l = a + page[a..].find("(level ").unwrap(); format!("{}{what} {}", &page[..l], &page[l..]) };
    let names = ["as it is"];
    let mut jobs: Vec<(u64, &str)> = Vec::new(); for n in [93_086u64, 93_096] { for v in names { if n == 93_086 || !(v.starts_with("solo") || v.starts_with('d')) { jobs.push((n, v)); } } }
    let (next, out) = (std::sync::atomic::AtomicUsize::new(0), std::sync::Mutex::new(()));
    std::thread::scope(|t| for _ in 0..4 { t.spawn(|| loop {
        let Some(&(n, v)) = jobs.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) else { break };
        let mut page = vau::styled("breakcore", "raggacore", n).unwrap().page; let first_page = page.clone();
        if let Some(w) = v.strip_prefix("solo ") { page = only(&page, Some(w.split(',').next().unwrap()), None); }
        if v == "without drums" { page = only(&page, None, Some("drums")); }
        if v.ends_with("no drive") { let a = page.find("(phrase sound-of-drums").unwrap(); let d = a + page[a..].find("(drive ").unwrap(); let e = balanced(&page, d); page = format!("{}{}", &page[..d], &page[e..]); }
        if v.starts_with('d') { let hz = v.rsplit(' ').next().unwrap(); page = put(&page, "drums", &format!("(cut {hz})")); }
        if v.starts_with('p') { let one = page.split_whitespace().collect::<Vec<_>>().join(" "); page = one.replace("(given (bass stepping) (pad (loop (low way))))", "(given (bass stepping))"); }
        if v.contains("top 280") { page = put(&page, "bass", "(top 280)"); }
        if v.contains("dB down") { let by: i32 = if v.contains("2 dB") { 2 } else { 3 }; let a = page.find("(bass sound-of-bass").unwrap(); let l = a + page[a..].find("(level ").unwrap() + 7; let e = l + page[l..].find(')').unwrap(); page = format!("{}{}{}", &page[..l], page[l..e].parse::<i32>().unwrap() - by, &page[e..]); }
        if v != "as it is" && page == first_page { println!("BED4 {n} {v} NOTHING CHANGED"); continue }
        let (score, _) = match vau::score("page", &page, vau::shelf) { Ok(s) => s, Err(e) => { println!("BED4 {n} {v} REFUSED {e:?}"); continue } };
        let bpm = score.chart.bpm.get(); let fr = |b: f64| measure::frame(b, bpm, RATE as f32); let early = v.starts_with("solo") || v.starts_with('d') || v == "without drums";
        let open = fr(score.chart.sections[0].span.to().to_f64());
        let x = measure::first(&score, if early { open } else { fr(score.chart.sections.iter().rev().find(|s| s.name.starts_with("full")).unwrap().span.to().to_f64()) }).unwrap();
        let cut = |a: usize, b: usize| x[(2 * a).min(x.len())..(2 * b).min(x.len())].to_vec();
        let mean = |v: &[f64]| db(v.iter().map(|y| y * y).sum::<f64>() / v.len().max(1) as f64);
        let p = |c: &[f32], lo, hi| mean(&band(c, lo, hi));
        let o = cut(0, open); let low = deep(&o);
        let mut w: Vec<f64> = low.chunks(RATE as usize / 4).map(|c| c.iter().map(|y| y * y).sum::<f64>() / c.len() as f64).collect(); w.sort_by(f64::total_cmp);
        let d: Vec<String> = if early { Vec::new() } else { score.chart.sections.iter().filter(|s| s.name.starts_with("full")).map(|s| { let c = cut(fr(s.span.from().to_f64()), fr(s.span.to().to_f64())); format!("{:.0}s {:.1}/{:.1}/{:.1}", fr(s.span.from().to_f64()) as f64 / RATE as f64, p(&c, 200.0, 650.0), mean(&deep(&c)), p(&c, 1000.0, 6000.0)) }).collect() };
        let _g = out.lock().unwrap(); println!("BED4 {n} {v} | opening 20-160 steep: mean {:.1}, quiet tenth {:.1}; 160-1000 {:.1}, over 1 kHz {:.1} | bed/sub/bite: {}", mean(&low), db(w[w.len() / 10]), p(&o, 160.0, 1000.0), p(&o, 1000.0, 16000.0), d.join("  "));
    }); });
}
const Q: usize = ::synth::song::Q;
fn cost(s: &::synth::song::Song, end: usize) -> [f64; 3] {
    let r = RATE as usize; let mut block = [0f32; 2 * Q];
    [1usize, 2, 3].map(|k| {
        let (mut h, e) = ::synth::mixer::Host::new(&::synth::mixer::Config { rate: RATE, channels: 2, plans: 16, garbage: 4096, live: 0, ..::synth::mixer::Config::default() }).unwrap();
        h.seek_at(s, ::synth::song::EngineFrame(0), ::synth::song::SongFrame((end * k / 4).saturating_sub(2 * r) as u64)).unwrap();
        let mut render = ::synth::mixer::Render::new(e);
        for _ in 0..r / Q { render.pull(&mut block, 2); }
        let (mut sum, n) = (0f64, 3 * r / Q);
        for _ in 0..n { let t = std::time::Instant::now(); render.pull(&mut block, 2); sum += t.elapsed().as_nanos() as f64 / 1000.0; }
        sum / n as f64
    })
}

fn main() {
    beds();
    let cost_of = |genre: &str, n: u64| -> Option<f64> { let page = vau::page(genre, n).ok()?; let (score, _) = vau::score("page", &page, vau::shelf).map_err(|e| println!("DEAR {genre} {n} REFUSED {e:?}")).ok()?; let s = compose::pattern::lower::lower(&score).ok()?; let end = measure::frame(score.chart.end.to_f64(), score.chart.bpm.get(), RATE as f32); let mut v: Vec<f64> = (0..3).map(|_| cost(&s, end).iter().sum::<f64>() / 3.0).collect(); v.sort_by(f64::total_cmp); Some(v[1]) };
    for k in 0..2 { for n in [0u64, 14, 33] { if let Some(c) = cost_of("trap", n) { println!("CLOCK {k} trap:{n} {c:.1}"); } }
        if k == 0 { let mut seen: std::collections::BTreeMap<String, u32> = Default::default(); for n in 0..100u64 { let style = vau::style("breakcore", n).unwrap(); if !["lolicore", "melodic", "mashcore", "neurofunk", "raggacore"].contains(&style.as_str()) { continue } let c = seen.entry(style.clone()).or_default(); *c += 1; if *c > 12 { continue } if let Some(c) = cost_of("breakcore", n) { println!("DEAR {style} {n} {c:.1}"); } } } }
}
