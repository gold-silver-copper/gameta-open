//! A single-band float GeoTIFF in memory: its pixels and where they sit.

use std::fs::File;
use std::io::{BufReader, Read, Seek};
use std::path::Path;

use tiff::decoder::{Decoder, DecodingResult, Limits};
use tiff::tags::Tag;

/// GeoKey GTRasterTypeGeoKey: whether the tie point is a pixel's corner (1) or its centre (2).
const RASTER_TYPE: u16 = 1025;
const PIXEL_IS_POINT: u16 = 2;

/// A raster of heights (or any one value per pixel), rows from the top.
pub struct Raster {
    pub width: usize,
    pub height: usize,
    /// The centre of pixel (0, 0), in the file's coordinates.
    pub x0: f64,
    pub y0: f64,
    /// Coordinate steps from one pixel to the next east and down (`dy` is negative for north-up).
    pub dx: f64,
    pub dy: f64,
    pub data: Vec<f32>,
    pub nodata: Option<f32>,
}

impl Raster {
    pub fn open(path: &Path) -> Result<Raster, String> {
        let f = File::open(path).map_err(|e| format!("{}: {e}", path.display()))?;
        Raster::read(BufReader::new(f)).map_err(|e| format!("{}: {e}", path.display()))
    }

    /// Reads the first image of a GeoTIFF: 32-bit float or 8-bit, one band,
    /// with ModelPixelScale and ModelTiepoint (and GDAL's nodata if it has one).
    pub fn read<R: Read + Seek>(r: R) -> Result<Raster, String> {
        let mut d = decoder(r, Limits::unlimited())?;
        let raster = header(&mut d)?;
        pixels(d, raster)
    }

    /// [`Raster::read`] of a file from elsewhere (a download): refused,
    /// before any pixel is read, if it says it is more than `most` pixels a
    /// side, and decoded within the tiff crate's default limits.
    pub fn read_at_most<R: Read + Seek>(r: R, most: usize) -> Result<Raster, String> {
        let mut d = decoder(r, Limits::default())?;
        let raster = header(&mut d)?;
        if raster.width > most || raster.height > most {
            return Err(format!(
                "{} x {} pixels: more than the {most} a side expected",
                raster.width, raster.height
            ));
        }
        pixels(d, raster)
    }
}

/// The first image's pixels into `raster` (its [`header`]).
fn pixels<R: Read + Seek>(mut d: Decoder<R>, mut raster: Raster) -> Result<Raster, String> {
    let data = samples(d.read_image().map_err(|e| e.to_string())?)?;
    if data.len() != raster.width * raster.height {
        return Err(format!(
            "{} samples for {} x {}: not one band",
            data.len(),
            raster.width,
            raster.height
        ));
    }
    raster.data = data;
    Ok(raster)
}

impl Raster {
    /// The pixels of the first image whose centres are within `x` and `y`
    /// (low, high; metres) and a pixel more around, decoding only the
    /// file's chunks (tiles or strips) under them. Empty where the box is
    /// outside the image.
    pub fn open_window(path: &Path, x: (f64, f64), y: (f64, f64)) -> Result<Raster, String> {
        let f = File::open(path).map_err(|e| format!("{}: {e}", path.display()))?;
        Raster::read_window(BufReader::new(f), x, y).map_err(|e| format!("{}: {e}", path.display()))
    }

