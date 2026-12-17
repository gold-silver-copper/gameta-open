// Scene 03 (backprop): a neural field learns to paint a face. The
// network's own output (the GPU's, s03_field.wgsl), a 256 x 256 picture,
// glows on a vast canvas on the floor, a thirty-second of it repainted each
// frame. Above it hang the network's four weight matrices as huge panes
// of dark glass, fanned like the pages of a book: W1, W2, W3 (128 x 128)
// and the output's 3 x 128. Each cell is its real weight (orange
// positive, blue negative); the forward wave lights each by its real
// product with the probe point's activation, the backward wave by the
// weight's real Adam step. Between the panes stand the layers' neurons,
// 128 beads each, lit by the probe's activations; a thread runs from the
// probe point on the canvas up into the first pane, another from the
// three output neurons back down to it, in the colour the net paints.
// The signature: the coarse-to-fine curriculum opens the high frequencies
// (the snap, its time in the state), the right half of the first pane
// wakes from nought, a ring of light runs over the canvas and the camera
// racks focus from the panes to the picture as it sharpens.
// State: G(); metrics M(): MSE, PSNR as 0..1, step, beat; M1(): PSNR,
// progress, chunk, how open the high bands are.

const K03_IMG: i32 = 256;
const K03_SW: i32 = 196608;
const K03_SG: i32 = 246531;
const K03_SA: i32 = 296454;
const K03_SD: i32 = 296969;
const K03_SP: i32 = 297356;
const K03_OWO: i32 = 49536;
// the canvas's half size
const K03_CH: f32 = 5.0;
// the panes: half size, height of their centres, depth, spacing, yaw
const K03_PH: f32 = 3.0;
const K03_PY: f32 = 6.6;
const K03_PZ: f32 = -5.0;

fn k03_n() -> vec3<f32> { return vec3<f32>(0.766, 0.0, 0.643); }
fn k03_t() -> vec3<f32> { return vec3<f32>(-0.643, 0.0, 0.766); }
// pane k's centre and half width (the output's is narrow)
fn k03_pane(k: i32) -> vec4<f32> {
    if (k == 3) { return vec4<f32>(7.4, K03_PY, K03_PZ, 0.55); }
    return vec4<f32>(-7.0 + 4.6 * f32(k), K03_PY, K03_PZ, K03_PH);
}
// the neuron columns: features before W1, h1..h3 after each pane
fn k03_col(k: i32) -> vec3<f32> {
    if (k == 0) { return vec3<f32>(-9.6, K03_PY, K03_PZ + 0.6); }
    return vec3<f32>(-4.7 + 4.6 * f32(k - 1), K03_PY, K03_PZ + 0.6);
}

// When the high bands opened (s; far past before it) and how open.
fn k03_snap() -> f32 { return G(K03_SP + 2); }
fn k03_since() -> f32 { return T - select(1e4, k03_snap(), k03_snap() > -50.0); }
fn k03_probe() -> vec3<f32> {
    return vec3<f32>(G(K03_SP) * K03_CH, 0.0, -G(K03_SP + 1) * K03_CH);
}

fn map_03(p: vec3<f32>) -> vec2<f32> {
    var res = U2(p.y + 0.02, 2.0);
    // the canvas's brass frame
    let fr = max(sd_box(p - vec3<f32>(0.0, 0.03, 0.0), vec3<f32>(K03_CH + 0.22, 0.06, K03_CH + 0.22)), -sd_box(p, vec3<f32>(K03_CH, 1.0, K03_CH)));
    res = un(res, U2(fr, 1.0));
    // the panes: black glass in chrome frames
    let bound = sd_box(p - vec3<f32>(0.0, K03_PY, K03_PZ), vec3<f32>(10.5, K03_PH + 0.3, 3.0));
    if (bound > res.x) { return res; }
    for (var k = 0; k < 4; k++) {
        let s = k03_pane(k);
        let q = p - s.xyz;
        let l = vec3<f32>(dot(q, k03_n()), q.y, dot(q, k03_t()));
        let glass = sd_box(l, vec3<f32>(0.02, K03_PH, s.w));
        res = un(res, U2(glass, 2.0));
        let rim = max(sd_box(l, vec3<f32>(0.06, K03_PH + 0.09, s.w + 0.09)), -sd_box(l, vec3<f32>(1.0, K03_PH, s.w)));
        res = un(res, U2(rim, 7.0));
    }
    return res;
}

