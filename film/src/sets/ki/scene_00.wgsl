// Scene 00 (titel): a living neuron becomes the artificial one (s00.rs).
// Its dendrites grow by space colonisation, thousands of segments reaching
// for thousands of waiting synapse points (each flashes as a branch uses it
// up); the GPU splats them all into a picture from the camera (gstate: the
// camera at 0, the picture from 64), which this scene shows. Volleys of
// synapses strike the tips, the FitzHugh-Nagumo cable carries their
// potentials in along the real tree, the soma fires, and the action
// potential leaps from node to node of Ranvier down the myelinated axon.
// Then the whole arbor folds onto five straight input lines, the soma
// becomes the sum in its brass ring, the axon the output: weighted (orange
// adds, blue takes away), a sigmoid drawn in light, learning live. Its first
// update sends the first spark out: the film's constellation is born from
// it, one star a step, and the title is framed in depth of field.

const K00_AX0: f32 = 0.7;
const K00_NODE: f32 = 0.4;
const K00_OUT: vec3<f32> = vec3<f32>(2.7, 0.0, 0.0);
const K00_IMG: i32 = 64;
const K00_LEARN: f32 = 0.72;
const K00_BRAIN: vec3<f32> = vec3<f32>(-0.3, 0.2, 0.0);
const K00_BR: f32 = 2.6;

fn k00_u() -> f32 { return T / LEN; }
// The morph (s00.rs MORPH).
fn k00_m() -> f32 { return smoothstep(0.6, 0.72, k00_u()); }
fn k00_in(k: i32) -> vec3<f32> { return vec3<f32>(-3.0, 1.6 - 0.8 * f32(k), 0.0); }
// The axon's end: long and myelinated, then the short output.
fn k00_axend() -> f32 { return mix(K00_AX0 + K00_NODE * 11.0, K00_OUT.x, k00_m()); }
// The soma (0) and the axon's compartments (1..49), 0..1.
fn k00_v(i: i32) -> f32 { return D(32 + i); }
fn k00_w(k: i32) -> f32 { return D(k); }

fn map_00(p: vec3<f32>) -> vec2<f32> {
    let m = k00_m();
    // the soma: a lumpy cell body, then a clean sphere in a brass ring
    let lump = (sin(p.x * 7.0 + 1.0) * sin(p.y * 6.0 + 2.0) * sin(p.z * 8.0)) * 0.045 * (1.0 - m);
    // dark and glossy while it lives (its glow is the volume's), white once artificial
    let body = select(2.0, 4.0, m > 0.5);
    var res = U2(sd_sphere(p, 0.42) + lump, body);
    let q = vec3<f32>(p.x, p.z, p.y);
    res = un(res, U2(sd_torus(q, 0.52, 0.035 * m) + (1.0 - m) * 0.2, 1.0));
    // the axon, and its myelin sheaths between the nodes
    let x1 = k00_axend();
    let bound = sd_box(p - vec3<f32>(x1 * 0.5 + 0.2, 0.0, 0.0), vec3<f32>(x1 * 0.5 + 0.1, 0.16, 0.16));
    if (bound < res.x) {
        res = un(res, U2(sd_capsule(p, vec3<f32>(0.3, 0.0, 0.0), vec3<f32>(x1, 0.0, 0.0), 0.028), body));
        let sx = clamp(round((p.x - K00_AX0 - K00_NODE * 0.5) / K00_NODE), 0.0, 10.0);
        let c = K00_AX0 + K00_NODE * (sx + 0.5);
        let sheath = sd_capsule(p, vec3<f32>(c - 0.14, 0.0, 0.0), vec3<f32>(c + 0.14, 0.0, 0.0), 0.075 * (1.0 - m));
        res = un(res, U2(sheath + m * 0.1, 11.0));
    }
    // after the morph: chrome beads at the inputs and the output, and the
    // input lines' white-hot cores
    if (m > 0.0) {
        let lb = sd_box(p - vec3<f32>(-1.55, 0.0, 0.0), vec3<f32>(1.6, 1.8, 0.2));
        if (lb < res.x) {
            for (var k = 0; k < 5; k++) {
                res = un(res, U2(sd_sphere(p - k00_in(k), 0.12 * m), 7.0));
                let r = (0.004 + 0.006 * min(abs(k00_w(k)), 2.0)) * smoothstep(0.75, 1.0, m);
                res = un(res, U2(sd_capsule(p, k00_in(k), normalize(k00_in(k)) * 0.4, r) + (1.0 - m) * 0.05, 10.0));
            }
        }
        res = un(res, U2(sd_sphere(p - K00_OUT, 0.15 * m), 7.0));
    }
    return res;
}

