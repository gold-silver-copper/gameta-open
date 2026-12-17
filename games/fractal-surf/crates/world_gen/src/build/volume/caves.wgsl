// The canyons' rock (`caves.rs`), every canyon kit's: two gyroids summed,
// the finer turned off the axes and taken from the world point, its phase
// at the origin worked out in `f64` by Rust.

fn caves_gyroid(q: vec3<f32>) -> f32 {
    return sin(q.x) * cos(q.y) + sin(q.y) * cos(q.z) + sin(q.z) * cos(q.x);
}

fn caves_field(r: u32, p: vec3<f32>, cell: f32) -> Sample {
    let period = caves_period(r);
    let grain = caves_grain(r);
    let fine_k = caves_fine_k(r);
    let local = cell_in(r, CAVES_CELLS, p).local;
    let k = TAU / period;
    let great = caves_gyroid(local * k);
    // The finer grain: only where the cell resolves it.
    var fine = 0.0;
    if TAU / fine_k > cell * 6.0 {
        let turn = mat3x3<f32>(caves_turn(r, 0u), caves_turn(r, 1u), caves_turn(r, 2u));
        fine = caves_gyroid(rem_euclid3(caves_phase(r) + turn * p * fine_k, TAU));
    }
    let sum = great + grain * fine;
    // Each gyroid changes by at most about 1.75 a radian of its argument.
    let steepest = 1.75 * (k + grain * fine_k);
    return sample_new((caves_cut(r) - sum) / steepest, clamp(0.5 + 0.35 * great, 0.0, 1.0));
}
