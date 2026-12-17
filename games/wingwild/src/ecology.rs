//! Recruitment outside the cedar moraine. All competition is between
//! potential stems, never recursive terrain probes or cached neighbours.
use crate::botany::facet;
use crate::drainage::{Vale, lakes::Chain};
use crate::range::{Range, Tree, WIND, point};
use glam::{FloatExt, Vec2, vec2};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Family {
    Larch,
    Birch,
    Spire,
    Flag,
    Rain,
    Snag,
    Oak,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Habit {
    pub family: Family,
    pub age: f32,
    pub vigor: f32,
    pub damage: f32,
    pub light: Vec2,
    pub wind: f32,
}

impl Habit {
    pub(crate) fn height(self) -> f32 {
        let mature = match self.family {
            Family::Larch => 25.,
            Family::Birch => 18.,
            Family::Spire => 32.,
            Family::Flag => 10.,
            Family::Rain => 31.,
            Family::Snag => 24.,
            Family::Oak => 19.,
        };
        let growth = self.age.smoothstep(0., 0.88) * (0.64 + 0.36 * self.vigor);
        6. + (mature - 6.) * growth
    }
}

// Protect the inbound fan, the crossing to the falls and the approach
// from the north. The cedar grove owns its own, tighter set of lanes.
fn reserved(v: Vale, p: Vec2) -> bool {
    // Leave the dry stacks and rookery sails bare, but recruit on
    // the remote islands above the reach of the tide.
    if p.x > v.gate.x && p.x < 11800. {
        return true;
    }
    // Leave a bough's reach outside the bare waterfall and gorge lanes.
    if (p.x + 439.).abs() < 35. && (p.y - v.river(p.x).y).abs() < 180. {
        return true;
    }
    if (345. ..1110.).contains(&p.x) && (p.y - v.river(p.x).y).abs() < 170. {
        return true;
    }
    if !(-560. ..440.).contains(&p.x) || !(-1470. ..100.).contains(&p.y) {
        return false;
    }
    let [stand, ..] = v.stands();
    let lane = |a: Vec2, b: Vec2, width: f32| {
        let d = b - a;
        let along = ((p - a).dot(d) / d.length_squared()).clamp(0., 1.);
        p.distance_squared(a + d * along) < width * width
    };
    lane(Vec2::ZERO, stand, 66.)
        || lane(Vec2::ZERO, v.lookout(), 42.)
        || lane(stand, v.river(-448.), 48.)
        || lane(stand, vec2(-165., -1380.), 42.)
        || lane(Vec2::ZERO, v.fork(258.), 40.)
}

// Follow the same warped trough as the tarn chain, flaring out onto
// the shoulders beyond the foot. Preserve a meadow below the last col.
fn amber(r: Range, p: Vec2) -> Option<f32> {
    let down = -2300. - p.y;
    if !(100. ..14600.).contains(&down) || p.x.abs() > 4400. {
        return Some(0.);
    }
    let chain = Chain::new(r);
    let [foot, glade, pass] = chain.amber(r);
    if p.distance_squared(glade) < 65. * 65. {
        return None;
    }
    let off = (p.x - chain.axis(r, down)).abs();
    let width = 360. + 590. * (1. - p.y.smoothstep(foot.y, foot.y + 1800.));
    Some(
        down.smoothstep(100., 750.)
            * p.y.smoothstep(pass.y - 810., pass.y)
            * (1. - off.smoothstep(width * 0.66, width * 1.5)),
    )
}

const LOTTERY: f32 = 0.42;
fn rank(r: Range, cell: Vec2) -> f32 {
    r.scatter(cell + vec2(601., -347.))
}

// Lowest rank wins overlapping root plates. Outside that exclusion
// distance, young stems grow away from the most occupied sky sectors.
fn opening(r: Range, cell: Vec2, p: Vec2, roll: f32) -> Option<(Vec2, f32)> {
    let mut gap = Vec2::ZERO;
    let mut shade = 0.;
    for z in -1..=1 {
        for x in -1..=1 {
            let q = cell + vec2(x as f32, z as f32);
            let rival = rank(r, q);
            if q == cell || rival >= LOTTERY {
                continue;
            }
            let (other, n) = r.tree_site(q);
            if n < 0.27 {
                continue;
            }
            let d = p - other;
            let dist = d.length_squared();
            if dist < 5.8 * 5.8 && rival < roll {
                return None;
            }
            let weight = (1. - dist / 121.).max(0.) * (1. - rival);
            gap += weight * d.normalize_or_zero();
            shade += weight;
        }
    }
    Some((gap, shade))
}

// Limit the richer crown meshes to the reach between falls and gorge.
pub(crate) fn cedar_basin(p: Vec2) -> bool {
    (-425. ..355.).contains(&p.x) && (-1150. ..-200.).contains(&p.y)
}

// Sheltered benches below the falls. The fork swings up to 152 m south
// of the main thread. Leave both channels and the feeding flats alone.
fn bench(x: f32, across: f32) -> f32 {
    let along = x.smoothstep(-390., -265.) * (1. - x.smoothstep(190., 340.));
    let uphill = if across > 0. { across - 152. } else { -across };
    along * uphill.smoothstep(68., 138.) * (1. - uphill.smoothstep(235., 350.))
}

struct Site {
    p: Vec2,
    gold: f32,
    cover: f32,
}

impl Range {
    fn site(self, v: Vale, p: Vec2) -> Option<Site> {
        if v.generated.is_none() && (reserved(v, p) || v.bare(p)) {
            return None;
        }
        let patch = self.noise(p * 0.007) + 0.36 * self.noise(p * 0.033 + 18.);
        let gold = if v.generated.is_some() {
            0.
        } else {
            amber(self, p)?
        };
        let mut fertility = patch + 0.19 * gold;
        if v.generated.is_none() && p.y > 6500. {
            use crate::provinces::Province;
            fertility += 0.25 * Province::Islands.weight(p) - 0.65 * Province::Labyrinth.weight(p);
        }
        if v.generated.is_none()
            && (-1450. ..v.gate.x).contains(&p.x)
            && (-1630. ..-200.).contains(&p.y)
        {
            let across = p.y - v.river(p.x).y;
            fertility += 0.15 * (1. - across.abs().smoothstep(95., 305.));
            // Fill the edges of existing patches, not their open glades.
            // Only cover changes: potential neighbours, rank and habit stay put.
            if cedar_basin(p) {
                let shelter = bench(p.x, across) * (1. - p.y.smoothstep(-290., -200.));
                fertility += 0.16 * shelter * patch.smoothstep(0.36, 0.63);
            }
        }
        if (v.generated.is_some() || !cedar_basin(p))
            && let Some(c) = crate::climate::at(self, p)
        {
            fertility += 0.68 * (c.rain - 0.5) + 0.24 * (c.warmth - 0.5);
        }
        let cover = fertility.smoothstep(0.52, 1.06);
        Some(Site { p, gold, cover })
    }

    // The far mesh supplies its own bed, grade and water. No additional
    // surface queries. Use a cohort member with typical competition and
    // return the probability of recruitment rather than rolling one stem.
    pub(crate) fn cohort(self, v: Vale, p: Vec2, ground: (f32, Vec2, f32)) -> Option<(Habit, f32)> {
        if v.generated.is_none() && (p.length_squared() < 52. * 52. || v.stand(p) >= 0.06) {
            return None;
        }
        let site = self.site(v, p)?;
        let cell = (p / crate::range::TREE_CELL).floor();
        self.establish(site, ground, (Vec2::ZERO, 0.4), cell, 0.63)
    }

    fn establish(
        self,
        Site { p, gold, cover }: Site,
        (bed, slope, water): (f32, Vec2, f32),
        (gap, shade): (Vec2, f32),
        cell: Vec2,
        n: f32,
    ) -> Option<(Habit, f32)> {
        let grade = slope.length();
        if !(5. ..610.).contains(&bed) || bed < water + 0.65 || grade > 0.84 {
            return None;
        }
        let noon = vec2(0.417, -0.909);
        let sun = (0.5 - slope.dot(noon)).clamp(0., 1.);
        let high = bed.smoothstep(220., 565.);
        let wind = (0.14 + 0.72 * high + 0.65 * slope.dot(WIND.normalize())).clamp(0., 1.);
        let soil = self.noise(p * 0.0041 + 73.) - 0.51 * grade;
        let bank = 1. - (bed - water).smoothstep(3., 21.);
        let climate = crate::climate::at(self, p);
        let local = self.noise(p * 0.0023 - 19.);
        let rain = climate.map_or(local, |c| local.lerp(c.rain, 0.75));
        let wet = rain + 0.5 * bank + 0.26 * soil - 0.23 * sun - 0.32 * high;
        let cohort = self.noise(p * 0.012 + 54.);
        let scar = self.noise(p * vec2(0.0029, 0.0067) + 36.) + 0.13 * cohort;
        // Snow chutes interrupt the high apron; pockets of scrub remain
        // above the forest line only on deeper soil.
        if soil < -0.16
            || (high > 0.4 && grade > 0.49 && cohort < 0.42)
            || bed > 540. + 84. * soil + 30. * sun
        {
            return None;
        }
        // A single windthrow patch has a young interior, broken older
        // trees at the edge, and intact forest beyond the storm track.
        let gap_age = climate.map_or(1., |c| {
            let storm = self.noise(p * vec2(0.0022, 0.009) + 85.);
            1. - storm.smoothstep(0.62, 0.91) * c.rain
        });
        if climate.is_some_and(|c| bed > 235. + 375. * c.warmth + 58. * soil) {
            return None;
        }
        let burnt = scar > 0.84 && wet < 0.61 && high < 0.8;
        let family = if gap_age < 0.56 && n > 0.81 {
            Family::Snag
        } else if gap_age < 0.68 || (climate.is_some() && bank > 0.5) {
            Family::Birch
        } else if climate.is_some_and(|c| c.warmth < 0.35 && n < 0.91) {
            Family::Larch
        } else if self.profile().is_none()
            && p.y > 6500.
            && crate::provinces::Province::Islands.weight(p) > n
        {
            if wind > 0.72 {
                Family::Flag
            } else {
                Family::Rain
            }
        } else if bank > 0.54 && water > 0. {
            Family::Birch
        } else if high + wind * 0.38 > 1.04 {
            Family::Flag
        } else if gold > 0.62 - 0.34 * soil {
            Family::Larch
        } else if burnt && cohort + 0.3 * n > 0.48 {
            Family::Snag
        } else if wet > 0.66 && wind < 0.48 && bed < 275. {
            Family::Rain
        } else if bed < 134. + 52. * sun && grade < 0.43 {
            Family::Oak
        } else if high > 0.32 && sun + soil > 0.96 {
            Family::Larch
        } else {
            Family::Spire
        };
        let survival = match family {
            Family::Oak => 0.105,
            Family::Flag | Family::Snag => 0.18,
            Family::Larch => 0.26,
            _ => LOTTERY,
        };
        let mut age = (0.09 + 0.74 * cohort + 0.24 * self.scatter(cell * 7.)).min(1.);
        age *= gap_age;
        let mut damage =
            (0.54 * (1. - gap_age) + wind * age * 0.75 + 0.22 * (1. - soil) - 0.12).clamp(0., 1.);
        if family == Family::Snag {
            age = age.max(0.58);
            damage = 1.;
        } else if burnt && family != Family::Larch {
            age *= 0.35;
            damage = 0.;
        }
        let vigor = (0.64 + 0.32 * soil + 0.24 * wet + 0.1 * sun - 0.14 * shade - 0.4 * damage)
            .clamp(0., 1.);
        let light = (gap + noon * 0.35 - slope * (0.8 + bank)).normalize_or(Vec2::X);
        let habit = Habit {
            family,
            age,
            vigor,
            damage,
            light,
            wind,
        };
        Some((habit, survival * cover))
    }

    pub(crate) fn woodland(self, v: Vale, cell: Vec2, p: Vec2, n: f32) -> Option<Tree> {
        let roll = rank(self, cell);
        if roll >= LOTTERY {
            return None;
        }
        let site = self.site(v, p)?;
        if roll >= LOTTERY * site.cover {
            return None;
        }
        let sky = opening(self, cell, p, roll)?;
        // Three metre-lattice vertices give slope and a conservative dry
        // test in the same pass. No time-varying sea or weather samples.
        let ground = facet(self, p);
        let (habit, probability) = self.establish(site, ground, sky, cell, n)?;
        if roll >= probability {
            return None;
        }
        let base = point(p, ground.0 - 1.5);
        let height = habit.height().min(619. - base.y);
        let perch = if height >= 12. && self.bears_bough(cell) {
            self.bough(cell, base, height)
        } else {
            None
        };
        Some(Tree {
            habit: Some(habit),
            base,
            height,
            n,
            perch,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::Vec3Swizzles;

    #[test]
    fn benches_add_stems_without_displacing_the_old_cohort() {
        let mut additions = 0usize;
        for seed in [0, 1, 4, 47] {
            let r = Range::highlands(seed);
            let v = r.vale.expect("highlands");
            let (mut old, mut now) = (0usize, 0usize);
            for z in -192..-33 {
                for x in -71..60 {
                    let cell = vec2(x as f32, z as f32);
                    let (p, n) = r.tree_site(cell);
                    let roll = rank(r, cell);
                    if n < 0.27 || roll >= LOTTERY || !cedar_basin(p) || v.stand(p) >= 0.06 {
                        continue;
                    }
                    let Some(mut site) = r.site(v, p) else {
                        continue;
                    };
                    // Same terrain, but no shelter bonus. The amber chain is
                    // far upstream and contributes nothing in this basin.
                    let across = p.y - v.river(p.x).y;
                    let patch = r.noise(p * 0.007) + 0.36 * r.noise(p * 0.033 + 18.);
                    let river = 1. - across.abs().smoothstep(95., 305.);
                    let bare = (patch + 0.15 * river).smoothstep(0.52, 1.06);
                    assert!(site.cover >= bare && site.cover <= 1.);
                    if (-68. ..=220.).contains(&across) {
                        assert_eq!(site.cover, bare);
                    }
                    if roll >= LOTTERY * site.cover {
                        continue;
                    }
                    let Some(sky) = opening(r, cell, p, roll) else {
                        continue;
                    };
                    site.cover = bare;
                    let ground = facet(r, p);
                    let Some((h, chance)) = r.establish(site, ground, sky, cell, n) else {
                        continue;
                    };
                    let tree = r.tree(cell);
                    now += usize::from(tree.is_some());
                    if roll < chance {
                        old += 1;
                        let t = tree.expect("prior stem survives");
                        assert_eq!(t.base, point(p, ground.0 - 1.5));
                        assert_eq!(t.height, h.height().min(619. - t.base.y));
                        assert_eq!(t.habit.map(|a| a.family), Some(h.family));
                    }
                }
            }
            eprintln!("seed {seed}: cedar basin woodland {old} -> {now}");
            additions += now - old;
        }
        assert!(additions > 0);
    }

    #[test]
    fn westreach_rain_shadow_limits_recruitment_and_storm_gaps_recover() {
        use crate::west::Basin;
        let mut cover = [0., 0.];
        let mut young = false;
        let mut old = false;
        for seed in [1, 47, 179] {
            let land = Range::highlands(seed);
            let vale = land.vale.unwrap();
            for (side, total) in [-1., 1.].into_iter().zip(&mut cover) {
                let b = Basin::new(land, 3, side);
                for i in 0..1200 {
                    let p = b.head
                        + vec2(
                            side * (7000. + (i % 40) as f32 * 50.),
                            (i / 40) as f32 * 65.,
                        );
                    let Some((habit, chance)) = land.cohort(vale, p, (115., Vec2::ZERO, 0.)) else {
                        continue;
                    };
                    *total += chance;
                    if side < 0. && chance > 0.01 {
                        young |= habit.age < 0.3;
                        old |= habit.age > 0.8;
                    }
                }
            }
        }
        let [wet, dry] = cover;
        assert!(wet > dry && young && old);
    }

    #[test]
    fn all_habits_are_dry_bounded_and_independent_of_weather() {
        let mut seen = Vec::new();
        for seed in [0, 47, u32::MAX] {
            let r = Range::highlands(seed);
            let mut storm = r;
            storm.weather(true, 30.);
            storm.sea_time = 97.;
            for z in -90..40 {
                for x in -50..50 {
                    let cell = vec2(x as f32, z as f32) * 9.;
                    let Some(t) = r.tree(cell) else { continue };
                    let Some(h) = t.habit else { continue };
                    let ground = storm.surface(t.base.xz());
                    assert!(!ground.wet() && (ground.bed - t.base.y - 1.5).abs() < 0.001);
                    assert!((6. ..=32.).contains(&t.height) && t.base.y + t.height <= 620.);
                    assert!(h.light.is_normalized());
                    for value in [h.age, h.vigor, h.wind, h.damage] {
                        assert!((0. ..=1.).contains(&value));
                    }
                    let again = storm.tree(cell).expect("same stem");
                    assert_eq!(again.base, t.base);
                    assert_eq!(again.height, t.height);
                    assert_eq!(again.perch, t.perch);
                    assert_eq!(again.habit.map(|a| a.family), Some(h.family));
                    if !seen.contains(&h.family) {
                        seen.push(h.family);
                    }
                }
            }
        }
        assert_eq!(seen.len(), 7, "found {seen:?}");
    }
}
