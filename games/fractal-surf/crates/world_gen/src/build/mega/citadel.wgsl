// Citadel's field (`citadel.rs`): keeps of a Mandelbox on a body-centred
// lattice, each cut to the cube inside its reach.
fn citadel_field(r: u32, p: vec3<f32>, cell: f32) -> Sample {
    let radius = citadel_radius(r);
    let grow = citadel_grow(r);
    let scale = citadel_scale(r);
    let spread = citadel_spread(r);
    let salt = citadel_salt(r);
    let period = regions[r].frames[CITADEL_GRID].size.x;
    let half = radius / sqrt(3.0);
    let unit = half / 2.2;
    let thick = citadel_thick(r);
    var nearest = AIR;
    for (var grid = 0u; grid < 2u; grid++) {
        let h = head_in(r, CITADEL_GRID, grid, p, period, salt, false, radius);
        let s = scale + spread * hash_cell(h.id, salt ^ 0x90u);
        // Membership needs the folds to escape: never fewer than ten, and
        // resolved to its slabs' thickness at every cell (its points that
        // have not escaped yet are all solid).
        let iterations = folds_for(radius, thick, abs(s), grow, 10u, 16u);
        let m = mandelbox(h.local / unit, s, iterations);
        let d = max(thickened(m.x * unit, 0.5, thick), cuboid(h.local, vec3<f32>(half)));
        nearest = head_join(nearest, sample_new(d, 0.25 + 0.7 * m.y), h);
    }
    return nearest;
}
