//! The real data, downloaded once into `data/`: the HYG star catalogue,
//! the constellation figures and names (d3-celestial), NASA's Milky Way
//! panorama (Deep Star Maps 2020, from Gaia DR2), NASA maps of the Moon
//! (LRO LROC colour, LOLA elevation), Cassini's map of
//! Jupiter, and WMAP's map of the cosmic microwave background.

use engine::gfx::f16;
use engine::data::Cache;
use std::path::Path;

const HYG: &str =
    "https://raw.githubusercontent.com/astronexus/HYG-Database/main/hyg/CURRENT/hygdata_v41.csv";
const LINES: &str =
    "https://raw.githubusercontent.com/ofrohn/d3-celestial/master/data/constellations.lines.json";
const NAMES: &str =
    "https://raw.githubusercontent.com/ofrohn/d3-celestial/master/data/constellations.json";
const MILKY_WAY: &str =
    "https://svs.gsfc.nasa.gov/vis/a000000/a004800/a004851/milkyway_2020_4k.exr";
const MOON: &str = "https://assets.science.nasa.gov/content/dam/science/cds/svs/a000000/a004700/a004720/lroc_color_poles_8k.tif";
const MOON_DEM: &str = "https://assets.science.nasa.gov/content/dam/science/cds/svs/a000000/a004700/a004720/ldem_16_uint.tif";
const JUPITER: &str = "https://assets.science.nasa.gov/content/dam/science/psd/photojournal/pia/pia07/pia07782/PIA07782.jpg";
const CMB: &str = "https://lambda.gsfc.nasa.gov/data/map/dr5/dfp/ilc/wmap_ilc_9yr_v5.fits";

/// A star: position in parsecs (world frame, J2000 equator), its
/// apparent magnitude from the Sun, colour, and identity.
#[derive(Clone)]
pub struct Star {
    pub pos: [f32; 3],
    pub mag: f32,
    pub rgb: [f32; 3],
    pub name: String,
}

/// A constellation: its figure as polylines of catalogue star indices
/// (or bare directions where no star matched), its name and label spot.
pub struct Constellation {
    pub id: String,
    pub name: String,
    /// Label direction (unit vector, world frame).
    pub centre: [f32; 3],
    pub rank: u8,
    /// Segments as pairs of positions in parsecs.
    pub segments: Vec<([f32; 3], [f32; 3])>,
}

pub struct Image {
    pub size: [usize; 2],
    /// RGBA, row-major, top row first.
    pub pixels: Vec<u8>,
}

/// One channel of floats as IEEE halves (an R16Float texture).
pub struct Field {
    pub size: [usize; 2],
    pub pixels: Vec<u16>,
}

pub struct HdrImage {
    pub size: [usize; 2],
    /// RGBA f32 as IEEE halves.
    pub pixels: Vec<u16>,
}

pub struct Data {
    pub stars: Vec<Star>,
    pub constellations: Vec<Constellation>,
    pub milky_way: HdrImage,
    /// LRO LROC colour, 8192x4096.
    pub moon: Image,
    /// The Moon's elevation (LRO LOLA, 16 px/degree), km above 1737.4 km.
    pub moon_dem: Field,
    /// Jupiter's clouds, Cassini, December 2000 (cylindrical).
    pub jupiter: Image,
    /// The cosmic microwave background (WMAP 9-year ILC), mK about 2.725 K,
    /// galactic plate carree: u = l / 360, v = (90 - b) / 180.
    pub cmb: Field,
}

/// The demo's own downloads (the Earth comes from the engine's shared assets).
fn cache() -> Cache {
    crate::shared::cache::cache("ephemeris")
}

