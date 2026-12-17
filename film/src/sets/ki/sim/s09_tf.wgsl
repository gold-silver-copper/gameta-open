// Scene 09's transformer, trained live: character level, two blocks, each
// four-head causal self-attention (heads of width 8) then a ReLU MLP of
// 128, both residual; d = 32, context 32, a vocabulary of 32 letters,
// 28000 parameters. One workgroup a sequence runs the forward and the
// backward pass by hand; `adam` sums the batch's gradients and steps.
// `see` reads one window (its attention, every head, for the picture),
// `gen` writes a line, `write` writes the sentence and keeps, for each
// letter it writes, every head's attention over the letters before it.

const V: u32 = 32u;
const C: u32 = 32u;   // context
const E: u32 = 32u;   // width d
const NH: u32 = 4u;   // heads
const HD: u32 = 8u;   // a head's width
const H: u32 = 128u;  // MLP hidden
const NL: u32 = 2u;   // blocks
const B: u32 = 32u;   // batch
const SC: f32 = 0.35355339; // 1/sqrt(HD)
// the parameters: embeddings, then each block, then the read-out
const P_E: u32 = 0u;
const P_P: u32 = 1024u;
const P_L: u32 = 2048u;
const LS: u32 = 12448u;
const L_Q: u32 = 0u;
const L_K: u32 = 1024u;
const L_V: u32 = 2048u;
const L_O: u32 = 3072u;
const L_W1: u32 = 4096u;
const L_B1: u32 = 8192u;
const L_W2: u32 = 8320u;
const L_B2: u32 = 12416u;
const P_U: u32 = 26944u;
const P_BU: u32 = 27968u;
const NP: u32 = 28000u;
// the big buffer: parameters, Adam's two moments, a gradient a sequence,
// scratch a sequence (B for training, one more for vis and gen)
const O_M: u32 = 28000u;
const O_V: u32 = 56000u;
const O_G: u32 = 84000u;
const O_S: u32 = 980000u; // O_G + B * NP
const SCR: u32 = 45064u;
const S_LOSS: u32 = 45056u;
// scratch: the embedded input, then each block's activations, the
// probabilities, and the backward pass's (shared by the blocks)
const S_X0: u32 = 0u;
const S_LY: u32 = 1024u;
const LB: u32 = 14336u;
const Y_Q: u32 = 0u;
const Y_K: u32 = 1024u;
const Y_V: u32 = 2048u;
const Y_A: u32 = 3072u;   // NH x C x C
const Y_Z: u32 = 7168u;
const Y_H: u32 = 8192u;
const Y_M: u32 = 9216u;   // C x H
const Y_OUT: u32 = 13312u;
const S_L: u32 = 29696u;  // C x V
const S_DX: u32 = 30720u;
const S_DH: u32 = 31744u;
const S_DM: u32 = 32768u; // C x H
const S_DZ: u32 = 36864u;
const S_DA: u32 = 37888u; // NH x C x C
const S_DQ: u32 = 41984u;
const S_DK: u32 = 43008u;
const S_DV: u32 = 44032u;
// vis: the window's letters, its attention (block, head, row, column), the
// lines, the expected letters and how sure, the lines written, then the
// sentence: its length, its letters, and each letter's attention back
// (block, head, letters back 1..32)
const VA: u32 = 32u;
const VL: u32 = 8224u;
const VX: u32 = 8736u;
const VN: u32 = 8800u;
const VT: u32 = 8808u;
const VW: u32 = 8872u;
const PROMPT: u32 = 13u;
const SMAX: u32 = 56u;

@group(0) @binding(0) var<storage, read_write> w: array<f32>;
@group(0) @binding(1) var<storage, read> corpus: array<f32>;
@group(0) @binding(2) var<storage, read_write> vis: array<f32>;
@group(0) @binding(3) var<storage, read> prm: array<f32>;
@group(0) @binding(4) var<storage, read_write> met: array<f32>;

var<workgroup> tok: array<u32, 33>;
var<workgroup> red: array<f32, 256>;
var<workgroup> red2: array<f32, 256>;
var<workgroup> wn: u32;

fn pcg(v: u32) -> u32 {
    let s = v * 747796405u + 2891336453u;
    let x = ((s >> ((s >> 28u) + 4u)) ^ s) * 277803737u;
    return (x >> 22u) ^ x;
}

