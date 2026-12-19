//! The cello's body as the bridge finds it, and as a microphone does.
//!
//! The body is its modes: each a mass on a spring that the strings' pull on
//! the bridge sets moving, and that moves the bridge back. So the bridge is
//! not a wall: it gives a little, most where the body resonates, and what a
//! string sends there comes back changed (a string near a strong mode
//! fights it: the wolf), and whatever one string does to the bridge the
//! other three feel (they ring with it). The lowest modes are the ones a
//! cello is known by: the air in the box, the body bending, the two that
//! carry its low register. Above them the plates have a mode every few
//! hertz, no two cellos' the same: they are drawn from the seed, as many a
//! hertz as plates of that size and thickness have, falling away above the
//! bridge's own resonance.
//!
//! Each mode also moves air. Low modes breathe the same way all round;
//! high ones send sound out in lobes, so two microphones a little apart
//! hear them differently: the instrument's width in a recording.

use crate::noise::White;
use std::f64::consts::TAU;

/// The strings on the bridge.
pub const STRINGS: usize = 4;
/// Microphones.
pub const EARS: usize = 2;

/// The modes a cello is known by: Hz, sharpness (Q), how readily the
/// bridge moves it (1 / kg), and how much air it moves against the plate
/// modes above (1). The air in the box (A0), the body bending, B1- and B1+
/// (where the wolf lives), and the next few of the plates.
const SIGNATURE: [(f64, f64, f64, f64); 8] = [
    (98.0, 18.0, 0.35, 1.4),
    (138.0, 30.0, 0.12, 0.3),
    (172.0, 38.0, 1.5, 1.6),
    (192.0, 40.0, 2.4, 1.8),
    (224.0, 35.0, 0.8, 1.0),
    (263.0, 35.0, 1.1, 1.2),
    (298.0, 32.0, 0.8, 0.9),
    (335.0, 32.0, 1.0, 1.0),
];
/// Above them: where the drawn modes start (Hz), how far apart they lie on
/// average, and where they stop.
const FROM: f64 = 360.0;
const APART: f64 = 17.0;
const TO: f64 = 12_000.0;
/// Above this they are drawn further apart, each standing for more of
/// them (they overlap many times over there: no one of them is heard).
const MANY: f64 = 2000.0;
/// How readily the bridge moves a drawn mode on average (1 / kg), and the
/// frequency above which the bridge itself gives way and passes less on.
const READY: f64 = 0.7;
const BRIDGE: f64 = 3200.0;
/// How sharp the drawn modes are, low and high.
const SHARP: (f64, f64) = (36.0, 24.0);
/// The pitch whose wavelength is the size of the body (Hz).
const LARGE: f64 = 400.0;
/// How sharp the bridge's own resonance is.
const HILL: f64 = 2.5;
/// Above this the two microphones begin to hear a mode differently (Hz).
const LOBED: f64 = 500.0;

/// The body: its modes, driven at the bridge by four strings.
#[derive(Clone)]
pub struct Body {
    /// Each mode as a filter from force to velocity: y = b x + s1.
    b: Vec<f64>,
    a1: Vec<f64>,
    a2: Vec<f64>,
    s1: Vec<f64>,
    s2: Vec<f64>,
    /// How each string's place on the bridge moves each mode, and how
    /// each mode reaches each microphone.
    pull: Vec<[f64; STRINGS]>,
    air: Vec<[f64; EARS]>,
    /// (1 + G Z)^-1 and G Z: what gives the bridge's motion under each
    /// string from what the modes hold and what the strings bring, at
    /// once, G what a force moves the bridge by within a sample.
    solve: [[f64; STRINGS]; STRINGS],
    gz: [[f64; STRINGS]; STRINGS],
    z: [f64; STRINGS],
    /// What lies between the modes and a microphone, for each: the air
    /// (a body small beside the wavelength moves it by how fast its motion
    /// changes, one as large as the wavelength by its motion: a high-pass
    /// at the pitch whose wavelength is the body's size), and the bridge
    /// (which passes on less and less above its own resonance, and a
    /// little more just at it: the bridge hill).
    last: [f64; EARS],
    air_state: [f64; EARS],
    air_a: f64,
    hill: [[f64; 2]; EARS],
    hill_c: [f64; 5],
    scale: f64,
    follow: f64,
}

