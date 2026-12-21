// Midtown Manhattan at night: extruded OpenStreetMap buildings with lit
// windows and crown lights, streets full of traffic, a LIDAR sweep and a
// height colouring. One unit is 100 m; the engine's camera is in metres.

import package::common::{lin3, turbo};
import package::engine::hash::hash13;
import package::engine::math::sat;
import package::engine::view::eng;
import package::scene::V;

const CITY_UNIT: f32 = 100.0;

fn city_eye() -> vec3<f32> { return eng.eye.xyz / CITY_UNIT; }

struct CIn {
    @location(0) pos: vec4<f32>,
    @location(1) normal: vec4<f32>,
    @location(2) uv: vec4<f32>,
};

struct COut {
    @builtin(position) clip: vec4<f32>,
    @location(0) wpos: vec3<f32>,
    @location(1) n: vec3<f32>,
    @location(2) uv: vec3<f32>,
    @location(3) @interpolate(flat) ks: vec2<f32>,
};

@vertex
fn vs_city(v: CIn) -> COut {
    var o: COut;
    o.clip = eng.view_proj * vec4<f32>(v.pos.xyz * CITY_UNIT, 1.0);
    o.wpos = v.pos.xyz;
    o.n = v.normal.xyz;
    o.uv = v.uv.xyz;
    o.ks = vec2<f32>(v.pos.w, v.normal.w);
    return o;
}

fn city_fog(c: vec3<f32>, wpos: vec3<f32>) -> vec3<f32> {
    let d = length(wpos - city_eye());
    let f = 1.0 - exp(-d * 0.035);
    // Light pollution glows low over the city and fades out past it.
    let glow = exp(-length(wpos.xz) * 0.05);
    let haze = mix(vec3<f32>(0.004, 0.005, 0.012), vec3<f32>(0.04, 0.022, 0.016), glow * exp(-max(wpos.y, 0.0) * 0.3));
    return mix(c, haze, f);
}

