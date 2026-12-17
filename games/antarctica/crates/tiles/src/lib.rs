//! The antarctica game's terrain on disk: heights and rock cover on the
//! grid the data uses (EPSG:3031, WGS 84 Antarctic Polar Stereographic), in
//! square tiles at three levels of detail.
//!
//! - [`Level::Continent`]: 4 km cells, one tile for the whole continent (the map, the far horizon).
//! - [`Level::Coarse`]: 500 m cells, 200 km tiles, wherever there is land or ice.
//! - [`Level::Fine`]: 32 m cells, 100 km tiles (the REMA mosaic's own tiles), at chosen places.
//!
//! Every level's tiles start from the same corner ([`ORIGIN`], [`ORIGIN`])
//! and a tile holds one more sample than it has cells on each side, so the
//! samples on its east and north edges are its neighbours' first: a height
//! anywhere inside a tile is read from that tile alone.
//!
//! Heights are metres above the geoid (sea level), 10 cm steps; a sample
//! with no data is the sea. Rock is the share of the sample's cell that is
//! bare rock, 0 to 255.

pub mod blue;
pub mod flow;
pub mod proj;

use seed::num::lerp;

/// The south-west corner of every level's tile 0_0, metres east and north of the pole.
pub const ORIGIN: f64 = -3_200_000.0;

/// A height that is no data: the open sea.
pub const SEA: u16 = 0;
/// Metres per step of a stored height.
pub const STEP: f32 = 0.1;
/// The height of stored value 1 (every value above is [`STEP`] higher).
pub const LOWEST: f32 = -100.0;

/// A height in metres as stored: the nearest 10 cm step, clamped to what fits (-100 to 6453 m).
pub fn quantise(h: f32) -> u16 {
    if !h.is_finite() {
        return SEA;
    }
    ((h - LOWEST) / STEP)
        .round()
        .clamp(0.0, f32::from(u16::MAX - 1)) as u16
        + 1
}

/// A stored height in metres, `None` for the sea.
pub fn height_of(q: u16) -> Option<f32> {
    (q != SEA).then(|| LOWEST + f32::from(q - 1) * STEP)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Level {
    Continent,
    Coarse,
    Fine,
}

impl Level {
    pub const ALL: [Level; 3] = [Level::Continent, Level::Coarse, Level::Fine];

    /// Metres between samples.
    pub fn cell(self) -> f64 {
        match self {
            Level::Continent => 4000.0,
            Level::Coarse => 500.0,
            Level::Fine => 32.0,
        }
    }

    /// Cells along a tile's side.
    pub fn cells(self) -> u32 {
        match self {
            Level::Continent => 1600,
            Level::Coarse => 400,
            Level::Fine => 3125,
        }
    }

    /// Samples along a tile's side (its cells and one more).
    pub fn samples(self) -> usize {
        self.cells() as usize + 1
    }

    /// Metres along a tile's side.
    pub fn span(self) -> f64 {
        self.cell() * f64::from(self.cells())
    }

    /// The folder its tiles are in.
    pub fn dir(self) -> &'static str {
        match self {
            Level::Continent => "4km",
            Level::Coarse => "500m",
            Level::Fine => "32m",
        }
    }

    fn id(self) -> u8 {
        match self {
            Level::Continent => 0,
            Level::Coarse => 1,
            Level::Fine => 2,
        }
    }

    fn of(id: u8) -> Option<Level> {
        Level::ALL.into_iter().find(|l| l.id() == id)
    }

    /// The tile holding the point `x`, `y` (metres): its column east and row north.
    pub fn tile_at(self, x: f64, y: f64) -> (i32, i32) {
        let s = self.span();
        (
            ((x - ORIGIN) / s).floor() as i32,
            ((y - ORIGIN) / s).floor() as i32,
        )
    }

    /// The south-west corner of tile `tx`, `ty`, metres.
    pub fn corner(self, tx: i32, ty: i32) -> (f64, f64) {
        let s = self.span();
        (ORIGIN + f64::from(tx) * s, ORIGIN + f64::from(ty) * s)
    }

    /// The tile's file, under the data folder.
    pub fn file(self, tx: i32, ty: i32) -> String {
        format!("{}/{tx:02}_{ty:02}.tile", self.dir())
    }
}

/// One tile: `samples()` squared heights and rock covers, row by row from
/// the south, each row from the west.
#[derive(Clone, Debug, PartialEq)]
pub struct Tile {
    pub level: Level,
    pub tx: i32,
    pub ty: i32,
    pub heights: Vec<u16>,
    pub rock: Vec<u8>,
}

