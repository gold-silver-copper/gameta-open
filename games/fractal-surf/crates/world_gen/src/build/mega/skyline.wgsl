// Skyline's field (`skyline.rs`): towers on a street grid, each carrying
// a city of towers a third its size on its roof, bridges and lines of
// light strung across the streets.

// The other plots' towers past this plot's inner face (`towers`' `gap`).
fn skyline_gap(l: f32, i: f32) -> f32 {
    if i == 0.0 {
        return 1.0 / 3.0 - abs(l);
    }
    return 1.0 / 3.0 + l * i;
}

// A tower carrying a city on its roof (`skyline::towers`), its roofs' cities
// `more` deeper than authored for a city grown larger.
fn skyline_towers(q0: vec3<f32>, w: f32, height: f32, cell: f32, key0: u32, share: f32, stand: f32, shrink: f32, more: u32) -> Sample {
    let h = height / w;
    var q = q0 / w;
    var scale = w;
    var key = key0;
    var nearest = AIR;
    for (var step = 0u; step < 6u + more; step++) {
        let rr = hash_cell(vec3<i32>(0), key ^ 0x7A1u);
        let body = city_block(q, vec3<f32>(0.0, h * share * 0.5, 0.0), vec3<f32>(stand, h * share * 0.5, stand));
        var glow = 0.0;
        if rr < 0.35 {
            glow = 0.08 + 0.3 * rr;
        }
        nearest = sample_or(nearest, Sample(body * scale, 0.25 + 0.4 * rr, glow));
        if scale * stand / 3.0 < cell {
            break;
        }
        // The city on the roof: this point's plot of nine, a third across.
        let third = 2.0 / 3.0;
        let plot = clamp(vec2<f32>(round_away(q.x / third), round_away(q.z / third)), vec2<f32>(-1.0), vec2<f32>(1.0));
        let local = vec3<f32>(q.x - plot.x * third, q.y - h * share, q.z - plot.y * third);
        let others = max(max(min(skyline_gap(local.x, plot.x), skyline_gap(local.z, plot.y)), -local.y), local.y - h / 3.0);
        nearest.d = min(nearest.d, others * scale);
        let id = vec2<i32>(plot);
        key = hash_bits(vec3<i32>(id.x, 0, id.y), key);
        let s = (shrink + (1.0 - shrink) * hash_cell(vec3<i32>(0), key)) / 3.0;
        q = local / s;
        scale *= s;
    }
    return nearest;
}

// The towers, bridges and lines of one block's cell.
fn skyline_piece(r: u32, index: vec3<i32>, local: vec3<f32>, half: vec3<f32>, cell: f32) -> Sample {
    let share = skyline_body(r);
    let stand = skyline_plot(r);
    let shrink = skyline_shrink(r);
    let broad = skyline_broad(r);
    let shafts = skyline_shafts(r);
    let bridges = skyline_bridges(r);
    let lines = skyline_lines(r);
    let salt = skyline_salt(r);
    // A third across, or less, a roof's city (`skyline_towers`).
    let more = grown_levels(skyline_grow(r), 3.0);
    let size = half * 2.0;
    let column = vec3<i32>(index.x, 0, index.z);
    // Downtown and its edges: a slow roll over districts of blocks.
    let district = vec3<i32>(div_floor(index.x, 5), 0, div_floor(index.z, 5));
    let height = roll(district, salt ^ 0xD15u);
    let open = roll(column, salt ^ 0x0BEu) < shafts * (1.0 - 0.67 * height);
    var nearest = AIR;
    if !open {
        let w = size.x * (broad + 0.12 * roll(column, salt ^ 0xF00u) + 0.04 * height);
        let base = local + vec3<f32>(0.0, size.y * 0.5, 0.0);
        nearest = skyline_towers(base, w, size.y, cell, hash_bits(index, salt), share, stand, shrink, more);
    }
    // Bridges across the streets to the next block, each half drawn by its
    // own block, decided by the street they span.
    for (var b = 0; b < 2; b++) {
        let axis = b * 2;
        let other = 2 - axis;
        let lane = axis;
        for (var side = -1; side <= 1; side += 2) {
            var edge = index;
            if side > 0 {
                edge[axis] += 1;
            }
            let street = vec3<i32>(edge.x, index.y, edge.z) * 4 + vec3<i32>(lane);
            if roll(street, salt ^ 0xB71Du) > bridges {
                continue;
            }
            // From well inside the tower to the street's middle.
            var centre = vec3<f32>(0.0);
            centre[axis] = f32(side) * size[axis] * 0.325;
            centre.y = (roll(street, salt ^ 0x41u) - 0.5) * size.y * 0.6;
            var bh = max(vec3<f32>(9.0, 6.0, 9.0), vec3<f32>(cell * 0.6));
            bh[axis] = size[axis] * 0.175;
            bh[other] = max(7.0, cell * 0.6);
            nearest = sample_or(nearest, sample_new(city_block(local, centre, bh), 0.5));
        }
    }
    // Elevated lines of light down the middle of the avenues along x, one
    // level of the city in three.
    if rem_floor(index.y, 3) == 0 {
        // The avenue on the near side.
        var edge = index.z + 1;
        if local.z < 0.0 {
            edge = index.z;
        }
        if roll(vec3<i32>(0, index.y, edge), salt ^ 0x11Eu) < lines {
            let rail = vec3<f32>(size.x * 0.5, max(3.0, cell * 0.6), max(5.0, cell * 0.6));
            var z = size.z * 0.5 - rail.z;
            if local.z < 0.0 {
                z = -z;
            }
            nearest = sample_or(nearest, Sample(city_block(local, vec3<f32>(0.0, -size.y * 0.3, z), rail), 1.0, 0.9));
        }
    }
    return nearest;
}

fn skyline_field(r: u32, p: vec3<f32>, cell: f32) -> Sample {
    let c = celled_in(r, SKYLINE_BLOCKS, p);
    let own = skyline_piece(r, c.index, c.local, c.half, cell);
    let across = skyline_piece(r, c.next, c.across, c.half, cell);
    return celled_join(c, own, across);
}
