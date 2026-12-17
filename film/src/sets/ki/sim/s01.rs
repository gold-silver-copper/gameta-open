//! Scene 01 (perzeptron): the Mark I Perceptron (1958), built out to the
//! whole alphabet. A projector throws a letter onto a 20 x 20 retina of
//! photocells (any of A to Z, drawn by strokes, shifted, scaled, turned
//! and thickened at random, with dust). The patch board wires each of 400
//! association units to six photocells around its own place on the retina,
//! four exciting and two inhibiting it; a unit fires when their sum reaches
//! its threshold. Twenty-six response units, one rack of 400 motor-driven
//! potentiometers each (10,400 weights), sum the units that fired; the
//! largest sum is the machine's answer. On a mistake Rosenblatt's rule
//! turns the knobs of the units that fired: up on the right letter's rack,
//! down on the wrongly chosen one. Letters come slowly, then ever faster;
//! then the machine is tested on the twenty-six clean letters, one by one,
//! its weights fixed.

/// Photocells, association units and response units (letters).
pub const CELLS: usize = 400;
pub const UNITS: usize = 400;
pub const CLASSES: usize = 26;
const FAN: usize = 6;
/// Letters shown before the test, and the share of the shot they fill.
const LETTERS: u32 = 1000;
const TRAIN: f32 = 0.64;
/// How the letters speed up (the shot's first letter takes about a second).
const SPEED: f32 = 6.0;
/// The test runs from TRAIN + a breath to DONE.
const TEST_AT: f32 = TRAIN + 0.02;
const DONE: f32 = 0.82;
const ETA: f32 = 0.05;
/// Segments a glyph has at most (in the shader's table).
pub const SEGS: usize = 10;

/// D layout (see `data`).
pub const RETINA: usize = 16;
pub const ACTIVE: usize = RETINA + CELLS;
pub const WEIGHTS: usize = ACTIVE + UNITS;
pub const TURNED: usize = WEIGHTS + CLASSES * UNITS;
pub const SIGN: usize = TURNED + CLASSES;
pub const MASK: usize = SIGN + CLASSES;
pub const LAMPS: usize = MASK + CLASSES * 20;
pub const GLYPHS: usize = LAMPS + CLASSES * 3;
#[cfg(test)]
pub const END: usize = GLYPHS + CLASSES * SEGS * 4;