fn sync() { storageBarrier(); workgroupBarrier(); }

// out[n×m] (+)= A[n×k] · B[k×m]; A or B read transposed from storage.
fn mm(lid: u32, out: u32, a: u32, b: u32, n: u32, k: u32, m: u32, ta: bool, tb: bool, acc: bool) {
    let ar = select(k, 1u, ta);
    let aj = select(1u, n, ta);
    let bj = select(m, 1u, tb);
    let bc = select(1u, k, tb);
    for (var e = lid; e < n * m; e += 256u) {
        let r = e / m;
        let c = e % m;
        var s = 0.0;
        for (var j = 0u; j < k; j++) {
            s += w[a + r * ar + j * aj] * w[b + j * bj + c * bc];
        }
        if (acc) { w[out + e] += s; } else { w[out + e] = s; }
    }
    sync();
}

fn cp(lid: u32, dst: u32, src: u32, n: u32) {
    for (var e = lid; e < n; e += 256u) { w[dst + e] = w[src + e]; }
    sync();
}

// Block l's input: the embedded letters, or the block before's output.
fn lin(s: u32, l: u32) -> u32 {
    if (l == 0u) { return s + S_X0; }
    return s + S_LY + (l - 1u) * LB + Y_OUT;
}

// Block l forward, in scratch s.
fn k_block(lid: u32, s: u32, l: u32) {
    let x = lin(s, l);
    let y = s + S_LY + l * LB;
    let p = P_L + l * LS;
    mm(lid, y + Y_Q, x, p + L_Q, C, E, E, false, false, false);
    mm(lid, y + Y_K, x, p + L_K, C, E, E, false, false, false);
    mm(lid, y + Y_V, x, p + L_V, C, E, E, false, false, false);
    // causal attention, a row of a head a thread
    if (lid < NH * C) {
        let h = lid / C;
        let t = lid % C;
        let ar = y + Y_A + h * C * C + t * C;
        var mx = -1e30;
        for (var u2 = 0u; u2 <= t; u2++) {
            var d = 0.0;
            for (var i = 0u; i < HD; i++) { d += w[y + Y_Q + t * E + h * HD + i] * w[y + Y_K + u2 * E + h * HD + i]; }
            d *= SC;
            w[ar + u2] = d;
            mx = max(mx, d);
        }
        var sum = 0.0;
        for (var u2 = 0u; u2 < C; u2++) {
            var v = 0.0;
            if (u2 <= t) { v = exp(w[ar + u2] - mx); }
            w[ar + u2] = v;
            sum += v;
        }
        for (var u2 = 0u; u2 <= t; u2++) { w[ar + u2] /= sum; }
    }
    sync();
    for (var e = lid; e < C * E; e += 256u) {
        let t = e / E;
        let c = e % E;
        let ar = y + Y_A + (c / HD) * C * C + t * C;
        var z = 0.0;
        for (var u2 = 0u; u2 <= t; u2++) { z += w[ar + u2] * w[y + Y_V + u2 * E + c]; }
        w[y + Y_Z + e] = z;
    }
    sync();
    // h = x + z Wo
    cp(lid, y + Y_H, x, C * E);
    mm(lid, y + Y_H, y + Y_Z, p + L_O, C, E, E, false, false, true);
    // m = relu(h W1 + b1)
    mm(lid, y + Y_M, y + Y_H, p + L_W1, C, E, H, false, false, false);
    for (var e = lid; e < C * H; e += 256u) { w[y + Y_M + e] = max(w[y + Y_M + e] + w[p + L_B1 + e % H], 0.0); }
    sync();
    // out = h + m W2 + b2
    for (var e = lid; e < C * E; e += 256u) { w[y + Y_OUT + e] = w[y + Y_H + e] + w[p + L_B2 + e % E]; }
    sync();
    mm(lid, y + Y_OUT, y + Y_M, p + L_W2, C, H, E, false, false, true);
}

