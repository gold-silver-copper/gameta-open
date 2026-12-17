// A pathway of two enzymes in one cell, S to X to P: the first enzyme's crowd on
// the left, the second's on the right (PW_COLS × PW_ROWS each, the enzyme
// scene's own fold at PW_SIZE). The first: D(16 + k) 0 free, 1 holding S (the
// blue ball), 2 held by P in the same site (the red knob). The second:
// D(16 + 64 + k) 0 free, 1 holding X (gold, a green ball in its site). D(0) and
// D(1) how many of each. Above them the three molecules mixed as in a cell,
// each place of a lattice holding S, X, P or nothing by its fixed lot against
// D(2), D(3), D(4) (each µM over 100, times PW_FILL).

const PW_COLS: f32 = 10.0;
const PW_ROWS: f32 = 6.0;
const PW_GAP: f32 = 0.32;
const PW_SIZE: f32 = 0.5;
const PW_AT: f32 = 1.75;
const PW_FILL: f32 = 0.12;
const PW_LO: vec3<f32> = vec3<f32>(-3.4, 0.28, -0.95);
const PW_HI: vec3<f32> = vec3<f32>(3.4, 0.82, 0.95);
const PW_MOL: f32 = 0.15;

fn pw_pool(p: vec3<f32>, second: bool) -> vec2<f32> {
    let half = vec2<f32>((PW_COLS - 1.0) * 0.5, (PW_ROWS - 1.0) * 0.5);
    let c = vec2<f32>(clamp(round(p.x / PW_GAP + half.x), 0.0, PW_COLS - 1.0),
                      clamp(round(p.z / PW_GAP + half.y), 0.0, PW_ROWS - 1.0));
    let slot = c.y * PW_COLS + c.x;
    let n = select(D(0), D(1), second);
    var o = U2(1e3, 0.0);
    if (slot < n) {
        let q = (p - vec3<f32>((c.x - half.x) * PW_GAP, 0.0, (c.y - half.y) * PW_GAP)) / PW_SIZE;
        let state = D(16 + select(0, 64, second) + i32(slot));
        let seed = hash(vec3<f32>(c, select(1.0, 2.0, second)));
        if (second) {
            o = enzyme(q, 0.0, seed);
            if (state > 0.5) {
                o.y = 2.0;
                o = un(o, U2(sd_sphere(q - vec3<f32>(0.0, 0.17, 0.0), 0.066), 9.0));
            }
        } else {
            o = enzyme(q, state, seed);
        }
        o.x *= PW_SIZE;
    }
    let inner = abs(p.xz / PW_GAP + half - c);
    let edge = (0.5 - max(inner.x, inner.y)) * PW_GAP;
    if (abs(p.x) < (half.x + 0.5) * PW_GAP && abs(p.z) < (half.y + 0.5) * PW_GAP) {
        o.x = min(o.x, max(edge, 0.0) + 0.02);
    } else {
        o.x = min(o.x, sd_box(vec3<f32>(p.x, 0.0, p.z), vec3<f32>((half.x + 0.5) * PW_GAP, 1.0, (half.y + 0.5) * PW_GAP)) + 0.02);
    }
    return o;
}

fn map_pathway(p: vec3<f32>) -> vec2<f32> {
    var o = U2(p.y + 0.14, 0.0);
    if (p.y < 0.2) {
        o = un(o, pw_pool(p - vec3<f32>(select(PW_AT, -PW_AT, p.x < 0.0), 0.0, 0.0), p.x > 0.0));
    } else {
        o.x = min(o.x, p.y - 0.18);
    }
    let outside = sd_box(p - (PW_LO + PW_HI) * 0.5, (PW_HI - PW_LO) * 0.5);
    if (outside > 0.05) { return un(o, U2(outside, 0.0)); }
    let cell = floor((p - PW_LO) / PW_MOL);
    let mid = PW_LO + (cell + 0.5) * PW_MOL + (hash3(cell) - 0.5) * 0.04;
    let lot = hash(cell + vec3<f32>(9.0, 2.0, 4.0));
    let s = D(2) * PW_FILL;
    let x = s + D(3) * PW_FILL;
    let pp = x + D(4) * PW_FILL;
    var m = U2(max(PW_MOL * 0.5 - max(max(abs(p.x - PW_LO.x - (cell.x + 0.5) * PW_MOL), abs(p.y - PW_LO.y - (cell.y + 0.5) * PW_MOL)), abs(p.z - PW_LO.z - (cell.z + 0.5) * PW_MOL)), 0.0) + 0.03, 0.0);
    if (outside < 0.0) {
        if (lot < s) {
            m = un(m, U2(sd_sphere(p - mid, 0.036), 4.0));
        } else if (lot < x) {
            m = un(m, U2(sd_sphere(p - mid, 0.036), 9.0));
        } else if (lot < pp) {
            m = un(m, U2(sd_rbox(p - mid, vec3<f32>(0.033), 0.014), 5.0));
        }
    }
    return un(o, m);
}

fn vol_pathway(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> { return vec4<f32>(0.0); }
fn paint_pathway(p: vec3<f32>) -> vec3<f32> { return vec3<f32>(0.0); }
