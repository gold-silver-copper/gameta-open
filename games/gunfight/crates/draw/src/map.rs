//! The brick map: occupancy in bricks
//! of 4 × 4 × 4 voxels, one `u64` each, bit `z + 4·(x + 4·y)`, so a voxel
//! column's four voxels are a nibble; beside the bits, a palette of what
//! the voxels are (up to sixteen entries, each voxel's index 0, 1, 2 or 4
//! bits). Sixty-four bricks make a chunk (16 voxels a side) under one `u64`
//! of their own, a bit a brick in the same layout, its bricks stored in its
//! bits' order (brick `b` at `popcount(mask & (1 << b) − 1)`). Chunks stack
//! in a chunk column (16 × 16 voxel columns, all heights), which keeps in
//! two dimensions the highest voxel of each voxel column, of each brick
//! column and of the whole: the traversal's first questions (the shader asks them: `world.wesl`).

/// What a voxel is: an entry of its brick's palette (0: nothing). Static
/// and dynamic maps give it their own meaning.
pub type Entry = u32;

/// Voxels a chunk column has across and along.
pub const SIDE: i32 = 16;
/// Voxel columns in a chunk column.
pub const COLUMNS: usize = 256;
/// The most entries a brick's palette holds.
const PALETTE: usize = 16;

/// A brick: its occupancy, where its palette and its voxels' indices lie in
/// its chunk column's arrays, and whether light goes through any of its
/// voxels (a pane's: the still map's, `still`).
#[derive(Debug, Clone, Copy, Default)]
pub struct Brick {
    pub occ: u64,
    pub pal: u32,
    pub pal_len: u16,
    pub idx: u32,
    pub clear: bool,
}

/// A chunk: a bit a brick, and where its first brick is.
#[derive(Debug, Clone, Copy, Default)]
pub struct Chunk {
    pub mask: u64,
    pub first: u32,
}

/// The bits a palette of `n` entries takes a voxel: as many `u64` words a
/// brick.
fn index_bits(n: usize) -> u32 {
    match n {
        0 | 1 => 0,
        2 => 1,
        3 | 4 => 2,
        _ => 4,
    }
}

/// A chunk column: its chunks from the ground up, their bricks, the
/// bricks' palettes and indices, and its heights in two dimensions.
#[derive(Debug, Clone, Default)]
pub struct Column {
    pub chunks: Vec<Chunk>,
    pub bricks: Vec<Brick>,
    pub pal: Vec<Entry>,
    pub idx: Vec<u64>,
    /// The highest voxel + 1 of the whole column (0: empty).
    pub top: u8,
    /// Of each brick column (`bx + 4·by`).
    pub btop: [u8; 16],
    /// Of each voxel column (`x + 16·y`).
    pub vtop: Vec<u8>,
    /// Baked directional sky occlusion layers (`0` = open sky).
    pub sky_layers: u8,
    /// 5 bytes per lattice point `(F_TOP, F_XPOS, F_XNEG, F_YPOS, F_YNEG)`.
    pub sky: Vec<u8>,
}

impl Column {
    /// Empties it, keeping its storage (a dynamic column used again).
    pub fn clear(&mut self) {
        self.chunks.clear();
        self.bricks.clear();
        self.pal.clear();
        self.idx.clear();
        self.top = 0;
        self.btop = [0; 16];
        self.vtop.clear();
        self.vtop.resize(COLUMNS, 0);
        self.sky_layers = 0;
        self.sky.clear();
    }
}

/// Voxels laid out densely for a chunk column while it is built: `put`
/// writes runs (a later run's entry over an earlier's), noting each brick
/// it touches; `pack` makes only the bricks touched. Kept between builds
/// (each thread its own), and emptied of what the last build wrote.
pub struct Builder {
    nz: usize,
    voxels: Vec<Entry>,
    vtop: [u8; COLUMNS],
    /// Per chunk, a bit a brick written.
    touched: Vec<u64>,
}

/// Voxel `(x, y, k)`'s place in the dense layout.
#[inline]
fn at(x: usize, y: usize, k: usize) -> usize {
    k * COLUMNS + x + SIDE as usize * y
}

impl Builder {
    /// For chunk columns `nz` chunks tall.
    pub fn new(nz: usize) -> Self {
        Self {
            nz,
            voxels: vec![0; COLUMNS * nz * 16],
            vtop: [0; COLUMNS],
            touched: vec![0; nz],
        }
    }

