//! The climber's gear, old Norwegian kit made the demoscene way: every
//! piece is a parametric surface (lathes, sweeps along curves,
//! superellipsoids) generated in code, with a material id the shader
//! turns into ash and hickory grain, pine tar, cane, forged iron, leather,
//! willow, knitted wool and hemp rope. No asset files.

use glam::{Vec2, Vec3};
use mesh::Mesh;

/// What a gear surface is made of (the shader's `fs_gear` reads these).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Mat {
    /// Wood soaked in pine tar: the ski's base and edges.
    Tar = 1,
    /// Forged iron, worn bright where it rubs.
    Steel = 2,
    /// Cane: pale, glossy, with dark nodes.
    Cane = 3,
    /// Knitted wool in a Selbu pattern: the mittens.
    Mitten = 4,
    /// Ash and hickory: grain running along the piece.
    Wood = 5,
    /// Woven willow.
    Wicker = 6,
    Leather = 7,
    /// Plain knitted wool in the tint: the sleeves.
    Wool = 8,
    /// Twisted hemp.
    Rope = 9,
    /// Ski tracks pressed into the snow.
    Track = 11,
    /// Granite carved with a serpent band and runes, worn red paint.
    Rune = 12,
    /// Snow lying on things.
    Snow = 13,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct GearVertex {
    pub pos: [f32; 3],
    pub normal: [f32; 3],
    pub uv: [f32; 2],
    pub mat: f32,
}

impl mesh::Vertex for GearVertex {
    fn corner(&self) -> mesh::Corner {
        mesh::Corner {
            p: self.pos.into(),
            n: self.normal.into(),
        }
    }

    fn at(self, c: mesh::Corner) -> GearVertex {
        GearVertex {
            pos: c.p.into(),
            normal: c.n.into(),
            ..self
        }
    }
}

/// A piece of gear being made of surfaces.
#[derive(Default)]
pub struct Builder {
    pub mesh: Mesh<GearVertex>,
}

impl Builder {
    /// A grid surface `f(u, v)` over `nu` x `nv` quads, u and v in 0..1;
    /// normals from the surface's own derivatives. `uv_scale` stretches
    /// the texture coordinates (metres along, around).
    pub fn surface(
        &mut self,
        nu: usize,
        nv: usize,
        mat: Mat,
        uv_scale: Vec2,
        f: impl Fn(f32, f32) -> Vec3,
    ) {
        let base = self.mesh.vertices.len() as u32;
        let e = 1e-3;
        for j in 0..=nv {
            for i in 0..=nu {
                let (u, v) = (i as f32 / nu as f32, j as f32 / nv as f32);
                let p = f(u, v);
                let du = f((u + e).min(1.0), v) - f((u - e).max(0.0), v);
                let dv = f(u, (v + e).min(1.0)) - f(u, (v - e).max(0.0));
                let n = du.cross(dv).normalize_or(Vec3::Y);
                self.mesh.vertices.push(GearVertex {
                    pos: p.to_array(),
                    normal: n.to_array(),
                    uv: [u * uv_scale.x, v * uv_scale.y],
                    mat: mat as u8 as f32,
                });
            }
        }
        // Each cell two triangles; where the surface closes to a point (a
        // pole, a lathe's tip) two of a cell's corners are one, and only
        // the triangle its corners make is drawn.
        let row = (nu + 1) as u32;
        let at = |k: u32| {
            self.mesh
                .vertices
                .get(k as usize)
                .map_or(Vec3::ZERO, |v| Vec3::from(v.pos))
        };
        let mut tris = Vec::new();
        for j in 0..nv as u32 {
            for i in 0..nu as u32 {
                let a = base + j * row + i;
                for t in [[a, a + 1, a + row], [a + 1, a + row + 1, a + row]] {
                    if !mesh::degenerate(t.map(at)) {
                        tris.extend_from_slice(&t);
                    }
                }
            }
        }
        self.mesh.indices.extend(tris);
    }

