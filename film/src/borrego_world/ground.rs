//! What the ground is at a point, and what that gives a tyre and a dust cloud.
//!
//! `Shares` says what lies there, from the baked maps blended between cells.
//! `Surface` follows from the shares alone: each kind laid over the last by
//! how much of it there is, in a fixed order, so what lies on top is what the
//! tyre meets.

use crate::borrego_world::World;
use crate::borrego_world::geology::{self, GABBRO, GNEISS, GRANITE, MUDSTONE, SHALE};
use crate::borrego_world::surface::{FINEST, corners, filtered, parched};
use glam::{Vec2, Vec3};
use seed::num::smoothstep;

/// How wet the rainiest climate leaves ground away from water.
const DAMP: f32 = 0.1;

/// Shares of the ground at a point, each from 0 to 1. Whatever none of them
/// claim is plain earth.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Shares {
    /// Bare rock.
    pub rock: f32,
    /// How much of that rock is broken and lying loose, as scree.
    pub scree: f32,
    /// How much of that rock is mudstone or shale, which turns to grease wet.
    pub clay: f32,
    /// How much of that rock is granite, gneiss or gabbro: crystalline rock that
    /// weathers along its joints into rounded boulders and coarse grit.
    pub crystal: f32,
    /// A beach.
    pub sand: f32,
    /// Lasting snow.
    pub snow: f32,
    /// Grass and low plants.
    pub grass: f32,
    /// Heath and shrubs.
    pub heath: f32,
    /// Desert pavement: stones packed tight on an old fan.
    pub pavement: f32,
    /// The sand and gravel bed of a dry wash.
    pub wash: f32,
    /// The hard clay of a dry lake.
    pub playa: f32,
    /// Wind-blown sand: dunes and sand sheets.
    pub drift: f32,
    /// Deep, soft earth, as opposed to a thin hard skin over rock.
    pub soft: f32,
    /// How wet it is: soaked on the banks of standing water, damp at most
    /// elsewhere, however rainy the climate.
    pub wet: f32,
    /// A town's graded dirt and gravel: its dirt streets and driveways.
    pub gravel: f32,
    /// Asphalt: paved streets and parking lots.
    pub asphalt: f32,
    /// Concrete: sidewalks, curbs and slabs.
    pub concrete: f32,
}

/// What the ground gives a knobbly tyre, and what comes up when one tears at
/// it. Colours are linear RGB.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Surface {
    /// The most pull per newton of load.
    pub grip: f32,
    /// How stiffly the pull builds with slip: 1 on hard-packed earth; soft
    /// ground lets the knobs move before it holds.
    pub firmness: f32,
    /// Rolling resistance per newton of load.
    pub rolling: f32,
    /// The ground's own colour, and the colour of what is thrown up.
    pub colour: Vec3,
    /// The colour of its dust.
    pub dust_colour: Vec3,
    /// How much the ground gives up, 0 to 1.
    pub loose: f32,
    /// How much of what comes up hangs in the air, 0 to 1.
    pub dust: f32,
    /// How large its pieces are, as a share of a clod.
    pub grain: f32,
    /// 0 for dirt that gives, 1 for rock.
    pub hard: f32,
}

/// What is underfoot at a point.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ground {
    pub shares: Shares,
    pub surface: Surface,
}

/// Grip, firmness and rolling resistance of one kind of ground.
#[derive(Clone, Copy, Debug)]
struct Feel(f32, f32, f32);

