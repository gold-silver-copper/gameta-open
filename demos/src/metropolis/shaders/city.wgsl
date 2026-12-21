// The city: buildings with windows that light up as the sun goes, the
// ground (water, parks, plazas), streets and railways, trees, everything
// that moves, the night's lights, and the data views over all of it.

import package::engine::math::{TAU, sat};
import package::engine::hash::{hash11, hash13};
import package::engine::view::eng;
import package::common::{V, O, FOut, fullscreen, lin, mask_tex, refl_tex, vnoise, fbm2, turbo, shadow_at, unpack_colour};
import package::sky::{sun_colour, sky_base, sky_full, ambient, fog, expose};

fn mirror_clip(wpos: vec3<f32>) {
    if (V.fx.y > 0.5 && wpos.y < -0.3) { discard; }
}

fn sun_light(n: vec3<f32>, sh: f32) -> vec3<f32> {
    return sun_colour() * max(dot(n, V.sun.xyz), 0.0) * sh;
}

// ---------------------------------------------------------------- buildings

struct CIn {
    @location(0) pos: vec4<f32>,
    @location(1) normal: vec4<f32>,
    @location(2) uv: vec4<f32>,
    @location(3) extra: vec4<f32>,
};

struct COut {
    @builtin(position) clip: vec4<f32>,
    @location(0) wpos: vec3<f32>,
    @location(1) n: vec3<f32>,
    @location(2) uv: vec4<f32>,
    @location(3) @interpolate(flat) ks: vec2<f32>,
    @location(4) @interpolate(flat) extra: vec4<f32>,
};

@vertex
fn vs_city(v: CIn) -> COut {
    var p = v.pos.xyz;
    var uv = v.uv;
    // The logo's towers rise out of the ground one after another.
    if (v.pos.w > 4.5) {
        let r = sat(V.fx.x * 1.6 - v.normal.w * 0.6);
        let e = r * r * (3.0 - 2.0 * r);
        p.y = p.y * e;
        uv.y = uv.y * e;
        uv.z = uv.z * e;
    }
    var o: COut;
    o.clip = eng.view_proj * vec4<f32>(p, 1.0);
    o.wpos = p;
    o.n = v.normal.xyz;
    o.uv = uv;
    o.ks = vec2<f32>(v.pos.w, v.normal.w);
    o.extra = v.extra;
    return o;
}

// The iron lattice: diagonal bracing and horizontal girders; 1 = iron.
fn lattice_cell(y: f32) -> f32 { return 7.0 * exp(-y / 400.0); }

// `w`: the pattern's screen-space footprint (fwidth, taken in uniform control flow).
fn lattice(uv: vec2<f32>, w: f32) -> f32 {
    let cell = lattice_cell(uv.y);
    let a = abs(fract((uv.x + uv.y) / cell) - 0.5);
    let b = abs(fract((uv.x - uv.y) / cell) - 0.5);
    let hz = abs(fract(uv.y / cell) - 0.5);
    let d = min(min(a, b), hz * 1.5);
    let iron = 1.0 - smoothstep(0.07, 0.07 + w * 1.5 + 0.02, d);
    // Far away the lattice reads as a gauze.
    return mix(iron, 0.55, smoothstep(0.15, 0.5, w));
}

@fragment
fn fs_city_shadow(in: COut) {
    let cell = lattice_cell(in.uv.y);
    let w = fwidth(in.uv.x / cell) + fwidth(in.uv.y / cell);
    if (in.ks.x > 3.5 && in.ks.x < 4.5 && lattice(in.uv.xy, w) < 0.5) { discard; }
}

@fragment
fn fs_shadow() {}

// The depth pre-pass: the same holes as the lattice, the same mirror cut.
@fragment
fn fs_city_pre(in: COut) -> @location(0) vec4<f32> {
    let cell = lattice_cell(in.uv.y);
    let w = fwidth(in.uv.x / cell) + fwidth(in.uv.y / cell);
    if (in.ks.x > 3.5 && in.ks.x < 4.5 && lattice(in.uv.xy, w) < 0.5) { discard; }
    mirror_clip(in.wpos);
    return vec4<f32>(0.0);
}



// A window in its cell, edges softened by the cell's screen footprint `fw`.
fn window_pane(f: vec2<f32>, fw: f32) -> f32 {
    let e = max(fw, 0.02);
    let x = smoothstep(0.14 - e, 0.14 + e, f.x) * (1.0 - smoothstep(0.86 - e, 0.86 + e, f.x));
    let y = smoothstep(0.2 - e, 0.2 + e, f.y) * (1.0 - smoothstep(0.8 - e, 0.8 + e, f.y));
    return x * y;
}

