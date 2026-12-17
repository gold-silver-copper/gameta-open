// Scene 10's learning on the GPU (sim/s10.rs prepends the sizes): a
// denoising network trained live on 32x32 pictures of machines, then
// sampled from static by DDIM. All the network's numbers live in `net`
// (weights, gradients, Adam's moments, one batch's activations); the
// pictures the scene draws live in `st` (the film's gstate).

@group(0) @binding(0) var<storage, read_write> net: array<f32>;
@group(0) @binding(1) var<storage, read_write> pool: array<f32>;
@group(0) @binding(2) var<storage, read_write> st: array<f32>;
@group(0) @binding(3) var<storage, read> prm: array<u32>;
@group(0) @binding(4) var<storage, read> clk: array<f32>;
@group(0) @binding(5) var<storage, read_write> met: array<f32>;
@group(0) @binding(6) var<storage, read_write> aux: array<f32>;

fn pcg(v: u32) -> u32 {
    let s = v * 747796405u + 2891336453u;
    let w = ((s >> ((s >> 28u) + 4u)) ^ s) * 277803737u;
    return (w >> 22u) ^ w;
}
fn unit(v: u32) -> f32 { return (f32(pcg(v) >> 8u) + 0.5) / 16777216.0; }
fn gauss(k: u32) -> f32 {
    return sqrt(-2.0 * log(unit(k))) * cos(6.2831853 * unit(k ^ 0x9e3779b9u));
}

// ---------- the noise schedule (cosine) and EDM's preconditioning ----------

fn abar(t: f32) -> f32 {
    let c = cos((clamp(t, 0.0, 1.0) + 0.008) / 1.008 * 1.5707963);
    return clamp(c * c, 1e-5, 0.99999);
}
// c_in (unit variance in, for data of deviation 0.5), c_skip, c_out: the
// network predicts the clean picture itself (c_skip 0). Through its 512-wide
// middle no noise can pass, so what it draws is clean if imperfect; EDM's
// skip would hand the static straight through a layer too narrow to undo it.
fn pre(a: f32) -> vec3<f32> {
    let s2 = a * 0.25 + 1.0 - a;
    return vec3<f32>(1.0 / sqrt(s2), 0.0, 1.0);
}
// the noise level the network is told: its log signal-to-noise, as waves
fn temb(a: f32, j: u32) -> f32 {
    let l = log(a / (1.0 - a));
    if (j == 0u) { return l / 8.0; }
    let f = exp2(f32(j / 2u) * 0.4 - 3.5);
    return select(cos(l * f), sin(l * f), j % 2u == 0u);
}

// The sample's noise level and picture for the input modes: 0 training
// (a random picture of the pool at a random level), 1 the probes (fixed
// pictures at fixed levels), 2 sampling (all at clk[5]).
fn level(mode: u32, b: u32) -> f32 {
    if (mode == 0u) {
        return 0.002 + 0.996 * unit(pcg(u32(clk[1]) * 7919u + b * 104729u + 17u));
    }
    if (mode == 1u) { return mix(0.42, 0.78, fract(f32(b) * 0.618034)); }
    return clk[5];
}
fn picked(mode: u32, b: u32) -> u32 {
    if (mode == 0u) { return pcg(u32(clk[1]) * 6271u + b * 31337u + 5u) % POOL; }
    return (b * 631u + 77u) % POOL;
}

// ---------- the machines: the training pictures ----------

fn rot(p: vec2<f32>, a: f32) -> vec2<f32> {
    let c = cos(a);
    let s = sin(a);
    return vec2<f32>(c * p.x - s * p.y, s * p.x + c * p.y);
}
fn seg(p: vec2<f32>, a: vec2<f32>, b: vec2<f32>) -> f32 {
    let pa = p - a;
    let ba = b - a;
    return length(pa - ba * clamp(dot(pa, ba) / dot(ba, ba), 0.0, 1.0));
}
fn bx(p: vec2<f32>, c: vec2<f32>, h: vec2<f32>) -> f32 {
    let q = abs(p - c) - h;
    return length(max(q, vec2<f32>(0.0))) + min(max(q.x, q.y), 0.0);
}
fn metal(k: u32) -> vec3<f32> {
    switch (k % 5u) {
        case 0u: { return vec3<f32>(0.95, 0.7, 0.25); }
        case 1u: { return vec3<f32>(0.75, 0.79, 0.86); }
        case 2u: { return vec3<f32>(0.92, 0.45, 0.22); }
        case 3u: { return vec3<f32>(0.95, 0.22, 0.1); }
        default: { return vec3<f32>(0.3, 0.85, 0.75); }
    }
}

