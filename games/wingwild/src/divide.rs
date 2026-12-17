//! The Divide: province-scale relief beyond the Stair. Slow fields choose
//! uplift, rock character and massif envelopes before any surface noise;
//! spines, valleys and cols are level sets of seeded noise, so no bearing
//! or spacing repeats. Below the glacier's running water, sea level
//! fills the lochs and lake chains. Two seeded landmarks stand over
//! the noise: the Needles, a horseshoe of aretes round a tarn on the great
//! range, and behind them a glacial trough hung with side valleys.
use super::{Range, Surface, WIND};
use crate::drainage::incision::{Catchment, beds};
use glam::{FloatExt, Vec2, vec2};

#[path = "glacial.rs"]
mod glacial;

fn warp(r: Range, p: Vec2) -> Vec2 {
    vec2(r.noise(p * 0.00023 + 31.7), r.noise(p * 0.00023 - 58.3)) - 0.5
}

fn bend(r: Range, a: f32) -> f32 {
    1100. * (2. * r.noise(vec2(a * 0.00022, 63.1)) - 1.)
}

fn hill(t: f32) -> f32 {
    (1. - t * t).max(0.).powi(2)
}

/// Range axis and tilt, then the landmarks in warped space: the trough's
/// centre and strike, and the middle of the Needles' tarn.
type Sites = (f32, f32, Vec2, Vec2, Vec2);

fn sites(r: &Range) -> Sites {
    thread_local! {
        static LAST: std::cell::Cell<Option<(u32, Sites)>> = const { std::cell::Cell::new(None) };
    }
    LAST.try_with(|slot| {
        if let Some((seed, sites)) = slot.get()
            && seed == r.seed
        {
            return sites;
        }
        let sites = survey(r);
        slot.set(Some((r.seed, sites)));
        sites
    })
    .unwrap_or_else(|_| survey(r))
}

fn survey(r: &Range) -> Sites {
    let n = |k: f32| r.scatter(vec2(977., k));
    let axis = -(12500. + 3500. * n(1.));
    let tilt = 0.5 * (n(2.) - 0.5);
    let strike = Vec2::from_angle(tilt + 0.5 * (n(7.) - 0.5));
    // West of the gap, clear of the coast; the Needles further west still.
    let x = -165. + 4200. * (n(3.) - 0.5) - 2500. - 3000. * n(5.);
    let trough = vec2(x, axis + tilt * x - 9500. - 2500. * n(6.));
    let x = x - 5200. - 2500. * n(9.);
    (axis, tilt, trough, strike, vec2(x, axis + tilt * x - 1800.))
}

fn mouth(strike: Vec2) -> Vec2 {
    (0.6 * strike - strike.perp()).normalize()
}

pub(crate) fn bed(r: Range, p: Vec2) -> f32 {
    r.divide_surface(p).bed
}

impl Range {
    pub(crate) fn divide_surface(self, p: Vec2) -> Surface {
        surface(self, p)
    }
}

// A folded cordillera behind the watershed. Each spine has a steep
// scarp, a longer dip slope and transverse valleys that widen downhill.
// The same warped coordinates drive cols and the ribs below them, so a
// distant notch actually leads into a ravine when flown up close.
fn cordillera(r: Range, q: Vec2, tilt: f32) -> f32 {
    let along = q.y + tilt * q.x;
    let across = -q.x + tilt * q.y;
    let belt = |offset: f32, width: f32, phase: f32| {
        let bend = r.noise(vec2(along * 0.00013, phase));
        let flank = (across - offset) / width + (bend - 0.5) * 0.83;
        let fall = flank.max(-1.85 * flank);
        if fall >= 1. {
            return 0.;
        }
        let run = along + 0.32 * flank * width + 550. * bend;
        let fold = r.noise(vec2(run * 0.00044, phase + 11.));
        let ribs = r.noise(vec2(run * 0.00135, phase + flank * 0.62));
        let crown = 0.58 + 0.42 * r.noise(vec2(along * 0.000087, phase - 2.));
        // Headward erosion attacks the same weak beds from both sides.
        // Keep one crossing through the crest; farther down, each side
        // has its own branch lengths and runoff bends across the dip.
        let span = 1280. + 0.146 * width;
        let stream = Catchment::new(
            run / span + 0.51 * fold + 0.082 * ribs,
            -fall * width / span,
        );
        let ice = stream.scoop(-fall * width / span, -0.41 + 0.28 * fold);
        let breach = (0.72 * stream.cut).max(ice * (0.49 + 0.29 * fold));
        let keel = 0.57 + 0.49 * stream.side + 0.28 * (2. * ribs - 1.).abs();
        let taper = (1. - fall).powi(2);
        crown * taper * keel * (1. - breach)
    };
    (1850. * belt(9200., 5800., 53.2))
        .max(2960. * belt(22800., 11900., 9.4))
        .max(4100. * belt(43900., 15800., 72.6))
}

