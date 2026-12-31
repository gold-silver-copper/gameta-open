//! The Earth, embedded: Natural Earth's coast, lakes, rivers and countries at
//! 1:50 million, and a grid of heights and depths. Nothing is downloaded.
//!
//! What a simulation asks ([`elevation`], [`cover`], [`country_at`],
//! [`distance_km`] and its kin) is the same to the last bit on every machine:
//! the outlines are whole numbers, filled with whole-number arithmetic, and
//! the trigonometry is `libm`'s. Each part is made the first time it is asked
//! for (tens of milliseconds) and kept.

use std::sync::OnceLock;

/// Units of a [`Path`] in a degree: about 550 m of latitude each.
pub const UNITS: i32 = 200;
/// The mean Earth's radius, km.
pub const RADIUS_KM: f64 = 6371.0;

/// Points as (longitude, latitude) in 1/[`UNITS`] degree.
#[derive(Clone, Debug, PartialEq)]
pub struct Path(pub Vec<[i32; 2]>);

impl Path {
    /// Its points as (latitude, longitude), degrees.
    pub fn points(&self) -> impl Iterator<Item = (f64, f64)> + '_ {
        self.0.iter().map(|[x, y]| {
            (
                f64::from(*y) / f64::from(UNITS),
                f64::from(*x) / f64::from(UNITS),
            )
        })
    }

    /// Its edges as a ring's: the last point joins the first.
    fn edges(&self) -> impl Iterator<Item = ([i32; 2], [i32; 2])> + '_ {
        let next = self.0.iter().cycle().skip(1);
        self.0.iter().copied().zip(next.copied())
    }
}

#[derive(Clone, Debug)]
pub struct River {
    pub name: String,
    /// 0 for the greatest, up to 6 or so.
    pub rank: u32,
    pub path: Path,
}

/// A country as Natural Earth draws it today (its view of who holds what).
#[derive(Clone, Debug)]
pub struct Country {
    pub name: String,
    /// Natural Earth's three letters (`ADM0_A3`): "FRA".
    pub code: String,
    /// Outlines and holes alike: a point inside an odd number is inside.
    pub rings: Vec<Path>,
}

#[derive(Clone, Debug, Default)]
pub struct Earth {
    pub land: Vec<Path>,
    pub lakes: Vec<Path>,
    pub rivers: Vec<River>,
    pub countries: Vec<Country>,
}

/// A reader of earth.bin (its layout is told in data/convert.py).
struct Bytes<'a>(&'a [u8]);

impl Bytes<'_> {
    fn uint(&mut self) -> Option<u32> {
        let mut n = 0u32;
        for shift in (0..32).step_by(7) {
            let (b, rest) = self.0.split_first()?;
            self.0 = rest;
            n |= u32::from(b & 0x7f) << shift;
            if b & 0x80 == 0 {
                return Some(n);
            }
        }
        None
    }

    fn int(&mut self) -> Option<i32> {
        let n = self.uint()?;
        Some((n >> 1) as i32 ^ -((n & 1) as i32))
    }

    fn text(&mut self) -> Option<String> {
        let n = self.uint()? as usize;
        let (s, rest) = self.0.split_at_checked(n)?;
        self.0 = rest;
        String::from_utf8(s.to_vec()).ok()
    }

    fn path(&mut self) -> Option<Path> {
        let mut at = [0i32; 2];
        self.many(|b| {
            for v in &mut at {
                *v += b.int()?;
            }
            Some(at)
        })
        .map(Path)
    }

    fn many<T>(&mut self, mut one: impl FnMut(&mut Self) -> Option<T>) -> Option<Vec<T>> {
        (0..self.uint()?).map(|_| one(self)).collect()
    }
}

