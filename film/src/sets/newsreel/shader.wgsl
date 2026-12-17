// Every scene of the demo, one fullscreen pass. p is centred, y up, the
// screen's height 1. Each scene is silhouettes against a sky, the way the
// newsreels and posters drew it, under one film look.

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

// ---------- shapes ----------

fn tank(q: vec2<f32>, dir: f32, aim: f32) -> f32 {
    let p = vec2<f32>(q.x * dir, q.y);
    var d = box(p - vec2<f32>(0.0, 0.025), vec2<f32>(0.11, 0.02)) - 0.008;
    d = min(d, box(p - vec2<f32>(0.0, 0.0), vec2<f32>(0.1, 0.018)) - 0.012);
    d = min(d, box(p - vec2<f32>(-0.01, 0.06), vec2<f32>(0.045, 0.018)) - 0.01);
    let bp = (p - vec2<f32>(0.03, 0.065));
    let ba = vec2<f32>(cos(aim), sin(aim)) * 0.11;
    d = min(d, seg(p, vec2<f32>(0.03, 0.065), vec2<f32>(0.03, 0.065) + ba) - 0.006);
    return d + 0.0 * bp.x;
}

fn plane(q: vec2<f32>, s: f32) -> f32 {
    // Seen from below: wings, tailplane, fuselage. Nose along +y.
    let p = q / s;
    var d = box(p, vec2<f32>(0.018, 0.12)) - 0.01;
    let w = vec2<f32>(abs(p.x), p.y - 0.02);
    d = min(d, seg(w, vec2<f32>(0.0, 0.0), vec2<f32>(0.17, -0.02)) - 0.022 + w.x * 0.08);
    d = min(d, seg(vec2<f32>(abs(p.x), p.y + 0.1), vec2<f32>(0.0, 0.0), vec2<f32>(0.06, -0.005)) - 0.012);
    return d * s;
}

fn side_plane(q: vec2<f32>, s: f32) -> f32 {
    // In profile, nose along +x.
    let p = q / s;
    var d = box(p, vec2<f32>(0.14, 0.018)) - 0.012;
    d = min(d, seg(p, vec2<f32>(-0.13, 0.0), vec2<f32>(-0.16, 0.06)) - 0.012);
    d = min(d, box(p - vec2<f32>(0.02, -0.005), vec2<f32>(0.05, 0.006)) - 0.004);
    return d * s;
}

fn ship(q: vec2<f32>, s: f32) -> f32 {
    let p = q / s;
    var d = box(p, vec2<f32>(0.4, 0.03)) - 0.0;
    d = max(d, -(p.y - 0.0 + 0.6 * abs(p.x) - 0.24 - 0.03));
    d = min(d, box(p - vec2<f32>(0.0, 0.06), vec2<f32>(0.18, 0.03)));
    d = min(d, box(p - vec2<f32>(0.02, 0.12), vec2<f32>(0.05, 0.04)));
    d = min(d, box(p - vec2<f32>(-0.06, 0.15), vec2<f32>(0.012, 0.1)));
    d = min(d, box(p - vec2<f32>(0.12, 0.1), vec2<f32>(0.014, 0.05)));
    d = min(d, seg(p, vec2<f32>(0.2, 0.08), vec2<f32>(0.34, 0.09)) - 0.008);
    d = min(d, seg(p, vec2<f32>(-0.2, 0.08), vec2<f32>(-0.33, 0.09)) - 0.008);
    return d * s;
}

fn boat(q: vec2<f32>, s: f32) -> f32 {
    let p = q / s;
    var d = box(p, vec2<f32>(0.1, 0.02));
    d = max(d, -(p.y + 0.4 * abs(p.x) - 0.06));
    d = min(d, box(p - vec2<f32>(0.02, 0.04), vec2<f32>(0.03, 0.02)));
    d = min(d, box(p - vec2<f32>(-0.03, 0.09), vec2<f32>(0.004, 0.08)));
    return d * s;
}

// A row of buildings: height per cell from a hash, windows lit.
fn skyline(p: vec2<f32>, seed: f32, base: f32, tall: f32, w: f32) -> vec2<f32> {
    let cell = floor(p.x / w);
    let hgt = base + tall * h1(cell + seed) * h1(cell * 1.3 + seed + 3.0);
    let inside = step(p.y, hgt);
    let lx = fract(p.x / w * 4.0);
    let ly = fract(p.y * 60.0);
    let lit = step(0.6, h2(floor(vec2<f32>(p.x / w * 4.0, p.y * 60.0)) + seed)) * step(0.3, lx) * step(lx, 0.7) * step(0.3, ly) * step(ly, 0.7);
    return vec2<f32>(inside, lit * inside * step(p.y, hgt - 0.01));
}

fn searchlight(p: vec2<f32>, origin: vec2<f32>, a: f32, width: f32) -> f32 {
    let d = p - origin;
    let dir = vec2<f32>(sin(a), cos(a));
    let along = dot(d, dir);
    let across = abs(d.x * dir.y - d.y * dir.x);
    return step(0.0, along) * exp(-across / (width * along + 0.003) * 1.5) * exp(-along * 0.6);
}

fn smoke(p: vec2<f32>, x: f32, t: f32, base: f32) -> f32 {
    let q = p - vec2<f32>(x, base);
    let wid = 0.03 + max(q.y, 0.0) * 0.35;
    let n = fbm(vec2<f32>(q.x * 8.0, q.y * 5.0 - t * 0.8) + x * 10.0);
    return smoothstep(wid, wid * 0.3, abs(q.x - q.y * q.y * 0.6 + (n - 0.5) * 0.12)) * step(0.0, q.y) * smoothstep(0.5, 0.0, q.y * 0.6) * (0.5 + n);
}

