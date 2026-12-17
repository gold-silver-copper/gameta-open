// Ball Packings' field (`packings.rs`): space folded into a lattice cell
// and inverted in the kit's mirrors until it leaves them all; there, the
// kit's balls -- and so, in every mirror, their images.

// Where the kit's mirrors and balls stand in `x >= y >= z >= 0` of a cell
// two units across: corner, edge, face, centre.
fn packings_centre(k: u32) -> vec3<f32> {
    switch k {
        case 0u: { return vec3<f32>(1.0, 1.0, 1.0); }
        case 1u: { return vec3<f32>(1.0, 1.0, 0.0); }
        case 2u: { return vec3<f32>(1.0, 0.0, 0.0); }
        default: { return vec3<f32>(0.0); }
    }
}

fn packings_field(r: u32, p: vec3<f32>, cell: f32) -> Sample {
    let unit = packings_unit(r);
    let grow = packings_grow(r);
    // Positive a mirror, negative a ball (`GRAMMARS`).
    let radii = packings_radii(r);
    let shrink = packings_shrink(r);
    // In the cell, exactly, wherever it is; in its units.
    var f = folded(cell_in(r, PACKINGS_CELLS, p).local / unit);
    // The generations of balls the cell resolves, about a third the size
    // each: deeper, a mirror is drawn whole, solid with its images. The same
    // for every point at a cell, so the field never jumps where one point
    // stops and another goes on (an inversion fixes its sphere).
    let most = folds_for(unit, cell * 2.0, 2.6, grow, 2u, 16u);
    var depth = 0u;
    var inside = false;
    for (var i = 0u; i < 24u; i++) {
        // Back into a cell (the lattice's translations), then into the
        // cube's fundamental domain (its mirrors): both keep distances.
        f = Folded(rem_euclid3(f.p + vec3<f32>(1.0), 2.0) - vec3<f32>(1.0), f.dr);
        f = op_fold_cube(f);
        var hit = 4u;
        for (var k = 0u; k < 4u; k++) {
            if radii[k] > 0.0 && length(f.p - packings_centre(k)) < radii[k] {
                hit = k;
            }
        }
        if hit == 4u {
            break;
        }
        if depth >= most {
            inside = true;
            break;
        }
        f = op_invert_in(f, packings_centre(hit), radii[hit]);
        depth += 1u;
    }
    // The nearest ball, and the nearest mirror: what lies behind a mirror
    // (the balls' images) is no nearer than it, so the two together bound
    // the packing. A mirror the depth does not open is solid.
    var d = INF;
    for (var k = 0u; k < 4u; k++) {
        let c = length(f.p - packings_centre(k));
        if radii[k] < 0.0 {
            d = min(d, c + radii[k] * shrink);
        } else if radii[k] > 0.0 {
            let m = c - radii[k];
            d = min(d, select(max(m, 0.0), m, inside || m < 0.0));
        }
    }
    let dist = unfold(f, d) * unit;
    let tone = clamp(f32(depth) / 8.0, 0.0, 1.0);
    var glow = 0.0;
    if packings_glows(r) {
        glow = smoothstep(3.0, 8.0, f32(depth)) * 0.8;
    }
    return glowing(sample_new(dist, 0.2 + 0.75 * tone), glow);
}
