//! Shared bedrock beneath the wilderness. A world has a chain direction,
//! spacing and degree of uplift. Across that fabric, faults expose rock of
//! different ages. Drainage owns the valley floor, not the mountain profile.
use crate::drainage::incision::{Catchment, beds};
use crate::range::{Range, Surface};
use glam::{FloatExt, Vec2, vec2};

#[derive(Clone, Copy)]
pub(crate) struct Crust {
    strike: Vec2,
    spacing: f32,
    uplift: f32,
    dip: f32,
    shelf: f32,
}

impl Crust {
    pub fn new(r: Range) -> Self {
        let n = |i| r.scatter(vec2(-361., i));
        Self {
            strike: Vec2::from_angle(n(1.) * std::f32::consts::PI),
            spacing: 4800. + 9500. * n(2.),
            uplift: 0.45 + 1.15 * n(3.),
            dip: 0.48 * (n(4.) - 0.5),
            shelf: 0.36 + 0.31 * n(5.),
        }
    }

    // Along strike, across strike. Bend both axes before doing any folding;
    // otherwise the same straight fault can be seen repeating to the horizon.
    fn frame(self, r: Range, p: Vec2) -> Vec2 {
        let q = vec2(p.dot(self.strike), self.strike.perp_dot(p));
        let bend = r.noise(q * 0.00018 + 42.) - 0.5;
        let shear = r.noise(q * 0.000078 - 62.) - 0.5;
        q + vec2(bend * 1380. + shear * 3500., shear * 6200. + bend * 1060.)
    }

    pub fn stone(self, r: Range, p: Vec2) -> f32 {
        Self::rock(r, self.frame(r, p))
    }

    fn rock(r: Range, q: Vec2) -> f32 {
        r.noise(q * vec2(0.000085, 0.00031) + 16.)
            .smoothstep(0.26, 0.76)
    }

    /// At sea the same belts break the surface in chains. Broad, low
    /// shelves surround old islands; resistant young cores have steep flanks.
    fn offshore(self, r: Range, p: Vec2) -> f32 {
        let q = self.frame(r, p);
        let drift = r.noise(q * vec2(0.00013, 0.000047) + 13.);
        let ridge = (q.y / self.spacing + 0.68 * drift).rem_euclid(1.);
        let span = 1. - (2. * ridge - 1.).abs();
        let broken = r.noise(q * 0.00064 - 39.);
        let bank = 0.49 * span + 0.34 * drift + 0.17 * broken - self.shelf;
        let base = -107. + 108. * bank.smoothstep(-0.19, 0.015);
        if bank <= 0. {
            return base;
        }
        let radial = bank.smoothstep(0., 0.42);
        let joint = r.noise(q * 0.0037);
        let valley = Catchment::new(q.x / 1160. + 0.46 * broken, bank * 4.);
        let flutes = 1. - 0.58 * valley.cut;
        let cone = 1040. * radial.powi(2) * flutes;
        let capped = 125. * radial + 440. * radial.smoothstep(0.37, 0.55) * flutes;
        let rock = cone.lerp(capped, broken) + radial * (joint - 0.5) * 103.;
        base + self.uplift * rock.max(0.)
    }

    pub fn shape(self, r: Range, p: Vec2, mut s: Surface) -> Surface {
        // Keep the coastal gate, rookery, caldera and mapped coral reef.
        // In deep water break up the old near-identical field of islets.
        if p.x > 11800. {
            let reef = crate::provinces::Province::Islands.weight(p);
            let w = p.x.smoothstep(11800., 16800.) * (1. - reef);
            if w > 0. {
                s.bed = s.bed.lerp(self.offshore(r, p), w);
            }
        }
        let dry = s.bed - s.water_y;
        if dry <= 38. {
            return s;
        }
        // A broad apron around the original launch lanes and surveyed footings.
        let local = (p - vec2(400., -445.)).length().smoothstep(970., 2250.);
        let exposed = r.vale.map_or(1., |v| v.fire.bedrock(p)) * r.bedrock(p);
        let power = local * exposed * dry.smoothstep(38., 270.);
        if power <= 0. {
            return s;
        }
        let q = self.frame(r, p);
        let band = q.y / self.spacing;
        let fold = 2. * (band - band.round()).abs();
        let joint = r.noise(q * vec2(0.0013, 0.00046) + 18.);
        let spur = r.noise(q * 0.0045 - 19.);
        let rock = Self::rock(r, q);
        let seam = q.x / (540. + self.spacing * 0.046) + 0.56 * joint + 0.11 * spur;
        let channel = Catchment::new(seam, fold * 2.5);
        let ice = channel.scoop(fold * 2.5, 1.7);
        let tooth = (1. - (joint - 0.5).abs() * 2.).powi(2);
        let horns = (0.31 + 0.69 * tooth) * (1. - 0.66 * ice) * (1. - 0.78 * channel.cut);
        let table = 0.52 * joint.smoothstep(0.33, 0.57) + 0.22 * spur + 0.21;
        let high = fold.smoothstep(0.05, 0.94) * self.uplift;
        let age = horns.lerp(table, rock);
        let gain = (0.78 + high * (0.21 + 0.76 * age) - 0.24 * channel.cut).clamp(0.55, 1.82);
        let relief = dry * gain + high * age * 186.;
        let strata = beds(
            relief,
            self.dip * q.x + 0.11 * q.y + 38. * spur,
            32. + 43. * rock,
        );
        let lifted = relief + strata * (0.25 + 0.58 * rock) + 24. * (spur - 0.5);
        // Compress only the very tops, never flatten all tall summits.
        let excess = (lifted - 2120.).max(0.);
        let height = lifted - excess + excess / (1. + excess / 1150.);
        s.bed = s.bed.lerp(s.water_y + height.max(25.), power);
        s
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shoreline_and_terraces_belong_to_the_drainage_not_the_faults() {
        for seed in [0, 1, 47, u32::MAX] {
            let r = Range::highlands(seed);
            let crust = Crust::new(r);
            for i in -100..=100 {
                let p = vec2(-7000., i as f32 * 217.);
                for dry in [-55., 0., 12., 38., 120., 670., 2200.] {
                    let water_y = 85.;
                    let bed = water_y + dry;
                    let result = crust.shape(r, p, Surface { bed, water_y });
                    assert_eq!(result.water_y, water_y);
                    if dry <= 38. {
                        assert_eq!(result.bed, bed);
                    } else {
                        assert!(result.bed > water_y && result.bed < water_y + 3270.);
                    }
                }
            }
        }
    }

    #[test]
    fn seeds_change_offshore_land_fraction_and_inland_relief() {
        let mut fractions = Vec::new();
        let mut summits = Vec::new();
        for seed in 0..12 {
            let r = Range::highlands(seed);
            let mut islands = 0;
            let mut high = 0.;
            for i in 0..1024 {
                let p = vec2(
                    35000. + (i % 32) as f32 * 1100.,
                    (i / 32) as f32 * 1400. - 22000.,
                );
                let bed = r.bed(p);
                assert_eq!(bed, r.bed(p));
                islands += i32::from(bed > 0.);
                let summit = r.bed(p * vec2(-0.43, 1.));
                assert!(summit.is_finite());
                high += summit.max(0.);
            }
            fractions.push(islands as f32 / 1024.);
            summits.push(high / 1024.);
        }
        let spread = |set: Vec<f32>| {
            set.iter().copied().fold(f32::MIN, f32::max)
                - set.iter().copied().fold(f32::MAX, f32::min)
        };
        assert!(spread(fractions) > 0.15);
        assert!(spread(summits) > 85.);
    }
}
