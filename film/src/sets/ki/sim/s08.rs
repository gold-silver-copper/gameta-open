//! Scene 08 (bestaerkung): 256 race cars learn a circuit by
//! NEUROEVOLUTION, and the circuit gets harder as they master it.
//!
//! The track is a closed curve in polar form, r(θ), half a width W either
//! side of it, sampled into a table of 512 angles that both the race and
//! the shader read (what is drawn is what is driven). It has three levels:
//! a flowing loop; the loop with four tight hairpins; and the hairpins with
//! a chicane on the back straight. Each car sees with five distance rays
//! (−60° to 60°) and its speed; a small network 6-10-2 (tanh) steers and
//! throttles. A car that leaves the tarmac has crashed; one that makes no
//! headway for two seconds stalls. Its fitness is how far round it got.
//! When every car is out (or the generation's time is up) the sixteen
//! fittest go on unchanged and the rest are mutated children of the best
//! thirty-two.
//!
//! The curriculum: once most of a generation comes through and its best gets
//! well round, the track morphs (over three seconds, cars on it) into the
//! next level. When the last level is mastered, the sixteen champions are
//! copied sixteen times each into the whole fleet, interleaved on the grid,
//! and the fleet races on in formation, in slow motion: the film's clock
//! runs the race at a fraction of the learning's pace.
//!
//! Its state for the shader: the cars, the track table, the cars binned by
//! angle (for the march, and for their headlights on the tarmac), and the
//! light trails the cars leave on the tarmac, in track coordinates (angle
//! along, offset across), fading.

use seed::Rng;
use std::f32::consts::{PI, TAU};

pub const N: usize = 256;
const NI: usize = 6;
const NH: usize = 10;
const NW: usize = (NI + 1) * NH + (NH + 1) * 2;
const DT: f32 = 1.0 / 30.0;
/// Simulated seconds a shot while learning, and the slow motion of the
/// final race (simulated seconds per film second).
const SIM: f32 = 120.0;
const SLOW: f32 = 1.4;
pub const R0: f32 = 6.0;
pub const W: f32 = 0.45;
const RAY: f32 = 2.4;
const VMAX: f32 = 3.6;
const GEN_LIMIT: f32 = 13.0;
const ELITE: usize = 16;
const PARENTS: usize = 32;
pub const LEVELS: f32 = 2.0;
/// Where the chicane is, and where the grid starts.
pub const CHICANE: f32 = -2.05;
const GRID_TH: f32 = -2.6;

// the shader's layout
pub const HEAD: usize = 0; // 16 floats
pub const CARS: usize = 16; // 256 × 6: x, z, heading, speed, state, elite
pub const TAB: usize = 1552; // 512 × 2: r, dr/dθ
pub const TABN: usize = 512;
pub const BINS: usize = 2576; // 256 angles × 13: count, then up to 12 cars
pub const NB: usize = 256;
pub const SLOTS: usize = 12;
pub const LIGHT: usize = 5904; // 128 angles × 9: count, then up to 8 cars
pub const NL: usize = 128;
pub const TRAIL: usize = 7168; // 256 along × 32 across
pub const TA: usize = 256;
pub const TX: usize = 32;

fn wrap(a: f32) -> f32 {
    (a + PI).rem_euclid(TAU) - PI
}

/// The centreline's radius at θ on level `l` (0..=2, morphing between).
pub fn radius_exact(th: f32, l: f32) -> f32 {
    let s1 = smooth(l.clamp(0.0, 1.0));
    let s2 = smooth((l - 1.0).clamp(0.0, 1.0));
    let base = 1.0 + 0.16 * (2.0 * th).sin() + 0.07 * (3.0 * th + 1.0).cos();
    let pins = 0.15 * (4.0 * th + 0.6).sin();
    let d = wrap(th - CHICANE);
    let chicane = 0.1 * (11.0 * d).sin() * (-(d / 0.3) * (d / 0.3)).exp();
    R0 * (base + s1 * pins + s2 * chicane)
}

fn smooth(x: f32) -> f32 {
    x * x * (3.0 - 2.0 * x)
}

/// The track at one level: r and dr/dθ at TABN angles from −π.
#[derive(Clone)]
pub struct Track {
    pub tab: Vec<[f32; 2]>,
}

