// Frozen Wave's field (`frozen_wave.rs`): rows on rows of breaking waves,
// frozen.

// A wave's curl along its run (`curl_of`): the middle and radius of its
// arc, and the arc's start and span.
struct FrozenWaveCurl {
    centre: vec2<f32>,
    radius: f32,
    start: f32,
    span: f32,
}

// `curl_of`, `peel_at` how far along the run in its wave's period. The
// barrel sits on the trough: its back runs down round the bottom of its arc
// and meets the trough's top level, so its inside rises from the trough as
// a face to ride, steepens to a wall and curls over as the lip; the bigger
// the barrel as it peels, the higher its middle.
fn frozen_wave_curl(peel_at: f32, size: f32, phase: f32, r: u32) -> FrozenWaveCurl {
    let peel = 0.5 + 0.5 * sin(peel_at / (size * frozen_wave_peel(r)) + phase);
    let radius = size * frozen_wave_bore(r) * (0.65 + 0.35 * peel);
    let centre = vec2<f32>(0.0, radius - size * (FROZEN_WAVE_TROUGH + frozen_wave_thick(r)));
    let back = 270.0 * (PI / 180.0);
    let span = (90.0 + 160.0 * peel) * (PI / 180.0);
    return FrozenWaveCurl(centre, radius, back - span, span);
}

// The trough's top under the barrels' middles, as a share of the swell:
// low enough that the biggest barrel keeps short of the cell's top.
const FROZEN_WAVE_TROUGH: f32 = 0.27;

// One barrel (`barrel`): the bound, the paint, and how near the lip. The
// spray's slot along the run is `slot_index`, and `zz` the point in it.
fn frozen_wave_barrel(
    q0: vec2<f32>,
    peel_at: f32,
    slot_index: i32,
    zz: f32,
    size: f32,
    cell: f32,
    roll: vec3<f32>,
    r: u32,
) -> vec3<f32> {
    let least = cell * 0.6;
    // The elements' shares of the swell, as authored to its grown size.
    let fine = frozen_wave_fine(r);
    // The lip thrown one way or the other; the barrel breathing along its
    // run, rising as it grows, and its mouth turning.
    var q = q0;
    if roll.x >= 0.5 {
        q.x = -q.x;
    }
    let phase = roll.y * TAU;
    let c = frozen_wave_curl(peel_at, size, phase, r);
    let centre = c.centre;
    let radius = c.radius;
    let start = c.start;
    let a = arc(q - centre, radius, start, c.span);
    // Thick at its back, thin at the lip.
    let thick = max(size * frozen_wave_thick(r) * (0.35 + 0.65 * a.y), least);
    let curl = a.x - thick;
    // The trough: a sheet the row's barrels rise from, its top
    // `FROZEN_WAVE_TROUGH` under their middles.
    let trough = abs(q.y + size * (FROZEN_WAVE_TROUGH + 0.02 * fine)) - max(size * (0.02 * fine), least);
    // Spray: beads caught along the lip, a few metres off it.
    let slot = size * (0.15 * fine);
    let id = vec3<i32>(slot_index, 0, 0);
    let salt = bitcast<u32>(roll.z);
    let bead_roll = hash_cell(id, salt);
    // Thrown off the lip at its own angle and distance; some slots none.
    let thrown = start + (hash_cell(id, salt ^ 0x7u) - 0.5) * 0.7;
    let out = vec2<f32>(cos(thrown), sin(thrown));
    let bead_at = centre + out * (radius + size * ((0.02 + 0.08 * hash_cell(id, salt ^ 0x9u)) * fine));
    // The next slot's bead is beyond the slot's ends, and keeps to the
    // middle of its slot.
    let bead_most = max(size * (0.012 * fine) * 1.6, least);
    let next = slot - abs(zz) - bead_most;
    var bead = next;
    if bead_roll < 0.6 {
        let br = max(size * (0.012 * fine) * (0.6 + bead_roll), least);
        bead = min(length(vec3<f32>(q.x - bead_at.x, q.y - bead_at.y, zz)) - br, next);
    }
    let d = min(min(curl, trough), bead);
    // Paint: the lip light, the back deep.
    var tone = 0.7;
    if d == curl {
        tone = 0.95 - 0.45 * a.y;
    }
    var near_lip = max(1.0 - a.y * 4.0, 0.0);
    if d == bead {
        near_lip = 1.0;
    }
    // The peeling leans the field along the run: its bound shrinks by the
    // most it leans.
    return vec3<f32>(d * 0.8, tone, near_lip);
}

fn frozen_wave_field(r: u32, p: vec3<f32>, cell: f32) -> Sample {
    let size = frozen_wave_size(r);
    let salt = frozen_wave_salt(r);
    let lit = frozen_wave_lit(r);
    // The swell's cell: rows a swell high, each row's waves running along
    // `z` or along `x` (its own roll).
    let c = cell_in(r, FROZEN_WAVE_SWELLS, p);
    let slots = cell_in(r, FROZEN_WAVE_SLOTS, p);
    let row = c.index.y;
    let across_z = hash_cell(vec3<i32>(0, row, 0), salt ^ 0x50u) < 0.5;
    var column: i32;
    var q: vec2<f32>;
    var peel_at: f32;
    var slot_index: i32;
    var zz: f32;
    if across_z {
        column = c.index.z;
        q = vec2<f32>(c.local.z, c.local.y);
        peel_at = frozen_wave_peel_at(r).x + p.x;
        slot_index = slots.index.x;
        zz = slots.local.x;
    } else {
        column = c.index.x;
        q = vec2<f32>(c.local.x, c.local.y);
        peel_at = frozen_wave_peel_at(r).y + p.z;
        slot_index = slots.index.z;
        zz = slots.local.z;
    }
    let id = vec3<i32>(column, row, 0);
    let roll = vec3<f32>(hash_cell(id, salt ^ 0x1u), hash_cell(id, salt ^ 0x2u), hash_cell(id, salt ^ 0x3u));
    let b = frozen_wave_barrel(q, peel_at, slot_index, zz, size, cell, roll, r);
    // Every other barrel is beyond the cell's faces, and keeps a little
    // short of them; the trough goes on through them, the same sheet.
    let faces = min(size * 0.5 - abs(q.x), size * 0.5 - abs(q.y));
    let d = min(b.x, faces + size * 0.03);
    var glow = 0.0;
    if lit {
        glow = b.z * 0.7;
    }
    return glowing(sample_new(d, b.y), glow);
}