@fragment
fn fs_city(in: COut) -> @location(0) vec4<f32> {
    // Screen-space footprints first, in uniform control flow.
    let cell = lattice_cell(in.uv.y);
    let lat_w = fwidth(in.uv.x / cell) + fwidth(in.uv.y / cell);
    let tower = in.uv.z > 90.0;
    let bay = V.wall.w * select(1.0, 0.75, tower);
    let fl = (in.uv.y - in.extra.w) / in.uv.w;
    let cu = in.uv.x / bay;
    let fw = max(fwidth(cu), fwidth(fl));
    mirror_clip(in.wpos);
    let t = eng.clock.x;
    let kind = in.ks.x;
    let seed = in.ks.y;
    let n = normalize(in.n);
    let vdir = normalize(eng.eye.xyz - in.wpos);
    let night = V.sky.x;
    let sh = shadow_at(in.wpos, n);
    let h = in.uv.z;
    var alpha = 1.0;
    var col = vec3<f32>(0.0);
    var emit = vec3<f32>(0.0);

    if (kind > 4.5) {
        // Chrome: the sky mirrored, the sun's highlight, a cool rim.
        let r = reflect(-vdir, n);
        let fres = 0.6 + 0.4 * pow(1.0 - sat(dot(n, vdir)), 4.0);
        var env = sky_full(r);
        if (r.y < 0.0) {
            // The mirror floor: dark, with the horizon's glow at grazing angles.
            env = mix(sky_base(vec3<f32>(r.x, 0.02, r.z)) * 0.6, vec3<f32>(0.004, 0.005, 0.008), sat(-r.y * 5.0));
        }
        col = env * fres * vec3<f32>(0.95, 0.97, 1.05) * 1.3;
        col = col + sun_colour() * pow(sat(dot(r, V.sun.xyz)), 120.0) * 30.0 * sh;
        col = col + vec3<f32>(0.3, 0.6, 1.4) * pow(1.0 - sat(dot(n, vdir)), 3.0) * (0.4 + V.city.y * 1.2);
        // A light runs along the top edges on the beat.
        let top = smoothstep(h - 0.6, h, in.uv.y) * step(0.5, n.y + 1.0);
        col = col + vec3<f32>(0.4, 0.8, 1.6) * top * V.city.y * 3.0;
        return expose(fog(col, in.wpos));
    }
    if (kind > 3.5) {
        // Wrought iron, painted bronze; at night lit gold from within.
        alpha = lattice(in.uv.xy, lat_w);
        if (alpha < 0.02) { discard; }
        let iron = vec3<f32>(0.13, 0.085, 0.055);
        col = iron * (sun_light(n, sh) + ambient(n)) + iron * sun_colour() * 0.15;
        emit = vec3<f32>(1.6, 0.9, 0.35) * night * 0.9;
        // The sparkle: on the hour after dark, for five minutes.
        let sparkle = step(0.97, hash13(floor(in.wpos * 0.5) + floor(t * 12.0))) * V.lamp.w;
        emit = emit + vec3<f32>(3.0, 3.0, 3.2) * sparkle * 6.0;
        return vec4<f32>((fog(col + emit, in.wpos)) * V.sky.w, alpha);
    }

    // Walls and roofs.
    let tagged = in.extra.x >= 0.0;
    var albedo = select(select(V.wall.rgb, V.roof.rgb, kind > 0.5), unpack_colour(in.extra.x), tagged);
    let jitter = vec3<f32>(hash11(seed * 91.0), hash11(seed * 37.0), hash11(seed * 13.0)) - 0.5;
    albedo = albedo * (0.72 + 0.55 * seed) * (1.0 + jitter * 0.18);
    if (kind < 0.5) {
        let near = 1.0 - smoothstep(0.3, 0.8, fw);
        let fi = floor(fl);
        let ci = floor(cu);
        let r = hash13(vec3<f32>(fi, ci, seed * 977.0));
        let pane = mix(select(0.55, 0.85, tower), window_pane(fract(vec2<f32>(cu, fl)), fw), near);
        let below_top = step(in.uv.y, h - 1.2);
        let glass = pane * below_top * step(0.7, fl);
        // Glass shows the sky; towers are curtain walls of it.
        let r_dir = reflect(-vdir, n);
        let fres = 0.04 + 0.96 * pow(1.0 - sat(dot(n, vdir)), 5.0);
        let env = sky_base(r_dir) * select(0.35, 0.8, tower) + sun_colour() * pow(sat(dot(r_dir, V.sun.xyz)), 200.0) * 25.0 * sh;
        let inside = vec3<f32>(0.02, 0.022, 0.026);
        let wall_lit = albedo * (sun_light(n, sh) + ambient(n));
        let glass_c = inside * ambient(n) + env * mix(fres, 0.6, select(0.0, 0.5, tower));
        col = mix(wall_lit, glass_c, glass);
        // Lights come on as the sun goes: each window has its own moment.
        let dark = sat((night - 0.12) / 0.88);
        let on = step(r, dark * (0.14 + 0.3 * seed)) * step(0.06, hash13(vec3<f32>(fi, ci, floor(t * 0.05 + r * 9.0))));
        let warm = mix(vec3<f32>(1.0, 0.66, 0.36), vec3<f32>(0.72, 0.85, 1.0), step(0.72, hash13(vec3<f32>(ci, fi, 3.0 + seed))));
        let avg = dark * (0.14 + 0.3 * seed) * 0.5;
        let lit = mix(avg * select(0.55, 0.85, tower), on * window_pane(fract(vec2<f32>(cu, fl)), fw), near) * below_top * step(0.7, fl);
        emit = warm * lit * (0.5 + 0.9 * r);
        // Shopfronts glow along the street.
        let shop = (1.0 - smoothstep(0.2, 0.95, fl)) * step(0.15, fract(cu * 0.5)) * night;
        emit = emit + vec3<f32>(1.0, 0.75, 0.45) * shop * 0.7 * step(in.extra.w, 0.5);
        // The street lights' glow up the facades.
        emit = emit + V.lamp.rgb * 0.05 * night * exp(-in.uv.y / 12.0) * albedo * 4.0;
        // Crowns: the tallest towers are lit at the top.
        if (h > 230.0 && in.uv.y > h - 18.0) {
            let hue = mix(vec3<f32>(0.9, 0.85, 0.7), vec3<f32>(0.4, 0.7, 1.3), step(0.5, seed));
            emit = emit + hue * night * (0.35 + V.city.y * 0.6);
        }
        // Contact shadow at the foot of the walls.
        col = col * (0.55 + 0.45 * smoothstep(0.0, 5.0, in.uv.y - in.extra.w));
    } else {
        let gr = fbm2(in.uv.xy * 0.25, 2);
        albedo = albedo * (0.8 + 0.4 * gr);
        col = albedo * (sun_light(n, sh) + ambient(n));
        if (h > 150.0) {
            let blink = step(0.55, fract(t * 0.75 + seed * 5.0));
            let dots = 1.0 - smoothstep(0.8, 1.6, length(fract(in.uv.xy / 22.0) - 0.5) * 22.0);
            emit = vec3<f32>(3.0, 0.08, 0.04) * blink * night * dots * 2.0;
        }
    }

    // Data views.
    let mode = V.data.x;
    let dm = V.data.y;
    if (mode == 1.0 && dm > 0.0) {
        let k = sat(log2(1.0 + in.uv.z / 8.0) / log2(1.0 + 480.0 / 8.0));
        var hc = turbo(k) * 0.9;
        let flags = in.extra.z;
        if (flags > 3.0) {
            // No height mapped: hatched grey.
            let hatch = step(0.5, fract((in.wpos.x + in.wpos.y + in.wpos.z) * 0.15));
            hc = vec3<f32>(0.12 + 0.08 * hatch);
        }
        let shade = sat(dot(n, V.sun.xyz)) * 0.5 * sh + 0.35 + 0.15 * n.y;
        col = mix(col, hc * shade, dm);
        emit = mix(emit, hc * 0.25 + emit * 0.2, dm);
    } else if (mode == 2.0 && dm > 0.0) {
        col = mix(col, col * 0.25 + vec3<f32>(0.004, 0.005, 0.008), dm);
        emit = emit * (1.0 - 0.8 * dm);
    } else if (mode == 3.0 && dm > 0.0) {
        let rim = pow(1.0 - abs(dot(n, vdir)), 2.0);
        let edge = smoothstep(h - 1.0, h, in.uv.y) + rim;
        col = mix(col, vec3<f32>(0.003, 0.006, 0.012) + vec3<f32>(0.1, 0.35, 0.8) * edge * 0.5, dm);
        emit = emit * (1.0 - 0.85 * dm);
    }
    return expose(fog(col + emit, in.wpos));
}

