// Motes, stateless (each a hash of its index and the clock): snow falling
// round the eye, embers rising off the belfry, golden dust adrift in the
// nave. Additive, depth-tested against the world, not written.

import package::engine::math::sat;
import package::engine::hash::hash13;
import package::engine::view::eng;
import package::common::{P, BELFRY};

const N_SNOW: u32 = 16000u;
const N_EMBER: u32 = 4000u;
const N_DUST: u32 = 4000u;

struct MOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) colour: vec3<f32>,
};

fn h3(i: u32, k: f32) -> vec3<f32> {
    let f = f32(i);
    return vec3<f32>(hash13(vec3<f32>(f, k, 1.0)), hash13(vec3<f32>(f, k, 2.0)), hash13(vec3<f32>(f, k, 3.0)));
}

@vertex
fn vs_mote(@builtin(vertex_index) vi: u32, @builtin(instance_index) ii: u32) -> MOut {
    var o: MOut;
    o.pos = vec4<f32>(2.0, 2.0, 2.0, 1.0);
    o.uv = vec2<f32>(0.0);
    o.colour = vec3<f32>(0.0);
    var corners = array<vec2<f32>, 6>(
        vec2<f32>(-1.0, -1.0), vec2<f32>(1.0, -1.0), vec2<f32>(1.0, 1.0),
        vec2<f32>(-1.0, -1.0), vec2<f32>(1.0, 1.0), vec2<f32>(-1.0, 1.0));
    let corner = corners[vi % 6u];
    let t = eng.clock.x;
    let eye = eng.eye.xyz;
    var pos = vec3<f32>(0.0);
    var size = 0.02;
    var col = vec3<f32>(0.0);
    if (ii < N_SNOW) {
        if (f32(ii) >= P.motes.x * f32(N_SNOW)) {
            return o;
        }
        let h = h3(ii, 0.0);
        let box = vec3<f32>(36.0, 24.0, 36.0);
        let drift = vec3<f32>(sin(t * 0.7 + h.x * 30.0) * 0.5 + t * 0.35, -t * (0.9 + 0.5 * h.y), cos(t * 0.5 + h.z * 20.0) * 0.5);
        pos = eye + (fract((h * box + drift - eye) / box) - 0.5) * box;
        size = 0.018 + 0.02 * h.z;
        col = vec3<f32>(0.85, 0.92, 1.1) * 0.35;
    } else if (ii < N_SNOW + N_EMBER) {
        let i = ii - N_SNOW;
        if (f32(i) >= P.motes.y * f32(N_EMBER)) {
            return o;
        }
        let h = h3(i, 5.0);
        let rise = fract(h.y + t * 0.03 * (0.6 + h.x));
        let y = 8.0 + rise * 34.0;
        let spread = 2.5 + rise * 26.0;
        let a = h.z * 6.2831 + t * 0.15 * (h.x - 0.5);
        pos = vec3<f32>(BELFRY.x + cos(a) * spread * h.x, y, BELFRY.y + sin(a) * spread * h.x);
        size = 0.02 + 0.025 * h.z;
        let fade = sat(rise * 8.0) * sat((1.0 - rise) * 3.0);
        let flick = 0.6 + 0.4 * sin(t * 9.0 + h.x * 50.0);
        col = mix(vec3<f32>(2.8, 1.5, 0.45), vec3<f32>(2.4, 0.7, 0.15), h.y) * fade * flick * (1.0 + P.pulse.x);
    } else {
        let i = ii - N_SNOW - N_EMBER;
        if (i >= N_DUST || f32(i) >= P.motes.z * f32(N_DUST)) {
            return o;
        }
        let h = h3(i, 9.0);
        let k = i32(P.church.w + 0.5);
        let a = P.frames[2 * k];
        let b = P.frames[2 * k + 1];
        let lo = vec3<f32>(a.x - a.z + 0.3, 0.3, a.y - a.w + 0.3);
        let span = vec3<f32>(2.0 * a.z - 0.6, b.x - 0.5, 2.0 * a.w - 0.6);
        let drift = vec3<f32>(sin(t * 0.13 + h.x * 9.0) * 0.4, t * 0.05 * (h.y - 0.3), cos(t * 0.11 + h.z * 7.0) * 0.4);
        pos = lo + fract(h + drift / span) * span;
        size = 0.006 + 0.008 * h.z;
        let tw = 0.5 + 0.5 * sin(t * 2.0 + h.x * 40.0);
        col = vec3<f32>(2.2, 1.4, 0.55) * tw * (0.6 + 0.8 * P.pulse.z);
    }
    let clip = eng.view_proj * vec4<f32>(pos, 1.0);
    if (clip.w <= 0.05) {
        return o;
    }
    let focal = eng.viewport.y * 0.5 / tan(eng.lens.z * 0.5);
    let px = max(size * focal / clip.w, 1.1) * P.motes.w * eng.viewport.y / 1080.0;
    // Tiny motes keep their light but shrink below a pixel as dimness.
    let dim = sat(size * focal / clip.w / 1.1);
    o.pos = vec4<f32>(clip.xy + corner * px * 2.0 * eng.viewport.zw * clip.w, clip.z, clip.w);
    o.uv = corner;
    o.colour = col * (0.35 + 0.65 * dim);
    return o;
}

@fragment
fn fs_mote(in: MOut) -> @location(0) vec4<f32> {
    let r2 = dot(in.uv, in.uv);
    if (r2 > 1.0) {
        discard;
    }
    let a = exp(-r2 * 3.5);
    return vec4<f32>(in.colour * a, a);
}
