//! Plan the complete push chain against old poses before committing any
//! changes to either simulation or collision, including a lift rider.
use crate::api::{Block, Escalator, Kind};
use crate::audio::Cue;
use crate::sim::{DT, Sim};
use crate::space::WIDTH;
use glam::{Quat, Vec3, vec3};
use surf::body::{metres, units};

const AXES: [Vec3; 3] = [Vec3::X, Vec3::Y, Vec3::Z];
pub(crate) fn extent(b: Block) -> Vec3 {
    let [x, y, z] = AXES.map(|n| (b.rot * n).abs());
    x * b.half.x + y * b.half.y + z * b.half.z
}

// Intersection of overlap intervals on every separating axis. Strict overlap
// allows sliding parallel to a touching floor or frame.
fn swept(a: Block, shift: Vec3, b: Block) -> bool {
    contact(a, shift, b).is_some()
}

// Fraction of the translation and the outward normal on b. For a pair
// already overlapping, report the shortest way out instead of trapping it.
pub(crate) fn contact(a: Block, shift: Vec3, b: Block) -> Option<(f32, Vec3)> {
    let diff = b.center - a.center;
    let aa = AXES.map(|axis| a.rot * axis);
    let bb = AXES.map(|axis| b.rot * axis);
    let mut enter = 0.0_f32;
    let mut leave = 1.0_f32;
    let mut normal = Vec3::ZERO;
    let mut shallow = (f32::INFINITY, Vec3::ZERO);
    let mut axis = |n: Vec3| {
        let Some(n) = n.try_normalize() else {
            return true;
        };
        let size = |part: Block| (part.rot.conjugate() * n).abs().dot(part.half);
        let r = size(a) + size(b) - 0.00002;
        let d = diff.dot(n);
        if r - d.abs() < shallow.0 {
            shallow = (r - d.abs(), -d.signum() * n);
        }
        let v = shift.dot(n);
        if v.abs() < 1e-8 {
            return d.abs() < r;
        }
        let (p, q) = ((d - r) / v, (d + r) / v);
        if p.min(q) > enter {
            enter = p.min(q);
            normal = -v.signum() * n;
        }
        leave = leave.min(p.max(q));
        enter < leave
    };
    for n in aa.into_iter().chain(bb) {
        if !axis(n) {
            return None;
        }
    }
    for x in aa {
        for y in bb {
            let n = x.cross(y);
            if n.length_squared() > 1e-10 && !axis(n) {
                return None;
            }
        }
    }
    if normal == Vec3::ZERO {
        normal = shallow.1;
    }
    Some((enter, normal))
}

#[derive(Clone, Copy)]
struct Path {
    pivot: Vec3,
    shift: Vec3,
    turn: f32,
    lift: bool,
}
impl Path {
    fn at(self, p: Vec3) -> Vec3 {
        if self.turn == 0.0 {
            return p + self.shift;
        }
        self.pivot + Quat::from_rotation_y(-self.turn) * (p - self.pivot)
    }
    // Every point travels at most radius * half-angle from its midpoint
    // pose. Expand along horizontal projections of the local axes, then
    // refine ambiguous intervals. A thin obstacle between poses counts.
    fn arc(self, a: Block, b: Block, depth: u8) -> bool {
        let half = Self {
            turn: self.turn * 0.5,
            ..self
        };
        let mid = Block {
            center: half.at(a.center),
            rot: Quat::from_rotation_y(-half.turn) * a.rot,
            ..a
        };
        let radius = ((a.center - self.pivot) * vec3(1.0, 0.0, 1.0)).length() + a.half.length();
        let pad = radius * half.turn.abs();
        let margin = Vec3::from_array(AXES.map(|n| {
            let axis = mid.rot * n;
            axis.x.hypot(axis.z) * pad
        }));
        if !swept(
            Block {
                half: mid.half + margin,
                ..mid
            },
            Vec3::ZERO,
            b,
        ) {
            return false;
        }
        depth == 0
            || pad < 0.00025
            || swept(mid, Vec3::ZERO, b)
            || half.arc(a, b, depth - 1)
            || half.arc(mid, b, depth - 1)
    }
    fn hits(self, a: Block, b: Block) -> bool {
        if self.turn == 0.0 {
            swept(a, self.shift, b)
        } else {
            self.arc(a, b, 10)
        }
    }
    // A thin hinged leaf is mounted flush to its jamb. Only its edge
    // thickness may enter the mounting face, never its centreline.
    fn jamb(self, a: Block, b: Block) -> bool {
        if self.turn == 0.0 || a.half.z > 0.04 || self.turn.abs() > 0.1 {
            return false;
        }
        let offset = a.rot.conjugate() * (a.center - self.pivot);
        if (offset.x - a.half.x).abs() > 0.01 || offset.z.abs() > 0.001 {
            return false;
        }
        let forward = a.rot * Vec3::X;
        let end = Quat::from_rotation_y(-self.turn) * forward;
        for (axis, half) in [(Vec3::X, b.half.x), (Vec3::Z, b.half.z)] {
            let n = b.rot * axis;
            let distance = (self.pivot - b.center).dot(n);
            let out = n * distance.signum();
            if (distance.abs() - half).abs() < 0.001
                && forward.dot(out) >= -0.0001
                && end.dot(out) >= -0.0001
            {
                return true;
            }
        }
        false
    }
    fn covers(self, a: Block) -> (Vec3, Vec3) {
        let pad = ((a.center - self.pivot).length() + a.half.length()) * self.turn.abs();
        let e = extent(a) + vec3(pad, 0.005, pad);
        (
            a.center.min(a.center + self.shift) - e,
            a.center.max(a.center + self.shift) + e,
        )
    }
}