// ---------------------------------------------------------------- ground

struct GOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) wpos: vec3<f32>,
};

@vertex
fn vs_ground(@builtin(vertex_index) vi: u32) -> GOut {
    var corners = array<vec2<f32>, 6>(
        vec2<f32>(-1.0, -1.0), vec2<f32>(1.0, -1.0), vec2<f32>(1.0, 1.0),
        vec2<f32>(-1.0, -1.0), vec2<f32>(1.0, 1.0), vec2<f32>(-1.0, 1.0));
    let c = corners[vi] * 40000.0;
    var o: GOut;
    o.wpos = vec3<f32>(c.x, 0.0, c.y);
    o.clip = eng.view_proj * vec4<f32>(o.wpos, 1.0);
    return o;
}

fn mask_at(p: vec2<f32>) -> vec4<f32> {
    let half = V.city.x;
    let uv = (p + half) / (2.0 * half);
    if (uv.x < 0.0 || uv.y < 0.0 || uv.x > 1.0 || uv.y > 1.0) { return vec4<f32>(0.0); }
    return textureSampleLevel(mask_tex, lin, uv, 0.0);
}

// The mirrored city at this pixel, wobbled by `wob`.
fn reflection(clip: vec4<f32>, wob: vec2<f32>) -> vec3<f32> {
    let dims = vec2<f32>(textureDimensions(refl_tex));
    let uv = clip.xy / (dims * 2.0) + wob;
    return textureSampleLevel(refl_tex, lin, uv, 0.0).rgb / max(V.sky.w, 1e-3);
}

fn wet_surface(base: vec3<f32>, clip: vec4<f32>, wpos: vec3<f32>, wet: f32, rough: f32) -> vec3<f32> {
    if (wet <= 0.0) { return base; }
    let vdir = normalize(eng.eye.xyz - wpos);
    let fres = 0.03 + 0.97 * pow(1.0 - sat(vdir.y), 5.0);
    let wob = (vec2<f32>(vnoise(wpos.xz * 0.7 + eng.clock.x * 0.3), vnoise(wpos.zx * 0.7 - eng.clock.x * 0.2)) - 0.5) * rough * 0.02;
    var r = reflection(clip, wob);
    if (rough > 0.3) {
        r = (r + reflection(clip, wob + vec2<f32>(0.004, 0.0)) + reflection(clip, wob - vec2<f32>(0.0, 0.004))) / 3.0;
    }
    return mix(base, r, sat(fres * wet));
}

