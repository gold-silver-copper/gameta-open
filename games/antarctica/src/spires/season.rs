//! Field notes refer to features, never camera stations. The launch is a
//! drop-off; a valid exposure is a relationship between two sight lines.
use super::{EARTH, Point, START, scale_at};
use crate::sky;
use crate::terrain::Land;
use crate::walker::FOOTING;
use glam::{DVec2, dvec2};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Study {
    Spires,
    Organ,
    Transit,
}

pub struct Brief {
    pub title: &'static str,
    pub region: &'static str,
    pub launch: DVec2,
    pub departure: f64,
    // Half the plate width at unit depth. The portrait of the two pipes
    // and the disc above the strait call for longer lenses.
    pub lens: f64,
    pub headroom: f64,
    pub opening: f64,
    pub tolerance: f64,
    pub(super) subjects: Pair<DVec2>,
}

impl Study {
    pub const ALL: [Self; 3] = [Self::Spires, Self::Organ, Self::Transit];

    pub fn brief(self) -> Brief {
        match self {
            // The visible crowns on REMA 34_51. The western massif's
            // absolute high point is farther back, behind a shoulder.
            Self::Spires => Brief {
                title: "Twin Spires",
                region: "Kestrel",
                launch: START,
                departure: sky::unix_of(1964, 12, 9, 18, 0),
                lens: 1.,
                headroom: 7.,
                opening: 66.,
                tolerance: 2.,
                subjects: Pair::Rocks([START + dvec2(-944., -112.), START + dvec2(-1136., 1240.)]),
            },
            // Two ribs of snow, near and far, REMA 19_33.
            Self::Organ => Brief {
                title: "Ice Organ",
                region: "Sentinel Range",
                launch: dvec2(-1_284_541., 107_224.),
                departure: sky::unix_of(1964, 12, 27, 13, 0),
                lens: 0.58,
                headroom: 2.,
                opening: 0.,
                tolerance: 0.7,
                subjects: Pair::Rocks([dvec2(-1_283_968., 107_296.), dvec2(-1_283_392., 107_520.)]),
            },
            // The left tooth across open water, REMA 07_44.
            Self::Transit => Brief {
                title: "Sun Bridge",
                region: "Palmer Archipelago",
                launch: dvec2(-2_477_559., 1_258_444.),
                departure: sky::unix_of(1964, 3, 20, 11, 30),
                lens: 0.42,
                headroom: 2.5,
                opening: 0.,
                tolerance: 0.9,
                subjects: Pair::Sun(dvec2(-2_477_248., 1_261_408.)),
            },
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Pair<P = Point> {
    Rocks([P; 2]),
    Sun(P),
}

impl<P> Pair<P> {
    // The same sights from survey notes to the measured crowns. Only
    // terrestrial landmarks need a height lookup and an occlusion test.
    pub(super) fn map<T>(self, mut f: impl FnMut(P) -> T) -> Pair<T> {
        match self {
            Self::Rocks(pair) => Pair::Rocks(pair.map(f)),
            Self::Sun(a) => Pair::Sun(f(a)),
        }
    }
}

#[derive(Debug, PartialEq)]
pub(super) enum Station {
    Ridge,
    Inland,
    Clear(Pair),
}

// Line on the film below the horizon, in degrees of depression.
pub(super) const DIP: f64 = 4.;
pub(super) const MIN_RISE: f64 = 1.3;
pub(super) const FAR_SHORE: i32 = 10_280;

impl Pair {
    // The water must reach the lower wire under the tooth. Intersect
    // that ray with sea level, accounting for the bend of the Earth,
    // and check for intervening snow. A coastline, not a target radius.
    pub(super) fn reflection(self, eye: Point, land: &mut impl Land) -> bool {
        let Self::Sun(peak) = self else {
            return false;
        };
        let slope = DIP.to_radians().tan();
        let range = 2. * eye.height / (slope + (slope * slope - 2. * eye.height / EARTH).sqrt());
        let k = scale_at(eye.at.x, eye.at.y);
        if !(0.0..peak.at.distance(eye.at) * k).contains(&range) {
            return false;
        }
        let along = (peak.at - eye.at).normalize() / k;
        let mut sample = |d: f64| {
            let p = eye.at + along * d;
            land.ground(p.x, p.y, FOOTING)
        };
        if !sample(range).sea {
            return false;
        }
        let mut d = f64::from(FOOTING);
        while d < range {
            let g = sample(d);
            if !g.sea && eye.above(f64::from(g.h), d) > -d * slope {
                return false;
            }
            d += f64::from(FOOTING);
        }
        true
    }

    pub(super) fn station(self, eye: Point, land: &mut impl Land) -> Station {
        if matches!(self, Self::Sun(_)) && !self.reflection(eye, land) {
            return Station::Inland;
        }
        match self.map(|peak| eye.silhouette(peak, land)) {
            Pair::Rocks([Some(a), Some(b)]) => Station::Clear(Pair::Rocks([a, b])),
            Pair::Sun(Some(a)) => Station::Clear(Pair::Sun(a)),
            _ => Station::Ridge,
        }
    }
}

// Planting freezes the foreground, not the sky. This is the disc used by
// the current reading, including a change of time with the tripod down.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Disc {
    pub eye: Point,
    pub azimuth: f64,
    pub altitude: f64,
}

impl Disc {
    pub(super) fn at(eye: Point, time: f64) -> Self {
        let (lat, lon) = antarctica::tiles::proj::to_geo(eye.at.x, eye.at.y);
        let sun = sky::sun(time, lat, lon);
        // Grid north differs from true north by longitude.
        Self {
            eye,
            azimuth: (lon + sun.azimuth).to_radians(),
            altitude: sun.elevation.to_radians(),
        }
    }

    pub(super) fn ray(self) -> (DVec2, f64, f64) {
        let (s, c) = self.altitude.sin_cos();
        (c * super::heading(self.azimuth), s, 0.)
    }

    // The line to the tooth stops there; the sun's goes on behind it.
    // Sample the lower limb of the drawn half-degree-radius disc at
    // three points, not the entire interval the clock could sweep out.
    pub(super) fn clear(self, land: &mut impl Land) -> bool {
        let k = scale_at(self.eye.at.x, self.eye.at.y);
        let radius = 0.5_f64.to_radians();
        [-1., 0., 1.].into_iter().all(|side| {
            let angle = side * std::f64::consts::FRAC_PI_3;
            let offset = radius * angle.sin() / self.altitude.cos().max(0.01);
            let slope = (self.altitude - radius * angle.cos()).tan();
            let dir = super::heading(self.azimuth + offset) / k;
            (8..FAR_SHORE).step_by(16).all(|d| {
                let d = f64::from(d);
                let p = self.eye.at + dir * d;
                self.eye.above(f64::from(land.ground(p.x, p.y, 16.).h), d) < slope * d
            })
        })
    }
}