fn k03_key(u: f32, a: vec3<f32>, b: vec3<f32>, lo: f32, hi: f32) -> vec3<f32> {
    return mix(a, b, smoothstep(lo, hi, u));
}

fn look_03() -> Look {
    let u = T / LEN;
    let ds = k03_since();
    // Before the snap: low over the grey canvas under the looming panes,
    // then rising to see the soft likeness and the network over it.
    var eye = vec3<f32>(-4.0 + u * 6.0, 1.1 + u * 2.0, 7.2);
    var at = vec3<f32>(-1.0 + u * 2.0, 4.6, -3.0);
    eye = k03_key(u, eye, vec3<f32>(3.5, 6.0, 12.5), 0.12, 0.45);
    at = k03_key(u, at, vec3<f32>(0.0, 3.2, -1.5), 0.12, 0.45);
    // The snap: the camera falls toward the face as it comes sharp, then
    // pulls back and up to see everything, turning slowly.
    let fall = smoothstep(0.0, 2.2, ds);
    let back = smoothstep(4.0, 11.0, ds);
    var e2 = mix(vec3<f32>(0.4, 8.6, 5.4), vec3<f32>(-7.5, 11.0, 15.5), back);
    var a2 = mix(vec3<f32>(0.0, 0.0, -0.4), vec3<f32>(0.0, 5.0, -3.0), back);
    let spin = (ds - 4.0) * 0.025 * back;
    e2 = vec3<f32>(e2.x * cos(spin) - e2.z * sin(spin), e2.y, e2.x * sin(spin) + e2.z * cos(spin));
    eye = mix(eye, e2, fall);
    at = mix(at, a2, fall);
    var l = look_default(eye, at);
    l.fov = mix(1.05, 0.9, fall);
    l.top = vec3<f32>(0.01, 0.014, 0.03);
    l.bottom = vec3<f32>(0.002);
    l.key = normalize(vec3<f32>(-0.4, 0.8, 0.5));
    l.key_col = vec3<f32>(0.45, 0.47, 0.55);
    // Focus: on the panes while the picture is soft, racked to the
    // canvas at the snap, then everything sharp as it pulls back.
    let dp = length(vec3<f32>(0.0, K03_PY, K03_PZ) - eye);
    let rack = smoothstep(0.1, 0.9, ds);
    return focus(l, mix(dp, length(eye), rack), mix(0.55, 0.35, rack) * (1.0 - back));
}

// The picture at uv (0..1, v down), bilinear.
fn k03_px(x: i32, y: i32) -> vec3<f32> {
    let i = (clamp(y, 0, K03_IMG - 1) * K03_IMG + clamp(x, 0, K03_IMG - 1)) * 3;
    return vec3<f32>(G(i), G(i + 1), G(i + 2));
}
fn k03_img(uv: vec2<f32>) -> vec3<f32> {
    let q = uv * f32(K03_IMG) - 0.5;
    let f = fract(q);
    let i = vec2<i32>(floor(q));
    return mix(mix(k03_px(i.x, i.y), k03_px(i.x + 1, i.y), f.x), mix(k03_px(i.x, i.y + 1), k03_px(i.x + 1, i.y + 1), f.x), f.y);
}

fn k03_wcol(w: f32) -> vec3<f32> {
    return select(vec3<f32>(0.12, 0.4, 1.0), vec3<f32>(1.0, 0.42, 0.06), w > 0.0) * clamp(abs(w), 0.0, 1.5);
}

// Ray to segment: (distance, ray t, segment s).
fn k03_seg(ro: vec3<f32>, rd: vec3<f32>, a: vec3<f32>, b: vec3<f32>) -> vec3<f32> {
    let ba = b - a;
    let oa = ro - a;
    let d = dot(rd, ba);
    let bb = dot(ba, ba);
    let e = dot(rd, oa);
    let f = dot(ba, oa);
    let s = clamp((f - d * e) / max(bb - d * d, 1e-5), 0.0, 1.0);
    let t = max(d * s - e, 0.0);
    return vec3<f32>(length(oa + rd * t - ba * s), t, s);
}

// The waves through the network, one round a beat pair: forward (left to
// right) in the first half, back in the second; at world x.
fn k03_fwd(x: f32) -> f32 {
    let ph = fract(B * 0.5);
    let f = -11.0 + ph * 2.0 * 22.0;
    return select(0.0, exp(-pow((x - f) / 1.6, 2.0)), ph < 0.5);
}
fn k03_bwd(x: f32) -> f32 {
    let ph = fract(B * 0.5);
    let f = 11.0 - (ph - 0.5) * 2.0 * 22.0;
    return select(0.0, exp(-pow((x - f) / 1.6, 2.0)), ph >= 0.5);
}

