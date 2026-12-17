// Geode's field (`geode.rs`): chambers on a body-centred lattice, each
// lined with crystals in its cube symmetry, the rock between banded.

// One chamber's crystals (`geode::crystals`): (d, along, tip), rooted in
// the wall `radius` out, sized to `size` (the chamber's authored radius).
fn geode_crystals(r: u32, q: vec3<f32>, radius: f32, size: f32, least: f32, habit: vec2<f32>) -> vec3<f32> {
    let f = fold_cube(q);
    var best = vec3<f32>(INF, 0.0, INF);
    for (var i = 0u; i < 8u; i++) {
        let shape = geode_shapes(r, i);
        let dir = shape.xyz;
        // Rooted a little inside the wall, pointing in to the heart.
        let base = dir * radius * 1.02;
        let length_ = size * shape.w * habit.x;
        let thick = max(size * geode_thicks(r, i) * habit.y, least);
        let c = crystal(f, base, -dir, length_, thick);
        if c.x < best.x {
            let along = clamp(dot(base - f, dir) / length_, 0.0, 1.0);
            best = vec3<f32>(c.x, along, min(best.z, c.y));
        } else {
            best.z = min(best.z, c.y);
        }
    }
    return best;
}

fn geode_field(r: u32, p: vec3<f32>, cell: f32) -> Sample {
    let radius = geode_radius(r);
    let size = geode_size(r);
    let habit = geode_habit(r);
    let bands = geode_bands(r);
    let lit = geode_lit(r);
    let salt = geode_salt(r);
    let least = cell * 0.6;
    // The chambers nearest in each grid: the nearest of all is one.
    var air = INF;
    var nearest = AIR;
    for (var grid = 0u; grid < 2u; grid++) {
        let c = cell_in(r, GEODE_GRID + grid, p);
        let id = c.index * 2 + vec3<i32>(i32(grid));
        air = min(air, length(c.local) - radius);
        let q = quat_rotate(turn_of(id, salt), c.local);
        let k = geode_crystals(r, q, radius, size, least, habit);
        let glow = clamp(1.0 - k.z / (size * 0.08), 0.0, 1.0) * lit;
        nearest = sample_or(nearest, Sample(k.x, 0.55 + 0.45 * k.y, glow));
    }
    // The rock: banded agate, deeper bands the further in (`f32::fract`
    // keeps the sign).
    let band = air / bands;
    let rock = sample_new(-air, 0.18 + 0.2 * (band - trunc(band)));
    return sample_or(rock, nearest);
}
