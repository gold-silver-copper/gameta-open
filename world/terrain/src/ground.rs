use glam::Vec3;

/// The ground: a height at every point of the plane (x, and z), metres.
/// What it is made of, and how a game draws it, is the game's.
pub trait Ground {
    /// The ground's height at `(x, z)`.
    fn height(&self, x: f32, z: f32) -> f32;

    /// How far apart, metres, the heights a normal is taken from lie: about
    /// the size of what stands on the ground and feels its slope.
    fn span(&self) -> f32;

    /// The way up from the ground at `(x, z)`: from the heights [`span`]
    /// either side along x and along z. Straight up where those are not
    /// numbers.
    ///
    /// [`span`]: Ground::span
    fn normal(&self, x: f32, z: f32) -> Vec3 {
        let e = self.span();
        let dx = self.height(x + e, z) - self.height(x - e, z);
        let dz = self.height(x, z + e) - self.height(x, z - e);
        Vec3::new(-dx, 2.0 * e, -dz).normalize_or(Vec3::Y)
    }

    /// Where the ray from `from` along `dir` first meets the ground within
    /// `max` lengths of `dir`: stepped at a sixtieth of `max` (at least a
    /// tenth), then halved twelve times between the last point above the
    /// ground and the first on or below it. A ray that starts below the
    /// ground meets it within its first step.
    fn ray(&self, from: Vec3, dir: Vec3, max: f32) -> Option<Vec3> {
        let below = |p: Vec3| p.y <= self.height(p.x, p.z);
        let step = (max / 60.0).max(0.1);
        let (mut t, mut above) = (0.0f32, from);
        while t < max {
            t = (t + step).min(max);
            let p = from + dir * t;
            if below(p) {
                let (mut a, mut b) = (above, p);
                for _ in 0..12 {
                    let m = (a + b) * 0.5;
                    if below(m) {
                        b = m;
                    } else {
                        a = m;
                    }
                }
                return Some(b);
            }
            above = p;
        }
        None
    }
}
