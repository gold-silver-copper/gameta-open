//! Per-demo disk cache paths, binary float caches, and pure-Rust archive
//! helpers (ZIP, gzip, tar, zlib) shared across data loaders.

use engine::data::{Cache, store, u16le as raw_u16le, u32le as raw_u32le};
use std::path::{Path, PathBuf};

/// Per-demo cache directory under `demos/data/<demo>/`.
pub fn dir(demo: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("data").join(demo)
}

/// Per-demo HTTP/disk cache rooted at `demos/data/<demo>/`.
pub fn cache(demo: &str) -> Cache {
    Cache::new(dir(demo))
}

/// Persist a slice of `f32` in little-endian form atomically.
pub fn save_f32(path: &Path, v: &[f32]) -> Result<(), String> {
    let bytes: Vec<u8> = v.iter().flat_map(|x| x.to_le_bytes()).collect();
    store(path, &bytes)
}

/// Read exactly `n` little-endian `f32` values, returning `None` if absent or mismatched.
pub fn load_f32(path: &Path, n: usize) -> Option<Vec<f32>> {
    let bytes = std::fs::read(path).ok()?;
    if bytes.len() != n * 4 {
        return None;
    }
    Some(
        bytes
            .as_chunks::<4>()
            .0
            .iter()
            .map(|c| f32::from_le_bytes(*c))
            .collect(),
    )
}

/// IEEE 802.3 CRC-32 checksum.
pub fn crc32(bytes: &[u8]) -> u32 {
    let mut c = 0xffff_ffffu32;
    for &b in bytes {
        c ^= u32::from(b);
        for _ in 0..8 {
            c = if c & 1 != 0 {
                (c >> 1) ^ 0xedb8_8320
            } else {
                c >> 1
            };
        }
    }
    !c
}

/// One entry in a ZIP archive's central directory.
pub struct ZipEntry {
    pub name: String,
    pub method: u16,
    pub crc: u32,
    pub csize: u64,
    pub size: u64,
    /// Offset where its local file header starts in the archive.
    pub offset: u64,
}

/// Parse the entries of a ZIP central directory slice.
pub fn central_directory(cd: &[u8]) -> Result<Vec<ZipEntry>, String> {
    let mut out = Vec::new();
    let mut at = 0;
    while raw_u32le(cd, at) == Some(0x0201_4b50) {
        let field = |o: usize| raw_u32le(cd, at + o).ok_or("zip: central directory cut short");
        let short = |o: usize| {
            raw_u16le(cd, at + o)
                .map(usize::from)
                .ok_or("zip: central directory cut short")
        };
        let (nl, el, cl) = (short(28)?, short(30)?, short(32)?);
        let name = cd.get(at + 46..at + 46 + nl).ok_or("zip: name cut short")?;
        let (csize, size, offset) = (field(20)?, field(24)?, field(42)?);
        if [csize, size, offset].contains(&u32::MAX) {
            return Err("zip: zip64 entries are not supported".into());
        }
        out.push(ZipEntry {
            name: String::from_utf8_lossy(name).into_owned(),
            method: raw_u16le(cd, at + 10).ok_or("zip: cut short")?,
            crc: field(16)?,
            csize: u64::from(csize),
            size: u64::from(size),
            offset: u64::from(offset),
        });
        at += 46 + nl + el + cl;
    }
    if out.is_empty() {
        return Err("zip: no central directory entries".into());
    }
    Ok(out)
}

/// Parse all central directory entries of an in-memory ZIP archive.
pub fn zip_entries(zip: &[u8]) -> Result<Vec<ZipEntry>, String> {
    let lo = zip.len().saturating_sub(22 + 65535);
    let eocd = (lo..zip.len().saturating_sub(21))
        .rev()
        .find(|&i| raw_u32le(zip, i) == Some(0x0605_4b50))
        .ok_or("zip: no end of central directory")?;
    let size = raw_u32le(zip, eocd + 12).ok_or("zip: cut short")? as usize;
    let start = raw_u32le(zip, eocd + 16).ok_or("zip: cut short")? as usize;
    central_directory(
        zip.get(start..start + size)
            .ok_or("zip: central directory out of bounds")?,
    )
}

