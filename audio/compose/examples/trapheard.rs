//! Scratch: trap as it sounds. Scenes in LU, the opening under the first drop, long quiet, and who is hired.
use compose::pattern::{lower::RATE, measure};
use compose::vau;
use std::collections::BTreeMap;
use std::sync::{Mutex, atomic::{AtomicUsize, Ordering}};
fn main() {
    const STYLES: [&str; 5] = ["atlanta", "rage", "phonk", "pluggnb", "ukdrill"];
    let mut hired: BTreeMap<(String, &str), BTreeMap<String, usize>> = BTreeMap::new();
    let mut again: BTreeMap<(String, &str), usize> = BTreeMap::new();
    for st in STYLES {
        let mut last: BTreeMap<String, String> = BTreeMap::new();
        for n in 93_040..93_080u64 {
            let page = vau::styled("trap", st, n).unwrap().page;
            let band = &page[page.find("(players").unwrap()..];
            for chair in ["low808", "growl", "rasp", "clap", "hats", "lead", "other", "held", "keys", "toll", "tape"] {
                let Some(at) = band.find(&format!("({chair} ")) else { continue };
                let mut who = band[at + chair.len() + 2..].split_whitespace().next().unwrap().trim_matches(['(', ')']).to_owned();
                if who.starts_with("sound-of-") {
                    let at = page.find(&format!("(phrase {who}")).unwrap();
                    who = page[at..].split_whitespace().nth(2).unwrap().trim_matches(['(', ')']).to_owned();
                }
                if last.insert(chair.to_owned(), who.clone()).as_ref() == Some(&who) { *again.entry((chair.to_owned(), st)).or_default() += 1; }
                *hired.entry((chair.to_owned(), st)).or_default().entry(who).or_default() += 1;
            }
        }
    }
    for ((chair, st), all) in &hired {
        let mut v: Vec<_> = all.iter().collect(); v.sort_by_key(|x| std::cmp::Reverse(x.1));
        let top: Vec<String> = v.iter().take(5).map(|(w, k)| format!("{w} {k}")).collect();
        println!("HIRED {chair} {st}: {} of 40, as before {}; {}", v.len(), again.get(&(chair.clone(), st)).unwrap_or(&0), top.join(", "));
    }
    let mut jobs: Vec<(&str, u64)> = STYLES.iter().flat_map(|s| (93_040..93_050).map(move |n| (*s, n))).collect();
    jobs.extend([("pluggnb", 93_077), ("pluggnb", 93_073), ("pluggnb", 528)]);
    let (next, out) = (AtomicUsize::new(0), Mutex::new(()));
    std::thread::scope(|t| for _ in 0..4 { t.spawn(|| loop {
        let Some(&(st, n)) = jobs.get(next.fetch_add(1, Ordering::Relaxed)) else { break };
        let p = vau::styled("trap", st, n).unwrap();
        let audio = measure::render(&p.score, 0.0).unwrap();
        let bpm = p.score.chart.bpm.get();
        let spans: Vec<(String, f64, f64)> = p.score.chart.sections.iter().map(|s| (s.name.to_string(), s.span.from().to_f64(), s.span.to().to_f64())).collect();
        let lu: Vec<f32> = spans.iter().map(|s| measure::loudness(&audio, RATE as f32, bpm, (s.1, s.2))).collect();
        let half = RATE as usize; // half a second of two channels
        let db: Vec<f64> = audio.chunks(half).map(|c| 10.0 * (c.iter().map(|x| f64::from(x * x)).sum::<f64>() / c.len() as f64).max(1e-9).log10()).collect();
        let at = |bar: f64| (bar * 480.0 / bpm).round() as usize;
        let drop = spans.iter().position(|s| s.0.starts_with("full")).unwrap();
        let (a, b) = (at(spans[drop].1), at(spans.last().unwrap().1).min(db.len()));
        let (mut run, mut worst, mut wh, mut low) = (0, 0, 0, 0.0f64);
        for k in a..b { if db[k] < -35.0 { run += 1; if run > worst { worst = run; wh = k + 1 - run; } } else { run = 0; } low = low.min(db[k]); }
        let scenes: Vec<String> = spans.iter().zip(&lu).map(|(s, l)| format!("{}{} {l:.1}", s.0.split(' ').next().unwrap(), s.2 - s.1)).collect();
        let _g = out.lock().unwrap();
        println!("HEARD {st} {n} held-back {:.1} quiet {:.1} s at {:.0} s lowest {low:.0} | {}", lu[drop] - lu[0], worst as f64 / 2.0, wh as f64 / 2.0, scenes.join(", "));
    }); });
}