impl Track {
    pub fn at(l: f32) -> Track {
        let r: Vec<f32> = (0..TABN).map(|i| radius_exact(-PI + i as f32 * TAU / TABN as f32, l)).collect();
        let h = TAU / TABN as f32;
        let tab = (0..TABN)
            .map(|i| {
                let a = r.get((i + TABN - 1) % TABN).copied().unwrap_or(R0);
                let b = r.get((i + 1) % TABN).copied().unwrap_or(R0);
                [r.get(i).copied().unwrap_or(R0), (b - a) / (2.0 * h)]
            })
            .collect();
        Track { tab }
    }

    /// The centreline's radius at θ and its slope dr/dθ (from the table).
    pub fn radius(&self, th: f32) -> (f32, f32) {
        let g = (wrap(th) + PI) / TAU * TABN as f32;
        let i = (g.floor() as usize).min(TABN - 1);
        let f = g - g.floor();
        let a = self.tab.get(i).copied().unwrap_or([R0, 0.0]);
        let b = self.tab.get((i + 1) % TABN).copied().unwrap_or([R0, 0.0]);
        (a[0] + (b[0] - a[0]) * f, a[1] + (b[1] - a[1]) * f)
    }

    /// A point's signed offset from the centreline (outwards +) and its angle.
    pub fn track(&self, x: f32, z: f32) -> (f32, f32) {
        let th = z.atan2(x);
        let (r, dr) = self.radius(th);
        let d = (x * x + z * z).sqrt() - r;
        (d / (1.0 + (dr / r) * (dr / r)).sqrt(), th)
    }

    /// Where the centreline is at θ, plus `off` outwards, and its heading
    /// (the direction of θ increasing).
    pub fn place(&self, th: f32, off: f32) -> (f32, f32, f32) {
        let (r, dr) = self.radius(th);
        let (s, c) = th.sin_cos();
        let tx = dr * c - r * s;
        let tz = dr * s + r * c;
        let l = (tx * tx + tz * tz).sqrt().max(1e-6);
        let (nx, nz) = (tz / l, -tx / l);
        (c * r + nx * off, s * r + nz * off, tz.atan2(tx))
    }
}

#[derive(Clone, Copy, PartialEq)]
enum State {
    Racing,
    Crashed,
    Stalled,
}

#[derive(Clone)]
struct Car {
    x: f32,
    z: f32,
    h: f32,
    v: f32,
    th: f32,
    progress: f32,
    best: f32,
    since_best: f32,
    state: State,
}

pub struct Race {
    /// The film's time this race has reached, and the simulated time.
    clock: f32,
    sim_t: f32,
    rng: Rng,
    nets: Vec<[f32; NW]>,
    cars: Vec<Car>,
    elite: Vec<f32>,
    trail: Vec<f32>,
    generation: usize,
    gen_t: f32,
    len: f32,
    final_gen: bool,
    best_last: f32,
    alive_last: f32,
    gen_at: f32,
    /// The level the track is at now, and the level it morphs to.
    level: f32,
    goal: f32,
    track: Track,
    cam: [f32; 4],
}

/// The grid: rows of five, row by row back from the line, just before
/// the chicane.
fn start(track: &Track, i: usize) -> Car {
    let row = (i / 5) as f32;
    let col = (i % 5) as f32 - 2.0;
    let th = GRID_TH - row * 0.045;
    let (x, z, h) = track.place(th, col * 0.16);
    Car { x, z, h, v: 0.4, th, progress: 0.0, best: 0.0, since_best: 0.0, state: State::Racing }
}

fn net(w: &[f32; NW], inp: &[f32; NI]) -> (f32, f32) {
    let mut hid = [0.0f32; NH];
    let mut it = w.iter();
    for h in &mut hid {
        let mut s = it.next().copied().unwrap_or(0.0);
        for x in inp {
            s += x * it.next().copied().unwrap_or(0.0);
        }
        *h = s.tanh();
    }
    let mut out = [0.0f32; 2];
    for o in &mut out {
        let mut s = it.next().copied().unwrap_or(0.0);
        for h in &hid {
            s += h * it.next().copied().unwrap_or(0.0);
        }
        *o = s.tanh();
    }
    (out[0], out[1])
}