// Machine n of the pool at q (-1..1, y up): a gear, a clock, a propeller or
// a spanner, its size, place, turn, teeth, hands, blades and colours drawn
// from n.
fn paint(n: u32, q: vec2<f32>) -> vec3<f32> {
    let k = pcg(n * 977u + 3u);
    let h = vec4<f32>(unit(k + 1u), unit(k + 2u), unit(k + 3u), unit(k + 4u));
    let g = vec4<f32>(unit(k + 5u), unit(k + 6u), unit(k + 7u), unit(k + 8u));
    let kind = pcg(k + 9u) % 4u;
    var tint = vec3<f32>(0.03, 0.05, 0.15);
    switch (pcg(k + 10u) % 4u) {
        case 1u: { tint = vec3<f32>(0.02, 0.1, 0.11); }
        case 2u: { tint = vec3<f32>(0.12, 0.04, 0.06); }
        case 3u: { tint = vec3<f32>(0.05, 0.05, 0.06); }
        default: {}
    }
    let back = tint * (1.5 - 0.7 * length(q));
    let col = metal(pcg(k + 11u));
    var p = (q - (h.xy - 0.5) * 0.18) / (0.8 + 0.3 * h.z);
    p = rot(p, h.w * 6.2831853);
    let r = length(p);
    let a = atan2(p.y, p.x);
    let shade = 0.78 + 0.3 * (q.x * 0.4 + q.y * 0.6);
    switch (kind) {
        case 0u: {
            // a gear: teeth round a rim, spokes, a hub with a bore
            let teeth = 6.0 + floor(g.x * 7.0);
            let rr = 0.52 + 0.16 * g.y;
            let outer = rr + 0.13 * step(0.0, cos(a * teeth));
            let spokes = 3.0 + floor(g.z * 4.0);
            let sa = abs(fract(a * spokes / 6.2831853 + 0.5) - 0.5) * 6.2831853 / spokes * r;
            let web = r > rr - 0.13 || r < 0.25 || sa < 0.07;
            if (r < outer && web && r > 0.1) { return col * shade; }
            return back;
        }
        case 1u: {
            // a clock face at a time of its own
            if (r > 0.86) { return back; }
            if (r > 0.74) { return col * shade; }
            var c = vec3<f32>(0.96, 0.92, 0.8) * shade;
            let tick = fract(a * 12.0 / 6.2831853 + 0.5);
            if (r > 0.58 && abs(tick - 0.5) > 0.42) { c = vec3<f32>(0.06); }
            let ha = g.x * 6.2831853;
            let ma = g.y * 6.2831853;
            if (seg(p, vec2<f32>(0.0), vec2<f32>(cos(ha), sin(ha)) * 0.36) < 0.06 || seg(p, vec2<f32>(0.0), vec2<f32>(cos(ma), sin(ma)) * 0.6) < 0.04) {
                c = vec3<f32>(0.05, 0.05, 0.1);
            }
            if (r < 0.08) { c = metal(3u); }
            return c;
        }
        case 2u: {
            // a propeller: blades round a hub
            let blades = 2.0 + floor(g.x * 4.0);
            let b = cos(a * blades);
            let width = 0.15 + 0.4 * min(r * 1.4, 1.0) * (1.0 - r);
            if (r < 0.1) { return metal(1u) * shade; }
            if ((b > 1.0 - width && r < 0.88) || r < 0.2) { return col * (0.55 + 0.45 * sin(a * blades) * 0.5 + 0.25) * shade; }
            return back;
        }
        default: {
            // a spanner, open at one end, ringed at the other
            let x = p;
            let handle = bx(x, vec2<f32>(0.0), vec2<f32>(0.55, 0.1));
            let head0 = length(x - vec2<f32>(0.62, 0.0)) - 0.25;
            let jaw = bx(x, vec2<f32>(0.8, 0.0), vec2<f32>(0.2, 0.09));
            let head1 = length(x + vec2<f32>(0.62, 0.0)) - 0.21;
            let ring = length(x + vec2<f32>(0.62, 0.0)) - 0.1;
            if ((handle < 0.0 || head0 < 0.0 || head1 < 0.0) && jaw > 0.0 && ring > 0.0) {
                return mix(vec3<f32>(0.95, 0.96, 0.98), col, 0.35 + 0.3 * g.y) * shade;
            }
            return back;
        }
    }
}

