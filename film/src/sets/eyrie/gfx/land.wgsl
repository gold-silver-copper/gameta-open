// The land as nested square rings (a geometry clipmap), heights read from
// the baked maps in the vertex shader; the sea as one plane at y = 0.

struct VOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
};

fn ring_point(g: vec2<f32>, inst: vec4<f32>) -> vec3<f32> {
    let cell = inst.z;
    let xz = inst.xy + g * cell;
    var h = height(xz);
    // Near the ring's edge the heights morph into the coarser ring's, so the
    // two meet without cracks.
    let d = max(abs(xz.x - u.cam.x), abs(xz.y - u.cam.z)) / (N * cell);
    let k = clamp((d - 0.6) / 0.25, 0.0, 1.0) * step(inst.w, 6.5);
    if (k > 0.0) {
        let odd = abs(g) - 2.0 * floor(abs(g) * 0.5);
        let o = odd * cell;
        let hc = 0.25 * (height(xz + vec2<f32>(-o.x, -o.y)) + height(xz + vec2<f32>(o.x, -o.y))
            + height(xz + vec2<f32>(-o.x, o.y)) + height(xz + vec2<f32>(o.x, o.y)));
        h = mix(h, hc, k);
    }
    return vec3<f32>(xz.x, h, xz.y);
}

@vertex
fn vs_land(@location(0) g: vec2<f32>, @location(1) inst: vec4<f32>) -> VOut {
    let p = ring_point(g, inst);
    var o: VOut;
    o.world = p;
    o.clip = u.view_proj * vec4<f32>(p, 1.0);
    return o;
}

@vertex
fn vs_land_shadow(@location(0) g: vec2<f32>, @location(1) inst: vec4<f32>) -> @builtin(position) vec4<f32> {
    return u.shadow_vp * vec4<f32>(ring_point(g, inst), 1.0);
}

fn land_normal(xz: vec2<f32>, e: f32) -> vec3<f32> {
    let dx = height(xz + vec2<f32>(e, 0.0)) - height(xz - vec2<f32>(e, 0.0));
    let dz = height(xz + vec2<f32>(0.0, e)) - height(xz - vec2<f32>(0.0, e));
    return normalize(vec3<f32>(-dx, 2.0 * e, -dz));
}

@fragment
fn fs_land(i: VOut) -> @location(0) vec4<f32> {
    let p = i.world;
    let dist = length(p - u.cam.xyz);
    let e = clamp(dist * 0.004, 3.0, 96.0);
    var n = land_normal(p.xz, e);
    let a = albedo(p.xz);
    // Detail the bake is too coarse for, fading out with distance.
    let near = 1.0 - smoothstep(150.0, 2500.0, dist);
    let fine = fbm2(p.xz / 7.0) - 0.5;
    let mid = fbm2(p.xz / 61.0) - 0.5;
    let wood = a.a;
    var col = a.rgb * (1.0 + 0.35 * mid + near * (0.45 * fine + 0.25 * wood * (value_noise(p.xz / 3.1) - 0.5)));
    // Woods are a canopy: darker, bumpier, a little bluer in shade.
    n = normalize(n + near * wood * 0.35 * vec3<f32>(fine, 0.0, mid));
    // Materials sharper than the bake: rock where the pixel's own slope is
    // steep (with strata), the snowline, wet sand at the water's edge.
    let slope = 1.0 - n.y;
    let strata = 0.75 + 0.5 * value_noise(vec2<f32>(p.y / 2.7 + fine * 2.0, (p.x + p.z) / 37.0));
    let rocky = smoothstep(0.3, 0.48, slope + mid * 0.15);
    col = mix(col, u.rock.rgb * strata, rocky * (1.0 - wood));
    let snowline = 620.0 - u.rock.w * 520.0;
    let snow = smoothstep(snowline, snowline + 70.0, p.y + fine * 60.0 + mid * 80.0)
        * smoothstep(0.5, 0.8, n.y) * min(u.rock.w * 1.5, 1.0);
    col = mix(col, vec3<f32>(0.9, 0.92, 0.96), snow);
    let shore = (1.0 - smoothstep(0.4, 2.5, p.y)) * smoothstep(-1.0, 0.1, p.y) * (1.0 - rocky);
    col = mix(col, u.sand.rgb * mix(0.55, 1.0, smoothstep(0.2, 1.2, p.y)), shore * 0.85);
    if (p.y < 0.0) {
        // The sea floor under the water.
        col = mix(col, u.sea_deep.rgb * 0.6, clamp(-p.y / 12.0, 0.0, 1.0));
    }
    let lam = max(dot(n, u.sun.xyz), 0.0);
    let shade = min(sun_seen(p + n * 1.5), terrain_shadow(p + n * 2.0)) * cloud_shade(p);
    let sky_light = u.ambient.rgb * (0.6 + 0.4 * n.y) * 1.6;
    let lit = col * (u.sun_col.rgb * lam * shade * 1.25 + sky_light);
    return vec4<f32>(haze(lit, p), 1.0);
}

@vertex
fn vs_sea(@builtin(vertex_index) v: u32) -> VOut {
    let corner = vec2<f32>(f32(v & 1u), f32((v >> 1u) & 1u)) * 2.0 - 1.0;
    let xz = u.cam.xz + corner * 90000.0;
    var o: VOut;
    o.world = vec3<f32>(xz.x, 0.0, xz.y);
    o.clip = u.view_proj * vec4<f32>(o.world, 1.0);
    return o;
}

