//! Mirror Lakes: a stair of tarns down the onward trough, ending in a
//! pool at sea level below the Amber Valley's climb. `down` measures
//! distance north of the Stair's sill; flow runs towards -Z. One law holds
//! the chain together: a cross section owns one stage, the stage never
//! rises downstream, and the shore is where `bank` crosses zero.
use crate::range::{Range, Surface};
use glam::{FloatExt, Vec2, Vec3, vec2, vec3};

/// Tarns above the lower pool. Index `TARNS` names the pool itself.
pub const TARNS: usize = 5;
// Half the length of each cascade between two levels.
const RISER: f32 = 42.;
const POOL: f32 = 470.;

fn hill(t: f32) -> f32 {
    (1. - t * t).max(0.).powi(2)
}

#[derive(Clone, Copy)]
pub struct Chain {
    /// Head of each water in `down`, and its stage. The pool is last.
    step: [Vec2; TARNS + 1],
    phase: f32,
    veer: f32,
    span: f32,
    inlet: Vec2,
}

// Everything in (offset from the axis, down) coordinates.
struct Tarn {
    lo: f32,
    hi: f32,
    breadth: f32,
    lean: f32,
    side: f32,
    /// Where along the body the shores close in, and by how much.
    pinch: Vec2,
    /// Centre and radius.
    islet: Vec3,
    spit: [Vec2; 2],
}

impl Chain {
    pub fn new(r: Range) -> Self {
        // One immutable recipe per worker, shared between bed and current.
        // Only scatter enters the recipe; weather and arrival order cannot
        // change it. Don't carry a six-stage table in every copy of Range.
        thread_local! {
            static LAST: std::cell::Cell<Option<(u32, Chain)>> = const { std::cell::Cell::new(None) };
        }
        LAST.try_with(|slot| {
            if let Some((seed, chain)) = slot.get()
                && seed == r.seed
            {
                return chain;
            }
            let chain = Self::generate(r);
            slot.set(Some((r.seed, chain)));
            chain
        })
        .unwrap_or_else(|_| Self::generate(r))
    }

    fn generate(r: Range) -> Self {
        let n = |k: f32| r.scatter(vec2(613., k));
        // Each stage sits just under the trough floor at its own outlet,
        // so every tarn is sunk into the step above it. Keep the lowest
        // shores clear of the tide for trees.
        let mut down = 520. + 50. * n(1.);
        let step = std::array::from_fn(|k| {
            let head = down;
            down += 300. + 130. * n(2. + k as f32);
            let floor = 140. - 162. * down.smoothstep(200., 3200.);
            let stage = if k < TARNS {
                (floor - 5.).max(9. * (TARNS - k) as f32)
            } else {
                0.
            };
            vec2(head, stage)
        });
        // The divide's own draws for the trough line and the great range.
        let mut chain = Self {
            step,
            phase: n(9.) * std::f32::consts::TAU,
            veer: 4200. * (r.scatter(vec2(977., 3.)) - 0.5),
            span: 10200. + 3500. * r.scatter(vec2(977., 1.)),
            inlet: Vec2::ZERO,
        };
        let down = 4440. + 260. * n(10.);
        chain.inlet = vec2(chain.axis(r, down), -2300. - down);
        chain
    }

    fn end(self) -> f32 {
        let [.., pool] = self.step;
        pool.x + POOL
    }

    /// World x of the valley line. Two rounds settle the divide's warp,
    /// which depends on x; then the thread wanders inside the flat floor.
    pub fn axis(self, r: Range, down: f32) -> f32 {
        let z = -2300. - down;
        let line = -165. + self.veer * down.smoothstep(0., self.span);
        let bend = 1200. * down.smoothstep(300., 2600.);
        let mut x = line;
        for _ in 0..2 {
            x = line + bend * (r.noise(vec2(x, z) * 0.00023 + 31.7) - 0.5);
        }
        x + 46. * (0.0043 * down + self.phase).sin() + 23. * (0.0101 * down - 2. * self.phase).sin()
    }

