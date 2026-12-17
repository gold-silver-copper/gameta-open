// Juliabulb's field (`juliabulb.rs`): Julia sets of the Mandelbulb's power
// on a body-centred lattice, each its own `c` and turn.
fn juliabulb_field(r: u32, p: vec3<f32>, cell: f32) -> Sample {
    let radius = juliabulb_radius(r);
    let grow = juliabulb_grow(r);
    let power = juliabulb_power(r);
    let salt = juliabulb_salt(r);
    let period = regions[r].frames[JULIABULB_GRID].size.x;
    // A Julia set of these `c` reaches about 1.3 from its centre.
    let unit = radius / 1.3;
    // Resolved to the strands' thickness at every cell: finer would be
    // buried in them, and one step fewer swells the set by more than a far
    // cell (its points that have not escaped yet are all solid).
    let thick = juliabulb_thick(r);
    let iterations = folds_for(radius, thick, 2.5, grow, 4u, 10u);
    var nearest = AIR;
    for (var grid = 0u; grid < 2u; grid++) {
        let h = head_in(r, JULIABULB_GRID, grid, p, period, salt, true, radius);
        // The head's own `c`: a direction from its hash, and how far out.
        let dir = normalize_or(vec3<f32>(
            hash_cell(h.id, salt ^ 0x11u) - 0.5,
            hash_cell(h.id, salt ^ 0x22u) - 0.5,
            hash_cell(h.id, salt ^ 0x33u) - 0.5,
        ), vec3<f32>(0.0, 1.0, 0.0));
        let c = dir * (juliabulb_reach(r) + juliabulb_spread(r) * (hash_cell(h.id, salt ^ 0x44u) - 0.5));
        var z = h.local / unit;
        var dr = 1.0;
        var trap = 3.4e38;
        var d = -INSIDE;
        for (var i = 0u; i < iterations; i++) {
            let rz = length(z);
            trap = min(trap, rz);
            if rz > 2.0 {
                // Half the usual estimate: it runs long near the orbit of 0.
                d = 0.25 * log(rz) * rz / dr;
                break;
            }
            dr = pow(rz, power - 1.0) * power * dr;
            z = bulb_step(z, rz, power, c);
        }
        let glow = select(0.0, clamp(1.0 - trap / 0.6, 0.0, 1.0) * 0.8, juliabulb_glows(r));
        let dist = max(thickened(d * unit, 0.5, thick), length(h.local) - radius);
        nearest = head_join(nearest, Sample(dist, 0.2 + 0.75 * clamp(trap, 0.0, 1.0), glow), h);
    }
    return nearest;
}
