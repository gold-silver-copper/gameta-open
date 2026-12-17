// fjell's world: terrain, frozen fjords, sky, forests and stones, the rope,
// particles and falling snow. Linear HDR out; post.wgsl tonemaps.

struct Globals {
    view_proj: mat4x4<f32>,
    inv_view_proj: mat4x4<f32>,
    shadow0: mat4x4<f32>,
    shadow1: mat4x4<f32>,
    cam_pos: vec4<f32>,      // xyz, time
    sun_dir: vec4<f32>,      // xyz, daylight
    sun_color: vec4<f32>,    // rgb, storm
    zenith: vec4<f32>,       // rgb, aurora
    horizon: vec4<f32>,      // rgb, fog density
    wind: vec4<f32>,         // xz wind, snowfall 0..1, unused
    cam_right: vec4<f32>,
    cam_up: vec4<f32>,
    flash: vec4<f32>,        // a light in the clouds: xyz, brightness
    extra: vec4<f32>,        // open water 0..1, the sea's level
};

// The gunfire's light on a surface at `pos` facing `n`: a broad flash
// from where the shells burst, falling off with distance.
fn flash_light(n: vec3<f32>, pos: vec3<f32>) -> vec3<f32> {
    if (g.flash.w <= 0.0) {
        return vec3<f32>(0.0);
    }
    let d = g.flash.xyz - pos;
    let dist = length(d);
    let l = d / max(dist, 1.0);
    let fall = 1.0 / (1.0 + dist * dist * 2e-5);
    return vec3<f32>(1.0, 0.78, 0.55) * g.flash.w * fall * (0.25 + 0.75 * max(dot(n, l), 0.0));
}

@group(0) @binding(0) var<uniform> g: Globals;
@group(0) @binding(1) var shadow_map: texture_depth_2d_array;
@group(0) @binding(2) var shadow_sampler: sampler_comparison;

// ---------- noise ----------

fn hash31(p: vec3<f32>) -> f32 {
    var p3 = fract(p * 0.1031);
    p3 = p3 + dot(p3, p3.zyx + 31.32);
    return fract((p3.x + p3.y) * p3.z);
}

fn vnoise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    let a = hash21(i);
    let b = hash21(i + vec2<f32>(1.0, 0.0));
    let c = hash21(i + vec2<f32>(0.0, 1.0));
    let d = hash21(i + vec2<f32>(1.0, 1.0));
    return mix(mix(a, b, u.x), mix(c, d, u.x), u.y);
}

fn fbm(p0: vec2<f32>, oct: i32) -> f32 {
    var p = p0;
    var s = 0.0;
    var a = 0.5;
    for (var i = 0; i < oct; i = i + 1) {
        s = s + a * vnoise(p);
        p = mat2x2<f32>(1.6, 1.2, -1.2, 1.6) * p;
        a = a * 0.5;
    }
    return s;
}

// ---------- sky ----------

fn sky_color(dir: vec3<f32>, with_sun: bool) -> vec3<f32> {
    let sun = g.sun_dir.xyz;
    let storm = g.sun_color.w;
    let up = max(dir.y, 0.0);
    var col = mix(g.horizon.rgb, g.zenith.rgb, pow(up, 0.45));
    // below the horizon: the haze over the valleys
    if (dir.y < 0.0) {
        col = mix(g.horizon.rgb, g.horizon.rgb * 0.7, min(-dir.y * 3.0, 1.0));
    }
    let sd = max(dot(dir, sun), 0.0);
    // the sun's glow in the haze, warmer near the horizon
    col = col + g.sun_color.rgb * (pow(sd, 6.0) * 0.08 + pow(sd, 60.0) * 0.25) * (1.0 - 0.6 * storm);
    if (with_sun) {
        col = col + g.sun_color.rgb * smoothstep(0.9994, 0.9998, sd) * 30.0;
    }
    return col;
}

fn aurora(dir: vec3<f32>) -> vec3<f32> {
    let a = g.zenith.w;
    if (a <= 0.001 || dir.y <= 0.0) {
        return vec3<f32>(0.0);
    }
    let t = g.cam_pos.w;
    var col = vec3<f32>(0.0);
    // curtains hanging from a high sheet: the eye's ray is marched up
    // through the curtain's height, each step a layer; where a layer's
    // fold lies, its light is gathered: green low, red-violet high, in
    // fine vertical rays that drift along the fold
    let steps = 28;
    for (var i = 0; i < steps; i = i + 1) {
        let f = f32(i) / f32(steps);
        let h = 0.6 + f * 0.9;
        let p = dir.xz / (dir.y + 0.04) * h;
        let q = p * 0.35 + vec2<f32>(t * 0.004, 0.0);
        let fold = q.x * 0.6 + 1.8 * sin(q.y * 0.9 + t * 0.05) + 1.6 * fbm(q * 0.5 + vec2<f32>(0.0, t * 0.01), 3);
        let d = abs(fract(fold * 0.25) - 0.5);
        let curtain = exp(-d * d * 300.0);
        let along = q.y * 1.3 - fold * 0.4;
        let rays = pow(vnoise(vec2<f32>(along * 9.0 + t * 0.15, 0.5)) * 0.6 + vnoise(vec2<f32>(along * 31.0 - t * 0.3, 2.5)) * 0.4, 2.0) * 1.8 + 0.12;
        let low = smoothstep(0.0, 0.12, f);
        let high = 1.0 - smoothstep(0.35, 1.0, f);
        let green = vec3<f32>(0.12, 1.0, 0.42);
        let red = vec3<f32>(0.7, 0.15, 0.55);
        let c = mix(green, red, smoothstep(0.35, 0.95, f));
        col = col + c * curtain * rays * low * (0.25 + 0.75 * high);
    }
    let horizon = smoothstep(0.0, 0.08, dir.y) * (1.0 - 0.6 * smoothstep(0.25, 0.7, dir.y));
    return col * a * horizon * 0.13;
}

