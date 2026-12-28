//! Scratch: whole songs of dubstep with their drops begun otherwise, as files.
//!
//! dubclips NAME STYLE N K=WAY[,K=WAY..] ..   (`-` for none; the K-th drop from 1)

use compose::pattern::lower::RATE;
use compose::pattern::measure::render;
use compose::vau;

/// Where each item of the song's list stands in the page.
fn items(page: &str) -> Vec<(usize, usize)> {
    let from = page.find("\n(song ").map_or(0, |p| p + 2);
    let (mut deep, mut since, mut out) = (0, None, Vec::new());
    let (mut text, mut remark) = (false, false);
    for (i, c) in page[from..].char_indices() {
        let i = from + i;
        if remark {
            remark = c != '\n';
            continue;
        }
        if text {
            text = c != '"';
            continue;
        }
        let ends = c.is_whitespace() || c == '(' || c == ')' || c == ';';
        if deep == 0
            && ends
            && let Some(a) = since.take()
        {
            out.push((a, i));
        }
        match c {
            ';' => remark = true,
            '"' => text = true,
            '(' => {
                if deep == 0 {
                    since = Some(i);
                }
                deep += 1;
            }
            ')' => {
                deep -= 1;
                if deep < 0 {
                    break;
                }
                if deep == 0
                    && let Some(a) = since.take()
                {
                    out.push((a, i + 1));
                }
            }
            c if deep == 0 && !c.is_whitespace() && since.is_none() => since = Some(i),
            _ => {}
        }
    }
    out
}

fn begun(page: &str, ways: &str) -> String {
    // (As it was before a page said so itself.)
    let mut plain = page.to_owned();
    for said in [" (begins ", " (joined-by (wind (just-for "] {
        while let Some(i) = plain.find(said) {
            let (mut deep, mut end) = (0, i);
            for (k, c) in plain[i..].char_indices() {
                deep += i32::from(c == '(') - i32::from(c == ')');
                if deep == 0 && k > 0 {
                    end = i + k + 1;
                    break;
                }
            }
            plain.replace_range(i..end, "");
        }
    }
    let mut plain = plain.replace("(rewrite drop)", "");
    // (A page has no players but those it names.)
    let band = plain.find("(players").expect("a band") + "(players".len();
    if ways.contains("wash-over") && !plain[band..].contains("(wind ") {
        plain.insert_str(band, " (wind noise (level -7) (room -12))");
    }
    let page = plain.as_str();
    let all = items(page);
    let said = |k: usize| &page[all[k].0..all[k].1];
    let mut page_out = page.to_owned();
    let mut put = Vec::new();
    for w in ways.split(',').filter(|w| *w != "-") {
        let (k, way) = w.split_once('=').expect("K=WAY");
        let k: usize = k.parse().expect("a drop's number");
        let drop = (0..all.len())
            .filter(|i| said(*i) == "drop")
            .nth(k - 1)
            .expect("so many drops");
        let seam = (0..drop)
            .rev()
            .take_while(|i| said(*i).starts_with('('))
            .find(|i| said(*i).starts_with("(seam "));
        put.push((all[seam.unwrap_or(drop)].0, way));
    }
    put.sort_by_key(|p| std::cmp::Reverse(p.0));
    for (at, way) in put {
        page_out.insert_str(
            at,
            &if way == "wash-over" {
                "(rewrite drop (begins wash-over) (joined-by (wind (just-for 2 (fall 2)))))\n  "
                    .into()
            } else {
                format!("(rewrite drop (begins {way}))\n  ")
            },
        );
    }
    page_out
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut failed = 0;
    for a in args.chunks(4) {
        let [name, style, n, ways] = a else {
            panic!("NAME STYLE N WAYS");
        };
        let n: u64 = n.parse().expect("a number");
        let one = || -> Result<(), String> {
            // (`now`: as its page says.)
            let page = vau::page_as("dubstep", style, n)?;
            let page = if ways == "now" {
                page
            } else {
                begun(&page, ways)
            };
            let song = vau::song("page", &page, vau::shelf).map_err(|e| e.to_string())?;
            let (score, said) = vau::play::score(&song).map_err(|e| e.0)?;
            println!(
                "SONG {name} {style} {n} {ways} bpm {}",
                score.chart.bpm.get()
            );
            for s in said {
                println!("  SAID {s}");
            }
            for s in &score.chart.sections {
                let (a, b) = (s.span.from().to_f64(), s.span.to().to_f64());
                println!("  AT {name} {} {a} {b}", s.name.replace(' ', "-"));
            }
            let audio = render(&score, 5.0).map_err(|e| e.0)?;
            let lufs = f64::from(dsp::measure::loudness(&audio, RATE as f32));
            println!("  LOUD {name} {lufs:.2}");
            // (As loud as the station plays it: every one by the same number.)
            let gain = 10f32.powf(-6.0 / 20.0);
            let audio: Vec<f32> = audio.iter().map(|x| x * gain).collect();
            let out = format!("{name}.wav");
            let mut w = synth::play::wav::Writer::create_new(std::path::Path::new(&out))
                .map_err(|e| e.to_string())?;
            w.push(&audio)
                .and_then(|()| w.finish())
                .map_err(|e| e.to_string())
        };
        if let Err(e) = one() {
            println!("REFUSED {name}: {e}");
            failed += 1;
        }
    }
    println!("{failed} refused");
}
