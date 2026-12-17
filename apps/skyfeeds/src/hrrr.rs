//! High-resolution US weather now: the analysis of NOAA's High-Resolution
//! Rapid Refresh (HRRR), a 3 km model of the lower 48 run every hour, from
//! NOAA's open-data bucket on AWS (NOAA Open Data Dissemination: free to
//! use, credit asked for, no NOAA endorsement implied, and what is derived
//! here, like the turbulence index, is not to be shown as NOAA's own). As with GFS, the cycle's index gives each
//! field's byte range and only those fields are fetched: winds at 10 m and
//! at 850 to 250 hPa (the jet), gusts, cloud cover (total, low, middle,
//! high), cloud ceiling, visibility, composite radar reflectivity, and the
//! precipitation rate (from the cycle's one-hour forecast: the analysis
//! itself carries none).
//!
//! HRRR carries no clear-air turbulence field, so [`Hrrr::turbulence`]
//! works out Ellrod's index (TI1, vertical wind shear times deformation)
//! between 300 and 250 hPa, where jet-stream turbulence lives.
//!
//! The grid is 1799 x 1059 Lambert conformal points; each field is kept as
//! `f32`: 7.6 MB a field, 160 MB for all 21.

use crate::grib::{self, Bounds, Field};
use crate::net::{self, Cache, Fail};

pub const BUCKET: &str = "https://noaa-hrrr-bdp-pds.s3.amazonaws.com";
pub const CREDIT: &str = "NOAA HRRR (NOAA Open Data Dissemination on AWS)";
pub const NI: usize = 1799;
pub const NJ: usize = 1059;

/// A wind level.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Level {
    Surface10m,
    Hpa850,
    Hpa700,
    Hpa500,
    Hpa300,
    Hpa250,
}

impl Level {
    pub const ALL: [Level; 6] = [
        Level::Surface10m,
        Level::Hpa850,
        Level::Hpa700,
        Level::Hpa500,
        Level::Hpa300,
        Level::Hpa250,
    ];

    fn index_name(self) -> &'static str {
        match self {
            Level::Surface10m => "10 m above ground",
            Level::Hpa850 => "850 mb",
            Level::Hpa700 => "700 mb",
            Level::Hpa500 => "500 mb",
            Level::Hpa300 => "300 mb",
            Level::Hpa250 => "250 mb",
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Level::Surface10m => "10 m",
            Level::Hpa850 => "850 hPa (about 5,000 ft)",
            Level::Hpa700 => "700 hPa (about 10,000 ft)",
            Level::Hpa500 => "500 hPa (about 18,000 ft)",
            Level::Hpa300 => "300 hPa (about 30,000 ft)",
            Level::Hpa250 => "250 hPa (about 34,000 ft)",
        }
    }

    /// The level's height in the standard atmosphere, metres.
    pub fn standard_m(self) -> f64 {
        match self {
            Level::Surface10m => 10.0,
            Level::Hpa850 => 1457.0,
            Level::Hpa700 => 3012.0,
            Level::Hpa500 => 5574.0,
            Level::Hpa300 => 9164.0,
            Level::Hpa250 => 10_363.0,
        }
    }
}

/// A field the analysis holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Which {
    /// Composite (column-maximum) radar reflectivity, dBZ.
    Reflectivity,
    /// Surface visibility, metres.
    Visibility,
    /// Surface wind gust, m/s.
    Gust,
    /// Cloud cover, percent: the whole sky, and the low, middle and high
    /// layers.
    CloudTotal,
    CloudLow,
    CloudMid,
    CloudHigh,
    /// The cloud ceiling's height, metres above sea level; missing (NaN)
    /// where there is no ceiling.
    Ceiling,
    /// Precipitation rate, mm/h (valid an hour after the analysis).
    PrecipRate,
    /// A wind component along the grid's x (`U`) or y (`V`) axis, m/s: turn
    /// them with [`grib::Grid::to_earth`], as [`Hrrr::wind`] does.
    U(Level),
    V(Level),
}

impl Which {
    /// Every field, in the order they are fetched.
    pub fn all() -> Vec<Which> {
        let mut w = vec![
            Which::Reflectivity,
            Which::Visibility,
            Which::Gust,
            Which::CloudTotal,
            Which::CloudLow,
            Which::CloudMid,
            Which::CloudHigh,
            Which::Ceiling,
            Which::PrecipRate,
        ];
        for l in Level::ALL {
            w.push(Which::U(l));
            w.push(Which::V(l));
        }
        w
    }