fn wave(xz: vec2<f32>, dir: vec2<f32>, k: f32, speed: f32) -> vec2<f32> {
    let ph = dot(xz, dir) * k - u.cam.w * speed;
    return dir * cos(ph) * k;
}

@group(1) @binding(0) var scene: texture_2d<f32>;
@group(1) @binding(1) var scene_z: texture_depth_2d;

// What the sea mirrors along `r` from `p`: a march through the scene drawn
// before the sea (its colour and depth), falling back to the sky where the
// ray leaves the screen or passes in front of everything.
fn reflection(p: vec3<f32>, r: vec3<f32>, dist: f32) -> vec3<f32> {
    let up = vec3<f32>(r.x, abs(r.y), r.z);
    let sky_c = sky(up);
    let dims = vec2<f32>(textureDimensions(scene));
    var t = max(dist * 0.02, 1.5);
    for (var k = 0; k < 24; k++) {
        let q = p + up * t;
        let c = u.view_proj * vec4<f32>(q, 1.0);
        if (c.w <= 0.2) {
            break;
        }
        let uv = vec2<f32>(c.x / c.w * 0.5 + 0.5, 0.5 - c.y / c.w * 0.5);
        if (uv.x < 0.0 || uv.x > 1.0 || uv.y < 0.0 || uv.y > 1.0) {
            break;
        }
        let z = textureLoad(scene_z, vec2<i32>(uv * dims), 0);
        if (z > 0.0) {
            // The scene's view depth there, against the ray's.
            let scene_w = 0.15 / z;
            let behind = c.w - scene_w;
            if (behind > 0.0 && behind < t * 0.6 + 4.0) {
                let edge = min(min(uv.x, 1.0 - uv.x), min(uv.y, 1.0 - uv.y));
                let fade = smoothstep(0.0, 0.08, edge);
                let hit = textureSampleLevel(scene, smooth_s, uv, 0.0).rgb;
                return mix(sky_c, hit, fade);
            }
        }
        t *= 1.3;
    }
    return sky_c;
}

@fragment
fn fs_sea(i: VOut) -> @location(0) vec4<f32> {
    let p = i.world;
    let depth = -height(p.xz);
    if (depth < -0.3) {
        discard;
    }
    let dist = length(p - u.cam.xyz);
    let wind = normalize(u.wind.xy + vec2<f32>(1e-3, 0.0));
    let side = vec2<f32>(-wind.y, wind.x);
    var g = wave(p.xz, wind, 0.09, 1.1) * 0.5
        + wave(p.xz, normalize(wind + side * 0.6), 0.23, 1.7) * 0.25
        + wave(p.xz, normalize(wind - side * 0.5), 0.51, 2.6) * 0.12
        + wave(p.xz, normalize(wind + side * 0.2), 1.3, 4.1) * 0.05;
    let ripple = vec2<f32>(value_noise(p.xz * 0.6 + u.cam.w * 0.4), value_noise(p.xz * 0.6 - u.cam.w * 0.3 + 7.0)) - 0.5;
    g += ripple * 0.12;
    // Waves flatten into the distance (what a pixel would average away).
    g *= 1.0 / (1.0 + dist / 900.0);
    let n = normalize(vec3<f32>(-g.x, 1.0, -g.y));
    let v = normalize(u.cam.xyz - p);
    let r = reflect(-v, n);
    let f = 0.02 + 0.98 * pow(1.0 - max(dot(n, v), 0.0), 5.0);
    let shade = min(sun_seen(p), terrain_shadow(p)) * cloud_shade(p);
    var refl = reflection(p, r, dist);
    let spec = pow(max(dot(r, u.sun.xyz), 0.0), 600.0) * 60.0 + pow(max(dot(r, u.sun.xyz), 0.0), 40.0) * 0.6;
    let body_k = 1.0 - exp(-max(depth, 0.0) / 7.0);
    let body = mix(u.sea_shallow.rgb, u.sea_deep.rgb, body_k)
        * (u.ambient.rgb * 1.4 + u.sun_col.rgb * max(u.sun.y, 0.0) * 0.7 * shade);
    var col = mix(body, refl, f) + u.sun_col.rgb * spec * shade;
    // Surf on the shallows, running with the waves.
    let surf = (1.0 - smoothstep(0.0, 2.2, depth)) * smoothstep(0.35, 0.75, value_noise(p.xz * 0.15 + vec2<f32>(u.cam.w * 0.3, 0.0)) + 0.4 * sin(depth * 3.0 - u.cam.w * 1.5));
    col = mix(col, (u.sun_col.rgb + u.ambient.rgb) * 0.95, surf * 0.8);
    // Whitecaps break on the crests when the wind is up.
    let blow = smoothstep(5.0, 13.0, length(u.wind.xy));
    let crest = smoothstep(0.55, 0.9, sin(dot(p.xz, wind) * 0.09 - u.cam.w * 1.1) * 0.5 + 0.5)
        * smoothstep(0.62, 0.85, value_noise(p.xz * 0.05 + wind * u.cam.w * 0.4));
    let caps = crest * blow * (1.0 - smoothstep(600.0, 3000.0, dist)) * step(1.5, depth);
    col = mix(col, (u.sun_col.rgb * max(u.sun.y, 0.2) + u.ambient.rgb) * 0.9, caps * 0.7);
    // Shallow water shows the sea floor drawn under it.
    let a = clamp(0.45 + 0.55 * body_k + f + surf, 0.0, 1.0);
    return vec4<f32>(haze(col, p), a);
}
