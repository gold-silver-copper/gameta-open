// The whole grid in one triangle: each pixel finds its cell, reads the
// cell's word and its glyph's coverage, and writes the text colour over
// the cell's background (premultiplied, so a see-through background stays so).

struct Grid {
    // The grid's top-left pixel, and a cell's size in pixels.
    origin: vec2<u32>,
    cell: vec2<u32>,
    // The cell the cursor is on; past the grid when it is hidden.
    cursor: vec2<u32>,
    dot: u32,
    // 1 when the target encodes sRGB itself (colours are then decoded here).
    srgb: u32,
}

@group(0) @binding(0) var<uniform> grid: Grid;
@group(0) @binding(1) var cells: texture_2d<u32>;
@group(0) @binding(2) var atlas: texture_2d<f32>;

const ACROSS: u32 = 32u;
const UNDERLINED: u32 = 0x10000u;
const CROSSED_OUT: u32 = 0x20000u;

@vertex
fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    return fullscreen(i);
}

fn colour(packed: u32) -> vec4<f32> {
    let c = unpack4x8unorm(packed);
    let rgb = select(c.rgb, srgb_decode(c.rgb), grid.srgb == 1u);
    return vec4<f32>(rgb * c.a, c.a);
}

@fragment
fn fs(@builtin(position) p: vec4<f32>) -> @location(0) vec4<f32> {
    // The scissor keeps every pixel drawn inside the grid.
    let px = vec2<u32>(p.xy) - grid.origin;
    let at = px / grid.cell;
    let within = px % grid.cell;
    let word = textureLoad(cells, at, 0);
    let slot = word.x & 0xffffu;
    let glyph = vec2<u32>(slot % ACROSS, slot / ACROSS) * grid.cell;
    var ink = textureLoad(atlas, glyph + within, 0).r;
    let row = within.y / grid.dot;
    if ((word.x & UNDERLINED) != 0u && row == 10u) || ((word.x & CROSSED_OUT) != 0u && row == 5u) {
        ink = 1.0;
    }
    var fg = colour(word.y);
    var bg = colour(word.z);
    if all(at == grid.cursor) {
        // A block in the text's colour, the letter in the background's.
        let under = colour(word.z | 0xff000000u);
        bg = fg;
        fg = under;
    }
    // The letter over the cell's own background first, then the cell over
    // the picture (the pipeline's blend): an opaque cell stays opaque
    // under see-through text.
    let letter = fg * ink;
    return letter + bg * (1.0 - letter.a);
}
