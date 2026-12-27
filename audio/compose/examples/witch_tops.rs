//! Scratch: each player of a song by himself: how much of the low, the rest, the sides.
use compose::pattern::measure;
use compose::vau;
fn main() {
    let rate = compose::pattern::lower::RATE as f32;
    let a: Vec<String> = std::env::args().skip(1).collect();
    for x in a.chunks_exact(2) {
        let page = vau::page_as("witch house", &x[0], x[1].parse().unwrap()).unwrap();
        for who in [
            "all", "drums", "clap", "low808", "growl", "lead", "upper", "held",
        ] {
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
                                out.push_str(&format!("{} (level -60))", &one[..one.len() - 1]));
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
                let (mut z, mut whole, mut top, mut n) = ([0.0f32; 4], 0.0f64, 0.0f64, 0usize);
                for f in a[at(*from)..at(*to)].chunks_exact(2) {
                    for c in 0..2 {
                        z[c] += k * (f[c] - z[c]);
                        let h = f[c] - z[c];
                        z[c + 2] += k * (h - z[c + 2]);
                        let h = h - z[c + 2];
                        whole += f64::from(f[c] * f[c]);
                        top += f64::from(h * h);
                    }
                    n += 2;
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
                    "TOP {} {} {who} {what} {from:.0} {to:.0} {:.1} {:.1}",
                    x[0],
                    x[1],
                    db(whole),
                    db(top)
                );
            }
        }
    }
}
