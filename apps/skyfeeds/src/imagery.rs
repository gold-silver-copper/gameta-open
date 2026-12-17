//! Pictures of the weather: rain radar tiles (RainViewer) and satellite
//! clouds (NASA GIBS), as RGBA images.
//!
//! - Radar: RainViewer's frame list (the last two hours, every ten
//!   minutes); tiles are Web Mercator, zoom 0..7, 256 px, fetched on
//!   request.
//! - Clouds now: the infrared of the three geostationary satellites GIBS
//!   serves (GOES-East, GOES-West, Himawari), each pixel taken from the
//!   satellite that sees it most squarely, as one equirectangular image
//!   (Europe, Africa and the Indian Ocean, which only Meteosat sees, stay
//!   transparent).
//! - Clouds of the day: VIIRS (NOAA-20) true colour, today's passes over
//!   yesterday's, equirectangular.

use crate::geo::wrap_lon;

pub const RAINVIEWER: &str = "https://api.rainviewer.com/public/weather-maps.json";
pub const GIBS_WMS: &str = "https://gibs.earthdata.nasa.gov/wms/epsg4326/best/wms.cgi";
/// RainViewer's deepest zoom.
pub const RADAR_MAX_ZOOM: u32 = 7;

/// The geostationary infrared layers and their satellites' longitudes.
pub const GEOSTATIONARY: [(&str, f64); 3] = [
    ("GOES-East_ABI_Band13_Clean_Infrared", -75.2),
    ("GOES-West_ABI_Band13_Clean_Infrared", -137.2),
    ("Himawari_AHI_Band13_Clean_Infrared", 140.7),
];
pub const TRUE_COLOUR: &str = "VIIRS_NOAA20_CorrectedReflectance_TrueColor";

/// 8-bit RGBA pixels, rows top first.
#[derive(Clone, Debug, PartialEq)]
pub struct Rgba {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
}

impl Rgba {
    pub fn new(width: u32, height: u32) -> Rgba {
        Rgba {
            width,
            height,
            pixels: vec![0; width as usize * height as usize * 4],
        }
    }

    pub fn pixel(&self, x: u32, y: u32) -> Option<[u8; 4]> {
        let i = (y as usize * self.width as usize + x as usize) * 4;
        self.pixels.get(i..i + 4).and_then(|p| p.try_into().ok())
    }
}

/// A PNG as RGBA, whatever its colour type.
pub fn decode_png(bytes: &[u8]) -> Result<Rgba, String> {
    let mut dec = png::Decoder::new(std::io::Cursor::new(bytes));
    dec.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = dec.read_info().map_err(|e| format!("png: {e}"))?;
    let mut buf = vec![0; reader.output_buffer_size().ok_or("png: size")?];
    let info = reader
        .next_frame(&mut buf)
        .map_err(|e| format!("png: {e}"))?;
    buf.truncate(info.buffer_size());
    let n = info.color_type.samples();
    let mut pixels = Vec::with_capacity(info.width as usize * info.height as usize * 4);
    for p in buf.chunks_exact(n) {
        let px = match *p {
            [g] => [g, g, g, 255],
            [g, a] => [g, g, g, a],
            [r, g, b] => [r, g, b, 255],
            [r, g, b, a] => [r, g, b, a],
            _ => return Err(format!("png: {n} samples a pixel")),
        };
        pixels.extend(px);
    }
    if pixels.len() != info.width as usize * info.height as usize * 4 {
        return Err("png: short image".into());
    }
    Ok(Rgba {
        width: info.width,
        height: info.height,
        pixels,
    })
}

// ---------------------------------------------------------------- radar

/// RainViewer's radar frames.
#[derive(Clone, Debug, PartialEq)]
pub struct Radar {
    pub host: String,
    /// (Unix time, path), oldest first.
    pub frames: Vec<(f64, String)>,
}

pub fn parse_rainviewer(bytes: &[u8]) -> Result<Radar, String> {
    let v: serde_json::Value =
        serde_json::from_slice(bytes).map_err(|e| format!("rainviewer: {e}"))?;
    let host = v
        .get("host")
        .and_then(|h| h.as_str())
        .ok_or("rainviewer: no host")?
        .to_string();
    let past = v
        .pointer("/radar/past")
        .and_then(|p| p.as_array())
        .ok_or("rainviewer: no frames")?;
    let mut frames: Vec<(f64, String)> = past
        .iter()
        .filter_map(|f| {
            Some((
                f.get("time")?.as_f64()?,
                f.get("path")?.as_str()?.to_string(),
            ))
        })
        .collect();
    frames.sort_by(|a, b| a.0.total_cmp(&b.0));
    if frames.is_empty() {
        return Err("rainviewer: no frames".into());
    }
    Ok(Radar { host, frames })
}

impl Radar {
    /// The latest frame's time.
    pub fn latest(&self) -> Option<f64> {
        self.frames.last().map(|f| f.0)
    }

    /// The URL of tile (`z`, `x`, `y`) of frame `frame` (smoothed, snow
    /// in its own colours); none past zoom 7 or out of range.
    pub fn tile_url(&self, frame: usize, z: u32, x: u32, y: u32) -> Option<String> {
        if z > RADAR_MAX_ZOOM || x >= 1 << z || y >= 1 << z {
            return None;
        }
        let (_, path) = self.frames.get(frame)?;
        Some(format!("{}{path}/256/{z}/{x}/{y}/2/1_1.png", self.host))
    }
}

