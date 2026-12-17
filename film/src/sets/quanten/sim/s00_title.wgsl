// Scene 00 (titel) on the GPU engine (s00_wave.wgsl), title mode: psi is
// the word QUANTEN (512 x 256 cells, real, one phase) evolved freely for
// the plan's h by the exact free propagator, exp(-i k^2 h / 2) on its
// spectrum, every frame from the start: no step accumulates error. At h far
// below 0 the word is a cloud of every phase spread over the whole periodic
// grid (the title run backwards in time); as h runs up to 0 the cloud
// focuses into the letters, and past 0 they begin to spread again.
// The overlap with the word (zref) is the fidelity |<title|psi>|^2.
// prm: [7] the picture's gain, [8] the event, [9] h / S.

// The letters: 5 x 7, a row a word (bit 4 the left column), Q U A N T E N.
fn zglyph(i: u32) -> u32 {
    var f = array<u32, 49>(
        0x0Eu, 0x11u, 0x11u, 0x11u, 0x15u, 0x12u, 0x0Du,
        0x11u, 0x11u, 0x11u, 0x11u, 0x11u, 0x11u, 0x0Eu,
        0x0Eu, 0x11u, 0x11u, 0x1Fu, 0x11u, 0x11u, 0x11u,
        0x11u, 0x19u, 0x15u, 0x13u, 0x11u, 0x11u, 0x11u,
        0x1Fu, 0x04u, 0x04u, 0x04u, 0x04u, 0x04u, 0x04u,
        0x1Fu, 0x10u, 0x10u, 0x1Eu, 0x10u, 0x10u, 0x1Fu,
        0x11u, 0x19u, 0x15u, 0x13u, 0x11u, 0x11u, 0x11u);
    return f[min(i, 48u)];
}
// Whether letter li's pixel (column cx, row cy from the top) is set.
fn zpix(li: i32, cx: i32, cy: i32) -> bool {
    if (li < 0 || li > 6 || cx < 0 || cx > 4 || cy < 0 || cy > 6) { return false; }
    return (zglyph(u32(li * 7 + cy)) & (0x10u >> u32(cx))) != 0u;
}

// A letter pixel is 11 cells; letters 68 apart; the word centred, its top
// row far (high y). The camera sees high x on its left, so the word is laid
// mirrored: Q at high x, and it reads from the front.
const ZP: f32 = 11.0;
const ZPITCH: f32 = 68.0;
const ZX0: f32 = 24.5;
const ZTOP: f32 = 166.5;

// The word: 1 on the letters' strokes, a soft edge 2.6 cells wide.
fn zword(x: u32, y: u32) -> f32 {
    let fx = f32(NX - 1u - x) - ZX0;
    let li = i32(floor(fx / ZPITCH));
    let u = (fx - f32(li) * ZPITCH) / ZP;
    let v = (ZTOP - f32(y)) / ZP;
    var d = 1e3;
    let c = vec2<i32>(i32(floor(u)), i32(floor(v)));
    for (var j = -1; j <= 1; j++) {
        for (var i = -1; i <= 1; i++) {
            let q = c + vec2<i32>(i, j);
            if (zpix(li, q.x, q.y)) {
                let e = abs(vec2<f32>(u, v) - (vec2<f32>(q) + 0.5)) - vec2<f32>(0.5);
                d = min(d, length(max(e, vec2<f32>(0.0))) + min(max(e.x, e.y), 0.0));
            }
        }
    }
    return 1.0 - smoothstep(-0.12, 0.12, d);
}

fn zpsi0(x: u32, y: u32) -> vec2<f32> { return vec2<f32>(zword(x, y), 0.0); }
fn zvm(x: u32, y: u32) -> vec2<f32> { return vec2<f32>(0.0, 1.0); }
fn zref(x: u32, y: u32) -> vec2<f32> { return vec2<f32>(zword(x, y), 0.0); }
fn zcell(x: u32, y: u32, b: vec2<f32>, a: vec2<f32>) -> vec2<f32> { return a; }
fn zshow(x: u32, y: u32, p: vec2<f32>) -> vec2<f32> {
    return vec2<f32>(dot(p, p) * prm[7], atan2(p.y, p.x));
}
// The norm is kept by the free evolution and the reference is the start,
// so the fidelity is |overlap|^2 / norm^2.
fn zmeasure(t: array<f32, 8>) {
    let n = max(t[0], 1e-12);
    let fid = clamp((t[5] * t[5] + t[6] * t[6]) / (n * n), 0.0, 1.0);
    mt[0] = 1.0 - fid;
    mt[1] = fid;
    mt[2] = floor(fid * 10.0);
    mt[3] = prm[8];
    mt[4] = prm[9];
    mt[5] = t[7] / f32(CELLS);
    mt[6] = n;
    mt[7] = 0.0;
}