fn stars(dir: vec3<f32>) -> vec3<f32> {
    let night = 1.0 - g.sun_dir.w;
    if (night <= 0.01 || dir.y < 0.0) {
        return vec3<f32>(0.0);
    }
    let p = dir * 260.0;
    let cell = floor(p);
    let h = hash31(cell);
    let f = fract(p) - 0.5;
    let star = smoothstep(0.12, 0.0, length(f)) * step(0.985, h);
    let tw = 0.7 + 0.3 * sin(g.cam_pos.w * (2.0 + h * 5.0) + h * 40.0);
    return vec3<f32>(0.85, 0.9, 1.0) * star * tw * night * 1.5 * (1.0 - g.sun_color.w);
}

fn clouds(dir: vec3<f32>, base: vec3<f32>) -> vec3<f32> {
    if (dir.y <= 0.0) {
        return base;
    }
    let storm = g.sun_color.w;
    let t = g.cam_pos.w;
    let p = dir.xz / (dir.y + 0.08) * 1.4 + g.wind.xy * t * 0.0008 + g.cam_pos.xz * 0.00003;
    let n = fbm(p, 5);
    let cover = mix(0.58, 0.28, storm);
    let c = smoothstep(cover, cover + 0.25, n) * smoothstep(0.0, 0.12, dir.y);
    let lit = g.sun_color.rgb * 0.18 * (0.6 + 0.4 * max(dot(dir, g.sun_dir.xyz), 0.0)) + g.zenith.rgb * 0.8 + g.horizon.rgb * 0.4;
    var shade = mix(lit, lit * 0.45, smoothstep(0.5, 0.95, n));
    if (g.flash.w > 0.0) {
        let fd = normalize(g.flash.xyz - g.cam_pos.xyz);
        let near = pow(max(dot(dir, fd), 0.0), 6.0);
        shade = shade + vec3<f32>(1.0, 0.7, 0.42) * g.flash.w * (0.006 + 0.5 * near) * (0.4 + n);
    }
    return mix(base, shade, c * 0.9);
}

fn full_sky(dir: vec3<f32>) -> vec3<f32> {
    var col = sky_color(dir, true) + stars(dir) + aurora(dir);
    col = clouds(dir, col);
    return col;
}

// Aerial perspective and storm: what the air adds between the eye and `pos`.
fn fog(col: vec3<f32>, pos: vec3<f32>) -> vec3<f32> {
    let cam = g.cam_pos.xyz;
    let d = pos - cam;
    let dist = length(d);
    let dir = d / max(dist, 0.001);
    let density = g.horizon.w;
    // denser air low down: integrate an exponential height falloff
    let k = 0.0012;
    let hfac = exp(-k * max(cam.y, 0.0));
    var amount = density * hfac * dist;
    if (abs(dir.y) > 0.0001) {
        amount = density * hfac * (1.0 - exp(-k * dir.y * dist)) / (k * dir.y);
    }
    amount = amount + g.extra.z * max(dist - g.extra.w, 0.0);
    let f = 1.0 - exp(-max(amount, 0.0));
    var air = sky_color(dir, false);
    if (g.flash.w > 0.0) {
        // the storm's snow and cloud glow with the flash
        let fd = normalize(g.flash.xyz - cam);
        air = air + vec3<f32>(1.0, 0.72, 0.45) * g.flash.w * 0.05 * (0.06 + pow(max(dot(dir, fd), 0.0), 6.0)) * g.sun_color.w;
    }
    return mix(col, air, clamp(f, 0.0, 1.0));
}

// The near cascade's depth bias: 35 cm of its 6440 m depth range. (It was 0.0006, nearly
// 4 m, so nothing nearer the ground than that, a skier included, could shade it; the
// 40 cm normal offset below keeps the ground from shading itself.)
const NEAR_BIAS: f32 = 0.35 / 6440.0;

