// The sea surface, from above and below: a swell of sharp-crested waves
// moving at deep-water speeds (omega^2 = g k), a sky with the sun, foam
// and glitter; under it Snell's window, god rays, caustics on the sand and
// colour lost with depth (red first).
//
// Units are metres, y up, the mean surface at y = 0.
// a: floor depth (m), wave height, god rays, caustics
// b: sky cloudiness, bubbles, unused x2
//
// The sky above the horizon writes no depth (the view's clear value), so
// a layer composed with this one by depth shows through it there.

import package::engine::math::sat;
import package::engine::hash::hash21;
import package::engine::noise::fbm;
import package::engine::view::eng;
import package::base::{P, FOut, SceneOut, full, ray_dir, depth_of, scene_out, voronoi_edge, caustics, transmit, water_glow, fog_water};

@vertex
fn vs_full(@builtin(vertex_index) vi: u32) -> FOut {
    return full(vi);
}

fn vnoise2(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    return mix(mix(hash21(i), hash21(i + vec2<f32>(1.0, 0.0)), u.x),
               mix(hash21(i + vec2<f32>(0.0, 1.0)), hash21(i + vec2<f32>(1.0, 1.0)), u.x), u.y) * 2.0 - 1.0;
}

// One octave: crests sharpened from a pair of crossing sines.
fn sea_octave(uv0: vec2<f32>, choppy: f32) -> f32 {
    let uv = uv0 + vnoise2(uv0);
    var wv = vec2<f32>(1.0) - abs(sin(uv));
    let swv = abs(cos(uv));
    wv = mix(wv, swv, wv);
    return pow(1.0 - pow(wv.x * wv.y, 0.65), choppy);
}

fn sea_h(xz: vec2<f32>, octaves: i32) -> f32 {
    var k = 0.16;      // rad per metre: a 40 m swell first
    var amp = 0.6 * P.a.y;
    var choppy = 4.0;
    var uv = xz;
    uv.x = uv.x * 0.75;
    var h = 0.0;
    let t = eng.clock.x;
    let m = mat2x2<f32>(1.6, 1.2, -1.2, 1.6);
    for (var i = 0; i < octaves; i = i + 1) {
        // Deep water: omega = sqrt(g k).
        let w = sqrt(9.81 * k) * t;
        var d = sea_octave(uv * k + vec2<f32>(w), choppy);
        d = d + sea_octave(uv * k - vec2<f32>(w), choppy);
        h = h + d * amp;
        uv = m * uv;
        k = k * 1.9;
        amp = amp * 0.22;
        choppy = mix(choppy, 1.0, 0.2);
    }
    return h - 0.6 * P.a.y;
}

fn sea_normal(p: vec3<f32>, eps: f32) -> vec3<f32> {
    let h = sea_h(p.xz, 6);
    let hx = sea_h(p.xz + vec2<f32>(eps, 0.0), 6);
    let hz = sea_h(p.xz + vec2<f32>(0.0, eps), 6);
    return normalize(vec3<f32>(h - hx, eps, h - hz));
}

fn sky(rd: vec3<f32>, sun: vec3<f32>) -> vec3<f32> {
    let y = max(rd.y, 0.0);
    let mu = max(dot(rd, sun), 0.0);
    var c = mix(vec3<f32>(0.40, 0.52, 0.68), vec3<f32>(0.035, 0.12, 0.40), pow(y, 0.45));
    c = c + vec3<f32>(1.0, 0.8, 0.55) * (pow(mu, 8.0) * 0.18 + pow(mu, 120.0) * 0.5);
    // Fair-weather cumulus on a deck 1.5 km up.
    if (rd.y > 0.01) {
        let uv = rd.xz / rd.y * 1.5 + vec2<f32>(eng.clock.x * 0.004, 0.0);
        let n = fbm(vec3<f32>(uv * 1.3, 0.0), 5) * 0.5 + fbm(vec3<f32>(uv * 4.0, 3.0), 3) * 0.2;
        let cov = smoothstep(0.05, 0.45, n + P.b.x - 0.35) * smoothstep(0.0, 0.12, rd.y);
        let lit = vec3<f32>(0.85, 0.82, 0.78) * (0.7 + 0.9 * pow(mu, 4.0));
        c = mix(c, lit, cov * 0.8);
    }
    return c;
}

