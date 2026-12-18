// Temporal reconstruction: the march, drawn at a share of the window (a
// share of at most a 1080p screen's pixels, in the window's shape) with a
// sub-pixel jitter that changes every frame, is upsampled here and blended
// with the last frame's picture carried through the camera's motion (each
// pixel's world point, from the marched depth, projected into the last
// view). History is clamped to the current neighbourhood and dropped where
// the depth disagrees, so it does not ghost; still detail and edges settle
// over frames instead of shimmering.

struct Cam {
    eye: vec4<f32>,
    // Forward; w: tan(half fov).
    fwd: vec4<f32>,
    right: vec4<f32>,
    up: vec4<f32>,
};
struct R {
    cur: Cam,
    prev: Cam,
    // Window w, h; march w, h.
    size: vec4<f32>,
    // x: unused, y: 1 if history is valid, z, w: this frame's jitter (march pixels).
    misc: vec4<f32>,
    // The haze's colour, and how far off it stands (alpha, as depth).
    haze: vec4<f32>,
};
@group(0) @binding(0) var<uniform> r: R;
@group(0) @binding(1) var low: texture_2d<f32>;
@group(0) @binding(2) var hist: texture_2d<f32>;
@group(0) @binding(3) var lin: sampler;

@vertex
fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    return fullscreen(i);
}

// Temporal super-resolution: each window pixel takes this frame's
// jittered march samples by how near they fell to its centre (a pixel no
// sample came near keeps its history), so a still view converges to the
// window's own detail; history is clipped to the samples' mean and spread.
@fragment
fn fs(@builtin(position) frag: vec4<f32>) -> @location(0) vec4<f32> {
    let w = r.size.x;
    let h = r.size.y;
    let uv = frag.xy / vec2<f32>(w, h);
    let ratio = r.size.zw / r.size.xy;
    // This pixel's centre in march pixels, and the samples round it.
    let l = frag.xy * ratio;
    let jit = r.misc.zw;
    let lsize = vec2<i32>(r.size.zw);
    let base = vec2<i32>(floor(l - jit));
    var sum = vec3<f32>(0.0);
    var wsum = 0.0;
    var m1 = vec3<f32>(0.0);
    var near_t = 3.4e38;
    // The samples marched this frame: the far world's march takes each
    // pixel in turn (alpha -1 where it did not this frame), and marches
    // nothing the chunks hide (alpha 0).
    var n = 0.0;
    var hidden = 0.0;
    let turn = i32(r.misc.x);
    let slot = vec2<i32>(turn % FAR_BLOCK, turn / FAR_BLOCK);
    let inv_two_sigma2 = 0.5 * (ratio.x * ratio.x) / (1.1 * 1.1);
    for (var dy = -1; dy <= 1; dy++) {
        for (var dx = -1; dx <= 1; dx++) {
            let q = clamp(base + vec2<i32>(dx, dy), vec2<i32>(0), lsize - vec2<i32>(1));
            if (!all((q % FAR_BLOCK) == slot)) {
                continue;
            }
            let c = textureLoad(low, q / FAR_BLOCK, 0);
            if (c.a <= 0.0) {
                hidden += f32(c.a == 0.0);
                continue;
            }
            n += 1.0;
            // Where this sample fell, in window pixels from this centre.
            let at = (vec2<f32>(q) + vec2<f32>(0.5) + jit) / ratio;
            let d = at - frag.xy;
            let wk = exp(-dot(d, d) * inv_two_sigma2);
            sum += c.rgb * wk;
            wsum += wk;
            m1 += c.rgb;
            near_t = min(near_t, c.a / DEPTH);
        }
    }
    if (n == 0.0) {
        // All hidden by the chunks (they are drawn over this): nothing.
        // None marched this frame: the history, carried to where what it
        // showed is now.
        if (hidden > 0.0) { return vec4<f32>(0.0); }
        // Not marched yet and no history (a cut, or newly in view): the
        // haze's colour, far off, until its turn comes.
        let haze = vec4<f32>(r.haze.rgb, r.haze.a);
        if (r.misc.y < 0.5) { return haze; }
        let here = textureSampleLevel(hist, lin, uv, 0.0);
        if (here.a <= 0.0) { return haze; }
        let th0 = r.cur.fwd.w;
        let dir0 = normalize(r.cur.fwd.xyz + r.cur.right.xyz * (uv.x * 2.0 - 1.0) * th0 + r.cur.up.xyz * (1.0 - uv.y * 2.0) * th0 * h / w);
        let v0 = r.cur.eye.xyz + dir0 * (here.a / DEPTH) - r.prev.eye.xyz;
        let z0 = dot(v0, r.prev.fwd.xyz);
        if (z0 > 0.025 && here.a > 0.0) {
            let pth0 = r.prev.fwd.w;
            let p0 = vec2<f32>(
                dot(v0, r.prev.right.xyz) / (z0 * pth0) * 0.5 + 0.5,
                0.5 - dot(v0, r.prev.up.xyz) / (z0 * pth0 * h / w) * 0.5,
            );
            if (all(p0 >= vec2<f32>(0.0)) && all(p0 <= vec2<f32>(1.0))) {
                let was = textureSampleLevel(hist, lin, p0, 0.0);
                if (was.a > 0.0) { return was; }
            }
        }
        return haze;
    }
    let mean = m1 / n;
    let soft = vec4<f32>(mean, near_t * DEPTH);
    var cur = soft.rgb;
    if (wsum > 0.02) { cur = sum / wsum; }
    var out = soft.rgb;
    if (r.misc.y > 0.5) {
        let th = r.cur.fwd.w;
        let dir = normalize(r.cur.fwd.xyz + r.cur.right.xyz * (uv.x * 2.0 - 1.0) * th + r.cur.up.xyz * (1.0 - uv.y * 2.0) * th * h / w);
        // The nearest surface round the pixel carries it: edges hold.
        let x = r.cur.eye.xyz + dir * near_t;
        let v = x - r.prev.eye.xyz;
        let z = dot(v, r.prev.fwd.xyz);
        if (z > 0.025) {
            let pth = r.prev.fwd.w;
            let px = dot(v, r.prev.right.xyz) / (z * pth);
            let py = dot(v, r.prev.up.xyz) / (z * pth * h / w);
            let puv = vec2<f32>(px * 0.5 + 0.5, 0.5 - py * 0.5);
            if (all(puv >= vec2<f32>(0.0)) && all(puv <= vec2<f32>(1.0))) {
                let old = textureSampleLevel(hist, lin, puv, 0.0);
                let dist = length(v);
                // A depth that disagrees is something newly in view, unless
                // the point barely moved on screen: then it is sub-pixel
                // geometry (a lattice's holes on a grazing wall) the jitter
                // hits one frame and misses the next, and the history,
                // clamped, is the answer, not one raw sample.
                let moved = length((puv - uv) * vec2<f32>(w, h));
                if (abs(old.a / DEPTH - dist) < 0.05 * dist + 1.0 || moved < 1.0) {
                    // A far sample replaces what it lands on and fades
                    // into what is round it; nothing else is new here.
                    out = mix(old.rgb, cur, clamp(wsum, 0.0, 1.0));
                }
            }
        }
    }
    return vec4<f32>(out, soft.a);
}
