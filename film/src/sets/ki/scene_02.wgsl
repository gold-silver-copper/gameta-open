// Scene 02 (gradient): a real loss landscape, flown over by a drone. The
// loss of a 2-24-24-1 MLP over a plane through its weight space (s02.rs),
// surveyed on the GPU on a 512 x 512 grid, stands as a range 24 units wide:
// height is the log of the loss. The plateau where training starts lies in
// the middle, the mirror images of the solutions (every answer wrong) are
// the peaks, and two valleys hold the solutions. After the survey 12,288
// optimisers are released and run down with their real gradients: SGD
// amber, momentum green, Adam blue, each a comet over its own river of
// light. A contour line in each colour marks the height of that kind's
// mean loss: the three waterlines sink as they learn, SGD's last. When
// most have found a valley a wave of light runs out of the deepest one.
// State G(): heights, trails, glow, the heads' picture, the info block (the
// drone's camera, the valley, the waterlines), all from s02_land.wgsl.

const K02_W: f32 = 12.0;
const K02_GRID: i32 = 512;
const K02_CELLS: i32 = 262144;
const K02_GLW: i32 = 1048576;
const K02_SCR: i32 = 1097728;
const K02_INFO: i32 = 1788928;
const K02_KH: f32 = 0.5;
const K02_TOP: f32 = 0.76;

fn k02_i(i: i32) -> f32 { return G(K02_INFO + i); }
fn k02_cell(x: i32, y: i32) -> f32 { return G(clamp(y, 0, K02_GRID - 1) * K02_GRID + clamp(x, 0, K02_GRID - 1)); }
// The grid cell coordinates of a point of the ground.
fn k02_g(xz: vec2<f32>) -> vec2<f32> { return vec2<f32>(xz.x + K02_W, K02_W - xz.y) / (2.0 * K02_W) * f32(K02_GRID) - 0.5; }
fn k02_height(xz: vec2<f32>) -> f32 {
    let q = k02_g(xz);
    let i = vec2<i32>(floor(q));
    let f = fract(q);
    let h = mix(mix(k02_cell(i.x, i.y), k02_cell(i.x + 1, i.y), f.x), mix(k02_cell(i.x, i.y + 1), k02_cell(i.x + 1, i.y + 1), f.x), f.y);
    // past the surveyed plane the ground settles to a dark plain
    let out = max(max(abs(xz.x), abs(xz.y)) - K02_W, 0.0);
    return mix(h, -0.8, smoothstep(0.0, 5.0, out));
}
// A trail plane (0 SGD, 1 momentum, 2 Adam), bilinear.
fn k02_trail(k: i32, xz: vec2<f32>) -> f32 {
    let q = k02_g(xz);
    let i = vec2<i32>(floor(q));
    let f = fract(q);
    let b = (1 + k) * K02_CELLS;
    let x0 = clamp(i.x, 0, K02_GRID - 1);
    let x1 = clamp(i.x + 1, 0, K02_GRID - 1);
    let y0 = clamp(i.y, 0, K02_GRID - 1) * K02_GRID;
    let y1 = clamp(i.y + 1, 0, K02_GRID - 1) * K02_GRID;
    return mix(mix(G(b + y0 + x0), G(b + y0 + x1), f.x), mix(G(b + y1 + x0), G(b + y1 + x1), f.x), f.y);
}
// The rivers' light round them (128 x 128 rgb), bilinear.
fn k02_glow(xz: vec2<f32>) -> vec3<f32> {
    let q = (k02_g(xz) + 0.5) / 4.0 - 0.5;
    let i = vec2<i32>(floor(q));
    let f = fract(q);
    var c = vec3<f32>(0.0);
    for (var k = 0; k < 4; k++) {
        let x = clamp(i.x + (k & 1), 0, 127);
        let y = clamp(i.y + (k >> 1), 0, 127);
        let o = K02_GLW + 3 * (y * 128 + x);
        let w = select(1.0 - f.x, f.x, (k & 1) == 1) * select(1.0 - f.y, f.y, (k >> 1) == 1);
        c += vec3<f32>(G(o), G(o + 1), G(o + 2)) * w;
    }
    return c;
}
fn k02_scr(x: i32, y: i32) -> vec3<f32> {
    if (x < 0 || y < 0 || x >= 640 || y >= 360) { return vec3<f32>(0.0); }
    let o = K02_SCR + 3 * (y * 640 + x);
    return vec3<f32>(G(o), G(o + 1), G(o + 2));
}
fn k02_col(k: i32) -> vec3<f32> {
    if (k == 0) { return vec3<f32>(1.0, 0.42, 0.1); }
    if (k == 1) { return vec3<f32>(0.3, 1.0, 0.42); }
    return vec3<f32>(0.32, 0.58, 1.0);
}