fn shadow(pos: vec3<f32>, n: vec3<f32>) -> f32 {
    let p = pos + n * 0.4;
    let s0 = g.shadow0 * vec4<f32>(p, 1.0);
    let uv0 = vec2<f32>(s0.x * 0.5 + 0.5, 0.5 - s0.y * 0.5);
    if (all(uv0 > vec2<f32>(0.02)) && all(uv0 < vec2<f32>(0.98)) && s0.z < 1.0) {
        var sum = 0.0;
        let texel = 1.0 / 2048.0;
        for (var y = -1; y <= 1; y = y + 1) {
            for (var x = -1; x <= 1; x = x + 1) {
                sum = sum + textureSampleCompareLevel(shadow_map, shadow_sampler, uv0 + vec2<f32>(f32(x), f32(y)) * texel, 0, s0.z - NEAR_BIAS);
            }
        }
        return sum / 9.0;
    }
    let p1 = pos + n * 6.0;
    let s1 = g.shadow1 * vec4<f32>(p1, 1.0);
    let uv1 = vec2<f32>(s1.x * 0.5 + 0.5, 0.5 - s1.y * 0.5);
    if (all(uv1 > vec2<f32>(0.0)) && all(uv1 < vec2<f32>(1.0)) && s1.z < 1.0) {
        var sum = 0.0;
        let texel = 1.0 / 2048.0;
        for (var y = -1; y <= 1; y = y + 1) {
            for (var x = -1; x <= 1; x = x + 1) {
                sum = sum + textureSampleCompareLevel(shadow_map, shadow_sampler, uv1 + vec2<f32>(f32(x), f32(y)) * texel * 1.5, 1, s1.z - 0.0008);
            }
        }
        return sum / 9.0;
    }
    return 1.0;
}

// Light on a surface: low sun, cold sky, bounce off the snow.
fn light(albedo: vec3<f32>, n: vec3<f32>, pos: vec3<f32>, spec: f32, rough: f32) -> vec3<f32> {
    return light_shaded(albedo, n, pos, spec, rough, shadow(pos, n));
}

// The same with the sun's share `sh` (0 shaded .. 1 lit) given.
fn light_shaded(albedo: vec3<f32>, n: vec3<f32>, pos: vec3<f32>, spec: f32, rough: f32, sh: f32) -> vec3<f32> {
    let sun = g.sun_dir.xyz;
    let ndl = max(dot(n, sun), 0.0);
    let wrap = max((dot(n, sun) + 0.25) / 1.25, 0.0);
    let diffuse = mix(ndl, wrap, 0.35) * sh;
    let sky_amb = mix(g.horizon.rgb, g.zenith.rgb, n.y * 0.5 + 0.5) * 0.9;
    let bounce = vec3<f32>(0.9, 0.93, 1.0) * g.sun_dir.w * 0.12 * max(-n.y * 0.5 + 0.5, 0.0);
    var col = albedo * (g.sun_color.rgb * diffuse + sky_amb + bounce + flash_light(n, pos));
    if (spec > 0.0) {
        let v = normalize(g.cam_pos.xyz - pos);
        let h = normalize(v + sun);
        let p = mix(400.0, 20.0, rough);
        let s = pow(max(dot(n, h), 0.0), p) * spec * sh;
        let fres = pow(1.0 - max(dot(n, v), 0.0), 5.0);
        col = col + g.sun_color.rgb * s + sky_color(reflect(-v, n), false) * fres * spec * 0.5;
    }
    return col;
}

// ---------- terrain ----------

struct TerrainOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) pos: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) mat: vec3<f32>,
    @location(3) forest: f32,
    @location(4) powder: f32,
};

@vertex
fn vs_terrain(@location(0) pos: vec3<f32>, @location(1) normal: vec3<f32>, @location(2) snow: f32, @location(3) ice: f32, @location(4) scree: f32, @location(5) forest: f32, @location(6) powder: f32) -> TerrainOut {
    var o: TerrainOut;
    o.forest = forest;
    o.powder = powder;
    o.clip = g.view_proj * vec4<f32>(pos, 1.0);
    o.pos = pos;
    o.normal = normal;
    o.mat = vec3<f32>(snow, ice, scree);
    return o;
}

