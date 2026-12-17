// Giant Things' field (`giant_things.rs`): rooms stacked through all of
// space, a floor of boards to each and on it a door, a chair or a table,
// or a clock, one to a cell.

// A clock's hand at `angle`, `length` long (`things`'s `hand`), on a face
// whose thickness is sized to `fine` (its radius as authored).
fn giant_things_hand(face_q: vec3<f32>, fine: f32, least: f32, angle: f32, length_: f32) -> f32 {
    let h = vec3<f32>(
        face_q.x * cos(angle) + face_q.y * sin(angle),
        -face_q.x * sin(angle) + face_q.y * cos(angle),
        face_q.z - fine * 0.12,
    );
    let w = max(fine * 0.03, least);
    return city_block(h, vec3<f32>(0.0, length_ * 0.5, 0.0), vec3<f32>(w, length_ * 0.5, w));
}

// One room's floor and thing.
fn giant_things_piece(r: u32, index: vec3<i32>, local: vec3<f32>, half: vec3<f32>, least: f32) -> Sample {
    let holes = giant_things_holes(r);
    let boards = giant_things_boards(r);
    let ajar = giant_things_ajar(r);
    let over = giant_things_over(r);
    let face = giant_things_face(r);
    let salt = giant_things_salt(r);
    let kit = giant_things_kit(r);
    let size = half * 2.0;
    let rr = roll(index, salt ^ 0x1u);
    // The floor: boards along z, a block in three left open.
    let floor_y = -half.y + 10.0;
    var nearest = AIR;
    if roll(index, salt ^ 0x2u) > holes {
        let board = size.x / boards;
        let gap = max(2.5, least * 0.5);
        let across = rem_euclid(local.x + half.x, board) - board * 0.5;
        let planks = max(city_block(local, vec3<f32>(0.0, floor_y, 0.0), vec3<f32>(half.x, max(10.0, least), half.z)), gap - abs(across));
        nearest = sample_new(planks, 0.2 + 0.1 * roll(index, salt ^ 0x3u));
    }
    // Standing on the floor, turned its own way, inside the cell.
    let turn = roll(index, salt ^ 0x4u) * TAU;
    let q = turn_y(local - vec3<f32>(0.0, floor_y + 10.0, 0.0), turn);
    let tall = half.y * 1.5;
    let reach = half.x * 0.62;
    // What the parts' thickness is sized to: the reach as authored.
    let fine = giant_things_room(r).x * 0.5 * 0.62;
    var d: f32;
    var glow = 0.0;
    if kit == 0u {
        // A frame, and the door ajar on its hinge.
        let w = reach * 0.55;
        let post = max(fine * 0.08, least);
        let frame = max(
            city_block(q, vec3<f32>(0.0, tall * 0.5, 0.0), vec3<f32>(w + post, tall * 0.5, post)),
            -city_block(q, vec3<f32>(0.0, tall * 0.5 - post, 0.0), vec3<f32>(w, tall * 0.5, post * 2.0)),
        );
        let open = ajar + 1.0 * rr;
        let hinge = vec3<f32>(-w, 0.0, 0.0);
        let door = turn_y(q - hinge, open) + hinge;
        let slab = city_block(door, vec3<f32>(0.0, tall * 0.5 - post * 0.5, 0.0), vec3<f32>(w, tall * 0.5 - post * 0.5, post * 0.6));
        let knob = sphere(door - vec3<f32>(w * 0.7, tall * 0.45, post * 1.2), post * 0.8);
        d = min(min(frame, slab), knob);
    } else if kit == 1u {
        // A chair or a table; one in four on its side.
        let chair = rr < 0.55;
        var t = q;
        if roll(index, salt ^ 0x5u) < over {
            let s = q - vec3<f32>(0.0, reach * 0.5, 0.0);
            t = vec3<f32>(s.y, -s.x, s.z) + vec3<f32>(0.0, reach * 0.5, 0.0);
        }
        let seat_y = select(tall * 0.45, tall * 0.32, chair);
        let top_half = select(reach * 0.7, reach * 0.42, chair);
        let leg = max(fine * 0.06, least);
        let top = city_block(t, vec3<f32>(0.0, seat_y, 0.0), vec3<f32>(top_half, leg, top_half * 0.85));
        let legs = city_block(
            vec3<f32>(abs(t.x), t.y, abs(t.z)),
            vec3<f32>(top_half - leg, seat_y * 0.5, top_half * 0.85 - leg),
            vec3<f32>(leg, seat_y * 0.5, leg),
        );
        var back = INF;
        if chair {
            back = city_block(t, vec3<f32>(0.0, seat_y + tall * 0.25, -top_half * 0.85 + leg), vec3<f32>(top_half, tall * 0.25, leg));
        }
        d = min(min(top, legs), back);
    } else {
        // A clock face on its stand, the hands at its own hour.
        let radius = reach * face;
        let own = fine * face;
        let centre = vec3<f32>(0.0, tall - radius, 0.0);
        let face_q = q - centre;
        let disc = cylinder_y(face_q.xzy, radius, max(own * 0.1, least));
        let stand = city_block(
            q,
            vec3<f32>(0.0, (tall - radius) * 0.5, 0.0),
            max(vec3<f32>(fine * 0.12, (tall - radius) * 0.5, fine * 0.12), vec3<f32>(least)),
        );
        let foot = city_block(q, vec3<f32>(0.0, 8.0, 0.0), max(vec3<f32>(reach * 0.4, 8.0, reach * 0.4), vec3<f32>(least)));
        let hands = min(
            giant_things_hand(face_q, own, least, rr * TAU, radius * 0.6),
            giant_things_hand(face_q, own, least, roll(index, salt ^ 0x6u) * TAU, radius * 0.85),
        );
        // The face lit, its rim dark.
        if length(face_q.xy) < radius * 0.85 {
            glow = 0.5;
        }
        d = min(min(min(disc, stand), foot), hands);
    }
    return sample_or(nearest, Sample(d, 0.4 + 0.5 * rr, glow));
}

fn giant_things_field(r: u32, p: vec3<f32>, cell: f32) -> Sample {
    let least = cell * 0.6;
    let c = celled_in(r, GIANT_THINGS_ROOMS, p);
    let own = giant_things_piece(r, c.index, c.local, c.half, least);
    let across = giant_things_piece(r, c.next, c.across, c.half, least);
    return celled_join(c, own, across);
}
