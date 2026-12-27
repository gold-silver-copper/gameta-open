//! Scratch: whole songs of dubstep's styles to files, equally loud, and what the
//! master's clip and limiter take from each hard scene.
//!
//! dubrender SUFFIX STYLE N.. [STYLE N..]..   (SUFFIX `-` for none)
//! dubrender next START MANY FROM   (as the station's Next goes on from START; from the FROMth)

use compose::pattern::lower::RATE;
use compose::pattern::measure::{frame, loudness, render};
use compose::vau;

const TARGET: f64 = -18.0;

fn power(x: &[f32]) -> f64 {
    x.iter().map(|v| f64::from(*v) * f64::from(*v)).sum::<f64>()
}

fn one(style: &str, n: u64, before: &str, suffix: &str) -> Result<(), String> {
    // (`808-blown` as sub, whoever it is: SUFFIX `-blown`.)
    let mut page = vau::page_as("dubstep", style, n)?;
    if suffix == "-blown" {
        for sub in [
            "long-808",
            "808-screw",
            "808-spinz",
            "808-zay",
            "808-glide",
            "808-bass",
        ] {
            page = page.replace(
                &format!("(phrase sound-of-sub ({sub} "),
                "(phrase sound-of-sub (808-blown ",
            );
        }
        assert!(page.contains("(808-blown "), "{page}");
    }
    let song = vau::song("page", &page, vau::shelf).map_err(|e| e.to_string())?;
    let (score, said) = vau::play::score(&song).map_err(|e| e.0)?;
    for s in said {
        println!("  {s}");
    }
    let rate = RATE as f32;
    let bpm = score.chart.bpm.get();
    let audio = render(&score, 5.0).map_err(|e| e.0)?;
    // (The same, so far under both that neither the clip nor the limiter moves.)
    let mut under = score.clone();
    under.chart.desk.master.makeup_db -= 12.0;
    under.chart.desk.master.drive = 0.0;
    let free = render(&under, 5.0).map_err(|e| e.0)?;
    let own = f64::from(dsp::measure::loudness(&audio, rate));
    let peak = 20.0 * dsp::measure::true_peak(&audio).max(1e-9).log10();
    println!("SONG {style} {n}: {own:.1} LUFS, {peak:.1} dBTP, bpm {bpm}");
    let step = (rate / 20.0) as usize * 2;
    for s in &score.chart.sections {
        let (a, b) = (s.span.from().to_f64(), s.span.to().to_f64());
        let bars = (a, b);
        let lost = loudness(&free, rate, bpm, bars) + 12.0 - loudness(&audio, rate, bpm, bars);
        let (a, b) = (2 * frame(a, bpm, rate), 2 * frame(b, bpm, rate));
        let both = audio[a..b.min(audio.len())].chunks(step);
        let both = both.zip(free[a..b.min(free.len())].chunks(step));
        let mut each: Vec<f64> = both
            .filter(|(x, _)| power(x) / x.len() as f64 > 1e-5)
            .map(|(x, y)| 10.0 * (power(y) / power(x)).log10() + 12.0)
            .collect();
        each.sort_by(f64::total_cmp);
        let at = |p: f64| {
            each.get((p * each.len() as f64) as usize)
                .copied()
                .unwrap_or(0.0)
        };
        println!(
            "  {:<9} {:>4}..{:<4} {:>6.1} LUFS  taken {lost:>4.1} dB, half the time over {:.1}, a twentieth over {:.1}, most {:.1}",
            s.name,
            bars.0,
            bars.1,
            loudness(&audio, rate, bpm, bars),
            at(0.5),
            at(0.95),
            each.last().unwrap_or(&0.0)
        );
    }
    let gain = 10f64.powf((TARGET - own) / 20.0) as f32;
    let audio: Vec<f32> = audio.iter().map(|x| x * gain).collect();
    let out = format!("{before}dubstep-{style}-{n}{suffix}.wav");
    let mut w = synth::play::wav::Writer::create_new(std::path::Path::new(&out))
        .map_err(|e| e.to_string())?;
    w.push(&audio)
        .and_then(|()| w.finish())
        .map_err(|e| e.to_string())
}

/// What a song is, by its music alone, and its page on one line.
fn print(name: &str, score: &compose::pattern::score::Score, page: &str) {
    use std::hash::{Hash, Hasher};
    let mut h = std::hash::DefaultHasher::new();
    format!("{score:?}").hash(&mut h);
    let page = page.split_whitespace().collect::<Vec<_>>().join(" ");
    println!("PRINT {name} {:016x} {page}", h.finish());
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    for style in ["brostep", "riddim", "tearout", "colorbass", "deep"] {
        for n in 93040..93080 {
            let p = vau::styled("dubstep", style, n).unwrap();
            print(&format!("{style} {n}"), &p.score, &p.page);
        }
    }
    for n in 0..60 {
        let p = vau::piece("dubstep", n).unwrap();
        print(&format!("law {n}"), &p.score, &p.page);
    }
    let (suffix, songs) = args.split_first().expect("dubrender SUFFIX STYLE N..");
    if suffix == "next" {
        // (`Station::next`: the first of the numbers after it in another style.)
        let [start, many, from] =
            [0, 1, 2].map(|k| songs[k].parse::<u64>().expect("next START MANY FROM"));
        let style = |n: u64| vau::style("dubstep", n).expect("a style");
        let (mut n, mut refused) = (start, 0);
        for k in 1..=many {
            let own = style(n);
            if k >= from
                && let Err(e) = one(&own, n, &format!("next-{k:02}-"), "")
            {
                println!("REFUSED {own} {n}: {e}");
                refused += 1;
            }
            n = (n + 1..=n + 12).find(|m| style(*m) != own).unwrap_or(n + 1);
        }
        assert_eq!(refused, 0, "songs refused");
        return;
    }
    let suffix = if suffix == "-" { "" } else { suffix };
    let (mut style, mut refused) = ("", 0);
    for w in songs {
        match w.parse::<u64>() {
            Ok(n) => {
                if let Err(e) = one(style, n, "", suffix) {
                    println!("REFUSED {style} {n}: {e}");
                    refused += 1;
                }
            }
            Err(_) => style = w,
        }
    }
    assert_eq!(refused, 0, "songs refused");
}