// The pool: POOL machines at 32x32, each pixel four samples, -1..1; an
// eighth of it a dispatch (clk[13] the eighth).
@compute @workgroup_size(256)
fn k_pool(@builtin(global_invocation_id) gid: vec3<u32>) {
    let idx = gid.x + u32(clk[13]) * (POOL * 128u);
    if (idx >= POOL * 1024u) { return; }
    let n = idx / 1024u;
    let x = idx % 32u;
    let y = (idx / 32u) % 32u;
    var c = vec3<f32>(0.0);
    for (var s = 0u; s < 4u; s++) {
        let uv = (vec2<f32>(f32(x), f32(y)) + vec2<f32>(f32(s % 2u), f32(s / 2u)) * 0.5 + 0.25) / 32.0;
        c += paint(n, vec2<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0) * 1.05) * 0.25;
    }
    let o = n * D + (y * 32u + x) * 3u;
    pool[o] = clamp(c.x, 0.0, 1.0) * 2.0 - 1.0;
    pool[o + 1u] = clamp(c.y, 0.0, 1.0) * 2.0 - 1.0;
    pool[o + 2u] = clamp(c.z, 0.0, 1.0) * 2.0 - 1.0;
}

// ---------- the network ----------

// Fresh weights (uniform, LeCun-scaled), zero biases, gradients and moments.
@compute @workgroup_size(256)
fn k_init(@builtin(global_invocation_id) gid: vec3<u32>, @builtin(num_workgroups) nw: vec3<u32>) {
    let i = gid.x + gid.y * nw.x * 256u;
    if (i >= P) { return; }
    var fan = 0.0;
    var gain = 1.0;
    if (i < B1) { fan = f32(DIN); } else if (i >= W2 && i < B2) { fan = f32(H); } else if (i >= W3 && i < B3) { fan = f32(H); gain = 0.5; }
    var w = 0.0;
    if (fan > 0.0) { w = (unit(i * 2654435761u + 12345u) * 2.0 - 1.0) * sqrt(3.0 / fan) * gain; }
    net[i] = w;
    net[GR + i] = 0.0;
    net[AM + i] = 0.0;
    net[AV + i] = 0.0;
}

// The batch's input X (DIN x B; the noisy picture scaled by c_in, then the
// noise level) and, training, the target T: what the network must output
// for its x0 = c_skip x_t + c_out F to be the clean picture.
@compute @workgroup_size(256)
fn k_in(@builtin(global_invocation_id) gid: vec3<u32>) {
    let idx = gid.x;
    if (idx >= DIN * B) { return; }
    let mode = u32(clk[0]);
    let b = idx / DIN;
    let i = idx % DIN;
    let a = abar(level(mode, b));
    let c = pre(a);
    if (i >= D) {
        net[X + idx] = temb(a, i - D);
        return;
    }
    var xt = 0.0;
    if (mode == 2u) {
        xt = st[b * D + i];
    } else {
        let x0 = pool[picked(mode, b) * D + i];
        var key = pcg(idx * 3u + 991u);
        if (mode == 0u) { key = pcg(idx ^ pcg(u32(clk[1]) * 9781u + 4099u)); }
        xt = sqrt(a) * x0 + sqrt(1.0 - a) * gauss(key);
        if (mode == 0u) { net[T + b * D + i] = (x0 - c.y * xt) / c.z; }
    }
    net[X + idx] = c.x * xt;
}

fn silu(z: f32) -> f32 { return z / (1.0 + exp(-z)); }
fn dsilu(z: f32) -> f32 {
    let s = 1.0 / (1.0 + exp(-z));
    return s * (1.0 + z * (1.0 - s));
}