const MAGIC: &[u8; 4] = b"ANTT";
/// The format's version, written in every tile. A change to the format
/// bumps it, and [`Tile::decode`] goes on reading the versions before, so
/// tiles already baked (the whole continent's 32 m set among them) are
/// rewritten in the new one by `antarctica-bake --only reencode`, from
/// themselves, with nothing downloaded again.
const VERSION: u8 = 1;

impl Tile {
    /// A tile all sea and no rock.
    pub fn sea(level: Level, tx: i32, ty: i32) -> Tile {
        let n = level.samples() * level.samples();
        Tile {
            level,
            tx,
            ty,
            heights: vec![SEA; n],
            rock: vec![0; n],
        }
    }

    pub fn corner(&self) -> (f64, f64) {
        self.level.corner(self.tx, self.ty)
    }

    fn index(&self, i: usize, j: usize) -> Option<usize> {
        let n = self.level.samples();
        (i < n && j < n).then_some(j * n + i)
    }

    /// The stored height of sample `i` east, `j` north, `None` outside the tile.
    pub fn raw(&self, i: usize, j: usize) -> Option<u16> {
        self.index(i, j).and_then(|k| self.heights.get(k).copied())
    }

    /// The height of sample `i`, `j` in metres; the sea is 0.
    pub fn sample(&self, i: usize, j: usize) -> Option<f32> {
        self.raw(i, j).map(|q| height_of(q).unwrap_or(0.0))
    }

    /// Whether any sample is land or ice.
    pub fn any_land(&self) -> bool {
        self.heights.iter().any(|&q| q != SEA)
    }

    /// Where the point `x`, `y` falls among the samples: the sample to its
    /// south-west and the fractions east and north of it. `None` outside.
    pub fn locate(&self, x: f64, y: f64) -> Option<(usize, usize, f32, f32)> {
        let (x0, y0) = self.corner();
        let c = self.level.cell();
        let u = (x - x0) / c;
        let v = (y - y0) / c;
        let cells = f64::from(self.level.cells());
        if !(0.0..=cells).contains(&u) || !(0.0..=cells).contains(&v) {
            return None;
        }
        let i = (u.floor() as usize).min(self.level.cells() as usize - 1);
        let j = (v.floor() as usize).min(self.level.cells() as usize - 1);
        Some((i, j, (u - i as f64) as f32, (v - j as f64) as f32))
    }

    /// The height at `x`, `y` (metres), bilinear between samples; the sea
    /// is 0. (The game draws a smooth curve through the samples, reading
    /// across tiles: `Sampler` in the game.)
    pub fn height(&self, x: f64, y: f64) -> Option<f32> {
        let (i, j, fu, fv) = self.locate(x, y)?;
        let a = self.sample(i, j)?;
        let b = self.sample(i + 1, j)?;
        let c = self.sample(i, j + 1)?;
        let d = self.sample(i + 1, j + 1)?;
        Some(lerp(lerp(a, b, fu), lerp(c, d, fu), fv))
    }

    /// The share of bare rock at `x`, `y`, 0 to 1, bilinear.
    pub fn rock(&self, x: f64, y: f64) -> Option<f32> {
        let (i, j, fu, fv) = self.locate(x, y)?;
        let r = |i, j| {
            self.index(i, j)
                .and_then(|k| self.rock.get(k))
                .map(|&r| f32::from(r) / 255.0)
        };
        Some(lerp(
            lerp(r(i, j)?, r(i + 1, j)?, fu),
            lerp(r(i, j + 1)?, r(i + 1, j + 1)?, fu),
            fv,
        ))
    }

    /// Whether `x`, `y` is open sea (every sample around it has no data).
    pub fn sea_at(&self, x: f64, y: f64) -> Option<bool> {
        let (i, j, _, _) = self.locate(x, y)?;
        Some(
            [(i, j), (i + 1, j), (i, j + 1), (i + 1, j + 1)]
                .iter()
                .all(|&(i, j)| self.raw(i, j) == Some(SEA)),
        )
    }

    /// The tile as a file's bytes: a header, then the heights and the rock,
    /// each as differences from the sample before, compressed.
    pub fn encode(&self) -> Vec<u8> {
        let mut out = header(MAGIC, VERSION, self.level, self.tx, self.ty);
        let mut last = 0u16;
        let mut h = Vec::with_capacity(self.heights.len() * 2);
        for &q in &self.heights {
            h.extend_from_slice(&q.wrapping_sub(last).to_le_bytes());
            last = q;
        }
        let mut last = 0u8;
        let r: Vec<u8> = self
            .rock
            .iter()
            .map(|&v| {
                let d = v.wrapping_sub(last);
                last = v;
                d
            })
            .collect();
        pack(&mut out, &h);
        pack(&mut out, &r);
        out
    }

