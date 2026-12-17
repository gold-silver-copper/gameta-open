// Apollonian's field (`apollonian.rs`): balls of hyperbolic space on a
// body-centred lattice, each a honeycomb seen from inside.
fn apollonian_field(r: u32, p: vec3<f32>, cell: f32) -> Sample {
    if world.seeds.w != 0u {
        return archipelago(r, APOLLONIAN_ISLANDS, p, ISLE_APOLLONIAN);
    }
    let radius = apollonian_radius(r);
    let beam = apollonian_beam(r);
    let panel = apollonian_panel(r);
    let window = apollonian_window(r);
    let honeycomb = apollonian_honeycomb(r);
    let salt = apollonian_salt(r);
    let period = regions[r].frames[APOLLONIAN_GRID].size.x;
    let sizes = honeycomb_sizes(honeycomb);
    let face = sizes.x;
    let vertex = sizes.y;
    // The cells shrink toward the rim as 1 - r²: past where they are four
    // mesh cells across they are one rind to the rim.
    let rind = sqrt(max(1.0 - 4.0 * cell / (face * 2.0 * radius), 0.0));
    var nearest = AIR;
    for (var grid = 0u; grid < 2u; grid++) {
        let h = head_in(r, APOLLONIAN_GRID, grid, p, period, salt, true, radius);
        let x = h.local / radius;
        let rr = length(x);
        let at = honeycomb_at(honeycomb, x, beam, panel, vertex * window, cell * 0.6 / radius);
        let inner = max(at.x * radius, (rr - rind) * radius);
        let shell = max(rind - rr, rr - 1.0) * radius;
        // The vertices are lit, not the rind they crowd into.
        var lit = 0.0;
        if rr < rind {
            lit = clamp(1.0 - at.y * radius / (cell * 2.5), 0.0, 1.0);
        }
        nearest = head_join(nearest, Sample(min(inner, shell), 0.3 + 0.6 * at.z, lit * 0.9), h);
    }
    return nearest;
}
