use glam::{FloatExt, Vec2, Vec3, Vec3Swizzles, vec2, vec3};

#[derive(Clone, Copy)]
pub struct Range(pub u32);

pub fn point(p: Vec2, y: f32) -> Vec3 {
    vec3(p.x, y, p.y)
}

impl Range {
    pub fn scatter(self, p: Vec2) -> f32 {
        let mut k = self.0
            ^ (p.x as i32 as u32).wrapping_mul(0x9e3779b9)
            ^ (p.y as i32 as u32).wrapping_mul(0x517cc1b7);
        k = (k ^ (k >> 16)).wrapping_mul(0x7feb352d);
        k = (k ^ (k >> 15)).wrapping_mul(0x846ca68b);
        (k ^ (k >> 16)) as f32 / u32::MAX as f32
    }
    fn noise(self, p: Vec2) -> f32 {
        let q = p.floor();
        let f = p - q;
        let s = f * f * (3. - 2. * f);
        let row = |a| self.scatter(a) * (1. - s.x) + self.scatter(a + Vec2::X) * s.x;
        row(q) * (1. - s.y) + row(q + Vec2::Y) * s.y
    }
    // Glacial troughs cut through a train of folded ridges. Keep a dry shelf
    // under the initial glide, but vary the shore and skyline with the seed.
    pub fn bed(self, p: Vec2) -> f32 {
        let bend = 520. * (self.noise(p * 0.0009 + Vec2::splat(8.2)) - 0.5);
        let x = (p.x - 240. + bend) * 0.00125;
        let trough = x.sin().abs();
        let relief = (trough + 0.36 * self.noise(p * 0.002) - 0.58).max(0.);
        let mut rock = 0.;
        let mut uv = p * 0.0015;
        for a in [720., 330., 145., 67., 32., 14.] {
            rock += a * (1. - (2. * self.noise(uv) - 1.).abs());
            uv = vec2(1.7 * uv.x + 1.2 * uv.y, 1.7 * uv.y - 1.2 * uv.x);
        }
        let valley = match self.0 % 3 {
            // Broken volcanic cones, drowned down to the shoulders.
            0 => {
                let islands = self.noise(p * 0.0011 + Vec2::splat(0.3));
                (islands - 0.48) * (315. + rock * 0.67) - 14.
            }
            // High moorland with eroded steps and forested ravines.
            1 => {
                let terrace = self.noise(p * 0.0016) * 4.2;
                35. * (terrace.floor() + terrace.fract().smoothstep(0.22, 0.78))
                    + relief * rock * 0.58
                    - 52.
            }
            _ => 112. * trough - 49. + relief * rock,
        } + 51. * self.noise(p * 0.0031)
            + 6. * self.noise(p * 0.023);
        let shelf = (1. - (p / vec2(180., 375.)).length_squared()).clamp(0., 1.);
        valley + (29. + 2. * self.noise(p * 0.016) - valley) * shelf * shelf
    }
    pub fn floor(self, p: Vec2) -> f32 {
        self.bed(p).max(0.)
    }
    pub fn slope(self, p: Vec2) -> Vec2 {
        let rise = |v| (self.floor(p + v) - self.floor(p - v)) * 0.5;
        vec2(rise(Vec2::X), rise(Vec2::Y))
    }
    pub fn core(self, tile: Vec2) -> Vec2 {
        (tile + vec2(0.35, 0.55) + 0.28 * vec2(self.scatter(tile), self.scatter(tile + Vec2::Y)))
            * 520.
    }
    pub fn wind(self, pos: Vec3, t: f32) -> Vec3 {
        let p = pos.xz();
        let h = (pos.y - self.floor(p)).max(0.);
        let breeze =
            vec2(3.7 + 0.65 * (t * 0.58 + p.y * 0.02).sin(), -1.2) * (1. - 0.86 * (-h / 9.).exp());
        let ridge = self.slope(p).dot(breeze).clamp(-2., 4.) * (-h / 92.).exp();
        let base = p - breeze * h * 0.14;
        let center = self.core((base / 520.).floor());
        let r = base.distance(center) / (46. + h * 0.07);
        let lift = if self.bed(center) > 0. {
            (5.8 * (-r * r).exp() - 0.65 * (-0.19 * r * r).exp()) * (1. - h / 1050.).max(0.)
        } else {
            0.
        };
        point(breeze, ridge + lift + 0.18 * (t * 1.65 + p.x * 0.11).sin())
    }
}
