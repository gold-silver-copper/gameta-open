//! Radar now, at 1 km: NOAA's Multi-Radar Multi-Sensor (MRMS) mosaic of
//! every US weather radar, a new map every two minutes, from NOAA's
//! open-data bucket on AWS (NOAA Open Data Dissemination: free to use,
//! credit asked for, no NOAA endorsement implied). Each map is one gzipped GRIB2 file on a 7000 x
//! 3500 latitude-longitude grid (0.01 degree, 20 to 55 N, 130 to 60 W),
//! its values packed as a PNG.
//!
//! A map is kept as one byte a point (24.5 MB; as `f32` it would be
//! 98 MB): reflectivity in half-dB steps, rain rate on a log scale.

use crate::grib::{self, Bounds, Field};
use crate::imagery::Rgba;
use crate::net::{self, Cache, Fail};

pub const BUCKET: &str = "https://noaa-mrms-pds.s3.amazonaws.com";
pub const CREDIT: &str = "NOAA MRMS (NOAA Open Data Dissemination on AWS)";

/// A product of the mosaic.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Product {
    /// The strongest echo in each column (QC'd), dBZ: what radar maps show.
    Composite,
    /// The echo nearest the ground, dBZ: what is reaching it.
    LowestAltitude,
    /// The surface rain rate, mm/h.
    PrecipRate,
}

impl Product {
    /// Its directory in the bucket.
    pub fn dir(self) -> &'static str {
        match self {
            Product::Composite => "MergedReflectivityQCComposite_00.50",
            Product::LowestAltitude => "ReflectivityAtLowestAltitude_00.50",
            Product::PrecipRate => "PrecipRate_00.00",
        }
    }

    fn is_dbz(self) -> bool {
        self != Product::PrecipRate
    }

    /// A value in the product's units as its byte: 0 where no radar
    /// sees, 1 for clear air (no echo, or no rain).
    fn encode(self, v: Option<f32>) -> u8 {
        match v {
            // MRMS marks reflectivity -999 where no radar sees and -99 for
            // no echo; rain rate -3 where none sees.
            None => 0,
            Some(x) if !x.is_finite() => 0,
            Some(x) if self.is_dbz() && x <= -900.0 => 0,
            Some(x) if self.is_dbz() && x <= -90.0 => 1,
            Some(x) if self.is_dbz() => ((x + 33.0) * 2.0).round().clamp(2.0, 255.0) as u8,
            Some(x) if x < 0.0 => 0,
            Some(x) if x < 0.05 => 1,
            Some(x) => (2.0 + 25.0 * (x / 0.1).ln()).round().clamp(2.0, 255.0) as u8,
        }
    }

    /// A byte back as a value.
    fn decode(self, b: u8) -> Option<f64> {
        match b {
            0 => None,
            // No echo: no reflectivity, 10 log10(0) dBZ.
            1 if self.is_dbz() => Some(f64::NEG_INFINITY),
            1 => Some(0.0),
            _ if self.is_dbz() => Some(f64::from(b) / 2.0 - 33.0),
            _ => Some(0.1 * ((f64::from(b) - 2.0) / 25.0).exp()),
        }
    }
}

/// One map.
#[derive(Clone, Debug, PartialEq)]
pub struct Mrms {
    pub product: Product,
    /// When it was made, Unix seconds.
    pub time: f64,
    /// One byte a point (see [`Mrms::value`]).
    pub field: Field<u8>,
}

impl Mrms {
    /// The value at (lat, lon) in the product's units (dBZ, or mm/h):
    /// clear air is -inf dBZ (no echo) or 0 mm/h; `None` off the grid or
    /// where no radar sees.
    pub fn value(&self, lat: f64, lon: f64) -> Option<f64> {
        self.product.decode(self.field.nearest(lat, lon)?)
    }

    /// The reflectivity at (lat, lon), dBZ (`None` for the rain rate).
    pub fn dbz(&self, lat: f64, lon: f64) -> Option<f64> {
        self.product
            .is_dbz()
            .then(|| self.value(lat, lon))
            .flatten()
    }

    /// The map on a `w` x `h` equirectangular raster over `b`, rows from
    /// the north, in the radar colours of [`radar_rgba`] (rain rates as
    /// the reflectivity that gives them, Marshall-Palmer); clear and
    /// unseen air transparent.
    pub fn render(&self, b: Bounds, w: usize, h: usize) -> Rgba {
        let lut: [[u8; 4]; 256] = std::array::from_fn(|c| match self.product.decode(c as u8) {
            None => [0; 4],
            Some(v) if self.product.is_dbz() => radar_rgba(v),
            Some(r) => radar_rgba(rain_dbz(r)),
        });
        let mut img = Rgba::new(w as u32, h as u32);
        for ((lat, lon), px) in b.pixels(w, h).zip(img.pixels.as_chunks_mut::<4>().0) {
            if let Some(c) = self
                .field
                .nearest(lat, lon)
                .and_then(|c| lut.get(usize::from(c)))
            {
                px.copy_from_slice(c);
            }
        }
        img
    }
}