impl Race {
    fn fresh() -> Race {
        let mut rng = Rng::new(808);
        let nets = (0..N)
            .map(|_| {
                let mut w = [0.0f32; NW];
                for v in &mut w {
                    *v = super::s10::gauss(&mut rng) * 0.7;
                }
                w
            })
            .collect();
        let track = Track::at(0.0);
        let cars: Vec<Car> = (0..N).map(|i| start(&track, i)).collect();
        let c0 = cars.first().map_or([0.0; 3], |c| [c.x, c.z, c.h]);
        Race {
            clock: 0.0,
            sim_t: 0.0,
            rng,
            nets,
            cars,
            elite: vec![0.0; N],
            trail: vec![0.0; TA * TX],
            generation: 0,
            gen_t: 0.0,
            len: 24.0,
            final_gen: false,
            best_last: 0.0,
            alive_last: 0.0,
            gen_at: -10.0,
            level: 0.0,
            goal: 0.0,
            track,
            cam: [c0[0], c0[1], c0[2].cos(), c0[2].sin()],
        }
    }

    fn sense(&self, c: &Car) -> [f32; NI] {
        let mut inp = [0.0f32; NI];
        for (k, o) in inp.iter_mut().take(5).enumerate() {
            let a = c.h + (k as f32 - 2.0) * std::f32::consts::FRAC_PI_6;
            let (s, co) = a.sin_cos();
            let mut d = RAY;
            for j in 1..=14 {
                let l = j as f32 * RAY / 14.0;
                if self.track.track(c.x + co * l, c.z + s * l).0.abs() > W {
                    d = l;
                    break;
                }
            }
            *o = d / RAY;
        }
        if let Some(o) = inp.get_mut(5) {
            *o = c.v / VMAX;
        }
        inp
    }

    /// The film seconds one step takes now: fast while learning, slow
    /// motion once the fleet races on.
    fn step_len(&self) -> f32 {
        if self.final_gen {
            DT / SLOW
        } else {
            DT * self.len / SIM
        }
    }

    fn step(&mut self) {
        self.clock += self.step_len();
        self.sim_t += DT;
        // the track morphs toward its goal, the cars on it
        if self.level < self.goal {
            self.level = (self.level + DT / 3.0).min(self.goal);
            self.track = Track::at(self.level);
        }
        let fade = (-DT / 0.8).exp();
        for v in &mut self.trail {
            *v *= fade;
        }
        for i in 0..N {
            let Some(c) = self.cars.get(i) else { continue };
            if c.state != State::Racing {
                continue;
            }
            let inp = self.sense(c);
            let (steer, gas) = self.nets.get(i).map_or((0.0, 0.0), |w| net(w, &inp));
            let Some(c) = self.cars.get_mut(i) else { continue };
            c.v = (c.v + (gas * 3.2 - 0.6 * c.v) * DT).clamp(0.0, VMAX);
            c.h += steer * 2.8 * DT * (0.4 + c.v / VMAX);
            c.x += c.h.cos() * c.v * DT;
            c.z += c.h.sin() * c.v * DT;
            let (off, th) = self.track.track(c.x, c.z);
            let d = wrap(th - c.th);
            c.th = th;
            c.progress += d;
            if c.progress > c.best + 0.05 {
                c.best = c.progress;
                c.since_best = 0.0;
            } else {
                c.since_best += DT;
            }
            if off.abs() > W {
                c.state = State::Crashed;
            } else if c.since_best > 2.0 {
                c.state = State::Stalled;
            }
            // light on the tarmac, as bright as it is fast, splatted
            // between the four cells round it (angle along, offset across)
            let ga = (th + PI) / TAU * TA as f32 - 0.5;
            let gx = (off / W * 0.5 + 0.5) * TX as f32 - 0.5;
            let (fa, fx) = (ga - ga.floor(), gx - gx.floor());
            let e = c.v * DT * 1.6;
            for (da, dx, w) in [(0, 0, (1.0 - fa) * (1.0 - fx)), (1, 0, fa * (1.0 - fx)), (0, 1, (1.0 - fa) * fx), (1, 1, fa * fx)] {
                let a = (ga.floor() as i32 + da).rem_euclid(TA as i32) as usize;
                let x = gx.floor() as i32 + dx;
                if !(0..TX as i32).contains(&x) {
                    continue;
                }
                if let Some(v) = self.trail.get_mut(a * TX + x as usize) {
                    *v = (*v + e * w).min(1.6);
                }
            }
        }
        self.gen_t += DT;
        // the camera's leader: the furthest car still racing, followed softly
        let lead = self.cars.iter().filter(|c| c.state == State::Racing).max_by(|a, b| a.best.total_cmp(&b.best));
        if let Some(c) = lead {
            let k = 1.0 - (-DT * 2.5).exp();
            self.cam[0] += (c.x - self.cam[0]) * k;
            self.cam[1] += (c.z - self.cam[1]) * k;
            self.cam[2] += (c.h.cos() - self.cam[2]) * k * 0.6;
            self.cam[3] += (c.h.sin() - self.cam[3]) * k * 0.6;
        }
        let out = self.cars.iter().all(|c| c.state != State::Racing);
        if !self.final_gen && (out || self.gen_t > GEN_LIMIT) {
            self.evolve();
        }
    }

