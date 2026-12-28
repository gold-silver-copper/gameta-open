//! Scratch: atmospheric 21's last storm, each player alone: who whistles at 1.7 to 2.3 kHz.
use compose::pattern::{lower::RATE, measure};
use compose::vau::{self, Sound};

fn fft(re: &mut [f64], im: &mut [f64]) {
    let n = re.len();
    let mut j = 0;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j |= bit;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }
    let mut len = 2;
    while len <= n {
        let a = -std::f64::consts::TAU / len as f64;
        for i in (0..n).step_by(len) {
            for k in 0..len / 2 {
                let (c, s) = ((a * k as f64).cos(), (a * k as f64).sin());
                let (p, q) = (i + k, i + k + len / 2);
                let (x, y) = (re[q] * c - im[q] * s, re[q] * s + im[q] * c);
                (re[q], im[q]) = (re[p] - x, im[p] - y);
                re[p] += x;
                im[p] += y;
            }
        }
        len <<= 1;
    }
}

/// The strongest line from 1.7 to 2.3 kHz about `t` (Hz, dB), and how much of it is in
/// the middle (dB, middle over side).
fn line(audio: &[f32], t: f64) -> (f64, f64, f64) {
    const N: usize = 16_384;
    let from = ((t * f64::from(RATE)) as usize).saturating_sub(N / 2);
    let of = |sign: f64| -> Vec<f64> {
        let mut re: Vec<f64> = (0..N)
            .map(|k| {
                let at =
                    |c: usize| f64::from(audio.get(2 * (from + k) + c).copied().unwrap_or(0.0));
                let win = 0.5 - 0.5 * (std::f64::consts::TAU * k as f64 / N as f64).cos();
                0.5 * win * (at(0) + sign * at(1))
            })
            .collect();
        let mut im = vec![0.0; N];
        fft(&mut re, &mut im);
        (0..N / 2)
            .map(|k| (re[k] * re[k] + im[k] * im[k]) / (N * N) as f64)
            .collect()
    };
    let (mid, side) = (of(1.0), of(-1.0));
    let bin = f64::from(RATE) / N as f64;
    let k = ((1700.0 / bin) as usize..(2300.0 / bin) as usize)
        .max_by(|a, b| (mid[*a] + side[*a]).total_cmp(&(mid[*b] + side[*b])))
        .unwrap();
    let db = |x: f64| 10.0 * x.max(1e-14).log10();
    (
        k as f64 * bin,
        db(mid[k] + side[k]),
        db(mid[k]) - db(side[k]),
    )
}

fn main() -> Result<(), String> {
    let p = vau::styled("black metal", "depressive", 16)?;
    let from = p.page.find("(players").unwrap();
    let words: Vec<&str> = p
        .page
        .split(|c: char| c.is_whitespace() || "()".contains(c))
        .filter(|w| !w.is_empty())
        .collect();
    let hired: Vec<String> = words
        .windows(2)
        .filter(|w| w[0].starts_with("sound-of-") && !["level", "pan"].contains(&w[1]))
        .map(|w| format!("{}={}", &w[0][9..], w[1]))
        .collect();
    println!("@P {hired:?}");
    let place = |page: &str, w: &str| -> Option<(usize, usize)> {
        let at = from + page[from..].find(&format!("({w} "))?;
        let l = at + page[at..].find("(level ")?;
        Some((l, l + page[l..].find(')')?))
    };
    let there: Vec<&str> = [
        "drums", "guitars", "wall", "mate", "bass", "bow", "upper", "held",
    ]
    .into_iter()
    .filter(|w| place(&p.page, w).is_some())
    .collect();
    for solo in ["all"].into_iter().chain(there.iter().copied()) {
        let mut page = p.page.clone();
        for w in there.iter().filter(|w| solo != "all" && **w != solo) {
            let (a, b) = place(&page, w).unwrap();
            page.replace_range(a..=b, "(level -60)");
        }
        let (score, _) = vau::score("page", &page, vau::shelf)?;
        let audio = measure::render(&score, 0.0).map_err(|e| e.0)?;
        let bar = 240.0 / f64::from(score.chart.bpm.get());
        let storm = score
            .chart
            .sections
            .iter()
            .rfind(|s| s.name.starts_with("full"))
            .unwrap();
        let (a, b) = (
            storm.span.from().to_f64() * bar,
            storm.span.to().to_f64() * bar,
        );
        let mut all: Vec<(f64, f64, f64, f64)> = Vec::new();
        let mut t = a + 0.3;
        while t < b - 0.3 {
            let l = line(&audio, t);
            all.push((l.1, l.0, l.2, t - a));
            t += 0.25;
        }
        all.sort_by(|x, y| y.0.total_cmp(&x.0));
        let notes: std::collections::BTreeSet<i32> = (p.beats.iter())
            .filter(|x| {
                x.who == solo
                    && x.at >= storm.span.from().to_f64()
                    && x.at < storm.span.to().to_f64()
            })
            .filter_map(|x| match x.what {
                Sound::Note(m) => Some(m as i32),
                _ => None,
            })
            .collect();
        let top: Vec<String> = all
            .iter()
            .take(8)
            .map(|x| format!("{:.0} Hz {:.0} dB at {:.1} s", x.1, x.0, x.3))
            .collect();
        println!(
            "@W {solo}: middle {:.1} dB, a tenth over {:.1} | {} | plays {notes:?}",
            all[all.len() / 2].0,
            all[all.len() / 10].0,
            top.join(", ")
        );
    }
    Ok(())
}
