// Scene 05 (faltung): a convolutional network (sim/s05.rs, on the GPU) as
// a gothic cathedral, its depth the building's height. A nave of six bays a
// side; every window is a channel of the network looking at the painting:
// the aisle lancets conv1 (12 channels, 128px), the glazed triforium conv2
// (24, 64px), the clerestory's medallions conv3 (48, 32px), and the rose at
// the east end conv4 (64 petals, 16px) round an oculus that is the painting
// itself. The sun stands south: the feature maps fall as coloured light
// through the haze onto the floor. Then the network dreams (deep dream, in
// octaves): the painting in the rose climbs what conv4 sees, and the dream
// spreads from the rose down the nave, window by window, as the camera
// draws back to show the whole cathedral dreaming.
// gstate: header [dream, 0, steps, octave, layer means x4, objective], the
// channel means at 16, the painting RGB 256^2 at 256, then A1..A4.

const K05_NX: f32 = 3.5;
const K05_AX: f32 = 6.6;
const K05_RZ: f32 = 14.3;
const K05_RY: f32 = 11.2;
const K05_RR: f32 = 3.35;
const K05_PIC: i32 = 256;

fn k05_dream() -> f32 { return G(0); }

// The sun, south and high: what the windows on +x let in.
fn k05_sun_dir() -> vec3<f32> { return normalize(vec3<f32>(0.62, 1.0, 0.18)); }

// A pointed (two-centred) lancet opening, q from the middle of its sill:
// half width w, upright to hs, arcs of radius rr. Negative inside.
fn k05_lancet(q: vec2<f32>, w: f32, hs: f32, rr: f32) -> f32 {
    if (q.y < hs) { return max(abs(q.x) - w, -q.y); }
    return length(vec2<f32>(abs(q.x) + rr - w, q.y - hs)) - rr;
}

// The bay a z is in (0..5) and z from its middle.
fn k05_bay(z: f32) -> vec2<f32> {
    let b = clamp(floor((z + 12.0) / 4.0), 0.0, 5.0);
    return vec2<f32>(b, z - (-10.0 + 4.0 * b));
}

fn k05_open_aisle(zl: f32, y: f32) -> f32 { return k05_lancet(vec2<f32>(zl, y - 1.6), 1.2, 3.0, 1.75); }
fn k05_open_arc(zl: f32, y: f32) -> f32 { return k05_lancet(vec2<f32>(zl, y + 1.0), 1.5, 6.2, 2.6); }
fn k05_open_tri(zl: f32, y: f32) -> f32 { return k05_lancet(vec2<f32>(abs(zl) - 0.85, y - 8.0), 0.58, 0.55, 0.95); }
fn k05_open_cl(zl: f32, y: f32) -> f32 { return k05_lancet(vec2<f32>(abs(zl) - 0.85, y - 9.9), 0.66, 3.9, 1.05); }

