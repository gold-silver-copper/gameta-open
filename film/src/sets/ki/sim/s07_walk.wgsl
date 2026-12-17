// Scene 07's walkers on the GPU (sim/s07.rs prefixes the constants: the
// sizes, the state's layout, the springs SA/SB). The same physics, genes
// and selection as the CPU's Body and Evolution in s07.rs.

@group(0) @binding(0) var<storage, read_write> st: array<f32>;
@group(0) @binding(1) var<storage, read_write> mt: array<f32>;
fn touch() { _ = st[0]; _ = mt[0]; }

fn pcg(v: u32) -> u32 {
    let s = v * 747796405u + 2891336453u;
    let w = ((s >> ((s >> 28u) + 4u)) ^ s) * 277803737u;
    return (w >> 22u) ^ w;
}
fn rnd(a: u32, b: u32) -> f32 { return f32(pcg(pcg(a) ^ (b * 0x9e3779b9u)) >> 8u) / 16777216.0; }
fn gau(a: u32, b: u32) -> f32 {
    let u1 = max(rnd(a, b), 1e-6);
    let u2 = rnd(a, b + 7919u);
    return sqrt(-2.0 * log(u1)) * cos(6.2831853 * u2);
}

fn gene(b: u32, i: u32) -> f32 { return st[GEN + b * GENES + i]; }
fn pos(b: u32, m: u32) -> vec2<f32> { let o = BODY + b * BS + m * 2u; return vec2<f32>(st[o], st[o + 1u]); }
fn centre(b: u32) -> f32 {
    var c = 0.0;
    for (var m = 0u; m < 10u; m++) { c += pos(b, m).x; }
    return c / 10.0;
}

// The founders: every gene uniform at random; each its own parent.
@compute @workgroup_size(64)
fn init(@builtin(global_invocation_id) id: vec3<u32>) {
    touch();
    let i = id.x;
    if (i >= P) { return; }
    for (var j = 0u; j < GENES; j++) {
        st[GEN + i * GENES + j] = rnd(i * GENES + j, 0x4b53u);
    }
    st[PARH + i] = f32(i);
    if (i < GMAX) {
        st[TCOUNT + i] = 0.0;
        st[BEST + i] = 0.0;
        st[MEAN + i] = 0.0;
    }
    if (i < 8u) { mt[i] = 0.0; }
}

// A body from its genome: where its masses start, its springs' rest lengths.
fn build(b: u32) {
    var x = array<f32, 5>(0.0, 0.0, 0.0, 0.0, 0.0);
    for (var c = 1u; c < 5u; c++) { x[c] = x[c - 1u] + 0.16 + gene(b, c - 1u) * 0.2; }
    let mid = x[4] * 0.5;
    var leg = array<f32, 4>(0.0, 0.0, 0.0, 0.0);
    var base = 0.0;
    for (var f = 0u; f < 4u; f++) {
        leg[f] = 0.04 + gene(b, 9u + f) * 0.36;
        base = max(base, leg[f]);
    }
    base += 0.03;
    var p: array<vec2<f32>, 16>;
    for (var c = 0u; c < 5u; c++) {
        let h = 0.12 + gene(b, 4u + c) * 0.26;
        p[c] = vec2<f32>(x[c] - mid, base + h);
        p[5u + c] = vec2<f32>(x[c] - mid, base);
    }
    let fc = array<u32, 4>(0u, 1u, 3u, 4u);
    for (var f = 0u; f < 4u; f++) {
        p[10u + f] = vec2<f32>(x[fc[f]] - mid + select(0.04, -0.04, f < 2u), base - leg[f]);
    }
    p[14] = vec2<f32>(p[4].x + 0.14 + 0.1 * gene(b, 13u), p[4].y + 0.06);
    p[15] = vec2<f32>(p[0].x - 0.08 - gene(b, 14u) * 0.4, (p[0].y + base) * 0.5);
    let o = BODY + b * BS;
    var lo = vec2<f32>(1e9);
    var hi = vec2<f32>(-1e9);
    var c = 0.0;
    for (var m = 0u; m < NM; m++) {
        st[o + m * 2u] = p[m].x;
        st[o + m * 2u + 1u] = p[m].y;
        st[o + 32u + m * 2u] = p[m].x;
        st[o + 32u + m * 2u + 1u] = p[m].y;
        lo = min(lo, p[m]);
        hi = max(hi, p[m]);
        if (m < 10u) { c += p[m].x; }
    }
    for (var s = 0u; s < NS; s++) {
        st[REST + b * 40u + s] = max(length(p[SB[s]] - p[SA[s]]), 0.05);
    }
    st[o + 64u] = 0.0;
    st[o + 65u] = c / 10.0;
    st[o + 66u] = c / 10.0;
    st[o + 67u] = 0.0;
    st[o + 68u] = lo.x;
    st[o + 69u] = lo.y;
    st[o + 70u] = hi.x;
    st[o + 71u] = hi.y;
}

