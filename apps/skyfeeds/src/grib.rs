//! A small GRIB2 reader: what NOAA's GFS, HRRR and MRMS files need. Grids
//! on latitude-longitude (template 3.0) and Lambert conformal (3.30)
//! projections; data packed simply (5.0), with complex packing and spatial
//! differencing (5.2, 5.3), or as a PNG image (5.41); a bitmap of missing
//! points (section 6). Grown from `weather`'s.

use std::f64::consts::FRAC_PI_4;

/// One decoded field: `ni` x `nj` values in the file's order, `ni` along a
/// row; [`Grid`] says where each sits on the earth.
#[derive(Clone, Debug, PartialEq)]
pub struct Field<T = f32> {
    pub ni: usize,
    pub nj: usize,
    pub grid: Grid,
    pub values: Vec<T>,
}

/// Where a field's points are.
#[derive(Clone, Debug, PartialEq)]
pub enum Grid {
    LatLon(LatLonGrid),
    Lambert(Lambert),
}

/// A regular latitude-longitude grid: point (i, j) is at latitude
/// `la1 + j dj`, longitude `lo1 + i di` (degrees; the signs carry the
/// scanning direction).
#[derive(Clone, Debug, PartialEq)]
pub struct LatLonGrid {
    pub la1: f64,
    pub lo1: f64,
    pub di: f64,
    pub dj: f64,
}

/// A Lambert conformal conic grid on a sphere, northern cone (HRRR).
#[derive(Clone, Debug, PartialEq)]
pub struct Lambert {
    /// The central meridian, radians.
    lov: f64,
    /// The cone constant.
    n: f64,
    /// Earth radius x the cone's scale, metres.
    rf: f64,
    radius: f64,
    /// The first point, projected (metres).
    x1: f64,
    y1: f64,
    /// Metres per step of i and j along x and y (signed by the scanning).
    dx: f64,
    dy: f64,
    /// Whether u and v are along the grid's x and y rather than east and
    /// north.
    grid_winds: bool,
}

/// A latitude-longitude box, degrees.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bounds {
    pub south: f64,
    pub west: f64,
    pub north: f64,
    pub east: f64,
}

impl Bounds {
    /// The centres of a `w` x `h` equirectangular raster over the box, rows
    /// from the north: (lat, lon).
    pub fn pixels(self, w: usize, h: usize) -> impl Iterator<Item = (f64, f64)> {
        let span = (self.east - self.west).rem_euclid(360.0);
        let span = if span == 0.0 { 360.0 } else { span };
        (0..h).flat_map(move |y| {
            let lat = self.north - (y as f64 + 0.5) * (self.north - self.south) / h as f64;
            (0..w).map(move |x| {
                let lon = self.west + (x as f64 + 0.5) * span / w as f64;
                (lat, crate::geo::wrap_lon(lon))
            })
        })
    }
}

fn tan_half(phi: f64) -> f64 {
    (FRAC_PI_4 + phi / 2.0).tan()
}

/// An angle in radians wrapped to [-pi, pi).
fn wrap_pi(a: f64) -> f64 {
    (a + std::f64::consts::PI).rem_euclid(std::f64::consts::TAU) - std::f64::consts::PI
}

impl Lambert {
    fn project(&self, lat: f64, lon: f64) -> (f64, f64) {
        let rho = self.rf / tan_half(lat.to_radians()).powf(self.n);
        let theta = self.n * wrap_pi(lon.to_radians() - self.lov);
        (rho * theta.sin(), -rho * theta.cos())
    }

    fn unproject(&self, x: f64, y: f64) -> (f64, f64) {
        let rho = x.hypot(y);
        let theta = x.atan2(-y);
        let lat = 2.0 * (self.rf / rho).powf(1.0 / self.n).atan() - std::f64::consts::FRAC_PI_2;
        let lon = self.lov + theta / self.n;
        (lat.to_degrees(), crate::geo::wrap_lon(lon.to_degrees()))
    }
}

