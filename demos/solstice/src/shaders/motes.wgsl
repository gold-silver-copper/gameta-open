// GPU-instanced additive HDR floating motes (Tserkva embers + Newgrange
// golden solstice dust + Shan Shui / eclipse mist sparks), projected with
// the path tracer's exact camera and depth-occluded against the tracer's
// primary distance buffer.

import package::engine::math::sat;

struct U {
    eye: vec4<f32>,
    fwd: vec4<f32>,
    right: vec4<f32>,
    up: vec4<f32>,
    peye: vec4<f32>,
    pfwd: vec4<f32>,
    pright: vec4<f32>,
    pup: vec4<f32>,
    scene: vec4<f32>,
    look: vec4<f32>,
    sun: vec4<f32>,
    sun2: vec4<f32>,
    glow: vec4<f32>,
    anim: vec4<f32>,
    anim2: vec4<f32>,
    frame: vec4<f32>,
};

@group(1) @binding(0) var<uniform> u: U;
@group(1) @binding(1) var dep: texture_2d<f32>;

struct MOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) colour: vec3<f32>,
    @location(2) dist: f32,
};

fn h1(n: f32) -> f32 {
    return fract(sin(n * 127.1 + 311.7) * 43758.5453);
}

fn h3(i: u32, salt: f32) -> vec3<f32> {
    let f = f32(i) + salt * 97.3;
    return vec3<f32>(h1(f), h1(f + 19.7), h1(f + 53.1));
}

