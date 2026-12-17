// land's world, from fjell's: terrain to a far horizon, the sea (frozen or
// open), sky, forests and stones, props (buildings, vehicles, aircraft,
// ships, people), fires' lights, searchlight beams, particles and falling
// snow. Linear HDR out, at the small picture's size; pixel.wgsl presses it.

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
    extra: vec4<f32>,        // open water 0..1, the sea's level, haze, haze start
    land: vec4<f32>,         // snow cover 0..1, snowline (m), lights in use, ground: 0 steppe grass .. 1 dark earth
    fx: vec4<f32>,           // beat pulse, lightning flash, cloud drift, valley inversion
    cloud: vec4<f32>,        // the cloud deck: base, top (m), cover 0..1, amount (0 none)
    lights: array<vec4<f32>, 32>, // 16 lights: xyz, reach; rgb, 0
};

// The fires', flares' and bursts' light on a surface.
fn point_lights(n: vec3<f32>, pos: vec3<f32>) -> vec3<f32> {
    var c = vec3<f32>(0.0);
    let count = i32(g.land.z);
    for (var k = 0; k < count; k = k + 1) {
        let a = g.lights[k * 2];
        let col = g.lights[k * 2 + 1].rgb;
        let d = a.xyz - pos;
        let dist = length(d);
        // firelight: bright close to the flame and quickly gone, broken
        // up by a flickering noise so the palette steps fall in ragged
        // patches, not rings
        let f = max(1.0 - dist / a.w, 0.0);
        let flick = 0.45 + 1.1 * vnoise(pos.xz * 0.06 + vec2<f32>(f32(k) * 17.3, g.cam_pos.w * 0.9));
        let near = 1.0 / (1.0 + dist * dist * 40.0 / (a.w * a.w));
        c = c + col * f * near * 1.6 * flick * (0.3 + 0.7 * max(dot(n, d / max(dist, 0.01)), 0.0));
    }
    return c;
}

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
    // low sun: the gold horizon gives way to rose, then violet, then the zenith
    let lowsun = (1.0 - smoothstep(0.05, 0.3, sun.y)) * g.sun_dir.w * (1.0 - storm);
    let band = exp(-pow((up - 0.16) * 7.0, 2.0));
    col = col + vec3<f32>(0.16, 0.035, 0.12) * band * lowsun;
    // below the horizon: the haze over the valleys
    if (dir.y < 0.0) {
        col = mix(g.horizon.rgb, g.horizon.rgb * 0.7, min(-dir.y * 3.0, 1.0));
    }
    let sd = max(dot(dir, sun), 0.0);
    let clear = 1.0 - 0.8 * storm;
    // a broad warm wash low along the horizon under the sun (no rings: it
    // lies along the horizon, fading up), and a small glow round the disc
    // in two hard steps, as a painter would band it
    let low = 1.0 - smoothstep(0.0, 0.35, abs(dir.y));
    col = col + g.sun_color.rgb * pow(sd, 3.0) * low * 0.07 * clear;
    if (with_sun) {
        let halo = pow(sd, 1400.0);
        col = col + g.sun_color.rgb * (step(0.18, halo) * 0.22 + step(0.55, halo) * 0.45) * clear;
        col = col + g.sun_color.rgb * step(0.99993, sd) * 5.0 * clear;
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
    let lit = g.sun_color.rgb * (0.08 + 0.3 * pow(max(dot(dir, g.sun_dir.xyz), 0.0), 3.0)) + g.zenith.rgb * vec3<f32>(1.0, 0.9, 1.25) + g.horizon.rgb * 0.3;
    var shade = mix(lit, lit * mix(0.45, 0.85, storm), smoothstep(0.5, 0.95, n));
    if (g.flash.w > 0.0) {
        let fd = normalize(g.flash.xyz - g.cam_pos.xyz);
        let near = pow(max(dot(dir, fd), 0.0), 6.0);
        shade = shade + vec3<f32>(1.0, 0.7, 0.42) * g.flash.w * (0.006 + 0.5 * near) * (0.4 + n);
    }
    return mix(base, shade, c * 0.9 * (1.0 - 0.6 * storm));
}

