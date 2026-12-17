//! Three far provinces laid over the old relief, each authored from a few
//! fixed lines and bearings rather than from stacked noise.
//!
//! The Fjords: a branching sea loch drowned between glaciated walls, with
//! plucked skerries in the sound and dry hanging valleys at every head.
//! The Islands: a hotspot chain in three ages, from a fluted high island
//! with a breached harbour, through a peak in a barrier lagoon, to an atoll.
//! The Labyrinth: stepped red slickrock, jointed into fins, cut through by
//! one flooded slot that meanders into a walled pool.
//!
//! Everything joins sea level at zero and fades into the old ground well
//! inside each province's outer radius.
use crate::range::{Range, Surface};
use glam::{FloatExt, Vec2, vec2};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Province {
    Fjords,
    Islands,
    Labyrinth,
}

/// The fore-reef and every open channel bottom out here.
const DEEP: f32 = -96.;

// Region weights also guide vegetation and sediment. They share the same
// radii as the relief so a cliff doesn't change habitat at a tile boundary.
impl Province {
    pub(crate) fn weight(self, p: Vec2) -> f32 {
        let (center, full, edge) = self.span();
        1. - p.distance(center).smoothstep(full, edge)
    }
}

pub(crate) const CHART_SIDE: u32 = 384;
/// Bathymetry of the barrier reefs. Resolve 31.25 m per texel; only the
/// top 64 m matter for optical attenuation. This never drives collision.
pub(crate) fn reef_chart(r: Range) -> Vec<u8> {
    let size = CHART_SIDE;
    (0..size * size)
        .map(|i| {
            let cell = vec2((i % size) as f32, (i / size) as f32);
            let p = ((cell + 0.5) / size as f32 - 0.5) * 12000.;
            (-islands(r, p) * (255. / 64.)).clamp(0., 255.) as u8
        })
        .collect()
}

fn hill(t: f32) -> f32 {
    (1. - t * t).max(0.).powi(2)
}

impl Province {
    /// Centre, radius of full strength and radius where nothing remains.
    fn span(self) -> (Vec2, f32, f32) {
        match self {
            Self::Fjords => (vec2(-29000., 16000.), 4500., 6000.),
            Self::Islands => (vec2(24000., 12500.), 5000., 6000.),
            Self::Labyrinth => (vec2(-16500., 11500.), 3400., 4600.),
        }
    }

    /// Where to launch, what to face, and how high over the water. Each
    /// start hangs between near walls with the province's skyline beyond.
    #[cfg(test)]
    pub(crate) fn approach(self, land: Range) -> (Vec2, Vec2, f32) {
        let (centre, ..) = self.span();
        match self {
            // Out of the sheer northern arm towards the skerries, with
            // the far wall of the sound and the fjell standing behind.
            Self::Fjords => {
                let at = |k: Vec2| centre + unwarp(land, k);
                (at(vec2(900., -2200.)), at(vec2(1500., -1000.)), 120.)
            }
            // In from the open sea: the barrier reef and its lagoon pass
            // under the left wing while the high island fills the horizon.
            Self::Islands => {
                let [first, ..] = ISLES;
                // Enter the pass just above the outer shallows, framing
                // the young island behind the older cone across the lagoon.
                let approach = vec2(3000., 2180.);
                (centre + approach, centre + first.at, 108.)
            }
            // From the mouth of the narrows into the pool, at the tower.
            Self::Labyrinth => {
                let on = |x: f32| centre + vec2(x, meander(x).0);
                (on(POOL - 290.), on(POOL), 55.)
            }
        }
    }
}

