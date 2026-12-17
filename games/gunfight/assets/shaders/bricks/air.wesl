import package::shaders::bricks::arith::{noise, to_linear, to_srgb};
import package::shaders::bricks::data::{Pass, SMOKE_TONE, air, view};
import package::shaders::bricks::light::{light_k, point_light, reaches, sky_colour, sun_colour};
import package::shaders::bricks::look::{tone_map};
import package::shaders::bricks::palette::{palette};
import package::shaders::bricks::sight::{in_sight};
import package::shaders::bricks::smoke::{clouds_top, smoke_sigma, smoke_span, transmit};
import package::shaders::bricks::walk::{world_ray};
import package::shaders::bricks::world::{eye};
// ---- the air: smoke and haze, lit, in one grid ----
//
// A grid of cells fixed in the world (`air_m` a side) over what the frame
// shows, from the ground up `air_n` cells. Each frame each cell holds how
// thick the smoke is there (the simulation's clouds) and the light that
// reaches it: the sun's, its ray walked through the world and the smoke,
// so a wall's shadow is dark air and a hole shot through it throws a shaft;
// the sky's, through the smoke over it; and every lamp's, flash's and
// tracer's, each its ray, so a lamp's cone stops at what stands in it. The
// weather's haze is everywhere alike. Each pixel's camera ray, coming down
// from over the cells to what it meets, gathers the light the air it
// crosses scatters toward the camera and loses what it does not let
// through: each light once, in one place.

// Where cell `c` of the region (from its first) keeps its four words: the
// light (linear sRGB, the light's units) and how much the smoke takes per
// metre there.
fn air_slot(c: vec3<i32>) -> u32 {
    return ((u32(c.z) * view.air_h + u32(c.y)) * view.air_w + u32(c.x)) * 4u;
}

// The air pass's cell `g` of the region: its smoke and the light on it.
fn air_cell(g: u32) {
    let n = view.air_w * view.air_h * view.air_n;
    if g >= n {
        return;
    }
    let c = vec3<i32>(i32(g % view.air_w), i32((g / view.air_w) % view.air_h), i32(g / (view.air_w * view.air_h)));
    let o = air_slot(c);
    let p = (vec3<f32>(vec3<i32>(view.air_x, view.air_y, 0) + c) + 0.5) * view.air_m;
    // Smoke too faint to show from over it (less than a hundredth of the
    // light taken over the air's whole height) is not lit, nor drawn.
    var sigma = smoke_sigma(p);
    if sigma * f32(view.air_n) * view.air_m < 0.01 {
        sigma = 0.0;
    }
    // When the air grid is scoped to active smoke clouds (`n_clouds > 0`),
    // skip empty cells outside the smoke plume to avoid tracing shadow rays
    // into clear air or creating a visible rectangular haze box.
    if sigma <= 0.0 && (view.haze <= 0.0 || view.n_clouds > 0u) {
        air[o] = 0.0;
        air[o + 1u] = 0.0;
        air[o + 2u] = 0.0;
        air[o + 3u] = 0.0;
        return;
    }
    let v = p * view.d;
    var light = vec3<f32>(0.0);
    // The sun's: up past the tallest thing, then through the smoke.
    if view.sun > 0.0 {
        let tallest = f32(max(view.tallest_s, view.tallest_d));
        var clear = true;
        if v.z < tallest {
            let up = tallest - v.z;
            let way = vec3<f32>(view.climb_x * up, view.climb_y * up, up);
            clear = world_ray(v, way, 1.0, Pass(false, false, 0u, 0u, false, true)).k < 0;
        }
        if clear {
            let to_sun = vec3<f32>(view.sun_x, view.sun_y, view.sun_z);
            let top = max(clouds_top(), p.z);
            let out = p + to_sun * ((top - p.z) / max(to_sun.z, 0.05) + 0.25);
            light += view.sun * transmit(p, out) * sun_colour();
        }
    }
    // The sky's (the half over it), through the smoke over it.
    light += 0.5 * view.sky * transmit(p, p + vec3<f32>(0.0, 0.0, view.s_sky_up)) * sky_colour();
    // Each light's, its ray walked; the air takes it whatever way it comes.
    let lights = view.n_lamps + view.n_flashes + view.n_streaks;
    for (var k = 0u; k < lights; k++) {
        let l = light_k(k, p);
        if !l.ok {
            continue;
        }
        let toward = normalize(l.at - p + vec3<f32>(0.0, 0.0, 1e-4));
        let e = point_light(p, toward, l.at, l.intensity);
        if e < view.s_cull || !reaches(v, l.at * view.d, l.holder, false) {
            continue;
        }
        light += l.colour * (e * transmit(p, l.at));
    }
    air[o] = light.x;
    air[o + 1u] = light.y;
    air[o + 2u] = light.z;
    air[o + 3u] = sigma;
}

