//! Where ships and wires run on the map: the lines between ports, bent by hand
//! round the land. For the eye only; the simulation counts in sea miles.

use crate::sim::atlas::{Medium, Place, atlas};
use engine::geo::proj::{geo_dir, geo_latlon};
use glam::DVec3;
use std::collections::BTreeMap;
use std::sync::OnceLock;

pub type Point = (f64, f64);

/// Points a line passes, from the first port to the second.
const BENDS: &[(&str, &str, &[Point])] = &[
    (
        "London",
        "Brest",
        &[(50.3, -1.6), (49.2, -5.6), (48.35, -5.2)],
    ),
    (
        "London",
        "Wilhelmshaven",
        &[
            (50.4, -0.6),
            (50.55, 0.4),
            (51.0, 1.5),
            (52.6, 3.2),
            (53.9, 6.6),
            (53.9, 7.9),
        ],
    ),
    (
        "London",
        "Gibraltar",
        &[
            (49.6, -4.0),
            (48.5, -6.4),
            (43.6, -10.0),
            (37.0, -9.6),
            (35.95, -6.4),
        ],
    ),
    ("London", "Horta", &[(49.6, -4.5)]),
    ("London", "Halifax", &[(49.6, -5.5), (46.0, -45.0)]),
    (
        "London",
        "St Vincent",
        &[(49.6, -4.5), (48.4, -6.8), (43.5, -10.8), (28.5, -19.0)],
    ),
    (
        "Wilhelmshaven",
        "St Petersburg",
        &[
            (53.9, 8.0),
            (54.1, 8.8),
            (54.45, 10.4),
            (54.5, 12.3),
            (55.0, 14.4),
            (56.0, 17.5),
            (58.8, 21.2),
            (59.6, 23.3),
        ],
    ),
    (
        "Wilhelmshaven",
        "Horta",
        &[
            (53.9, 7.9),
            (53.9, 6.6),
            (52.6, 3.2),
            (51.0, 1.5),
            (50.4, 0.0),
            (49.7, -4.0),
        ],
    ),
    (
        "Wilhelmshaven",
        "Brest",
        &[
            (53.9, 7.9),
            (53.9, 6.6),
            (52.6, 3.2),
            (51.0, 1.5),
            (50.4, 0.0),
            (49.8, -3.5),
            (49.0, -5.6),
        ],
    ),
    (
        "Brest",
        "Gibraltar",
        &[(48.0, -5.6), (43.6, -9.9), (37.0, -9.6), (35.95, -6.4)],
    ),
    (
        "Brest",
        "Tangier",
        &[(48.0, -5.6), (43.6, -10.0), (37.0, -9.7)],
    ),
    (
        "Brest",
        "Dakar",
        &[(48.0, -5.8), (43.5, -10.4), (28.5, -18.6), (15.2, -18.4)],
    ),
    (
        "Brest",
        "New York",
        &[(47.5, -8.0), (41.5, -50.0), (40.3, -70.0)],
    ),
    (
        "Gibraltar",
        "Toulon",
        &[(36.3, -2.0), (38.6, 0.9), (41.3, 4.3)],
    ),
    (
        "Gibraltar",
        "Malta",
        &[(36.5, -2.0), (37.7, 8.0), (37.6, 10.8), (36.4, 13.4)],
    ),
    ("Gibraltar", "St Vincent", &[(35.9, -6.5), (28.5, -18.8)]),
    ("Gibraltar", "Horta", &[(35.9, -6.5), (36.6, -9.8)]),
    (
        "Tangier",
        "Dakar",
        &[(35.85, -6.8), (28.5, -18.2), (15.2, -18.4)],
    ),
    (
        "Tangier",
        "Toulon",
        &[(35.95, -5.2), (36.3, -2.0), (38.6, 0.9), (41.3, 4.3)],
    ),
    (
        "Toulon",
        "Malta",
        &[(41.0, 7.4), (38.3, 7.9), (37.6, 10.8), (36.4, 13.4)],
    ),
    (
        "Toulon",
        "Canea",
        &[
            (41.0, 7.4),
            (38.3, 7.9),
            (37.6, 10.8),
            (36.4, 13.4),
            (35.9, 22.6),
        ],
    ),
    ("Malta", "Canea", &[(35.9, 22.6)]),
    (
        "Canea",
        "Suez",
        &[(35.75, 23.3), (35.1, 23.2), (34.6, 24.8)],
    ),
    (
        "Suez",
        "Aden",
        &[
            (30.0, 32.56),
            (28.2, 33.3),
            (27.3, 34.2),
            (20.0, 38.6),
            (14.0, 42.4),
            (12.6, 43.4),
        ],
    ),
    (
        "Suez",
        "Djibouti",
        &[
            (30.0, 32.56),
            (28.2, 33.3),
            (27.3, 34.2),
            (20.0, 38.6),
            (14.0, 42.4),
            (12.6, 43.4),
        ],
    ),
    (
        "Aden",
        "Muscat",
        &[(12.6, 46.0), (15.4, 53.0), (20.2, 59.4), (22.6, 60.1)],
    ),
    ("Aden", "Bombay", &[(12.6, 46.0), (15.0, 54.0)]),
    (
        "Aden",
        "Colombo",
        &[(12.6, 46.0), (13.4, 52.0), (7.0, 78.0)],
    ),
    (
        "Aden",
        "Zanzibar",
        &[
            (12.4, 45.5),
            (12.3, 51.3),
            (10.3, 51.8),
            (2.0, 47.0),
            (-4.0, 41.0),
        ],
    ),
    (
        "Djibouti",
        "Diego Suarez",
        &[(11.8, 43.8), (12.3, 51.3), (10.3, 51.8), (-8.0, 50.5)],
    ),
    (
        "Djibouti",
        "Muscat",
        &[
            (11.8, 43.8),
            (12.6, 46.0),
            (15.4, 53.0),
            (20.2, 59.4),
            (22.6, 60.1),
        ],
    ),
    (
        "Muscat",
        "Kuwait",
        &[
            (24.6, 57.4),
            (26.1, 56.9),
            (26.5, 56.3),
            (25.9, 54.6),
            (28.3, 50.2),
        ],
    ),
    (
        "Bombay",
        "Colombo",
        &[(15.0, 73.0), (8.2, 76.6), (7.4, 77.8)],
    ),
    ("Colombo", "Sabang", &[(5.7, 80.5)]),
    (
        "Colombo",
        "Singapore",
        &[
            (5.7, 80.5),
            (6.2, 95.0),
            (3.6, 99.8),
            (2.2, 101.7),
            (1.15, 103.4),
        ],
    ),
    (
        "Sabang",
        "Singapore",
        &[(5.9, 96.5), (3.6, 99.8), (2.2, 101.7), (1.15, 103.4)],
    ),
    ("Singapore", "Saigon", &[(1.35, 104.4)]),
    (
        "Singapore",
        "Bangkok",
        &[(1.35, 104.5), (6.0, 103.7), (9.0, 101.5)],
    ),
    (
        "Singapore",
        "Batavia",
        &[(1.1, 104.6), (-1.2, 106.5), (-2.9, 107.1)],
    ),
    ("Singapore", "Hong Kong", &[(1.35, 104.5), (8.0, 110.0)]),
    ("Batavia", "Fremantle", &[(-5.9, 105.9), (-6.9, 104.8)]),
    (
        "Batavia",
        "Herbertshöhe",
        &[
            (-5.6, 110.0),
            (-7.2, 118.0),
            (-7.4, 125.5),
            (-9.5, 134.0),
            (-10.6, 141.6),
            (-11.6, 145.5),
            (-11.2, 151.0),
            (-9.2, 154.2),
            (-5.2, 152.8),
            (-4.7, 152.55),
        ],
    ),
    (
        "Saigon",
        "Bangkok",
        &[(8.3, 106.0), (8.2, 104.4), (10.5, 101.8)],
    ),
    ("Saigon", "Hong Kong", &[(11.5, 109.6)]),
    ("Saigon", "Manila", &[(14.2, 119.9)]),
    (
        "Saigon",
        "Shanghai",
        &[
            (11.5, 109.6),
            (18.0, 111.6),
            (23.0, 117.8),
            (25.4, 120.0),
            (30.0, 123.0),
        ],
    ),
    ("Hong Kong", "Manila", &[(15.5, 119.4), (14.2, 120.2)]),
    (
        "Hong Kong",
        "Shanghai",
        &[(22.1, 114.9), (25.0, 119.9), (30.0, 123.0)],
    ),
    (
        "Manila",
        "Herbertshöhe",
        &[
            (13.7, 120.3),
            (12.9, 122.6),
            (12.6, 124.4),
            (5.0, 138.0),
            (-2.2, 149.0),
            (-3.6, 151.8),
        ],
    ),
    (
        "Manila",
        "Honolulu",
        &[(13.7, 120.3), (12.9, 122.6), (12.6, 124.4), (13.3, 144.6)],
    ),
    (
        "Shanghai",
        "Herbertshöhe",
        &[(31.0, 123.0), (9.6, 138.0), (-2.2, 149.0), (-3.6, 151.8)],
    ),
    ("Shanghai", "Tsingtao", &[(31.6, 122.4), (35.4, 121.3)]),
    ("Shanghai", "Nagasaki", &[(31.3, 122.6)]),
    (
        "Shanghai",
        "Masampo",
        &[(31.3, 122.6), (32.9, 127.0), (34.3, 128.5)],
    ),
    (
        "Tsingtao",
        "Port Arthur",
        &[(36.0, 121.2), (37.0, 122.9), (38.2, 122.0)],
    ),
    ("Tsingtao", "Chemulpo", &[(36.0, 121.2), (36.8, 124.2)]),
    ("Port Arthur", "Chemulpo", &[(37.6, 124.4)]),
    (
        "Chemulpo",
        "Masampo",
        &[(37.0, 125.8), (34.4, 125.5), (34.0, 127.3), (34.6, 128.6)],
    ),
    (
        "Masampo",
        "Nagasaki",
        &[(34.7, 128.8), (33.6, 128.8), (32.6, 129.4)],
    ),
    ("Masampo", "Vladivostok", &[(34.9, 129.3), (37.0, 130.0)]),
    (
        "Nagasaki",
        "Vladivostok",
        &[(33.3, 129.1), (34.5, 130.0), (37.0, 131.0)],
    ),
    ("Nagasaki", "Honolulu", &[(31.2, 129.8), (30.5, 131.2)]),
    (
        "Fremantle",
        "Sydney",
        &[
            (-34.6, 114.7),
            (-35.6, 117.5),
            (-39.4, 143.5),
            (-39.4, 147.0),
            (-37.6, 150.4),
        ],
    ),
    (
        "Sydney",
        "Herbertshöhe",
        &[
            (-28.0, 154.4),
            (-11.8, 154.6),
            (-6.5, 154.0),
            (-5.2, 152.8),
            (-4.7, 152.55),
        ],
    ),
    (
        "Herbertshöhe",
        "Vila",
        &[
            (-4.7, 152.55),
            (-5.2, 152.8),
            (-9.5, 157.0),
            (-12.5, 162.0),
            (-16.5, 167.0),
        ],
    ),
    (
        "Herbertshöhe",
        "Apia",
        &[
            (-4.7, 152.55),
            (-5.2, 152.8),
            (-5.0, 153.8),
            (-4.2, 156.0),
            (-10.0, 172.0),
        ],
    ),
    ("Vila", "Suva", &[(-18.6, 177.0), (-18.5, 178.4)]),
    ("Nouméa", "Vila", &[(-22.8, 167.2), (-20.0, 168.6)]),
    (
        "Valparaíso",
        "Punta Arenas",
        &[
            (-45.0, -76.5),
            (-52.6, -75.2),
            (-53.1, -73.7),
            (-53.7, -72.2),
            (-53.9, -71.2),
        ],
    ),
    ("Papeete", "Valparaíso", &[(-28.0, -110.0)]),
    ("Honolulu", "Vancouver", &[(48.5, -125.0), (48.35, -123.6)]),
    (
        "Vancouver",
        "Suva",
        &[(48.35, -123.6), (48.5, -125.0), (3.9, -159.4)],
    ),
    (
        "Vancouver",
        "Valparaíso",
        &[
            (48.35, -123.6),
            (48.5, -125.2),
            (40.0, -125.8),
            (33.0, -121.0),
            (22.0, -112.0),
            (5.0, -90.0),
            (-5.0, -83.0),
            (-15.0, -77.8),
            (-25.0, -72.5),
        ],
    ),
    (
        "Punta Arenas",
        "Stanley",
        &[
            (-52.9, -70.7),
            (-52.5, -69.5),
            (-52.4, -68.3),
            (-52.7, -60.0),
            (-51.9, -57.6),
        ],
    ),
    ("Stanley", "Montevideo", &[(-51.5, -57.5), (-35.4, -55.8)]),
    (
        "Montevideo",
        "Pernambuco",
        &[(-35.2, -54.5), (-23.6, -41.0), (-9.0, -34.4)],
    ),
    ("Montevideo", "Cape Town", &[(-35.2, -54.5)]),
    (
        "Pernambuco",
        "Port of Spain",
        &[(-5.0, -34.6), (5.0, -49.5), (10.9, -60.6)],
    ),
    ("Dakar", "Monrovia", &[(14.3, -17.8), (8.0, -14.2)]),
    ("Monrovia", "Duala", &[(4.0, -8.5), (3.6, 7.5)]),
    (
        "St Vincent",
        "Duala",
        &[(10.0, -19.5), (3.9, -8.5), (3.6, 7.5)],
    ),
    (
        "Duala",
        "Cape Town",
        &[
            (3.4, 9.4),
            (1.5, 8.6),
            (-1.0, 8.1),
            (-10.0, 11.6),
            (-20.0, 12.2),
            (-30.0, 15.6),
        ],
    ),
    (
        "Cape Town",
        "Lourenço Marques",
        &[(-35.0, 19.0), (-34.9, 22.5), (-33.4, 28.5), (-27.0, 33.4)],
    ),
    (
        "Lourenço Marques",
        "Diego Suarez",
        &[(-25.8, 33.3), (-24.0, 36.0), (-15.0, 43.5), (-11.8, 48.6)],
    ),
    (
        "Lourenço Marques",
        "Zanzibar",
        &[(-25.8, 33.3), (-24.0, 36.0), (-15.0, 41.4), (-10.0, 40.9)],
    ),
    (
        "Dar es Salaam",
        "Diego Suarez",
        &[(-10.0, 45.0), (-11.8, 48.6)],
    ),
    ("Diego Suarez", "Zanzibar", &[(-11.8, 48.6), (-10.0, 45.0)]),
    ("Halifax", "New York", &[(43.2, -65.8), (40.5, -69.6)]),
    (
        "Halifax",
        "Kingston",
        &[(32.4, -64.6), (21.6, -72.6), (20.0, -74.1), (18.0, -75.8)],
    ),
    ("New York", "Horta", &[(40.3, -70.0)]),
    ("New York", "Samaná", &[(40.0, -73.5), (20.0, -68.8)]),
    (
        "New York",
        "Kingston",
        &[(40.0, -73.5), (24.3, -74.0), (20.0, -74.1), (18.0, -75.8)],
    ),
    (
        "Kingston",
        "Samaná",
        &[(17.6, -76.2), (17.2, -71.6), (18.0, -68.2), (18.9, -68.2)],
    ),
    (
        "Kingston",
        "Port of Spain",
        &[(17.6, -76.2), (12.0, -63.0), (10.9, -61.9)],
    ),
    (
        "Samaná",
        "Fort-de-France",
        &[(19.2, -68.4), (18.9, -64.6), (17.2, -62.4), (15.0, -61.6)],
    ),
    (
        "Fort-de-France",
        "Port of Spain",
        &[(14.4, -61.5), (11.0, -61.9)],
    ),
    (
        "Port of Spain",
        "La Guaira",
        &[(10.9, -61.9), (11.3, -64.5)],
    ),
    (
        "London",
        "St Petersburg",
        &[
            (50.4, -0.6),
            (50.55, 0.4),
            (51.0, 1.5),
            (53.5, 4.0),
            (57.9, 9.8),
            (57.4, 11.4),
            (55.4, 12.7),
            (55.1, 14.4),
            (56.0, 17.5),
            (58.8, 21.2),
            (59.6, 23.3),
        ],
    ),
];

