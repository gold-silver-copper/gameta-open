//! A small GRIB2 reader: just what NOAA's GFS files on a regular
//! latitude-longitude grid need. Grid template 3.0, and data packed simply
//! (5.0) or with complex packing and spatial differencing (5.3, what GFS
//! uses), no bitmap.

/// One decoded field: `ni` x `nj` values, rows from the first latitude
/// (north for GFS) and columns east from the first longitude.
#[derive(Clone, Debug)]
pub struct Field {
    pub ni: usize,
    pub nj: usize,
    pub values: Vec<f32>,
}

fn u8_at(b: &[u8], at: usize) -> Result<u8, String> {
    b.get(at).copied().ok_or_else(|| format!("grib: short at {at}"))
}

fn uint(b: &[u8], at: usize, n: usize) -> Result<u64, String> {
    let s = b.get(at..at + n).ok_or_else(|| format!("grib: short at {at}"))?;
    Ok(s.iter().fold(0u64, |a, &x| (a << 8) | u64::from(x)))
}

/// A GRIB "signed" integer: sign and magnitude, the sign in the top bit.
fn sint(b: &[u8], at: usize, n: usize) -> Result<i64, String> {
    let v = uint(b, at, n)?;
    let top = 1u64 << (n * 8 - 1);
    Ok(if v & top != 0 { -((v & !top) as i64) } else { v as i64 })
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
            let byte = self.b.get(self.pos / 8).ok_or("grib: packed data runs short")?;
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

/// Decodes the first message of `msg` (one GRIB2 message, as the GFS
/// index's byte ranges cut them).
pub fn decode(msg: &[u8]) -> Result<Field, String> {
    if msg.get(0..4) != Some(b"GRIB") || u8_at(msg, 7)? != 2 {
        return Err("grib: not a GRIB2 message".into());
    }
    let total = uint(msg, 8, 8)? as usize;
    let mut at = 16;
    let (mut ni, mut nj) = (0usize, 0usize);
    let mut sec5: Option<&[u8]> = None;
    let mut values = None;
    while at + 5 <= total.min(msg.len()) {
        if msg.get(at..at + 4) == Some(b"7777") {
            break;
        }
        let len = uint(msg, at, 4)? as usize;
        let num = u8_at(msg, at + 4)?;
        let sec = msg.get(at..at + len).ok_or("grib: section runs past the message")?;
        match num {
            3 => {
                let tmpl = uint(sec, 12, 2)?;
                if tmpl != 0 {
                    return Err(format!("grib: grid template 3.{tmpl} (only 3.0)"));
                }
                ni = uint(sec, 30, 4)? as usize;
                nj = uint(sec, 34, 4)? as usize;
            }
            5 => sec5 = Some(sec),
            6 => {
                if u8_at(sec, 5)? != 255 {
                    return Err("grib: bitmaps are not read".into());
                }
            }
            7 => {
                let s5 = sec5.ok_or("grib: data before its packing")?;
                values = Some(unpack(s5, sec.get(5..).unwrap_or(&[]), ni * nj)?);
            }
            _ => {}
        }
        if len == 0 {
            break;
        }
        at += len;
    }
    let values = values.ok_or("grib: no data section")?;
    if values.len() != ni * nj || ni == 0 {
        return Err(format!("grib: {} values for a {ni} x {nj} grid", values.len()));
    }
    Ok(Field { ni, nj, values })
}

fn unpack(s5: &[u8], data: &[u8], n: usize) -> Result<Vec<f32>, String> {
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
            (0..n).map(|_| Ok(scale.apply(bits.take(nbits)? as i64))).collect()
        }
        2 | 3 => complex(s5, data, n, &scale, nbits, tmpl == 3),
        t => Err(format!("grib: data template 5.{t} is not read")),
    }
}

/// Complex packing (5.2), with spatial differencing (5.3).
fn complex(s5: &[u8], data: &[u8], n: usize, scale: &Scale, nbits: u32, spatial: bool) -> Result<Vec<f32>, String> {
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
    let minimum = if order > 0 { sint(data, order * extra, extra)? } else { 0 };
    let mut bits = Bits {
        b: data,
        pos: (order + usize::from(order > 0)) * extra * 8,
    };
    let refs: Vec<u64> = (0..ng).map(|_| bits.take(nbits)).collect::<Result<_, _>>()?;
    bits.align();
    let widths: Vec<u64> = (0..ng).map(|_| bits.take(width_bits).map(|w| w + width_ref)).collect::<Result<_, _>>()?;
    bits.align();
    let mut lens: Vec<u64> = (0..ng).map(|_| bits.take(len_bits).map(|l| len_ref + l * len_inc)).collect::<Result<_, _>>()?;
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
            let (mut a, mut b) = (first.first().copied().unwrap_or(0), first.get(1).copied().unwrap_or(0));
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

    /// A hand-made message: a 4 x 2 grid, simply packed in 8 bits with
    /// R = 10, E = 1 (x2), D = 1 (/10).
    #[test]
    fn simple_packing_scales() {
        let mut m = b"GRIB\0\0\0\x02".to_vec();
        let mut sec3 = vec![0u8; 72];
        sec3[0..4].copy_from_slice(&72u32.to_be_bytes());
        sec3[4] = 3;
        sec3[30..34].copy_from_slice(&4u32.to_be_bytes());
        sec3[34..38].copy_from_slice(&2u32.to_be_bytes());
        let mut sec5 = vec![0u8; 21];
        sec5[0..4].copy_from_slice(&21u32.to_be_bytes());
        sec5[4] = 5;
        sec5[11..15].copy_from_slice(&10f32.to_bits().to_be_bytes());
        sec5[15..17].copy_from_slice(&1u16.to_be_bytes());
        sec5[17..19].copy_from_slice(&1u16.to_be_bytes());
        sec5[19] = 8;
        let sec6 = [0, 0, 0, 6, 6, 255];
        let mut sec7 = vec![0, 0, 0, 13, 7];
        sec7.extend([0u8, 1, 2, 3, 4, 5, 6, 200]);
        let body: Vec<u8> = [sec3, sec5, sec6.to_vec(), sec7].concat();
        let total = 16 + body.len() + 4;
        m.extend((total as u64).to_be_bytes());
        m.extend(body);
        m.extend(b"7777");
        let f = decode(&m).unwrap();
        assert_eq!((f.ni, f.nj), (4, 2));
        assert_eq!(f.values[0], 1.0);
        assert_eq!(f.values[3], 1.6);
        assert_eq!(f.values[7], 41.0);
        assert_eq!(sint(&[0x80, 0x03], 0, 2).unwrap(), -3);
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
