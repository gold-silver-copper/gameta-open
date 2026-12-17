//! The real ocean the demo dives into, downloaded once: seafloor elevation
//! from the AWS Terrain Tiles (Terrarium encoding, with GEBCO / ETOPO /
//! SRTM15+ bathymetry) through the engine's shared assets, and into this
//! crate's own `data/` sea-surface temperature from NOAA's
//! OISST v2.1 (via the CoastWatch ERDDAP), this week's Argo float profile
//! positions (the Argo GDAC index) and Argo temperature profiles near the
//! two dive sites (Ifremer's ERDDAP).

pub use engine::data::{merc_x, merc_y};
use engine::data::Cache;

const SST: &str = "https://coastwatch.pfeg.noaa.gov/erddap/griddap/ncdcOisst21Agg_LonPM180.csv?sst%5B(2026-10-15T12:00:00Z)%5D%5B0%5D%5B(-89.875):4:(89.875)%5D%5B(-179.875):4:(179.875)%5D";
const ARGO_INDEX: &str = "https://data-argo.ifremer.fr/ar_index_this_week_prof.txt";
const ARGO_ERDDAP: &str = "https://erddap.ifremer.fr/erddap/tabledap/ArgoFloats.csv?pres,temp";

/// One site's mosaic is SITE_TX x SITE_TY Terrarium tiles at zoom 8.
pub const SITE_ZOOM: u32 = 8;
pub const SITE_TX: u32 = 5;
pub const SITE_TY: u32 = 4;
pub const SITE_W: usize = SITE_TX as usize * 256;
pub const SITE_H: usize = SITE_TY as usize * 256;
/// The world's mosaic: zoom 3, 8 x 8 tiles (Web Mercator).
const WORLD_ZOOM: u32 = 3;
pub const WORLD_N: usize = 8 * 256;
pub const SST_W: usize = 360;
pub const SST_H: usize = 180;
pub const MAX_FLOATS: usize = 16384;

/// A dive site: where it is, the tiles around it, and what Argo measured
/// near it.
pub struct SiteDef {
    pub name: &'static str,
    /// The point of interest (degrees).
    pub lat: f32,
    pub lon: f32,
    /// Top-left tile of the mosaic.
    tile: (u32, u32),
    /// Argo search box: lat0, lat1, lon0, lon1, and the months searched.
    argo: [f32; 4],
    argo_time: (&'static str, &'static str),
    /// Published bottom-water temperature (deg C) below Argo's 2000 m.
    pub deep_c: f32,
}

/// Challenger Deep, the deepest known point of the ocean, in the Mariana
/// Trench; and the TAG hydrothermal field on the Mid-Atlantic Ridge.
pub const SITES: [SiteDef; 2] = [
    SiteDef {
        name: "CHALLENGER DEEP",
        lat: 11.373,
        lon: 142.592,
        tile: (227, 118),
        argo: [9.0, 14.0, 139.0, 146.0],
        argo_time: ("2026-08-01T00:00:00Z", "2026-11-01T00:00:00Z"),
        deep_c: 2.4,
    },
    SiteDef {
        name: "TAG VENT FIELD",
        lat: 26.137,
        lon: -44.827,
        tile: (94, 107),
        argo: [23.0, 29.0, -48.0, -41.0],
        argo_time: ("2026-05-01T00:00:00Z", "2026-11-01T00:00:00Z"),
        deep_c: 2.7,
    },
];

pub const TRENCH: usize = 0;
pub const RIDGE: usize = 1;

/// A site's seafloor, in km (negative below sea level), and where in it
/// the point of interest and the deepest point near it are.
pub struct Site {
    pub km: Vec<f32>,
    /// Pixel of the point of interest.
    pub poi: [f32; 2],
    /// Pixel of the deepest sample within ~20 km of it, and its depth (m).
    pub deepest: [f32; 2],
    pub deepest_m: f32,
    /// Kilometres per pixel at the site's latitude (Mercator is conformal).
    pub km_per_px: f32,
    /// Mean temperature (deg C) by depth: index i is 20 m * i, up to 2000 m.
    pub profile: Vec<f32>,
    pub profiles: usize,
    pub deep_c: f32,
}