pub fn load() -> Result<Data, String> {
    let t0 = web_time::Instant::now();
    let (stars, constellations, milky_way, moon, moon_dem, jupiter, cmb) =
        std::thread::scope(|s| {
            let stars = s.spawn(|| -> Result<_, String> {
                let stars = stars(&cache().get("hygdata_v41.csv", HYG)?)?;
                let lines = cache().get("constellations.lines.json", LINES)?;
                let names = cache().get("constellations.json", NAMES)?;
                let cons = constellations(&stars, &lines, &names)?;
                Ok((stars, cons))
            });
            let mw = s.spawn(|| milky_way(&cache().path("milkyway_2020_4k.exr", MILKY_WAY)?));
            let moon = s.spawn(|| tiff_rgba(&cache().get("moon_lroc_8k.tif", MOON)?));
            let jup = s.spawn(|| jpeg(&cache().get("jupiter_cassini.jpg", JUPITER)?));
            let dem = s.spawn(|| lola(&cache().get("moon_ldem_16.tif", MOON_DEM)?));
            let cmb = s.spawn(|| wmap(&cache().get("wmap_ilc_9yr.fits", CMB)?));
            let failed = |what: &str| format!("the {what} loader failed");
            let (st, cons) = stars.join().map_err(|_| failed("star"))??;
            Ok::<_, String>((
                st,
                cons,
                mw.join().map_err(|_| failed("Milky Way"))??,
                moon.join().map_err(|_| failed("Moon"))??,
                dem.join().map_err(|_| failed("Moon elevation"))??,
                jup.join().map_err(|_| failed("Jupiter"))??,
                cmb.join().map_err(|_| failed("microwave background"))??,
            ))
        })?;
    eprintln!(
        "data: {} stars, {} constellations, Milky Way {}x{}, in {:.2}s",
        stars.len(),
        constellations.len(),
        milky_way.size[0],
        milky_way.size[1],
        t0.elapsed().as_secs_f32()
    );
    Ok(Data {
        stars,
        constellations,
        milky_way,
        moon,
        moon_dem,
        jupiter,
        cmb,
    })
}

/// Splits one CSV line (fields may be quoted, without embedded quotes).
fn fields(line: &str) -> Vec<&str> {
    let mut out = Vec::with_capacity(40);
    let mut rest = line;
    loop {
        if let Some(r) = rest.strip_prefix('"') {
            let end = r.find('"').unwrap_or(r.len());
            out.push(r.get(..end).unwrap_or(""));
            rest = r.get(end + 1..).unwrap_or("");
            match rest.strip_prefix(',') {
                Some(r2) => rest = r2,
                None => break,
            }
        } else {
            match rest.find(',') {
                Some(i) => {
                    out.push(rest.get(..i).unwrap_or(""));
                    rest = rest.get(i + 1..).unwrap_or("");
                }
                None => {
                    out.push(rest);
                    break;
                }
            }
        }
    }
    out
}

/// Star colour from the B-V colour index: temperature (Ballesteros 2012),
/// then the blackbody's colour (a fit to the Planckian locus), normalised
/// to unit luminance-ish.
pub fn bv_to_rgb(bv: f32) -> [f32; 3] {
    let bv = bv.clamp(-0.4, 2.0);
    let t = 4600.0 * (1.0 / (0.92 * bv + 1.7) + 1.0 / (0.92 * bv + 0.62));
    let t = t / 100.0;
    let r = if t <= 66.0 {
        255.0
    } else {
        329.7 * (t - 60.0).powf(-0.133)
    };
    let g = if t <= 66.0 {
        99.47 * t.ln() - 161.12
    } else {
        288.12 * (t - 60.0).powf(-0.0755)
    };
    let b = if t >= 66.0 {
        255.0
    } else if t <= 19.0 {
        0.0
    } else {
        138.52 * (t - 10.0).ln() - 305.04
    };
    let c = [r, g, b].map(|v: f32| (v / 255.0).clamp(0.0, 1.0));
    let l = 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
    c.map(|v| v / l.max(0.05))
}

/// The catalogue: every star to magnitude 8, and every star within 60 pc.
fn stars(csv: &[u8]) -> Result<Vec<Star>, String> {
    let text = std::str::from_utf8(csv).map_err(|e| format!("hyg: {e}"))?;
    let mut lines = text.lines();
    let header = fields(lines.next().ok_or("hyg: empty")?);
    let col = |name: &str| {
        header
            .iter()
            .position(|h| *h == name)
            .ok_or(format!("hyg: no column {name}"))
    };
    let [ci_proper, ci_mag, ci_ci, ci_x, ci_y, ci_z, ci_dist] = [
        col("proper")?,
        col("mag")?,
        col("ci")?,
        col("x")?,
        col("y")?,
        col("z")?,
        col("dist")?,
    ];
    let mut out = Vec::new();
    for line in lines {
        let f = fields(line);
        let num = |i: usize| f.get(i).and_then(|s| s.parse::<f32>().ok());
        let (Some(mag), Some(x), Some(y), Some(z), Some(dist)) =
            (num(ci_mag), num(ci_x), num(ci_y), num(ci_z), num(ci_dist))
        else {
            continue;
        };
        if dist <= 0.0 || !(mag <= 8.0 || dist < 60.0) {
            continue;
        }
        out.push(Star {
            pos: [x, y, z],
            mag,
            rgb: bv_to_rgb(num(ci_ci).unwrap_or(0.6)),
            name: f
                .get(ci_proper)
                .map(|s| s.to_uppercase())
                .unwrap_or_default(),
        });
    }
    // Brightest first: the GPU draws the most important ones first, and
    // the labels can take the head of the list.
    out.sort_by(|a, b| a.mag.total_cmp(&b.mag));
    Ok(out)
}

