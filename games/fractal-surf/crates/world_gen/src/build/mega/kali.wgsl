// Kali's field (`kali.rs`): Kali's Amazing Surface folds, mirrored cell to
// cell.
fn kali_field(r: u32, p: vec3<f32>, cell: f32) -> Sample {
    let unit = kali_unit(r);
    let scale = kali_scale(r);
    let least = kali_least(r);
    let shift = kali_shift(r);
    let turn = kali_turn(r);
    let offset = kali_offset(r);
    let twist = mat3x3<f32>(kali_twist(r, 0u), kali_twist(r, 1u), kali_twist(r, 2u));
    let iterations = kali_iterations(r);
    let remains = kali_remains(r);
    let local = mirrored(r, KALI_CELLS, p);
    // `kali::amazing`.
    var z = quat_rotate(turn, local / unit) + offset - vec3<f32>(0.5);
    var magnified = 1.0;
    var trap = INF;
    for (var i = 0u; i < iterations; i++) {
        z = twist * (abs(z) - shift);
        let r2 = dot(z, z);
        trap = min(trap, r2);
        let k = scale / max(r2, least);
        z *= k;
        magnified *= k;
    }
    var d: f32;
    if remains == 0u {
        d = abs(z.y);
    } else if remains == 1u {
        d = length(z.xz);
    } else {
        d = length(z) - 2.0;
    }
    let t = clamp(sqrt(trap), 0.0, 1.0);
    let dist = thickened(d / magnified * 0.5 * unit, 0.5, kali_thick(r));
    var glow = 0.0;
    if remains == 1u {
        glow = clamp(1.0 - t / 0.5, 0.0, 1.0) * 0.6;
    }
    return Sample(dist, 0.2 + 0.75 * t, glow);
}