@fragment
fn fs_terrain(i: TerrainOut) -> @location(0) vec4<f32> {
    let p = i.pos;
    var n = normalize(i.normal);
    let dist = length(p - g.cam_pos.xyz);
    let detail = 1.0 - smoothstep(200.0, 1500.0, dist);
    // fine bumps near the eye
    let bump = vec2<f32>(vnoise(p.xz * 0.9) - 0.5, vnoise(p.xz * 0.9 + 17.0) - 0.5) * 0.25 * detail;
    n = normalize(n + vec3<f32>(bump.x, 0.0, bump.y));

    // rock: layered gneiss and granite, striped along the strata
    let strata = fbm(vec2<f32>(p.y * 0.12 + fbm(p.xz * 0.01, 2) * 4.0, p.x * 0.002 + p.z * 0.002), 3);
    let rock_a = vec3<f32>(0.16, 0.15, 0.15);
    let rock_b = vec3<f32>(0.32, 0.29, 0.26);
    var rock = mix(rock_a, rock_b, strata);
    rock = rock * (0.75 + 0.5 * vnoise(p.xz * 0.35 + p.y * 0.2) * detail + 0.25 * (1.0 - detail));

    // snow: crisp edges where it gives way to rock
    let sn = fbm(p.xz * 0.06, 3);
    let snow = smoothstep(0.42, 0.58, i.mat.x + (sn - 0.5) * 0.45);
    // powder: whiter and softer, unbroken by the wind
    let powder = smoothstep(0.2, 0.6, i.powder);
    let snow_col = mix(vec3<f32>(0.92, 0.95, 1.0) * (0.92 + 0.08 * sn), vec3<f32>(0.97, 0.98, 1.0), powder);
    let ice = smoothstep(0.3, 0.6, i.mat.y + (sn - 0.5) * 0.2);
    let ice_col = vec3<f32>(0.42, 0.62, 0.78);

    // scree: pale broken stone fanning out under the cliffs
    let grit = vnoise(p.xz * 2.3) * 0.6 + vnoise(p.xz * 9.0) * 0.4;
    let scree_col = mix(vec3<f32>(0.26, 0.25, 0.24), vec3<f32>(0.45, 0.43, 0.4), grit) * (0.85 + 0.3 * detail * (hash21(floor(p.xz * 4.0)) - 0.5));
    rock = mix(rock, scree_col, smoothstep(0.2, 0.6, i.mat.z));

    // low ground near the frozen sea: dark scrub and moraine under the snow
    let low = smoothstep(60.0, 0.0, p.y);
    rock = mix(rock, vec3<f32>(0.18, 0.17, 0.13), low * 0.6);

    var albedo = mix(rock, snow_col, snow);
    albedo = mix(albedo, ice_col, ice * (1.0 - snow * 0.7));
    // far forests: past where the trees are drawn, the stands darken the
    // ground as the trees would, seen from afar: a stipple of single dark
    // crowns, as many as the forest is thick. The forest's thickness only
    // scales it (no edge drawn on it), so the coarse far terrain can't cut
    // it into blocks.
    let far = smoothstep(600.0, 900.0, dist);
    let crowns = smoothstep(0.55, 0.75, vnoise(p.xz / 6.0));
    let canopy = clamp(i.forest * 1.3, 0.0, 1.0) * crowns * far * 0.55;
    albedo = mix(albedo, vec3<f32>(0.02, 0.045, 0.03), canopy);
    let spec = (mix(0.05, 0.25, snow) + ice * 0.9) * (1.0 - canopy);
    let rough = mix(0.9, mix(0.5, 0.75, powder), snow) * (1.0 - ice * 0.8);
    var col = light(albedo, n, p, spec, rough);
    // snow glitter: tiny facets catching the sun
    if (snow > 0.5 && dist < 80.0) {
        let cell = floor(p * 6.0);
        let sparkle = step(0.997 - 0.004 * powder, hash31(cell)) * snow * (1.0 - dist / 80.0);
        let v = normalize(g.cam_pos.xyz - p);
        let h = normalize(v + g.sun_dir.xyz);
        col = col + g.sun_color.rgb * sparkle * pow(max(dot(n, h), 0.0), 8.0) * 2.0 * shadow(p, n);
    }
    return vec4<f32>(fog(col, p), 1.0);
}

// ---------- frozen sea ----------

struct SeaOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) pos: vec3<f32>,
};

@vertex
fn vs_sea(@builtin(vertex_index) vi: u32) -> SeaOut {
    let corners = array<vec2<f32>, 6>(
        vec2<f32>(-1.0, -1.0), vec2<f32>(1.0, -1.0), vec2<f32>(-1.0, 1.0),
        vec2<f32>(1.0, -1.0), vec2<f32>(1.0, 1.0), vec2<f32>(-1.0, 1.0));
    let c = corners[vi];
    let pos = vec3<f32>(g.cam_pos.x + c.x * 60000.0, g.extra.y, g.cam_pos.z + c.y * 60000.0);
    var o: SeaOut;
    o.clip = g.view_proj * vec4<f32>(pos, 1.0);
    o.pos = pos;
    return o;
}

