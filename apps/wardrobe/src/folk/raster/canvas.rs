//! What the rasterizer draws with: an [`Ink`] (a material as texels) and a
//! [`Canvas`] of a few solid shapes. Each writes, with every texel, how
//! near the eye it is and the way it faces: the nearest is the one seen,
//! and what is seen can be lit.

use super::{SPRITE_SIZE, SpriteSurface, ViewDir};
use crate::folk::material::{Material, Pattern};
use crate::folk::palette::{Ramp, SHADES, pack_normal};

pub(crate) type P = (f32, f32);

/// How a surface is drawn: a place in the palette, how much it glints and
/// glows, and the pattern that varies it from texel to texel.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Ink {
    pub ramp: u8,
    /// 0 (darkest) to 7.
    pub shade: f32,
    pub luster: f32,
    pub glow: f32,
    pub pattern: Pattern,
    /// The ramp of the pattern's highlights.
    pub accent: u8,
}

impl Ink {
    pub fn of(material: &Material) -> Ink {
        Ink {
            ramp: material.ramp,
            shade: f32::from(material.shade),
            luster: material.luster,
            glow: 0.0,
            pattern: material.pattern,
            accent: material.accent,
        }
    }

    pub fn flat((ramp, shade): (Ramp, u8)) -> Ink {
        Ink {
            ramp: ramp.index(),
            shade: f32::from(shade),
            luster: 0.0,
            glow: 0.0,
            pattern: Pattern::Smooth,
            accent: ramp.index(),
        }
    }

    /// The same ink `by` shades lighter (darker, when negative).
    pub fn lit(mut self, by: f32) -> Ink {
        self.shade = (self.shade + by).clamp(0.0, (SHADES - 1) as f32);
        self
    }

    /// The same ink with no pattern.
    pub fn plain(mut self) -> Ink {
        self.pattern = Pattern::Smooth;
        self
    }

    pub fn glowing(mut self, glow: f32) -> Ink {
        self.glow = glow;
        self
    }

    pub fn shiny(mut self, luster: f32) -> Ink {
        self.luster = luster;
        self
    }

    /// What the ink puts at texel (x, y): ramp, shade and luster. The
    /// pattern is a rule of the texel's place alone, so the same thing
    /// drawn twice is the same texels.
    fn texel(&self, x: i32, y: i32) -> (u8, f32, f32) {
        let chance = |salt: u64, i: i32, j: i32| seed::unit(seed::cell(0x0f01c, salt, i, j));
        let (mut ramp, mut shade, mut luster) = (self.ramp, self.shade, self.luster);
        match self.pattern {
            Pattern::Smooth => {}
            Pattern::Weave => {
                // Thread over thread: a twill's slanting rows.
                if (x + 2 * y).rem_euclid(5) == 0 {
                    shade -= 1.0;
                }
            }
            Pattern::Grain => {
                if chance(1, x, y) < 0.16 {
                    shade -= 1.0;
                }
            }
            Pattern::FurTuft => {
                // Hair lies in short strokes down the pelt.
                let tuft = chance(2, x, y.div_euclid(3) + x.rem_euclid(2));
                if tuft < 0.3 {
                    shade -= 1.0;
                } else if tuft > 0.72 {
                    shade += 1.5;
                    ramp = self.accent;
                }
            }
            Pattern::RingMail => {
                if (x + y).rem_euclid(2) == 0 {
                    shade += 1.0;
                    luster = (luster + 0.2).min(1.0);
                } else {
                    shade -= 1.0;
                    luster *= 0.4;
                }
            }
            Pattern::Hammered => {
                let dent = chance(3, x, y);
                if dent < 0.14 {
                    shade += 1.0;
                } else if dent > 0.9 {
                    shade -= 1.0;
                    ramp = self.accent;
                }
            }
            Pattern::WoodGrain => {
                if chance(4, x.div_euclid(3), y) < 0.3 {
                    shade -= 1.0;
                }
            }
            Pattern::Chiseled => {
                let face = chance(5, x.div_euclid(2), y.div_euclid(2));
                if face < 0.3 {
                    shade -= 1.0;
                } else if face > 0.8 {
                    shade += 1.0;
                }
            }
        }
        (ramp, shade.clamp(0.0, (SHADES - 1) as f32), luster)
    }
}

/// A place or a way in three dimensions.
pub(crate) type V3 = [f32; 3];

pub(crate) fn add([ax, ay, az]: V3, [bx, by, bz]: V3) -> V3 {
    [ax + bx, ay + by, az + bz]
}

pub(crate) fn sub([ax, ay, az]: V3, [bx, by, bz]: V3) -> V3 {
    [ax - bx, ay - by, az - bz]
}

pub(crate) fn mul([x, y, z]: V3, by: f32) -> V3 {
    [x * by, y * by, z * by]
}

pub(crate) fn dot([ax, ay, az]: V3, [bx, by, bz]: V3) -> f32 {
    ax * bx + ay * by + az * bz
}