    /// A lathe: `profile(t)` gives (radius, height) for t in 0..1, turned
    /// about the y axis.
    pub fn lathe(
        &mut self,
        segs: usize,
        steps: usize,
        mat: Mat,
        uv: Vec2,
        profile: impl Fn(f32) -> (f32, f32),
    ) {
        self.surface(steps, segs, mat, uv, |t, a| {
            let (r, y) = profile(t);
            // (Round a closed section, the last ring is the first.)
            let ang = a.fract() * std::f32::consts::TAU;
            Vec3::new(ang.cos() * r, y, ang.sin() * r)
        });
    }

    /// A sweep: a cross-section `section(t, angle)` -> (x, y) offsets in the
    /// path's frame, carried along `path(t)` with `up` as the frame's guide.
    pub fn sweep(
        &mut self,
        (steps, segs): (usize, usize),
        mat: Mat,
        uv: Vec2,
        up: Vec3,
        path: impl Fn(f32) -> Vec3,
        section: impl Fn(f32, f32) -> Vec2,
    ) {
        self.surface(steps, segs, mat, uv, |t, a| {
            let p = path(t);
            let tan = (path((t + 1e-3).min(1.0)) - path((t - 1e-3).max(0.0))).normalize_or(Vec3::Z);
            let side = tan.cross(up).normalize_or(Vec3::X);
            let nup = side.cross(tan);
            // (Round a closed section, the last ring is the first.)
            let s = section(t, a.fract() * std::f32::consts::TAU);
            p + side * s.x + nup * s.y
        });
    }

    /// A superellipsoid: half-sizes `r`, squareness `e` (1 a sphere, small
    /// a rounded box), centred at `c`.
    pub fn blob(&mut self, c: Vec3, r: Vec3, e: f32, mat: Mat, uv: Vec2) {
        let sp = signed_power;
        self.surface(16, 24, mat, uv, |u, v| {
            let lat = (u - 0.5) * std::f32::consts::PI;
            // (Round its middle, the last ring is the first.)
            let lon = v.fract() * std::f32::consts::TAU;
            let (cl, sl) = (lat.cos(), lat.sin());
            Vec3::new(
                sp(cl, e) * sp(lon.cos(), e) * r.x,
                sp(sl, e) * r.y,
                sp(cl, e) * sp(lon.sin(), e) * r.z,
            ) + c
        });
    }

    pub fn done(self) -> Mesh<GearVertex> {
        self.mesh
    }
}

/// A rounded rectangle's outline at angle `a`: half-width `w`, half-height
/// `h`, corner squareness from the power.
fn rrect(a: f32, w: f32, h: f32) -> Vec2 {
    let p = 0.3;
    Vec2::new(signed_power(a.cos(), p) * w, signed_power(a.sin(), p) * h)
}

/// `x` to the power `p`, keeping its sign: a superellipse's coordinate. A
/// sine or cosine within a float's rounding of zero is zero (a power under
/// one would blow its error up, and a point would be a ring).
fn signed_power(x: f32, p: f32) -> f32 {
    if x.abs() <= f32::EPSILON {
        0.0
    } else {
        x.signum() * x.abs().powf(p)
    }
}

