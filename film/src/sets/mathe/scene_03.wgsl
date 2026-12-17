// Scene 03 (euler): (1 + i pi/n)^n walks to -1 (sim/s03.rs). The polygon
// of n equal multiplications hugs the unit circle closer each beat and its
// end lands on -1, its trail behind it; then the plane unfolds into 3D, each
// vertex lifted by its share of the way, and the polygon is a stair round
// the helix e^(i theta), whose shadows are cosine and sine. Last, + 1: an
// arrow from -1 home to 0.
// data: n, vertices, unfold, plus, frame (cx, cy, half height) at 4..7; vertices
// (x, y, s) from 16; the end's trail (x, y) x 128 from 256.

const M03_DS: f32 = 0.7;

fn map_03(p: vec3<f32>) -> vec2<f32> {
    return U2(1e4, 2.0);
}

fn m03_ease(a: f32, b: f32, x: f32) -> f32 { return smoothstep(a, b, x); }

fn look_03() -> Look {
    let un = D(2);
    let plus = D(3);
    // flat: frame the polygon and the circle head on
    let cxy = vec2<f32>(D(4), D(5));
    let hh = max(D(6), 0.8);
    let flat_at = vec3<f32>(cxy, 0.0);
    let flat_eye = vec3<f32>(cxy, hh / 0.45);
    // unfolded: round to the side, looking along the helix
    let pl = smoothstep(0.0, 1.0, plus);
    let az = mix(1.12, 0.3, pl) + 0.06 * sin(T * 0.25);
    let el = mix(0.3, 0.13, pl);
    let at3 = mix(vec3<f32>(0.0, 0.0, -3.6), vec3<f32>(-0.45, 0.0, -1.7), pl);
    let dist = mix(9.6, 6.4, pl);
    let eye3 = at3 + dist * vec3<f32>(sin(az) * cos(el), sin(el), cos(az) * cos(el));
    let s = m03_ease(0.0, 1.0, un);
    var l = look_default(mix(flat_eye, eye3, s), mix(flat_at, at3, s));
    l.fov = 1.0;
    l.top = vec3<f32>(0.010, 0.010, 0.020);
    l.bottom = vec3<f32>(0.001, 0.001, 0.003);
    l.key_col = vec3<f32>(0.0);
    return l;
}

// The nearest the ray comes to segment ab: distance, and how far along the ray.
fn m03_seg(ro: vec3<f32>, rd: vec3<f32>, a: vec3<f32>, b: vec3<f32>) -> vec2<f32> {
    let ba = b - a;
    let oa = ro - a;
    let d = dot(rd, ba);
    let bb = max(dot(ba, ba), 1e-8);
    let e = dot(rd, oa);
    let f = dot(ba, oa);
    let den = max(bb - d * d, 1e-8);
    let s = clamp((f - e * d) / den, 0.0, 1.0);
    let t = max(s * d - e, 0.0);
    return vec2<f32>(length(oa + rd * t - ba * s), t);
}

var<private> M03_PX: f32;

// The glow of a line `w` pixels wide.
fn m03_line(h: vec2<f32>, w: f32) -> f32 {
    let pw = max(h.y, 0.01) * M03_PX;
    let x = h.x / (pw * w);
    return exp(-x * x) + 0.012 / (x * x * 0.08 + 1.0);
}

// How many line widths the ray passes from a piece, and the glow at that.
fn m03_x(h: vec2<f32>, w: f32) -> f32 {
    return h.x / (max(h.y, 0.01) * M03_PX * w);
}
fn m03_glow(x: f32) -> f32 {
    return exp(-x * x) + 0.012 / (x * x * 0.08 + 1.0);
}

// A helix point: e^(i theta), lifted by theta.
fn m03_helix(th: f32, ds: f32) -> vec3<f32> {
    return vec3<f32>(cos(th), sin(th), -ds * th);
}

