//! Scratch: each player of a song by himself: how much of the low, the rest, the sides.
use compose::pattern::measure;
use compose::vau;
fn main() {
    let rate = compose::pattern::lower::RATE as f32;
    let a: Vec<String> = std::env::args().skip(1).collect();
    for x in a.chunks_exact(2) {
        let page = vau::page_as("witch house", &x[0], x[1].parse().unwrap()).unwrap();
        for (edit, edited) in [
            ("asis", page.clone()),
            ("driven", tuned(&page, "drive", true)),
            ("shallow", tuned(&page, "deep", false)),
            ("both", tuned(&tuned(&page, "drive", true), "deep", false)),
        ] {
            let page = edited;
            for who in ["all", "low808"] {
                // (Everybody else is taken down to nothing.)
                let at = page.find("(players").unwrap();
                let mut out = String::new();
                let mut deep = 0;
                let mut name = String::new();
                let mut k = at;
                let b = page.as_bytes();
                let mut start = 0;
                let mut end = at;
                while k < page.len() {
                    match b[k] {
                        b'(' => {
                            deep += 1;
                            if deep == 2 {
                                start = k;
                                name = page[k + 1..].split_whitespace().next().unwrap().to_owned();
                            }
                        }
                        b')' => {
                            deep -= 1;
                            if deep == 1 {
                                let one = &page[start..=k];
                                if name == who || who == "all" {
                                    out.push_str(one);
                                } else if let Some(i) = one.find("(level ") {
                                    let mut d = 0;
                                    let j = i + one[i..]
                                        .find(|c: char| {
                                            d += i32::from(c == '(') - i32::from(c == ')');
                                            d == 0
                                        })
                                        .unwrap();
                                    out.push_str(&format!("{}(level -60{}", &one[..i], &one[j..]));
                                } else {
                                    out.push_str(&format!(
                                        "{} (level -60))",
                                        &one[..one.len() - 1]
                                    ));
                                }
                                out.push(' ');
                            }
                            if deep == 0 {
                                end = k;
                                break;
                            }
                        }
                        _ => {}
                    }
                    k += 1;
                }
                if who != "all" && !page[at..end].contains(&format!("({who} ")) {
                    continue;
                }
                let mine = format!("{}(players {out}{}", &page[..at], &page[end..])
                    .replace("(press 0 0.1)", "(press 0 0)");
                let made = vau::song("page", &mine, vau::shelf)
                    .map_err(|e| e.to_string())
                    .and_then(|s| vau::play::score(&s).map_err(|e| e.0))
                    .and_then(|s| {
                        let bar = 240.0 / s.0.chart.bpm.get();
                        let there: Vec<(bool, f64, f64)> =
                            s.0.chart
                                .sections
                                .iter()
                                .map(|x| {
                                    (
                                        matches!(x.name.split(' ').next(), Some("still" | "quiet")),
                                        x.span.from().to_f64() * bar,
                                        x.span.to().to_f64() * bar,
                                    )
                                })
                                .filter(|_| true)
                                .collect();
                        let full: Vec<bool> =
                            s.0.chart
                                .sections
                                .iter()
                                .map(|x| x.name.starts_with("full"))
                                .collect();
                        measure::render(&s.0, 0.0)
                            .map(|a| (a, there, full))
                            .map_err(|e| e.0)
                    });
                let (a, there, full) = match made {
                    Ok(a) => a,
                    Err(e) => {
                        println!("SOLO {} {} {who} refused {e}", x[0], x[1]);
                        continue;
                    }
                };
                // How loud each section is, and how loud over 2 kHz (12 dB an octave), both sides.
                let k = 1.0 - (-std::f32::consts::TAU * 2000.0 / rate).exp();
                for (i, (is_quiet, from, to)) in there.iter().enumerate() {
                    let at = |t: f64| ((t * f64::from(rate)) as usize * 2).min(a.len());
                    let one = |f: f32| 1.0 - (-std::f32::consts::TAU * f / rate).exp();
                    let (ka, kb, kc) = (one(90.0), one(250.0), one(2500.0));
                    let (mut z, mut y, mut n) = ([0.0f32; 4], [0.0f32; 6], 0usize);
                    let (mut whole, mut top, mut low, mut mid, mut side) =
                        (0.0f64, 0.0f64, 0.0f64, 0.0f64, 0.0f64);
                    for f in a[at(*from)..at(*to)].chunks_exact(2) {
                        for c in 0..2 {
                            z[c] += k * (f[c] - z[c]);
                            let h = f[c] - z[c];
                            z[c + 2] += k * (h - z[c + 2]);
                            let h = h - z[c + 2];
                            whole += f64::from(f[c] * f[c]) / 2.0;
                            top += f64::from(h * h) / 2.0;
                        }
                        let (m, d) = ((f[0] + f[1]) / 2.0, (f[0] - f[1]) / 2.0);
                        let mut out = [0.0; 3];
                        for (i, k) in [ka, kb, kc].into_iter().enumerate() {
                            y[2 * i] += k * (m - y[2 * i]);
                            y[2 * i + 1] += k * (y[2 * i] - y[2 * i + 1]);
                            out[i] = y[2 * i + 1];
                        }
                        low += f64::from(out[0] * out[0]);
                        mid += f64::from((out[2] - out[1]) * (out[2] - out[1]));
                        side += f64::from(d * d);
                        n += 1;
                    }
                    let db = |x: f64| 10.0 * (x / n.max(1) as f64).max(1e-12).log10();
                    let what = if full[i] {
                        "drop"
                    } else if *is_quiet {
                        "break"
                    } else {
                        "other"
                    };
                    println!(
                        "VAR {} {} {edit} {who} {what} {from:.0} {to:.0} {:.1} {:.1} {:.1} {:.1} {:.1}",
                        x[0],
                        x[1],
                        db(whole),
                        db(top),
                        db(low),
                        db(mid),
                        db(side)
                    );
                }
            }
        }
    }
}
/// The 808's own sound with one of its words brought back to nothing where it is under
/// it (`low`), or over it.
fn tuned(page: &str, word: &str, low: bool) -> String {
    let Some(at) = page.find("(phrase sound-of-low808") else {
        return page.to_owned();
    };
    let end = at + 7 + page[at + 7..].find("(phrase ").unwrap();
    let key = format!("({word} ");
    let Some(i) = page[at..end].find(&key).map(|i| at + i + key.len()) else {
        return page.to_owned();
    };
    let j = i + page[i..].find(')').unwrap();
    let is: f32 = page[i..j].parse().unwrap();
    let to = if low { is.max(0.0) } else { is.min(0.0) };
    format!("{}{to:.2}{}", &page[..i], &page[j..])
}