fn look_00() -> Look {
    var l = look_default(vec3<f32>(G(0), G(1), G(2)), vec3<f32>(G(4), G(5), G(6)));
    l.fov = max(G(3), 0.3);
    l.top = vec3<f32>(0.010, 0.014, 0.026);
    l.bottom = vec3<f32>(0.002);
    l.key = normalize(vec3<f32>(0.4, 0.8, 0.6));
    l.key_col = vec3<f32>(0.6, 0.62, 0.66);
    // sharp on the soma; the arbor's and the stars' glow beyond it soft
    return focus(l, length(l.eye), G(7));
}

// Ray to segment: (distance, ray t, segment s).
fn k00_seg(ro: vec3<f32>, rd: vec3<f32>, a: vec3<f32>, b: vec3<f32>) -> vec3<f32> {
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
// Ray to point: (distance, ray t).
fn k00_pt(ro: vec3<f32>, rd: vec3<f32>, p: vec3<f32>) -> vec2<f32> {
    let t = max(dot(p - ro, rd), 0.0);
    return vec2<f32>(length(ro + rd * t - p), t);
}

fn k00_glow(d: f32, r: f32) -> f32 { return exp(-d * d / (r * r)) + 0.35 * r * r / (d * d + r * r * 3.0); }
fn k00_sig(z: f32) -> f32 { return 1.0 / (1.0 + exp(-z)); }

// The splatted arbor at pixel (x, y).
fn k00_px(x: i32, y: i32) -> vec3<f32> {
    let at = K00_IMG + (clamp(y, 0, 719) * 1280 + clamp(x, 0, 1279)) * 3;
    return vec3<f32>(f32(bitcast<u32>(G(at))), f32(bitcast<u32>(G(at + 1))), f32(bitcast<u32>(G(at + 2)))) / 65536.0;
}
fn k00_arbor(ro: vec3<f32>, rd: vec3<f32>) -> vec3<f32> {
    let fw = normalize(vec3<f32>(G(4), G(5), G(6)) - ro);
    let rt = normalize(cross(fw, vec3<f32>(0.0, 1.0, 0.0)));
    let up = cross(rt, fw);
    let f = 0.5 / tan(max(G(3), 0.3) * 0.5);
    let z = dot(rd, fw);
    if (z <= 1e-3) { return vec3<f32>(0.0); }
    let uv = vec2<f32>(dot(rd, rt), dot(rd, up)) * f / z;
    let px = vec2<f32>(uv.x * 720.0 + 640.0, -uv.y * 720.0 + 360.0) - 0.5;
    let i = vec2<i32>(floor(px));
    let fr = px - floor(px);
    var c = mix(mix(k00_px(i.x, i.y), k00_px(i.x + 1, i.y), fr.x), mix(k00_px(i.x, i.y + 1), k00_px(i.x + 1, i.y + 1), fr.x), fr.y);
    // a soft glow of the dense parts round them
    var halo = vec3<f32>(0.0);
    for (var j = 0; j < 8; j++) {
        let a = f32(j) * 0.785 + 0.3;
        let o = vec2<i32>(round(vec2<f32>(cos(a), sin(a)) * 5.0));
        halo += k00_px(i.x + o.x, i.y + o.y);
    }
    c += halo * 0.035;
    return c / (1.0 + 0.12 * c);
}

// The constellation's star j (of the eight it is born with), as brain() places it.
fn k00_star(j: i32) -> vec3<f32> {
    let fi = f32(j);
    let y = 1.0 - 2.0 * (fi + 0.5) / 8.0;
    let rr = sqrt(max(1.0 - y * y, 0.0));
    let a = fi * 2.39996;
    return K00_BRAIN + vec3<f32>(rr * cos(a), y, rr * sin(a)) * K00_BR * (0.85 + 0.15 * hash(vec3<f32>(fi, 1.0, 2.0)));
}

fn vol_00(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> {
    let u = k00_u();
    let m = k00_m();
    let ev = M().w;
    let pos = vec3<f32>(1.0, 0.45, 0.06);
    let neg = vec3<f32>(0.12, 0.4, 1.0);
    let fire = vec3<f32>(1.0, 0.75, 0.4);
    // the arbor, splatted on the GPU (the soma hides what lies behind it)
    var c = k00_arbor(ro, rd);
    // the soma's charge
    let vs = k00_v(0);
    let hs = k00_pt(ro, rd, vec3<f32>(0.0));
    let wake = smoothstep(0.0, 0.05, u);
    c += mix(vec3<f32>(0.2, 0.6, 0.7) * 0.6 * wake + fire * vs * vs * 2.0, vec3<f32>(1.0, 0.8, 0.5) * (0.4 + abs(D(9)) * 0.2) * (1.0 + ev), m) * 0.03 / (hs.x * hs.x * 9.0 + 0.03);
    // the action potential at the nodes of Ranvier, the myelin's glow
    let x1 = k00_axend();
    for (var n = 0; n < 12; n++) {
        let x = mix(K00_AX0 + K00_NODE * f32(n), 0.42 + (x1 - 0.42) * f32(n) / 11.0, m);
        let v = k00_v(1 + n * 4);
        let hn = k00_pt(ro, rd, vec3<f32>(x, 0.0, 0.0));
        if (hn.y < tmax + 0.2) {
            c += (fire * v * v * 0.06 + vec3<f32>(0.3, 0.6, 1.0) * 0.002) / (hn.x * hn.x * 30.0 + 0.01) * (1.0 - m);
        }
    }
    let ha = k00_seg(ro, rd, vec3<f32>(0.42, 0.0, 0.0), vec3<f32>(x1, 0.0, 0.0));
    if (ha.y < tmax + 0.3) {
        let ax = k00_v(1 + clamp(i32(ha.z * 47.99), 0, 47));
        let y = D(10);
        let pulse = exp(-pow((ha.z - (1.0 - ev)) * 9.0, 2.0)) * ev;
        let myelin = (vec3<f32>(0.25, 0.55, 0.9) * 0.4 + fire * ax * 1.6) * k00_glow(ha.x, 0.11);
        c += mix(myelin, mix(neg, pos, y) * (0.3 + 1.2 * y + 2.0 * pulse) * k00_glow(ha.x, 0.02), m);
    }
    if (m > 0.0) {
        // the input lines' glow, by their weights
        for (var k = 0; k < 5; k++) {
            let w = k00_w(k);
            let hk = k00_seg(ro, rd, k00_in(k), normalize(k00_in(k)) * 0.42);
            if (hk.y < tmax + 0.2) {
                let x = select(D(5 + k), 1.0, k == 4);
                let pulse = exp(-pow((hk.z - ev) * 7.0, 2.0)) * ev * abs(x);
                let wc = select(neg, pos, w >= 0.0);
                c += wc * (0.25 + 0.45 * min(abs(w), 2.0) + 2.5 * pulse) * k00_glow(hk.x, 0.03) * smoothstep(0.5, 1.0, m);
            }
        }
        let y = D(10);
        let z = D(9);
        let ho = k00_pt(ro, rd, K00_OUT);
        c += mix(neg, pos, y) * 0.1 / (ho.x * ho.x * 20.0 + 0.05) * (0.15 + y) * (1.0 + ev) * m;
        // the sigmoid in light above the body
        if (abs(rd.z) > 1e-4) {
            let tp = -ro.z / rd.z;
            if (tp > 0.0 && tp < tmax) {
                let q = ro + rd * tp;
                let zz = q.x / 1.1 * 6.0;
                if (abs(zz) < 7.5 && q.y > 0.6 && q.y < 2.2) {
                    let sg = k00_sig(zz);
                    let slope = sg * (1.0 - sg) * (0.8 * 6.0 / 1.1);
                    let dc = abs(q.y - (1.05 + 0.8 * sg)) / sqrt(1.0 + slope * slope);
                    c += vec3<f32>(0.75, 0.85, 1.0) * (exp(-dc * dc / 0.00012) * 1.4 + 0.00004 / (dc * dc + 0.0002)) * smoothstep(6.4, 5.6, abs(zz)) * m;
                    let zc = clamp(z, -6.2, 6.2);
                    let dp = length(q.xy - vec2<f32>(zc / 6.0 * 1.1, 1.05 + 0.8 * k00_sig(zc)));
                    c += mix(neg, pos, y) * (0.0005 / (dp * dp + 0.0003)) * (1.0 + 1.5 * ev) * m;
                }
            }
        }
    }
    // The film's thread is born: each of the first eight updates sends a
    // spark from the output to a star, and the constellation wakes with them.
    let steps = (T - K00_LEARN * LEN) * 4.0;
    if (steps > 0.0) {
        for (var j = 0; j < 8; j++) {
            let since = steps - f32(j);
            if (since < 0.0) { break; }
            let star = k00_star(j);
            let fly = clamp(since / 1.6, 0.0, 1.0);
            let e = fly * fly * (3.0 - 2.0 * fly);
            if (fly < 1.0) {
                // the spark: a bright head and its trail along an arc
                let mid = (K00_OUT + star) * 0.5 + vec3<f32>(0.0, 0.8, 0.6);
                let a0 = mix(mix(K00_OUT, mid, e), mix(mid, star, e), e);
                let e1 = max(e - 0.12, 0.0);
                let a1 = mix(mix(K00_OUT, mid, e1), mix(mid, star, e1), e1);
                let hp = k00_seg(ro, rd, a1, a0);
                c += vec3<f32>(1.0, 0.85, 0.6) * (0.0006 / (hp.x * hp.x + 0.0004)) * (0.3 + 0.7 * hp.z);
            } else {
                // its landing flares, then it burns on
                let hp = k00_pt(ro, rd, star);
                let flare = exp(-(since - 1.6) * 1.5) * 4.0 + 0.6;
                c += vec3<f32>(0.6, 0.85, 1.0) * flare * 0.0008 / (hp.x * hp.x + 0.0005);
                // and is drawn into the constellation: a thread to the star before it
                if (j > 0) {
                    let draw = clamp((since - 1.6) / 1.2, 0.0, 1.0);
                    let prev = k00_star(j - 1);
                    let hl = k00_seg(ro, rd, star, mix(star, prev, draw));
                    c += vec3<f32>(0.45, 0.7, 1.0) * 0.000025 / (hl.x * hl.x + 0.00006) * (0.5 + 0.5 * ev);
                }
            }
        }
    }
    let br = brain(ro, rd, tmax, K00_BRAIN, K00_BR, 0.0, ev);
    c += br.rgb * smoothstep(0.0, 9.0, steps) * 1.4;
    // the dark round it (no studio here)
    return vec4<f32>(c, select(0.0, 0.85, tmax > 59.0));
}
