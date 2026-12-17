// Amazing Surf's field (`amazing_surf.rs`): Mandelbulber's Amazing Surf --
// the Mandelbox with no fold across one axis -- whose set is natively a
// thin, warped sheet; mirrored cell to cell, so the sheets lie in layers.

fn amazing_surf_field(r: u32, p: vec3<f32>, cell: f32) -> Sample {
    let unit = amazing_surf_unit(r);
    let grow = amazing_surf_grow(r);
    let scale = amazing_surf_scale(r);
    let limit = amazing_surf_limit(r);
    let least = amazing_surf_least(r);
    let twist = mat3x3<f32>(amazing_surf_twist(r, 0u), amazing_surf_twist(r, 1u), amazing_surf_twist(r, 2u));
    let local = mirrored(r, AMAZING_SURF_CELLS, p);
    // The sheet's thin axis is the world's up.
    let c = vec3<f32>(local.x, local.z, local.y) / unit;
    let reach = regions[r].frames[AMAZING_SURF_CELLS].size.x * 0.5;
    // Resolved to its sheets' thickness at every cell: finer would be
    // buried in them.
    let thick = amazing_surf_thick(r);
    let iterations = folds_for(reach, thick, scale, grow, 4u, 10u);
    var z = c;
    var dr = 1.0;
    var trap = INF;
    for (var i = 0u; i < iterations; i++) {
        // The box fold, across `x` and `y` only.
        let xy = abs(z.xy + limit) - abs(z.xy - limit) - z.xy;
        z = vec3<f32>(xy, z.z);
        // The sphere fold: scaled by `scale` over the radius squared,
        // clamped to `[least, 1]` -- conformal, its stretch `m`.
        let rr = dot(z, z);
        trap = min(trap, rr);
        let m = scale / clamp(rr, least, 1.0);
        z = twist * (z * m + c);
        dr = dr * abs(m) + 1.0;
        if dot(z, z) > 1e4 {
            break;
        }
    }
    // The box DE, `|z| / dr`, at whatever iteration it stopped: the same
    // formula everywhere, so no seam where an orbit escapes. Folds are
    // 1-Lipschitz, the sphere fold stretches by `m`, the turn by nothing;
    // `0.4` its safety.
    let d = thickened(0.4 * length(z) / dr * unit, 0.4, thick);
    let t = clamp(sqrt(trap), 0.0, 1.0);
    var glow = 0.0;
    if amazing_surf_glows(r) {
        glow = clamp(1.0 - t / 0.45, 0.0, 1.0) * 0.8;
    }
    return Sample(d, 0.15 + 0.8 * t, glow);
}
