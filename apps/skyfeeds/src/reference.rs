//! Reference data that changes slowly, fetched weekly into the cache:
//! airports and runways (OurAirports, public domain) and airlines
//! (OpenFlights, ODbL).

use crate::geo::{self, LatLon};
use std::collections::HashMap;

pub const AIRPORTS: &str = "https://davidmegginson.github.io/ourairports-data/airports.csv";
pub const RUNWAYS: &str = "https://davidmegginson.github.io/ourairports-data/runways.csv";
pub const AIRLINES: &str =
    "https://raw.githubusercontent.com/jpatokal/openflights/master/data/airlines.dat";
/// How often the reference files are fetched again, seconds.
pub const EVERY: f64 = 7.0 * 86_400.0;

/// The fields of one CSV line (quotes, doubled quotes, `\N` as empty).
pub fn csv_fields(line: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut quoted = false;
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        match (c, quoted) {
            ('"', true) if chars.peek() == Some(&'"') => {
                cur.push('"');
                chars.next();
            }
            ('"', _) => quoted = !quoted,
            (',', false) => out.push(std::mem::take(&mut cur)),
            _ => cur.push(c),
        }
    }
    out.push(cur);
    for f in &mut out {
        if f == "\\N" {
            f.clear();
        }
    }
    out
}

/// A CSV's columns by name, and its rows.
type Table = (HashMap<String, usize>, Vec<Vec<String>>);