fn burst(p: vec2<f32>, c: vec2<f32>, age: f32) -> vec3<f32> {
    if (age < 0.0 || age > 1.5) { return vec3<f32>(0.0); }
    let r = length(p - c);
    let flash = exp(-age * 6.0) * 0.02 / (r * r + 0.0004);
    let ring = smoothstep(0.012, 0.0, abs(r - age * 0.08)) * exp(-age * 3.0);
    let puff = smoothstep(0.03 + age * 0.03, 0.0, r) * (1.0 - age / 1.5);
    return vec3<f32>(1.0, 0.7, 0.35) * (flash + ring) + vec3<f32>(-0.25) * puff;
}

fn stars(p: vec2<f32>) -> f32 {
    let g = floor(p * 120.0);
    let h = h2(g);
    let f = fract(p * 120.0) - 0.5;
    return step(0.985, h) * smoothstep(0.25, 0.0, length(f)) * (0.5 + 0.5 * sin(u.time * 3.0 + h * 50.0));
}

// ---------- scenes ----------

fn s_title(p: vec2<f32>, t: f32) -> vec3<f32> {
    var c = mix(vec3<f32>(0.02, 0.03, 0.08), vec3<f32>(0.08, 0.1, 0.18), smoothstep(-0.5, 0.5, -p.y));
    c += vec3<f32>(stars(p) * 0.8);
    for (var i = 0; i < 5; i++) {
        let fi = f32(i);
        let a = sin(t * (0.3 + 0.1 * fi) + fi * 1.7) * 0.7;
        c += vec3<f32>(0.5, 0.55, 0.6) * searchlight(p, vec2<f32>(-0.8 + fi * 0.4, -0.45), a, 0.04) * 0.6;
    }
    // Copper bars, rolled across the middle, as every demo opens.
    for (var i = 0; i < 4; i++) {
        let fi = f32(i);
        let y = sin(t * 1.3 + fi * 0.8) * 0.12;
        let bar = exp(-pow((p.y - y) * 40.0, 2.0));
        c = mix(c, vec3<f32>(0.6, 0.15 + fi * 0.08, 0.05), bar * 0.6 * smoothstep(0.0, 2.0, t));
    }
    let city = skyline(p, 1.0, -0.42, 0.15, 0.06);
    c = mix(c, vec3<f32>(0.0), city.x);
    return c;
}

fn s_poland(p: vec2<f32>, t: f32) -> vec3<f32> {
    var c = mix(vec3<f32>(0.95, 0.55, 0.25), vec3<f32>(0.3, 0.15, 0.2), smoothstep(-0.1, 0.5, p.y));
    c = mix(c, vec3<f32>(1.0, 0.9, 0.6), smoothstep(0.25, 0.0, length(p - vec2<f32>(0.3, -0.05))) * 0.8);
    // Far hills.
    let hill = -0.12 + 0.05 * fbm(vec2<f32>(p.x * 2.0 + t * 0.02, 0.0));
    c = mix(c, vec3<f32>(0.35, 0.18, 0.15), step(p.y, hill));
    // Bombers in formation, in profile.
    for (var i = 0; i < 5; i++) {
        let fi = f32(i);
        let at = vec2<f32>(fract(t * 0.05 + fi * 0.07) * 3.0 - 1.5, 0.3 - fi * 0.03 + 0.02 * abs(fi - 2.0));
        c = mix(c, vec3<f32>(0.1, 0.05, 0.08), fill(side_plane(p - at, 0.25)));
    }
    // Dust and the ground.
    let ground = -0.25;
    c = mix(c, vec3<f32>(0.12, 0.07, 0.05), step(p.y, ground));
    // Tanks in a column, near and far.
    for (var i = 0; i < 6; i++) {
        let fi = f32(i);
        let far = f32(i % 2);
        let s = mix(1.0, 0.6, far);
        let x = fract(t * 0.04 * s + fi * 0.19) * 3.0 - 1.5;
        let y = mix(ground - 0.06, ground + 0.01, far);
        let bob = sin(t * 9.0 + fi) * 0.002;
        let q = (p - vec2<f32>(x, y + bob)) / s;
        let d = tank(q, 1.0, 0.0);
        let dust = fbm(vec2<f32>((p.x - x) * 10.0 + t, p.y * 10.0)) * smoothstep(0.25, 0.0, length((q - vec2<f32>(-0.18, 0.02)) * vec2<f32>(0.5, 2.0)));
        c = mix(c, vec3<f32>(0.6, 0.4, 0.25), dust * 0.6);
        c = mix(c, vec3<f32>(0.05, 0.03, 0.03), fill(d * s));
    }
    return c;
}

