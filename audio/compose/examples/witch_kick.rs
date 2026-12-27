//! Scratch: each player of a song by himself: how much of the low, the rest, the sides.
use compose::pattern::measure;
use compose::vau;
fn main() {
    let rate = compose::pattern::lower::RATE as f32;
    let a: Vec<String> = std::env::args().skip(1).collect();
    for x in a.chunks_exact(2) {
        let page = vau::page_as("witch house", &x[0], x[1].parse().unwrap()).unwrap();
        let line = page
            .lines()
            .find(|l| l.contains("(phrase toms (grid"))
            .unwrap()
            .to_owned();
        let whole = page.clone();
        let edits: Vec<(&str, String)> = vec![
            ("asis", whole.clone()),
            (
                "kick",
                whole.replace(&line, "(phrase toms (grid (kick blow)))"),
            ),
            (
                "toms",
                whole.replace(&line, &line.replace("(kick blow) ", "")),
            ),
            (
                "tom3",
                whole.replace(&line, "(phrase toms (grid (tom3 wheel)))"),
            ),
            ("undriven", tuned(&whole, "drive", "3")),
            ("tomsup", tuned(&whole, "toms-tune", "2")),
            ("short", tuned(&whole, "ring", "0.5")),
        ];
        for (what_edit, page) in edits {
            let who = "drums";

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
            let one = |f: f32| 1.0 - (-std::f32::consts::TAU * f / rate).exp();
            let (ka, kb, kc) = (one(90.0), one(250.0), one(2500.0));
            for (what, quiet) in [("breaks", true), ("drops", false)] {
                let mut z = [0.0f32; 6];
                let (mut low, mut mid, mut n) = (0.0f64, 0.0f64, 0usize);
                for ((is_quiet, from, to), is_full) in there.iter().zip(&full) {
                    if !(quiet && *is_quiet || !quiet && *is_full) {
                        continue;
                    }
                    let at = |t: f64| ((t * f64::from(rate)) as usize * 2).min(a.len());
                    for f in a[at(*from)..at(*to)].chunks_exact(2) {
                        let m = (f[0] + f[1]) / 2.0;
                        let mut out = [0.0; 3];
                        for (i, k) in [ka, kb, kc].into_iter().enumerate() {
                            z[2 * i] += k * (m - z[2 * i]);
                            z[2 * i + 1] += k * (z[2 * i] - z[2 * i + 1]);
                            out[i] = z[2 * i + 1];
                        }
                        low += f64::from(out[0] * out[0]);
                        mid += f64::from((out[2] - out[1]) * (out[2] - out[1]));
                        n += 1;
                    }
                }
                let db = |x: f64| 10.0 * (x / n.max(1) as f64).max(1e-12).log10();
                println!(
                    "PART {} {} {what_edit} {what} low {:.1} mid {:.1} over {:.1}",
                    x[0],
                    x[1],
                    db(low),
                    db(mid),
                    db(low) - db(mid)
                );
            }
        }
    }
}

/// The drums' own sound with one of its words set to something else.
fn tuned(page: &str, word: &str, to: &str) -> String {
    let at = page.find("(phrase sound-of-drums").unwrap();
    let end = at + 7 + page[at + 7..].find("(phrase ").unwrap();
    let key = format!("({word} ");
    let i = at + page[at..end].find(&key).unwrap() + key.len();
    let j = i + page[i..].find(')').unwrap();
    format!("{}{to}{}", &page[..i], &page[j..])
}
