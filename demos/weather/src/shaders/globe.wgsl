// The planet's weather: one sphere traced per pixel. Blue Marble by day,
// the city lights by night, and over them the GFS clouds of the moment,
// with relief from far away and marched through as a heightfield volume
// close up; Ian's vortex on its IBTrACS fix; the rain as a radar sees it,
// the isobars of sea-level pressure, the LIS/OTD lightning flickering on
// the night side, the best track; and a scattering atmosphere.

import package::engine::math::{PI, TAU, sat, rsi};
import package::engine::hash::{hash21, hash13};
import package::engine::view::{eng, ray};
import package::wx::{W, EARTH_KM, latlon, unit, sky_at, tnoise, day_tex, night_tex, flash_tex, smp};

// The ground a pixel spans (km) where the clouds are being looked at.
var<private> PX_KM: f32 = 1.0;

struct VOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) ndc: vec2<f32>,
};

@vertex
fn vs_globe(@builtin(vertex_index) vi: u32) -> VOut {
    let x = f32((vi << 1u) & 2u) * 2.0 - 1.0;
    let y = f32(vi & 2u) * 2.0 - 1.0;
    var o: VOut;
    o.pos = vec4<f32>(x, y, 0.0, 1.0);
    o.ndc = vec2<f32>(x, y);
    return o;
}

struct FOut {
    @location(0) colour: vec4<f32>,
    @builtin(frag_depth) depth: f32,
};

// Triplanar noise on the sphere at `scale` (cells a radius).
fn snoise(n: vec3<f32>, scale: f32) -> vec4<f32> {
    let w = pow(abs(n), vec3<f32>(4.0));
    let k = w / (w.x + w.y + w.z);
    let span = EARTH_KM / scale;
    return tnoise(n.yz * scale, span, PX_KM) * k.x + tnoise(n.zx * scale + 0.37, span, PX_KM) * k.y + tnoise(n.xy * scale + 0.71, span, PX_KM) * k.z;
}

struct Cloud {
    // Cover 0..1, top (km), rain (mm/h), pressure (hPa).
    d: f32,
    top: f32,
    rain: f32,
    pres: f32,
};

// Ian's vortex at `n`: (cover, top km, weight) from a parametric model on
// the best track's fix (eye, eyewall, central dense overcast, bands).
fn vortex(n: vec3<f32>) -> vec3<f32> {
    if (W.storm2.x <= 0.001) { return vec3<f32>(0.0); }
    let c = unit(radians(W.storm.x), radians(W.storm.y));
    let r = acos(clamp(dot(n, c), -1.0, 1.0)) * EARTH_KM;
    if (r > 900.0) { return vec3<f32>(0.0); }
    let e = normalize(cross(vec3<f32>(0.0, 1.0, 0.0), c));
    let nn = cross(c, e);
    let d = n - c;
    let x = dot(d, e) * EARTH_KM;
    let y = dot(d, nn) * EARTH_KM;
    let rmw = W.storm.z;
    let eye = W.storm2.y;
    // Cyclonic (counterclockwise) turning, fastest at the eyewall. The
    // twist would wind up without end, so two phases of a short turn are
    // blended (a flow map): the texture turns, the shear stays bounded.
    let v = select(pow(rmw / max(r, 1.0), 0.55), r / rmw, r < rmw);
    // Radians a demo second, the wind sped up 600 times.
    let omega = v * W.storm.w * 0.5144 / (max(r, rmw) * 1000.0) * 600.0;
    let period = 3.0;
    let ph = fract(W.storm2.z / period);
    let ph2 = fract(ph + 0.5);
    let w1 = 1.0 - abs(ph * 2.0 - 1.0);
    let base_th = atan2(y, x);
    let th = base_th - omega * ph * period;
    let th2 = base_th - omega * ph2 * period;
    let q = vec2<f32>(cos(th), sin(th)) * r;
    let q2 = vec2<f32>(cos(th2), sin(th2)) * r + 37.0;
    let fine = mix(tnoise(q2 / 260.0 + 0.3, 260.0, PX_KM), tnoise(q / 260.0 + 0.3, 260.0, PX_KM), w1);
    let coarse = mix(tnoise(q2 / 900.0, 900.0, PX_KM), tnoise(q / 900.0, 900.0, PX_KM), w1);
    // Spiral rain bands: logarithmic spirals turning inward, outside the
    // central dense overcast.
    let band = sin(base_th * 2.0 - W.storm2.z * 0.15 + log(max(r, 5.0) / rmw) * 3.4 + coarse.x * 2.5) * 0.5 + 0.5;
    let bands = smoothstep(0.35, 0.85, band + (fine.y - 0.5) * 0.5) * (1.0 - smoothstep(380.0, 820.0, r));
    let edge = 190.0 + (coarse.y - 0.5) * 160.0 + band * 60.0;
    let cdo = 1.0 - smoothstep(edge - 60.0, edge + 50.0, r);
    let wall = smoothstep(eye * 0.9, eye * 1.2, r) * (1.0 - smoothstep(eye * 1.6, eye * 3.2, r));
    var cover = max(cdo * (0.86 + 0.14 * fine.x), bands * (0.55 + 0.4 * fine.z));
    cover = max(cover, wall);
    var top = mix(8.0 + 2.0 * band, 13.5 + 1.5 * fine.z, cdo) + wall * 2.5;
    // The eye: clear but for low cloud on its floor.
    let in_eye = 1.0 - smoothstep(eye * 0.85, eye * 1.05, r);
    cover = mix(cover, sat(fine.w * 1.4 - 0.75) * 0.6, in_eye);
    top = mix(top, 2.0, in_eye);
    let weight = W.storm2.x * (1.0 - smoothstep(380.0, 850.0, r));
    return vec3<f32>(sat(cover), top, weight);
}