fn vol_03(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> {
    let l = look_03();
    M03_PX = tan(l.fov * 0.5) * 2.0 / u.res.y;
    let un = D(2);
    let plus = D(3);
    let ds = M03_DS * un;
    let k = T / max(LEN, 1.0);
    var c = vec3<f32>(0.0);
    let steel = vec3<f32>(0.4, 0.52, 0.8);
    let gold = vec3<f32>(1.0, 0.72, 0.34);
    let cyan = vec3<f32>(0.4, 0.85, 1.0);

    // the axes: real, imaginary, and (unfolded) the angle
    c += steel * 0.25 * m03_line(m03_seg(ro, rd, vec3<f32>(-2.8, 0.0, 0.0), vec3<f32>(2.2, 0.0, 0.0)), 0.8);
    c += steel * 0.25 * m03_line(m03_seg(ro, rd, vec3<f32>(0.0, -1.8, 0.0), vec3<f32>(0.0, 3.6, 0.0)), 0.8);
    if (un > 0.0) {
        c += steel * 0.3 * un * m03_line(m03_seg(ro, rd, vec3<f32>(0.0), vec3<f32>(0.0, 0.0, -M03_DS * 13.0)), 0.8);
    }
    // Each curve glows once, by the nearest of its pieces (no beads at
    // the joints).
    // the unit circle, drawn in the first second
    let draw = m03_ease(0.0, 0.08, k);
    var xc = 1e4;
    for (var i = 0; i < 64; i++) {
        let a0 = f32(i) / 64.0 * TAU;
        if (a0 > draw * TAU) { break; }
        let a1 = f32(i + 1) / 64.0 * TAU;
        xc = min(xc, m03_x(m03_seg(ro, rd, vec3<f32>(cos(a0), sin(a0), 0.0), vec3<f32>(cos(a1), sin(a1), 0.0)), 1.0));
    }
    c += steel * 0.5 * m03_glow(xc);
    // the helix e^(i theta), theta 0..4 pi, and its shadows: the cosine on
    // the floor, the sine on the wall
    if (un > 0.01) {
        let pl = smoothstep(0.0, 1.0, plus);
        var xh = 1e4;
        var xh1 = 1e4;
        var xf = 1e4;
        var xw = 1e4;
        for (var i = 0; i < 96; i++) {
            let a0 = f32(i) / 96.0 * 2.0 * TAU;
            let a1 = f32(i + 1) / 96.0 * 2.0 * TAU;
            // grows out along the axis as it unfolds
            if (a0 > un * 2.0 * TAU) { break; }
            let xx = m03_x(m03_seg(ro, rd, m03_helix(a0, ds), m03_helix(a1, ds)), 1.3);
            // the first half turn is where the polygon climbs
            if (a0 < PI - 0.01) { xh1 = min(xh1, xx); } else { xh = min(xh, xx); }
            xf = min(xf, m03_x(m03_seg(ro, rd, vec3<f32>(cos(a0), -1.5, -ds * a0), vec3<f32>(cos(a1), -1.5, -ds * a1)), 1.0));
            xw = min(xw, m03_x(m03_seg(ro, rd, vec3<f32>(-1.5, sin(a0), -ds * a0), vec3<f32>(-1.5, sin(a1), -ds * a1)), 1.0));
        }
        c += cyan * un * (0.85 * m03_glow(xh) + 0.4 * m03_glow(xh1));
        let sh = un * (0.4 - 0.28 * pl);
        c += vec3<f32>(0.55, 0.45, 1.0) * sh * m03_glow(xf);
        c += vec3<f32>(0.3, 0.75, 0.6) * sh * m03_glow(xw);
        // the floor's and the wall's own lines
        c += steel * 0.12 * sh * 2.5 * m03_line(m03_seg(ro, rd, vec3<f32>(0.0, -1.5, 0.0), vec3<f32>(0.0, -1.5, -M03_DS * 13.0)), 0.8);
        c += steel * 0.12 * sh * 2.5 * m03_line(m03_seg(ro, rd, vec3<f32>(-1.5, 0.0, 0.0), vec3<f32>(-1.5, 0.0, -M03_DS * 13.0)), 0.8);
    }
    // the end's trail as n grew, at the depth of the end
    let nv = i32(D(1));
    let ev = M().w;
    var xt0 = 1e4;
    for (var j = 0; j < 127; j += 2) {
        let a = vec3<f32>(D(256 + j * 2), D(257 + j * 2), -ds * PI);
        let jb = min(j + 2, 127);
        let b = vec3<f32>(D(256 + jb * 2), D(257 + jb * 2), -ds * PI);
        xt0 = min(xt0, m03_x(m03_seg(ro, rd, a, b), 1.0));
    }
    c += vec3<f32>(1.0, 0.4, 0.2) * 0.45 * m03_glow(xt0);
    // the polygon: gold edges, white vertices
    var prev = vec3<f32>(1.0, 0.0, 0.0);
    var xp = 1e4;
    for (var i = 0; i < 65; i++) {
        if (i >= nv) { break; }
        let v = vec3<f32>(D(16 + i * 3), D(17 + i * 3), -ds * PI * D(18 + i * 3));
        if (i > 0) {
            xp = min(xp, m03_x(m03_seg(ro, rd, prev, v), 1.6));
        }
        let h = m03_seg(ro, rd, v, v);
        let pw = max(h.y, 0.01) * M03_PX;
        let x = h.x / pw;
        let big = select(1.0, 1.6, i == nv - 1);
        c += vec3<f32>(1.0, 0.93, 0.8) * (exp(-x * x / (5.0 * big)) * 1.6 * big + 0.1 / (1.0 + x * x * 0.08)) * select(1.0, 0.25, nv > 40 && i != nv - 1);
        prev = v;
    }
    c += gold * 1.1 * m03_glow(xp);
    // -1, where it lands, pulsing on each step
    let tgt = vec3<f32>(-1.0, 0.0, -ds * PI);
    let ht = m03_seg(ro, rd, tgt, tgt);
    let xt = ht.x / (max(ht.y, 0.01) * M03_PX);
    let ring = exp(-pow((xt - 11.0 - 6.0 * ev) / 1.3, 2.0));
    c += vec3<f32>(1.0, 0.55, 0.3) * (ring * (0.6 + ev) + exp(-xt * xt / 20.0) * 0.4);
    // + 1 = 0: the arrow from -1 to the axis, and the flash at 0
    if (plus > 0.0) {
        let z0 = -ds * PI;
        let tip = vec3<f32>(-1.0 + plus, 0.0, z0);
        c += vec3<f32>(1.0, 0.95, 0.85) * 1.4 * m03_line(m03_seg(ro, rd, vec3<f32>(-1.0, 0.0, z0), tip), 2.0);
        let ho = m03_seg(ro, rd, vec3<f32>(0.0, 0.0, z0), vec3<f32>(0.0, 0.0, z0));
        let xo = ho.x / (max(ho.y, 0.01) * M03_PX);
        let flash = smoothstep(0.9, 1.0, plus);
        c += vec3<f32>(1.0, 0.95, 0.9) * flash * (exp(-xo * xo / 30.0) * 1.8 + 0.2 / (1.0 + xo * xo * 0.01));
    }
    return vec4<f32>(c, 0.0);
}
