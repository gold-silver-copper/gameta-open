// Infinite Library's field (`library.rs`): hexagonal galleries side by
// side, tier on tier, each a well ringed by bookcases.

// A rectangle's bound in its plane, from its point's offset past its
// half-extents.
fn library_rect(q: vec2<f32>) -> f32 {
    return length(max(q, vec2<f32>(0.0))) + min(max(q.x, q.y), 0.0);
}

// A doorway through a wall at height `y` (`gallery`'s `door`).
fn library_door(along: f32, y: f32, apothem: f32, tier: f32, door: f32) -> f32 {
    return library_rect(vec2<f32>(abs(along) - apothem * door, abs(y - tier * 0.25) - tier * 0.22));
}

// How far from the nearest lamp's centre (`library::lamp`).
fn library_lamp(q: vec3<f32>, tier: f32) -> f32 {
    let above = length(q - vec3<f32>(0.0, tier * 0.33, 0.0));
    let below = length(q + vec3<f32>(0.0, tier * 0.67, 0.0));
    return min(above, below);
}

fn library_field(r: u32, p: vec3<f32>, cell: f32) -> Sample {
    let apothem = library_apothem(r);
    let tier = library_tier(r);
    let own = library_own(r);
    let storey = library_storey(r);
    let rows = library_rows(r);
    let door = library_doorway(r);
    let well = library_well(r);
    let lit = library_lit(r);
    let lamps = library_lamps(r);
    let midnight = library_midnight(r);
    // The library's frame: which gallery, and where in it.
    let hex = hex_cell(r, LIBRARY_GALLERIES, p);
    let storeys = cell_in(r, LIBRARY_TIERS, p);
    var y = storeys.local.y + tier * 0.5;
    // Heights from the nearer floor, below or above.
    if y > tier * 0.5 {
        y -= tier;
    }
    let q = vec3<f32>(hex.local.x, y, hex.local.y);
    let salt = library_salt(r) ^ (bitcast<u32>(storeys.index.y) * 0x9E37u);
    // One gallery's parts (`library::gallery`).
    let flat = hex.local;
    let hn = hex_norm(flat);
    let norm = hn.d;
    // The bookcases: the hexagon's walls, half in each gallery.
    var case_ = (apothem - norm) - max(own * 0.06, cell * 0.6);
    // A doorway through the middle of each wall: this frame's, and the
    // one below's.
    let along = dot(flat, vec2<f32>(-hn.n.y, hn.n.x));
    case_ = max(case_, -min(library_door(along, q.y, apothem, tier, door), library_door(along, q.y + tier, apothem, tier, door)));
    // The floor: a ring round the well, the well open.
    let slab = max(storey * 0.022, cell * 0.6);
    let ring = apothem * well;
    let floor_ = library_rect(vec2<f32>(abs(q.y) - slab, ring - norm));
    // A railing at the well's edge.
    let rail = library_rect(vec2<f32>(
        abs(norm - ring) - max(own * 0.01, cell * 0.6),
        abs(q.y - slab - storey * 0.036) - storey * 0.036,
    ));
    let d = min(min(case_, floor_), rail);
    // The books: one colour a shelf's run, shelf on shelf.
    let shelf = i32(floor(q.y / (tier / rows)));
    let run = i32(floor(along / (own * 0.05)));
    let rr = hash_cell(vec3<i32>(hex.index.x * 64 + run, shelf, hex.index.y), salt);
    let on_case = d >= case_ - 0.5 && norm < apothem;
    var tone = 0.45;
    if on_case {
        tone = 0.35 + 0.65 * rr;
    }
    let unlit = 1.0 - lit;
    var glow = 0.0;
    if on_case && rr > unlit {
        glow = (rr - unlit) * 0.72 / lit;
    }
    // Midnight's books glow; elsewhere the lamplight lies on them.
    if !midnight {
        glow *= 0.25;
    }
    var s = Sample(d, tone, glow);
    // The lamp, a globe floating in the well a third of a tier up.
    if lamps {
        let lamp = library_lamp(q, tier) - min(max(own * 0.05, cell), storey * 0.15);
        if lamp < s.d {
            s = Sample(lamp, 1.0, 1.0);
        }
    }
    return s;
}