/// The great circle from `a` to `b`, `k` of the way.
fn between(a: Point, b: Point, k: f64) -> Point {
    let (ga, gb) = (
        DVec3::from_array(geo_dir(a.0, a.1)),
        DVec3::from_array(geo_dir(b.0, b.1)),
    );
    let angle = ga.angle_between(gb);
    if angle < 1e-6 {
        return a;
    }
    geo_latlon((ga * ((1.0 - k) * angle).sin() + gb * (k * angle).sin()) / angle.sin())
}

fn far(a: Point, b: Point) -> f64 {
    DVec3::from_array(geo_dir(a.0, a.1)).angle_between(DVec3::from_array(geo_dir(b.0, b.1)))
}

/// A line of points with the share of its length up to each.
pub struct Lane {
    pub points: Vec<(Point, f64)>,
}

impl Lane {
    fn new(corners: &[Point]) -> Lane {
        let mut points = Vec::new();
        let mut long = 0.0;
        for (a, b) in corners.iter().zip(corners.iter().skip(1)) {
            let d = far(*a, *b);
            let steps = (d / 0.045).ceil().max(1.0) as usize;
            for i in 0..steps {
                let k = i as f64 / steps as f64;
                points.push((between(*a, *b, k), long + d * k));
            }
            long += d;
        }
        if let Some(end) = corners.last() {
            points.push((*end, long));
        }
        for p in &mut points {
            p.1 /= long.max(1e-9);
        }
        Lane { points }
    }

