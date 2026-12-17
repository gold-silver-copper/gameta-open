// Colonnade's field (`colonnade.rs`): Knighty's pseudo-Kleinian folds,
// mirrored cell to cell.

// How many folds the colonnade takes as authored, and about how much each
// magnifies what it folds: a frame built larger takes `grown_levels` of it
// more.
const COLONNADE_FOLDS: u32 = 8u;
const COLONNADE_MAGNIFIES: f32 = 2.0;

// `colonnade::folds`: (d, trap), `d` half the distance to the discs and
// the columns' axes, in the folds' units (`thickened`, safety 0.5), after
// `folds` folds.
fn colonnade_folds(p: vec3<f32>, half: f32, sphere: f32, shift: vec3<f32>, column: f32, folds: u32) -> vec2<f32> {
    var z = p;
    var magnified = 1.0;
    var trap = INF;
    for (var i = 0u; i < folds; i++) {
        z = 2.0 * clamp(z, vec3<f32>(-half), vec3<f32>(half)) - z;
        let r2 = dot(z, z);
        trap = min(trap, r2);
        let k = max(sphere / max(r2, 1e-6), 1.0);
        z = z * k + shift;
        magnified *= k;
    }
    let across = length(z.xz);
    let d = max(across - column, abs(across * z.y) / max(length(z), 1e-6));
    return vec2<f32>(0.5 * d / magnified, clamp(sqrt(trap), 0.0, 1.0));
}

fn colonnade_field(r: u32, p: vec3<f32>, cell: f32) -> Sample {
    let half = colonnade_half(r);
    let sphere = colonnade_sphere(r);
    let column = colonnade_column(r);
    let unit = colonnade_unit(r);
    let shift = colonnade_shift(r);
    let glows = colonnade_glows(r);
    let local = mirrored(r, COLONNADE_CELLS, p);
    let folds = COLONNADE_FOLDS + grown_levels(colonnade_grow(r), COLONNADE_MAGNIFIES);
    let f = colonnade_folds(local / unit, half, sphere, shift, column, folds);
    let d = thickened(f.x * unit, 0.5, colonnade_thick(r));
    var glow = 0.0;
    if glows {
        glow = clamp(1.0 - f.y / 0.35, 0.0, 1.0) * 0.7;
    }
    return Sample(d, 0.15 + 0.8 * f.y, glow);
}