impl Site {
    /// The water temperature at `depth_m`, and whether Argo measured it
    /// (false: interpolated towards the published bottom-water value).
    pub fn temperature(&self, depth_m: f32) -> (f32, bool) {
        let i = (depth_m / 20.0).max(0.0);
        let last = self.profile.len().saturating_sub(1);
        if self.profile.is_empty() {
            return (self.deep_c, false);
        }
        if (i as usize) < last {
            let a = self.profile.get(i as usize).copied().unwrap_or(self.deep_c);
            let b = self.profile.get(i as usize + 1).copied().unwrap_or(a);
            return (a + (b - a) * i.fract(), true);
        }
        let end = self.profile.get(last).copied().unwrap_or(self.deep_c);
        let deep_from = last as f32 * 20.0;
        let k = ((depth_m - deep_from) / 2500.0).clamp(0.0, 1.0);
        (end + (self.deep_c - end) * k, false)
    }
}

pub struct Ocean {
    pub sites: Vec<Site>,
    /// Elevation of the whole Earth in km, Web Mercator, WORLD_N square.
    pub world: Vec<f32>,
    /// Sea-surface temperature (deg C), 1 degree, row 0 = 89.5 S; NaN on land.
    pub sst: Vec<f32>,
    pub sst_date: String,
    /// This week's Argo profiles: lat, lon (degrees), days before the newest.
    pub floats: Vec<[f32; 4]>,
}

fn cache() -> Cache {
    Cache::new(std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("data"))
}

/// Terrarium tiles x0..x0+nx, y0..y0+ny at `zoom` as one mosaic, in km
/// (the shared elevation every screen draws on).
fn mosaic(zoom: u32, x0: u32, y0: u32, nx: u32, ny: u32) -> Result<Vec<f32>, String> {
    Ok(engine::assets::elevation(zoom, x0, y0, nx, ny)?.into_iter().map(|m| m / 1000.0).collect())
}

fn site(def: &SiteDef) -> Result<Site, String> {
    let (tx, ty) = def.tile;
    let km = mosaic(SITE_ZOOM, tx, ty, SITE_TX, SITE_TY)?;
    let poi = [
        (merc_x(def.lon, SITE_ZOOM) - tx as f32) * 256.0,
        (merc_y(def.lat, SITE_ZOOM) - ty as f32) * 256.0,
    ];
    let km_per_px = 40075.016 * def.lat.to_radians().cos() / (256.0 * (1u32 << SITE_ZOOM) as f32);
    // The deepest sample within ~20 km of the point of interest.
    let r = (20.0 / km_per_px) as i32;
    let mut deepest = (poi, f32::MAX);
    for dy in -r..=r {
        for dx in -r..=r {
            let (x, y) = (poi[0] as i32 + dx, poi[1] as i32 + dy);
            if x < 0 || y < 0 || x >= SITE_W as i32 || y >= SITE_H as i32 || dx * dx + dy * dy > r * r {
                continue;
            }
            if let Some(&v) = km.get(y as usize * SITE_W + x as usize)
                && v < deepest.1
            {
                deepest = ([x as f32 + 0.5, y as f32 + 0.5], v);
            }
        }
    }
    let (profile, profiles) = argo_profile(def).unwrap_or_else(|e| {
        eprintln!("argo profile for {}: {e}", def.name);
        (Vec::new(), 0)
    });
    Ok(Site {
        km,
        poi,
        deepest: deepest.0,
        deepest_m: -deepest.1 * 1000.0,
        km_per_px,
        profile,
        profiles,
        deep_c: def.deep_c,
    })
}

