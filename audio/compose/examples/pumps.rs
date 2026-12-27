//! Scratch: songs with a deep pump, and the same with `hit-by`, from two bars before
//! their first loud scene on.
use compose::pattern::measure;
use compose::vau;

/// The list around the byte `at`.
fn around(t: &str, at: usize) -> (usize, usize) {
    let (mut deep, mut from) = (0i32, 0);
    for (i, c) in t[..at].char_indices().rev() {
        match c {
            ')' => deep += 1,
            '(' if deep == 0 => {
                from = i;
                break;
            }
            '(' => deep -= 1,
            _ => {}
        }
    }
    (from, end(t, from))
}

fn end(t: &str, from: usize) -> usize {
    let mut deep = 0i32;
    for (i, c) in t[from..].char_indices() {
        deep += i32::from(c == '(') - i32::from(c == ')');
        if deep == 0 {
            return from + i + 1;
        }
    }
    t.len()
}

fn ducked(page: &str) -> (String, usize) {
    let (mut t, mut n) = (page.to_owned(), 0);
    while let Some(at) = t.find("(pump ") {
        let to = end(&t, at);
        let way = match &t[at..to] {
            "(pump 0.5 0.1)" | "(pump 0.5 0.09)" => "(hit-by kick 0 -6 1/6)",
            "(pump 0.5 0.3)" => "(hit-by kick 0 -6 1/2)",
            "(pump 0.72 0.5)" => "(hit-by kick 0 -10 3/5)",
            "(pump 0.74 0.45)" => "(hit-by kick 0 -10.5 3/5)",
            "(pump 0.4 0.4)" => "(hit-by kick 0 -4.3 3/5)",
            p if p.starts_with("(pump 0.45") => "(hit-by kick 0 -5 3/5)",
            p if p.starts_with("(pump 0.3") => "(hit-by kick 0 -3 3/5)",
            other => panic!("{other}"),
        };
        let (from, _) = around(&t, at);
        t.replace_range(at..to, "");
        let last = end(&t, from);
        let line = t[from..last].to_owned();
        let new = match line.find("(level ") {
            Some(k) => {
                let e = end(&line, k);
                let own = line[k + 7..e - 1].trim().to_owned();
                format!("{}(level (+ {own} {way})){}", &line[..k], &line[e..])
            }
            None => format!("{} (level {way}))", &line[..line.len() - 1]),
        };
        t.replace_range(from..last, &new);
        n += 1;
    }
    (t, n)
}

/// The page with nobody pumped.
fn bare(page: &str) -> String {
    let mut t = page.to_owned();
    while let Some(at) = t.find("(pump ") {
        let to = end(&t, at);
        t.replace_range(at..to, "");
    }
    t
}

const LONG: f32 = 30.0;

fn one(k: usize, style: &str, n: u64) -> String {
    use std::fmt::Write;
    let rate = compose::pattern::lower::RATE as f32;
    let page = vau::page_as("witch house", style, n).unwrap();
    let (new, many) = ducked(&page);
    let mut all = Vec::new();
    for text in [&page, &new, &bare(&page)] {
        let (score, _) = vau::score("page", text, vau::shelf).unwrap();
        all.push(measure::render(&score, 0.0).unwrap());
    }
    let step = (0.02 * rate) as usize * 2;
    let db = |x: &[f32]| {
        10.0 * (x.iter().map(|v| f64::from(*v).powi(2)).sum::<f64>() / x.len().max(1) as f64 + 1e-9)
            .log10()
    };
    let each: Vec<Vec<f64>> = all
        .iter()
        .map(|a| a.chunks(step).map(db).collect())
        .collect();
    let apart = |a: usize, b: usize| -> Vec<f64> {
        each[a].iter().zip(&each[b]).map(|(a, b)| a - b).collect()
    };
    let pumped = apart(0, 2);
    // Where the pump does most, in steps of a second.
    let wide = (LONG / 0.02) as usize;
    let much = |from: usize| {
        pumped[from..from + wide]
            .iter()
            .map(|x| x.abs())
            .sum::<f64>()
    };
    let last = pumped.len().saturating_sub(wide + 1);
    let from = (0..=last)
        .step_by(50)
        .max_by(|a, b| much(*a).total_cmp(&much(*b)))
        .unwrap();
    let mut out = String::new();
    let _ = writeln!(
        out,
        "{k} {style} {n}: {many} pumps, from {:.0} s",
        from as f64 * 0.02
    );
    for (what, a, b) in [
        ("pump less none", 0, 2),
        ("hit less none", 1, 2),
        ("pump less hit", 0, 1),
    ] {
        let mut d = apart(a, b)[from..from + wide].to_vec();
        d.sort_by(f64::total_cmp);
        let at = |q: f64| d[((d.len() - 1) as f64 * q) as usize];
        let _ = writeln!(
            out,
            "{k}   {what:<15} 1% {:.1}, 10% {:.1}, middle {:.1}, 90% {:.1}, 99% {:.1} dB",
            at(0.01),
            at(0.1),
            at(0.5),
            at(0.9),
            at(0.99)
        );
    }
    for (what, audio) in ["pump", "hit", "none"].iter().zip(&all) {
        let cut = &audio[from * step..(from + wide) * step];
        let _ = writeln!(
            out,
            "{k}   {what} {:.2} LUFS",
            dsp::measure::loudness(cut, rate)
        );
        synth::play::wav::write(
            std::path::Path::new(&format!("{k}-{style}-{n}-{what}.wav")),
            cut,
        )
        .unwrap();
    }
    out
}

fn main() {
    // (The first two of each kind that have the deep one.)
    let mut songs = Vec::new();
    for style in ["drag", "chapel", "static", "hex"] {
        let deep = (0..60).filter(|n| {
            vau::page_as("witch house", style, *n).is_ok_and(|p| p.contains("(pump 0.7"))
        });
        songs.extend(deep.take(2).map(|n| (style, n)));
    }
    for four in songs.iter().enumerate().collect::<Vec<_>>().chunks(4) {
        std::thread::scope(|s| {
            let all: Vec<_> = four
                .iter()
                .map(|(k, (style, n))| s.spawn(move || one(k + 1, style, *n)))
                .collect();
            for t in all {
                println!("{}", t.join().unwrap());
            }
        });
    }
}