@fragment
fn fs_ground(in: GOut) -> @location(0) vec4<f32> {
    let p = in.wpos.xz;
    let m = mask_at(p);
    let n = vec3<f32>(0.0, 1.0, 0.0);
    let sh = shadow_at(in.wpos, n);
    let light = sun_light(n, sh) + ambient(n);
    let gr = fbm2(p * 0.08, 3);
    // Pavement, then parks, plazas and water over it.
    var albedo = vec3<f32>(0.11, 0.105, 0.10) * (0.8 + 0.4 * gr);
    let grass = vec3<f32>(0.05, 0.10, 0.03) * (0.7 + 0.6 * fbm2(p * 0.3, 3));
    albedo = mix(albedo, grass, m.g);
    albedo = mix(albedo, vec3<f32>(0.24, 0.22, 0.19) * (0.85 + 0.3 * gr), m.b * 0.8);
    // Beyond the mapped square the ground goes on, plainer.
    let half = V.city.x;
    let outside = smoothstep(half * 0.98, half * 1.05, max(abs(p.x), abs(p.y)));
    // Over another world (a globe under the city) the ground ends with the map.
    if (V.misc.y > 0.5 && outside > 0.5) { discard; }
    albedo = mix(albedo, vec3<f32>(0.07, 0.07, 0.065) * (0.8 + 0.4 * gr), outside);
    let ao = 1.0 - m.a * 0.55;
    var col = albedo * light * ao;
    // Night: the city's own light on the ground.
    col = col + albedo * V.lamp.rgb * 0.03 * V.sky.x * (1.0 - m.g * 0.7) * (1.0 - outside);
    col = wet_surface(col, in.clip, in.wpos, V.sky.z * (1.0 - m.g), 0.6);
    // Water.
    if (m.r > 0.02) {
        let wv = vec2<f32>(fbm2(p * 0.05 + eng.clock.x * 0.05, 3), fbm2(p.yx * 0.05 - eng.clock.x * 0.04, 3)) - 0.5;
        let wn = normalize(vec3<f32>(wv.x * 0.25, 1.0, wv.y * 0.25));
        let vdir = normalize(eng.eye.xyz - in.wpos);
        let fres = 0.02 + 0.98 * pow(1.0 - sat(dot(wn, vdir)), 5.0);
        let deep = vec3<f32>(0.01, 0.025, 0.03) * light;
        var r = reflection(in.clip, wv * 0.03);
        let rd = reflect(-vdir, wn);
        r = r + sun_colour() * pow(sat(dot(rd, V.sun.xyz)), 300.0) * 40.0 * sh;
        let water = mix(deep, r, sat(fres + 0.25));
        col = mix(col, water, smoothstep(0.02, 0.6, m.r));
    }
    let mode = V.data.x;
    if (mode >= 1.0 && V.data.y > 0.0) {
        col = mix(col, col * 0.3 + vec3<f32>(0.002, 0.003, 0.006), V.data.y);
    }
    return expose(fog(col, in.wpos));
}

// ---------------------------------------------------------------- streets and railways

struct RIn {
    @location(0) pos: vec4<f32>,
    @location(1) info: vec4<f32>,
};

struct ROut {
    @builtin(position) clip: vec4<f32>,
    @location(0) wpos: vec3<f32>,
    @location(1) dist: f32,
    @location(2) lat: f32,
    @location(3) minutes: f32,
    @location(4) @interpolate(flat) info: vec2<f32>,
};

@vertex
fn vs_road(v: RIn) -> ROut {
    var o: ROut;
    o.clip = eng.view_proj * vec4<f32>(v.pos.xyz, 1.0);
    o.wpos = v.pos.xyz;
    o.dist = v.pos.w;
    o.lat = v.info.w;
    o.minutes = v.info.z;
    o.info = v.info.xy;
    return o;
}

fn iso_colour(m: f32) -> vec3<f32> {
    let a = vec3<f32>(0.1, 1.0, 1.6);
    let b = vec3<f32>(0.4, 1.6, 0.3);
    let c = vec3<f32>(1.8, 0.9, 0.1);
    let d = vec3<f32>(1.6, 0.15, 0.9);
    return select(select(select(d, c, m < 15.0), b, m < 10.0), a, m < 5.0);
}

@fragment
fn fs_road(in: ROut) -> @location(0) vec4<f32> {
    if (in.wpos.y < -1.0) { discard; }
    let cls = in.info.x;
    let seed = in.info.y;
    let n = vec3<f32>(0.0, 1.0, 0.0);
    let sh = shadow_at(in.wpos, n);
    let light = sun_light(n, sh) + ambient(n);
    let a = abs(in.lat);
    let gr = vnoise(in.wpos.xz * 0.9) * 0.5 + vnoise(in.wpos.xz * 0.11) * 0.5;
    var albedo = vec3<f32>(0.045, 0.045, 0.05) * (0.8 + 0.4 * gr);
    var rough = 0.5;
    if (cls < 4.5) {
        // Lane markings: a dashed centre line and solid edges.
        let dash = step(0.5, fract(in.dist / 9.0));
        let centre = (1.0 - smoothstep(0.015, 0.035, a)) * select(dash, 1.0, cls >= 3.0);
        let edge = (1.0 - smoothstep(0.012, 0.03, abs(a - 0.9))) * step(1.5, cls);
        let paint = select(vec3<f32>(0.6, 0.6, 0.58), vec3<f32>(0.6, 0.45, 0.08), cls >= 3.0 && V.fx.z == 2.0);
        albedo = mix(albedo, paint, (centre + edge) * 0.8 * step(0.5, cls));
    } else if (cls < 5.5) {
        albedo = vec3<f32>(0.19, 0.18, 0.165) * (0.85 + 0.3 * gr);
        rough = 0.8;
    } else {
        // Ballast and two steel rails (tram rails sit in the street).
        let ballast = select(vec3<f32>(0.11, 0.10, 0.09) * (0.6 + 0.8 * vnoise(in.wpos.xz * 4.0)), albedo, cls > 6.5);
        let rail = 1.0 - smoothstep(0.03, 0.06, abs(a - 0.42));
        let sleeper = step(0.6, fract(in.dist / 0.65)) * (1.0 - step(0.75, a)) * step(cls, 6.5);
        albedo = mix(mix(ballast, vec3<f32>(0.09, 0.07, 0.05), sleeper * 0.7), vec3<f32>(0.5, 0.5, 0.52), rail);
        rough = 0.9;
    }
    var col = albedo * light;
    col = col + albedo * V.lamp.rgb * 0.04 * V.sky.x;
    col = wet_surface(col, in.clip, in.wpos, V.sky.z * 0.8 + 0.12 * V.sky.x, rough);
    let mode = V.data.x;
    let dm = V.data.y;
    if (mode == 2.0 && dm > 0.0) {
        let m = in.minutes;
        let shown = V.data.z;
        var c = col * (1.0 - 0.8 * dm);
        if (m < shown) {
            let band = iso_colour(m);
            let front = exp(-abs(shown - m) * 3.0) * 4.0;
            let contour = (1.0 - smoothstep(0.0, 0.15, abs(fract(m / 5.0 + 0.5) - 0.5) * 5.0)) * 2.0;
            c = c + band * (0.35 + front + contour) * dm;
        }
        col = c;
    } else if (mode >= 1.0 && dm > 0.0) {
        col = mix(col, col * 0.25, dm);
    }
    return expose(fog(col, in.wpos));
}

