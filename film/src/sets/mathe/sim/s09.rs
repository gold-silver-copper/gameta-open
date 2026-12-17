//! Scene 09 (mandelbrot): z -> z^2 + c, a deep zoom into a mini-Mandelbrot
//! of period 188 beside the spiral Misiurewicz point near -0.7757 +
//! 0.1365i, from the whole set down to a frame 1.6e-11 high (a
//! magnification of 2e11). The CPU finds the minibrot's nucleus c* by
//! Newton's method on z_188(c) = 0 in f64, and its orbit Z_0..Z_187, which
//! repeats exactly (Z_188 = 0). The GPU iterates every pixel as a small
//! offset from that orbit (perturbation: d -> 2 Z d + d^2 + dc, in f32,
//! rebased onto the orbit's start whenever |Z + d| < |d|), so f32 reaches
//! depths it could never hold as coordinates.
//!
//! data: [period, frame height, turn, centre offset re, im (from c*), max
//! iterations, c* re, im (f32), Julia panel 0..1] at 0; the orbit [re, im]
//! x period from 16.
//! metrics: loss log10 of the frame's height over the minibrot's size (the
//! detail still to resolve), accuracy the zoom's progress, step the
//! doublings of magnification, event a pulse at each doubling, extra
//! [log10 magnification, max iterations, period, minibrot size].

/// The nucleus, roughly (refined by Newton's method), and its period.
const C0: (f64, f64) = (-0.775_684_818_647_537_2, 0.136_466_855_245_576_83);
const PERIOD: usize = 188;
/// The first frame's height and the last's.
const H0: f64 = 3.0;
const H1: f64 = 1.6e-11;
/// The first frame's centre.
const START: (f64, f64) = (-0.62, 0.0);
/// The BLA's levels (skips of 2 ..= 256 steps) and its tolerance.
pub const LEVELS: usize = 8;
const EPS: f64 = 2e-3;
pub const BLA: usize = 400;

#[derive(Clone, Copy, Debug, PartialEq)]
struct Cx(f64, f64);

impl Cx {
    fn mul(self, o: Cx) -> Cx {
        Cx(self.0 * o.0 - self.1 * o.1, self.0 * o.1 + self.1 * o.0)
    }
    fn add(self, o: Cx) -> Cx {
        Cx(self.0 + o.0, self.1 + o.1)
    }
    fn div(self, o: Cx) -> Cx {
        let d = o.0 * o.0 + o.1 * o.1;
        Cx((self.0 * o.0 + self.1 * o.1) / d, (self.1 * o.0 - self.0 * o.1) / d)
    }
    fn abs(self) -> f64 {
        self.0.hypot(self.1)
    }
}

/// z_p(c) and its derivative in c.
fn orbit_end(c: Cx, p: usize) -> (Cx, Cx) {
    let (mut z, mut dz) = (Cx(0.0, 0.0), Cx(0.0, 0.0));
    for _ in 0..p {
        dz = Cx(2.0, 0.0).mul(z).mul(dz).add(Cx(1.0, 0.0));
        z = z.mul(z).add(c);
    }
    (z, dz)
}

/// The period-p nucleus near c: Newton's method on z_p(c) = 0.
pub fn nucleus(mut c: Cx, p: usize) -> Cx {
    for _ in 0..40 {
        let (z, dz) = orbit_end(c, p);
        let step = z.div(dz);
        c = Cx(c.0 - step.0, c.1 - step.1);
        if step.abs() < 1e-18 {
            break;
        }
    }
    c
}

/// The minibrot's size (the nucleus' 1 / |beta lambda^2|).
fn size(c: Cx, p: usize) -> f64 {
    let (mut z, mut l, mut b) = (Cx(0.0, 0.0), Cx(1.0, 0.0), Cx(1.0, 0.0));
    for _ in 1..p {
        z = z.mul(z).add(c);
        l = Cx(2.0, 0.0).mul(z).mul(l);
        b = b.add(Cx(1.0, 0.0).div(l));
    }
    1.0 / b.mul(l).mul(l).abs()
}