    /// How well the last finished generation drove: half how many came
    /// through (against three quarters of the field), half how far the
    /// best got (against a lap).
    fn learnt(&self) -> f32 {
        0.5 * (self.alive_last / 0.75).min(1.0) + 0.5 * (self.best_last / TAU).min(1.0)
    }

    fn evolve(&mut self) {
        let mut order: Vec<usize> = (0..N).collect();
        order.sort_by(|a, b| {
            let fa = self.cars.get(*a).map_or(0.0, |c| c.best);
            let fb = self.cars.get(*b).map_or(0.0, |c| c.best);
            fb.total_cmp(&fa).then(a.cmp(b))
        });
        self.best_last = order.first().and_then(|i| self.cars.get(*i)).map_or(0.0, |c| c.best);
        self.alive_last = self.cars.iter().filter(|c| c.state == State::Racing).count() as f32 / N as f32;
        let parents: Vec<[f32; NW]> = order.iter().take(PARENTS).filter_map(|i| self.nets.get(*i).copied()).collect();
        // mastered, and not morphing: the next level, or the final race
        let mastered = self.learnt() > 0.85 && self.level >= self.goal;
        if mastered && self.goal >= LEVELS {
            // the sixteen champions, sixteen copies each, interleaved so
            // every row of the grid holds different ones
            self.nets = (0..N).filter_map(|i| parents.get(i % ELITE).copied()).collect();
            self.elite = vec![1.0; N];
            self.final_gen = true;
        } else {
            if mastered {
                self.goal += 1.0;
            }
            let mut nets: Vec<[f32; NW]> = parents.iter().take(ELITE).copied().collect();
            while nets.len() < N {
                let Some(mut w) = parents.get(self.rng.below(parents.len().max(1))).copied() else { break };
                for v in &mut w {
                    if self.rng.chance(0.2) {
                        *v += super::s10::gauss(&mut self.rng) * 0.3;
                    }
                }
                nets.push(w);
            }
            for (k, r) in self.elite.iter_mut().enumerate() {
                *r = if k < ELITE { 1.0 } else { 0.0 };
            }
            self.nets = nets;
        }
        self.cars = (0..N).map(|i| start(&self.track, i)).collect();
        self.generation += 1;
        self.gen_t = 0.0;
        self.gen_at = self.clock;
    }
}