pub(crate) fn turns_into(a: Block, pivot: Vec3, turn: f32, b: Block) -> bool {
    Path {
        pivot,
        shift: Vec3::ZERO,
        turn,
        lift: false,
    }
    .arc(a, b, 7)
}

impl Escalator {
    // The uphill corner of the rider's axis-aligned hull touches the
    // incline. At either end it rolls onto the horizontal comb plate.
    fn velocity(self, ramp: Block, feet: Vec3) -> Option<Vec3> {
        let top = ramp.center + ramp.rot * vec3(0.0, ramp.half.y, -ramp.half.z);
        let fall = ramp.rot * Vec3::Z;
        let flat = vec3(fall.x, 0.0, fall.z).try_normalize()?;
        let run = fall.dot(flat) * (2.0 * ramp.half.z);
        let offset = feet - top;
        let along = offset.dot(flat);
        if offset.dot(ramp.rot * Vec3::X).abs() > ramp.half.x
            || along < -self.landing
            || along > run + self.landing
        {
            return None;
        }
        let reach = WIDTH * (flat.x.abs() + flat.z.abs());
        let contact = (along - reach).clamp(0.0, run);
        let height = contact * fall.y / fall.dot(flat);
        if (offset.y - height).abs() > 0.055 {
            return None;
        }
        let axis = if contact > 0.0 && contact < run {
            fall
        } else {
            flat
        };
        Some(axis * self.speed)
    }
}

fn fixed_floor(hit: &crate::space::Hit) -> bool {
    hit.blocked && !hit.inside && hit.id == 0 && hit.normal.y >= surf::body::STANDABLE
}

impl Sim {
    fn rider_sweep(&self, at: Vec3, delta: Vec3) -> crate::space::Hit {
        let lo = vec3(-WIDTH, 0.0, -WIDTH);
        let hi = vec3(WIDTH, self.w.hull_height(&self.mover), WIDTH);
        self.space.sweep(at, delta, lo, hi, 0)
    }

    /// Read the current support without advancing it. Landing and riding
    /// must agree on the belt, including when a prop covers the ramp.
    pub(crate) fn escalator_velocity(&self) -> Vec3 {
        if self.mover.ground.is_none() || self.room.escalators.is_empty() {
            return Vec3::ZERO;
        }
        let feet = metres(self.mover.pos);
        let Some(velocity) = self.room.escalators.iter().find_map(|belt| {
            let ramp = *self.room.blocks.get(belt.ramp)?;
            belt.velocity(ramp, feet)
        }) else {
            return Vec3::ZERO;
        };
        if fixed_floor(&self.rider_sweep(feet, Vec3::NEG_Y * 0.055)) {
            velocity
        } else {
            Vec3::ZERO
        }
    }

    /// Translate the support frame before Surf applies walking or jumping.
    /// No stored phase: the fixed ramp, grounded hull and pose fully specify
    /// the ride after a load, checkpoint or rewind.
    pub(crate) fn ride_escalator(&mut self) -> Vec3 {
        let velocity = self.escalator_velocity();
        if velocity == Vec3::ZERO {
            return Vec3::ZERO;
        }
        // Step just above one tick's rise, sweep across, then let the real
        // contact choose the height. This also handles the two slope seams.
        let rise = velocity.length() * DT + 0.005;
        let up = self.rider_sweep(metres(self.mover.pos), Vec3::Y * rise);
        if up.blocked || up.inside {
            return Vec3::ZERO;
        }
        let across = self.rider_sweep(up.end, vec3(velocity.x, 0.0, velocity.z) * DT);
        if across.blocked || across.inside {
            return Vec3::ZERO;
        }
        let floor = self.rider_sweep(across.end, Vec3::NEG_Y * (rise + 0.07));
        if !fixed_floor(&floor) {
            return Vec3::ZERO;
        }
        self.mover.pos = units(floor.end);
        velocity
    }