// The clouds over `n` (a unit vector) now: GFS total cloud with detail
// from noise, rain building the tops, and Ian's vortex.
fn cloud_at(n: vec3<f32>) -> Cloud {
    let ll = latlon(n);
    let s = sky_at(ll);
    let a = snoise(n, 9.0);
    let b = snoise(n, 31.0);
    let c = snoise(n, 97.0);
    let detail = a.x * 0.45 + b.y * 0.33 + c.z * 0.22;
    var o: Cloud;
    o.rain = s.y;
    o.pres = s.z;
    let cover = s.x * W.look.z;
    o.d = sat(((cover * 1.15 - 0.3) + (detail - 0.5) * 1.3) * 1.6) * smoothstep(0.04, 0.3, cover);
    let convective = sat(s.y / 6.0);
    o.top = 2.0 + 4.0 * o.d + 9.0 * convective * o.d + 2.0 * a.w;
    let v = vortex(n);
    // The model's structure over the analysis's clouds (which the 0.5
    // degree grid smears): keep some of the analysis round it.
    o.d = mix(o.d, max(v.x, o.d * 0.7 * (1.0 - v.x)), v.z);
    o.top = mix(o.top, v.y, v.z);
    return o;
}

// The rain as a radar shows it: green, yellow, red, magenta.
fn radar(mm: f32) -> vec4<f32> {
    let x = log2(max(mm, 0.01) / 0.4);
    var c = vec3<f32>(0.1, 0.9, 0.3);
    c = mix(c, vec3<f32>(1.0, 0.95, 0.2), sat(x / 3.0));
    c = mix(c, vec3<f32>(1.0, 0.25, 0.1), sat((x - 3.0) / 2.0));
    c = mix(c, vec3<f32>(1.0, 0.2, 1.0), sat((x - 5.0) / 2.0));
    return vec4<f32>(c, sat(x * 0.6 + 0.2) * step(0.25, mm));
}