// The forward pass of tok[0..C] in scratch s: probabilities at S_L.
fn forward(lid: u32, s: u32) {
    for (var e = lid; e < C * E; e += 256u) {
        let t = e / E;
        let i = e % E;
        w[s + S_X0 + e] = w[P_E + tok[t] * E + i] + w[P_P + e];
    }
    sync();
    for (var l = 0u; l < NL; l++) { k_block(lid, s, l); }
    mm(lid, s + S_L, lin(s, NL), P_U, C, E, V, false, false, false);
    if (lid < C) {
        let t = lid;
        var mx = -1e30;
        for (var c = 0u; c < V; c++) { mx = max(mx, w[s + S_L + t * V + c] + w[P_BU + c]); }
        var sum = 0.0;
        for (var c = 0u; c < V; c++) {
            let v = exp(w[s + S_L + t * V + c] + w[P_BU + c] - mx);
            w[s + S_L + t * V + c] = v;
            sum += v;
        }
        for (var c = 0u; c < V; c++) { w[s + S_L + t * V + c] /= sum; }
    }
    sync();
}

// Block l backward: from dOut at S_DX to the gradient of its weights (in
// g) and dIn back at S_DX.
fn k_back(lid: u32, s: u32, g: u32, l: u32) {
    let x = lin(s, l);
    let y = s + S_LY + l * LB;
    let p = P_L + l * LS;
    let gp = g + P_L + l * LS;
    // the MLP: dW2 = mᵀ dout, db2, dm = dout W2ᵀ ⊙ [m > 0]
    mm(lid, gp + L_W2, y + Y_M, s + S_DX, H, C, E, true, false, false);
    for (var i = lid; i < E; i += 256u) {
        var t2 = 0.0;
        for (var t = 0u; t < C; t++) { t2 += w[s + S_DX + t * E + i]; }
        w[gp + L_B2 + i] = t2;
    }
    mm(lid, s + S_DM, s + S_DX, p + L_W2, C, E, H, false, true, false);
    for (var e = lid; e < C * H; e += 256u) { if (w[y + Y_M + e] <= 0.0) { w[s + S_DM + e] = 0.0; } }
    sync();
    mm(lid, gp + L_W1, y + Y_H, s + S_DM, E, C, H, true, false, false);
    for (var i = lid; i < H; i += 256u) {
        var t2 = 0.0;
        for (var t = 0u; t < C; t++) { t2 += w[s + S_DM + t * H + i]; }
        w[gp + L_B1 + i] = t2;
    }
    // dh = dout + dm W1ᵀ
    cp(lid, s + S_DH, s + S_DX, C * E);
    mm(lid, s + S_DH, s + S_DM, p + L_W1, C, H, E, false, true, true);
    // attention out: dWo = zᵀ dh, dz = dh Woᵀ
    mm(lid, gp + L_O, y + Y_Z, s + S_DH, E, C, E, true, false, false);
    mm(lid, s + S_DZ, s + S_DH, p + L_O, C, E, E, false, true, false);
    // da = dz vᵀ (a head's columns), dv = aᵀ dz
    for (var e = lid; e < NH * C * C; e += 256u) {
        let h = e / (C * C);
        let t = (e / C) % C;
        let u2 = e % C;
        var d = 0.0;
        if (u2 <= t) {
            for (var i = 0u; i < HD; i++) { d += w[s + S_DZ + t * E + h * HD + i] * w[y + Y_V + u2 * E + h * HD + i]; }
        }
        w[s + S_DA + e] = d;
    }
    for (var e = lid; e < C * E; e += 256u) {
        let u2 = e / E;
        let c = e % E;
        let ah = y + Y_A + (c / HD) * C * C;
        var d = 0.0;
        for (var t = u2; t < C; t++) { d += w[ah + t * C + u2] * w[s + S_DZ + t * E + c]; }
        w[s + S_DV + e] = d;
    }
    sync();
    // the softmax's backward, a row of a head a thread
    if (lid < NH * C) {
        let h = lid / C;
        let t = lid % C;
        let ar = h * C * C + t * C;
        var ad = 0.0;
        for (var u2 = 0u; u2 <= t; u2++) { ad += w[y + Y_A + ar + u2] * w[s + S_DA + ar + u2]; }
        for (var u2 = 0u; u2 <= t; u2++) {
            w[s + S_DA + ar + u2] = w[y + Y_A + ar + u2] * (w[s + S_DA + ar + u2] - ad) * SC;
        }
    }
    sync();
    // dq = ds k, dk = dsᵀ q (a head's columns)
    for (var e = lid; e < C * E; e += 256u) {
        let r = e / E;
        let c = e % E;
        let dh = s + S_DA + (c / HD) * C * C;
        var dq = 0.0;
        for (var u2 = 0u; u2 <= r; u2++) { dq += w[dh + r * C + u2] * w[y + Y_K + u2 * E + c]; }
        var dk = 0.0;
        for (var t = r; t < C; t++) { dk += w[dh + t * C + r] * w[y + Y_Q + t * E + c]; }
        w[s + S_DQ + e] = dq;
        w[s + S_DK + e] = dk;
    }
    sync();
    mm(lid, gp + L_Q, x, s + S_DQ, E, C, E, true, false, false);
    mm(lid, gp + L_K, x, s + S_DK, E, C, E, true, false, false);
    mm(lid, gp + L_V, x, s + S_DV, E, C, E, true, false, false);
    // din = dh + dq Wqᵀ + dk Wkᵀ + dv Wvᵀ
    cp(lid, s + S_DX, s + S_DH, C * E);
    mm(lid, s + S_DX, s + S_DQ, p + L_Q, C, E, E, false, true, true);
    mm(lid, s + S_DX, s + S_DK, p + L_K, C, E, E, false, true, true);
    mm(lid, s + S_DX, s + S_DV, p + L_V, C, E, E, false, true, true);
}