    /// A tile from a file's bytes, refused (saying why) if they are not one.
    pub fn decode(bytes: &[u8]) -> Result<Tile, String> {
        let (mut r, level, tx, ty) = Reader::open(bytes, MAGIC, VERSION, "tile")?;
        let n = level.samples() * level.samples();
        let h = r.whole(n * 2, "heights")?;
        let mut last = 0u16;
        let heights = h
            .as_chunks::<2>()
            .0
            .iter()
            .map(|&b| {
                last = last.wrapping_add(u16::from_le_bytes(b));
                last
            })
            .collect();
        let rd = r.whole(n, "rock")?;
        let mut last = 0u8;
        let rock = rd
            .iter()
            .map(|&d| {
                last = last.wrapping_add(d);
                last
            })
            .collect();
        Ok(Tile {
            level,
            tx,
            ty,
            heights,
            rock,
        })
    }
}

/// How every file of the game's starts: its kind's four letters, the
/// version written, then which tile it is. Its parts follow ([`pack`]).
fn header(magic: &[u8; 4], version: u8, level: Level, tx: i32, ty: i32) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(magic);
    out.push(version);
    out.push(level.id());
    out.extend_from_slice(&tx.to_le_bytes());
    out.extend_from_slice(&ty.to_le_bytes());
    out
}

/// Adds `part` to a file: compressed, its compressed length before it.
fn pack(out: &mut Vec<u8>, part: &[u8]) {
    let z = miniz_oxide::deflate::compress_to_vec_zlib(part, 9);
    out.extend_from_slice(&(z.len() as u32).to_le_bytes());
    out.extend_from_slice(&z);
}

