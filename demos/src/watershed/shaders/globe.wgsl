// The Earth as a dark stage for its rivers, traced per pixel from the
// engine's view: today's elevation as shaded relief (Terrarium), a faint
// wash of Blue Marble colour, the sea near black over its depths, a thin
// blue rim of air. It writes depth, so rivers on the far side hide.

import package::engine::math::{PI, TAU, sat, rsi};
import package::engine::view::{eng, ray};

struct Globe {
    // Exposure, Blue Marble wash (0..1), relief, atmosphere.
    look: vec4<f32>,
    // Land tint (rgb) and the sea's brightness.
    tint: vec4<f32>,
};

@group(1) @binding(0) var<uniform> G: Globe;
@group(1) @binding(1) var elev: texture_2d<f32>;
@group(1) @binding(2) var day: texture_2d<f32>;
@group(1) @binding(3) var smp: sampler;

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

fn uv_of(n: vec3<f32>) -> vec2<f32> {
    let lon = atan2(n.x, n.z);
    let lat = asin(clamp(n.y, -1.0, 1.0));
    return vec2<f32>(lon / TAU + 0.5, 0.5 - lat / PI);
}

fn h_at(uv: vec2<f32>) -> f32 {
    return textureSampleLevel(elev, smp, uv, 0.0).r;
}

struct FOut {
    @location(0) colour: vec4<f32>,
    @builtin(frag_depth) depth: f32,
};

@fragment
fn fs_globe(in: VOut) -> FOut {
    let rd = ray(in.ndc);
    let ro = eng.eye.xyz;
    let sun = normalize(eng.sun.xyz);
    let hit = rsi(ro, rd, 1.0);
    var o: FOut;
    o.depth = eng.lens.w;
    var col = vec3<f32>(0.0);
    var alpha = 0.0;
    if (hit.x < hit.y && hit.y > 0.0) {
        let t = max(hit.x, 0.0);
        let p = ro + rd * t;
        let n = normalize(p);
        let uv = uv_of(n);
        let h = h_at(uv);
        // Relief: the slope from the neighbouring texels, steepened.
        let size = vec2<f32>(textureDimensions(elev));
        let e = 1.0 / size;
        let hx = h_at(uv + vec2<f32>(e.x, 0.0)) - h_at(uv - vec2<f32>(e.x, 0.0));
        let hy = h_at(uv - vec2<f32>(0.0, e.y)) - h_at(uv + vec2<f32>(0.0, e.y));
        let cell = 2.0 * PI * 6371000.0 / size.x;
        let east = normalize(vec3<f32>(n.z, 0.0, -n.x) + vec3<f32>(1e-6, 0.0, 0.0));
        let north = cross(n, east);
        let k = G.look.z / (2.0 * cell * max(cos(asin(clamp(n.y, -1.0, 1.0))), 0.1));
        let land = h > 0.0;
        let slope = select(vec2<f32>(hx, hy) * k * 0.15, vec2<f32>(hx, hy) * k, land);
        let sn = normalize(n - east * slope.x - north * slope.y);
        let lit = sat(dot(sn, sun) * 0.9 + 0.12);
        let bm = textureSampleLevel(day, smp, uv, 0.0).rgb;
        if (land) {
            let rock = G.tint.rgb * (0.6 + 0.4 * sat(h / 3000.0));
            col = mix(rock, bm, G.look.y) * lit;
        } else {
            let depth = sat(-h / 6000.0);
            col = mix(vec3<f32>(0.03, 0.07, 0.12), vec3<f32>(0.004, 0.01, 0.025), depth) * G.tint.w * (0.4 + 0.6 * lit);
        }
        let clip = eng.view_proj * vec4<f32>(p, 1.0);
        o.depth = clamp(clip.z / clip.w, 0.0, 1.0);
        alpha = 1.0;
        // The limb's air on the disc.
        let rim = pow(1.0 - sat(dot(n, -rd)), 3.0);
        col = col + vec3<f32>(0.15, 0.35, 0.9) * rim * 0.25 * G.look.w * sat(dot(n, sun) + 0.5);
    } else {
        // The halo of air beyond the limb.
        let b = dot(ro, rd);
        let closest = length(ro - rd * b);
        let glow = exp(-max(closest - 1.0, 0.0) * 55.0) * step(0.0, -b);
        col = vec3<f32>(0.12, 0.3, 0.85) * glow * 0.35 * G.look.w;
        alpha = sat(glow);
        if (glow < 0.002) { discard; }
    }
    o.colour = vec4<f32>(col * G.look.x, alpha);
    return o;
}