/// A wooden ski with its binding and boot: tip at +z, binding at the
/// origin. A long ash plank, little sidecut, the tip steamed up into a
/// curl, a tarred base; a toe iron with a leather strap over the toe and a
/// leather heel strap round a leather boot.
pub fn ski() -> Mesh<GearVertex> {
    let mut b = Builder::default();
    let (tail, tip) = (-0.95, 1.25);
    let along = |t: f32| tail + (tip - tail) * t;
    let width = |z: f32| {
        let w = 0.038 + 0.004 * (z / 1.1).powi(2);
        // the tip narrows to a point as it curls up
        let nose = 1.0 - ((z - 1.0) / 0.25).clamp(0.0, 1.0).powi(2) * 0.7;
        w * nose
    };
    let lift = |z: f32| {
        let t = ((z - 0.85) / 0.4).clamp(0.0, 1.0);
        t * t * t * 0.2 + 0.004 * (1.0 - (z / 1.0).powi(2)).max(0.0)
    };
    let thick = |z: f32| 0.012 * (1.0 - 0.45 * ((z.abs() - 0.3) / 0.8).clamp(0.0, 1.0));
    // the plank's top, its tarred underside
    b.sweep(
        (80, 16),
        Mat::Wood,
        Vec2::new(2.2, 0.1),
        Vec3::Y,
        |t| Vec3::new(0.0, lift(along(t)), along(t)),
        |t, a| {
            let z = along(t);
            let s = rrect(a, width(z), thick(z));
            Vec2::new(s.x, s.y.max(-thick(z) * 0.3))
        },
    );
    b.sweep(
        (80, 4),
        Mat::Tar,
        Vec2::new(2.2, 0.1),
        Vec3::Y,
        |t| Vec3::new(0.0, lift(along(t)) - thick(along(t)) * 0.35, along(t)),
        |t, a| {
            let w = width(along(t)) + 0.001;
            Vec2::new(a.cos() * w, a.sin() * 0.003)
        },
    );
    // the toe iron and its strap over the toe
    b.blob(
        Vec3::new(0.0, 0.03, 0.11),
        Vec3::new(0.045, 0.018, 0.012),
        0.3,
        Mat::Steel,
        Vec2::new(0.1, 0.1),
    );
    b.sweep(
        (16, 6),
        Mat::Leather,
        Vec2::new(0.2, 0.05),
        Vec3::Z,
        |t| {
            let a = t * std::f32::consts::PI;
            Vec3::new(-a.cos() * 0.05, 0.03 + a.sin() * 0.05, 0.09)
        },
        |_, a| Vec2::new(a.cos() * 0.0025, a.sin() * 0.02),
    );
    // the boot: leather, laced, a low cuff
    b.blob(
        Vec3::new(0.0, 0.065, 0.0),
        Vec3::new(0.045, 0.05, 0.15),
        0.7,
        Mat::Leather,
        Vec2::new(0.5, 0.5),
    );
    b.lathe(18, 8, Mat::Leather, Vec2::new(0.3, 0.4), |t| {
        let y = 0.09 + t * 0.14;
        (0.05 - 0.006 * t + 0.003 * (t * 9.0).sin().abs(), y)
    });
    // the heel strap: round the back of the boot to the toe iron
    b.sweep(
        (24, 6),
        Mat::Leather,
        Vec2::new(0.4, 0.05),
        Vec3::Y,
        |t| {
            let a = (t - 0.5) * std::f32::consts::PI * 1.4;
            Vec3::new(
                a.sin() * 0.052,
                0.05,
                0.1 - (1.0 - a.cos()) * 0.18 - 0.03 * t * (1.0 - t),
            )
        },
        |_, a| Vec2::new(a.cos() * 0.003, a.sin() * 0.012),
    );
    b.done()
}