    /// Its line in the index, and whether it is in the one-hour forecast
    /// file rather than the analysis.
    fn index(self) -> (String, bool) {
        let f = |s: &str| (format!(":{s}:anl:"), false);
        match self {
            Which::Reflectivity => f("REFC:entire atmosphere"),
            Which::Visibility => f("VIS:surface"),
            Which::Gust => f("GUST:surface"),
            Which::CloudTotal => f("TCDC:entire atmosphere"),
            Which::CloudLow => f("LCDC:low cloud layer"),
            Which::CloudMid => f("MCDC:middle cloud layer"),
            Which::CloudHigh => f("HCDC:high cloud layer"),
            Which::Ceiling => f("HGT:cloud ceiling"),
            Which::PrecipRate => (":PRATE:surface:1 hour fcst:".into(), true),
            Which::U(l) => f(&format!("UGRD:{}", l.index_name())),
            Which::V(l) => f(&format!("VGRD:{}", l.index_name())),
        }
    }
}

/// Grid points either side over which [`Hrrr::turbulence`] measures the
/// deformation: 4 x 3 km, so 24 km across.
const SPAN: usize = 4;

/// Clear-air turbulence between 300 and 250 hPa.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cat {
    /// Ellrod's TI1, 1e-7 / s^2.
    pub ti1: f64,
    /// Vertical wind shear, (m/s) per km.
    pub shear: f64,
    /// Deformation of the layer's mean wind, 1e-5 / s.
    pub deformation: f64,
}

impl Cat {
    /// In words, by Ellrod and Knapp's (1992) thresholds.
    pub fn severity(&self) -> &'static str {
        match self.ti1 {
            t if t < 4.0 => "smooth",
            t if t < 8.0 => "light",
            t if t < 12.0 => "moderate",
            _ => "severe",
        }
    }
}

/// One HRRR analysis.
#[derive(Clone, Debug, PartialEq)]
pub struct Hrrr {
    /// The cycle: Unix seconds of its analysis time.
    pub time: f64,
    pub fields: Vec<(Which, Field)>,
}

impl Hrrr {
    pub fn field(&self, which: Which) -> Option<&Field> {
        self.fields.iter().find(|f| f.0 == which).map(|f| &f.1)
    }

    fn at(&self, which: Which, lat: f64, lon: f64) -> Option<f64> {
        let v = self.field(which)?.sample(lat, lon)?;
        (!v.is_nan()).then_some(f64::from(v))
    }

    /// Whether (lat, lon) lies on the grid.
    pub fn covers(&self, lat: f64, lon: f64) -> bool {
        self.field(Which::Reflectivity)
            .and_then(|f| f.sample(lat, lon))
            .is_some()
    }

    /// The wind at a level and place: (east, north) m/s.
    pub fn wind(&self, level: Level, lat: f64, lon: f64) -> Option<(f64, f64)> {
        let u = self.at(Which::U(level), lat, lon)?;
        let v = self.at(Which::V(level), lat, lon)?;
        Some(self.field(Which::U(level))?.grid.to_earth(lon, u, v))
    }

    pub fn visibility_m(&self, lat: f64, lon: f64) -> Option<f64> {
        self.at(Which::Visibility, lat, lon)
    }

    pub fn gust(&self, lat: f64, lon: f64) -> Option<f64> {
        self.at(Which::Gust, lat, lon)
    }

    /// The whole sky's cloud cover, percent.
    pub fn cloud_cover(&self, lat: f64, lon: f64) -> Option<f64> {
        self.at(Which::CloudTotal, lat, lon)
    }

    /// Low, middle and high cloud cover, percent.
    pub fn cloud_layers(&self, lat: f64, lon: f64) -> Option<[f64; 3]> {
        Some([
            self.at(Which::CloudLow, lat, lon)?,
            self.at(Which::CloudMid, lat, lon)?,
            self.at(Which::CloudHigh, lat, lon)?,
        ])
    }

    pub fn reflectivity_dbz(&self, lat: f64, lon: f64) -> Option<f64> {
        self.at(Which::Reflectivity, lat, lon)
    }

    /// The cloud ceiling, metres above sea level; `None` off the grid or
    /// where there is no ceiling (tell them apart with [`Hrrr::covers`]).
    pub fn ceiling_m(&self, lat: f64, lon: f64) -> Option<f64> {
        self.at(Which::Ceiling, lat, lon)
    }

    pub fn precip_mm_h(&self, lat: f64, lon: f64) -> Option<f64> {
        self.at(Which::PrecipRate, lat, lon)
    }