    pub fn read_window<R: Read + Seek>(
        r: R,
        x: (f64, f64),
        y: (f64, f64),
    ) -> Result<Raster, String> {
        let mut d = decoder(r, Limits::unlimited())?;
        let full = header(&mut d)?;
        let (ua, va) = full.uv(x.0, y.0);
        let (ub, vb) = full.uv(x.1, y.1);
        let clip = |a: f64, b: f64, n: usize| {
            let lo = (a.min(b).floor() - 1.0).max(0.0) as usize;
            let hi = ((a.max(b).ceil() + 2.0).max(0.0) as usize).min(n);
            (lo, hi.max(lo))
        };
        let (c0, c1) = clip(ua, ub, full.width);
        let (r0, r1) = clip(va, vb, full.height);
        let (w, h) = (c1 - c0, r1 - r0);
        let mut data = vec![f32::NAN; w * h];
        let (cw, ch) = d.chunk_dimensions();
        let (cw, ch) = (cw as usize, ch as usize);
        if cw == 0 || ch == 0 {
            return Err(format!("chunks of {cw} x {ch}"));
        }
        let across = full.width.div_ceil(cw);
        if w > 0 && h > 0 {
            for kr in r0 / ch..=(r1 - 1) / ch {
                for kc in c0 / cw..=(c1 - 1) / cw {
                    let index = u32::try_from(kr * across + kc).map_err(|e| e.to_string())?;
                    let chunk = samples(d.read_chunk(index).map_err(|e| e.to_string())?)?;
                    // A chunk at the image's east or south edge holds only what is inside it.
                    let width = cw.min(full.width - kc * cw);
                    let height = ch.min(full.height - kr * ch);
                    if chunk.len() != width * height {
                        return Err(format!(
                            "chunk {index}: {} samples for {width} x {height}",
                            chunk.len()
                        ));
                    }
                    for (dr, row) in chunk.chunks(width).enumerate() {
                        let r = kr * ch + dr;
                        if !(r0..r1).contains(&r) {
                            continue;
                        }
                        for (dc, &v) in row.iter().enumerate() {
                            let c = kc * cw + dc;
                            if (c0..c1).contains(&c)
                                && let Some(out) = data.get_mut((r - r0) * w + c - c0)
                            {
                                *out = v;
                            }
                        }
                    }
                }
            }
        }
        Ok(Raster {
            width: w,
            height: h,
            x0: full.x0 + c0 as f64 * full.dx,
            y0: full.y0 + r0 as f64 * full.dy,
            data,
            ..full
        })
    }

    /// Pixel `c` east, `r` down, `None` outside or with no data.
    pub fn get(&self, c: i64, r: i64) -> Option<f32> {
        if c < 0 || r < 0 || c as usize >= self.width || r as usize >= self.height {
            return None;
        }
        let v = *self.data.get(r as usize * self.width + c as usize)?;
        (v.is_finite() && Some(v) != self.nodata).then_some(v)
    }

    /// Where `x`, `y` falls in pixel units from pixel (0, 0)'s centre.
    pub fn uv(&self, x: f64, y: f64) -> (f64, f64) {
        ((x - self.x0) / self.dx, (y - self.y0) / self.dy)
    }

    /// The value at `x`, `y`: bilinear between the four pixel centres around
    /// it if all four have data, else the nearest of them that has, else `None`.
    pub fn at(&self, x: f64, y: f64) -> Option<f32> {
        let (u, v) = self.uv(x, y);
        // Only a point by the raster has a value (a raster whose pixels have
        // no size, or no place, has none anywhere).
        let by = |p: f64, n: usize| p.is_finite() && p > -2.0 && p < n as f64 + 1.0;
        if !by(u, self.width) || !by(v, self.height) {
            return None;
        }
        let (c, r) = (u.floor(), v.floor());
        let (fu, fv) = (u - c, v - r);
        let (c, r) = (c as i64, r as i64);
        let corners = [
            (self.get(c, r), (1.0 - fu) * (1.0 - fv), fu.hypot(fv)),
            (self.get(c + 1, r), fu * (1.0 - fv), (1.0 - fu).hypot(fv)),
            (self.get(c, r + 1), (1.0 - fu) * fv, fu.hypot(1.0 - fv)),
            (self.get(c + 1, r + 1), fu * fv, (1.0 - fu).hypot(1.0 - fv)),
        ];
        if corners.iter().all(|k| k.0.is_some()) {
            let s: f64 = corners
                .iter()
                .map(|&(z, w, _)| f64::from(z.unwrap_or(0.0)) * w)
                .sum();
            return Some(s as f32);
        }
        corners
            .iter()
            .filter_map(|&(z, _, dist)| z.map(|z| (z, dist)))
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(z, _)| z)
    }
}

fn decoder<R: Read + Seek>(r: R, limits: Limits) -> Result<Decoder<R>, String> {
    Ok(Decoder::new(r)
        .map_err(|e| e.to_string())?
        .with_limits(limits))
}

