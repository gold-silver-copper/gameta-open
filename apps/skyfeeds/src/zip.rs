//! Reading zip files (KMZ, GeoNames' dumps): the central directory, and
//! each entry stored or deflated. No zip64, no encryption.

/// The most an entry may inflate to.
const LIMIT: usize = 256 << 20;

fn u16_at(b: &[u8], at: usize) -> Result<usize, String> {
    b.get(at..at + 2)
        .and_then(|s| <[u8; 2]>::try_from(s).ok())
        .map(|s| usize::from(u16::from_le_bytes(s)))
        .ok_or_else(|| format!("zip: short at {at}"))
}

fn u32_at(b: &[u8], at: usize) -> Result<usize, String> {
    b.get(at..at + 4)
        .and_then(|s| <[u8; 4]>::try_from(s).ok())
        .map(|s| u32::from_le_bytes(s) as usize)
        .ok_or_else(|| format!("zip: short at {at}"))
}

/// Every entry's name and contents, in the archive's order.
pub fn entries(b: &[u8]) -> Result<Vec<(String, Vec<u8>)>, String> {
    // The end of central directory record: its signature, searched for
    // from the end (a comment may follow it).
    let from = b.len().saturating_sub(22 + 65_535);
    let eocd = (from..b.len().saturating_sub(21))
        .rev()
        .find(|&i| b.get(i..i + 4) == Some(&[0x50, 0x4b, 5, 6]))
        .ok_or("zip: not a zip")?;
    let count = u16_at(b, eocd + 10)?;
    let mut at = u32_at(b, eocd + 16)?;
    let mut out = Vec::with_capacity(count);
    for _ in 0..count {
        if b.get(at..at + 4) != Some(&[0x50, 0x4b, 1, 2]) {
            return Err(format!("zip: bad directory entry at {at}"));
        }
        let method = u16_at(b, at + 10)?;
        let size = u32_at(b, at + 20)?;
        let (n, extra, comment) = (
            u16_at(b, at + 28)?,
            u16_at(b, at + 30)?,
            u16_at(b, at + 32)?,
        );
        let local = u32_at(b, at + 42)?;
        let name = b
            .get(at + 46..at + 46 + n)
            .map(|s| String::from_utf8_lossy(s).into_owned())
            .ok_or("zip: short name")?;
        at += 46 + n + extra + comment;
        // The data follows the local header, whose name and extra lengths
        // may differ from the directory's.
        let start = local + 30 + u16_at(b, local + 26)? + u16_at(b, local + 28)?;
        let data = b
            .get(start..start + size)
            .ok_or_else(|| format!("zip: {name}: short data"))?;
        let body = match method {
            0 => data.to_vec(),
            8 => miniz_oxide::inflate::decompress_to_vec_with_limit(data, LIMIT)
                .map_err(|e| format!("zip: {name}: {e:?}"))?,
            m => return Err(format!("zip: {name}: method {m}")),
        };
        out.push((name, body));
    }
    Ok(out)
}

/// The first entry whose name ends with `suffix`.
pub fn find(b: &[u8], suffix: &str) -> Result<Vec<u8>, String> {
    entries(b)?
        .into_iter()
        .find(|(n, _)| n.to_ascii_lowercase().ends_with(suffix))
        .map(|(_, d)| d)
        .ok_or_else(|| format!("zip: no {suffix}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kmz_and_dumps_read() {
        let kmz = include_bytes!("../samples/nhc_track.kmz");
        let e = entries(kmz).unwrap();
        assert!(e.len() > 5, "the track's KML and its icons");
        assert!(String::from_utf8_lossy(&find(kmz, ".kml").unwrap()).contains("<kml"));
        let cities = find(include_bytes!("../samples/geonames_cities.zip"), ".txt").unwrap();
        assert!(String::from_utf8_lossy(&cities).contains("San Diego"));
        assert!(entries(b"not a zip").is_err());
    }
}