/// Lay the provinces over a finished sample of the old world. Samples
/// outside all three return untouched after two comparisons.
pub(crate) fn shape(r: Range, p: Vec2, old: Surface) -> Surface {
    if p.y < 6500. {
        return old;
    }
    let province = if p.x > 0. {
        Province::Islands
    } else if p.x < -22000. {
        Province::Fjords
    } else {
        Province::Labyrinth
    };
    let (centre, full, outer) = province.span();
    let q = p - centre;
    let d2 = q.length_squared();
    if d2 >= outer * outer {
        return old;
    }
    let weight = 1. - d2.sqrt().smoothstep(full, outer);
    let bed = match province {
        Province::Fjords => fjords(r, q, old.bed),
        Province::Islands => islands(r, q),
        Province::Labyrinth => labyrinth(r, q),
    }
    .clamp(-128., 2195.);
    Surface {
        bed: old.bed + (bed - old.bed) * weight,
        water_y: old.water_y * (1. - weight),
    }
}

/// Ridged rock in three octaves, centred on zero.
fn crags(r: Range, p: Vec2, amps: [f32; 3]) -> f32 {
    let mut uv = p * 0.0023 + 3.3;
    let mut rock = 0.;
    for amp in amps {
        rock += amp * (0.5 - (2. * r.noise(uv) - 1.).abs());
        uv = vec2(1.7 * uv.x + 1.2 * uv.y, 1.7 * uv.y - 1.2 * uv.x);
    }
    rock
}

// ---------------------------------------------------------------- Fjords

/// Channel knots: x, z and half-width in metres from the centre. The long
/// reach swells into a sound mid-way; both arms leave it at a shared knot.
const REACH: [[f32; 3]; 10] = [
    [-4600., -2600., 250.],
    [-3300., -1900., 300.],
    [-2500., -600., 380.],
    [-1300., -200., 520.],
    [-200., 600., 940.],
    [1000., 300., 980.],
    [1900., 1200., 520.],
    [2300., 2600., 400.],
    [3500., 3400., 310.],
    [4500., 3200., 250.],
];
const NARROWS: [[f32; 3]; 5] = [
    [1000., 300., 300.],
    [1500., -1000., 215.],
    [900., -2200., 175.],
    [1600., -3300., 200.],
    [1200., -4500., 170.],
];
const ARM: [[f32; 3]; 5] = [
    [-1300., -200., 380.],
    [-1700., 1200., 330.],
    [-900., 2300., 300.],
    [-1600., 3500., 280.],
    [-2900., 4000., 230.],
];
/// Skerries of the sound: x, z, bearing of the ice, length, width, top.
const SKERRIES: [[f32; 6]; 4] = [
    [80., 560., 0.35, 420., 170., 215.],
    [960., 90., -0.5, 250., 135., 128.],
    [-640., 330., 0.9, 170., 95., 62.],
    [1380., 720., 0.1, 78., 62., 88.],
];

/// Signed distance to the shore of one channel, negative afloat.
fn channel(q: Vec2, knots: &[[f32; 3]]) -> f32 {
    let mut e = f32::MAX;
    for pair in knots.windows(2) {
        if let &[[ax, az, aw], [bx, bz, bw]] = pair {
            let a = vec2(ax, az);
            let ab = vec2(bx, bz) - a;
            let t = ((q - a).dot(ab) / ab.length_squared().max(1.)).clamp(0., 1.);
            e = e.min(q.distance(a + ab * t) - (aw + (bw - aw) * t));
        }
    }
    e
}

/// Bend the ruled knots into ice-worn curves, a different way per seed.
fn fjord_warp(r: Range, q: Vec2) -> Vec2 {
    let at = q * 0.00071;
    q + 520. * (vec2(r.noise(at + 17.3), r.noise(at - 41.9)) - 0.5)
}

/// The world offset whose warp lands on knot `k`. The warp contracts, so
/// a fixed-point walk converges.
#[cfg(test)]
fn unwarp(r: Range, k: Vec2) -> Vec2 {
    let mut p = k;
    for _ in 0..12 {
        p = k - (fjord_warp(r, p) - p);
    }
    p
}