// C = A B for any strides (prm: m n k, a's offset and strides along m and
// k, b's along k and n, c's along m and n, then the epilogue: 0 store, 1
// add the bias at o1 and store also silu at o2, 2 times silu' of the
// pre-activation at o1, 3 add the bias at o1). Tiles of 64x64, 4x4 a thread.
var<workgroup> ta: array<f32, 1024>;
var<workgroup> tb: array<f32, 1024>;
@compute @workgroup_size(16, 16)
fn k_mm(@builtin(workgroup_id) wg: vec3<u32>, @builtin(local_invocation_id) lid: vec3<u32>, @builtin(local_invocation_index) li: u32) {
    let mm_ = prm[0];
    let nn_ = prm[1];
    let kk_ = prm[2];
    let oa = prm[3];
    let sam = prm[4];
    let sak = prm[5];
    let ob = prm[6];
    let sbk = prm[7];
    let sbn = prm[8];
    let m0 = wg.x * 64u;
    let n0 = wg.y * 64u;
    // four rows of four, in registers (a dynamically indexed array spills)
    var c0 = vec4<f32>(0.0);
    var c1 = vec4<f32>(0.0);
    var c2 = vec4<f32>(0.0);
    var c3 = vec4<f32>(0.0);
    // split along k over wg.z (prm[15] parts; k_fin adds them up)
    let parts = max(prm[15], 1u);
    let kc = ((kk_ + parts * 16u - 1u) / (parts * 16u)) * 16u;
    let k1 = min(kk_, (wg.z + 1u) * kc);
    for (var k0 = wg.z * kc; k0 < k1; k0 += 16u) {
        for (var j = 0u; j < 4u; j++) {
            let e = li + j * 256u;
            var ka = e / 64u;
            var ma = e % 64u;
            if (sak == 1u) { ka = e % 16u; ma = e / 16u; }
            var va = 0.0;
            if (m0 + ma < mm_ && k0 + ka < k1) { va = net[oa + (m0 + ma) * sam + (k0 + ka) * sak]; }
            ta[ka * 64u + ma] = va;
            var kb = e / 64u;
            var nb = e % 64u;
            if (sbk == 1u) { kb = e % 16u; nb = e / 16u; }
            var vb = 0.0;
            if (n0 + nb < nn_ && k0 + kb < k1) { vb = net[ob + (k0 + kb) * sbk + (n0 + nb) * sbn]; }
            tb[kb * 64u + nb] = vb;
        }
        workgroupBarrier();
        for (var k = 0u; k < 16u; k++) {
            let a = vec4<f32>(ta[k * 64u + lid.x], ta[k * 64u + lid.x + 16u], ta[k * 64u + lid.x + 32u], ta[k * 64u + lid.x + 48u]);
            let b = vec4<f32>(tb[k * 64u + lid.y], tb[k * 64u + lid.y + 16u], tb[k * 64u + lid.y + 32u], tb[k * 64u + lid.y + 48u]);
            c0 += a.x * b;
            c1 += a.y * b;
            c2 += a.z * b;
            c3 += a.w * b;
        }
        workgroupBarrier();
    }
    let acc = array<vec4<f32>, 4>(c0, c1, c2, c3);
    for (var i = 0u; i < 4u; i++) {
        for (var j = 0u; j < 4u; j++) {
            let m = m0 + lid.x + i * 16u;
            let n = n0 + lid.y + j * 16u;
            if (m < mm_ && n < nn_ && parts > 1u) {
                net[SK + (wg.z * mm_ + m) * nn_ + n] = acc[i][j];
            } else if (m < mm_ && n < nn_) {
                epi(m, n, acc[i][j]);
            }
        }
    }
}

// The product's epilogue at (m, n) for its value v.
fn epi(m: u32, n: u32, v: f32) {
    let oc = prm[9];
    let mode = prm[12];
    let o1 = prm[13];
    let o2 = prm[14];
    let at = m * prm[10] + n * prm[11];
    if (mode == 0u) {
        net[oc + at] = v;
    } else if (mode == 1u) {
        let z = v + net[o1 + m];
        net[oc + at] = z;
        net[o2 + at] = silu(z);
    } else if (mode == 2u) {
        net[oc + at] = v * dsilu(net[o1 + at]);
    } else {
        net[oc + at] = v + net[o1 + m];
    }
}

// A split product's parts added up, then its epilogue.
@compute @workgroup_size(256)
fn k_fin(@builtin(global_invocation_id) gid: vec3<u32>) {
    let mm_ = prm[0];
    let nn_ = prm[1];
    let idx = gid.x;
    if (idx >= mm_ * nn_) { return; }
    var v = 0.0;
    for (var z = 0u; z < prm[15]; z++) { v += net[SK + z * mm_ * nn_ + idx]; }
    epi(idx / nn_, idx % nn_, v);
}