// The deeper western half of the rift keeps its scarp; the eastern half
// comes down a train of overlapping dip slopes. Ice polished the floors
// of the hanging valleys, but not the serrated arêtes between them.
fn rift(r: Range, p: Vec2, off: f32, t: f32, rock: f32, gap: f32) -> f32 {
    let x = off.abs();
    let hand = off.signum();
    let tilt = hand * 0.29 - 0.12;
    let fabric = vec2(t + tilt * x, x - tilt * t);
    let fold = r.noise(fabric * vec2(0.00034, 0.00018) + 37.8);
    let joint = r.noise(fabric * vec2(0.0018, 0.00061) - 17.1);
    let scale = if off < 0. { 1460. } else { 1190. };
    let warp = 302. * (fold - 0.5) + 99. * (joint - 0.5) + 0.32 * rock;
    let up = x - 368. + 0.72 * warp;
    let strike = (fabric.x + 1.42 * warp + hand * 219.) / scale;
    let stream = Catchment::new(strike, up / scale);
    let head = 0.63 + 0.39 * fold;
    let ice = stream.scoop(up / scale, head);
    // Ice retreated through a harder bed. The old side valley now ends
    // abruptly in a step; only its much narrower gully reaches the floor.
    let lip = up.smoothstep(176., 438.);
    let grade = (up * 0.189).max(0.) + 207. * lip;
    let trench = (0.65 - 0.32 * lip) * stream.cut;
    let retreat = 312. * ice + 167. * (1. - joint);
    let front = up - retreat;
    let talus = (0.62 * up).clamp(0., 271.);
    let slip = front.smoothstep(142., 231.) * 153. + front.smoothstep(291., 462.) * 329.;
    let slab = (front - 457.).max(0.) * (0.41 - 0.14 * hand);
    let crest = 1340. + 330. * fold + warp - 175. * hand;
    let back = up - crest;
    let fin = (1. - (back / 814.).max(-back / 634.)).max(0.);
    let tooth = (1. - 1.4 * (joint - 0.54).abs()).max(0.);
    let horn = fin * (102. + 476. * tooth) * (0.29 + 1.42 * stream.side);
    let mass = 0.67 + 0.52 * fold + 0.16 * gap;
    let wall = (talus + slip + slab + horn) * mass;
    let slope = wall.lerp(wall.min(grade), ice);
    let ridge = slope * (1. - trench);
    let exposed = front.smoothstep(74., 380.) * (1. - ice * 0.86);
    let dip = 0.27 * p.x + 0.19 * p.y + 39. * joint;
    let layers = beds(ridge, dip, 68.);
    let relief = ridge + exposed * (0.74 * rock + layers * 0.79 + 83. * joint);
    // The far side runs out on a dip slope, rather than a second scarp.
    relief.max(0.) * (1. - back.smoothstep(0., 1440.))
}