/// The Web Mercator tile holding (lat, lon) at zoom `z`.
pub fn tile_of(lat: f64, lon: f64, z: u32) -> (u32, u32) {
    let n = f64::from(1u32 << z);
    let x = ((wrap_lon(lon) + 180.0) / 360.0 * n)
        .floor()
        .clamp(0.0, n - 1.0);
    let l = lat.clamp(-85.05, 85.05).to_radians();
    let y = ((1.0 - (l.tan() + 1.0 / l.cos()).ln() / std::f64::consts::PI) / 2.0 * n)
        .floor()
        .clamp(0.0, n - 1.0);
    (x as u32, y as u32)
}

// ---------------------------------------------------------------- clouds

/// A whole-world GIBS image: `width` x `height`, equirectangular, rows from
/// 90 N, columns from 180 W; `time` a date ("2026-11-14") or none for
/// the latest.
pub fn gibs_url(layer: &str, width: u32, height: u32, time: Option<&str>) -> String {
    let t = time.map(|t| format!("&TIME={t}")).unwrap_or_default();
    format!(
        "{GIBS_WMS}?SERVICE=WMS&REQUEST=GetMap&VERSION=1.3.0&LAYERS={layer}&CRS=EPSG:4326&BBOX=-90,-180,90,180&WIDTH={width}&HEIGHT={height}&FORMAT=image/png&TRANSPARENT=TRUE{t}"
    )
}

/// Same-sized equirectangular images, each from a satellite at a
/// longitude, as one: each pixel from the satellite nearest it in
/// longitude among those that show something there.
pub fn composite(images: &[(Rgba, f64)]) -> Result<Rgba, String> {
    let (w, h) = images
        .first()
        .map(|(i, _)| (i.width, i.height))
        .ok_or("composite: no images")?;
    if images.iter().any(|(i, _)| (i.width, i.height) != (w, h)) {
        return Err("composite: images differ in size".into());
    }
    let mut out = Rgba::new(w, h);
    for x in 0..w {
        let lon = -180.0 + (f64::from(x) + 0.5) * 360.0 / f64::from(w);
        let mut order: Vec<&(Rgba, f64)> = images.iter().collect();
        order.sort_by(|a, b| {
            wrap_lon(a.1 - lon)
                .abs()
                .total_cmp(&wrap_lon(b.1 - lon).abs())
        });
        for y in 0..h {
            let px = order
                .iter()
                .find_map(|(img, _)| img.pixel(x, y).filter(|p| p[3] > 0));
            let i = (y as usize * w as usize + x as usize) * 4;
            if let (Some(p), Some(d)) = (px, out.pixels.get_mut(i..i + 4)) {
                d.copy_from_slice(&p);
            }
        }
    }
    Ok(out)
}

/// `top` over `under` where `top` shows something (alpha > 0 and not
/// black: GIBS leaves unimaged swaths black or clear).
pub fn overlay(top: &Rgba, under: &Rgba) -> Result<Rgba, String> {
    if (top.width, top.height) != (under.width, under.height) {
        return Err("overlay: images differ in size".into());
    }
    let mut out = under.clone();
    for (d, s) in out
        .pixels
        .as_chunks_mut::<4>()
        .0
        .iter_mut()
        .zip(top.pixels.as_chunks::<4>().0)
    {
        if let [r, g, b, a] = *s
            && a > 0
            && (r, g, b) != (0, 0, 0)
        {
            *d = *s;
        }
    }
    Ok(out)
}

/// Clouds as one equirectangular picture.
#[derive(Clone, Debug, PartialEq)]
pub struct Clouds {
    pub image: Rgba,
    /// When it was made, Unix seconds.
    pub time: f64,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rainviewer_reads() {
        let r = parse_rainviewer(include_bytes!("../samples/rainviewer.json")).unwrap();
        assert_eq!(r.frames.len(), 13);
        let last = r.frames.len() - 1;
        let u = r.tile_url(last, 3, 1, 3).unwrap();
        assert!(
            u.starts_with("https://tilecache.rainviewer.com/v2/radar/")
                && u.ends_with("/256/3/1/3/2/1_1.png"),
            "{u}"
        );
        assert!(r.tile_url(last, 8, 0, 0).is_none() && r.tile_url(last, 3, 8, 0).is_none());
        assert_eq!(tile_of(32.72, -117.16, 3), (1, 3));
        assert_eq!(tile_of(0.0, 0.0, 1), (1, 1));
    }

    #[test]
    fn pngs_decode() {
        let t = decode_png(include_bytes!("../samples/radar_tile.png")).unwrap();
        assert_eq!(
            (t.width, t.height, t.pixels.len()),
            (256, 256, 256 * 256 * 4)
        );
        assert!(
            t.pixels.chunks(4).any(|p| p[3] > 0),
            "some rain on the tile"
        );
    }

    /// Each column comes from the nearest satellite that sees it.
    #[test]
    fn mosaics_pick_the_nearest_satellite() {
        let solid = |v: u8| Rgba {
            width: 4,
            height: 1,
            pixels: [v, v, v, 255].repeat(4),
        };
        let mut west = solid(10);
        // The western satellite sees nothing in the last column.
        west.pixels[12..16].copy_from_slice(&[0, 0, 0, 0]);
        let m = composite(&[(west, -135.0), (solid(200), 45.0)]).unwrap();
        let col: Vec<u8> = (0..4).map(|x| m.pixel(x, 0).unwrap()[0]).collect();
        // Columns centre on -135, -45, 45, 135.
        assert_eq!(col, vec![10, 10, 200, 200]);
        let o = overlay(&solid(0), &solid(7)).unwrap();
        assert_eq!(o.pixel(0, 0).unwrap()[0], 7, "black is no data");
    }
}