/// The alphabet as strokes: polylines in a unit box, y up.
const FONT: [&[&[(f32, f32)]]; CLASSES] = [
    &[&[(0.15, 0.05), (0.5, 0.95), (0.85, 0.05)], &[(0.29, 0.4), (0.71, 0.4)]],
    &[&[(0.2, 0.05), (0.2, 0.95), (0.62, 0.95), (0.76, 0.84), (0.76, 0.62), (0.62, 0.52), (0.2, 0.52)], &[(0.62, 0.52), (0.8, 0.41), (0.8, 0.16), (0.65, 0.05), (0.2, 0.05)]],
    &[&[(0.82, 0.8), (0.65, 0.95), (0.35, 0.95), (0.18, 0.75), (0.18, 0.25), (0.35, 0.05), (0.65, 0.05), (0.82, 0.2)]],
    &[&[(0.2, 0.05), (0.2, 0.95), (0.55, 0.95), (0.8, 0.72), (0.8, 0.28), (0.55, 0.05), (0.2, 0.05)]],
    &[&[(0.8, 0.95), (0.2, 0.95), (0.2, 0.05), (0.8, 0.05)], &[(0.2, 0.5), (0.68, 0.5)]],
    &[&[(0.8, 0.95), (0.2, 0.95), (0.2, 0.05)], &[(0.2, 0.5), (0.65, 0.5)]],
    &[&[(0.82, 0.8), (0.65, 0.95), (0.35, 0.95), (0.18, 0.75), (0.18, 0.25), (0.35, 0.05), (0.65, 0.05), (0.82, 0.2), (0.82, 0.45), (0.55, 0.45)]],
    &[&[(0.2, 0.05), (0.2, 0.95)], &[(0.8, 0.05), (0.8, 0.95)], &[(0.2, 0.5), (0.8, 0.5)]],
    &[&[(0.5, 0.05), (0.5, 0.95)], &[(0.3, 0.95), (0.7, 0.95)], &[(0.3, 0.05), (0.7, 0.05)]],
    &[&[(0.75, 0.95), (0.75, 0.25), (0.6, 0.05), (0.38, 0.05), (0.22, 0.22)], &[(0.45, 0.95), (0.85, 0.95)]],
    &[&[(0.2, 0.05), (0.2, 0.95)], &[(0.8, 0.95), (0.2, 0.4)], &[(0.38, 0.56), (0.82, 0.05)]],
    &[&[(0.2, 0.95), (0.2, 0.05), (0.8, 0.05)]],
    &[&[(0.15, 0.05), (0.15, 0.95), (0.5, 0.4), (0.85, 0.95), (0.85, 0.05)]],
    &[&[(0.2, 0.05), (0.2, 0.95), (0.8, 0.05), (0.8, 0.95)]],
    &[&[(0.5, 0.95), (0.76, 0.84), (0.83, 0.5), (0.76, 0.16), (0.5, 0.05), (0.24, 0.16), (0.17, 0.5), (0.24, 0.84), (0.5, 0.95)]],
    &[&[(0.2, 0.05), (0.2, 0.95), (0.62, 0.95), (0.8, 0.82), (0.8, 0.6), (0.62, 0.48), (0.2, 0.48)]],
    &[&[(0.5, 0.95), (0.76, 0.84), (0.83, 0.5), (0.76, 0.16), (0.5, 0.05), (0.24, 0.16), (0.17, 0.5), (0.24, 0.84), (0.5, 0.95)], &[(0.58, 0.25), (0.86, 0.0)]],
    &[&[(0.2, 0.05), (0.2, 0.95), (0.62, 0.95), (0.8, 0.82), (0.8, 0.6), (0.62, 0.48), (0.2, 0.48)], &[(0.5, 0.48), (0.82, 0.05)]],
    &[&[(0.8, 0.82), (0.65, 0.95), (0.32, 0.95), (0.18, 0.8), (0.2, 0.6), (0.8, 0.4), (0.82, 0.2), (0.67, 0.05), (0.33, 0.05), (0.18, 0.18)]],
    &[&[(0.15, 0.95), (0.85, 0.95)], &[(0.5, 0.95), (0.5, 0.05)]],
    &[&[(0.2, 0.95), (0.2, 0.25), (0.38, 0.05), (0.62, 0.05), (0.8, 0.25), (0.8, 0.95)]],
    &[&[(0.15, 0.95), (0.5, 0.05), (0.85, 0.95)]],
    &[&[(0.1, 0.95), (0.28, 0.05), (0.5, 0.6), (0.72, 0.05), (0.9, 0.95)]],
    &[&[(0.18, 0.95), (0.82, 0.05)], &[(0.82, 0.95), (0.18, 0.05)]],
    &[&[(0.15, 0.95), (0.5, 0.5), (0.85, 0.95)], &[(0.5, 0.5), (0.5, 0.05)]],
    &[&[(0.18, 0.95), (0.82, 0.95), (0.18, 0.05), (0.82, 0.05)]],
];

fn hash(a: u32, b: u32) -> u32 {
    let mut x = a.wrapping_mul(0x9E37_79B9) ^ b.wrapping_mul(0x85EB_CA6B).rotate_left(13);
    x ^= x >> 16;
    x = x.wrapping_mul(0x7FEB_352D);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846C_A68B);
    x ^= x >> 16;
    x
}
fn unit(a: u32, b: u32) -> f32 {
    (hash(a, b) >> 8) as f32 / (1u32 << 24) as f32
}

/// A letter's strokes as segments [x0, y0, x1, y1].
fn segments(class: usize) -> impl Iterator<Item = [f32; 4]> {
    FONT.get(class).copied().unwrap_or(&[]).iter().flat_map(|line| line.windows(2).map(|w| match w {
        [a, b] => [a.0, a.1, b.0, b.1],
        _ => [0.0; 4],
    }))
}

fn seg_dist(p: [f32; 2], s: [f32; 4]) -> f32 {
    let ba = [s[2] - s[0], s[3] - s[1]];
    let pa = [p[0] - s[0], p[1] - s[1]];
    let h = ((pa[0] * ba[0] + pa[1] * ba[1]) / (ba[0] * ba[0] + ba[1] * ba[1]).max(1e-9)).clamp(0.0, 1.0);
    ((pa[0] - ba[0] * h).powi(2) + (pa[1] - ba[1] * h).powi(2)).sqrt()
}

