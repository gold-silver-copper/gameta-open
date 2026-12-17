// Kaleidoscope's field (`kaleidoscope.rs`): a kaleidoscopic IFS, mirrored
// cell to cell.

// `Mirrors::fold`: 0 the cube's, 1 the icosahedron's, 2 the tetrahedron's.
fn kaleidoscope_fold(mirrors: u32, z0: vec3<f32>) -> vec3<f32> {
    if mirrors == 0u {
        return fold_cube(z0);
    }
    var z = z0;
    if mirrors == 1u {
        let n1 = vec3<f32>(-0.809017, 0.309017, 0.5);
        let n2 = vec3<f32>(0.309017, -0.5, 0.809017);
        for (var i = 0; i < 3; i++) {
            z = abs(z);
            z -= 2.0 * min(dot(z, n1), 0.0) * n1;
            z -= 2.0 * min(dot(z, n2), 0.0) * n2;
        }
        return z;
    }
    if z.x + z.y < 0.0 {
        z = vec3<f32>(-z.y, -z.x, z.z);
    }
    if z.x + z.z < 0.0 {
        z = vec3<f32>(-z.z, z.y, -z.x);
    }
    if z.y + z.z < 0.0 {
        z = vec3<f32>(z.x, -z.z, -z.y);
    }
    return z;
}

fn kaleidoscope_field(r: u32, p: vec3<f32>, cell: f32) -> Sample {
    if world.seeds.w != 0u {
        // Octahedral snowflake. The six primary blades meet at the
        // origin. On each blade grow another six, 3/8 the size, turned
        // 45° toward its edges. Each branch begins inside its parent, at
        // 5/8 of its reach; its reach is the remaining 3/8. Repeat.
        var v = fractal_point(r, KALEIDOSCOPE_LANDSCAPE, p, vec3<f32>(71.0, 49.92, -16.0));
        var span = 560.0;
        var best = AIR;
        for (var i = 0u; i < 4u; i++) {
            let a = fold_cube(v);
            // x now runs along the nearest blade. Cut its prism with
            // two families of bevels and a long pyramidal point.
            let face = a.y - 0.082 * span;
            let facet = (1.4 * a.y + a.z - 0.148 * span) * 0.581;
            let tip = (a.x + 2.0 * a.y - span) * 0.4472;
            let d = max(face, max(facet, tip)) - 4.0;
            let bright = smoothstep(0.53, 1.0, a.x / span);
            let tone = 0.18 + 0.11 * f32(i) + 0.48 * bright;
            best = sample_or(best, Sample(d, tone, 0.19 * bright));
            let along = a.x - 0.625 * span;
            v = vec3<f32>((along + a.y) * 0.70710678, (along - a.y) * 0.70710678, a.z);
            span *= 0.375;
        }
        return best;
    }
    let unit = kaleidoscope_unit(r);
    let grow = kaleidoscope_grow(r);
    let half = kaleidoscope_half(r);
    let scale = kaleidoscope_scale(r);
    let offset = kaleidoscope_offset(r);
    let block = kaleidoscope_block(r);
    let twist = mat3x3<f32>(kaleidoscope_twist(r, 0u), kaleidoscope_twist(r, 1u), kaleidoscope_twist(r, 2u));
    let mirrors = kaleidoscope_mirrors(r);
    let glows = kaleidoscope_glows(r);
    let local = mirrored(r, KALEIDOSCOPE_CELLS, p);
    let iterations = folds_for(unit * half, cell, scale, grow, 2u, 4u);
    // `kaleidoscope::kifs`.
    let corner = kaleidoscope_fold(mirrors, offset);
    var z = local / unit;
    var size = 1.0;
    var d = INF;
    var tone = 0.0;
    for (var k = 0u; k < iterations; k++) {
        z = twist * kaleidoscope_fold(mirrors, z);
        let b = cuboid(z, block) / size;
        if b < d {
            d = b;
            tone = f32(k) / 4.0;
        }
        z = z * scale - corner * (scale - 1.0);
        size *= scale;
    }
    let dist = thickened(d * unit, 1.0, kaleidoscope_thick(r));
    var glow = 0.0;
    if glows {
        glow = (1.0 - tone) * 0.4;
    }
    return Sample(dist, 0.25 + 0.7 * tone, glow);
}
