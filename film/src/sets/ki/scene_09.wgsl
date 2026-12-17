// Scene 09 (aufmerksamkeit): a transformer learning German, live on the GPU
// (sim/s09.rs, s09_tf.wgsl): two blocks of four attention heads. The window
// it reads flows by as a ribbon of letters; over it, each head's attention
// as its own fan of arcs, a plane each, leaning back (block one) and
// forward (block two), coloured by head. Under each letter the letter it
// expects next (green when right); below, the lines it writes while it
// trains, gibberish first, then German. Then it stops training and writes
// one sentence from "die maschine ": letter by letter, each new letter
// throws the arcs of all eight heads back to the letters it looked at to
// choose it, and they light up in its heads' colours.
// G (s09_tf.wgsl's vis): 0 the window, 32 attention [block][head][row][col],
// 8224 eight lines of 64, 8736 the expected letters, 8768 how sure, 8800
// the sentence's length, 8807 lines written, 8808 the sentence, 8872 each
// sentence letter's attention [letter][block][head][letters back].
// D: the 5x7 font.

const K09_P: f32 = 0.3;      // letter pitch on the ribbon
const K09_Y0: f32 = 0.36;    // the arcs' feet
const K09_NEW: f32 = 26.0;   // the sentence's newest letter's slot
const K09_R0: f32 = 0.52;    // the sentence shows between (s09.rs REVEAL)
const K09_R1: f32 = 0.9;
const K09_PROMPT: f32 = 13.0;

var<private> k09_fov: f32 = 1.0;

fn k09_f() -> f32 { return clamp(T / max(LEN, 1.0), 0.0, 1.0); }

fn k09_cr(a: vec3<f32>, b: vec3<f32>, c: vec3<f32>, d: vec3<f32>, t: f32) -> vec3<f32> {
    let t2 = t * t;
    return 0.5 * ((2.0 * b) + (c - a) * t + (2.0 * a - 5.0 * b + 4.0 * c - d) * t2 + (3.0 * b - a - 3.0 * c + d) * t2 * t);
}

// Low along the ribbon under the arcs; up and back to the whole fan, the
// lines and the brain; in close to the writing head for the sentence;
// back out to read it whole.
fn look_09() -> Look {
    let s = k09_f();
    var ts = array<f32, 8>(0.0, 0.14, 0.3, 0.46, 0.56, 0.74, 0.91, 1.0);
    var eyes = array<vec3<f32>, 8>(
        vec3<f32>(4.6, 0.22, 2.4), vec3<f32>(2.2, 0.7, 4.6), vec3<f32>(-1.8, 2.3, 8.4), vec3<f32>(0.6, 2.9, 9.0),
        vec3<f32>(5.0, 0.5, 2.7), vec3<f32>(4.3, 1.2, 3.7), vec3<f32>(2.5, 1.3, 5.8), vec3<f32>(0.3, 1.7, 8.6));
    var ats = array<vec3<f32>, 8>(
        vec3<f32>(0.6, 1.0, 0.0), vec3<f32>(-0.6, 1.3, 0.0), vec3<f32>(0.0, 0.9, -0.6), vec3<f32>(0.4, 0.8, -0.6),
        vec3<f32>(1.9, 0.9, 0.0), vec3<f32>(1.1, 1.1, 0.0), vec3<f32>(0.6, 0.6, 0.0), vec3<f32>(0.2, 0.4, -0.5));
    var i = 0;
    for (var k = 0; k < 7; k++) { if (s >= ts[k]) { i = k; } }
    let u = smoothstep(0.0, 1.0, clamp((s - ts[i]) / (ts[i + 1] - ts[i]), 0.0, 1.0));
    let i0 = max(i - 1, 0);
    let i3 = min(i + 2, 7);
    let eye = k09_cr(eyes[i0], eyes[i], eyes[i + 1], eyes[i3], u) + vec3<f32>(0.08 * sin(T * 0.4), 0.05 * sin(T * 0.31), 0.0);
    let at = k09_cr(ats[i0], ats[i], ats[i + 1], ats[i3], u);
    var l = look_default(eye, at);
    l.fov = 1.0;
    k09_fov = l.fov;
    l.top = vec3<f32>(0.006, 0.008, 0.02);
    l.bottom = vec3<f32>(0.0, 0.0, 0.002);
    let close = smoothstep(0.48, 0.56, s) * (1.0 - smoothstep(0.82, 0.92, s)) + 1.0 - smoothstep(0.08, 0.2, s);
    return focus(l, 0.0, 0.04 + 0.14 * close);
}