/// How a slide sits in the projector: shift, scale, turn, stroke, dust.
struct Slide {
    at: [f32; 2],
    scale: f32,
    turn: f32,
    stroke: f32,
    dust: f32,
}

const CLEAN: Slide = Slide { at: [0.5, 0.5], scale: 0.8, turn: 0.0, stroke: 0.065, dust: 0.0 };

/// The retina (0 or 1, row by row from the top) a letter's slide lights.
fn draw(class: usize, s: &Slide, seed: u32) -> [f32; CELLS] {
    let segs: Vec<[f32; 4]> = segments(class).collect();
    let (sn, cs) = s.turn.sin_cos();
    let mut out = [0.0; CELLS];
    for (i, o) in out.iter_mut().enumerate() {
        let px = ((i % 20) as f32 + 0.5) / 20.0 - s.at[0];
        let py = 1.0 - ((i / 20) as f32 + 0.5) / 20.0 - s.at[1];
        let q = [(cs * px + sn * py) / s.scale + 0.5, (-sn * px + cs * py) / s.scale + 0.5];
        let d = segs.iter().map(|g| seg_dist(q, *g)).fold(f32::MAX, f32::min);
        let lit = d < s.stroke / s.scale;
        let dust = unit(seed.wrapping_mul(401).wrapping_add(i as u32), 6) < s.dust;
        *o = if lit != dust { 1.0 } else { 0.0 };
    }
    out
}

/// Training letter `n`: its class and its retina. Each run of 26 holds
/// every letter once, in a shuffled order.
pub fn letter(n: u32) -> (usize, [f32; CELLS]) {
    let (round, k) = (n / CLASSES as u32, n % CLASSES as u32);
    let mut order: Vec<u32> = (0..CLASSES as u32).collect();
    order.sort_by_key(|&c| hash(round * 31 + 7, c));
    let class = order.get(k as usize).copied().unwrap_or(0) as usize;
    let slide = Slide {
        at: [0.5 + (unit(n, 3) - 0.5) * 0.08, 0.5 + (unit(n, 4) - 0.5) * 0.08],
        scale: 0.76 + 0.08 * unit(n, 2),
        turn: (unit(n, 7) - 0.5) * 0.08,
        stroke: 0.05 + 0.03 * unit(n, 5),
        dust: 0.015,
    };
    (class, draw(class, &slide, n))
}

/// The test: each letter once, clean and centred.
pub fn clean(class: usize) -> [f32; CELLS] {
    draw(class, &CLEAN, 0)
}

/// Letters shown by `u` (0..1 of the shot), and when letter `n` comes.
fn shown_by(u: f32) -> u32 {
    let g = ((SPEED * (u / TRAIN).min(1.0)).exp() - 1.0) / (SPEED.exp() - 1.0);
    ((LETTERS as f32 * g.max(0.0)) as u32).min(LETTERS)
}
fn comes(n: u32) -> f32 {
    TRAIN * (1.0 + (n + 1) as f32 * (SPEED.exp() - 1.0) / LETTERS as f32).ln() / SPEED
}
/// Test letters shown by `u`, and when test letter `k` comes.
fn tested_by(u: f32) -> usize {
    if u < TEST_AT { 0 } else { (((u - TEST_AT) / (DONE - TEST_AT) * CLASSES as f32) as usize + 1).min(CLASSES) }
}
fn tests_at(k: usize) -> f32 {
    TEST_AT + k as f32 * (DONE - TEST_AT) / CLASSES as f32
}

pub struct MarkI {
    /// The patch board: each unit's six photocells and their signs.
    wires: Vec<[(usize, f32); FAN]>,
    /// The racks: 26 x 400 weights.
    w: Vec<f32>,
    /// The clean letters' units, wired once.
    tests: Vec<Vec<f32>>,
    /// Per rack: when its knobs last turned, which way, and whose.
    turned: [f32; CLASSES],
    sign: [f32; CLASSES],
    mask: Vec<[u32; 20]>,
    /// Per lamp: when it last answered, and when it was last wrong.
    chosen: [f32; CLASSES],
    blamed: [f32; CLASSES],
    /// The letter on the retina now, its units, the answer.
    class: usize,
    guess: usize,
    retina: [f32; CELLS],
    units: Vec<f32>,
    wrong: bool,
    errors: u32,
    shown: u32,
    at: f32,
    /// The test: letters shown and each one's verdict.
    tested: usize,
    right: [bool; CLASSES],
    score: f32,
    t: f32,
    len: f32,
}

