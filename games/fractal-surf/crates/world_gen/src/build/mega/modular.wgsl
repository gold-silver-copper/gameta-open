// Modular Labyrinth's field (`modular.rs`): walls along the modular group's
// tiling of the upper half-plane, on decks stacked through space.

// The hyperbolic distance from `tau` (`x + i y`, `y > 0`) to the edges of
// the modular group's tile it lies in -- found by taking it into the
// standard fundamental domain (`|x| <= 1/2`, `|tau| >= 1`), which the group
// keeps distances doing -- and how many inversions that took.
fn modular_edge(tau0: vec2<f32>) -> vec2<f32> {
    var tau = tau0;
    var flips = 0.0;
    for (var i = 0; i < 40; i++) {
        tau.x -= round(tau.x);
        let n = dot(tau, tau);
        if n >= 1.0 {
            break;
        }
        tau = vec2<f32>(-tau.x, tau.y) / n;
        flips += 1.0;
    }
    // To the lines `x = +-1/2`, and to the unit circle: each a geodesic.
    let side = asinh((0.5 - abs(tau.x)) / tau.y);
    let arc = asinh((dot(tau, tau) - 1.0) / (2.0 * tau.y));
    return vec2<f32>(min(side, arc), flips);
}

fn modular_field(r: u32, p: vec3<f32>, cell: f32) -> Sample {
    let unit = modular_unit(r);
    let band = modular_band(r);
    let c = cell_in(r, MODULAR_CELLS, p);
    // The half-plane: `x` along the cell, the imaginary part up the band
    // from its lower face, mirrored band to band so the bands meet.
    let odd = (c.index.z & 1) == 1;
    let up = select(c.local.z, -c.local.z, odd) / unit + band * 0.5;
    let v = max(up, 1e-4);
    let e = modular_edge(vec2<f32>(c.local.x / unit, v));
    // The tile's scale here is `v`: a hyperbolic distance times it is about
    // a Euclidean one, to first order -- held at 0.8.
    let wall = (e.x - modular_wall(r)) * v * unit * 0.8;
    let height = modular_height(r) * v * unit;
    // Up from the deck, and down from the one over it.
    let y = c.local.y + modular_storey(r) * 0.5;
    let rise = y - height;
    let deck = abs(c.local.y) - modular_storey(r) * 0.5 + cell;
    let deck_floor = y - cell;
    let walls = max(wall, rise);
    var d = min(walls, deck_floor);
    d = min(d, -deck);
    // Walls finer than the cell resolves stand as the floor's own relief.
    d = max(d, -cell * 4.0);
    let tone = select(0.25, 0.75, fract(e.y * 0.5) > 0.25);
    var glow = 0.0;
    if modular_glows(r) {
        glow = clamp(1.0 - abs(rise) / (cell * 2.0), 0.0, 1.0) * select(0.0, 0.8, wall < 0.0);
    }
    return Sample(d, tone, glow);
}
