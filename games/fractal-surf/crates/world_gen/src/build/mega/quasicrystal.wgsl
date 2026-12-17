// Quasicrystal's field (`quasicrystal.rs`): six standing waves along the
// icosahedron's axes, and six the golden ratio finer, cut at a level.

// The icosahedron's six axes, one to each pair of opposite vertices.
fn quasicrystal_axis(n: u32) -> vec3<f32> {
    let phi = 1.6180340;
    var v: vec3<f32>;
    switch n {
        case 0u: { v = vec3<f32>(0.0, 1.0, phi); }
        case 1u: { v = vec3<f32>(0.0, -1.0, phi); }
        case 2u: { v = vec3<f32>(1.0, phi, 0.0); }
        case 3u: { v = vec3<f32>(-1.0, phi, 0.0); }
        case 4u: { v = vec3<f32>(phi, 0.0, 1.0); }
        default: { v = vec3<f32>(phi, 0.0, -1.0); }
    }
    return normalize(v);
}

fn quasicrystal_field(r: u32, p: vec3<f32>, cell: f32) -> Sample {
    let wavelength = quasicrystal_wavelength(r);
    let k = TAU / wavelength;
    let tau = 1.6180340;
    // The finer waves only where the cell resolves them.
    var finer = quasicrystal_finer(r);
    if wavelength / tau < cell * 5.0 {
        finer = 0.0;
    }
    var f = 0.0;
    for (var n = 0u; n < 6u; n++) {
        let a = quasicrystal_axis(n);
        let coarse = quasicrystal_phases(r, n / 4u)[n % 4u];
        let fine = quasicrystal_phases(r, (n + 6u) / 4u)[(n + 6u) % 4u];
        f += cos(k * dot(a, p) + coarse) + finer * cos(k * tau * dot(a, p) + fine);
    }
    // Each wave at most `k` a metre (its axis unit), the finer `k tau`.
    let steepest = 6.0 * k * (1.0 + finer * tau);
    let level = quasicrystal_level(r);
    let wall = quasicrystal_wall(r);
    var d: f32;
    if wall > 0.0 {
        d = (abs(f - level) - wall) / steepest;
    } else {
        d = (level - f) / steepest;
    }
    let tone = clamp(0.5 + f / 8.0, 0.0, 1.0);
    var glow = 0.0;
    if quasicrystal_glows(r) {
        glow = clamp(1.0 - abs(d) / (cell * 2.0), 0.0, 1.0) * 0.6;
    }
    return Sample(d, tone, glow);
}