// Lightning on the night side: in each quarter-degree cell, flashes come
// at random as often as LIS/OTD saw them there, sped up by W.flash.x.
// Returns the flash light at `n`, and the glow of the climatology.
fn lightning(n: vec3<f32>) -> vec2<f32> {
    let ll = latlon(n);
    let uv = vec2<f32>(ll.y / TAU + 0.5, 0.5 - ll.x / PI);
    let rate_here = textureSampleLevel(flash_tex, smp, uv, 0.0).r;
    let cells = vec2<f32>(720.0, 360.0);
    let at = uv * cells;
    let slot_s = 0.12;
    let area = 3090.0 * max(cos(ll.x), 0.05);
    var light = 0.0;
    // This cell and its neighbours: a flash glows past its cell's edge.
    for (var j = -1; j <= 1; j = j + 1) {
        for (var i = -1; i <= 1; i = i + 1) {
            let g = floor(at) + vec2<f32>(f32(i), f32(j));
            let rate = textureSampleLevel(flash_tex, smp, (g + 0.5) / cells, 0.0).r;
            let t = W.flash.z / slot_s + hash21(g) * 17.0;
            let slot = floor(t);
            let f = fract(t);
            let h = hash13(vec3<f32>(g, slot));
            // Flashes per cell per slot: rate (per km2 a year) x area x time.
            let p = rate * area * slot_s * W.flash.x / 3.156e7;
            if (h < p) {
                let spot = g + vec2<f32>(hash13(vec3<f32>(g, slot + 7.1)), hash13(vec3<f32>(g, slot + 3.3)));
                let d = length(at - spot);
                let flicker = 0.6 + 0.4 * sin(f * 60.0 + h * 40.0);
                light = light + exp(-d * d * 2.5) * exp(-f * 4.0) * flicker;
            }
        }
    }
    return vec2<f32>(light, rate_here);
}

// The best track as a line of dots coloured by strength.
fn track(n: vec3<f32>) -> vec3<f32> {
    var col = vec3<f32>(0.0);
    for (var i = 0; i < 47; i = i + 1) {
        let a = W.track[i];
        let b = W.track[i + 1];
        if (b.z <= 0.0 || b.w > W.flash.w) { break; }
        let pa = unit(radians(a.x), radians(a.y));
        let pb = unit(radians(b.x), radians(b.y));
        let ab = pb - pa;
        let k = sat(dot(n - pa, ab) / max(dot(ab, ab), 1e-9));
        let d = length(n - (pa + ab * k)) * EARTH_KM;
        let kt = mix(a.z, b.z, k);
        let c = mix(vec3<f32>(0.3, 0.8, 1.0), vec3<f32>(1.0, 0.9, 0.3), sat((kt - 34.0) / 30.0));
        let hot = mix(c, vec3<f32>(1.0, 0.2, 0.5), sat((kt - 96.0) / 40.0));
        col = max(col, hot * exp(-d * d / (4.0 + PX_KM * PX_KM * 0.5)) * 0.5);
    }
    return col;
}

fn ground(n: vec3<f32>, sun: vec3<f32>, rd: vec3<f32>) -> vec3<f32> {
    let ll = latlon(n);
    let uv = vec2<f32>(ll.y / TAU + 0.5, 0.5 - ll.x / PI);
    let albedo = textureSampleLevel(day_tex, smp, uv, 0.0).rgb;
    let lights = textureSampleLevel(night_tex, smp, uv, 0.0).rgb;
    let ndl = dot(n, sun);
    let lit = sat(ndl * 1.2 + 0.06);
    let water = sat((albedo.b - albedo.r) * 6.0) * sat(1.0 - length(albedo) * 1.6);
    let h = normalize(sun - rd);
    let glint = pow(max(dot(n, h), 0.0), 140.0) * water * sat(ndl * 4.0) * 0.8;
    var col = albedo * lit * (1.0 - 0.75 * W.show.w) + vec3<f32>(1.0, 0.9, 0.7) * glint;
    let dark = sat(-ndl * 4.0 + 0.2);
    col = col + lights * lights * vec3<f32>(1.0, 0.72, 0.42) * dark * W.look.y;
    return col;
}

// Cloud light: the Sun on its top and through it, a dim night.
fn cloud_light(n: vec3<f32>, sun: vec3<f32>, slope: vec3<f32>, height: f32) -> vec3<f32> {
    let ndl = dot(normalize(n + slope), sun);
    let day = sat(ndl * 1.1 + 0.12);
    let warm = mix(vec3<f32>(1.0, 0.62, 0.38), vec3<f32>(1.0, 0.98, 0.95), sat(dot(n, sun) * 4.0));
    let base = mix(0.55, 1.0, sat(height));
    return warm * day * base * 0.82 + vec3<f32>(0.03, 0.035, 0.05);
}