@compute @workgroup_size(256)
fn train(@builtin(workgroup_id) wg: vec3<u32>, @builtin(local_invocation_id) li: vec3<u32>) {
    let lid = li.x;
    let b = wg.x;
    let s = O_S + b * SCR;
    let g = O_G + b * NP;
    let n = u32(prm[1]);
    if (lid <= C) {
        let start = pcg(u32(prm[0]) * 7919u + b * 104729u + 17u) % (n - C - 1u);
        tok[lid] = u32(corpus[start + lid]);
    }
    workgroupBarrier();
    forward(lid, s);
    // the loss and dlogits = (p - onehot) / (B·C)
    if (lid < C) {
        let y = tok[lid + 1u];
        let p = w[s + S_L + lid * V + y];
        red[lid] = -log(max(p, 1e-9));
        var best = 0u;
        for (var c = 1u; c < V; c++) { if (w[s + S_L + lid * V + c] > w[s + S_L + lid * V + best]) { best = c; } }
        red2[lid] = select(0.0, 1.0, best == y);
    }
    workgroupBarrier();
    if (lid == 0u) {
        var l = 0.0;
        var a = 0.0;
        for (var t = 0u; t < C; t++) { l += red[t]; a += red2[t]; }
        w[s + S_LOSS] = l / f32(C);
        w[s + S_LOSS + 1u] = a / f32(C);
    }
    let sc = 1.0 / f32(B * C);
    for (var e = lid; e < C * V; e += 256u) {
        let t = e / V;
        let c = e % V;
        w[s + S_L + e] = (w[s + S_L + e] - select(0.0, 1.0, c == tok[t + 1u])) * sc;
    }
    sync();
    // the read-out: dWu = outᵀ dl, dbu, dout = dl Wuᵀ
    let top = lin(s, NL);
    mm(lid, g + P_U, top, s + S_L, E, C, V, true, false, false);
    for (var c = lid; c < V; c += 256u) {
        var t2 = 0.0;
        for (var t = 0u; t < C; t++) { t2 += w[s + S_L + t * V + c]; }
        w[g + P_BU + c] = t2;
    }
    mm(lid, s + S_DX, s + S_L, P_U, C, V, E, false, true, false);
    for (var l = NL; l > 0u; l--) { k_back(lid, s, g, l - 1u); }
    // the embeddings: each letter's row gathers its positions; positions direct
    for (var e = lid; e < V * E; e += 256u) {
        let c = e / E;
        let i = e % E;
        var t2 = 0.0;
        for (var t = 0u; t < C; t++) { if (tok[t] == c) { t2 += w[s + S_DX + t * E + i]; } }
        w[g + P_E + e] = t2;
        w[g + P_P + e] = w[s + S_DX + e];
    }
}