/// A CSV with a header.
fn rows(text: &str) -> Result<Table, String> {
    let mut lines = text.lines();
    let head = csv_fields(lines.next().ok_or("csv: empty")?);
    let cols = head.into_iter().enumerate().map(|(i, h)| (h, i)).collect();
    Ok((
        cols,
        lines.filter(|l| !l.is_empty()).map(csv_fields).collect(),
    ))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AirportKind {
    Large,
    Medium,
    Small,
    Heliport,
    Seaplane,
    Balloonport,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Airport {
    /// OurAirports' ident (usually the ICAO code).
    pub ident: String,
    pub icao: Option<String>,
    pub iata: Option<String>,
    pub kind: AirportKind,
    pub name: String,
    pub city: Option<String>,
    pub country: String,
    pub pos: LatLon,
    pub elevation_ft: Option<f64>,
    pub scheduled: bool,
    pub runways: Vec<Runway>,
}

/// One end of a runway.
#[derive(Clone, Debug, PartialEq)]
pub struct RunwayEnd {
    pub ident: String,
    pub pos: Option<LatLon>,
    pub heading: Option<f64>,
    pub elevation_ft: Option<f64>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Runway {
    pub length_ft: Option<f64>,
    pub width_ft: Option<f64>,
    pub surface: String,
    pub lighted: bool,
    pub low: RunwayEnd,
    pub high: RunwayEnd,
}

/// Every open airport, by ident, with its runways.
#[derive(Debug, Default)]
pub struct Airports {
    pub list: Vec<Airport>,
    by_code: HashMap<String, usize>,
    /// Each airport's whole-degree cell (row of latitude times 360 plus
    /// column of longitude) and its index in `list`, sorted by cell: a box
    /// of cells is a few runs of it.
    cells: Vec<(u32, u32)>,
}

/// An airport's cell in [`Airports::cells`].
fn cell(p: LatLon) -> u32 {
    let row = (p.lat + 90.0).floor().clamp(0.0, 179.0) as u32;
    let col = (geo::wrap_lon(p.lon) + 180.0).floor().clamp(0.0, 359.0) as u32;
    row * 360 + col
}

fn opt(s: Option<&String>) -> Option<String> {
    s.filter(|s| !s.is_empty()).cloned()
}

fn num(s: Option<&String>) -> Option<f64> {
    s.and_then(|s| s.trim().parse().ok())
}

pub fn parse_airports(airports: &[u8], runways: &[u8]) -> Result<Airports, String> {
    let text = String::from_utf8_lossy(airports);
    let (c, rs) = rows(&text)?;
    let col = |n: &str| {
        c.get(n)
            .copied()
            .ok_or(format!("airports.csv: no {n} column"))
    };
    let [
        ident,
        kind,
        name,
        lat,
        lon,
        elev,
        country,
        city,
        sched,
        icao,
        iata,
    ] = [
        "ident",
        "type",
        "name",
        "latitude_deg",
        "longitude_deg",
        "elevation_ft",
        "iso_country",
        "municipality",
        "scheduled_service",
        "icao_code",
        "iata_code",
    ]
    .map(col);
    let (ident, kind, name, lat, lon, elev, country, city, sched, icao, iata) = (
        ident?, kind?, name?, lat?, lon?, elev?, country?, city?, sched?, icao?, iata?,
    );
    let mut list = Vec::new();
    for r in &rs {
        let k = match r.get(kind).map(String::as_str) {
            Some("large_airport") => AirportKind::Large,
            Some("medium_airport") => AirportKind::Medium,
            Some("small_airport") => AirportKind::Small,
            Some("heliport") => AirportKind::Heliport,
            Some("seaplane_base") => AirportKind::Seaplane,
            Some("balloonport") => AirportKind::Balloonport,
            _ => continue,
        };
        let (Some(id), Some(la), Some(lo)) = (opt(r.get(ident)), num(r.get(lat)), num(r.get(lon)))
        else {
            continue;
        };
        list.push(Airport {
            ident: id,
            icao: opt(r.get(icao)),
            iata: opt(r.get(iata)),
            kind: k,
            name: r.get(name).cloned().unwrap_or_default(),
            city: opt(r.get(city)),
            country: r.get(country).cloned().unwrap_or_default(),
            pos: LatLon::new(la, lo),
            elevation_ft: num(r.get(elev)),
            scheduled: r.get(sched).is_some_and(|s| s == "yes"),
            runways: Vec::new(),
        });
    }
    let mut by_code = HashMap::new();
    // Idents first, so a code that is also another airport's ident keeps it.
    for (i, a) in list.iter().enumerate() {
        by_code.insert(a.ident.to_uppercase(), i);
    }
    for (i, a) in list.iter().enumerate() {
        for code in [&a.icao, &a.iata].into_iter().flatten() {
            by_code.entry(code.to_uppercase()).or_insert(i);
        }
    }
    let text = String::from_utf8_lossy(runways);
    let (c, rs) = rows(&text)?;
    let col = |n: &str| c.get(n).copied();
    let (c_closed, c_ap, c_len, c_wid, c_surf, c_light) = (
        col("closed"),
        col("airport_ident"),
        col("length_ft"),
        col("width_ft"),
        col("surface"),
        col("lighted"),
    );
    let end_cols = |p: &str| {
        (
            col(&format!("{p}_ident")),
            col(&format!("{p}_latitude_deg")),
            col(&format!("{p}_longitude_deg")),
            col(&format!("{p}_heading_degT")),
            col(&format!("{p}_elevation_ft")),
        )
    };
    let (le_c, he_c) = (end_cols("le"), end_cols("he"));
    let mut upper = String::with_capacity(16);
    for r in &rs {
        let get = |idx: Option<usize>| idx.and_then(|i| r.get(i));
        if get(c_closed).is_some_and(|s| s == "1") {
            continue;
        }
        let Some(id) = get(c_ap) else { continue };
        upper.clear();
        upper.extend(id.chars().flat_map(char::to_uppercase));
        let Some(&i) = by_code.get(&upper) else {
            continue;
        };
        let end = |(ci, cla, clo, ch, ce)| RunwayEnd {
            ident: get(ci).cloned().unwrap_or_default(),
            pos: num(get(cla))
                .zip(num(get(clo)))
                .map(|(a, b)| LatLon::new(a, b)),
            heading: num(get(ch)),
            elevation_ft: num(get(ce)),
        };
        let rw = Runway {
            length_ft: num(get(c_len)),
            width_ft: num(get(c_wid)),
            surface: get(c_surf).cloned().unwrap_or_default(),
            lighted: get(c_light).is_some_and(|s| s == "1"),
            low: end(le_c),
            high: end(he_c),
        };
        if let Some(a) = list.get_mut(i) {
            a.runways.push(rw);
        }
    }
    let mut cells: Vec<(u32, u32)> = list
        .iter()
        .enumerate()
        .map(|(i, a)| (cell(a.pos), i as u32))
        .collect();
    cells.sort_unstable();
    Ok(Airports {
        list,
        by_code,
        cells,
    })
}

impl Airports {
    /// An airport by ICAO, IATA or ident code (any case).
    pub fn get(&self, code: &str) -> Option<&Airport> {
        let t = code.trim();
        let mut buf = [0u8; 16];
        let i = if t.is_ascii() && t.len() <= buf.len() {
            for (d, &b) in buf.iter_mut().zip(t.as_bytes()) {
                *d = b.to_ascii_uppercase();
            }
            let s = std::str::from_utf8(buf.get(..t.len()).unwrap_or(&[])).unwrap_or("");
            self.by_code.get(s).copied()?
        } else {
            self.by_code.get(&t.to_uppercase()).copied()?
        };
        self.list.get(i)
    }

    /// The `n` nearest airports to `p` that `keep` keeps, nearest first,
    /// with their distances (metres). Searched in a box of whole-degree
    /// cells round `p` that grows until it holds `n`: only the airports in
    /// it are looked at.
    pub fn nearest(
        &self,
        p: LatLon,
        n: usize,
        keep: impl Fn(&Airport) -> bool,
    ) -> Vec<(&Airport, f64)> {
        if n == 0 || self.list.is_empty() {
            return Vec::new();
        }
        let mut r = 50_000.0;
        let mut v: Vec<(&Airport, f64)> = Vec::new();
        loop {
            v.clear();
            let reach = geo::Reach::new(p, r);
            let (lat0, lat1) = reach.lats();
            let rows =
                (lat0 + 90.0).floor().max(0.0) as u32..=(lat1 + 90.0).floor().min(179.0) as u32;
            let (cols, ncols) = match reach.lons() {
                Some((a, b)) if b - a < 359.0 => {
                    let (a, b) = ((a + 180.0).floor() as i64, (b + 180.0).floor() as i64);
                    let (a, b) = (a.rem_euclid(360) as u32, b.rem_euclid(360) as u32);
                    if a <= b {
                        ([(a, b), (0, 0)], 1)
                    } else {
                        ([(a, 359), (0, b)], 2)
                    }
                }
                _ => ([(0, 359), (0, 0)], 1),
            };
            for row in rows {
                for &(a, b) in cols.get(..ncols).unwrap_or(&[]) {
                    let (lo, hi) = (row * 360 + a, row * 360 + b);
                    let start = self.cells.partition_point(|c| c.0 < lo);
                    let rest = self.cells.get(start..).unwrap_or(&[]);
                    let len = rest.partition_point(|c| c.0 <= hi);
                    for &(_, i) in rest.get(..len).unwrap_or(&[]) {
                        let Some(a) = self.list.get(i as usize) else {
                            continue;
                        };
                        if keep(a) {
                            let d = geo::distance(p, a.pos);
                            if d <= r {
                                v.push((a, d));
                            }
                        }
                    }
                }
            }
            // Every airport within r is in v: once it holds n, the n
            // nearest are the n nearest anywhere.
            if v.len() >= n || r > geo::EARTH_M * std::f64::consts::PI {
                v.sort_by(|a, b| a.1.total_cmp(&b.1));
                v.truncate(n);
                return v;
            }
            r *= 4.0;
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Airline {
    pub name: String,
    pub iata: Option<String>,
    pub icao: String,
    /// The radio callsign ("SPEEDBIRD").
    pub callsign: Option<String>,
    pub country: Option<String>,
    pub active: bool,
}

/// Airlines by ICAO code.
#[derive(Debug, Default)]
pub struct Airlines {
    pub by_icao: HashMap<String, Airline>,
}

/// OpenFlights' airlines.dat (no header: id, name, alias, IATA, ICAO,
/// callsign, country, active).
pub fn parse_airlines(bytes: &[u8]) -> Result<Airlines, String> {
    let text = String::from_utf8_lossy(bytes);
    let mut by_icao: HashMap<String, Airline> = HashMap::new();
    for l in text.lines() {
        let f = csv_fields(l);
        let g = |i: usize| {
            f.get(i)
                .map(|s| s.trim())
                .filter(|s| !s.is_empty() && *s != "-" && *s != "N/A")
                .map(str::to_string)
        };
        let Some(icao) = g(4).filter(|c| c.len() == 3) else {
            continue;
        };
        let a = Airline {
            name: g(1).unwrap_or_default(),
            iata: g(3),
            icao: icao.clone(),
            callsign: g(5),
            country: g(6),
            active: f.get(7).is_some_and(|s| s == "Y"),
        };
        // An active airline wins its code over a defunct one.
        match by_icao.get(&icao) {
            Some(old) if old.active || !a.active => {}
            _ => {
                by_icao.insert(icao, a);
            }
        }
    }
    if by_icao.is_empty() {
        return Err("airlines.dat: no airlines".into());
    }
    Ok(Airlines { by_icao })
}

impl Airlines {
    /// The airline flying `callsign` ("BAW117" → British Airways), by its
    /// three-letter prefix followed by a digit.
    pub fn of_callsign(&self, callsign: &str) -> Option<&Airline> {
        let c = callsign.trim().to_uppercase();
        let prefix = c.get(0..3)?;
        let rest = c.get(3..)?;
        if !prefix.chars().all(|ch| ch.is_ascii_alphabetic())
            || !rest.starts_with(|ch: char| ch.is_ascii_digit())
        {
            return None;
        }
        self.by_icao.get(prefix)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn csv_quotes() {
        assert_eq!(
            csv_fields(r#"1,"a, b","say ""hi""",\N,"#),
            vec!["1", "a, b", r#"say "hi""#, "", ""]
        );
    }

    #[test]
    fn airports_and_runways() {
        let a = parse_airports(
            include_bytes!("../samples/airports.csv"),
            include_bytes!("../samples/runways.csv"),
        )
        .unwrap();
        let san = a.get("SAN").unwrap();
        assert_eq!((san.ident.as_str(), san.kind), ("KSAN", AirportKind::Large));
        assert_eq!(a.get("ksan").map(|x| &x.name), Some(&san.name));
        let r = san.runways.first().unwrap();
        assert_eq!((r.low.ident.as_str(), r.high.ident.as_str()), ("09", "27"));
        assert!(r.length_ft.unwrap() > 9000.0 && r.low.pos.is_some());
        let near = a.nearest(geo::SAN_DIEGO, 1, |x| x.kind == AirportKind::Large);
        assert_eq!(near[0].0.ident, "KSAN");
        assert!(near[0].1 < 5000.0);
        // The same as measuring every airport, near and far, few and many.
        for at in [
            geo::SAN_DIEGO,
            LatLon::new(0.0, 179.9),
            LatLon::new(-60.0, 10.0),
        ] {
            for n in [1, 3, 30, 1000] {
                let mut all: Vec<(&Airport, f64)> = a
                    .list
                    .iter()
                    .filter(|x| !x.runways.is_empty())
                    .map(|x| (x, geo::distance(at, x.pos)))
                    .collect();
                all.sort_by(|a, b| a.1.total_cmp(&b.1));
                all.truncate(n);
                let got = a.nearest(at, n, |x| !x.runways.is_empty());
                let names =
                    |v: &[(&Airport, f64)]| v.iter().map(|x| x.0.ident.clone()).collect::<Vec<_>>();
                assert_eq!(names(&got), names(&all), "{n} nearest {at:?}");
            }
        }
    }

    /// Among thousands of airports all over the world, the cell search
    /// finds the same nearest ones as measuring every airport: near home,
    /// by the poles, across the date line, few and many.
    #[test]
    fn the_nearest_are_the_nearest() {
        let head = r#""id","ident","type","name","latitude_deg","longitude_deg","elevation_ft","continent","iso_country","iso_region","municipality","scheduled_service","icao_code","iata_code","gps_code","local_code","home_link","wikipedia_link","keywords""#;
        let mut csv = format!("{head}\n");
        let mut seed = 12345u64;
        let mut next = || {
            seed = seed
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            (seed >> 11) as f64 / (1u64 << 53) as f64
        };
        for i in 0..3000 {
            let lat = (next() * 2.0 - 1.0).asin().to_degrees();
            let lon = next() * 360.0 - 180.0;
            let kind = if i % 3 == 0 {
                "large_airport"
            } else {
                "small_airport"
            };
            csv.push_str(&format!("{i},\"X{i}\",\"{kind}\",\"A{i}\",{lat},{lon},0,\"NA\",\"US\",\"US-CA\",\"\",\"yes\",\"\",\"\",\"\",\"\",\"\",\"\",\"\"\n"));
        }
        // Two across the date line from each other: the nearer is across.
        for (i, lon) in [(3000, -179.95), (3001, 179.0)] {
            csv.push_str(&format!("{i},\"X{i}\",\"large_airport\",\"A{i}\",0.0,{lon},0,\"NA\",\"US\",\"US-CA\",\"\",\"yes\",\"\",\"\",\"\",\"\",\"\",\"\",\"\"\n"));
        }
        let runways = include_bytes!("../samples/runways.csv");
        let a = parse_airports(
            csv.as_bytes(),
            runways.split(|b| *b == b'\n').next().unwrap_or_default(),
        )
        .unwrap();
        assert_eq!(a.list.len(), 3002);
        let across = a.nearest(LatLon::new(0.0, 179.9), 1, |_| true);
        assert_eq!(across.first().map(|x| x.0.ident.as_str()), Some("X3000"));
        let large = |x: &Airport| x.kind == AirportKind::Large;
        for at in [
            geo::SAN_DIEGO,
            LatLon::new(0.0, 179.9),
            LatLon::new(-89.5, 10.0),
            LatLon::new(70.0, -179.0),
        ] {
            for n in [1, 3, 40, 2000] {
                let mut all: Vec<(&Airport, f64)> = a
                    .list
                    .iter()
                    .filter(|x| large(x))
                    .map(|x| (x, geo::distance(at, x.pos)))
                    .collect();
                all.sort_by(|a, b| a.1.total_cmp(&b.1));
                all.truncate(n);
                let got = a.nearest(at, n, large);
                let names =
                    |v: &[(&Airport, f64)]| v.iter().map(|x| x.0.ident.clone()).collect::<Vec<_>>();
                assert_eq!(names(&got), names(&all), "{n} nearest {at:?}");
            }
        }
    }

    #[test]
    fn airlines_read() {
        let a = parse_airlines(include_bytes!("../samples/airlines.dat")).unwrap();
        assert_eq!(
            a.of_callsign("BAW117").map(|x| x.name.as_str()),
            Some("British Airways")
        );
        assert_eq!(
            a.of_callsign("SWA1234").and_then(|x| x.callsign.as_deref()),
            Some("SOUTHWEST")
        );
        assert!(
            a.of_callsign("N4711B").is_none(),
            "a registration, not an airline"
        );
    }
}
