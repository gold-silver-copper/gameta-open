// Haemoglobin molecules on a grid (D(0) of them), each of kind D(8 + slot):
// 0..4 tense with that many oxygens, 5..9 relaxed with kind - 5. Four
// subunits round the middle, a haem in each; tense compact, relaxed with its
// upper pair turned and spread; a haem glows while it holds oxygen.

const HB_COLS: f32 = 20.0;
const HB_ROWS: f32 = 10.0;
const HB_GAP: f32 = 0.3;

fn hb_molecule(q0: vec3<f32>, kind: f32, seed: f32) -> vec2<f32> {
    let relaxed = kind > 4.5;
    let bound = select(kind, kind - 5.0, relaxed);
    let r0 = rot2(seed * TAU);
    let q = vec3<f32>((r0 * q0.xz).x, q0.y, (r0 * q0.xz).y);
    var body = 1e3;
    var haem = U2(1e3, 21.0);
    let spread = select(0.068, 0.08, relaxed);
    let turn = select(0.0, 0.26, relaxed);
    for (var i = 0; i < 4; i++) {
        let upper = i >= 2;
        let a = f32(i) * 1.5708 + 0.785 + select(0.0, turn, upper);
        let y = select(-0.035, 0.035, upper);
        let c = vec3<f32>(cos(a) * spread, y, sin(a) * spread);
        body = smin(body, sd_sphere(q - c, 0.062), 0.025);
        let h = c + vec3<f32>(cos(a), 0.0, sin(a)) * 0.05 + vec3<f32>(0.0, select(-0.02, 0.02, upper), 0.0);
        let lit = f32(i) < bound;
        haem = un(haem, U2(sd_sphere(q - h, 0.022), select(21.0, 18.0, lit)));
    }
    return un(U2(body, select(19.0, 20.0, relaxed)), haem);
}

fn map_haemoglobin(p: vec3<f32>) -> vec2<f32> {
    var o = U2(p.y + 0.16, 0.0);
    let half = vec2<f32>((HB_COLS - 1.0) * 0.5, (HB_ROWS - 1.0) * 0.5);
    let c = clamp(round(p.xz / HB_GAP + half), vec2<f32>(0.0), vec2<f32>(HB_COLS - 1.0, HB_ROWS - 1.0));
    let slot = c.y * HB_COLS + c.x;
    if (p.y < 0.2 && slot < D(0)) {
        let centre = vec3<f32>((c.x - half.x) * HB_GAP, 0.0, (c.y - half.y) * HB_GAP);
        // No nearer than this cell's edge plus the room each molecule leaves in its cell.
        let inner = abs(p.xz / HB_GAP + half - c);
        let edge = (0.5 - max(inner.x, inner.y)) * HB_GAP;
        let grid = sd_box(p, vec3<f32>(half.x * HB_GAP + 0.15, 0.2, half.y * HB_GAP + 0.15));
        var m = hb_molecule(p - centre, D(8 + i32(slot)), hash(vec3<f32>(c, 2.0)));
        if (grid < 0.0) { m.x = min(m.x, max(edge, 0.0) + 0.01); }
        o = un(o, m);
    } else if (p.y >= 0.2) {
        o = un(o, U2(p.y - 0.15, 0.0));
    }
    return o;
}

fn vol_haemoglobin(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> { return vec4<f32>(0.0); }
fn paint_haemoglobin(p: vec3<f32>) -> vec3<f32> { return vec3<f32>(0.0); }