fn map_02(p: vec3<f32>) -> vec2<f32> {
    // above the highest peak nothing is near: step down to it at once
    if (p.y > K02_TOP + 0.1) { return U2(p.y - K02_TOP, 6.0); }
    let h = k02_height(p.xz);
    return U2((p.y - h) * 0.5, 6.0);
}

fn look_02() -> Look {
    var eye = vec3<f32>(k02_i(0), k02_i(1), k02_i(2));
    var at = vec3<f32>(k02_i(3), k02_i(4), k02_i(5));
    if (length(eye - at) < 1e-3) {
        eye = vec3<f32>(-9.0, 8.0, 12.0);
        at = vec3<f32>(0.0, -1.0, 0.0);
    }
    var l = look_default(eye, at);
    l.fov = select(1.05, k02_i(6), k02_i(6) > 0.2);
    l.top = vec3<f32>(0.004, 0.007, 0.016);
    l.bottom = vec3<f32>(0.001, 0.0015, 0.003);
    // the studio's key points into the ground: its shadow test ends at once
    // (the scene lights its ground itself in vol_02)
    l.key = vec3<f32>(0.0, -1.0, 0.0);
    l.key_col = vec3<f32>(0.0);
    return focus(l, k02_i(7), k02_i(8));
}

// The sky over the range: night, a pale band low in the far side, stars.
fn k02_sky(rd: vec3<f32>) -> vec3<f32> {
    let y = rd.y;
    var c = mix(vec3<f32>(0.018, 0.03, 0.055), vec3<f32>(0.002, 0.004, 0.012), smoothstep(-0.05, 0.5, y));
    c += vec3<f32>(0.05, 0.07, 0.1) * exp(-abs(y - 0.02) * 18.0) * 0.6;
    let s = rd * 220.0;
    let cell = floor(s);
    let h = hash(cell);
    let star = smoothstep(0.985, 1.0, h) * smoothstep(0.42, 0.0, length(fract(s) - 0.5)) * smoothstep(0.0, 0.15, y);
    c += vec3<f32>(0.7, 0.8, 1.0) * star * 0.5;
    return c;
}

// A thin line where `d` (world units) is zero, `px` world units a pixel.
fn k02_line(d: f32, px: f32, wd: f32) -> f32 { return 1.0 - smoothstep(px * wd * 0.5, px * wd, abs(d)); }