fn fjords(r: Range, q: Vec2, old: f32) -> f32 {
    let w = fjord_warp(r, q);
    let e = channel(w, &REACH)
        .min(channel(w, &NARROWS))
        .min(channel(w, &ARM));
    // Every floor climbs out of the loch towards its valley head.
    let floor = -112. + 560. * w.length().smoothstep(3300., 5600.);
    // The fjell keeps half the old skyline, so ridges run on unbroken.
    let fjell = 600. + 0.5 * (old.clamp(200., 2150.) - 200.) + 360. * r.noise(q * 0.00021 + 5.7);
    // Some walls stand sheer from the water; others shelve back.
    let run = 760. + 900. * r.noise(q * 0.00047 - 23.1);
    let x = (e.max(0.) / run).min(1.);
    let wall = 1. - (1. - x).powf(2.6);
    // Side valleys hang part way up and dissect the plateau behind.
    let vein = (2. * r.noise(q * 0.00058 + 71.4) - 1.).abs();
    let hang = 0.3 + 0.25 * x;
    let side = wall - (wall - hang).max(0.) * (1. - vein.smoothstep(0.04, 0.3));
    let mut h = floor + (fjell - floor) * side;
    for &[x, z, bearing, long, wide, top] in &SKERRIES {
        let v = Vec2::from_angle(-bearing).rotate(w - vec2(x, z)) / vec2(long, wide);
        let l2 = v.length_squared();
        if l2 >= 2.2 {
            continue;
        }
        // Whalebacks: smoothed where the ice rode up, plucked in its lee.
        let k = 1. - l2.sqrt() - 0.4 * (r.noise(q * 0.006 + x * 0.01) - 0.5);
        let lee = 0.6 + 0.4 * v.x.smoothstep(-0.8, 0.5);
        let crown = k.smoothstep(0., 0.45) * (0.55 + 0.45 * k.clamp(0., 1.)) * lee;
        h = h.max(floor + (top - floor) * crown);
    }
    let lift = ((h - floor) / 500.).clamp(0., 1.);
    h + lift * crags(r, q, [150., 70., 32.])
}

// --------------------------------------------------------------- Islands

struct Isle {
    at: Vec2,
    bearing: f32,
    /// Short axis over long axis.
    squash: f32,
    shore: f32,
    /// Shore to reef crest; the whole radius where there is no land.
    lagoon: f32,
    peak: f32,
    depth: f32,
    key: f32,
}

/// Youngest first, down the track of the hotspot.
const ISLES: [Isle; 3] = [
    Isle {
        at: vec2(-2200., -1600.),
        bearing: 0.5,
        squash: 0.8,
        shore: 1750.,
        lagoon: 330.,
        peak: 1120.,
        depth: 7.,
        key: 3.7,
    },
    Isle {
        at: vec2(1300., 900.),
        bearing: -0.7,
        squash: 0.86,
        shore: 1050.,
        lagoon: 950.,
        peak: 640.,
        depth: 24.,
        key: 12.1,
    },
    Isle {
        at: vec2(2900., -2400.),
        bearing: 1.9,
        squash: 0.74,
        shore: 0.,
        lagoon: 1000.,
        peak: 0.,
        depth: 31.,
        key: 25.9,
    },
];
/// The harbour: a crater on the young island's flank, breached to the sea.
const BAY: Vec2 = vec2(-1500., -1100.);
const GUT: Vec2 = vec2(1200., 850.);
/// A drowned tuff cone off the chain, its rim open to the south-west.
const CRESCENT: Vec2 = vec2(-600., 3200.);
const BREACH: Vec2 = vec2(-0.6, 0.8);
/// Trade-wind coasts are cut back into cliffs.
const WINDWARD: Vec2 = vec2(-0.95, 0.31);

