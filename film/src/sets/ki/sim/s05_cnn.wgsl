// Scene 05's network on the GPU: a four-layer convolutional network (sizes
// in s05.rs) that looks at a 256x256 painting every frame and, from the
// dream on, climbs the gradient of what its deepest layers see (deep dream:
// octaves, jitter, and the zoom-and-swirl feedback of dream films). The
// per-layer passes (fwdN, bkN) are s05_layer.wgsl, filled in by s05.rs.
//
// st (gstate): header at 0 [dream, spread, step, octave, layer means x4,
// objective, mean |grad|, ..], channel means at 16, the painting RGB 256^2
// at PIC, the activations A1..A4, the network's input X.
// gr: the gradients G1..G4 (by pre-activation), GX (by input), TMP.
// cfg: [R the octave's size, jitter x, jitter y, stats, lr, swirl, zoom, 0].

@group(0) @binding(0) var<storage, read_write> st: array<f32>;
@group(0) @binding(1) var<storage, read> wt: array<f32>;
@group(0) @binding(2) var<storage, read_write> gr: array<f32>;
@group(0) @binding(3) var<storage, read_write> acc: array<atomic<u32>>;
@group(0) @binding(4) var<storage, read_write> mt: array<f32>;
@group(0) @binding(5) var<storage, read> cfg: array<f32>;
fn touch() { _ = st[0]; _ = wt[0]; _ = gr[0]; _ = atomicLoad(&acc[0]); _ = mt[0]; _ = cfg[0]; }

// The network's input at the octave's size: the painting averaged over
// blocks, shifted by the jitter (wrapping).
@compute @workgroup_size(8, 8, 1)
fn prep(@builtin(global_invocation_id) id: vec3<u32>) {
    touch();
    let r = u32(cfg[0]);
    if (id.x >= r || id.y >= r || id.z >= 3u) { return; }
    let s = 256u / r;
    let jx = u32(cfg[1]);
    let jy = u32(cfg[2]);
    var v = 0.0;
    for (var dy = 0u; dy < s; dy++) {
        for (var dx = 0u; dx < s; dx++) {
            let x = (id.x * s + dx + jx) & 255u;
            let y = (id.y * s + dy + jy) & 255u;
            v += st[PIC + id.z * 65536u + y * 256u + x];
        }
    }
    st[X + id.z * r * r + id.y * r + id.x] = v / f32(s * s);
}

// The objective: the sum of A4's squares (and LAM times A3's, in bk4).
@compute @workgroup_size(8, 8, 1)
fn seed(@builtin(global_invocation_id) id: vec3<u32>) {
    touch();
    let n = u32(cfg[0]) >> 4u;
    if (id.x >= n || id.y >= n || id.z >= 64u) { return; }
    let i = id.z * n * n + id.y * n + id.x;
    gr[G4 + i] = 2.0 * st[A4 + i];
}

// The mean size of the gradient at the input, for a normalised step.
var<workgroup> part: array<f32, 256>;
@compute @workgroup_size(256, 1, 1)
fn reduce(@builtin(local_invocation_index) li: u32) {
    touch();
    let r = u32(cfg[0]);
    let n = 3u * r * r;
    var s = 0.0;
    for (var i = li; i < n; i += 256u) { s += abs(gr[GX + i]); }
    part[li] = s;
    workgroupBarrier();
    for (var k = 128u; k > 0u; k >>= 1u) {
        if (li < k) { part[li] += part[li + k]; }
        workgroupBarrier();
    }
    if (li == 0u) { st[9] = part[0] / f32(n); }
}

fn gx_at(c: u32, x: i32, y: i32, r: i32) -> f32 {
    let xx = u32((x % r + r) % r);
    let yy = u32((y % r + r) % r);
    return gr[GX + c * u32(r * r) + yy * u32(r) + xx];
}