impl Grid {
    /// Where (lat, lon) falls, as fractional (i, j); it may lie outside
    /// the field.
    pub fn locate(&self, lat: f64, lon: f64) -> Option<(f64, f64)> {
        // Round-off just before the first point is the first point.
        let snap = |v: f64| if v < 0.0 && v > -1e-6 { 0.0 } else { v };
        match self {
            Grid::LatLon(g) => {
                if g.di == 0.0 || g.dj == 0.0 {
                    return None;
                }
                let east = (lon - g.lo1).rem_euclid(360.0);
                let east = if g.di > 0.0 { east } else { east - 360.0 };
                let i = snap(east / g.di);
                // A hair west of the first column, wrapped the long way.
                let i = if (i - 360.0 / g.di.abs()).abs() < 1e-6 {
                    0.0
                } else {
                    i
                };
                Some((i, snap((lat - g.la1) / g.dj)))
            }
            Grid::Lambert(l) => {
                let (x, y) = l.project(lat, lon);
                Some((snap((x - l.x1) / l.dx), snap((y - l.y1) / l.dy)))
            }
        }
    }

    /// The (lat, lon) of fractional point (i, j).
    pub fn latlon(&self, i: f64, j: f64) -> (f64, f64) {
        match self {
            Grid::LatLon(g) => (g.la1 + j * g.dj, crate::geo::wrap_lon(g.lo1 + i * g.di)),
            Grid::Lambert(l) => l.unproject(l.x1 + i * l.dx, l.y1 + j * l.dy),
        }
    }

    /// A wind (u, v) as the file gives it at longitude `lon`, turned to
    /// (east, north).
    pub fn to_earth(&self, lon: f64, u: f64, v: f64) -> (f64, f64) {
        match self {
            Grid::Lambert(l) if l.grid_winds => {
                let a = l.n * wrap_pi(lon.to_radians() - l.lov);
                let (s, c) = a.sin_cos();
                (c * u + s * v, -s * u + c * v)
            }
            _ => (u, v),
        }
    }

    /// The true ground distance, metres, of one step of i and one of j
    /// near latitude `lat`, along the grid's x and y (signed: negative when
    /// the step goes west or south).
    pub fn step_m(&self, lat: f64) -> (f64, f64) {
        match self {
            Grid::LatLon(g) => {
                let m = crate::geo::EARTH_M.to_radians();
                (g.di * m * lat.to_radians().cos(), g.dj * m)
            }
            Grid::Lambert(l) => {
                let phi = lat.to_radians();
                let rho = l.rf / tan_half(phi).powf(l.n);
                let k = l.n * rho / (l.radius * phi.cos());
                (l.dx / k, l.dy / k)
            }
        }
    }
}

impl<T: Copy> Field<T> {
    /// The value at point (i, j).
    pub fn at(&self, i: usize, j: usize) -> Option<T> {
        if i >= self.ni {
            return None;
        }
        self.values.get(j * self.ni + i).copied()
    }

    /// The nearest point's value at (lat, lon); `None` outside the field.
    pub fn nearest(&self, lat: f64, lon: f64) -> Option<T> {
        let (x, y) = self.grid.locate(lat, lon)?;
        let (x, y) = (x.round(), y.round());
        if x < 0.0 || y < 0.0 {
            return None;
        }
        self.at(x as usize, y as usize)
    }
}

impl Field<f32> {
    /// The value at (lat, lon), bilinear between the four points round it
    /// (the nearest one's when any of them is missing, NaN); `None` outside
    /// the field.
    pub fn sample(&self, lat: f64, lon: f64) -> Option<f32> {
        let (x, y) = self.grid.locate(lat, lon)?;
        let (x0, y0) = (x.floor(), y.floor());
        if x0 < 0.0 || y0 < 0.0 {
            return None;
        }
        let (i, j) = (x0 as usize, y0 as usize);
        let (fx, fy) = ((x - x0) as f32, (y - y0) as f32);
        // The last row and column sample themselves.
        let i1 = if fx == 0.0 { i } else { i + 1 };
        let j1 = if fy == 0.0 { j } else { j + 1 };
        let q = [
            self.at(i, j)?,
            self.at(i1, j)?,
            self.at(i, j1)?,
            self.at(i1, j1)?,
        ];
        if q.iter().any(|v| v.is_nan()) {
            return self.nearest(lat, lon);
        }
        let [a, b, c, d] = q;
        let top = a + (b - a) * fx;
        let bot = c + (d - c) * fx;
        Some(top + (bot - top) * fy)
    }

