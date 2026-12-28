//! Scratch: chapel's pad wide in the scenes that have drums, said by hand.
//! `hand_wide TAG KEEP N..`: both versions measured; with KEEP 1 written out, -18 LUFS.
use compose::pattern::measure;
use compose::vau;

fn whole(page: &str, at: usize) -> usize {
    let mut deep = 0;
    let (mut text, mut remark) = (false, false);
    for (k, c) in page[at..].char_indices() {
        match c {
            '\n' => remark = false,
            _ if remark => {}
            '"' => text = !text,
            _ if text => {}
            ';' => remark = true,
            '(' => deep += 1,
            ')' => {
                deep -= 1;
                if deep == 0 {
                    return at + k + 1;
                }
            }
            _ => {}
        }
    }
    page.len()
}

/// The page with the pad's width said at each scene where drums come or go.
fn by_hand(page: &str) -> (String, String) {
    let mut page = page.to_owned();
    // Its sound has to be a phrase.
    if !page.contains("(phrase sound-of-organ") {
        let players = page.find("(players").unwrap();
        let at = players + page[players..].find("(organ ").unwrap() + 7;
        let end = at + page[at..].find(' ').unwrap();
        let who = page[at..end].to_owned();
        page.replace_range(at..end, "sound-of-organ");
        let song = page.find("(song ").unwrap();
        page.insert_str(song, &format!("(phrase sound-of-organ ({who}))\n"));
    }
    let own = {
        let s = vau::song("page", &page, vau::shelf).unwrap();
        let (score, _) = vau::play::score(&s).unwrap();
        score
            .parts()
            .iter()
            .find(|p| p.0 == "organ")
            .unwrap()
            .1
            .out()
            .track
            .width
    };
    let players = page.find("(players").unwrap();
    let mut at = whole(&page, players);
    let mut out = page[..at].to_owned();
    let end = page.rfind(')').unwrap();
    let (mut wide, mut told, mut first) = (false, String::new(), true);
    let drummed = |name: &str| {
        let i = page.find(&format!("(phrase {name} ")).unwrap();
        page[i..whole(&page, i)].contains("(drums ")
    };
    while at < end {
        let rest = &page[at..end];
        let c = rest.chars().next().unwrap();
        let next = match c {
            ';' => at + rest.find('\n').unwrap_or(rest.len()),
            '(' => whole(&page, at),
            c if c.is_whitespace() => at + c.len_utf8(),
            _ => {
                at + rest
                    .find(|c: char| c.is_whitespace() || c == '(')
                    .unwrap_or(rest.len())
            }
        };
        let one = &page[at..next];
        let scene = if one.starts_with("(section ") {
            Some(one.contains("(drums "))
        } else if ["nave", "crypt-room", "toll-room"].contains(&one) {
            Some(drummed(one))
        } else {
            None
        };
        if let Some(on) = scene {
            if on != wide {
                let way = match (first, on) {
                    (true, _) => "2".to_owned(),
                    (_, true) => format!("(ramp 1 {own} 2)"),
                    (_, false) => format!("(ramp 1 2 {own})"),
                };
                out.push_str(&format!("(rewrite sound-of-organ (set wide {way})) "));
                wide = on;
            }
            told.push(if on { 'W' } else { '-' });
            first = false;
        }
        out.push_str(one);
        at = next;
    }
    out.push_str(&page[end..]);
    (out, format!("own {own} scenes {told}"))
}

/// The same, and nobody heard but the pad; no press.
fn alone(page: &str) -> String {
    let at = page.find("(players").unwrap() + 8;
    let end = whole(page, at - 8) - 1;
    let mut out = page[..at].to_owned();
    let mut k = at;
    while let Some(i) = page[k..end].find('(').map(|i| i + k) {
        let j = whole(page, i);
        let one = &page[i..j];
        out.push(' ');
        if one.starts_with("(organ ") {
            out.push_str(one);
        } else if let Some(l) = one.find("(level ") {
            out.push_str(&format!(
                "{}(level -60){}",
                &one[..l],
                &one[whole(one, l)..]
            ));
        } else {
            out.push_str(&format!("{} (level -60))", &one[..one.len() - 1]));
        }
        k = j;
    }
    out.push_str(&page[end..]);
    out.replace("(press 0 0.1)", "(press 0 0)")
}

fn main() -> Result<(), String> {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let rate = compose::pattern::lower::RATE as f32;
    for x in &a[2..] {
        let n: u64 = x.parse().unwrap();
        let page = vau::page_as("witch house", "chapel", n)?;
        let (hand, told) = by_hand(&page);
        println!("HAND {n} {told}");
        for l in hand.lines().filter(|l| l.contains("set wide")) {
            println!("LINE {n} {}", l.trim());
        }
        for (tag, text) in [("asis", &page), ("wide", &hand)] {
            for who in ["all", "organ"] {
                let text = if who == "all" {
                    text.clone()
                } else {
                    alone(text)
                };
                let song = vau::song("page", &text, vau::shelf).map_err(|e| e.to_string())?;
                let (score, _) = vau::play::score(&song).map_err(|e| e.0)?;
                let audio = measure::render(&score, 5.0).map_err(|e| e.0)?;
                let bar = 240.0 / score.chart.bpm.get();
                for s in &score.chart.sections {
                    let at = |t: f64| ((t * bar * f64::from(rate)) as usize * 2).min(audio.len());
                    let (mut m, mut d, mut c) = (0.0f64, 0.0f64, 0usize);
                    for f in
                        audio[at(s.span.from().to_f64())..at(s.span.to().to_f64())].chunks_exact(2)
                    {
                        m += f64::from((f[0] + f[1]) / 2.0).powi(2);
                        d += f64::from((f[0] - f[1]) / 2.0).powi(2);
                        c += 1;
                    }
                    let db = |x: f64| 10.0 * (x / c.max(1) as f64).max(1e-12).log10();
                    println!(
                        "SIDE {n} {tag} {who} {} {:.0} {:.2} {:.2}",
                        s.name.replace(' ', "-"),
                        s.span.from().to_f64() * bar,
                        db(m),
                        db(d)
                    );
                }
                if a[1] == "1" && who == "all" {
                    let mut cut = audio;
                    let frames = cut.len() / 2;
                    let (fade_in, fade_out) = ((0.03 * rate) as usize, (2.5 * rate) as usize);
                    for (k, f) in cut.chunks_exact_mut(2).enumerate() {
                        let g = (k as f32 / fade_in as f32).min(1.0)
                            * ((frames - k) as f32 / fade_out as f32).min(1.0);
                        f[0] *= g;
                        f[1] *= g;
                    }
                    let gain = 10f32.powf((-18.0 - dsp::measure::loudness(&cut, rate)) / 20.0);
                    for s in &mut cut {
                        *s *= gain;
                    }
                    println!("CUT {n} {tag} gain {:.2}", 20.0 * gain.log10());
                    let name = format!("chapel-{n}-{tag}.wav");
                    let mut w = synth::play::wav::Writer::create_new(std::path::Path::new(&name))
                        .map_err(|e| e.to_string())?;
                    w.push(&cut)
                        .and_then(|()| w.finish())
                        .map_err(|e| e.to_string())?;
                }
            }
        }
    }
    Ok(())
}