// The painting climbs: the octave's gradient, upsampled (bilinear) and
// shifted back by the jitter, a normalised step, kept in 0..1.
@compute @workgroup_size(8, 8, 1)
fn climb(@builtin(global_invocation_id) id: vec3<u32>) {
    touch();
    if (id.x >= 256u || id.y >= 256u) { return; }
    let r = i32(cfg[0]);
    let s = 256.0 / f32(r);
    let lx = f32((id.x + 256u - u32(cfg[1])) & 255u);
    let ly = f32((id.y + 256u - u32(cfg[2])) & 255u);
    let q = vec2<f32>((lx + 0.5) / s - 0.5, (ly + 0.5) / s - 0.5);
    let q0 = vec2<i32>(floor(q));
    let f = q - floor(q);
    let mean = max(st[9], 1e-12);
    let lr = cfg[4];
    // the gradient a little blurred (five taps), so the dream paints
    // shapes rather than grain, and a quarter of it shared by all colours
    var g = vec3<f32>(0.0);
    let offs = array<vec2<i32>, 5>(vec2<i32>(0, 0), vec2<i32>(1, 0), vec2<i32>(-1, 0), vec2<i32>(0, 1), vec2<i32>(0, -1));
    for (var k = 0u; k < 5u; k++) {
        let o = q0 + offs[k];
        let wk = select(0.125, 0.5, k == 0u);
        for (var c = 0u; c < 3u; c++) {
            g[c] += wk * mix(mix(gx_at(c, o.x, o.y, r), gx_at(c, o.x + 1, o.y, r), f.x),
                             mix(gx_at(c, o.x, o.y + 1, r), gx_at(c, o.x + 1, o.y + 1, r), f.x), f.y);
        }
    }
    g = mix(g, vec3<f32>((g.x + g.y + g.z) / 3.0), 0.25);
    for (var c = 0u; c < 3u; c++) {
        let i = PIC + c * 65536u + id.y * 256u + id.x;
        // and a slight decay towards grey (L2), so it never burns out to white
        st[i] = clamp(st[i] + lr * g[c] / mean - 0.002 * (st[i] - 0.42), 0.0, 1.0);
    }
}

fn pic(c: u32, x: i32, y: i32) -> f32 {
    return st[PIC + c * 65536u + u32(clamp(y, 0, 255)) * 256u + u32(clamp(x, 0, 255))];
}

// The dream film's feedback: each step the painting is drawn again a
// little nearer and turned, more at the centre than the rim (a swirl).
@compute @workgroup_size(8, 8, 1)
fn warp(@builtin(global_invocation_id) id: vec3<u32>) {
    touch();
    if (id.x >= 256u || id.y >= 256u) { return; }
    let p = vec2<f32>(id.xy) + 0.5 - 128.0;
    let a = cfg[5] * (1.0 - smoothstep(0.0, 180.0, length(p)));
    let cs = cos(a);
    let sn = sin(a);
    let q = vec2<f32>(cs * p.x - sn * p.y, sn * p.x + cs * p.y) / cfg[6] + 128.0 - 0.5;
    let q0 = vec2<i32>(floor(q));
    let f = q - floor(q);
    for (var c = 0u; c < 3u; c++) {
        let v = mix(mix(pic(c, q0.x, q0.y), pic(c, q0.x + 1, q0.y), f.x),
                    mix(pic(c, q0.x, q0.y + 1), pic(c, q0.x + 1, q0.y + 1), f.x), f.y);
        gr[TMP + c * 65536u + id.y * 256u + id.x] = v;
    }
}

// After the display pass: each channel's mean, each layer's mean, the
// objective; the sums are cleared for the next frame.
@compute @workgroup_size(64, 1, 1)
fn means(@builtin(local_invocation_index) li: u32) {
    touch();
    for (var ch = li; ch < 148u; ch += 64u) {
        var n = 16384.0;
        if (ch >= 12u) { n = 4096.0; }
        if (ch >= 36u) { n = 1024.0; }
        if (ch >= 84u) { n = 256.0; }
        st[16u + ch] = f32(atomicExchange(&acc[ch], 0u)) / (64.0 * n);
    }
    workgroupBarrier();
    if (li < 4u) {
        var lo = array<u32, 5>(0u, 12u, 36u, 84u, 148u);
        var s = 0.0;
        for (var ch = lo[li]; ch < lo[li + 1u]; ch++) { s += st[16u + ch]; }
        st[4u + li] = s / f32(lo[li + 1u] - lo[li]);
    }
    if (li == 0u) {
        let obj = f32(atomicExchange(&acc[150], 0u)) / (64.0 * 16384.0);
        st[8] = obj;
        mt[0] = 1.0 / (1.0 + obj);
        mt[5] = obj;
        mt[6] = st[9];
    }
}