fn s_dunkirk(p: vec2<f32>, t: f32) -> vec3<f32> {
    var c = mix(vec3<f32>(0.6, 0.62, 0.65), vec3<f32>(0.35, 0.38, 0.42), smoothstep(0.0, 0.5, p.y));
    let horizon = 0.0;
    // Smoke from the burning town, left.
    for (var i = 0; i < 3; i++) {
        let fi = f32(i);
        c = mix(c, vec3<f32>(0.1, 0.1, 0.1), clamp(smoke(p, -0.7 + fi * 0.15, t + fi * 3.0, horizon), 0.0, 1.0) * 0.8);
    }
    if (p.y < horizon) {
        let depth = horizon - p.y;
        let waves = sin(p.x * 40.0 / (depth + 0.05) + t * 2.0) * sin(p.x * 13.0 / (depth + 0.05) - t);
        c = mix(vec3<f32>(0.4, 0.45, 0.5), vec3<f32>(0.15, 0.2, 0.25), smoothstep(0.0, 0.3, depth));
        c += vec3<f32>(0.08) * waves * smoothstep(0.0, 0.2, depth);
    }
    // The beach, and men in lines walking out to the boats.
    let beach = -0.32 + 0.05 * p.x;
    if (p.y < beach) {
        c = vec3<f32>(0.55, 0.5, 0.4) - fbm(p * 30.0) * 0.1;
    }
    for (var i = 0; i < 40; i++) {
        let fi = f32(i);
        let x = -0.9 + fi * 0.025 + 0.01 * sin(fi);
        let y = beach - 0.02 - fi * 0.002;
        let man = box(p - vec2<f32>(x, y), vec2<f32>(0.003, 0.012)) - 0.002;
        let head = circle(p - vec2<f32>(x, y + 0.018), 0.004);
        c = mix(c, vec3<f32>(0.08), fill(min(man, head)));
    }
    // The little ships, rocking.
    for (var i = 0; i < 7; i++) {
        let fi = f32(i);
        let x = fract(fi * 0.37 - t * 0.01 * (1.0 + h1(fi))) * 2.4 - 1.2;
        let y = horizon - 0.03 - h1(fi + 4.0) * 0.18;
        let s = 0.4 + (horizon - y) * 3.0;
        let q = (p - vec2<f32>(x, y)) * rot(sin(t * 1.5 + fi) * 0.05);
        c = mix(c, vec3<f32>(0.08, 0.08, 0.1), fill(boat(q, s)));
    }
    // A destroyer standing off.
    c = mix(c, vec3<f32>(0.2, 0.22, 0.25), fill(ship(p - vec2<f32>(0.6, horizon + 0.005), 0.25)));
    return c;
}

fn s_britain(p0: vec2<f32>, t: f32) -> vec3<f32> {
    let p = p0;
    var c = mix(vec3<f32>(0.55, 0.7, 0.9), vec3<f32>(0.2, 0.35, 0.65), smoothstep(-0.5, 0.5, p.y));
    let cl = fbm(p * 2.5 + vec2<f32>(t * 0.05, 0.0));
    c = mix(c, vec3<f32>(0.95), smoothstep(0.5, 0.8, cl));
    // Dogfight: fighters on looping paths, each with its contrail.
    for (var i = 0; i < 4; i++) {
        let fi = f32(i);
        var trail = 1.0;
        var nearest = 1.0;
        for (var k = 0; k < 24; k++) {
            let tk = t - f32(k) * 0.06;
            let at = vec2<f32>(sin(tk * (0.6 + fi * 0.13) + fi * 2.0) * 0.7, sin(tk * (0.9 + fi * 0.07) + fi) * 0.35);
            let d = length(p - at) - 0.003 - f32(k) * 0.0006;
            if (k > 1) { trail = min(trail, d); }
        }
        let tk = t;
        let at = vec2<f32>(sin(tk * (0.6 + fi * 0.13) + fi * 2.0) * 0.7, sin(tk * (0.9 + fi * 0.07) + fi) * 0.35);
        let next = vec2<f32>(sin((tk + 0.01) * (0.6 + fi * 0.13) + fi * 2.0) * 0.7, sin((tk + 0.01) * (0.9 + fi * 0.07) + fi) * 0.35);
        let dir = normalize(next - at + vec2<f32>(1e-5));
        let a = atan2(dir.x, dir.y);
        nearest = plane((p - at) * rot(a), 0.25);
        c = mix(c, vec3<f32>(1.0), (1.0 - smoothstep(0.0, 0.006, trail)) * 0.7);
        c = mix(c, vec3<f32>(0.12, 0.14, 0.12), fill(nearest));
        // Tracers ahead of the fighter.
        let ahead = at + dir * fract(t * 4.0 + fi) * 0.3;
        c += vec3<f32>(1.0, 0.8, 0.3) * glow(length(p - ahead), 0.0005) * step(0.5, fract(t * 0.5 + fi * 0.25));
    }
    // A bomber stream far above.
    for (var i = 0; i < 6; i++) {
        let fi = f32(i);
        let at = vec2<f32>(fract(fi * 0.15 + t * 0.03) * 2.6 - 1.3, 0.38 + 0.03 * sin(fi * 3.0));
        c = mix(c, vec3<f32>(0.25), fill(plane((p - at) * rot(-PI * 0.5), 0.12)));
    }
    return c;
}