pub(crate) fn cross([ax, ay, az]: V3, [bx, by, bz]: V3) -> V3 {
    [ay * bz - az * by, az * bx - ax * bz, ax * by - ay * bx]
}

/// `t` of the way from `a` to `b`.
pub(crate) fn mix(a: V3, b: V3, t: f32) -> V3 {
    add(a, mul(sub(b, a), t))
}

/// `v` at length one (straight out, when it has no length).
pub(crate) fn unit(v: V3) -> V3 {
    let len = dot(v, v).sqrt();
    if len < 1e-5 {
        [0.0, 0.0, 1.0]
    } else {
        mul(v, 1.0 / len)
    }
}

/// How a character's own space lies in the picture. The character's space
/// is x to their right, y up from the soles, z out of their chest, in
/// texels; the picture's is x right, y down, and z toward the eye. One
/// rule for all eight sides: the space is turned, never the picture.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Frame {
    /// Where the space's origin is in the picture.
    pub origin: P,
    /// How near the eye the origin is.
    pub z: f32,
    /// The eye's turn round the character from their front toward their
    /// right.
    pub sin: f32,
    pub cos: f32,
}

impl Frame {
    /// A way in the character's space as a way in the picture.
    pub fn turn(&self, [x, y, z]: V3) -> V3 {
        [z * self.sin - x * self.cos, -y, x * self.sin + z * self.cos]
    }

    /// A place in the character's space as a place in the picture.
    pub fn point(&self, p: V3) -> V3 {
        add(self.turn(p), [self.origin.0, self.origin.1, self.z])
    }

    /// The way a face of the character looks, as a texel stores it (x
    /// right, y up, z to the eye).
    pub fn normal(&self, [x, y, z]: V3) -> V3 {
        [z * self.sin - x * self.cos, y, x * self.sin + z * self.cos]
    }

    /// The same turn about another place.
    pub fn about(&self, [x, y, z]: V3) -> Frame {
        Frame {
            origin: (x, y),
            z,
            ..*self
        }
    }
}

/// One level of a turned shape ([`Canvas::lathe3`]): an ellipse lying
/// flat, in the frame's space.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Section {
    /// Its middle.
    pub x: f32,
    pub z: f32,
    /// Its half-widths across (x) and through (z).
    pub a: f32,
    pub b: f32,
    /// How far its skin leans up (1) or down (-1).
    pub slope: f32,
}

/// A level being asked for: `t` is 0 at the top row and 1 at the last,
/// `h` the row's height over the frame's origin.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Level {
    pub t: f32,
    pub h: f32,
}

/// A texel of a turned shape, before it is inked.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Hit {
    pub x: i32,
    pub y: i32,
    pub t: f32,
    pub h: f32,
    /// Where on the level's ellipse, each -1..=1: `ux` toward the
    /// character's right, `uz` toward their front.
    pub ux: f32,
    pub uz: f32,
    /// Where across the level as it is seen, -1 at its left edge to 1 at
    /// its right.
    pub across: f32,
    /// The far wall of a shell, seen from inside.
    pub inner: bool,
    pub screen_y: i32,
}

/// What a texel of a turned shape is drawn as.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Skin {
    pub ink: Ink,
    /// The turn of the way it faces round the upright, radians: the slope
    /// of a fold.
    pub twist: f32,
    /// How far it stands out of the shape (in, when negative), texels: a
    /// fold's ridge and its valley.
    pub lift: f32,
}

impl Skin {
    /// A fold of cloth: `wave` is where across it the texel is, radians (0
    /// the ridge, pi the valley), `deep` how many texels the ridge stands
    /// over the valley. The ridge is nearer and the valley further, the
    /// slopes between face apart, and the valley is in its own shade.
    pub fn fold(ink: Ink, wave: f32, deep: f32) -> Skin {
        let (slope, height) = wave.sin_cos();
        let shaded = if height < -0.72 && deep > 0.45 {
            ink.lit(-1.0)
        } else {
            ink
        };
        Skin {
            ink: shaded,
            twist: -slope * (0.38 * deep).min(0.75),
            lift: height * deep * 0.5,
        }
    }
}

impl From<Ink> for Skin {
    fn from(ink: Ink) -> Skin {
        Skin {
            ink,
            twist: 0.0,
            lift: 0.0,
        }
    }
}

/// How far a mark on a surface (a plate's rim, a clasp) stands proud of
/// it, so that it is seen by being nearer and for no other reason.
pub(crate) const PROUD: f32 = 0.2;

/// The elevation rotation is applied after yaw but before rasterizing.
#[derive(Clone, Copy)]
pub(super) struct Projection {
    sin: f32,
    cos: f32,
    ground: f32,
}

impl Projection {
    const BASE: f32 = SPRITE_SIZE[1] as f32 - 4.0;
    pub fn new(dir: ViewDir) -> Self {
        let (sin, cos) = dir.elevation().radians().sin_cos();
        Self {
            sin,
            cos,
            ground: dir.anchor()[1],
        }
    }