    /// The field on a `w` x `h` equirectangular raster over `b`, rows from
    /// the north; NaN outside the field or where it is missing.
    pub fn resample(&self, b: Bounds, w: usize, h: usize) -> Vec<f32> {
        b.pixels(w, h)
            .map(|(lat, lon)| self.sample(lat, lon).unwrap_or(f32::NAN))
            .collect()
    }
}

fn u8_at(b: &[u8], at: usize) -> Result<u8, String> {
    b.get(at)
        .copied()
        .ok_or_else(|| format!("grib: short at {at}"))
}

fn uint(b: &[u8], at: usize, n: usize) -> Result<u64, String> {
    let s = b
        .get(at..at + n)
        .ok_or_else(|| format!("grib: short at {at}"))?;
    Ok(s.iter().fold(0u64, |a, &x| (a << 8) | u64::from(x)))
}

/// A GRIB "signed" integer: sign and magnitude, the sign in the top bit.
fn sint(b: &[u8], at: usize, n: usize) -> Result<i64, String> {
    let v = uint(b, at, n)?;
    let top = 1u64 << (n * 8 - 1);
    Ok(if v & top != 0 {
        -((v & !top) as i64)
    } else {
        v as i64
    })
}

fn f32_at(b: &[u8], at: usize) -> Result<f32, String> {
    Ok(f32::from_bits(uint(b, at, 4)? as u32))
}

/// Reads big-endian bit fields one after another.
struct Bits<'a> {
    b: &'a [u8],
    pos: usize,
}

impl Bits<'_> {
    fn take(&mut self, n: u32) -> Result<u64, String> {
        let mut v = 0u64;
        for _ in 0..n {
            let byte = self
                .b
                .get(self.pos / 8)
                .ok_or("grib: packed data runs short")?;
            let bit = (byte >> (7 - self.pos % 8)) & 1;
            v = (v << 1) | u64::from(bit);
            self.pos += 1;
        }
        Ok(v)
    }

    fn align(&mut self) {
        self.pos = self.pos.div_ceil(8) * 8;
    }
}

/// The scaling every packing shares: Y = (R + X 2^E) / 10^D.
struct Scale {
    r: f64,
    e: f64,
    d: f64,
}

impl Scale {
    fn apply(&self, x: i64) -> f32 {
        ((self.r + x as f64 * self.e) / self.d) as f32
    }
}

/// Decodes `msg` (one GRIB2 message, as an index's byte ranges cut them),
/// missing points as NaN.
pub fn decode(msg: &[u8]) -> Result<Field, String> {
    decode_with(msg, |v| v.unwrap_or(f32::NAN))
}

/// Decodes `msg`, each point turned by `f` as it is read (`None` for a
/// point the bitmap leaves out): a big field can be kept small without
/// first holding it all as `f32`.
pub fn decode_with<T>(msg: &[u8], mut f: impl FnMut(Option<f32>) -> T) -> Result<Field<T>, String> {
    if msg.get(0..4) != Some(b"GRIB") || u8_at(msg, 7)? != 2 {
        return Err("grib: not a GRIB2 message".into());
    }
    let total = uint(msg, 8, 8)? as usize;
    let mut at = 16;
    let mut grid = None;
    let mut sec5: Option<&[u8]> = None;
    let mut bitmap: Option<&[u8]> = None;
    let mut values = None;
    while at + 5 <= total.min(msg.len()) {
        if msg.get(at..at + 4) == Some(b"7777") {
            break;
        }
        let len = uint(msg, at, 4)? as usize;
        let num = u8_at(msg, at + 4)?;
        let sec = msg
            .get(at..at + len)
            .ok_or("grib: section runs past the message")?;
        match num {
            3 => grid = Some(grid_of(sec)?),
            5 => sec5 = Some(sec),
            6 => {
                bitmap = match u8_at(sec, 5)? {
                    255 => None,
                    0 => Some(sec.get(6..).unwrap_or(&[])),
                    k => return Err(format!("grib: bitmap indicator {k} is not read")),
                }
            }
            7 => {
                let (ni, nj, _) = grid.as_ref().ok_or("grib: data before its grid")?;
                let s5 = sec5.ok_or("grib: data before its packing")?;
                values = Some(points(
                    s5,
                    sec.get(5..).unwrap_or(&[]),
                    bitmap,
                    ni * nj,
                    *ni,
                    &mut f,
                )?);
            }
            _ => {}
        }
        if len == 0 {
            break;
        }
        at += len;
    }
    let (ni, nj, grid) = grid.ok_or("grib: no grid section")?;
    let values = values.ok_or("grib: no data section")?;
    if values.len() != ni * nj || ni == 0 {
        return Err(format!(
            "grib: {} values for a {ni} x {nj} grid",
            values.len()
        ));
    }
    Ok(Field {
        ni,
        nj,
        grid,
        values,
    })
}

