// The latest children of one pair of parents, the parents larger in front.
// D(1) 0, a trait on the X: each child a figure, a daughter in a dress, a son
// in trousers (FM_COLS × FM_ROWS, D(16 + i): −1 none, 0 daughter plain, 1
// daughter carrying, 2 daughter showing, 3 son plain, 4 son showing): plain
// grey, carrying pink, showing red; the mother carrying, the father plain or
// showing (D(2) 1). D(1) 1, blood types: each child one of its red cells
// (AB_COLS × AB_ROWS, D(16 + i): −1 none, 0 A, 1 B, 2 both, 3 neither) with A
// antigens (blue spikes), B antigens (gold knobs), both or neither on it; the
// mother's cell carrying A, the father's B.

const FM_COLS: f32 = 10.0;
const FM_ROWS: f32 = 8.0;
const FM_GAP: f32 = 0.3;
const AB_COLS: f32 = 12.0;
const AB_ROWS: f32 = 10.0;
const AB_GAP: f32 = 0.26;

fn fm_figure(q: vec3<f32>, daughter: bool) -> f32 {
    var d = sd_sphere(q - vec3<f32>(0.0, 0.27, 0.0), 0.045);
    if (daughter) {
        let skirt = max(length(q.xz) - (0.02 + 0.35 * (0.2 - clamp(q.y, 0.0, 0.2))), abs(q.y - 0.1) - 0.1);
        d = min(d, skirt * 0.8);
    } else {
        d = min(d, sd_capsule(q, vec3<f32>(0.0, 0.1, 0.0), vec3<f32>(0.0, 0.2, 0.0), 0.04));
        d = min(d, sd_capsule(vec3<f32>(abs(q.x), q.y, q.z), vec3<f32>(0.02, 0.0, 0.0), vec3<f32>(0.02, 0.1, 0.0), 0.02));
    }
    return d;
}

fn fm_kind_mat(kind: f32) -> f32 {
    let showing = kind > 1.5 && kind < 2.5 || kind > 3.5;
    let carrying = kind > 0.5 && kind < 1.5;
    return select(select(13.0, 3.0, carrying), 5.0, showing);
}

fn fm_cell(q: vec3<f32>, kind: f32) -> vec2<f32> {
    // A red cell lying flat: a ring round a thinner middle.
    var d = smin(sd_torus(q - vec3<f32>(0.0, 0.04, 0.0), 0.065, 0.035), sd_cyl(q - vec3<f32>(0.0, 0.04, 0.0), 0.07, 0.015), 0.02);
    var o = U2(d, 20.0);
    let a = kind < 0.5 || (kind > 1.5 && kind < 2.5);
    let b = (kind > 0.5 && kind < 1.5) || (kind > 1.5 && kind < 2.5);
    let ang = atan2(q.z, q.x);
    let k = round(ang / (TAU / 8.0));
    let ka = k * (TAU / 8.0);
    let dir = vec3<f32>(cos(ka), 0.0, sin(ka));
    let rim = vec3<f32>(0.0, 0.07, 0.0) + dir * 0.06;
    let even = i32(k + 8.0) % 2 == 0;
    if (a && (even || !b)) {
        o = un(o, U2(sd_capsule(q, rim, rim + vec3<f32>(0.0, 0.04, 0.0) + dir * 0.02, 0.008), 4.0));
    }
    if (b && (!even || !a)) {
        o = un(o, U2(sd_sphere(q - rim - vec3<f32>(0.0, 0.015, 0.0), 0.016), 2.0));
    }
    return o;
}

fn map_family(p: vec3<f32>) -> vec2<f32> {
    var o = U2(p.y, 0.0);
    let blood = D(1) > 0.5;
    let cols = select(FM_COLS, AB_COLS, blood);
    let rows = select(FM_ROWS, AB_ROWS, blood);
    let gap = select(FM_GAP, AB_GAP, blood);
    // The parents in front.
    let front = (rows * 0.5 + 0.9) * gap;
    for (var s = 0; s < 2; s++) {
        let c = vec3<f32>(select(0.35, -0.35, s == 0), 0.0, front);
        let q = (p - c) / 1.8;
        if (blood) {
            var m = fm_cell(q, select(1.0, 0.0, s == 0));
            m.x *= 1.8;
            o = un(o, m);
        } else {
            let mat = select(select(13.0, 5.0, D(2) > 0.5), 3.0, s == 0);
            o = un(o, U2(fm_figure(q, s == 0) * 1.8, mat));
        }
    }
    if (p.y > 0.4) { return un(o, U2(p.y - 0.35, 0.0)); }
    let half = vec2<f32>((cols - 1.0) * 0.5, (rows - 1.0) * 0.5);
    let c = clamp(round(p.xz / gap + half), vec2<f32>(0.0), vec2<f32>(cols - 1.0, rows - 1.0));
    let kind = D(16 + i32(c.y * cols + c.x));
    if (kind > -0.5) {
        let q = p - vec3<f32>((c.x - half.x) * gap, 0.0, (c.y - half.y) * gap);
        if (blood) {
            o = un(o, fm_cell(q, kind));
        } else {
            o = un(o, U2(fm_figure(q, kind < 2.5), fm_kind_mat(kind)));
        }
    }
    let inner = abs(p.xz / gap + half - c);
    let edge = (0.5 - max(inner.x, inner.y)) * gap;
    if (abs(p.x) < half.x * gap + gap * 0.5 && abs(p.z) < half.y * gap + gap * 0.5) {
        o.x = min(o.x, max(edge, 0.0) + 0.02);
    }
    return o;
}

fn vol_family(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> { return vec4<f32>(0.0); }
fn paint_family(p: vec3<f32>) -> vec3<f32> { return vec3<f32>(0.0); }
