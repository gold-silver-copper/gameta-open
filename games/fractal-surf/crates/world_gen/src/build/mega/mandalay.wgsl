// Mandalay's field (`mandalay.rs`): a positive-scale Mandelbox's heart with
// a mandala's fold before each box fold, mirrored cell to cell.

// The Mandelbox (`sdf.wgsl`, `mandelbox`) with each box fold taken after a
// fold about `y` into one of `sectors`: (d, trap). The sector fold is a
// reflection, so it keeps distances.
fn mandalay_box(p: vec3<f32>, s: f32, sectors: f32, iterations: u32) -> vec2<f32> {
    var z = p;
    var dr = 1.0;
    var trap = 3.4e38;
    for (var i = 0u; i < iterations; i++) {
        z = op_polar(Folded(z, 1.0), sectors).p;
        z = clamp(z, vec3<f32>(-1.0), vec3<f32>(1.0)) * 2.0 - z;
        let r2 = dot(z, z);
        trap = min(trap, r2);
        if r2 < 0.25 {
            z *= 4.0;
            dr *= 4.0;
        } else if r2 < 1.0 {
            let f = 1.0 / r2;
            z *= f;
            dr *= f;
        }
        z = z * s + p;
        dr = dr * abs(s) + 1.0;
        if dot(z, z) > 1e4 {
            return vec2<f32>(length(z) / abs(dr) * 0.5, min(sqrt(trap) * 0.5, 1.0));
        }
    }
    return vec2<f32>(-INSIDE, min(sqrt(trap) * 0.5, 1.0));
}

fn mandalay_field(r: u32, p: vec3<f32>, cell: f32) -> Sample {
    let s = mandalay_s(r);
    let unit = mandalay_unit(r);
    let grow = mandalay_grow(r);
    let local = mirrored(r, MANDALAY_CELLS, p);
    // Resolved to its walls' thickness at every cell (its points that have
    // not escaped yet are all solid).
    let thick = mandalay_thick(r);
    let iterations = folds_for(unit * mandalay_heart(r), thick, s, grow, 12u, 16u);
    let m = mandalay_box(local / unit, s, mandalay_sectors(r), iterations);
    var glow = 0.0;
    if mandalay_glows(r) {
        glow = clamp(1.0 - m.y / 0.45, 0.0, 1.0) * 0.8;
    }
    return Sample(thickened(m.x * unit, 0.5, thick), 0.2 + 0.75 * m.y, glow);
}