fn k02_ground(p: vec3<f32>, rd: vec3<f32>, t: f32) -> vec3<f32> {
    let xz = p.xz;
    let h = k02_height(xz);
    let e = 0.05;
    let hx = (k02_height(xz + vec2<f32>(e, 0.0)) - k02_height(xz - vec2<f32>(e, 0.0))) / (2.0 * e);
    let hz = (k02_height(xz + vec2<f32>(0.0, e)) - k02_height(xz - vec2<f32>(0.0, e))) / (2.0 * e);
    let n = normalize(vec3<f32>(-hx, 1.0, -hz));
    let slope = max(length(vec2<f32>(hx, hz)), 0.04);
    let px = t * 0.0016 + 0.002;
    let inside = 1.0 - smoothstep(K02_W - 0.3, K02_W + 0.2, max(abs(xz.x), abs(xz.y)));
    let hmin = select(-2.6, k02_i(11), k02_i(21) > 0.5);
    let hmax = select(0.7, k02_i(12), k02_i(21) > 0.5);
    let s = clamp((h - hmin) / max(hmax - hmin, 0.1), 0.0, 1.0);
    // the ground: deep blue valleys, a grey plateau, ember peaks (wrong)
    var alb = mix(vec3<f32>(0.03, 0.07, 0.14), vec3<f32>(0.08, 0.08, 0.09), smoothstep(0.1, 0.75, s));
    alb = mix(alb, vec3<f32>(0.2, 0.06, 0.035), smoothstep(0.8, 1.0, s));
    // a cool moon behind the range and a warm low light from the near side
    let key = normalize(vec3<f32>(-0.45, 0.5, -0.75));
    let dif = pow(max(dot(n, key) * 0.6 + 0.4, 0.0), 2.0);
    let fill = max(dot(n, normalize(vec3<f32>(0.6, 0.25, 0.75))), 0.0);
    var c = alb * (vec3<f32>(0.55, 0.65, 0.85) * dif * 1.2 + vec3<f32>(0.5, 0.3, 0.2) * fill * 0.35 + 0.1);
    let rim = pow(1.0 - max(dot(n, -rd), 0.0), 4.0);
    c += vec3<f32>(0.04, 0.06, 0.1) * rim;
    // contours of equal loss, every e^(0.4) of it
    let ci = h / (K02_KH * 0.4);
    let cd = (fract(ci + 0.5) - 0.5) * K02_KH * 0.4 / slope;
    let deep = 1.0 - s;
    // the confluence: once most have found a valley, a wave of light runs
    // out of the deepest one and every contour it crosses flares
    let v = vec2<f32>(k02_i(9), k02_i(10));
    let dv = length(xz - v);
    let tc = k02_i(18);
    var wave = 0.0;
    if (tc > 0.0) {
        let age = T - tc;
        let r = age * 4.5;
        wave = exp(-(dv - r) * (dv - r) * 1.5) * exp(-age * 0.3) * step(0.0, age);
    }
    c += mix(vec3<f32>(0.5, 0.25, 0.12), vec3<f32>(0.25, 0.55, 0.95), deep) * k02_line(cd, px, 1.6) * (0.16 + wave * 2.5) * inside;
    c += vec3<f32>(0.4, 0.7, 1.0) * wave * 0.12 * inside;
    // the plane's coordinates, a line every 0.25 of a and b
    let q = (vec2<f32>(xz.x, -xz.y) + K02_W) / (2.0 * K02_W) * 4.5 / 0.25;
    let gd = (abs(fract(q + 0.5) - 0.5)) * 0.25 / 4.5 * 2.0 * K02_W;
    let gl = max(k02_line(gd.x, px, 1.2), k02_line(gd.y, px, 1.2));
    c += vec3<f32>(0.3, 0.4, 0.6) * gl * 0.05 * inside;
    // the survey: ground not yet measured is a dark void; the front cuts
    // the range's profile in a line of light and a curtain under it
    let row = k02_i(13);
    let gy = k02_g(xz).y;
    if (row < f32(K02_GRID)) {
        let d = row - gy;
        if (d < -0.5) {
            c = vec3<f32>(0.004, 0.007, 0.014) + vec3<f32>(0.2, 0.4, 0.7) * gl * 0.03;
        }
        let wall = 1.0 - smoothstep(0.2, 0.6, n.y);
        c += vec3<f32>(0.35, 0.75, 1.0) * (exp(-d * d * 0.08) * 1.6 * (1.0 - wall) + wall * exp(-abs(d) * 0.4) * 0.35 + step(0.0, d) * exp(-d * 0.03) * 0.08) * inside;
    }
    // the rivers' light on the ground round them
    let gw = 1.0 - exp(-k02_glow(xz) * 0.02);
    let lit = vec3<f32>(1.0, 0.42, 0.1) * gw.x + vec3<f32>(0.3, 1.0, 0.42) * gw.y + vec3<f32>(0.32, 0.58, 1.0) * gw.z;
    c += (alb * 3.0 + 0.015) * lit;
    // the rivers themselves
    let tr = 1.0 - exp(-vec3<f32>(k02_trail(0, xz), k02_trail(1, xz), k02_trail(2, xz)) * 0.025);
    let rv = vec3<f32>(1.0, 0.42, 0.1) * tr.x + vec3<f32>(0.3, 1.0, 0.42) * tr.y + vec3<f32>(0.32, 0.58, 1.0) * tr.z;
    c += rv * 0.45 * inside;
    // the waterlines: each kind's mean loss as a contour of its colour
    if (k02_i(20) > 0.5) {
        for (var k = 0; k < 3; k++) {
            let wd = (h - k02_i(15 + k)) / slope;
            c += k02_col(k) * k02_line(wd, px, 2.4) * 0.55 * inside;
        }
    }
    // the deepest valley: a pale light pooled at its floor as they arrive,
    // flaring at the confluence
    let flare = select(0.0, exp(-max(T - tc, 0.0) * 0.8) * 2.0, tc > 0.0);
    c += vec3<f32>(0.5, 0.75, 1.0) * exp(-dv * dv * 1.2) * (0.35 * k02_i(19) + flare);
    return c;
}