// How much air lies between the eye and `pos`, 0..1 (pressed into layers).
fn fog_amount(pos: vec3<f32>) -> f32 {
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
    // the clear air's own blue veil: far ranges pale toward the sky
    amount = amount + 0.00006 * max(dist - 400.0, 0.0) * (1.0 - g.sun_color.w);
    // a valley inversion: a lid of cold mist lying in the low ground at
    // dawn, its top a hard line; what of the way lies under it is thick
    if (g.fx.w > 0.0) {
        let lid = g.extra.y + 160.0 + 60.0 * vnoise(pos.xz * 0.0004);
        let y0 = cam.y;
        let y1 = pos.y;
        var under = 0.0;
        if (y0 < lid && y1 < lid) {
            under = dist;
        } else if (y0 < lid || y1 < lid) {
            under = dist * (lid - min(y0, y1)) / max(abs(y1 - y0), 0.01);
        }
        amount = amount + g.fx.w * 0.0016 * under;
    }
    var f = 1.0 - exp(-max(amount, 0.0));
    // in steps past the near ground: ranges behind ranges read as
    // layered silhouettes, each a shade nearer the sky
    let layers = 6.0;
    f = mix(f, floor(f * layers + 0.5) / layers, smoothstep(0.08, 0.25, f));
    return clamp(f, 0.0, 1.0);
}

// The air's colour looking along `dir`.
fn fog_air(dir: vec3<f32>) -> vec3<f32> {
    var air = sky_color(dir, false);
    // the far air is a touch cooler than the sky behind it, except toward the sun
    let towards = pow(max(dot(dir, g.sun_dir.xyz), 0.0), 4.0);
    air = mix(air * vec3<f32>(0.9, 0.95, 1.12), air, towards);
    if (g.flash.w > 0.0) {
        // the storm's snow and cloud glow with the flash
        let fd = normalize(g.flash.xyz - g.cam_pos.xyz);
        air = air + vec3<f32>(1.0, 0.72, 0.45) * g.flash.w * 0.05 * (0.06 + pow(max(dot(dir, fd), 0.0), 6.0)) * g.sun_color.w;
    }
    return air;
}

// ---------- the cloud deck: marched through, lit toward the sun ----------

fn vnoise3(p: vec3<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    let a = mix(hash31(i), hash31(i + vec3<f32>(1.0, 0.0, 0.0)), u.x);
    let b = mix(hash31(i + vec3<f32>(0.0, 1.0, 0.0)), hash31(i + vec3<f32>(1.0, 1.0, 0.0)), u.x);
    let c = mix(hash31(i + vec3<f32>(0.0, 0.0, 1.0)), hash31(i + vec3<f32>(1.0, 0.0, 1.0)), u.x);
    let d = mix(hash31(i + vec3<f32>(0.0, 1.0, 1.0)), hash31(i + vec3<f32>(1.0, 1.0, 1.0)), u.x);
    return mix(mix(a, b, u.y), mix(c, d, u.y), u.z);
}

// The deck's density at `p` (0..1): broad heaps from a 2D cover, flat
// bases, tops that climb where the cover is thick, edges eaten by 3D noise.
fn cloud_density(p: vec3<f32>, fine: bool) -> f32 {
    let h = (p.y - g.cloud.x) / max(g.cloud.y - g.cloud.x, 1.0);
    if (h <= 0.0 || h >= 1.0) {
        return 0.0;
    }
    let q = p.xz + g.wind.xy * g.cam_pos.w * g.fx.z;
    let cov = fbm(q * 0.00026, 4);
    let thresh = mix(0.64, 0.36, g.cloud.z);
    let heap = clamp((cov - thresh) * 4.5, 0.0, 1.0);
    let top = mix(0.35, 1.0, heap);
    let profile = smoothstep(0.0, 0.06, h) * (1.0 - smoothstep(top * 0.55, top, h));
    var d = heap * profile;
    if (d <= 0.0) {
        return 0.0;
    }
    let w = vec3<f32>(q.x, p.y, q.y);
    var e = vnoise3(w * 0.004) * 0.65;
    if (fine) {
        e = e + vnoise3(w * 0.013) * 0.35;
    } else {
        e = e + 0.17;
    }
    d = d * 1.5 - (1.0 - e) * 0.55 * (0.4 + h);
    return clamp(d, 0.0, 1.0);
}