fn s_blitz(p: vec2<f32>, t: f32) -> vec3<f32> {
    var c = mix(vec3<f32>(0.5, 0.15, 0.05), vec3<f32>(0.04, 0.02, 0.05), smoothstep(-0.4, 0.4, p.y));
    c += vec3<f32>(0.6, 0.3, 0.1) * fbm(vec2<f32>(p.x * 3.0, p.y * 2.0 - t * 0.2)) * smoothstep(0.2, -0.4, p.y);
    for (var i = 0; i < 6; i++) {
        let fi = f32(i);
        let a = sin(t * (0.35 + 0.07 * fi) + fi * 2.1) * 0.6;
        c += vec3<f32>(0.6, 0.6, 0.7) * searchlight(p, vec2<f32>(-0.9 + fi * 0.36, -0.3), a, 0.03) * 0.5;
    }
    // Flak bursts.
    for (var i = 0; i < 8; i++) {
        let fi = f32(i);
        let cycle = 1.7 + h1(fi) * 1.3;
        let n = floor(t / cycle + h1(fi + 9.0));
        let age = fract(t / cycle + h1(fi + 9.0)) * cycle;
        let at = vec2<f32>(h1(n + fi * 13.0) * 1.8 - 0.9, 0.05 + h1(n * 7.0 + fi) * 0.4);
        c += burst(p, at, age) * 0.6;
    }
    // Barrage balloons on their cables.
    for (var i = 0; i < 3; i++) {
        let fi = f32(i);
        let at = vec2<f32>(-0.6 + fi * 0.6, 0.2 + 0.03 * sin(t + fi));
        let d = length((p - at) * vec2<f32>(1.0, 2.2)) - 0.04;
        c = mix(c, vec3<f32>(0.08, 0.05, 0.06), fill(min(d, seg(p, at, vec2<f32>(at.x, -0.5)) - 0.0008)));
    }
    // London: a dome among the roofs.
    let city = skyline(p, 7.0, -0.35, 0.12, 0.05);
    let dome = min(circle(p - vec2<f32>(0.1, -0.2), 0.08), box(p - vec2<f32>(0.1, -0.3), vec2<f32>(0.11, 0.1)));
    let lantern = box(p - vec2<f32>(0.1, -0.09), vec2<f32>(0.008, 0.04));
    let cross = min(box(p - vec2<f32>(0.1, -0.035), vec2<f32>(0.002, 0.018)), box(p - vec2<f32>(0.1, -0.035), vec2<f32>(0.009, 0.002)));
    let solid = max(city.x, fill(min(min(dome, lantern), cross)));
    let fire = vec3<f32>(1.0, 0.45, 0.1) * fbm(vec2<f32>(p.x * 20.0, p.y * 10.0 - t * 3.0)) * smoothstep(-0.25, -0.45, p.y);
    c = mix(c, vec3<f32>(0.01) + fire, solid);
    c += vec3<f32>(1.0, 0.8, 0.4) * city.y * 0.5;
    return c;
}

fn s_pearl(p: vec2<f32>, t: f32) -> vec3<f32> {
    var c = mix(vec3<f32>(0.95, 0.75, 0.6), vec3<f32>(0.4, 0.55, 0.75), smoothstep(-0.1, 0.5, p.y));
    let horizon = -0.05;
    // Hills behind the harbour.
    let hill = horizon + 0.08 + 0.08 * fbm(vec2<f32>(p.x * 1.5, 1.0));
    c = mix(c, vec3<f32>(0.3, 0.38, 0.35), step(p.y, hill));
    if (p.y < horizon) {
        c = mix(vec3<f32>(0.4, 0.5, 0.6), vec3<f32>(0.15, 0.25, 0.35), smoothstep(0.0, 0.4, horizon - p.y));
        c += vec3<f32>(0.05) * sin(p.y * 300.0 + sin(p.x * 30.0) * 2.0 + t);
    }
    // Battleship row, burning.
    for (var i = 0; i < 4; i++) {
        let fi = f32(i);
        let x = -0.75 + fi * 0.5;
        let y = horizon - 0.06 - fi * 0.02;
        let s = 0.45 + fi * 0.05;
        let col = smoke(p, x + 0.02, t + fi * 5.0, y + 0.06);
        c = mix(c, vec3<f32>(0.05, 0.04, 0.04), clamp(col, 0.0, 1.0) * 0.9);
        c = mix(c, vec3<f32>(0.18, 0.2, 0.22), fill(ship(p - vec2<f32>(x, y), s)));
        let fire = fbm(vec2<f32>(p.x * 30.0, p.y * 20.0 - t * 4.0));
        c += vec3<f32>(1.0, 0.5, 0.1) * fire * smoothstep(0.06, 0.0, length((p - vec2<f32>(x + 0.02, y + 0.05)) * vec2<f32>(1.0, 1.6))) * 1.5;
    }
    // Diving planes, explosions.
    for (var i = 0; i < 6; i++) {
        let fi = f32(i);
        let cyc = fract(t * 0.25 + h1(fi));
        let at = vec2<f32>(h1(fi * 3.0) * 1.6 - 0.8 + cyc * 0.5, 0.5 - cyc * 0.5);
        c = mix(c, vec3<f32>(0.1), fill(side_plane((p - at) * rot(0.6), 0.18)));
        let age = fract(t * 0.5 + h1(fi + 2.0)) * 2.0;
        c += burst(p, vec2<f32>(h1(fi + floor(t * 0.5)) * 1.6 - 0.8, horizon - 0.05 - h1(fi) * 0.1), age);
    }
    return c;
}

