// Mandelbox Halls' field (`halls.rs`): a Mandelbox's heart, mirrored cell
// to cell.
fn halls_field(r: u32, p: vec3<f32>, cell: f32) -> Sample {
    let s = halls_s(r);
    let unit = halls_unit(r);
    let grow = halls_grow(r);
    let heart = halls_heart(r);
    let furnace = halls_furnace(r);
    let local = mirrored(r, HALLS_CELLS, p);
    // Resolved to its walls' thickness at every cell (its points that have
    // not escaped yet are all solid).
    let thick = halls_thick(r);
    let iterations = folds_for(unit * heart, thick, s, grow, 12u, 16u);
    let m = mandelbox(local / unit, s, iterations);
    var glow = 0.0;
    if furnace {
        glow = clamp(1.0 - m.y / 0.5, 0.0, 1.0);
    }
    return Sample(thickened(m.x * unit, 0.5, thick), 0.2 + 0.75 * m.y, glow);
}
