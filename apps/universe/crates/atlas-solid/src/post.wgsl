// After the march: the resolve (temporal anti-aliasing: jittered frames
// gathered into a history) and the finish (bloom, into the picture's place).

struct P {
    // The history's size, where the picture goes on the frame (pixels), and
    // how much of the new frame the history takes (1: a fresh start).
    size: vec2<f32>,
    off: vec2<f32>,
    jit: vec2<f32>,
    fresh: f32,
    // 1 while nothing changes: the history gathers without being clamped.
    still: f32,
    // The part of the march texture drawn this frame (pixels).
    src: vec2<f32>,
    pad: vec2<f32>,
};
@group(0) @binding(0) var<uniform> p: P;
@group(0) @binding(1) var pic: texture_2d<f32>;
@group(0) @binding(2) var smp: sampler;
@group(0) @binding(3) var hist: texture_2d<f32>;

@vertex
fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> { return fullscreen(i); }

fn ycocg(c: vec3<f32>) -> vec3<f32> {
    return vec3<f32>(0.25 * c.r + 0.5 * c.g + 0.25 * c.b, 0.5 * c.r - 0.5 * c.b, -0.25 * c.r + 0.5 * c.g - 0.25 * c.b);
}
fn rgb(c: vec3<f32>) -> vec3<f32> {
    return vec3<f32>(c.x + c.y - c.z, c.x + c.z, c.x - c.y - c.z);
}

// The march at `x` (march pixels), kept inside what was drawn.
fn cur(x: vec2<f32>) -> vec4<f32> {
    let c = clamp(x, vec2<f32>(0.5), p.src - 0.5);
    return textureSampleLevel(pic, smp, c / p.size, 0.0);
}

@fragment
fn resolve(@builtin(position) frag: vec4<f32>) -> @location(0) vec4<f32> {
    let x = frag.xy * p.src / p.size - p.jit;
    let c = cur(x);
    let h0 = textureLoad(hist, vec2<i32>(frag.xy), 0);
    if (p.still > 0.5) {
        return mix(h0, c, p.fresh);
    }
    // While things move, the history may only be what the new frame round
    // this pixel could be: what moved leaves no ghost.
    var m1 = vec3<f32>(0.0);
    var m2 = vec3<f32>(0.0);
    var lo = c;
    var hi = c;
    for (var j = -1; j <= 1; j++) {
        for (var i = -1; i <= 1; i++) {
            let s = cur(x + vec2<f32>(f32(i), f32(j)));
            let y = ycocg(s.rgb);
            m1 += y;
            m2 += y * y;
            lo = min(lo, s);
            hi = max(hi, s);
        }
    }
    let mean = m1 / 9.0;
    let dev = sqrt(max(m2 / 9.0 - mean * mean, vec3<f32>(0.0)));
    let h = clamp(vec4<f32>(rgb(clamp(ycocg(h0.rgb), mean - dev, mean + dev)), h0.a), lo, hi);
    let wrong = clamp(length(h0.rgb - h.rgb) * 6.0, 0.0, 1.0);
    return mix(h, c, mix(p.fresh, 1.0, wrong));
}

@fragment
fn finish(@builtin(position) frag: vec4<f32>) -> @location(0) vec4<f32> {
    let uv = (frag.xy - p.off) / p.size;
    var c = textureSampleLevel(hist, smp, uv, 0.0).rgb;
    // Bloom: what is bright spills a soft glow round itself.
    var glow = vec3<f32>(0.0);
    let k = max(p.size.y / 800.0, 0.5);
    for (var i = 0; i < 12; i++) {
        let a = f32(i) * 0.5236;
        for (var r = 1; r <= 3; r++) {
            let o = vec2<f32>(cos(a), sin(a)) * f32(r) * 5.0 * k / p.size;
            let s = textureSampleLevel(hist, smp, uv + o, 0.0).rgb;
            glow += max(s - vec3<f32>(0.55), vec3<f32>(0.0)) / f32(r);
        }
    }
    c += glow * 0.07;
    // A soft vignette into the panel's edge.
    let e = uv * (1.0 - uv);
    c *= mix(0.75, 1.0, smoothstep(0.0, 0.06, min(e.x, e.y)));
    return vec4<f32>(c, 1.0);
}
