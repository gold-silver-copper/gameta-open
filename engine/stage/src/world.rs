//! One world for every demo's scenes: a camera place in real coordinates
//! (latitude, longitude, altitude in metres, negative under the sea) and
//! the conversions to the frames the scenes draw in: Earth-centred (globes),
//! local east-north-up metres (a city, a seafloor patch) and ecliptic
//! (the Sun, Moon and planets).
//!
//! Scenes hand over by scale: each [`Layer`] says over which altitudes it
//! can stand for the world, and a [`Journey`] picks, for a camera at an
//! altitude, the layer that shows it and how far into a hand-off it is.

/// Linear interpolation from `a` to `b` by `u`.
pub fn lerp(a: f64, b: f64, u: f64) -> f64 {
    a + (b - a) * u
}

/// Hermite smoothstep from `a` to `b` at `x` (0..1).
pub fn smooth(a: f64, b: f64, x: f64) -> f64 {
    if a == b {
        return if x < a { 0.0 } else { 1.0 };
    }
    let u = ((x - a) / (b - a)).clamp(0.0, 1.0);
    u * u * (3.0 - 2.0 * u)
}

/// Single-precision linear interpolation from `a` to `b` by `u`.
pub fn lerp32(a: f32, b: f32, u: f32) -> f32 {
    a + (b - a) * u
}

/// Single-precision Hermite smoothstep from `a` to `b` at `x` (0..1).
pub fn smooth32(a: f32, b: f32, x: f32) -> f32 {
    if a == b {
        return if x < a { 0.0 } else { 1.0 };
    }
    let u = ((x - a) / (b - a)).clamp(0.0, 1.0);
    u * u * (3.0 - 2.0 * u)
}

/// Unit vector on the globe for `(lat, lon)` degrees.
pub fn globe_dir(lat: f64, lon: f64) -> glam::DVec3 {
    V3::from_array(Geodetic::new(lat, lon, 0.0).to_globe())
}

/// The Earth's mean radius, metres.
pub const EARTH_RADIUS_M: f64 = 6_371_000.0;
/// The obliquity of the ecliptic (J2000), radians.
pub const OBLIQUITY: f64 = 0.409_092_8;

/// A place: degrees and metres above sea level.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Geodetic {
    pub lat: f64,
    pub lon: f64,
    pub alt_m: f64,
}

impl Geodetic {
    pub const fn new(lat: f64, lon: f64, alt_m: f64) -> Geodetic {
        Geodetic { lat, lon, alt_m }
    }

    /// Earth-centred, in Earth radii, on a sphere: y to the north pole,
    /// z through (0, 0), x through (0, 90 E) (the globes' convention).
    pub fn to_globe(self) -> [f64; 3] {
        let (la, lo) = (self.lat.to_radians(), self.lon.to_radians());
        let r = 1.0 + self.alt_m / EARTH_RADIUS_M;
        [
            r * la.cos() * lo.sin(),
            r * la.sin(),
            r * la.cos() * lo.cos(),
        ]
    }

    /// Back from [`Geodetic::to_globe`].
    pub fn from_globe(p: [f64; 3]) -> Geodetic {
        let [x, y, z] = p;
        let r = (x * x + y * y + z * z).sqrt().max(1e-12);
        Geodetic {
            lat: (y / r).clamp(-1.0, 1.0).asin().to_degrees(),
            lon: x.atan2(z).to_degrees(),
            alt_m: (r - 1.0) * EARTH_RADIUS_M,
        }
    }

    /// East, north, up metres from `origin` (flat near it: a city, a
    /// seafloor patch).
    pub fn to_enu(self, origin: Geodetic) -> [f64; 3] {
        let k = EARTH_RADIUS_M.to_radians();
        let east = (self.lon - origin.lon) * k * origin.lat.to_radians().cos();
        let north = (self.lat - origin.lat) * k;
        [east, north, self.alt_m - origin.alt_m]
    }

