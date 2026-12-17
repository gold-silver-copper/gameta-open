// Inverted Kaleidoscope's field (`inverted.rs`): a kaleidoscopic IFS with a
// sphere inversion in every fold, mirrored cell to cell.
fn inverted_field(r: u32, p: vec3<f32>, cell: f32) -> Sample {
    let unit = inverted_unit(r);
    let grow = inverted_grow(r);
    let half = inverted_half(r);
    let scale = inverted_scale(r);
    let block = inverted_block(r);
    let sphere = inverted_sphere(r);
    let least = inverted_least(r);
    let twist = mat3x3<f32>(inverted_twist(r, 0u), inverted_twist(r, 1u), inverted_twist(r, 2u));
    let mirrors = inverted_mirrors(r);
    let corner = kaleidoscope_fold(mirrors, inverted_offset(r));
    // Resolved to its plates' thickness at every cell: a fold's copies,
    // inverted, can be larger than the last fold's, so one fold fewer is
    // another crystal, not a coarser one.
    let thick = inverted_thick(r);
    let iterations = folds_for(unit * half, thick, scale, grow, 2u, 6u);
    var f = folded(mirrored(r, INVERTED_CELLS, p) / unit);
    var d = INF;
    var tone = 0.0;
    for (var k = 0u; k < iterations; k++) {
        f = Folded(twist * kaleidoscope_fold(mirrors, f.p), f.dr);
        // Inverted in the sphere where it lies inside it, no deeper than
        // `least` (its stretch held so).
        let r2 = dot(f.p, f.p);
        if r2 < sphere * sphere {
            let k2 = sphere * sphere / max(r2, least * least);
            f = Folded(f.p * k2, f.dr * k2);
        }
        let b = unfold(f, cuboid(f.p, block));
        if b < d {
            d = b;
            tone = f32(k) / f32(max(iterations, 2u) - 1u);
        }
        f = Folded(f.p * scale - corner * (scale - 1.0), f.dr * scale);
    }
    // An inversion's stretch is taken at the point; across a block it
    // varies, so the bound is held at 0.8 of it (`thickened`, safety 0.8).
    let dist = thickened(d * unit * 0.8, 0.8, thick);
    var glow = 0.0;
    if inverted_glows(r) {
        glow = tone * tone * 0.8;
    }
    return Sample(dist, 0.2 + 0.75 * tone, glow);
}