/// Argo temperature (deg C) averaged in 20 m bins from 0 to 2000 m over
/// every profile in the site's box and months, and how many profiles.
fn argo_profile(def: &SiteDef) -> Result<(Vec<f32>, usize), String> {
    let [la0, la1, lo0, lo1] = def.argo;
    let url = format!(
        "{ARGO_ERDDAP},time&latitude%3E={la0}&latitude%3C={la1}&longitude%3E={lo0}&longitude%3C={lo1}&time%3E={}&time%3C={}",
        def.argo_time.0, def.argo_time.1
    );
    let bytes = cache().get(&format!("argo_{}.csv", def.name.to_lowercase().replace(' ', "_")), &url)?;
    let text = String::from_utf8_lossy(&bytes);
    const BINS: usize = 101;
    let mut sum = vec![(0.0f64, 0u32); BINS];
    let mut times = std::collections::HashSet::new();
    for line in text.lines().skip(2) {
        let mut f = line.split(',');
        let (Some(p), Some(t), Some(when)) = (f.next(), f.next(), f.next()) else {
            continue;
        };
        let (Ok(p), Ok(t)) = (p.parse::<f64>(), t.parse::<f64>()) else {
            continue;
        };
        if !t.is_finite() || !(-3.0..40.0).contains(&t) {
            continue;
        }
        times.insert(when.to_string());
        // 1 dbar is close to 1 m of seawater (within 1% above 2000 m).
        let bin = (p * 0.99 / 20.0).round() as usize;
        if let Some(s) = sum.get_mut(bin) {
            s.0 += t;
            s.1 += 1;
        }
    }
    let mut out: Vec<f32> = Vec::with_capacity(BINS);
    for (s, n) in &sum {
        if *n > 0 {
            out.push((*s / f64::from(*n)) as f32);
        } else if let Some(&last) = out.last() {
            out.push(last);
        } else {
            out.push(f32::NAN);
        }
    }
    // Fill a missing top from the first measured bin.
    let first = out.iter().copied().find(|v| v.is_finite()).ok_or("no measurements")?;
    for v in out.iter_mut() {
        if !v.is_finite() {
            *v = first;
        }
    }
    // Trim the end where no profile reached.
    while sum.len() > 1 && sum.last().is_some_and(|s| s.1 == 0) {
        sum.pop();
        out.pop();
    }
    Ok((out, times.len()))
}

fn sst() -> Result<(Vec<f32>, String), String> {
    let bytes = cache().get("oisst.csv", SST)?;
    let text = String::from_utf8_lossy(&bytes);
    let mut grid = vec![f32::NAN; SST_W * SST_H];
    let mut date = String::new();
    for line in text.lines().skip(2) {
        let f: Vec<&str> = line.split(',').collect();
        let (Some(when), Some(lat), Some(lon), Some(v)) = (f.first(), f.get(2), f.get(3), f.get(4)) else {
            continue;
        };
        let (Ok(lat), Ok(lon)) = (lat.parse::<f32>(), lon.parse::<f32>()) else {
            continue;
        };
        if date.is_empty() {
            date = when.get(..10).unwrap_or("").to_string();
        }
        let v = v.parse::<f32>().unwrap_or(f32::NAN);
        let (x, y) = ((lon + 180.0).floor() as usize, (lat + 90.0).floor() as usize);
        if let Some(slot) = grid.get_mut(y * SST_W + x.min(SST_W - 1)) {
            *slot = v;
        }
    }
    if grid.iter().all(|v| v.is_nan()) {
        return Err("oisst.csv: no values".into());
    }
    Ok((grid, date))
}

