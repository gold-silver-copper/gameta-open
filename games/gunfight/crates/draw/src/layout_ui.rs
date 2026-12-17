use crate::Quad;
use glam::Vec2;

/// The interface's grid (picture pixels): everything sits on it.
pub const GRID: f32 = 2.0;

/// The panels: this far in from the picture's edges (grid cells).
pub const MARGIN: f32 = 8.0;
pub const INK: [f32; 4] = [0.92, 0.9, 0.82, 0.9];
pub const DIM: [f32; 4] = [0.6, 0.6, 0.56, 0.75];
pub const SHADE: [f32; 4] = [0.0, 0.0, 0.0, 0.55];
pub const RED: [f32; 4] = [0.85, 0.12, 0.08, 0.95];

/// `at` on the grid.
pub fn snap(at: Vec2) -> Vec2 {
    (at / GRID).floor() * GRID
}

/// Whether `p` is on the box at `at` of `size`.
pub fn inside(p: Vec2, at: Vec2, size: Vec2) -> bool {
    p.x >= at.x && p.y >= at.y && p.x < at.x + size.x && p.y < at.y + size.y
}

/// `line` from `at` (its top left, on the grid) at `scale` font pixels a
/// grid cell, in `colour` over its shadow.
pub fn words(quads: &mut Vec<Quad>, at: Vec2, scale: f32, colour: [f32; 4], line: &str) {
    let at = snap(at);
    quads.push(Quad::text(
        at + Vec2::splat(GRID),
        GRID * scale,
        SHADE,
        line,
    ));
    quads.push(Quad::text(at, GRID * scale, colour, line));
}

/// A line of the font's height (pixels) at scale 1.
pub const LINE: f32 = 9.0 * GRID;
