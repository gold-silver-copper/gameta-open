// A tube of strands being copied, in its heating block: the tube's near half
// cut away, its liquid a lattice of places, each holding a short strand where
// its fixed lot is under D(0) (one drawn for every so many of the model's),
// gold where the lot is also under D(1) (made in the last cycle), blue where
// older.

const PC_R: f32 = 0.42;
const PC_TOP: f32 = 1.05;
const PC_LIQ: f32 = 0.75;
const PC_TIP: f32 = -0.75;
const PC_G: f32 = 0.085;

fn pc_tube(p: vec3<f32>) -> f32 {
    // A cylinder over a cone, its walls thin.
    let r = length(p.xz);
    let w = select(PC_R * clamp((p.y - PC_TIP) / (0.0 - PC_TIP), 0.0, 1.0), PC_R, p.y > 0.0);
    return max(max(abs(r - w) * 0.85 - 0.02, p.y - PC_TOP), PC_TIP - p.y);
}

// A place's fixed lot: its index in the lattice times the golden ratio, the
// fraction kept (the model's side counts the places the same way and sets
// D(0) and D(1) between two lots, so exactly as many fill as it says).
fn pc_lot(cell: vec3<f32>) -> f32 {
    let c = vec3<i32>(cell);
    let i = (c.x + 8) + 16 * ((c.y + 12) + 24 * (c.z + 8));
    return fract(f32(i) * 0.618034);
}

// Whether a cell of the lattice is a place: inside the liquid's back half, by
// whole numbers alone (in half cells) so both sides agree exactly.
fn pc_place(cell: vec3<f32>) -> bool {
    let a = i32(cell.x) * 2 + 1;
    let b = i32(cell.z) * 2 + 1;
    let c = i32(cell.y) * 2 + 1;
    let l = min(8, ((c + 17) * 9) / 16 - 1);
    return b < 0 && c < 17 && c > -17 && l > 0 && a * a + b * b < l * l;
}

fn map_pcr(p: vec3<f32>) -> vec2<f32> {
    var o = U2(p.y + 0.95, 0.0);
    // The heating block round the tube's lower half, cut like the tube.
    let block = max(max(sd_rbox(p - vec3<f32>(0.0, -0.4, 0.0), vec3<f32>(1.3, 0.55, 0.8), 0.04), -(length(p.xz) - PC_R - 0.03)), p.z);
    o = un(o, U2(block, 30.0));
    o = un(o, U2(max(pc_tube(p), p.z), 13.0));
    // The strands in the liquid.
    let r = length(p.xz);
    let w = select(PC_R * clamp((p.y - PC_TIP) / (0.0 - PC_TIP), 0.0, 1.0), PC_R, p.y > 0.0);
    if (r < w - 0.02 && p.y < PC_LIQ && p.z < 0.02) {
        let cell = floor(p / PC_G);
        let mid = (cell + 0.5) * PC_G;
        let lot = pc_lot(cell);
        if (lot < D(0) && pc_place(cell)) {
            let dir = normalize(hash3(cell) - 0.5);
            o = un(o, U2(sd_capsule(p - mid, -dir * 0.03, dir * 0.03, 0.013), select(4.0, 18.0, lot < D(1))));
        }
        let inner = PC_G * 0.5 - max(max(abs(p.x - mid.x), abs(p.y - mid.y)), abs(p.z - mid.z));
        o.x = min(o.x, max(inner, 0.0) + 0.02);
    } else {
        o.x = min(o.x, max(max(r - PC_R, p.y - PC_LIQ), max(p.z - 0.02, PC_TIP - p.y)) + 0.01);
    }
    return o;
}

fn vol_pcr(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> { return vec4<f32>(0.0); }
fn paint_pcr(p: vec3<f32>) -> vec3<f32> { return vec3<f32>(0.0); }