    /// Water level of the cross section at `down`. Never rises.
    pub fn stage(self, down: f32) -> f32 {
        let [top, lower @ ..] = self.step;
        let mut prev = top.y;
        let mut level = top.y;
        for s in lower {
            level -= (prev - s.y) * down.smoothstep(s.x - RISER, s.x + RISER);
            prev = s.y;
        }
        level
    }

    /// Flat water only, from the high tarn to the sea-level pool. World z
    /// bounds stop at the ends of the risers, not their midpoints.
    pub fn shelves(self) -> [(f32, std::ops::RangeInclusive<f32>); TARNS + 1] {
        std::array::from_fn(|k| {
            let (level, lo, hi) = self.shelf(k);
            (level, -2300. - hi..=-2300. - lo)
        })
    }

    fn shelf(self, k: usize) -> (f32, f32, f32) {
        let (start, level) = self.step.get(k).map_or((0., 0.), |s| (s.x, s.y));
        let end = self.step.get(k + 1).map_or(self.end(), |s| s.x);
        (level, start + RISER, end - RISER)
    }

    /// Plan-view coverage inside a shelf, excluding the spit and islands.
    pub fn open_water(self, r: Range, p: Vec2) -> bool {
        let down = -2300. - p.y;
        if !in_trough(p.x, down) {
            return false;
        }
        let off = p.x - self.axis(r, down);
        off.abs() < 560. && self.bank(r, p, down, off) < 0.
    }

    fn tarn(self, r: Range, k: usize) -> Tarn {
        let k = k.min(TARNS);
        let n = |j: f32| r.scatter(vec2(617. + k as f32, j));
        let (_, lo, hi) = self.shelf(k);
        let len = hi - lo;
        // Waters broaden down the stair, as the trough floor does.
        let breadth = 68. + 58. * n(1.) + 15. * k as f32;
        let lean = 0.9 * (n(2.) - 0.5) * breadth;
        let side = lean.signum();
        let radius = 15. + 30. * n(5.);
        let off = side * (radius + 26. + 0.3 * breadth * n(7.));
        let neck = lo + len * (0.25 + 0.5 * n(8.));
        Tarn {
            lo,
            hi,
            breadth,
            lean,
            side,
            pinch: vec2(0.3 + 0.4 * n(3.), 0.2 + 0.42 * n(4.)),
            islet: vec3(off, lo + len * (0.24 + 0.52 * n(6.)), radius),
            // From its tip short of the thread back into the narrow shore.
            spit: [
                vec2(-side * 24., neck + 60. * (n(9.) - 0.5)),
                vec2(-side * (breadth + 30.), neck),
            ],
        }
    }

    // Signed distance outside the nearest water. The open lake closes
    // before each cascade; islets and the spit are land inside it; the
    // thread stays cut through all of them from the first head to the pool.
    fn bank(self, r: Range, p: Vec2, down: f32, off: f32) -> f32 {
        let [first, ..] = self.step;
        let k = self.step.iter().skip(1).filter(|s| down >= s.x).count();
        let t = self.tarn(r, k);
        let v = ((down - t.lo) / (t.hi - t.lo)).clamp(0., 1.);
        let body = hill(2. * v - 1.);
        let waist = 1. - t.pinch.y * hill((v - t.pinch.x) / 0.14);
        let cove = 22. * (r.noise(p * 0.011 + 5.3) - 0.5);
        let open = (off - t.lean * body).abs() + 30. - (t.breadth * waist + 30.) * body + cove;
        let q = vec2(off, down);
        let at = t.islet.truncate();
        let size = t.islet.z;
        let calf = at + size * vec2(-0.8 * t.side, 2.1);
        let isles = (size - q.distance(at)).max(0.45 * size - q.distance(calf));
        let [tip, base] = t.spit;
        let along = base - tip;
        let h = ((q - tip).dot(along) / along.length_squared()).clamp(0., 1.);
        let tongue = 9. + 14. * h - (q - tip - along * h).length();
        let end = self.end();
        let run = -30.
            + 41.
                * (down.smoothstep(first.x - 45., first.x + 45.)
                    - down.smoothstep(end - 40., end + 40.));
        open.max(isles).max(tongue).min(off.abs() - run)
    }
}