impl MarkI {
    fn fresh() -> MarkI {
        let wires: Vec<[(usize, f32); FAN]> = (0..UNITS as u32)
            .map(|u| {
                let (ux, uy) = ((u % 20) as i32, (u / 20) as i32);
                let mut w = [(0usize, 1.0f32); FAN];
                for (k, slot) in w.iter_mut().enumerate() {
                    let k = k as u32;
                    let dx = (unit(u * 16 + k, 11) * 5.0) as i32 - 2;
                    let dy = (unit(u * 16 + k, 12) * 5.0) as i32 - 2;
                    let cell = ((uy + dy).clamp(0, 19) * 20 + (ux + dx).clamp(0, 19)) as usize;
                    *slot = (cell, if k < 4 { 1.0 } else { -1.0 });
                }
                w
            })
            .collect();
        let w: Vec<f32> = (0..CLASSES * UNITS).map(|i| (unit(i as u32, 1958) - 0.5) * 0.02).collect();
        let mut m = MarkI {
            wires,
            w,
            tests: Vec::new(),
            turned: [-100.0; CLASSES],
            sign: [0.0; CLASSES],
            mask: vec![[0; 20]; CLASSES],
            chosen: [-100.0; CLASSES],
            blamed: [-100.0; CLASSES],
            class: 0,
            guess: 0,
            retina: [0.0; CELLS],
            units: vec![0.0; UNITS],
            wrong: false,
            errors: 0,
            shown: 0,
            at: 0.0,
            tested: 0,
            right: [false; CLASSES],
            score: 0.0,
            t: 0.0,
            len: 1.0,
        };
        m.tests = (0..CLASSES).map(|c| m.fire(&clean(c))).collect();
        m.score = m.test_accuracy();
        m
    }

    /// The association units a retina fires.
    fn fire(&self, retina: &[f32; CELLS]) -> Vec<f32> {
        self.wires
            .iter()
            .map(|ws| {
                let s: f32 = ws.iter().map(|(c, sign)| retina.get(*c).copied().unwrap_or(0.0) * sign).sum();
                if s >= 2.0 { 1.0 } else { 0.0 }
            })
            .collect()
    }

    /// The response: the rack whose weighted sum is largest.
    fn answer(&self, units: &[f32]) -> usize {
        let sums = self.w.chunks(UNITS).map(|rack| rack.iter().zip(units).map(|(w, a)| w * a).sum::<f32>());
        sums.enumerate().fold((0, f32::MIN), |best, (c, s)| if s > best.1 { (c, s) } else { best }).0
    }

    fn test_accuracy(&self) -> f32 {
        self.tests.iter().enumerate().filter(|(c, u)| self.answer(u) == *c).count() as f32 / CLASSES as f32
    }

    fn train(&mut self, at: f32) {
        let (class, retina) = letter(self.shown);
        let units = self.fire(&retina);
        let guess = self.answer(&units);
        self.wrong = guess != class;
        if let Some(c) = self.chosen.get_mut(guess) {
            *c = at;
        }
        if self.wrong {
            let mut mask = [0u32; 20];
            for (i, a) in units.iter().enumerate() {
                if let (true, Some(m)) = (*a > 0.0, mask.get_mut(i / 20)) {
                    *m |= 1 << (i % 20);
                }
            }
            for (c, s) in [(class, 1.0), (guess, -1.0)] {
                if let Some(rack) = self.w.get_mut(c * UNITS..(c + 1) * UNITS) {
                    for (w, a) in rack.iter_mut().zip(&units) {
                        *w += ETA * s * a;
                    }
                }
                if let (Some(t), Some(sg), Some(m)) = (self.turned.get_mut(c), self.sign.get_mut(c), self.mask.get_mut(c)) {
                    (*t, *sg, *m) = (at, s, mask);
                }
            }
            if let Some(b) = self.blamed.get_mut(guess) {
                *b = at;
            }
            self.errors += 1;
            self.score = self.test_accuracy();
        }
        (self.class, self.guess, self.retina, self.units) = (class, guess, retina, units);
        self.shown += 1;
        self.at = at;
    }

