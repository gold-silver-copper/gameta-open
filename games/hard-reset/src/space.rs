//! One sweep for surf, prop motion, robot sight, pulses, and the editor.
//! Brushes and broad phase are in surf units. Game-facing queries are metres.
use crate::api::{Block, Mat, Prop, Room};
use glam::{Vec3, vec3};
use surf::body::{self, Brush, Plane, Solid, Trace, U2M, metres, units};

pub const STATIC: u32 = 0;

#[derive(Debug)]
pub struct Hit {
    pub end: Vec3,
    pub normal: Vec3,
    pub id: u32,
    pub mat: Mat,
    pub blocked: bool,
    pub inside: bool,
}

struct Shape {
    id: u32,
    block: Block,
    brush: Brush,
}

impl Shape {
    fn new(id: u32, b: Block) -> Self {
        let mut s = Self {
            id,
            block: b,
            brush: Brush {
                planes: Vec::with_capacity(12),
                min: Vec3::ZERO,
                max: Vec3::ZERO,
                face: false,
            },
        };
        s.set(b);
        s
    }

    fn set(&mut self, b: Block) {
        let c = units(b.center);
        let h = units(b.half);
        let [x, y, z] = [Vec3::X, Vec3::Y, Vec3::Z].map(|axis| b.rot * axis);
        let extent = x.abs() * h.x + y.abs() * h.y + z.abs() * h.z;
        self.block = b;
        let br = &mut self.brush;
        br.min = c - extent;
        br.max = c + extent;
        br.planes.clear();
        // Separating axes of two boxes: both sets of faces plus edge pairs.
        let mut add = |n: Vec3| {
            let n = n.normalize_or_zero();
            if n == Vec3::ZERO || br.planes.iter().any(|p| p.n.dot(n).abs() > 0.999999) {
                return;
            }
            let r = h.dot(vec3(x.dot(n), y.dot(n), z.dot(n)).abs());
            br.planes.push(Plane { n, d: n.dot(c) + r });
            br.planes.push(Plane {
                n: -n,
                d: r - n.dot(c),
            });
        };
        for a in [x, y, z] {
            add(a);
        }
        if b.rot != glam::Quat::IDENTITY {
            for a in [Vec3::X, Vec3::Y, Vec3::Z] {
                add(a);
                for e in [x, y, z] {
                    add(a.cross(e));
                }
            }
        }
    }
}

struct Query {
    a: Vec3,
    delta: Vec3,
    mins: Vec3,
    maxs: Vec3,
    lo: Vec3,
    hi: Vec3,
    skip: u32,
    trace: Trace,
    id: u32,
    mat: Mat,
}

impl Query {
    fn overlaps(&self, min: Vec3, max: Vec3) -> bool {
        !max.cmplt(self.lo).any() && !min.cmpgt(self.hi).any()
    }

    fn test(&mut self, s: &Shape) {
        if (s.id != STATIC && s.id == self.skip) || !self.overlaps(s.brush.min, s.brush.max) {
            return;
        }
        let t = body::trace_brushes(
            std::iter::once(&s.brush),
            self.a,
            self.delta,
            self.mins,
            self.maxs,
        );
        if t.all_solid || t.fraction < self.trace.fraction {
            self.id = s.id;
            self.mat = s.block.mat;
        }
        self.trace = self.trace.nearer(t);
    }
}

struct Node {
    min: Vec3,
    max: Vec3,
    shapes: Vec<Shape>,
    children: Option<Box<(Node, Node)>>,
}

impl Node {
    fn new(mut shapes: Vec<Shape>) -> Self {
        let min = shapes.iter().fold(Vec3::MAX, |v, s| v.min(s.brush.min));
        let max = shapes.iter().fold(Vec3::MIN, |v, s| v.max(s.brush.max));
        let children = if shapes.len() > 10 {
            let d = max - min;
            let axis = if d.x >= d.y.max(d.z) {
                Vec3::X
            } else if d.y > d.z {
                Vec3::Y
            } else {
                Vec3::Z
            };
            let key = |s: &Shape| axis.dot(s.brush.min + s.brush.max);
            shapes.sort_by(|a, b| key(a).total_cmp(&key(b)));
            let right = shapes.split_off(shapes.len() / 2);
            Some(Box::new((
                Self::new(std::mem::take(&mut shapes)),
                Self::new(right),
            )))
        } else {
            None
        };
        Self {
            min,
            max,
            shapes,
            children,
        }
    }