/// The reflectivity of a rain rate, Marshall-Palmer (Z = 200 R^1.6).
pub fn rain_dbz(mm_h: f64) -> f64 {
    if mm_h <= 0.0 {
        return f64::NEG_INFINITY;
    }
    10.0 * (200.0 * mm_h.powf(1.6)).log10()
}

/// The National Weather Service's radar colours, 5 dBZ a step from 5
/// (light cyan) to 75 (white); transparent below 5 dBZ.
pub fn radar_rgba(dbz: f64) -> [u8; 4] {
    const SCALE: [[u8; 3]; 15] = [
        [4, 233, 231],
        [1, 159, 244],
        [3, 0, 244],
        [2, 253, 2],
        [1, 197, 1],
        [0, 142, 0],
        [253, 248, 2],
        [229, 188, 0],
        [253, 149, 0],
        [253, 0, 0],
        [212, 0, 0],
        [188, 0, 0],
        [248, 0, 253],
        [152, 84, 198],
        [253, 253, 253],
    ];
    if dbz.is_nan() || dbz < 5.0 {
        return [0; 4];
    }
    let k = (((dbz - 5.0) / 5.0).floor() as usize).min(SCALE.len() - 1);
    SCALE.get(k).map_or([0; 4], |&[r, g, b]| [r, g, b, 255])
}

/// Decodes one map (the gunzipped GRIB2 file).
pub fn decode(product: Product, time: f64, grib2: &[u8]) -> Result<Mrms, String> {
    let field = grib::decode_with(grib2, |v| product.encode(v))?;
    if !matches!(field.grid, grib::Grid::LatLon(_)) {
        return Err("mrms: not a lat/lon grid".into());
    }
    Ok(Mrms {
        product,
        time,
        field,
    })
}

/// When a map was made, from its key (`..._20261115-065042.grib2.gz`).
pub fn key_time(key: &str) -> Option<f64> {
    let s = key.rsplit('_').next()?.get(0..15)?;
    if s.as_bytes().get(8) != Some(&b'-') {
        return None;
    }
    let n = |a: usize, b: usize| s.get(a..b)?.parse::<u32>().ok();
    let (y, m, d) = (n(0, 4)? as i64, n(4, 6)?, n(6, 8)?);
    let (hh, mm, ss) = (n(9, 11)?, n(11, 13)?, n(13, 15)?);
    if !(1..=12).contains(&m) || !(1..=31).contains(&d) || hh > 23 || mm > 59 || ss > 60 {
        return None;
    }
    let days = crate::astro::days_from_civil(y, m, d);
    Some(days as f64 * 86_400.0 + f64::from(hh * 3600 + mm * 60 + ss))
}

fn day_of(t: f64) -> String {
    let (y, m, d) = crate::astro::civil((t / 86_400.0).floor() as i64);
    format!("{y:04}{m:02}{d:02}")
}

fn hms(t: f64) -> String {
    let s = t.rem_euclid(86_400.0) as u32;
    format!("{:02}{:02}{:02}", s / 3600, s / 60 % 60, s % 60)
}

/// The newest map's key: the bucket listed from 20 minutes before `now`.
pub fn latest_key(product: Product, now: f64) -> Result<String, Fail> {
    let from = now - 1200.0;
    let mut days = vec![(day_of(from), Some(hms(from)))];
    if day_of(now) != day_of(from) {
        days.push((day_of(now), None));
    }
    let mut keys = Vec::new();
    for (day, after) in days {
        let dir = product.dir();
        let prefix = format!("CONUS/{dir}/{day}/");
        let mut url = format!("{BUCKET}/?list-type=2&prefix={prefix}");
        if let Some(t) = after {
            url.push_str(&format!("&start-after={prefix}MRMS_{dir}_{day}-{t}"));
        }
        keys.extend(
            crate::glm::parse_list(&net::get(&url, &[])?)
                .into_iter()
                .filter(|k| k.ends_with(".grib2.gz")),
        );
    }
    keys.into_iter()
        .filter_map(|k| Some((key_time(&k)?, k)))
        .max_by(|a, b| a.0.total_cmp(&b.0))
        .map(|k| k.1)
        .ok_or_else(|| {
            Fail::Net(format!(
                "mrms: no {} map since {}",
                product.dir(),
                hms(from)
            ))
        })
}

/// The newest composite reflectivity map.
pub fn fetch_latest(cache: &Cache, now: f64) -> Result<Mrms, Fail> {
    fetch_product(cache, Product::Composite, now)
}

