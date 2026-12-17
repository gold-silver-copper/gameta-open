// DUBSTEP's visuals, one full-screen pass. Five styles, chosen by the
// song and its section: 0 an oscilloscope on a phosphor tube, 1 a tunnel,
// 2 phosphor spectrum bars, 3 a grid under a sun, 4 a kaleidoscope plasma.
// All of them hear the kick (a flash, a push), the snare (a tear), the
// wub's LFO (bending, opening), the section's energy, the 24 bands and the
// waveform; a CRT finish over everything.

struct V {
    res: vec2<f32>,
    time: f32,
    beat: f32,
    kick: f32,
    snare: f32,
    wub: f32,
    energy: f32,
    style: f32,
    progress: f32,
    hue: f32,
    flash: f32,
    pad: vec4<f32>,
    bands: array<vec4<f32>, 6>,
    wave: array<vec4<f32>, 32>,
};
@group(0) @binding(0) var<uniform> v: V;

@vertex
fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> { return fullscreen(i); }

const TAU: f32 = 6.2831853;

fn band(i: i32) -> f32 {
    let k = clamp(i, 0, 23);
    let q = v.bands[k / 4];
    switch k % 4 {
        case 0: { return q.x; }
        case 1: { return q.y; }
        case 2: { return q.z; }
        default: { return q.w; }
    }
}
// The band at x 0..1, smoothly between bands.
fn band_at(x: f32) -> f32 {
    let f = clamp(x, 0.0, 1.0) * 23.0;
    let i = i32(floor(f));
    return mix(band(i), band(i + 1), fract(f));
}
fn wave(i: i32) -> f32 {
    let k = clamp(i, 0, 127);
    let q = v.wave[k / 4];
    switch k % 4 {
        case 0: { return q.x; }
        case 1: { return q.y; }
        case 2: { return q.z; }
        default: { return q.w; }
    }
}
fn wave_at(x: f32) -> f32 {
    let f = clamp(x, 0.0, 1.0) * 127.0;
    let i = i32(floor(f));
    return mix(wave(i), wave(i + 1), fract(f));
}
fn bass() -> f32 { return (band(0) + band(1) + band(2) + band(3)) * 0.25; }
fn high() -> f32 { return (band(16) + band(18) + band(20) + band(22)) * 0.25; }

// The song's colours: a cosine palette turned by its hue.
fn pal(t: f32) -> vec3<f32> {
    let h = v.hue * TAU;
    return 0.5 + 0.5 * cos(TAU * (t + vec3<f32>(0.0, 0.33, 0.67)) + h);
}

fn h1(x: f32) -> f32 { return fract(sin(x * 127.1) * 43758.5453); }
fn h2(p: vec2<f32>) -> f32 { return fract(sin(dot(p, vec2<f32>(127.1, 311.7))) * 43758.5453); }

// 0: an oscilloscope: the waveform as a glowing trace on a green tube,
// a graticule behind, the trace doubled and fattened by the wub.
fn scope(uv: vec2<f32>, p: vec2<f32>) -> vec3<f32> {
    let g = abs(fract(uv * vec2<f32>(10.0, 8.0)) - 0.5);
    let grid = smoothstep(0.48, 0.5, max(g.x, g.y)) * 0.06;
    var c = vec3<f32>(0.1, 0.8, 0.3) * grid;
    let amp = 0.35 + 0.3 * v.energy;
    for (var k = 0; k < 3; k++) {
        let off = f32(k) * 0.004 * (1.0 + v.wub * 3.0);
        let y = 0.5 - wave_at(uv.x + off) * amp * 1.6;
        let d = abs(uv.y - y);
        let w = 0.002 + 0.006 * v.wub + 0.004 * v.kick;
        c += vec3<f32>(0.3, 1.0, 0.5) * (w / (d + w)) * 0.5;
    }
    // a Lissajous of the wave against itself, a quarter turn behind
    let lp = vec2<f32>(wave_at(fract(p.x * 0.2 + 0.3)), wave_at(fract(p.x * 0.2 + 0.55)));
    c += vec3<f32>(0.2, 0.9, 0.6) * exp(-length(p * 0.5 - lp * 2.0) * 30.0) * 0.4;
    return c;
}

// 1: a tunnel: rings rushing past, each ring's thickness a band, the
// whole twisting with the wub and leaping on the kick.
fn tunnel(p: vec2<f32>) -> vec3<f32> {
    let r = length(p);
    var a = atan2(p.y, p.x) + v.wub * 0.6 * sin(v.beat * 0.5);
    let z = 0.4 / max(r, 0.01) + v.beat * (0.5 + v.energy) + v.kick * 0.2;
    let ring = fract(z * 2.0);
    let seg = fract(a / TAU * 12.0 + z * 0.3);
    // the bands round the ring, mirrored so the angle's wrap shows no seam
    let b = band_at(abs(atan2(p.y, p.x)) / 3.14159);
    let ring_line = smoothstep(0.05 + b * 0.12, 0.0, abs(ring - 0.5));
    let seg_line = smoothstep(0.03, 0.0, 0.5 - abs(seg - 0.5)) * 0.4;
    let line = ring_line + seg_line;
    var c = pal(z * 0.1 + b * 0.3) * line * (0.15 + b * 0.8);
    c *= smoothstep(0.0, 0.3, r) * (0.6 + 0.4 * v.energy);
    c += pal(0.6) * exp(-r * 9.0) * (0.15 + 0.5 * v.kick);
    return c;
}