fn parse(deflated: &[u8]) -> Option<Earth> {
    let raw = miniz_oxide::inflate::decompress_to_vec_zlib(deflated).ok()?;
    let mut b = Bytes(raw.strip_prefix(b"BRD1")?);
    Some(Earth {
        land: b.many(Bytes::path)?,
        lakes: b.many(Bytes::path)?,
        rivers: b.many(|b| {
            Some(River {
                name: b.text()?,
                rank: b.uint()?,
                path: b.path()?,
            })
        })?,
        countries: b.many(|b| {
            Some(Country {
                name: b.text()?,
                code: b.text()?,
                rings: b.many(Bytes::path)?,
            })
        })?,
    })
}

/// The outlines. (The embedded file is tested to parse; were it broken, an
/// Earth of nothing but sea.)
pub fn earth() -> &'static Earth {
    static EARTH: OnceLock<Earth> = OnceLock::new();
    EARTH.get_or_init(|| parse(include_bytes!("../data/earth.bin")).unwrap_or_default())
}

// ---------------------------------------------------------------- rasters

/// A grid of cells over part of the world, in [`UNITS`]: `step` (even) to a
/// cell, `w` x `h` of them from the north-west corner (`west`, `north`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Cells {
    pub west: i32,
    pub north: i32,
    pub step: i32,
    pub w: usize,
    pub h: usize,
}

impl Cells {
    /// The whole world at 1/20 degree.
    pub const WORLD: Cells = Cells {
        west: -180 * UNITS,
        north: 90 * UNITS,
        step: UNITS / 20,
        w: 7200,
        h: 3600,
    };

    /// `bounds` (north, south, west, east degrees) at 1/100 degree, or as
    /// fine as `most` cells a side allow.
    pub fn over([n, s, w, e]: [f64; 4], most: usize) -> Cells {
        let unit = |deg: f64| (deg * f64::from(UNITS)) as i32;
        let (north, west) = (unit(n), unit(w));
        let (down, across) = ((north - unit(s)).max(2), (unit(e) - west).max(2));
        let step = (2..)
            .step_by(2)
            .find(|step| down.max(across) / step <= most as i32)
            .unwrap_or(2);
        Cells {
            west,
            north,
            step,
            w: (across / step) as usize,
            h: (down / step) as usize,
        }
    }

    /// North, south, west, east, degrees.
    pub fn bounds(&self) -> [f64; 4] {
        let deg = |u: i32| f64::from(u) / f64::from(UNITS);
        [
            deg(self.north),
            deg(self.north - self.step * self.h as i32),
            deg(self.west),
            deg(self.west + self.step * self.w as i32),
        ]
    }

    /// The spans of cells whose centres are inside `rings` (an odd number of
    /// them): row, first cell, one past the last.
    pub fn fill(&self, rings: &[Path], mut span: impl FnMut(usize, usize, usize)) {
        let half = self.step / 2;
        // Where each row's centre line crosses an edge, as the first cell
        // whose centre is at or past it.
        let mut cross: Vec<(u32, u32)> = Vec::new();
        for (a, b) in rings.iter().flat_map(Path::edges) {
            let (lo, hi) = if a[1] < b[1] { (a, b) } else { (b, a) };
            if lo[1] == hi[1] {
                continue;
            }
            // Rows are north first: centre of row r is north - half - r * step.
            // An edge owns the rows with lo.y <= centre < hi.y.
            let from = (self.north - half - hi[1]).div_euclid(self.step) + 1;
            let to = (self.north - half - lo[1]).div_euclid(self.step);
            let dy = i64::from(hi[1] - lo[1]);
            for r in from.max(0)..=to.min(self.h as i32 - 1) {
                let y = self.north - half - r * self.step;
                let x = i64::from(lo[0] - self.west - half) * dy
                    + i64::from(y - lo[1]) * i64::from(hi[0] - lo[0]);
                let per = i64::from(self.step) * dy;
                let c = -(-x).div_euclid(per);
                cross.push((r as u32, c.clamp(0, self.w as i64) as u32));
            }
        }
        cross.sort_unstable();
        let (pairs, _) = cross.as_chunks::<2>();
        for [(r, a), (_, b)] in pairs {
            if a < b {
                span(*r as usize, *a as usize, *b as usize);
            }
        }
    }

