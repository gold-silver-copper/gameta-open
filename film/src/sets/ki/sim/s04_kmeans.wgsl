// Scene 04's k-means on the GPU (sim/s04.rs prefixes the constants N, K,
// GAL, NWG, the gstate layout and the hashes). A million stars from 24
// hidden galaxies; k-means++ picks the 24 seeds (each a star drawn with
// probability proportional to its squared distance from the seeds before
// it; greedy, as scikit-learn does it: of five such draws the one that
// lowers the loss most), then Lloyd's iterations: assign every star to its nearest centroid,
// move each centroid to the mean of its stars.

@group(0) @binding(0) var<storage, read_write> pts: array<vec4<f32>>;
// the cluster now | the cluster before << 8 (0xff: none yet)
@group(0) @binding(1) var<storage, read_write> lab: array<u32>;
// each star's squared distance to its nearest seed (k-means++)
@group(0) @binding(2) var<storage, read_write> aux: array<f32>;
// K x (x, y, z, n) fixed point offsets, K x GAL purity histogram, then the
// seeding's keys and picks (one each candidate), chosen star and seed count
@group(0) @binding(3) var<storage, read_write> sums: array<atomic<i32>>;
// per workgroup, 8 floats: squared distance sum, stars that changed, each
// candidate seed's squared distance sum
@group(0) @binding(4) var<storage, read_write> wsum: array<f32>;
@group(0) @binding(5) var<storage, read_write> st: array<f32>;
@group(0) @binding(6) var<storage, read_write> mt: array<f32>;
// the hidden galaxies, 16 floats each (s04.rs Galaxy::pack)
@group(0) @binding(7) var<storage, read_write> gal: array<f32>;
fn touch() { _ = pts[0]; _ = lab[0]; _ = aux[0]; _ = atomicLoad(&sums[0]); _ = wsum[0]; _ = st[0]; _ = mt[0]; _ = gal[0]; }

const HIST: u32 = 96u;
const SKEY: u32 = 672u;
const SPICK: u32 = 677u;
const SIDX: u32 = 682u;
const SJ: u32 = 683u;
const SUMS: u32 = 688u;
// candidates a seed (2 + ln K, scikit-learn's number)
const CAND: u32 = 5u;
const FIX: f32 = 64.0;
const BIG: i32 = 0x7fffffff;

fn g3(b: u32) -> vec3<f32> { return vec3<f32>(gal[b], gal[b + 1u], gal[b + 2u]); }

// A star of galaxy g: a spiral's bulge, logarithmic arms, the disk between
// them and a halo; an elliptical's core and halo. w: galaxy * 4 + part.
@compute @workgroup_size(256)
fn init(@builtin(global_invocation_id) id: vec3<u32>) {
    touch();
    let i = id.x;
    if (i >= N) { return; }
    var g = 0u;
    for (var j = 1u; j < GAL; j++) {
        if (f32(i) >= gal[j * 16u + 15u]) { g = j; }
    }
    let b = g * 16u;
    let c = g3(b);
    let r = gal[b + 3u];
    let nrm = g3(b + 4u);
    let ax = g3(b + 8u);
    let az = cross(nrm, ax);
    let arms = gal[b + 11u];
    let twist = gal[b + 12u];
    let phase = gal[b + 13u];
    let flat = gal[b + 14u];
    let u = rnd(i, 1u);
    var p = vec3<f32>(0.0);
    var part = 3u;
    let halo = normalize(vec3<f32>(gau(i, 11u), gau(i, 12u) * 0.75, gau(i, 13u)) + vec3<f32>(1e-4)) * r * (0.4 + 4.6 * pow(rnd(i, 14u), 1.7));
    if (gal[b + 7u] < 0.5) {
        if (u < 0.12) {
            p = vec3<f32>(gau(i, 2u), gau(i, 3u) * 0.55, gau(i, 4u)) * r * 0.2;
            part = 0u;
        } else if (u < 0.84) {
            let rr = r * (0.12 + min(-log(max(rnd(i, 5u), 1e-4)) * 0.6, 3.2));
            var th = rnd(i, 7u) * 6.2831853;
            part = 2u;
            if (rnd(i, 6u) < 0.74) {
                let arm = floor(rnd(i, 8u) * arms);
                th = phase + arm * 6.2831853 / arms + log(rr / r + 0.15) * twist + gau(i, 9u) * (0.1 + 0.07 * rr / r);
                part = 1u;
            }
            p = vec3<f32>(cos(th) * rr, gau(i, 10u) * r * 0.045 * (1.0 + rr / r), sin(th) * rr);
        } else {
            p = halo;
        }
    } else {
        if (u < 0.86) {
            let s = r * 0.38 * (0.3 + 1.4 * rnd(i, 15u) * rnd(i, 16u));
            p = vec3<f32>(gau(i, 2u), gau(i, 3u) * flat, gau(i, 4u)) * s;
            part = 0u;
        } else {
            p = halo;
        }
    }
    pts[i] = vec4<f32>(c + ax * p.x + nrm * p.y + az * p.z, f32(g * 4u + part));
    lab[i] = 0xffffu;
    aux[i] = 1e30;
}