    // After yaw, x runs right, y down from the top and z towards the eye.
    pub fn point(self, [x, y, z]: V3) -> V3 {
        if self.sin == 0.0 {
            return [x, y, z];
        }
        let down = y - Self::BASE;
        [
            x,
            self.ground + down * self.cos + z * self.sin,
            z * self.cos - down * self.sin,
        ]
    }

    fn normal(self, [x, y, z]: V3) -> V3 {
        [x, y * self.cos - z * self.sin, y * self.sin + z * self.cos]
    }

    // Face marks and garment patterns are authored in upright rows.
    fn row(self, y: i32, z: f32) -> i32 {
        if self.sin == 0.0 {
            return y;
        }
        (Self::BASE + (y as f32 + 0.5 - self.ground) * self.cos - z * self.sin).floor() as i32
    }
}

#[derive(Clone, Copy)]
struct Wall {
    y: f32,
    z: f32,
    normal: V3,
    ink: Ink,
}

/// A sprite being drawn, and how near the eye each of its texels is. A
/// texel is written only by what is strictly nearer than what it holds,
/// so what is seen is what is in front, whatever order things are drawn
/// in.
pub(crate) struct Canvas {
    projection: Projection,
    pub surface: SpriteSurface,
    /// Larger is nearer the eye.
    depth: Vec<f32>,
    /// The box of every texel asked for, on the picture or off it:
    /// `[left, top, right, bottom]`, the last two one past the end.
    asked: Option<[i32; 4]>,
}

impl Canvas {
    pub fn new(width: u32, height: u32) -> Canvas {
        let surface = SpriteSurface::empty(width, height);
        let depth = vec![f32::NEG_INFINITY; surface.albedo.len()];
        Canvas {
            projection: Projection::new(ViewDir::FRONT),
            surface,
            depth,
            asked: None,
        }
    }

    pub fn figure(dir: ViewDir) -> Self {
        let [w, h] = dir.size();
        Self {
            projection: Projection::new(dir),
            ..Self::new(w, h)
        }
    }

    #[cfg(test)]
    pub fn measure(dir: ViewDir) -> Self {
        Self {
            projection: Projection::new(dir),
            ..Self::new(0, 0)
        }
    }

    /// The smallest box holding every texel that was asked for, whether
    /// the picture had room for it or not (`[left, top, right, bottom]`,
    /// the last two one past the end): where what was drawn reaches, as
    /// against [`SpriteSurface::bounds`], which is only what of it the
    /// picture kept.
    pub fn extent(&self) -> Option<[i32; 4]> {
        self.asked
    }

    /// A snapshot of the current depth buffer, for [`Canvas::written_since`].
    pub fn depths(&self) -> Vec<f32> {
        self.depth.clone()
    }

    /// Which texels received a nearer surface since `before` was taken.
    pub fn written_since(&self, before: &[f32]) -> Vec<bool> {
        self.depth
            .iter()
            .zip(before)
            .map(|(now, prev)| *now > *prev)
            .collect()
    }

    fn at(&self, x: i32, y: i32) -> Option<usize> {
        let (w, h) = (self.surface.width as i32, self.surface.height as i32);
        (x >= 0 && y >= 0 && x < w && y < h).then_some((y * w + x) as usize)
    }

    /// One texel of `ink` at depth `z`, facing `normal` (x right, y up, z
    /// to the eye), unless something nearer is there.
    pub fn put(&mut self, x: i32, y: i32, z: f32, ink: &Ink, normal: V3) {
        if z.is_finite() {
            let [left, top, right, bottom] = self.asked.unwrap_or([x, y, x, y]);
            self.asked = Some([
                left.min(x),
                top.min(y),
                right.max(x.saturating_add(1)),
                bottom.max(y.saturating_add(1)),
            ]);
        }
        let Some(k) = self.at(x, y) else { return };
        let Some(depth) = self.depth.get_mut(k) else {
            return;
        };
        if !z.is_finite() || z <= *depth {
            return;
        }
        *depth = z;
        let (ramp, shade, luster) = ink.texel(x, y);
        let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
        if let Some(texel) = self.surface.albedo.get_mut(k) {
            *texel = [ramp, byte(shade / (SHADES - 1) as f32), byte(luster), 255];
        }
        if let Some(texel) = self.surface.normal.get_mut(k) {
            // What is seen faces the eye, however its shape was turned.
            let [nx, ny, nz] = normal;
            let [nx, ny, nz] = pack_normal(unit([nx, ny, nz.max(0.0)]));
            *texel = [nx, ny, nz, byte(ink.glow)];
        }
    }

    /// One texel at a place, facing straight out.
    pub fn dot3(&mut self, p: V3, ink: &Ink) {
        let [x, y, z] = self.projection.point(p);
        self.put(x.floor() as i32, y.floor() as i32, z, ink, [0.0, 0.0, 1.0]);
    }

