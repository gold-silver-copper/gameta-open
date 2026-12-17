// A complete grid, jittered each frame. Reconstruct from this frame alone
// on a cut or a disocclusion. History adds detail; it never fills holes in
// the sampling pattern. Keep depth separate from premultiplied coverage so
// the sky can be drawn at full resolution even through a subpixel gap.
struct Cam {
    eye: vec4<f32>,
    fwd: vec4<f32>, // w: tan(half fov)
    right: vec4<f32>,
    up: vec4<f32>,
};
struct R {
    cur: Cam,
    prev: Cam,
    // History size; active march viewport (not its allocation).
    size: vec4<f32>,
    // x: world aspect (negative for the old field), y: history valid,
    // zw: jitter in march pixels.
    misc: vec4<f32>,
};
@group(0) @binding(0) var<uniform> r: R;
@group(0) @binding(1) var low: texture_2d<f32>;
@group(0) @binding(2) var hist: texture_2d<f32>;
@group(0) @binding(3) var lin: sampler;
@group(0) @binding(4) var depth_hist: texture_2d<f32>;

struct Resolved {
    @location(0) colour: vec4<f32>,
    @location(1) depth: f32,
}

@vertex
fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    return fullscreen(i);
}

@fragment
fn fs(@builtin(position) frag: vec4<f32>) -> Resolved {
    let uv = frag.xy / r.size.xy;
    let world = r.misc.x > 0.0;
    let aspect = select(r.size.x / r.size.y, r.misc.x, world);
    let at = uv * r.size.zw - r.misc.zw;
    let base = vec2<i32>(floor(at));
    let top = vec2<i32>(r.size.zw) - 1;
    // A smooth reconstruction for new pixels, a narrower filter for the
    // samples that refine settled ones. A distant sample carries little
    // weight, but the soft footprint always reaches the nearest ray.
    let radius = max(vec2<f32>(0.55) * r.size.zw / r.size.xy, vec2<f32>(0.22));
    var soft = vec4<f32>(0.0);
    var weight = 0.0;
    var sharp = vec4<f32>(0.0);
    var confidence = 0.0;
    var m1 = vec4<f32>(0.0);
    var m2 = vec4<f32>(0.0);
    var n = 0.0;
    var nearest = 1e30;
    var depth = 0.0;
    for (var dy = -1; dy <= 1; dy++) {
        for (var dx = -1; dx <= 1; dx++) {
            let q = base + vec2<i32>(dx, dy);
            if any(q < vec2<i32>(0)) || any(q > top) { continue; }
            let c = textureLoad(low, q, 0);
            // 0: safely inside mesh cover. Negative: sky, a real sample
            // of zero coverage. Neither is a black surface.
            if c.a == 0.0 { continue; }
            let sample = select(vec4<f32>(0.0), vec4<f32>(c.rgb, 1.0), c.a > 0.0);
            let d = vec2<f32>(q) + 0.5 - at;
            let d2 = dot(d, d);
            let w = exp(-2.5 * d2);
            soft += sample * w;
            weight += w;
            let f = exp(-0.5 * dot(d / radius, d / radius));
            sharp += sample * f;
            confidence += f;
            m1 += sample;
            m2 += sample * sample;
            n += 1.0;
            // Never interpolate two depths across a silhouette.
            if d2 < nearest {
                nearest = d2;
                depth = abs(c.a);
            }
        }
    }
    if n == 0.0 { return Resolved(vec4<f32>(0.0), 0.0); }
    var out = soft / weight;
    if r.misc.y < 0.5 { return Resolved(out, depth); }

    let th = r.cur.fwd.w;
    let dir = normalize(r.cur.fwd.xyz + r.cur.right.xyz * (uv.x * 2.0 - 1.0) * th
        + r.cur.up.xyz * (1.0 - uv.y * 2.0) * th / aspect);
    let v = (r.cur.eye.xyz - r.prev.eye.xyz) + dir * (depth / DEPTH);
    let z = dot(v, r.prev.fwd.xyz);
    if z <= 0.025 { return Resolved(out, depth); }
    let puv = 0.5 + vec2<f32>(dot(v, r.prev.right.xyz), -dot(v, r.prev.up.xyz) * aspect)
        * (0.5 / (z * r.prev.fwd.w));
    if any(puv < vec2<f32>(0.0)) || any(puv >= vec2<f32>(1.0)) {
        return Resolved(out, depth);
    }
    let old_z = textureLoad(depth_hist, vec2<i32>(puv * r.size.xy), 0).r;
    let moved = length((puv - uv) * r.size.xy);
    let expected = length(v) * DEPTH;
    // A still view alternating between a strand and its background needs
    // both. Once moving, reject other surfaces and clip carried colour.
    if old_z > 0.0 && (moved < 0.5 || abs(old_z - expected) < 0.05 * expected + DEPTH) {
        var held = textureSampleLevel(hist, lin, puv, 0.0);
        if moved >= 0.5 {
            let mean = m1 / n;
            let sd = sqrt(max(m2 / n - mean * mean, vec4<f32>(0.0)));
            held = clamp(held, mean - sd * 2.0, mean + sd * 2.0);
        }
        let fresh = select(out, sharp / max(confidence, 1e-5), confidence > 0.02);
        let gain = select(0.14, 0.38, world);
        let floor_weight = select(0.004, 0.08, moved >= 0.5);
        out = mix(held, fresh, clamp(gain * confidence, floor_weight, 0.5));
    }
    return Resolved(out, depth);
}