@vertex
fn vs_mote(@builtin(vertex_index) vi: u32, @builtin(instance_index) ii: u32) -> MOut {
    var o: MOut;
    o.pos = vec4<f32>(2.0, 2.0, 0.0, 1.0);
    o.uv = vec2<f32>(0.0);
    o.colour = vec3<f32>(0.0);
    o.dist = 1e6;

    let amount = u.glow.w;
    if (amount <= 0.005 || f32(ii) > amount * 3600.0) {
        return o;
    }

    var corners = array<vec2<f32>, 6>(
        vec2<f32>(-1.0, -1.0), vec2<f32>(1.0, -1.0), vec2<f32>(1.0, 1.0),
        vec2<f32>(-1.0, -1.0), vec2<f32>(1.0, 1.0), vec2<f32>(-1.0, 1.0)
    );
    let corner = corners[vi % 6u];
    let s = i32(u.scene.x + 0.5);
    let t = u.scene.y;
    let kick = u.scene.w;
    let h = h3(ii, 1.0 + f32(s) * 3.0);

    var wp = vec3<f32>(0.0);
    var radius = 0.022;
    var col = vec3<f32>(2.2, 1.4, 0.45);

    if (s == 0) {
        // Mist & Ogham: fireflies & emerald-gold mist sparks rising around monoliths.
        let rise = fract(h.y + t * 0.025 * (0.5 + h.x));
        let ang = h.z * 6.28318 + t * 0.09 * (h.x - 0.5);
        let rad = 1.4 + h.x * 7.5;
        wp = vec3<f32>(cos(ang) * rad, 0.12 + rise * 4.4, sin(ang) * rad - 0.5);
        radius = 0.016 + 0.022 * h.z;
        let fade = sat(rise * 6.0) * sat((1.0 - rise) * 3.0);
        let tw = 0.55 + 0.45 * sin(t * 4.2 + h.x * 41.0);
        col = mix(vec3<f32>(0.25, 2.2, 1.25), vec3<f32>(2.4, 1.55, 0.4), h.z) * fade * tw * (0.9 + kick * 0.6);
    } else if (s == 1) {
        // Timber Shrine: golden incense & warm rising embers drifting around tserkva.
        let rise = fract(h.y + t * 0.032 * (0.6 + h.x));
        let ang = h.z * 6.28318 + t * 0.14 * (h.x - 0.5);
        let rad = 0.9 + h.x * 6.5;
        wp = vec3<f32>(cos(ang) * rad, 0.25 + rise * 7.5, -1.2 + sin(ang) * rad);
        radius = 0.018 + 0.024 * h.z;
        let fade = sat(rise * 7.0) * sat((1.0 - rise) * 2.5);
        let flick = 0.65 + 0.35 * sin(t * 7.5 + h.x * 55.0);
        col = mix(vec3<f32>(3.0, 1.65, 0.42), vec3<f32>(2.6, 0.72, 0.16), h.y) * fade * flick * (1.0 + kick * 0.8);
    } else if (s == 2) {
        // Solstice Chamber: dazzling golden dust motes sparkling inside Newgrange sunbeam!
        let z_pos = -2.8 + h.z * 7.8;
        let beam_y = 1.95 - (5.4 - z_pos) * 0.135;
        let in_beam = h.x < 0.62;
        let spread_x = select(2.3, 0.48, in_beam);
        let spread_y = select(1.6, 0.36, in_beam);
        let dx = (h.x * 2.0 - 1.0) * spread_x + sin(t * 0.35 + h.y * 19.0) * 0.16;
        let dy = (h.y * 2.0 - 1.0) * spread_y + cos(t * 0.28 + h.z * 17.0) * 0.12;
        wp = vec3<f32>(dx, max(0.08, beam_y + dy), z_pos);
        radius = select(0.008, 0.015, in_beam) * (0.7 + 0.6 * h.z);
        let tw = 0.45 + 0.55 * sin(t * 5.0 + h.y * 63.0);
        col = select(vec3<f32>(1.1, 0.82, 0.45), vec3<f32>(3.4, 2.05, 0.68), in_beam) * tw * (0.7 + 0.8 * u.anim.x);
    } else if (s == 3) {
        // Kintsugi Heart: molten 24k gold sparks & forge embers orbiting fractured vessel.
        let rise = fract(h.y + t * 0.045 * (0.6 + h.x));
        let ang = h.z * 6.28318 + t * 0.36 * (0.4 + h.x);
        let rad = 0.55 + h.x * 3.8;
        wp = vec3<f32>(cos(ang) * rad, 0.35 + rise * 3.4, sin(ang) * rad);
        radius = 0.013 + 0.020 * h.z;
        let fade = sat(rise * 7.0) * sat((1.0 - rise) * 2.8);
        let flick = 0.6 + 0.4 * sin(t * 9.5 + h.x * 71.0);
        col = mix(vec3<f32>(3.8, 2.35, 0.48), vec3<f32>(2.8, 0.85, 0.14), h.y) * fade * flick * (1.0 + kick * 0.9);
    } else {
        // Eclipse Sanctuary: drifting golden embers & pale aurora snow across the lake.
        let is_ember = (ii % 3u) != 0u;
        let rise = fract(h.y + select(-0.022, 0.036, is_ember) * t * (0.6 + h.x));
        let ang = h.z * 6.28318 + t * 0.08 * (h.x - 0.5);
        let rad = 1.6 + h.x * 11.5;
        wp = vec3<f32>(cos(ang) * rad, 0.2 + rise * 9.0, -2.5 + sin(ang) * rad);
        radius = select(0.026, 0.020, is_ember) * (0.7 + 0.6 * h.z);
        let fade = sat(rise * 6.0) * sat((1.0 - rise) * 3.0);
        let tw = 0.6 + 0.4 * sin(t * 6.5 + h.x * 49.0);
        col = select(
            vec3<f32>(0.55, 1.35, 1.25),
            vec3<f32>(3.4, 1.85, 0.42),
            is_ember
        ) * fade * tw * (0.9 + kick * 0.8);
    }

    let v = wp - u.eye.xyz;
    let z = dot(v, u.fwd.xyz);
    if (z <= 0.12) {
        return o;
    }
    let tanh = u.eye.w;
    let aspect = u.fwd.w;
    let ndc_x = dot(v, u.right.xyz) / (z * tanh * aspect);
    let ndc_y = dot(v, u.up.xyz) / (z * tanh);
    let half_h = max(radius / (z * tanh), 0.0022);
    let half_w = half_h / aspect;
    o.pos = vec4<f32>(ndc_x + corner.x * half_w, ndc_y + corner.y * half_h, 0.0, 1.0);
    o.uv = corner;
    o.colour = col;
    o.dist = length(v);
    return o;
}

@fragment
fn fs_mote(in: MOut) -> @location(0) vec4<f32> {
    let r2 = dot(in.uv, in.uv);
    if (r2 > 1.0) {
        discard;
    }
    let size = vec2<i32>(textureDimensions(dep));
    let p = clamp(vec2<i32>(in.pos.xy), vec2<i32>(0), size - 1);
    let scene_d = textureLoad(dep, p, 0).x;
    if (in.dist > scene_d + 0.08) {
        discard;
    }
    let a = exp(-r2 * 4.0);
    return vec4<f32>(in.colour * a, a);
}