fn isle(r: Range, q: Vec2, i: &Isle) -> f32 {
    let v = Vec2::from_angle(-i.bearing).rotate(q - i.at) / vec2(1., i.squash);
    let rad = v.length();
    if rad > 1.3 * (i.shore + i.lagoon) + 420. {
        return DEEP;
    }
    // Shore and reef are read off the bearing, each from its own field,
    // so the lagoon is wide in one quarter and pinched in the next.
    // Angular cuts cannot meet at the cone axis. Let the summit round
    // off into a continuous plug before fluting the lower slopes.
    let u = v / rad.max(220.);
    let shore = i.shore * (0.74 + 0.52 * r.noise(u * 1.3 + i.key));
    let rim = shore + i.lagoon * (0.7 + 0.6 * r.noise(u * 0.9 - i.key));
    let pass = 1.
        - (2. * r.noise(u * 2.1 + i.key * 1.7) - 1.)
            .abs()
            .smoothstep(0.02, 0.11);
    let crest = -0.8 - 15. * pass;
    let g = rad - rim;
    if g >= 0. {
        // Fore-reef: steep at the crest, easing on to the abyssal apron.
        let x = (g / 400.).min(1.);
        return crest + (DEEP - crest) * (1. - (1. - x) * (1. - x));
    }
    // Reef flat, then sand falling to the lagoon floor. Motus gather on
    // the flat between passes.
    let motu = r.noise(u * 5.3 - i.key).smoothstep(0.5, 0.68) * (1. - pass);
    let back = crest - (i.depth + crest) * (-g).smoothstep(70., 330.)
        + 7.5 * motu * hill((-g - 48.) / 46.);
    let e = rad - shore;
    let inner = if i.peak <= 0. {
        -i.depth
    } else if e > 0. {
        // Fringing shelf: ankle-deep sand, then the drop.
        -1.2 * (e / 14.).min(1.) - (i.depth - 1.2) * e.smoothstep(30., 260.)
    } else {
        let s = rad / shore.max(1.);
        // Radial knife ridges between amphitheatre valleys, deepest at
        // mid-slope and notching the coast where they reach it.
        let flute = (2. * r.noise(u * 4.1 + i.key * 3.) - 1.)
            .abs()
            .smoothstep(0., 0.5);
        let bowl = (4. * s * (1. - s)).powf(0.7) * rad.smoothstep(45., 300.);
        let spire = 1. - (2. * r.noise(q * 0.0016 + i.key) - 1.).abs();
        let cliff = rad.smoothstep(40., 260.)
            * u.dot(WINDWARD).smoothstep(-0.2, 0.7)
            * (0.25 + 0.75 * flute);
        i.peak * (1. - s).powf(1.3) * (1. - 0.62 * (1. - flute) * bowl) * (0.72 + 0.28 * spire)
            + 170. * cliff * ((1. - s) / 0.05).min(1.)
    };
    let mut bed = back.max(inner);
    // Coral heads stand off the deeper lagoon floor.
    if bed < -4. {
        let head = r.noise(q * 0.021 + i.key).smoothstep(0.8, 0.93);
        bed += (-2.5 - bed) * head * ((-bed - 4.) / 6.).min(1.);
    }
    bed
}

fn harbour(r: Range, q: Vec2, bed: f32) -> f32 {
    let v = q - BAY;
    let d = v.length();
    if d > 2100. || bed <= -26. {
        return bed;
    }
    let ring = d / (560. * (0.8 + 0.4 * r.noise(v * 0.0021 + 9.)));
    let t = (v.dot(GUT) / GUT.length_squared()).clamp(0., 1.);
    let gut = v.distance(GUT * t);
    let cut = (1. - ring.smoothstep(0.7, 1.05)).max(1. - gut.smoothstep(120., 300.));
    bed + (-26. - bed) * cut
}

fn crescent(r: Range, q: Vec2) -> f32 {
    let v = q - CRESCENT;
    let rad = v.length();
    if rad > 900. {
        return DEEP;
    }
    let u = v / rad.max(1.);
    let t = rad - 330. * (0.85 + 0.3 * r.noise(u * 1.1 + 4.4));
    // The rim founders towards the breach until the swell runs over it.
    let top = 74. - 96. * u.dot(BREACH.normalize()).smoothstep(0.15, 0.8);
    if t > 0. {
        DEEP + (top - DEEP) * hill(t / 300.)
    } else {
        (DEEP + (top - DEEP) * hill(t / 170.)).max(-19.)
    }
}