    /// A line one texel thick from `a` to `b`, with no gap in it.
    pub fn line3(&mut self, a: V3, b: V3, ink: &Ink) {
        let [dx, dy, _] = sub(self.projection.point(b), self.projection.point(a));
        let steps = dx.abs().max(dy.abs()).ceil().max(1.0);
        for k in 0..=steps as i32 {
            self.dot3(mix(a, b, k as f32 / steps), ink);
        }
    }

    /// A ball at `c` with radii `r` (across, down, toward the eye).
    pub fn sphere3(&mut self, c: V3, r: V3, ink: &Ink) {
        self.sphere3_by(c, r, &|_, _| *ink);
    }

    /// A ball whose ink is asked for texel by texel: what is marked on a
    /// face is marked on what stands out of it too.
    pub fn sphere3_by(
        &mut self,
        [cx, cy, cz]: V3,
        [rx, ry, rz]: V3,
        ink: &dyn Fn(i32, i32) -> Ink,
    ) {
        let p = self.projection;
        let [cx, cy, cz] = p.point([cx, cy, cz]);
        let (rx, ry) = (rx.max(0.5), ry.max(0.5));
        // The tilted ellipse in the depth plane: its projected radius,
        // centre-depth gradient and half depth at the middle.
        let height = (ry * p.cos).hypot(rz * p.sin);
        let drift = (rz * rz - ry * ry) * p.sin * p.cos / height;
        let depth = ry * rz / height;
        for y in (cy - height).floor() as i32..=(cy + height).ceil() as i32 {
            for x in (cx - rx).floor() as i32..=(cx + rx).ceil() as i32 {
                let (dx, dy) = ((x as f32 + 0.5 - cx) / rx, (y as f32 + 0.5 - cy) / height);
                let d = dx * dx + dy * dy;
                if d <= 1.0 {
                    let out = (1.0 - d).sqrt();
                    let z = cz + drift * dy + depth * out;
                    let normal = if p.sin == 0.0 {
                        [dx, -dy, out + 0.25]
                    } else {
                        unit([dx * depth / rx, (drift * out - depth * dy) / height, out])
                    };
                    self.put(x, y, z, &ink(x, p.row(y, z)), normal);
                }
            }
        }
    }

    /// A limb from `a` to `b`, round, `ra` thick at the one end and `rb`
    /// at the other. Thinner than a texel and a half it is a line.
    ///
    /// The limb is every ball between its two ends, the ball `t` of the
    /// way along being at `a + t (b - a)` and `ra + t (rb - ra)` round.
    /// A texel's ray meets the limb where it first meets any of them, so
    /// each texel is as near as the nearest of those balls is there, and
    /// faces the way that ball does.
    pub fn capsule3(&mut self, a: V3, b: V3, radii: (f32, f32), ink: &Ink) {
        if radii.0.max(radii.1) < 0.75 {
            self.line3(a, b, ink);
            return;
        }
        self.capsule3_by(a, b, radii, &|_, _| *ink);
    }

    /// A limb whose ink is asked for texel by texel, however thin it is.
    pub fn capsule3_by(
        &mut self,
        a: V3,
        b: V3,
        (ra, rb): (f32, f32),
        ink: &dyn Fn(i32, i32) -> Ink,
    ) {
        let (a, b) = (self.projection.point(a), self.projection.point(b));
        let ([ax, ay, az], [bx, by, _]) = (a, b);
        let [dx, dy, dz] = sub(b, a);
        let dr = rb - ra;
        // The ball at `t` reaches `dz t + sqrt(g(t))` toward the eye on a
        // ray, where `g(t) = ga t^2 + gb t + gc` is its radius squared
        // less the ray's distance from its middle squared.
        let ga = dr * dr - dx * dx - dy * dy;
        // Where that is greatest, `g'(t)^2 = 4 dz^2 g(t)`: a quadratic
        // `qa t^2 + qb t + qc` in `t`.
        let spread = ga - dz * dz;
        let r = ra.max(rb);
        let (x0, x1) = (ax.min(bx) - r, ax.max(bx) + r);
        let (y0, y1) = (ay.min(by) - r, ay.max(by) + r);
        for y in y0.floor() as i32..=y1.ceil() as i32 {
            for x in x0.floor() as i32..=x1.ceil() as i32 {
                let (px, py) = (x as f32 + 0.5 - ax, y as f32 + 0.5 - ay);
                let gb = 2.0 * (ra * dr + px * dx + py * dy);
                let gc = ra * ra - px * px - py * py;
                let (qa, qb) = (
                    4.0 * f64::from(ga) * f64::from(spread),
                    4.0 * f64::from(gb) * f64::from(spread),
                );
                let qc = f64::from(gb) * f64::from(gb)
                    - 4.0 * f64::from(dz) * f64::from(dz) * f64::from(gc);
                // The ends, the peak of g(t), and wherever between them a ball is nearest.
                let mut at = [
                    0.0,
                    1.0,
                    if ga.abs() > 1e-12 {
                        -gb / (2.0 * ga)
                    } else {
                        f32::NAN
                    },
                    f32::NAN,
                    f32::NAN,
                ];
                if qa.abs() > 1e-18 {
                    let root = (qb * qb - 4.0 * qa * qc).max(0.0).sqrt();
                    at[3] = ((-qb + root) / (2.0 * qa)) as f32;
                    at[4] = ((-qb - root) / (2.0 * qa)) as f32;
                } else if qb.abs() > 1e-18 {
                    at[3] = (-qc / qb) as f32;
                }
                let mut hit: Option<(f32, f32)> = None;
                for t in at {
                    let g = (ga * t + gb) * t + gc;
                    // A NaN is not within the limb.
                    if !(0.0..=1.0).contains(&t) || g < 0.0 {
                        continue;
                    }
                    let z = az + dz * t + g.sqrt();
                    if hit.is_none_or(|(nearest, _)| z > nearest) {
                        hit = Some((z, t));
                    }
                }
                if let Some((z, t)) = hit {
                    // Out from the middle of the ball that is met.
                    let out = [px - dx * t, py - dy * t, z - az - dz * t];
                    self.put(
                        x,
                        y,
                        z,
                        &ink(x, self.projection.row(y, z)),
                        [out[0], -out[1], out[2]],
                    );
                }
            }
        }
    }