const EARTH: Feel = Feel(1.0, 1.0, 0.025);
const LOAM: Feel = Feel(1.05, 0.85, 0.04);
const GRASS: Feel = Feel(0.8, 0.9, 0.03);
const HEATH: Feel = Feel(0.8, 0.8, 0.05);
const ROCK: Feel = Feel(0.85, 1.2, 0.015);
const SAND: Feel = Feel(0.7, 0.45, 0.13);
const SNOW: Feel = Feel(0.4, 0.5, 0.05);
/// Sand wet through at the water's edge: it packs hard, keeps its grip and no
/// longer has to be ploughed.
const WET_SAND: Feel = Feel(0.7, 0.8, 0.05);
/// Broken rock lying loose: it rolls under the knobs like ball bearings,
/// but it lies thin, and the knobs bite through it to firm ground.
const SCREE: Feel = Feel(0.6, 0.9, 0.06);
/// Mudstone and shale, dry: hard and grippy, if a little smoother than rock.
const CLAY_ROCK: Feel = Feel(0.9, 1.1, 0.016);
/// Desert pavement: stones set tight in silt, a natural road.
const PAVEMENT: Feel = Feel(0.9, 1.1, 0.018);
/// The sand and gravel of a wash: the knobs dig in, and it has to be ploughed.
const WASH: Feel = Feel(0.65, 0.5, 0.1);
/// A dry lake's clay: flat, hard and fast.
const PLAYA: Feel = Feel(0.95, 1.25, 0.012);
/// Dune sand: soft and deep, the slowest ground there is.
const DUNE: Feel = Feel(0.6, 0.35, 0.16);
/// A graded dirt road: packed, with loose gravel on top that the knobs
/// roll on until they bite.
const GRAVEL: Feel = Feel(0.8, 0.95, 0.03);
/// Asphalt and concrete: hard and smooth, and a knobbly tyre's knobs squirm
/// on them, so they grip less than a road tyre would.
const ASPHALT: Feel = Feel(0.95, 1.5, 0.012);
const CONCRETE: Feel = Feel(0.9, 1.5, 0.012);
/// Soaked soil and plants: the share of grip lost, and the rolling resistance
/// gained from the mud.
const SOAKED_SLICK: f32 = 0.45;
const SOAKED_DRAG: f32 = 0.04;
/// Clay soaked through, of mudstone or a dry lake, is grease: the further
/// share of grip it loses.
const GREASE: f32 = 0.5;

const DESERT_SOIL: Vec3 = Vec3::new(0.36, 0.28, 0.18);
const PAVEMENT_COLOUR: Vec3 = Vec3::new(0.22, 0.155, 0.11);
const WASH_SAND: Vec3 = Vec3::new(0.47, 0.41, 0.31);
const PLAYA_COLOUR: Vec3 = Vec3::new(0.47, 0.43, 0.36);
const DUNE_SAND: Vec3 = Vec3::new(0.52, 0.40, 0.25);
const BEACH_SAND: Vec3 = Vec3::new(0.46, 0.39, 0.27);
const SNOW_WHITE: Vec3 = Vec3::new(0.85, 0.87, 0.90);
/// Sun-bleached desert asphalt, poured concrete, and the tan of a graded
/// road's decomposed granite.
const ASPHALT_GREY: Vec3 = Vec3::new(0.13, 0.125, 0.12);
const CONCRETE_GREY: Vec3 = Vec3::new(0.30, 0.29, 0.27);
const GRAVEL_TAN: Vec3 = Vec3::new(0.30, 0.24, 0.16);

impl Feel {
    fn towards(self, other: Self, share: f32) -> Self {
        let mix = |a: f32, b: f32| a + (b - a) * share;
        Self(
            mix(self.0, other.0),
            mix(self.1, other.1),
            mix(self.2, other.2),
        )
    }

    /// Each kind over the last, by how much of it there is. Wet soil and
    /// plants turn slick; sand and snow answer to the wet in their own way.
    fn of(on: &Shares) -> Self {
        let rock = ROCK.towards(CLAY_ROCK, on.clay).towards(SCREE, on.scree);
        let wet_sand = |sand: Self| sand.towards(WET_SAND, on.wet);
        let dry = EARTH
            .towards(LOAM, on.soft)
            .towards(rock, on.rock)
            .towards(GRASS, on.grass)
            .towards(HEATH, on.heath)
            .towards(PAVEMENT, on.pavement)
            .towards(wet_sand(WASH), on.wash)
            .towards(PLAYA, on.playa)
            .towards(wet_sand(DUNE), on.drift)
            .towards(wet_sand(SAND), on.sand)
            .towards(SNOW, on.snow)
            .towards(GRAVEL, on.gravel)
            .towards(CONCRETE, on.concrete)
            .towards(ASPHALT, on.asphalt);
        let paved = (1.0 - on.asphalt) * (1.0 - on.concrete);
        let sandy = (1.0 - on.sand) * (1.0 - on.drift) * (1.0 - on.wash) * paved;
        let wet = on.wet * sandy * (1.0 - on.snow);
        // Clay greases only where it is the top of the ground: what lies over
        // it keeps the tyre off it.
        let over_playa = (1.0 - on.drift) * (1.0 - on.sand) * (1.0 - on.snow) * paved;
        let over_rock = (1.0 - on.grass)
            * (1.0 - on.heath)
            * (1.0 - on.pavement)
            * (1.0 - on.wash)
            * (1.0 - on.playa);
        let clay =
            on.rock * on.clay * (1.0 - on.scree) * over_rock * over_playa + on.playa * over_playa;
        Self(
            dry.0 * (1.0 - SOAKED_SLICK * wet) * (1.0 - GREASE * wet * clay),
            dry.1,
            dry.2 + SOAKED_DRAG * wet,
        )
    }
}