// A bias's gradient: the sum of each row (prm: m n, offset, strides, out).
@compute @workgroup_size(256)
fn k_rowsum(@builtin(global_invocation_id) gid: vec3<u32>) {
    let m = gid.x;
    if (m >= prm[0]) { return; }
    var s = 0.0;
    for (var n = 0u; n < prm[1]; n++) { s += net[prm[3] + m * prm[4] + n * prm[5]]; }
    net[prm[9] + m] = s;
}

// The loss's gradient at the output: mean squared error over the batch.
@compute @workgroup_size(256)
fn k_dy(@builtin(global_invocation_id) gid: vec3<u32>) {
    let i = gid.x;
    if (i >= D * B) { return; }
    net[DY + i] = (net[Y + i] - net[T + i]) * 2.0 / f32(D * B);
}

// The loss itself, into the history and its running mean.
var<workgroup> red: array<f32, 256>;
@compute @workgroup_size(256)
fn k_lsum(@builtin(local_invocation_index) li: u32) {
    var s = 0.0;
    for (var i = li; i < D * B; i += 256u) {
        let r = net[Y + i] - net[T + i];
        s += r * r;
    }
    red[li] = s;
    workgroupBarrier();
    for (var h = 128u; h > 0u; h >>= 1u) {
        if (li < h) { red[li] += red[li + h]; }
        workgroupBarrier();
    }
    if (li == 0u) {
        let l = red[0] / f32(D * B);
        let step = u32(clk[1]);
        st[HIST + min(u32(clk[8]), 511u)] = l;
        if (step == 0u) {
            st[MISC] = l;
            st[MISC + 4u] = l;
        } else {
            st[MISC] = mix(st[MISC], l, 0.15);
        }
    }
}

// Adam (beta 0.9, 0.99): lr, and the bias corrections, from clk.
@compute @workgroup_size(256)
fn k_adam(@builtin(global_invocation_id) gid: vec3<u32>, @builtin(num_workgroups) nw: vec3<u32>) {
    let i = gid.x + gid.y * nw.x * 256u;
    if (i >= P) { return; }
    let g = net[GR + i];
    let m = 0.9 * net[AM + i] + 0.1 * g;
    let v = 0.99 * net[AV + i] + 0.01 * g * g;
    net[AM + i] = m;
    net[AV + i] = v;
    net[i] -= clk[2] * (m / clk[3]) / (sqrt(v / clk[4]) + 1e-8);
}

// The network's answer: the probes' clean guesses, or one DDIM step of the
// samples from level clk[5] to clk[6].
@compute @workgroup_size(256)
fn k_out(@builtin(global_invocation_id) gid: vec3<u32>) {
    let idx = gid.x;
    if (idx >= D * B) { return; }
    let mode = u32(clk[0]);
    let b = idx / D;
    let i = idx % D;
    let a = abar(level(mode, b));
    let c = pre(a);
    let f = net[Y + idx];
    if (mode == 1u) {
        let xt = net[X + b * DIN + i] / c.x;
        st[idx] = c.y * xt + c.z * f;
        return;
    }
    let x = st[idx];
    let x0 = clamp(c.y * x + c.z * f, -1.0, 1.0);
    if (clk[6] <= 0.0) {
        st[idx] = x0;
        return;
    }
    let an = abar(clk[6]);
    let eps = (x - sqrt(a) * x0) / sqrt(1.0 - a);
    st[idx] = sqrt(an) * x0 + sqrt(1.0 - an) * eps;
}

// Pure static to start the samples from (the same each run with seed clk[7]).
@compute @workgroup_size(256)
fn k_sinit(@builtin(global_invocation_id) gid: vec3<u32>) {
    let idx = gid.x;
    if (idx >= D * B) { return; }
    st[idx] = gauss(pcg(idx * 3u + pcg(u32(clk[7]) + 77u)));
}

// ---------- is it new? the nearest picture of the pool ----------