// The atmosphere scattered toward the eye along the ray (as the engine's
// globe layer has it).
fn atmosphere(ro: vec3<f32>, rd: vec3<f32>, t_end: f32, sun: vec3<f32>) -> vec4<f32> {
    let r = 1.0;
    let top = 1.025;
    let hit = rsi(ro, rd, top);
    if (hit.x > hit.y) { return vec4<f32>(0.0); }
    let t0 = max(hit.x, 0.0);
    let t1 = min(hit.y, t_end);
    if (t1 <= t0) { return vec4<f32>(0.0); }
    let dt = (t1 - t0) / 8.0;
    var light = vec3<f32>(0.0);
    var depth = 0.0;
    for (var i = 0; i < 8; i = i + 1) {
        let p = ro + rd * (t0 + dt * (f32(i) + 0.5));
        let h = sat((length(p) - r) / (top - r));
        let dens = exp(-h * 6.0);
        depth = depth + dens * dt / r;
        let up = normalize(p);
        let day_side = sat(dot(up, sun) * 2.5 + 0.35);
        light = light + dens * day_side * exp(-depth * 4.0) * dt / r;
    }
    let mu = dot(rd, sun);
    let phase = 0.75 * (1.0 + mu * mu) + 0.6 * pow(sat(mu), 12.0);
    return vec4<f32>(vec3<f32>(0.25, 0.5, 1.0) * light * phase * 30.0 * W.look.w, sat(1.0 - exp(-depth * 3.0)));
}

// The surface view from far: the clouds as one layer with relief and the
// shadows they cast.
fn flat_view(n: vec3<f32>, sun: vec3<f32>, rd: vec3<f32>, px_km: f32) -> vec3<f32> {
    let c = cloud_at(n);
    var col = ground(n, sun, rd);
    // The shadow a cloud casts, a little toward the Sun.
    let tang = normalize(sun - n * dot(sun, n) + vec3<f32>(1e-5));
    let s = cloud_at(normalize(n + tang * c.top * W.sky.w / EARTH_KM * 1.5));
    col = col * (1.0 - s.d * 0.55);
    // Relief: the tops' slope from two neighbours.
    let e = normalize(cross(vec3<f32>(0.0, 1.0, 0.0), n) + vec3<f32>(1e-5, 0.0, 0.0));
    let nn = cross(n, e);
    let k = 18.0 / EARTH_KM;
    let ce = cloud_at(normalize(n + e * k));
    let cn = cloud_at(normalize(n + nn * k));
    let relief = 0.012 * W.sky.w;
    let slope = -(e * (ce.top * ce.d - c.top * c.d) + nn * (cn.top * cn.d - c.top * c.d)) * relief;
    let lit = cloud_light(n, sun, slope, c.top / 14.0);
    col = mix(col, lit, c.d * 0.94);
    // Rain as a radar sees it, over the clouds.
    let rr = radar(c.rain);
    col = mix(col, rr.rgb * (0.35 + 0.65 * sat(dot(n, sun) * 3.0 + 0.6)), rr.a * W.show.x * 0.85);
    // Isobars every 4 hPa.
    if (W.show.y > 0.0) {
        let f = c.pres / 4.0;
        // A line about a pixel and a half wide, from the field's slope.
        let grad = length(vec2<f32>(ce.pres - c.pres, cn.pres - c.pres)) / 4.0 / 18.0;
        let w = max(grad * px_km * 1.5, 0.004);
        let line = 1.0 - smoothstep(0.0, w, abs(fract(f + 0.5) - 0.5));
        let low = sat((1012.0 - c.pres) / 30.0);
        let ink = mix(vec3<f32>(0.85, 0.9, 1.0), vec3<f32>(1.0, 0.45, 0.3), low);
        col = mix(col, ink * 1.4, line * W.show.y * 0.85);
    }
    return col;
}