@fragment
fn fs_sea(i: SeaOut) -> @location(0) vec4<f32> {
    let p = i.pos;
    let dist = length(p - g.cam_pos.xyz);
    // black ice with drifts of snow and white cracks
    var drift = smoothstep(0.45, 0.75, fbm(p.xz * 0.02 + vec2<f32>(fbm(p.xz * 0.005, 2) * 3.0), 4));
    // (open water below zero: the ice lies buried under snow, a plain of it)
    let buried = clamp(-g.extra.x, 0.0, 1.0);
    drift = mix(drift, 1.0, buried);
    let crack_n = abs(fbm(p.xz * 0.05, 3) - 0.5);
    let crack = smoothstep(0.02, 0.0, crack_n) * (1.0 - smoothstep(100.0, 600.0, dist)) * (1.0 - buried);
    let ice = vec3<f32>(0.05, 0.09, 0.12);
    var albedo = mix(ice, vec3<f32>(0.85, 0.9, 0.95), drift * mix(0.85, 1.0, buried));
    albedo = mix(albedo, vec3<f32>(0.6, 0.7, 0.8), crack * 0.6);
    // wind-carved ridges in the buried plain, streaked along the wind
    let wd = normalize(g.wind.xy + vec2<f32>(0.001, 0.0));
    let streak = vec2<f32>(dot(p.xz, wd) * 0.12, dot(p.xz, vec2<f32>(-wd.y, wd.x)) * 0.9);
    albedo = albedo * (1.0 - buried * (0.07 * fbm(streak, 3) + 0.05 * fbm(p.xz * 0.03, 2)));
    let n = vec3<f32>(0.0, 1.0, 0.0);
    var col = light(albedo, n, p, mix(1.0, 0.2, drift), mix(0.05, 0.6, drift));
    if (g.extra.x > 0.0) {
        // open black water, wind-chopped, mirroring the sky and the flashes
        let t = g.cam_pos.w;
        let w1 = vnoise(p.xz * 0.15 + vec2<f32>(t * 0.4, t * 0.25)) - 0.5;
        let w2 = vnoise(p.xz * 0.6 - vec2<f32>(t * 0.9, t * 0.5)) - 0.5;
        let wn = normalize(vec3<f32>(w1 * 0.25 + w2 * 0.12, 1.0, w1 * 0.18 - w2 * 0.12));
        let v = normalize(g.cam_pos.xyz - p);
        let r = reflect(-v, wn);
        let fres = 0.02 + 0.98 * pow(1.0 - max(dot(wn, v), 0.0), 5.0);
        var refl = sky_color(vec3<f32>(r.x, abs(r.y), r.z), true);
        refl = clouds(vec3<f32>(r.x, abs(r.y), r.z), refl);
        let water = vec3<f32>(0.004, 0.008, 0.01) * (g.sun_color.rgb + g.zenith.rgb) + refl * fres + flash_light(wn, p) * 0.02;
        col = mix(col, water, g.extra.x);
    }
    return vec4<f32>(fog(col, p), 1.0);
}

// ---------- sky ----------

struct SkyOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) ndc: vec2<f32>,
};

@vertex
fn vs_sky(@builtin(vertex_index) vi: u32) -> SkyOut {
    var o: SkyOut;
    o.clip = fullscreen(vi); // reversed depth: 0 is the far plane
    o.ndc = o.clip.xy;
    return o;
}

@fragment
fn fs_sky(i: SkyOut) -> @location(0) vec4<f32> {
    let far = g.inv_view_proj * vec4<f32>(i.ndc, 0.0001, 1.0);
    let dir = normalize(far.xyz / far.w - g.cam_pos.xyz);
    var col = full_sky(dir);
    // the storm closes in: white-out toward the horizon
    col = mix(col, sky_color(dir, false), g.sun_color.w * 0.7);
    return vec4<f32>(col, 1.0);
}

// ---------- instanced meshes: trees and stones ----------

struct MeshOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) pos: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) color: vec3<f32>,
    @location(3) snow: f32,
};

fn instance_pos(vpos: vec3<f32>, ipos: vec3<f32>, scale: f32, yaw: f32) -> vec3<f32> {
    let c = cos(yaw);
    let s = sin(yaw);
    let r = vec3<f32>(vpos.x * c - vpos.z * s, vpos.y, vpos.x * s + vpos.z * c);
    return ipos + r * scale;
}

@vertex
fn vs_mesh(
    @location(0) vpos: vec3<f32>, @location(1) vnormal: vec3<f32>, @location(2) vcolor: vec3<f32>,
    @location(3) ipos: vec3<f32>, @location(4) iparams: vec4<f32>,
) -> MeshOut {
    // iparams: scale, yaw, tint, snow
    var wp = instance_pos(vpos, ipos, iparams.x, iparams.y);
    // a slow sway in the wind, more at the top
    let sway = vpos.y * vpos.y * 0.004 * iparams.x * length(g.wind.xy) * 0.05;
    wp = wp + vec3<f32>(g.wind.x, 0.0, g.wind.y) * sway * (0.6 + 0.4 * sin(g.cam_pos.w * 1.3 + ipos.x * 0.1));
    let c = cos(iparams.y);
    let s = sin(iparams.y);
    let n = vec3<f32>(vnormal.x * c - vnormal.z * s, vnormal.y, vnormal.x * s + vnormal.z * c);
    var o: MeshOut;
    o.clip = g.view_proj * vec4<f32>(wp, 1.0);
    o.pos = wp;
    o.normal = n;
    o.color = vcolor * (0.8 + 0.4 * iparams.z);
    o.snow = iparams.w;
    return o;
}

@fragment
fn fs_mesh(i: MeshOut) -> @location(0) vec4<f32> {
    var n = normalize(i.normal);
    // a branch is thin: seen from behind (below), it is its underside
    if (dot(n, g.cam_pos.xyz - i.pos) < 0.0) {
        n = -n;
    }
    // snow settles on what faces up
    let s = smoothstep(0.45, 0.85, n.y + (vnoise(i.pos.xz * 2.0 + i.pos.y) - 0.5) * 0.6) * i.snow;
    let albedo = mix(i.color, vec3<f32>(0.9, 0.93, 0.98), s);
    let col = light(albedo, n, i.pos, s * 0.2, 0.7);
    return vec4<f32>(fog(col, i.pos), 1.0);
}