    /// The place `k` of the way along.
    pub fn at(&self, k: f64) -> Point {
        let k = k.clamp(0.0, 1.0);
        for (a, b) in self.points.iter().zip(self.points.iter().skip(1)) {
            if k <= b.1 {
                return between(a.0, b.0, (k - a.1) / (b.1 - a.1).max(1e-9));
            }
        }
        self.points.last().map_or((0.0, 0.0), |p| p.0)
    }

    /// The stretch from `from` to `to` of its length.
    pub fn part(&self, from: f64, to: f64) -> Vec<Point> {
        let mut out = vec![self.at(from)];
        out.extend(
            self.points
                .iter()
                .filter(|p| p.1 > from && p.1 < to)
                .map(|p| p.0),
        );
        out.push(self.at(to));
        out
    }
}

pub fn spot(p: Place) -> Point {
    let s = atlas().site(p);
    (s.lat, s.lon)
}

type Lanes = BTreeMap<(Place, Place), Lane>;

fn lanes() -> &'static Lanes {
    static LANES: OnceLock<Lanes> = OnceLock::new();
    LANES.get_or_init(|| {
        let a = atlas();
        let mut out = Lanes::new();
        let pairs = a.seas.iter().map(|s| (s.a, s.b)).chain(
            a.lines
                .iter()
                .filter(|l| l.medium == Medium::Cable)
                .map(|l| (l.a, l.b)),
        );
        for (x, y) in pairs {
            let (nx, ny) = (a.site(x).name, a.site(y).name);
            let mut corners = vec![spot(x)];
            if let Some(b) = BENDS.iter().find(|b| (b.0, b.1) == (nx, ny)) {
                corners.extend(b.2);
            } else if let Some(b) = BENDS.iter().find(|b| (b.1, b.0) == (nx, ny)) {
                corners.extend(b.2.iter().rev());
            }
            corners.push(spot(y));
            out.entry((x, y)).or_insert_with(|| Lane::new(&corners));
        }
        out
    })
}

