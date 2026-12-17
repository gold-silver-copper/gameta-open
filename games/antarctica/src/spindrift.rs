//! Snow blown past the eye: grains carried by the wind in a box around the
//! walker, drawn as short streaks along their motion. As many fly as the
//! wind lifts; most stay low over the ground.

use glam::{Mat4, Vec3, Vec4};

const MOST: usize = 1800;
/// Half the box's width, metres.
const REACH: f32 = 22.0;

/// A streak on the screen: from, to (pixels) and how bright, 0..1.
pub type Streak = ((f32, f32), (f32, f32), f32);

pub struct Spindrift {
    grains: Vec<Vec3>,
    draw: seed::Rng,
}

impl Spindrift {
    pub fn new() -> Spindrift {
        let mut d = Spindrift {
            grains: Vec::with_capacity(MOST),
            draw: seed::Rng::new(0),
        };
        for _ in 0..MOST {
            let p = d.anywhere();
            d.grains.push(p);
        }
        d
    }

    /// A grain somewhere in the box (around the eye; y from the feet up).
    fn anywhere(&mut self) -> Vec3 {
        let x = self.draw.bipolar() * REACH;
        let z = self.draw.bipolar() * REACH;
        // Most snow skims the ground; a little is lifted higher.
        let y = -1.65 + self.draw.unit().powi(3) * 6.0;
        Vec3::new(x, y, z)
    }

    /// Moves the grains `dt` seconds in `wind` (metres a second, drawing
    /// axes) while the eye moved by `eye_moved`.
    pub fn advance(&mut self, dt: f32, wind: Vec3, eye_moved: Vec3) {
        let dt = dt.min(0.1);
        for k in 0..self.grains.len() {
            let jitter = Vec3::new(
                self.draw.unit() - 0.5,
                self.draw.unit() - 0.5,
                self.draw.unit() - 0.5,
            ) * 2.0;
            let mut p = self.grains.get(k).copied().unwrap_or_default();
            p += (wind * (0.7 + 0.3 * ((k % 7) as f32 / 6.0)) + jitter) * dt - eye_moved;
            // Out of the box: blown back in at the other side.
            if p.x.abs() > REACH || p.z.abs() > REACH || p.y < -2.5 || p.y > 6.0 {
                let mut q = self.anywhere();
                let w = Vec3::new(wind.x, 0.0, wind.z).normalize_or_zero();
                if w != Vec3::ZERO {
                    // Enter upwind.
                    q -= w * REACH * 0.9 * self.draw.unit();
                    q.x = q.x.clamp(-REACH, REACH);
                    q.z = q.z.clamp(-REACH, REACH);
                }
                p = q;
            }
            if let Some(g) = self.grains.get_mut(k) {
                *g = p;
            }
        }
    }

    /// The streaks to draw on a `w` by `h` screen: from, to (pixels) and how
    /// bright (0..1), for `drift` (0..1) of the snow flying.
    pub fn streaks(&self, vp: &Mat4, wind: Vec3, drift: f32, w: f32, h: f32) -> Vec<Streak> {
        let n = ((drift * MOST as f32) as usize).min(self.grains.len());
        let mut out = Vec::with_capacity(n);
        let screen = |p: Vec3| -> Option<(f32, f32, f32)> {
            let c = *vp * Vec4::new(p.x, p.y, p.z, 1.0);
            if c.w < 0.2 {
                return None;
            }
            let (x, y) = (c.x / c.w, c.y / c.w);
            if x.abs() > 1.2 || y.abs() > 1.2 {
                return None;
            }
            Some(((x * 0.5 + 0.5) * w, (0.5 - y * 0.5) * h, c.w))
        };
        for &p in self.grains.iter().take(n) {
            let tail = p - wind * 0.035;
            if let (Some(a), Some(b)) = (screen(p), screen(tail)) {
                let near = (1.0 - a.2 / REACH).clamp(0.0, 1.0);
                out.push(((a.0, a.1), (b.0, b.1), 0.25 + 0.75 * near));
            }
        }
        out
    }
}
