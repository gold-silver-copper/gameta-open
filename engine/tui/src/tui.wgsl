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
    // Bit 0: the target encodes sRGB itself (colours are then decoded here).
    // Bit 1: some cells are pushed off their places.
    flags: u32,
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
    let rgb = select(c.rgb, srgb_decode(c.rgb), (grid.flags & 1u) == 1u);
    return vec4<f32>(rgb * c.a, c.a);
}

// How much of the letter of a cell (its first word) is at `within` it.
fn coverage(word: u32, within: vec2<u32>) -> f32 {
    let slot = word & 0xffffu;
    let glyph = vec2<u32>(slot % ACROSS, slot / ACROSS) * grid.cell;
    let row = within.y / grid.dot;
    if ((word & UNDERLINED) != 0u && row == 10u) || ((word & CROSSED_OUT) != 0u && row == 5u) {
        return 1.0;
    }
    return textureLoad(atlas, glyph + within, 0).r;
}

// A pixel where cells may be off their places: every cell near enough to
// reach it (none is pushed further than its own size), the backgrounds
// first, the letters over them all.
fn pushed(px: vec2<i32>) -> vec4<f32> {
    let cell = vec2<i32>(grid.cell);
    let home = px / cell;
    let size = vec2<i32>(textureDimensions(cells));
    var back = vec4<f32>(0.0);
    var front = vec4<f32>(0.0);
    for (var i = 0; i < 9; i++) {
        let at = home + vec2<i32>(i % 3 - 1, i / 3 - 1);
        if any(at < vec2<i32>(0)) || any(at >= size) {
            continue;
        }
        let word = textureLoad(cells, vec2<u32>(at), 0);
        // (Two signed bytes, in eighths of a dot.)
        let by = vec2<i32>(i32(word.w << 24u) >> 24u, i32(word.w << 16u) >> 24u);
        let off = vec2<i32>(round(vec2<f32>(by * i32(grid.dot)) / 8.0));
        let within = px - at * cell - off;
        if any(within < vec2<i32>(0)) || any(within >= cell) {
            continue;
        }
        var fg = colour(word.y);
        var bg = colour(word.z);
        if all(vec2<u32>(at) == grid.cursor) {
            let under = colour(word.z | 0xff000000u);
            bg = fg;
            fg = under;
        }
        back = bg + back * (1.0 - bg.a);
        let letter = fg * coverage(word.x, vec2<u32>(within));
        front = letter + front * (1.0 - letter.a);
    }
    return front + back * (1.0 - front.a);
}

@fragment
fn fs(@builtin(position) p: vec4<f32>) -> @location(0) vec4<f32> {
    // The scissor keeps every pixel drawn inside the grid.
    let px = vec2<u32>(p.xy) - grid.origin;
    if (grid.flags & 2u) != 0u {
        return pushed(vec2<i32>(px));
    }
    let at = px / grid.cell;
    let within = px % grid.cell;
    let word = textureLoad(cells, at, 0);
    let ink = coverage(word.x, within);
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
