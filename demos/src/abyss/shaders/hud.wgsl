// The instruments: a depth gauge down the right edge through the ocean's
// zones (its scale in step with `gauge_y` in timeline.rs), and a sonar
// scope that pings with the music.

import package::engine::math::{PI, TAU, sat};
import package::engine::hash::hash21;
import package::engine::view::eng;
import package::base::{P, FOut, full, aspect};

@vertex
fn vs_full(@builtin(vertex_index) vi: u32) -> FOut {
    return full(vi);
}

fn gauge_y(d: f32) -> f32 {
    return 0.22 + 0.56 * sqrt(max(d, 0.0) / 11000.0);
}

fn zone_colour(d: f32) -> vec3<f32> {
    if (d < 200.0) { return vec3<f32>(0.3, 1.2, 1.6); }
    if (d < 1000.0) { return vec3<f32>(0.15, 0.5, 1.4); }
    if (d < 4000.0) { return vec3<f32>(0.25, 0.25, 1.1); }
    if (d < 6000.0) { return vec3<f32>(0.45, 0.2, 0.9); }
    return vec3<f32>(0.6, 0.15, 0.6);
}

// Inverse of gauge_y.
fn gauge_depth(y: f32) -> f32 {
    let f = (y - 0.22) / 0.56;
    return f * f * 11000.0;
}

@fragment
fn fs_hud(in: FOut) -> @location(0) vec4<f32> {
    let amt = P.hud.x;
    if (amt <= 0.0) { discard; }
    let ar = aspect();
    // Screen position in heights: x 0..ar, y 0 (top)..1.
    let p = vec2<f32>((in.ndc.x * 0.5 + 0.5) * ar, 0.5 - in.ndc.y * 0.5);
    let px = 1.0 / 1080.0;
    let t = eng.clock.x;
    var c = vec3<f32>(0.0);
    var a = 0.0;

    // ---- the depth gauge
    let gx = ar - 52.0 * px;
    let dx = abs(p.x - gx);
    let depth = P.hud.y;
    if (p.y > 0.215 && p.y < 0.785 && dx < 10.0 * px) {
        let d = gauge_depth(p.y);
        let track = 1.0 - smoothstep(1.5 * px, 2.5 * px, dx);
        let filled = step(d, depth);
        let col = zone_colour(d);
        c = c + col * track * (0.25 + 0.75 * filled);
        a = max(a, track * (0.35 + 0.5 * filled));
        // Ticks at the zone boundaries.
        for (var i = 0; i < 6; i = i + 1) {
            var zs = array<f32, 6>(0.0, 200.0, 1000.0, 4000.0, 6000.0, 11000.0);
            let ty = gauge_y(zs[i]);
            let tick = (1.0 - smoothstep(0.5 * px, 1.5 * px, abs(p.y - ty))) * step(dx, 8.0 * px);
            c = c + vec3<f32>(0.8, 1.0, 1.1) * tick;
            a = max(a, tick * 0.8);
        }
    }
    // The marker: where we are, breathing with the kick.
    let my = gauge_y(depth);
    let md = length(vec2<f32>((p.x - gx) * 0.6, p.y - my));
    let marker = exp(-md / (3.0 * px)) * (1.2 + P.hits.z);
    c = c + zone_colour(depth) * marker * 1.5;
    a = max(a, sat(marker));

    // ---- the sonar scope
    let sc = vec2<f32>(ar - 190.0 * px, 1.0 - 330.0 * px);
    let R = 85.0 * px;
    let q = p - sc;
    let r = length(q);
    if (r < R * 1.05) {
        let green = vec3<f32>(0.2, 1.3, 0.9);
        let fill = 0.22;
        let rings = (1.0 - smoothstep(0.5 * px, 1.5 * px, abs(fract(r / R * 3.0 + 0.5) - 0.5) * R / 3.0)) * 0.5;
        let edge = 1.0 - smoothstep(0.5 * px, 1.5 * px, abs(r - R));
        let cross_ = (1.0 - smoothstep(0.3 * px, 1.0 * px, min(abs(q.x), abs(q.y)))) * 0.3;
        // The sweep turns once a bar.
        let ang = atan2(q.y, q.x);
        let sweep_a = fract(t * 0.5) * TAU - PI;
        let behind = fract((sweep_a - ang) / TAU);
        let sweep = exp(-behind * 7.0) * 0.6;
        // A ping: a ring racing out, and echoes lighting where it passed.
        let age = P.pulse.z;
        let front = age / 0.6 * R;
        let ping = exp(-pow((r - front) / (2.0 * px), 2.0)) * exp(-age * 2.0) * 2.0;
        var echo = 0.0;
        let pid = floor((t - age) * 10.0);
        for (var i = 0; i < 10; i = i + 1) {
            let h = vec2<f32>(hash21(vec2<f32>(pid, f32(i))), hash21(vec2<f32>(f32(i), pid + 3.0)));
            let bp = vec2<f32>(cos(h.x * TAU), sin(h.x * TAU)) * sqrt(h.y) * R * 0.92;
            let lit = step(length(bp), front) * exp(-(age - length(bp) / R * 0.6) * 1.5);
            echo = echo + exp(-length(q - bp) / (1.6 * px)) * lit * 2.0;
        }
        let inside = 1.0 - smoothstep(R - px, R, r);
        let v = (rings + cross_ + sweep + ping + echo) * inside + edge;
        c = c + green * v;
        a = max(a, max(fill * inside, sat(v)));
    }
    return vec4<f32>(c * amt, a * amt);
}