    /// A field on a `w` x `h` equirectangular raster over `b`, rows from
    /// the north, NaN off the grid or where missing (wind components as
    /// the grid gives them).
    pub fn drape(&self, which: Which, b: Bounds, w: usize, h: usize) -> Option<Vec<f32>> {
        Some(self.field(which)?.resample(b, w, h))
    }

    /// Clear-air turbulence at the grid point nearest (lat, lon).
    pub fn turbulence(&self, lat: f64, lon: f64) -> Option<Cat> {
        let (x, y) = self.field(Which::U(Level::Hpa300))?.grid.locate(lat, lon)?;
        let (x, y) = (x.round(), y.round());
        if x < 0.0 || y < 0.0 {
            return None;
        }
        self.cat_at(x as usize, y as usize)
    }

    /// Ellrod's TI1 (1e-7 / s^2) over the whole grid, NaN at its edge.
    pub fn turbulence_field(&self) -> Option<Field> {
        let base = self.field(Which::U(Level::Hpa300))?;
        let mut values = Vec::with_capacity(base.ni * base.nj);
        for j in 0..base.nj {
            for i in 0..base.ni {
                values.push(self.cat_at(i, j).map_or(f32::NAN, |c| c.ti1 as f32));
            }
        }
        Some(Field {
            values,
            ..base.clone()
        })
    }

    fn cat_at(&self, i: usize, j: usize) -> Option<Cat> {
        let (lo, hi) = (Level::Hpa300, Level::Hpa250);
        let [u1, v1, u2, v2] =
            [Which::U(lo), Which::V(lo), Which::U(hi), Which::V(hi)].map(|w| self.field(w));
        let (u1, v1, u2, v2) = (u1?, v1?, u2?, v2?);
        let get = |f: &Field, i: usize, j: usize| f.at(i, j).map(f64::from);
        // The layer's mean wind, along the grid's axes.
        let mean = |i: usize, j: usize| -> Option<(f64, f64)> {
            Some((
                (get(u1, i, j)? + get(u2, i, j)?) / 2.0,
                (get(v1, i, j)? + get(v2, i, j)?) / 2.0,
            ))
        };
        // Differences across SPAN points either side: Ellrod's index is
        // made for synoptic scales, and 3 km differences catch the noise of
        // every hill.
        let (west, east) = (mean(i.checked_sub(SPAN)?, j)?, mean(i + SPAN, j)?);
        let (south, north) = (mean(i, j.checked_sub(SPAN)?)?, mean(i, j + SPAN)?);
        let (lat, _) = u1.grid.latlon(i as f64, j as f64);
        let (sx, sy) = u1.grid.step_m(lat);
        let (sx, sy) = (2.0 * SPAN as f64 * sx, 2.0 * SPAN as f64 * sy);
        let (dudx, dvdx) = ((east.0 - west.0) / sx, (east.1 - west.1) / sx);
        let (dudy, dvdy) = ((north.0 - south.0) / sy, (north.1 - south.1) / sy);
        let deformation = (dudx - dvdy).hypot(dvdx + dudy);
        let dz = hi.standard_m() - lo.standard_m();
        let shear = (get(u2, i, j)? - get(u1, i, j)?).hypot(get(v2, i, j)? - get(v1, i, j)?) / dz;
        Some(Cat {
            ti1: shear * deformation * 1e7,
            shear: shear * 1000.0,
            deformation: deformation * 1e5,
        })
    }
}

/// The cycles that may be out by `now`, newest first: (yyyymmdd, hour,
/// Unix time of the analysis). A cycle lands about 50 minutes after its
/// time.
pub fn cycles(now: f64) -> Vec<(String, u32, f64)> {
    let last = ((now - 45.0 * 60.0) / 3600.0).floor() * 3600.0;
    (0..4)
        .map(|k| {
            let t = last - f64::from(k) * 3600.0;
            let (y, m, d) = crate::astro::civil((t / 86_400.0).floor() as i64);
            (
                format!("{y:04}{m:02}{d:02}"),
                (t.rem_euclid(86_400.0) / 3600.0) as u32,
                t,
            )
        })
        .collect()
}

/// A cycle's analysis file (`forecast` false) or one-hour forecast.
fn url(day: &str, hour: u32, forecast: bool) -> String {
    let f = if forecast { 1 } else { 0 };
    format!("{BUCKET}/hrrr.{day}/conus/hrrr.t{hour:02}z.wrfsfcf{f:02}.grib2")
}

