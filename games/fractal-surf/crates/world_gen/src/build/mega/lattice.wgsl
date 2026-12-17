// Lattice's field (`lattice.rs`): a sponge filling all space, lit by the
// edges of its greatest holes.
fn lattice_field(r: u32, p: vec3<f32>, cell: f32) -> Sample {
    let period = lattice_period(r);
    let grow = lattice_grow(r);
    let hole = lattice_hole(r);
    let corners = lattice_corners(r);
    let half = period * 0.5;
    let local = cell_in(r, LATTICE_CELLS, p).local;
    // Every level whose holes are a few cells across; the snowflake, airy
    // as it is, no more than four.
    var most = 7u;
    if corners {
        most = 4u;
    }
    let levels = folds_for(period * hole, cell * 3.0, 3.0, grow, 2u, most);
    let s = sponge(local / half, levels, hole, corners, 3u);
    let edge = s.z * half;
    let glow = clamp(1.0 - edge / (cell * 0.8), 0.0, 1.0);
    return glowing(sample_new(s.x * half, 0.2 + 0.6 * s.y), glow);
}