// The deck between the eye and `tmax` metres along `rd`: rgb the light it
// adds (already seen through the air), a the light it lets through.
fn cloud_march(rd: vec3<f32>, tmax: f32) -> vec4<f32> {
    if (g.cloud.w <= 0.0) {
        return vec4<f32>(0.0, 0.0, 0.0, 1.0);
    }
    let ro = g.cam_pos.xyz;
    let b = g.cloud.x;
    let top = g.cloud.y;
    var t0 = 0.0;
    var t1 = min(tmax, 45000.0);
    if (abs(rd.y) > 1e-4) {
        let ta = (b - ro.y) / rd.y;
        let tb = (top - ro.y) / rd.y;
        t0 = max(min(ta, tb), 0.0);
        t1 = min(t1, max(ta, tb));
    } else if (ro.y < b || ro.y > top) {
        return vec4<f32>(0.0, 0.0, 0.0, 1.0);
    }
    if (t1 <= t0) {
        return vec4<f32>(0.0, 0.0, 0.0, 1.0);
    }
    let steps = 30;
    let ds = (t1 - t0) / f32(steps);
    let sun = g.sun_dir.xyz;
    let mu = dot(rd, sun);
    // forward scatter: the silver lining round a cloud before the sun,
    // brighter on the beat
    let silver = (0.55 + 2.6 * pow(max(mu, 0.0), 10.0) * (1.0 + 1.5 * g.fx.x)) * (1.0 - 0.85 * g.sun_color.w);
    let sky_amb = g.zenith.rgb * vec3<f32>(1.0, 1.0, 1.15) * 1.3 + g.horizon.rgb * 0.7;
    var tr = 1.0;
    var acc = vec3<f32>(0.0);
    var tw = 0.0;
    var t = t0 + ds * hash31(floor(rd * 900.0));
    let sigma = 0.02 * g.cloud.w;
    for (var i = 0; i < steps; i = i + 1) {
        let p = ro + rd * t;
        let fade = 1.0 - smoothstep(22000.0, 45000.0, t);
        let d = cloud_density(p, t < 9000.0) * fade;
        if (d > 0.01) {
            // light marched toward the sun through the cloud
            var od = 0.0;
            for (var j = 1; j <= 4; j = j + 1) {
                od = od + cloud_density(p + sun * f32(j * j) * 45.0, false) * f32(2 * j - 1) * 45.0;
            }
            let lit = exp(-od * sigma) * (1.0 - 0.6 * exp(-od * sigma * 4.0 - d * 3.0));
            let h = clamp((p.y - b) / (top - b), 0.0, 1.0);
            // dark flat bases, bright heads
            var c = g.sun_color.rgb * lit * silver * 1.6 + sky_amb * (0.25 + 0.75 * h);
            // lightning: the deck lit from inside, a patch of it at a time
            if (g.fx.y > 0.0) {
                c = c + vec3<f32>(0.85, 0.88, 1.0) * g.fx.y * 6.0 * smoothstep(0.35, 0.8, vnoise3(p * 0.0006 + vec3<f32>(floor(g.cam_pos.w * 7.0) * 13.0)));
            }
            if (g.flash.w > 0.0) {
                c = c + vec3<f32>(1.0, 0.7, 0.42) * g.flash.w * exp(-length(p - g.flash.xyz) * 0.0015);
            }
            let a = 1.0 - exp(-d * sigma * ds);
            acc = acc + tr * a * c;
            tw = tw + tr * a * t;
            tr = tr * (1.0 - a);
            if (tr < 0.02) {
                break;
            }
        }
        t = t + ds;
    }
    if (tr >= 0.999) {
        return vec4<f32>(0.0, 0.0, 0.0, 1.0);
    }
    // seen through the air between the eye and the cloud
    let tm = tw / max(1.0 - tr, 1e-4);
    let f = fog_amount(ro + rd * tm);
    acc = mix(acc, fog_air(rd) * (1.0 - tr), f);
    return vec4<f32>(acc, tr);
}