// k-means++ begins with one star taken uniformly at random.
@compute @workgroup_size(1)
fn seed() {
    touch();
    for (var j = 0u; j < SUMS; j++) { atomicStore(&sums[j], 0); }
    for (var c = 0u; c < CAND; c++) {
        atomicStore(&sums[SKEY + c], BIG);
        atomicStore(&sums[SPICK + c], BIG);
    }
    atomicStore(&sums[SIDX], i32(pcg(0x5eed04u) % N));
    for (var j = 16u; j < IMG; j++) { st[j] = 0.0; }
    mt[0] = 0.0; mt[1] = 0.0; mt[4] = 1.0; mt[5] = 0.0;
}

var<workgroup> red: array<f32, 256>;

fn reduce(li: u32) {
    for (var s = 128u; s > 0u; s >>= 1u) {
        workgroupBarrier();
        if (li < s) { red[li] += red[li + s]; }
    }
    workgroupBarrier();
}

fn key(i: u32, m: f32, j: u32, c: u32) -> f32 {
    return -log(max(rnd(i, 1000u + j * 8u + c), 1e-12)) / max(m, 1e-12);
}

// k-means++: every star's distance to its nearest seed so far, and five
// races, each won by a star drawn in proportion to that distance squared
// (the smallest exponential clock -log(u) / d^2 wins).
@compute @workgroup_size(256)
fn pp_dist(@builtin(global_invocation_id) id: vec3<u32>, @builtin(local_invocation_index) li: u32, @builtin(workgroup_id) wg: vec3<u32>) {
    touch();
    let j = u32(atomicLoad(&sums[SJ]));
    let s = pts[u32(atomicLoad(&sums[SIDX]))].xyz;
    let i = id.x;
    var m = 0.0;
    if (i < N) {
        let d = pts[i].xyz - s;
        m = min(aux[i], dot(d, d));
        aux[i] = m;
        if (j + 1u < K) {
            for (var c = 0u; c < CAND; c++) { atomicMin(&sums[SKEY + c], bitcast<i32>(key(i, m, j, c))); }
        }
    }
    red[li] = m;
    reduce(li);
    if (li == 0u) { wsum[wg.x * 8u] = red[0]; }
}

// Each race's winner (the lowest index, should two tie).
@compute @workgroup_size(256)
fn pp_pick(@builtin(global_invocation_id) id: vec3<u32>) {
    touch();
    let i = id.x;
    if (i >= N) { return; }
    let j = u32(atomicLoad(&sums[SJ]));
    for (var c = 0u; c < CAND; c++) {
        if (bitcast<i32>(key(i, aux[i], j, c)) == atomicLoad(&sums[SKEY + c])) { atomicMin(&sums[SPICK + c], i32(i)); }
    }
}

