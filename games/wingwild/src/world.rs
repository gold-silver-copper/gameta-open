//! Terrain first. The launch survey observes this field, never modifies it.
use crate::{
    Bird, Range,
    range::{Surface, point},
};
use glam::{FloatExt, Vec2, Vec3, vec2};
use std::f32::consts::TAU;

pub fn fresh_seed() -> u32 {
    use std::hash::{BuildHasher, RandomState};
    RandomState::new().hash_one("wingwild") as u32
}

#[derive(Clone, Copy)]
pub struct Profile {
    axis: Vec2,
    size: f32,
    stretch: f32,
    tide: f32,
    relief: f32,
    fold: f32,
    shelves: f32,
    fracture: f32,
    cones: f32,
    channels: f32,
    pub warmth: f32,
    pub moisture: f32,
    pub light: f64,
    pub year: f64,
}

impl Profile {
    pub fn new(r: Range) -> Self {
        let n = |i| r.scatter(vec2(3817., i));
        let warmth = n(11.);
        let moisture = n(12.);
        let erosion = n(14.);
        let stretch = n(2.).powi(2);
        let light = (0.055 + 0.148 * n(15.)) * if n(17.) < 0.5 { -1. } else { 1. };
        Self {
            axis: Vec2::from_angle(TAU * n(1.)),
            size: 1860. + 4000. * n(3.),
            stretch: 1. + 3.7 * stretch,
            tide: 0.29 + 0.37 * n(4.),
            relief: 590. + 1780. * n(5.).powf(1.4),
            fold: 0.24 + 0.74 * n(6.),
            shelves: ((1. - moisture) * 0.54 + n(7.) * 0.83 - 0.18).clamp(0., 1.),
            fracture: 0.18 + 0.81 * erosion,
            cones: n(8.).powi(3),
            channels: 0.64 + 0.36 * n(9.),
            warmth,
            moisture,
            light: f64::from(light),
            year: f64::from(0.999 * n(13.)),
        }
    }

    fn frame(self, r: Range, p: Vec2) -> Vec2 {
        let q = vec2(p.dot(self.axis), self.axis.perp_dot(p)) / self.size;
        let shift = vec2(r.noise(q * 0.86 + 63.), r.noise(q * 0.86 - 27.)) - 0.5;
        let drag = vec2(r.noise(q * 3.4 + 11.), r.noise(q * 3.4 - 41.)) - 0.5;
        q + shift * (0.4 + 0.73 * self.fracture) + drag * 0.134
    }

    /// Offset vents, each local to its own warped cell. Both the rim and
    /// the apron die out before the boundary, so no neighbour search is needed.
    fn vent(self, r: Range, q: Vec2) -> f32 {
        let k = q.floor();
        let strength = self.cones * r.scatter(k + 916.);
        if strength < 0.075 {
            return 0.;
        }
        let centre = vec2(r.scatter(k + 73.), r.scatter(k - 78.)) * 0.32 + 0.34;
        let d = (q - k - centre).length() / 0.33;
        if d >= 1. {
            return 0.;
        }
        let eye = 0.07 + 0.21 * r.scatter(k + 166.);
        let rim = (1. - d).powi(2);
        let hollow = 1. - d.smoothstep(0.1 * eye, eye);
        strength * (1.56 * rim - 1.37 * hollow)
    }