    /// Back from [`Geodetic::to_enu`].
    pub fn from_enu(enu: [f64; 3], origin: Geodetic) -> Geodetic {
        let k = EARTH_RADIUS_M.to_radians();
        Geodetic {
            lat: origin.lat + enu[1] / k,
            lon: origin.lon + enu[0] / (k * origin.lat.to_radians().cos().max(1e-9)),
            alt_m: origin.alt_m + enu[2],
        }
    }
}

/// An Earth-centred equatorial direction (x to the vernal equinox, z to
/// the north celestial pole) turned into ecliptic coordinates.
pub fn equatorial_to_ecliptic(v: [f64; 3]) -> [f64; 3] {
    let (s, c) = OBLIQUITY.sin_cos();
    [v[0], c * v[1] + s * v[2], -s * v[1] + c * v[2]]
}

/// A frame scenes draw in. Every one is right-handed with y up.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Space {
    /// Earth-centred and Earth-fixed, in Earth radii: y to the north pole,
    /// z through (0, 0), x through (0, 90 E) ([`Geodetic::to_globe`]).
    Globe,
    /// Metres round a place on the ground: x east, y up, z south.
    Local(Geodetic),
    /// Earth-centred ecliptic, in Earth radii: x to the vernal equinox, y
    /// to the north ecliptic pole. `era` is the Earth's rotation angle
    /// (radians) that turns the globe under it.
    Ecliptic { era: f64 },
}

type V3 = glam::DVec3;

impl Space {
    /// Metres in one unit of the space.
    pub fn metres(self) -> f64 {
        match self {
            Space::Local(_) => 1.0,
            Space::Globe | Space::Ecliptic { .. } => EARTH_RADIUS_M,
        }
    }

    /// The globe's directions of this space's x, y and z, and where its
    /// origin is on the globe.
    fn basis(self) -> ([V3; 3], V3) {
        match self {
            Space::Globe => ([V3::X, V3::Y, V3::Z], V3::ZERO),
            Space::Local(o) => {
                let (la, lo) = (o.lat.to_radians(), o.lon.to_radians());
                let up = V3::new(la.cos() * lo.sin(), la.sin(), la.cos() * lo.cos());
                let east = V3::new(lo.cos(), 0.0, -lo.sin());
                let north = up.cross(east);
                let s = 1.0 / EARTH_RADIUS_M;
                ([east * s, up * s, -north * s], V3::from_array(o.to_globe()))
            }
            Space::Ecliptic { era } => {
                // Ecliptic (x equinox, y north pole, z) -> equatorial
                // inertial -> Earth-fixed, in globe axes.
                let (so, co) = OBLIQUITY.sin_cos();
                let (st, ct) = era.sin_cos();
                let to_globe = |e: V3| {
                    // y up back to the ecliptic's own (X, Y, Z north).
                    let (ex, ey, ez) = (e.x, -e.z, e.y);
                    // Ecliptic to equatorial.
                    let (qx, qy, qz) = (ex, co * ey - so * ez, so * ey + co * ez);
                    // Inertial to Earth-fixed: turn back by the rotation angle.
                    let (fx, fy) = (qx * ct + qy * st, -qx * st + qy * ct);
                    // Earth-fixed (X lon 0, Y 90 E, Z pole) as globe axes.
                    V3::new(fy, qz, fx)
                };
                (
                    [to_globe(V3::X), to_globe(V3::Y), to_globe(V3::Z)],
                    V3::ZERO,
                )
            }
        }
    }

    /// A point of this space on the globe.
    pub fn to_globe(self, p: V3) -> V3 {
        let ([x, y, z], o) = self.basis();
        o + x * p.x + y * p.y + z * p.z
    }

    /// A point of the globe in this space.
    pub fn from_globe(self, g: V3) -> V3 {
        let ([x, y, z], o) = self.basis();
        let d = g - o;
        V3::new(
            d.dot(x) / x.length_squared(),
            d.dot(y) / y.length_squared(),
            d.dot(z) / z.length_squared(),
        )
    }

    /// A point of this space in `other`.
    pub fn convert(self, p: V3, other: Space) -> V3 {
        other.from_globe(self.to_globe(p))
    }
}