/// The first image's size and place, with no pixels yet.
fn header<R: Read + Seek>(d: &mut Decoder<R>) -> Result<Raster, String> {
    let (w, h) = d.dimensions().map_err(|e| e.to_string())?;
    let scale = d
        .get_tag_f64_vec(Tag::ModelPixelScaleTag)
        .map_err(|e| format!("pixel scale: {e}"))?;
    let tie = d
        .get_tag_f64_vec(Tag::ModelTiepointTag)
        .map_err(|e| format!("tie point: {e}"))?;
    let (&[sx, sy, ..], &[ti, tj, _, tx, ty, ..]) = (scale.as_slice(), tie.as_slice()) else {
        return Err(format!(
            "pixel scale {scale:?} or tie point {tie:?} too short"
        ));
    };
    if !(sx.is_finite() && sy.is_finite() && sx > 0.0 && sy > 0.0) {
        return Err(format!("pixel scale {sx} x {sy}: not a size"));
    }
    if ![ti, tj, tx, ty].iter().all(|v| v.is_finite()) {
        return Err(format!("tie point {tie:?}: not a place"));
    }
    let nodata = match d.find_tag(Tag::GdalNodata).map_err(|e| e.to_string())? {
        Some(v) => {
            let s = v.into_string().map_err(|e| e.to_string())?;
            let s = s.trim_matches(|c: char| c == '\0' || c.is_whitespace());
            Some(s.parse::<f32>().map_err(|e| format!("nodata {s:?}: {e}"))?)
        }
        None => None,
    };
    let keys = d
        .find_tag_unsigned_vec::<u16>(Tag::GeoKeyDirectoryTag)
        .map_err(|e| e.to_string())?
        .unwrap_or_default();
    // Header of 4, then entries of 4: key, location, count, value.
    let point = keys
        .as_chunks::<4>()
        .0
        .iter()
        .skip(1)
        .any(|&[key, _, _, value]| key == RASTER_TYPE && value == PIXEL_IS_POINT);
    // The tie point names the position of pixel (ti, tj): its corner, or its centre.
    let half = if point { 0.0 } else { 0.5 };
    Ok(Raster {
        width: w as usize,
        height: h as usize,
        x0: tx + (half - ti) * sx,
        y0: ty - (half - tj) * sy,
        dx: sx,
        dy: -sy,
        data: Vec::new(),
        nodata,
    })
}

