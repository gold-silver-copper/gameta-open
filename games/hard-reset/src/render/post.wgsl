// After the scene: bloom (bright, blur across, blur down), then contact
// occlusion from depth, exposure, the film curve and grade, then FXAA.

struct Post {
    a: vec4<f32>,  // 1/width, 1/height, time, exposure
    b: vec4<f32>,  // tan(fov/2), aspect, near, rain in view
    c: vec4<f32>,  // 1 when the target encodes sRGB itself, daylight
}

@group(0) @binding(0) var<uniform> p: Post;
@group(0) @binding(1) var t0: texture_2d<f32>;
@group(0) @binding(2) var t1: texture_2d<f32>;
@group(0) @binding(3) var depth: texture_depth_2d;
@group(0) @binding(4) var samp: sampler;

struct V {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
}

@vertex
fn vs(@builtin(vertex_index) i: u32) -> V {
    var o: V;
    o.pos = fullscreen(i);
    o.uv = fullscreen_uv(i);
    return o;
}

fn tap(uv: vec2<f32>) -> vec3<f32> {
    return textureSampleLevel(t0, samp, uv, 0.0).rgb;
}

@fragment
fn fs_bright(in: V) -> @location(0) vec4<f32> {
    let o = p.a.xy;
    var c = tap(in.uv + o * vec2<f32>(-1.0, -1.0)) + tap(in.uv + o * vec2<f32>(1.0, -1.0))
        + tap(in.uv + o * vec2<f32>(-1.0, 1.0)) + tap(in.uv + o * vec2<f32>(1.0, 1.0));
    c = min(c * 0.25 * p.a.w, vec3<f32>(24.0));
    let l = max(c.r, max(c.g, c.b));
    // Alpha carries how bright the picture is here, for the meter in fs_tone.
    let lum = min(dot(c, vec3<f32>(0.2126, 0.7152, 0.0722)), 16.0);
    return vec4<f32>(c * (max(l - 1.4, 0.0) / max(l, 1e-4)), lum);
}

fn tap4(uv: vec2<f32>) -> vec4<f32> {
    return textureSampleLevel(t0, samp, uv, 0.0);
}

fn blur(uv: vec2<f32>, dir: vec2<f32>) -> vec4<f32> {
    let st = dir / vec2<f32>(textureDimensions(t0)) * 1.4;
    var c = tap4(uv) * 0.227;
    c += (tap4(uv + st) + tap4(uv - st)) * 0.1946;
    c += (tap4(uv + st * 2.0) + tap4(uv - st * 2.0)) * 0.1216;
    c += (tap4(uv + st * 3.0) + tap4(uv - st * 3.0)) * 0.054;
    c += (tap4(uv + st * 4.0) + tap4(uv - st * 4.0)) * 0.0162;
    return c;
}

@fragment
fn fs_blur_h(in: V) -> @location(0) vec4<f32> {
    return blur(in.uv, vec2<f32>(1.0, 0.0));
}

@fragment
fn fs_blur_v(in: V) -> @location(0) vec4<f32> {
    return blur(in.uv, vec2<f32>(0.0, 1.0));
}

// A pixel's place in the eye's space, from the depth there (0 for the sky).
fn reconstruct(q: vec2<i32>, dim: vec2<f32>, depth_value: f32) -> vec3<f32> {
    let z = p.b.z / max(depth_value, 1e-6);
    let uv = (vec2<f32>(q) + 0.5) / dim;
    return vec3<f32>((uv.x * 2.0 - 1.0) * p.b.x * p.b.y, (1.0 - uv.y * 2.0) * p.b.x, -1.0) * z;
}

fn eye_pos(px: vec2<i32>, dim: vec2<f32>) -> vec3<f32> {
    let q = clamp(px, vec2<i32>(0), vec2<i32>(dim) - vec2<i32>(1));
    return reconstruct(q, dim, textureLoad(depth, q, 0));
}

fn occlusion(pos: vec2<f32>) -> f32 {
    let dim = vec2<f32>(textureDimensions(depth));
    let last = vec2<i32>(dim) - vec2<i32>(1);
    let px = clamp(vec2<i32>(pos), vec2<i32>(0), last);
    let center = textureLoad(depth, px, 0);
    if center <= 0.0 {
        return 1.0;
    }
    let c = reconstruct(px, dim, center);
    let rx = eye_pos(px + vec2<i32>(1, 0), dim) - c;
    let lx = c - eye_pos(px - vec2<i32>(1, 0), dim);
    let uy = eye_pos(px + vec2<i32>(0, 1), dim) - c;
    let dy = c - eye_pos(px - vec2<i32>(0, 1), dim);
    // At a border the outward sample clamps to c; use only the inward one.
    var ex = rx;
    if px.x == last.x || (px.x > 0 && abs(lx.z) < abs(rx.z)) {
        ex = lx;
    }
    var ey = uy;
    if px.y == last.y || (px.y > 0 && abs(dy.z) < abs(uy.z)) {
        ey = dy;
    }
    let normal = cross(ex, ey);
    if dot(normal, normal) < 1e-24 {
        return 1.0;
    }
    var n = normalize(normal);
    if dot(n, c) > 0.0 {
        n = -n;
    }
    let z = max(-c.z, 0.05);
    let reach = clamp(0.3 / z / p.b.x * dim.y * 0.5, 3.0, 48.0);
    let spin = hash2(pos) * 6.2832;
    var occ = 0.0;
    for (var i = 0; i < 8; i++) {
        let ang = spin + f32(i) * 2.4;
        let off = vec2<f32>(cos(ang), sin(ang)) * (reach * sqrt((f32(i) + 0.5) / 8.0));
        let v = eye_pos(px + vec2<i32>(off), dim) - c;
        let far = length(v);
        occ += max(dot(n, v) / max(far, 1e-4) - 0.12, 0.0) * (1.0 - smoothstep(0.0, 0.5, far));
    }
    return 1.0 - clamp(occ / 8.0 * 2.2, 0.0, 0.8);
}

