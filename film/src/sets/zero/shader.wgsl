// STUNDE NULL's own scenes, one fullscreen pass: the station clock (at one
// minute to midnight, and at zero in the morning light), the rails in the
// snow, the rubble at dawn. p is centred, y up, the screen's height 1.

struct U {
    res: vec2<f32>,
    time: f32,
    scene: f32,
    local: f32,
    length: f32,
    beat: f32,
    pad: f32,
};
@group(0) @binding(0) var<uniform> u: U;

@vertex
fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    return fullscreen(i);
}

const PI: f32 = 3.14159265;

fn h1(x: f32) -> f32 { return fract(sin(x * 127.1) * 43758.5453); }
fn h2(p: vec2<f32>) -> f32 { return fract(sin(dot(p, vec2<f32>(127.1, 311.7))) * 43758.5453); }
fn noise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let w = f * f * (3.0 - 2.0 * f);
    return mix(mix(h2(i), h2(i + vec2<f32>(1.0, 0.0)), w.x),
               mix(h2(i + vec2<f32>(0.0, 1.0)), h2(i + vec2<f32>(1.0, 1.0)), w.x), w.y);
}
fn fbm(p0: vec2<f32>) -> f32 {
    var p = p0;
    var a = 0.5;
    var s = 0.0;
    for (var i = 0; i < 5; i++) {
        s += a * noise(p);
        p = p * 2.03 + vec2<f32>(1.7, 9.2);
        a *= 0.5;
    }
    return s;
}
fn rot(a: f32) -> mat2x2<f32> { let c = cos(a); let s = sin(a); return mat2x2<f32>(c, s, -s, c); }
fn box(p: vec2<f32>, b: vec2<f32>) -> f32 {
    let d = abs(p) - b;
    return length(max(d, vec2<f32>(0.0))) + min(max(d.x, d.y), 0.0);
}
fn circle(p: vec2<f32>, r: f32) -> f32 { return length(p) - r; }
fn seg(p: vec2<f32>, a: vec2<f32>, b: vec2<f32>) -> f32 {
    let pa = p - a;
    let ba = b - a;
    let h = clamp(dot(pa, ba) / dot(ba, ba), 0.0, 1.0);
    return length(pa - ba * h);
}
// Fill of a distance: 1 inside, soft over a pixel.
fn fill(d: f32) -> f32 { return 1.0 - smoothstep(0.0, 1.5 / u.res.y, d); }
fn glow(d: f32, k: f32) -> f32 { return k / (k + max(d, 0.0) * max(d, 0.0) * 4000.0); }

// Seconds a beat lasts (72 bpm): the clock ticks on the beat.
const BEAT: f32 = 0.8333333;

fn snowfall(p: vec2<f32>, t: f32, wind: f32) -> f32 {
    var s = 0.0;
    for (var i = 0; i < 3; i++) {
        let fi = f32(i);
        let sc = 18.0 + fi * 14.0;
        let sp = vec2<f32>(p.x * sc + t * (wind + fi) + sin(p.y * 4.0 + t + fi) * 0.4, p.y * sc + t * (3.0 + fi * 1.5));
        let g = floor(sp);
        let f = fract(sp) - vec2<f32>(h2(g), h2(g + 1.0));
        s = max(s, smoothstep(0.09 - fi * 0.02, 0.0, length(f)) * step(0.55, h2(g + 5.0)) * (0.5 + 0.25 * fi));
    }
    return s;
}

// ---------- the clock ----------

fn hand(p: vec2<f32>, a: f32, back: f32, len: f32, w: f32) -> f32 {
    let d = vec2<f32>(sin(a), cos(a));
    return seg(p, -d * back, d * len) - w;
}