// Places for the vegetation, wildlife and journal passes.
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "anchors await the vegetation and journal passes")
)]
impl Chain {
    fn at(self, r: Range, down: f32, off: f32) -> Vec2 {
        vec2(self.axis(r, down) + off, -2300. - down)
    }

    /// The wet thread: through every tarn and cascade to the pool.
    pub fn thread(self, r: Range, down: f32) -> Vec2 {
        self.at(r, down, 0.)
    }

    /// Open water of tarn `k` at its level, clear of its narrows.
    pub fn mirror(self, r: Range, k: usize) -> Vec3 {
        let t = self.tarn(r, k);
        let v = t.pinch.x + if t.pinch.x > 0.5 { -0.22 } else { 0.22 };
        let down = t.lo + v * (t.hi - t.lo);
        let p = self.at(r, down, t.lean * hill(2. * v - 1.));
        vec3(p.x, self.stage(down), p.y)
    }

    /// Where both shores of tarn `k` close in.
    pub fn narrows(self, r: Range, k: usize) -> Vec2 {
        let t = self.tarn(r, k);
        let down = t.lo + t.pinch.x * (t.hi - t.lo);
        self.at(r, down, t.lean * hill(2. * t.pinch.x - 1.))
    }

    /// Crown of the larger island in tarn `k`.
    pub fn islet(self, r: Range, k: usize) -> Vec3 {
        let i = self.tarn(r, k).islet;
        let p = self.at(r, i.y, i.x);
        vec3(p.x, self.stage(i.y) + 0.235 * i.z, p.y)
    }

    /// Amber Valley: its foot beyond the pool, a glade halfway up the
    /// climb, and the gap in the great range.
    pub fn amber(self, r: Range) -> [Vec2; 3] {
        let foot = self.end() + 420.;
        [foot, 0.5 * (foot + self.span), self.span].map(|down| self.thread(r, down))
    }
}

fn in_trough(x: f32, down: f32) -> bool {
    (350. ..3420.).contains(&down) && (x + 165.).abs() <= 1750.
}

// Cross-valley drainage into the first loch below Amber. The trunk ice
// cut deeper than this small glacier, leaving its source lake stranded
// above two falls. Distance u runs west from the receiving water.
const SOURCE: f32 = 1360.;

fn side_valley(p: Vec2) -> bool {
    (-7700. ..-6100.).contains(&p.y) && (-4300. ..1610.).contains(&p.x)
}

impl Chain {
    fn line(self, u: f32) -> f32 {
        self.inlet.y
            + u.smoothstep(0., 417.)
                * (56. * (self.phase + u * 0.0051).sin() + 17. * (u * 0.016 - self.phase).sin())
            - 0.083 * u
    }

    fn tributary_stage(u: f32) -> f32 {
        // Both steep reaches sit on a head of water even on coarse rings.
        0.091 * (u - 363.).clamp(0., 813.)
            + 159. * u.smoothstep(567., 604.)
            + 88. * u.smoothstep(869., 902.)
            + 32. * u.smoothstep(943., 1136.)
    }

    fn mouth_flow(self, p: Vec2, depth: f32) -> Vec2 {
        let u = self.inlet.x - p.x;
        if !(363. ..1176.).contains(&u) {
            return Vec2::ZERO;
        }
        let core = hill((p.y - self.line(u)) / 14.);
        if core <= 0. {
            return Vec2::ZERO;
        }
        let tangent = vec2(2., self.line(u - 1.) - self.line(u + 1.));
        let grade = (Self::tributary_stage(u + 2.) - Self::tributary_stage(u - 2.)) * 0.25;
        let run = u.smoothstep(363., 390.) * (1. - u.smoothstep(1140., 1176.));
        let speed = (0.28 + 3.1 * grade.max(0.).sqrt()).min(1.65);
        tangent.normalize_or_zero() * (speed * run * core * depth.smoothstep(0.32, 2.4))
    }

