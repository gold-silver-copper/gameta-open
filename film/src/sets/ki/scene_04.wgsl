// Scene 04 (kmeans): a million stars from 24 hidden galaxies cluster
// into k = 24 on the GPU (sim/s04.rs). The GPU splats every star into a
// sharp picture and a coarse glow seen from the camera it also flies
// (gstate: camera at 0, the clock at 8, the centroids at 16, the picture at
// 2048); here those are the sky. The centroids burn as cores of their
// cluster's colour, gliding to their means. The seeds (k-means++) light one
// by one in a white field; at the first assignment each floods its stars
// with colour, a front running out at one speed from every seed, its shell
// stopping where it meets a nearer seed's: the borders of the clusters. The
// film's constellation of neurons hangs over the far side of the field.

const K04_IMG: i32 = 2048;
const K04_PW: i32 = 1536;
const K04_PH: i32 = 720;
const K04_GW: i32 = 192;
const K04_GH: i32 = 90;
const K04_CEN: i32 = 16;

fn k04_pal(k: i32) -> vec3<f32> {
    let h = fract(f32(k) * 0.61803 + 0.05);
    let c = clamp(abs(fract(h + vec3<f32>(0.0, 0.6667, 0.3333)) * 6.0 - 3.0) - 1.0, vec3<f32>(0.0), vec3<f32>(1.0));
    return mix(vec3<f32>(1.0), c, select(0.72, 0.95, k % 2 == 0));
}

fn k04_v(i: i32) -> vec3<f32> { return vec3<f32>(G(i), G(i + 1), G(i + 2)); }

// Centroid k as drawn: gliding from where it was to where the update put it.
fn k04_cent(k: i32) -> vec3<f32> {
    let b = K04_CEN + k * 8;
    return mix(k04_v(b + 4), k04_v(b), G(11));
}

fn map_04(p: vec3<f32>) -> vec2<f32> {
    // open space: nothing to hit
    return U2(1e4, 2.0);
}

fn look_04() -> Look {
    var l = look_default(k04_v(0), k04_v(4));
    l.fov = G(3);
    l.top = vec3<f32>(0.004, 0.005, 0.011);
    l.bottom = vec3<f32>(0.001, 0.001, 0.003);
    l.key_col = vec3<f32>(0.0);
    return l;
}

fn k04_px(base: i32, w: i32, h: i32, x: i32, y: i32) -> vec3<f32> {
    let at = base + (clamp(y, 0, h - 1) * w + clamp(x, 0, w - 1)) * 3;
    return vec3<f32>(f32(bitcast<u32>(G(at))), f32(bitcast<u32>(G(at + 1))), f32(bitcast<u32>(G(at + 2)))) / 262144.0;
}

// A picture read between its pixels.
fn k04_lerp(base: i32, w: i32, h: i32, p: vec2<f32>) -> vec3<f32> {
    let q = p - 0.5;
    let i = vec2<i32>(floor(q));
    let f = q - floor(q);
    let a = mix(k04_px(base, w, h, i.x, i.y), k04_px(base, w, h, i.x + 1, i.y), f.x);
    let b = mix(k04_px(base, w, h, i.x, i.y + 1), k04_px(base, w, h, i.x + 1, i.y + 1), f.x);
    return mix(a, b, f.y);
}

fn vol_04(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> {
    let l = look_04();
    let fw = normalize(l.at - l.eye);
    let rt = normalize(cross(fw, vec3<f32>(0.0, 1.0, 0.0)));
    let up = cross(rt, fw);
    let f = 0.5 / tan(l.fov * 0.5);
    let uv = vec2<f32>(dot(rd, rt), dot(rd, up)) * f / max(dot(rd, fw), 1e-3);
    let px = vec2<f32>(uv.x * f32(K04_PH) + 0.5 * f32(K04_PW), -uv.y * f32(K04_PH) + 0.5 * f32(K04_PH));
    // the stars, and the glow of all of them: the galaxies' light
    var c = k04_lerp(K04_IMG, K04_PW, K04_PH, px);
    let gb = K04_IMG + K04_PW * K04_PH * 3;
    let gp = px * f32(K04_GW) / f32(K04_PW);
    var g = k04_lerp(gb, K04_GW, K04_GH, gp) * 0.5;
    for (var j = 0; j < 6; j++) {
        let a = f32(j) * 1.0472 + 0.4;
        g += k04_lerp(gb, K04_GW, K04_GH, gp + vec2<f32>(cos(a), sin(a)) * 1.6) * (0.5 / 6.0);
    }
    c = c * 1.6 + g * 1.1;
    // dense cores keep their colour: the brightest channel is compressed, the hue kept
    c = c / (1.0 + 0.3 * max(c.x, max(c.y, c.z)));
    // the centroids: cores of their cluster's colour, lit one by one, flaring on each iteration
    let lit = G(12);
    let ev = M().w;
    let front = G(8);
    for (var k = 0; k < 24; k++) {
        let age = lit - f32(k);
        if (age <= 0.0) { break; }
        let p = k04_cent(k) - ro;
        let tp = dot(p, rd);
        if (tp > 0.0) {
            let dp = max(dot(p, p) - tp * tp, 0.0);
            let s = max(0.35, tp * 0.0035);
            let col = k04_pal(k);
            let n = G(K04_CEN + k * 8 + 3);
            let flare = 1.0 + 5.0 * exp(-age * 1.2) + 1.2 * ev;
            c += (vec3<f32>(1.0) * exp(-dp / (s * s)) * 2.2 + col * 0.5 / (1.0 + dp / (9.0 * s * s)) * (0.6 + min(n / 30000.0, 1.0))) * flare * smoothstep(0.0, 0.4, age);
        }
    }
    // the flood: a shell round every seed, running out at one speed, seen
    // only where no other seed is nearer: the clusters' borders
    if (front > 0.0 && front < 1e5) {
        let fade = 1.0 - smoothstep(20.0, 60.0, front);
        for (var k = 0; k < 24; k++) {
            let s = k04_v(K04_CEN + k * 8 + 4);
            let oc = ro - s;
            let b = dot(oc, rd);
            let h = b * b - dot(oc, oc) + front * front;
            if (h <= 0.0) { continue; }
            let sh = sqrt(h);
            for (var e = -1.0; e < 2.0; e += 2.0) {
                let t = -b + e * sh;
                if (t <= 0.0) { continue; }
                let q = ro + rd * t;
                var mine = true;
                for (var j = 0; j < 24; j++) {
                    let d = q - k04_v(K04_CEN + j * 8 + 4);
                    if (j != k && dot(d, d) < front * front) { mine = false; break; }
                }
                if (mine) {
                    let edge = abs(dot(normalize(q - s), rd));
                    c += k04_pal(k) * (0.003 + 0.035 * pow(1.0 - edge, 5.0)) * fade;
                }
            }
        }
    }
    // the film's thread: the constellation of neurons, hung beyond the far
    // side of the field (the learner over its data) as the wide shots see it
    let sc = 30.0;
    let br = brain(ro / sc, rd, 1e3, vec3<f32>(-100.0, 16.0, 18.0) / sc, 30.0 / sc, 4.0 / 11.0, ev);
    c += br.rgb * 0.55;
    return vec4<f32>(c, 0.0);
}