@compute @workgroup_size(256)
fn adam(@builtin(global_invocation_id) gid: vec3<u32>) {
    let i = gid.x;
    if (i == 0u) {
        var l = 0.0;
        var a = 0.0;
        for (var b = 0u; b < B; b++) { l += w[O_S + b * SCR + S_LOSS]; a += w[O_S + b * SCR + S_LOSS + 1u]; }
        // smoothed over the steps, for the picture and the score
        if (prm[6] > 0.5) {
            let k = select(0.1, 1.0, prm[0] < 1.0);
            met[0] = mix(met[0], l / f32(B), k);
            met[1] = mix(met[1], a / f32(B), k);
            met[2] = prm[0] + 1.0;
        }
        // the event: a line written, or a letter of the sentence
        let n = vis[VN] - f32(PROMPT);
        let r = prm[7] * n;
        met[3] = select(prm[5], 1.0 - fract(r), prm[7] > 0.0 && n > 0.0 && r < n);
        met[4] = prm[4];
        met[5] = prm[7];
    }
    if (i >= NP || prm[6] < 0.5) { return; }
    var gsum = 0.0;
    for (var b = 0u; b < B; b++) { gsum += w[O_G + b * NP + i]; }
    gsum = clamp(gsum, -1.0, 1.0);
    let step = prm[0] + 1.0;
    let lr = prm[2];
    let m = 0.9 * w[O_M + i] + 0.1 * gsum;
    let v = 0.99 * w[O_V + i] + 0.01 * gsum * gsum;
    w[O_M + i] = m;
    w[O_V + i] = v;
    let mh = m / (1.0 - pow(0.9, step));
    let vh = v / (1.0 - pow(0.99, step));
    w[i] -= lr * mh / (sqrt(vh) + 1e-8);
}

// The window the picture reads (C letters from prm[3]): its letters, every
// head's attention, what it expects next and how sure, into vis.
@compute @workgroup_size(256)
fn see(@builtin(local_invocation_id) li: vec3<u32>) {
    let lid = li.x;
    let s = O_S + B * SCR;
    if (lid < C) { tok[lid] = u32(corpus[u32(prm[3]) + lid]); }
    workgroupBarrier();
    forward(lid, s);
    for (var e = lid; e < NL * NH * C * C; e += 256u) {
        let l = e / (NH * C * C);
        vis[VA + e] = w[s + S_LY + l * LB + Y_A + e % (NH * C * C)];
    }
    if (lid < C) {
        vis[lid] = f32(tok[lid]);
        var best = 0u;
        for (var c = 1u; c < V; c++) { if (w[s + S_L + lid * V + c] > w[s + S_L + lid * V + best]) { best = c; } }
        vis[VX + lid] = f32(best);
        vis[VX + C + lid] = w[s + S_L + lid * V + best];
    }
}

// Samples the next letter after position `last` at temperature 1/inv.
fn draw_next(s: u32, last: u32, seed: u32, inv: f32) -> u32 {
    var r = f32(pcg(seed) >> 8u) / 16777216.0;
    var z = 0.0;
    for (var c = 0u; c < V; c++) { z += pow(w[s + S_L + last * V + c], inv); }
    var pick = V - 1u;
    for (var c = 0u; c < V; c++) {
        r -= pow(w[s + S_L + last * V + c], inv) / z;
        if (r <= 0.0) { pick = c; break; }
    }
    return pick;
}

// How many letters a line of vis already holds (from o, at most m), the
// same for the whole workgroup; m + 1 when `done`.
fn held(lid: u32, o: u32, m: u32, done: bool) -> u32 {
    if (lid == 0u) {
        var n = 0u;
        while (n < m && vis[o + n] >= 0.0) { n += 1u; }
        wn = select(n, m + 1u, done);
    }
    return workgroupUniformLoad(&wn);
}

// tok gets the last (at most C) of the n letters at vis[o..]; the rest
// spaces. Returns where the newest is.
fn load(lid: u32, o: u32, n: u32) -> u32 {
    let k = min(n, C);
    if (lid < C) { tok[lid] = select(30u, u32(vis[o + n - k + lid]), lid < k); }
    workgroupBarrier();
    return k - 1u;
}

