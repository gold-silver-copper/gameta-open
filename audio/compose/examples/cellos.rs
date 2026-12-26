//! Scratch: depressive songs, who bows them, and how the bow stands in the band.
//! cellos scan FROM TO | cellos render N.. | cellos stems N..
use compose::pattern::{lower::RATE, measure};
use compose::vau;

type Res<T> = Result<T, String>;

fn save(audio: &[f32], out: &str) -> Res<()> {
    let mut w = synth::play::wav::Writer::create_new(std::path::Path::new(out))
        .map_err(|e| e.to_string())?;
    w.push(audio)
        .and_then(|()| w.finish())
        .map_err(|e| e.to_string())
}

fn db(x: f64) -> f64 {
    10.0 * x.max(1e-12).log10()
}

/// Mean square of the mono sum between two pitches (two poles at either side, twice).
fn band(audio: &[f32], lo: f64, hi: f64, from: usize, to: usize) -> f64 {
    let rate = f64::from(RATE as f32);
    let make = |f: f64, high: bool| {
        let w = std::f64::consts::TAU * f / rate;
        let (s, c) = w.sin_cos();
        let a = s / std::f64::consts::SQRT_2;
        let b = if high {
            (1.0 + c) / 2.0
        } else {
            (1.0 - c) / 2.0
        };
        let m = if high { -2.0 } else { 2.0 };
        [
            b / (1.0 + a),
            m * b / (1.0 + a),
            b / (1.0 + a),
            -2.0 * c / (1.0 + a),
            (1.0 - a) / (1.0 + a),
        ]
    };
    let k = [
        make(lo, true),
        make(lo, true),
        make(hi, false),
        make(hi, false),
    ];
    let mut z = [[0.0f64; 2]; 4];
    let (mut sum, mut n) = (0.0, 0usize);
    let start = from.saturating_sub(24_000);
    for (i, f) in audio
        .chunks(2)
        .enumerate()
        .skip(start)
        .take(to.saturating_sub(start))
    {
        let mut x = 0.5 * f.iter().map(|v| f64::from(*v)).sum::<f64>();
        for (k, z) in k.iter().zip(&mut z) {
            let y = k[0] * x + z[0];
            z[0] = k[1] * x - k[3] * y + z[1];
            z[1] = k[2] * x - k[4] * y;
            x = y;
        }
        if i >= from {
            sum += x * x;
            n += 1;
        }
    }
    sum / n.max(1) as f64
}

fn line<'a>(page: &'a str, start: &str) -> &'a str {
    page.lines()
        .map(str::trim)
        .find(|l| l.contains(start))
        .unwrap_or("")
}

fn main() -> Res<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let nums: Vec<u64> = args.iter().skip(1).filter_map(|a| a.parse().ok()).collect();
    let what = args.first().map_or("", String::as_str);
    let all: Vec<u64> = if what == "scan" {
        (nums[0]..nums[1]).collect()
    } else {
        nums
    };
    for n in all {
        if vau::style("black metal", n).as_deref() != Some("depressive") {
            continue;
        }
        let p = vau::piece("black metal", n)?;
        let page = &p.page;
        let at = page.find("(bow ").unwrap_or(0);
        let bow: String = page[at..].chars().take(16).collect();
        let bpm = p.score.chart.bpm.get();
        let secs = |bars: f64| bars * 240.0 / bpm;
        let open = page
            .find(" open ")
            .map_or("", |i| &page[i..(i + 230).min(page.len())]);
        let open = open.split_whitespace().collect::<Vec<_>>().join(" ");
        println!(
            "SONG {n} {} | {bow} | {} | {} | {:.0} s",
            p.name,
            line(page, "(key "),
            line(page, "(meter "),
            secs(p.score.chart.end.to_f64())
        );
        println!("  OPEN {open}");
        for s in &p.score.chart.sections {
            let (a, b) = (s.span.from().to_f64(), s.span.to().to_f64());
            print!("  {} {:.0}..{:.0}s", s.name, secs(a), secs(b));
        }
        println!();
        if what == "scan" {
            println!("  PAGE {:?}", {
                use std::hash::{Hash, Hasher};
                let mut h = std::hash::DefaultHasher::new();
                format!("{:?}", p.beats).hash(&mut h);
                h.finish()
            });
            continue;
        }
        let whole = measure::render(&p.score, 5.0).map_err(|e| e.0)?;
        println!(
            "  LUFS {:.2} peak {:.2}",
            dsp::measure::loudness(&whole, RATE as f32),
            20.0 * dsp::measure::true_peak(&whole).max(1e-9).log10()
        );
        save(&whole, &format!("whole-{n}.wav"))?;
        std::fs::write(format!("page-{n}.vau"), page).map_err(|e| e.to_string())?;
        if what != "stems" {
            continue;
        }
        let song = vau::song("page", page, vau::shelf).map_err(|e| e.to_string())?;
        let mut parts = Vec::new();
        for alone in [true, false] {
            let mut some = song.clone();
            some.music
                .events
                .retain(|e| e.part.is_none() || (e.part.as_deref() == Some("bow")) == alone);
            some.press = (0.0, 0.0);
            let score = vau::play::score(&some).map_err(|e| e.0)?.0;
            let audio = measure::render(&score, 5.0).map_err(|e| e.0)?;
            save(
                &audio,
                &format!("{}-{n}.wav", if alone { "bow" } else { "band" }),
            )?;
            parts.push(audio);
        }
        for s in &p.score.chart.sections {
            let at = |q: f64| (secs(q) * f64::from(RATE as f32)) as usize;
            let (a, b) = (at(s.span.from().to_f64()), at(s.span.to().to_f64()));
            print!("  BANDS {:<6}", s.name);
            for (lo, hi) in [
                (60.0, 125.0),
                (125.0, 250.0),
                (250.0, 500.0),
                (500.0, 1000.0),
                (1000.0, 2000.0),
                (2000.0, 4000.0),
            ] {
                let (x, y) = (
                    db(band(&parts[0], lo, hi, a, b)),
                    db(band(&parts[1], lo, hi, a, b)),
                );
                print!(" | {lo:.0}: bow {x:.0} band {y:.0} ({:+.0})", x - y);
            }
            println!();
        }
        let last = p
            .score
            .chart
            .sections
            .iter()
            .rfind(|s| s.name.starts_with("full"))
            .unwrap();
        let bars = (last.span.to().to_f64() - last.span.from().to_f64()).round() as usize;
        for k in 0..bars {
            let at =
                |q: f64| (secs(last.span.from().to_f64() + q) * f64::from(RATE as f32)) as usize;
            let (a, b) = (at(k as f64), at(k as f64 + 1.0));
            print!("  BAR {:<3}", last.span.from().to_f64() as usize + k + 1);
            for (lo, hi) in [
                (125.0, 250.0),
                (250.0, 500.0),
                (500.0, 1000.0),
                (1000.0, 2000.0),
            ] {
                let (x, y) = (
                    db(band(&parts[0], lo, hi, a, b)),
                    db(band(&parts[1], lo, hi, a, b)),
                );
                print!(" {:+.0}", x - y);
            }
            println!();
        }
    }
    Ok(())
}
