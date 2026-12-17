// `forest.rs` in WGSL: a forest filling all space, a tree to a cell.

// `forest::Forest`, its cells frame `frame` of its region (their size the
// forest's, at the visit's layout scale).
struct Forest {
    across: f32,
    tall: f32,
    trunk: f32,
    growth: Growth,
    hang: bool,
    heart: bool,
    lamp: f32,
    frame: u32,
}

// `Forest::habit`: a cell's tree's turn about y, and its size.
fn forest_habit(index: vec3<i32>) -> vec2<f32> {
    return vec2<f32>(hash_cell(index, 0x7EE5u) * TAU, 0.82 + 0.18 * hash_cell(index, 0x512Eu));
}

// `Forest::frame`, at the visit's layout scale `spread`.
fn forest_frame(f: Forest, local: vec3<f32>, spread: f32) -> vec3<f32> {
    var q = local;
    if f.hang {
        q.y = -q.y;
    }
    if f.heart {
        return quat_rotate(quat_arc(normalize(vec3<f32>(1.0)), vec3<f32>(0.0, 1.0, 0.0)), abs(q));
    }
    return q + vec3<f32>(0.0, f.tall * spread * 0.5, 0.0);
}

// One cell's tree (`Forest::at`'s piece), its cell and trunk at `spread`
// (the visit's layout scale, `Visit::layout`).
fn forest_tree(f: Forest, index: vec3<i32>, local: vec3<f32>, spread: f32, levels: u32, least: f32) -> Sample {
    let habit = forest_habit(index);
    let trunk = f.trunk * spread * habit.y;
    let q = forest_frame(f, quat_rotate(quat_y(habit.x), local), spread) / trunk;
    let t = tree(q, levels, f.growth, least / trunk);
    return sample_new(t.x * trunk, 0.25 + 0.6 * t.y);
}

// `Forest::at`: its cells and trees `grow` times larger than authored
// (`Visit::grow`) beyond the visit's `scale`, their limbs counted from the
// tree as authored and `grown_levels` more, so the finest twigs keep their
// authored size; its lamps' glow at `scale` alone.
fn forest_at(r: u32, f: Forest, p: vec3<f32>, scale: f32, grow: f32, cell: f32) -> Sample {
    let spread = scale * grow;
    let authored = f.trunk * scale;
    let more = grown_levels(grow, 1.0 / f.growth.ratio);
    let levels = u32(clamp(ceil(log(max(authored / cell, 1.0)) / log(1.0 / f.growth.ratio)), 2.0, 9.0)) + more;
    let least = cell * 0.6;
    let c = celled_in(r, f.frame, p);
    let own = forest_tree(f, c.index, c.local, spread, levels, least);
    let across = forest_tree(f, c.next, c.across, spread, levels, least);
    let s = celled_join(c, own, across);
    if f.lamp > 0.0 {
        let tip = forest_lamps(r, f, p, spread, 4u + more);
        return glowing(s, clamp(1.0 - tip / (f.lamp * scale), 0.0, 1.0));
    }
    return s;
}

// `Forest::lamps`: how far from the nearest tip of generation `generation`
// (the fourth, as authored: as many more as the trees grew, so the lamps
// hang from twigs their authored size).
fn forest_lamps(r: u32, f: Forest, p: vec3<f32>, spread: f32, generation: u32) -> f32 {
    let c = cell_in(r, f.frame, p);
    let habit = forest_habit(c.index);
    let trunk = f.trunk * spread * habit.y;
    let q = forest_frame(f, quat_rotate(quat_y(habit.x), c.local), spread) / trunk;
    return tree(q, generation, f.growth, 0.0).z * trunk;
}