struct Reader<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl<'a> Reader<'a> {
    /// A file of the kind `magic` begins (a `what`, when refused), read
    /// past its header ([`header`]): what is left, and which tile it is.
    fn open(
        bytes: &'a [u8],
        magic: &[u8; 4],
        version: u8,
        what: &str,
    ) -> Result<(Reader<'a>, Level, i32, i32), String> {
        let mut r = Reader { bytes, at: 0 };
        if r.take(4)? != magic {
            let letters = String::from_utf8_lossy(magic);
            return Err(format!("not a {what} (no {letters} at its start)"));
        }
        let had = r.u8()?;
        if had != version {
            return Err(format!("{what} version {had}, this game reads {version}"));
        }
        let id = r.u8()?;
        let level = Level::of(id).ok_or_else(|| format!("no level numbered {id}"))?;
        let (tx, ty) = (r.i32()?, r.i32()?);
        Ok((r, level, tx, ty))
    }
    /// A compressed part that is exactly `n` bytes unpacked.
    fn whole(&mut self, n: usize, what: &str) -> Result<Vec<u8>, String> {
        let p = self.part(n)?;
        if p.len() == n {
            Ok(p)
        } else {
            Err(format!("{} bytes of {what}, {n} wanted", p.len()))
        }
    }
    fn take(&mut self, n: usize) -> Result<&'a [u8], String> {
        let end = self.at.checked_add(n).ok_or("tile too long")?;
        let s = self
            .bytes
            .get(self.at..end)
            .ok_or_else(|| format!("tile ends at byte {}, {end} wanted", self.bytes.len()))?;
        self.at = end;
        Ok(s)
    }
    fn u8(&mut self) -> Result<u8, String> {
        Ok(self.take(1)?.first().copied().unwrap_or(0))
    }
    fn word(&mut self) -> Result<[u8; 4], String> {
        let b = self.take(4)?;
        let mut w = [0u8; 4];
        w.copy_from_slice(b);
        Ok(w)
    }
    fn i32(&mut self) -> Result<i32, String> {
        Ok(i32::from_le_bytes(self.word()?))
    }
    /// A compressed part, unpacked to at most `most` bytes: refused as soon
    /// as it would be more (a damaged or hostile file never unpacks whole).
    fn part(&mut self, most: usize) -> Result<Vec<u8>, String> {
        let len = u32::from_le_bytes(self.word()?) as usize;
        let z = self.take(len)?;
        miniz_oxide::inflate::decompress_to_vec_zlib_with_limit(z, most).map_err(|e| {
            if e.status == miniz_oxide::inflate::TINFLStatus::HasMoreOutput {
                format!("tile data unpacks to more than {most} bytes")
            } else {
                format!("tile data: {e:?}")
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tile_reads_back_as_written() -> Result<(), String> {
        let mut t = Tile::sea(Level::Coarse, 17, 9);
        let n = Level::Coarse.samples();
        for j in 0..n {
            for i in 0..n {
                if let Some(q) = t.heights.get_mut(j * n + i) {
                    *q = if i < 5 {
                        SEA
                    } else {
                        quantise((i * 7 + j * 3) as f32)
                    };
                }
                if let Some(r) = t.rock.get_mut(j * n + i) {
                    *r = ((i * j) % 256) as u8;
                }
            }
        }
        let back = Tile::decode(&t.encode())?;
        assert_eq!(back, t);
        Ok(())
    }

    #[test]
    fn a_tile_whose_data_unpacks_larger_than_its_level_is_refused_at_the_limit() {
        // A valid header, then a little compressed data that unpacks to far
        // more than a coarse tile holds: refused once it passes the size,
        // never unpacked whole.
        let mut b = Vec::new();
        b.extend_from_slice(MAGIC);
        b.push(VERSION);
        b.push(Level::Coarse.id());
        b.extend_from_slice(&0i32.to_le_bytes());
        b.extend_from_slice(&0i32.to_le_bytes());
        let z = miniz_oxide::deflate::compress_to_vec_zlib(&vec![0u8; 64 << 20], 9);
        b.extend_from_slice(&(z.len() as u32).to_le_bytes());
        b.extend_from_slice(&z);
        let e = Tile::decode(&b).err().unwrap_or_default();
        assert!(e.contains("more than"), "{e}");
    }

    #[test]
    fn the_sea_beside_a_tall_ice_front_is_flat_at_zero() {
        // A 40 m ice front along column 0, open sea everywhere east of it.
        let mut t = Tile::sea(Level::Coarse, 10, 10);
        let n = Level::Coarse.samples();
        for j in 0..n {
            if let Some(q) = t.heights.get_mut(j * n) {
                *q = quantise(40.0);
            }
        }
        let (x0, y0) = t.corner();
        let c = Level::Coarse.cell();
        for k in 1..10 {
            // Across the first all-sea cell (columns 1 to 2) and the next.
            let x = x0 + c * (1.0 + f64::from(k) / 10.0);
            assert_eq!(t.height(x, y0 + c * 5.5), Some(0.0), "{k}");
            assert_eq!(t.height(x + c, y0 + c * 5.5), Some(0.0), "{k}");
        }
        // The cell with the front in it falls from 40 to 0 and no lower.
        for k in 0..=10 {
            let h = t
                .height(x0 + c * f64::from(k) / 10.0, y0 + c * 5.5)
                .unwrap_or(f32::NAN);
            assert!((-0.06..=40.06).contains(&h), "{k}: {h}");
        }
    }

    #[test]
    fn heights_keep_ten_centimetres() {
        for h in [-100.0f32, -12.34, 0.0, 4892.0, 6400.05] {
            let back = height_of(quantise(h)).unwrap_or(f32::NAN);
            assert!((back - h).abs() <= 0.051, "{h} came back {back}");
        }
        assert_eq!(height_of(quantise(f32::NAN)), None);
    }

    #[test]
    fn a_height_between_samples_is_between_them() -> Result<(), String> {
        let mut t = Tile::sea(Level::Fine, 34, 18);
        let n = Level::Fine.samples();
        for (k, q) in t.heights.iter_mut().enumerate() {
            *q = quantise((k % n) as f32 * 10.0);
        }
        let (x0, y0) = t.corner();
        let h = t.height(x0 + 32.0 * 2.5, y0 + 100.0).ok_or("inside")?;
        assert!((h - 25.0).abs() < 0.1, "{h}");
        assert_eq!(t.height(x0 - 1.0, y0), None);
        // The east edge is inside: its samples are the tile's own.
        assert!(t.height(x0 + Level::Fine.span(), y0).is_some());
        Ok(())
    }

    #[test]
    fn every_point_has_one_tile_and_its_corner_is_below_it() {
        for level in Level::ALL {
            for (x, y) in [
                (0.0, 0.0),
                (-1_247_100.0, 95_600.0),
                (395_400.0, -1_293_300.0),
            ] {
                let (tx, ty) = level.tile_at(x, y);
                let (x0, y0) = level.corner(tx, ty);
                assert!(x0 <= x && x < x0 + level.span() && y0 <= y && y < y0 + level.span());
            }
        }
        // REMA's 32 m tile 18_34 (row 18, column 34) is this game's Fine tile 35_19.
        assert_eq!(Level::Fine.tile_at(395_400.0, -1_293_300.0), (35, 19));
    }
}
