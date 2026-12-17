// Windows of streamed Web Mercator tiles (engine::geo::tiles on the CPU):
// per level a span x span window at some zoom, one layer of a texture
// array with mipmaps made per tile.

struct TileLevel {
    // Zoom (-1: none), the window's x0 and y0 (or the point's tile
    // coordinates within it, for windows made relative), span.
    a: vec4<f32>,
    // The tiles there, row by row (bits, low word first).
    bits: vec4<u32>,
};

// Whether the tile at window position `m` (tiles from its top-left) is
// there. Written so a NaN fails it too.
fn tile_has(l: TileLevel, m: vec2<f32>) -> bool {
    let span = l.a.w;
    if (l.a.x < 0.0 || !(all(m >= vec2<f32>(0.0)) && all(m < vec2<f32>(span)))) { return false; }
    let bit = u32(m.y) * u32(span) + u32(m.x);
    let word = select(l.bits.x, l.bits.y, bit >= 32u);
    return ((word >> (bit & 31u)) & 1u) == 1u;
}

// The texture coordinate of window position `m` in a window `span` tiles
// across, kept half a texel of mip `lod` inside its own tile (a neighbour
// may be absent).
fn tile_uv(m: vec2<f32>, span: f32, lod: f32) -> vec2<f32> {
    let texels = 256.0 / exp2(clamp(floor(lod), 0.0, 7.0));
    let f = clamp(fract(m), vec2<f32>(0.5 / texels), vec2<f32>(1.0 - 0.5 / texels));
    return (floor(m) + f) / span;
}

// How far `m` is inside its window (tiles to the nearest edge).
fn tile_inside(l: TileLevel, m: vec2<f32>) -> f32 {
    let e = min(m, vec2<f32>(l.a.w) - m);
    return min(e.x, e.y);
}