    /// The cell (lat, lon) is in; longitudes wrap, latitudes stop at the edge.
    fn index(&self, lat: f64, lon: f64) -> Option<usize> {
        let step = f64::from(self.step) / f64::from(UNITS);
        let west = f64::from(self.west) / f64::from(UNITS);
        let north = f64::from(self.north) / f64::from(UNITS);
        let x = ((lon - west).rem_euclid(360.0) / step) as usize;
        let y = ((north - lat) / step).max(0.0) as usize;
        (x < self.w).then(|| y.min(self.h - 1) * self.w + x)
    }

    /// `rings` drawn into `out` as `value`.
    fn draw(&self, rings: &[Path], out: &mut [u8], value: u8) {
        self.fill(rings, |r, a, b| {
            if let Some(cells) = out.get_mut(r * self.w + a..r * self.w + b) {
                cells.fill(value);
            }
        });
    }

    /// What covers each cell, as [`Cover`]'s numbers.
    pub fn covers(&self) -> Vec<u8> {
        let mut out = vec![Cover::Sea as u8; self.w * self.h];
        self.draw(&earth().land, &mut out, Cover::Land as u8);
        // (A lake is drawn on its own: two that touch do not cancel out.)
        for lake in &earth().lakes {
            self.fill(std::slice::from_ref(lake), |r, a, b| {
                if let Some(cells) = out.get_mut(r * self.w + a..r * self.w + b) {
                    for c in cells.iter_mut().filter(|c| **c == Cover::Land as u8) {
                        *c = Cover::Lake as u8;
                    }
                }
            });
        }
        out
    }
}

/// What the surface is at a place.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum Cover {
    Sea = 0,
    Land = 1,
    Lake = 2,
}

pub(crate) fn world_covers() -> &'static [u8] {
    static COVERS: OnceLock<Vec<u8>> = OnceLock::new();
    COVERS.get_or_init(|| Cells::WORLD.covers())
}

/// Sea, land or lake at (lat, lon) degrees, to 1/20 degree (5.6 km of
/// latitude). Longitudes wrap.
pub fn cover(lat: f64, lon: f64) -> Cover {
    match Cells::WORLD
        .index(lat, lon)
        .and_then(|i| world_covers().get(i))
    {
        Some(1) => Cover::Land,
        Some(2) => Cover::Lake,
        _ => Cover::Sea,
    }
}

pub fn is_land(lat: f64, lon: f64) -> bool {
    cover(lat, lon) == Cover::Land
}

/// The country at (lat, lon) degrees, as its place in [`Earth::countries`],
/// to 1/20 degree.
pub fn country_at(lat: f64, lon: f64) -> Option<usize> {
    static IDS: OnceLock<Vec<u8>> = OnceLock::new();
    let ids = IDS.get_or_init(|| {
        let c = Cells::WORLD;
        let mut out = vec![0; c.w * c.h];
        for (i, country) in earth().countries.iter().enumerate().take(255) {
            c.draw(&country.rings, &mut out, i as u8 + 1);
        }
        out
    });
    let id = *Cells::WORLD.index(lat, lon).and_then(|i| ids.get(i))?;
    usize::from(id).checked_sub(1)
}

// ---------------------------------------------------------------- heights

/// The height grid's cells across and down.
pub const HEIGHTS: [usize; 2] = [4096, 2048];

/// Metres above (or below) the sea in 4096 x 2048 cells of the world, north
/// first from 180 W: Terrarium's grid, kept to about 2 % of a height.
pub fn heights() -> &'static [i16] {
    static GRID: OnceLock<Vec<i16>> = OnceLock::new();
    GRID.get_or_init(|| {
        let [w, h] = HEIGHTS;
        let metres = metres();
        let codes = codes().filter(|c| c.len() == w * h);
        let codes = codes.unwrap_or_else(|| vec![96; w * h]);
        codes
            .iter()
            .map(|c| metres.get(usize::from(*c)).copied().unwrap_or(0))
            .collect()
    })
}

