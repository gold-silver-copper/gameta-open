//! Blue ice: where the wind has scoured the snow away and the bare glacier
//! ice shows, as Hui and Scambos mapped it from Landsat ETM+ and MODIS
//! (USAP-DC, doi:10.15784/601742, CC BY 4.0), on the heights' grid: one
//! byte a sample, 1 where the sample lies in a mapped blue ice area.
//!
//! A blue ice file sits beside the height tile of the same level and place,
//! under `blue/` (`blue/500m/17_25.blue`); places with none have none.

use crate::tiles::{Level, Reader};

/// One level's blue ice over one tile, `samples()` squared, rows from the south.
#[derive(Clone, Debug, PartialEq)]
pub struct Blue {
    pub level: Level,
    pub tx: i32,
    pub ty: i32,
    pub ice: Vec<u8>,
}

const MAGIC: &[u8; 4] = b"ANTB";
const VERSION: u8 = 1;

impl Blue {
    /// A tile with no blue ice.
    pub fn none(level: Level, tx: i32, ty: i32) -> Blue {
        Blue {
            level,
            tx,
            ty,
            ice: vec![0; level.samples() * level.samples()],
        }
    }

    /// The blue ice file's path under the data folder.
    pub fn file(level: Level, tx: i32, ty: i32) -> String {
        format!("blue/{}/{tx:02}_{ty:02}.blue", level.dir())
    }

    /// Whether the sample nearest `x`, `y` is blue ice; `None` outside the tile.
    pub fn at(&self, x: f64, y: f64) -> Option<bool> {
        let (x0, y0) = self.level.corner(self.tx, self.ty);
        let c = self.level.cell();
        let n = self.level.samples();
        let (u, v) = (((x - x0) / c).round(), ((y - y0) / c).round());
        if u < 0.0 || v < 0.0 || u >= n as f64 || v >= n as f64 {
            return None;
        }
        Some(*self.ice.get(v as usize * n + u as usize)? != 0)
    }

    /// Whether any sample is blue ice (a tile with none need not be written).
    pub fn any(&self) -> bool {
        self.ice.iter().any(|&b| b != 0)
    }

    pub fn encode(&self) -> Vec<u8> {
        let mut out = crate::tiles::header(MAGIC, VERSION, self.level, self.tx, self.ty);
        crate::tiles::pack(&mut out, &self.ice);
        out
    }

    pub fn decode(bytes: &[u8]) -> Result<Blue, String> {
        let (mut r, level, tx, ty) = Reader::open(bytes, MAGIC, VERSION, "blue ice file")?;
        let ice = r.whole(level.samples() * level.samples(), "blue ice")?;
        Ok(Blue { level, tx, ty, ice })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_blue_ice_file_reads_back_as_written_and_says_where() -> Result<(), String> {
        let mut b = Blue::none(Level::Coarse, 30, 20);
        let n = Level::Coarse.samples();
        // One sample, 10 east and 7 north of the corner.
        *b.ice.get_mut(7 * n + 10).ok_or("k")? = 1;
        let back = Blue::decode(&b.encode())?;
        assert_eq!(back, b);
        let (x0, y0) = Level::Coarse.corner(30, 20);
        let c = Level::Coarse.cell();
        assert_eq!(
            b.at(x0 + 10.0 * c + 100.0, y0 + 7.0 * c - 100.0),
            Some(true)
        );
        assert_eq!(b.at(x0 + 11.0 * c, y0 + 7.0 * c), Some(false));
        assert_eq!(b.at(x0 - c, y0), None);
        assert!(Blue::decode(b"ANTF").is_err());
        Ok(())
    }
}