// Aerial perspective, storm and the cloud deck between the eye and `pos`.
fn fog(col: vec3<f32>, pos: vec3<f32>) -> vec3<f32> {
    let d = pos - g.cam_pos.xyz;
    let dist = length(d);
    let dir = d / max(dist, 0.001);
    let fogged = mix(col, fog_air(dir), fog_amount(pos));
    let cl = cloud_march(dir, dist);
    return fogged * cl.a + cl.rgb;
}

// What pixel.wgsl is told of a pixel, in the picture's alpha: what kind
// of thing it is (0 sky, 1 ground, 2 open water, 3 a light of its own,
// 4 aurora) times two, plus how much air or cloud veils it (0..1).
fn tag(kind: f32, veil: f32) -> f32 {
    return kind * 2.0 + clamp(veil, 0.0, 0.98);
}

// The near cascade's depth bias: 35 cm of its 6440 m depth range. (It was 0.0006, nearly
// 4 m, so nothing nearer the ground than that, a skier included, could shade it; the
// 40 cm normal offset below keeps the ground from shading itself.)
const NEAR_BIAS: f32 = 0.35 / 6440.0;

fn shadow(pos: vec3<f32>, n: vec3<f32>) -> f32 {
    // (moved toward the sun as well as off the face: a low sun on gentle
    // ground would otherwise shade the ground with itself in blotches)
    let toward = g.sun_dir.xyz * (1.0 - abs(dot(n, g.sun_dir.xyz)));
    let p = pos + n * 0.4 + toward * 2.0;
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
    let p1 = pos + n * 6.0 + toward * 30.0;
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
    // (a low sun wraps round more: grazing light on gentle ground would
    // otherwise break into blotches once pressed to the palette)
    let diffuse = mix(ndl, wrap, mix(0.92, 0.35, smoothstep(0.04, 0.3, sun.y))) * sh;
    // (what the sun does not reach takes the cold of the open sky:
    // shadow goes blue-violet against the warm lit faces)
    let sky_amb = mix(g.horizon.rgb * vec3<f32>(0.8, 0.85, 1.1), g.zenith.rgb * vec3<f32>(0.85, 0.95, 1.3), n.y * 0.5 + 0.5) * 0.95;
    let bounce = vec3<f32>(0.9, 0.93, 1.0) * g.sun_dir.w * 0.12 * max(-n.y * 0.5 + 0.5, 0.0);
    var col = albedo * (g.sun_color.rgb * diffuse + sky_amb + bounce + flash_light(n, pos) + point_lights(n, pos));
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
    let bump = vec2<f32>(vnoise(p.xz * 0.9) - 0.5, vnoise(p.xz * 0.9 + 17.0) - 0.5) * 0.06 * detail;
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

    // the season: snow lies where the cover says, and above the snowline
    let cover = clamp(g.land.x + smoothstep(g.land.y - 120.0, g.land.y + 120.0, p.y + (sn - 0.5) * 160.0), 0.0, 1.0);
    let lying = snow * smoothstep(0.35, 0.65, cover + (sn - 0.5) * 0.3);
    // bare ground: steppe grass, dry and pale on the flat, darker earth and scrub
    let tuft = fbm(p.xz * 0.0012, 3);
    let grass = mix(vec3<f32>(0.3, 0.25, 0.12), vec3<f32>(0.16, 0.16, 0.075), tuft);
    let earth = mix(vec3<f32>(0.11, 0.085, 0.06), vec3<f32>(0.07, 0.075, 0.05), tuft);
    let bare = mix(grass, earth, g.land.w);
    let ground = mix(rock, bare, smoothstep(0.55, 0.8, n.y) * (1.0 - smoothstep(0.2, 0.6, i.mat.z)));
    var albedo = mix(ground, snow_col, lying);
    albedo = mix(albedo, mix(vec3<f32>(0.06, 0.07, 0.08), ice_col, cover), ice * (1.0 - lying * 0.7));
    // far forests: past where the trees are drawn, the stands darken the
    // ground as the trees would, seen from afar: a stipple of single dark
    // crowns, as many as the forest is thick. The forest's thickness only
    // scales it (no edge drawn on it), so the coarse far terrain can't cut
    // it into blocks.
    let far = smoothstep(600.0, 900.0, dist);
    let crowns = smoothstep(0.55, 0.75, vnoise(p.xz / 6.0));
    let canopy = clamp(i.forest * 1.3, 0.0, 1.0) * crowns * far * 0.55;
    albedo = mix(albedo, vec3<f32>(0.02, 0.045, 0.03), canopy);
    let spec = (mix(0.0, 0.2, lying) + ice * 0.9 * cover) * (1.0 - canopy);
    let rough = mix(0.9, mix(0.5, 0.75, powder), lying) * (1.0 - ice * 0.8);
    var col = light(albedo, n, p, spec, rough);
    // snow glitter: tiny facets catching the sun
    if (lying > 0.5 && dist < 0.0) {
        let cell = floor(p * 6.0);
        let sparkle = step(0.997 - 0.004 * powder, hash31(cell)) * snow * (1.0 - dist / 80.0);
        let v = normalize(g.cam_pos.xyz - p);
        let h = normalize(v + g.sun_dir.xyz);
        col = col + g.sun_color.rgb * sparkle * pow(max(dot(n, h), 0.0), 8.0) * 2.0 * shadow(p, n);
    }
    return vec4<f32>(fog(col, p), tag(1.0, fog_amount(p)));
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
    let pos = vec3<f32>(g.cam_pos.x + c.x * 140000.0, g.extra.y, g.cam_pos.z + c.y * 140000.0);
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
        let far = smoothstep(150.0, 1200.0, dist);
        let w1 = vnoise(p.xz * vec2<f32>(0.02, 0.06) + vec2<f32>(t * 0.05, t * 0.08)) - 0.5;
        let w2 = vnoise(p.xz * vec2<f32>(0.05, 0.16) - vec2<f32>(t * 0.12, t * 0.1)) - 0.5;
        let wn = normalize(vec3<f32>(w1 * 0.12 + w2 * 0.06 * (1.0 - far), 1.0, w1 * 0.1 - w2 * 0.06 * (1.0 - far)));
        let v = normalize(g.cam_pos.xyz - p);
        let r = reflect(-v, wn);
        let fres = 0.02 + 0.98 * pow(1.0 - max(dot(wn, v), 0.0), 5.0);
        var refl = sky_color(vec3<f32>(r.x, abs(r.y), r.z), true);
        refl = clouds(vec3<f32>(r.x, abs(r.y), r.z), refl);
        let water = vec3<f32>(0.004, 0.008, 0.01) * (g.sun_color.rgb + g.zenith.rgb) + refl * fres + flash_light(wn, p) * 0.02 + point_lights(vec3<f32>(0.0, 1.0, 0.0), p) * 0.05;
        col = mix(col, water, g.extra.x);
    }
    return vec4<f32>(fog(col, p), tag(select(1.0, 2.0, g.extra.x > 0.5), fog_amount(p)));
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
    let au = aurora(dir);
    var col = clouds(dir, sky_color(dir, true) + stars(dir) + au);
    // the storm closes in: white-out toward the horizon
    col = mix(col, sky_color(dir, false), g.sun_color.w * 0.7);
    let cl = cloud_march(dir, 1e9);
    col = col * cl.a + cl.rgb;
    let kind = select(0.0, 4.0, dot(au, vec3<f32>(1.0)) * cl.a > 0.004);
    return vec4<f32>(col, tag(kind, 1.0 - cl.a));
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
    let albedo = mix(i.color, vec3<f32>(0.9, 0.93, 0.98), s * clamp(g.land.x + smoothstep(g.land.y - 100.0, g.land.y + 100.0, i.pos.y), 0.0, 1.0));
    let col = light(albedo, n, i.pos, s * 0.2, 0.7);
    return vec4<f32>(fog(col, i.pos), tag(1.0, fog_amount(i.pos)));
}