// What the loss would be with each candidate as the next seed.
@compute @workgroup_size(256)
fn pp_eval(@builtin(global_invocation_id) id: vec3<u32>, @builtin(local_invocation_index) li: u32, @builtin(workgroup_id) wg: vec3<u32>) {
    touch();
    let i = id.x;
    var p = vec3<f32>(0.0);
    var m = 0.0;
    if (i < N) { p = pts[i].xyz; m = aux[i]; }
    for (var c = 0u; c < CAND; c++) {
        let d = p - pts[u32(clamp(atomicLoad(&sums[SPICK + c]), 0, i32(N - 1u)))].xyz;
        red[li] = select(0.0, min(m, dot(d, d)), i < N);
        reduce(li);
        if (li == 0u) { wsum[wg.x * 8u + 2u + c] = red[0]; }
        workgroupBarrier();
    }
}

// The seed just chosen becomes centroid j; the loss k-means++ has reached
// with j + 1 seeds is kept for the readout; the best candidate is next.
@compute @workgroup_size(256)
fn pp_next(@builtin(local_invocation_index) li: u32) {
    touch();
    let j = u32(atomicLoad(&sums[SJ]));
    var best = 0u;
    var low = 1e38;
    for (var c = 0u; c < CAND + 1u; c++) {
        var s = 0.0;
        for (var w = li; w < NWG; w += 256u) { s += wsum[w * 8u + select(c + 1u, 0u, c == 0u)]; }
        red[li] = s;
        reduce(li);
        let total = red[0];
        workgroupBarrier();
        if (c == 0u) {
            if (li == 0u) { st[SEEDLOSS + j] = total / f32(N); }
        } else if (total < low) {
            low = total;
            best = c - 1u;
        }
    }
    if (li == 0u) {
        let c = pts[u32(atomicLoad(&sums[SIDX]))].xyz;
        let b = CEN + j * 8u;
        st[b] = c.x; st[b + 1u] = c.y; st[b + 2u] = c.z; st[b + 3u] = 0.0;
        st[b + 4u] = c.x; st[b + 5u] = c.y; st[b + 6u] = c.z; st[b + 7u] = 0.0;
        for (var t = 0u; t < TRAIL; t++) {
            let a = TR + (j * TRAIL + t) * 4u;
            st[a] = c.x; st[a + 1u] = c.y; st[a + 2u] = c.z;
        }
        atomicStore(&sums[SIDX], clamp(atomicLoad(&sums[SPICK + best]), 0, i32(N - 1u)));
        for (var k = 0u; k < CAND; k++) {
            atomicStore(&sums[SKEY + k], BIG);
            atomicStore(&sums[SPICK + k], BIG);
        }
        atomicStore(&sums[SJ], i32(j + 1u));
    }
}

var<workgroup> wc: array<vec3<f32>, 24>;
var<workgroup> ws: array<atomic<i32>, 96>;
var<workgroup> wh: array<atomic<i32>, 576>;
var<workgroup> wn: atomic<u32>;

// Assignment: each star to its nearest centroid, summed per cluster.
@compute @workgroup_size(256)
fn assign(@builtin(global_invocation_id) id: vec3<u32>, @builtin(local_invocation_index) li: u32, @builtin(workgroup_id) wg: vec3<u32>) {
    touch();
    if (li < K) { wc[li] = vec3<f32>(st[CEN + li * 8u], st[CEN + 1u + li * 8u], st[CEN + 2u + li * 8u]); }
    if (li < 96u) { atomicStore(&ws[li], 0); }
    for (var j = li; j < 576u; j += 256u) { atomicStore(&wh[j], 0); }
    if (li == 0u) { atomicStore(&wn, 0u); }
    workgroupBarrier();
    let i = id.x;
    var bd = 0.0;
    if (i < N) {
        let p = pts[i];
        var best = 0u;
        bd = 1e30;
        for (var k = 0u; k < K; k++) {
            let d = p.xyz - wc[k];
            let dd = dot(d, d);
            if (dd < bd) { bd = dd; best = k; }
        }
        let old = lab[i] & 0xffu;
        if (old != best) { atomicAdd(&wn, 1u); }
        lab[i] = best | (old << 8u);
        let q = (p.xyz - wc[best]) * FIX;
        atomicAdd(&ws[best * 4u], i32(round(q.x)));
        atomicAdd(&ws[best * 4u + 1u], i32(round(q.y)));
        atomicAdd(&ws[best * 4u + 2u], i32(round(q.z)));
        atomicAdd(&ws[best * 4u + 3u], 1);
        atomicAdd(&wh[best * GAL + u32(p.w) / 4u], 1);
    }
    red[li] = bd;
    reduce(li);
    if (li < 96u) {
        let v = atomicLoad(&ws[li]);
        if (v != 0) { atomicAdd(&sums[li], v); }
    }
    for (var j = li; j < 576u; j += 256u) {
        let v = atomicLoad(&wh[j]);
        if (v != 0) { atomicAdd(&sums[HIST + j], v); }
    }
    if (li == 0u) {
        wsum[wg.x * 8u] = red[0];
        wsum[wg.x * 8u + 1u] = f32(atomicLoad(&wn));
    }
}