fn map_05(p: vec3<f32>) -> vec2<f32> {
    let ax = abs(p.x);
    let bz = k05_bay(p.z);
    let zl = bz.y;
    // the floor
    var r = U2(p.y, 13.0);
    // the nave walls: arcade, triforium and clerestory cut through them
    var wall = max(abs(ax - K05_NX) - 0.32, max(p.y - 15.6, abs(p.z) - 14.6));
    let open = min(min(k05_open_arc(zl, p.y), k05_open_tri(zl, p.y)), k05_open_cl(zl, p.y));
    wall = max(wall, -open);
    // the aisles' outer walls, their windows, and their roofs
    var aw = max(abs(ax - K05_AX) - 0.3, max(p.y - 8.6, abs(p.z) - 14.6));
    aw = max(aw, -k05_open_aisle(zl, p.y));
    wall = min(wall, aw);
    wall = min(wall, sd_box(vec3<f32>(ax - 5.2, p.y - 8.35, p.z), vec3<f32>(1.75, 0.22, 14.6)));
    // the end walls, the east one round the rose
    var ends = max(abs(abs(p.z) - K05_RZ) - 0.3, max(ax - 6.9, p.y - 22.0));
    if (p.z > 0.0) { ends = max(ends, -(length(vec2<f32>(p.x, p.y - K05_RY)) - K05_RR)); }
    wall = min(wall, ends);
    r = un(r, U2(wall, 12.0));
    // clustered shafts at the bays' ends, from the floor into the vault
    let zb = 4.0 * clamp(round(p.z / 4.0), -3.0, 3.0);
    let dz = p.z - zb;
    let s0 = length(vec2<f32>(ax - 3.1, dz)) - 0.17;
    let s1 = length(vec2<f32>(ax - 3.2, abs(dz) - 0.33)) - 0.09;
    var shafts = max(min(s0, s1), p.y - 15.6);
    // bases and capitals
    let base = max(length(vec2<f32>(ax - 3.15, dz)) - 0.42, p.y - 0.45);
    let cap = min(length(vec2<f32>(length(vec2<f32>(ax - 3.12, dz)) - 0.24, p.y - 15.45)) - 0.09,
                  length(vec2<f32>(length(vec2<f32>(ax - 3.12, dz)) - 0.2, p.y - 5.2)) - 0.07);
    shafts = min(min(shafts, base), cap);
    // string courses under the triforium and the clerestory
    let course = min(length(vec2<f32>(ax - 3.12, p.y - 7.75)), length(vec2<f32>(ax - 3.12, p.y - 9.65))) - 0.09;
    shafts = min(shafts, max(course, abs(p.z) - 14.0));
    r = un(r, U2(shafts, 12.0));
    // the vault: a pointed barrel along the nave crossed by stilted ones
    // each bay (quadripartite), and its ribs
    if (p.y > 15.0) {
        let dl = select(ax - K05_NX, length(vec2<f32>(ax + 1.0, p.y - 15.4)) - 4.5, p.y > 15.4);
        let ys = 17.26;
        let dt = max(select(abs(zl) - 2.0, length(vec2<f32>(abs(zl) + 0.6, p.y - ys)) - 2.6, p.y > ys), ax - K05_NX);
        let shell = max(max(-min(dl, dt), 15.4 - p.y), max(ax - 7.0, p.y - 23.0));
        r = un(r, U2(shell, 12.0));
        let diag = length(vec2<f32>(dl, dt)) - 0.15;
        let trans = length(vec2<f32>(dz, dl)) - 0.17;
        let ridge = length(vec2<f32>(p.x, p.y - 19.8)) - 0.12;
        let ribs = max(min(min(diag, trans), ridge), max(15.4 - p.y, abs(p.z) - 12.2));
        r = un(r, U2(ribs, 1.0));
    }
    return r;
}

// ---------- the camera ----------

fn k05_cr(a: vec3<f32>, b: vec3<f32>, c: vec3<f32>, d: vec3<f32>, t: f32) -> vec3<f32> {
    let t2 = t * t;
    return 0.5 * ((2.0 * b) + (c - a) * t + (2.0 * a - 5.0 * b + 4.0 * c - d) * t2 + (3.0 * b - a - 3.0 * c + d) * t2 * t);
}

fn look_05() -> Look {
    let s = clamp(T / LEN, 0.0, 1.0);
    var ts = array<f32, 8>(0.0, 0.16, 0.3, 0.42, 0.52, 0.7, 0.86, 1.0);
    var eyes = array<vec3<f32>, 8>(
        vec3<f32>(1.2, 1.3, -13.2), vec3<f32>(0.4, 2.4, -7.0), vec3<f32>(-1.8, 7.0, -2.0), vec3<f32>(-0.6, 10.2, 3.0),
        vec3<f32>(0.0, 11.0, 7.6), vec3<f32>(0.2, 7.5, -4.0), vec3<f32>(-1.0, 3.6, -12.8), vec3<f32>(-0.4, 12.5, -13.2));
    var ats = array<vec3<f32>, 8>(
        vec3<f32>(0.0, 6.5, 0.0), vec3<f32>(2.6, 9.8, 2.0), vec3<f32>(3.5, 10.8, 1.2), vec3<f32>(0.0, 11.2, 14.3),
        vec3<f32>(0.0, 11.2, 14.3), vec3<f32>(0.0, 10.0, 14.3), vec3<f32>(0.0, 9.0, 10.0), vec3<f32>(0.0, 6.0, 8.0));
    var fovs = array<f32, 8>(1.25, 1.15, 1.05, 0.9, 0.72, 1.05, 1.25, 1.3);
    var i = 0;
    for (var k = 0; k < 7; k++) { if (s >= ts[k]) { i = k; } }
    let u = clamp((s - ts[i]) / (ts[i + 1] - ts[i]), 0.0, 1.0);
    let i0 = max(i - 1, 0);
    let i3 = min(i + 2, 7);
    let eye = k05_cr(eyes[i0], eyes[i], eyes[i + 1], eyes[i3], u);
    let at = k05_cr(ats[i0], ats[i], ats[i + 1], ats[i3], u);
    var l = look_default(eye, at);
    l.fov = mix(fovs[i], fovs[i + 1], smoothstep(0.0, 1.0, u));
    l.top = vec3<f32>(0.012, 0.012, 0.02);
    l.bottom = vec3<f32>(0.004, 0.004, 0.007);
    l.key = k05_sun_dir();
    l.key_col = vec3<f32>(0.3, 0.27, 0.22);
    let close = smoothstep(0.38, 0.5, s) * (1.0 - smoothstep(0.55, 0.66, s));
    return focus(l, 0.0, 0.06 + 0.25 * close);
}