/// Inflate a single [`ZipEntry`] from a slice starting at its local file header.
pub fn entry_data(local: &[u8], e: &ZipEntry, verify_crc: bool) -> Result<Vec<u8>, String> {
    if raw_u32le(local, 0) != Some(0x0403_4b50) {
        return Err(format!("zip {}: no local header", e.name));
    }
    let nl = usize::from(raw_u16le(local, 26).ok_or("zip: cut short")?);
    let el = usize::from(raw_u16le(local, 28).ok_or("zip: cut short")?);
    let start = 30 + nl + el;
    let raw = local
        .get(start..start + e.csize as usize)
        .ok_or_else(|| format!("zip {}: data cut short", e.name))?;
    let data = match e.method {
        0 => raw.to_vec(),
        8 => miniz_oxide::inflate::decompress_to_vec_with_limit(raw, e.size as usize)
            .map_err(|err| format!("zip {}: inflate: {err:?}", e.name))?,
        m => {
            return Err(format!(
                "zip {}: compression method {m} not supported",
                e.name
            ));
        }
    };
    if data.len() as u64 != e.size || (verify_crc && crc32(&data) != e.crc) {
        return Err(format!("zip {}: corrupt (size or CRC)", e.name));
    }
    Ok(data)
}

/// Extract the entry whose name ends with `suffix` from an in-memory ZIP archive.
pub fn zip_file(zip: &[u8], entries: &[ZipEntry], suffix: &str) -> Result<Vec<u8>, String> {
    let e = entries
        .iter()
        .find(|e| e.name.ends_with(suffix))
        .ok_or_else(|| format!("zip: no {suffix}"))?;
    let local = zip
        .get(e.offset as usize..)
        .ok_or("zip: entry out of bounds")?;
    entry_data(local, e, false)
}

/// Inflate all entries of an in-memory ZIP archive into `(name, bytes)`.
pub fn unzip(zip: &[u8]) -> Result<Vec<(String, Vec<u8>)>, String> {
    let entries = zip_entries(zip)?;
    let mut out = Vec::with_capacity(entries.len());
    for e in &entries {
        let local = zip
            .get(e.offset as usize..)
            .ok_or("zip: entry out of bounds")?;
        let bytes = entry_data(local, e, false)?;
        out.push((e.name.clone(), bytes));
    }
    Ok(out)
}

/// Decompress a gzip stream (RFC 1952).
pub fn gunzip(gz: &[u8]) -> Result<Vec<u8>, String> {
    if gz.len() < 18 || gz.get(0..2) != Some(&[0x1f, 0x8b]) {
        return Err("gzip: bad header".into());
    }
    let flags = gz.get(3).copied().unwrap_or(0);
    let mut at = 10usize;
    if flags & 4 != 0 {
        at += 2 + usize::from(raw_u16le(gz, at).unwrap_or(0));
    }
    if flags & 8 != 0 {
        while gz.get(at).copied().unwrap_or(0) != 0 {
            at += 1;
        }
        at += 1;
    }
    if flags & 16 != 0 {
        while gz.get(at).copied().unwrap_or(0) != 0 {
            at += 1;
        }
        at += 1;
    }
    if flags & 2 != 0 {
        at += 2;
    }
    let body = gz.get(at..).unwrap_or(&[]);
    miniz_oxide::inflate::decompress_to_vec(body).map_err(|e| format!("gzip: {e:?}"))
}

/// Find a named member inside a POSIX tar archive.
pub fn untar<'a>(tar: &'a [u8], want: &str) -> Result<&'a [u8], String> {
    let mut at = 0usize;
    while at + 512 <= tar.len() {
        let hdr = tar.get(at..at + 512).unwrap_or(&[]);
        if hdr.iter().all(|&b| b == 0) {
            break;
        }
        let name = std::str::from_utf8(hdr.get(0..100).unwrap_or(&[]))
            .unwrap_or("")
            .trim_end_matches('\0');
        let size_s = std::str::from_utf8(hdr.get(124..136).unwrap_or(&[]))
            .unwrap_or("")
            .trim_matches(|c: char| c == '\0' || c == ' ');
        let size = usize::from_str_radix(size_s, 8).unwrap_or(0);
        let start = at + 512;
        if name == want || name.ends_with(&format!("/{want}")) {
            return tar
                .get(start..start + size)
                .ok_or_else(|| format!("tar: {want} is cut short"));
        }
        at = start + size.div_ceil(512) * 512;
    }
    Err(format!("tar: {want} not found"))
}

/// Inflate a zlib-compressed UTF-8 text blob.
pub fn inflate_str(bytes: &[u8]) -> Result<String, String> {
    let raw = miniz_oxide::inflate::decompress_to_vec_zlib(bytes)
        .map_err(|e| format!("snapshot inflate: {e:?}"))?;
    String::from_utf8(raw).map_err(|e| format!("snapshot utf8: {e}"))
}