fn islands(r: Range, q: Vec2) -> f32 {
    let mut bed = crescent(r, q);
    for (k, i) in ISLES.iter().enumerate() {
        let mut h = isle(r, q, i);
        if k == 0 {
            h = harbour(r, q, h);
        }
        bed = bed.max(h);
    }
    if bed > 0.5 {
        bed += ((bed - 0.5) / 60.).min(1.) * crags(r, q, [30., 14., 6.]);
    }
    bed
}

// ------------------------------------------------------------- Labyrinth

/// The tower stands where the gorge opens into its pool.
const POOL: f32 = 350.;
/// A side slot leaves the gorge here and runs back upstream.
const JOIN: f32 = -900.;
const JOINT: Vec2 = vec2(0.38, 0.925);

/// The gorge's z and its slope dz/dx at `x`: entrenched meanders on a
/// slow regional swing. No seed enters, so the route is the same world.
fn meander(x: f32) -> (f32, f32) {
    let (a, b, c) = (x / 330. + 0.6, x / 118. - 1.1, x / 1900. + 2.2);
    (
        430. * a.sin() + 150. * b.sin() + 900. * c.sin(),
        430. / 330. * a.cos() + 150. / 118. * b.cos() + 900. / 1900. * c.cos(),
    )
}

/// Wall profile at `d` from the thread: 0 afloat, 1 on the rim. A sheer
/// lower narrows, a ledge of varying width, then the upper cliff.
fn section(d: f32, water: f32, a: f32, b: f32, k: f32) -> f32 {
    let slot = water + k * (44. + 22. * a);
    let ledge = slot + k * (14. + 60. * b);
    let rim = ledge + k * (50. + 30. * a);
    0.5 * d.smoothstep(water - 5. * k, slot)
        + 0.08 * d.smoothstep(slot, ledge)
        + 0.42 * d.smoothstep(ledge, rim)
}

fn slickrock(r: Range, q: Vec2) -> f32 {
    let swell = r.noise(q * 0.00074 + 27.);
    let dome = 1. - (2. * r.noise(q * 0.0036 - 8.) - 1.).abs();
    // Cross-bedded sandstone weathers into treads and risers.
    let t = (205. + 80. * swell + 30. * dome) / 24.;
    let stepped = 24. * (t.floor() + (t - t.floor()).smoothstep(0.25, 0.75));
    let butte = 90. * r.noise(q * 0.0011 + 61.).smoothstep(0.6, 0.68);
    let mut top = stepped + butte;
    // Where the rock is jointed, parallel slots part it into fins. Their
    // floors rise and fall, so a row of fins breaks into towers.
    let grain = r.noise(q * 0.0013 - 33.).smoothstep(0.42, 0.6);
    if grain > 0. {
        let j = q.dot(JOINT) / 64. + 1.6 * r.noise(q * 0.0017 + 5.);
        let off = ((j - j.floor()) - 0.5).abs() * 64.;
        let depth = 48. * grain * (0.35 + 0.65 * r.noise(q * 0.008 + 14.));
        top -= depth * (1. - off.smoothstep(5., 17.));
    }
    top
}