// ---------- gear: skis, poles, axes, gloves, rope, with procedural materials ----------

struct GearOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) pos: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) local: vec3<f32>,
    @location(4) @interpolate(flat) mat: f32,
    @location(5) tint: vec4<f32>,
};

@vertex
fn vs_gear(
    @location(0) pos: vec3<f32>, @location(1) normal: vec3<f32>, @location(2) uv: vec2<f32>, @location(3) mat: f32,
    @location(4) m0: vec4<f32>, @location(5) m1: vec4<f32>, @location(6) m2: vec4<f32>, @location(7) m3: vec4<f32>,
    @location(8) tint: vec4<f32>,
) -> GearOut {
    let model = mat4x4<f32>(m0, m1, m2, m3);
    let wp = (model * vec4<f32>(pos, 1.0)).xyz;
    var o: GearOut;
    o.clip = g.view_proj * vec4<f32>(wp, 1.0);
    o.pos = wp;
    o.normal = normalize((model * vec4<f32>(normal, 0.0)).xyz);
    o.uv = uv;
    o.local = pos;
    o.mat = mat;
    o.tint = tint;
    return o;
}

// fine scratches: thin random lines along u
fn scratches(uv: vec2<f32>, density: f32) -> f32 {
    let cell = floor(uv * vec2<f32>(6.0, 40.0) * density);
    let h = hash21(cell);
    let f = fract(uv * vec2<f32>(6.0, 40.0) * density);
    let line = smoothstep(0.06, 0.0, abs(f.y - h)) * step(0.7, hash21(cell + 13.1));
    return line;
}

