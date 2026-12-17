// Menger Slices' field (`menger_slice.rs`): a 4D Menger sponge filling 4D
// space, and the 3D slice of it the ride is in.

// The `k`th least of four.
fn menger_slice_kth(v: vec4<f32>, k: u32) -> f32 {
    var a = v;
    // Sorted ascending by a network of five exchanges.
    var t = min(a.x, a.y); a.y = max(a.x, a.y); a.x = t;
    t = min(a.z, a.w); a.w = max(a.z, a.w); a.z = t;
    t = min(a.x, a.z); a.z = max(a.x, a.z); a.x = t;
    t = min(a.y, a.w); a.w = max(a.y, a.w); a.y = t;
    t = min(a.y, a.z); a.z = max(a.y, a.z); a.y = t;
    return a[min(k, 3u)];
}

fn menger_slice_field(r: u32, p: vec3<f32>, cell: f32) -> Sample {
    if world.seeds.w != 0u {
        // The axial section (fourth coordinate outside every cut): a
        // classic Menger sponge. Cut the three intersecting tunnels at
        // each ternary scale, bevelling their corners into riding faces.
        // Stand on the lip of the third cut, looking across the gulf
        // at two faces of the next sponge. Turn within the mirrors so
        // the cut continues exactly into its reflection on either side.
        let v = fractal_point(r, MENGER_SLICE_LANDSCAPE, p, vec3<f32>(116.0, 306.0, -513.0));
        let q = vec3<f32>((4.0 * v.x + 3.0 * v.z) * 0.2, v.y, (4.0 * v.z - 3.0 * v.x) * 0.2);
        let outer = fold_cube(q);
        var wall = max(outer.x - 486.0, (outer.x + outer.y - 910.0) * 0.7071);
        var h = 162.0;
        var depth = 0.0;
        var edge = INF;
        for (var i = 0u; i < 4u; i++) {
            let a = fold_cube(rem_euclid3(q + vec3<f32>(3.0 * h), 6.0 * h) - vec3<f32>(3.0 * h));
            // Two least coordinates determine the nearest tunnel.
            // 0.581 < 1 / length(vec2(1.4, 1.0)).
            let bevel = (2.19 * h - 1.4 * a.y - a.z) * 0.581;
            let cut = min(h - a.y, bevel);
            if cut > wall {
                wall = cut;
                depth = f32(i + 1u);
            }
            if i == 0u {
                edge = abs(bevel) + max(a.y - h, 0.0);
            }
            h /= 3.0;
        }
        let rim = 1.0 - smoothstep(0.0, 3.5, edge);
        return Sample(wall, mix(0.73 - 0.14 * depth, 1.0, rim), 0.22 * rim);
    }
    let unit = menger_slice_unit(r);
    let grow = menger_slice_grow(r);
    let holes = menger_slice_holes(r);
    let q = slice4(
        p / unit,
        menger_slice_basis(r, 0u),
        menger_slice_basis(r, 1u),
        menger_slice_basis(r, 2u),
        menger_slice_at(r),
    );
    // Every level whose holes are a few cells across: finer, a hole is a
    // crumple in the mesh, not a hole.
    let levels = folds_for(unit * 2.0 / 3.0, cell * 4.0, 3.0, grow, 1u, 6u);
    // Solid everywhere, then each level's holes cut out of it: a point is
    // in a hole where at least `holes` of its coordinates lie in their
    // middle thirds -- the `(5 - holes)`th least of each coordinate's
    // nearness to its middle, past 1 (Quilez's Menger, in four
    // dimensions). Each is a bound, and so is the solid they leave.
    var d = -INF;
    var s = 1.0;
    var level = 0u;
    var edge = INF;
    for (var k = 0u; k < levels; k++) {
        let a = vec4<f32>(
            rem_euclid(q.x * s, 2.0),
            rem_euclid(q.y * s, 2.0),
            rem_euclid(q.z * s, 2.0),
            rem_euclid(q.w * s, 2.0),
        ) - vec4<f32>(1.0);
        s *= 3.0;
        let mid = abs(vec4<f32>(1.0) - 3.0 * abs(a));
        let c = (menger_slice_kth(mid, 4u - holes) - 1.0) / s;
        if c > d {
            d = c;
            level = k;
        }
        if k == 0u {
            edge = abs(c);
        }
    }
    let tone = 0.25 + 0.6 * f32(level) / f32(max(levels, 2u) - 1u);
    var glow = 0.0;
    if menger_slice_glows(r) {
        glow = clamp(1.0 - edge * unit / (cell * 1.2), 0.0, 1.0) * 0.7;
    }
    return glowing(sample_new(d * unit, clamp(tone, 0.0, 1.0)), glow);
}