fn unit(ra_deg: f64, dec_deg: f64) -> [f64; 3] {
    let (ra, dec) = (ra_deg.to_radians(), dec_deg.to_radians());
    [dec.cos() * ra.cos(), dec.cos() * ra.sin(), dec.sin()]
}

/// The constellation figures, each vertex matched to its catalogue star
/// so the figures can be seen in 3D.
fn constellations(
    stars: &[Star],
    lines: &[u8],
    names: &[u8],
) -> Result<Vec<Constellation>, String> {
    let lines: serde_json::Value =
        serde_json::from_slice(lines).map_err(|e| format!("constellation lines: {e}"))?;
    let names: serde_json::Value =
        serde_json::from_slice(names).map_err(|e| format!("constellation names: {e}"))?;
    // Bright stars' directions, for matching.
    let bright: Vec<(usize, [f64; 3])> = stars
        .iter()
        .enumerate()
        .filter(|(_, s)| s.mag < 6.6)
        .map(|(i, s)| {
            let p = s.pos.map(f64::from);
            let l = (p[0] * p[0] + p[1] * p[1] + p[2] * p[2]).sqrt().max(1e-9);
            (i, [p[0] / l, p[1] / l, p[2] / l])
        })
        .collect();
    let matched = |ra: f64, dec: f64| -> [f32; 3] {
        let u = unit(ra, dec);
        let best = bright
            .iter()
            .map(|(i, d)| (*i, d[0] * u[0] + d[1] * u[1] + d[2] * u[2]))
            .max_by(|a, b| a.1.total_cmp(&b.1));
        match best {
            // Within 0.1 degrees: that's the star.
            Some((i, c)) if c > (0.1f64).to_radians().cos() => {
                stars.get(i).map(|s| s.pos).unwrap_or([0.0; 3])
            }
            _ => u.map(|v| (v * 100.0) as f32),
        }
    };
    let mut info = std::collections::HashMap::new();
    for f in names
        .pointer("/features")
        .and_then(|v| v.as_array())
        .ok_or("constellation names: no features")?
    {
        let id = f
            .pointer("/id")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        let name = f
            .pointer("/properties/name")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_uppercase();
        let rank = f
            .pointer("/properties/rank")
            .and_then(|v| v.as_str())
            .and_then(|r| r.parse().ok())
            .unwrap_or(3);
        let num = |k: &str| f.pointer(k).and_then(|v| v.as_f64()).unwrap_or(0.0);
        let centre = unit(
            num("/geometry/coordinates/0"),
            num("/geometry/coordinates/1"),
        )
        .map(|v| v as f32);
        info.insert(id, (name, rank, centre));
    }
    let mut out = Vec::new();
    for f in lines
        .pointer("/features")
        .and_then(|v| v.as_array())
        .ok_or("constellation lines: no features")?
    {
        let id = f
            .pointer("/id")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        let mut segments = Vec::new();
        for poly in f
            .pointer("/geometry/coordinates")
            .and_then(|v| v.as_array())
            .into_iter()
            .flatten()
        {
            let pts: Vec<[f32; 3]> = poly
                .as_array()
                .into_iter()
                .flatten()
                .map(|p| {
                    let n = |i: usize| p.get(i).and_then(|v| v.as_f64()).unwrap_or(0.0);
                    matched(n(0), n(1))
                })
                .collect();
            for w in pts.windows(2) {
                if let [a, b] = w {
                    segments.push((*a, *b));
                }
            }
        }
        let (name, rank, centre) =
            info.get(&id)
                .cloned()
                .unwrap_or((id.clone(), 3, [0.0, 0.0, 1.0]));
        out.push(Constellation {
            id,
            name,
            centre,
            rank,
            segments,
        });
    }
    Ok(out)
}

/// The Milky Way panorama (equatorial, plate carree), halved to 2048x1024.
fn milky_way(path: &Path) -> Result<HdrImage, String> {
    use exr::prelude::*;
    let img = read_first_rgba_layer_from_file(
        path,
        |res, _| (res.width(), vec![[0f32; 4]; res.width() * res.height()]),
        |(w, px): &mut (usize, Vec<[f32; 4]>), pos, (r, g, b, a): (f32, f32, f32, f32)| {
            if let Some(p) = px.get_mut(pos.y() * *w + pos.x()) {
                *p = [r, g, b, a];
            }
        },
    )
    .map_err(|e| format!("{}: {e}", path.display()))?;
    let (w, px) = img.layer_data.channel_data.pixels;
    let h = px.len() / w.max(1);
    let (ow, oh) = (w / 2, h / 2);
    let mut out = Vec::with_capacity(ow * oh * 4);
    for y in 0..oh {
        for x in 0..ow {
            let mut acc = [0f32; 3];
            for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                if let Some(p) = px.get((y * 2 + dy) * w + x * 2 + dx) {
                    for (a, v) in acc.iter_mut().zip(p) {
                        *a += v * 0.25;
                    }
                }
            }
            out.extend(acc.iter().map(|v| f16(*v)));
            out.push(f16(1.0));
        }
    }
    Ok(HdrImage {
        size: [ow, oh],
        pixels: out,
    })
}