/// A ski pole: grip top at the origin, shaft down -y, 1.35 m. A cane shaft
/// swelling at its nodes, a leather-wrapped grip and wrist strap, a
/// basket of woven willow laced to the shaft with leather, an iron tip.
pub fn pole() -> Mesh<GearVertex> {
    let mut b = Builder::default();
    let len = 1.35;
    b.lathe(10, 60, Mat::Cane, Vec2::new(len, 0.06), |t| {
        let y = -0.14 - t * (len - 0.2);
        // a node every 28 cm
        let node = (1.0 - ((y / 0.28).fract().abs() - 0.5).abs() * 2.0).powi(12);
        ((0.011 - 0.003 * t) * (1.0 + 0.18 * node), y)
    });
    b.lathe(16, 16, Mat::Leather, Vec2::new(0.16, 0.1), |t| {
        // a binding of leather round the top, thicker at the knob
        let y = -t * 0.15;
        let knob = (1.0 - t * 8.0).clamp(0.0, 1.0);
        let wrap = 0.001 * (t * 60.0).sin().abs();
        (0.0135 + 0.004 * knob + wrap, y)
    });
    // the basket: a willow ring on four leather laces
    let ring_y = -len + 0.12;
    b.sweep(
        (40, 8),
        Mat::Wicker,
        Vec2::new(0.35, 0.05),
        Vec3::Y,
        |t| {
            // (Round a closed loop, its end is its start.)
            let a = t.fract() * std::f32::consts::TAU;
            Vec3::new(a.cos() * 0.055, ring_y, a.sin() * 0.055)
        },
        |_, a| Vec2::new(a.cos() * 0.006, a.sin() * 0.006),
    );
    for k in 0..4 {
        let a = k as f32 * std::f32::consts::FRAC_PI_2 + 0.4;
        b.sweep(
            (4, 4),
            Mat::Leather,
            Vec2::new(0.05, 0.02),
            Vec3::Y,
            move |t| {
                Vec3::new(
                    a.cos() * (0.009 + 0.046 * t),
                    ring_y + 0.01 * (1.0 - t),
                    a.sin() * (0.009 + 0.046 * t),
                )
            },
            |_, a| Vec2::new(a.cos() * 0.0025, a.sin() * 0.0015),
        );
    }
    b.lathe(8, 6, Mat::Steel, Vec2::new(0.05, 0.05), |t| {
        (0.0065 * (1.0 - t), -len + 0.06 - t * 0.06)
    });
    // the wrist strap: a leather loop off the top of the grip
    b.sweep(
        (24, 6),
        Mat::Leather,
        Vec2::new(0.4, 0.05),
        Vec3::X,
        |t| {
            // (Round a closed loop, its end is its start.)
            let a = t.fract() * std::f32::consts::TAU;
            Vec3::new(0.0, -0.03 - 0.06 * (1.0 - a.cos()), 0.04 * a.sin() + 0.012)
        },
        |_, a| Vec2::new(a.cos() * 0.009, a.sin() * 0.0015),
    );
    b.done()
}

/// An ice axe: the hand at the origin, the shaft up +y to the head at
/// 0.52 m, the pick reaching forward (+z) and drooping, teeth under it, an
/// adze behind, a spike below. Hickory shaft, leather grip, an iron head
/// forged by a smith.
pub fn axe() -> Mesh<GearVertex> {
    let mut b = Builder::default();
    let shaft = |t: f32| {
        Vec3::new(
            0.0,
            -0.08 + t * 0.6,
            0.03 * (t * std::f32::consts::PI).sin(),
        )
    };
    b.sweep(
        (30, 12),
        Mat::Wood,
        Vec2::new(0.6, 0.1),
        Vec3::Z,
        shaft,
        |_, a| Vec2::new(a.cos() * 0.013, a.sin() * 0.018),
    );
    b.sweep(
        (12, 12),
        Mat::Leather,
        Vec2::new(0.16, 0.1),
        Vec3::Z,
        |t| shaft(0.02 + t * 0.26),
        |t, a| {
            let r = 1.0 + 0.12 * (1.0 - (t * 2.0 - 1.0).powi(2));
            Vec2::new(a.cos() * 0.015 * r, a.sin() * 0.02 * r)
        },
    );
    // the head
    b.blob(
        Vec3::new(0.0, 0.53, 0.0),
        Vec3::new(0.016, 0.03, 0.03),
        0.3,
        Mat::Steel,
        Vec2::new(0.1, 0.1),
    );
    // the pick: a tapering blade bending down, teeth along the underside
    b.sweep(
        (32, 10),
        Mat::Steel,
        Vec2::new(0.2, 0.05),
        Vec3::X,
        |t| Vec3::new(0.0, 0.535 - 0.07 * t * t, 0.02 + 0.2 * t),
        |t, a| {
            let h = 0.016 * (1.0 - t * 0.85);
            let teeth = if a.sin() < 0.0 && t > 0.35 {
                1.0 + 0.5 * ((t * 40.0).fract() - 0.5).abs()
            } else {
                1.0
            };
            let s = rrect(a, 0.0045 * (1.0 - t * 0.5), h * teeth);
            Vec2::new(s.x, s.y)
        },
    );
    // the adze: short, wide, flat
    b.sweep(
        (10, 10),
        Mat::Steel,
        Vec2::new(0.07, 0.05),
        Vec3::X,
        |t| Vec3::new(0.0, 0.54 - 0.015 * t, -0.02 - 0.075 * t),
        |t, a| {
            let s = rrect(a, 0.012 + 0.008 * t, 0.004 * (1.0 - 0.6 * t));
            Vec2::new(s.x, s.y)
        },
    );
    // the spike
    b.lathe(10, 8, Mat::Steel, Vec2::new(0.05, 0.05), |t| {
        (0.012 * (1.0 - t), -0.08 - t * 0.06)
    });
    b.done()
}

