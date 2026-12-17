// Kleinian's field (`kleinian.rs`): a periodic Apollonian packing, its
// deepest folds glowing.
fn kleinian_field(r: u32, p: vec3<f32>, cell: f32) -> Sample {
    if world.seeds.w != 0u {
        // Pseudo-Kleinian sphere-inversion cathedral: six alternating box
        // reflections and conformal inversions carve curved parabolic bowls
        // and soaring gothic arches at every scale, repeating seamlessly
        // across mirror planes for extended traversal.
        let q = fractal_point(r, KLEINIAN_LANDSCAPE, p, vec3<f32>(-220.0, 47.68, 132.0));
        let unit = 420.0;
        var z = q / unit;
        var dr = 1.0;
        var trap = INF;
        let csize = vec3<f32>(0.88, 0.94, 0.88);
        for (var i = 0u; i < 6u; i++) {
            z = 2.0 * clamp(z, -csize, csize) - z;
            let r2 = max(dot(z, z), 1e-6);
            trap = min(trap, r2);
            let k = max(1.24 / r2, 1.0);
            z *= k;
            dr *= k;
        }
        let rxy = length(z.xz);
        let rz = max(length(z), 1e-6);
        let d = max(rxy - 0.92, abs(rxy * z.y) / rz) / dr * unit * 0.44 - 8.0;
        let seam = 1.0 - smoothstep(0.08, 0.58, sqrt(trap));
        let lift = smoothstep(-280.0, 320.0, q.y);
        let tone = clamp(0.14 + 0.56 * smoothstep(0.18, 0.95, sqrt(trap)) + 0.26 * lift, 0.0, 1.0);
        return Sample(d, mix(tone, 0.98, 0.35 * seam), 0.24 * seam);
    }
    let inversion = kleinian_inversion(r);
    let scale = kleinian_scale(r);
    let grow = kleinian_grow(r);
    let reach = kleinian_reach(r);
    let local = cell_in(r, KLEINIAN_CELLS, p).local;
    // Each fold keeps the sheets of the last and adds finer ones: resolved
    // to the sheets' thickness near (finer would be buried in them), to the
    // cell past it, where sheets thinner than the cell are left out.
    let thick = kleinian_thick(r);
    let folds = folds_for(scale, max(cell, thick), 2.2, grow, 3u, 8u);
    let a = apollonian(local / scale, inversion, folds);
    let glow = clamp(1.0 - a.y / reach, 0.0, 1.0);
    return Sample(thickened(a.x * scale, 0.25, thick), 0.45 + 0.5 * a.y, glow * 0.6);
}
