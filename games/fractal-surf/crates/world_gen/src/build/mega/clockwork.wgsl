// Clockwork's field (`clockwork.rs`): compound wheels on a body-centred
// lattice, each great wheel carrying a train of planets between its
// spokes.

// A wheel's frame (`clockwork::wheel_frame`).
fn clockwork_frame(id: vec3<i32>, salt: u32, local: vec3<f32>, aligned: f32) -> vec3<f32> {
    let pick = hash_cell(id, salt ^ 0xA1u);
    var q = local;
    if pick < aligned {
        q = local.xzy;
    } else if pick < aligned + (1.0 - aligned) * 0.625 {
        q = local.yxz;
    }
    return turn_y(q, hash_cell(id, salt ^ 0xA2u) * TAU);
}

// A toothed wheel and its train of planets (`clockwork::train`):
// (d, distance to the nearest hub).
fn clockwork_train(r: u32, q0: vec3<f32>, radius0: f32, teeth0: f32, spokes: f32, axle0: f32, cell: f32) -> vec2<f32> {
    let planet = clockwork_planet(r);
    let orbit = clockwork_orbit(r);
    var q = q0;
    var radius = radius0;
    var teeth = teeth0;
    var axle = axle0;
    var nearest = INF;
    var jewel = INF;
    // Each planet is under a third its parent: bounded well past any reach.
    for (var level = 0; level < 32 && radius > cell * 3.0; level++) {
        let g = gear_at(Gear(
            radius,
            teeth,
            max(radius * 0.07, cell),
            max(radius * 0.06, cell * 0.6),
            max(radius * 0.1, cell),
            spokes,
            axle,
            cell * 1.5,
        ), q);
        nearest = min(nearest, g.x);
        jewel = min(jewel, g.y);
        // The planets: one between each two spokes.
        let between = turn_y(q, PI / spokes);
        q = polar_fold(between, spokes) - vec3<f32>(radius * orbit, 0.0, 0.0);
        radius *= planet;
        teeth = max(round_away(teeth * planet), 8.0);
        axle = radius * 0.3;
    }
    return vec2<f32>(nearest, jewel);
}

// One compound wheel (`clockwork::wheel`): (d, distance to its jewels),
// its teeth at most `grow` times as many as authored (whole, so they go
// round evenly).
fn clockwork_wheel(r: u32, id: vec3<i32>, salt: u32, q: vec3<f32>, reach: f32, cell: f32, pitch: f32, least: f32, grow: f32) -> vec2<f32> {
    let roll = hash_cell(id, salt ^ 0xB3u);
    let radius = reach * (least + 0.24 * roll);
    let thick = max(radius * 0.06, cell * 0.6);
    let depth = max(radius * 0.07, cell);
    let teeth = clamp(round_away(TAU * radius / pitch), 10.0, floor(72.0 * grow));
    // Three or four spokes: more and the planets would not fit between.
    let spokes = 3.0 + floor(hash_cell(id, salt ^ 0xB4u) * 2.0);
    let great = clockwork_train(r, q, radius, teeth, spokes, reach * 0.9, cell);
    // The pinion: a third the size, solid, a little along the axle.
    let pinion_r = max(radius * 0.3, cell * 3.0);
    let along = thick * 2.0 + thick * 1.5;
    let side = select(-1.0, 1.0, roll < 0.5);
    let pinion = gear_at(Gear(
        pinion_r,
        clamp(round_away(TAU * pinion_r / pitch), 8.0, floor(24.0 * grow)),
        depth,
        thick * 1.5,
        pinion_r,
        1.0,
        0.0,
        cell * 1.5,
    ), q - vec3<f32>(0.0, along * side, 0.0));
    // Kept within its reach, so the lattice's bound holds.
    return vec2<f32>(max(min(great.x, pinion.x), length(q) - reach), great.y);
}

fn clockwork_field(r: u32, p: vec3<f32>, cell: f32) -> Sample {
    let reach = clockwork_reach(r);
    let pitch = clockwork_pitch(r);
    let least = clockwork_least(r);
    let aligned = clockwork_aligned(r);
    let salt = clockwork_salt(r);
    let jewelled = clockwork_jewelled(r);
    let grow = clockwork_grow(r);
    let period = regions[r].frames[CLOCKWORK_GRID].size.x;
    var nearest = AIR;
    for (var grid = 0u; grid < 2u; grid++) {
        let h = head_in(r, CLOCKWORK_GRID, grid, p, period, salt, false, reach);
        let q = clockwork_frame(h.id, salt, h.local, aligned);
        let w = clockwork_wheel(r, h.id, salt, q, reach, cell, pitch, least, grow);
        let rho = length(q.xz) / reach;
        var glow = 0.0;
        if jewelled {
            glow = clamp(1.0 - w.y / (reach * 0.2), 0.0, 1.0);
        }
        nearest = head_join(nearest, Sample(w.x, 0.35 + 0.5 * rho, glow), h);
    }
    return nearest;
}