    fn contact(&self, lo: Vec3, hi: Vec3, test: &mut impl FnMut(Block) -> bool) -> bool {
        let outside = |min: Vec3, max: Vec3| max.cmplt(lo).any() || min.cmpgt(hi).any();
        if outside(self.min, self.max) {
            return false;
        }
        if let Some(pair) = &self.children {
            return pair.0.contact(lo, hi, test) || pair.1.contact(lo, hi, test);
        }
        self.shapes
            .iter()
            .any(|s| !outside(s.brush.min, s.brush.max) && test(s.block))
    }
    fn visit(&self, q: &mut Query) {
        if !q.overlaps(self.min, self.max) {
            return;
        }
        if let Some(pair) = &self.children {
            pair.0.visit(q);
            pair.1.visit(q);
        }
        for s in &self.shapes {
            q.test(s);
        }
    }
}

struct Moving {
    id: u32,
    shapes: Vec<Shape>,
    live: bool,
    // Some only after an idle gravity step found stable support. Keep
    // the exact bottom sort key so sleeping doesn't change solver order.
    rest: Option<f32>,
    min: Vec3,
    max: Vec3,
}

// In Surf units. Covers the entire 1.36 mm gravity step from rest, the
// loose contact skin and rounding of the cached brush bounds.
const WAKE_PAD: Vec3 = Vec3::splat(0.01 / U2M);

impl Moving {
    fn near(&self, lo: Vec3, hi: Vec3) -> bool {
        !self.max.cmplt(lo - WAKE_PAD).any() && !self.min.cmpgt(hi + WAKE_PAD).any()
    }

    fn refit(&mut self) {
        self.min = Vec3::MAX;
        self.max = Vec3::MIN;
        for s in &self.shapes {
            self.min = self.min.min(s.brush.min);
            self.max = self.max.max(s.brush.max);
        }
    }
}

pub struct Space {
    fixed: Node,
    moving: Vec<Moving>,
    revision: u64,
}

impl Space {
    pub fn new(room: &Room) -> Self {
        let fixed = Node::new(
            room.blocks
                .iter()
                .filter(|b| b.solid)
                .map(|b| Shape::new(STATIC, *b))
                .collect(),
        );
        let mut space = Self {
            fixed,
            moving: vec![],
            revision: 0,
        };
        space.sync(&room.props);
        space
    }

    pub fn static_contact(&self, lo: Vec3, hi: Vec3, mut test: impl Fn(Block) -> bool) -> bool {
        self.fixed.contact(units(lo), units(hi), &mut test)
    }

    // Same live parts as the Surf traces. The enclosing box is for culling
    // only; let the caller test oriented parts and stop the search early.
    pub(crate) fn candidates(
        &self,
        lo: Vec3,
        hi: Vec3,
        skip: u32,
        mut visit: impl FnMut(u32, Block) -> bool,
    ) -> bool {
        let (lo, hi) = (units(lo), units(hi));
        if self.fixed.contact(lo, hi, &mut |b| visit(STATIC, b)) {
            return true;
        }
        let overlaps = |min: Vec3, max: Vec3| !max.cmplt(lo).any() && !min.cmpgt(hi).any();
        self.moving.iter().any(|m| {
            m.live
                && m.id != skip
                && overlaps(m.min, m.max)
                && m.shapes
                    .iter()
                    .any(|s| overlaps(s.brush.min, s.brush.max) && visit(m.id, s.block))
        })
    }

    /// Unlike world time, this changes on paused edits and restores, too.
    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn sync(&mut self, props: &[Prop]) {
        self.revision = self.revision.wrapping_add(1);
        self.moving = props
            .iter()
            .map(|p| Moving {
                id: p.id,
                shapes: p
                    .blocks()
                    .filter(|b| b.solid)
                    .map(|b| Shape::new(p.id, b))
                    .collect(),
                live: !p.broken,
                rest: None,
                min: Vec3::MAX,
                max: Vec3::MIN,
            })
            .collect();
        for m in &mut self.moving {
            m.refit();
        }
    }

    pub(crate) fn rest(&self, index: usize) -> Option<f32> {
        self.moving.get(index)?.rest
    }

    pub(crate) fn set_rest(&mut self, index: usize, bottom: Option<f32>) {
        if let Some(m) = self.moving.get_mut(index) {
            m.rest = bottom;
        }
    }

    // The player is not part of moving: never cache support from their
    // hull, and recheck any sleeper they approach, even after teleporting.
    pub(crate) fn away_from_player(&self, index: usize, player: Block) -> bool {
        self.moving.get(index).is_some_and(|m| {
            !m.near(
                units(player.center - player.half),
                units(player.center + player.half),
            )
        })
    }