@fragment
fn fs_gear(i: GearOut) -> @location(0) vec4<f32> {
    var n = normalize(i.normal);
    let v = normalize(g.cam_pos.xyz - i.pos);
    if (dot(n, v) < 0.0) {
        n = -n;
    }
    let m = i32(round(i.mat));
    let uv = i.uv;
    var albedo = vec3<f32>(0.5);
    var spec = 0.1;
    var rough = 0.8;
    if (m == 1) {
        // pine tar soaked into wood: near black-brown, a dull sheen
        let g = vnoise(vec2<f32>(uv.x * 30.0, uv.y * 300.0));
        albedo = vec3<f32>(0.06, 0.035, 0.02) * (0.8 + 0.4 * g);
        spec = 0.35;
        rough = 0.5;
    } else if (m == 2) {
        // forged iron: dark, hammer-pitted, worn bright where it rubs
        let pit = vnoise(uv * 140.0);
        let worn = smoothstep(0.55, 0.75, fbm(uv * 12.0, 3));
        albedo = mix(vec3<f32>(0.16, 0.15, 0.14), vec3<f32>(0.5, 0.48, 0.45), worn) * (0.8 + 0.3 * pit);
        spec = 0.6 + 0.6 * worn;
        rough = 0.45 - 0.25 * worn;
    } else if (m == 3) {
        // cane: pale straw, fine fibres along it, darker nodes
        let fib = vnoise(vec2<f32>(uv.x * 40.0, uv.y * 900.0));
        let node = smoothstep(0.9, 1.0, abs(sin(uv.x * 3.14159 / 0.28)));
        albedo = mix(vec3<f32>(0.62, 0.5, 0.3), vec3<f32>(0.5, 0.38, 0.2), fib * 0.5);
        albedo = mix(albedo, vec3<f32>(0.28, 0.18, 0.09), node * 0.7);
        spec = 0.5;
        rough = 0.3;
    } else if (m == 4) {
        // a Selbu mitten: black wool knitted with an eight-point star in
        // undyed white, stitch by stitch
        let st = floor(uv * vec2<f32>(150.0, 150.0));
        let q = abs(st - floor(st / 14.0) * 14.0 - vec2<f32>(6.5, 6.5));
        let star = step(q.x + q.y, 7.0) * max(max(step(q.x, 1.0), step(q.y, 1.0)), step(abs(q.x - q.y), 1.0));
        let dots = step(5.5, min(q.x, q.y));
        let white = max(star, dots);
        let v = fract(uv * vec2<f32>(150.0, 150.0));
        let cover = max(fwidth(uv.x), fwidth(uv.y)) * 150.0;
        let near = 1.0 - smoothstep(1.2, 2.5, cover);
        let knit = mix(0.85, 0.75 + 0.25 * sin(v.x * 3.14159) * (1.0 - abs(v.y - 0.5)), near);
        albedo = mix(vec3<f32>(0.03, 0.03, 0.035), vec3<f32>(0.78, 0.74, 0.64), mix(0.4, white, near)) * knit;
        spec = 0.03;
        rough = 0.95;
    } else if (m == 5) {
        // ash and hickory: grain running along the piece, wavy, with
        // darker late wood and a little oil
        let across = uv.y * 70.0 + fbm(vec2<f32>(uv.x * 2.0, uv.y * 8.0), 3) * 5.0;
        let late = smoothstep(0.55, 0.85, fract(across)) * 0.45;
        let fleck = vnoise(vec2<f32>(uv.x * 220.0, uv.y * 30.0)) * 0.15;
        albedo = mix(vec3<f32>(0.58, 0.42, 0.25), vec3<f32>(0.33, 0.2, 0.1), late + fleck);
        spec = 0.3;
        rough = 0.5;
    } else if (m == 6) {
        // willow, split and woven over and under
        let w = fract(uv.x * 40.0 + step(0.5, fract(uv.y * 6.0)) * 0.5);
        albedo = mix(vec3<f32>(0.45, 0.33, 0.18), vec3<f32>(0.25, 0.16, 0.08), smoothstep(0.7, 1.0, w));
        spec = 0.15;
        rough = 0.7;
    } else if (m == 7) {
        // leather: pebbled grain and creases, worn lighter where held
        let cell = vnoise(uv * 220.0);
        let crease = smoothstep(0.03, 0.0, abs(fbm(uv * vec2<f32>(30.0, 12.0), 3) - 0.5));
        albedo = vec3<f32>(0.24, 0.13, 0.07) * (0.75 + 0.4 * cell) * (1.0 - 0.35 * crease);
        albedo = mix(albedo, vec3<f32>(0.42, 0.28, 0.17), smoothstep(0.55, 0.75, fbm(uv * 8.0, 3)) * 0.5);
        spec = 0.25;
        rough = 0.6;
    } else if (m == 8) {
        // knitted wool in the tint: rows of stitches, a fuzz over them
        // (the stitches fade into their mean where a pixel covers more than one, so far
        // cloth does not shimmer in bands)
        let v = fract(uv * vec2<f32>(160.0, 220.0));
        let cover = max(fwidth(uv.x) * 160.0, fwidth(uv.y) * 220.0);
        let near = 1.0 - smoothstep(0.5, 1.2, cover);
        let knit = mix(0.8, 0.7 + 0.3 * sin(v.x * 3.14159) * (1.0 - abs(v.y - 0.5)), near);
        albedo = i.tint.rgb * knit * (0.85 + 0.3 * vnoise(uv * 40.0));
        spec = 0.03;
        rough = 0.95;
    } else if (m == 9) {
        // twisted hemp: three strands, straw brown
        let strand = fract(uv.x * 60.0 + uv.y * 3.0);
        let fib = vnoise(vec2<f32>(uv.x * 600.0, uv.y * 40.0));
        albedo = mix(vec3<f32>(0.5, 0.4, 0.25), vec3<f32>(0.3, 0.22, 0.12), smoothstep(0.6, 1.0, strand) + fib * 0.2);
        spec = 0.05;
        rough = 0.9;
    } else if (m == 12) {
        // granite, lichen, and the carving: a serpent band running round
        // the face with runes inside it, cut dark, worn red ochre
        let grain = vnoise(i.local.xy * 40.0) * 0.5 + vnoise(i.local.xy * 160.0) * 0.5;
        var c = mix(vec3<f32>(0.33, 0.32, 0.31), vec3<f32>(0.5, 0.48, 0.45), grain);
        let lichen = smoothstep(0.62, 0.7, fbm(i.local.xy * 6.0 + i.local.z, 3));
        c = mix(c, vec3<f32>(0.55, 0.55, 0.32), lichen * 0.6);
        let face = step(0.06, abs(i.local.z));
        let p2 = vec2<f32>(i.local.x, i.local.y);
        // the serpent: an arch following the stone's outline
        let r = length((p2 - vec2<f32>(0.0, 0.95)) / vec2<f32>(0.33, 0.75));
        let band = smoothstep(0.035, 0.0, abs(r - 1.0) - 0.04);
        // runes: short vertical staves with slanted branches, in rows inside the band
        let cell = floor(p2 * vec2<f32>(14.0, 7.0));
        let f = fract(p2 * vec2<f32>(14.0, 7.0));
        let h = hash21(cell);
        let stave = smoothstep(0.08, 0.0, abs(f.x - 0.5));
        let branch = smoothstep(0.08, 0.0, abs(f.y - 0.5 - (f.x - 0.5) * select(1.0, -1.0, h > 0.5)));
        let rune = max(stave, branch * step(0.3, h)) * step(r, 0.85) * step(0.25, h) * smoothstep(0.1, 0.25, f.y) * smoothstep(0.9, 0.75, f.y);
        let carved = max(band, rune) * face;
        let paint = smoothstep(0.35, 0.6, fbm(p2 * 9.0, 3));
        c = mix(c, mix(vec3<f32>(0.12, 0.11, 0.1), vec3<f32>(0.5, 0.12, 0.07), paint), carved);
        albedo = c;
        spec = 0.08;
        rough = 0.85;
    } else if (m == 13) {
        // snow lying on things and drifted against them
        albedo = vec3<f32>(0.85, 0.9, 0.95) * (0.94 + 0.06 * vnoise(uv * 20.0));
        spec = 0.2;
        rough = 0.6;
    } else if (m == 11) {
        // a groove pressed into the snow: packed, a little blue in its shade
        let edge = abs(uv.y - 0.5) * 2.0;
        albedo = mix(vec3<f32>(0.62, 0.68, 0.8), vec3<f32>(0.85, 0.89, 0.97), edge * edge);
        spec = 0.3;
        rough = 0.4;
    }
    // The skier and what they carry are far smaller than a texel of the shadow map (21 cm):
    // lit point by point, the map's edges crawled over them as they moved. They take one
    // answer, the mountain's shade where they stand; a stone or a track takes its own.
    // (asked a step towards the sun from the eye: the skier's own shadow, which now lies
    // in the map, never falls there, so the body does not shade itself)
    var sh = shadow(g.cam_pos.xyz + g.sun_dir.xyz * 1.5, vec3<f32>(0.0, 1.0, 0.0));
    // (a tint's fourth number under a half asks for the old point-by-point shade: a
    // scripted run's switch, to compare the two)
    if (m == 11 || m == 12 || i.tint.a < 0.5) {
        sh = shadow(i.pos, n);
    }
    var col = light_shaded(albedo, n, i.pos, spec, rough, sh);
    return vec4<f32>(fog(col, i.pos), 1.0);
}