// `zero`: 0 at one minute to midnight in the rain, 1 at zero hour in the
// morning light.
fn s_clock(p0: vec2<f32>, t: f32, zero: f32) -> vec3<f32> {
    let p = p0;
    // Behind: a wet, dark station hall, or a pale morning.
    var c = mix(vec3<f32>(0.03, 0.035, 0.045), vec3<f32>(0.08, 0.09, 0.11), smoothstep(-0.6, 0.5, p.y));
    let rain = step(0.93, h2(vec2<f32>(floor(p.x * 140.0), floor(p.y * 6.0 + t * 30.0 + h1(floor(p.x * 140.0)) * 9.0))));
    c += vec3<f32>(0.06) * rain * (1.0 - zero);
    let morning = mix(vec3<f32>(0.75, 0.62, 0.5), vec3<f32>(0.35, 0.38, 0.45), smoothstep(-0.4, 0.6, p.y));
    c = mix(c, morning, zero);
    // A lamp's glow behind the clock.
    c += vec3<f32>(1.0, 0.85, 0.6) * 0.25 * exp(-length(p - vec2<f32>(0.3, 0.07)) * 3.0) * (1.0 - 0.5 * zero);

    let r = 0.36;
    // Right of centre: the captions sit at the left.
    let q = p - vec2<f32>(0.3, 0.02);
    let d = length(q);
    // Bracket from above.
    c = mix(c, vec3<f32>(0.02), fill(box(q - vec2<f32>(0.0, 0.5), vec2<f32>(0.012, 0.14))));
    // Bezel and face.
    let bezel = abs(d - r - 0.012) - 0.016;
    var face = mix(vec3<f32>(0.86, 0.85, 0.8), vec3<f32>(0.95, 0.93, 0.88), zero);
    face *= 1.0 - 0.15 * smoothstep(0.0, r, d);
    c = mix(c, face, fill(d - r));
    c = mix(c, vec3<f32>(0.06, 0.06, 0.07), fill(bezel));
    // Sixty marks, the hours as bars.
    let a = atan2(q.x, q.y);
    let k = round(a / (2.0 * PI) * 60.0);
    let ma = k / 60.0 * 2.0 * PI;
    let md = vec2<f32>(sin(ma), cos(ma));
    let hour = abs(k % 5.0) < 0.5;
    let inner = select(r * 0.9, r * 0.74, hour);
    let mark = seg(q, md * inner, md * r * 0.95) - select(0.003, 0.011, hour);
    c = mix(c, vec3<f32>(0.05), fill(mark) * step(d, r));

    // The time: 23:59 and the seconds ticking on the beat toward zero; at
    // zero the hands stand at twelve.
    let ticks = floor(t / BEAT);
    let sec = mix(min(43.0 + ticks, 59.0), min(ticks, 59.0), zero);
    let minute = mix(59.0 + sec / 60.0, sec / 60.0, zero);
    let hours = mix(11.0 + minute / 60.0, minute / 60.0, zero);
    // The second hand settles after each tick, a little overshoot.
    let since = fract(t / BEAT) * BEAT;
    let settle = exp(-since * 18.0) * sin(since * 60.0) * 0.012;
    let sa = (sec / 60.0) * 2.0 * PI + settle;
    let shadow = vec2<f32>(0.006, -0.008);
    let hh = hand(q, hours / 12.0 * 2.0 * PI, 0.05, r * 0.55, 0.016);
    let mh = hand(q, minute / 60.0 * 2.0 * PI, 0.06, r * 0.86, 0.011);
    let sh = min(hand(q, sa, 0.09, r * 0.62, 0.0035), circle(q - vec2<f32>(sin(sa), cos(sa)) * r * 0.62, 0.028));
    let hs = min(hand(q - shadow, hours / 12.0 * 2.0 * PI, 0.05, r * 0.55, 0.016), hand(q - shadow, minute / 60.0 * 2.0 * PI, 0.06, r * 0.86, 0.011));
    c = mix(c, c * 0.75, fill(hs - 0.004) * step(d, r) * 0.6);
    c = mix(c, vec3<f32>(0.04), fill(min(hh, mh)));
    c = mix(c, vec3<f32>(0.75, 0.08, 0.06), fill(sh));
    c = mix(c, vec3<f32>(0.04), fill(circle(q, 0.012)));
    // Glass: a soft sheen, raindrops on it at night.
    c += vec3<f32>(0.12) * smoothstep(0.25, 0.0, length(q - vec2<f32>(-0.12, 0.16))) * step(d, r);
    let drops = step(0.985, h2(floor(q * 90.0))) * step(d, r) * (1.0 - zero);
    c += vec3<f32>(0.15) * drops;
    return c;
}

// ---------- the rails ----------