// Underground railways and roads seen through the ground (x-ray).
@fragment
fn fs_xray(in: ROut) -> @location(0) vec4<f32> {
    let cls = in.info.x;
    let under = in.wpos.y < -1.0;
    if (!under && cls < 5.5) { discard; }
    let a = abs(in.lat);
    let line_ = 1.0 - smoothstep(0.2, 1.0, a);
    var c = select(vec3<f32>(0.15, 0.5, 1.4), vec3<f32>(1.6, 0.5, 0.2), cls >= 5.5);
    c = c * select(0.4, 1.0, under);
    let pulse = 0.6 + 0.4 * sin(in.dist * 0.05 - eng.clock.x * 4.0);
    let d = length(in.wpos - eng.eye.xyz);
    return vec4<f32>(c * line_ * pulse * V.data.y * exp(-d * 0.0002) * V.sky.w, 0.0);
}

// ---------------------------------------------------------------- trees

struct IIn {
    @location(0) pos: vec4<f32>,
    @location(1) size: vec4<f32>,
    @location(2) colour: vec4<f32>,
};

struct TOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) wpos: vec3<f32>,
    @location(1) n: vec3<f32>,
    @location(2) @interpolate(flat) colour: vec4<f32>,
    @location(3) trunk: f32,
};

fn ico_vertex(i: u32) -> vec3<f32> {
    let p = 0.8506508;
    let q = 0.5257311;
    var v = array<vec3<f32>, 12>(
        vec3<f32>(-q, p, 0.0), vec3<f32>(q, p, 0.0), vec3<f32>(-q, -p, 0.0), vec3<f32>(q, -p, 0.0),
        vec3<f32>(0.0, -q, p), vec3<f32>(0.0, q, p), vec3<f32>(0.0, -q, -p), vec3<f32>(0.0, q, -p),
        vec3<f32>(p, 0.0, -q), vec3<f32>(p, 0.0, q), vec3<f32>(-p, 0.0, -q), vec3<f32>(-p, 0.0, q));
    var f = array<u32, 60>(
        0u, 11u, 5u, 0u, 5u, 1u, 0u, 1u, 7u, 0u, 7u, 10u, 0u, 10u, 11u,
        1u, 5u, 9u, 5u, 11u, 4u, 11u, 10u, 2u, 10u, 7u, 6u, 7u, 1u, 8u,
        3u, 9u, 4u, 3u, 4u, 2u, 3u, 2u, 6u, 3u, 6u, 8u, 3u, 8u, 9u,
        4u, 9u, 5u, 2u, 4u, 11u, 6u, 2u, 10u, 8u, 6u, 7u, 9u, 8u, 1u);
    return v[f[i]];
}

@vertex
fn vs_tree(@builtin(vertex_index) vi: u32, inst: IIn) -> TOut {
    let r = inst.size.x;
    let h = inst.size.z;
    let a = inst.pos.w;
    var local: vec3<f32>;
    var nrm: vec3<f32>;
    var trunk = 0.0;
    if (vi < 60u) {
        let v = ico_vertex(vi);
        let wob = 0.85 + 0.3 * hash11(f32(vi % 12u) + inst.pos.w * 7.0);
        local = vec3<f32>(v.x * r, v.y * r * 0.9, v.z * r) * wob + vec3<f32>(0.0, h - r * 0.95, 0.0);
        nrm = v;
    } else {
        // A three-sided trunk.
        let k = vi - 60u;
        let face = f32(k / 6u);
        var c = array<vec2<f32>, 6>(
            vec2<f32>(0.0, 0.0), vec2<f32>(1.0, 0.0), vec2<f32>(1.0, 1.0),
            vec2<f32>(0.0, 0.0), vec2<f32>(1.0, 1.0), vec2<f32>(0.0, 1.0));
        let cc = c[k % 6u];
        let ang = (face + cc.x) * TAU / 3.0;
        let tr = 0.08 * h * 0.25 + 0.12;
        local = vec3<f32>(cos(ang) * tr, cc.y * (h - r * 1.2), sin(ang) * tr);
        nrm = vec3<f32>(cos(ang), 0.0, sin(ang));
        trunk = 1.0;
    }
    let ca = cos(a);
    let sa = sin(a);
    let rl = vec3<f32>(local.x * ca - local.z * sa, local.y, local.x * sa + local.z * ca);
    let rn = vec3<f32>(nrm.x * ca - nrm.z * sa, nrm.y, nrm.x * sa + nrm.z * ca);
    var o: TOut;
    o.wpos = inst.pos.xyz + rl;
    o.clip = eng.view_proj * vec4<f32>(o.wpos, 1.0);
    o.n = rn;
    o.colour = inst.colour;
    o.trunk = trunk;
    return o;
}