// ---------- props: buildings, vehicles, aircraft, ships, people ----------

struct PropOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) pos: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) color: vec3<f32>,
    @location(3) glow: f32,
};

@vertex
fn vs_prop(
    @location(0) vpos: vec3<f32>, @location(1) vnormal: vec3<f32>, @location(2) vcolor: vec3<f32>, @location(3) vglow: f32,
    @location(4) m0: vec4<f32>, @location(5) m1: vec4<f32>, @location(6) m2: vec4<f32>, @location(7) m3: vec4<f32>,
    @location(8) tint: vec4<f32>,
) -> PropOut {
    let model = mat4x4<f32>(m0, m1, m2, m3);
    let wp = (model * vec4<f32>(vpos, 1.0)).xyz;
    var o: PropOut;
    o.clip = g.view_proj * vec4<f32>(wp, 1.0);
    o.pos = wp;
    o.normal = (model * vec4<f32>(vnormal, 0.0)).xyz;
    o.color = vcolor * tint.rgb;
    o.glow = vglow * tint.w;
    return o;
}

@fragment
fn fs_prop(i: PropOut) -> @location(0) vec4<f32> {
    var n = normalize(i.normal);
    if (dot(n, g.cam_pos.xyz - i.pos) < 0.0) {
        n = -n;
    }
    // snow on what faces up, as the season has it
    let cover = clamp(g.land.x + smoothstep(g.land.y - 100.0, g.land.y + 100.0, i.pos.y), 0.0, 1.0);
    let s = smoothstep(0.55, 0.9, n.y) * cover * 0.85;
    let albedo = mix(i.color, vec3<f32>(0.82, 0.85, 0.9), s);
    var col = light(albedo, n, i.pos, 0.05, 0.8);
    // faces turned edge-on to the eye go dark: an ink line round the
    // silhouette, so a tank or a man reads against the ground at low resolution
    let v = normalize(g.cam_pos.xyz - i.pos);
    col = col * mix(1.0, 0.45, smoothstep(0.72, 0.92, 1.0 - abs(dot(n, v))));
    if (i.glow > 0.0) {
        // a light of its own burns through the haze more than lit things
        let own = i.color * i.glow;
        return vec4<f32>(mix(fog(col + own, i.pos), col + own, 0.35), tag(3.0, 0.0));
    }
    return vec4<f32>(fog(col, i.pos), tag(1.0, fog_amount(i.pos)));
}