impl Surface {
    /// What `on` gives, in a climate of this `moisture` (0 to 1) over rock of
    /// this weathered colour.
    pub(crate) fn of(on: &Shares, moisture: f32, rock: Vec3) -> Self {
        let Feel(grip, firmness, rolling) = Feel::of(on);
        let wetness = smoothstep(0.35, 0.65, moisture);
        let soil = Vec3::new(0.21, 0.135, 0.047)
            .lerp(Vec3::new(0.079, 0.047, 0.019), wetness)
            .lerp(DESERT_SOIL, parched(moisture));

        let mut colour = soil.lerp(rock, on.rock);
        let mut loose = (1.0 - on.rock) * (1.0 - 0.45 * on.grass);
        let mut dust = (1.0 - 0.7 * wetness) * (1.0 - 0.5 * on.grass) * (1.0 - 0.5 * on.rock);
        let mut grain = 1.0 - 0.3 * on.rock;
        let mut hard = on.rock;
        let mut dust_colour = colour.lerp(Vec3::new(0.42, 0.36, 0.27), 0.45);

        // The desert's ground: pavement stones break off in chips, a wash
        // gives sand and gravel, a dry lake fine dust that hangs, dunes sand;
        // then a beach over all of them.
        for (share, ground, give, haze, size) in [
            (on.pavement, PAVEMENT_COLOUR, 0.4, 0.4, 0.6),
            (on.wash, WASH_SAND, 1.0, 0.55, 0.45),
            (on.playa, PLAYA_COLOUR, 0.5, 0.95, 0.2),
            (on.drift, DUNE_SAND, 1.0, 0.6, 0.3),
            (on.sand, BEACH_SAND, 1.0, 0.7, 0.35),
        ] {
            colour = colour.lerp(ground, share);
            dust_colour = dust_colour.lerp(ground, share);
            loose += (give - loose) * share;
            dust += (haze - dust) * share;
            grain += (size - grain) * share;
            hard *= 1.0 - share;
        }

        // Near water the ground is mud: dark and heavy.
        colour *= 1.0 - 0.45 * on.wet;
        grain += (1.2 - grain) * on.wet * (1.0 - hard);

        // Snow lies over everything, and flies as powder unless it is wet:
        // wet ground gives no dust, whatever lies on it.
        colour = colour.lerp(SNOW_WHITE, on.snow);
        dust_colour = dust_colour.lerp(SNOW_WHITE, on.snow);
        loose += (1.0 - loose) * on.snow;
        dust = (dust + (0.8 - dust) * on.snow) * (1.0 - on.wet);
        grain += (0.5 - grain) * on.snow;
        hard *= 1.0 - on.snow;

        // A town lies over all of it: a graded road gives gravel and dust,
        // pavement gives nothing and is as hard as rock.
        for (share, ground, give, haze, size, firm) in [
            (on.gravel, GRAVEL_TAN, 0.6, 0.7, 0.5, 0.0),
            (on.concrete, CONCRETE_GREY, 0.0, 0.05, 0.2, 1.0),
            (on.asphalt, ASPHALT_GREY, 0.0, 0.05, 0.2, 1.0),
        ] {
            colour = colour.lerp(ground, share);
            dust_colour = dust_colour.lerp(ground, share);
            loose += (give - loose) * share;
            dust += (haze - dust) * share;
            grain += (size - grain) * share;
            hard += (firm - hard) * share;
        }

        Self {
            grip,
            firmness,
            rolling,
            colour,
            dust_colour,
            loose,
            dust,
            grain,
            hard,
        }
    }
}