impl super::Sim for Race {
    fn step_to(&mut self, t: f32, len: f32) {
        if t < self.clock - 1e-3 {
            *self = Race::fresh();
        }
        self.len = len.max(1.0);
        while self.clock + self.step_len() <= t {
            self.step();
        }
    }
    fn data(&self, out: &mut [f32]) {
        let mut put = |i: usize, v: f32| {
            if let Some(o) = out.get_mut(i) {
                *o = v;
            }
        };
        for (i, c) in self.cars.iter().enumerate() {
            let state = match c.state {
                State::Racing => 1.0,
                State::Crashed => 0.0,
                State::Stalled => 0.5,
            };
            let vals = [c.x, c.z, c.h, c.v, state, self.elite.get(i).copied().unwrap_or(0.0)];
            for (k, v) in vals.iter().enumerate() {
                put(CARS + i * 6 + k, *v);
            }
        }
        for (i, rd) in self.track.tab.iter().enumerate() {
            put(TAB + i * 2, rd[0]);
            put(TAB + i * 2 + 1, rd[1]);
        }
        // the cars binned by angle: for the march every bin a car's circle
        // touches, for the lights only the bin its centre is in
        let mut count = [0usize; NB];
        let mut lc = [0usize; NL];
        for (i, c) in self.cars.iter().enumerate() {
            let th = c.z.atan2(c.x);
            let r = (c.x * c.x + c.z * c.z).sqrt().max(1.0);
            let half = 0.16 / r;
            let lo = ((th - half + PI) / TAU * NB as f32).floor() as i32;
            let hi = ((th + half + PI) / TAU * NB as f32).floor() as i32;
            for b in lo..=hi {
                let b = b.rem_euclid(NB as i32) as usize;
                let Some(n) = count.get_mut(b) else { continue };
                if *n < SLOTS {
                    if let Some(o) = out.get_mut(BINS + b * (SLOTS + 1) + 1 + *n) {
                        *o = i as f32;
                    }
                    *n += 1;
                }
            }
            if c.state != State::Crashed {
                let b = (((th + PI) / TAU * NL as f32).floor() as i32).rem_euclid(NL as i32) as usize;
                if let Some(n) = lc.get_mut(b) {
                    if *n < 8 {
                        if let Some(o) = out.get_mut(LIGHT + b * 9 + 1 + *n) {
                            *o = i as f32;
                        }
                        *n += 1;
                    }
                }
            }
        }
        for (b, n) in count.iter().enumerate() {
            if let Some(o) = out.get_mut(BINS + b * (SLOTS + 1)) {
                *o = *n as f32;
            }
        }
        for (b, n) in lc.iter().enumerate() {
            if let Some(o) = out.get_mut(LIGHT + b * 9) {
                *o = *n as f32;
            }
        }
        for (o, v) in out.iter_mut().skip(TRAIL).zip(&self.trail) {
            *o = *v;
        }
        let head = [
            self.cam[0],
            self.cam[1],
            self.cam[3].atan2(self.cam[2]),
            self.generation as f32,
            self.gen_at,
            if self.final_gen { 1.0 } else { 0.0 },
            self.level,
            CHICANE,
            self.learnt(),
        ];
        for (o, v) in out.iter_mut().skip(HEAD).zip(head) {
            *o = v;
        }
    }
    fn metrics(&self) -> super::Metrics {
        let racing = self.cars.iter().filter(|c| c.state == State::Racing).count() as f32 / N as f32;
        // the loss falls as each level is learnt, and the levels add up
        let learnt = if self.final_gen { 1.0 } else { self.learnt() };
        let loss = (LEVELS + 1.0 - self.goal - learnt) / (LEVELS + 1.0);
        super::Metrics {
            loss: loss.max(0.0),
            accuracy: if self.final_gen { racing } else { self.alive_last },
            step: self.generation as f32,
            event: (1.0 - (self.clock - self.gen_at) * 2.0).clamp(0.0, 1.0),
            extra: [racing, self.best_last / TAU, self.level, if self.final_gen { 1.0 } else { 0.0 }],
        }
    }
}

pub fn new() -> Box<dyn super::Sim> {
    Box::new(Race::fresh())
}

/// The race runs on the CPU (256 small networks are cheap); no GPU Compute.
pub fn compute() -> Option<Box<dyn crate::sets::ki::compute::Compute>> {
    None
}

#[cfg(test)]
mod tests {
    use super::super::Sim;

    #[test]
    fn the_fleet_masters_every_level_and_races_on_deterministically() {
        let len = 24.0;
        let mut a = super::new();
        a.step_to(1.0, len);
        let l0 = a.metrics().loss;
        let mut levels = Vec::new();
        for k in 1..=24 {
            a.step_to(k as f32, len);
            let m = a.metrics();
            eprintln!("t {k} {m:?}");
            levels.push(m.extra[2]);
        }
        let m = a.metrics();
        // it learnt every level, then raced the last in formation
        assert!(m.extra[3] > 0.5 && m.extra[2] >= super::LEVELS && m.extra[0] > 0.6, "{l0} {m:?}");
        assert!(m.loss < l0, "{l0} {m:?}");
        // and the curriculum spread over the shot: the second level only
        // after the first quarter, the final race only after the middle
        let at = |l: f32| levels.iter().position(|v| *v >= l).unwrap_or(99);
        assert!(at(0.5) >= 4 && at(super::LEVELS) >= 10, "{levels:?}");
        let mut b = super::new();
        b.step_to(24.0, len);
        assert_eq!(m, b.metrics());
    }

    #[test]
    fn the_shader_reads_the_track_the_cars_drive() {
        let t = super::Track::at(1.6);
        for i in 0..100 {
            let th = -3.1 + i as f32 * 0.062;
            let (x, z, _) = t.place(th, 0.2);
            let (off, th2) = t.track(x, z);
            assert!((off - 0.2).abs() < 0.03 && (th2 - th).abs() < 0.1, "{th} {off} {th2}");
        }
    }
}