fn sun_disc(rd: vec3<f32>, sun: vec3<f32>) -> vec3<f32> {
    let mu = dot(rd, sun);
    return vec3<f32>(1.0, 0.93, 0.8) * smoothstep(0.99955, 0.99975, mu) * 90.0 * eng.sun.w;
}

// The seafloor: sand in wave ripples, `a.x` metres down.
fn floor_h(xz: vec2<f32>) -> f32 {
    let ripple = sin(dot(xz, vec2<f32>(1.7, 0.6)) + fbm(vec3<f32>(xz * 0.3, 1.0), 2) * 3.0) * 0.06;
    let dunes = fbm(vec3<f32>(xz * 0.04, 7.0), 3) * 2.2;
    return -P.a.x + ripple + dunes;
}

// ---------------------------------------------------------------- the whale

// A sperm whale, about 16 m, in its own frame: x forward (the head at +x),
// y up, z to its side. The tail beats with `ph`. Made up from the animal's
// proportions: a blunt box of a head a third of its length, a narrow
// lower jaw, a body that tapers into the flukes, a hump and knuckles.
fn smin(a: f32, b: f32, k: f32) -> f32 {
    let h = sat(0.5 + 0.5 * (b - a) / k);
    return mix(b, a, h) - k * h * (1.0 - h);
}

fn whale_sdf(p0: vec3<f32>, ph: f32) -> f32 {
    var p = p0;
    // The tail beats up and down, more towards the flukes.
    let back = max(-p.x, 0.0);
    p.y = p.y - sin(ph - back * 0.35) * 0.05 * back * back * 0.12;
    // Head: a rounded block, blunt at the front.
    let hq = p - vec3<f32>(2.6, 0.15, 0.0);
    let hb = abs(hq) - vec3<f32>(2.8, 1.25, 1.05);
    let head = length(max(hb, vec3<f32>(0.0))) + min(max(hb.x, max(hb.y, hb.z)), 0.0) - 0.55;
    // Body: tapering from the head to the tail stock.
    let t = sat(-p.x / 10.5);
    let r = mix(1.75, 0.32, t * t * (3.0 - 2.0 * t) * 0.9 + t * 0.1);
    let body_c = vec3<f32>(clamp(p.x, -10.5, 0.5), -0.1 + 0.2 * t, 0.0);
    let body = length((p - body_c) * vec3<f32>(1.0, 1.0, 1.15)) - r;
    var d = smin(head, body, 1.2);
    // The lower jaw, long and narrow under the head.
    let jq = p - vec3<f32>(2.4, -1.15, 0.0);
    let jaw = length(max(abs(jq) - vec3<f32>(2.6, 0.12, 0.28), vec3<f32>(0.0))) - 0.18;
    d = smin(d, jaw, 0.4);
    // The hump, two thirds back.
    d = smin(d, length((p - vec3<f32>(-5.0, 1.15, 0.0)) * vec3<f32>(0.6, 1.4, 1.4)) - 0.45, 0.6);
    // Flippers.
    let fq = vec3<f32>(p.x - 1.4, p.y + 0.9, abs(p.z) - 1.3);
    d = smin(d, length(fq * vec3<f32>(0.8, 3.5, 0.6)) - 0.45, 0.3);
    // Flukes: a flat crescent across the end of the tail.
    let kq = p - vec3<f32>(-11.6, 0.0, 0.0);
    let span = abs(kq.z);
    let fluke = max(length(vec2<f32>(kq.x + span * span * 0.12, kq.z) * vec2<f32>(1.5, 0.48)) - 1.0, abs(kq.y) - 0.12);
    d = smin(d, fluke, 0.35);
    return d;
}