@compute @workgroup_size(64)
fn build_trial(@builtin(global_invocation_id) id: vec3<u32>) {
    touch();
    if (id.x < P) { build(id.x); }
}

@compute @workgroup_size(64)
fn build_show(@builtin(global_invocation_id) id: vec3<u32>) {
    touch();
    if (id.x < ND) { build(P + id.x); }
}

// Four bodies a workgroup, a thread a mass.
var<workgroup> wp: array<vec2<f32>, 64>;
var<workgroup> wq: array<vec2<f32>, 64>;
var<workgroup> wr: array<vec2<f32>, 64>;
var<workgroup> wl: array<f32, 160>;
var<workgroup> wn: u32;

// Runs up to `cap` steps of bodies b0..b0+4, stopping at step `stop`.
fn simulate(lid: u32, b0: u32, stop: u32, cap: u32) {
    let bi = lid / 16u;
    let m = lid % 16u;
    let b = b0 + bi;
    let o = BODY + b * BS;
    wp[lid] = vec2<f32>(st[o + m * 2u], st[o + m * 2u + 1u]);
    wq[lid] = vec2<f32>(st[o + 32u + m * 2u], st[o + 32u + m * 2u + 1u]);
    let n = u32(st[o + 64u]);
    if (lid == 0u) { wn = select(0u, min(stop - n, cap), stop > n); }
    let steps = workgroupUniformLoad(&wn);
    // this thread's three muscles
    var rest = array<f32, 3>(0.0, 0.0, 0.0);
    var amp = array<f32, 3>(0.0, 0.0, 0.0);
    var ph = array<f32, 3>(0.0, 0.0, 0.0);
    for (var j = 0u; j < 3u; j++) {
        let s = m + 16u * j;
        if (s < NS) {
            rest[j] = st[REST + b * 40u + s];
            amp[j] = max(gene(b, 17u + s) - 0.35, 0.0) * 0.55;
            ph[j] = gene(b, 56u + s);
        }
    }
    let f = 0.6 + gene(b, 16u) * 1.8;
    let w0 = bi * 16u;
    var sm = st[o + 66u];
    for (var k = 0u; k < steps; k++) {
        let t = f32(n + k) * DT;
        let v = (wp[lid] - wq[lid]) * DAMP;
        wq[lid] = wp[lid];
        wp[lid] = wp[lid] + v + vec2<f32>(0.0, -9.8 * DT * DT);
        for (var j = 0u; j < 3u; j++) {
            let s = m + 16u * j;
            if (s < NS) { wl[bi * 40u + s] = rest[j] * (1.0 + amp[j] * sin(6.2831853 * (f * t + ph[j]))); }
        }
        workgroupBarrier();
        // Jacobi passes, ping-ponging between wp and wr: one barrier a pass
        for (var it = 0u; it < ITER; it++) {
            let me = select(wp[lid], wr[lid], (it & 1u) == 1u);
            var acc = vec2<f32>(0.0);
            var cnt = 0.0;
            for (var j = 0u; j < DEG; j++) {
                let e = ADJ[m * DEG + j];
                if (e == 65535u) { break; }
                let s = e & 255u;
                let oi = w0 + (e >> 8u);
                let d = select(wp[oi], wr[oi], (it & 1u) == 1u) - me;
                let l = max(length(d), 1e-5);
                acc += d * ((l - wl[bi * 40u + s]) / l * 0.5);
                cnt += 1.0;
            }
            let w = RELAX / max(cnt, 1.0);
            let np = vec2<f32>(me.x + acc.x * w, max(me.y + acc.y * w, 0.0));
            if ((it & 1u) == 0u) { wr[lid] = np; } else { wp[lid] = np; }
            workgroupBarrier();
        }
        if ((ITER & 1u) == 1u) { wp[lid] = wr[lid]; }
        if (wp[lid].y <= 1e-4) { wp[lid].x = wq[lid].x + (wp[lid].x - wq[lid].x) * GRIP; }
        workgroupBarrier();
        if (m == 0u) {
            var c = 0.0;
            for (var i = 0u; i < 10u; i++) { c += wp[w0 + i].x; }
            sm += (c / 10.0 - sm) * 0.01;
        }
        workgroupBarrier();
    }
    st[o + m * 2u] = wp[lid].x;
    st[o + m * 2u + 1u] = wp[lid].y;
    st[o + 32u + m * 2u] = wq[lid].x;
    st[o + 32u + m * 2u + 1u] = wq[lid].y;
    workgroupBarrier();
    if (m == 0u) {
        var lo = vec2<f32>(1e9);
        var hi = vec2<f32>(-1e9);
        for (var i = 0u; i < 16u; i++) {
            lo = min(lo, wp[w0 + i]);
            hi = max(hi, wp[w0 + i]);
        }
        st[o + 64u] = f32(n + steps);
        st[o + 66u] = sm;
        st[o + 68u] = lo.x;
        st[o + 69u] = lo.y;
        st[o + 70u] = hi.x;
        st[o + 71u] = hi.y;
    }
}

