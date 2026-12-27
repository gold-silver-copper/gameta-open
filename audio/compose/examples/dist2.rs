//! Bench only (never merged): the six kinds of a bowed row as wholes: how far
//! each is from every other, in tune or not, slipping or not, and its level.
use dsp::cello::{Ask, Cellist, Size, Turns};

const RATE: f32 = 88_200.0;
const BANDS: usize = 24;

type Kind = (&'static str, &'static [(&'static str, f32, f32)]);
/// A first draft of what a row offers; its ends are what is measured.
const KINDS: &[Kind] = &[
    ("old-dark", &[("box", 0.35, 0.5), ("age", 0.5, 0.9), ("bridge", -0.6, -0.3)]),
    ("small-bright", &[("box", -0.5, -0.35), ("age", -0.1, 0.0), ("bridge", 0.4, 0.8)]),
    ("big-open", &[("box", 0.25, 0.4), ("age", -0.1, 0.0), ("bridge", 0.5, 0.8)]),
    ("worn-as-was", &[("box", -0.4, -0.25), ("age", 0.6, 1.0), ("bridge", -0.3, 0.0)]),
    ("glassy", &[("box", -0.12, 0.0), ("bow-place", 0.3, 0.6), ("bridge", 0.3, 0.6), ("wood", 0.6, 1.2)]),
    ("veiled", &[("box", 0.05, 0.18), ("bridge", -1.0, -0.7), ("wood", -1.2, -0.6)]),
    ("worn-dark-dry", &[("box", -0.4, -0.25), ("age", 0.6, 1.0), ("bridge", -1.0, -0.7), ("wood", -1.2, -0.6)]),
    ("worn-dry", &[("box", -0.4, -0.25), ("age", 0.6, 1.0), ("bridge", -0.3, 0.0), ("wood", -1.2, -0.6)]),
    ("glassy-dry", &[("box", -0.12, 0.0), ("bow-place", 0.3, 0.6), ("bridge", 0.3, 0.6), ("wood", -0.8, -0.4)]),
    ("glassy-dry-nearer", &[("box", -0.12, 0.0), ("bow-place", 0.5, 0.8), ("bridge", 0.3, 0.6), ("wood", -0.8, -0.4)]),
    ("glassy-drier", &[("box", -0.12, 0.0), ("bow-place", 0.4, 0.7), ("bridge", 0.4, 0.7), ("wood", -1.2, -0.8)]),
    ("worn-half", &[("box", -0.4, -0.25), ("age", 0.6, 1.0), ("bridge", -0.6, -0.4), ("wood", -1.2, -0.6)]),
];

fn turned(kind: &Kind, end: usize) -> Turns {
    let mut t = Turns::default();
    for (word, from, to) in kind.1 {
        let x = [*from, *to][end];
        match *word {
            "box" => t.body[0] = x,
            "bridge" => t.body[1] = x,
            "wood" => t.body[2] = x,
            "age" => t.age = vec![(0.0, x)],
            "bow-place" => t.place = vec![(0.0, x)],
            _ => panic!("{word}"),
        }
    }
    t
}

struct Heard {
    bands: [f32; BANDS],
    level: f32,
    off: Vec<f32>,
    twice: f32,
}

fn play(size: &Size, turns: &Turns) -> Heard {
    let (mut power, mut off, mut twice, mut n) = ([1e-20f64; BANDS], Vec::new(), 0.0, 0.0);
    let ups = [(0usize, 2.0f32), (1, 0.0), (1, 5.0), (2, 2.0), (2, 7.0), (3, 0.0), (3, 5.0), (3, 12.0)];
    for (seed, loud) in [(1u32, -2.0f32), (2, -8.0), (4, 1.0)] {
        let asks: Vec<Ask> = (ups.iter().enumerate())
            .map(|(k, (s, up))| Ask { loud, vibrato: 0.7, ..Ask::new(0.1 + 0.9 * k as f64, if k % 2 == 0 { 0.9 } else { 0.8 }, size.midi(*s) + up) })
            .collect();
        let mut p = Cellist::planned(size, RATE, seed, &asks, size.ear, turns);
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
    let sizes = [Size::VIOLIN];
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
                let plain = play(&size, &Turns::default());
                say("plain 0", &plain, &plain);
                let mut all = vec![("plain", 0, plain)];
                for kind in KINDS {
                    for end in 0..2 {
                        let h = play(&size, &turned(kind, end));
                        say(&format!("{} {end}", kind.0), &h, &all[0].2);
                        all.push((kind.0, end, h));
                    }
                }
                for (k, a) in all.iter().enumerate() {
                    for b in &all[k + 1..] {
                        let heard: Vec<f32> = (a.2.bands.iter().zip(&b.2.bands)).filter(|(x, y)| x.max(**y) > -45.0).map(|(x, y)| (x - y).powi(2)).collect();
                        println!("PAIR {i}-{} {} {} {} {} {:.2}", size.name, a.0, a.1, b.0, b.1, (heard.iter().sum::<f32>() / heard.len().max(1) as f32).sqrt());
                    }
                }
            });
        }
    });
}