fn vol_02(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> {
    var c = k02_sky(rd);
    let haze = mix(vec3<f32>(0.006, 0.011, 0.024), vec3<f32>(0.016, 0.026, 0.046), exp(-max(rd.y, 0.0) * 8.0));
    if (tmax < 59.0) {
        let p = ro + rd * tmax;
        c = k02_ground(p, rd, tmax);
        c = mix(c, haze, 1.0 - exp(-tmax * 0.022));
    }
    // the heads: comets in the drone's picture (s02_land.wgsl's proj)
    let l = look_02();
    let fw = normalize(l.at - l.eye);
    let rt = normalize(cross(fw, vec3<f32>(0.0, 1.0, 0.0)));
    let up = cross(rt, fw);
    let f = 0.5 / tan(l.fov * 0.5);
    let uv = vec2<f32>(dot(rd, rt), dot(rd, up)) * f / max(dot(rd, fw), 1e-3);
    let q = vec2<f32>(uv.x * 360.0 + 320.0, -uv.y * 360.0 + 180.0) - 0.5;
    let i = vec2<i32>(floor(q));
    let fr = fract(q);
    var hd = mix(mix(k02_scr(i.x, i.y), k02_scr(i.x + 1, i.y), fr.x), mix(k02_scr(i.x, i.y + 1), k02_scr(i.x + 1, i.y + 1), fr.x), fr.y);
    var halo = vec3<f32>(0.0);
    for (var j = 0; j < 6; j++) {
        let a = f32(j) * 1.0472 + 0.5;
        let o = vec2<i32>(round(vec2<f32>(cos(a), sin(a)) * 2.0));
        halo += k02_scr(i.x + o.x, i.y + o.y);
    }
    hd = hd * 0.95 + halo * 0.025;
    c += hd / (1.0 + max(hd.r, max(hd.g, hd.b))) * 1.3;
    // the film's thread: the constellation, hanging over the plateau where
    // every optimiser began, beyond it
    let bc = vec3<f32>(-5.6, 2.9, 2.667);
    let br = brain(ro, rd, tmax, bc, 1.2, 2.0 / 11.0, M().w);
    c += br.rgb * 0.8;
    return vec4<f32>(c, 1.0);
}
