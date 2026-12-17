// Foam's field (`foam.rs`): great bubbles on a body-centred lattice, each
// an Apollonian packing of bubbles in bubbles.
fn foam_field(r: u32, p: vec3<f32>, cell: f32) -> Sample {
    let radius = foam_radius(r);
    let grow = foam_grow(r);
    let film = foam_film(r);
    let sizes = foam_sizes(r);
    let bands = foam_bands(r);
    let lit = foam_lit(r);
    let salt = foam_salt(r);
    let period = regions[r].frames[FOAM_GRID].size.x;
    let levels = folds_for(radius, cell * 4.0, 2.2, grow, 1u, 4u);
    let least = cell * 2.2 / radius;
    var nearest = AIR;
    for (var grid = 0u; grid < 2u; grid++) {
        let h = head_in(r, FOAM_GRID, grid, p, period, salt, true, radius);
        let size = 1.0 - sizes + sizes * hash_cell(h.id, salt ^ 0x5Eu);
        let unit = radius * size;
        let f = foam(h.local / unit, levels, film, least / size);
        // Thin-film bands: a few to a bubble, shifting a generation.
        let band = sin(f.z * bands + f.y * 2.4);
        var glow = 0.0;
        if lit {
            glow = f.y * f.y;
        }
        nearest = head_join(nearest, Sample(f.x * unit, 0.5 + 0.45 * band, glow * 0.8), h);
    }
    return nearest;
}