fn s_atlantic(p: vec2<f32>, t: f32) -> vec3<f32> {
    var c = mix(vec3<f32>(0.02, 0.06, 0.1), vec3<f32>(0.1, 0.3, 0.4), smoothstep(-0.5, 0.5, p.y));
    // Light from above.
    let ray = pow(noise(vec2<f32>(p.x * 8.0 + p.y * 3.0 + t * 0.3, 0.0)), 3.0);
    c += vec3<f32>(0.1, 0.25, 0.3) * ray * smoothstep(-0.5, 0.5, p.y);
    // The surface, and convoy hulls seen from beneath.
    let surface = 0.42 + 0.005 * sin(p.x * 30.0 + t * 2.0);
    c = mix(c, vec3<f32>(0.4, 0.6, 0.65), smoothstep(surface - 0.01, surface, p.y));
    for (var i = 0; i < 3; i++) {
        let fi = f32(i);
        let x = fract(fi * 0.33 + t * 0.02) * 2.6 - 1.3;
        let hull = length((p - vec2<f32>(x, surface)) * vec2<f32>(1.0, 4.0)) - 0.2;
        c = mix(c, vec3<f32>(0.02, 0.04, 0.05), fill(hull));
    }
    // The U-boat, gliding left.
    let sx = 0.6 - t * 0.12;
    let sp = p - vec2<f32>(sx, -0.1 + 0.01 * sin(t));
    var sub = length(sp * vec2<f32>(1.0, 9.0)) / 9.0 - 0.025;
    sub = min(sub, box(sp - vec2<f32>(-0.06, 0.035), vec2<f32>(0.035, 0.02)) - 0.006);
    sub = min(sub, box(sp - vec2<f32>(-0.07, 0.08), vec2<f32>(0.002, 0.03)));
    sub = min(sub, seg(sp, vec2<f32>(0.2, 0.0), vec2<f32>(0.24, 0.02)) - 0.004);
    c = mix(c, vec3<f32>(0.01, 0.02, 0.03), fill(sub));
    // Sonar pings rolling out from the escort above.
    let ping = (t % 3.0);
    let r = length(p - vec2<f32>(-0.4, surface));
    c += vec3<f32>(0.3, 0.9, 0.8) * smoothstep(0.01, 0.0, abs(r - ping * 0.4)) * exp(-ping);
    // Depth charges sinking, then blowing.
    for (var i = 0; i < 4; i++) {
        let fi = f32(i);
        let k = (t + fi * 1.3) % 5.0;
        let at = vec2<f32>(-0.6 + fi * 0.35, surface - k * 0.12);
        if (k < 3.0) {
            c = mix(c, vec3<f32>(0.02), fill(box(p - at, vec2<f32>(0.008, 0.012))));
        } else {
            let a = k - 3.0;
            let rr = length(p - at);
            c += vec3<f32>(0.6, 0.8, 0.9) * (smoothstep(0.02, 0.0, abs(rr - a * 0.15)) * exp(-a * 2.0) + exp(-a * 8.0) * 0.003 / (rr * rr + 0.001));
        }
    }
    // Bubbles.
    let bp = vec2<f32>(p.x * 30.0, p.y * 30.0 - t * 3.0);
    let b = h2(floor(bp));
    c += vec3<f32>(0.3) * step(0.97, b) * smoothstep(0.3, 0.1, length(fract(bp) - 0.5));
    return c;
}

fn s_enigma(p: vec2<f32>, t: f32) -> vec3<f32> {
    // Phosphor plasma behind, like Colossus's tape and valves.
    let pl = sin(p.x * 10.0 + t) + sin(p.y * 13.0 - t * 1.3) + sin(length(p) * 20.0 - t * 2.0);
    var c = vec3<f32>(0.0, 0.1, 0.03) * (1.0 + 0.5 * pl);
    // Three rotors, stepping like an odometer.
    for (var i = 0; i < 3; i++) {
        let fi = f32(i);
        let at = vec2<f32>(-0.5 + fi * 0.5, 0.18);
        let q = p - at;
        let rate = pow(26.0, fi - 2.0) * 8.0;
        let a = floor(t * rate * 26.0) / 26.0 * 2.0 * PI + fi;
        let r = length(q);
        let ang = atan2(q.y, q.x) + a;
        let teeth = step(0.5, fract(ang / (2.0 * PI) * 26.0));
        let ring = smoothstep(0.004, 0.0, abs(r - 0.17)) + smoothstep(0.012, 0.0, abs(r - 0.2)) * teeth;
        let hub = fill(circle(q, 0.04));
        let spoke = smoothstep(0.006, 0.0, abs(sin(ang * 3.0)) * r) * step(r, 0.17);
        c += vec3<f32>(0.7, 0.6, 0.3) * (ring + hub * 0.6 + spoke * 0.5);
    }
    // The lampboard: 26 lamps in three rows, one lit at a time.
    let rows = array<i32, 3>(9, 8, 9);
    let lit = i32(h1(floor(t / 0.21)) * 26.0);
    var n = 0;
    for (var r = 0; r < 3; r++) {
        let count = rows[r];
        for (var k = 0; k < 9; k++) {
            if (k >= count) { break; }
            let at = vec2<f32>((f32(k) - f32(count - 1) * 0.5) * 0.11, -0.15 - f32(r) * 0.1);
            let d = length(p - at);
            let on = select(0.0, 1.0, n == lit);
            c = mix(c, vec3<f32>(0.08), fill(d - 0.04));
            c += vec3<f32>(1.0, 0.85, 0.4) * (fill(d - 0.032) * (0.12 + on) + on * glow(d, 0.003) * 0.6);
            n++;
        }
    }
    return c;
}

fn s_stalingrad(p: vec2<f32>, t: f32) -> vec3<f32> {
    var c = mix(vec3<f32>(0.75, 0.75, 0.78), vec3<f32>(0.45, 0.47, 0.52), smoothstep(-0.3, 0.5, p.y));
    c = mix(c, vec3<f32>(0.25), fbm(p * 2.0 + vec2<f32>(t * 0.08, 0.0)) * 0.5);
    // Ruins: broken tops, window holes you see the sky through.
    for (var layer = 0; layer < 2; layer++) {
        let fl = f32(layer);
        let w = 0.18 - fl * 0.05;
        let px = p.x + fl * 0.37 + t * 0.01 * (1.0 + fl);
        let cell = floor(px / w);
        let lx = px - (cell + 0.5) * w;
        let ht = -0.05 + 0.3 * h1(cell + fl * 20.0) - fl * 0.1;
        let jag = ht - 0.08 * abs(noise(vec2<f32>(px * 30.0, cell)) - 0.3) - 0.05 * step(0.0, lx) * h1(cell + 3.0);
        var inside = step(p.y, jag) * step(abs(lx), w * 0.42);
        let wx = fract(px / w * 5.0);
        let wy = fract(p.y * 25.0);
        let hole = step(0.35, wx) * step(wx, 0.65) * step(0.3, wy) * step(wy, 0.7) * step(0.35, h2(floor(vec2<f32>(px / w * 5.0, p.y * 25.0))));
        inside *= 1.0 - hole * step(-0.4, p.y);
        let ember = vec3<f32>(0.9, 0.3, 0.05) * hole * step(p.y, jag) * step(0.85, h2(floor(vec2<f32>(px / w * 5.0, p.y * 25.0)) + 1.0)) * (0.6 + 0.4 * sin(t * 7.0 + cell));
        c = mix(c, vec3<f32>(0.08 + fl * 0.12), inside);
        c += ember;
    }
    // Snow on the ground and in the air.
    c = mix(c, vec3<f32>(0.85, 0.87, 0.9), step(p.y, -0.4 + 0.02 * noise(vec2<f32>(p.x * 10.0, 0.0))));
    for (var i = 0; i < 3; i++) {
        let fi = f32(i);
        let sc = 20.0 + fi * 15.0;
        let sp = vec2<f32>(p.x * sc + t * (3.0 + fi) + sin(p.y * 5.0 + t) * 0.5, p.y * sc + t * (4.0 + fi * 2.0));
        let g = floor(sp);
        let f = fract(sp) - vec2<f32>(h2(g), h2(g + 1.0));
        c = mix(c, vec3<f32>(1.0), smoothstep(0.08, 0.0, length(f)) * step(0.6, h2(g + 5.0)));
    }
    return c;
}