/// The zoom at time t of a shot len long: the frame's height, the turn,
/// the centre's offset from c*.
fn zoom(t: f32, len: f32) -> (f64, f64, Cx) {
    let s = (t as f64 / (len.max(4.0) as f64 * 0.86)).clamp(0.0, 1.0);
    // slow in, steady, slow out
    let e = s * s * (3.0 - 2.0 * s) * 0.5 + s * 0.5;
    let h = H0 * (H1 / H0).powf(e);
    let k = (h / H0).powf(1.25);
    let c = nucleus(Cx(C0.0, C0.1), PERIOD);
    let off = Cx((START.0 - c.0) * k, (START.1 - c.1) * k);
    (h, 0.9 * e * std::f64::consts::PI + 0.04 * t as f64, off)
}

pub struct Mandel {
    c: Cx,
    orbit: Vec<Cx>,
    size: f64,
    h: f64,
    turn: f64,
    off: Cx,
    t: f32,
    len: f32,
}

impl Mandel {
    fn fresh() -> Mandel {
        let c = nucleus(Cx(C0.0, C0.1), PERIOD);
        let mut orbit = Vec::with_capacity(PERIOD);
        let mut z = Cx(0.0, 0.0);
        for _ in 0..PERIOD {
            orbit.push(z);
            z = z.mul(z).add(c);
        }
        Mandel { c, orbit, size: size(c, PERIOD), h: H0, turn: 0.0, off: Cx(0.0, 0.0), t: 0.0, len: 28.0 }
    }

    fn magnification(&self) -> f64 {
        H0 / self.h
    }

    /// Bilinear approximations of the orbit (Zhuoran's BLA): from step n,
    /// 2^level steps at once as d -> A d + B dc, valid while |d| < R.
    /// Levels 1..=LEVELS, each [A re, im, B re, im, R] for n in 0..period.
    pub fn bla(&self) -> Vec<[f64; 5]> {
        let p = self.orbit.len();
        let dc = self.h + self.off.abs();
        let mut level: Vec<[f64; 5]> = self.orbit.iter().map(|z| [2.0 * z.0, 2.0 * z.1, 1.0, 0.0, EPS * z.abs()]).collect();
        let mut out = Vec::with_capacity(p * LEVELS);
        for l in 1..=LEVELS {
            let skip = 1 << (l - 1);
            let next: Vec<[f64; 5]> = (0..p)
                .map(|n| {
                    let x = level.get(n).copied().unwrap_or([0.0; 5]);
                    let y = level.get((n + skip) % p).copied().unwrap_or([0.0; 5]);
                    let (ax, bx, ay, by) = (Cx(x[0], x[1]), Cx(x[2], x[3]), Cx(y[0], y[1]), Cx(y[2], y[3]));
                    let a = ay.mul(ax);
                    let b = ay.mul(bx).add(by);
                    let r = x[4].min(((y[4] - bx.abs() * dc) / ax.abs().max(1e-300)).max(0.0));
                    [a.0, a.1, b.0, b.1, r]
                })
                .collect();
            out.extend_from_slice(&next);
            level = next;
        }
        out
    }

    fn max_iter(&self) -> f32 {
        (300.0 + 260.0 * self.magnification().log10()) as f32
    }
}

impl super::Sim for Mandel {
    fn step_to(&mut self, t: f32, len: f32) {
        let (h, turn, off) = zoom(t, len);
        (self.h, self.turn, self.off, self.t, self.len) = (h, turn, off, t, len);
    }

