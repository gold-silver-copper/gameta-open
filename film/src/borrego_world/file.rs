//! The bake on disk: a header naming the format's version, the seed and the
//! grid size, then the grids and maps in little-endian order. A file that fails
//! any check is refused with the reason; [`World::open`] then bakes afresh.

use crate::borrego_world::World;
use crate::borrego_world::bake::{BAKE_SIZE, Grid};
use crate::borrego_world::climate::{self, Cover};
use crate::borrego_world::geology;
use crate::borrego_world::river::{REACH, RiverMap, WIDEST_HALF};
use std::path::Path;
use std::{fmt, fs, io};

const MAGIC: &[u8; 8] = b"borrego\0";
/// Change this whenever the bake or this layout changes, so old files are
/// rebuilt instead of read as something they are not.
const VERSION: u32 = 1;
const HEADER: usize = MAGIC.len() + 12;
/// Grids of `f32` per cell: height, water, strata, fabric.
const GRIDS: usize = 4;
/// Bytes per cell: the grids, three four-byte maps and the river map.
const PER_CELL: usize = GRIDS * 4 + 3 * 4 + 4 * 4;
/// Bytes after the cells: the wind.
const TAIL: usize = 8;

/// Why a bake file was refused.
#[derive(Debug)]
pub enum LoadError {
    Io(io::Error),
    /// Not a bake file at all.
    NotAWorld,
    /// Written by another version of the bake.
    Version(u32),
    /// Baked from another seed.
    Seed(u32),
    /// The right header, but the body is cut short or holds values no bake
    /// makes.
    Damaged,
}

impl fmt::Display for LoadError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Self::Io(e) => write!(f, "cannot read the bake: {e}"),
            Self::NotAWorld => write!(f, "not a bake file"),
            Self::Version(v) => write!(f, "bake file version {v}, this build reads {VERSION}"),
            Self::Seed(s) => write!(f, "bake file is for seed {s}"),
            Self::Damaged => write!(f, "bake file is damaged"),
        }
    }
}

impl std::error::Error for LoadError {}

impl From<io::Error> for LoadError {
    fn from(e: io::Error) -> Self {
        Self::Io(e)
    }
}

/// Splits `n` bytes off the front of `bytes`.
fn take<'a>(bytes: &mut &'a [u8], n: usize) -> Result<&'a [u8], LoadError> {
    let (head, rest) = bytes.split_at_checked(n).ok_or(LoadError::Damaged)?;
    *bytes = rest;
    Ok(head)
}

fn word(bytes: &mut &[u8]) -> Result<[u8; 4], LoadError> {
    take(bytes, 4)?.try_into().map_err(|_| LoadError::Damaged)
}

fn floats(bytes: &[u8]) -> impl Iterator<Item = f32> + '_ {
    bytes
        .as_chunks::<4>()
        .0
        .iter()
        .map(|c| f32::from_le_bytes(*c))
}

impl World {
    /// The world for `seed` from `path`, or baked afresh and written there if
    /// the file is missing or refused (old version, other seed, damaged). A
    /// file that is there but cannot be read is an error, not a reason to
    /// bake for a minute and then fail to write it too.
    pub fn open(path: &Path, seed: u32) -> io::Result<Self> {
        Self::open_or(path, seed, Self::bake)
    }

    fn open_or(path: &Path, seed: u32, bake: impl FnOnce(u32) -> Self) -> io::Result<Self> {
        match Self::load(path, seed) {
            Ok(world) => Ok(world),
            Err(LoadError::Io(e)) if e.kind() != io::ErrorKind::NotFound => Err(e),
            Err(why) => {
                eprintln!("world: baking seed {seed} ({why})");
                let world = bake(seed);
                world.save(path)?;
                Ok(world)
            }
        }
    }