fn s_kursk(p0: vec2<f32>, t: f32) -> vec3<f32> {
    let shake = vec2<f32>(noise(vec2<f32>(t * 30.0, 0.0)), noise(vec2<f32>(0.0, t * 30.0))) - 0.5;
    let p = p0 + shake * 0.01 * (1.0 - u.beat);
    var c = mix(vec3<f32>(0.9, 0.6, 0.3), vec3<f32>(0.35, 0.3, 0.3), smoothstep(-0.2, 0.5, p.y));
    c = mix(c, vec3<f32>(0.2, 0.15, 0.12), fbm(p * 3.0 + vec2<f32>(t * 0.1, 0.0)) * smoothstep(-0.2, 0.3, p.y) * 0.8);
    let ground = -0.2 + 0.02 * sin(p.x * 3.0);
    c = mix(c, vec3<f32>(0.3, 0.25, 0.12), step(p.y, ground));
    c = mix(c, vec3<f32>(0.2, 0.16, 0.08), step(p.y, ground - 0.1) * 0.7);
    // Two lines of armour closing on each other.
    for (var i = 0; i < 10; i++) {
        let fi = f32(i);
        let dir = select(-1.0, 1.0, i % 2 == 0);
        let lane = f32(i / 2) * 0.04;
        let x = -dir * (1.2 - t * 0.06 - lane * 2.0) + dir * h1(fi) * 0.3;
        let y = ground - 0.03 - lane;
        let s = 0.6 + lane * 6.0;
        let fire_t = fract(t * 0.4 + h1(fi + 3.0));
        let q = (p - vec2<f32>(x, y)) / s;
        c = mix(c, vec3<f32>(0.04, 0.03, 0.02), fill(tank(q, dir, 0.05) * s));
        let muzzle = vec2<f32>(x, y) + vec2<f32>(dir * 0.14, 0.07) * s;
        c += vec3<f32>(1.0, 0.8, 0.4) * exp(-fire_t * 25.0) * glow(length(p - muzzle), 0.0008) * 3.0;
        c += burst(p, vec2<f32>(x - dir * 0.3, y + 0.02), fract(t * 0.4 + h1(fi + 7.0)) * 1.5) * 0.7;
    }
    return c;
}

fn s_dday(p: vec2<f32>, t: f32) -> vec3<f32> {
    // Dawn behind the fleet.
    var c = mix(vec3<f32>(0.95, 0.65, 0.45), vec3<f32>(0.3, 0.35, 0.5), smoothstep(0.05, 0.5, p.y));
    c = mix(c, vec3<f32>(1.0, 0.85, 0.6), smoothstep(0.35, 0.0, length(p - vec2<f32>(-0.3, 0.05))) * 0.6);
    let horizon = 0.08;
    for (var i = 0; i < 9; i++) {
        let fi = f32(i);
        c = mix(c, vec3<f32>(0.25, 0.25, 0.3), fill(ship(p - vec2<f32>(-1.0 + fi * 0.25 + h1(fi) * 0.1, horizon), 0.09 + h1(fi + 1.0) * 0.05)));
        let flash = exp(-fract(t * 0.6 + h1(fi)) * 12.0);
        c += vec3<f32>(1.0, 0.8, 0.5) * flash * glow(length(p - vec2<f32>(-1.0 + fi * 0.25 + h1(fi) * 0.1 + 0.03, horizon + 0.015)), 0.0004);
    }
    if (p.y < horizon) {
        // The sea in perspective.
        let z = 0.25 / (horizon - p.y + 0.001);
        let wx = p.x * z;
        let wave = sin(wx * 3.0 + z * 2.0 - t * 2.0) * 0.5 + sin(wx * 7.0 - z * 3.0 + t) * 0.25 + fbm(vec2<f32>(wx, z - t * 0.5)) * 0.5;
        c = mix(vec3<f32>(0.6, 0.5, 0.45), vec3<f32>(0.12, 0.18, 0.22), smoothstep(1.0, 8.0, z));
        c = mix(c, vec3<f32>(0.08, 0.12, 0.15), smoothstep(8.0, 1.0, z));
        c += vec3<f32>(0.2, 0.15, 0.1) * wave * smoothstep(30.0, 2.0, z);
        // Landing craft heading for the sand: ramps square to us.
        for (var i = 0; i < 7; i++) {
            let fi = f32(i);
            let bz = 8.0 - fract(t * 0.07 + h1(fi)) * 6.0;
            let bx = (h1(fi * 5.0) - 0.5) * 6.0;
            let sy = horizon - 0.25 / bz;
            let sx = bx / bz;
            let s = 1.0 / bz;
            let q = (p - vec2<f32>(sx, sy)) / s;
            var d = box(q - vec2<f32>(0.0, 0.03), vec2<f32>(0.11, 0.035));
            d = min(d, box(q - vec2<f32>(0.0, 0.08), vec2<f32>(0.03, 0.02)));
            c = mix(c, vec3<f32>(0.2, 0.22, 0.18), fill(d * s));
            c = mix(c, vec3<f32>(0.9), smoothstep(0.02, 0.0, abs(q.y)) * step(abs(q.x), 0.14) * 0.4 * fill((abs(q.x) - 0.14) * s));
        }
    }
    // The beach in the foreground with its hedgehogs.
    let sand = -0.36 + 0.03 * sin(p.x * 2.0 + 1.0);
    if (p.y < sand) {
        c = vec3<f32>(0.45, 0.38, 0.28) - fbm(p * 40.0) * 0.1;
    }
    for (var i = 0; i < 6; i++) {
        let fi = f32(i);
        let at = vec2<f32>(-0.85 + fi * 0.34 + h1(fi) * 0.1, sand - 0.06 - h1(fi + 1.0) * 0.06);
        let q = p - at;
        var d = seg(q, vec2<f32>(-0.05, -0.04), vec2<f32>(0.05, 0.05)) - 0.006;
        d = min(d, seg(q, vec2<f32>(0.05, -0.04), vec2<f32>(-0.05, 0.05)) - 0.006);
        d = min(d, seg(q, vec2<f32>(0.0, -0.05), vec2<f32>(0.0, 0.03)) - 0.005);
        c = mix(c, vec3<f32>(0.08, 0.07, 0.06), fill(d));
    }
    return c;
}