fn floats() -> Result<Vec<[f32; 4]>, String> {
    let bytes = cache().get("argo_index_week.txt", ARGO_INDEX)?;
    let text = String::from_utf8_lossy(&bytes);
    let mut rows: Vec<(f32, f32, f64)> = Vec::new();
    for line in text.lines().filter(|l| !l.starts_with('#')).skip(1) {
        let f: Vec<&str> = line.split(',').collect();
        let (Some(date), Some(lat), Some(lon)) = (f.get(1), f.get(2), f.get(3)) else {
            continue;
        };
        let (Ok(lat), Ok(lon)) = (lat.parse::<f32>(), lon.parse::<f32>()) else {
            continue;
        };
        // yyyymmddhhmmss, as days since year 0 (good enough to order a week).
        let d = |a: usize, b: usize| date.get(a..b).and_then(|s| s.parse::<f64>().ok()).unwrap_or(0.0);
        let days = d(0, 4) * 365.25 + d(4, 6) * 30.44 + d(6, 8) + d(8, 10) / 24.0;
        rows.push((lat, lon, days));
    }
    let newest = rows.iter().map(|r| r.2).fold(f64::MIN, f64::max);
    Ok(rows
        .into_iter()
        .take(MAX_FLOATS)
        .map(|(la, lo, d)| [la, lo, (newest - d) as f32, 0.0])
        .collect())
}

pub fn load() -> Result<Ocean, String> {
    let started = std::time::Instant::now();
    let sites = SITES.iter().map(site).collect::<Result<Vec<_>, _>>()?;
    let world = mosaic(WORLD_ZOOM, 0, 0, 8, 8)?;
    let (sst, sst_date) = sst()?;
    let floats = floats().unwrap_or_else(|e| {
        eprintln!("argo floats: {e}");
        Vec::new()
    });
    for (s, d) in sites.iter().zip(&SITES) {
        eprintln!(
            "{}: deepest {:.0} m, {} Argo profiles to {} m",
            d.name,
            s.deepest_m,
            s.profiles,
            s.profile.len().saturating_sub(1) * 20
        );
    }
    eprintln!(
        "ocean data: SST {sst_date}, {} Argo profiles this week; {:.1}s",
        floats.len(),
        started.elapsed().as_secs_f32()
    );
    Ok(Ocean {
        sites,
        world,
        sst,
        sst_date,
        floats,
    })
}

/// Pressure (bar, absolute) at `depth_m`: Saunders (1981), depth to
/// pressure at latitude `lat`, plus the atmosphere.
pub fn pressure_bar(depth_m: f32, lat: f32) -> f32 {
    let s = lat.to_radians().sin();
    let c1 = (5.92 + 5.25 * s * s) * 1e-3;
    let c2 = 2.21e-6;
    let z = depth_m.max(0.0);
    let a = 1.0 - c1;
    let dbar = (a - (a * a - 4.0 * c2 * z).max(0.0).sqrt()) / (2.0 * c2);
    1.01325 + dbar / 10.0
}

/// Fraction of surface sunlight left at `depth_m` in clear ocean water
/// (blue light, Kd = 0.035 per metre).
pub fn light(depth_m: f32) -> f32 {
    (-0.035 * depth_m.max(0.0)).exp()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pressure_grows_about_a_bar_per_ten_metres() {
        assert!((pressure_bar(0.0, 11.0) - 1.013).abs() < 0.01);
        let p10 = pressure_bar(10.0, 11.0);
        assert!((p10 - 2.02).abs() < 0.05, "{p10}");
        // Challenger Deep: about 1,100 bar.
        let deep = pressure_bar(10_900.0, 11.4);
        assert!((1050.0..1150.0).contains(&deep), "{deep}");
    }

    #[test]
    fn temperature_falls_through_the_profile_to_the_deep_value() {
        let s = Site {
            km: Vec::new(),
            poi: [0.0; 2],
            deepest: [0.0; 2],
            deepest_m: 0.0,
            km_per_px: 1.0,
            profile: vec![28.0, 20.0, 10.0, 4.0],
            profiles: 1,
            deep_c: 2.0,
        };
        assert_eq!(s.temperature(0.0), (28.0, true));
        assert!((s.temperature(30.0).0 - 15.0).abs() < 1e-4);
        assert!(!s.temperature(5000.0).1);
        assert!((s.temperature(9000.0).0 - 2.0).abs() < 1e-4);
    }
}
