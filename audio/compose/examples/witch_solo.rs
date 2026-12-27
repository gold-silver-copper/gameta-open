//! Scratch: each player of a song by himself: how much of the low, the rest, the sides.
use compose::pattern::measure;
use compose::vau;
fn main() {
    let rate = compose::pattern::lower::RATE as f32;
    let a: Vec<String> = std::env::args().skip(1).collect();
    for x in a.chunks_exact(2) {
        let page = vau::page_as("witch house", &x[0], x[1].parse().unwrap()).unwrap();
        for who in [
            "drums", "clap", "hats", "deck", "low808", "growl", "lead", "upper", "alto", "held",
            "organ", "bells",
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
                            if name == who {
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
            if !page[at..end].contains(&format!("({who} ")) {
                continue;
            }
            let mine = format!("{}(players {out}{}", &page[..at], &page[end..])
                .replace("(press 0 0.1)", "(press 0 0)");
            let made = vau::song("page", &mine, vau::shelf)
                .map_err(|e| e.to_string())
                .and_then(|s| vau::play::score(&s).map_err(|e| e.0))
                .and_then(|s| measure::render(&s.0, 0.0).map_err(|e| e.0));
            let a = match made {
                Ok(a) => a,
                Err(e) => {
                    println!("SOLO {} {} {who} refused {e}", x[0], x[1]);
                    continue;
                }
            };
            let k = 1.0 - (-std::f32::consts::TAU * 90.0 / rate).exp();
            let (mut z, mut y, mut low, mut mid, mut side) =
                (0.0f32, 0.0f32, 0.0f64, 0.0f64, 0.0f64);
            for f in a.chunks_exact(2) {
                let (m, s) = ((f[0] + f[1]) / 2.0, (f[0] - f[1]) / 2.0);
                z += k * (m - z);
                y += k * (z - y);
                low += f64::from(y * y);
                mid += f64::from((m - y) * (m - y));
                side += f64::from(s * s);
            }
            let db = |x: f64| 10.0 * (2.0 * x / a.len() as f64).max(1e-12).log10();
            println!(
                "SOLO {} {} {who} low {:.1} rest {:.1} sides {:.1}",
                x[0],
                x[1],
                db(low),
                db(mid),
                db(side)
            );
        }
    }
}
