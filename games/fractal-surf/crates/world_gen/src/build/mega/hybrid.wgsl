// Hybrid's field (`hybrid.rs`): rooms of a box-and-bulb hybrid fractal,
// one to a cube of space, each turned its own way.
fn hybrid_field(r: u32, p: vec3<f32>, cell: f32) -> Sample {
    let unit = hybrid_unit(r);
    let grow = hybrid_grow(r);
    let power = hybrid_power(r);
    let scale = hybrid_scale(r);
    let salt = hybrid_salt(r);
    let glows = hybrid_glows(r);
    let half = unit * 1.7;
    let c = cell_in(r, HYBRID_ROOMS, p);
    var local = c.local;
    let axis = cell_index(hash_cell(c.index, salt) * 3.0, 3u);
    if axis == 1u {
        local = c.local.yzx;
    } else if axis == 2u {
        local = c.local.zxy;
    }
    // Membership needs the orbit to escape: never fewer than ten.
    // Resolved to its ribs' thickness at every cell: one step fewer swells
    // the set (its points that have not escaped yet are all solid).
    let thick = hybrid_thick(r);
    let iterations = folds_for(half, thick, 2.0, grow, 10u, 14u);
    let h = hybrid(local / unit, power, scale, iterations);
    // Half the usual estimate (`thickened`, safety 0.5).
    let d = min(thickened(h.x * unit, 0.5, thick), to_faces(local, half) + cell);
    // The box's deepest folds lit.
    var glow = 0.0;
    if glows && h.y < 0.45 {
        glow = clamp(1.0 - h.y / 0.2, 0.0, 1.0);
    }
    return Sample(d, 0.05 + 0.9 * h.y, glow * 0.8);
}
