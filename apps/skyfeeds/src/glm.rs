//! Lightning now: the Geostationary Lightning Mappers of GOES-East and
//! GOES-West (NOAA, public domain, on NOAA's open-data buckets on AWS):
//! a file of the flashes seen every 20 seconds over the Americas and the
//! oceans either side. The files are NetCDF4 (HDF5); this reads just the
//! flash latitudes and longitudes out of them (chunked, shuffled and
//! deflated float arrays), with a small HDF5 walk grown from `weather`'s.
//!
//! (Blitzortung's community network covers the world, but its terms
//! forbid use in apps without its permission, so it is not used.)

use crate::geo::LatLon;

/// The satellites: (name, bucket).
pub const SATELLITES: [(&str, &str); 2] = [
    ("GOES-East", "https://noaa-goes19.s3.amazonaws.com"),
    ("GOES-West", "https://noaa-goes18.s3.amazonaws.com"),
];
pub const PRODUCT: &str = "GLM-L2-LCFA";

/// One flash.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Flash {
    pub pos: LatLon,
    /// When, Unix seconds (the start of its 20 s file).
    pub time: f64,
}

/// The S3 prefix of an hour's files.
pub fn hour_prefix(unix: f64) -> String {
    let days = (unix / 86_400.0).floor() as i64;
    let (y, _, _) = crate::astro::civil(days);
    let doy = days - crate::astro::days_from_civil(y, 1, 1) + 1;
    let h = (unix.rem_euclid(86_400.0) / 3600.0) as u32;
    format!("{PRODUCT}/{y:04}/{doy:03}/{h:02}/")
}

/// The keys of an S3 list answer.
pub fn parse_list(xml: &[u8]) -> Vec<String> {
    let s = String::from_utf8_lossy(xml);
    s.split("<Key>")
        .skip(1)
        .filter_map(|p| p.split_once("</Key>").map(|(k, _)| k.to_string()))
        .collect()
}

/// When a GLM file starts, from its name (`..._s20263190000000_e...`:
/// year, day of year, hour, minute, second, tenth).
pub fn file_start(key: &str) -> Option<f64> {
    let s = key.split("_s").nth(1)?.get(0..14)?;
    let n = |a: usize, b: usize| s.get(a..b)?.parse::<i64>().ok();
    let (y, doy, h, m, sec, tenth) = (
        n(0, 4)?,
        n(4, 7)?,
        n(7, 9)?,
        n(9, 11)?,
        n(11, 13)?,
        n(13, 14)?,
    );
    let days = crate::astro::days_from_civil(y, 1, 1) + doy - 1;
    Some(days as f64 * 86_400.0 + (h * 3600 + m * 60 + sec) as f64 + tenth as f64 / 10.0)
}

// ---------------------------------------------------------------- HDF5

fn le(b: &[u8], at: usize, n: usize) -> Option<u64> {
    let s = b.get(at..at + n)?;
    Some(s.iter().rev().fold(0u64, |a, &x| (a << 8) | u64::from(x)))
}

/// The messages of an HDF5 version 2 object header at `o` (with its
/// continuation blocks): (type, start, size).
fn messages(b: &[u8], o: usize) -> Option<Vec<(u8, usize, usize)>> {
    let flags = *b.get(o + 5)?;
    let mut p = o + 6;
    if flags & 0x20 != 0 {
        p += 16;
    }
    if flags & 0x10 != 0 {
        p += 4;
    }
    let sz = 1usize << (flags & 3);
    let len = le(b, p, sz)? as usize;
    p += sz;
    let parse = |start: usize, end: usize| {
        let mut out = Vec::new();
        let mut q = start;
        while q + 4 <= end {
            let (Some(&t), Some(size)) = (b.get(q), le(b, q + 1, 2)) else {
                break;
            };
            q += 4 + if flags & 4 != 0 { 2 } else { 0 };
            out.push((t, q, size as usize));
            q += size as usize;
        }
        out
    };
    let mut all = parse(p, p + len);
    let mut k = 0;
    while let Some(&(t, q, _)) = all.get(k) {
        k += 1;
        if t == 0x10
            && let (Some(addr), Some(n)) = (le(b, q, 8), le(b, q + 8, 8))
            && b.get(addr as usize..addr as usize + 4) == Some(b"OCHK")
        {
            all.extend(parse(addr as usize + 4, (addr + n) as usize - 4));
        }
    }
    Some(all)
}

