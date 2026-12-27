//! Bench only (never merged): how far each property of a bowed instrument and
//! its player may be turned: how different it sounds, whether it stays in tune
//! by the ear tables, slips, or changes its level.
use dsp::cello::{Ask, Cellist, Size};

const RATE: f32 = 88_200.0;
const BANDS: usize = 24;

fn boxed(s: &mut Size, k: f64) {
    let b = &mut s.body;
    for m in &mut b.signature {
        m.0 *= k;
    }
    for x in [&mut b.from, &mut b.apart, &mut b.many, &mut b.bridge, &mut b.large, &mut b.lobed] {
        *x *= k;
    }
    b.to = (b.to * k).min(18_000.0);
}

type Turn = (&'static str, &'static [f32], fn(&mut Size, f32));
const TURNS: &[Turn] = &[
    ("box", &[0.75, 0.85, 0.93, 1.07, 1.18, 1.35], |s, x| boxed(s, f64::from(1.0 / x))),
    ("wood", &[0.4, 0.6, 1.6, 2.5], |s, x| s.body.sharp = (s.body.sharp.0 * f64::from(x), s.body.sharp.1 * f64::from(x))),
    ("bridge", &[0.5, 0.7, 1.4, 2.0], |s, x| s.body.bridge *= f64::from(x)),
    ("strings", &[0.35, 0.55, 0.75, 1.4, 2.0], |s, x| s.strings.iter_mut().for_each(|t| t.top *= x)),
    ("place", &[0.6, 0.75, 1.3, 1.6], |s, x| s.player.place *= x),
    ("weight", &[0.6, 0.75, 1.3, 1.7], |s, x| s.player.weight *= x),
    ("hair", &[0.4, 0.7, 1.6], |s, x| s.player.flat *= x),
    ("lets", &[0.4, 0.7, 1.6, 2.5], |s, x| s.player.lets *= x),
    ("bite", &[0.7, 1.4, 1.9], |s, x| s.player.bite *= x),
    ("wide", &[0.0, 0.5, 1.6, 2.4], |s, x| s.player.wide *= x),
    ("rock", &[0.7, 0.85, 1.2, 1.4], |s, x| s.player.rock *= x),
    ("wander", &[0.0, 2.0, 3.5], |s, x| s.player.wander *= x),
    ("scoop", &[0.3, 0.7, 1.2], |s, x| s.player.scoop = x),
];

struct Heard {
    bands: [f32; BANDS],
    level: f32,
    off: Vec<f32>,
    twice: f32,
}

fn play(size: &Size) -> Heard {
    let (mut power, mut off, mut twice, mut n) = ([1e-20f64; BANDS], Vec::new(), 0.0, 0.0);
    let ups = [(0usize, 2.0f32), (1, 0.0), (1, 5.0), (2, 2.0), (2, 7.0), (3, 0.0), (3, 5.0), (3, 12.0)];
    for (seed, loud) in [(1u32, -2.0f32), (2, -8.0), (4, 1.0)] {
        let asks: Vec<Ask> = (ups.iter().enumerate())
            .map(|(k, (s, up))| Ask { loud, vibrato: 0.7, ..Ask::new(0.1 + 0.9 * k as f64, if k % 2 == 0 { 0.9 } else { 0.8 }, size.midi(*s) + up) })
            .collect();
        let mut p = Cellist::of(size, RATE, seed, &asks);
        let lies: Vec<usize> = p.lies().iter().map(|l| usize::from(l.string)).collect();
        let frames = (7.5 * RATE) as usize;
        let (mut heard, mut pulls, mut goes) = (Vec::new(), vec![Vec::new(); asks.len()], vec![0u32; asks.len()]);
        let (mut was, mut held) = (false, 0.0f32);
        for f in 0..frames {
            heard.push(p.run()[0]);
            let t = f as f64 / f64::from(RATE);
            if let Some(k) = asks.iter().position(|a| t >= a.at + 0.4 * a.len && t < a.at + a.len - 0.05) {
                let (_, slip, pull) = p.cello().felt(lies[k]);
                pulls[k].push(pull);
                let slides = slip != 0.0;
                if slides && !was && held > 0.05 * RATE / dsp::hz(asks[k].pitch) {
                    goes[k] += 1;
                }
                held = if slides { 0.0 } else { held + 1.0 };
                was = slides;
            }
        }
        for (k, a) in asks.iter().enumerate() {
            let hz = dsp::hz(a.pitch);
            n += 1.0;
            if goes[k] as f32 * RATE / hz / pulls[k].len() as f32 > 1.35 {
                twice += 1.0;
                continue;
            }
            let x = &pulls[k];
            let like = |lag: usize| -> f32 { x.iter().zip(&x[lag..]).map(|(a, b)| a * b).sum() };
            let (lo, hi) = ((RATE / hz / 1.05) as usize, (RATE / hz * 1.05) as usize + 1);
            let best = (lo..=hi).max_by(|a, b| like(*a).total_cmp(&like(*b))).unwrap();
            let (a0, b0, c0) = (like(best - 1), like(best), like(best + 1));
            off.push(1200.0 * (RATE / (best as f32 + 0.5 * (a0 - c0) / (a0 - 2.0 * b0 + c0).min(-1e-12)) / hz).log2());
        }
        dsp::measure::spectra(&heard, 8192, 4096, |b| {
            for (k, v) in b.iter().enumerate().skip(1) {
                let hz = k as f32 * RATE / 8192.0;
                let j = ((hz / 60.0).log2() * 3.2) as i32;
                if hz >= 60.0 && (0..BANDS as i32).contains(&j) {
                    power[j as usize] += f64::from(*v);
                }
            }
        });
    }
    let all: f64 = power.iter().sum();
    Heard { bands: power.map(|p| 10.0 * (p / all).log10() as f32), level: 10.0 * all.log10() as f32, off, twice: 100.0 * twice / n }
}

fn main() {
    let sizes = [Size::VIOLIN, Size::VIOLA, Size::CELLO, Size::BASS, Size::LOW];
    std::thread::scope(|scope| {
        for (i, size) in sizes.into_iter().enumerate() {
            scope.spawn(move || {
                let say = |what: &str, h: &Heard, plain: &Heard| {
                    let far = ((h.bands.iter().zip(&plain.bands)).filter(|(a, b)| a.max(**b) > -45.0).map(|(a, b)| (a - b).powi(2)).sum::<f32>()
                        / h.bands.iter().zip(&plain.bands).filter(|(a, b)| a.max(**b) > -45.0).count().max(1) as f32).sqrt();
                    let mut o: Vec<f32> = h.off.iter().map(|c| c.abs()).collect();
                    o.sort_by(f32::total_cmp);
                    let mean = h.off.iter().sum::<f32>() / h.off.len().max(1) as f32;
                    println!("RANGE {i}-{} {what}: far {far:.1} dB, level {:+.1}, off mean {mean:+.0} p90 {:.0}, twice {:.0}%", size.name, h.level - plain.level, o.get(o.len() * 9 / 10).unwrap_or(&99.0), h.twice);
                };
                let plain = play(&size);
                say("plain 1", &plain, &plain);
                for (word, values, turn) in TURNS {
                    for x in *values {
                        let mut s = size;
                        turn(&mut s, *x);
                        say(&format!("{word} {x}"), &play(&s), &plain);
                    }
                }
            });
        }
    });
}