/// Section 3: the grid's size and projection.
fn grid_of(sec: &[u8]) -> Result<(usize, usize, Grid), String> {
    let tmpl = uint(sec, 12, 2)?;
    let ni = uint(sec, 30, 4)? as usize;
    let nj = uint(sec, 34, 4)? as usize;
    let micro = |at: usize| sint(sec, at, 4).map(|v| v as f64 * 1e-6);
    match tmpl {
        0 => {
            let basic = uint(sec, 38, 4)?;
            let sub = uint(sec, 42, 4)?;
            let unit = if basic == 0 || sub == 0 || sub == 0xffff_ffff {
                1e-6
            } else {
                basic as f64 / sub as f64
            };
            let deg = |at: usize| sint(sec, at, 4).map(|v| v as f64 * unit);
            let scan = u8_at(sec, 71)?;
            if scan & 0x20 != 0 {
                return Err("grib: column-major scanning is not read".into());
            }
            let di = uint(sec, 63, 4)? as f64 * unit;
            let dj = uint(sec, 67, 4)? as f64 * unit;
            Ok((
                ni,
                nj,
                Grid::LatLon(LatLonGrid {
                    la1: deg(46)?,
                    lo1: deg(50)?,
                    di: if scan & 0x80 != 0 { -di } else { di },
                    dj: if scan & 0x40 != 0 { dj } else { -dj },
                }),
            ))
        }
        30 => {
            let radius = match u8_at(sec, 14)? {
                0 => 6_367_470.0,
                6 => 6_371_229.0,
                1 => uint(sec, 16, 4)? as f64 / 10f64.powi(i32::from(u8_at(sec, 15)?)),
                s => return Err(format!("grib: earth shape {s} on a Lambert grid")),
            };
            let (la1, lo1) = (micro(38)?, micro(42)?);
            let grid_winds = u8_at(sec, 46)? & 0x08 != 0;
            let lov = micro(51)?.to_radians();
            let dx = uint(sec, 55, 4)? as f64 / 1000.0;
            let dy = uint(sec, 59, 4)? as f64 / 1000.0;
            let centre = u8_at(sec, 63)?;
            let scan = u8_at(sec, 64)?;
            let (p1, p2) = (micro(65)?.to_radians(), micro(69)?.to_radians());
            if centre & 0x80 != 0 || p1 <= 0.0 || p2 <= 0.0 {
                return Err("grib: a southern Lambert cone is not read".into());
            }
            if scan & 0x30 != 0 {
                return Err(format!("grib: scanning mode {scan:#x} is not read"));
            }
            let n = if (p1 - p2).abs() < 1e-9 {
                p1.sin()
            } else {
                (p1.cos() / p2.cos()).ln() / (tan_half(p2) / tan_half(p1)).ln()
            };
            let mut l = Lambert {
                lov,
                n,
                rf: radius * p1.cos() * tan_half(p1).powf(n) / n,
                radius,
                x1: 0.0,
                y1: 0.0,
                dx: if scan & 0x80 != 0 { -dx } else { dx },
                dy: if scan & 0x40 != 0 { dy } else { -dy },
                grid_winds,
            };
            (l.x1, l.y1) = l.project(la1, lo1);
            Ok((ni, nj, Grid::Lambert(l)))
        }
        t => Err(format!("grib: grid template 3.{t} is not read")),
    }
}