/// The dataspace's first dimension.
fn first_dim(b: &[u8], q: usize) -> Option<u64> {
    match b.get(q)? {
        1 => le(b, q + 8, 8),
        2 => le(b, q + 4, 8),
        _ => None,
    }
}

/// The filter ids of a pipeline message.
fn filters(b: &[u8], q: usize) -> Option<Vec<u16>> {
    let version = *b.get(q)?;
    let n = *b.get(q + 1)?;
    let mut p = q + if version == 1 { 8 } else { 2 };
    let mut ids = Vec::new();
    for _ in 0..n {
        let id = le(b, p, 2)? as u16;
        let name_len = if version == 1 || id >= 256 {
            le(b, p + 2, 2)? as usize
        } else {
            0
        };
        let head = if version == 1 || id >= 256 { 8 } else { 6 };
        let nv = le(b, p + head - 2, 2)? as usize;
        let name = if version == 1 {
            name_len.div_ceil(8) * 8
        } else {
            name_len
        };
        let mut vals = nv * 4;
        if version == 1 && nv % 2 == 1 {
            vals += 4;
        }
        p += head + name + vals;
        ids.push(id);
    }
    Some(ids)
}

/// The chunks under a v1 B-tree node: (element offset, filter mask,
/// size, address).
fn chunks(
    b: &[u8],
    node: usize,
    dims: usize,
    out: &mut Vec<(u64, u64, usize, usize)>,
    depth: u32,
) -> Result<(), String> {
    if b.get(node..node + 4) != Some(b"TREE") || depth > 8 {
        return Err("hdf5: no chunk tree".into());
    }
    let level = *b.get(node + 5).ok_or("hdf5: short tree")?;
    let used = le(b, node + 6, 2).ok_or("hdf5: short tree")? as usize;
    let key = 8 + dims * 8;
    let mut p = node + 24;
    for _ in 0..used {
        let size = le(b, p, 4).ok_or("hdf5: short key")? as usize;
        let mask = le(b, p + 4, 4).ok_or("hdf5: short key")?;
        let off = le(b, p + 8, 8).ok_or("hdf5: short key")?;
        let child = le(b, p + key, 8).ok_or("hdf5: short tree")? as usize;
        if level == 0 {
            out.push((off, mask, size, child));
        } else {
            chunks(b, child, dims, out, depth + 1)?;
        }
        p += key + 8;
    }
    Ok(())
}

/// The float array whose attributes mention `name`, from an HDF5 file:
/// chunked (a v1 B-tree), each chunk shuffled and deflated or neither.
pub fn float_array(b: &[u8], name: &[u8]) -> Result<Vec<f32>, String> {
    let mut at = 0;
    while let Some(i) = b
        .get(at..)
        .and_then(|s| s.windows(4).position(|w| w == b"OHDR"))
    {
        let o = at + i;
        at = o + 4;
        let Some(msgs) = messages(b, o) else { continue };
        let attrs = msgs.iter().filter(|m| m.0 == 0x0C).any(|&(_, q, s)| {
            b.get(q..q + s)
                .is_some_and(|a| a.windows(name.len()).any(|w| w == name))
        });
        if !attrs {
            continue;
        }
        let n = msgs
            .iter()
            .find(|m| m.0 == 0x01)
            .and_then(|m| first_dim(b, m.1))
            .ok_or("hdf5: no dataspace")? as usize;
        let f = msgs
            .iter()
            .find(|m| m.0 == 0x0B)
            .and_then(|m| filters(b, m.1))
            .unwrap_or_default();
        let &(_, q, _) = msgs.iter().find(|m| m.0 == 0x08).ok_or("hdf5: no layout")?;
        if b.get(q) != Some(&3) || b.get(q + 1) != Some(&2) {
            return Err("hdf5: not a version 3 chunked layout".into());
        }
        let dims = usize::from(*b.get(q + 2).ok_or("hdf5: short layout")?);
        let tree = le(b, q + 3, 8).ok_or("hdf5: short layout")? as usize;
        let elem = le(b, q + 11 + (dims - 1) * 4, 4).ok_or("hdf5: short layout")?;
        if elem != 4 {
            return Err(format!("hdf5: {elem}-byte elements"));
        }
        let mut out = vec![f32::NAN; n];
        if n == 0 {
            return Ok(out);
        }
        let mut list = Vec::new();
        chunks(b, tree, dims, &mut list, 0)?;
        for (off, mask, size, addr) in list {
            let raw = b
                .get(addr..addr + size)
                .ok_or("hdf5: chunk outside the file")?;
            let mut bytes = raw.to_vec();
            // Undo the pipeline backwards; a set mask bit skips that filter.
            for (k, id) in f.iter().enumerate().rev() {
                if mask & (1 << k) != 0 {
                    continue;
                }
                bytes = match id {
                    1 => miniz_oxide::inflate::decompress_to_vec_zlib(&bytes)
                        .map_err(|e| format!("hdf5: inflate: {e:?}"))?,
                    2 => unshuffle(&bytes, 4),
                    _ => return Err(format!("hdf5: filter {id}")),
                };
            }
            for (i, c) in bytes.as_chunks::<4>().0.iter().enumerate() {
                if let Some(d) = out.get_mut(off as usize + i) {
                    *d = f32::from_le_bytes(*c);
                }
            }
        }
        return Ok(out);
    }
    Err(format!(
        "hdf5: no dataset {}",
        String::from_utf8_lossy(name)
    ))
}