    fn test(&mut self, at: f32) {
        let k = self.tested;
        let units = self.tests.get(k).cloned().unwrap_or_default();
        let guess = self.answer(&units);
        if let Some(r) = self.right.get_mut(k) {
            *r = guess == k;
        }
        self.wrong = guess != k;
        (self.class, self.guess, self.retina, self.units) = (k, guess, clean(k), units);
        self.tested += 1;
        self.at = at;
    }

    /// Seconds since the test ended with every letter right, if it has.
    fn all_right(&self) -> Option<f32> {
        let since = self.t - self.len * DONE;
        (since >= 0.0 && self.tested == CLASSES && self.right.iter().all(|r| *r)).then_some(since)
    }

    /// Each lamp's colour now: amber when chosen, red when wrongly chosen;
    /// in the test green (or red) once its letter has been shown.
    fn lamp(&self, c: usize) -> [f32; 3] {
        let t = self.t;
        let get = |a: &[f32; CLASSES]| a.get(c).copied().unwrap_or(-100.0);
        if self.tested > c {
            let since = t - self.len * tests_at(c);
            let done = self.all_right().map_or(0.0, |s| (-s * 2.5).exp() * 2.0);
            let flash = 1.0 + 2.0 * (-since * 5.0).max(-30.0).exp() + done;
            let ok = self.right.get(c).copied().unwrap_or(false);
            let col = if ok { [0.25, 1.5, 0.4] } else { [2.0, 0.12, 0.06] };
            return col.map(|v| v * flash);
        }
        let chose = (-(t - get(&self.chosen)).max(0.0) * 6.0).exp();
        let blame = (-(t - get(&self.blamed)).max(0.0) * 3.0).exp();
        let fade = if self.tested > 0 || self.len * TEST_AT <= t { 0.25 } else { 1.0 };
        [1.6 * chose + 2.0 * blame, 0.7 * chose + 0.12 * blame, 0.12 * chose + 0.06 * blame].map(|v| v * fade)
    }
}

impl super::Sim for MarkI {
    fn step_to(&mut self, t: f32, len: f32) {
        let len = len.max(1.0);
        let u = t / len;
        if u * len < self.t || len != self.len {
            *self = MarkI::fresh();
            self.len = len;
        }
        let want = shown_by(u);
        while self.shown < want {
            let at = comes(self.shown) * len;
            self.train(at);
        }
        let tests = tested_by(u);
        while self.tested < tests {
            let at = tests_at(self.tested) * len;
            self.test(at);
        }
        if tests > 0 {
            self.score = self.right.iter().take(tests).filter(|r| **r).count() as f32 / tests as f32;
        }
        self.t = t;
    }
    /// 0 letter shown (0..25); 1 the machine's answer; 2 wrong (1/0); 3
    /// seconds since the letter came; 4 mistakes so far; 5 test accuracy; 6
    /// letters shown; 7 test letters shown (0..26); 8 seconds since all 26
    /// were right (negative before); 9 the projector's light (0..1).
    /// RETINA.. the retina (400, row by row from the top); ACTIVE.. the
    /// units that fired (400); WEIGHTS.. the racks (26 x 400); TURNED.. when
    /// each rack last turned; SIGN.. which way; MASK.. whose knobs (20 x 20
    /// bits a rack); LAMPS.. each lamp's colour; GLYPHS.. the font (26 x
    /// SEGS segments x0 y0 x1 y1, unused ones far away).
    fn data(&self, out: &mut [f32]) {
        let u = self.t / self.len;
        let done = self.all_right().unwrap_or(-1.0);
        let light = if (TRAIN..TEST_AT).contains(&u) { 0.0 } else { 1.0 };
        let head = [self.class as f32, self.guess as f32, if self.wrong { 1.0 } else { 0.0 }, self.t - self.at, self.errors as f32, self.score, self.shown as f32, self.tested as f32, done, light];
        let mask = self.mask.iter().flat_map(|m| m.iter().map(|b| *b as f32));
        let lamps = (0..CLASSES).flat_map(|c| self.lamp(c));
        let glyphs = (0..CLASSES).flat_map(|c| {
            let mut s: Vec<[f32; 4]> = segments(c).collect();
            s.resize(SEGS, [9.0, 9.0, 9.0, 9.0]);
            s.into_iter().flatten()
        });
        let mut put = |at: usize, v: &mut dyn Iterator<Item = f32>| {
            for (o, v) in out.iter_mut().skip(at).zip(v) {
                *o = v;
            }
        };
        put(0, &mut head.into_iter());
        put(RETINA, &mut self.retina.iter().copied());
        put(ACTIVE, &mut self.units.iter().copied());
        put(WEIGHTS, &mut self.w.iter().copied());
        put(TURNED, &mut self.turned.iter().copied());
        put(SIGN, &mut self.sign.iter().copied());
        put(MASK, &mut { mask });
        put(LAMPS, &mut { lamps });
        put(GLYPHS, &mut { glyphs });
    }
    fn metrics(&self) -> super::Metrics {
        let since = self.t - self.at;
        let pulse = self.shown > 0 && (self.wrong || self.tested > 0);
        let since = self.all_right().map_or(since, |s| since.min(s));
        super::Metrics {
            loss: 1.0 - self.score,
            accuracy: self.score,
            step: self.errors as f32,
            event: if pulse { (-since * 6.0).exp() } else { 0.0 },
            extra: [self.class as f32, self.guess as f32, self.units.iter().sum::<f32>() / UNITS as f32, self.shown as f32],
        }
    }
}

