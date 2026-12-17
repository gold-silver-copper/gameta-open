// Hopfbrot's field (`hopfbrot.rs`): 3D slices of Knill's Hopfbrot, the
// Mandelbulb of four dimensions in the Hopf coordinates of the 3-sphere,
// on a body-centred lattice.

// The Hopfbrot of odd power `m` at the 4D point `c`: its distance estimate
// (negative inside) and an orbit trap. A point `r (cos t cos u, cos t sin
// u, sin t cos v, sin t sin v)` goes to `r^m` with each Hopf angle times
// `m`, plus `c`. The map stretches no direction more than `m r^(m - 1)`
// (`|cos(m t)| <= m |cos t|` for odd `m`, `|sin(m t)| <= m |sin t|`), so the
// Mandelbulb's running derivative holds for it.
fn hopfbrot_set(c: vec4<f32>, m: f32, iterations: u32) -> vec2<f32> {
    var y = c;
    var dr = 1.0;
    var trap = 3.4e38;
    for (var i = 0u; i < iterations; i++) {
        let r = length(y);
        trap = min(trap, r);
        if r > 4.0 {
            return vec2<f32>(0.5 * log(r) * r / dr, trap);
        }
        dr = m * pow(r, m - 1.0) * dr + 1.0;
        let u = atan2(y.y, y.x) * m;
        let v = atan2(y.w, y.z) * m;
        let t = atan2(length(y.zw), length(y.xy)) * m;
        y = pow(r, m) * vec4<f32>(cos(u) * cos(t), sin(u) * cos(t), cos(v) * sin(t), sin(v) * sin(t)) + c;
    }
    return vec2<f32>(-INSIDE, trap);
}

fn hopfbrot_field(r: u32, p: vec3<f32>, cell: f32) -> Sample {
    let radius = hopfbrot_radius(r);
    let grow = hopfbrot_grow(r);
    let power = hopfbrot_power(r);
    let salt = hopfbrot_salt(r);
    let period = regions[r].frames[HOPFBROT_GRID].size.x;
    // A slice reaches about 1.4 from its centre.
    let unit = radius / 1.4;
    // Resolved to its lobes' thickness at every cell: finer would be
    // buried in them, and one step fewer swells the set by more than a far
    // cell (its points that have not escaped yet are all solid).
    let thick = hopfbrot_thick(r);
    let iterations = folds_for(radius, thick, power, grow, 1u, 7u) + 3u;
    var nearest = AIR;
    for (var grid = 0u; grid < 2u; grid++) {
        let h = head_in(r, HOPFBROT_GRID, grid, p, period, salt, true, radius);
        let c = slice4(
            h.local / unit,
            hopfbrot_basis(r, 0u),
            hopfbrot_basis(r, 1u),
            hopfbrot_basis(r, 2u),
            hopfbrot_at(r),
        );
        let s = hopfbrot_set(c, power, iterations);
        let glow = select(0.0, clamp(1.0 - s.y / 0.5, 0.0, 1.0) * 0.8, hopfbrot_glows(r));
        let dist = max(thickened(s.x * unit, 1.0, thick), length(h.local) - radius);
        nearest = head_join(nearest, Sample(dist, 0.2 + 0.75 * clamp(s.y / 1.2, 0.0, 1.0), glow), h);
    }
    return nearest;
}