// ---------- the glass ----------

fn k05_pal(k: i32) -> vec3<f32> {
    switch k % 8 {
        case 0: { return vec3<f32>(0.08, 0.22, 1.0); }
        case 1: { return vec3<f32>(1.0, 0.07, 0.08); }
        case 2: { return vec3<f32>(0.1, 0.75, 0.3); }
        case 3: { return vec3<f32>(1.0, 0.68, 0.1); }
        case 4: { return vec3<f32>(0.5, 0.12, 0.95); }
        case 5: { return vec3<f32>(0.15, 0.65, 1.0); }
        case 6: { return vec3<f32>(1.0, 0.25, 0.5); }
        default: { return vec3<f32>(1.0, 0.4, 0.05); }
    }
}

// Channel ch of layer l at uv (0..1, rows from the top), against the
// layer's mean: nearest texel, a pane each.
fn k05_act(l: i32, ch: i32, uv: vec2<f32>) -> f32 {
    var n = 128;
    var base = 196864;
    if (l == 1) { n = 64; base = 393472; }
    if (l == 2) { n = 32; base = 491776; }
    if (l == 3) { n = 16; base = 540928; }
    let ix = clamp(i32(uv.x * f32(n)), 0, n - 1);
    let iy = clamp(i32(uv.y * f32(n)), 0, n - 1);
    return G(base + ch * n * n + iy * n + ix) / max(G(4 + l) * 2.2, 1e-4);
}

fn k05_pic(uv: vec2<f32>) -> vec3<f32> {
    let ix = clamp(i32(uv.x * 256.0), 0, 255);
    let iy = clamp(i32(uv.y * 256.0), 0, 255);
    let i = K05_PIC + iy * 256 + ix;
    return vec3<f32>(G(i), G(i + 65536), G(i + 131072));
}

// How far the dream has spread to a window at z (0..1), and the bright
// front as it arrives.
fn k05_spread(z: f32) -> vec2<f32> {
    let front = smoothstep(0.2, 0.8, k05_dream()) * 34.0;
    let d = K05_RZ - z;
    let m = smoothstep(0.0, 3.0, front - d);
    let flash = exp(-(front - d) * (front - d) * 0.6) * step(0.05, front) * (1.0 - smoothstep(30.0, 34.0, front));
    return vec2<f32>(m, flash);
}

// The lead between panes: n panes across uv's unit.
fn k05_lead(uv: vec2<f32>, n: vec2<f32>) -> f32 {
    let c = abs(fract(uv * n) - 0.5);
    return smoothstep(0.38, 0.48, max(c.x, c.y));
}