fn jpeg(bytes: &[u8]) -> Result<Image, String> {
    use zune_jpeg::zune_core::bytestream::ZCursor;
    use zune_jpeg::zune_core::colorspace::ColorSpace;
    use zune_jpeg::zune_core::options::DecoderOptions;
    let opts = DecoderOptions::default().jpeg_set_out_colorspace(ColorSpace::RGBA);
    let mut dec = zune_jpeg::JpegDecoder::new_with_options(ZCursor::new(bytes), opts);
    let pixels = dec.decode().map_err(|e| format!("jpeg: {e:?}"))?;
    let (w, h) = dec.dimensions().ok_or("jpeg: no size")?;
    Ok(Image {
        size: [w, h],
        pixels,
    })
}

fn tiff_decoder(bytes: &[u8]) -> Result<tiff::decoder::Decoder<std::io::Cursor<&[u8]>>, String> {
    tiff::decoder::Decoder::new(std::io::Cursor::new(bytes)).map_err(|e| format!("tiff: {e}"))
}

/// An 8-bit RGB TIFF as RGBA.
fn tiff_rgba(bytes: &[u8]) -> Result<Image, String> {
    let mut dec = tiff_decoder(bytes)?;
    let (w, h) = dec.dimensions().map_err(|e| format!("tiff: {e}"))?;
    let tiff::decoder::DecodingResult::U8(rgb) =
        dec.read_image().map_err(|e| format!("tiff: {e}"))?
    else {
        return Err("tiff: expected 8-bit colour".into());
    };
    let n = w as usize * h as usize;
    if rgb.len() != n * 3 {
        return Err(format!("tiff: {} bytes for {w}x{h} RGB", rgb.len()));
    }
    let mut pixels = Vec::with_capacity(n * 4);
    for p in rgb.as_chunks::<3>().0 {
        pixels.extend_from_slice(p);
        pixels.push(255);
    }
    Ok(Image {
        size: [w as usize, h as usize],
        pixels,
    })
}

/// LOLA elevation: unsigned half-metres offset by +20000, to km.
fn lola(bytes: &[u8]) -> Result<Field, String> {
    let mut dec = tiff_decoder(bytes)?;
    let (w, h) = dec.dimensions().map_err(|e| format!("tiff: {e}"))?;
    let tiff::decoder::DecodingResult::U16(v) =
        dec.read_image().map_err(|e| format!("tiff: {e}"))?
    else {
        return Err("lola: expected 16-bit samples".into());
    };
    Ok(Field {
        size: [w as usize, h as usize],
        pixels: v
            .iter()
            .map(|&x| f16((f32::from(x) - 20_000.0) / 2000.0))
            .collect(),
    })
}

/// The HEALPix NESTED pixel holding colatitude `theta`, longitude `phi`
/// (Gorski et al. 2005; healpix_base's ang2pix_nest).
pub fn healpix_nest(nside: i64, theta: f64, phi: f64) -> i64 {
    let z = theta.cos();
    let za = z.abs();
    let tt = phi.rem_euclid(std::f64::consts::TAU) / std::f64::consts::FRAC_PI_2;
    let ns = nside as f64;
    let (face, ix, iy) = if za <= 2.0 / 3.0 {
        let t1 = ns * (0.5 + tt);
        let t2 = ns * z * 0.75;
        let jp = (t1 - t2) as i64;
        let jm = (t1 + t2) as i64;
        let ifp = jp / nside;
        let ifm = jm / nside;
        let face = if ifp == ifm {
            ifp | 4
        } else if ifp < ifm {
            ifp
        } else {
            ifm + 8
        };
        (face, jm & (nside - 1), nside - (jp & (nside - 1)) - 1)
    } else {
        let ntt = (tt as i64).min(3);
        let tp = tt - ntt as f64;
        let tmp = ns * (3.0 * (1.0 - za)).sqrt();
        let jp = ((tp * tmp) as i64).min(nside - 1);
        let jm = (((1.0 - tp) * tmp) as i64).min(nside - 1);
        if z >= 0.0 {
            (ntt, nside - jm - 1, nside - jp - 1)
        } else {
            (ntt + 8, jp, jm)
        }
    };
    // Interleave the bits: x on the even ones, y on the odd.
    let mut xy = 0i64;
    for b in 0..30 {
        xy |= ((ix >> b) & 1) << (2 * b);
        xy |= ((iy >> b) & 1) << (2 * b + 1);
    }
    face * nside * nside + xy
}