@fragment
fn fs_tree(in: TOut) -> @location(0) vec4<f32> {
    mirror_clip(in.wpos);
    let n = normalize(in.n);
    let sh = shadow_at(in.wpos, n);
    let leaf = in.colour.rgb * (0.75 + 0.5 * vnoise(in.wpos.xz * 1.7 + in.wpos.y));
    let albedo = select(leaf, vec3<f32>(0.06, 0.045, 0.035), in.trunk > 0.5);
    let wrap = sat(dot(n, V.sun.xyz) * 0.6 + 0.4);
    var col = albedo * (sun_colour() * wrap * sh + ambient(n) * 0.8);
    col = col + albedo * V.lamp.rgb * 0.08 * V.sky.x * exp(-in.wpos.y / 8.0);
    return expose(fog(col, in.wpos));
}

// ---------------------------------------------------------------- things that move

struct AOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) wpos: vec3<f32>,
    @location(1) n: vec3<f32>,
    @location(2) local: vec3<f32>,
    @location(3) @interpolate(flat) colour: vec4<f32>,
    @location(4) @interpolate(flat) kind: vec2<f32>,
};

fn cube_corner(i: u32) -> vec3<f32> {
    // 6 faces x 2 triangles; corners in -0.5..0.5.
    let face = i / 6u;
    var q = array<vec2<f32>, 6>(
        vec2<f32>(-0.5, -0.5), vec2<f32>(0.5, -0.5), vec2<f32>(0.5, 0.5),
        vec2<f32>(-0.5, -0.5), vec2<f32>(0.5, 0.5), vec2<f32>(-0.5, 0.5));
    let c = q[i % 6u];
    switch (face) {
        case 0u: { return vec3<f32>(0.5, c.x, c.y); }
        case 1u: { return vec3<f32>(-0.5, c.y, c.x); }
        case 2u: { return vec3<f32>(c.y, 0.5, c.x); }
        case 3u: { return vec3<f32>(c.x, -0.5, c.y); }
        case 4u: { return vec3<f32>(c.x, c.y, 0.5); }
        default: { return vec3<f32>(c.y, c.x, -0.5); }
    }
}

fn cube_normal(i: u32) -> vec3<f32> {
    switch (i / 6u) {
        case 0u: { return vec3<f32>(1.0, 0.0, 0.0); }
        case 1u: { return vec3<f32>(-1.0, 0.0, 0.0); }
        case 2u: { return vec3<f32>(0.0, 1.0, 0.0); }
        case 3u: { return vec3<f32>(0.0, -1.0, 0.0); }
        case 4u: { return vec3<f32>(0.0, 0.0, 1.0); }
        default: { return vec3<f32>(0.0, 0.0, -1.0); }
    }
}

@vertex
fn vs_agent(@builtin(vertex_index) vi: u32, inst: IIn) -> AOut {
    let kind = inst.size.w;
    let box_i = vi / 36u;
    let c = cube_corner(vi % 36u);
    var nrm = cube_normal(vi % 36u);
    let len = inst.size.x;
    let wid = inst.size.y;
    let hgt = inst.size.z;
    // Box centre and size in the vehicle's frame (x forward, y up, z right).
    var centre = vec3<f32>(0.0, hgt * 0.5, 0.0);
    var size = vec3<f32>(len, hgt, wid);
    if (kind < 0.5) {
        if (box_i == 0u) {
            centre = vec3<f32>(0.0, hgt * 0.34, 0.0);
            size = vec3<f32>(len, hgt * 0.5, wid);
        } else {
            centre = vec3<f32>(-len * 0.06, hgt * 0.78, 0.0);
            size = vec3<f32>(len * 0.52, hgt * 0.44, wid * 0.88);
        }
    } else if (kind < 2.5 && kind > 1.5) {
        if (box_i == 0u) {
            centre = vec3<f32>(0.0, hgt * 0.42, 0.0);
            size = vec3<f32>(len * 0.6, hgt * 0.84, wid * 0.7);
        } else {
            centre = vec3<f32>(0.0, hgt * 0.92, 0.0);
            size = vec3<f32>(0.22, 0.24, 0.2);
        }
    } else if (box_i == 1u) {
        // Buses and trains: a roof strip.
        centre = vec3<f32>(0.0, hgt * 1.01, 0.0);
        size = vec3<f32>(len * 0.9, hgt * 0.04, wid * 0.8);
    }
    let local = centre + c * size;
    let a = inst.pos.w;
    let f = vec3<f32>(cos(a), 0.0, sin(a));
    let r = vec3<f32>(-sin(a), 0.0, cos(a));
    var o: AOut;
    o.wpos = inst.pos.xyz + f * local.x + vec3<f32>(0.0, local.y, 0.0) + r * local.z;
    o.n = f * nrm.x + vec3<f32>(0.0, nrm.y, 0.0) + r * nrm.z;
    o.clip = eng.view_proj * vec4<f32>(o.wpos, 1.0);
    // Underground: not drawn here.
    if (inst.pos.y < -1.0) { o.clip = vec4<f32>(0.0, 0.0, -1.0, 1.0); }
    o.local = vec3<f32>(local.x / len, local.y / hgt, local.z / wid);
    o.colour = inst.colour;
    o.kind = vec2<f32>(kind, f32(box_i));
    return o;
}