// The glass of channel ch of layer l at uv, in a window at z: the feature
// map in the channel's colour, or once the dream has come, the dreamed
// painting as the channel sees it.
fn k05_glass(l: i32, ch: i32, uv: vec2<f32>, z: f32, panes: f32) -> vec3<f32> {
    let f = k05_act(l, ch, uv);
    let h = k05_pal(ch * 3 + l * 5);
    let pane = floor(uv * panes);
    let wob = 0.8 + 0.4 * hash(vec3<f32>(pane, f32(ch + l * 64)));
    // before the dream: the channel's map in the channel's one colour
    var c = h * (0.04 + 1.1 * sqrt(f)) * wob + vec3<f32>(1.0, 0.95, 0.85) * max(f - 1.4, 0.0) * 0.3;
    let sp = k05_spread(z);
    if (sp.x + sp.y > 0.001) {
        let pc = k05_pic(uv);
        let dreamt = (pc * pc * 2.0 + h * 0.08) * (0.5 + 1.2 * f) * wob;
        c = mix(c, dreamt, sp.x) + vec3<f32>(1.0, 0.75, 0.4) * sp.y * (2.5 + 3.0 * f);
    }
    return c * (1.0 - 0.85 * k05_lead(uv, vec2<f32>(panes)));
}

// The window glass on the wall plane at x = ±xw (aisle: K05_AX, nave:
// K05_NX), at (z, y): rgb, and 1 where there is glass.
fn k05_wall_glass(side: i32, nave: bool, z: f32, y: f32) -> vec4<f32> {
    let bz = k05_bay(z);
    let zl = bz.y;
    let w = side * 6 + i32(bz.x);
    // the windows on the north side read the right way from inside
    let fl = select(-1.0, 1.0, side == 0);
    if (!nave) {
        let o = k05_open_aisle(zl, y);
        if (o > 0.0) { return vec4<f32>(0.0); }
        let uv = vec2<f32>(fl * zl / 2.4 + 0.5, 1.0 - (y - 1.6) / 4.0);
        let rim = smoothstep(-0.12, -0.06, o);
        return vec4<f32>(k05_glass(0, w, uv, z, 16.0) * (1.0 - 0.9 * rim), 1.0);
    }
    let ot = k05_open_tri(zl, y);
    if (ot < 0.0) {
        let j = select(0, 1, zl * fl > 0.0);
        let uv = vec2<f32>((fl * zl - select(-0.85, 0.85, j == 1)) / 1.16 + 0.5, 1.0 - (y - 8.0) / 1.5);
        let rim = smoothstep(-0.08, -0.03, ot);
        return vec4<f32>(k05_glass(1, w * 2 + j, uv, z, 8.0) * (1.0 - 0.9 * rim), 1.0);
    }
    let oc = k05_open_cl(zl, y);
    if (oc < 0.0) {
        let j = select(0, 1, zl * fl > 0.0);
        let q = vec2<f32>(fl * zl - select(-0.85, 0.85, j == 1), y - 9.9);
        let rim = smoothstep(-0.09, -0.04, oc);
        // two medallions a lancet, one channel each, in grisaille
        let mv = select(1.25, 3.35, q.y > 2.3);
        let mq = q - vec2<f32>(0.0, mv);
        let md = length(mq) - 0.6;
        let ch = w * 4 + j * 2 + select(0, 1, q.y > 2.3);
        var c: vec3<f32>;
        if (md < 0.0) {
            c = k05_glass(2, ch, vec2<f32>(mq.x / 1.2 + 0.5, 0.5 - mq.y / 1.2), z, 8.0);
            c *= 1.0 - 0.9 * smoothstep(-0.06, -0.02, md);
        } else {
            // grisaille: a pale lattice, and a ruby band round the medallion
            let g = abs(fract(vec2<f32>(q.x + q.y, q.x - q.y) * 3.0) - 0.5);
            let sp = k05_spread(z);
            let base = mix(vec3<f32>(0.07, 0.1, 0.2), k05_pic(vec2<f32>(q.x / 1.32 + 0.5, 1.0 - q.y / 4.9)) * 0.9, sp.x * 0.7);
            c = base * (0.5 + 0.3 * hash(vec3<f32>(floor(q * 6.0), 5.0))) * (1.0 - 0.8 * smoothstep(0.42, 0.48, max(g.x, g.y)));
            c = mix(c, vec3<f32>(1.0, 0.08, 0.1) * 0.9, smoothstep(0.1, 0.04, md) * smoothstep(0.0, 0.03, md));
        }
        return vec4<f32>(c * (1.0 - 0.9 * rim), 1.0);
    }
    return vec4<f32>(0.0);
}

