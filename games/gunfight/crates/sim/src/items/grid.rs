//! A compartment's grid: whether a footprint fits at a cell, and the first
//! cell it fits at, rows first, as it lies (turning comes with the
//! inventory).

/// Whether `size` at `cell` lies inside a `w` by `h` grid clear of
/// `taken` (each a cell and a size).
pub fn fits(
    (w, h): (u8, u8),
    taken: &[([u8; 2], (u8, u8))],
    cell: [u8; 2],
    size: (u8, u8),
) -> bool {
    let [x, y] = cell.map(u16::from);
    let (sw, sh) = (u16::from(size.0), u16::from(size.1));
    let overlaps = |&([tx, ty], (tw, th)): &([u8; 2], (u8, u8))| {
        let (tx, ty, tw, th) = (u16::from(tx), u16::from(ty), u16::from(tw), u16::from(th));
        x < tx + tw && tx < x + sw && y < ty + th && ty < y + sh
    };
    x + sw <= u16::from(w) && y + sh <= u16::from(h) && !taken.iter().any(overlaps)
}

/// The first cell `size` fits at, rows first.
pub fn first_fit(grid: (u8, u8), taken: &[([u8; 2], (u8, u8))], size: (u8, u8)) -> Option<[u8; 2]> {
    (0..grid.1)
        .flat_map(|y| (0..grid.0).map(move |x| [x, y]))
        .find(|&cell| fits(grid, taken, cell, size))
}
