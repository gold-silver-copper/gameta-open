//! A hanging glacier feeding the north bank of the drowned trough.
//! In its own frame t runs uphill (north); x is across the moving ice.
use super::{Range, Surface, bend, hill, sites, warp};
use crate::drainage::incision::{Catchment, beds};
use glam::{FloatExt, Vec2, vec2};

// Pick a point in the existing lake in warped space. Invert the slow warp
// here, not along the stream: then the stream can never double back and
// the very same frame fits in a single shader uniform.
fn survey(r: Range, trough: Vec2, strike: Vec2) -> [f32; 4] {
    let a = -1450.;
    let lake = trough + a * strike - bend(r, a) * strike.perp();
    let mut mouth = lake;
    for _ in 0..5 {
        mouth = lake - 1700. * warp(r, mouth);
    }
    let phase = r.scatter(vec2(977., 12.)) * std::f32::consts::TAU;
    let scale = 0.91 + 0.19 * r.scatter(vec2(977., 13.));
    [mouth.x, mouth.y, phase, scale]
}

// Do the five warp inversions once per terrain worker, not per vertex.
// All inputs (including trough and strike) derive solely from the seed.
fn frame(r: Range, trough: Vec2, strike: Vec2) -> [f32; 4] {
    thread_local! {
        static LAST: std::cell::Cell<Option<(u32, [f32; 4])>> = const { std::cell::Cell::new(None) };
    }
    LAST.try_with(|slot| {
        if let Some((seed, frame)) = slot.get()
            && seed == r.seed
        {
            return frame;
        }
        let frame = survey(r, trough, strike);
        slot.set(Some((r.seed, frame)));
        frame
    })
    .unwrap_or_else(|_| survey(r, trough, strike))
}

impl Range {
    /// Ice has already cut through the underlying folds. Keep the surveyed
    /// keel and both gliding lanes; show the bedrock again on the shoulders.
    pub(crate) fn bedrock(self, p: Vec2) -> f32 {
        let [x, z, phase, scale] = self.glacier();
        let t = z - p.y;
        if scale <= 0. || !(0. ..6100.).contains(&t) {
            return 1.;
        }
        let cross = (p.x - x - axis(t, phase)).abs() / scale;
        1. - (1. - cross.smoothstep(450., 1450.))
            * t.smoothstep(0., 1300.)
            * (1. - t.smoothstep(4600., 6100.))
    }
    pub(crate) fn glacier(self) -> [f32; 4] {
        if self.vale.is_none() || self.profile().is_some() {
            return [0.; 4];
        }
        let (_, _, trough, strike, _) = sites(&self);
        frame(self, trough, strike)
    }
}

// light.wgsl::glacier repeats this short plan view, not the relief.
fn axis(t: f32, phase: f32) -> f32 {
    let s = 137. * (t * 0.0021 + phase).sin() + 37. * (t * 0.0053 - phase).sin();
    s * t.smoothstep(0., 940.) - 0.17 * t
}

fn fork(t: f32) -> f32 {
    t.smoothstep(1830., 2390.) * (1. - t.smoothstep(3260., 3900.))
}

// Follow the lower passage until it rejoins the main tongue. Pinch
// the run beside the end of the keel to leave the east approach intact.
fn west(split: f32) -> f32 {
    -153. * split
}

// Distance and half-width in the ice frame, including the rounded head.
fn channel(t: f32, offset: f32, phase: f32) -> (f32, f32) {
    let radius = vec2(offset, 0.5 * (t - HEAD).max(0.)).length();
    let pinch = (t - 1910.).abs().smoothstep(70., 240.);
    let width = 13. + 8. * pinch + 1.5 * (0.031 * t + phase).sin();
    (radius, width)
}

fn ice_floor(t: f32, toe: f32) -> f32 {
    -21. + 304. * toe + 0.112 * (t - 1650.).max(0.)
}

const HEAD: f32 = 3120.;
const INCISION: f32 = 4.;

impl Range {
    pub(crate) fn melt_current(self, p: Vec2, depth: f32) -> Vec2 {
        let (_, _, trough, strike, _) = sites(&self);
        let d = p - trough;
        if d.x.abs() > 4500. || !(-6600. ..2000.).contains(&d.y) {
            return Vec2::ZERO;
        }
        let [mx, mz, phase, scale] = frame(self, trough, strike);
        let t = mz - p.y;
        if !(1400. ..HEAD + 45.).contains(&t) {
            return Vec2::ZERO;
        }
        let line = |t| axis(t, phase) + scale * west(fork(t));
        let (radius, width) = channel(t, (p.x - mx - line(t)) / scale, phase);
        let core = hill(radius / width);
        if core <= 0. {
            return Vec2::ZERO;
        }
        // t increases northward, so a parcel loses t as it gains z.
        let tangent = vec2(line(t - 1.) - line(t + 1.), 2.);
        let stage = |t: f32| (ice_floor(t, t.smoothstep(1400., 1650.)) - INCISION).max(0.);
        let grade = (stage(t + 2.) - stage(t - 2.)) * 0.25;
        let speed = (0.28 + 3.1 * grade.max(0.).sqrt()).min(1.65);
        let run = stage(t).smoothstep(0., 9.);
        tangent.normalize_or_zero() * (speed * run * core * depth.smoothstep(0.32, 2.4))
    }
}

