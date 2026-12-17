//! Winds aloft and pressure now: the latest NOAA GFS analysis (1 degree),
//! from NOAA's open-data bucket on AWS: the cycle's index file gives each
//! field's byte range, and just those fields are fetched and decoded: the
//! wind at 10 m and at eight pressure levels from 925 to 200 hPa (so a
//! plane's wind is worked out between the two round its height), and
//! sea-level pressure.

use crate::grib;
use crate::net::{self, Cache, Fail};

pub const BUCKET: &str = "https://noaa-gfs-bdp-pds.s3.amazonaws.com";
/// The grid: 360 columns from 0 E, 181 rows from 90 N.
pub const NI: usize = 360;
pub const NJ: usize = 181;

/// A wind level.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    Hpa200,
    Hpa250,
    Hpa300,
    Hpa400,
    Hpa500,
    Hpa700,
    Hpa850,
    Hpa925,
    Surface10m,
}

impl Level {
    /// Highest first.
    pub const ALL: [Level; 9] = [
        Level::Hpa200,
        Level::Hpa250,
        Level::Hpa300,
        Level::Hpa400,
        Level::Hpa500,
        Level::Hpa700,
        Level::Hpa850,
        Level::Hpa925,
        Level::Surface10m,
    ];

    fn index_name(self) -> &'static str {
        match self {
            Level::Hpa200 => "200 mb",
            Level::Hpa250 => "250 mb",
            Level::Hpa300 => "300 mb",
            Level::Hpa400 => "400 mb",
            Level::Hpa500 => "500 mb",
            Level::Hpa700 => "700 mb",
            Level::Hpa850 => "850 mb",
            Level::Hpa925 => "925 mb",
            Level::Surface10m => "10 m above ground",
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Level::Hpa200 => "200 hPa (about 39,000 ft)",
            Level::Hpa250 => "250 hPa (about 34,000 ft)",
            Level::Hpa300 => "300 hPa (about 30,000 ft)",
            Level::Hpa400 => "400 hPa (about 24,000 ft)",
            Level::Hpa500 => "500 hPa (about 18,000 ft)",
            Level::Hpa700 => "700 hPa (about 10,000 ft)",
            Level::Hpa850 => "850 hPa (about 5,000 ft)",
            Level::Hpa925 => "925 hPa (about 2,500 ft)",
            Level::Surface10m => "10 m",
        }
    }

    /// The level's height in the standard atmosphere, m (the ground's
    /// level is taken as sea level).
    pub fn height_m(self) -> f64 {
        match self {
            Level::Hpa200 => 11_784.0,
            Level::Hpa250 => 10_363.0,
            Level::Hpa300 => 9_164.0,
            Level::Hpa400 => 7_185.0,
            Level::Hpa500 => 5_574.0,
            Level::Hpa700 => 3_012.0,
            Level::Hpa850 => 1_457.0,
            Level::Hpa925 => 762.0,
            Level::Surface10m => 10.0,
        }
    }

    /// The name as the wind row says it: "700 hPa", "10 m".
    pub fn short(self) -> &'static str {
        match self {
            Level::Surface10m => "10 m",
            l => l.name().split(" (").next().unwrap_or(""),
        }
    }

    /// The file a cycle's field of this level is cached in.
    fn slug(self) -> &'static str {
        match self {
            Level::Hpa200 => "200",
            Level::Hpa250 => "250",
            Level::Hpa300 => "300",
            Level::Hpa400 => "400",
            Level::Hpa500 => "500",
            Level::Hpa700 => "700",
            Level::Hpa850 => "850",
            Level::Hpa925 => "925",
            Level::Surface10m => "10m",
        }
    }
}

/// The wind at a height, worked out between two model levels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WindAt {
    /// m/s.
    pub speed: f64,
    /// The direction it blows from, degrees.
    pub from: f64,
    /// The levels it lies between, lower first (the same level twice at or
    /// past the top or the bottom).
    pub between: (Level, Level),
}

/// The wind at one level: (u, v) m/s per cell, rows from 90 N, columns
/// east from 0 E.
#[derive(Clone, Debug, PartialEq)]
pub struct WindField {
    pub level: Level,
    pub uv: Vec<[f32; 2]>,
}