/// The WMAP ILC map (a FITS binary table of HEALPix NESTED temperatures,
/// mK) resampled to a 2048x1024 galactic plate carree.
fn wmap(bytes: &[u8]) -> Result<Field, String> {
    // FITS: 2880-byte blocks of 80-byte cards; the table follows the
    // second header's END.
    let mut at = 0usize;
    let mut headers = 0;
    let mut nside = 0i64;
    let mut row = 0usize;
    while headers < 2 {
        let block = bytes.get(at..at + 2880).ok_or("cmb: short FITS header")?;
        at += 2880;
        for card in block.chunks(80) {
            let text = std::str::from_utf8(card).unwrap_or("");
            let value = || {
                text.get(10..)
                    .and_then(|v| v.split('/').next())
                    .map(str::trim)
            };
            if text.starts_with("NSIDE ") {
                nside = value().and_then(|v| v.parse().ok()).unwrap_or(0);
            }
            if text.starts_with("NAXIS1 ") {
                row = value().and_then(|v| v.parse().ok()).unwrap_or(0);
            }
            if text.starts_with("END ") || text.trim_end() == "END" {
                headers += 1;
                break;
            }
        }
    }
    if nside <= 0 || row < 4 {
        return Err(format!("cmb: NSIDE {nside}, row {row}"));
    }
    let table = bytes.get(at..).ok_or("cmb: no table")?;
    let temp = |pix: i64| -> f32 {
        let i = pix as usize * row;
        table
            .get(i..i + 4)
            .and_then(|b| b.try_into().ok())
            .map(f32::from_be_bytes)
            .unwrap_or(0.0)
    };
    let (w, h) = (2048usize, 1024usize);
    let mut pixels = Vec::with_capacity(w * h);
    for y in 0..h {
        let theta = (y as f64 + 0.5) / h as f64 * std::f64::consts::PI;
        for x in 0..w {
            let phi = (x as f64 + 0.5) / w as f64 * std::f64::consts::TAU;
            pixels.push(f16(temp(healpix_nest(nside, theta, phi))));
        }
    }
    Ok(Field {
        size: [w, h],
        pixels,
    })
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn csv_fields_with_quotes() {
        assert_eq!(
            fields(r#"1,"",Sol,0.5,"G2V",x"#),
            vec!["1", "", "Sol", "0.5", "G2V", "x"]
        );
    }

    /// HEALPix is equal-area: a fine sweep of the sphere lands about as
    /// often in every one of the 12 nside^2 pixels.
    #[test]
    fn healpix_pixels_are_equal_area() {
        let nside = 4i64;
        let npix = 12 * nside * nside;
        let mut hits = vec![0u32; npix as usize];
        let (nz, nphi) = (600, 1200);
        for i in 0..nz {
            // Uniform in z = cos(theta): equal area per sample.
            let z = 1.0 - 2.0 * (i as f64 + 0.5) / nz as f64;
            for j in 0..nphi {
                let phi = (j as f64 + 0.5) / nphi as f64 * std::f64::consts::TAU;
                let p = healpix_nest(nside, z.acos(), phi);
                assert!((0..npix).contains(&p), "pixel {p}");
                if let Some(h) = hits.get_mut(p as usize) {
                    *h += 1;
                }
            }
        }
        let mean = (nz * nphi) as f64 / npix as f64;
        for (p, &h) in hits.iter().enumerate() {
            assert!(
                (f64::from(h) / mean - 1.0).abs() < 0.03,
                "pixel {p}: {h} hits, mean {mean:.0}"
            );
        }
        // Nested numbering: the north pole is in face 0..3, the south in 8..11.
        assert!(healpix_nest(nside, 0.01, 0.1) / (nside * nside) < 4);
        assert!(healpix_nest(nside, 3.13, 0.1) / (nside * nside) >= 8);
    }

    /// Hot stars are blue, cool stars red.
    #[test]
    fn colour_index_runs_blue_to_red() {
        let hot = bv_to_rgb(-0.2);
        let cool = bv_to_rgb(1.6);
        assert!(hot[2] > hot[0] && cool[0] > cool[2]);
    }
}