pub(super) fn surface(r: Range, p: Vec2, trough: Vec2, strike: Vec2, old: f32) -> Surface {
    let mut s = Surface {
        bed: old,
        water_y: 0.,
    };
    // Mouth differs from trough by at most 1450 + 1100 + 850 per axis.
    let d = p - trough;
    if d.x.abs() > 6500. || !(-9600. ..4000.).contains(&d.y) {
        return s;
    }
    let [mx, mz, phase, scale] = frame(r, trough, strike);
    let t = mz - p.y;
    if !(-450. ..6100.).contains(&t) {
        return s;
    }
    let x = (p.x - mx - axis(t, phase)) / scale;
    let w = x.abs();
    let spread = t.smoothstep(0., 1300.);
    let weight = t.smoothstep(-450., 0.)
        * (1. - t.smoothstep(5100., 6100.))
        * (1. - w.smoothstep(150. + 610. * spread, 660. + 930. * spread));
    if weight <= 0. {
        return s;
    }

    let toe = t.smoothstep(1400., 1650.);
    let floor = ice_floor(t, toe);
    let split = fork(t);
    let east = x.smoothstep(-53., 53.);
    let lift = split * east * 78.;
    // Broad west cut vs a narrower hanging shelf to the east. The keel
    // narrows as it loses height so the low lines rejoin without a lip.
    let keel = (split - w / 103.).max(0.);
    let fin = 370. + 168. * hill((t - 2680.) / 360.) + 92. * hill((t - 3100.) / 150.);
    let drift = r.noise(p * 0.0067) - 0.5;
    let bank = 48. + 26. * drift + split * (177. - 64. * east);
    let face = ((w - bank) / (105. + 63. * drift)).clamp(0., 1.);
    let shoulder = face * (1. - 0.27 * w.smoothstep(305., 610.));
    let wall = 55. + spread * (211. + 96. * drift + 62. * (t * 0.004 + phase).sin());

    // Transverse tension cracks bow downstream in the faster middle ice.
    // Disturb spacing with longitudinal strain, break off individual tips
    // and split a thin secondary fracture from the main cut.
    let strain = r.noise(vec2(t * 0.004, 71.));
    let shear = r.noise(p * 0.019);
    let arc = t - 0.00046 * w.min(740.).powi(2) + 17. * drift + 8. * shear;
    let cycle = arc / 121. + 0.63 * strain + phase;
    let lip = cycle - cycle.round();
    let crack = hill(lip / 0.19) + 0.42 * hill((lip - 0.23 + 0.12 * drift) / 0.087);
    let cut = crack * (15. + 33. * shear) * (0.65 + drift);
    let ribs = 19. * drift + 6. * shear - cut;
    let ridge = (w - 441. - 33. * drift - 26. * (t * 0.003 + phase).sin()).abs();
    let moraine = 44. * hill(ridge / 58.) + 69. * hill((w - 659.) / 91.);
    let ice = shoulder * wall + keel * fin + lift + spread * moraine;
    // Horns at different depths flank a notched headwall. Leave the
    // centre line low enough to clear from behind the cirque.
    let crest = (1. - ((t - 4870. - 0.32 * x) / 890.).abs()).max(0.);
    let horn = (1. - ((w - 385.) / 330.).abs()).max(0.);
    let crown = crest * (92. + horn * (525. + 154. * drift));
    let flutes = 2.8 * (x * 0.078 + 4. * drift).sin() * toe;
    let mut h = floor + ice + crown + (shoulder + keel).min(1.) * ribs + shear + flutes;
    // Beyond the lateral moraines, cut into the valley shoulders from
    // alternate sides. The upper branches breach the arêtes, but each
    // stone chute runs out on the moraine above the moving ice.
    if w > 479. && t > 450. {
        let up = (w - 479.) / 737.;
        let strike = (t - 0.27 * w + 34. * drift) / 893. + x.signum() * 0.31;
        let basin = Catchment::new(strike, up);
        let head = 0.64 + 0.21 * (t * 0.0021 + phase).sin();
        let bowl = basin.scoop(up, head);
        let back = w - 1080. - 0.076 * t - 37. * drift;
        let rib = (1. - (back / 586.).max(-back / 425.)).max(0.);
        let lift = (344. + 541. * basin.side + 130. * drift) * rib;
        let rock = lift * (1. - (0.81 * bowl).max(0.61 * basin.cut));
        let talus = (0.59 * (w - 479.)).min(145.) * (1. - basin.cut);
        let step = beds(rock, 0.32 * t + 0.26 * x + 7. * shear, 34.);
        let face = talus.max(rock + rib * (0.61 * step + 0.74 * ribs));
        h += face * t.smoothstep(450., 1150.) * up.smoothstep(0., 0.19);
    }
    s.bed = old + weight * (h - old);

    // Round the source into the ice. The stage follows the unfractured
    // grade, not the noisy skin. Only excavate: the table dives under
    // the dry banks and meets the drowned approach at exactly zero.
    if (1400. ..HEAD + 100.).contains(&t) && (x - west(split)).abs() < 50. {
        let (radius, width) = channel(t, x - west(split), phase);
        let bank = radius - width;
        if bank < 26. {
            let level = floor - INCISION;
            let bed = level + (1.1 * bank).max(-3.5);
            let cut = t.smoothstep(1400., 1430.) * (1. - bank.smoothstep(2., 26.));
            s.bed -= cut * (s.bed - bed).max(0.);
            s.water_y = level.max(0.) * (1. - bank.smoothstep(4., 26.));
        }
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn melt_runs_between_banks_into_still_water() {
        for seed in [0, 1, 47, u32::MAX] {
            let r = Range::highlands(seed);
            let v = r.vale.unwrap();
            let [mx, mz, phase, scale] = r.glacier();
            let at = |t| vec2(mx + axis(t, phase) + scale * west(fork(t)), mz - t);
            let mut last = f32::INFINITY;
            for i in (1390..=3110).rev() {
                let t = i as f32;
                let p = at(t);
                let s = r.surface(p);
                let flow = v.current(p, s.water_y - s.bed);
                assert!(s.wet() && s.water_y <= last + 0.001, "{seed} {p:?}");
                last = s.water_y;
                if i >= 1460 {
                    // Even through the dogleg, a floating body moves along
                    // the wet cut to lower water, not straight across a bank.
                    let next = r.surface(p + flow);
                    assert!(next.wet() && next.water_y < s.water_y);
                    assert!(flow.normalize().dot((at(t - 1.) - p).normalize()) > 0.99);
                    for side in [-1., 1.] {
                        assert!(!r.surface(p + Vec2::X * (side * 29. * scale)).wet());
                    }
                } else if i <= 1400 {
                    assert!(s.water_y.abs() < 0.001 && flow == Vec2::ZERO);
                }
            }
            for t in [3100., 2700., 2100., 1800., 1650., 1525., 1400.] {
                let p = at(t);
                println!("{seed} melt t={t}: {p:?} y={}", r.surface(p).water_y);
            }
        }
    }

    #[test]
    fn drowned_cut_reaches_the_toe_between_dry_banks() {
        for seed in [0, 1, 47, u32::MAX] {
            let r = Range::highlands(seed);
            let [mx, mz, phase, scale] = r.glacier();
            for i in -8..=140 {
                let t = i as f32 * 10.;
                let p = vec2(mx + axis(t, phase), mz - t);
                for side in [-1., 1.] {
                    let s = r.surface(p + Vec2::X * (side * 16.));
                    assert!(s.wet() && s.water_y.abs() < 0.01, "{seed}: {p:?}");
                    if t > 950. {
                        assert!(r.bed(p + Vec2::X * (side * 205. * scale)) > 50.);
                    }
                }
            }
        }
    }

    #[test]
    fn keel_splits_two_open_passages_at_different_levels() {
        for seed in [0, 1, 47, u32::MAX] {
            let r = Range::highlands(seed);
            let [mx, mz, phase, scale] = r.glacier();
            let at = |t: f32, x: f32| vec2(mx + axis(t, phase) + scale * x, mz - t);
            for i in 0..=235 {
                let t = 1650. + i as f32 * 10.;
                let bed = |x: f32| r.bed(at(t, x));
                let split = fork(t);
                let low = bed(-153. * split);
                let high = bed(128. * split);
                // No hidden step at either junction; the routes stay
                // within a few metres of their respective glide grades.
                let grade = 283. + 0.112 * (t - 1650.);
                assert!((low - grade).abs() < 12., "{seed}: {t} low {low}");
                assert!((high - grade - 78. * split).abs() < 12.);
                if split >= 1. {
                    assert!(high > low + 55. && bed(0.) > high + 165.);
                    assert!(bed(-351.) > low + 35. && bed(313.) > high + 35.);
                }
            }
            // With --nocapture, report world-space fixes for both approaches.
            let fixes = [4000., 3500., 2700., 2300., 2000., 1650., 1300., 600., 0.];
            for t in fixes {
                let west = at(t, -153. * fork(t));
                let east = at(t, 128. * fork(t));
                println!("{seed} t={t}: west {west:?} east {east:?}");
            }
        }
    }
}
