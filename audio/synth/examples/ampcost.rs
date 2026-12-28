//! Scratch: what an amp and cab cost, part by part, and what two sides at once would.
use dsp::{Biquad, Cab, Mode, OnePole, Part, Resampler};
use std::hint::black_box;
use std::time::Instant;

const RATE: f32 = 44_100.0;
const HIGH: f32 = 4.0 * RATE;
const TINY: f32 = 1e-15;
const SECONDS: usize = 6;

fn soft(x: f32) -> f32 {
    let x = x.clamp(-3.0, 3.0);
    let bend = if x.abs() < 1e-9 { 0.0 } else { x };
    x * (27.0 + bend * bend) / (27.0 + 9.0 * bend * bend)
}
fn triode(u: f32) -> f32 {
    let u = u.clamp(-1e4, 1e4);
    if u >= 0.0 {
        u / (1.0 + u * u).sqrt()
    } else {
        1.6 * soft(u / 1.6)
    }
}
const MADE: [(f32, f32); 3] = [(1.0, -0.3), (4.0, -0.5), (2.5, -0.2)];

#[derive(Clone, Copy)]
struct Stage<const STORED: bool> {
    gain: f32,
    bias: f32,
    rest: f32,
    shift: f32,
    charge: f32,
    settle: f32,
    couple: OnePole,
    miller: OnePole,
}
impl<const STORED: bool> Stage<STORED> {
    fn all() -> [Self; 3] {
        MADE.map(|(gain, bias)| Stage {
            gain,
            bias: black_box(bias),
            rest: triode(bias),
            shift: 0.0,
            charge: 1.0 / (0.01 * HIGH),
            settle: (-1.0 / (0.03 * HIGH)).exp(),
            couple: OnePole::new(HIGH, 50.0),
            miller: OnePole::new(HIGH, 9000.0),
        })
    }
    #[inline]
    fn run(&mut self, x: f32) -> f32 {
        let u = self.gain * x + self.bias + self.shift;
        let y = triode(u) - if STORED { self.rest } else { triode(self.bias) };
        self.shift = (self.shift * self.settle - self.charge * u.max(0.0)).clamp(-0.4, 0.0);
        if self.shift.abs() < TINY {
            self.shift = 0.0;
        }
        self.couple.high(self.miller.run(y))
    }
}

type V<const L: usize> = [f32; L];
#[inline(always)]
fn map<const L: usize>(f: impl Fn(usize) -> f32) -> V<L> {
    std::array::from_fn(f)
}
struct Wide<const L: usize> {
    shift: V<L>,
    couple: V<L>,
    miller: V<L>,
}
struct WideTriodes<const L: usize> {
    s: [Wide<L>; 3],
    charge: f32,
    settle: f32,
    a: (f32, f32),
}
impl<const L: usize> WideTriodes<L> {
    fn new() -> Self {
        let a = |hz: f32| 1.0 - (-std::f32::consts::TAU * hz / HIGH).exp();
        WideTriodes {
            s: std::array::from_fn(|_| Wide {
                shift: [0.0; L],
                couple: [0.0; L],
                miller: [0.0; L],
            }),
            charge: 1.0 / (0.01 * HIGH),
            settle: (-1.0 / (0.03 * HIGH)).exp(),
            a: (a(50.0), a(9000.0)),
        }
    }
    #[inline]
    fn run(&mut self, x: V<L>) -> V<L> {
        let mut x = x;
        let (charge, settle, (ac, am)) = (self.charge, self.settle, self.a);
        for (s, (gain, bias)) in self.s.iter_mut().zip(MADE) {
            let rest = triode(bias);
            let u: V<L> = map(|k| gain * x[k] + bias + s.shift[k]);
            let c: V<L> = map(|k| u[k].clamp(-1e4, 1e4));
            let up: V<L> = map(|k| c[k] / (1.0 + c[k] * c[k]).sqrt());
            let v: V<L> = map(|k| (c[k] / 1.6).clamp(-3.0, 3.0));
            let b: V<L> = map(|k| if v[k].abs() < 1e-9 { 0.0 } else { v[k] });
            let down: V<L> =
                map(|k| 1.6 * (v[k] * (27.0 + b[k] * b[k]) / (27.0 + 9.0 * b[k] * b[k])));
            let y: V<L> = map(|k| if c[k] >= 0.0 { up[k] } else { down[k] } - rest);
            let flush = |x: f32| if x.abs() < TINY { 0.0 } else { x };
            s.shift =
                map(|k| flush((s.shift[k] * settle - charge * u[k].max(0.0)).clamp(-0.4, 0.0)));
            s.miller = map(|k| flush(s.miller[k] + am * (y[k] - s.miller[k])));
            let m = s.miller;
            s.couple = map(|k| flush(s.couple[k] + ac * (m[k] - s.couple[k])));
            x = map(|k| m[k] - s.couple[k]);
        }
        x
    }
}