/// The newest map of `product`, cached (older maps' files are removed).
pub fn fetch_product(cache: &Cache, product: Product, now: f64) -> Result<Mrms, Fail> {
    let key = latest_key(product, now)?;
    let time = key_time(&key).ok_or_else(|| Fail::Parse(format!("mrms: {key}")))?;
    let base = key.rsplit('/').next().unwrap_or(&key);
    let dir = format!("mrms/{}", product.dir());
    let name = format!("{dir}/{base}");
    let gz = match cache.read(&name) {
        Some((b, _)) => b,
        None => {
            let b = net::get(&format!("{BUCKET}/{key}"), &[])?;
            cache.write(&name, &b)?;
            if let Ok(d) = std::fs::read_dir(cache.path(&dir)) {
                for e in d.flatten() {
                    if e.file_name().to_string_lossy() != base {
                        let _ = std::fs::remove_file(e.path());
                    }
                }
            }
            b
        }
    };
    Ok(decode(product, time, &net::gunzip(&gz)?)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Mrms {
        let m = include_bytes!("../samples/mrms_composite.grib2");
        let t = key_time("MRMS_MergedReflectivityQCComposite_00.50_20261115-065042.grib2.gz");
        decode(Product::Composite, t.unwrap(), m).unwrap()
    }

    /// A 240 x 160 crop (2.4 x 1.6 degrees) of the composite at 06:50 UTC
    /// on 2026-11-15, round a storm on the Texas coast: values in the
    /// file's PNG, placed on its lat/lon grid.
    #[test]
    fn the_composite_reads() {
        let m = sample();
        assert_eq!((m.field.ni, m.field.nj), (240, 160));
        assert_eq!(crate::astro::iso_unix("2026-11-15T06:50:42Z"), Some(m.time));
        let (lat, lon) = m.field.grid.latlon(0.0, 0.0);
        assert!((lat - 28.695).abs() < 1e-9 && (lon + 97.805).abs() < 1e-9);
        let peak = (0..m.field.nj)
            .flat_map(|j| (0..m.field.ni).map(move |i| (i, j)))
            .filter_map(|(i, j)| m.field.at(i, j))
            .max()
            .and_then(|b| Product::Composite.decode(b))
            .unwrap();
        let storm = m.dbz(27.915, -96.595).unwrap();
        println!("mrms: peak {peak} dBZ, {storm} at 27.915 N 96.595 W");
        assert!((55.0..75.0).contains(&peak), "{peak}");
        assert_eq!(storm, 55.0, "the strongest echo the scan found");
        assert_eq!(m.dbz(40.0, -97.0), None, "off the crop");
        // Clear air (no echo, -99 in the file) is seen, unlike off the crop.
        let clear = m.field.values.iter().position(|&b| b == 1).unwrap();
        let (lat, lon) = m
            .field
            .grid
            .latlon((clear % 240) as f64, (clear / 240) as f64);
        assert_eq!(m.dbz(lat, lon), Some(f64::NEG_INFINITY));
        // A raster over the crop: some of it rain, some of it clear.
        let img = m.render(
            Bounds {
                south: 27.1,
                west: -97.8,
                north: 28.69,
                east: -95.41,
            },
            120,
            80,
        );
        let wet = img.pixels.as_chunks::<4>().0.iter().filter(|p| p[3] == 255).count();
        assert!(wet > 50 && wet < 120 * 80, "{wet}");
    }

    #[test]
    fn bytes_round_trip() {
        let c = Product::Composite;
        assert_eq!(c.decode(c.encode(Some(42.5))), Some(42.5));
        assert_eq!(c.decode(c.encode(Some(-999.0))), None);
        assert_eq!(c.decode(c.encode(Some(-99.0))), Some(f64::NEG_INFINITY));
        assert_eq!(c.decode(c.encode(Some(-31.5))), Some(-31.5));
        let p = Product::PrecipRate;
        assert_eq!(p.decode(p.encode(Some(0.0))), Some(0.0));
        assert_eq!(p.decode(p.encode(Some(-3.0))), None);
        let r = p.decode(p.encode(Some(25.0))).unwrap();
        assert!((r / 25.0 - 1.0).abs() < 0.03, "{r}");
    }

    #[test]
    fn radar_colours() {
        assert_eq!(radar_rgba(2.0)[3], 0, "below 5 dBZ: clear");
        assert_eq!(radar_rgba(22.0), [2, 253, 2, 255]);
        assert_eq!(radar_rgba(90.0), [253, 253, 253, 255]);
        assert!((rain_dbz(1.0) - 23.0).abs() < 0.1);
    }

    #[test]
    fn keys_and_listing_start() {
        let t = key_time(
            "CONUS/PrecipRate_00.00/20261115/MRMS_PrecipRate_00.00_20261115-064800.grib2.gz",
        );
        assert_eq!(t, crate::astro::iso_unix("2026-11-15T06:48:00Z"));
        assert_eq!(hms(t.unwrap()), "064800");
        assert_eq!(day_of(t.unwrap()), "20261115");
        assert_eq!(key_time("MRMS_bad_20261399-999999.grib2.gz"), None);
        assert_eq!(Product::Composite.encode(Some(f32::NAN)), 0);
        assert_eq!(Product::PrecipRate.encode(Some(f32::INFINITY)), 0);
    }
}
