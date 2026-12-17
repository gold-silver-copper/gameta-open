// Cantor Dust's field (`dust.rs`): a box fractal filling all space.
fn dust_field(r: u32, p: vec3<f32>, cell: f32) -> Sample {
    let period = dust_period(r);
    let grow = dust_grow(r);
    let kinds = dust_kinds(r);
    let half = period * 0.5;
    let local = cell_in(r, DUST_CELLS, p).local;
    // Every level whose blocks are a few cells across.
    let levels = folds_for(period / 3.0, cell * 3.0, 3.0, grow, 2u, 3u);
    let b = boxes(local / half, kinds, levels);
    var glow = 0.0;
    if b.y > 0.7 {
        glow = 0.25;
    }
    return glowing(sample_new(b.x * half, 0.25 + 0.6 * b.y), glow);
}