/// A camera in the world: where it is, what it looks at and its lens, in
/// the units of its [`Space`]. Scenes render "the world from this camera";
/// the engine turns it into the shared view uniforms.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Camera {
    pub space: Space,
    pub eye: V3,
    pub target: V3,
    pub up: V3,
    /// Vertical field of view, degrees.
    pub fov: f64,
    pub near: f64,
    /// The far plane; `None` is an infinite reversed-Z projection (depth
    /// cleared to 0, nearer is greater).
    pub far: Option<f64>,
}

impl Camera {
    pub fn look(
        space: Space,
        eye: V3,
        target: V3,
        up: V3,
        fov: f64,
        near: f64,
        far: Option<f64>,
    ) -> Camera {
        Camera {
            space,
            eye,
            target,
            up,
            fov,
            near,
            far,
        }
    }

    pub fn view(&self) -> glam::DMat4 {
        let up = if (self.target - self.eye).cross(self.up).length_squared() < 1e-24 {
            V3::Z
        } else {
            self.up
        };
        glam::dcamera::rh::view::look_at_mat4(self.eye, self.target, up)
    }

    /// Depth 0..1 (reversed and infinite without a far plane).
    pub fn proj(&self, aspect: f64) -> glam::DMat4 {
        let fov = self.fov.to_radians();
        let near = self.near.max(1e-9);
        match self.far {
            Some(far) => glam::dcamera::rh::proj::directx::perspective(
                fov,
                aspect.max(0.01),
                near,
                far.max(near * 1.001),
            ),
            None => glam::dcamera::rh::proj::directx::perspective_infinite_reverse(
                fov,
                aspect.max(0.01),
                near,
            ),
        }
    }

    pub fn view_proj(&self, aspect: f64) -> glam::Mat4 {
        (self.proj(aspect) * self.view()).as_mat4()
    }

    /// What its scene pass clears depth to.
    pub fn depth_clear(&self) -> f32 {
        if self.far.is_some() { 1.0 } else { 0.0 }
    }

    /// The same camera in `space`: the same place, gaze and lens, its
    /// planes rescaled to the new units.
    pub fn to_space(&self, space: Space) -> Camera {
        let from = self.space;
        let eye = from.convert(self.eye, space);
        let target = from.convert(self.target, space);
        let up = from.convert(self.eye + self.up, space) - eye;
        let k = from.metres() / space.metres();
        Camera {
            space,
            eye,
            target,
            up: up.normalize_or(V3::Y),
            fov: self.fov,
            near: self.near * k,
            far: self.far.map(|f| f * k),
        }
    }

    /// Where the eye is.
    pub fn place(&self) -> Geodetic {
        Geodetic::from_globe(self.space.to_globe(self.eye).to_array())
    }

    /// Globe orbit camera over `(lat, lon)` at `dist` Earth radii, looking at `target`.
    pub fn orbit_at(lat: f64, lon: f64, dist: f64, target: V3, fov: f64) -> Camera {
        Camera::look(
            Space::Globe,
            globe_dir(lat, lon) * dist,
            target,
            V3::Y,
            fov,
            (dist - 1.0).max(0.002) * 0.2,
            None,
        )
    }

    /// Globe orbit camera over `(lat, lon)` at `dist` Earth radii, looking at the centre.
    pub fn orbit(lat: f64, lon: f64, dist: f64, fov: f64) -> Camera {
        Camera::orbit_at(lat, lon, dist, V3::ZERO, fov)
    }

    /// Precomputed screen projector for `size` pixels (avoids recomputing `view_proj` per label).
    pub fn projector(&self, size: [u32; 2]) -> Projector {
        let aspect = f64::from(size[0]) / f64::from(size[1].max(1));
        Projector {
            vp: self.view_proj(aspect),
            w: size[0] as f32,
            h: size[1] as f32,
        }
    }

    /// Where `p` (in the camera's space) falls on a `size` frame, if in front and inside NDC `(-1..1)`.
    pub fn project(&self, p: V3, size: [u32; 2]) -> Option<(f32, f32)> {
        self.projector(size).project(p, 1.0)
    }