/// The grid's points from sections 5 to 7: the packed values unpacked and
/// spread over the bitmap.
fn points<T>(
    s5: &[u8],
    data: &[u8],
    bitmap: Option<&[u8]>,
    total: usize,
    row: usize,
    f: &mut impl FnMut(Option<f32>) -> T,
) -> Result<Vec<T>, String> {
    let packed = uint(s5, 5, 4)? as usize;
    if packed > total {
        return Err(format!("grib: {packed} values for {total} points"));
    }
    let mut out = Vec::with_capacity(total);
    let mut k = 0usize;
    let mut emit = |v: f32| -> Result<(), String> {
        if let Some(bm) = bitmap {
            loop {
                let byte = bm.get(k / 8).ok_or("grib: the bitmap runs short")?;
                let present = (byte >> (7 - k % 8)) & 1 == 1;
                k += 1;
                if present {
                    break;
                }
                out.push(f(None));
            }
        }
        out.push(f(Some(v)));
        Ok(())
    };
    unpack(s5, data, packed, row, &mut emit)?;
    while out.len() < total && bitmap.is_some() {
        out.push(f(None));
    }
    Ok(out)
}

fn unpack(
    s5: &[u8],
    data: &[u8],
    n: usize,
    row: usize,
    emit: &mut impl FnMut(f32) -> Result<(), String>,
) -> Result<(), String> {
    let tmpl = uint(s5, 9, 2)?;
    let scale = Scale {
        r: f64::from(f32_at(s5, 11)?),
        e: 2f64.powi(sint(s5, 15, 2)? as i32),
        d: 10f64.powi(sint(s5, 17, 2)? as i32),
    };
    let nbits = u32::from(u8_at(s5, 19)?);
    match tmpl {
        0 => {
            let mut bits = Bits { b: data, pos: 0 };
            for _ in 0..n {
                emit(scale.apply(bits.take(nbits)? as i64))?;
            }
            Ok(())
        }
        2 | 3 => {
            for v in complex(s5, data, n, &scale, nbits, tmpl == 3)? {
                emit(v)?;
            }
            Ok(())
        }
        41 => png_packed(data, n, row, &scale, nbits, emit),
        t => Err(format!("grib: data template 5.{t} is not read")),
    }
}

/// PNG packing (5.41): the packed values are the pixels of a greyscale (or
/// RGB/RGBA, for 24 and 32 bits) PNG, `nbits` big-endian bits each. Read a
/// row at a time.
fn png_packed(
    data: &[u8],
    n: usize,
    row: usize,
    scale: &Scale,
    nbits: u32,
    emit: &mut impl FnMut(f32) -> Result<(), String>,
) -> Result<(), String> {
    if nbits == 0 {
        for _ in 0..n {
            emit(scale.apply(0))?;
        }
        return Ok(());
    }
    let mut dec = png::Decoder::new(std::io::Cursor::new(data));
    dec.set_transformations(png::Transformations::IDENTITY);
    let mut reader = dec.read_info().map_err(|e| format!("grib png: {e}"))?;
    let (w, h) = {
        let i = reader.info();
        (i.width as usize, i.height as usize)
    };
    if w * h != n || (w != row && h != 1) {
        return Err(format!("grib png: a {w} x {h} image for {n} values"));
    }
    let mut got = 0;
    while let Some(r) = reader.next_row().map_err(|e| format!("grib png: {e}"))? {
        let data = r.data();
        let mut bits = Bits { b: data, pos: 0 };
        for k in 0..w {
            // Whole bytes read directly: MRMS has 24.5 million points.
            let x = match nbits {
                8 => u64::from(u8_at(data, k)?),
                16 => uint(data, 2 * k, 2)?,
                _ => bits.take(nbits)?,
            };
            emit(scale.apply(x as i64))?;
        }
        got += w;
    }
    if got != n {
        return Err(format!("grib png: {got} values, not {n}"));
    }
    Ok(())
}