    fn hanging(self, r: Range, p: Vec2, dry: Surface) -> Surface {
        let u = self.inlet.x - p.x;
        if !(-263. ..1970.).contains(&u) {
            return dry;
        }
        let across = p.y - self.line(u);
        let a = across.abs();
        let tail = (u - SOURCE).max(0.);
        let radius = vec2(a, tail * 0.82).length();
        if radius >= 441. {
            return dry;
        }
        let ripple = r.noise(p * 0.021) - 0.5;
        let joint = r.noise(p * vec2(0.005, 0.009)) - 0.5;
        let lake = u.smoothstep(1176., SOURCE);
        let plunge = 32. * hill((u - 506.) / 73.) + 21. * hill((u - 810.) / 58.);
        let breadth = 18.
            + plunge
            + 3. * ripple
            + (87. + 48. * joint) * lake
            + 73. * (1. - u.smoothstep(135., 403.));
        let bank = radius - breadth;
        let stage = Self::tributary_stage(u);
        // Truncated spurs frame the lip. Spread each steep knickpoint
        // out over a longer reach beyond the broken inner parapets.
        let face = bank + 16. * joint + 5. * ripple;
        let cheek = face.smoothstep(18., 51.);
        let toe = (bank * 0.53).clamp(-8., 88.);
        let rock = (22. + 67. * joint + 9. * ripple) * cheek;
        let apron = u.smoothstep(176., 464.) * face.smoothstep(9., 135.);
        let wall = (155. + 118. * joint + 57. * lake) * face.smoothstep(103., 182.);
        let bed = stage + toe + rock + apron * (wall + 0.42 * u.min(890.) - stage);
        let w = u.smoothstep(-263., -56.) * (1. - radius.smoothstep(181., 441.));
        // At the mouth only excavate, so the old loch stays open.
        let bed = bed.min(dry.bed).lerp(bed, u.smoothstep(98., 315.));
        Surface {
            bed: dry.bed.lerp(bed, w),
            water_y: stage * (1. - bank.smoothstep(4., 42.)),
        }
    }
}

/// Only the five falling outlets discharge on the chain. Reject flat shelves
/// before solving for the warped axis, then stay inside the 11 m cut.
pub(super) fn current(seed: u32, p: Vec2, depth: f32) -> Vec2 {
    if side_valley(p) {
        return Chain::new(Range::new(seed)).mouth_flow(p, depth);
    }
    let down = -2300. - p.y;
    if !in_trough(p.x, down) {
        return Vec2::ZERO;
    }
    let r = Range::new(seed);
    let c = Chain::new(r);
    let Some(step) = c.step.iter().skip(1).find(|s| (s.x - down).abs() < RISER) else {
        return Vec2::ZERO;
    };
    let axis = |z| c.axis(r, -2300. - z);
    let core = hill((p.x - axis(p.y)) / 11.);
    if core == 0. {
        return Vec2::ZERO;
    }
    let grade = (c.stage(down - 2.) - c.stage(down + 2.)).max(0.) * 0.25;
    let run = 1. - (down - step.x).abs().smoothstep(RISER - 14., RISER);
    let speed = (0.28 + 3.1 * grade.sqrt()).min(1.65);
    super::Vale::north_flow(p.y, depth, speed * run * core, axis)
}

