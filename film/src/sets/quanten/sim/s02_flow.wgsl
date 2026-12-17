// Scene 02 (wellenpaket) on the GPU engine (s00_wave.wgsl): a narrow
// packet (3.5 cells across, wavelength 6.3) spreads as it runs (a free
// particle is a spreading wave: its momentum spread fans it out), then
// enters a smooth random landscape of weak hills and dips (about 12 % of its
// energy) and breaks into branches: branched flow, the caustics electrons
// make in a real 2D electron gas. What has passed is kept: the integral of
// |psi|^2 over time (gstate extra) etches the branches into the floor.
// gstate extra: [0, CELLS) the trail, [CELLS, 2 CELLS) V / V0.

const Y0: f32 = 46.0;
const SX: f32 = 3.5;
const SY: f32 = 18.0;
const K0: f32 = 1.0;
const V0: f32 = 0.06;
const LAND: f32 = 150.0;

fn zpsi0(x: u32, y: u32) -> vec2<f32> {
    let dx = f32(x) - 256.0;
    let dy = f32(y) - Y0;
    let a = inverseSqrt(6.2831853 * SX * SY) * exp(-dx * dx / (4.0 * SX * SX) - dy * dy / (4.0 * SY * SY));
    return cexpi(K0 * dy) * a;
}
fn zland(x: f32, y: f32) -> f32 {
    var v = 0.0;
    for (var i = 0u; i < 260u; i++) {
        let c = vec2<f32>(rnd(i, 1u) * 560.0 - 24.0, LAND - 30.0 + rnd(i, 2u) * 400.0);
        let w = 9.0 + 9.0 * rnd(i, 3u);
        let d = vec2<f32>(x, y) - c;
        v += (rnd(i, 4u) * 2.0 - 1.0) * exp(-dot(d, d) / (2.0 * w * w));
    }
    return v * smoothstep(LAND - 20.0, LAND + 10.0, y);
}
fn zvm(x: u32, y: u32) -> vec2<f32> {
    let fx = f32(x);
    let fy = f32(y);
    let v = zland(fx, fy);
    st[EXTRA + CELLS + y * NX + x] = v;
    let e = clamp((abs(fx - 256.0) - 222.0) / 34.0, 0.0, 1.0);
    let s = clamp((fy - 470.0) / 42.0, 0.0, 1.0);
    let b = clamp((18.0 - fy) / 18.0, 0.0, 1.0);
    let m = (1.0 - 0.08 * e * e) * (1.0 - 0.08 * s * s) * (1.0 - 0.08 * b * b);
    return vec2<f32>(V0 * v * prm[2], m);
}
fn zref(x: u32, y: u32) -> vec2<f32> { return vec2<f32>(0.0); }
fn zcell(x: u32, y: u32, b: vec2<f32>, a: vec2<f32>) -> vec2<f32> {
    st[EXTRA + y * NX + x] += dot(a, a) * prm[2] * 40.0;
    return a;
}
fn zshow(x: u32, y: u32, p: vec2<f32>) -> vec2<f32> {
    return vec2<f32>(dot(p, p) * prm[7], atan2(p.y, p.x));
}
fn zmeasure(t: array<f32, 8>) {
    let n = max(t[0], 1e-12);
    let mx = t[1] / n;
    let my = t[2] / n;
    let sx = sqrt(max(t[3] / n - mx * mx, 0.0));
    st[9] = mx;
    st[10] = my;
    st[11] = sx;
    mt[0] = 3.5 / max(sx, 1e-3);
    mt[1] = clamp((my - Y0) / 420.0, 0.0, 1.0);
    mt[2] = prm[3];
    mt[3] = prm[8];
    mt[4] = my;
    mt[5] = sx;
    mt[6] = t[0];
    mt[7] = prm[9];
}