/// The three stages of `T` amps on a belt: each works on what the one before it made of the
/// sample before. Two high-rate samples late, and else the same.
struct Belt<const L: usize> {
    gain: V<L>,
    bias: V<L>,
    rest: V<L>,
    held: V<L>,
    shift: V<L>,
    couple: V<L>,
    miller: V<L>,
    charge: f32,
    settle: f32,
    a: (f32, f32),
}
impl<const L: usize> Belt<L> {
    fn new() -> Self {
        let a = |hz: f32| 1.0 - (-std::f32::consts::TAU * hz / HIGH).exp();
        let made = |k: usize| MADE.get(k % 4).copied().unwrap_or((0.0, 0.0));
        Belt {
            gain: map(|k| made(k).0),
            bias: map(|k| made(k).1),
            rest: map(|k| triode(made(k).1)),
            held: [0.0; L],
            shift: [0.0; L],
            couple: [0.0; L],
            miller: [0.0; L],
            charge: 1.0 / (0.01 * HIGH),
            settle: (-1.0 / (0.03 * HIGH)).exp(),
            a: (a(50.0), a(9000.0)),
        }
    }
    /// `x`: the new sample of amp `t` in lane `4 t`; what comes out is in lane `4 t + 2`.
    #[inline]
    fn run(&mut self, x: V<L>) -> V<L> {
        let flush = |x: f32| if x.abs() < TINY { 0.0 } else { x };
        let (charge, settle, (ac, am)) = (self.charge, self.settle, self.a);
        let (gain, bias, rest, shift) = (self.gain, self.bias, self.rest, self.shift);
        let held = self.held;
        let x: V<L> = map(|k| if k % 4 == 0 { x[k] } else { held[k - 1] });
        let u: V<L> = map(|k| gain[k] * x[k] + bias[k] + shift[k]);
        let c: V<L> = map(|k| u[k].clamp(-1e4, 1e4));
        let up: V<L> = map(|k| c[k] / (1.0 + c[k] * c[k]).sqrt());
        let v: V<L> = map(|k| (c[k] / 1.6).clamp(-3.0, 3.0));
        let b: V<L> = map(|k| if v[k].abs() < 1e-9 { 0.0 } else { v[k] });
        let down: V<L> = map(|k| 1.6 * (v[k] * (27.0 + b[k] * b[k]) / (27.0 + 9.0 * b[k] * b[k])));
        let y: V<L> = map(|k| if c[k] >= 0.0 { up[k] } else { down[k] } - rest[k]);
        self.shift = map(|k| flush((shift[k] * settle - charge * u[k].max(0.0)).clamp(-0.4, 0.0)));
        let was = self.miller;
        let m: V<L> = map(|k| flush(was[k] + am * (y[k] - was[k])));
        self.miller = m;
        let was = self.couple;
        let l: V<L> = map(|k| flush(was[k] + ac * (m[k] - was[k])));
        self.couple = l;
        self.held = map(|k| m[k] - l[k]);
        self.held
    }
}