impl Body {
    /// A body at `rate`, its strings' wave impedances `z` (kg/s, lowest
    /// string first), its plate modes drawn from `seed`.
    pub fn new(rate: f32, z: [f32; STRINGS], seed: u32) -> Body {
        let rate = f64::from(rate);
        let mut draw = White::new(seed ^ 0x9e37_79b9);
        let mut one = move || f64::from(draw.sample());
        let mut modes: Vec<(f64, f64, f64, f64)> = SIGNATURE.to_vec();
        let mut hz = FROM;
        while hz < TO.min(0.45 * rate) {
            // (How far to the next: never quite regular, never touching.)
            let through = ((hz - FROM) / (TO - FROM)).clamp(0.0, 1.0);
            let q = SHARP.0 + (SHARP.1 - SHARP.0) * through;
            let wide = (hz / MANY).max(1.0);
            let ready = wide * READY * (1.0 + 0.6 * one()).max(0.1) / (1.0 + (hz / BRIDGE).powi(4)).min(1.0 / 0.05);
            modes.push((hz, q, ready, wide.sqrt()));
            hz += wide * APART * (1.0 + 0.7 * one()).max(0.25);
        }
        let n = modes.len();
        let mut body = Body {
            b: Vec::with_capacity(n),
            a1: Vec::with_capacity(n),
            a2: Vec::with_capacity(n),
            s1: vec![0.0; n],
            s2: vec![0.0; n],
            pull: Vec::with_capacity(n),
            air: Vec::with_capacity(n),
            solve: [[0.0; STRINGS]; STRINGS],
            gz: [[0.0; STRINGS]; STRINGS],
            z: z.map(f64::from),
            last: [0.0; EARS],
            air_state: [0.0; EARS],
            air_a: 1.0 / (1.0 + TAU * LARGE / rate),
            hill: [[0.0; 2]; EARS],
            hill_c: lowpass(BRIDGE / rate, HILL),
            scale: 1.0,
            follow: 0.0,
        };
        for (k, (hz, q, ready, breath)) in modes.into_iter().enumerate() {
            let w = TAU * hz / rate;
            let alpha = w.sin() / (2.0 * q);
            // (A mode's velocity for a force: ready s / (s² + s w / q + w²),
            // at its top ready q / w.)
            let top = ready * q / (TAU * hz);
            body.b.push(top * alpha / (1.0 + alpha));
            body.a1.push(-2.0 * w.cos() / (1.0 + alpha));
            body.a2.push((1.0 - alpha) / (1.0 + alpha));
            // The bridge moves a mode by going side to side and by rocking:
            // the low modes mostly the first, the drawn ones either, so the
            // strings on its two feet do not move them alike.
            let rock = if k < SIGNATURE.len() { 0.15 } else { 0.6 } * one();
            let mut pull = [0.0; STRINGS];
            for (s, p) in pull.iter_mut().enumerate() {
                *p = 1.0 + rock * (s as f64 - 1.5);
            }
            body.pull.push(pull);
            // The air: all round the same for a low mode, in lobes for a
            // high one. A source small beside the wavelength moves air by
            // how fast its motion changes (so more for each hertz); one as
            // large as the wavelength, by its motion itself. A cello is as
            // large as the wavelength from about `LARGE`.
            // (A mode moves as far as the bridge moves it, and the bridge
            // moves as the mode does at the bridge: the same readiness
            // both ways. What is kept is the two together, so the mode's
            // own motion is that over one of them; and what the bridge
            // keeps from a mode above its own resonance it keeps once on
            // the way in, which the microphones' filter does for every
            // pitch at once.)
            let lobed = (hz / LOBED).powi(2) / (1.0 + (hz / LOBED).powi(2));
            let passed = (1.0 + (hz / BRIDGE).powi(4)).min(1.0 / 0.05);
            let level = breath * passed / (ready * passed).sqrt();
            let mut air = [0.0; EARS];
            let (same, sign) = (one(), if one() < 0.0 { -1.0 } else { 1.0 });
            for a in &mut air {
                let own = one();
                let lobe = sign * (0.4 + 0.6 * (0.6 * same + 0.8 * own).abs());
                *a = level * ((1.0 - lobed) + lobed * lobe * if own < -0.5 { -1.0 } else { 1.0 });
            }
            body.air.push(air);
        }
        // What a force on one string's place moves another's by, at once.
        let mut g = [[0.0; STRINGS]; STRINGS];
        for (pull, b) in body.pull.iter().zip(&body.b) {
            for (row, ps) in g.iter_mut().zip(pull) {
                for (cell, pt) in row.iter_mut().zip(pull) {
                    *cell += ps * pt * b;
                }
            }
        }
        let mut m = [[0.0; STRINGS]; STRINGS];
        for (s, (row, grow)) in m.iter_mut().zip(&g).enumerate() {
            for (t, ((cell, gst), zt)) in row.iter_mut().zip(grow).zip(&body.z).enumerate() {
                if let Some(c) = body.gz.get_mut(s).and_then(|r| r.get_mut(t)) {
                    *c = gst * zt;
                }
                *cell = gst * zt + if s == t { 1.0 } else { 0.0 };
            }
        }
        body.solve = inverse(m);
        body.scale = 1.0;
        body
    }