@compute @workgroup_size(64)
fn sim_trial(@builtin(local_invocation_id) lid: vec3<u32>, @builtin(workgroup_id) wg: vec3<u32>) {
    touch();
    simulate(lid.x, wg.x * 4u, STEPS, CHUNK);
}

@compute @workgroup_size(64)
fn sim_show(@builtin(local_invocation_id) lid: vec3<u32>, @builtin(workgroup_id) wg: vec3<u32>) {
    touch();
    simulate(lid.x, P + wg.x * 4u, u32(st[HDR + 16u]), 12u);
}

// The trial is over: each walker's fitness, the ranking, the record.
var<workgroup> wf: array<f32, 256>;
var<workgroup> wo: array<u32, 256>;

@compute @workgroup_size(256)
fn rank(@builtin(local_invocation_id) lid: vec3<u32>) {
    touch();
    let i = lid.x;
    var fit = centre(i) - st[BODY + i * BS + 65u];
    var sane = abs(fit) < 1e3;
    for (var m = 0u; m < NM; m++) {
        let q = pos(i, m);
        sane = sane && abs(q.x) < 1e3 && abs(q.y) < 1e3;
    }
    if (!sane) { fit = -10.0; }
    wf[i] = fit;
    workgroupBarrier();
    var r = 0u;
    for (var j = 0u; j < P; j++) {
        if (wf[j] > fit || (wf[j] == fit && j < i)) { r += 1u; }
    }
    wo[r] = i;
    st[ORDER + r] = f32(i);
    st[FIT + i] = fit;
    workgroupBarrier();
    let g = u32(st[HDR]);
    if (g >= GMAX) { return; }
    st[FITH + g * P + i] = fit;
    st[HUEH + g * P + i] = gene(i, GENES - 1u);
    if (i < GENES) { st[CHAMP + g * GENES + i] = gene(wo[0], i); }
    if (i == 0u) {
        let best = wf[wo[0]];
        var sum = 0.0;
        for (var j = 0u; j < P; j++) { sum += wf[j]; }
        st[BEST + g] = best;
        st[MEAN + g] = sum / f32(P);
        mt[0] = 1.0 / (1.0 + max(best, 0.0));
        mt[1] = clamp(best / 4.0, 0.0, 1.0);
        mt[4] = sum / f32(P);
        mt[5] = best;
    }
}

// The next generation: the best quarter kept, the rest their mutated children.
@compute @workgroup_size(64)
fn breed(@builtin(global_invocation_id) id: vec3<u32>) {
    touch();
    let i = id.x;
    if (i >= P) { return; }
    let g = u32(st[HDR]);
    let e = P / 4u;
    var r = i;
    if (i >= e) {
        let u = rnd(g * P + i, 5u);
        r = min(u32(u * u * f32(e)), e - 1u);
    }
    let par = u32(st[ORDER + r]);
    let key = (g * P + i) * GENES;
    for (var j = 0u; j < GENES; j++) {
        var x = gene(par, j);
        if (i >= e) {
            let k = key + j;
            if (j == GENES - 1u) {
                x = fract(x + gau(k, 3u) * 0.02);
            } else if (rnd(k, 1u) < 0.15) {
                x = clamp(x + gau(k, 2u) * 0.1, 0.0, 1.0);
            }
        }
        st[NEXT + i * GENES + j] = x;
    }
    if (g + 1u < GMAX) { st[PARH + (g + 1u) * P + i] = f32(par); }
}