/// `L` lanes of one filter's numbers (read off its answer to an impulse would be round about: made again).
struct WideCab<const L: usize> {
    c: [[f64; 5]; 6],
    z: [[[f64; L]; 2]; 6],
}
impl<const L: usize> WideCab<L> {
    #[inline]
    fn run(&mut self, x: V<L>) -> V<L> {
        let mut x: [f64; L] = std::array::from_fn(|k| f64::from(x[k]));
        for ([b0, b1, b2, a1, a2], [z1, z2]) in self.c.iter().zip(&mut self.z) {
            let y: [f64; L] = std::array::from_fn(|k| b0 * x[k] + z1[k]);
            let n1: [f64; L] = std::array::from_fn(|k| b1 * x[k] - a1 * y[k] + z2[k]);
            let n2: [f64; L] = std::array::from_fn(|k| b2 * x[k] - a2 * y[k]);
            *z1 = std::array::from_fn(|k| {
                if n1[k].abs() + n2[k].abs() < 1e-15 {
                    0.0
                } else {
                    n1[k]
                }
            });
            *z2 = std::array::from_fn(|k| {
                if n1[k].abs() + n2[k].abs() < 1e-15 {
                    0.0
                } else {
                    n2[k]
                }
            });
            x = std::array::from_fn(|k| f64::from(y[k] as f32));
        }
        std::array::from_fn(|k| x[k] as f32)
    }
}