// The rose at the east end: the painting in its oculus, conv4's 64
// channels in two rings of petals (16 and 48), stone tracery between.
fn k05_rose(q: vec2<f32>) -> vec4<f32> {
    let r = length(q);
    if (r > K05_RR) { return vec4<f32>(0.0); }
    let a = fract(atan2(q.y, q.x) / TAU + 0.25 + 1.0 / 64.0);
    let sp = smoothstep(0.0, 0.08, k05_dream());
    var c = vec3<f32>(0.0);
    var bar = 0.0;
    if (r < 1.05) {
        let uv = vec2<f32>(q.x, -q.y) / 2.1 + 0.5;
        c = k05_pic(uv);
        c = c * c * (1.5 + 0.5 * sp) * (1.0 - 0.6 * k05_lead(uv, vec2<f32>(24.0)));
        bar = smoothstep(0.95, 1.05, r);
    } else {
        var n = 16.0;
        var r0 = 1.05;
        var r1 = 2.15;
        var ch0 = 0;
        if (r > 2.15) { n = 48.0; r0 = 2.15; r1 = K05_RR; ch0 = 16; }
        let k = floor(a * n);
        let fa = fract(a * n);
        let fr = (r - r0) / (r1 - r0);
        // a petal: rounded at its outer end (a cusp)
        let lobe = length(vec2<f32>((fa - 0.5) * 2.0 * 0.75, max(fr - 0.7, 0.0) / 0.3 * 0.75)) - 0.75;
        let f = k05_act(3, ch0 + i32(k), vec2<f32>(fa, 1.0 - fr));
        let h = k05_pal(i32(k) * 3 + 15 + ch0);
        let pc = k05_pic(vec2<f32>(0.5 + q.x / (2.0 * K05_RR), 0.5 - q.y / (2.0 * K05_RR)));
        c = mix(h * (0.06 + 1.2 * sqrt(f)), (pc * pc * 1.6 + h * 0.35) * (0.3 + 1.2 * f), sp * 0.8);
        c *= 1.0 - 0.8 * k05_lead(vec2<f32>(fa, fr), vec2<f32>(4.0, 4.0));
        bar = max(smoothstep(-0.12, -0.03, lobe), smoothstep(0.035, 0.0, min(fr, 1.0 - fr) * (r1 - r0)));
    }
    bar = max(bar, smoothstep(K05_RR - 0.12, K05_RR - 0.05, r));
    return vec4<f32>(c * (1.0 - bar) + vec3<f32>(0.03, 0.025, 0.02) * bar, 1.0);
}

// A window's light as the haze sees it: its channel's mean in its colour
// (or the dream's), no panes.
fn k05_win_light(l: i32, ch: i32, z: f32) -> vec3<f32> {
    var off = 0;
    if (l == 1) { off = 12; }
    if (l == 2) { off = 36; }
    let f = G(16 + off + ch) / max(G(4 + l) * 2.2, 1e-4);
    let h = k05_pal(ch * 3 + l * 5);
    let sp = k05_spread(z);
    let pre = h * (0.04 + 1.1 * sqrt(f));
    let post = mix(h, vec3<f32>(1.0, 0.6, 0.35), 0.5) * (0.45 + 1.3 * f) * 0.9;
    return mix(pre, post, sp.x) + vec3<f32>(1.0, 0.78, 0.45) * sp.y * 2.0;
}

