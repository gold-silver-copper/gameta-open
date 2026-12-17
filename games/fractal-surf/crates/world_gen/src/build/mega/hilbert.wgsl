// Hilbert's field (`hilbert.rs`): conduits along a 3D Hilbert curve, every
// level of it at once, the tiles mirrored by parity.
fn hilbert_field(r: u32, p: vec3<f32>, cell: f32) -> Sample {
    let radius = hilbert_radius(r);
    let lamps = hilbert_lamps(r);
    let runs = hilbert_runs(r);
    let square = hilbert_square(r);
    let coarsest = hilbert_coarsest(r);
    let side = regions[r].frames[HILBERT_TILES].size.x;
    let local = mirrored(r, HILBERT_TILES, p);
    // Only the levels whose cells are a few mesh cells across.
    let finest = clamp(u32(floor(log(max(side / (cell * 8.0), 1.0)) / 0.69314718055994531)), 2u, HILBERT_ORDER);
    let h = hilbert(local / side + vec3<f32>(0.5), coarsest, finest, radius, square, cell * 0.6 / side);
    let glow = clamp(2.2 - h.z, 0.0, 1.0) * lamps;
    let tone = 1.0 - abs(rem_euclid(h.y * runs, 1.0) * 2.0 - 1.0);
    return Sample(h.x * side, 0.1 + 0.85 * tone, glow);
}
