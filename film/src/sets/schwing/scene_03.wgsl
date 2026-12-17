// Scene 03 (chladni): a square brass plate clamped at its centre, bowed at
// one edge on the beat. Its mode (n,m) comes from V0.param's table; the
// plate's shape is u(x,y) = cos nπx cos mπy − cos mπx cos nπy (x, y in
// 0..1, free edges, the centre a node). Sand lies one grain to a cell:
// as V0.amp goes 0 → 1 the grains leave where |u| is large (they hop
// there while bowed) and gather on the nodal lines u = 0.

const S03_H: f32 = 1.5; // the plate's half size
const S03_Y: f32 = 1.0; // its top face
const S03_G: f32 = 180.0; // grain cells across the plate
const S03_GR: f32 = 0.0055; // a grain's radius

fn s03_mode() -> vec2<f32> {
    var t = array<vec2<f32>, 8>(vec2<f32>(1.0, 2.0), vec2<f32>(2.0, 3.0), vec2<f32>(1.0, 4.0), vec2<f32>(3.0, 4.0), vec2<f32>(2.0, 5.0), vec2<f32>(3.0, 5.0), vec2<f32>(4.0, 5.0), vec2<f32>(5.0, 6.0));
    let k = clamp(i32(round(V0().w)), 0, 7);
    return t[k];
}

// u and its gradient (in plate units 0..1) at q.
fn s03_u(q: vec2<f32>, nm: vec2<f32>) -> vec3<f32> {
    let a = PI * nm.x * q;
    let b = PI * nm.y * q;
    let ca = cos(a);
    let sa = sin(a);
    let cb = cos(b);
    let sb = sin(b);
    let u = ca.x * cb.y - cb.x * ca.y;
    let gx = -PI * nm.x * sa.x * cb.y + PI * nm.y * sb.x * ca.y;
    let gy = -PI * nm.y * ca.x * sb.y + PI * nm.x * cb.x * sa.y;
    return vec3<f32>(u, gx, gy);
}

// The bow's stroke along its length: down-bow, up-bow, one a beat.
fn s03_bow() -> f32 { return sin(PI * B); }

fn s03_sand(p: vec3<f32>) -> f32 {
    let cell = 2.0 * S03_H / S03_G;
    let g = (p.xz + S03_H) / cell;
    let id = floor(g);
    let f = g - id - 0.5;
    let q = (id + 0.5) / S03_G; // the cell's centre in 0..1
    let h0 = hash(vec3<f32>(id, 1.0));
    let h1 = hash(vec3<f32>(id, 2.0));
    let h2 = hash(vec3<f32>(id, 3.0));
    let amp = clamp(V0().y, 0.0, 1.0);
    let ug = s03_u(q, s03_mode());
    let gl = max(length(ug.yz), 1e-3);
    let dn = abs(ug.x) / gl; // the distance to the nearest nodal line
    // where the grain may be: everywhere at first, then near the lines
    let w = 0.011;
    let near = exp(-dn * dn / (w * w));
    let keep = mix(0.5, min(near * 1.15, 0.97), amp);
    if (h0 > keep) { return cell * 0.6; }
    // and within its cell it leans toward the line
    var off = vec2<f32>(h1, h2) - 0.5;
    off *= 0.5;
    let dir = -sign(ug.x) * ug.yz / gl;
    off += dir * min(dn * S03_G, 0.25) * amp;
    // grains still on the moving plate hop while it is bowed
    let umax = 2.0;
    let hop = abs(ug.x) / umax * (1.0 - amp * 0.7) * abs(s03_bow());
    let lift = S03_GR * 3.0 * hop * abs(sin(TAU * (T * 6.0 + h1)));
    let gp = vec3<f32>((f - off) * cell, p.y - S03_Y - S03_GR - lift);
    let d = length(gp) - S03_GR * (0.8 + 0.4 * h2);
    return min(d, cell * 0.6);
}