// ---------- particles: spray, powder clouds, chips ----------

struct PartOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) color: vec4<f32>,
    @location(2) pos: vec3<f32>,
};

@vertex
fn vs_particle(@builtin(vertex_index) vi: u32, @location(0) ipos: vec3<f32>, @location(1) size: f32, @location(2) color: vec4<f32>) -> PartOut {
    let corners = array<vec2<f32>, 6>(
        vec2<f32>(-1.0, -1.0), vec2<f32>(1.0, -1.0), vec2<f32>(-1.0, 1.0),
        vec2<f32>(1.0, -1.0), vec2<f32>(1.0, 1.0), vec2<f32>(-1.0, 1.0));
    let c = corners[vi];
    let wp = ipos + (g.cam_right.xyz * c.x + g.cam_up.xyz * c.y) * size;
    var o: PartOut;
    o.clip = g.view_proj * vec4<f32>(wp, 1.0);
    o.uv = c;
    o.color = color;
    o.pos = ipos;
    return o;
}

@fragment
fn fs_particle(i: PartOut) -> @location(0) vec4<f32> {
    let r = length(i.uv);
    let a = smoothstep(1.0, 0.2, r) * i.color.a;
    if (a < 0.003) {
        discard;
    }
    let amb = mix(g.horizon.rgb, g.zenith.rgb, 0.4) * 1.1 + g.sun_color.rgb * 0.55 + flash_light(normalize(g.cam_pos.xyz - i.pos), i.pos) * 0.8;
    var col = fog(i.color.rgb * amb, i.pos);
    if (max(max(i.color.r, i.color.g), i.color.b) > 1.0) {
        // a light of its own (beacon fires): burns through the haze
        col = mix(i.color.rgb, fog(i.color.rgb, i.pos), 0.45);
    }
    return vec4<f32>(col * a, a);
}

// ---------- falling snow, all on the GPU ----------

@vertex
fn vs_snow(@builtin(vertex_index) vi: u32, @builtin(instance_index) ii: u32) -> PartOut {
    let corners = array<vec2<f32>, 6>(
        vec2<f32>(-1.0, -1.0), vec2<f32>(1.0, -1.0), vec2<f32>(-1.0, 1.0),
        vec2<f32>(1.0, -1.0), vec2<f32>(1.0, 1.0), vec2<f32>(-1.0, 1.0));
    let c = corners[vi];
    let fi = f32(ii);
    let seed = vec3<f32>(hash21(vec2<f32>(fi, 1.7)), hash21(vec2<f32>(fi, 7.3)), hash21(vec2<f32>(fi, 3.1)));
    let box = 48.0;
    let t = g.cam_pos.w;
    let fall = 1.2 + seed.y * 0.8;
    let drift = vec3<f32>(g.wind.x, -fall, g.wind.y) * t + vec3<f32>(sin(t * 0.7 + fi) * 0.6, 0.0, cos(t * 0.6 + fi * 1.3) * 0.6);
    var p = seed * box + drift;
    // wrap the flakes into a box that follows the eye
    p = p - g.cam_pos.xyz;
    p = (fract(p / box) - 0.5) * box + g.cam_pos.xyz;
    let vel = normalize(vec3<f32>(g.wind.x, -fall, g.wind.y));
    let size = 0.025 + seed.x * 0.03;
    // stretch along the motion when the wind is strong
    let stretch = 1.0 + length(g.wind.xy) * 0.08;
    let side = normalize(cross(vel, normalize(p - g.cam_pos.xyz)));
    let wp = p + side * c.x * size + vel * c.y * size * stretch;
    var o: PartOut;
    o.clip = g.view_proj * vec4<f32>(wp, 1.0);
    o.uv = c;
    let d = length(p - g.cam_pos.xyz);
    o.color = vec4<f32>(1.0, 1.0, 1.0, 0.7 * smoothstep(box * 0.5, box * 0.2, d) * smoothstep(0.3, 1.5, d));
    o.pos = p;
    return o;
}