fn codes() -> Option<Vec<u8>> {
    let file: &[u8] = include_bytes!("../data/elevation.png");
    let mut r = png::Decoder::new(std::io::Cursor::new(file))
        .read_info()
        .ok()?;
    let mut out = vec![0; r.output_buffer_size()?];
    r.next_frame(&mut out).ok()?;
    Some(out)
}

/// What each code of elevation.png means (data/convert.py).
fn metres() -> [i16; 256] {
    std::array::from_fn(|c| {
        let c = c as f64;
        let m = if c >= 96.0 {
            let r = (c - 96.0) / 1.69;
            r * r
        } else {
            let r = (95.0 - c) / 0.9;
            -(r * r)
        };
        m.round() as i16
    })
}

/// Metres above the sea at (lat, lon) degrees, below it at sea: mixed from
/// the grid's four nearest cells (about 10 km apart).
pub fn elevation(lat: f64, lon: f64) -> i32 {
    let [w, h] = HEIGHTS;
    // In 1/256 cell from the first cell's centre.
    let x = ((lon + 180.0).rem_euclid(360.0) / 360.0 * w as f64 * 256.0) as i64 - 128;
    let y = ((90.0 - lat.clamp(-90.0, 90.0)) / 180.0 * h as f64 * 256.0) as i64 - 128;
    let (kx, ky) = (x.rem_euclid(256), y.rem_euclid(256));
    let at = |dx: i64, dy: i64| {
        let cx = (x.div_euclid(256) + dx).rem_euclid(w as i64) as usize;
        let cy = (y.div_euclid(256) + dy).clamp(0, h as i64 - 1) as usize;
        i64::from(heights().get(cy * w + cx).copied().unwrap_or(0))
    };
    let top = at(0, 0) * (256 - kx) + at(1, 0) * kx;
    let low = at(0, 1) * (256 - kx) + at(1, 1) * kx;
    ((top * (256 - ky) + low * ky) / 65536) as i32
}

// ---------------------------------------------------------------- distances

/// Kilometres along the great circle between two (lat, lon) in degrees.
pub fn distance_km(a: (f64, f64), b: (f64, f64)) -> f64 {
    let (p, q) = (a.0.to_radians(), b.0.to_radians());
    let half = |d: f64| {
        let s = libm::sin(d * 0.5);
        s * s
    };
    let k = half(q - p) + libm::cos(p) * libm::cos(q) * half((b.1 - a.1).to_radians());
    2.0 * RADIUS_KM * libm::asin(libm::sqrt(k.clamp(0.0, 1.0)))
}

/// The heading from `a` to `b` at `a`, degrees clockwise from north, 0..360.
pub fn bearing(a: (f64, f64), b: (f64, f64)) -> f64 {
    let (p, q, d) = (a.0.to_radians(), b.0.to_radians(), (b.1 - a.1).to_radians());
    let y = libm::sin(d) * libm::cos(q);
    let x = libm::cos(p) * libm::sin(q) - libm::sin(p) * libm::cos(q) * libm::cos(d);
    libm::atan2(y, x).to_degrees().rem_euclid(360.0)
}

