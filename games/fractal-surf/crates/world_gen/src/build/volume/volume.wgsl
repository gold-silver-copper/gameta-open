// `volume/mod.rs` in WGSL: the heads on a body-centred lattice, and the
// colour a surface is painted with.
//
// WGSL has no closures, so `volume::heads` is split in two: `head_in`
// finds a grid's cell holding the point as `heads` hands it to its head,
// the world works out its head there, and `head_join` keeps what `heads`
// keeps. A world calls both for grids 0 and 1:
//
//     var nearest = AIR;
//     for (var grid = 0u; grid < 2u; grid++) {
//         let h = head_in(r, 0u, grid, p, period, salt, true, reach);
//         nearest = head_join(nearest, my_head(h), h);
//     }

// A head's cell as `heads` hands it over: its id (both grids' ids apart),
// its centre (local to the origin, as `p` is), the point in the head's
// frame (turned by the cell's hash if asked), and the least distance to
// every other head of its grid.
struct Head {
    id: vec3<i32>,
    centre: vec3<f32>,
    local: vec3<f32>,
    others: f32,
}

// The cell of grid `grid` (frame `k + grid` of region `r`, which
// `GpuFrame::bcc` packed) holding `p`.
fn head_in(r: u32, k: u32, grid: u32, p: vec3<f32>, period: f32, salt: u32, turn: bool, reach: f32) -> Head {
    let c = cell_in(r, k + grid, p);
    let half = period * 0.5;
    let id = c.index * 2 + vec3<i32>(i32(grid));
    let others = to_faces(c.local, half) + (half - reach);
    var local = c.local;
    if turn {
        local = quat_rotate(turn_of(id, salt), c.local);
    }
    return Head(id, p - c.local, local, others);
}

// The nearest head so far, or this one's sample, held to the bound on the
// rest of its grid.
fn head_join(nearest: Sample, s: Sample, h: Head) -> Sample {
    return sample_or(nearest, Sample(min(s.d, h.others), s.tone, s.glow));
}

const SHADE: f32 = 0.7;

// How open a surface is, 0.25 (shut in) to 1: the field `here` at it, and
// `taps` at two probes out along its normal, 0.6 and 1.2 cells off; each
// probe nearer a surface than its offset says shuts it in, the farther one
// less. The mesher and the far march both take it so.
fn occlusion(here: f32, taps: vec2<f32>, cell: f32) -> f32 {
    let near = cell * 0.6;
    let shut = max(near + here - taps.x, 0.0) / near
        + 0.6 * max(2.0 * near + here - taps.y, 0.0) / (2.0 * near);
    return clamp(1.0 - shut * 0.55, 0.25, 1.0);
}

// A surface's colour, linear (rgb), and `1 - glow` (a), from its sample,
// its openness `ao` and its region's palette: the paint (authored sRGB)
// made linear and deepened in its creases, glowing only where its field
// marks it. The mesher writes it into the vertices and the far march
// shades with it, so near and far are painted alike.
fn surface(s: Sample, ao: f32, r: u32) -> vec4<f32> {
    let paint = clamp(palette_at(r, s.tone) * SHADE, vec3<f32>(0.0), vec3<f32>(1.0));
    let linear = select(
        pow((paint + vec3<f32>(0.055)) / 1.055, vec3<f32>(2.4)),
        paint / 12.92,
        paint <= vec3<f32>(0.04045),
    );
    return vec4<f32>(linear * (0.35 + 0.65 * ao), 1.0 - clamp(s.glow, 0.0, 1.0));
}