    /// Reads a bake written by [`World::save`] for `seed`.
    pub fn load(path: &Path, seed: u32) -> Result<Self, LoadError> {
        let all = fs::read(path)?;
        let mut bytes = all.as_slice();
        if take(&mut bytes, MAGIC.len()).ok() != Some(MAGIC.as_slice()) {
            return Err(LoadError::NotAWorld);
        }
        let version = u32::from_le_bytes(word(&mut bytes)?);
        if version != VERSION {
            return Err(LoadError::Version(version));
        }
        let found = u32::from_le_bytes(word(&mut bytes)?);
        if found != seed {
            return Err(LoadError::Seed(found));
        }
        let cells = BAKE_SIZE * BAKE_SIZE;
        if u32::from_le_bytes(word(&mut bytes)?) as usize != BAKE_SIZE
            || bytes.len() != cells * PER_CELL + TAIL
        {
            return Err(LoadError::Damaged);
        }
        let mut grid = || -> Result<Grid, LoadError> {
            Ok(Grid {
                size: BAKE_SIZE,
                data: floats(take(&mut bytes, cells * 4)?).collect(),
            })
        };
        let (height, water, strata, fabric) = (grid()?, grid()?, grid()?, grid()?);
        let plants = take(&mut bytes, cells * 4)?.to_vec();
        let site = take(&mut bytes, cells * 4)?.to_vec();
        let ground = take(&mut bytes, cells * 4)?.to_vec();
        let texels = floats(take(&mut bytes, cells * 16)?)
            .collect::<Vec<_>>()
            .as_chunks::<4>()
            .0
            .to_vec();
        let mut wind = floats(bytes);
        let wind = [
            wind.next().ok_or(LoadError::Damaged)?,
            wind.next().ok_or(LoadError::Damaged)?,
        ];
        let world = Self {
            seed,
            height,
            water,
            strata,
            fabric,
            cover: Cover {
                plants,
                site,
                ground,
                wind,
            },
            rivers: RiverMap { texels },
            town: None,
        };
        if world.is_sound() {
            Ok(world)
        } else {
            Err(LoadError::Damaged)
        }
    }