fn map_09(p: vec3<f32>) -> vec2<f32> {
    return U2(1e3, 0.0);
}

// Letter `tok`'s light at uv (0..1 over its 5x7 cell, y down): square
// pixels with a hair of gap, antialiased by `aa` (the pixel in cells),
// melting into an even glow when they get small on the screen.
fn k09_glyph(tok: i32, uv: vec2<f32>, aa: f32) -> f32 {
    if (tok < 0 || tok > 31 || uv.x < 0.0 || uv.y < 0.0 || uv.x >= 1.0 || uv.y >= 1.0) { return 0.0; }
    let g = uv * vec2<f32>(5.0, 7.0);
    let c = vec2<i32>(floor(g));
    let bits = u32(D(tok * 7 + c.y) + 0.5);
    let lit = f32((bits >> u32(4 - c.x)) & 1u);
    let fr = abs(fract(g) - 0.5);
    let cov = clamp((0.45 - max(fr.x, fr.y)) / max(aa, 0.04) + 0.5, 0.0, 1.0);
    return lit * mix(cov, 0.8, smoothstep(0.5, 1.2, aa));
}

// The heads' colours: amber, teal, rose, green; block one a little cooler
// and dimmer.
fn k09_head(k: i32) -> vec3<f32> {
    var c = vec3<f32>(1.0);
    switch k % 4 {
        case 0: { c = vec3<f32>(1.0, 0.55, 0.12); }
        case 1: { c = vec3<f32>(0.15, 0.7, 1.0); }
        case 2: { c = vec3<f32>(1.0, 0.22, 0.55); }
        default: { c = vec3<f32>(0.35, 1.0, 0.35); }
    }
    return select(c, mix(c, vec3<f32>(0.5, 0.6, 0.9), 0.3) * 0.75, k < 4);
}

// Plane k's lean from upright: block one's behind, block two's in front.
fn k09_lean(k: i32) -> f32 { return -0.62 + f32(k) * 0.177; }

// The training ribbon: slot i's x, flowing left two letters a second.
fn k09_x(i: f32) -> f32 { return (i - 15.5 - fract(T * 2.0)) * K09_P; }

// The sentence: how many letters show (fractional while one arrives), and
// letter j's x (the newest at slot K09_NEW, the rest sliding left).
fn k09_shown() -> f32 {
    let n = max(G(8800) - K09_PROMPT, 0.0);
    // the last letter stays, all but arrived
    return min(K09_PROMPT + n * clamp((k09_f() - K09_R0) / (K09_R1 - K09_R0), 0.0, 1.0), K09_PROMPT + max(n - 0.001, 0.0));
}
fn k09_cur() -> f32 {
    let k = k09_shown();
    return floor(k) + smoothstep(0.0, 0.45, fract(k)) - 1.0;
}
fn k09_sx(j: f32, cur: f32) -> f32 { return (K09_NEW - (cur - j) - 15.5) * K09_P; }
// sentence letter j's attention, plane k, d letters back from the one before it
fn k09_satt(j: i32, k: i32, d: i32) -> f32 {
    if (j < 0 || j > 55 || d < 0 || d > 31) { return 0.0; }
    return G(8872 + j * 256 + k * 32 + d);
}