// ---------- searchlight beams: light in the air, added ----------

struct BeamOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) across: f32,
    @location(1) along: f32,
    @location(2) color: vec3<f32>,
    @location(3) pos: vec3<f32>,
};

@vertex
fn vs_beam(@builtin(vertex_index) vi: u32, @location(0) a: vec4<f32>, @location(1) b: vec4<f32>, @location(2) color: vec4<f32>) -> BeamOut {
    let corners = array<vec2<f32>, 6>(
        vec2<f32>(-1.0, 0.0), vec2<f32>(1.0, 0.0), vec2<f32>(-1.0, 1.0),
        vec2<f32>(1.0, 0.0), vec2<f32>(1.0, 1.0), vec2<f32>(-1.0, 1.0));
    let c = corners[vi];
    let p = mix(a.xyz, b.xyz, c.y);
    let axis = normalize(b.xyz - a.xyz);
    let side = normalize(cross(axis, normalize(p - g.cam_pos.xyz)));
    let wp = p + side * c.x * mix(a.w, b.w, c.y);
    var o: BeamOut;
    o.clip = g.view_proj * vec4<f32>(wp, 1.0);
    o.across = c.x;
    o.along = c.y;
    o.color = color.rgb;
    o.pos = wp;
    return o;
}

@fragment
fn fs_beam(i: BeamOut) -> @location(0) vec4<f32> {
    let core = 1.0 - abs(i.across);
    let k = core * pow(1.0 - i.along, 1.6);
    let d = length(i.pos - g.cam_pos.xyz);
    let seen = exp(-d * g.horizon.w * 0.5);
    return vec4<f32>(i.color * k * seen, 0.0);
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
    // a hard disc, a little lumpy: smoke and dust as pixel art, not a blur
    let lump = 0.85 + 0.15 * sin(atan2(i.uv.y, i.uv.x) * 5.0 + i.pos.x);
    let a = step(r, lump) * i.color.a * (1.0 - 0.35 * step(0.6 * lump, r));
    if (a < 0.003) {
        discard;
    }
    let amb = mix(g.horizon.rgb, g.zenith.rgb, 0.4) * 1.1 + g.sun_color.rgb * 0.55 + flash_light(normalize(g.cam_pos.xyz - i.pos), i.pos) * 0.8 + point_lights(vec3<f32>(0.0, -1.0, 0.0), i.pos) * 1.0;
    var col = fog(i.color.rgb * amb, i.pos);
    if (max(max(i.color.r, i.color.g), i.color.b) > 1.0) {
        // a light of its own (beacon fires): burns through the haze
        col = mix(i.color.rgb, fog(i.color.rgb, i.pos), 0.45);
    }
    return vec4<f32>(col * a, a);
}