/// One analysis.
#[derive(Clone, Debug, PartialEq)]
pub struct Gfs {
    /// The cycle: Unix seconds of its analysis time.
    pub time: f64,
    pub winds: Vec<WindField>,
    /// Mean sea-level pressure, hPa.
    pub pressure: Vec<f32>,
}

/// The grid cell value at (lat, lon), bilinear.
pub fn sample<T: Copy>(grid: &[T], lat: f64, lon: f64, mix: impl Fn(T, T, f32) -> T) -> Option<T> {
    let y = ((90.0 - lat) * (NJ - 1) as f64 / 180.0).clamp(0.0, (NJ - 1) as f64);
    let x = lon.rem_euclid(360.0) * NI as f64 / 360.0;
    let (x0, y0) = (x.floor() as usize % NI, y.floor() as usize);
    let (x1, y1) = ((x0 + 1) % NI, (y0 + 1).min(NJ - 1));
    let (fx, fy) = ((x - x.floor()) as f32, (y - y.floor()) as f32);
    let g = |i: usize, j: usize| grid.get(j * NI + i).copied();
    let top = mix(g(x0, y0)?, g(x1, y0)?, fx);
    let bot = mix(g(x0, y1)?, g(x1, y1)?, fx);
    Some(mix(top, bot, fy))
}

impl Gfs {
    /// The wind at a level and place: (speed m/s, direction it blows
    /// from, degrees).
    pub fn wind(&self, level: Level, lat: f64, lon: f64) -> Option<(f64, f64)> {
        let f = self.winds.iter().find(|w| w.level == level)?;
        let [u, v] = sample(&f.uv, lat, lon, |a, b, t| {
            [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]
        })?;
        let (u, v) = (f64::from(u), f64::from(v));
        Some((
            (u * u + v * v).sqrt(),
            (u.atan2(v).to_degrees() + 180.0).rem_euclid(360.0),
        ))
    }