// The coloured light reaching q from the sun through the south windows:
// the glass itself (fine) or each window's mean (for the haze).
fn k05_sun(q: vec3<f32>, fine: bool) -> vec3<f32> {
    let L = k05_sun_dir();
    if (q.x < K05_NX) {
        let w = q + L * ((K05_NX - q.x) / L.x);
        if (abs(w.z) < 12.0) {
            let bz = k05_bay(w.z);
            let win = 6 + i32(bz.x);
            let ot = k05_open_tri(bz.y, w.y);
            let oc = k05_open_cl(bz.y, w.y);
            if (ot < 0.0 || oc < 0.0) {
                if (fine) { return k05_wall_glass(1, true, w.z, w.y).rgb; }
                let j = select(0, 1, bz.y > 0.0);
                if (ot < 0.0) { return k05_win_light(1, win * 2 + j, w.z); }
                return k05_win_light(2, win * 4 + j * 2 + select(0, 1, w.y > 12.2), w.z) * 0.8;
            }
            if (k05_open_arc(bz.y, w.y) > 0.0) { return vec3<f32>(0.0); }
        }
    }
    if (q.x < K05_AX) {
        let w = q + L * ((K05_AX - q.x) / L.x);
        if (abs(w.z) < 12.0) {
            if (fine) { return k05_wall_glass(1, false, w.z, w.y).rgb; }
            let bz = k05_bay(w.z);
            if (k05_open_aisle(bz.y, w.y) < 0.0) { return k05_win_light(0, 6 + i32(bz.x), w.z); }
        }
    }
    return vec3<f32>(0.0);
}

fn vol_05(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> {
    let ev = M().w;
    // the glass the ray meets first, if no stone is before it
    var tg = 1e9;
    var glass = vec3<f32>(0.0);
    if (abs(rd.x) > 1e-4) {
        let side = select(0, 1, rd.x > 0.0);
        let sx = select(-1.0, 1.0, rd.x > 0.0);
        let t1 = (sx * K05_NX - ro.x) / rd.x;
        if (t1 > 0.0 && t1 < tmax + 0.5) {
            let p = ro + rd * t1;
            if (abs(p.z) < 12.0) {
                let g = k05_wall_glass(side, true, p.z, p.y);
                if (g.a > 0.0) { tg = t1; glass = g.rgb; }
            }
        }
        let t2 = (sx * K05_AX - ro.x) / rd.x;
        if (tg > 1e8 && t2 > 0.0 && t2 < tmax + 0.5) {
            let p = ro + rd * t2;
            if (abs(p.z) < 12.0) {
                let g = k05_wall_glass(side, false, p.z, p.y);
                if (g.a > 0.0) { tg = t2; glass = g.rgb; }
            }
        }
    }
    if (rd.z > 1e-4) {
        let t3 = (K05_RZ - ro.z) / rd.z;
        if (t3 > 0.0 && t3 < tmax + 0.5 && t3 < tg) {
            let p = ro + rd * t3;
            let g = k05_rose(vec2<f32>(p.x, p.y - K05_RY));
            if (g.a > 0.0) { tg = t3; glass = g.rgb * 1.3; }
        }
    }
    let tend = min(tg, tmax);
    // light through the glass in the haze: shafts of the feature maps
    var shaft = vec3<f32>(0.0);
    let n = 20;
    let jit = hash(vec3<f32>(rd * 917.0 + T * 13.1));
    let span = min(tend, 40.0);
    for (var i = 0; i < n; i++) {
        let t = (f32(i) + jit) / f32(n) * span;
        let q = ro + rd * t;
        if (q.y > 0.0 && q.y < 15.5 && abs(q.x) < K05_AX) {
            shaft += k05_sun(q, false);
        }
    }
    shaft *= span / f32(n) * 0.014;
    // the light where it lands: pools of colour on the floor and the stone
    var land = vec3<f32>(0.0);
    if (tg > 1e8 && tmax < 59.0) {
        let p = ro + rd * tmax;
        let nrm = calc_normal(p);
        land = k05_sun(p + nrm * 0.03, true) * max(dot(nrm, k05_sun_dir()), 0.0) * 1.1;
        // the glow of the nearest windows on the stone round them
        land += vec3<f32>(0.5, 0.42, 0.6) * 0.04 * (G(4) + G(5)) * smoothstep(4.0, 9.0, p.y);
    }
    var c = shaft + land;
    // the stone stays in the dusk: the glass and its light carry the scene
    var a = select(0.0, select(0.72, 0.6, ro.y + rd.y * tmax < 0.02), tmax < 59.0);
    if (tg < 1e8) {
        c += glass * 1.6;
        a = 1.0;
    }
    // the film's thread: the constellation of neurons under the vault
    let b = brain(ro, rd, tend, vec3<f32>(0.0, 16.3, 1.0), 1.7, 5.0 / 11.0, ev);
    c += b.rgb;
    return vec4<f32>(c, a);
}