/// Complex packing (5.2), with spatial differencing (5.3).
fn complex(
    s5: &[u8],
    data: &[u8],
    n: usize,
    scale: &Scale,
    nbits: u32,
    spatial: bool,
) -> Result<Vec<f32>, String> {
    if u8_at(s5, 22)? != 0 {
        return Err("grib: missing-value management is not read".into());
    }
    let ng = uint(s5, 31, 4)? as usize;
    let width_ref = u64::from(u8_at(s5, 35)?);
    let width_bits = u32::from(u8_at(s5, 36)?);
    let len_ref = uint(s5, 37, 4)?;
    let len_inc = u64::from(u8_at(s5, 41)?);
    let last_len = uint(s5, 42, 4)?;
    let len_bits = u32::from(u8_at(s5, 46)?);
    let (order, extra) = if spatial {
        (usize::from(u8_at(s5, 47)?), usize::from(u8_at(s5, 48)?))
    } else {
        (0, 0)
    };
    if order > 2 || ng > n {
        return Err(format!("grib: {ng} groups, differencing order {order}"));
    }
    // The first values and the minimum of the differences.
    let mut first = Vec::new();
    for i in 0..order {
        first.push(uint(data, i * extra, extra)? as i64);
    }
    let minimum = if order > 0 {
        sint(data, order * extra, extra)?
    } else {
        0
    };
    let mut bits = Bits {
        b: data,
        pos: (order + usize::from(order > 0)) * extra * 8,
    };
    let refs: Vec<u64> = (0..ng)
        .map(|_| bits.take(nbits))
        .collect::<Result<_, _>>()?;
    bits.align();
    let widths: Vec<u64> = (0..ng)
        .map(|_| bits.take(width_bits).map(|w| w + width_ref))
        .collect::<Result<_, _>>()?;
    bits.align();
    let mut lens: Vec<u64> = (0..ng)
        .map(|_| bits.take(len_bits).map(|l| len_ref + l * len_inc))
        .collect::<Result<_, _>>()?;
    bits.align();
    if let Some(l) = lens.last_mut() {
        *l = last_len;
    }
    let mut x: Vec<i64> = Vec::with_capacity(n);
    for ((r, w), l) in refs.iter().zip(&widths).zip(&lens) {
        for _ in 0..*l {
            let v = if *w == 0 { 0 } else { bits.take(*w as u32)? };
            x.push((*r + v) as i64);
        }
    }
    if x.len() != n {
        return Err(format!("grib: groups hold {} values, not {n}", x.len()));
    }
    // Undo the spatial differencing.
    match order {
        1 => {
            let mut prev = first.first().copied().unwrap_or(0);
            if let Some(v) = x.first_mut() {
                *v = prev;
            }
            for v in x.iter_mut().skip(1) {
                prev += *v + minimum;
                *v = prev;
            }
        }
        2 => {
            let (mut a, mut b) = (
                first.first().copied().unwrap_or(0),
                first.get(1).copied().unwrap_or(0),
            );
            for (i, v) in x.iter_mut().enumerate() {
                *v = match i {
                    0 => a,
                    1 => b,
                    _ => {
                        let c = *v + minimum + 2 * b - a;
                        a = b;
                        b = c;
                        c
                    }
                };
            }
        }
        _ => {}
    }
    Ok(x.into_iter().map(|v| scale.apply(v)).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A hand-made message on a 4 x 2 lat/lon grid (rows from 40 N, 1
    /// degree apart, from 10 E), its data section given.
    fn message(sec5: Vec<u8>, sec6: Vec<u8>, data: Vec<u8>) -> Vec<u8> {
        let mut m = b"GRIB\0\0\0\x02".to_vec();
        let mut sec3 = vec![0u8; 72];
        sec3[0..4].copy_from_slice(&72u32.to_be_bytes());
        sec3[4] = 3;
        sec3[30..34].copy_from_slice(&4u32.to_be_bytes());
        sec3[34..38].copy_from_slice(&2u32.to_be_bytes());
        sec3[46..50].copy_from_slice(&40_000_000u32.to_be_bytes());
        sec3[50..54].copy_from_slice(&10_000_000u32.to_be_bytes());
        sec3[63..67].copy_from_slice(&1_000_000u32.to_be_bytes());
        sec3[67..71].copy_from_slice(&1_000_000u32.to_be_bytes());
        let mut sec7 = ((5 + data.len()) as u32).to_be_bytes().to_vec();
        sec7.push(7);
        sec7.extend(data);
        let body: Vec<u8> = [sec3, sec5, sec6, sec7].concat();
        let total = 16 + body.len() + 4;
        m.extend((total as u64).to_be_bytes());
        m.extend(body);
        m.extend(b"7777");
        m
    }

    /// Section 5: `n` values, template `tmpl`, R = 10, E = 1 (x2), D = 1
    /// (/10), `nbits` bits each.
    fn sec5(n: u32, tmpl: u16, nbits: u8) -> Vec<u8> {
        let mut s = vec![0u8; 21];
        s[0..4].copy_from_slice(&21u32.to_be_bytes());
        s[4] = 5;
        s[5..9].copy_from_slice(&n.to_be_bytes());
        s[9..11].copy_from_slice(&tmpl.to_be_bytes());
        s[11..15].copy_from_slice(&10f32.to_bits().to_be_bytes());
        s[15..17].copy_from_slice(&1u16.to_be_bytes());
        s[17..19].copy_from_slice(&1u16.to_be_bytes());
        s[19] = nbits;
        s
    }

    #[test]
    fn simple_packing_scales_and_locates() {
        let m = message(
            sec5(8, 0, 8),
            vec![0, 0, 0, 6, 6, 255],
            vec![0, 1, 2, 3, 4, 5, 6, 200],
        );
        let f = decode(&m).unwrap();
        assert_eq!((f.ni, f.nj), (4, 2));
        assert_eq!(f.values[0], 1.0);
        assert_eq!(f.values[3], 1.6);
        assert_eq!(f.values[7], 41.0);
        assert_eq!(sint(&[0x80, 0x03], 0, 2).unwrap(), -3);
        // Rows run south from 40 N; columns east from 10 E.
        assert_eq!(f.sample(40.0, 10.0), Some(1.0));
        assert_eq!(f.sample(39.0, 13.0), Some(41.0));
        let mid = f.sample(39.5, 10.5).unwrap();
        assert!((mid - (1.0 + 1.2 + 1.8 + 2.0) / 4.0).abs() < 1e-5, "{mid}");
        assert_eq!(f.sample(41.0, 10.0), None, "north of the grid");
        assert_eq!(f.sample(40.0, 9.0), None, "west of the grid");
    }

    /// A bitmap leaves points out; they read as NaN and the packed values
    /// fill the others in order.
    #[test]
    fn a_bitmap_spreads_the_values() {
        // Points 1, 2 and 6 present.
        let m = message(
            sec5(3, 0, 8),
            vec![0, 0, 0, 7, 6, 0, 0b0110_0010],
            vec![0, 5, 10],
        );
        let f = decode(&m).unwrap();
        let shown: Vec<String> = f.values.iter().map(|v| format!("{v}")).collect();
        assert_eq!(shown, ["NaN", "1", "2", "NaN", "NaN", "NaN", "3", "NaN"]);
        // Bilinear needs all four; with one missing, the nearest point.
        assert_eq!(f.sample(39.9, 10.9), Some(1.0));
    }

    /// PNG packing: a 4 x 2 greyscale 16-bit image of the packed values.
    #[test]
    fn png_packing_reads_rows() {
        let mut img = Vec::new();
        {
            let mut e = png::Encoder::new(&mut img, 4, 2);
            e.set_color(png::ColorType::Grayscale);
            e.set_depth(png::BitDepth::Sixteen);
            let mut w = e.write_header().unwrap();
            let px: Vec<u8> = [0u16, 1, 2, 3, 4, 5, 6, 1000]
                .iter()
                .flat_map(|v| v.to_be_bytes())
                .collect();
            w.write_image_data(&px).unwrap();
        }
        let m = message(sec5(8, 41, 16), vec![0, 0, 0, 6, 6, 255], img);
        let f = decode(&m).unwrap();
        assert_eq!(f.values[0], 1.0);
        assert_eq!(f.values[4], 1.8);
        assert_eq!(f.values[7], 201.0);
    }

    #[test]
    fn bounds_pixels_run_from_the_north_west() {
        let b = Bounds {
            south: 30.0,
            west: 170.0,
            north: 40.0,
            east: -170.0,
        };
        let p: Vec<(f64, f64)> = b.pixels(2, 2).collect();
        assert_eq!(p[0], (37.5, 175.0));
        assert_eq!(p[1], (37.5, -175.0), "across the date line");
        assert_eq!(p[3], (32.5, -175.0));
    }

    /// Second-order differencing rebuilds the sequence from its first two
    /// values, the minimum and the packed residues.
    #[test]
    fn second_order_differences_rebuild() {
        // Values 5, 7, 10, 14: second differences 1, 1 (min 1, residues 0, 0).
        let mut x = vec![0i64, 0, 0, 0];
        let (mut a, mut b) = (5i64, 7i64);
        for (i, v) in x.iter_mut().enumerate() {
            *v = match i {
                0 => a,
                1 => b,
                _ => {
                    let c = *v + 1 + 2 * b - a;
                    a = b;
                    b = c;
                    c
                }
            };
        }
        assert_eq!(x, vec![5, 7, 10, 14]);
    }
}