pub fn new() -> Box<dyn super::Sim> {
    Box::new(MarkI::fresh())
}

/// This scene runs on the CPU (no GPU Compute): its scale is the
/// machine's, 10,400 knobs.
pub fn compute() -> Option<Box<dyn crate::sets::ki::compute::Compute>> {
    None
}

#[cfg(test)]
mod tests {
    use super::super::Sim;
    use super::*;

    #[test]
    fn it_learns_the_alphabet_and_is_deterministic() {
        assert!(END <= crate::sets::ki::film::DATA, "{END} floats");
        let len = 15.0;
        let mut a = MarkI::fresh();
        let start = a.score;
        a.step_to(TRAIN * len - 0.01, len);
        let trained = a.score;
        a.step_to(len, len);
        eprintln!("mark I: test {start} -> {trained} after {} letters, {} mistakes; test pass {:?}", a.shown, a.errors, a.right);
        for c in 0..CLASSES {
            let rack: String = (0..20)
                .map(|r| (0..20).map(|k| if a.w[c * UNITS + r * 20 + k] > 0.05 { '#' } else if a.w[c * UNITS + r * 20 + k] > 0.0 { '.' } else { ' ' }).collect::<String>() + "\n")
                .collect();
            if c < 3 {
                eprintln!("{rack}");
            }
        }
        assert!(start < 0.2 && trained >= 0.9, "{start} -> {trained}");
        assert!(a.right.iter().all(|r| *r) && a.score == 1.0, "every clean letter right: {:?}", a.right);
        // stepped another way it is the same; stepped back it starts over
        let mut b = MarkI::fresh();
        b.step_to(4.7, len);
        b.step_to(len, len);
        assert_eq!(a.metrics(), b.metrics());
        b.step_to(3.0, len);
        let mut c = MarkI::fresh();
        c.step_to(3.0, len);
        assert_eq!(b.metrics(), c.metrics());
    }

    #[test]
    fn the_shader_reads_this_layout() {
        let wgsl = include_str!("../scene_01.wgsl");
        for (name, at) in [("RETINA", RETINA), ("WEIGHTS", WEIGHTS), ("TURNED", TURNED), ("SIGN", SIGN), ("MASK", MASK), ("LAMPS", LAMPS), ("GLYPHS", GLYPHS)] {
            assert!(wgsl.contains(&format!("const K01_{name}: i32 = {at};")), "K01_{name} is not {at}");
        }
        assert!(wgsl.contains(&format!("const K01_ETA: f32 = {ETA:?};")));
    }

    #[test]
    fn the_letters_come_slowly_then_fast() {
        assert!(comes(0) > 0.03 && comes(1) - comes(0) > 0.02, "{} {}", comes(0), comes(1));
        assert_eq!(shown_by(TRAIN), LETTERS);
        for n in [0, 10, 400, 999] {
            assert_eq!(shown_by(comes(n) + 1e-6), n + 1, "{n}");
        }
        assert_eq!(tested_by(tests_at(25) + 1e-6), CLASSES);
    }
}