fn s_rails(p: vec2<f32>, t: f32) -> vec3<f32> {
    let horizon = 0.02;
    let cam = 1.6;
    // A low, heavy dusk.
    var c = mix(vec3<f32>(0.42, 0.4, 0.44), vec3<f32>(0.18, 0.18, 0.22), smoothstep(0.0, 0.5, p.y));
    c = mix(c, vec3<f32>(0.3), fbm(vec2<f32>(p.x * 2.0 + t * 0.03, p.y * 3.0)) * 0.3 * step(horizon, p.y));
    let travel = t * 1.1;
    if (p.y < horizon) {
        let z = cam / (horizon - p.y);
        let x = p.x * z;
        let zz = z + travel;
        // Snow on the ground, darker toward the rails' bed.
        c = mix(vec3<f32>(0.62, 0.63, 0.66), vec3<f32>(0.42, 0.42, 0.45), smoothstep(8.0, 60.0, z));
        c -= vec3<f32>(0.05) * fbm(vec2<f32>(x * 0.6, zz * 0.3));
        let bed = smoothstep(2.4, 1.6, abs(x));
        c = mix(c, vec3<f32>(0.32, 0.31, 0.32), bed * 0.6);
        // Sleepers, then the two rails.
        let sleeper = step(fract(zz / 0.65), 0.28) * step(abs(x), 1.3);
        c = mix(c, vec3<f32>(0.14, 0.12, 0.11), sleeper * 0.8 * smoothstep(80.0, 10.0, z));
        let w = 0.035 * z / cam * 0.6 + 0.0;
        let rail = smoothstep(w + 0.02 * z * 0.01, w, abs(abs(x) - 0.72) - 0.035);
        c = mix(c, vec3<f32>(0.08, 0.08, 0.09), rail);
        c = mix(c, vec3<f32>(0.5, 0.52, 0.56), rail * 0.3);
        // Fog toward the gate.
        c = mix(c, vec3<f32>(0.4, 0.39, 0.42), smoothstep(30.0, 120.0, z) * 0.7);
    }
    // Fence posts each side, bent in at the top, and their wires.
    for (var side = -1; side <= 1; side += 2) {
        let sx = f32(side) * 9.0;
        for (var i = 0; i < 18; i++) {
            let zp = f32(i) * 5.0 + 4.0 - (travel % 5.0);
            if (zp < 1.0) { continue; }
            let px = sx / zp;
            let base = horizon - cam / zp;
            let top = horizon + (3.0 - cam) / zp;
            let bend = vec2<f32>(px - f32(side) * 0.6 / zp, top + 0.3 / zp);
            var d = seg(p, vec2<f32>(px, base), vec2<f32>(px, top)) - 0.07 / zp;
            d = min(d, seg(p, vec2<f32>(px, top), bend) - 0.05 / zp);
            c = mix(c, vec3<f32>(0.1, 0.1, 0.11), fill(d) * smoothstep(110.0, 30.0, zp));
        }
        // Wires: lines at heights, converging.
        for (var k = 0; k < 5; k++) {
            let hgt = 0.6 + f32(k) * 0.55;
            let zx = sx / p.x;
            if (zx > 1.0 && sign(p.x) == f32(side)) {
                let wy = horizon + (hgt - cam) / zx;
                c = mix(c, vec3<f32>(0.12), smoothstep(1.2 / u.res.y, 0.0, abs(p.y - wy)) * 0.7 * smoothstep(110.0, 20.0, zx));
            }
        }
    }
    // The gatehouse ahead: two long wings, a tower with a pitched roof, the
    // arch the rails run into.
    let gz = max(70.0 - travel, 8.0);
    let g = (p - vec2<f32>(0.0, horizon)) * gz;
    let lift = cam;
    var gate = box(g - vec2<f32>(0.0, 3.0 - lift), vec2<f32>(60.0, 3.0));
    gate = min(gate, box(g - vec2<f32>(0.0, 7.0 - lift), vec2<f32>(5.0, 7.0)));
    let roof = max(abs(g.x) * 0.7 + (g.y - (16.5 - lift)), -(g.y - (14.0 - lift)));
    gate = min(gate, roof);
    let arch = min(box(g - vec2<f32>(0.0, 1.8 - lift), vec2<f32>(2.2, 1.8)), circle(g - vec2<f32>(0.0, 3.6 - lift), 2.2));
    gate = max(gate, -arch);
    let windows = step(0.5, fract(g.x / 3.0)) * step(abs(g.y - (4.2 - lift)), 0.5) * step(5.5, abs(g.x));
    let haze = smoothstep(120.0, 30.0, gz);
    c = mix(c, mix(vec3<f32>(0.3, 0.29, 0.31), vec3<f32>(0.1, 0.09, 0.1), haze), fill(gate / gz) * step(-lift, g.y));
    c = mix(c, vec3<f32>(0.2, 0.19, 0.2), windows * fill(gate / gz) * 0.3);
    // Snow falling through it all.
    c = mix(c, vec3<f32>(0.92), snowfall(p, t, 0.8));
    return c;
}

// ---------- the rubble at dawn ----------