    /// One sample: the strings bring `arriving` (the wave each has at the
    /// bridge, m/s). How the bridge moves under each string (m/s), and
    /// what the microphones hear.
    pub fn run(&mut self, arriving: [f32; STRINGS]) -> ([f32; STRINGS], [f32; EARS]) {
        // What the modes hold, at each string's place.
        let mut held = [0.0f64; STRINGS];
        for (pull, s1) in self.pull.iter().zip(&self.s1) {
            for (h, p) in held.iter_mut().zip(pull) {
                *h += p * s1;
            }
        }
        // (1 + G Z) v = held + 2 G Z u.
        let u = arriving.map(f64::from);
        let mut right = held;
        for (r, row) in right.iter_mut().zip(&self.gz) {
            for (cell, us) in row.iter().zip(&u) {
                *r += 2.0 * cell * us;
            }
        }
        let mut bridge = [0.0f64; STRINGS];
        for (v, row) in bridge.iter_mut().zip(&self.solve) {
            for (cell, r) in row.iter().zip(&right) {
                *v += cell * r;
            }
        }
        let mut force = [0.0f64; STRINGS];
        for (((f, z), us), v) in force.iter_mut().zip(&self.z).zip(&u).zip(&bridge) {
            *f = z * (2.0 * us - v);
        }
        let mut sums = [0.0f64; EARS];
        let modes = (self.b.iter().zip(&self.a1).zip(&self.a2))
            .zip(self.s1.iter_mut().zip(self.s2.iter_mut()))
            .zip(self.pull.iter().zip(&self.air));
        let mut loud = 0.0f64;
        for ((((b, a1), a2), (s1, s2)), (pull, air)) in modes {
            let mut x = 0.0;
            for (p, f) in pull.iter().zip(&force) {
                x += p * f;
            }
            let y = b * x + *s1;
            *s1 = *s2 - a1 * y;
            *s2 = -b * x - a2 * y;
            for (sum, a) in sums.iter_mut().zip(air) {
                *sum += a * y;
            }
            loud = loud.max(y.abs());
        }
        self.follow = loud.max(self.follow * 0.9998);
        let mut heard = [0.0f32; EARS];
        let filters = (self.last.iter_mut().zip(&mut self.air_state)).zip(&mut self.hill);
        for ((h, sum), ((last, air), hill)) in heard.iter_mut().zip(&sums).zip(filters) {
            *air = self.air_a * (*air + sum - *last);
            *last = *sum;
            let [b0, b1, b2, a1, a2] = self.hill_c;
            let y = b0 * *air + hill[0];
            hill[0] = b1 * *air - a1 * y + hill[1];
            hill[1] = b2 * *air - a2 * y;
            *h = (self.scale * y) as f32;
        }
        if !sums.iter().all(|s| s.is_finite()) {
            self.still();
            return ([0.0; STRINGS], [0.0; EARS]);
        }
        (bridge.map(|v| v as f32), heard)
    }