impl World {
    /// What is underfoot at a point: the smooth map values, which change over
    /// metres, not the finer blotches a renderer may draw on top.
    pub fn ground(&self, x: f32, z: f32) -> Ground {
        self.ground_at(x, z, FINEST)
    }

    /// What is underfoot at a point as a mesh of `footprint` spacing should
    /// show it: features narrower than that, the mud along a river, spread
    /// out to it and weakened as much, so a coarse mesh does not catch them
    /// at some vertices and miss them at others, as dashes. At `FINEST` or
    /// below this is [`World::ground`].
    pub fn ground_at(&self, x: f32, z: f32, footprint: f32) -> Ground {
        let p = Vec2::new(x, z);
        let cover = filtered(&self.cover.plants, p);
        let climate = filtered(&self.cover.site, p);
        let g = self.base(p);
        let loose = self.soil(p);
        let plantless = (1.0 - cover.x) * (1.0 - cover.y) * (1.0 - cover.z);
        let parched = parched(climate.z);
        let steep = (0.4 + (0.08 - 0.4) * parched, 0.65 + (0.2 - 0.65) * parched);
        // The desert's flats are fan gravel and dust, never bare bedrock.
        let earth = (smoothstep(0.15, 1.2, loose) * (1.0 - smoothstep(steep.0, steep.1, g.slope)))
            .max(parched * (1.0 - smoothstep(0.08, 0.2, g.slope)));
        let exposed = (plantless * (1.0 - earth)).max(smoothstep(0.9, 1.5, g.slope));
        let beach = (1.0 - smoothstep(0.25, 0.9, self.height(x, z)))
            * (1.0 - smoothstep(0.5, 1.0, g.slope));
        let river = self.river(p);
        // Mud to the river's edge, fading over 2.5 m beyond; seen coarser,
        // spread to the footprint and thinned to keep as much of it.
        let half = river.half.max(0.0);
        let reach = half.max(footprint - 1.25);
        let thinned = (half + 1.25) / (reach + 1.25);
        let bank =
            river.presence() * thinned * (1.0 - smoothstep(reach, reach + 2.5, river.distance));
        let by_water = bank.max(smoothstep(-3.0, -0.5, g.water));
        let desert = self.desert(p);
        // The surface rock of each nearby cell, blended: its colour, and how
        // much of it is clay.
        let (mut rock, mut clay, mut crystal) = (Vec3::ZERO, 0.0, 0.0);
        for ([cx, cz], w) in corners(p) {
            let id = (self.fabric.at(cx, cz) / 64.0) as u32;
            rock += w * Vec3::from_array(geology::weathered(id));
            if matches!(id, MUDSTONE | SHALE) {
                clay += w;
            }
            if matches!(id, GRANITE | GNEISS | GABBRO) {
                crystal += w;
            }
        }
        let shares = Shares {
            rock: exposed,
            // Hard rock breaks into scree; soft beds and old fill wash away
            // as mud instead.
            scree: smoothstep(0.3, 1.5, loose) * (1.0 - self.softness(p)),
            clay,
            crystal,
            sand: beach,
            snow: smoothstep(0.25, 0.75, climate.w) * (1.0 - smoothstep(0.8, 1.6, g.slope)),
            grass: smoothstep(0.1, 0.6, cover.z + cover.x * 0.5) * (1.0 - exposed * 0.8),
            heath: smoothstep(0.2, 0.75, cover.y) * (1.0 - exposed * 0.8) * (1.0 - parched),
            pavement: desert.pavement,
            wash: desert.wash,
            playa: desert.playa,
            drift: smoothstep(0.2, 2.0, desert.sand),
            soft: smoothstep(0.5, 3.0, loose),
            wet: (DAMP * smoothstep(0.35, 0.65, climate.z)).max(by_water),
            ..Shares::default()
        };
        let shares = match self.town().and_then(|t| t.paving(p)) {
            Some(paving) => paving.lay(shares),
            None => shares,
        };
        Ground {
            shares,
            surface: Surface::of(&shares, climate.z, rock),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Seen at a coarse footprint the mud along a river spreads out and
    /// weakens, keeping about as much of it round the river, so a coarse
    /// mesh shows a faint band rather than dashes of full mud.
    #[test]
    fn a_coarse_footprint_spreads_the_mud_along_a_river() {
        let world = crate::borrego_world::surface::tests::rough_world();
        // A dry point beside a river, away from lakes and the sea.
        let mut found = None;
        'search: for i in 0..400 {
            for j in 0..400 {
                let p = Vec2::new(i as f32 * 61.0 - 12_000.0, j as f32 * 59.0 - 12_000.0);
                let r = world.river(p);
                let g = world.base(p);
                if r.presence() > 0.9
                    && r.half > 1.5
                    && r.distance < r.half + 1.0
                    && g.water < -10.0
                    && g.height > 5.0
                {
                    found = Some(p);
                    break 'search;
                }
            }
        }
        let p = found.expect("a river in the rough world");
        let wet = |q: Vec2, footprint: f32| world.ground_at(q.x, q.y, footprint).shares.wet;
        assert_eq!(world.ground(p.x, p.y), world.ground_at(p.x, p.y, FINEST));
        // Over a patch round the river, away from lakes, without the damp of
        // a wet climate.
        let across = |footprint: f32| {
            let (mut sum, mut most) = (0.0, 0.0f32);
            for a in -40..=40 {
                for b in -40..=40 {
                    let q = p + Vec2::new(a as f32, b as f32) * 0.75;
                    if world.base(q).water > -3.0 {
                        continue;
                    }
                    let w = (wet(q, footprint) - DAMP).max(0.0);
                    sum += w;
                    most = most.max(w);
                }
            }
            (sum, most)
        };
        let (fine, fine_most) = across(FINEST);
        let (coarse, coarse_most) = across(16.0);
        assert!(
            coarse_most < 0.6 * fine_most,
            "{coarse_most} against {fine_most}"
        );
        assert!(
            (0.5..2.0).contains(&(coarse / fine)),
            "{coarse} against {fine}"
        );
    }

    fn feel(set: impl Fn(&mut Shares)) -> Surface {
        let mut on = Shares::default();
        set(&mut on);
        Surface::of(&on, 0.4, Vec3::new(0.3, 0.3, 0.32))
    }

    /// Each ground ranks where a rider would put it: soil grips best, snow
    /// least; sand drags most and rock least; soaked ground loses grip except
    /// on a beach, which firms up; snow lying on a beach is snow.
    #[test]
    fn each_ground_gives_what_a_rider_expects() {
        let earth = feel(|_| {});
        let rock = feel(|g| g.rock = 1.0);
        let sand = feel(|g| g.sand = 1.0);
        let snow = feel(|g| g.snow = 1.0);
        let grass = feel(|g| g.grass = 1.0);
        let mud = feel(|g| g.wet = 1.0);
        let wet_grass = feel(|g| {
            g.grass = 1.0;
            g.wet = 1.0;
        });
        let wet_sand = feel(|g| {
            g.sand = 1.0;
            g.wet = 1.0;
        });
        assert!(earth.grip > rock.grip && rock.grip > grass.grip && grass.grip > snow.grip);
        assert!(mud.grip < 0.7 * earth.grip && wet_grass.grip < 0.55);
        assert!(wet_sand.grip == sand.grip);
        assert!(wet_sand.firmness > sand.firmness && wet_sand.rolling < 0.5 * sand.rolling);
        let snowy_beach = feel(|g| {
            g.sand = 1.0;
            g.snow = 1.0;
        });
        assert!((snowy_beach.grip - snow.grip).abs() < 1e-5);
        assert!((snowy_beach.rolling - snow.rolling).abs() < 1e-5);
        assert!(sand.rolling > 3.0 * earth.rolling && rock.rolling < earth.rolling);
        assert!(sand.firmness < earth.firmness && earth.firmness < rock.firmness);
    }

    /// The desert's grounds rank as a rider finds them: a dry lake is the
    /// fastest and firmest, dunes and washes the slowest; scree rolls under
    /// the knobs, and clay soaked through, of mudstone or a dry lake, is grease.
    #[test]
    fn desert_grounds_give_what_a_rider_expects() {
        let earth = feel(|_| {});
        let playa = feel(|g| g.playa = 1.0);
        let pavement = feel(|g| g.pavement = 1.0);
        let wash = feel(|g| g.wash = 1.0);
        let dune = feel(|g| g.drift = 1.0);
        let rock = feel(|g| g.rock = 1.0);
        let scree = feel(|g| {
            g.rock = 1.0;
            g.scree = 1.0;
        });
        let mudstone = |g: &mut Shares| {
            g.rock = 1.0;
            g.clay = 1.0;
        };
        assert!(playa.rolling < pavement.rolling && pavement.rolling < earth.rolling);
        assert!(playa.firmness > earth.firmness);
        assert!(dune.rolling > wash.rolling && wash.rolling > 3.0 * earth.rolling);
        assert!(dune.firmness < wash.firmness && wash.firmness < earth.firmness);
        assert!(scree.grip < 0.8 * rock.grip);
        let wet_mudstone = feel(|g| {
            mudstone(g);
            g.wet = 1.0;
        });
        assert!(wet_mudstone.grip < 0.4 * feel(mudstone).grip);
        let soaked_playa = feel(|g| {
            g.playa = 1.0;
            g.wet = 1.0;
        });
        assert!(soaked_playa.grip < 0.4 * playa.grip);
        // Wet mudstone under pavement is the pavement's to grip, soaked.
        let paved = feel(|g| {
            mudstone(g);
            g.pavement = 1.0;
            g.wet = 1.0;
        });
        let wet_pavement = feel(|g| {
            g.pavement = 1.0;
            g.wet = 1.0;
        });
        assert!((paved.grip - wet_pavement.grip).abs() < 1e-5);
    }

    /// What comes up depends on what the ground is: soil gives and dusts,
    /// rock does neither and shows its own colour, sand is fine and pale, mud
    /// gives no dust, snow is white powder; a dry lake's dust hangs, pavement
    /// chips are dark, and a beach lies over drifted sand.
    #[test]
    fn what_comes_up_follows_the_ground() {
        let soil = feel(|_| {});
        let rock = feel(|g| g.rock = 1.0);
        let sand = feel(|g| g.sand = 1.0);
        let mud = feel(|g| g.wet = 1.0);
        let snow = feel(|g| g.snow = 1.0);
        assert!(soil.loose > 0.9 && soil.dust > 0.5 && soil.hard < 0.1);
        assert!(rock.loose < 0.1 && rock.hard > 0.9);
        assert!(rock.colour.abs_diff_eq(Vec3::new(0.3, 0.3, 0.32), 0.01));
        assert!(sand.colour.x > 2.0 * soil.colour.x && sand.grain < 0.5);
        assert!(mud.dust == 0.0 && mud.colour.x < soil.colour.x);
        assert!(snow.colour.min_element() > 0.8 && snow.loose > 0.9);

        let desert = |set: fn(&mut Shares)| {
            let mut on = Shares::default();
            set(&mut on);
            Surface::of(&on, 0.1, Vec3::new(0.3, 0.3, 0.32))
        };
        let desert_soil = desert(|_| {});
        assert!(desert_soil.colour.x > 1.5 * soil.colour.x);
        let playa = desert(|g| g.playa = 1.0);
        assert!(playa.dust > 0.9 && playa.grain < 0.3);
        let dune = desert(|g| g.drift = 1.0);
        assert!(dune.loose > 0.99 && dune.grain < 0.5);
        let pavement = desert(|g| g.pavement = 1.0);
        assert!(pavement.colour.x < 0.7 * desert_soil.colour.x);
        let beach = desert(|g| g.sand = 1.0);
        let drifted_beach = desert(|g| {
            g.sand = 1.0;
            g.drift = 1.0;
        });
        assert!(drifted_beach.colour.abs_diff_eq(beach.colour, 1e-5));
    }
}
