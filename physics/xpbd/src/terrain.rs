//! The ground as a heightfield the solver samples. The game adapts its own ground to this trait
//! (borrego: `borrego-world`'s surface), so `xpbd` depends on no world crate.

use glam::DVec3;

use crate::Material;

/// The ground bodies rest on: at each point, the surface under it. Contacts assume slopes no
/// steeper than about 70°: a point is first tested against the height alone, and steeper ground is
/// met late. Shared by the threads islands run on, so it is `Sync`.
///
/// Each question names the point it is asked for, so a ground of more than one level (a road on a
/// bridge over another) answers each body with its own level: the highest surface the point is on
/// or a little sunk into. A ground of one level reads only `x` and `z`.
pub trait Terrain: Sync {
    /// Height of the surface under `at`.
    fn height(&self, at: DVec3) -> f64;
    /// Friction and bounce of the surface under `at`; combined with each collider's own.
    fn material(&self, at: DVec3) -> Material;
    /// The height of the surface under `at` and its unit upward normal. By default the normal is
    /// the slope from the height there to the heights 5 cm on along x and along z: three heights
    /// in all. A ground that knows its normal exactly, or works out both cheaper, gives them
    /// here.
    fn sample(&self, at: DVec3) -> (f64, DVec3) {
        let h = self.height(at);
        let along = |d: DVec3| (self.height(at + d * NORMAL_STEP) - h) / NORMAL_STEP;
        let n = DVec3::new(-along(DVec3::X), 1.0, -along(DVec3::Z));
        (h, n.normalize_or(DVec3::Y))
    }
}

/// How far on from a point the default normal takes its other two heights (m): short enough that
/// a kerb's face is seen only by the points within it.
const NORMAL_STEP: f64 = 0.05;

/// A flat plane through `point` with upward normal `normal`; a test and demo ground.
#[derive(Debug, Clone, Copy)]
pub struct Plane {
    pub point: DVec3,
    pub normal: DVec3,
    pub material: Material,
}

impl Plane {
    /// A plane through `point`, tilted about the z axis by `slope` radians (downhill towards +x).
    pub fn tilted(point: DVec3, slope: f64, material: Material) -> Plane {
        Plane {
            point,
            normal: DVec3::new(slope.sin(), slope.cos(), 0.0),
            material,
        }
    }
}

impl Terrain for Plane {
    fn height(&self, at: DVec3) -> f64 {
        let n = self.normal;
        if n.y.abs() < 1e-6 {
            return self.point.y;
        }
        self.point.y - (n.x * (at.x - self.point.x) + n.z * (at.z - self.point.z)) / n.y
    }
    fn sample(&self, at: DVec3) -> (f64, DVec3) {
        (self.height(at), self.normal)
    }
    fn material(&self, _at: DVec3) -> Material {
        self.material
    }
}

/// The surface point above or below `at` (on its level) and the unit normal there; None if the
/// terrain gives numbers that are not finite.
pub(crate) fn sample(terrain: &dyn Terrain, at: DVec3) -> Option<(DVec3, DVec3)> {
    let (h, n) = terrain.sample(at);
    let g = DVec3::new(at.x, h, at.z);
    let n = n.normalize_or_zero();
    (g.is_finite() && n != DVec3::ZERO).then_some((g, n))
}

/// The terrain point nearest `p` and the normal there: from the point straight below, twice
/// projected onto the tangent plane and sampled again (on `p`'s level). Under a wheel on a curved
/// slope the point straight below is off by about h''·(r·sin θ)²/2; the foot point is not.
pub(crate) fn foot(terrain: &dyn Terrain, p: DVec3) -> Option<(DVec3, DVec3)> {
    let (mut g, mut n) = sample(terrain, p)?;
    for _ in 0..2 {
        let q = p - n * (p - g).dot(n);
        (g, n) = sample(terrain, q.with_y(p.y))?;
    }
    Some((g, n))
}