    /// How readily the bridge moves at `hz` under string `string`, as the
    /// modes are set (m/s a newton, the size of it): for whoever measures.
    pub fn ready(&self, rate: f32, hz: f32, string: usize) -> f32 {
        let w = TAU * f64::from(hz) / f64::from(rate);
        let (mut re, mut im) = (0.0f64, 0.0f64);
        let (c1, s1) = (w.cos(), -w.sin());
        let (c2, s2) = ((2.0 * w).cos(), -(2.0 * w).sin());
        for (((b, a1), a2), pull) in self.b.iter().zip(&self.a1).zip(&self.a2).zip(&self.pull) {
            let p = pull.get(string).copied().unwrap_or(0.0);
            // b (1 - z^-2) / (1 + a1 z^-1 + a2 z^-2).
            let (nr, ni) = (b * (1.0 - c2), -b * s2);
            let (dr, di) = (1.0 + a1 * c1 + a2 * c2, a1 * s1 + a2 * s2);
            let d = dr * dr + di * di;
            re += p * p * (nr * dr + ni * di) / d;
            im += p * p * (ni * dr - nr * di) / d;
        }
        (re * re + im * im).sqrt() as f32
    }

    /// Whether anything of it still moves.
    pub fn sounds(&self) -> bool {
        self.follow > 1e-10
    }

    pub fn still(&mut self) {
        self.s1.fill(0.0);
        self.s2.fill(0.0);
        self.last = [0.0; EARS];
        self.air_state = [0.0; EARS];
        self.hill = [[0.0; 2]; EARS];
        self.follow = 0.0;
    }
}

/// The inverse of a matrix near one (Gauss and Jordan's way; what cannot
/// be turned stays one).
fn inverse(mut m: [[f64; STRINGS]; STRINGS]) -> [[f64; STRINGS]; STRINGS] {
    let mut inv = [[0.0; STRINGS]; STRINGS];
    for (i, row) in inv.iter_mut().enumerate() {
        if let Some(c) = row.get_mut(i) {
            *c = 1.0;
        }
    }
    for i in 0..STRINGS {
        let pivot = m.get(i).and_then(|r| r.get(i)).copied().unwrap_or(1.0);
        if pivot.abs() < 1e-12 {
            continue;
        }
        if let (Some(mr), Some(ir)) = (m.get_mut(i), inv.get_mut(i)) {
            for c in mr.iter_mut().chain(ir.iter_mut()) {
                *c /= pivot;
            }
        }
        let (mi, ii) = (
            m.get(i).copied().unwrap_or([0.0; STRINGS]),
            inv.get(i).copied().unwrap_or([0.0; STRINGS]),
        );
        for k in (0..STRINGS).filter(|k| *k != i) {
            let by = m.get(k).and_then(|r| r.get(i)).copied().unwrap_or(0.0);
            if let (Some(mr), Some(ir)) = (m.get_mut(k), inv.get_mut(k)) {
                for (c, x) in mr.iter_mut().zip(&mi) {
                    *c -= by * x;
                }
                for (c, x) in ir.iter_mut().zip(&ii) {
                    *c -= by * x;
                }
            }
        }
    }
    inv
}

/// A resonant low-pass at `f` (as a share of the rate) of sharpness `q`:
/// b0, b1, b2, a1, a2.
fn lowpass(f: f64, q: f64) -> [f64; 5] {
    let w = TAU * f.min(0.45);
    let alpha = w.sin() / (2.0 * q);
    let a0 = 1.0 + alpha;
    let b = (1.0 - w.cos()) / 2.0;
    [b / a0, 2.0 * b / a0, b / a0, -2.0 * w.cos() / a0, (1.0 - alpha) / a0]
}
