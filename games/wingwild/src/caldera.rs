//! Fire country: a sleeping volcano standing in the sea beyond the gate,
//! and a green caldera sunk into the south-west. Both are read off the
//! bearing from their centre through seeded noise, so neither outline is
//! a circle and nothing repeats round the rim. The sea owns the crater:
//! one gap drops below the tide and floods it at level zero.
use crate::range::Range;
use glam::{FloatExt, Vec2, vec2};

/// Furthest reach of the cone, and the radius of its drowned apron.
const SPAN: f32 = 2000.;
const BASE: f32 = 1700.;
/// Crest radius of the hollow, and the reach of its two cut exits.
const RIM: f32 = 800.;
const REACH: f32 = 2200.;

/// Where a point stands in the fire country, for paint and wayfinding.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Site {
    Lagoon,
    Gap,
    Cone,
    Skirt,
    Hollow,
    Wall,
    Breach,
}
impl Site {
    /// Fresh lava and the tide carry no trees.
    pub fn barren(self) -> bool {
        matches!(self, Self::Lagoon | Self::Gap | Self::Cone)
    }
}

#[derive(Clone, Copy)]
pub struct Fire {
    seed: u32,
    /// Middle of the crater lagoon, and the bearing of the rim's gap.
    pub cone: Vec2,
    pub gap: Vec2,
    crater: f32,
    peak: f32,
    /// Middle of the green floor; bearings of the low breach and the col.
    pub hollow: Vec2,
    pub breach: Vec2,
    pub col: Vec2,
}

// Level treads under short risers: basalt benches a bird can stand on.
fn ledges(h: f32, step: f32) -> f32 {
    let k = (h / step).floor();
    step * (k + (h / step - k).smoothstep(0.55, 1.))
}

impl Fire {
    pub fn new(r: Range, gate: Vec2) -> Self {
        let n = |k: f32| r.scatter(vec2(829., k));
        // The gap faces back to the stacks; the breach opens towards the
        // Stair, and the col sits well round the rim from it.
        let out = -0.8 + 0.7 * (n(7.) - 0.5);
        Self {
            seed: r.seed,
            cone: gate + vec2(5300. + 300. * n(1.), -1900. - 400. * n(2.)),
            gap: Vec2::from_angle(std::f32::consts::PI + 0.9 * (n(3.) - 0.5)),
            crater: 520. + 120. * n(4.),
            peak: 720. + 160. * n(5.),
            hollow: vec2(-3400. - 600. * n(6.), 4000. + 500. * n(9.)),
            breach: Vec2::from_angle(out),
            col: Vec2::from_angle(out + 2.2 + 0.8 * n(8.)),
        }
    }

    /// Younger lava and the caldera floor bury the older folded country.
    pub(crate) fn bedrock(self, p: Vec2) -> f32 {
        p.distance(self.cone).smoothstep(BASE, SPAN)
            * p.distance(self.hollow).smoothstep(1.65 * RIM, REACH)
    }

    fn land(self) -> Range {
        Range::new(self.seed)
    }

    /// Bearing from `at`, and the distance measured against a lobed
    /// outline: `wobble` is how far the shore strays from a circle.
    fn polar(self, p: Vec2, at: Vec2, k: f32, wobble: f32) -> (Vec2, f32) {
        let d = p - at;
        let len = d.length();
        let u = d / len.max(1.);
        let lobe = self.land().noise(u * 1.3 + k);
        (u, len * (1. - wobble + 2. * wobble * lobe))
    }

    /// The cone over `sea`, the bed without it. Exactly `sea` outside
    /// `SPAN`; the lagoon, gap and apron all lie below the tide.
    pub fn volcano(self, p: Vec2, floor: f32, sea: impl FnOnce() -> f32) -> f32 {
        if (p - self.cone).length_squared() >= SPAN * SPAN {
            return sea();
        }
        let (u, rho) = self.polar(p, self.cone, 17.3, 0.15);
        if rho >= BASE {
            return sea();
        }
        let r = self.land();
        let gap = u.dot(self.gap).smoothstep(0.8, 0.97);
        // A broken crown: high horns, low shoulders and the one gap.
        let crown = 0.55 + 0.45 * r.noise(u * 2.6 + 5.1);
        let rim = (self.peak * crown).lerp(-30., gap);
        let t = (rho - self.crater) / (BASE - self.crater);
        let mut h = if t < 0. {
            let s = (rho / self.crater).smoothstep(0.55, 1.);
            (-28_f32).lerp(rim, s * s.sqrt())
        } else {
            floor + (rim - floor) * (1. - t).powf(2.4)
        };
        let land = h.smoothstep(0., 40.) * (1. - gap);
        if land > 0. {
            // Radial ribs between gullies, strongest on the middle flank.
            let rib = 1. - (2. * r.noise(u * 7. + 3.7) - 1.).abs();
            let flank = (4. * t * (1. - t)).clamp(0., 1.);
            let grit = r.noise(p * 0.021) - 0.5;
            h += land * (90. * (rib - 0.5) * flank + 9. * grit);
            h = h.lerp(ledges(h.max(0.), 38.), 0.6 * land);
        }
        let w = 1. - rho.smoothstep(0.86 * BASE, BASE);
        if w >= 1. { h } else { sea().lerp(h, w) }
    }