/// Decodes one cycle's fields (each a GRIB2 message), in their units.
pub fn decode(time: f64, msgs: &[(Which, Vec<u8>)]) -> Result<Hrrr, String> {
    let mut fields = Vec::new();
    for (which, m) in msgs {
        let mut f = grib::decode(m)?;
        if (f.ni, f.nj) != (NI, NJ) {
            return Err(format!("hrrr: a {} x {} grid", f.ni, f.nj));
        }
        if *which == Which::PrecipRate {
            // kg/m^2/s of water is mm/s.
            f.values.iter_mut().for_each(|v| *v *= 3600.0);
        }
        fields.push((*which, f));
    }
    Ok(Hrrr { time, fields })
}

/// The newest cycle's analysis, its fields cached per cycle (older cycles'
/// files are removed once a newer one is read). The one-hour forecast,
/// and so the rain rate, lands a few minutes after the analysis: until it
/// does, the newest cycle comes without [`Which::PrecipRate`], and a later
/// call fetches just that.
pub fn fetch_latest(cache: &Cache, now: f64) -> Result<Hrrr, Fail> {
    let all = Which::all();
    let mut last = Fail::Net("hrrr: no cycle found".into());
    for (day, hour, time) in cycles(now) {
        let stem = format!("{day}{hour:02}");
        let name = |i: usize| format!("hrrr/{stem}_{i}.grb2");
        for forecast in [false, true] {
            let mine: Vec<(usize, String)> = all
                .iter()
                .enumerate()
                .filter(|(i, w)| w.index().1 == forecast && cache.written(&name(*i)).is_none())
                .map(|(i, w)| (i, w.index().0))
                .collect();
            if mine.is_empty() {
                continue;
            }
            let u = url(&day, hour, forecast);
            let idx = match net::get(&format!("{u}.idx"), &[]) {
                Ok(b) => String::from_utf8_lossy(&b).into_owned(),
                Err(e @ (Fail::Http(404, _) | Fail::Refused(_))) => {
                    last = e;
                    break;
                }
                Err(e) => return Err(e),
            };
            let names: Vec<String> = mine.iter().map(|m| m.1.clone()).collect();
            for ((i, _), (a, b)) in mine.iter().zip(crate::gfs::index_ranges(&idx, &names)?) {
                cache.write(&name(*i), &net::get_range(&u, a, b)?)?;
            }
        }
        let msgs: Vec<(Which, Vec<u8>)> = all
            .iter()
            .enumerate()
            .filter_map(|(i, w)| Some((*w, cache.read(&name(i))?.0)))
            .collect();
        if msgs.iter().any(|m| m.0 == Which::Reflectivity) {
            if msgs.len() + 1 < all.len() {
                return Err(Fail::Parse(format!("hrrr: {stem}: fields missing")));
            }
            prune(cache, &stem);
            return Ok(decode(time, &msgs)?);
        }
    }
    Err(last)
}