/// HDF5's shuffle undone: the bytes of `size`-byte elements stored byte
/// plane by byte plane.
pub fn unshuffle(b: &[u8], size: usize) -> Vec<u8> {
    let n = b.len() / size;
    let mut out = vec![0u8; b.len()];
    for (k, plane) in b.chunks(n.max(1)).take(size).enumerate() {
        for (i, &x) in plane.iter().enumerate() {
            if let Some(d) = out.get_mut(i * size + k) {
                *d = x;
            }
        }
    }
    // Any tail past whole elements stays as it was.
    if let (Some(d), Some(s)) = (out.get_mut(n * size..), b.get(n * size..)) {
        d.copy_from_slice(s);
    }
    out
}

/// The flashes of one GLM file that started at `time`.
pub fn parse_glm(b: &[u8], time: f64) -> Result<Vec<Flash>, String> {
    if !b.starts_with(b"\x89HDF") {
        return Err("glm: not an HDF5 file".into());
    }
    let lat = float_array(
        b,
        b"flash centroid (mean constituent event latitude weighted by their energies) latitude",
    )?;
    let lon = float_array(
        b,
        b"flash centroid (mean constituent event latitude weighted by their energies) longitude",
    )?;
    if lat.len() != lon.len() {
        return Err(format!(
            "glm: {} latitudes, {} longitudes",
            lat.len(),
            lon.len()
        ));
    }
    Ok(lat
        .into_iter()
        .zip(lon)
        .filter(|(a, o)| a.abs() <= 90.0 && o.abs() <= 180.0)
        .map(|(a, o)| Flash {
            pos: LatLon::new(f64::from(a), f64::from(o)),
            time,
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_and_times() {
        let k = "GLM-L2-LCFA/2026/319/00/OR_GLM-L2-LCFA_G19_s20263190000200_e20263190000400_c20263190000413.nc";
        let t = file_start(k).unwrap();
        assert_eq!(t, crate::astro::iso_unix("2026-11-15T00:00:20Z").unwrap());
        assert_eq!(hour_prefix(t), "GLM-L2-LCFA/2026/319/00/");
        let xml = b"<ListBucketResult><Contents><Key>a/b_s1.nc</Key><Size>1</Size></Contents><Contents><Key>c</Key></Contents></ListBucketResult>";
        assert_eq!(parse_list(xml), vec!["a/b_s1.nc", "c"]);
    }

    #[test]
    fn shuffles_undo() {
        let vals = [1.5f32, -2.25, 1e30];
        let raw: Vec<u8> = vals.iter().flat_map(|v| v.to_le_bytes()).collect();
        let mut shuffled = vec![0u8; raw.len()];
        for (i, c) in raw.chunks(4).enumerate() {
            for (k, &x) in c.iter().enumerate() {
                shuffled[k * 3 + i] = x;
            }
        }
        assert_eq!(unshuffle(&shuffled, 4), raw);
    }

    /// A real GLM file (GOES-19, 2026-11-15 00:00:00, recorded): its 316
    /// flashes, all in GOES-East's view.
    #[test]
    fn a_glm_file_reads() {
        let b = crate::net::gunzip(include_bytes!("../samples/glm.nc.gz")).unwrap();
        let f = parse_glm(&b, 0.0).unwrap();
        assert_eq!(f.len(), 316);
        assert!(
            f.iter()
                .all(|x| x.pos.lat.abs() < 60.0 && (-160.0..10.0).contains(&x.pos.lon)),
            "{:?}",
            f.first()
        );
    }
}