/// A mittened fist around a grip along y, the sleeve running back (-z) to
/// the elbow: a knitted Selbu mitten with a ribbed cuff,
/// and a wool sleeve.
pub fn glove() -> Mesh<GearVertex> {
    let mut b = Builder::default();
    // the mitten's bag round the curled fingers
    b.blob(
        Vec3::new(0.0, 0.0, 0.0),
        Vec3::new(0.05, 0.06, 0.04),
        0.7,
        Mat::Mitten,
        Vec2::new(0.4, 0.4),
    );
    // the thumb over the grip
    b.sweep(
        (8, 8),
        Mat::Mitten,
        Vec2::new(0.08, 0.05),
        Vec3::Y,
        |t| Vec3::new(-0.04 + t * 0.03, 0.05 + 0.005 * t, 0.0 + 0.03 * t),
        |_, a| Vec2::new(a.cos() * 0.014, a.sin() * 0.014),
    );
    // the ribbed cuff and the sleeve
    b.lathe(18, 8, Mat::Mitten, Vec2::new(0.3, 0.3), |t| {
        (0.047 + 0.003 * (t * 40.0).sin().abs(), t * 0.06)
    });
    b.sweep(
        (12, 16),
        Mat::Wool,
        Vec2::new(0.4, 0.4),
        Vec3::Y,
        |t| Vec3::new(0.0, -0.005, -0.035 - t * 0.38),
        |t, a| {
            let r = 0.05 + 0.022 * t + 0.003 * (t * 30.0).sin();
            Vec2::new(a.cos() * r, a.sin() * r * 0.95)
        },
    );
    b.done()
}

/// A rune stone: a tall, slightly leaning slab of granite on its own
/// footing of rubble; the shader carves the serpent and the runes.
pub fn runestone() -> Mesh<GearVertex> {
    let mut b = Builder::default();
    b.surface(24, 40, Mat::Rune, Vec2::new(1.0, 1.0), |u, v| {
        // u up the stone, v around it
        // (Round it, the last ring is the first.)
        let a = v.fract() * std::f32::consts::TAU;
        let y = u * 2.1;
        // wider at the shoulder, rounded at the top, a little uneven
        let top = (1.0 - ((u - 0.82) / 0.18).max(0.0).powi(2)).max(0.0).sqrt();
        let w = (0.42 + 0.08 * (u * 3.0).sin()) * top.max(0.05);
        let d = 0.13 * top.max(0.15);
        let (c, s) = (a.cos(), a.sin());
        let sq = |x: f32| x.signum() * x.abs().powf(0.35);
        Vec3::new(sq(c) * w, y, sq(s) * d)
    });
    for k in 0..5 {
        let a = k as f32 * 1.3;
        b.blob(
            Vec3::new(a.cos() * 0.45, 0.05, a.sin() * 0.3),
            Vec3::new(0.16, 0.1, 0.13),
            0.7,
            Mat::Rune,
            Vec2::new(0.05, 0.05),
        );
    }
    b.done()
}