@fragment
fn fs_city(in: COut) -> @location(0) vec4<f32> {
    let t = eng.clock.x;
    let kind = in.ks.x;
    let seed = in.ks.y;
    let n = normalize(in.n);
    let moon = normalize(vec3<f32>(-0.4, 0.7, -0.35));
    let ambient = 0.04 + 0.12 * sat(dot(n, moon));
    // Window cells, filtered: far away they blend to an average glow.
    let cu = in.uv.x / 3.2;
    let cv = in.uv.y / 3.7;
    let fw = max(fwidth(cu), fwidth(cv));
    let h = in.uv.z;
    var col = vec3<f32>(0.0);
    var emit = vec3<f32>(0.0);
    if (kind < 0.5) {
        let concrete = vec3<f32>(0.03, 0.03, 0.04) * (0.6 + 0.8 * seed);
        col = concrete * ambient * 3.0;
        let floor_i = floor(cv);
        let col_i = floor(cu);
        let r = hash13(vec3<f32>(floor_i, col_i, seed * 977.0));
        let flick = hash13(vec3<f32>(floor_i, col_i, floor(t * 0.4 + r * 7.0)));
        let busy = 0.35 + 0.35 * seed;
        let lit = step(1.0 - busy, r) * step(0.08, flick);
        let warm = mix(vec3<f32>(1.0, 0.72, 0.42), vec3<f32>(0.65, 0.8, 1.0), step(0.8, hash13(vec3<f32>(col_i, floor_i, 3.0 + seed))));
        let f = fract(vec2<f32>(cu, cv));
        let pane = step(0.15, f.x) * step(f.x, 0.85) * step(0.22, f.y) * step(f.y, 0.82);
        let near = 1.0 - smoothstep(0.25, 0.7, fw);
        let detail = pane * lit;
        let avg = 0.22 * busy;
        let win = mix(avg, detail, near) * step(cv, h / 3.7 - 0.6);
        emit = warm * win * (0.8 + 1.2 * r);
        // Crown lights on the towers.
        if (h > 240.0 && in.uv.y > h - 14.0) {
            let hue_ = mix(vec3<f32>(0.7, 0.25, 1.0), vec3<f32>(0.15, 0.6, 1.0), seed);
            emit = emit + hue_ * (1.0 + 0.6 * sin(t * 1.5 + seed * 20.0) + V.env.w * 2.0) * 1.2;
        }
    } else if (kind < 1.5) {
        col = vec3<f32>(0.03, 0.03, 0.035) * ambient * 6.0;
        if (h > 120.0) {
            let blink = step(0.5, fract(t * 0.7 + seed));
            let beacon = 1.0 - smoothstep(1.5, 3.0, length(fract(in.uv.xy / 30.0) - 0.5) * 30.0);
            emit = vec3<f32>(1.0, 0.05, 0.03) * blink * beacon * 6.0;
        }
    } else {
        // Ground: asphalt with a faint block grid.
        let gp = abs(fract(in.uv.xy / 80.0) - 0.5);
        let line_ = 1.0 - smoothstep(0.0, 0.02, min(gp.x, gp.y));
        col = vec3<f32>(0.004, 0.004, 0.006) + line_ * 0.004;
        emit = vec3<f32>(0.25, 0.12, 0.04) * 0.03 * exp(-length(in.wpos.xz) * 0.1);
    }
    // Height colouring: the data view of the same city.
    let hv = V.fx.w;
    if (hv > 0.0 && kind < 1.5) {
        let tc = lin3(turbo(sat(in.uv.y / 420.0)));
        col = mix(col, tc * (0.25 + 0.75 * ambient * 4.0), hv);
        emit = mix(emit, emit * 0.3 + tc * 0.25, hv);
    }
    // LIDAR: a horizontal scan plane rising through the city.
    let lid = V.fx2.x;
    if (lid > 0.0) {
        let scan = fract(t * 0.12) * 5.0;
        let dy = in.wpos.y - scan;
        let band = exp(-abs(dy) * 60.0);
        let pts = step(length(fract(in.wpos.xz * 12.0 + in.wpos.y * 7.0) - 0.5), 0.12) * step(dy, 0.0) * exp(dy * 1.5);
        emit = emit + vec3<f32>(0.2, 1.0, 0.9) * (band * 4.0 + pts * 0.8) * lid;
    }
    let out = city_fog(col + emit, in.wpos);
    return vec4<f32>(out, 1.0);
}

struct RIn {
    @location(0) pos: vec4<f32>,
    @location(1) info: vec4<f32>,
};

struct ROut {
    @builtin(position) clip: vec4<f32>,
    @location(0) wpos: vec3<f32>,
    @location(1) dist: f32,
    @location(2) @interpolate(flat) info: vec2<f32>,
};

@vertex
fn vs_road(v: RIn) -> ROut {
    var o: ROut;
    o.clip = eng.view_proj * vec4<f32>(v.pos.xyz * CITY_UNIT, 1.0);
    o.wpos = v.pos.xyz;
    o.dist = v.pos.w;
    o.info = v.info.xy;
    return o;
}

@fragment
fn fs_road(in: ROut) -> @location(0) vec4<f32> {
    let t = eng.clock.x;
    let road = in.info.x;
    let seed = in.info.y;
    // Sodium street light, then cars both ways: white heads, red tails.
    let sodium = vec3<f32>(1.0, 0.55, 0.2) * (0.2 + 0.12 * road);
    let spacing = 26.0 + seed * 30.0 - road * 4.0;
    let speed = 9.0 + road * 4.0;
    let a = fract((in.dist - t * speed) / spacing + seed);
    let b = fract((in.dist + t * speed * 0.9) / (spacing * 1.3) + seed * 3.0);
    let head = smoothstep(0.82, 0.9, a) * (1.0 - smoothstep(0.9, 0.98, a));
    let tail = smoothstep(0.82, 0.9, b) * (1.0 - smoothstep(0.9, 0.98, b));
    var c = sodium + vec3<f32>(1.0, 0.95, 0.85) * head * 4.0 + vec3<f32>(1.0, 0.08, 0.04) * tail * 3.0;
    c = c * (1.0 - V.fx.w * 0.5);
    let d = length(in.wpos - city_eye());
    return vec4<f32>(c * exp(-d * 0.03), 1.0);
}