fn map_03(p: vec3<f32>) -> vec2<f32> {
    // the floor and the clamp's cast iron stand
    var res = U2(p.y + 10.0, 2.0);
    res = un(res, U2(sd_cyl(p - vec3<f32>(0.0, 0.04, 0.0), 0.45, 0.04), 6.0));
    res = un(res, U2(sd_cyl(p - vec3<f32>(0.0, 0.5, 0.0), 0.06, 0.5), 6.0));
    // the bow, at the +x edge, z = 0.7, moving along its length
    let bs = s03_bow() * 0.45;
    let bc = vec3<f32>(S03_H + 0.025, S03_Y - 0.1, 0.7);
    let ax = normalize(vec3<f32>(0.18, 1.0, 0.12));
    let bq = p - bc - ax * bs;
    let bowb = sd_capsule(bq, -ax * 1.3, ax * 1.3, 0.12);
    if (bowb < res.x) {
        // the stick (pernambuco, here dark red) bowed away from the hair
        let s = dot(bq, ax);
        let side = normalize(cross(ax, vec3<f32>(0.0, 0.0, 1.0)));
        let arch = 0.07 + 0.02 * (1.0 - (s / 1.2) * (s / 1.2));
        let stick = sd_capsule(bq - side * arch, -ax * 1.2, ax * 1.2, 0.012);
        let hair = sd_capsule(bq - side * 0.008, -ax * 1.15, ax * 1.15, 0.006);
        let frog = sd_box(bq + ax * 1.12 - side * 0.04, vec3<f32>(0.03, 0.06, 0.03));
        let tip = sd_sphere(bq - ax * 1.2 - side * 0.06, 0.025);
        res = un(res, U2(min(stick, tip), 3.0));
        res = un(res, U2(hair, 4.0));
        res = un(res, U2(frog, 2.0));
    }
    let bound = sd_box(p - vec3<f32>(0.0, S03_Y - 0.0, 0.0), vec3<f32>(S03_H + 0.01, 0.08, S03_H + 0.01));
    if (bound > res.x) { return res; }
    // the plate and the nut that clamps it
    // (its face blackened, so the sand shows; brass at the edges)
    res = un(res, U2(sd_box(p - vec3<f32>(0.0, S03_Y - 0.017, 0.0), vec3<f32>(S03_H, 0.015, S03_H)), 1.0));
    res = un(res, U2(sd_box(p - vec3<f32>(0.0, S03_Y - 0.002, 0.0), vec3<f32>(S03_H - 0.012, 0.002, S03_H - 0.012)), 2.0));
    res = un(res, U2(sd_cyl(p - vec3<f32>(0.0, S03_Y + 0.02, 0.0), 0.09, 0.02), 7.0));
    // the sand, in a thin slab on the plate
    let sy = p.y - S03_Y;
    if (sy < S03_GR * 6.0 && sy > -0.01 && max(abs(p.x), abs(p.z)) < S03_H - 0.005 && length(p.xz) > 0.1) {
        res = un(res, U2(s03_sand(p), 4.0));
    }
    return res;
}

fn look_03() -> Look {
    let x = clamp(T / max(LEN, 1.0), 0.0, 1.0);
    var l: Look;
    if (x < 0.5) {
        // straight down (a hair off, so the camera's up is defined)
        let k = x * 2.0;
        l = look_default(vec3<f32>(0.15, 6.6 - k * 0.8, 0.3), vec3<f32>(0.15, S03_Y, 0.0));
        l.fov = 0.82;
        l.key = normalize(vec3<f32>(-0.4, 0.9, 0.3));
    } else {
        // low and raking, the light grazing so each line throws shadow
        let k = (x - 0.5) * 2.0;
        let a = 2.4 + k * 0.5;
        l = look_default(vec3<f32>(2.7 * cos(a), S03_Y + 0.32, 2.7 * sin(a)), vec3<f32>(0.0, S03_Y - 0.1, 0.0));
        l.fov = 0.85;
        l.key = normalize(vec3<f32>(0.8, 0.22, -0.4));
    }
    l.top = vec3<f32>(0.035, 0.035, 0.04);
    l.bottom = vec3<f32>(0.004);
    l.key_col = vec3<f32>(0.8, 0.76, 0.68);
    return l;
}

fn vol_03(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> {
    return vec4<f32>(0.0);
}
