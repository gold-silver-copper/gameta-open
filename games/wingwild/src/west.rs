//! The Westreach. Sample a fault belt in drainage coordinates, not in tile
//! coordinates. Both flanks drain away from one crest. Adjacent watersheds
//! meet on the *same* divide surface; there are no generated tile borders.
use crate::range::{Range, Surface};
use glam::{FloatExt, Vec2, vec2};

const SPACING: f32 = 11000.;
const ORIGIN: f32 = -68000.;
const LAST: i32 = 5;

// The long fold is
// independent of the tributary meanders: rain shadows span several basins.
fn belt(r: Range) -> [f32; 4] {
    [
        ORIGIN,
        r.scatter(vec2(812., 41.)) * std::f32::consts::TAU,
        2200. + 2400. * r.scatter(vec2(91., 49.)),
        0.00008 + 0.00006 * r.scatter(vec2(101., 71.)),
    ]
}
fn crest(r: Range, z: f32) -> f32 {
    let [x, phase, reach, rate] = belt(r);
    x + reach * (z * rate + phase).sin()
}

pub(crate) fn weight(p: Vec2) -> f32 {
    let d = (p.x - ORIGIN).abs();
    (1. - d.smoothstep(26500., 30000.)) * (1. - p.y.abs().smoothstep(60500., 65500.))
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Climate {
    pub rain: f32,
    pub warmth: f32,
    pub influence: f32,
}

pub(crate) fn climate(r: Range, p: Vec2) -> Option<Climate> {
    let influence = weight(p);
    if influence <= 0. {
        return None;
    }
    let x = p.x - crest(r, p.y);
    let warmth = (0.55 + p.y / 96000.).clamp(0., 1.);
    let shadow = x.smoothstep(-2200., 5700.);
    let coast = x.abs().smoothstep(11000., 20500.);
    let rain = (0.88 - 0.76 * shadow + 0.22 * coast - 0.18 * (1. - warmth)).clamp(0., 1.);
    Some(Climate {
        rain,
        warmth,
        influence,
    })
}

#[derive(Clone, Copy)]
pub(crate) struct Basin {
    pub side: f32,
    pub head: Vec2,
    pub length: f32,
    phase: f32,
    uplift: f32,
    pub lake: f32,
    join: f32,
    rock: f32,
    discharge: f32,
}

fn lobe(x: f32) -> f32 {
    (1. - x * x).max(0.).powi(2)
}

impl Basin {
    pub fn new(r: Range, row: i32, side: f32) -> Self {
        let key = |i| r.scatter(vec2(row as f32, i));
        let z = row as f32 * SPACING;
        let head = vec2(crest(r, z), z);
        let lane = |n| key(130. + side * n);
        let cold = (-z / 52000.).clamp(0., 1.);
        Self {
            side,
            head,
            phase: 6. * lane(2.),
            length: 12300. + 6200. * lane(3.),
            uplift: 620. + 420. * key(31.) + 250. * cold,
            lake: 0.22 + 0.16 * lane(4.),
            join: 0.53 + 0.1 * lane(5.),
            rock: key(61.),
            discharge: (0.72 + 0.44 * lane(6.)) * if side < 0. { 1.25 } else { 0.76 },
        }
    }
    pub fn at(r: Range, p: Vec2) -> Self {
        let row = ((p.y / SPACING).round() as i32).clamp(-LAST, LAST);
        let side = (p.x - crest(r, row as f32 * SPACING)).signum();
        Self::new(r, row, side)
    }
    pub fn station(self, p: Vec2) -> f32 {
        (p.x - self.head.x) * self.side / self.length
    }
    // Branches meet on the same water table. A fork at the foot of the
    // hanging lake gathers two feeders; downstream it opens into a delta.
    pub fn river(self, t: f32, arm: f32) -> Vec2 {
        let bend = 560. * (t * 10. + self.phase).sin()
            + 175. * (t * 27. - self.phase).sin()
            + 52. * (t * 67. + 2. * self.phase).sin();
        let fork = if arm == 0. {
            0.
        } else {
            let phase = self.phase + arm * 1.93;
            let twist = (t * 15. + phase).sin();
            let drift = (t * 44. - phase).sin();
            let cut = self.join - 0.046 * (1. - arm);
            let feeder =
                (1770. + 550. * twist + 165. * drift) * (1. - t.smoothstep(cut - 0.24, cut));
            let bar =
                (880. + 345. * twist + 130. * drift) * t.smoothstep(0.715 + 0.038 * arm, 1.01);
            feeder + bar
        };
        self.head
            + vec2(
                t * self.side * self.length,
                (bend + arm * fork) * t.smoothstep(0., 0.11),
            )
    }
    // Monotone terraces. No independent height noise in any water surface.
    pub fn stage(self, t: f32) -> f32 {
        let drop = self.lake + 0.086;
        self.uplift
            * (0.46 * (1. - t.smoothstep(0., self.lake - 0.08))
                + 0.16 * (1. - t.smoothstep(drop, drop + 0.012))
                + 0.30 * (1. - t.smoothstep(drop + 0.012, 0.74))
                + 0.08 * (1. - t.smoothstep(0.62, 0.98)))
    }
    fn channel(self, p: Vec2, t: f32) -> (f32, f32, f32) {
        let across = p.y - self.river(t, 0.).y;
        let side = across.signum();
        // A feeder cuts a narrower bed than the main stem. Compare the
        // bank distances, not just the two centrelines, at a confluence.
        let branch = (p.y - self.river(t, side).y).abs()
            * (1.32 + 0.42 * (t * 32. + self.phase + side).sin()).max(1.);
        let arm = if branch < across.abs() { side } else { 0. };
        let lake = lobe((t - self.lake) / 0.09);
        let width = self.discharge
            * (36. + 49. * t.clamp(0., 1.) + 410. * lake + 105. * t.smoothstep(0.82, 1.03));
        (branch.min(across.abs()), arm, width)
    }
    fn relief(self, r: Range, p: Vec2) -> Surface {
        let t = self.station(p);
        let water_y = self.stage(t);
        let (d, _, width) = self.channel(p, t);
        let folds = r.noise(p * 0.00048);
        let spur = r.noise(p * vec2(0.0016, 0.00085) + 21.);
        let rib = 1. - (2. * spur - 1.).abs();
        let grit = r.noise(p * 0.009) - 0.5;
        let gravel = r.noise(p * 0.037 + 24.) - 0.5;
        let shore = d - width * (0.72 + 0.41 * spur + 0.22 * grit + 0.21 * folds) - 5. * gravel;
        let inland = 1. - t.smoothstep(0.24, 1.04);
        let flank = shore.max(0.);
        let scrub = flank.smoothstep(0., 90.);
        let shoulder = flank.smoothstep(80., 2100.);
        let folded = (0.24 + folds) * (0.35 + 0.78 * rib.powi(2));
        // Broken aretes, horizontal caprock and weathered domes respond
        // differently to the same uplift and the same drainage pattern.
        let peaks = folded + 0.17 * (1. - (2. * folds - 1.).abs()).powi(5);
        let strata = 0.18
            + 0.52 * folds
            + 0.35 * spur.smoothstep(0.42, 0.53)
            + 0.24 * folds.smoothstep(0.54, 0.60);
        let dome = 0.12 + 0.84 * folds * folds + 0.12 * spur;
        let rock = peaks
            .lerp(strata, self.rock.smoothstep(0.21, 0.45))
            .lerp(dome, self.rock.smoothstep(0.63, 0.86));
        let bank = (shore * 0.23).clamp(-31., 13.);
        let escarpment = flank.smoothstep(20., 420.) * lobe((t - self.lake - 0.1) / 0.14);
        // Resistant limestone remnants stand clear of the surrounding
        // benches. On the arid dip slope, bedding instead survives as mesas.
        let pillars = (0.5 - (spur - 0.55).abs()).smoothstep(0.39, 0.50)
            * folds.smoothstep(0.51, 0.69)
            * 380.;
        let bench = (folds + 0.35 * spur).smoothstep(0.61, 0.67) * 210.;
        let towers = if self.side < 0. { pillars } else { bench };
        let height = (towers * flank.smoothstep(120., 480.) * t.smoothstep(0.08, 0.22)
            + self.uplift * shoulder * rock
            + 220. * escarpment
            + 28. * grit * scrub)
            * inland
            + (31. * folds + 10. * grit) * scrub;
        // Incise secondary gullies into the flanks. Old ice widens the
        // northern heads; retreat leaves a sharper inner V below the cirque.
        let up = flank / 1650.;
        let strike = (p.x + 340. * folds + 120. * spur) / 1380.;
        let basin = crate::drainage::incision::Catchment::new(strike, up);
        let ice = (-p.y).smoothstep(8000., 50000.) * basin.scoop(up, 0.77);
        let wear = (0.48 * basin.cut + 0.23 * ice) * shoulder;
        let mut bed = water_y + bank + height * (1. - wear);
        let layers = crate::drainage::incision::beds(bed, p.x * 0.067 + 37. * folds, 42.);
        bed += scrub * (0.52 * layers * inland + 5. * gravel);
        // One outlier on the interfluve. Its shape follows the host rock:
        // a broken rim, a flat butte or a cluster of jointed towers.
        if (0.50..0.80).contains(&t) {
            let site = self.outlier();
            let delta = (p - site) / vec2(870., 720.);
            let radius = delta.length();
            if radius < 1. {
                let d = radius + 0.15 * (spur - 0.5) + 0.034 * grit;
                let rise = if self.rock < 0.33 {
                    760. * lobe(d) - 440. * lobe(d * 3.3)
                } else if self.rock < 0.68 {
                    520. * (1. - d.smoothstep(0.48, 0.58)) + 230. * lobe(d)
                } else {
                    let pillars = r.noise(p * 0.004);
                    (220. + 760. * pillars.smoothstep(0.43, 0.59)) * lobe(d)
                };
                bed += rise * (1. - radius.smoothstep(0.76, 1.)) * flank.smoothstep(80., 210.);
            }
        }
        // A dry saddle separates the opposed headwaters. Close the two
        // artificial coordinates onto a common summit before changing side.
        let saddle = self.uplift * (1.30 + 0.54 * folds + 0.35 * rib) + 52. * grit;
        bed = saddle.lerp(bed, t.smoothstep(0., 0.065));
        let divide = ((p.y - self.head.y).abs() / SPACING).smoothstep(0.37, 0.50);
        let backbone = (p.x - crest(r, p.y)).abs();
        let common =
            (260. + 1710. * folded + 36. * grit) * (1. - backbone.smoothstep(1600., 18300.));
        let shelf = (backbone + 2600. * (folds - 0.5)).smoothstep(15800., 21300.);
        // The estuary must not be dammed by the coastal shelf.
        let coast = t.smoothstep(0.91, 1.11) * (0.48 + folds);
        bed = (bed - 105. * coast).lerp(common - 112. * shelf, divide);
        // Break the drowned shelf into skerries, leaving the distributary mouths clear.
        let shelf_isles = t.smoothstep(1.02, 1.09) * (1. - t.smoothstep(1.18, 1.29));
        bed += shelf_isles
            * flank.smoothstep(0., 220.)
            * (1. - divide)
            * (160. * folds + 96. * spur - 70.).max(0.);
        let ocean = backbone
            .smoothstep(20100., 21800.)
            .max(p.y.abs().smoothstep(58700., 60500.));
        Surface {
            bed: bed.lerp(-112., ocean),
            water_y: water_y * (1. - divide),
        }
    }
    pub fn current(self, p: Vec2, depth: f32) -> Vec2 {
        let t = self.station(p);
        if !(0. ..0.98).contains(&t) {
            return Vec2::ZERO;
        }
        let (d, arm, width) = self.channel(p, t);
        let flow = self.river(t + 0.001, arm) - self.river(t - 0.001, arm);
        let grade = (self.stage(t - 0.001) - self.stage(t + 0.001)) / flow.length().max(1.);
        flow.normalize_or_zero()
            * (6. * grade.sqrt()).min(2.8)
            * depth.smoothstep(0.32, 1.4)
            * (1. - (d / width).smoothstep(0.5, 1.2))
    }
}

pub(crate) fn surface(r: Range, p: Vec2, old: impl FnOnce() -> Surface) -> Surface {
    let w = weight(p);
    if w <= 0. {
        return old();
    }
    let new = Basin::at(r, p).relief(r, p);
    if w >= 1. {
        return new;
    }
    let base = old();
    Surface {
        bed: base.bed.lerp(new.bed, w),
        water_y: base.water_y.lerp(new.water_y, w),
    }
}

impl Basin {
    fn outlier(self) -> Vec2 {
        let t = 0.65 + 0.046 * self.phase.sin();
        let side = if self.phase < 3. { -1. } else { 1. };
        self.river(t, 0.) + vec2(0., side * (1150. + 310. * self.discharge))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::range::point;

    #[test]
    fn every_river_and_fork_is_wet_and_descends_to_sea_level() {
        for seed in [0, 1, 47, 179, u32::MAX] {
            let r = Range::highlands(seed);
            for row in -LAST..=LAST {
                for side in [-1., 1.] {
                    let b = Basin::new(r, row, side);
                    for arm in [-1., 0., 1.] {
                        let mut last = f32::INFINITY;
                        for i in 14..=210 {
                            let t = i as f32 / 200.;
                            let p = b.river(t, arm);
                            let water = r.surface(p);
                            assert!(water.wet(), "dry river: {seed} {row} {side} {arm} {t}");
                            assert!(water.water_y <= last + 0.001 && water.water_y >= 0.);
                            last = water.water_y;
                            let flow = b.current(p, water.water_y - water.bed);
                            assert!(flow.length() < 2.81 && flow.x * side >= 0.);
                        }
                        assert!(last.abs() < 0.001);
                    }
                }
            }
        }
    }

    #[test]
    fn two_sides_share_summits_and_adjoining_basins_share_divides() {
        for seed in [1, 47, 179] {
            let r = Range::highlands(seed);
            for row in -LAST..LAST {
                let b = Basin::new(r, row, 1.);
                for i in -24..=24 {
                    let a = b.head + vec2(i as f32 * 915., SPACING * 0.5);
                    let c = b.head + vec2(0., i as f32 * 201.);
                    for (p, step) in [(a, Vec2::Y), (c, Vec2::X)] {
                        let first = r.surface(p);
                        let next = r.surface(p + step);
                        assert!((first.bed - next.bed).abs() < 35.);
                        assert!((first.water_y - next.water_y).abs() < 3.);
                        assert_eq!(first.bed, r.bed(p));
                    }
                }
            }
        }
    }

    #[test]
    fn outliers_stand_high_but_never_block_the_river() {
        for seed in [0, 47, u32::MAX] {
            let land = Range::highlands(seed);
            for row in -LAST..=LAST {
                for side in [-1., 1.] {
                    let b = Basin::new(land, row, side);
                    let p = b.outlier();
                    let at = b.river(b.station(p), 0.);
                    assert!(land.surface(at).wet());
                    assert!(land.bed(p) > land.floor(at) + 90.);
                }
            }
        }
    }

    #[test]
    fn windward_wetter_and_storm_lift_leads_the_rain() {
        let r = Range::highlands(47);
        for row in -LAST..=LAST {
            let b = Basin::new(r, row, -1.);
            let p = b.head - Vec2::X * 9200.;
            let dry = b.head + Vec2::X * 9200.;
            assert!(climate(r, p).unwrap().rain > climate(r, dry).unwrap().rain);
            let front = (0..780)
                .map(|i| i as f32)
                .find(|t| {
                    r.weather_line(p, *t)
                        .is_some_and(|[_, _, d, _]| d.abs() < 5.)
                })
                .unwrap();
            let here = point(p, r.floor(p) + 65.);
            let wet = front + 240. / 9.5;
            assert!(r.rain(here, front) < r.rain(here, wet));
            assert!(r.wind(here, wet).is_finite());
            assert!(r.rain(here, wet) <= 1.);
        }
    }
}