// ---------- falling snow, all on the GPU ----------

@fragment
fn fs_flake(i: PartOut) -> @location(0) vec4<f32> {
    let a = i.color.a;
    if (a < 0.01) {
        discard;
    }
    let amb = mix(g.horizon.rgb, g.zenith.rgb, 0.5) * 2.2 + g.sun_color.rgb * 0.5;
    // near flakes stand out white, far ones are already half the air
    let d = length(i.pos - g.cam_pos.xyz);
    let air = sky_color(normalize(i.pos - g.cam_pos.xyz), false);
    let c = mix(amb * 1.15, mix(amb, air, 0.6), smoothstep(4.0, 22.0, d));
    return vec4<f32>(fog(c, i.pos) * a, a);
}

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
    // flakes a small-picture pixel or two across wherever they are: their
    // size grows with distance; a few near ones a little bigger
    let d0 = length(p - g.cam_pos.xyz);
    let big = step(0.9, hash21(vec2<f32>(fi, 9.1))) * (1.0 - smoothstep(4.0, 10.0, d0));
    let size = d0 * 0.0012 * (1.0 + seed.x * 0.5 + big * 1.2);
    let stretch = 1.0 + min(length(g.wind.xy) * 0.04, 0.5);
    let side = normalize(cross(vel, normalize(p - g.cam_pos.xyz)));
    let wp = p + side * c.x * size + vel * c.y * size * stretch;
    var o: PartOut;
    o.clip = g.view_proj * vec4<f32>(wp, 1.0);
    o.uv = c;
    let d = length(p - g.cam_pos.xyz);
    o.color = vec4<f32>(1.0, 1.0, 1.0, 0.85 * smoothstep(box * 0.5, box * 0.2, d) * smoothstep(1.0, 2.5, d));
    o.pos = p;
    return o;
}