// Where the camera's ray to world pixel `(i, j)` is at height `z` (voxels).
fn camera_at(i: i32, j: i32, z: f32) -> vec3<f32> {
    let e = vec2<f32>(floor(eye()));
    let q = vec2<f32>(f32(i), f32(j));
    return vec3<f32>(q + 0.5 + (e - q) * (z / view.hv), z);
}

// What world pixel `(i, j)` shows through the air over it (`air_over`),
// what its ray met drawn `rgb` (sRGB).
fn through_air(i: i32, j: i32, z: f32, rgb: vec3<f32>) -> vec3<f32> {
    return seen_through(rgb, air_over(i, j, z));
}

// What shows of `rgb` (sRGB as drawn) through air `a` (`air_over`'s).
fn seen_through(rgb: vec3<f32>, a: vec4<f32>) -> vec3<f32> {
    if a.w == 1.0 && all(a.xyz == vec3<f32>(0.0)) {
        return rgb;
    }
    let lin = to_linear(rgb) * a.w + a.xyz;
    return clamp(to_srgb(lin), vec3<f32>(0.0), vec3<f32>(1.0));
}

// The air over world pixel `(i, j)`, its camera's ray coming down from over
// the cells to height `z` (voxels) where it meets what it shows: the light
// the air scatters toward the camera (linear, tone-mapped: xyz) and how
// much of what is under it shows through (w), half a cell at a time. The
// smoke drifts and billows within each cell (a noise fixed to the world,
// carried slowly): the simulation's cells are its shape, not its grain.
// Only air the eyes have in sight is drawn.
fn air_over(i: i32, j: i32, z: f32) -> vec4<f32> {
    let clear = vec4<f32>(0.0, 0.0, 0.0, 1.0);
    if view.air_n == 0u {
        return clear;
    }
    let step = view.air_m * view.d * 0.5;
    var at = f32(view.air_n) * view.air_m * view.d;
    if at <= z {
        return clear;
    }
    // Always clip the ray tightly to the smoke/air bounding box so pixels
    // outside active plumes skip volumetric marching entirely.
    var bottom = z;
    if view.n_clouds > 0u || view.haze <= 0.0 {
        let span = smoke_span(camera_at(i, j, at) / view.d, camera_at(i, j, z) / view.d);
        if span.x >= span.y {
            return clear;
        }
        let top = at;
        at = top + (z - top) * span.x;
        bottom = top + (z - top) * span.y;
    }
    let smoke_own = to_linear(palette(SMOKE_TONE).rgb);
    let haze_own = vec3<f32>(view.haze_r, view.haze_g, view.haze_b);
    let smoke_only = view.n_clouds > 0u;
    var through = 1.0;
    var lit = vec3<f32>(0.0);
    var prev = camera_at(i, j, at);
    loop {
        let next_z = max(at - step, bottom);
        let q = camera_at(i, j, next_z);
        let mid = (prev + q) * 0.5 / view.d;
        let ds = distance(prev, q) / view.d;
        prev = q;
        at = next_z;
        let c = vec3<i32>(floor(mid / view.air_m)) - vec3<i32>(view.air_x, view.air_y, 0);
        if all(c >= vec3<i32>(0)) && c.x < i32(view.air_w) && c.y < i32(view.air_h) && c.z < i32(view.air_n) {
            let o = air_slot(c);
            let sigma_s = air[o + 3u];
            let column = vec2<i32>(floor(mid.xy * view.d));
            let has_air = select(sigma_s > 0.0 || view.haze > 0.0, sigma_s > 0.0, smoke_only);
            if has_air && in_sight(column.x, column.y, mid.z * view.d) {
                // (The grain is the smoke's: the haze alone has none.)
                var s = 0.0;
                if sigma_s > 0.0 {
                    let drift = vec2<f32>(view.time * 0.11, view.time * 0.07);
                    let big = noise(mid.xy / 0.9 + vec2<f32>(mid.z * 1.3, 0.0) + drift, 23);
                    let fine = noise(mid.xy / 0.3 + vec2<f32>(0.0, mid.z * 2.1) - drift * 1.7, 29);
                    let grain = clamp(big * 0.7 + fine * 0.3, 0.0, 1.0);
                    s = sigma_s * smoothstep(0.15, 0.75, grain) * 2.0;
                }
                let h = select(view.haze, 0.0, smoke_only);
                let a = 1.0 - exp(-(s + h) * ds);
                let light = vec3<f32>(air[o], air[o + 1u], air[o + 2u]);
                let own = (smoke_own * s + haze_own * h) / max(s + h, 1e-6);
                lit += through * a * own * light;
                through *= 1.0 - a;
            }
        }
        if at <= bottom || through < 0.01 {
            break;
        }
    }
    return vec4<f32>(tone_map(lit / view.white), through);
}