    /// Ready for a chunk column `nz` chunks tall, empty.
    pub fn begin(&mut self, nz: usize) {
        if self.nz != nz || self.voxels.len() != COLUMNS * nz * 16 {
            *self = Self::new(nz);
            return;
        }
        for (zc, touched) in self.touched.iter_mut().enumerate() {
            let mut t = std::mem::take(touched);
            while t != 0 {
                let b = t.trailing_zeros() as usize;
                t &= t - 1;
                let (bz, bx, by) = (b & 3, b >> 2 & 3, b >> 4);
                for vz in 0..4 {
                    let k = (zc * 4 + bz) * 4 + vz;
                    for vy in 0..4 {
                        let row = at(bx * 4, by * 4 + vy, k);
                        if let Some(row) = self.voxels.get_mut(row..row + 4) {
                            row.fill(0);
                        }
                    }
                }
            }
        }
        self.vtop = [0; COLUMNS];
    }

    /// The most voxels it holds up.
    pub fn height(&self) -> i32 {
        (self.nz * 16).min(255) as i32
    }

    /// Voxels `lo..hi` of voxel column `(x, y)` (0..16 each) are `entry`.
    #[inline]
    pub fn put(&mut self, x: i32, y: i32, lo: i32, hi: i32, entry: Entry) {
        let (lo, hi) = (lo.max(0), hi.min(self.height()));
        if hi <= lo || entry == 0 {
            return;
        }
        let c = (x + SIDE * y) as usize;
        let column = self
            .voxels
            .iter_mut()
            .skip(lo as usize * COLUMNS + c)
            .step_by(COLUMNS);
        column.take((hi - lo) as usize).for_each(|v| *v = entry);
        if let Some(top) = self.vtop.get_mut(c) {
            *top = (*top).max(hi as u8);
        }
        let col = 4 * ((x >> 2) + 4 * (y >> 2));
        for layer in (lo >> 2)..=((hi - 1) >> 2) {
            if let Some(t) = self.touched.get_mut((layer >> 2) as usize) {
                *t |= 1u64 << (col + (layer & 3));
            }
        }
    }

    /// The bricks of what was written, into `out` (emptied first).
    pub fn pack(&self, out: &mut Column) {
        out.clear();
        out.vtop.copy_from_slice(&self.vtop);
        let top = self.vtop.iter().copied().max().unwrap_or(0);
        out.top = top;
        for (b, most) in out.btop.iter_mut().enumerate() {
            let (bx, by) = (b % 4, b / 4);
            let rows = self
                .vtop
                .as_chunks::<{ SIDE as usize }>()
                .0
                .iter()
                .skip(by * 4)
                .take(4);
            *most = rows
                .flat_map(|row| row.iter().skip(bx * 4).take(4))
                .copied()
                .max()
                .unwrap_or(0);
        }
        let chunks = (top as usize).div_ceil(16);
        let mut palette: Vec<Entry> = Vec::with_capacity(PALETTE);
        let mut local = [0u8; 64];
        for (zc, &touched) in self.touched.iter().enumerate().take(chunks) {
            let mut chunk = Chunk {
                mask: 0,
                first: out.bricks.len() as u32,
            };
            let mut t = touched;
            while t != 0 {
                let b = t.trailing_zeros();
                t &= t - 1;
                let (bz, bx, by) = ((b & 3) as usize, (b >> 2 & 3) as usize, (b >> 4) as usize);
                let mut occ = 0u64;
                palette.clear();
                for (v, local) in (0..64u32).zip(local.iter_mut()) {
                    let (vz, vx, vy) = ((v & 3) as usize, (v >> 2 & 3) as usize, (v >> 4) as usize);
                    let e = self
                        .voxels
                        .get(at(bx * 4 + vx, by * 4 + vy, (zc * 4 + bz) * 4 + vz));
                    let e = e.copied().unwrap_or(0);
                    if e == 0 {
                        continue;
                    }
                    occ |= 1u64 << v;
                    let i = match palette.iter().position(|p| *p == e) {
                        Some(i) => i,
                        None if palette.len() < PALETTE => {
                            palette.push(e);
                            palette.len() - 1
                        }
                        None => PALETTE - 1,
                    };
                    *local = i as u8;
                }
                if occ == 0 {
                    continue;
                }
                chunk.mask |= 1u64 << b;
                let bits = index_bits(palette.len());
                out.bricks.push(Brick {
                    occ,
                    pal: out.pal.len() as u32,
                    pal_len: palette.len() as u16,
                    idx: out.idx.len() as u32,
                    clear: false,
                });
                out.pal.extend_from_slice(&palette);
                let per = 64 / bits.max(1);
                for w in 0..bits {
                    let mut word = 0u64;
                    for slot in 0..per {
                        let v = (w * per + slot) as usize;
                        if let Some(&l) = local.get(v).filter(|_| occ >> v & 1 == 1) {
                            word |= u64::from(l) << (slot * bits);
                        }
                    }
                    out.idx.push(word);
                }
            }
            out.chunks.push(chunk);
        }
    }
}
