//! Scratch: one song with each 808 in turn: how loud the song, its drops, and the 808 by itself in them.
use compose::pattern::{lower::RATE, measure, score::Score};
use compose::vau;
const ALL: [&str; 7] = ["808-bass", "long-808", "808-spinz", "808-glide", "808-zay", "808-blown", "808-screw"];
fn balanced(s: &str, at: usize) -> usize { let mut d = 0; for (i, c) in s[at..].char_indices() { match c { '(' => d += 1, ')' => { d -= 1; if d == 0 { return at + i + 1 } } _ => {} } } s.len() }
fn without(page: &str, head: &str) -> String { let mut p = page.to_owned(); while let Some(a) = p.find(head) { let e = balanced(&p, a); p = format!("{}{}", &p[..a], &p[e..]); } p }
/// The page with `row` as its 808, as its row has it (nothing drawn), `by` dB up; and who it was.
fn with(page: &str, row: &str, by: f64) -> (String, String) {
    let was = page.find("(phrase sound-of-low808 (").map(|a| page[a + 25..].split_whitespace().next().unwrap().trim_end_matches(')').to_owned());
    let p = without(&without(page, "(phrase sound-of-low808 "), "(rewrite sound-of-low808 ");
    let a = p.find("(players").unwrap(); let a = a + p[a..].find("(low808 ").unwrap(); let e = balanced(&p, a); let line = &p[a..e];
    let named = line.split_whitespace().nth(1).unwrap().to_owned(); let was = was.unwrap_or(named.clone());
    let l = line.find("(level ").unwrap(); let le = balanced(line, l); let level: f64 = line[l + 7..le - 1].parse().unwrap();
    // (The book lifts a plain one by the 7 dB the others have in `own_level`.)
    let lift = |w: &str| if w == "808-bass" { 7.0 } else { 0.0 };
    let level = level - lift(&was) + lift(row) + by;
    let new = format!("{}(level {level:.2}){}", &line[..l], &line[le..]).replacen(&named, row, 1);
    (format!("{}{new}{}", &p[..a], &p[e..]), was)
}
fn kept(score: &Score, keep: impl Fn(&str) -> bool) -> Score {
    let mut out = Score::new(score.chart.clone());
    for (k, (name, p)) in score.parts().iter().enumerate() { if keep(name) { out.push(name, p.clone()).unwrap(); out.turn(&score.turned(k)); } }
    out
}
fn heard(page: &str) -> Result<[f64; 4], String> {
    let (score, _) = vau::score("page", page, vau::shelf).map_err(|e| format!("{e:?}"))?;
    let bpm = score.chart.bpm.get(); let fr = |b: f64| measure::frame(b, bpm, RATE as f32);
    let end = fr(score.chart.end.to_f64());
    let drops: Vec<(usize, usize)> = score.chart.sections.iter().filter(|s| s.name.starts_with("full")).map(|s| (fr(s.span.from().to_f64()), fr(s.span.to().to_f64()))).collect();
    let loud = |s: &Score, all: bool| -> Result<f64, String> { let x = measure::first(s, end).map_err(|e| e.0)?; let y: Vec<f32> = if all { x } else { drops.iter().flat_map(|(a, b)| x[2 * a..(2 * b).min(x.len())].to_vec()).collect() }; Ok(f64::from(dsp::measure::loudness(&y, RATE as f32))) };
    Ok([loud(&score, true)?, 0.0, loud(&kept(&score, |p| p.split(' ').next() == Some("low808")), false)?, 0.0])
}
fn round(name: &str, songs: &[(u64, String)], by: [f64; 7]) -> Vec<[f64; 4]> {
    let jobs: Vec<(usize, usize)> = (0..songs.len()).flat_map(|s| (0..7).map(move |k| (s, k))).collect();
    let got = std::sync::Mutex::new(vec![[f64::NAN; 4]; jobs.len()]); let next = std::sync::atomic::AtomicUsize::new(0);
    std::thread::scope(|t| for _ in 0..4 { std::thread::Builder::new().stack_size(32 << 20).spawn_scoped(t, || loop {
        let j = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed); let Some(&(s, k)) = jobs.get(j) else { break };
        let (page, was) = with(&songs[s].1, ALL[k], by[k]);
        match heard(&page) { Ok(h) => { got.lock().unwrap()[j] = h; println!("EIGHT {name} trap:{} {} (it has {was}): song {:.2}, its drops {:.2}, the 808 alone in them {:.2}, all but the 808 {:.2}", songs[s].0, ALL[k], h[0], h[1], h[2], h[3]); } Err(e) => println!("EIGHT {name} trap:{} {} REFUSED {}", songs[s].0, ALL[k], &e[..e.len().min(300)]) }
    }).unwrap(); });
    let got = got.into_inner().unwrap();
    for (s, (n, _)) in songs.iter().enumerate() { let v: Vec<f64> = (0..7).map(|k| got[s * 7 + k][0]).filter(|x| x.is_finite()).collect(); println!("SPREAD {name} trap:{n}: from {:.2} to {:.2}, {:.2} LU", v.iter().copied().fold(f64::MAX, f64::min), v.iter().copied().fold(f64::MIN, f64::max), v.iter().copied().fold(f64::MIN, f64::max) - v.iter().copied().fold(f64::MAX, f64::min)); }
    got
}
fn main() {
    let arg: Vec<String> = std::env::args().skip(1).collect(); let songs: Vec<(u64, String)> = arg[1..].iter().map(|n| (n.parse().unwrap(), vau::page("trap", n.parse().unwrap()).unwrap())).collect();
    // What was drawn of its 808, and what its line is.
    for (n, p) in &songs {
        let a = p.find("(players").unwrap(); let a = a + p[a..].find("(low808 ").unwrap(); println!("LINE trap:{n} {}", p[a..balanced(p, a)].split_whitespace().collect::<Vec<_>>().join(" "));
        if let Some(a) = p.find("(phrase sound-of-low808 ") { println!("LINE trap:{n} {}", p[a..balanced(p, a)].split_whitespace().collect::<Vec<_>>().join(" ")); }
        let s = vau::song("page", p, vau::shelf).map_err(|e| e.to_string()).unwrap(); let (score, _) = vau::play::score(&s).map_err(|e| e.0).unwrap();
        let drops: Vec<(f64, f64)> = score.chart.sections.iter().filter(|s| s.name.starts_with("full")).map(|s| (s.span.from().to_f64(), s.span.to().to_f64())).collect(); let bar = 240.0 / score.chart.bpm.get();
        let (mut count, mut long, mut high, mut vel) = (0.0, 0.0, 0.0, 0.0);
        for e in &s.music.events { if e.part.as_deref() != Some("low808") || !drops.iter().any(|d| d.0 <= e.at.to_f64() && e.at.to_f64() < d.1) { continue } if let vau::music::What::Note { pitch, vel: v, .. } = &e.what { let l = e.len.to_f64(); count += 1.0; long += l; high += l * f64::from(*pitch); vel += f64::from(*v); } }
        let all: f64 = drops.iter().map(|d| d.1 - d.0).sum(); println!("LINE trap:{n} bpm {:.0}, in its drops {:.1} notes a bar, each {:.2} s, sounding {:.0} % of the time, mean pitch {:.1}, struck {:.2}", score.chart.bpm.get(), count / all, long / count * bar, 100.0 * long / all, high / long, vel / count);
    }
    if arg[0] == "lines" { return; }
    let by: [f64; 7] = if arg[0] == "levelled" { [-0.65, 0.7, 0.4, 0.3, -0.3, -0.6, -1.1] } else { [0.0; 7] };
    round(&arg[0], &songs, by);
}