    /// Like [`Camera::project`], restricting NDC to `(-limit..limit)`.
    pub fn project_inset(&self, p: V3, size: [u32; 2], limit: f32) -> Option<(f32, f32)> {
        self.projector(size).project(p, limit)
    }

    /// Whether `p` is on the globe's near side from this camera (always true outside [`Space::Globe`]).
    pub fn facing(&self, p: V3) -> bool {
        !matches!(self.space, Space::Globe) || p.normalize_or(V3::Y).dot(self.eye - p) > 0.0
    }
}

/// Precomputed view-projection helper for projecting many world points onto a frame.
#[derive(Clone, Copy, Debug)]
pub struct Projector {
    vp: glam::Mat4,
    w: f32,
    h: f32,
}

impl Projector {
    pub fn project(&self, p: V3, limit: f32) -> Option<(f32, f32)> {
        let c = self.vp * p.as_vec3().extend(1.0);
        if c.w <= 0.0 {
            return None;
        }
        let (x, y) = (c.x / c.w, c.y / c.w);
        ((-limit..limit).contains(&x) && (-limit..limit).contains(&y))
            .then_some(((x * 0.5 + 0.5) * self.w, (0.5 - y * 0.5) * self.h))
    }
}

/// A scene that can stand for the world over a band of camera altitudes.
#[derive(Clone, Copy, Debug)]
pub struct Layer<K> {
    /// Which scene (the caller's own key).
    pub key: K,
    /// The altitudes it shows, metres: above `top` it hands over to the
    /// layer before, below `bottom` to the next.
    pub top: f64,
    pub bottom: f64,
}

/// Layers from the highest to the lowest, handing over by altitude.
pub struct Journey<K> {
    pub layers: Vec<Layer<K>>,
    /// How many times higher (or lower) than a hand-off altitude the
    /// hand-off starts (or ends): a cross-fade over that span of scale.
    pub blend: f64,
}

/// Where a camera altitude falls on a journey: its layer, and if it is
/// in a hand-off, the next layer and how far into it (0..1).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stage<K> {
    pub layer: K,
    pub next: Option<(K, f32)>,
}

impl<K: Copy> Journey<K> {
    /// The stage for a camera at `alt_m`.
    pub fn stage(&self, alt_m: f64) -> Option<Stage<K>> {
        let i = self
            .layers
            .iter()
            .position(|l| alt_m > l.bottom)
            .unwrap_or(self.layers.len().saturating_sub(1));
        let l = self.layers.get(i)?;
        let next = self.layers.get(i + 1).and_then(|n| {
            // Altitudes far below sea level count as metres down: the scale
            // runs on through zero by distance, not by ratio.
            let hand = l.bottom;
            let (a, b) = (hand + hand.abs().max(1.0) * (self.blend - 1.0), hand);
            (alt_m < a).then(|| (n.key, ((a - alt_m) / (a - b)).clamp(0.0, 1.0) as f32))
        });
        Some(Stage { layer: l.key, next })
    }
}