    /// The hollow sunk into `old`, the bed without it. Exactly `old`
    /// outside `REACH`. The exits only excavate: they never dam a valley.
    pub fn hollow(self, p: Vec2, old: f32) -> f32 {
        let d = p - self.hollow;
        if d.length_squared() >= REACH * REACH {
            return old;
        }
        let (u, rho) = self.polar(p, self.hollow, 41.9, 0.2);
        let s = rho / RIM;
        let breach = u.dot(self.breach).smoothstep(0.9, 0.985);
        let col = u.dot(self.col).smoothstep(0.93, 0.99);
        let exit = breach.max(col);
        if s >= 1.75 && exit <= 0. {
            return old;
        }
        let r = self.land();
        // The floor drains out through the breach and stays in the trees'
        // band; the crest founders to nothing there and to a col behind.
        let floor = 80. + 12. * (r.noise(p * 0.006 + 2.9) - 0.5)
            - 0.02 * d.dot(self.breach).clamp(-700., 700.);
        let crest = (180. + 120. * r.noise(u * 2.3 + 9.4)) * (1. - breach) * (1. - 0.62 * col);
        let wall = s.smoothstep(0.65, 1.);
        let shape = floor + ledges(crest * wall * wall.sqrt(), 46.);
        let bed = old.lerp(shape, 1. - s.smoothstep(1., 1.75));
        let channel = floor + ledges(crest, 46.) + 0.06 * (rho - RIM).max(0.);
        bed.lerp(bed.min(channel), exit * (1. - s.smoothstep(1.75, 2.2)))
    }

    /// Identity of `p`, or `None` outside both places.
    pub fn site(self, p: Vec2) -> Option<Site> {
        if (p - self.cone).length_squared() < SPAN * SPAN {
            let (u, rho) = self.polar(p, self.cone, 17.3, 0.15);
            let t = (rho - self.crater) / (BASE - self.crater);
            return if t >= 1. {
                None
            } else if u.dot(self.gap) > 0.9 && t < 0.7 {
                Some(Site::Gap)
            } else if rho < 0.6 * self.crater {
                Some(Site::Lagoon)
            } else if t < 0.34 {
                Some(Site::Cone)
            } else {
                Some(Site::Skirt)
            };
        }
        if (p - self.hollow).length_squared() >= REACH * REACH {
            return None;
        }
        let (u, rho) = self.polar(p, self.hollow, 41.9, 0.2);
        let s = rho / RIM;
        if s < 0.65 {
            Some(Site::Hollow)
        } else if u.dot(self.breach) > 0.9 && s < 2.2 {
            Some(Site::Breach)
        } else if s < 1.75 {
            Some(Site::Wall)
        } else {
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sea_floods_the_crater_through_its_gap_at_one_level() {
        for seed in [0, 1, 7, 47, u32::MAX] {
            let r = Range::highlands(seed);
            let v = r.vale.unwrap();
            let f = v.fire;
            // Nothing inside the demonstration corridor moves.
            assert!(f.cone.x - SPAN > v.gate.x + 3250.);
            let mark = f.volcano(f.cone - Vec2::X * (SPAN + 1.), -52., || 7.);
            assert_eq!(mark.to_bits(), 7_f32.to_bits());
            // No sill and no perched water from the lagoon to the shelf.
            for i in 0..=1250 {
                let p = f.cone + f.gap * i as f32;
                let s = v.surface(r, p);
                assert!(s.water_y == 0. && s.bed < -1., "seed {seed} at {p:?}");
            }
            let rim = (0..=1250)
                .map(|i| v.surface(r, f.cone - f.gap * i as f32).bed)
                .fold(f32::MIN, f32::max);
            assert!(rim > 250., "seed {seed} rim {rim}");
            assert_eq!(f.site(f.cone), Some(Site::Lagoon));
            assert_eq!(f.site(f.cone + f.gap * 500.), Some(Site::Gap));
        }
    }

    #[test]
    fn hollow_floor_is_dry_behind_a_low_breach_a_col_and_a_wall() {
        for seed in [0, 1, 7, 47, u32::MAX] {
            let r = Range::highlands(seed);
            let v = r.vale.unwrap();
            let f = v.fire;
            let home = v.surface(r, f.hollow);
            assert!(!home.wet() && (40. ..130.).contains(&home.bed));
            // Highest ground met flying a kilometre out on one bearing.
            let over = |dir: Vec2| {
                (0..=250)
                    .map(|i| v.surface(r, f.hollow + dir * (4 * i) as f32).bed)
                    .fold(f32::MIN, f32::max)
            };
            let (low, col, wall) = (over(f.breach), over(f.col), over(f.breach.perp()));
            assert!(low < home.bed + 40., "seed {seed} breach sill {low}");
            assert!(col > low + 10. && col + 20. < wall, "seed {seed} col {col}");
            assert!(wall > home.bed + 100., "seed {seed} wall {wall}");
            let far = f.hollow + f.col * (REACH + 1.);
            assert_eq!(f.hollow(far, -7.).to_bits(), (-7_f32).to_bits());
            assert_eq!(f.site(f.hollow), Some(Site::Hollow));
            assert_eq!(f.site(f.hollow + f.breach * 1100.), Some(Site::Breach));
            assert!(!v.bare(f.hollow));
        }
    }
}