fn main() {
    // Chugs: eight a second, each a low string's partials dying away, a side a little late.
    let n = SECONDS * RATE as usize;
    let side = |late: usize, off: f32| -> Vec<f32> {
        (0..n)
            .map(|i| {
                let t = ((i + n - late) % (RATE as usize / 8)) as f32 / RATE;
                let w = std::f32::consts::TAU * 41.2 * off * (i as f32 / RATE);
                (1..12)
                    .map(|k| (w * k as f32).sin() / k as f32)
                    .sum::<f32>()
                    * 0.25
                    * (-t * 18.0).exp()
            })
            .collect()
    };
    let (l, r) = (side(0, 1.0), side(500, 1.003));
    let voicing = synth::instruments::node::guitar::THALL
        .patch
        .voicing
        .unwrap();
    let ms = |t: Instant| t.elapsed().as_secs_f64() * 1e3 / SECONDS as f64;
    let mut best: std::collections::BTreeMap<&str, f64> = Default::default();
    let mut keep = |name: &'static str, x: f64| {
        let b = best.entry(name).or_insert(f64::MAX);
        *b = b.min(x);
    };
    let mut same = Vec::new();
    for round in 0..9 {
        let mut rigs = [
            dsp::guitar::rig(RATE, voicing),
            dsp::guitar::rig(RATE, voicing),
        ];
        let t = Instant::now();
        for (a, b) in l.iter().zip(&r) {
            black_box((rigs[0].run(*a), rigs[1].run(*b)));
        }
        keep("1 both rigs, whole", ms(t));

        let mut re = [Resampler::<4>::new(), Resampler::<4>::new()];
        let t = Instant::now();
        for (a, b) in l.iter().zip(&r) {
            for (re, x) in re.iter_mut().zip([*a, *b]) {
                let up = re.up(x);
                let mut out = 0.0;
                for (p, u) in up.into_iter().enumerate() {
                    re.push(u);
                    if p == 0 {
                        out = re.down();
                    }
                }
                black_box(out);
            }
        }
        keep("2 resamplers alone", ms(t));

        let mut cabs = [Cab::new(RATE), Cab::new(RATE)];
        let t = Instant::now();
        for (a, b) in l.iter().zip(&r) {
            black_box((cabs[0].run(*a), cabs[1].run(*b)));
        }
        keep("3 cabs alone", ms(t));

        // The triodes at four times the rate, on the input held (what they do is the same).
        macro_rules! single {
            ($stored:literal, $name:literal) => {{
                let mut s = [Stage::<$stored>::all(), Stage::<$stored>::all()];
                let mut out = Vec::with_capacity(8 * n);
                let t = Instant::now();
                for (a, b) in l.iter().zip(&r) {
                    for _ in 0..4 {
                        for (s, x) in s.iter_mut().zip([200.0 * *a, 200.0 * *b]) {
                            out.push(s.iter_mut().fold(x, |v, s| s.run(v)));
                        }
                    }
                }
                keep($name, ms(t));
                black_box(out)
            }};
        }
        let now = single!(false, "4 triodes now");
        let stored = single!(true, "5 triodes, the rest stored");
        let mut w = WideTriodes::<2>::new();
        let mut out = Vec::with_capacity(8 * n);
        let t = Instant::now();
        for (a, b) in l.iter().zip(&r) {
            for _ in 0..4 {
                out.extend(w.run([200.0 * *a, 200.0 * *b]));
            }
        }
        keep("6 triodes, both sides at once", ms(t));
        let out = black_box(out);
        let mut w4 = WideTriodes::<4>::new();
        let t = Instant::now();
        for (a, b) in l.iter().zip(&r) {
            for _ in 0..4 {
                black_box(w4.run([200.0 * *a, 200.0 * *b, 200.0 * *b, 200.0 * *a]));
            }
        }
        keep("7 triodes, four at once (twice the work of 6)", ms(t));

        let mut one = Belt::<4>::new();
        let mut late = Vec::with_capacity(4 * n);
        let t = Instant::now();
        for a in &l {
            for _ in 0..4 {
                late.push(one.run([200.0 * *a, 0.0, 0.0, 0.0])[2]);
            }
        }
        keep(
            "7a triodes of ONE amp on a belt (half the work of 4)",
            ms(t),
        );
        let late = black_box(late);
        let mut single = Stage::<false>::all();
        let t = Instant::now();
        for a in &l {
            for _ in 0..4 {
                black_box(single.iter_mut().fold(200.0 * *a, |v, s| s.run(v)));
            }
        }
        keep("7b triodes of ONE amp now", ms(t));
        let mut two = Belt::<8>::new();
        let t = Instant::now();
        for (a, b) in l.iter().zip(&r) {
            for _ in 0..4 {
                black_box(two.run([200.0 * *a, 0.0, 0.0, 0.0, 200.0 * *b, 0.0, 0.0, 0.0]));
            }
        }
        keep("7c triodes of both amps on a belt of eight", ms(t));

        // Six filters in a row, a side each, and both sides at once.
        let made: [Biquad; 6] = std::array::from_fn(|k| {
            let mut b = Biquad::new(Mode::Peak, RATE);
            b.set(&[300.0 * (k + 1) as f32, 1.0, 3.0]);
            b
        });
        let mut two = [made, made];
        let mut fo = Vec::with_capacity(2 * n);
        let t = Instant::now();
        for (a, b) in l.iter().zip(&r) {
            for (f, x) in two.iter_mut().zip([*a, *b]) {
                fo.push(f.iter_mut().fold(x, |x, f| f.run(x)));
            }
        }
        keep("8 six filters a side", ms(t));
        let mut wc = WideCab::<2> {
            c: [[1.01, -1.9, 0.92, -1.9, 0.93]; 6],
            z: [[[0.0; 2]; 2]; 6],
        };
        for (c, k) in wc.c.iter_mut().zip(0..) {
            c[0] += black_box(1e-4 * k as f64);
        }
        let t = Instant::now();
        for (a, b) in l.iter().zip(&r) {
            black_box(wc.run([*a, *b]));
        }
        keep("9 six filters, both sides at once", ms(t));
        black_box(fo);
        if round == 0 {
            let bits = |v: &[f32]| v.iter().map(|x| x.to_bits()).collect::<Vec<_>>();
            same.push(("stored", bits(&now) == bits(&stored)));
            same.push(("both sides at once", bits(&now) == bits(&out)));
            let left: Vec<f32> = now.iter().step_by(2).copied().collect();
            let off = left
                .iter()
                .zip(&late[2..])
                .filter(|(a, b)| a.to_bits() != b.to_bits())
                .count();
            println!(
                "BELT differs in {off} of {} samples, two late",
                left.len() - 2
            );
        }
    }
    for (k, v) in &best {
        println!("COST {k}: {v:.2} ms a second of sound");
    }
    println!("SAME {same:?}");
    if let Ok(c) = std::fs::read_to_string("/proc/cpuinfo") {
        println!(
            "CPU {}",
            c.lines()
                .find(|l| l.starts_with("model name"))
                .unwrap_or("?")
        );
    }
}
