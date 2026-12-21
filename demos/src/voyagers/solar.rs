//! The Voyagers and the planets, from JPL Horizons: round the Sun (AU,
//! the probes from launch to today, each planet over one orbit or more),
//! and close up past Jupiter and Saturn with their moons (km from the
//! planet's centre).

use crate::voyagers::data::{Ephem, Query, horizons};

const fn sun(
    name: &'static str,
    command: &'static str,
    start: &'static str,
    step: &'static str,
) -> Query {
    Query {
        name,
        command,
        center: "500@10",
        start,
        stop: "2026-11-01",
        step,
        units: "AU-D",
    }
}

const fn near(
    name: &'static str,
    command: &'static str,
    center: &'static str,
    start: &'static str,
    stop: &'static str,
) -> Query {
    Query {
        name,
        command,
        center,
        start,
        stop,
        step: "20 m",
        units: "KM-S",
    }
}

pub const PROBES: [Query; 2] = [
    sun("voyager1", "-31", "1977-09-06", "5 d"),
    sun("voyager2", "-32", "1977-08-21", "5 d"),
];

/// The planets the Voyagers passed, and the Earth: name, query, radius
/// (km), colour.
pub const PLANETS: [(&str, Query, f64, [f32; 3]); 5] = [
    (
        "EARTH",
        sun("earth", "399", "1976-01-01", "5 d"),
        6_371.0,
        [0.35, 0.6, 1.0],
    ),
    (
        "JUPITER",
        sun("jupiter", "599", "1975-01-01", "10 d"),
        69_911.0,
        [1.0, 0.8, 0.6],
    ),
    (
        "SATURN",
        sun("saturn", "699", "1950-01-01", "20 d"),
        58_232.0,
        [1.0, 0.88, 0.6],
    ),
    (
        "URANUS",
        sun("uranus", "799", "1942-01-01", "40 d"),
        25_362.0,
        [0.6, 0.9, 1.0],
    ),
    (
        "NEPTUNE",
        sun("neptune", "899", "1860-01-01", "100 d"),
        24_622.0,
        [0.4, 0.55, 1.0],
    ),
];

pub const JUPITER_PASS: Query = near("v1_jupiter", "-31", "500@599", "1979-03-02", "1979-03-09");
pub const JUPITER_MOONS: [(&str, Query, f64); 4] = [
    (
        "IO",
        near("io", "501", "500@599", "1979-03-02", "1979-03-09"),
        1_821.6,
    ),
    (
        "EUROPA",
        near("europa", "502", "500@599", "1979-03-02", "1979-03-09"),
        1_560.8,
    ),
    (
        "GANYMEDE",
        near("ganymede", "503", "500@599", "1979-03-02", "1979-03-09"),
        2_634.1,
    ),
    (
        "CALLISTO",
        near("callisto", "504", "500@599", "1979-03-02", "1979-03-09"),
        2_410.3,
    ),
];
pub const SATURN_PASS: Query = near("v1_saturn", "-31", "500@699", "1980-11-09", "1980-11-16");
pub const SATURN_MOONS: [(&str, Query, f64); 5] = [
    (
        "TITAN",
        near("titan", "606", "500@699", "1980-11-09", "1980-11-16"),
        2_574.7,
    ),
    (
        "RHEA",
        near("rhea", "605", "500@699", "1980-11-09", "1980-11-16"),
        763.8,
    ),
    (
        "DIONE",
        near("dione", "604", "500@699", "1980-11-09", "1980-11-16"),
        561.4,
    ),
    (
        "TETHYS",
        near("tethys", "603", "500@699", "1980-11-09", "1980-11-16"),
        531.1,
    ),
    (
        "MIMAS",
        near("mimas", "601", "500@699", "1980-11-09", "1980-11-16"),
        198.2,
    ),
];

/// A flyby: the probe and the moons, km from the planet's centre.
pub struct Flyby {
    pub probe: Ephem,
    pub moons: Vec<(&'static str, Ephem, f64)>,
}

pub struct Solar {
    /// Voyager 1 and 2 round the Sun (AU).
    pub probes: [Ephem; 2],
    /// [`PLANETS`] round the Sun (AU).
    pub planets: Vec<Ephem>,
    pub jupiter: Flyby,
    pub saturn: Flyby,
}

fn flyby(probe: &Query, moons: &[(&'static str, Query, f64)]) -> Result<Flyby, String> {
    Ok(Flyby {
        probe: horizons(probe)?,
        moons: moons
            .iter()
            .map(|(n, q, r)| Ok((*n, horizons(q)?, *r)))
            .collect::<Result<_, String>>()?,
    })
}

pub fn load() -> Result<Solar, String> {
    let [a, b] = &PROBES;
    Ok(Solar {
        probes: [horizons(a)?, horizons(b)?],
        planets: PLANETS
            .iter()
            .map(|p| horizons(&p.1))
            .collect::<Result<_, _>>()?,
        jupiter: flyby(&JUPITER_PASS, &JUPITER_MOONS)?,
        saturn: flyby(&SATURN_PASS, &SATURN_MOONS)?,
    })
}