@fragment
fn fs_agent(in: AOut) -> @location(0) vec4<f32> {
    let n = normalize(in.n);
    let kind = in.kind.x;
    let sh = shadow_at(in.wpos, n);
    let night = V.sky.x;
    var albedo = in.colour.rgb;
    var emit = vec3<f32>(0.0);
    let vdir = normalize(eng.eye.xyz - in.wpos);
    var spec = 0.0;
    if (kind < 1.5) {
        spec = 0.5;
        if (kind < 0.5 && in.kind.y > 0.5) {
            // Glass all round the cabin, the roof painted.
            albedo = select(vec3<f32>(0.02, 0.025, 0.03), albedo, n.y > 0.5);
        }
        if (in.kind.y < 0.5) {
            let front = step(0.48, in.local.x);
            let rear = step(in.local.x, -0.48);
            let side_l = step(0.28, abs(in.local.z));
            let band = step(0.45, in.local.y) * step(in.local.y, 0.62);
            emit = emit + vec3<f32>(1.0, 0.95, 0.85) * front * side_l * band * (0.3 + night * 6.0);
            emit = emit + vec3<f32>(1.0, 0.03, 0.02) * rear * side_l * band * (0.2 + night * 2.0 + in.colour.a * 3.0);
        }
        if (kind > 0.5) {
            // Bus windows.
            let win = step(0.45, in.local.y) * step(in.local.y, 0.8) * step(abs(n.y), 0.1);
            albedo = mix(albedo, vec3<f32>(0.02, 0.025, 0.03), win);
            emit = emit + vec3<f32>(0.9, 0.95, 1.0) * win * night * 0.8;
        }
    } else if (kind < 2.5) {
        // People: shirt and trousers.
        albedo = select(albedo, albedo * 0.35, in.local.y < 0.45);
        albedo = select(albedo, vec3<f32>(0.35, 0.24, 0.18), in.kind.y > 0.5);
    } else {
        // Train cars: a window band, lit at night, and a coloured stripe.
        spec = 0.7;
        let win = step(0.5, in.local.y) * step(in.local.y, 0.8) * step(abs(n.y), 0.1) * step(0.12, fract(in.local.x * 6.0 + 0.5));
        let stripe = step(0.36, in.local.y) * step(in.local.y, 0.44);
        let line_c = select(select(vec3<f32>(0.1, 0.5, 0.2), vec3<f32>(0.2, 0.3, 0.7), V.fx.z == 3.0), vec3<f32>(0.15, 0.55, 0.15), V.fx.z == 0.0);
        albedo = mix(mix(albedo, line_c, stripe), vec3<f32>(0.02, 0.025, 0.03), win);
        emit = emit + vec3<f32>(0.85, 0.95, 1.0) * win * (0.15 + night * 1.5);
        // The track map darkens everything else: the trains, its subject,
        // light up in the tunnel trains' colour instead of going dark.
        emit = emit + vec3<f32>(0.5, 1.2, 2.0) * select(0.0, V.data.y, V.data.x == 3.0) * (0.35 + 0.65 * win);
    }
    var col = albedo * (sun_light(n, sh) + ambient(n));
    let r = reflect(-vdir, n);
    let fres = 0.04 + 0.96 * pow(1.0 - sat(dot(n, vdir)), 5.0);
    col = col + sky_base(r) * fres * spec * 0.5 + sun_colour() * pow(sat(dot(r, V.sun.xyz)), 80.0) * spec * 4.0 * sh;
    col = col + albedo * V.lamp.rgb * 0.06 * night;
    if (V.data.x >= 1.0) { col = col * (1.0 - 0.7 * V.data.y); }
    return expose(fog(col + emit, in.wpos));
}

// ---------------------------------------------------------------- lights

struct LOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) @interpolate(flat) colour: vec3<f32>,
    @location(2) wpos: vec3<f32>,
    @location(3) @interpolate(flat) shape: f32,
};