fn vol_03(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> {
    var c = vec3<f32>(0.0);
    var a = 0.0;
    let ds = k03_since();
        // the snap's flash, fading over two seconds
    let flash = select(0.0, exp(-ds * 1.4), ds >= 0.0);
    let pr = k03_probe();
    // the canvas
    if (rd.y < 0.0) {
        let tc = -ro.y / rd.y;
        if (tc < tmax + 0.1) {
            let q = ro + rd * tc;
            if (max(abs(q.x), abs(q.z)) < K03_CH) {
                let uv = (q.xz + K03_CH) / (2.0 * K03_CH);
                var col = k03_img(uv);
                // the pixels' grid, seen close
                let g = abs(fract(uv * f32(K03_IMG)) - 0.5);
                col *= 1.0 - 0.3 * smoothstep(0.4, 0.5, max(g.x, g.y)) * smoothstep(6.0, 2.5, tc);
                // the rows painted this frame
                let row = uv.y * f32(K03_IMG);
                let r0 = M1().z * 8.0;
                col += vec3<f32>(0.4, 0.7, 1.0) * smoothstep(3.0, 0.0, abs(row - r0 - 4.0) - 4.0) * 0.06;
                // the snap's ring, from the probe out over the canvas
                let rr = length(q.xz - pr.xz);
                let ring = exp(-pow((rr - ds * 7.0) * 2.5, 2.0)) * flash;
                col += vec3<f32>(0.8, 0.9, 1.0) * ring * 1.6;
                // where the probe touches it
                let pd = length(q.xz - pr.xz);
                col += vec3<f32>(0.7, 0.9, 1.0) * (0.004 / (pd * pd + 0.004)) * (0.4 + 0.8 * k03_fwd(-11.0) + 0.8 * k03_bwd(-11.0));
                c += col * 0.82;
                a = 0.97;
            } else {
                // the dark floor round it, with the canvas's light on it
                let d = max(max(abs(q.x), abs(q.z)) - K03_CH, 0.0);
                c += vec3<f32>(0.3, 0.32, 0.45) * 0.05 * exp(-d * 0.9) * (1.0 + 2.0 * flash);
                a = 0.82;
            }
        }
    }
    // the panes: each weight, lit by its product with the probe's input
    // as the forward wave passes and by its Adam step as the backward does
    let n = k03_n();
    let dn = dot(rd, n);
    if (abs(dn) > 1e-4) {
        for (var k = 0; k < 4; k++) {
            let s = k03_pane(k);
            let ts = dot(s.xyz - ro, n) / dn;
            if (ts <= 0.0 || ts > tmax + 0.12) { continue; }
            let q = ro + rd * ts - s.xyz;
            let lu = dot(q, k03_t()) / s.w;
            let lv = q.y / K03_PH;
            if (abs(lu) > 1.0 || abs(lv) > 1.0) { continue; }
            let uv = vec2<f32>(lu * 0.5 + 0.5, 0.5 - lv * 0.5);
            let x = ro.x + rd.x * ts;
            var cells = vec2<f32>(128.0);
            var idx = 0;
            var ain = 0.0;
            if (k < 3) {
                let col = i32(uv.x * 128.0);
                let row = i32(uv.y * 128.0);
                idx = k * 16512 + row * 128 + col;
                ain = G(K03_SA + k * 128 + col);
            } else {
                let col = i32(uv.x * 3.0);
                let row = i32(uv.y * 128.0);
                idx = K03_OWO + col * 128 + row;
                ain = G(K03_SA + 384 + row);
                cells = vec2<f32>(3.0, 128.0);
            }
            let w = G(K03_SW + idx);
            let upd = G(K03_SG + idx);
            let cell = abs(fract(uv * cells) - 0.5);
            let gap = 1.0 - 0.7 * smoothstep(0.32, 0.5, max(cell.x, cell.y)) * smoothstep(14.0, 6.0, ts);
            let fw = k03_fwd(x);
            let bw = k03_bwd(x);
            var wk = w * 3.0;
            if (k == 3) { wk = w * 0.6; }
            var col3 = k03_wcol(wk) * 0.16;
            col3 += k03_wcol(w * ain * 6.0) * (0.35 + 2.2 * fw);
            col3 += vec3<f32>(1.0, 0.18, 0.5) * clamp(abs(upd), 0.0, 1.0) * bw * 1.4;
            // the high bands' weights waking at the snap
            if (k == 0 && uv.x >= 0.375) { col3 += vec3<f32>(0.6, 0.85, 1.0) * flash * clamp(abs(w) * 20.0, 0.0, 1.0) * 1.5; }
            let edge = smoothstep(0.97, 1.0, max(abs(lu), abs(lv)));
            c += (col3 * gap + vec3<f32>(0.3, 0.45, 0.8) * edge * 0.3) * (1.0 + 1.5 * flash);
        }
    }
    // the neurons: four columns of 128 beads, the probe's activations
    for (var k = 0; k < 4; k++) {
        let p = k03_col(k);
        let h = k03_seg(ro, rd, p - vec3<f32>(0.0, K03_PH, 0.0), p + vec3<f32>(0.0, K03_PH, 0.0));
        if (h.y > tmax || h.x > 0.25) { continue; }
        let j = min(i32((1.0 - h.z) * 128.0), 127);
        let av = abs(G(K03_SA + k * 128 + j));
        let bead = smoothstep(0.5, 0.1, abs(fract((1.0 - h.z) * 128.0) - 0.5));
        let wv = 1.0 + 3.0 * k03_fwd(p.x);
        let gv = abs(G(K03_SD + (k - 1) * 128 + j)) * 3000.0 * k03_bwd(p.x) * select(1.0, 0.0, k == 0);
        let core = 0.0006 / (h.x * h.x + 0.0006);
        c += (vec3<f32>(0.5, 0.85, 1.0) * clamp(av, 0.0, 2.0) * wv + vec3<f32>(1.0, 0.2, 0.5) * clamp(gv, 0.0, 2.0)) * core * (0.25 + 0.75 * bead) * 0.5;
    }
    // the three output neurons, in the colour the net paints at the probe
    let y = vec3<f32>(G(K03_SA + 512), G(K03_SA + 513), G(K03_SA + 514));
    let orb = vec3<f32>(9.0, K03_PY - 1.0, K03_PZ + 0.6);
    for (var c3 = 0; c3 < 3; c3++) {
        let op = orb + vec3<f32>(0.0, 1.0 - f32(c3), 0.0);
        let tp = max(dot(op - ro, rd), 0.0);
        if (tp > tmax) { continue; }
        let d = length(ro + rd * tp - op);
        let cc = select(select(vec3<f32>(0.1, 0.3, 1.0), vec3<f32>(0.2, 1.0, 0.3), c3 == 1), vec3<f32>(1.0, 0.15, 0.1), c3 == 0);
        c += cc * y[c3] * 0.02 / (d * d + 0.01) * (1.0 + 2.0 * k03_fwd(9.0));
    }
    // the threads: the probe point up into the features, the painted
    // colour down from the outputs, pulses riding them
    let ph = fract(B * 0.5);
    let up = k03_seg(ro, rd, pr, k03_col(0) - vec3<f32>(0.0, K03_PH, 0.0));
    if (up.y < tmax) {
        let run = exp(-pow((up.z - ph * 2.0) * 7.0, 2.0)) * select(0.0, 1.0, ph < 0.5);
        c += vec3<f32>(0.55, 0.85, 1.0) * (0.0005 / (up.x * up.x + 0.0005)) * (0.35 + 2.0 * run);
    }
    let dn2 = k03_seg(ro, rd, orb, pr);
    if (dn2.y < tmax) {
        let run = exp(-pow((dn2.z - (ph * 2.0 - 0.6)) * 7.0, 2.0));
        let err = exp(-pow((1.0 - dn2.z - (ph - 0.5) * 2.0) * 7.0, 2.0)) * select(0.0, 1.0, ph >= 0.5);
        c += (y * 1.2 + 0.1) * (0.0005 / (dn2.x * dn2.x + 0.0005)) * (0.4 + 2.0 * run) + vec3<f32>(1.0, 0.2, 0.5) * err * (0.0008 / (dn2.x * dn2.x + 0.0008));
    }
    // the film's thread, above the network
    let br = brain(ro, rd, tmax, vec3<f32>(0.0, 12.5, -10.0), 3.4, 3.0 / 11.0, M().w);
    c = c * (1.0 - br.a) + br.rgb * (1.0 + flash * 2.0);
    return vec4<f32>(c, a);
}
