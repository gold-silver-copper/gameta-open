// Dam's field (`dam.rs`): dam faces rank behind rank, battered back at a
// surf ramp's angle, buttressed, their spillways channelled down them.

// One face of rank `rank`, `z` from it across the batter (+z is its top,
// facing up the batter): its slab, the buttresses under it and its
// spillway, if it has one in stretch `column`. The distance in the sheared
// frame, and the glow. The face's thickness, its ribs' width and its
// spillway are sized to the stretch as authored (`dam_stretch`).
fn dam_face(r: u32, column: i32, rank: i32, x: f32, y: f32, z: f32, half: vec3<f32>, least: f32) -> vec2<f32> {
    let heft = dam_heft(r);
    let ribs = dam_ribs(r);
    let deep = dam_deep(r);
    let spills = dam_spills(r);
    let salt = dam_salt(r);
    let kit = dam_kit(r);
    let size = half * 2.0;
    let own_half = dam_stretch(r) * 0.5;
    let own = own_half * 2.0;
    var share = 0.12;
    if kit == 0u {
        share = 0.28;
    } else if kit == 1u {
        share = 0.08;
    }
    let thick = max(own_half.z * heft * share, least);
    var face = abs(z) - thick;
    // Buttresses under the face (-z), down its whole height.
    var rib_pitch = size.x;
    var rib_share = 0.35;
    if kit == 1u {
        rib_pitch = size.x / ribs;
        rib_share = 0.45;
    }
    let rx = rem_euclid(x + half.x, rib_pitch) - rib_pitch * 0.5;
    let rib_depth = half.z * deep * rib_share;
    let rib = city_block(
        vec3<f32>(rx, y, z),
        vec3<f32>(0.0, 0.0, -rib_depth * 0.5),
        vec3<f32>(max(own.x * 0.03, least), half.y + 1.0, rib_depth * 0.5),
    );
    if kit != 2u {
        face = min(face, rib);
    }
    // A spillway down the middle of every other stretch of some faces: a
    // broad shallow channel in the face, a slice of a round pipe's wall.
    var glow = 0.0;
    if rem_floor(column, 2) == 0 && roll(vec3<i32>(column, 0, rank), salt ^ 0x5u) < spills {
        let wide = own.x * 0.12;
        let depth = max(10.0, least);
        let round_ = (wide * wide + depth * depth) / (2.0 * depth);
        let channel = length(vec2<f32>(x, z - (thick + round_ - depth))) - round_;
        face = max(face, -channel);
        if abs(x) < own.x * 0.14 && z > 0.0 {
            glow = 0.7;
        }
    }
    return vec2<f32>(face, glow);
}

// The faces through one stretch's cell.
fn dam_piece(r: u32, index: vec3<i32>, local: vec3<f32>, half: vec3<f32>, least: f32) -> Sample {
    let batter = dam_batter(r);
    let bowed = dam_bowed(r);
    let kit = dam_kit(r);
    let size = half * 2.0;
    // The face's middle, bowed in the arch kit, and how steeply the bow
    // turns it.
    var bow = 0.0;
    var bend = 0.0;
    if kit == 2u {
        bow = cos(local.x / size.x * TAU) * half.z * bowed;
        bend = half.z * bowed * TAU / size.x;
    }
    // The batter: every face leans back `batter` in z for each metre up,
    // and a tier's height takes it back a whole gorge, so the rank a face
    // stands in at a tier's foot is the next one's at its crest: the face
    // runs on unbroken from tier to tier. `lean` is z as the faces see it,
    // `step` the nearest face, and a face's rank the same all the way up.
    let lean = local.z - bow + batter * local.y;
    let step = round(lean / size.z);
    let rank = index.z + index.y + i32(step);
    // The batter and the bow shear the field: its bound is divided by the
    // shear's largest stretch.
    let s = length(vec2<f32>(batter, bend));
    let shear = 0.5 * (s + sqrt(s * s + 4.0));
    // The nearest face, and the one on the point's other side, whose
    // buttresses reach across the gorge toward it.
    let z = lean - step * size.z;
    var side = 1.0;
    if z < 0.0 {
        side = -1.0;
    }
    let near = dam_face(r, index.x, rank, local.x, local.y, z, half, least);
    let far = dam_face(r, index.x, rank + i32(side), local.x, local.y, z - side * size.z, half, least);
    var face = min(near.x, far.x);
    var glow = near.y;
    if far.x < near.x {
        glow = far.y;
    }
    // Galleries: lit bands along the face, a tier apart.
    let gallery = clamp(1.0 - abs(local.y - half.y * 0.4) / (least * 1.5), 0.0, 1.0);
    glow = max(glow, gallery * 0.5);
    // Paler toward each tier's foot.
    let t = clamp(0.5 - local.y / size.y, 0.0, 1.0);
    return Sample(face / shear, 0.4 + 0.3 * t, glow);
}

fn dam_field(r: u32, p: vec3<f32>, cell: f32) -> Sample {
    let least = cell * 0.6;
    let c = celled_in(r, DAM_STRETCHES, p);
    let own = dam_piece(r, c.index, c.local, c.half, least);
    let across = dam_piece(r, c.next, c.across, c.half, least);
    return celled_join(c, own, across);
}