@vertex
fn vs_glow(@builtin(vertex_index) vi: u32, inst: IIn) -> LOut {
    var q = array<vec2<f32>, 6>(
        vec2<f32>(-1.0, -1.0), vec2<f32>(1.0, -1.0), vec2<f32>(1.0, 1.0),
        vec2<f32>(-1.0, -1.0), vec2<f32>(1.0, 1.0), vec2<f32>(-1.0, 1.0));
    let c = q[vi % 6u];
    let quad = vi / 6u;
    let kind = inst.size.w;
    let night = V.misc.x;
    let a = inst.pos.w;
    let f = vec3<f32>(cos(a), 0.0, sin(a));
    let r = vec3<f32>(-sin(a), 0.0, cos(a));
    var o: LOut;
    o.uv = c;
    o.shape = 0.0;
    var p = inst.pos.xyz;
    var colour = vec3<f32>(0.0);
    var ok = true;
    let mirror = V.fx.y > 0.5;
    if (kind > 4.5) {
        // A street light: a pool on the ground and the lamp itself.
        if (quad == 0u) {
            if (mirror) { ok = false; }
            p = p + vec3<f32>(c.x * 8.0, 0.1, c.y * 8.0);
            colour = inst.colour.rgb * 0.7 * night;
        } else {
            let cam_r = normalize(cross(eng.eye.xyz - p, vec3<f32>(0.0, 1.0, 0.0)));
            p = p + vec3<f32>(0.0, inst.size.z, 0.0) + cam_r * c.x * 0.9 + vec3<f32>(0.0, c.y * 0.9, 0.0);
            colour = inst.colour.rgb * 9.0 * night;
            o.shape = 1.0;
        }
    } else if (kind < 1.5) {
        // A car's headlights on the road ahead, its tail lights behind.
        let len = inst.size.x;
        if (quad == 0u) {
            if (mirror) { ok = false; }
            p = p + f * (len * 0.5 + 5.0 + c.x * 5.0) + r * c.y * 2.6 + vec3<f32>(0.0, 0.12, 0.0);
            colour = vec3<f32>(1.0, 0.92, 0.8) * 0.5 * night;
            o.uv = vec2<f32>(c.x * 0.8, c.y);
        } else {
            let cam_r = normalize(cross(eng.eye.xyz - p, vec3<f32>(0.0, 1.0, 0.0)));
            p = p - f * (len * 0.5 + 0.1) + vec3<f32>(0.0, 0.8, 0.0) + cam_r * c.x * 1.1 + vec3<f32>(0.0, c.y * 0.5, 0.0);
            colour = vec3<f32>(1.0, 0.04, 0.02) * (0.8 + inst.colour.a * 2.0) * night;
            o.shape = 1.0;
        }
    } else if (kind > 2.5 && kind < 3.5 && inst.colour.a > 1.5 && quad == 0u) {
        // A train in a tunnel, seen in the x-ray.
        let cam_r = normalize(cross(eng.eye.xyz - p, vec3<f32>(0.0, 1.0, 0.0)));
        p = p + f * c.x * inst.size.x * 0.5 + vec3<f32>(0.0, c.y * 6.0, 0.0) + cam_r * 0.0;
        colour = vec3<f32>(0.5, 1.2, 2.0) * select(0.0, V.data.y, V.data.x == 3.0) * 2.0;
        o.shape = 2.0;
    } else {
        ok = false;
    }
    // Far away the pools are below a pixel: not drawn at all.
    let far = 1.0 - smoothstep(1800.0, 2600.0, length(p - eng.eye.xyz));
    colour = colour * far;
    o.colour = colour;
    o.wpos = p;
    o.clip = eng.view_proj * vec4<f32>(p, 1.0);
    if (!ok || dot(colour, colour) <= 0.0) { o.clip = vec4<f32>(0.0, 0.0, -1.0, 1.0); }
    return o;
}

@fragment
fn fs_glow(in: LOut) -> @location(0) vec4<f32> {
    let r2 = dot(in.uv, in.uv);
    var k = 0.0;
    if (in.shape < 0.5) {
        k = exp(-r2 * 3.0) * (1.0 - smoothstep(0.7, 1.0, r2));
    } else if (in.shape < 1.5) {
        k = exp(-r2 * 6.0) + exp(-r2 * 40.0) * 3.0;
    } else {
        k = exp(-in.uv.y * in.uv.y * 4.0) * (1.0 - smoothstep(0.8, 1.0, abs(in.uv.x)));
    }
    let d = length(in.wpos - eng.eye.xyz);
    let tr = exp(-d * V.sky.y * 0.6);
    return vec4<f32>(in.colour * k * tr * V.sky.w, 0.0);
}

// ---------------------------------------------------------------- street-orientation roses

@vertex
fn vs_overlay(@builtin(vertex_index) vi: u32) -> FOut {
    return fullscreen(vi);
}

@fragment
fn fs_overlay(in: FOut) -> @location(0) vec4<f32> {
    let px = in.pos.xy;
    var out = vec4<f32>(0.0);
    let count = i32(O.res.z);
    for (var i = 0; i < 4; i = i + 1) {
        if (i >= count) { break; }
        let ro = O.roses[i];
        let d = px - ro.at.xy;
        let rad = ro.at.z;
        let r = length(d) / rad;
        if (r > 1.25 || ro.at.w <= 0.0) { continue; }
        let bearing = (atan2(d.x, -d.y) * 57.29578 + 360.0) % 360.0;
        let bin = u32(round(bearing / 10.0)) % 36u;
        let bins = ro.bins;
        let v = bins[bin / 4u][bin % 4u];
        let off = abs(bearing - f32(bin) * 10.0);
        let off2 = min(off, 360.0 - off);
        let grow = ro.colour.w;
        let fw = 1.5 / rad;
        let inside = (1.0 - smoothstep(v * grow - fw, v * grow, r)) * (1.0 - smoothstep(4.0, 4.6, off2)) * step(0.02, r);
        let rings = (1.0 - smoothstep(0.0, fw * 1.5, abs(r - 1.0))) * 0.5 + (1.0 - smoothstep(0.0, fw * 1.5, abs(r - 0.5))) * 0.25;
        let axis = (1.0 - smoothstep(0.0, 1.2, abs(d.x))) * step(r, 1.1) * 0.35;
        let c = ro.colour.rgb * (0.6 + 0.8 * r) * inside + vec3<f32>(0.5, 0.7, 0.9) * (rings + axis) * 0.6;
        let a = sat(inside * 0.9 + (rings + axis) * 0.5) * ro.at.w;
        out = out + vec4<f32>(c * ro.at.w, a) * (1.0 - out.a);
    }
    return out;
}