// A semicircle's line from xa to xb (xa > xb) at q: its light, drawn from
// xa's end as far as `grow` (0..1).
fn k09_arc(q: vec2<f32>, xa: f32, xb: f32, lw: f32, grow: f32) -> f32 {
    let r = (xa - xb) * 0.5;
    let c = (xa + xb) * 0.5;
    let d = abs(length(vec2<f32>(q.x - c, q.y)) - r);
    if (d > lw * 10.0) { return 0.0; }
    let phi = atan2(q.y, q.x - c) / PI;
    let drawn = smoothstep(grow + 0.02, grow - 0.02, phi);
    let line = smoothstep(lw * 1.6, lw * 0.3, d);
    let halo = smoothstep(lw * 10.0, 0.0, d);
    return drawn * (line + 0.18 * halo * halo);
}

fn vol_09(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> {
    let f = k09_f();
    let tr = 1.0 - smoothstep(0.46, 0.52, f);
    let sg = smoothstep(0.5, 0.54, f);
    let pix = 2.0 * tan(k09_fov * 0.5) / u.res.y;
    // the night: deep blue, a faint band of haze behind the ribbon
    var col = mix(vec3<f32>(0.0, 0.0, 0.003), vec3<f32>(0.006, 0.01, 0.024), smoothstep(-0.3, 0.7, rd.y));
    col += vec3<f32>(0.01, 0.018, 0.035) * exp(-abs(rd.y - 0.05) * 9.0);
    col += brain(ro, rd, 60.0, vec3<f32>(0.3, 4.4, -8.5), 3.4, 9.0 / 11.0, M().w).rgb * 0.75;

    let cur = k09_cur();
    let shown = k09_shown();
    let js = i32(floor(shown));
    let arrive = smoothstep(0.0, 0.45, fract(shown));

    // ---- the arcs: eight planes through the ribbon's top, one a head ----
    var arcs = vec3<f32>(0.0);
    for (var k = 0; k < 8; k++) {
        let th = k09_lean(k);
        let up = vec3<f32>(0.0, cos(th), sin(th));
        let nn = vec3<f32>(0.0, -sin(th), cos(th));
        let dn = dot(rd, nn);
        if (abs(dn) < 1e-4) { continue; }
        let t = dot(vec3<f32>(0.0, K09_Y0, 0.0) - ro, nn) / dn;
        if (t <= 0.0 || t > tmax) { continue; }
        let p = ro + rd * t;
        let q = vec2<f32>(p.x, dot(p - vec3<f32>(0.0, K09_Y0, 0.0), up));
        if (q.y < -0.02 || q.y > 5.2 || abs(q.x) > 5.2) { continue; }
        let lw = max(t * pix / max(abs(dn), 0.25) * 0.7, 0.004);
        let hc = k09_head(k);
        let bright = select(1.0, 0.7, k < 4);
        // while it trains: the window's attention, every row faint, the
        // newest letter's bright
        if (tr > 0.0) {
            let flow = fract(T * 2.0);
            let a0 = max(1, i32(floor(q.x / K09_P + 15.5 + flow)));
            for (var a = a0; a < 32; a++) {
                let xa = k09_x(f32(a));
                let dx = xa - q.x;
                if (dx < 1e-3) { continue; }
                // the circle through q with xa on it, centred on the axis
                let r = (dx * dx + q.y * q.y) / (2.0 * dx);
                let bf = floor(f32(a) - 2.0 * r / K09_P);
                for (var o = 0; o < 2; o++) {
                    let b = i32(bf) + o;
                    if (b < 0 || b >= a) { continue; }
                    let wgt = G(32 + (k * 32 + a) * 32 + b);
                    let newest = a == 31;
                    if (wgt < select(0.1, 0.03, newest)) { continue; }
                    let xb = k09_x(f32(b));
                    let fade = smoothstep(0.0, 2.0, f32(b)) * smoothstep(32.0, 30.6, f32(a) + flow);
                    let feet = select(smoothstep(0.0, 0.3, q.y / max((xa - xb) * 0.5, 1e-3)), 1.0, newest);
                    let amp = select(0.28 * wgt * feet, 0.25 + 2.2 * wgt, newest);
                    arcs += hc * bright * amp * fade * tr * k09_arc(q, xa, xb, lw, 1.0);
                }
            }
        }
        // the sentence: the arcs of the letter arriving, drawn out as it
        // comes, bright; every letter before it keeps its own, faint, so
        // the sentence's attention builds up as it is written
        if (sg > 0.0) {
            for (var o = 0; o < 26; o++) {
                let j = js - o;
                if (f32(j) < K09_PROMPT) { break; }
                let xs = k09_sx(f32(j), cur);
                let dx = xs - q.x;
                if (dx < 1e-3) { continue; }
                let r = (dx * dx + q.y * q.y) / (2.0 * dx);
                let tf = floor(f32(j) - 2.0 * r / K09_P);
                let grow = select(1.0, smoothstep(0.0, 0.7, fract(shown)), o == 0);
                let age = 1.0 - f32(o) / 26.0;
                for (var e = 0; e < 2; e++) {
                    let jt = i32(tf) + e;
                    let wgt = k09_satt(j, k, j - 1 - jt);
                    if (wgt < select(0.08, 0.02, o < 2) || jt < 0) { continue; }
                    let xt = k09_sx(f32(jt), cur);
                    let hot = 0.2 + 3.0 * wgt;
                    let faint = (0.04 + 0.45 * wgt) * age;
                    var amp = faint;
                    if (o == 0) { amp = hot; }
                    if (o == 1) { amp = mix(hot, faint, arrive); }
                    let edge = smoothstep(cur - 31.5, cur - 27.0, f32(jt));
                    arcs += hc * bright * amp * edge * sg * k09_arc(q, xs, xt, lw, grow);
                }
            }
        }
    }
    col += arcs;

    // ---- the ribbon and what lies under it, on the plane z = 0 ----
    if (abs(rd.z) < 1e-4) { return vec4<f32>(col, 1.0); }
    let t = -ro.z / rd.z;
    if (t <= 0.0 || t > tmax) { return vec4<f32>(col, 1.0); }
    let p = ro + rd * t;
    let foot = t * pix / max(abs(rd.z), 0.25);
    if (abs(p.x) > 5.0 || p.y > 0.4 || p.y < -2.7) { return vec4<f32>(col, 1.0); }
    // the training window
    if (tr > 0.0 && p.y > -0.32) {
        let flow = fract(T * 2.0);
        let i = floor(p.x / K09_P + 15.5 + flow + 0.5);
        if (i >= 0.0 && i < 32.0) {
            let lx = p.x - k09_x(i);
            let fade = smoothstep(0.0, 2.0, i) * smoothstep(32.0, 30.6, i + flow) * tr;
            if (p.y > -0.02) {
                let v = k09_glyph(i32(G(i32(i)) + 0.5), vec2<f32>(lx / 0.21 + 0.5, (0.3 - p.y) / 0.3), foot / 0.04);
                let c = select(vec3<f32>(0.7, 0.85, 1.25), vec3<f32>(1.9, 1.3, 0.45), i > 30.5);
                col += c * v * 1.2 * fade;
            } else if (p.y < -0.1) {
                // what it expects next, as bright as it is sure
                let uv = vec2<f32>(lx / 0.13 + 0.5, (-0.12 - p.y) / 0.18);
                let sure = clamp(G(8768 + i32(i)), 0.0, 1.0);
                let right = select(0.0, 1.0, i < 31.0 && abs(G(8736 + i32(i)) - G(i32(i) + 1)) < 0.5);
                let v = k09_glyph(i32(G(8736 + i32(i)) + 0.5), uv, foot / 0.026);
                col += mix(vec3<f32>(0.9, 0.3, 0.25), vec3<f32>(0.35, 1.2, 0.6), right) * v * (0.12 + 0.6 * sure) * fade;
            }
        }
    }
    // the sentence on the ribbon, lit by the attention of the letter arriving
    if (sg > 0.0 && p.y > -0.02) {
        let j = i32(round(p.x / K09_P + 15.5 - K09_NEW + cur));
        if (j >= 0 && j <= js && f32(j) > cur - 31.5) {
            let lx = p.x - k09_sx(f32(j), cur);
            let v = k09_glyph(i32(G(8808 + j) + 0.5), vec2<f32>(lx / 0.21 + 0.5, (0.3 - p.y) / 0.3), foot / 0.04);
            var c = select(vec3<f32>(1.35, 1.15, 0.85), vec3<f32>(0.45, 0.55, 0.75), f32(j) < K09_PROMPT);
            var lit = vec3<f32>(0.0);
            for (var k = 0; k < 8; k++) { lit += k09_head(k) * k09_satt(js, k, js - 1 - j); }
            c += lit * 2.2 * arrive;
            let newest = select(0.0, 1.0, j == js && f32(js) >= K09_PROMPT);
            c = mix(c, vec3<f32>(2.2, 1.5, 0.5), newest * (1.0 - arrive * 0.6));
            let edge = smoothstep(cur - 31.5, cur - 28.0, f32(j)) * select(1.0, arrive, j == js && fract(shown) > 0.0 && f32(js) >= K09_PROMPT);
            col += c * v * sg * edge;
        }
    }
    // the lines it writes while it trains, newest on top, typed out as it
    // arrives; while it writes the sentence, the sentence
    if (p.y < -0.45 && p.x > -4.2 && p.x < 4.6) {
        let count = i32(G(8807) + 0.5);
        let row = floor((-0.5 - p.y) / 0.4);
        let k = i32(row);
        let ly = (-0.5 - p.y) - row * 0.4;
        if (tr > 0.0 && k >= 0 && k < 5 && count - k >= 1) {
            let slot = (count - k) % 8;
            let ci = floor((p.x + 4.05) / 0.135);
            let lx = (p.x + 4.05) - ci * 0.135;
            let born = 0.05 + 0.07 * f32(count - 1);
            let shown_l = select(64.0, (f - born) * LEN * 45.0, k == 0);
            if (ci >= 0.0 && ci < 60.0 && ci < shown_l) {
                let tok = i32(G(8224 + slot * 64 + i32(ci)) + 0.5);
                let v = k09_glyph(tok, vec2<f32>(lx / 0.1, ly / 0.24), foot / 0.014);
                let age = f32(k);
                let c = mix(vec3<f32>(1.7, 1.05, 0.4), vec3<f32>(0.5, 0.45, 0.4), smoothstep(0.0, 4.0, age));
                col += c * v * (1.0 - age * 0.17) * tr;
                if (k == 0 && ci + 1.0 >= shown_l && shown_l < 60.0) { col += vec3<f32>(1.5, 1.0, 0.4) * 0.5 * tr; }
            }
        }
        if (sg > 0.0 && k == 0) {
            let ci = floor((p.x + 4.05) / 0.15);
            let lx = (p.x + 4.05) - ci * 0.15;
            let j = i32(ci);
            if (ci >= 0.0 && j <= js) {
                let v = k09_glyph(i32(G(8808 + j) + 0.5), vec2<f32>(lx / 0.11, ly / 0.28), foot / 0.018);
                let c = select(vec3<f32>(1.6, 1.15, 0.55), vec3<f32>(0.5, 0.55, 0.7), ci < K09_PROMPT);
                let a = select(1.0, arrive, j == js && f32(js) >= K09_PROMPT);
                col += c * v * a * sg;
                if (j == js && f32(js) >= K09_PROMPT && f < K09_R1 + 0.01 && ly > 0.27 && ly < 0.31 && lx > 0.11 && lx < 0.22) {
                    col += vec3<f32>(1.5, 1.0, 0.4) * 0.6 * sg;
                }
            }
        }
    }
    return vec4<f32>(col, 1.0);
}
