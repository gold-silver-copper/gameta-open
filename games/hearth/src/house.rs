//! Metres, Y up. A cut only subdivides the timber or masonry it touches.
use glam::{Vec3, vec3};

pub const OAK: u32 = 0x784537;
pub const PINE: u32 = 0xb77a49;
pub const IRON: u32 = 0x293239;
pub const STONE: u32 = 0x75685b;
pub const LIME: u32 = 0xe6ce9f;
pub const TEAL: u32 = 0x305856;
pub const TILE: u32 = 0x913e2d;
pub const GOLD: u32 = 0xffbd57;
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    Fixed,
    Wall,
    Post,
    Awning,
    Door,
    Glass,
}
#[derive(Clone, Copy, Debug)]
pub struct Block {
    pub lo: Vec3,
    pub hi: Vec3,
    pub colour: u32,
    pub kind: Kind,
}
impl Block {
    pub fn new(c: Vec3, size: Vec3, colour: u32, kind: Kind) -> Self {
        Self {
            lo: c - size * 0.5,
            hi: c + size * 0.5,
            colour,
            kind,
        }
    }
    pub fn centre(self) -> Vec3 {
        (self.lo + self.hi) * 0.5
    }
    pub fn size(self) -> Vec3 {
        self.hi - self.lo
    }
    pub fn hit(self, p: Vec3, d: Vec3) -> Option<f32> {
        let mut enter = 0.0_f32;
        let mut leave = f32::INFINITY;
        for axis in [Vec3::X, Vec3::Y, Vec3::Z] {
            let v = d.dot(axis);
            let a = (self.lo - p).dot(axis);
            let b = (self.hi - p).dot(axis);
            if v.abs() < 1e-6 {
                if a > 0. || b < 0. {
                    return None;
                }
                continue;
            }
            enter = enter.max((a / v).min(b / v));
            leave = leave.min((a / v).max(b / v));
        }
        (leave >= enter).then_some(enter)
    }
    // Peel off opposite slabs along each axis. The final core is the hole.
    fn subtract(mut self, cut: Self, out: &mut Vec<Self>) {
        let lo = self.lo.max(cut.lo);
        let hi = self.hi.min(cut.hi);
        if !lo.cmplt(hi).all() {
            out.push(self);
            return;
        }
        for axis in [Vec3::X, Vec3::Y, Vec3::Z] {
            let a = (lo - self.lo).dot(axis);
            let b = (self.hi - hi).dot(axis);
            if a > 0.00001 {
                let end = self.lo + axis * a;
                out.push(Self {
                    hi: self.hi - axis * (self.hi - end).dot(axis),
                    ..self
                });
                self.lo = end;
            }
            if b > 0.00001 {
                let start = self.hi - axis * b;
                out.push(Self {
                    lo: self.lo + axis * (start - self.lo).dot(axis),
                    ..self
                });
                self.hi = start;
            }
        }
    }
}
#[derive(Clone, Default)]
pub struct House {
    pub blocks: Vec<Block>,
    pub open: bool,
    pub fallen: bool,
}
impl House {
    pub fn door(&mut self) {
        self.open = !self.open;
        // Rotate each surviving solid about the jamb. A perforated door
        // stays perforated after being opened, without resampling the cuts.
        let hinge = vec3(-0.68, 0., 3.);
        let turn = |p: Vec3| {
            let v = p - hinge;
            hinge
                + if self.open {
                    vec3(-v.z, v.y, v.x)
                } else {
                    vec3(v.z, v.y, -v.x)
                }
        };
        for part in self.blocks.iter_mut().filter(|b| b.kind == Kind::Door) {
            let (a, b) = (turn(part.lo), turn(part.hi));
            part.lo = a.min(b);
            part.hi = a.max(b);
        }
    }
    pub fn cut(&mut self, p: Vec3, d: Vec3) -> bool {
        let Some((t, b)) = self
            .blocks
            .iter()
            .filter_map(|b| b.hit(p, d).map(|t| (t, *b)))
            .min_by(|a, b| a.0.total_cmp(&b.0))
        else {
            return false;
        };
        if matches!(b.kind, Kind::Fixed | Kind::Awning) {
            return false;
        }
        let axis = if b.kind == Kind::Post {
            Vec3::ZERO
        } else if b.size().x < b.size().z {
            Vec3::X
        } else {
            Vec3::Z
        };
        let at = p + d * t;
        let centre = at + axis * (b.centre() - at).dot(axis);
        let cut = Block::new(
            centre,
            Vec3::splat(if b.kind == Kind::Post { 0.23 } else { 0.115 }) + axis * 0.32,
            0,
            Kind::Fixed,
        );
        let mut next = Vec::new();
        for part in self.blocks.drain(..) {
            match part.kind {
                Kind::Glass if part.hit(p, d) == Some(t) => (),
                Kind::Wall | Kind::Post | Kind::Door => part.subtract(cut, &mut next),
                _ => next.push(part),
            }
        }
        self.blocks = next;
        // Two piers support the free edge. A severed pier no longer reaches the beam.
        if b.kind == Kind::Post
            && !self.fallen
            && !self
                .blocks
                .iter()
                .any(|p| p.kind == Kind::Post && p.size().y > 2.4)
        {
            self.fallen = true;
            self.blocks.retain(|p| p.kind != Kind::Post);
            for p in &mut self.blocks {
                if p.kind == Kind::Awning {
                    p.lo.y -= 2.42;
                    p.hi.y -= 2.42;
                }
            }
        }
        true
    }
    pub fn build() -> Self {
        use Kind::*;
        let mut h = Self::default();
        let mut put = |x, y, z, w, height, depth, c, k| {
            h.blocks
                .push(Block::new(vec3(x, y, z), vec3(w, height, depth), c, k))
        };
        put(0., 1.1, 3., 1.36, 2.2, 0.08, TEAL, Door);
        // Opposite flights: cellar stair to the left, loft to the right.
        for (level, side) in [(0., -1.), (3., 1.)] {
            put(-side * 0.7, level - 0.1, 0., 6.6, 0.2, 6., PINE, Fixed);
            for z in [-2.5, 2.5] {
                put(side * 3.3, level - 0.1, z, 1.4, 0.2, 1., PINE, Fixed);
            }
            for i in 0..16 {
                let f = (i as f32 + 0.5) / 16.;
                put(
                    side * 3.3,
                    level - 3. + (i + 1) as f32 * 3. / 16. - 0.095,
                    side * (2. - 4. * f),
                    1.4,
                    0.19,
                    0.25,
                    OAK,
                    Fixed,
                );
            }
        }
        put(0., -3.1, 0., 8., 0.2, 6., STONE, Fixed);
        for sign in [-1., 1.] {
            put(4. * sign, 1.5, 0., 0.2, 9., 6.2, STONE, Wall);
            put(0., -1.5, 3. * sign, 8., 3., 0.2, STONE, Wall);
        }
        for y in [0., 3.] {
            for z in [-3., 3.] {
                let front = z > 0. && y == 0.;
                let wall = if y == 0. { LIME } else { 0xb56b43 };
                for sign in [-1., 1.] {
                    put(sign * 3.6, y + 1.5, z, 0.8, 3., 0.18, wall, Wall);
                    put(sign * 1.15, y + 1.5, z, 0.9, 3., 0.18, wall, Wall);
                    let x = sign * 2.4;
                    put(x, y + 0.45, z, 1.6, 0.9, 0.18, wall, Wall);
                    put(x, y + 2.65, z, 1.6, 0.7, 0.18, wall, Wall);
                    put(x, y + 1.6, z, 1.6, 1.4, 0.025, 0x8da09e, Glass);
                    for dx in [-0.8, 0., 0.8] {
                        put(x + dx, y + 1.6, z, 0.075, 1.52, 0.25, TEAL, Fixed);
                    }
                    for dy in [0.9, 1.76, 2.3] {
                        put(x, y + dy, z, 1.78, 0.08, 0.28, TEAL, Fixed);
                    }
                    for dx in [-1., 1.] {
                        put(
                            x + dx * 1.08,
                            y + 1.6,
                            z * 1.055,
                            0.42,
                            1.47,
                            0.1,
                            TEAL,
                            Fixed,
                        );
                    }
                }
                if front {
                    put(0., 2.6, z, 1.4, 0.8, 0.18, wall, Wall);
                } else if z > 0. {
                    // The signal must be visible from the road, through the loft pane.
                    put(0., 3.425, z, 1.4, 0.85, 0.18, wall, Wall);
                    put(0., 3.88, 2.8, 1.52, 0.06, 0.7, OAK, Fixed);
                    put(0., 4.58, z, 1.4, 1.34, 0.025, 0x8da09e, Glass);
                    put(0., 5.625, z, 1.4, 0.75, 0.18, wall, Wall);
                    for x in [-0.7, 0.7] {
                        put(x, 4.58, z, 0.09, 1.44, 0.26, TEAL, Fixed);
                    }
                } else {
                    put(0., y + 1.5, z, 1.4, 3., 0.18, wall, Wall);
                }
                for x in [-3.95, -1.47, 1.47, 3.95] {
                    put(x, y + 1.5, z, 0.16, 3., 0.26, OAK, Fixed);
                }
                for dy in [0.12, 2.9] {
                    if !front || dy > 1. {
                        put(0., y + dy, z, 8.3, 0.2, 0.31, OAK, Fixed);
                    }
                }
            }
        }
        for x in [-4., 4.] {
            for i in 0..18 {
                put(
                    x,
                    6.07 + i as f32 * 0.14,
                    0.,
                    0.18,
                    0.14,
                    6. - i as f32 / 3.,
                    OAK,
                    Wall,
                );
            }
        }
        for x in [-1.36, 1.36] {
            put(x, 1.25, 4.48, 0.16, 2.5, 0.16, OAK, Post);
        }
        put(0., 2.55, 3.85, 3.2, 0.18, 1.8, TEAL, Awning);
        put(2., 4.68, -1.2, 0.68, 9.36, 0.68, 0x884636, Fixed);
        put(2., 9.36, -1.2, 0.85, 0.18, 0.85, STONE, Fixed);
        for (x, y, z, w, d) in [
            (1.35, 0., 0., 1.5, 0.8),
            (-1., 3., -1., 2., 1.4),
            (0., -3., -1., 2., 0.75),
        ] {
            put(x, y + 0.78, z, w, 0.12, d, OAK, Fixed);
            for a in [-1., 1.] {
                for b in [-1., 1.] {
                    put(
                        x + a * w * 0.41,
                        y + 0.36,
                        z + b * d * 0.4,
                        0.09,
                        0.72,
                        0.09,
                        OAK,
                        Fixed,
                    );
                }
            }
        }
        // Pantry shelves, enamel crocks, copper stove and a plank cabinet.
        put(0., 0.45, -2.64, 2.4, 0.9, 0.5, TEAL, Fixed);
        put(0., 0.94, -2.64, 2.55, 0.09, 0.6, PINE, Fixed);
        for x in [-0.78, 0., 0.78] {
            put(x, 0.49, -2.375, 0.695, 0.66, 0.044, 0x436763, Fixed);
            put(x, 0.7, -2.33, 0.102, 0.025, 0.045, 0xbf8445, Fixed);
        }
        for y in [1.4, 1.9] {
            put(0., y, -2.745, 2.6, 0.072, 0.31, OAK, Fixed);
            for (i, c) in [LIME, 0xa05635, 0x50746d, LIME, 0x84462c, 0xd19851]
                .into_iter()
                .enumerate()
            {
                let x = -1.06 + i as f32 * 0.39;
                let height = 0.15 + (i % 3) as f32 * 0.06;
                put(
                    x,
                    y + 0.036 + height * 0.5,
                    -2.75,
                    0.18,
                    height,
                    0.17,
                    c,
                    Fixed,
                );
                put(x, y + 0.056 + height, -2.75, 0.15, 0.04, 0.15, IRON, Fixed);
            }
        }
        put(2., 0.47, -0.76, 0.76, 0.94, 0.6, IRON, Fixed);
        put(2., 0.96, -0.76, 0.84, 0.08, 0.68, 0x534238, Fixed);
        put(2., 0.54, -0.446, 0.54, 0.36, 0.04, 0xae5828, Fixed);
        // The east workshop is open toward the lane. The bench holds the signal lamp.
        put(10., -0.08, 0., 4., 0.16, 4., PINE, Fixed);
        put(10., 1.32, -2., 4., 2.64, 0.16, OAK, Wall);
        for x in [8., 12.] {
            put(x, 1.32, 0., 0.16, 2.64, 4., OAK, Wall);
        }
        put(10., 2.72, 0., 4.6, 0.2, 4.8, TEAL, Fixed);
        put(10., 0.44, -1.36, 3.5, 0.88, 0.8, PINE, Fixed);
        for x in [8.42, 11.58] {
            put(x, 1.32, 2., 0.84, 2.64, 0.16, OAK, Wall);
        }
        // Raised beds, with an aisle straight to the shop.
        for x in [6.3, 7.6] {
            for z in [-2., 0., 2.] {
                put(x, 0.14, z, 0.94, 0.32, 1.8, 0x533628, Fixed);
            }
        }
        h
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn wall_bridges_a_real_opening() {
        let mut h = House::build();
        let p = vec3(1., 1.5, 7.);
        let d = Vec3::NEG_Z;
        assert!(h.cut(p, d));
        let blocked = |p| h.blocks.iter().any(|b| b.hit(p, d).is_some_and(|t| t < 5.));
        assert!(!blocked(p));
        assert!(blocked(p + Vec3::Y * 0.2));
        assert!(blocked(p - Vec3::Y * 0.2));
    }
    #[test]
    fn cuts_move_with_the_door() {
        let mut h = House::build();
        let p = vec3(0.25, 1.1, 5.);
        assert!(h.cut(p, Vec3::NEG_Z));
        let obstructed = |h: &House, from, d| {
            h.blocks
                .iter()
                .any(|b| b.kind == Kind::Door && b.hit(from, d).is_some())
        };
        h.door();
        let from = vec3(0., 1.1, 3.93);
        assert!(!obstructed(&h, from, Vec3::NEG_X));
        assert!(obstructed(&h, from + Vec3::Y * 0.25, Vec3::NEG_X));
        h.door();
        assert!(!obstructed(&h, p, Vec3::NEG_Z));
    }
    #[test]
    fn both_posts_must_be_cut() {
        let mut h = House::build();
        for x in [-1.36, 1.36] {
            assert!(h.cut(vec3(x, 1., 7.), Vec3::NEG_Z));
            assert_eq!(h.fallen, x > 0.);
        }
    }
}