/// Where `km` along the great circle from `a` at `heading` degrees leads.
pub fn travel(a: (f64, f64), heading: f64, km: f64) -> (f64, f64) {
    let (p, h, d) = (a.0.to_radians(), heading.to_radians(), km / RADIUS_KM);
    let up = libm::sin(p) * libm::cos(d) + libm::cos(p) * libm::sin(d) * libm::cos(h);
    let q = libm::asin(up.clamp(-1.0, 1.0));
    let l = libm::atan2(
        libm::sin(h) * libm::sin(d) * libm::cos(p),
        libm::cos(d) - libm::sin(p) * up,
    );
    let lon = (a.1 + l.to_degrees() + 540.0).rem_euclid(360.0) - 180.0;
    (q.to_degrees(), lon)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_file_holds_the_earth() {
        let e = parse(include_bytes!("../data/earth.bin")).unwrap();
        assert!(e.land.len() > 1000 && e.lakes.len() > 200);
        assert!(e.rivers.iter().any(|r| r.name == "Danube"));
        assert!(e.countries.len() > 200 && e.countries.len() < 256);
        let all = e.land.iter().chain(&e.lakes);
        let all = all.chain(e.rivers.iter().map(|r| &r.path));
        for p in all.chain(e.countries.iter().flat_map(|c| &c.rings)) {
            for (lat, lon) in p.points() {
                assert!(lat.abs() <= 90.0 && lon.abs() <= 180.0);
            }
        }
        assert_eq!(codes().unwrap().len(), HEIGHTS[0] * HEIGHTS[1]);
    }

    #[test]
    fn places_are_what_they_are() {
        for (lat, lon) in [(48.85, 2.35), (-25.0, 134.0), (30.05, 31.0), (-80.0, 0.0)] {
            assert_eq!(cover(lat, lon), Cover::Land, "{lat} {lon}");
        }
        for (lat, lon) in [(45.0, -30.0), (35.0, 18.0), (0.0, 180.0), (0.0, -180.0)] {
            assert_eq!(cover(lat, lon), Cover::Sea, "{lat} {lon}");
        }
        assert_eq!(cover(47.7, -87.5), Cover::Lake, "Lake Superior");
        assert_eq!(cover(48.85, 362.35), Cover::Land, "longitudes wrap");
        let country = |lat, lon| country_at(lat, lon).map(|i| earth().countries[i].code.as_str());
        assert_eq!(country(48.85, 2.35), Some("FRA"));
        assert_eq!(country(-33.0, 147.0), Some("AUS"));
        assert_eq!(country(45.0, -30.0), None);
    }

    #[test]
    fn heights_are_about_right() {
        assert!(elevation(28.0, 86.9) > 4000, "the Himalaya");
        assert!(elevation(46.0, 7.8) > 1500, "the Alps");
        assert!((-20..60).contains(&elevation(52.3, 4.9)), "Amsterdam");
        assert!(elevation(11.35, 142.2) < -5000, "the Mariana Trench");
        assert!((elevation(10.0, 180.0) - elevation(10.0, -180.0)).abs() < 2);
    }

    /// Land is about 29 % of the sphere, and its mean height some 800 m.
    #[test]
    fn the_whole_adds_up() {
        let (mut land, mut all, mut high) = (0.0, 0.0, 0.0);
        for lat in -89..90 {
            let k = f64::from(lat).to_radians().cos();
            for lon in -180..180 {
                all += k;
                if is_land(f64::from(lat), f64::from(lon)) {
                    land += k;
                    high += k * f64::from(elevation(f64::from(lat), f64::from(lon)));
                }
            }
        }
        assert!((0.27..0.31).contains(&(land / all)), "{}", land / all);
        assert!((600.0..1000.0).contains(&(high / land)), "{}", high / land);
    }

    #[test]
    fn a_finer_grid_agrees_with_the_world() {
        let c = Cells::over([60.0, 35.0, -10.0, 30.0], 4096);
        assert_eq!(c.bounds(), [60.0, 35.0, -10.0, 30.0]);
        let fine = c.covers();
        let mut same = 0;
        for k in 0..2000u32 {
            let lat = 35.01 + f64::from(k * 7919 % 2498) / 100.0;
            let lon = -9.99 + f64::from(k * 104_729 % 3998) / 100.0;
            let got = c.index(lat, lon).and_then(|i| fine.get(i)).copied();
            same += u32::from(got == Some(cover(lat, lon) as u8));
        }
        assert!(same > 1950, "{same} of 2000 (coasts differ a little)");
    }

    #[test]
    fn distances_bearings_and_travel_agree() {
        let (london, new_york) = ((51.5, -0.1), (40.7, -74.0));
        let km = distance_km(london, new_york);
        assert!((5500.0..5650.0).contains(&km), "{km}");
        let there = travel(london, bearing(london, new_york), km);
        assert!(distance_km(there, new_york) < 0.01);
        let across = travel((0.0, 179.0), 90.0, 300.0);
        assert!(across.1 < -178.0, "over the date line");
        assert!(distance_km((10.0, 20.0), (10.0, 20.0)) < 1e-9);
    }
}