    /// The wind at `alt_m` above the sea: the (u, v) of the two levels
    /// round it, mixed by height (the lowest or highest level outside them).
    pub fn wind_at(&self, alt_m: f64, lat: f64, lon: f64) -> Option<WindAt> {
        let uv = |l: Level| -> Option<[f64; 2]> {
            let f = self.winds.iter().find(|w| w.level == l)?;
            let [u, v] = sample(&f.uv, lat, lon, |a, b, t| {
                [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]
            })?;
            Some([f64::from(u), f64::from(v)])
        };
        // The levels this analysis has, lowest first.
        let have: Vec<(Level, [f64; 2])> = Level::ALL
            .iter()
            .rev()
            .filter_map(|l| uv(*l).map(|w| (*l, w)))
            .collect();
        let below = have.iter().rev().find(|x| x.0.height_m() <= alt_m);
        let above = have.iter().find(|x| x.0.height_m() > alt_m);
        let (lo, hi) = match (below, above) {
            (Some(a), Some(b)) => (*a, *b),
            (Some(a), None) => (*a, *a),
            (None, Some(b)) => (*b, *b),
            (None, None) => return None,
        };
        let span = hi.0.height_m() - lo.0.height_m();
        let k = if span > 0.0 {
            ((alt_m - lo.0.height_m()) / span).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let u = lo.1[0] + (hi.1[0] - lo.1[0]) * k;
        let v = lo.1[1] + (hi.1[1] - lo.1[1]) * k;
        Some(WindAt {
            speed: (u * u + v * v).sqrt(),
            from: (u.atan2(v).to_degrees() + 180.0).rem_euclid(360.0),
            between: (lo.0, hi.0),
        })
    }

    pub fn pressure_at(&self, lat: f64, lon: f64) -> Option<f64> {
        sample(&self.pressure, lat, lon, |a, b, t| a + (b - a) * t).map(f64::from)
    }
}

/// The byte range of each wanted field in a cycle's index.
pub fn index_ranges(idx: &str, fields: &[String]) -> Result<Vec<(u64, u64)>, String> {
    let lines: Vec<&str> = idx.lines().collect();
    let start = |l: &str| l.split(':').nth(1).and_then(|s| s.parse::<u64>().ok());
    fields
        .iter()
        .map(|f| {
            let i = lines
                .iter()
                .position(|l| l.contains(f.as_str()))
                .ok_or_else(|| format!("gfs index: no {f}"))?;
            let a = lines
                .get(i)
                .and_then(|l| start(l))
                .ok_or("gfs index: bad line")?;
            let b = lines
                .get(i + 1)
                .and_then(|l| start(l))
                .ok_or("gfs index: last field")?;
            Ok((a, b - 1))
        })
        .collect()
}

/// The cycles that may be out by `now`, newest first: (yyyymmdd, hour,
/// Unix time of the analysis). A cycle lands about 3.5 hours after its time.
pub fn cycles(now: f64) -> Vec<(String, u32, f64)> {
    let last = ((now - 3.5 * 3600.0) / 21_600.0).floor() * 21_600.0;
    (0..8)
        .map(|k| {
            let t = last - f64::from(k) * 21_600.0;
            let (y, m, d) = crate::astro::civil((t / 86_400.0).floor() as i64);
            (
                format!("{y:04}{m:02}{d:02}"),
                ((t.rem_euclid(86_400.0)) / 3600.0) as u32,
                t,
            )
        })
        .collect()
}

fn url(day: &str, hour: u32) -> String {
    format!("{BUCKET}/gfs.{day}/{hour:02}/atmos/gfs.t{hour:02}z.pgrb2.1p00.f000")
}

/// The cache file name of field `i` of [`fields`]: "u250", "v10m", "prmsl".
fn field_slug(i: usize) -> String {
    match Level::ALL.get(i / 2) {
        Some(l) => format!(
            "{}{}",
            if i.is_multiple_of(2) { "u" } else { "v" },
            l.slug()
        ),
        None => "prmsl".into(),
    }
}

/// The fields' index names: u and v at each level, then pressure.
fn fields() -> Vec<String> {
    let mut f = Vec::new();
    for l in Level::ALL {
        f.push(format!(":UGRD:{}:anl:", l.index_name()));
        f.push(format!(":VGRD:{}:anl:", l.index_name()));
    }
    f.push(":PRMSL:mean sea level:anl:".into());
    f
}

/// Decodes the fields of one cycle (each a GRIB2 message, in `fields()`'s
/// order).
pub fn decode(time: f64, msgs: &[Vec<u8>]) -> Result<Gfs, String> {
    let mut grids = Vec::new();
    for m in msgs {
        let f = grib::decode(m)?;
        if (f.ni, f.nj) != (NI, NJ) {
            return Err(format!("gfs: a {} x {} grid", f.ni, f.nj));
        }
        grids.push(f.values);
    }
    let mut it = grids.into_iter();
    let mut winds = Vec::new();
    for level in Level::ALL {
        let (Some(u), Some(v)) = (it.next(), it.next()) else {
            return Err("gfs: fields missing".into());
        };
        winds.push(WindField {
            level,
            uv: u.into_iter().zip(v).map(|(u, v)| [u, v]).collect(),
        });
    }
    let pressure = it
        .next()
        .ok_or("gfs: no pressure")?
        .into_iter()
        .map(|p| p / 100.0)
        .collect();
    Ok(Gfs {
        time,
        winds,
        pressure,
    })
}

/// The newest cycle's analysis, its fields cached per cycle.
pub fn fetch_latest(cache: &Cache, now: f64) -> Result<Gfs, Fail> {
    let fields = fields();
    let mut last = Fail::Net("gfs: no cycle found".into());
    for (day, hour, time) in cycles(now) {
        let name = |i: usize| format!("gfs/{day}{hour:02}_{}.grb2", field_slug(i));
        let have = (0..fields.len()).all(|i| cache.written(&name(i)).is_some());
        if !have {
            let u = url(&day, hour);
            let idx = match net::get(&format!("{u}.idx"), &[]) {
                Ok(b) => String::from_utf8_lossy(&b).into_owned(),
                Err(e @ Fail::Http(404 | 403, _)) => {
                    last = e;
                    continue;
                }
                Err(e) => return Err(e),
            };
            for (i, (a, b)) in index_ranges(&idx, &fields)?.into_iter().enumerate() {
                if cache.written(&name(i)).is_none() {
                    let bytes = net::get_range(&u, a, b)?;
                    cache.write(&name(i), &bytes)?;
                }
            }
        }
        let msgs = (0..fields.len())
            .map(|i| {
                cache
                    .read(&name(i))
                    .map(|r| r.0)
                    .ok_or_else(|| format!("gfs: {} unreadable", name(i)))
            })
            .collect::<Result<Vec<_>, _>>()?;
        return Ok(decode(time, &msgs)?);
    }
    Err(last)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn index_lines_give_ranges() {
        let idx = include_str!("../samples/gfs.idx");
        let r = index_ranges(idx, &fields()).unwrap();
        assert_eq!(r.len(), 19);
        assert_eq!(r[0].0, 16540738, "UGRD 200 mb");
        assert_eq!(r[2].0, 17417763, "UGRD 250 mb");
        assert!(r.iter().all(|(a, b)| b > a));
        assert_eq!(r[18].0, 0, "PRMSL is the first field");
        assert_eq!(
            (field_slug(0), field_slug(17), field_slug(18)),
            ("u200".into(), "v10m".into(), "prmsl".into())
        );
    }

    #[test]
    fn cycles_count_back() {
        // 2026-11-15 02:00 UTC: the 18 UTC cycle of the 14th is the newest out.
        let now = crate::astro::iso_unix("2026-11-15T02:00:00Z").unwrap();
        let c = cycles(now);
        assert_eq!((c[0].0.as_str(), c[0].1), ("20261114", 18));
        assert_eq!((c[1].0.as_str(), c[1].1), ("20261114", 12));
    }

    #[test]
    fn winds_sample_and_point() {
        let mut uv = vec![[0f32, 0f32]; NI * NJ];
        // A westerly (blowing toward the east) of 50 m/s at the equator.
        for i in 0..NI {
            uv[90 * NI + i] = [50.0, 0.0];
        }
        let g = Gfs {
            time: 0.0,
            winds: vec![WindField {
                level: Level::Hpa250,
                uv,
            }],
            pressure: vec![1013.0; NI * NJ],
        };
        let (s, d) = g.wind(Level::Hpa250, 0.0, -117.0).unwrap();
        assert!(
            (s - 50.0).abs() < 1e-3 && (d - 270.0).abs() < 1e-6,
            "{s} {d}"
        );
        assert!(g.wind(Level::Hpa300, 0.0, 0.0).is_none());
        assert_eq!(g.pressure_at(32.0, -117.0), Some(1013.0));
    }

    /// A field blowing the same way everywhere at one level.
    fn field(level: Level, u: f32, v: f32) -> WindField {
        WindField {
            level,
            uv: vec![[u, v]; NI * NJ],
        }
    }

    /// 10,500 ft lies between 700 and 500 hPa: the wind there is mixed
    /// from those two by height, not taken from the ground; past the top
    /// or under the bottom it is the nearest level's.
    #[test]
    fn wind_is_mixed_between_the_levels_round_a_height() {
        let g = Gfs {
            time: 0.0,
            winds: vec![
                field(Level::Surface10m, 0.0, -5.0),
                field(Level::Hpa700, 10.0, 0.0),
                field(Level::Hpa500, 30.0, 0.0),
                field(Level::Hpa250, 60.0, 0.0),
            ],
            pressure: vec![1013.0; NI * NJ],
        };
        let alt = 10_500.0 * crate::geo::FT;
        let w = g.wind_at(alt, 32.7, -117.2).unwrap();
        assert_eq!(w.between, (Level::Hpa700, Level::Hpa500));
        let k = (alt - 3_012.0) / (5_574.0 - 3_012.0);
        assert!((w.speed - (10.0 + 20.0 * k)).abs() < 1e-6, "{w:?}");
        assert!((w.from - 270.0).abs() < 1e-6, "a westerly");
        let top = g.wind_at(14_000.0, 0.0, 0.0).unwrap();
        assert_eq!(top.between, (Level::Hpa250, Level::Hpa250));
        assert!((top.speed - 60.0).abs() < 1e-6);
        let ground = g.wind_at(0.0, 0.0, 0.0).unwrap();
        assert_eq!(ground.between, (Level::Surface10m, Level::Surface10m));
        assert!((ground.from - 0.0).abs() < 1e-6, "a northerly");
    }
}