    /// A flat plate with corners `points` (all in one plane), each texel
    /// as near as the plane is there; its rim is drawn in `rim` so that it
    /// is seen even edge on.
    pub fn plate3(&mut self, points: &[V3], ink: &Ink, rim: &Ink) {
        let projection = self.projection;
        let projected = || points.iter().map(|&p| projection.point(p));
        let sides = || projected().zip(projected().cycle().skip(1));
        // The plane's own facing, from all its corners (Newell's rule).
        let mut facing = [0.0; 3];
        let mut middle = [0.0; 3];
        for (a, b) in sides() {
            facing = add(facing, cross(a, b));
            middle = add(middle, mul(a, 1.0 / points.len().max(1) as f32));
        }
        let [fx, fy, fz] = unit(facing);
        let (mut x0, mut x1) = (f32::INFINITY, f32::NEG_INFINITY);
        let (mut y0, mut y1) = (f32::INFINITY, f32::NEG_INFINITY);
        let (mut z0, mut z1) = (f32::INFINITY, f32::NEG_INFINITY);
        for [x, y, z] in projected() {
            (x0, x1) = (x0.min(x), x1.max(x));
            (y0, y1) = (y0.min(y), y1.max(y));
            (z0, z1) = (z0.min(z), z1.max(z));
        }
        if !(x0.is_finite() && x1.is_finite() && y0.is_finite() && y1.is_finite()) {
            return;
        }
        if fz.abs() > 0.05 {
            let toward = fz.signum();
            let normal = [fx * toward, -fy * toward, fz * toward];
            let [mx, my, mz] = middle;
            for y in y0.floor() as i32..=y1.ceil() as i32 {
                for x in x0.floor() as i32..=x1.ceil() as i32 {
                    let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
                    // Inside when a ray to the right crosses the outline
                    // an odd number of times.
                    let crossings = sides()
                        .filter(|([ax, ay, _], [bx, by, _])| {
                            (*ay > py) != (*by > py) && px < ax + (py - ay) / (by - ay) * (bx - ax)
                        })
                        .count();
                    if crossings % 2 == 1 {
                        let z = mz - (fx * (px - mx) + fy * (py - my)) / fz;
                        self.put(x, y, z.clamp(z0, z1), ink, normal);
                    }
                }
            }
        }
        for (a, b) in points.iter().zip(points.iter().cycle().skip(1)) {
            self.line3(add(*a, [0.0, 0.0, PROUD]), add(*b, [0.0, 0.0, PROUD]), rim);
        }
    }

    // Join consecutive cross-sections in a column. Interpolate depth
    // before testing visibility, never colours of a finished sprite.
    fn strip(&mut self, x: i32, a: Wall, b: Wall) {
        let dy = b.y - a.y;
        for y in a.y.min(b.y).floor() as i32..=a.y.max(b.y).floor() as i32 {
            let t = if dy.abs() < 1e-5 {
                1.0
            } else {
                ((y as f32 + 0.5 - a.y) / dy).clamp(0.0, 1.0)
            };
            let wall = if t < 0.5 { a } else { b };
            self.put(
                x,
                y,
                a.z + (b.z - a.z) * t,
                &wall.ink,
                mix(a.normal, b.normal, t),
            );
        }
    }

