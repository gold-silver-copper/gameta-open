// The kidney's tubule just past the filter, cut open lengthwise (its near half
// away): a wall of cells round the lumen, the glucose carriers on the cells'
// lumen face (TB_COLS × TB_ROWS), the capillary behind that takes back what
// they carry. D(16 + k) 1 where carrier k is busy (gold, a glucose in it),
// 0 free (violet). Glucose in the lumen as dense as the plasma's D(0) (its
// mg/dL over 600) where the filtrate enters on the left, thinning toward the
// urine on the right as the share carried back D(2) says (taken evenly along
// the length: a drawing choice); glucose on its way to the capillary as dense
// as the amount carried back, D(4) (mg/min over 600).

const TB_L: f32 = 2.2;
const TB_R: f32 = 0.36;
const TB_COLS: f32 = 14.0;
const TB_ROWS: f32 = 4.0;
const TB_CAP: vec2<f32> = vec2<f32>(-0.05, -0.85);

fn map_tubule(p: vec3<f32>) -> vec2<f32> {
    var o = U2(p.y + 0.6, 0.0);
    // The wall: cells between TB_R − 0.06 and TB_R + 0.08, the near half cut away, a
    // groove between neighbouring cells.
    let r = length(p.yz);
    let phi = atan2(p.y, -p.z);
    let cx = abs(fract((p.x + TB_L) / 0.31) - 0.5) * 0.31;
    let ca = abs(fract(phi / 0.39 + 0.5) - 0.5) * 0.39 * r;
    let groove = 0.012 - min(cx, ca);
    let wall = max(max(abs(r - TB_R - 0.01) - 0.07, abs(p.x) - TB_L), p.z);
    o = un(o, U2(max(wall, groove), 6.0));
    // The carriers on the lumen face.
    let row = clamp(round((phi + 1.1) / (2.2 / (TB_ROWS - 1.0))), 0.0, TB_ROWS - 1.0);
    let col = clamp(floor((p.x + TB_L) / (2.0 * TB_L) * TB_COLS), 0.0, TB_COLS - 1.0);
    let a = -1.1 + row * (2.2 / (TB_ROWS - 1.0));
    let x = -TB_L + (col + 0.5) * (2.0 * TB_L / TB_COLS);
    let dir = vec3<f32>(0.0, sin(a), -cos(a));
    let c = vec3<f32>(x, 0.0, 0.0) + dir * (TB_R - 0.07);
    let busy = D(16 + i32(row * TB_COLS + col)) > 0.5;
    o = un(o, U2(sd_capsule(p, c - dir * 0.03, c + dir * 0.05, 0.045), select(11.0, 2.0, busy)));
    if (busy) {
        o = un(o, U2(sd_sphere(p - c + dir * 0.06, 0.03), 4.0));
    }
    // Glucose in the lumen.
    if (r < TB_R - 0.08 && abs(p.x) < TB_L && p.z < 0.06) {
        let g = 0.1;
        let cell = floor(p / g);
        let mid = (cell + 0.5) * g + (hash3(cell) - 0.5) * 0.04;
        let t = (mid.x + TB_L) / (2.0 * TB_L);
        let dense = D(0) * (1.0 - D(2) * t) * 0.8;
        if (hash(cell + vec3<f32>(4.0, 1.0, 7.0)) < dense && length(mid.yz) < TB_R - 0.12 && mid.z < 0.0) {
            o = un(o, U2(sd_sphere(p - mid, 0.022), 4.0));
        }
        let inner = g * 0.5 - max(max(abs(p.x - (cell.x + 0.5) * g), abs(p.y - (cell.y + 0.5) * g)), abs(p.z - (cell.z + 0.5) * g));
        o.x = min(o.x, max(inner, 0.0) + 0.02);
    } else {
        o.x = min(o.x, max(max(r - TB_R + 0.08, abs(p.x) - TB_L), p.z - 0.06) + 0.01);
    }
    // The capillary behind, and the glucose between on its way there.
    let q = vec2<f32>(p.y, p.z) - TB_CAP;
    o = un(o, U2(max(length(q) - 0.2, abs(p.x) - TB_L - 0.2), 20.0));
    let gap = vec2<f32>(p.y, p.z) - vec2<f32>(-0.02, -0.6);
    if (length(gap) < 0.1 && abs(p.x) < TB_L) {
        let g = 0.09;
        let k = floor(p.x / g);
        let mid = vec3<f32>((k + 0.5) * g, -0.02 + (hash(vec3<f32>(k, 3.0, 1.0)) - 0.5) * 0.08, -0.6);
        if (hash(vec3<f32>(k, 8.0, 2.0)) < D(4) * 1.4) {
            o = un(o, U2(sd_sphere(p - mid, 0.02), 4.0));
        }
        o.x = min(o.x, 0.03);
    } else {
        o.x = min(o.x, max(length(gap) - 0.1, abs(p.x) - TB_L) + 0.01);
    }
    return o;
}

fn vol_tubule(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> { return vec4<f32>(0.0); }
fn paint_tubule(p: vec3<f32>) -> vec3<f32> { return vec3<f32>(0.0); }