/// Decoded samples as floats (8-bit masks become 0.0 to 255.0).
fn samples(d: DecodingResult) -> Result<Vec<f32>, String> {
    match d {
        DecodingResult::F32(v) => Ok(v),
        DecodingResult::U8(v) => Ok(v.into_iter().map(f32::from).collect()),
        _ => Err("not 32-bit float or 8-bit samples".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;
    use tiff::encoder::{Compression, TiffEncoder, colortype::Gray32Float};

    /// A `w` x `h` raster of 100 m pixels whose top-left corner is at (1000,
    /// 5000), in strips of `strip` rows.
    fn tiff_of(
        w: u32,
        h: u32,
        strip: u32,
        data: &[f32],
        nodata: Option<&str>,
    ) -> Result<Vec<u8>, String> {
        let mut bytes = Cursor::new(Vec::new());
        let mut enc = TiffEncoder::new(&mut bytes)
            .map_err(|e| e.to_string())?
            .with_compression(Compression::Lzw);
        let mut img = enc
            .new_image::<Gray32Float>(w, h)
            .map_err(|e| e.to_string())?;
        img.rows_per_strip(strip).map_err(|e| e.to_string())?;
        let e = img.encoder();
        e.write_tag(Tag::ModelPixelScaleTag, &[100.0f64, 100.0, 0.0][..])
            .map_err(|e| e.to_string())?;
        e.write_tag(
            Tag::ModelTiepointTag,
            &[0.0f64, 0.0, 0.0, 1000.0, 5000.0, 0.0][..],
        )
        .map_err(|e| e.to_string())?;
        if let Some(n) = nodata {
            e.write_tag(Tag::GdalNodata, n).map_err(|e| e.to_string())?;
        }
        img.write_data(data).map_err(|e| e.to_string())?;
        Ok(bytes.into_inner())
    }

    fn tiny(nodata: Option<&str>) -> Result<Vec<u8>, String> {
        tiff_of(3, 2, 2, &[1.0, 2.0, 3.0, 4.0, 5.0, -9999.0], nodata)
    }

    #[test]
    fn a_window_holds_the_same_pixels_as_the_whole() -> Result<(), String> {
        let data: Vec<f32> = (0..4 * 9).map(|k| k as f32).collect();
        let bytes = tiff_of(4, 9, 2, &data, None)?;
        let whole = Raster::read(Cursor::new(bytes.clone()))?;
        // Pixel column 2, rows 4 and 5 (centres at x 1250, y 4550 and 4450), a pixel more around.
        let w = Raster::read_window(
            Cursor::new(bytes.clone()),
            (1250.0, 1250.0),
            (4450.0, 4550.0),
        )?;
        assert_eq!((w.width, w.height), (3, 4));
        assert_eq!((w.x0, w.y0), (1150.0, 4650.0));
        for r in 0..w.height as i64 {
            for c in 0..w.width as i64 {
                let (x, y) = (w.x0 + c as f64 * w.dx, w.y0 + r as f64 * w.dy);
                let (u, v) = whole.uv(x, y);
                assert_eq!(w.get(c, r), whole.get(u as i64, v as i64), "{c} {r}");
            }
        }
        // A box beyond the image holds nothing.
        let out = Raster::read_window(Cursor::new(bytes), (9e5, 9e5), (0.0, 0.0))?;
        assert_eq!(out.width * out.height, 0);
        Ok(())
    }

    #[test]
    fn a_geotiff_reads_back_with_its_place() -> Result<(), String> {
        let r = Raster::read(Cursor::new(tiny(Some("-9999"))?))?;
        assert_eq!((r.width, r.height), (3, 2));
        assert_eq!((r.x0, r.y0, r.dx, r.dy), (1050.0, 4950.0, 100.0, -100.0));
        assert_eq!(r.nodata, Some(-9999.0));
        // Pixel centres hold their values; between them is the mean.
        assert_eq!(r.at(1050.0, 4950.0), Some(1.0));
        assert_eq!(r.at(1150.0, 4850.0), Some(5.0));
        assert_eq!(r.at(1100.0, 4950.0), Some(1.5));
        // The no-data pixel is skipped: the nearest pixel with data stands in.
        assert_eq!(r.get(2, 1), None);
        assert_eq!(r.at(1210.0, 4860.0), Some(5.0));
        assert_eq!(r.at(5000.0, 4950.0), None);
        // Without the nodata tag, -9999 is a value.
        let r = Raster::read(Cursor::new(tiny(None)?))?;
        assert_eq!(r.get(2, 1), Some(-9999.0));
        Ok(())
    }

    #[test]
    fn a_download_bigger_than_expected_is_refused_before_its_pixels() -> Result<(), String> {
        let data = vec![1.0f32; 40 * 3];
        let bytes = tiff_of(40, 3, 3, &data, None)?;
        assert!(Raster::read_at_most(Cursor::new(bytes.clone()), 40).is_ok());
        let e = Raster::read_at_most(Cursor::new(bytes), 39)
            .err()
            .unwrap_or_default();
        assert!(e.contains("40 x 3"), "{e}");
        Ok(())
    }

    #[test]
    fn a_raster_with_no_size_to_its_pixels_has_no_value_anywhere() {
        // As a file with a pixel scale of 0 or a tie point at infinity reads.
        for (dx, x0) in [
            (0.0, 0.0),
            (f64::NAN, 0.0),
            (32.0, f64::INFINITY),
            (1e-300, 0.0),
        ] {
            let r = Raster {
                width: 2,
                height: 2,
                x0,
                y0: 0.0,
                dx,
                dy: -32.0,
                data: vec![1.0; 4],
                nodata: None,
            };
            assert_eq!(r.at(50.0, -10.0), None, "{dx} {x0}");
        }
    }
}