// Close up: a march through the cloud heightfield (tops exaggerated by
// W.sky.w), each sample lit by the Sun and its height, over the ground.
fn marched_view(ro: vec3<f32>, rd: vec3<f32>, t_ground: f32, sun: vec3<f32>) -> vec3<f32> {
    let hmax = 17.0 * W.sky.w / EARTH_KM;
    let shell = rsi(ro, rd, 1.0 + hmax);
    let t0 = max(shell.x, 0.0);
    let t1 = select(shell.y, t_ground, t_ground < 1e29);
    let steps = 56;
    let dt = (t1 - t0) / f32(steps);
    var trans = 1.0;
    var col = vec3<f32>(0.0);
    let jitter = hash21(rd.xy * 931.7 + eng.clock.x);
    for (var i = 0; i < steps; i = i + 1) {
        let t = t0 + dt * (f32(i) + jitter);
        let p = ro + rd * t;
        let r = length(p);
        let n = p / r;
        let alt = (r - 1.0) * EARTH_KM / W.sky.w;
        if (alt < 0.0) { break; }
        PX_KM = t * EARTH_KM * 2.0 * tan(eng.lens.z * 0.5) / eng.viewport.y;
        let c = cloud_at(n);
        let base = 1.0 + 0.5 * c.d;
        if (c.d > 0.02 && alt < c.top && alt > base) {
            let inside = sat((c.top - alt) / 1.5) * sat((alt - base) / 0.8);
            let dens = c.d * inside * 60.0;
            let a = 1.0 - exp(-dens * dt * EARTH_KM / W.sky.w / 50.0);
            let h = sat((alt - base) / max(c.top - base, 0.1));
            // Darker low in the cloud and under the anvil; the Sun's side bright.
            let lit = cloud_light(n, sun, vec3<f32>(0.0), h) * (0.22 + 0.55 * h * h);
            col = col + trans * a * lit;
            trans = trans * (1.0 - a);
            if (trans < 0.02) { break; }
        }
    }
    var g = vec3<f32>(0.0);
    if (t_ground < 1e29) {
        let n = normalize(ro + rd * t_ground);
        g = ground(n, sun, rd);
        let c = cloud_at(n);
        g = g * (1.0 - 0.6 * c.d);
    }
    return col + g * trans;
}

@fragment
fn fs_globe(in: VOut) -> FOut {
    let rd = ray(in.ndc);
    let ro = eng.eye.xyz;
    let sun = normalize(eng.sun.xyz);
    let hit = rsi(ro, rd, 1.0);
    var o: FOut;
    var col = vec3<f32>(0.0);
    var t_end = 1e30;
    o.depth = eng.lens.w;
    let marching = W.storm2.w > 0.5;
    if (hit.x < hit.y && hit.y > 0.0) {
        let t = max(hit.x, 0.0);
        let p = ro + rd * t;
        let n = normalize(p);
        t_end = t;
        if (marching) {
            col = marched_view(ro, rd, t, sun);
        } else {
            let px_km = t * EARTH_KM * 2.0 * tan(eng.lens.z * 0.5) / eng.viewport.y;
            PX_KM = px_km / max(dot(n, -rd), 0.25);
            col = flat_view(n, sun, rd, px_km);
        }
        if (W.flash.w > 0.0 && !marching) {
            col = col + track(n);
        }
        if (W.show.z > 0.0) {
            let l = lightning(n);
            let night = sat(-dot(n, sun) * 5.0 + 0.3);
            col = col + vec3<f32>(0.7, 0.8, 1.0) * l.x * 14.0 * W.flash.y * night * W.show.z;
            // The climatology itself, faintly, as a violet glow.
            col = col + vec3<f32>(0.35, 0.2, 0.9) * sat(l.y / 60.0) * 0.25 * W.show.z * night * W.flash.y;
        }
        let clip = eng.view_proj * vec4<f32>(p, 1.0);
        o.depth = clamp(clip.z / clip.w, 0.0, 1.0);
    } else if (marching) {
        // Over the limb the cloud tops still show against space.
        col = marched_view(ro, rd, 1e30, sun);
    }
    let air = atmosphere(ro, rd, t_end, sun);
    let ground_hit = t_end < 1e29;
    if (!ground_hit && air.a <= 0.0) { discard; }
    col = col * (1.0 - air.a * 0.5) + air.rgb;
    let alpha = select(air.a, 1.0, ground_hit);
    o.colour = vec4<f32>(col * W.look.x, alpha);
    return o;
}
