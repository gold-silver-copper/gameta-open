// Julia Reef's field (`julia.rs`): heads of quaternion Julia sets on a
// body-centred lattice.
fn julia_field(r: u32, p: vec3<f32>, cell: f32) -> Sample {
    if world.seeds.w != 0u {
        return archipelago(r, JULIA_ISLANDS, p, ISLE_JULIA);
    }
    let radius = julia_radius(r);
    let grow = julia_grow(r);
    let sizes = julia_sizes(r);
    let tips = julia_tips(r);
    let slice = julia_slice(r);
    let tilt = julia_tilt(r);
    let origin_y = julia_height(r);
    let habits = julia_habits(r);
    let glows = julia_glows(r);
    let salt = julia_salt(r);
    let period = regions[r].frames[JULIA_GRID].size.x;
    // Resolved to its branches' thickness at every cell: finer would be
    // buried in them, and one step fewer swells the set by more than a far
    // cell (its points that have not escaped yet are all solid).
    let thick = julia_thick(r);
    let iterations = folds_for(radius, thick, 2.0, grow, 4u, 10u);
    var nearest = AIR;
    for (var grid = 0u; grid < 2u; grid++) {
        let h = head_in(r, JULIA_GRID, grid, p, period, salt, true, radius);
        let habit = cell_index(hash_cell(h.id, salt ^ 0xC0u) * f32(habits), habits);
        let c = julia_constants(r, habit);
        let size = 1.0 - sizes + sizes * hash_cell(h.id, salt ^ 0x5Eu);
        let unit = radius * size;
        // The cut at this head's height, moving with height inside it.
        let w = slice + tilt * (origin_y + h.centre.y);
        let j = julia4(h.local / unit, c, w, tilt * unit, iterations);
        var glow = 0.0;
        if glows {
            glow = clamp(1.0 - j.y / tips, 0.0, 1.0);
        }
        let d = max(thickened(j.x * unit, 1.0, thick), length(h.local) - radius);
        nearest = head_join(nearest, Sample(d, 0.35 + 0.6 * j.y, glow), h);
    }
    return nearest;
}