    pub fn update(&mut self, p: &Prop) {
        let Some(m) = self.moving.iter_mut().find(|m| m.id == p.id) else {
            return;
        };
        self.revision = self.revision.wrapping_add(1);
        let old = (m.min, m.max);
        m.live = !p.broken;
        m.rest = None;
        for (s, b) in m.shapes.iter_mut().zip(p.blocks().filter(|b| b.solid)) {
            s.set(b);
        }
        m.refit();
        let new = (m.min, m.max);
        self.wake_near(old, new);
    }

    // An impulse may arrive after this body's turn. Its pose hasn't
    // changed yet, but other contacts already see the new velocity.
    pub(crate) fn wake_impulse(&mut self, id: u32) {
        if let Some(m) = self.moving.iter().find(|m| m.id == id) {
            let area = (m.min, m.max);
            self.wake_near(area, area);
        }
    }

    fn wake_near(&mut self, old: (Vec3, Vec3), new: (Vec3, Vec3)) {
        // Removing a support matters just as much as moving one into
        // contact. Invalidate immediately, before the next body runs.
        for other in &mut self.moving {
            if other.rest.is_some() && (other.near(old.0, old.1) || other.near(new.0, new.1)) {
                other.rest = None;
            }
        }
    }

    fn query(&self, a: Vec3, delta: Vec3, mins: Vec3, maxs: Vec3, skip: u32) -> Query {
        let mut q = Query {
            a,
            delta,
            mins,
            maxs,
            skip,
            lo: a.min(a + delta) + mins - Vec3::ONE,
            hi: a.max(a + delta) + maxs + Vec3::ONE,
            id: STATIC,
            mat: Mat::Concrete,
            trace: Trace::clear(a + delta),
        };
        self.fixed.visit(&mut q);
        for m in &self.moving {
            if m.live && m.id != skip && q.overlaps(m.min, m.max) {
                for s in &m.shapes {
                    q.test(s);
                }
            }
        }
        q
    }

    pub fn sweep(&self, a: Vec3, d: Vec3, lo: Vec3, hi: Vec3, skip: u32) -> Hit {
        let q = self.query(units(a), units(d), units(lo), units(hi), skip);
        Hit {
            end: metres(q.trace.end),
            normal: q.trace.normal,
            id: q.id,
            mat: q.mat,
            blocked: q.trace.hit(),
            inside: q.trace.start_solid,
        }
    }

    pub fn ray(&self, a: Vec3, d: Vec3) -> Hit {
        self.sweep(a, d, Vec3::ZERO, Vec3::ZERO, STATIC)
    }

    pub fn clear(&self, feet: Vec3, h: f32) -> bool {
        !self
            .sweep(
                feet,
                Vec3::ZERO,
                vec3(-WIDTH, 0.0, -WIDTH),
                vec3(WIDTH, h, WIDTH),
                STATIC,
            )
            .inside
    }

    pub fn spawn(&self, at: Vec3, h: f32) -> Option<Vec3> {
        if !at.is_finite() || !h.is_finite() || h <= 0.0 {
            return None;
        }
        for radius in 0..12 {
            for j in 0..12 {
                let (s, c) = (j as f32 * std::f32::consts::TAU / 12.0).sin_cos();
                let p = at + vec3(s, 0.0, c) * (radius as f32 * 0.28);
                for dy in [0.004, 0.16, 0.48, 0.9] {
                    let a = p + Vec3::Y * dy;
                    if self.clear(a, h) {
                        return Some(a);
                    }
                }
                if radius == 0 {
                    break;
                }
            }
        }
        None
    }
}

pub const WIDTH: f32 = 0.265;

pub struct Hull<'a> {
    pub space: &'a Space,
    pub height: f32,
    pub prone: f32,
}

impl Solid for Hull<'_> {
    fn trace(&self, a: Vec3, delta: Vec3, mins: Vec3, maxs: Vec3) -> Trace {
        let high = if maxs.y <= body::DUCK_MAX.y {
            self.height * (0.73 - self.prone * 0.37)
        } else {
            self.height
        };
        // Scale the bounds supplied, not a hardcoded full footprint: surf
        // also probes one quadrant at a time around edges and ramp seams.
        let scale = WIDTH / (U2M * body::HULL_MAX.x);
        let lo = vec3(mins.x * scale, mins.y, mins.z * scale);
        let hi = vec3(maxs.x * scale, high / U2M, maxs.z * scale);
        self.space.query(a, delta, lo, hi, STATIC).trace
    }
}