var<workgroup> wtop: array<i32, 24>;
var<workgroup> wmove: array<f32, 24>;

// Update: each centroid to the mean of its stars; the loss, purity and
// how much changed, for the readout; then the sums cleared.
@compute @workgroup_size(256)
fn update(@builtin(local_invocation_index) li: u32) {
    touch();
    var cnt = 0;
    var off = vec3<f32>(0.0);
    var top = 0;
    if (li < K) {
        cnt = atomicLoad(&sums[li * 4u + 3u]);
        off = vec3<f32>(f32(atomicLoad(&sums[li * 4u])), f32(atomicLoad(&sums[li * 4u + 1u])), f32(atomicLoad(&sums[li * 4u + 2u])));
        for (var g = 0u; g < GAL; g++) { top = max(top, atomicLoad(&sums[HIST + li * GAL + g])); }
        wtop[li] = top;
    }
    var s = 0.0;
    var ch = 0.0;
    for (var w = li; w < NWG; w += 256u) { s += wsum[w * 8u]; ch += wsum[w * 8u + 1u]; }
    red[li] = s;
    reduce(li);
    let loss = red[0];
    workgroupBarrier();
    red[li] = ch;
    reduce(li);
    let changed = red[0];
    if (li < K) {
        let b = CEN + li * 8u;
        let c = vec3<f32>(st[b], st[b + 1u], st[b + 2u]);
        var m = c;
        if (cnt > 0) { m = c + off / (FIX * f32(cnt)); }
        let moved = length(m - c);
        wmove[li] = moved;
        for (var t = TRAIL - 1u; t > 0u; t--) {
            let a = TR + (li * TRAIL + t) * 4u;
            st[a] = st[a - 4u]; st[a + 1u] = st[a - 3u]; st[a + 2u] = st[a - 2u];
        }
        let a = TR + li * TRAIL * 4u;
        st[a] = c.x; st[a + 1u] = c.y; st[a + 2u] = c.z;
        st[b + 4u] = c.x; st[b + 5u] = c.y; st[b + 6u] = c.z; st[b + 7u] = moved;
        st[b] = m.x; st[b + 1u] = m.y; st[b + 2u] = m.z; st[b + 3u] = f32(cnt);
    }
    workgroupBarrier();
    if (li == 0u) {
        var travel = 0.0;
        var hits = 0;
        for (var j = 0u; j < K; j++) { travel += wmove[j]; hits += wtop[j]; }
        mt[0] = loss / f32(N);
        mt[1] = f32(hits) / f32(N);
        mt[4] = changed / f32(N);
        mt[5] = travel;
    }
    storageBarrier();
    workgroupBarrier();
    for (var j = li; j < SKEY; j += 256u) { atomicStore(&sums[j], 0); }
}

// Before the first assignment the readout shows the loss of the seeds lit so far.
@compute @workgroup_size(1)
fn meter() {
    touch();
    if (st[15] < 0.5) {
        mt[0] = st[SEEDLOSS + u32(clamp(st[12] - 1.0, 0.0, f32(K - 1u)))];
        mt[1] = 0.0;
    }
}