// 2: spectrum bars in amber phosphor, mirrored from the middle, caps on
// their tops, their reflection in the floor.
fn bars(uv: vec2<f32>) -> vec3<f32> {
    let x = abs(uv.x - 0.5) * 2.0;
    let n = 24.0;
    let i = floor(x * n);
    let f = fract(x * n);
    let level = band(i32(i)) * (0.6 + 0.6 * v.energy);
    let base = 0.62;
    let y = base - uv.y;
    var c = vec3<f32>(0.0);
    let col = mix(vec3<f32>(1.0, 0.5, 0.1), vec3<f32>(1.0, 0.9, 0.6), level);
    if (f > 0.12 && f < 0.88) {
        if (y > 0.0 && y < level * 0.55) {
            let seg = step(0.3, fract(y * 60.0));
            c = col * (0.6 + 0.8 * level) * seg;
        }
        if (abs(y - level * 0.55 - 0.012) < 0.004) { c = vec3<f32>(1.0, 0.95, 0.8); }
        if (y < 0.0 && -y < level * 0.3) { c = col * 0.18 * (1.0 + y * 3.0); }
    }
    c += vec3<f32>(1.0, 0.6, 0.2) * v.kick * 0.15 * exp(-abs(y) * 8.0);
    return c;
}

// 3: a sun over a grid: the grid rolls toward us on the beat, its lines
// bent by the wub; mountains on the horizon drawn by the bands.
fn grid(uv: vec2<f32>, p: vec2<f32>) -> vec3<f32> {
    let horizon = 0.08;
    var c = mix(vec3<f32>(0.03, 0.0, 0.08), vec3<f32>(0.25, 0.02, 0.2), smoothstep(0.6, horizon, -p.y + 0.0));
    // the sun, striped, swelling on the kick
    let sp = p - vec2<f32>(0.0, 0.2);
    let sr = 0.22 + 0.025 * v.kick;
    if (length(sp) < sr) {
        let stripes = step(0.5, fract(sp.y * 22.0 - v.beat * 0.5)) + step(0.0, sp.y + 0.02);
        c = mix(vec3<f32>(1.0, 0.85, 0.2), vec3<f32>(1.0, 0.2, 0.5), smoothstep(sr, -sr, sp.y)) * min(stripes, 1.0);
    }
    // the mountains: the bands across the horizon
    let m = horizon + band_at(abs(p.x) * 0.8) * 0.25 * (0.5 + v.energy);
    if (p.y > horizon && p.y < m) { c = vec3<f32>(0.08, 0.0, 0.15) + pal(0.8) * 0.15 * (m - p.y) * 8.0; }
    // the floor
    if (p.y < horizon) {
        let d = horizon - p.y;
        let z = 0.25 / d;
        let x = p.x * z + sin(z * 0.6 + v.beat) * v.wub * 0.8;
        let gz = fract(z - v.beat * 0.5);
        let gx = fract(x * 2.0);
        let line = smoothstep(0.05 * z * 0.3, 0.0, min(min(gz, 1.0 - gz), min(gx, 1.0 - gx)) / z * 4.0);
        c = vec3<f32>(0.02, 0.0, 0.05) + pal(0.75) * line * (0.6 + v.kick) * exp(-z * 0.05);
    }
    return c;
}

// 4: a kaleidoscope: six mirrored wedges of plasma, turning with the beat,
// burning with the bands.
fn kaleido(p0: vec2<f32>) -> vec3<f32> {
    var p = p0 * (1.0 - 0.15 * v.kick);
    let n = 6.0;
    var a = atan2(p.y, p.x) + v.beat * 0.25;
    let r = length(p);
    let seg = TAU / n;
    a = abs(fract(a / seg + 0.5) - 0.5) * seg;
    let q = vec2<f32>(cos(a), sin(a)) * r;
    let t = v.beat * 0.4;
    var s = sin(q.x * 10.0 + t) + sin(q.y * 12.0 - t * 1.3) + sin((q.x + q.y) * 8.0 + v.wub * 4.0);
    s += sin(length(q - vec2<f32>(0.3, 0.1)) * 20.0 - t * 2.0) * (0.5 + bass());
    var c = pal(s * 0.15 + r * 0.5) * (0.4 + 0.6 * high() + 0.5 * v.energy);
    c *= smoothstep(1.2, 0.2, r);
    return c;
}

@fragment
fn fs(@builtin(position) frag: vec4<f32>) -> @location(0) vec4<f32> {
    var uv = frag.xy / v.res;
    // the snare tears the picture: bands of lines thrown sideways
    let row = floor(uv.y * 30.0);
    let tear = step(0.75, h1(row + floor(v.beat * 4.0))) * v.snare * v.energy;
    uv.x += (h1(row * 3.1 + floor(v.beat * 8.0)) - 0.5) * 0.08 * tear;
    let asp = v.res.x / v.res.y;
    let p = (uv - 0.5) * vec2<f32>(asp, -1.0);
    let style = i32(v.style + 0.5);
    var c: vec3<f32>;
    switch style {
        case 0: { c = scope(uv, p); }
        case 1: { c = tunnel(p); }
        case 2: { c = bars(uv); }
        case 3: { c = grid(uv, p); }
        default: { c = kaleido(p); }
    }
    // the kick's flash, a section's start
    c += pal(0.1) * v.kick * 0.08 * v.energy + vec3<f32>(v.flash * 0.25);
    // the CRT: scan lines, a soft vignette, a little noise
    c *= 0.82 + 0.18 * sin(frag.y * 3.14159);
    let vg = uv * (1.0 - uv);
    c *= pow(clamp(vg.x * vg.y * 16.0, 0.0, 1.0), 0.25);
    c += (h2(frag.xy + v.time) - 0.5) * 0.03;
    return vec4<f32>(aces(c * 1.2), 1.0);
}