/// Removes the cached files of every cycle but `stem`'s.
fn prune(cache: &Cache, stem: &str) {
    let Ok(dir) = std::fs::read_dir(cache.path("hrrr")) else {
        return;
    };
    for e in dir.flatten() {
        if !e.file_name().to_string_lossy().starts_with(stem) {
            let _ = std::fs::remove_file(e.path());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn refc() -> Field {
        grib::decode(include_bytes!("../samples/hrrr_refc.grib2")).unwrap()
    }

    /// The recorded composite reflectivity of the 05 UTC cycle of
    /// 2026-11-15: the Lambert grid lands its corners where NOAA says, and a
    /// storm on the Texas coast shows (MRMS saw 55 dBZ there at 06:50).
    #[test]
    fn the_lambert_grid_reads() {
        let f = refc();
        assert_eq!((f.ni, f.nj), (NI, NJ));
        // The first point is the south-west corner.
        let (lat, lon) = f.grid.latlon(0.0, 0.0);
        assert!((lat - 21.138123).abs() < 1e-6 && (lon + 122.719528).abs() < 1e-6);
        // NOAA's corners: the north-east one.
        let (lat, lon) = f.grid.latlon((NI - 1) as f64, (NJ - 1) as f64);
        assert!(
            (lat - 47.8424).abs() < 1e-3 && (lon + 60.9168).abs() < 1e-3,
            "{lat} {lon}"
        );
        // locate inverts latlon.
        let (i, j) = f.grid.locate(32.72, -117.16).unwrap();
        let (lat, lon) = f.grid.latlon(i, j);
        assert!((lat - 32.72).abs() < 1e-9 && (lon + 117.16).abs() < 1e-9);
        // About 3 km a step near the tangent latitude.
        let (sx, sy) = f.grid.step_m(38.5);
        assert!(
            (sx - 3000.0).abs() < 1.0 && (sy - 3000.0).abs() < 1.0,
            "{sx} {sy}"
        );
        // Off the grid: the middle of the Pacific, and Europe.
        assert_eq!(f.sample(30.0, -150.0), None);
        assert_eq!(f.sample(50.0, 10.0), None);
        let storm = (0..40)
            .flat_map(|a| (0..40).map(move |b| (27.5 + a as f64 * 0.02, -97.0 + b as f64 * 0.02)))
            .filter_map(|(lat, lon)| f.sample(lat, lon))
            .fold(f32::MIN, f32::max);
        let sd = f.sample(32.72, -117.16).unwrap();
        println!("hrrr: {storm} dBZ off Texas, {sd} at San Diego");
        assert!(storm > 35.0, "{storm}");
        assert!(sd < 10.0, "{sd}");
    }

    /// Grid-relative winds turn by n (lon - LoV): a wind along the grid's y
    /// axis is due north at LoV and leans east of north east of it.
    #[test]
    fn grid_winds_turn_to_earth() {
        let g = refc().grid;
        let (u, v) = g.to_earth(-97.5, 0.0, 10.0);
        assert!(u.abs() < 1e-9 && (v - 10.0).abs() < 1e-9);
        let (u, v) = g.to_earth(-117.16, 0.0, 10.0);
        // n = sin 38.5 = 0.6225: 12.2 degrees west of north at San Diego.
        let a = u.atan2(v).to_degrees();
        assert!((a + 0.6225 * 19.66).abs() < 0.05, "{a}");
        // Turning keeps the speed.
        assert!(((u * u + v * v).sqrt() - 10.0).abs() < 1e-9);
    }

    /// Ellrod's index from a made-up shear and stretch: winds that grow
    /// eastward (u = 1e-4 x per metre) and 12 m/s stronger at 250 hPa.
    #[test]
    fn turbulence_is_shear_times_deformation() {
        let base = refc();
        let blank = Field {
            values: vec![0.0; NI * NJ],
            ..base.clone()
        };
        let (si, _) = base.grid.step_m(38.5);
        let ramp = |add: f32| Field {
            values: (0..NI * NJ)
                .map(|k| (k % NI) as f32 * si as f32 * 1e-4 + add)
                .collect(),
            ..base.clone()
        };
        let h = Hrrr {
            time: 0.0,
            fields: vec![
                (Which::U(Level::Hpa300), ramp(20.0)),
                (Which::U(Level::Hpa250), ramp(32.0)),
                (Which::V(Level::Hpa300), blank.clone()),
                (Which::V(Level::Hpa250), blank),
            ],
        };
        let c = h.turbulence(38.5, -97.5).unwrap();
        // Shear 12 m/s over 1199 m, deformation 1e-4 / s.
        assert!((c.shear - 12.0 / 1.199).abs() < 1e-3, "{c:?}");
        assert!((c.deformation - 10.0).abs() < 0.01, "{c:?}");
        assert!((c.ti1 - 12.0 / 1199.0 * 1e-4 * 1e7).abs() < 0.02, "{c:?}");
        assert_eq!(c.severity(), "moderate");
        assert!(h.turbulence(30.0, -150.0).is_none(), "off the grid");
        assert!(h.wind(Level::Hpa250, 38.5, -97.5).is_some());
        assert!(h.wind(Level::Hpa500, 38.5, -97.5).is_none(), "not fetched");
    }

    #[test]
    fn index_lines_name_every_field() {
        let names: Vec<String> = Which::all().iter().map(|w| w.index().0).collect();
        assert_eq!(names.len(), 21);
        assert!(names.contains(&":UGRD:250 mb:anl:".to_string()));
        assert!(names.contains(&":HGT:cloud ceiling:anl:".to_string()));
        assert!(
            url("20261115", 5, true).ends_with("hrrr.20261115/conus/hrrr.t05z.wrfsfcf01.grib2")
        );
    }

    #[test]
    fn cycles_count_back() {
        // 06:51 UTC: the 06 UTC cycle may be out (they land 50 to 55
        // minutes after), else the 05.
        let now = crate::astro::iso_unix("2026-11-15T06:51:00Z").unwrap();
        let c = cycles(now);
        assert_eq!((c[0].0.as_str(), c[0].1), ("20261115", 6));
        assert_eq!((c[1].0.as_str(), c[1].1), ("20261115", 5));
        let now = crate::astro::iso_unix("2026-11-15T00:30:00Z").unwrap();
        assert_eq!(
            (cycles(now)[0].0.as_str(), cycles(now)[0].1),
            ("20261114", 23)
        );
    }
}