    fn plan(&self, root: usize, path: Path, support: u32, group: &mut Vec<usize>) -> bool {
        let h = self.w.hull_height(&self.mover) * 0.5;
        let player = Block {
            center: metres(self.mover.pos) + Vec3::Y * h,
            half: vec3(WIDTH, h, WIDTH),
            ..Block::default()
        };
        group.push(root);
        let mut hits_player = false;
        let mut cursor = 0;
        while let Some(&index) = group.get(cursor) {
            cursor += 1;
            let Some(p) = self.w.props.get(index) else {
                return false;
            };
            for a in p.blocks().filter(|b| b.solid) {
                let (lo, hi) = path.covers(a);
                hits_player |= path.hits(a, player);
                // Authored lift decks sit flush at the bottom landing. The
                // deck underside and call post run below its floor plane.
                let lower = if let Kind::Lift(d) = p.kind
                    && d.x == 0.0
                    && d.z == 0.0
                    && self.room.props.iter().any(|authored| {
                        authored.id == p.id
                            && (authored.pos + d * (p.open - authored.open)).distance(p.pos) < 0.001
                    }) {
                    Some(p.pos.y - d.y * p.open + d.y.min(0.0))
                } else {
                    None
                };
                if self.space.static_contact(lo, hi, |b| {
                    let foundation = lower.is_some_and(|y| {
                        let e = extent(b);
                        b.center.y + e.y <= y + 0.0001
                            && e.x >= 1.0
                            && e.z >= 1.0
                            && (b.center.x - p.pos.x).abs() < e.x
                            && (b.center.z - p.pos.z).abs() < e.z
                    });
                    !(foundation || index == root && path.jamb(a, b)) && path.hits(a, b)
                }) {
                    return false;
                }
                for (j, q) in self.w.props.iter().enumerate() {
                    if q.broken || group.contains(&j) {
                        continue;
                    }
                    let movable = matches!(q.kind, Kind::Loose | Kind::Breakable);
                    for b in q.blocks().filter(|b| b.solid) {
                        let e = extent(b);
                        if (b.center + e).cmplt(lo).any() || (b.center - e).cmpgt(hi).any() {
                            continue;
                        }
                        let supported = movable
                            && path.lift
                            && a.center.y < b.center.y
                            && swept(a, Vec3::Y * 0.005, b);
                        if supported || path.hits(a, b) {
                            if !movable {
                                return false;
                            }
                            group.push(j);
                            break;
                        }
                    }
                }
            }
        }
        // A rider may stand on cargo several supports above the deck.
        if self.rides(path, support, group) {
            let (lo, hi) = path.covers(player);
            if self.space.static_contact(lo, hi, |b| path.hits(player, b)) {
                return false;
            }
            for (i, p) in self.w.props.iter().enumerate() {
                if !p.broken
                    && !group.contains(&i)
                    && p.blocks().any(|b| b.solid && path.hits(player, b))
                {
                    return false;
                }
            }
        } else if hits_player {
            return false;
        }
        true
    }

    fn rides(&self, path: Path, support: u32, group: &[usize]) -> bool {
        path.turn == 0.0
            && support != 0
            && group
                .iter()
                .any(|&i| self.w.props.get(i).is_some_and(|p| p.id == support))
    }

    pub fn mechanisms(&mut self, support: u32) -> bool {
        // Keep velocities for potential landings as well as current riders.
        self.surface_velocity.clear();
        self.surface_velocity.resize(self.w.props.len(), Vec3::ZERO);
        let mut wake = false;
        let mut group = std::mem::take(&mut self.push_group);
        for index in 0..self.w.props.len() {
            let Some(p) = self.w.props.get(index) else {
                continue;
            };
            let target = p.active as u8 as f32;
            if p.broken || p.open == target {
                continue;
            }
            let (shift, turn, lift) = match p.kind {
                Kind::Swing(angle) => (Vec3::ZERO, angle, false),
                Kind::Slide(d) => (d, 0.0, false),
                Kind::Lift(d) => (d, 0.0, true),
                _ => continue,
            };
            let step = if lift {
                DT * 2.1 / shift.length().max(0.1)
            } else {
                DT * 1.65
            };
            let by = (target - p.open).clamp(-step, step);
            let path = Path {
                pivot: p.pos,
                shift: shift * by,
                turn: turn * by,
                lift,
            };
            group.clear();
            if !self.plan(index, path, support, &mut group) {
                continue;
            }
            for &i in &group {
                if let Some(q) = self.w.props.get_mut(i) {
                    if path.turn == 0.0
                        && let Some(v) = self.surface_velocity.get_mut(i)
                    {
                        *v += path.shift / DT;
                    }
                    q.pos = path.at(q.pos);
                    q.yaw += path.turn;
                    if i == index {
                        q.open = (q.open + by).clamp(0.0, 1.0);
                    }
                    self.space.update(q);
                }
            }
            if self.rides(path, support, &group) {
                self.mover.pos += units(path.shift);
            }
            wake = true;
            if let Some(q) = self.w.props.get(index)
                && q.open == target
            {
                self.sound(Cue::Bump, q.pos, 0.45, 0.86);
            }
        }
        self.push_group = group;
        wake
    }
}