fn labyrinth(r: Range, q: Vec2) -> f32 {
    let top = slickrock(r, q);
    let mut bed = top;
    // The gorge shallows into dry box canyons at both ends.
    let cut = 1. - q.x.abs().smoothstep(2500., 3200.);
    if cut <= 0. {
        return bed;
    }
    let (z, dz) = meander(q.x);
    let off = q.y - z;
    // Each bank has its own ledges; the inside of one bend is the
    // outside of the next.
    let bank = 13. + 7. * off.signum();
    let a = r.noise(vec2(q.x * 0.0052, bank));
    let b = r.noise(vec2(q.x * 0.0083, bank + 40.));
    let pool = hill((q.x - POOL) / 430.);
    let narrows = 15. + 9. * r.noise(vec2(q.x * 0.0031, 3.));
    if off.abs() < 3400. {
        // First-order distance to the thread keeps the slot one width
        // through every bend. The pool's terraces widen with its water.
        let d = off.abs() / (1. + dz * dz).sqrt();
        let open = 1. - cut * (1. - section(d, narrows + 150. * pool, a, b, 1. + 1.2 * pool));
        bed = bed.min(-16. + (top + 16.) * open);
    }
    let back = JOIN - q.x;
    if back > 0. {
        // The side slot shares the gorge's section at the join, scaled
        // down, so it parts from the main wall without a seam.
        let fade = back.smoothstep(0., 300.);
        let side = z + 0.6 * back + 120. * (q.x / 95.).sin() * fade;
        let slope = dz - 0.6 + 120. / 95. * (q.x / 95.).cos() * fade;
        let d = (q.y - side).abs() / (1. + slope * slope).sqrt();
        let reach = 1. - back.smoothstep(1000., 1600.);
        let open = 1. - cut * reach * (1. - section(d, 0.7 * narrows, a, b, 0.7));
        bed = bed.min(-9. + (top + 9.) * open);
    }
    // An isolated tower on the inside shelf, not a dam in the channel.
    let (z, slope) = meander(POOL);
    let tower = vec2(POOL, z) + vec2(-slope, 1.).normalize() * 106.;
    let arch = q - tower;
    let form = vec2(arch.x * 1.1 + arch.y * 0.32, arch.y * 0.84).abs();
    // Joint-controlled shoulders and a bevel round the corners. A flat
    // cap above the undercut resists the incision of the softer beds.
    let t = form.max_element() + 0.28 * form.min_element();
    if t < 70. {
        let eroded = t + 12. * (r.noise(q * 0.071) - 0.5);
        let layers =
            106. * (1. - eroded.smoothstep(29., 61.)) + 42. * (1. - eroded.smoothstep(17., 26.));
        bed = bed.max(-16. + layers);
    }
    bed
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [Province; 3] = [Province::Fjords, Province::Islands, Province::Labyrinth];

    /// A plausible old sample: mountains, open sea, the valley between belts.
    fn old(province: Province) -> Surface {
        Surface {
            bed: match province {
                Province::Fjords => 1500.,
                Province::Islands => -52.,
                Province::Labyrinth => 260.,
            },
            water_y: 0.,
        }
    }

    fn bed(r: Range, province: Province, p: Vec2) -> f32 {
        shape(r, p, old(province)).bed
    }

    #[test]
    fn provinces_are_bounded_pure_untorn_and_leave_the_world_alone() {
        for seed in [0, 1, 47, u32::MAX] {
            let r = Range::new(seed);
            for province in ALL {
                let (centre, _, outer) = province.span();
                for i in 0..1500 {
                    let k = i as f32;
                    let n = vec2(r.scatter(vec2(k, 31.)), r.scatter(vec2(k, 32.))) - 0.5;
                    let p = centre + n * 2.6 * outer;
                    let h = bed(r, province, p);
                    assert_eq!(h.to_bits(), bed(r, province, p).to_bits());
                    assert!(
                        (-130. ..2200.).contains(&h),
                        "seed {seed} {province:?} {p:?}: {h}"
                    );
                    let next = bed(r, province, p + vec2(1.5, -1.5));
                    assert!(
                        (next - h).abs() < 45.,
                        "seed {seed} {province:?} tears at {p:?}: {h} to {next}"
                    );
                    if p.distance(centre) >= outer {
                        assert_eq!(h.to_bits(), old(province).bed.to_bits());
                    }
                }
            }
            // The Stair, the range and the volcano never see this module.
            for p in [Vec2::ZERO, vec2(3400., -1000.), vec2(-9000., -14000.)] {
                assert_eq!(bed(r, Province::Fjords, p).to_bits(), 1500_f32.to_bits());
            }
        }
    }

    #[test]
    fn every_approach_launches_over_water_under_high_ground() {
        for seed in [0, 1, 47, u32::MAX] {
            let r = Range::new(seed);
            for province in ALL {
                let (centre, full, _) = province.span();
                let (launch, target, height) = province.approach(r);
                assert!(launch.distance(centre) < full && target.distance(centre) < full);
                assert!(launch.distance(target) > 200. && height > 20.);
                let s = shape(r, launch, old(province));
                assert!(
                    s.water_y == 0. && s.bed < -5.,
                    "seed {seed} {province:?} launches over {}",
                    s.bed
                );
                // Something tall stands within two kilometres of the start.
                let high = (0..41 * 41)
                    .map(|i| vec2((i % 41) as f32, (i / 41) as f32) - 20.)
                    .map(|g| bed(r, province, launch + 100. * g))
                    .fold(f32::MIN, f32::max);
                assert!(high > 2. * height, "seed {seed} {province:?}: {high}");
            }
        }
    }

    #[test]
    fn fjords_drown_deep_and_islands_keep_wide_shallow_lagoons() {
        for seed in [0, 1, 47, u32::MAX] {
            let r = Range::new(seed);
            let survey = |province: Province| {
                let (centre, ..) = province.span();
                (0..81 * 81)
                    .map(|i| vec2((i % 81) as f32, (i / 81) as f32) - 40.)
                    .map(move |g| bed(r, province, centre + 125. * g))
            };
            let deep = survey(Province::Fjords).filter(|h| *h < -80.).count();
            let high = survey(Province::Fjords).fold(f32::MIN, f32::max);
            assert!(deep > 150 && high > 1000., "seed {seed}: {deep} {high}");
            // Every channel knot inside the loch is afloat on any seed.
            let (centre, ..) = Province::Fjords.span();
            for &[x, z, _] in REACH.iter().chain(&NARROWS).chain(&ARM) {
                let k = vec2(x, z);
                if k.length() < 3000. {
                    let h = bed(r, Province::Fjords, centre + unwarp(r, k));
                    assert!(h < -80., "seed {seed}: knot {k:?} at {h}");
                }
            }
            let total = (81 * 81) as f32;
            let shelf = survey(Province::Islands)
                .filter(|h| (-32. ..-0.5).contains(h))
                .count() as f32;
            let land = survey(Province::Islands).filter(|h| *h > 1.).count() as f32;
            let peak = survey(Province::Islands).fold(f32::MIN, f32::max);
            assert!(
                shelf > 0.04 * total && land < 0.3 * total && land > 0.02 * total && peak > 500.,
                "seed {seed}: shelf {shelf} land {land} peak {peak}"
            );
        }
    }

    #[test]
    fn the_slot_stays_flooded_and_walled_from_the_join_to_its_last_bend() {
        let (centre, ..) = Province::Labyrinth.span();
        for seed in [0, 1, 47, u32::MAX] {
            let r = Range::new(seed);
            for i in 0..=130 {
                let x = -800. + 25. * i as f32;
                let (z, dz) = meander(x);
                let thread = vec2(x, z);
                let h = bed(r, Province::Labyrinth, centre + thread);
                assert!(h < -8., "seed {seed}: dry thread at {x}: {h}");
                if (x - POOL).abs() < 450. {
                    continue;
                }
                let normal = vec2(-dz, 1.).normalize();
                for side in [-1., 1.] {
                    let wall = [90., 130., 170.]
                        .map(|d| bed(r, Province::Labyrinth, centre + thread + side * d * normal))
                        .into_iter()
                        .fold(f32::MIN, f32::max);
                    assert!(wall > 80., "seed {seed}: open bank at {x}: {wall}");
                }
            }
        }
    }
}