    /// Writes the bake to `path`, making its directory if needed.
    pub fn save(&self, path: &Path) -> io::Result<()> {
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir)?;
        }
        let cells = self.height.data.len();
        let mut bytes = Vec::with_capacity(HEADER + cells * PER_CELL + TAIL);
        bytes.extend_from_slice(MAGIC);
        for value in [VERSION, self.seed, self.height.size as u32] {
            bytes.extend_from_slice(&value.to_le_bytes());
        }
        for grid in [&self.height, &self.water, &self.strata, &self.fabric] {
            for value in &grid.data {
                bytes.extend_from_slice(&value.to_le_bytes());
            }
        }
        bytes.extend_from_slice(&self.cover.plants);
        bytes.extend_from_slice(&self.cover.site);
        bytes.extend_from_slice(&self.cover.ground);
        for value in self.rivers.texels.iter().flatten().chain(&self.cover.wind) {
            bytes.extend_from_slice(&value.to_le_bytes());
        }
        fs::write(path, bytes)
    }

    /// A file can pass its length check and still be damaged: only numbers a
    /// bake can make get through.
    fn is_sound(&self) -> bool {
        let within =
            |grid: &Grid, low: f32, high: f32| grid.data.iter().all(|v| (low..=high).contains(v));
        let [wind_x, wind_z] = self.cover.wind;
        let forms =
            self.cover.site.as_chunks::<4>().0.iter().all(|[pair, ..]| {
                pair >> 4 <= climate::LAST_FORM && pair & 15 <= climate::LAST_FORM
            });
        within(&self.height, -20_000.0, 20_000.0)
            && within(&self.water, -100.0, 5_000.0)
            && within(&self.strata, -1.0e6, 1.0e6)
            && self
                .fabric
                .data
                .iter()
                .all(|v| (0.0..geology::MATERIALS as f32 * 64.0).contains(v))
            && forms
            && (wind_x.hypot(wind_z) - 1.0).abs() < 1e-3
            && self
                .rivers
                .texels
                .iter()
                .all(|&[to_x, to_z, half, distance]| {
                    // The vector to the nearest river line, its half width and
                    // its distance, each as the bake writes them.
                    to_x.abs() <= REACH
                        && to_z.abs() <= REACH
                        && (0.0..=WIDEST_HALF).contains(&half)
                        && (0.0..=REACH).contains(&distance)
                })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::borrego_world::surface::tests::rough_world;

    /// A file beside the test binary, inside the build's own target
    /// directory.
    fn scratch(name: &str) -> std::path::PathBuf {
        let exe = std::env::current_exe().unwrap();
        exe.with_file_name(format!("world-{name}-{}.bin", std::process::id()))
    }

    /// What is saved loads back the same, and only for its own seed, version
    /// and an undamaged body.
    #[test]
    fn a_saved_world_loads_back_and_a_wrong_one_is_refused() {
        let world = rough_world();
        let path = scratch("file");
        world.save(&path).unwrap();
        let back = World::load(&path, world.seed).unwrap();
        for (x, z) in [(0.0, 0.0), (1234.5, -987.25), (-20_000.0, 15_000.0)] {
            assert_eq!(world.height(x, z), back.height(x, z));
            assert_eq!(world.ground(x, z), back.ground(x, z));
        }
        assert!(matches!(
            World::load(&path, world.seed + 1),
            Err(LoadError::Seed(_))
        ));
        let mut bytes = fs::read(&path).unwrap();
        bytes[MAGIC.len()] ^= 1;
        fs::write(&path, &bytes).unwrap();
        assert!(matches!(
            World::load(&path, world.seed),
            Err(LoadError::Version(_))
        ));
        bytes[MAGIC.len()] ^= 1;
        // A height no bake makes, then a body cut short.
        let at = HEADER + 4;
        bytes[at..at + 4].copy_from_slice(&f32::NAN.to_le_bytes());
        fs::write(&path, &bytes).unwrap();
        assert!(matches!(
            World::load(&path, world.seed),
            Err(LoadError::Damaged)
        ));
        let cells = BAKE_SIZE * BAKE_SIZE;
        world.save(&path).unwrap();
        let good = fs::read(&path).unwrap();
        // A river with a negative half width, and a rock past the last one,
        // each a sign or a step away from good values.
        let half = HEADER + cells * (GRIDS * 4 + 12) + 8;
        let fabric = HEADER + 3 * cells * 4;
        for (at, value) in [(half, -1.25f32), (fabric, geology::MATERIALS as f32 * 64.0)] {
            let mut bad = good.clone();
            bad[at..at + 4].copy_from_slice(&value.to_le_bytes());
            fs::write(&path, &bad).unwrap();
            assert!(matches!(
                World::load(&path, world.seed),
                Err(LoadError::Damaged)
            ));
        }
        fs::write(&path, &bytes[..bytes.len() - 1]).unwrap();
        assert!(matches!(
            World::load(&path, world.seed),
            Err(LoadError::Damaged)
        ));
        fs::write(&path, b"hello").unwrap();
        assert!(matches!(
            World::load(&path, world.seed),
            Err(LoadError::NotAWorld)
        ));
        fs::remove_file(&path).unwrap();
    }

    /// `open` bakes when the file is missing or refused, and writes it, so
    /// the next `open` loads it; a file it cannot read is an error, with no
    /// bake.
    #[test]
    fn open_bakes_only_what_it_may() {
        let path = scratch("open");
        let baked = |seed| {
            let mut world = rough_world();
            world.seed = seed;
            world
        };
        for start in [None, Some(b"not a bake".as_slice())] {
            match start {
                Some(bytes) => fs::write(&path, bytes).unwrap(),
                None => drop(fs::remove_file(&path)),
            }
            let world = World::open_or(&path, 11, baked).unwrap();
            assert_eq!(world.seed, 11);
            let again = World::open_or(&path, 11, |_| panic!("baked twice")).unwrap();
            assert_eq!(again.height(10.0, 20.0), world.height(10.0, 20.0));
        }
        fs::remove_file(&path).unwrap();
        // A directory where the file should be.
        let dir = scratch("open-dir");
        fs::create_dir_all(&dir).unwrap();
        assert!(World::open_or(&dir, 11, |_| panic!("baked over a directory")).is_err());
        fs::remove_dir(&dir).unwrap();
    }
}