@compute @workgroup_size(64)
fn copy(@builtin(global_invocation_id) id: vec3<u32>) {
    touch();
    if (id.x < P * GENES) { st[GEN + id.x] = st[NEXT + id.x]; }
}

// The family tree of today's sixteen best, traced back to the founders:
// a node per ancestor, its height the mean of the lines through it.
@compute @workgroup_size(1)
fn tree() {
    touch();
    let g = u32(st[HDR]);
    if (g >= GMAX) { return; }
    var slot: array<u32, 16>;
    var ly: array<f32, 16>;
    var node: array<u32, 16>;
    var prev: array<u32, 16>;
    for (var j = 0u; j < 16u; j++) {
        slot[j] = u32(st[ORDER + j]);
        ly[j] = (f32(j) + 0.5) / 16.0;
    }
    for (var c = i32(g); c >= 0; c--) {
        let col = u32(c);
        var ns: array<u32, 16>;
        var ys: array<f32, 16>;
        var nn: array<f32, 16>;
        var gold: array<f32, 16>;
        var cnt = 0u;
        for (var j = 0u; j < 16u; j++) {
            var k = cnt;
            for (var q = 0u; q < cnt; q++) {
                if (ns[q] == slot[j]) { k = q; break; }
            }
            if (k == cnt) {
                ns[k] = slot[j];
                ys[k] = 0.0;
                nn[k] = 0.0;
                gold[k] = 0.0;
                cnt += 1u;
            }
            ys[k] += ly[j];
            nn[k] += 1.0;
            if (j == 0u) { gold[k] = 2.0; }
            node[j] = k;
        }
        for (var k = 0u; k < cnt; k++) {
            let b = TREE + col * 64u + k * 4u;
            let y = ys[k] / nn[k];
            st[b] = y;
            st[b + 1u] = y;
            st[b + 2u] = st[HUEH + col * P + ns[k]] + gold[k];
            st[b + 3u] = st[FITH + col * P + ns[k]];
        }
        st[TCOUNT + col] = f32(cnt);
        if (col < g) {
            for (var j = 0u; j < 16u; j++) {
                st[TREE + (col + 1u) * 64u + prev[j] * 4u + 1u] = ys[node[j]] / nn[node[j]];
            }
        }
        prev = node;
        if (col > 0u) {
            for (var j = 0u; j < 16u; j++) { slot[j] = u32(st[PARH + col * P + slot[j]]); }
        }
    }
    st[HDR] = f32(g + 1u);
}

// The shown bodies' genomes: the founders (act 0), or each generation's
// champion and, in front, the best of generations 1 and 30 (act 1).
@compute @workgroup_size(64)
fn pick(@builtin(global_invocation_id) id: vec3<u32>) {
    touch();
    if (id.x >= ND * GENES) { return; }
    let d = id.x / GENES;
    let j = id.x % GENES;
    var src = GEN + (d % P) * GENES;
    if (st[HDR + 17u] > 0.5) {
        var c = min(d, GMAX - 1u);
        if (d == 64u) { c = 0u; }
        if (d == 65u) { c = 29u; }
        src = CHAMP + c * GENES;
    }
    st[GEN + (P + d) * GENES + j] = st[src + j];
}

// The box round all 66 shown walkers (HDR 20..23: min x, min y, max x,
// max y), what the scene's march steps by far from any of them.
var<workgroup> wb: array<vec4<f32>, 64>;

@compute @workgroup_size(64)
fn bounds(@builtin(local_invocation_id) lid: vec3<u32>) {
    touch();
    let o = BODY + (P + lid.x) * BS + 68u;
    wb[lid.x] = vec4<f32>(st[o], st[o + 1u], st[o + 2u], st[o + 3u]);
    workgroupBarrier();
    if (lid.x == 0u) {
        var b = wb[0];
        for (var i = 1u; i < 64u; i++) {
            b = vec4<f32>(min(b.xy, wb[i].xy), max(b.zw, wb[i].zw));
        }
        // and the two in front
        for (var i = 64u; i < 66u; i++) {
            let q = BODY + (P + i) * BS + 68u;
            b = vec4<f32>(min(b.xy, vec2<f32>(st[q], st[q + 1u])), max(b.zw, vec2<f32>(st[q + 2u], st[q + 3u])));
        }
        st[HDR + 20u] = b.x;
        st[HDR + 21u] = b.y;
        st[HDR + 22u] = b.z;
        st[HDR + 23u] = b.w;
    }
}