fn s_dawn(p: vec2<f32>, t: f32) -> vec3<f32> {
    let rise = smoothstep(0.0, u.length, t);
    var c = mix(vec3<f32>(0.95, 0.72, 0.52), vec3<f32>(0.38, 0.42, 0.55), smoothstep(-0.05, 0.55, p.y));
    let sun = vec2<f32>(0.25, -0.12 + 0.1 * rise);
    c += vec3<f32>(1.0, 0.85, 0.6) * (0.6 * exp(-length(p - sun) * 5.0) + fill(circle(p - sun, 0.04)));
    // Broken walls against the sky, the sky through their windows.
    for (var layer = 0; layer < 2; layer++) {
        let fl = f32(layer);
        let w = 0.16 - fl * 0.05;
        let px = p.x + fl * 0.41 + t * 0.006 * (1.0 + fl);
        let cell = floor(px / w);
        let lx = px - (cell + 0.5) * w;
        let ht = -0.12 + 0.28 * h1(cell + fl * 20.0) - fl * 0.08;
        let jag = ht - 0.1 * abs(noise(vec2<f32>(px * 25.0, cell)) - 0.3) - 0.07 * step(0.0, lx) * h1(cell + 3.0);
        var inside = step(p.y, jag) * step(abs(lx), w * 0.44 * (0.6 + 0.4 * h1(cell + 9.0)));
        let wx = fract(px / w * 4.0);
        let wy = fract(p.y * 22.0);
        let hole = step(0.3, wx) * step(wx, 0.7) * step(0.3, wy) * step(wy, 0.75) * step(0.3, h2(floor(vec2<f32>(px / w * 4.0, p.y * 22.0))));
        inside *= 1.0 - hole * step(-0.3, p.y);
        let tone = mix(vec3<f32>(0.16, 0.13, 0.13), vec3<f32>(0.3, 0.26, 0.25), fl);
        c = mix(c, tone + vec3<f32>(0.25, 0.15, 0.08) * (1.0 - fl) * smoothstep(0.4, 0.0, abs(lx)) * 0.2, inside);
    }
    // The rubble mound in front.
    let mound = -0.3 + 0.08 * fbm(vec2<f32>(p.x * 3.0, 0.5)) - 0.12 * p.x * p.x;
    let stones = fbm(p * 40.0);
    c = mix(c, vec3<f32>(0.22, 0.18, 0.16) + stones * 0.12, step(p.y, mound));
    // The women passing bricks hand to hand along the mound.
    for (var i = 0; i < 9; i++) {
        let fi = f32(i);
        let x = -0.75 + fi * 0.17;
        let y = -0.3 + 0.08 * fbm(vec2<f32>(x * 3.0, 0.5)) - 0.12 * x * x;
        let swing = sin(t * 2.5 - fi * 0.9);
        let q = p - vec2<f32>(x, y);
        var d = box(q - vec2<f32>(0.0, 0.05), vec2<f32>(0.016, 0.05)) - 0.006;
        d = min(d, max(circle(q - vec2<f32>(0.0, 0.065), 0.04), -q.y + 0.03 + abs(q.x) * 0.4));
        d = min(d, circle(q - vec2<f32>(0.0, 0.122), 0.014));
        d = min(d, circle(q - vec2<f32>(0.0, 0.128), 0.016) + step(q.y, 0.125) * 1.0);
        let hand = vec2<f32>(0.035 * swing, 0.07 + 0.01 * abs(swing));
        d = min(d, seg(q, vec2<f32>(0.0, 0.085), hand) - 0.005);
        let brick = box(q - hand - vec2<f32>(0.0, 0.006), vec2<f32>(0.01, 0.006));
        d = min(d, select(1e3, brick, swing > 0.0));
        c = mix(c, vec3<f32>(0.05, 0.04, 0.04), fill(d));
    }
    // Dust hanging in the low light.
    c += vec3<f32>(0.15, 0.1, 0.06) * fbm(vec2<f32>(p.x * 2.0 + t * 0.05, p.y * 4.0)) * smoothstep(0.1, -0.3, p.y);
    return c;
}

fn scene(i: i32, p: vec2<f32>, t: f32) -> vec3<f32> {
    switch i {
        case 0: { return s_clock(p, t, 0.0); }
        case 1: { return s_rails(p, t); }
        case 2: { return s_dawn(p, t); }
        default: { return s_clock(p, t, 1.0); }
    }
}

@fragment
fn fs(@builtin(position) frag: vec4<f32>) -> @location(0) vec4<f32> {
    let res = u.res;
    // A slow push on every shot.
    let zoom = 1.0 - 0.08 * u.local / u.length;
    let p = (vec2<f32>(frag.x, res.y - frag.y) - 0.5 * res) / res.y * zoom;
    let c = scene(i32(u.scene), p, u.local);
    return vec4<f32>(clamp(c, vec3<f32>(0.0), vec3<f32>(1.0)), 1.0);
}