    pub fn stone(self, r: Range, p: Vec2) -> f32 {
        let q = self.frame(r, p);
        (self.shelves + 1.6 * (r.noise(q * vec2(1.61, 2.41) - 69.) - 0.5)).smoothstep(0.23, 0.83)
    }
    pub fn surface(self, r: Range, p: Vec2) -> Surface {
        let q = self.frame(r, p);
        let plate = q / vec2(self.stretch, 1.);
        let continental = r.noise(plate * 0.49 + 7.7);
        let mass = r.noise(plate * 1.23 - 93.7);
        let fracture = r.noise(q * 3.1 + 39.);
        let shelf = 0.52 * continental + 0.35 * mass + 0.13 * fracture - self.tide;
        let vent = self.vent(r, q * 0.71 + 15.);
        // Drowned platforms, not an arbitrary rectangular sea boundary.
        let coast = shelf + 0.36 * vent;
        if coast < -0.09 {
            return Surface {
                bed: (coast * 820.).max(-460.),
                water_y: 0.,
            };
        }
        let fold = 1. - (2. * r.noise(plate * 1.68 + 0.36 * fracture) - 1.).abs();
        let joints = r.noise(q * vec2(6.3, 3.9) + 17.);
        let ribs = 1. - (2. * joints - 1.).abs();
        let basin = r.noise(q * vec2(1.61, 2.41) - 69.);
        // A varying tilt in the bedding separates tabular country from
        // deeply fluted alpine relief. Cold cirques have broad floors.
        let hard = (self.shelves + 1.6 * (basin - 0.5)).smoothstep(0.23, 0.83);
        let tooth = fold.powf(1.2 + 2.6 * self.fold) * (0.39 + 0.61 * ribs.powi(2));
        // Weathering follows oblique joints in the regional fault frame.
        // Break long scarps into buttresses with smaller hanging valleys.
        // Erode along wandering fault contours, not parallel cuts at a
        // prescribed interval. Thin the gullies out on weathered plateaus.
        let strata = r.noise(q * vec2(1.8, 1.15) + 37.);
        let strike =
            (1.45 + 1.6 * self.fracture) * strata + 0.74 * fracture + 0.27 * joints + 0.58 * mass;
        let feeders = crate::drainage::incision::Catchment::new(strike, fold * 2.2);
        let notch = feeders.cut * (0.18 + 0.44 * self.fracture) * (0.55 + 0.45 * basin);
        let wall = (fold + 0.21 * (joints - 0.5) - 0.16 * notch).smoothstep(0.36, 0.59)
            * (0.57 + 0.23 * joints + 0.24 * feeders.side);
        let ridges = tooth.lerp(wall, hard) * (1. - notch);
        let high = coast.smoothstep(-0.04, 0.27);
        let stone = 0.8 * coast.max(0.) + high * (0.15 + 0.85 * self.fold) * ridges;
        let cut = (r.noise(plate * 1.14 + 209.) - 0.5 + 0.056 * (joints - 0.5)).abs();
        let width = 0.024 + 0.076 * (1. - self.warmth) + 0.044 * self.moisture;
        let valley = 1. - cut.smoothstep(0., width + 0.14);
        let groove = 1. - cut.smoothstep(width * 0.28, width);
        let drained = stone * (1. - self.channels * valley * (0.54 + 0.4 * groove));
        let channel = self.channels * groove * (0.08 + 0.38 * self.moisture);
        let mut h = self.relief * (drained + 0.81 * vent.max(0.) * high - channel * high);
        // A second, much shorter wavelength of uplift. In the mountains
        // it cuts the escarpment into teeth; close to the sea only the
        // most resistant spurs stand clear of the water. Keep the grain
        // in metres so even a broad continent has a low, flyable scale.
        let axis = vec2(p.dot(self.axis), self.axis.perp_dot(p));
        let talus = r.noise(p * 0.0037) - 0.5;
        let gravel = r.noise(p * 0.014 + 59.) - 0.5;
        let rock = r.noise(p * 0.048 - 88.) - 0.5;
        let warp = 0.21 * talus + 0.054 * gravel + 0.011 * rock;
        let fault = axis * vec2(0.0018, 0.00086) + vec2(warp, fracture);
        let ridge = |p| 1. - (2. * r.noise(p) - 1.).abs();
        let spine = ridge(fault);
        let horn = ridge(vec2(fault.y - fault.x, fault.x + fault.y) * 1.83 + 17.);
        let spur = ridge(axis * vec2(0.0108, 0.0043) + 2.6 * warp + 119.);
        let peak = spine * (0.42 + 0.58 * horn) * (0.7 + 0.3 * spur);
        let exposed = h.smoothstep(6., 260.);
        let block = peak.smoothstep(0.32, 0.49) * (0.84 + 0.16 * spur);
        let crag = peak.powi(2).lerp(block, hard);
        let uplift = (36. + 225. * exposed + 0.19 * h.max(0.)) * (0.4 + 0.6 * self.fracture);
        h += uplift * (crag - 0.19) * (1. - groove);
        // V-cut hanging valleys, with a deeper inner gorge where two
        // joints meet. The ravine runs down onto the alluvial shelf;
        // relief fades there rather than filling the valley with spikes.
        let joint = 1.7 * fault.x + 0.8 * fault.y + strata + 0.22 * horn;
        let branch = crate::drainage::incision::Catchment::new(joint, h * 0.0019 + fold);
        let slot = 1. - branch.side.smoothstep(0.018, 0.09 + 0.08 * hard);
        let scour = (0.3 * notch + 0.16 * branch.cut + 0.32 * slot) * (1. - groove);
        h -= h.clamp(0., 520.) * scour;
        // Tilt beds into the local fold and break resistant caps along
        // the same fractures. The softer facies weather into long screes.
        let dip = 0.115 * axis.y + 78. * strata + 15. * talus;
        let step = crate::drainage::incision::beds(h, dip, 68. + 68. * hard);
        h += exposed * hard * step * 0.93;
        h += (0.36 + self.fracture)
            * ((18. + 44. * exposed) * talus
                + (4. + 13. * exposed) * gravel
                + (2. + 5. * exposed) * rock);
        h += 820. * coast.min(0.);
        h = h.lerp(820. * coast, 1. - coast.smoothstep(-0.09, -0.026));
        Surface {
            bed: h.max(-460.),
            water_y: 0.,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Site {
    at: Vec2,
    dir: Vec2,
    altitude: f32,
}

impl Site {
    pub fn launch(self, r: Range) -> Bird {
        let mut b = Bird::new(r);
        b.kind = crate::Kind::Eagle;
        b.pos = point(self.at, self.altitude);
        b.yaw = self.dir.x.atan2(-self.dir.y);
        let air = b.forward() * b.kind.trim() - Vec3::Y;
        b.speed = air.length();
        b.v = r.wind(b.pos, 0.) + air;
        b
    }
}

/// Look out from the origin first. In a mostly drowned seed, survey other
/// districts until there is enough land to find a windward ridge.
fn district(r: Range) -> Vec2 {
    let mut best = (0, Vec2::ZERO);
    for k in 0..32 {
        let c = if k == 0 {
            Vec2::ZERO
        } else {
            let key = vec2(k as f32, 578.);
            ((vec2(r.scatter(key), r.scatter(key + 73.)) - 0.5) * 118000.).round()
        };
        let dry = (0..180)
            .filter(|&i| {
                let p = c + vec2((i % 18) as f32 - 8.5, (i / 18) as f32 - 4.5) * 2200.;
                r.bed(p) > 30.
            })
            .count();
        if dry >= 32 {
            return c;
        }
        if dry > best.0 {
            best = (dry, c);
        }
    }
    best.1
}

/// Fly the windward shoulder, looking along the contour and slightly out
/// over the fall line. The course over the ground is not the bird's yaw:
/// compensate for the crosswind before checking the sightlines.
pub fn survey(r: Range) -> Site {
    let centre = district(r);
    let wind = r.prevailing().normalize();
    let height = 140. + 650. * r.scatter(vec2(4412., 19.));
    let coast = r.scatter(vec2(4412., 23.)) * 2. - 1.;
    let mut best = f32::NEG_INFINITY;
    let mut site = Site {
        at: centre,
        dir: -wind,
        altitude: r.floor(centre) + 180.,
    };
    for i in 0..960 {
        let n = |j| r.scatter(vec2(i as f32, j));
        let at = centre + ((vec2(n(739.), n(881.)) - 0.5) * vec2(40000., 23200.)).round();
        let ground = r.bed(at);
        if !(35. ..=890.).contains(&ground) {
            continue;
        }
        let rise = |v| r.floor(at + v) - r.floor(at - v);
        let grade = vec2(rise(Vec2::X * 64.), rise(Vec2::Y * 64.)) / 128.;
        if grade.dot(wind) < 0.025 {
            continue;
        }
        let up = grade.normalize();
        let altitude = ground + 42. + 58. * n(321.);
        let breeze = r.wind(point(at, altitude), 0.);
        let air = vec2(breeze.x, breeze.z);
        for sign in [-1., 1.] {
            let course = (up.perp() * sign - up * (0.16 + 0.66 * n(523.))).normalize();
            let transverse = course.perp_dot(air) / crate::Kind::Eagle.trim();
            let dir =
                course * (1. - transverse * transverse).max(0.).sqrt() - course.perp() * transverse;
            let side = dir.perp();
            // Allow a glide, a little steering and room to flare or turn
            // before reaching the far wall. Sample the corridor more densely
            // near the bird, where a failing approach is hardest to recover.
            let safe = [18., 36., 60., 90., 130., 180., 240., 310., 400.]
                .into_iter()
                .all(|d| {
                    [-0.14, 0., 0.14].into_iter().all(|k| {
                        let p = at + (course + course.perp() * k) * d;
                        r.floor(p.round()) + 28. + 0.11 * d < altitude
                    })
                });
            if !safe {
                continue;
            }
            let mut depth = 0.;
            let mut layers = 0.;
            let mut wet = 0.;
            let mut blocked = 0.;
            let mut lift = breeze.y;
            for d in [55., 125.] {
                let q = at + course * d;
                lift += r.wind(point(q, altitude), d / 14.).y.clamp(-3., 4.);
            }
            // Near drop, middle shore and distant skyline, not just the
            // greatest local relief. Some seeds seek open sea, others land.
            for k in [-0.64, 0., 0.64] {
                let ground = |d: f32| r.bed((at + (dir + side * k) * d).round());
                let [near, mid, far] = [250., 900., 2700.].map(ground);
                let skyline = [200., 440., 650., 1050., 1480., 2200., 3000., 4000.]
                    .into_iter()
                    .map(|d| (ground(d).max(0.) - altitude) / d)
                    .fold(f32::NEG_INFINITY, f32::max);
                // The centre needs an open horizon. One flanking spur can
                // frame it but two high walls tend to swallow the whole view.
                blocked += (skyline - 0.125).max(0.) * if k == 0. { 1900. } else { 670. };
                let lip = (ground(130.) - altitude) / 130.;
                layers += 1. - (lip + 0.24).abs().smoothstep(0., 0.31);
                let floor = mid.max(0.);
                wet += f32::from(mid < 0.) + 0.5 * f32::from(far < 0.);
                depth += (altitude - near.max(0.)).clamp(-220., 240.)
                    + 0.45 * (far.max(0.) - floor).clamp(-300., 520.);
                blocked +=
                    (near - altitude + 12.).max(0.) + (floor - altitude - 100.).max(0.) * 0.55;
            }
            let score =
                0.28 * depth + 110. * layers - blocked + 56. * lift.min(6.) + 100. * coast * wet
                    - 0.50 * (height - altitude).abs();
            if score > best {
                best = score;
                site = Site { at, dir, altitude };
            }
        }
    }
    site
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn flight_opens_in_clear_air_on_a_repeatable_course() {
        for seed in [0, 1, 2, 7, 21, 43, 47, 179, 2024, u32::MAX] {
            let mut land = Range::generated(seed);
            land.mountain = 1.;
            let site = survey(land);
            assert_eq!(site, survey(land));
            let b = site.launch(land);
            assert!(land.bed(site.at) > 0.);
            assert!(b.pos.is_finite() && b.v.is_finite() && b.clearance(land) > 35.);
            assert!(!b.walking && b.forward().dot(b.v) > 0.);
            assert!(crate::wood::hit(land, b.pos, b.pos + b.v * 2., b.kind.span()).is_none());
            for j in 0..=32 {
                let p = b.pos + b.v * (j as f32 * 0.25);
                assert!(p.y > land.floor(vec2(p.x, p.z)) + 15.);
            }
        }
    }
    #[test]
    fn seeds_change_large_scale_topology_and_opening_views() {
        let mut water = Vec::new();
        let mut peaks = Vec::new();
        let mut altitudes = Vec::new();
        let mut coasts = Vec::new();
        for seed in 0..24 {
            let land = Range::generated(seed);
            let centre = district(land);
            let mut wet = 0;
            let mut peak = 0f32;
            for x in -24..24 {
                for z in -12..12 {
                    let p = centre + vec2(x as f32, z as f32) * 800.;
                    let bed = land.bed(p);
                    assert!(bed.is_finite() && bed >= -460.);
                    assert_eq!(bed, land.lattice(p).bed);
                    wet += usize::from(bed < 0.);
                    peak = peak.max(bed);
                }
            }
            water.push(wet as f32 / (48. * 24.));
            peaks.push(peak);
            let site = survey(land);
            altitudes.push(site.altitude);
            coasts.push(
                (0..16)
                    .filter(|&i| {
                        land.bed(site.at + Vec2::from_angle(TAU * i as f32 / 16.) * 1200.) < 0.
                    })
                    .count() as f32,
            );
        }
        let span = |v: Vec<f32>| {
            v.iter().copied().fold(f32::MIN, f32::max) - v.iter().copied().fold(f32::MAX, f32::min)
        };
        assert!(
            span(water) > 0.40
                && span(peaks) > 900.
                && span(altitudes) > 350.
                && span(coasts) >= 5.
        );
    }
}