fn rain_streaks(uv: vec2<f32>) -> f32 {
    var r = 0.0;
    for (var i = 0; i < 2; i++) {
        let s = 1.0 + f32(i) * 0.7;
        var q = uv * vec2<f32>(46.0 * p.b.y, 2.6) * s;
        q.y -= p.a.z * (5.0 + f32(i) * 2.0);
        q.x += q.y * 0.06;
        let on = step(0.9, hash2(floor(q) + vec2<f32>(f32(i) * 31.0, 0.0)));
        let f = fract(q);
        r += on * (1.0 - smoothstep(0.0, 0.12, abs(f.x - 0.5))) * f.y * (1.0 - f.y) * 4.0;
    }
    return r;
}

// Fixed coordinates let the compiler schedule a row's reads together.
fn meter(x: f32, y: f32) -> f32 {
    return textureSampleLevel(t1, samp, vec2<f32>(x / 6.0, y / 4.0), 0.0).a;
}

fn meter_row(mean: f32, y: f32) -> f32 {
    return mean + meter(0.5, y) + meter(1.5, y) + meter(2.5, y)
        + meter(3.5, y) + meter(4.5, y) + meter(5.5, y);
}

@fragment
fn fs_tone(in: V) -> @location(0) vec4<f32> {
    // The meter: the picture's mean brightness, from 24 points of the
    // blurred quarter-size picture. A picture brighter than mid-grey is
    // stopped down, never opened up, so a dim room stays as it was.
    var mean = meter_row(0.0, 0.5);
    mean = meter_row(mean, 1.5);
    mean = meter_row(mean, 2.5);
    mean = meter_row(mean, 3.5) / 24.0;
    let stop = clamp(pow(0.5 / max(mean, 0.5), 0.8), 0.18, 1.0);
    // It is applied where the picture is bright and held off where it is
    // dark, so shade beside sunlit snow keeps its midtones.
    let glow = textureSampleLevel(t1, samp, in.uv, 0.0);
    let here = mix(1.0, stop, smoothstep(0.2, 1.4, glow.a));
    var c = tap(in.uv) * mix(1.0, occlusion(in.pos.xy), 0.85) * (p.a.w * here);
    c += glow.rgb * (0.35 * stop);
    if p.b.w > 0.0 {
        c += vec3<f32>(0.6, 0.7, 0.8) * (rain_streaks(in.uv) * p.b.w * 0.09 * (0.3 + p.c.y));
    }
    c = aces(c);
    // the grade: a little contrast, cool shadows, warm lights
    let l = dot(c, vec3<f32>(0.2126, 0.7152, 0.0722));
    c = mix(c * vec3<f32>(0.95, 1.0, 1.07), c * vec3<f32>(1.05, 1.0, 0.94), smoothstep(0.0, 0.7, l));
    c = mix(vec3<f32>(l), c, 1.08);
    c = mix(c, c * c * (vec3<f32>(3.0) - 2.0 * c), 0.3);
    let e = in.uv - 0.5;
    c *= 1.0 - 0.32 * smoothstep(0.25, 0.95, dot(e, e) * 2.0);
    c = srgb_encode(clamp(c, vec3<f32>(0.0), vec3<f32>(1.0)));
    c += vec3<f32>((hash2(in.pos.xy + p.a.z) - 0.5) / 255.0);
    return vec4<f32>(c, 1.0);
}

fn luma(c: vec3<f32>) -> f32 {
    return dot(c, vec3<f32>(0.299, 0.587, 0.114));
}

@fragment
fn fs_fxaa(in: V) -> @location(0) vec4<f32> {
    let o = p.a.xy;
    let m = tap(in.uv);
    let nw = luma(tap(in.uv + o * vec2<f32>(-1.0, -1.0)));
    let ne = luma(tap(in.uv + o * vec2<f32>(1.0, -1.0)));
    let sw = luma(tap(in.uv + o * vec2<f32>(-1.0, 1.0)));
    let se = luma(tap(in.uv + o * vec2<f32>(1.0, 1.0)));
    let lm = luma(m);
    let lo = min(lm, min(min(nw, ne), min(sw, se)));
    let hi = max(lm, max(max(nw, ne), max(sw, se)));
    var dir = vec2<f32>(-((nw + ne) - (sw + se)), (nw + sw) - (ne + se));
    let reduce = max((nw + ne + sw + se) * 0.03125, 0.0078125);
    dir = clamp(dir / (min(abs(dir.x), abs(dir.y)) + reduce), vec2<f32>(-8.0), vec2<f32>(8.0)) * o;
    let a = 0.5 * (tap(in.uv + dir * (1.0 / 3.0 - 0.5)) + tap(in.uv + dir * (2.0 / 3.0 - 0.5)));
    let b = a * 0.5 + 0.25 * (tap(in.uv - dir * 0.5) + tap(in.uv + dir * 0.5));
    let lb = luma(b);
    var c = b;
    if lb < lo || lb > hi {
        c = a;
    }
    if p.c.x > 0.5 {
        c = srgb_decode(c);
    }
    return vec4<f32>(c, 1.0);
}