/// The stretch of the way from `a` to its neighbour `b` between `from` and
/// `to`, shares of it.
pub fn way(a: Place, b: Place, from: f64, to: f64) -> Vec<Point> {
    if let Some(l) = lanes().get(&(a, b)) {
        return l.part(from, to);
    }
    if let Some(l) = lanes().get(&(b, a)) {
        let mut v = l.part(1.0 - to, 1.0 - from);
        v.reverse();
        return v;
    }
    // Overland.
    let (p, q) = (spot(a), spot(b));
    (0..=8)
        .map(|i| between(p, q, from + (to - from) * f64::from(i) / 8.0))
        .collect()
}

/// The whole way from `a` to `b`.
pub fn whole(a: Place, b: Place) -> Vec<Point> {
    let all = |l: &Lane| l.points.iter().map(|p| p.0).collect::<Vec<_>>();
    if let Some(l) = lanes().get(&(a, b)) {
        all(l)
    } else if let Some(l) = lanes().get(&(b, a)) {
        let mut v = all(l);
        v.reverse();
        v
    } else {
        way(a, b, 0.0, 1.0)
    }
}

/// The place `k` of the way from `a` to `b`.
pub fn along(a: Place, b: Place, k: f64) -> Point {
    if let Some(l) = lanes().get(&(a, b)) {
        l.at(k)
    } else if let Some(l) = lanes().get(&(b, a)) {
        l.at(1.0 - k)
    } else {
        between(spot(a), spot(b), k)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use board::earth;

    #[test]
    fn every_bend_is_between_two_ports() {
        for (a, b, _) in BENDS {
            assert!(
                atlas().find(a).is_some() && atlas().find(b).is_some(),
                "{a} {b}"
            );
        }
    }

    /// Ships keep to the water, but for harbours, the canals at Suez
    /// and Kiel, and the channels of the Strait of Magellan.
    #[test]
    fn sea_lanes_stay_at_sea() {
        let mut dry = Vec::new();
        let narrow = |p| ["Suez", "St Petersburg", "Punta Arenas"].contains(&atlas().site(p).name);
        for s in atlas().seas.iter().filter(|s| !narrow(s.a) && !narrow(s.b)) {
            let points: Vec<Point> = (2..99)
                .map(|i| along(s.a, s.b, f64::from(i) / 100.0))
                .collect();
            let on = points.iter().filter(|p| earth::is_land(p.0, p.1)).count();
            if on > 9 {
                dry.push((atlas().site(s.a).name, atlas().site(s.b).name, on));
            }
        }
        assert!(dry.is_empty(), "over land, in hundredths: {dry:?}");
    }

    #[test]
    fn a_lane_runs_from_port_to_port_either_way() {
        for s in &atlas().seas {
            assert!(far(along(s.a, s.b, 0.0), spot(s.a)) < 1e-3);
            assert!(far(along(s.b, s.a, 1.0), spot(s.a)) < 1e-3);
            let (p, q) = (along(s.a, s.b, 0.3), along(s.b, s.a, 0.7));
            assert!(far(p, q) < 1e-3);
        }
    }
}