    fn data(&self, out: &mut [f32]) {
        let julia = ((self.t - 2.0) / 2.0).clamp(0.0, 1.0);
        let head = [PERIOD as f32, self.h as f32, self.turn as f32, self.off.0 as f32, self.off.1 as f32, self.max_iter(), self.c.0 as f32, self.c.1 as f32, julia];
        if let Some(s) = out.get_mut(0..head.len()) {
            s.copy_from_slice(&head);
        }
        for (i, z) in self.orbit.iter().enumerate() {
            if let Some(s) = out.get_mut(16 + i * 2..18 + i * 2) {
                s.copy_from_slice(&[z.0 as f32, z.1 as f32]);
            }
        }
        for (i, b) in self.bla().iter().enumerate() {
            if let Some(s) = out.get_mut(BLA + i * 5..BLA + i * 5 + 5) {
                s.copy_from_slice(&b.map(|x| x as f32));
            }
        }
    }

    fn metrics(&self) -> super::Metrics {
        let mag = self.magnification();
        let doublings = mag.log2();
        let total = (H0 / H1).log2();
        super::Metrics {
            loss: (self.h / self.size).log10().max(0.0) as f32,
            accuracy: (doublings / total).clamp(0.0, 1.0) as f32,
            step: doublings.floor() as f32,
            event: (1.0 - doublings.fract() * 3.0).max(0.0) as f32,
            extra: [mag.log10() as f32, self.max_iter(), PERIOD as f32, self.size as f32],
        }
    }
}

pub fn new() -> Box<dyn super::Sim> {
    Box::new(Mandel::fresh())
}

/// Drawn per pixel in the fragment shader (no GPU Compute).
pub fn compute() -> Option<Box<dyn crate::sets::ki::compute::Compute>> {
    None
}

#[cfg(test)]
mod tests {
    use super::super::Sim;
    use super::Cx;

    #[test]
    fn the_nucleus_is_periodic_and_the_zoom_goes_deep() {
        // Newton finds the period-2 nucleus at -1 and the period-3 one at
        // the airship, -1.7549.
        let c2 = super::nucleus(Cx(-1.1, 0.05), 2);
        assert!((c2.0 + 1.0).abs() < 1e-12 && c2.1.abs() < 1e-12, "{c2:?}");
        let c3 = super::nucleus(Cx(-1.76, 0.0), 3);
        assert!((c3.0 + 1.754_877_666).abs() < 1e-8, "{c3:?}");
        // The film's minibrot: its orbit comes back to 0 after 188 steps,
        // and no sooner.
        let m = super::Mandel::fresh();
        let (z, _) = super::orbit_end(m.c, super::PERIOD);
        assert!(z.abs() < 1e-9, "{z:?}");
        assert!(m.orbit.iter().skip(1).all(|z| z.abs() > 1e-6));
        assert!(m.size > 1e-12 && m.size < 1e-11, "size {}", m.size);
        let mut a = super::Mandel::fresh();
        a.step_to(1.0, 28.0);
        let early = a.metrics();
        a.step_to(27.0, 28.0);
        let late = a.metrics();
        assert!(late.extra[0] > 11.0, "magnification 1e{}", late.extra[0]);
        assert!(late.accuracy > early.accuracy && late.loss < early.loss);
        let mut b = super::Mandel::fresh();
        b.step_to(27.0, 28.0);
        assert_eq!(b.metrics(), late);
        // The BLA's skips agree with stepping: 2^level steps from a small
        // offset land where the perturbed iteration does.
        let table = b.bla();
        let (dc, d0) = (Cx(3e-12, -2e-12), Cx(1e-11, 4e-12));
        let n0 = 5;
        let l = 6;
        let e = table[(l - 1) * super::PERIOD + n0];
        let mut d = d0;
        for k in 0..1 << l {
            let z = b.orbit[(n0 + k) % super::PERIOD];
            d = Cx(2.0, 0.0).mul(z).add(d).mul(d).add(dc);
        }
        let skip = Cx(e[0], e[1]).mul(d0).add(Cx(e[2], e[3]).mul(dc));
        assert!(d0.abs() < e[4], "radius {}", e[4]);
        assert!(Cx(d.0 - skip.0, d.1 - skip.1).abs() < 1e-3 * d.abs(), "{d:?} {skip:?}");
    }
}
