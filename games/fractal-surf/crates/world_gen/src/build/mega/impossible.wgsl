// Impossible Architecture's field (`impossible.rs`): a piece of dream
// building to each cell of a grid -- endless stairs, arches on edge, or
// towers turning corners.

// Four flights of stairs round a square (`impossible::stairs`), `half`
// the room, `own` the room as authored that the flights' width and the
// steps' depth are sized to.
fn impossible_stairs(q: vec3<f32>, half: vec3<f32>, own: vec3<f32>, least: f32, steps: u32) -> f32 {
    let side = half.x * 0.62;
    let width = max(own.x * 0.12, least);
    let n = f32(steps);
    var best = INF;
    for (var flight = 0; flight < 4; flight++) {
        // Into the flight's frame: it runs along u at v = side.
        let f = turn_y(q, f32(flight) * 1.57079632679489662);
        let u = f.x;
        let v = f.z;
        let rise = half.y * 0.5;
        let deep = own.y * 0.5;
        let base = -half.y + rise * f32(flight);
        let tread = side * 2.0 / n;
        let i = clamp(floor((u + side) / tread), 0.0, n - 1.0);
        for (var k = -1; k <= 1; k++) {
            let j = i + f32(k);
            if j < 0.0 || j >= n {
                continue;
            }
            let top = base + rise * (j + 1.0) / n;
            let centre = vec3<f32>(-side + tread * (j + 0.5), top - deep * 0.25, side);
            let step = city_block(vec3<f32>(u, f.y, v), centre, vec3<f32>(tread * 0.5, max(deep * 0.25, least), width));
            best = min(best, step);
        }
    }
    // The square's four corner piers, landings at every quarter.
    let corner = vec3<f32>(abs(q.x) - side, q.y, abs(q.z) - side);
    return min(best, city_block(corner, vec3<f32>(0.0), vec3<f32>(width, half.y, width)));
}

// Where a cell's tower stands on its floor (`turning_tower`'s `foot`).
fn impossible_foot(index: vec3<i32>, half: vec3<f32>, salt: u32) -> vec3<f32> {
    let x = select(0.5, -0.5, roll(index, salt ^ 0x10u) < 0.5);
    let z = select(0.5, -0.5, roll(index, salt ^ 0x11u) < 0.5);
    return vec3<f32>(x * half.x, 0.0, z * half.z);
}

// A tower that turns a corner (`impossible::turning_tower`).
fn impossible_tower(index: vec3<i32>, local: vec3<f32>, half: vec3<f32>, salt: u32, w: f32) -> f32 {
    let a = impossible_foot(index, half, salt);
    let b = impossible_foot(index + vec3<i32>(0, 1, 0), half, salt);
    let mid = (roll(index, salt ^ 0x12u) - 0.5) * half.y;
    let lower = city_block(local, vec3<f32>(a.x, (-half.y + mid) * 0.5, a.z), vec3<f32>(w, (mid + half.y) * 0.5 + w, w));
    let upper = city_block(local, vec3<f32>(b.x, (mid + half.y) * 0.5, b.z), vec3<f32>(w, (half.y - mid) * 0.5 + w, w));
    // Sideways at mid-height: along x, then along z.
    let along_x = city_block(local, vec3<f32>((a.x + b.x) * 0.5, mid, a.z), vec3<f32>(abs(a.x - b.x) * 0.5 + w, w, w));
    let along_z = city_block(local, vec3<f32>(b.x, mid, (a.z + b.z) * 0.5), vec3<f32>(w, w, abs(a.z - b.z) * 0.5 + w));
    return min(min(lower, upper), min(along_x, along_z));
}

// The piece in one room.
fn impossible_piece(r: u32, index: vec3<i32>, local: vec3<f32>, half: vec3<f32>, least: f32) -> Sample {
    let empty = impossible_empty(r);
    let arch = impossible_arch(r);
    let stout = impossible_stout(r);
    let salt = impossible_salt(r);
    let kit = impossible_kit(r);
    let steps = impossible_steps(r);
    let own = impossible_room(r) * 0.5;
    let rr = roll(index, salt ^ 0x1u);
    if kit != 2u && rr < empty {
        return AIR;
    }
    var d: f32;
    if kit == 0u {
        d = impossible_stairs(local, half, own, least, steps);
    } else if kit == 1u {
        // A ring on edge, across x or z.
        var q = local.zyx;
        if rr < 0.55 {
            q = local;
        }
        let radius = half.y * (arch + 0.25 * roll(index, salt ^ 0x2u));
        let section = abs(vec2<f32>(length(q.yz) - radius, q.x)) - max(vec2<f32>(14.0, 10.0), vec2<f32>(least));
        d = length(max(section, vec2<f32>(0.0))) + min(max(section.x, section.y), 0.0);
    } else {
        d = impossible_tower(index, local, half, salt, max(own.x * stout, least));
    }
    return sample_new(d, 0.4 + 0.5 * rr);
}

fn impossible_field(r: u32, p: vec3<f32>, cell: f32) -> Sample {
    let least = cell * 0.6;
    let c = celled_in(r, IMPOSSIBLE_ROOMS, p);
    let own = impossible_piece(r, c.index, c.local, c.half, least);
    let across = impossible_piece(r, c.next, c.across, c.half, least);
    return celled_join(c, own, across);
}
