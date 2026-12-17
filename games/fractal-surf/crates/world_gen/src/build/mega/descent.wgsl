// Recursive Descent's field (`descent.rs`): halls vaulted on every axis,
// smaller halls in their piers, their greatest keystones lit.

// How far from a lit keystone, in the cell's units (`descent::keystone`).
fn descent_keystone(u: vec3<f32>, radius: f32) -> f32 {
    let a = abs(u);
    let r = radius * 0.70710678118654752;
    return min(
        min(length(a - vec3<f32>(r)), length(a - vec3<f32>(r, r, 0.0))),
        min(length(a - vec3<f32>(0.0, r, r)), length(a - vec3<f32>(r, 0.0, r))),
    );
}

fn descent_field(r: u32, p: vec3<f32>, cell: f32) -> Sample {
    let radius = descent_radius(r);
    let grow = descent_grow(r);
    let period = regions[r].frames[DESCENT_PERIODS].size.x;
    let half = period * 0.5;
    let local = cell_in(r, DESCENT_PERIODS, p).local;
    let levels = folds_for(period * radius, cell * 4.0, 3.0, grow, 2u, 6u);
    let v = vaults(local / half, levels, radius);
    // The crowns of the greatest vaults: where two of them cross.
    let crown = descent_keystone(local / half, radius) * half;
    let glow = clamp(1.0 - crown / (cell * 1.5), 0.0, 1.0) * 0.8;
    return Sample(v.x * half, 0.3 + 0.6 * v.y, glow);
}