/// Sink the chain into `dry`, the surface without it. Exactly `dry`
/// south of z = -2650 and away from the shores and hanging tributary.
pub fn surface(r: Range, p: Vec2, dry: Surface) -> Surface {
    if side_valley(p) {
        return Chain::new(r).hanging(r, p, dry);
    }
    let down = -2300. - p.y;
    if !in_trough(p.x, down) {
        return dry;
    }
    let c = Chain::new(r);
    let off = p.x - c.axis(r, down);
    let [first, ..] = c.step;
    let end = c.end();
    let lon = down.smoothstep(first.x - 150., first.x - 40.)
        * (1. - down.smoothstep(end + 40., end + 220.));
    if lon <= 0. || off.abs() > 560. {
        return dry;
    }
    let bank = c.bank(r, p, down, off);
    let stage = c.stage(down);
    // Ripple the margins and benches, never the thalweg.
    let grit = 3. * (r.noise(p * 0.047 - 9.1) - 0.5) * bank.smoothstep(-4., 14.);
    let bed = stage + (0.235 * bank.min(65.)).max(-12.) + grit;
    let land = lon * (1. - bank.smoothstep(20., 220.));
    // As on the Stair, the water table dives under the banks.
    let wet = lon * (1. - bank.smoothstep(8., 53.));
    Surface {
        bed: dry.bed + (bed - dry.bed) * land,
        water_y: dry.water_y + (stage - dry.water_y) * wet,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn amber_keeps_a_low_flight_lane_all_the_way_to_the_pass() {
        for seed in [0, 1, 47, u32::MAX] {
            let r = Range::highlands(seed);
            let c = Chain::new(r);
            let [foot, _, pass] = c.amber(r);
            for i in 0..=400 {
                let down = -2300. - foot.lerp(pass, i as f32 / 400.).y;
                for lateral in [-24., 0., 24.] {
                    let p = c.at(r, down, lateral);
                    // The saddle is at most 462 m over the drowned loch;
                    // allow for the local rock and gravel above the grade.
                    assert!(r.floor(p) < 535., "blocked at {p:?} for seed {seed}");
                }
            }
        }
    }

    #[test]
    fn hanging_lake_discharge_reaches_the_loch_between_dry_banks() {
        for seed in [0, 1, 47, u32::MAX] {
            let r = Range::highlands(seed);
            let v = r.vale.unwrap();
            let c = Chain::new(r);
            let mut prev = f32::INFINITY;
            for j in (0..=1360).rev() {
                let u = j as f32;
                let p = vec2(c.inlet.x - u, c.line(u));
                let s = r.surface(p);
                assert!(s.wet() && s.water_y <= prev + 0.001, "{seed} {p:?}");
                let drift = v.current(p, s.water_y - s.bed);
                if (400..1130).contains(&j) {
                    assert!(drift.x > 0. && r.surface(p + drift).water_y < s.water_y);
                    for side in [-1., 1.] {
                        assert!(!r.surface(p + Vec2::Y * (side * 79.)).wet());
                    }
                } else if !(330..=1200).contains(&j) {
                    assert_eq!(drift, Vec2::ZERO);
                }
                prev = s.water_y;
            }
            assert!(prev.abs() < 0.001);
        }
    }

    #[test]
    fn northern_currents_follow_wet_downhill_threads_only() {
        for seed in [0, 47, u32::MAX, 0] {
            let r = Range::highlands(seed);
            let v = r.vale.unwrap();
            let c = Chain::generate(r);
            let check = |p: Vec2, tangent: Vec2| {
                let s = r.surface(p);
                let flow = v.current(p, s.water_y - s.bed);
                assert!(flow.y < 0. && flow.length() <= 1.66, "{seed} {p:?}");
                assert!(flow.normalize().dot(tangent.normalize()) > 0.999);
                assert!(r.surface(p + flow).water_y < s.water_y);
                assert_eq!(v.current(p, -1.), Vec2::ZERO);
                // Even with water at this latitude, unrelated lakes are still.
                assert_eq!(v.current(p + Vec2::X * 600., 5.), Vec2::ZERO);
            };
            let gorge = |z| vec2(v.gorge_axis(z), z);
            for z in [-440., -104., 245., 672.] {
                check(gorge(z), gorge(z - 1.) - gorge(z + 1.));
            }
            assert_eq!(v.current(gorge(875.), 5.), Vec2::ZERO);
            let at = |d| c.thread(r, d);
            for s in c.step.iter().skip(1) {
                for d in [s.x - 23., s.x, s.x + 23.] {
                    check(at(d), at(d + 1.) - at(d - 1.));
                }
                for d in [s.x - 145., s.x + 145.] {
                    assert_eq!(v.current(at(d), 5.), Vec2::ZERO);
                }
            }
        }
    }

    #[test]
    fn neither_divide_lochs_nor_open_sea_inherit_river_drift() {
        let mut lochs = 0;
        for seed in [0, 47, u32::MAX] {
            let r = Range::highlands(seed);
            let v = r.vale.unwrap();
            let c = Chain::new(r);
            // Follow the same trough into the Divide, beyond the end fade.
            for down in (3450..6500).step_by(50) {
                let p = c.thread(r, down as f32);
                let s = r.surface(p);
                if s.wet() {
                    lochs += 1;
                    assert_eq!(v.current(p, s.water_y - s.bed), Vec2::ZERO);
                }
            }
            for x in [2930., v.gate.x, v.gate.x + 1200.] {
                let p = v.outlet(x);
                let s = r.surface(p);
                assert!(s.wet());
                assert_eq!(v.current(p, s.water_y - s.bed), Vec2::ZERO);
            }
        }
        assert!(lochs > 0);
    }

    #[test]
    fn stair_is_wet_and_never_rises_to_the_lower_pool() {
        for seed in [0, 1, 47, 101, u32::MAX] {
            let r = Range::highlands(seed);
            let c = Chain::new(r);
            let [first, ..] = c.step;
            let mut prev = f32::INFINITY;
            let mut down = first.x + 46.;
            while down < c.end() - 90. {
                let p = c.thread(r, down);
                let s = r.surface(p);
                assert!(
                    s.wet() && s.water_y <= prev + 0.001,
                    "stair interrupted at {p:?} for seed {seed}"
                );
                prev = s.water_y;
                down += 1.;
            }
            assert!(prev.abs() < 0.001, "seed {seed} ends at {prev}");
            let mut level = f32::INFINITY;
            for k in 0..=TARNS {
                let lake = c.mirror(r, k);
                assert!(lake.y < level && (k == TARNS || lake.y >= 9.));
                level = lake.y;
                let isle = c.islet(r, k);
                assert!(!r.surface(vec2(isle.x, isle.z)).wet() && isle.y > lake.y);
                assert!(c.narrows(r, k).distance(vec2(lake.x, lake.z)) < 600.);
            }
            let [foot, glade, pass] = c.amber(r);
            assert!(pass.y < glade.y && glade.y < foot.y && foot.y < c.mirror(r, TARNS).z);
        }
    }

    #[test]
    fn lakes_join_the_dry_field_and_leave_the_stair_alone() {
        for seed in [0, 47, u32::MAX] {
            let r = Range::highlands(seed);
            let top = Chain::new(r).stage(0.);
            for i in 0..3000 {
                let k = i as f32;
                let n = vec2(r.scatter(vec2(k, 5.)), r.scatter(vec2(k, 6.))) - 0.5;
                let p = (vec2(-165., -4400.) + n * vec2(3500., 3100.)).floor();
                let s = r.surface(p);
                assert_eq!(s.bed.to_bits(), r.surface(p).bed.to_bits());
                assert_eq!(s.water_y.to_bits(), r.surface(p).water_y.to_bits());
                let next = r.surface(p + vec2(1., -1.));
                assert!((next.bed - s.bed).abs() < 60., "seed {seed} tears at {p:?}");
                // No perched or bottomless water above the tide.
                assert!((0. ..=top).contains(&s.water_y), "seed {seed} at {p:?}");
                assert!(!s.wet() || s.water_y < 0.5 || s.water_y - s.bed < 12.5);
                // South of the line, and outside the chain, nothing changes.
                let q = vec2(p.x, -2650. + 1900. * n.y.abs());
                let marked = Surface {
                    bed: k,
                    water_y: -k,
                };
                let same = surface(r, q, marked);
                assert_eq!(same.bed.to_bits(), k.to_bits());
                assert_eq!(same.water_y.to_bits(), (-k).to_bits());
            }
        }
    }
}