fn s_drop(p: vec2<f32>, t: f32) -> vec3<f32> {
    var c = mix(vec3<f32>(0.04, 0.06, 0.12), vec3<f32>(0.01, 0.01, 0.04), smoothstep(-0.5, 0.5, p.y));
    c += vec3<f32>(stars(p) * 0.6);
    let moon = vec2<f32>(0.55, 0.3);
    c += vec3<f32>(0.9, 0.9, 0.8) * (fill(circle(p - moon, 0.08)) * (0.8 + 0.2 * fbm(p * 20.0)) + glow(length(p - moon) - 0.08, 0.002) * 0.3);
    // Transports crossing.
    for (var i = 0; i < 4; i++) {
        let fi = f32(i);
        let at = vec2<f32>(fract(t * 0.06 + fi * 0.27) * 2.8 - 1.4, 0.35 - fi * 0.04);
        c = mix(c, vec3<f32>(0.0), fill(side_plane(p - at, 0.3)));
    }
    // Canopies drifting down.
    for (var i = 0; i < 18; i++) {
        let fi = f32(i);
        let fall = fract(t * 0.07 + h1(fi));
        let at = vec2<f32>(h1(fi * 7.0) * 2.2 - 1.1 + sin(t + fi) * 0.02 + fall * 0.1, 0.4 - fall * 1.0);
        let s = 0.5 + h1(fi + 2.0) * 0.6;
        let q = (p - at) / s;
        var d = max(circle(q, 0.04), -q.y);
        d = min(d, seg(vec2<f32>(abs(q.x), q.y), vec2<f32>(0.04, 0.0), vec2<f32>(0.0, -0.06)) - 0.0012);
        d = min(d, box(q - vec2<f32>(0.0, -0.07), vec2<f32>(0.004, 0.012)));
        c = mix(c, vec3<f32>(0.0) + vec3<f32>(0.05, 0.05, 0.06) * fill(circle(q - vec2<f32>(0.01, 0.02), 0.025)), fill(d * s));
    }
    // Tracers climbing from the ground.
    for (var i = 0; i < 5; i++) {
        let fi = f32(i);
        let x0 = h1(fi) * 1.6 - 0.8;
        let k = fract(t * 1.3 + h1(fi + 4.0));
        let a = vec2<f32>(x0, -0.5) + vec2<f32>(0.2 * (h1(fi + 5.0) - 0.5), 1.0) * k;
        let b = a - vec2<f32>(0.2 * (h1(fi + 5.0) - 0.5), 1.0) * 0.06;
        c += vec3<f32>(1.0, 0.5, 0.2) * glow(seg(p, a, b), 0.0004) * 0.6;
        c += burst(p, vec2<f32>(x0 + 0.2, 0.15 + h1(fi + floor(t)) * 0.2), fract(t + h1(fi)) * 1.5) * 0.4;
    }
    c = mix(c, vec3<f32>(0.0), step(p.y, -0.42 + 0.03 * fbm(vec2<f32>(p.x * 5.0, 0.0))));
    return c;
}

