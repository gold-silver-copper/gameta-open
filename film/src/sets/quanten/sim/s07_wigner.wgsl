// Scene 07 (unschaerfe): the Wigner function of a 1D state, on the GPU.
//   W(x, p) = (1/pi) Int psi*(x + y) psi(x - y) e^{2ipy} dy,
// the quasi-probability over phase space whose shadows (marginals) are
// |psi(x)|^2 and |phi(p)|^2; it may dip below zero only where the state is
// quantum (interference). psi (512 points, x -12..12, by the CPU) at PB;
// W on 256 x 256 cells, x -6..6 by p 6..-6 (row 0 at p = +6), written as
// the heightfield s04's renderer draws (height at HB, colour at CB, the
// coarse max at MB). acc: 0 the negative volume (over 1e9), 1 the highest,
// 2 the deepest point (f32 bits).

const NP: u32 = 512u;
const NW: u32 = 256u;
const DXP: f32 = 0.046875;
const PMAX: f32 = 6.0;
const HB: u32 = 64u;
const CB: u32 = HB + NW * NW;
const MB: u32 = CB + NW * NW;
const M: u32 = NW / 8u;
const PB: u32 = MB + M * M;
const KH: f32 = 2.6;

@group(0) @binding(0) var<storage, read_write> st: array<f32>;
@group(0) @binding(1) var<storage, read_write> acc: array<atomic<u32>>;
@group(0) @binding(2) var<storage, read_write> mt: array<f32>;
fn touch() { _ = st[0]; _ = atomicLoad(&acc[0]); _ = mt[0]; }

var<workgroup> sh: array<vec2<f32>, 512>;
var<workgroup> neg: array<f32, 256>;

fn cmul(a: vec2<f32>, b: vec2<f32>) -> vec2<f32> { return vec2<f32>(a.x * b.x - a.y * b.y, a.x * b.y + a.y * b.x); }

// One workgroup a column x, one thread a row p.
@compute @workgroup_size(256)
fn wigner(@builtin(workgroup_id) wg: vec3<u32>, @builtin(local_invocation_index) li: u32) {
    touch();
    sh[li] = vec2<f32>(st[PB + 2u * li], st[PB + 2u * li + 1u]);
    sh[li + 256u] = vec2<f32>(st[PB + 2u * (li + 256u)], st[PB + 2u * (li + 256u) + 1u]);
    workgroupBarrier();
    let ix = wg.x;
    let g = i32(ix) + 128;
    let p = PMAX - (f32(li) + 0.5) * 2.0 * PMAX / f32(NW);
    let mmax = min(g, i32(NP) - 1 - g);
    let a0 = sh[g];
    var s = dot(a0, a0);
    let th = 2.0 * p * DXP;
    var acc2 = 0.0;
    for (var m = 1; m <= mmax; m++) {
        let a = sh[g + m];
        let b = sh[g - m];
        // conj(a) b
        let ab = vec2<f32>(a.x * b.x + a.y * b.y, a.x * b.y - a.y * b.x);
        let ph = th * f32(m);
        acc2 += ab.x * cos(ph) - ab.y * sin(ph);
    }
    s += 2.0 * acc2;
    let w = s * DXP / 3.14159265;
    let i = li * NW + ix;
    st[HB + i] = w * KH;
    let k = clamp(abs(w) * 3.14159265, 0.0, 1.0);
    let warm = mix(vec3<f32>(1.0, 0.55, 0.12), vec3<f32>(1.0, 0.92, 0.7), k);
    let cold = vec3<f32>(0.15, 0.55, 1.0);
    let col = select(warm, cold, w < 0.0);
    st[CB + i] = bitcast<f32>(pack4x8unorm(vec4<f32>(col, sqrt(k))));
    neg[li] = max(-w, 0.0);
    atomicMax(&acc[1], bitcast<u32>(max(w * KH, 0.0)));
    atomicMax(&acc[2], bitcast<u32>(max(-w * KH, 0.0)));
    workgroupBarrier();
    var r = 128u;
    while (r > 0u) {
        if (li < r) { neg[li] += neg[li + r]; }
        workgroupBarrier();
        r = r / 2u;
    }
    if (li == 0u) {
        let cell = (12.0 / f32(NW)) * (2.0 * PMAX / f32(NW));
        atomicAdd(&acc[0], u32(neg[0] * cell * 1e9));
    }
}

fn hcell(x: i32, y: i32) -> f32 { return st[HB + u32(y) * NW + u32(x)]; }

@compute @workgroup_size(8, 8)
fn mip(@builtin(global_invocation_id) id: vec3<u32>) {
    touch();
    if (id.x >= M || id.y >= M) { return; }
    var m = -1e9;
    let x0 = i32(id.x * 8u) - 1;
    let y0 = i32(id.y * 8u) - 1;
    for (var y = max(y0, 0); y < min(y0 + 10, i32(NW)); y++) {
        for (var x = max(x0, 0); x < min(x0 + 10, i32(NW)); x++) {
            m = max(m, hcell(x, y));
        }
    }
    st[MB + id.y * M + id.x] = m;
}

@compute @workgroup_size(1)
fn finish() {
    touch();
    let n = f32(atomicLoad(&acc[0])) / 1e9;
    let hi = bitcast<f32>(atomicLoad(&acc[1]));
    let lo = bitcast<f32>(atomicLoad(&acc[2]));
    atomicStore(&acc[0], 0u);
    atomicStore(&acc[1], 0u);
    atomicStore(&acc[2], 0u);
    st[8] = -lo - 0.02;
    st[9] = hi + 0.02;
    st[12] = n;
    mt[7] = n;
}