/// A point of a ski track: where the skier was, across-the-skis
/// direction, the snow's normal, and whether a new track starts here.
#[derive(Clone, Copy, Debug)]
pub struct TrackPoint {
    pub pos: Vec3,
    pub side: Vec3,
    pub normal: Vec3,
    pub start: bool,
    /// Half the groove's width, m.
    pub width: f32,
}

/// Two grooves (one a ski) along the track points, appended to the loose
/// world-space mesh.
pub fn tracks(pts: &[TrackPoint], out: &mut Vec<GearVertex>, idx: &mut Vec<u32>) {
    for ski in [-0.13f32, 0.13] {
        let mut prev: Option<u32> = None;
        for (k, p) in pts.iter().enumerate() {
            let c = p.pos + p.side * ski + p.normal * 0.035;
            let half = p.side * p.width;
            let base = out.len() as u32;
            let u = k as f32 * 0.6;
            for (q, v) in [(c - half, 0.0f32), (c + half, 1.0)] {
                out.push(GearVertex {
                    pos: q.to_array(),
                    normal: p.normal.to_array(),
                    uv: [u, v],
                    mat: Mat::Track as u8 as f32,
                });
            }
            if let Some(a) = prev
                && !p.start
            {
                idx.extend_from_slice(&[a, a + 1, base, a + 1, base + 1, base]);
            }
            prev = Some(base);
        }
    }
}

/// The rope as a tube through `pts` (world space), braided by the shader.
pub fn rope(pts: &[Vec3], out: &mut Vec<GearVertex>, idx: &mut Vec<u32>) {
    if pts.len() < 2 {
        return;
    }
    let mut b = Builder {
        mesh: Mesh {
            vertices: std::mem::take(out),
            indices: std::mem::take(idx),
        },
    };
    let n = pts.len() - 1;
    let at = |t: f32| {
        let x = t * n as f32;
        let i = (x.floor() as usize).min(n.saturating_sub(1));
        let f = x - i as f32;
        let a = pts.get(i).copied().unwrap_or(Vec3::ZERO);
        let c = pts.get(i + 1).copied().unwrap_or(a);
        a.lerp(c, f)
    };
    let len: f32 = pts
        .windows(2)
        .map(|w| if let [a, c] = w { a.distance(*c) } else { 0.0 })
        .sum();
    b.sweep(
        (n * 2, 6),
        Mat::Rope,
        Vec2::new(len, 1.0),
        Vec3::Y,
        at,
        |_, a| Vec2::new(a.cos() * 0.0055, a.sin() * 0.0055),
    );
    *out = b.mesh.vertices;
    *idx = b.mesh.indices;
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every piece is a finite mesh whose indices stay in range, wound the
    /// way its normals face, with no faces fighting for depth and none
    /// without area.
    #[test]
    fn pieces_are_sound() -> Result<(), String> {
        use mesh::check::{self, Tally};
        let mut made = Vec::new();
        for (name, m) in [
            ("ski", ski()),
            ("pole", pole()),
            ("axe", axe()),
            ("glove", glove()),
            ("runestone", runestone()),
        ] {
            assert!(!m.is_empty(), "{name}: empty");
            assert!(
                m.indices.iter().all(|k| (*k as usize) < m.vertices.len()),
                "{name}: index out of range"
            );
            let faults = check::surface(&m.corners());
            made.push((name.to_string(), Tally::of(&faults)));
        }
        check::known(&made, &[])
    }
}