fn surface(r: Range, p: Vec2) -> Surface {
    let n = |k: f32| r.scatter(vec2(977., k));
    let (axis, tilt, trough, strike, needle) = sites(&r);
    // One slow warp bends every larger structure, the great range included.
    let w = warp(r, p);
    let q = p + 1700. * w;
    // Provinces: drowned lowland to high country, tableland to alpine.
    let uplift = r.noise(q * 0.000_061 + 7.3).smoothstep(0.2, 0.8);
    let alpine = r.noise(q * 0.000_073 - 19.1).smoothstep(0.3, 0.7);
    let mass = r.noise(q * 0.00011 + 44.6).smoothstep(0.28, 0.78);
    // The great range stands north of the pass. Its crest rises and
    // founders along strike, and wanders with the spine field below.
    let d = q.y - axis - tilt * q.x;
    let range = hill(d / 4600.);
    let crest = 0.5 + 0.5 * r.noise(vec2(q.x * 0.00021, 91.5));
    let env = (mass + range * (0.35 + 0.75 * crest)).min(1.4);
    // Massif spines follow the mid contour of one field. The second sample
    // tells which flank faces the wind: that one breaks off in cliffs,
    // while the lee runs out long.
    let at = q * 0.00016 + 12.9;
    let s = r.noise(at);
    let grade = r.noise(at + WIND.normalize() * 0.05) - s;
    let lee = ((s - 0.5).signum() * grade * 60.).clamp(-1., 1.);
    let ridge = 1. - (2. * s - 1.).abs().powf(1. + 0.3 * lee);
    let mesa = 0.55 * ridge.smoothstep(0.3, 0.62) + 0.1 * ridge;
    let shape = mesa + (ridge * ridge - mesa) * alpine;
    let knife = (1. - (d + 1500. * (s - 0.5)).abs() / 1700.).max(0.);
    let low = -28. + 290. * uplift + 170. * range;
    let mut h = low + 680. * env * shape + 420. * crest * knife * knife;
    // The Needles: one knife edge rings a tarn and opens north to the
    // trough. Everything is read off the bearing from the tarn, so cols,
    // towers and spurs fall where the seed puts them and nothing repeats.
    let mut wild = 0_f32;
    let v = q - needle;
    let rad = v.length();
    if rad < 6800. {
        let u = v / rad.max(1.);
        let rim = (2300. + 700. * n(10.)) * (0.78 + 0.44 * r.noise(u * 1.1 + 81.3));
        let wall = 1. - u.dot(mouth(strike)).smoothstep(0.62, 0.93);
        let col = (2. * r.noise(u * 1.7 - 37.9) - 1.)
            .abs()
            .smoothstep(0., 0.55);
        let spur = 1. - (2. * r.noise(u * 3.3 + 15.4) - 1.).abs();
        let tower = r.noise(u * 5. + 66.2).smoothstep(0.45, 0.85);
        // Headwall inside; outside, spurs run long and gullies short, and
        // the windward side is the steeper.
        let e = rad - rim;
        let run = (1300. + 2600. * spur * spur) * (1. + 0.3 * u.dot(WIND.normalize()));
        let tent = (1. - (e / run).max(-e / 950.)).max(0.);
        let tarn = -40. + 230. * (rad / rim).min(1.5).powi(2) * (0.35 + 0.65 * wall);
        let mut top = (1190. + 285. * n(11.)) * (0.54 + 0.46 * col) * tent.powf(1.5)
            + 279. * tower * tent.powi(3);
        if rad > 810. && wall > 0. {
            // Sixteen former glaciers radiated out of the summit ice.
            // A full turn advances the feeder phase by exactly six turns,
            // so the branch network joins across the atan2 cut as well.
            let angle = v.y.atan2(v.x) * (16. / std::f32::consts::TAU);
            let joint = r.noise(q * 0.0017 + 53.7);
            let strike = angle + 0.47 * spur + 0.093 * joint + e * 0.00013;
            let up = -e.abs() / 1110.;
            let valley = Catchment::new(strike, up);
            let scoop = valley.scoop(up, -0.54 + 0.13 * col);
            let keel = (valley.side * 2.).powi(2);
            let fang = (1. - (e + 91. * (joint - 0.5)).abs() / 424.).max(0.);
            let horn = (276. + 235. * joint) * fang * (0.24 + 0.76 * keel);
            let gouge = (0.63 * scoop).max(0.37 * valley.cut);
            let crest = (top + horn) * (1. - gouge);
            let scree = 0.64 * (e + 1410.).clamp(0., 590.) * (1. - e.smoothstep(0., 950.));
            let rib = scree * (0.29 + 0.71 * keel) * (1. - valley.cut);
            let flake = beds(crest, q.x * 0.36 - q.y * 0.27 + joint * 47., 75.);
            let slab = crest + flake * 0.66 * tent;
            top = top.lerp(slab.max(rib), rad.smoothstep(810., 1550.));
        }
        let m = (1. - rad.smoothstep(5000., 6800.))
            * (1. - 0.75 * wall * (1. - tent).powi(3) * rad.smoothstep(770., 1880.));
        h += (tarn + wall * top - h) * m;
        wild = m;
    }
    // The trough: a drowned flat floor between parabolic walls. Side
    // valleys hang part way up; the spurs between them end in aretes.
    let v = q - trough;
    let (a, c) = (v.dot(strike), strike.perp_dot(v));
    if a.abs() < 8500. && c.abs() < 5800. {
        let c = c + bend(r, a);
        let x = c.abs();
        let wall = 1. - (1. - ((x - 500.) / 1500.).clamp(0., 1.)).powf(2.5);
        let joint = r.noise(vec2(a * 0.00062, 27.3 + 40. * c.signum() + 0.00019 * x));
        let up = (x - 500.) / 1780.;
        let valley = Catchment::new(a / 1720. + 0.38 * joint + 0.14 * up, up);
        let ice = valley.scoop(up, 0.69 + 0.48 * joint);
        let hang = 0.31 + 0.27 * up;
        let side = (wall - (wall - hang).max(0.) * ice) * (1. - 0.39 * valley.cut);
        let tooth = (1. - (x - 2080. - 521. * joint).abs() / 1320.).max(0.);
        let arete = 719. * valley.side * tooth * (0.78 + 0.69 * joint);
        let end = a / 8000.;
        let m = (1. - x.smoothstep(2800., 4600.)) * (1. - a.abs().smoothstep(6000., 8500.));
        h += (-45. + 330. * end * end + (850. + 300. * n(8.)) * side + arete - h) * m;
        wild = wild.max(m);
    }
    // Trunk valleys cross the grain and drown where the country is low.
    // Inside a massif they hang as open saddles; gullies notch the crests.
    let floor = low - 45.;
    let trunk = (2. * r.noise(q * 0.00019 - 73.4) - 1.).abs();
    let gully = (2. * r.noise(q * 0.00052 + 5.9) - 1.).abs();
    // The landmarks keep their own floors: only gullies cut them.
    let cut = ((0.85 - 0.4 * env.min(1.)) * (1. - trunk.smoothstep(0.03, 0.34)) * (1. - wild))
        .max(0.28 * (1. - gully.smoothstep(0., 0.4)));
    h -= (h - floor).max(0.) * cut;
    // Rock breaks up with height above the valley floor; tablelands and
    // basins keep quiet ground.
    let rug = (0.16 + 0.84 * ((h - floor) / 520.).clamp(0., 1.)) * (0.45 + 0.55 * alpine.max(wild));
    let mut uv = p * 0.0013 + 3.3;
    let mut rock = 0.;
    let mut rough = 0.5;
    for (i, amp) in [150., 69., 32., 15., 7.].into_iter().enumerate() {
        let v = r.noise(uv);
        if i == 0 {
            rough = v;
        }
        rock += amp * (0.55 - (2. * v - 1.).abs());
        uv = vec2(1.7 * uv.x + 1.2 * uv.y, 1.7 * uv.y - 1.2 * uv.x);
    }
    h += rug * rock;
    // Keep the lake chain and the two surveyed glacial basins intact.
    let west = (-p.x).smoothstep(3200., 6700.) * (1. - wild);
    if west > 0. {
        let rise = west * cordillera(r, q, tilt);
        // Temper uplift towards the regional ceiling, retaining sharp
        // ridge profiles rather than clipping every high point to a plane.
        let room = (2220. - h).max(1.);
        h += room * (rise / room).tanh() + rock * rise.smoothstep(120., 900.) * 0.45;
    }
    // The onward trough takes over the Stair's northern sill at its own
    // level, falls to a chain of lakes, then climbs to the one low gap in
    // the range. It dies out in the country behind.
    let t = -2300. - p.y;
    if t > -300. {
        let reach = t.smoothstep(200., 3000.);
        let gap = 1. - d.abs().smoothstep(300., 4600.);
        let centre = -165.
            + 4200. * (n(3.) - 0.5) * t.smoothstep(0., -2300. - axis)
            + 1200. * w.x * t.smoothstep(300., 2600.);
        let inner = 170. + 260. * reach - 200. * gap;
        let outer = inner + 430. + 650. * reach - 300. * gap;
        let off = p.x - centre;
        let weight = (1. - off.abs().smoothstep(inner, outer))
            * t.smoothstep(-300., 0.)
            * d.smoothstep(-5500., -2500.);
        if weight > 0. {
            let lakes = 140. - 162. * t.smoothstep(200., 3200.)
                + 60. * (rough - 0.5) * t.smoothstep(1500., 3200.);
            let saddle = 322. + 140. * n(4.);
            // Raised outwash terraces flank a drowned meander. Leave the
            // saddle and the low lochs on their old profiles.
            let creek = (off - 191. * (rough - 0.5)).abs();
            let tread = 27. * creek.smoothstep(36., 119.) + 19. * creek.smoothstep(153., 191.);
            let gravel = (tread + 0.061 * creek)
                * t.smoothstep(4160., 5830.)
                * (1. - gap.smoothstep(0.15, 0.66));
            h += (lakes + saddle * gap + 0.12 * rock + gravel - h) * weight;
        }
        // Expose the high block behind the Stair as well as along Amber.
        // Keep a broad sight line up the floor; the fault turns under
        // the great range and terminates before the drowned trough.
        let apron = off.abs().smoothstep(inner - 22., inner + 310.)
            * (1. - off.abs().smoothstep(2480., 3690.))
            * t.smoothstep(-270., 557.)
            * d.smoothstep(-3700., -850.)
            * (1. - wild);
        if apron > 0. {
            let rise = rift(r, p, off, t, rock, gap);
            let fault = 84. + 217. * gap + rise;
            h += (fault - h).max(0.) * apron;
        }
    }
    // Compress just the highest summits, leaving passes at true elevation.
    if h > 1930. {
        let excess = h - 1930.;
        h = 1930. + excess / (1. + excess / 349.);
    }
    let mut s = glacial::surface(r, p, trough, strike, h);
    // The outlet owns the east. Come down to its coastal hills.
    s.bed += (38. - 0.9 * s.bed) * p.x.smoothstep(700., 2350.);
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn divide_is_bounded_pure_unbroken_and_meets_the_pass() {
        for seed in [0, 1, 47, u32::MAX] {
            let r = Range::highlands(seed);
            for i in 0..4000 {
                let k = i as f32;
                let p = (vec2(r.scatter(vec2(k, 1.)), r.scatter(vec2(k, 2.))) - 0.5) * 90_000.;
                let h = r.base_bed(p);
                assert!((-150. ..2300.).contains(&h), "seed {seed} {p:?}: {h}");
                assert_eq!(h.to_bits(), r.base_bed(p).to_bits());
                let next = r.base_bed(p + vec2(1.5, -1.5));
                assert!((next - h).abs() < 45., "seed {seed} tears at {p:?}");
            }
            // The trough arrives at the level the Stair leaves its sill.
            let mouth = r.base_bed(vec2(-165., -2400.));
            assert!((80. ..210.).contains(&mouth), "seed {seed}: {mouth}");
        }
    }

    #[test]
    fn needles_and_trough_stand_high_over_their_own_water() {
        for seed in [0, 1, 47, u32::MAX] {
            let r = Range::highlands(seed);
            let (.., trough, _, needle) = sites(&r);
            for (site, relief) in [(needle, 600.), (trough, 500.)] {
                let (mut lo, mut hi) = (f32::MAX, f32::MIN);
                for i in 0..31 * 31 {
                    let g = vec2((i % 31) as f32, (i / 31) as f32) - 15.;
                    let h = r.base_bed(site + 300. * g);
                    (lo, hi) = (lo.min(h), hi.max(h));
                }
                assert!(
                    lo < 0. && hi - lo > relief,
                    "seed {seed} {site:?}: {lo}..{hi}"
                );
            }
        }
    }
}
