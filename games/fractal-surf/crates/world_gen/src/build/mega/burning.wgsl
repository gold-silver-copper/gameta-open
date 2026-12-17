// Burning Bulb's field (`burning.rs`): Mandelbulbs with the Burning Ship's
// fold before each power, on a body-centred lattice.
fn burning_field(r: u32, p: vec3<f32>, cell: f32) -> Sample {
    let radius = burning_radius(r);
    let grow = burning_grow(r);
    let power = burning_power(r);
    let axes = burning_axes(r);
    let salt = burning_salt(r);
    let period = regions[r].frames[BURNING_GRID].size.x;
    let unit = radius / 1.2;
    // Resolved to its spires' thickness at every cell: finer would be
    // buried in them, and one step fewer swells the set by more than a far
    // cell (its points that have not escaped yet are all solid).
    let thick = burning_thick(r);
    let iterations = folds_for(radius, thick, 2.5, grow, 4u, 9u);
    var nearest = AIR;
    for (var grid = 0u; grid < 2u; grid++) {
        let h = head_in(r, BURNING_GRID, grid, p, period, salt, true, radius);
        let c = h.local / unit;
        var z = c;
        var dr = 1.0;
        var trap = 3.4e38;
        var d = -INSIDE;
        for (var i = 0u; i < iterations; i++) {
            // The fold: a reflection, so it keeps lengths.
            if axes == 2u {
                z = abs(z);
            } else {
                z = vec3<f32>(abs(z.x), abs(z.y), z.z);
            }
            let rz = length(z);
            trap = min(trap, rz);
            if rz > 2.0 {
                // Four fifths of the usual estimate (`thickened`, safety 0.8).
                d = 0.4 * log(rz) * rz / dr;
                break;
            }
            dr = pow(rz, power - 1.0) * power * dr + 1.0;
            z = bulb_step(z, rz, power, c);
        }
        let glow = select(0.0, clamp(1.0 - trap / 0.7, 0.0, 1.0) * 0.8, burning_glows(r));
        let dist = max(thickened(d * unit, 0.8, thick), length(h.local) - radius);
        nearest = head_join(nearest, Sample(dist, 0.2 + 0.75 * clamp(trap, 0.0, 1.0), glow), h);
    }
    return nearest;
}