    /// A shape turned about an upright line: from `top` down to `bottom`
    /// (heights over the frame's origin) a row of texels for each level,
    /// each level an ellipse `section` gives. `paint` inks each texel, or
    /// leaves it out, and may twist the way it faces round the upright and
    /// lift it off the shape (a fold). The near wall is drawn; with `both`, the far wall's inside
    /// too, for a shell that is open (a cloak).
    pub fn lathe3(
        &mut self,
        f: &Frame,
        (top, bottom): (f32, f32),
        both: bool,
        section: impl Fn(Level) -> Section,
        paint: impl Fn(&Hit) -> Option<Skin>,
    ) {
        let (y0, y1) = (
            (f.origin.1 - top).round() as i32,
            (f.origin.1 - bottom).round() as i32,
        );
        let (s, c) = (f.sin, f.cos);
        let p = self.projection;
        let tilted = p.sin != 0.0;
        let mut previous = [[None; 2]; SPRITE_SIZE[0] as usize];
        // Start at the end facing the observer. In a curved solid each
        // column first reaches the surface at a different height.
        let mut prior: Option<std::ops::RangeInclusive<f32>> = None;
        for row in 0..y1 - y0 {
            let y = if p.sin < 0.0 { y1 - 1 - row } else { y0 + row };
            let t = (y - y0) as f32 / (y1 - y0 - 1).max(1) as f32;
            // An inclined ray sees the ends. Keep the actual heights of
            // nested shells, even when a cap and the hair underneath
            // would round to the same row in the eye-level drawing.
            let h = if tilted {
                top + (bottom - top) * t
            } else {
                f.origin.1 - (y as f32 + 0.5)
            };
            let down = f.origin.1 - h;
            let sec = section(Level { t, h });
            let (a, b) = (sec.a.max(0.3), sec.b.max(0.3));
            let slope = sec.slope.clamp(-0.95, 0.95);
            let level = (1.0 - slope * slope).sqrt();
            let cx = f.origin.0 + sec.z * s - sec.x * c;
            let cz = f.z + sec.x * s + sec.z * c;
            // Half its width as seen from here.
            let half = ((a * c).powi(2) + (b * s).powi(2)).sqrt();
            let reach = half.max(0.5);
            for x in (cx - reach).floor() as i32..=(cx + reach).ceil() as i32 {
                let u = x as f32 + 0.5 - cx;
                if u.abs() > reach {
                    continue;
                }
                let u = u.clamp(-half * 0.999, half * 0.999);
                // Where the texel's ray meets the ellipse: v along the ray.
                let (ia, ib) = (1.0 / (a * a), 1.0 / (b * b));
                let qa = s * s * ia + c * c * ib;
                let qb = 2.0 * u * s * c * (ib - ia);
                let qc = u * u * (c * c * ia + s * s * ib) - 1.0;
                let root = (qb * qb - 4.0 * qa * qc).max(0.0).sqrt();
                let walls = [(1.0, false), (-1.0, true)];
                let mut current = [None; 2];
                for ((sign, far), slot) in walls
                    .into_iter()
                    .zip(&mut current)
                    .take(if both || tilted { 2 } else { 1 })
                {
                    let v = (-qb + sign * root) / (2.0 * qa);
                    let (px, pz) = (v * s - u * c, u * s + v * c);
                    let (ux, uz) = (px / a, pz / b);
                    let [nx, _, nz] = unit([ux / a, 0.0, uz / b]);
                    let outside = f.normal([nx * level, slope, nz * level]);
                    let inner = both
                        && if tilted {
                            p.normal(outside)[2] < 0.0
                        } else {
                            far
                        };
                    let [_, sy, _] = p.point([0.0, down, cz + v]);
                    let hit = Hit {
                        screen_y: sy.floor() as i32,
                        x,
                        y,
                        t,
                        h,
                        ux,
                        uz,
                        across: u / half,
                        inner,
                    };
                    let Some(Skin { ink, twist, lift }) = paint(&hit) else {
                        continue;
                    };
                    let (ts, tc) = twist.sin_cos();
                    let (nx, nz) = (nx * tc - nz * ts, nx * ts + nz * tc);
                    let wall = if inner { -level } else { level };
                    let normal = f.normal([
                        nx * wall,
                        if tilted && inner { -slope } else { slope },
                        nz * wall,
                    ]);
                    let z = cz + v + lift * sign;
                    if !tilted {
                        self.put(x, y, z, &ink, normal);
                        continue;
                    }
                    let [_, sy, sz] = p.point([0.0, down, z]);
                    *slot = Some(Wall {
                        y: sy,
                        z: sz,
                        normal: p.normal(normal),
                        ink,
                    });
                }
                if !tilted {
                    continue;
                }
                let Some(last) = previous.get_mut(x as usize) else {
                    continue;
                };
                for (before, now) in last.iter_mut().zip(current) {
                    if let Some(b) = now {
                        let a = before
                            .take()
                            .filter(|(before, _)| *before == row - 1)
                            .map_or(b, |(_, a)| a);
                        self.strip(x, a, b);
                        *before = Some((row, b));
                    }
                }
                // Close solid ends and the poles of curved shells, not
                // the open mouths of cloaks and head bands.
                if let [Some(mut near), Some(mut far)] = current {
                    let entering = prior
                        .as_ref()
                        .is_none_or(|span| !span.contains(&(x as f32 + 0.5)));
                    if entering && (!both || slope * p.sin > 0.0) {
                        if row == 0 {
                            let normal = p.normal([0.0, p.sin.signum(), 0.0]);
                            near.normal = normal;
                            far.normal = normal;
                        }
                        self.strip(x, near, far);
                    }
                }
            }
            prior = Some(cx - reach..=cx + reach);
        }
    }
}