/// A camera altitude falling at a steady rate of scale from `top` to
/// `bottom` metres over `u` in 0..1 (a Powers of Ten move), then on
/// linearly below sea level.
pub fn dive(top: f64, bottom: f64, u: f64) -> f64 {
    let u = u.clamp(0.0, 1.0);
    if bottom > 0.0 {
        (top.ln() + (bottom.ln() - top.ln()) * u).exp()
    } else {
        // Down by ratio to 10 m, then straight on to `bottom`.
        let k = 0.85;
        if u < k {
            (top.ln() + (10f64.ln() - top.ln()) * u / k).exp()
        } else {
            10.0 + (bottom - 10.0) * (u - k) / (1.0 - k)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frames_round_trip() {
        let nyc = Geodetic::new(40.75, -73.99, 300.0);
        let back = Geodetic::from_globe(nyc.to_globe());
        assert!(
            (back.lat - nyc.lat).abs() < 1e-9
                && (back.lon - nyc.lon).abs() < 1e-9
                && (back.alt_m - nyc.alt_m).abs() < 1e-3
        );
        let near = Geodetic::new(40.76, -73.98, -20.0);
        let enu = near.to_enu(nyc);
        assert!(enu[0] > 0.0 && enu[1] > 0.0 && enu[2] == -320.0);
        let back = Geodetic::from_enu(enu, nyc);
        assert!((back.lat - near.lat).abs() < 1e-9 && (back.lon - near.lon).abs() < 1e-9);
        let pole = equatorial_to_ecliptic([0.0, 0.0, 1.0]);
        assert!((pole[2] - OBLIQUITY.cos()).abs() < 1e-12);
    }

    #[test]
    fn cameras_keep_their_place_across_spaces() {
        let nyc = Geodetic::new(40.75, -73.99, 0.0);
        let local = Camera::look(
            Space::Local(nyc),
            V3::new(10.0, 300.0, -20.0),
            V3::ZERO,
            V3::Y,
            50.0,
            1.0,
            None,
        );
        for space in [
            Space::Globe,
            Space::Ecliptic { era: 1.3 },
            Space::Local(Geodetic::new(40.0, -74.0, 0.0)),
        ] {
            let there = local.to_space(space);
            let back = there.to_space(local.space);
            assert!(
                (back.eye - local.eye).length() < 1e-3,
                "{space:?}: {:?}",
                back.eye
            );
            assert!((back.target - local.target).length() < 1e-3);
            assert!((there.place().alt_m - local.place().alt_m).abs() < 1.0);
        }
        // Up in a local space is away from the Earth's centre.
        let up = Space::Local(nyc).to_globe(V3::new(0.0, 1000.0, 0.0))
            - Space::Local(nyc).to_globe(V3::ZERO);
        assert!(up.normalize().dot(V3::from_array(nyc.to_globe())) > 0.999);
    }

    #[test]
    fn layers_hand_over_by_altitude() {
        let j = Journey {
            layers: vec![
                Layer {
                    key: 'm',
                    top: 4e8,
                    bottom: 2e7,
                },
                Layer {
                    key: 'g',
                    top: 2e7,
                    bottom: 2e3,
                },
                Layer {
                    key: 'c',
                    top: 2e3,
                    bottom: -1e4,
                },
            ],
            blend: 2.0,
        };
        assert_eq!(j.stage(1e8).map(|s| s.layer), Some('m'));
        assert_eq!(j.stage(1e8).and_then(|s| s.next), None);
        let s = j.stage(3e7);
        assert_eq!(s.map(|s| s.layer), Some('m'));
        assert!(matches!(s.and_then(|s| s.next), Some(('g', f)) if f > 0.0 && f < 1.0));
        assert_eq!(j.stage(1e5).map(|s| s.layer), Some('g'));
        assert_eq!(j.stage(-50.0).map(|s| s.layer), Some('c'));
        let path: Vec<f64> = (0..=10)
            .map(|i| dive(4e8, -100.0, f64::from(i) / 10.0))
            .collect();
        assert!(
            path.windows(2).all(|w| matches!(w, [a, b] if b < a)),
            "{path:?}"
        );
    }

    #[test]
    fn math_and_projection_helpers() {
        assert_eq!(lerp(2.0, 6.0, 0.25), 3.0);
        assert_eq!(smooth(0.0, 1.0, 0.5), 0.5);
        assert_eq!(smooth(1.0, 1.0, 1.0), 1.0);
        assert_eq!(smooth(1.0, 1.0, 0.5), 0.0);
        assert_eq!(smooth32(0.0, 1.0, 0.5), 0.5);
        let cam = Camera::orbit(0.0, 0.0, 3.0, 45.0);
        let front = globe_dir(0.0, 0.0);
        let back = globe_dir(0.0, 180.0);
        assert!(cam.facing(front) && !cam.facing(back));
        let (x, y) = cam.project(front, [1920, 1080]).unwrap();
        assert!((x - 960.0).abs() < 1.0 && (y - 540.0).abs() < 1.0);
    }
}