// The whale along ray (ro, rd) up to `tmax`: (distance, 1 if hit), and
// its shade there. P.e: centre, amount; P.f: heading, tail phase.
fn whale(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> {
    if (P.e.w <= 0.0) { return vec4<f32>(0.0, 0.0, 0.0, -1.0); }
    let c = P.e.xyz;
    // Bounding sphere first.
    let oc = ro - c;
    let b = dot(oc, rd);
    let disc = b * b - (dot(oc, oc) - 13.0 * 13.0);
    if (disc < 0.0) { return vec4<f32>(0.0, 0.0, 0.0, -1.0); }
    let sq = sqrt(disc);
    var s = max(-b - sq, 0.0);
    let s1 = min(-b + sq, tmax);
    if (s > s1) { return vec4<f32>(0.0, 0.0, 0.0, -1.0); }
    // Its frame.
    let fx = normalize(P.f.xyz);
    let fz = normalize(cross(fx, vec3<f32>(0.0, 1.0, 0.0)));
    let fy = cross(fz, fx);
    let to_w = mat3x3<f32>(vec3<f32>(fx.x, fy.x, fz.x), vec3<f32>(fx.y, fy.y, fz.y), vec3<f32>(fx.z, fy.z, fz.z));
    let o = to_w * (ro - c);
    let d = to_w * rd;
    var hit = false;
    for (var i = 0; i < 64; i = i + 1) {
        let h = whale_sdf(o + d * s, P.f.w);
        if (h < 0.01) { hit = true; break; }
        s = s + h * 0.9;
        if (s > s1) { break; }
    }
    if (!hit) { return vec4<f32>(0.0, 0.0, 0.0, -1.0); }
    let q = o + d * s;
    let e = 0.03;
    let k = vec2<f32>(1.0, -1.0);
    let nl = normalize(k.xyy * whale_sdf(q + k.xyy * e, P.f.w) + k.yyx * whale_sdf(q + k.yyx * e, P.f.w) +
        k.yxy * whale_sdf(q + k.yxy * e, P.f.w) + k.xxx * whale_sdf(q + k.xxx * e, P.f.w));
    let n = fx * nl.x + fy * nl.y + fz * nl.z;
    let p = ro + rd * s;
    // Dark grey skin, wrinkled, lit from above by what daylight is left;
    // the belly in its own shadow. Caustics ripple over the back.
    let wrinkle = 0.85 + 0.15 * sin(q.x * 9.0 + sin(q.y * 6.0) * 2.0) * sin(q.z * 7.0);
    let skin = vec3<f32>(0.045, 0.047, 0.05) * wrinkle;
    let down = transmit(-p.y);
    let refr = refract(-normalize(eng.sun.xyz), vec3<f32>(0.0, 1.0, 0.0), 1.0 / 1.333);
    let ca = caustics((p.xz - refr.xz / refr.y * p.y) * 0.9, -p.y, eng.clock.x * 1.4);
    let sunlit = sat(dot(n, -refr)) * down * (0.6 + 0.5 * ca) * eng.sun.w * 2.0;
    let amb = water_glow(-p.y) * (0.5 + 0.5 * n.y);
    let rim = pow(1.0 - sat(abs(dot(n, rd))), 3.0) * sat(n.y) * down * eng.sun.w * 0.8;
    let col = fog_water(skin * (sunlit + amb * 0.3) + vec3<f32>(0.05, 0.25, 0.5) * rim, s * 0.12, -ro.y);
    return vec4<f32>(col, s);
}

// Sunlight on the shallows, the floor and god rays, along an underwater
// ray from `ro` for `len` metres.
fn under(ro: vec3<f32>, rd: vec3<f32>, sun: vec3<f32>, frag: vec2<f32>) -> vec4<f32> {
    let t = eng.clock.x;
    // The sun's way down, bent at the surface.
    let refr = refract(-sun, vec3<f32>(0.0, 1.0, 0.0), 1.0 / 1.333);
    var col = vec3<f32>(0.0);
    var hit_t = 1e5;
    var hit_p = vec3<f32>(0.0);
    // Looking up: the surface from below.
    if (rd.y > 0.0) {
        var s = 0.0;
        let top = 0.8 * P.a.y + 0.2;
        s = max((ro.y - top) / -rd.y, 0.0);
        for (var i = 0; i < 48; i = i + 1) {
            let p = ro + rd * s;
            let d = sea_h(p.xz, 3) - p.y;
            if (d < 0.01) { break; }
            s = s + max(d * 0.6 / max(rd.y, 0.05), 0.02);
            if (s > 400.0) { break; }
        }
        let p = ro + rd * s;
        let n = sea_normal(p, 0.05);
        let out_dir = refract(rd, -n, 1.333);
        var c = vec3<f32>(0.0);
        if (dot(out_dir, out_dir) < 0.01) {
            // Outside Snell's window: the underside mirrors the deep.
            c = water_glow(-ro.y + 30.0) * 1.2;
        } else {
            c = (sky(out_dir, sun) + sun_disc(out_dir, sun) * 0.3) * 0.9;
        }
        hit_t = s;
        hit_p = p;
        col = c * transmit(s) * exp(-0.012 * s) + water_glow(-ro.y) * (1.0 - exp(-0.02 * s));
    } else {
        // Looking down: the sandy floor, if it is near enough to see.
        var s = 0.0;
        var hit = false;
        let fl = -P.a.x + 2.5;
        if (ro.y > fl) { s = (ro.y - fl) / -rd.y; }
        if (s < 160.0) {
            for (var i = 0; i < 40; i = i + 1) {
                let p = ro + rd * s;
                let d = p.y - floor_h(p.xz);
                if (d < 0.01) { hit = true; break; }
                s = s + max(d * 0.7, 0.03);
                if (s > 160.0) { break; }
            }
        }
        if (hit) {
            let p = ro + rd * s;
            let e = 0.05;
            let n = normalize(vec3<f32>(floor_h(p.xz - vec2<f32>(e, 0.0)) - floor_h(p.xz + vec2<f32>(e, 0.0)), 2.0 * e,
                                        floor_h(p.xz - vec2<f32>(0.0, e)) - floor_h(p.xz + vec2<f32>(0.0, e))));
            let depth = -p.y;
            let sand = vec3<f32>(0.85, 0.78, 0.62) * (0.85 + 0.15 * fbm(vec3<f32>(p.xz * 2.0, 0.0), 2));
            let surf_xz = p.xz - refr.xz / refr.y * p.y;
            let ca = caustics(surf_xz * 0.9, depth, t * 1.4) * P.a.w;
            let lit = sat(dot(n, -refr)) * transmit(depth / max(-refr.y, 0.2)) * (0.55 + ca * 1.6) * eng.sun.w * 2.2;
            let amb = water_glow(depth) * 0.6;
            col = fog_water(sand * (lit + amb), s, -ro.y);
            hit_t = s;
            hit_p = p;
        } else {
            col = water_glow(-ro.y + max(-rd.y, 0.0) * 40.0);
        }
    }
    // The whale, if one is passing in front of whatever is behind.
    let wh = whale(ro, rd, min(hit_t, 200.0));
    if (wh.w > 0.0) {
        col = mix(col, wh.xyz, P.e.w);
        hit_t = wh.w;
    }
    // Looking towards the light: the water glows brighter.
    let up = sat(rd.y * 0.5 + 0.5);
    col = col + water_glow(-ro.y) * up * up * 0.4;
    // The bright ceiling: deep down, looking up is still looking at the
    // light; a broad glow that fades slower than the colours do.
    if (hit_t > 150.0 || rd.y > 0.0) {
        col = col + vec3<f32>(0.03, 0.3, 0.9) * exp(-0.010 * max(-ro.y - 20.0, 0.0)) * pow(sat(rd.y), 1.3) * smoothstep(20.0, 60.0, -ro.y);
    }
    // God rays: shafts of light under the moving surface.
    if (P.a.z > 0.0) {
        let len = min(hit_t, 70.0);
        let steps = 14;
        let ds = len / f32(steps);
        var s = ds * hash21(frag + fract(t) * 13.0);
        var rays = vec3<f32>(0.0);
        let mu = dot(rd, -refr);
        let phase = 0.25 + 1.6 * pow(sat(mu), 6.0) + 0.3 * sat(mu);
        for (var i = 0; i < steps; i = i + 1) {
            let q = ro + rd * s;
            if (q.y < 0.0) {
                let surf_xz = q.xz - refr.xz / refr.y * q.y;
                // One layer of cells is enough for shafts seen through
                // the blur of the water (two for the caustics on the sand).
                let shaft = exp(-voronoi_edge(surf_xz * 0.35 * 0.55, t * 0.99) * mix(30.0, 6.0, sat((-q.y * 2.0 + 20.0) / 40.0))) * 1.25;
                let tr = transmit(-q.y / max(-refr.y, 0.2) + s);
                rays = rays + tr * pow(shaft, 2.0) * ds;
            }
            s = s + ds;
        }
        col = col + rays * phase * 0.05 * P.a.z * eng.sun.w;
    }
    return vec4<f32>(col, hit_t);
}

@fragment
fn fs_surface(in: FOut) -> SceneOut {
    let ro = eng.eye.xyz;
    let rd = ray_dir(in.ndc);
    let sun = normalize(eng.sun.xyz);
    let t = eng.clock.x;
    // Whether this pixel's view starts in the water: the waterline cuts
    // across the lens as the camera breaks the surface.
    let lens = ro + rd * 0.25;
    let wet = lens.y < sea_h(lens.xz, 4);
    if (wet) {
        let u = under(ro, rd, sun, in.pos.xy);
        var c = u.xyz;
        // Droplets of light on the lens just under the line.
        let d = sea_h(lens.xz, 4) - lens.y;
        c = c + vec3<f32>(0.6, 0.9, 1.0) * exp(-d * 30.0) * 0.6;
        // The water itself is opaque a couple of hundred metres out (blue
        // light's attenuation and the scattering), so it stands in front of
        // anything further.
        return scene_out(c, depth_of(ro + rd * min(u.w, 200.0)));
    }
    // Above: the sky, or the sea.
    if (rd.y >= 0.0) {
        return scene_out(sky(rd, sun) + sun_disc(rd, sun), eng.lens.w);
    }
    var s = 0.0;
    let top = 0.8 * P.a.y + 0.3;
    if (ro.y > top) { s = (ro.y - top) / -rd.y; }
    var hit = false;
    for (var i = 0; i < 110; i = i + 1) {
        let p = ro + rd * s;
        let d = p.y - sea_h(p.xz, 3);
        if (d < 0.004 * s + 0.002) { hit = true; break; }
        s = s + max(d * 0.65, 0.01 + s * 0.004);
        if (s > 4000.0) { break; }
    }
    let p = ro + rd * s;
    let horizon = sky(normalize(vec3<f32>(rd.x, 0.0, rd.z)), sun);
    if (!hit && s > 4000.0) {
        // The far sea, at the mean surface's depth.
        return scene_out(horizon, depth_of(ro + rd * max(ro.y / -rd.y, s)));
    }
    let n = sea_normal(p, max(0.02, s * 0.0015));
    let refl = reflect(rd, n);
    let fres = 0.02 + 0.98 * pow(1.0 - sat(dot(n, -rd)), 5.0);
    let sky_r = sky(vec3<f32>(refl.x, abs(refl.y), refl.z), sun);
    // What comes up through the water: deep blue, and green light through
    // the thin crests where the sun shines through them.
    let crest = sat((p.y - 0.1 * P.a.y) / (1.3 * P.a.y + 0.01));
    let body = vec3<f32>(0.004, 0.035, 0.07) + vec3<f32>(0.02, 0.16, 0.14) * pow(crest, 2.0) * sat(dot(sun, -rd) * 0.5 + 0.7);
    var c = mix(body * (0.6 + 0.6 * sat(dot(n, sun))), sky_r, fres);
    // Glitter: the sun in a thousand facets.
    let spec = (pow(sat(dot(refl, sun)), 1200.0) * 60.0 * smoothstep(8.0, 60.0, s) + pow(sat(dot(refl, sun)), 80.0) * 0.25);
    c = c + vec3<f32>(1.0, 0.92, 0.78) * spec * eng.sun.w * (1.0 - smoothstep(600.0, 2500.0, s) * 0.7);
    // Foam on the crests.
    let foam_n = fbm(vec3<f32>(p.xz * 0.9, t * 0.3), 3);
    let foam = smoothstep(0.85, 1.05, crest + foam_n * 0.35) * (1.0 - smoothstep(80.0, 400.0, s));
    c = mix(c, vec3<f32>(0.8, 0.84, 0.88) * (0.5 + 0.5 * sat(dot(n, sun))), foam * 0.7);
    // Haze towards the horizon.
    c = mix(c, horizon, smoothstep(0.0, 1.0, s / 4000.0));
    return scene_out(c, depth_of(p));
}