// One more letter of line prm[4] % 8 of vis, from the prompt "die ",
// sampled at temperature 0.7: a dispatch a letter, so no dispatch is long.
@compute @workgroup_size(256)
fn gen(@builtin(local_invocation_id) li: vec3<u32>) {
    let lid = li.x;
    let s = O_S + B * SCR;
    let line = u32(prm[4]) % 8u;
    let o = VL + line * 64u;
    let n = held(lid, o, 60u, false);
    if (n == 0u) {
        if (lid == 0u) {
            vis[o] = 3.0; vis[o + 1u] = 8.0; vis[o + 2u] = 4.0; vis[o + 3u] = 30.0;
            vis[VN + 7u] = prm[4];
        }
        return;
    }
    if (n >= 60u) { return; }
    let last = load(lid, o, n);
    forward(lid, s);
    if (lid == 0u) {
        vis[o + n] = f32(draw_next(s, last, n * 131u + u32(prm[4]) * 977u + 5u, 1.0 / 0.7));
    }
}

// The sentence: from the prompt "die maschine ", a letter a dispatch at
// temperature 0.6 until a full stop (or SMAX letters, then cut to its
// last whole word). For each letter it
// writes, every head's attention from the letter before it (the query that
// chose it) back over the context, by distance: 0 that letter itself.
// vis[VN + 1] is 1 once it is done.
@compute @workgroup_size(256)
fn scribe(@builtin(local_invocation_id) li: vec3<u32>) {
    let lid = li.x;
    let s = O_S + B * SCR;
    let n = held(lid, VT, SMAX, vis[VN + 1u] > 0.5);
    if (n >= SMAX) { return; }
    if (n == 0u) {
        for (var e = lid; e < SMAX * 256u; e += 256u) { vis[VW + e] = 0.0; }
        if (lid == 0u) {
            let pr = array<u32, 13>(3u, 8u, 4u, 30u, 12u, 0u, 18u, 2u, 7u, 8u, 13u, 4u, 30u);
            for (var i = 0u; i < PROMPT; i++) { vis[VT + i] = f32(pr[i]); }
            vis[VN] = f32(SMAX);
        }
        return;
    }
    let last = load(lid, VT, n);
    forward(lid, s);
    // lid: block, head, letters back
    let l = lid / (NH * C);
    let h = (lid / C) % NH;
    let d = lid % C;
    var a = 0.0;
    if (d <= last) { a = w[s + S_LY + l * LB + Y_A + h * C * C + last * C + last - d]; }
    vis[VW + n * 256u + lid] = a;
    if (lid == 0u) {
        let pick = draw_next(s, last, n * 613u + 29u, 1.0 / 0.6);
        vis[VT + n] = f32(pick);
        if (pick == 31u && n >= PROMPT + 16u) {
            vis[VN] = f32(n + 1u);
            vis[VN + 1u] = 1.0;
        } else if (n + 1u >= SMAX) {
            // no full stop in time: it ends at its last whole word
            var e = n;
            while (e > PROMPT && vis[VT + e] != 30.0) { e -= 1u; }
            vis[VN] = f32(e);
            vis[VN + 1u] = 1.0;
        }
    }
}

// Fresh weights: small random numbers, zero biases and moments; the
// blocks' outputs start small so the residual stream starts calm.
@compute @workgroup_size(256)
fn init(@builtin(global_invocation_id) gid: vec3<u32>) {
    let i = gid.x;
    if (i >= O_G) { return; }
    if (i >= NP) { w[i] = 0.0; return; }
    let r = f32(pcg(i * 3u + 11u) >> 8u) / 16777216.0 * 2.0 - 1.0;
    var sc = 0.3;
    if (i >= P_L && i < P_U) {
        let k = (i - P_L) % LS;
        if (k < L_O) { sc = 0.3; }
        else if (k < L_W1) { sc = 0.12; }
        else if (k < L_B1) { sc = 0.3; }
        else if (k < L_W2) { sc = 0.0; }
        else if (k < L_B2) { sc = 0.08; }
        else { sc = 0.0; }
    }
    if (i >= P_U && i < P_BU) { sc = 0.2; }
    if (i >= P_BU) { sc = 0.0; }
    w[i] = r * sc;
    if (i == 0u) { met[0] = 3.4657; met[1] = 0.0; met[2] = 0.0; met[3] = 0.0; }
}