// Every sample's squared distance to every pool picture, into aux (B x
// POOL), tiled like k_mm: workgroup w takes pictures clk[13] * POOL / 4 +
// 64 w.., all 64 samples, 4x4 pairs a thread.
@compute @workgroup_size(16, 16)
fn k_nn(@builtin(workgroup_id) wg: vec3<u32>, @builtin(local_invocation_id) lid: vec3<u32>, @builtin(local_invocation_index) li: u32) {
    let p0 = u32(clk[13]) * (POOL / 4u) + wg.x * 64u;
    var c0 = vec4<f32>(0.0);
    var c1 = vec4<f32>(0.0);
    var c2 = vec4<f32>(0.0);
    var c3 = vec4<f32>(0.0);
    for (var k0 = 0u; k0 < D; k0 += 16u) {
        for (var j = 0u; j < 4u; j++) {
            let e = li + j * 256u;
            let k = e % 16u;
            let m = e / 16u;
            ta[k * 64u + m] = clamp(st[m * D + k0 + k], -1.0, 1.0);
            tb[k * 64u + m] = pool[min(p0 + m, POOL - 1u) * D + k0 + k];
        }
        workgroupBarrier();
        for (var k = 0u; k < 16u; k++) {
            let a = vec4<f32>(ta[k * 64u + lid.x], ta[k * 64u + lid.x + 16u], ta[k * 64u + lid.x + 32u], ta[k * 64u + lid.x + 48u]);
            let b = vec4<f32>(tb[k * 64u + lid.y], tb[k * 64u + lid.y + 16u], tb[k * 64u + lid.y + 32u], tb[k * 64u + lid.y + 48u]);
            let d0 = a.x - b;
            let d1 = a.y - b;
            let d2 = a.z - b;
            let d3 = a.w - b;
            c0 += d0 * d0;
            c1 += d1 * d1;
            c2 += d2 * d2;
            c3 += d3 * d3;
        }
        workgroupBarrier();
    }
    let acc = array<vec4<f32>, 4>(c0, c1, c2, c3);
    for (var i = 0u; i < 4u; i++) {
        for (var j = 0u; j < 4u; j++) {
            let p = p0 + lid.y + j * 16u;
            if (p < POOL) { aux[(lid.x + i * 16u) * POOL + p] = acc[i][j]; }
        }
    }
}

// Each sample's nearest picture and how crisp it is; the one to look at
// closely: the crispest of the half farthest from anything it was shown.
var<workgroup> nd: array<f32, 64>;
var<workgroup> sh: array<f32, 64>;
var<workgroup> pick: u32;
@compute @workgroup_size(64)
fn k_sel(@builtin(local_invocation_index) s: u32) {
    var best = 1e30;
    var bi = 0.0;
    for (var p = 0u; p < POOL; p++) {
        let d = aux[s * POOL + p];
        if (d < best) { best = d; bi = f32(p); }
    }
    best /= f32(D);
    var crisp = 0.0;
    for (var y = 0u; y < 31u; y++) {
        for (var x = 0u; x < 31u; x++) {
            for (var ch = 0u; ch < 3u; ch++) {
                let o = s * D + (y * 32u + x) * 3u + ch;
                let v = clamp(st[o], -1.0, 1.0);
                crisp += abs(clamp(st[o + 3u], -1.0, 1.0) - v) + abs(clamp(st[o + 96u], -1.0, 1.0) - v);
            }
        }
    }
    nd[s] = best;
    sh[s] = crisp;
    st[NNALL + s] = best;
    st[NNALL + 64u + s] = bi;
    workgroupBarrier();
    if (s == 0u) {
        // the median distance
        var med = 0.0;
        for (var i = 0u; i < 64u; i++) {
            var below = 0u;
            for (var j = 0u; j < 64u; j++) { if (nd[j] < nd[i]) { below++; } }
            if (below == 32u) { med = nd[i]; }
        }
        var sel = 0u;
        var top = -1.0;
        for (var i = 0u; i < 64u; i++) {
            if (nd[i] >= med && sh[i] > top) { top = sh[i]; sel = i; }
        }
        pick = sel;
        st[MISC + 1u] = f32(sel);
        st[MISC + 2u] = nd[sel];
        st[MISC + 3u] = st[NNALL + 64u + sel];
        st[MISC + 5u] = 1.0;
        st[MISC + 6u] = med;
    }
    workgroupBarrier();
    let src = u32(st[NNALL + 64u + workgroupUniformLoad(&pick)]) * D;
    for (var i = s; i < D; i += 64u) { st[NNIMG + i] = pool[src + i]; }
}

@compute @workgroup_size(1)
fn k_met() {
    met[0] = st[MISC];
    met[1] = clamp(1.0 - st[MISC] / 0.25, 0.0, 1.0);
    met[2] = clk[12];
    met[3] = clk[11];
    met[4] = clk[9];
    met[5] = clk[10];
    met[6] = st[MISC + 1u];
    met[7] = st[MISC + 2u];
}