fn s_victory(p: vec2<f32>, t: f32) -> vec3<f32> {
    var c = mix(vec3<f32>(0.08, 0.05, 0.15), vec3<f32>(0.01, 0.01, 0.05), smoothstep(-0.4, 0.5, p.y));
    // Searchlights in a V.
    c += vec3<f32>(0.6, 0.6, 0.7) * searchlight(p, vec2<f32>(0.0, -0.45), -0.45 + 0.05 * sin(t), 0.03) * 0.6;
    c += vec3<f32>(0.6, 0.6, 0.7) * searchlight(p, vec2<f32>(0.0, -0.45), 0.45 - 0.05 * sin(t), 0.03) * 0.6;
    // Fireworks.
    for (var i = 0; i < 7; i++) {
        let fi = f32(i);
        let cyc = 2.2;
        let off = h1(fi) * cyc;
        let n = floor((t + off) / cyc);
        let age = (t + off) % cyc;
        let at = vec2<f32>(h1(n + fi * 3.0) * 1.6 - 0.8, 0.1 + h1(n + fi) * 0.3);
        let hue = vec3<f32>(h1(n + fi + 1.0), h1(n + fi + 2.0), h1(n + fi + 3.0)) * 0.7 + 0.3;
        if (age < 0.6) {
            let rise = vec2<f32>(at.x, -0.4 + (at.y + 0.4) * age / 0.6);
            c += vec3<f32>(1.0, 0.8, 0.5) * glow(length(p - rise), 0.0003);
        } else {
            let a = age - 0.6;
            let q = p - at + vec2<f32>(0.0, a * a * 0.05);
            let r = length(q);
            let ang = atan2(q.y, q.x);
            let spark = pow(abs(sin(ang * 12.0 + fi)), 30.0);
            c += hue * smoothstep(0.02, 0.0, abs(r - a * 0.2)) * spark * exp(-a * 1.8) * 2.0;
            c += hue * exp(-a * 6.0) * 0.004 / (r * r + 0.002);
        }
    }
    // The city and its crowd, arms up.
    let city = skyline(p, 3.0, -0.3, 0.1, 0.07);
    c = mix(c, vec3<f32>(0.02), city.x);
    c += vec3<f32>(1.0, 0.85, 0.5) * city.y * 0.8;
    for (var i = 0; i < 60; i++) {
        let fi = f32(i);
        let x = -1.0 + fi * 0.035 + h1(fi) * 0.01;
        let y = -0.45 + h1(fi + 1.0) * 0.02;
        let wave = sin(t * 4.0 + fi) * 0.01;
        var d = box(p - vec2<f32>(x, y - 0.04), vec2<f32>(0.01, 0.04)) - 0.005;
        d = min(d, circle(p - vec2<f32>(x, y + 0.012), 0.01));
        d = min(d, seg(p, vec2<f32>(x + 0.008, y - 0.01), vec2<f32>(x + 0.02 + wave, y + 0.05)) - 0.003);
        c = mix(c, vec3<f32>(0.0), fill(d));
    }
    return c;
}

fn s_poppies(p: vec2<f32>, t: f32) -> vec3<f32> {
    var c = mix(vec3<f32>(0.9, 0.55, 0.35), vec3<f32>(0.25, 0.2, 0.35), smoothstep(-0.1, 0.5, p.y));
    c = mix(c, vec3<f32>(1.0, 0.8, 0.5), smoothstep(0.3, 0.0, length(p - vec2<f32>(0.0, -0.05))) * 0.7);
    let field = -0.08;
    c = mix(c, vec3<f32>(0.2, 0.25, 0.1), step(p.y, field));
    // A row of white crosses on the rise.
    for (var i = 0; i < 15; i++) {
        let fi = f32(i);
        let x = -0.9 + fi * 0.13;
        let q = p - vec2<f32>(x, field + 0.025);
        let d = min(box(q, vec2<f32>(0.004, 0.03)), box(q - vec2<f32>(0.0, 0.012), vec2<f32>(0.016, 0.004)));
        c = mix(c, vec3<f32>(0.85, 0.82, 0.78), fill(d));
    }
    // Poppies, nearer and bigger as they come down the screen.
    if (p.y < field) {
        c = mix(c, vec3<f32>(0.1, 0.2, 0.06), smoothstep(0.0, 0.4, field - p.y));
        // Far to near: small dense flowers up the field, big ones in front.
        for (var l = 0; l < 4; l++) {
            let fl = f32(l);
            let sc = 60.0 / (1.0 + fl * 1.6);
            let top = field - fl * 0.09;
            let sway = sin(t * 0.8 + p.x * 3.0 + fl) * 0.08;
            let q = vec2<f32>(p.x * sc + sway, p.y * sc);
            let g = floor(q);
            let f = fract(q) - 0.5 - (vec2<f32>(h2(g + fl), h2(g + 3.0 + fl)) - 0.5) * 0.5;
            let on = step(0.55, h2(g + 7.0 + fl)) * step(p.y, top);
            let d = length(f * vec2<f32>(1.0, 1.3));
            c = mix(c, vec3<f32>(0.85, 0.06, 0.03) * (0.6 + 0.4 * fl / 3.0), fill((d - 0.2) / sc) * on);
            c = mix(c, vec3<f32>(0.03), fill((d - 0.06) / sc) * on);
        }
    }
    return c * smoothstep(u.length, u.length - 3.0, t);
}

fn scene(i: i32, p: vec2<f32>, t: f32) -> vec3<f32> {
    switch i {
        case 0: { return s_title(p, t); }
        case 1: { return s_poland(p, t); }
        case 2: { return s_dunkirk(p, t); }
        case 3: { return s_britain(p, t); }
        case 4: { return s_blitz(p, t); }
        case 5: { return s_pearl(p, t); }
        case 6: { return s_atlantic(p, t); }
        case 7: { return s_enigma(p, t); }
        case 8: { return s_stalingrad(p, t); }
        case 9: { return s_kursk(p, t); }
        case 10: { return s_dday(p, t); }
        case 11: { return s_drop(p, t); }
        case 12: { return s_victory(p, t); }
        default: { return s_poppies(p, t); }
    }
}

@fragment
fn fs(@builtin(position) frag: vec4<f32>) -> @location(0) vec4<f32> {
    let res = u.res;
    let uv = frag.xy / res;
    // Slow push-in on every shot.
    let zoom = 1.0 - 0.04 * u.local / u.length;
    var p = (vec2<f32>(frag.x, res.y - frag.y) - 0.5 * res) / res.y * zoom;
    var c = scene(i32(u.scene), p, u.local);

    return vec4<f32>(clamp(c, vec3<f32>(0.0), vec3<f32>(1.0)), 1.0);
}