/// A frame to draw a held thing in, in the picture's space (x right, y
/// down, z toward the eye): where the hand is, the way the thing points
/// from there, the way its edge faces, the way its flat looks, and how
/// many texels one of its units is.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Axis {
    pub origin: V3,
    /// Unit length, toward the thing's tip.
    pub along: V3,
    /// Unit length, square to `along`: the way a bit or a blade's edge is.
    pub edge: V3,
    /// Unit length, square to both: a shield's face looks this way.
    pub out: V3,
    pub scale: f32,
    /// The turn (sine and cosine) of what is round and hangs upright.
    pub spin: (f32, f32),
}

impl Axis {
    /// The place `a` units along and `b` to the edge's side.
    pub fn at(&self, a: f32, b: f32) -> V3 {
        self.at3(a, b, 0.0)
    }

    /// The place `a` units along, `b` to the edge's side and `o` off the
    /// flat.
    pub fn at3(&self, a: f32, b: f32, o: f32) -> V3 {
        let way = add(add(mul(self.along, a), mul(self.edge, b)), mul(self.out, o));
        add(self.origin, mul(way, self.scale))
    }

    /// `units` of the thing as texels.
    pub fn px(&self, units: f32) -> f32 {
        units * self.scale
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::folk::palette::unpack_normal;

    /// A limb two texels thick that rises toward the eye as it goes right.
    const LIMB: (V3, V3) = ([10.5, 10.5, 0.0], [15.5, 10.5, 10.0]);
    const SIZE: u32 = 26;

    fn limb() -> Ink {
        Ink::flat((Ramp::Gold, 5))
    }

    fn wall() -> Ink {
        Ink::flat((Ramp::Stone, 3))
    }

    fn ramp(c: &Canvas, x: u32, y: u32) -> Option<u8> {
        c.surface.texel(x, y).map(|(albedo, _)| albedo[0])
    }

    fn depth(c: &Canvas, x: i32, y: i32) -> f32 {
        c.at(x, y)
            .and_then(|k| c.depth.get(k).copied())
            .unwrap_or(f32::NEG_INFINITY)
    }

    #[test]
    fn depth_along_an_inclined_ray_selects_the_nearer_solid_in_either_order() {
        for elevation in super::super::Elevation::ALL {
            let dir = ViewDir::FRONT.at(elevation);
            let (rise, run) = elevation.radians().sin_cos();
            for order in [[-1.0, 1.0], [1.0, -1.0]] {
                let mut canvas = Canvas::figure(dir);
                for distance in order {
                    let at = [48.0, 80.0 - 10.0 * distance * rise, 10.0 * distance * run];
                    let ink = if distance > 0.0 { limb() } else { wall() };
                    canvas.sphere3(at, [4.0; 3], &ink);
                }
                let [x, y, _] = canvas.projection.point([48.0, 80.0, 0.0]);
                assert_eq!(ramp(&canvas, x as u32, y as u32), Some(Ramp::Gold as u8));
            }
        }
    }

    /// A limb is every ball between its ends: each texel is as near as
    /// the nearest of them is on its ray, whichever way the limb slants
    /// and tapers, and nothing is drawn where no ball is.
    #[test]
    fn a_limb_is_as_near_as_its_skin_on_every_ray() {
        let limbs = [
            (LIMB.0, LIMB.1, (2.0, 2.0)),
            (LIMB.1, LIMB.0, (2.0, 2.0)),
            ([6.0, 20.0, 3.0], [19.0, 5.0, -8.0], (3.5, 1.0)),
            ([13.0, 13.0, -6.0], [13.2, 13.1, 9.0], (1.0, 4.0)),
            ([8.0, 12.0, 2.0], [18.0, 12.0, 2.0], (1.5, 3.0)),
        ];
        for (a, b, (ra, rb)) in limbs {
            let mut c = Canvas::new(SIZE, SIZE);
            c.capsule3(a, b, (ra, rb), &limb());
            let what = format!("{a:?} to {b:?}");
            for y in 0..SIZE as i32 {
                for x in 0..SIZE as i32 {
                    let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
                    // The nearest of many balls along it, one by one.
                    let ball = |k: i32| {
                        let t = k as f32 / 4000.0;
                        let [mx, my, mz] = mix(a, b, t);
                        let r = ra + (rb - ra) * t;
                        let g = r * r - (px - mx).powi(2) - (py - my).powi(2);
                        (g >= 0.0).then(|| mz + g.sqrt())
                    };
                    let nearest = (0..=4000)
                        .filter_map(ball)
                        .fold(f32::NEG_INFINITY, f32::max);
                    let drawn = depth(&c, x, y);
                    if nearest.is_finite() {
                        assert!((drawn - nearest).abs() < 0.02, "{what} at {x},{y}");
                    } else {
                        // No sampled ball is on the ray: at most the
                        // limb's very edge is.
                        assert!(!drawn.is_finite() || ball_edge(a, b, (ra, rb), (px, py)));
                    }
                }
            }
        }
        let mut c = Canvas::new(SIZE, SIZE);
        c.capsule3(LIMB.0, LIMB.1, (2.0, 2.0), &limb());
        // On its middle line the skin is square to the limb, not to the
        // picture: it leans back toward the far end.
        assert!(depth(&c, 12, 10) >= 7.73, "{}", depth(&c, 12, 10));
        let Some((_, [nx, ny, nz, _])) = c.surface.texel(12, 10) else {
            panic!("the limb is drawn on its middle line");
        };
        let [nx, ny, nz] = unpack_normal([nx, ny, nz]);
        let square = dot([nx, -ny, nz], unit(sub(LIMB.1, LIMB.0)));
        assert!(
            square.abs() < 0.05 && nx < -0.5 && nz > 0.2,
            "{nx} {ny} {nz}"
        );
    }

    /// Whether a ray is within a hair of the limb's outline.
    fn ball_edge(a: V3, b: V3, (ra, rb): (f32, f32), (px, py): (f32, f32)) -> bool {
        (0..=4000).any(|k| {
            let t = k as f32 / 4000.0;
            let [mx, my, _] = mix(a, b, t);
            let r = ra + (rb - ra) * t + 0.01;
            r * r >= (px - mx).powi(2) + (py - my).powi(2)
        })
    }

    /// A slanted limb through a wall: each is seen where it is the nearer,
    /// whichever is drawn first.
    #[test]
    fn the_nearer_of_a_limb_and_a_wall_is_seen_in_either_order() {
        let plate = [
            [6.0, 5.0, 7.0],
            [20.0, 5.0, 7.0],
            [20.0, 16.0, 7.0],
            [6.0, 16.0, 7.0],
        ];
        let draw = |limb_first: bool| {
            let mut c = Canvas::new(SIZE, SIZE);
            for step in [limb_first, !limb_first] {
                if step {
                    c.capsule3(LIMB.0, LIMB.1, (2.0, 2.0), &limb());
                } else {
                    c.plate3(&plate, &wall(), &wall());
                }
            }
            c
        };
        let (first, last) = (draw(true), draw(false));
        assert_eq!(first.surface, last.surface);
        assert_eq!(first.depth, last.depth);
        let (gold, stone) = (Ramp::Gold.index(), Ramp::Stone.index());
        // Where the limb has risen past the wall it is seen; where it is
        // still behind, the wall is.
        assert_eq!(ramp(&first, 12, 10), Some(gold));
        assert_eq!(ramp(&first, 15, 10), Some(gold));
        assert_eq!(ramp(&first, 9, 10), Some(stone));
        assert_eq!(ramp(&first, 12, 14), Some(stone));
        // A very short horizontal capsule grazing a texel between its ends
        // must still hit (small quadratic coefficients must not drop it).
        let mut short = Canvas::new(SIZE, SIZE);
        short.capsule3(
            [10.5 - 1.0 / 128.0, 9.5 + 1.0 / 65536.0, 0.0],
            [10.5 + 1.0 / 128.0, 9.5 + 1.0 / 65536.0, 0.0],
            (1.0, 1.0),
            &limb(),
        );
        assert_eq!(ramp(&short, 10, 10), Some(gold));
    }

    /// What is further never replaces what is nearer, by however little
    /// and in whichever order; of two things exactly as near, the first.
    #[test]
    fn a_texel_is_taken_only_by_what_is_strictly_nearer() {
        let (gold, stone) = (Ramp::Gold.index(), Ramp::Stone.index());
        let out = [0.0, 0.0, 1.0];
        for near_first in [true, false] {
            let mut c = Canvas::new(4, 4);
            let puts = [(1.0, limb()), (0.99, wall())];
            let order = if near_first { [0, 1] } else { [1, 0] };
            for (z, ink) in order.map(|k| puts[k]) {
                c.put(1, 1, z, &ink, out);
            }
            assert_eq!(ramp(&c, 1, 1), Some(gold), "near first: {near_first}");
            assert_eq!(depth(&c, 1, 1), 1.0);
        }
        let mut c = Canvas::new(4, 4);
        c.put(2, 2, 1.0, &wall(), out);
        c.put(2, 2, 1.0, &limb(), out);
        c.put(2, 2, f32::NAN, &limb(), out);
        assert_eq!(ramp(&c, 2, 2), Some(stone));
        c.put(2, 2, 1.01, &limb(), out);
        assert_eq!(ramp(&c, 2, 2), Some(gold));
    }
}
