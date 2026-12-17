// The finish: the resolved HDR picture (the window's size), tone mapped
// (ACES, fitted), graded for the region (exposure, white balance,
// saturation, contrast), with a soft vignette.

struct P {
    // x, y: window size.
    size: vec4<f32>,
    // exposure, saturation, contrast, warmth.
    grade: vec4<f32>,
    // The white balance, a matrix on linear colour (its columns): a
    // region's temperature and tint, as hyper-surf's grade shifts the
    // white point by them. balance0.w >= 0.5 skips sharpen;
    // balance1.w > 0.5 encodes sRGB for a linear target.
    balance0: vec4<f32>,
    balance1: vec4<f32>,
    // w: outline the lips of the mesh in the open landscapes.
    balance2: vec4<f32>,
};
@group(0) @binding(0) var<uniform> post: P;
@group(0) @binding(1) var low: texture_2d<f32>;
@group(0) @binding(2) var low_s: sampler;

@vertex
fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    return fullscreen(i);
}

// How hard the finish sharpens (0 none).
const SHARPEN: f32 = 0.6;

@fragment
fn fs(@builtin(position) frag: vec4<f32>) -> @location(0) vec4<f32> {
    let uv = frag.xy / post.size.xy;
    let c = uv - vec2<f32>(0.5);
    var hdr = textureSample(low, low_s, uv).rgb;
    if post.balance0.w < 0.5 {
        // Sharpen the reconstructed picture: the centre pushed away from its
        // four neighbours' mean, held inside their range (no halos).
        let px = 1.0 / post.size.xy;
        let m = hdr;
        let n0 = textureSample(low, low_s, uv + vec2<f32>(px.x, 0.0)).rgb;
        let n1s = textureSample(low, low_s, uv - vec2<f32>(px.x, 0.0)).rgb;
        let n2s = textureSample(low, low_s, uv + vec2<f32>(0.0, px.y)).rgb;
        let n3 = textureSample(low, low_s, uv - vec2<f32>(0.0, px.y)).rgb;
        let lo = min(min(min(n0, n1s), min(n2s, n3)), m);
        let hi = max(max(max(n0, n1s), max(n2s, n3)), m);
        // Hard on soft detail, backing off where the neighbourhood is already
        // high contrast (there it would only lift speckle).
        let spread = (hi - lo) / (hi + vec3<f32>(0.05));
        let amount = SHARPEN * (1.0 - smoothstep(0.25, 0.7, max(spread.r, max(spread.g, spread.b))));
        hdr = clamp(m + amount * (m - (n0 + n1s + n2s + n3) * 0.25), lo, hi);
    }
    hdr *= post.grade.x;
    let warm = post.grade.w;
    hdr *= vec3<f32>(1.0 + warm, 1.0, 1.0 - warm);
    hdr = max(mat3x3<f32>(post.balance0.xyz, post.balance1.xyz, post.balance2.xyz) * hdr, vec3<f32>(0.0));
    var col = aces(hdr);
    let l = dot(col, vec3<f32>(0.2126, 0.7152, 0.0722));
    col = mix(vec3<f32>(l), col, post.grade.y);
    col = clamp((col - vec3<f32>(0.5)) * post.grade.z + vec3<f32>(0.5), vec3<f32>(0.0), vec3<f32>(1.0));
    // Open sky and stone often share a colour. Ink just the near side of
    // a depth break so a distant bank reads separately from the sky.
    if post.balance2.w > 0.5 {
        let dx = vec2<f32>(max(1.5, post.size.y / 540.0), 0.0) / post.size.xy;
        let dy = vec2<f32>(0.0, max(1.5, post.size.y / 540.0)) / post.size.xy;
        let z = textureSampleLevel(low, low_s, uv, 0.0).a;
        let side = max(textureSampleLevel(low, low_s, uv + dx, 0.0).a,
                       textureSampleLevel(low, low_s, uv - dx, 0.0).a);
        let rise = max(textureSampleLevel(low, low_s, uv + dy, 0.0).a,
                       textureSampleLevel(low, low_s, uv - dy, 0.0).a);
        let lip = smoothstep(1.25, 2.2, max(side, rise) / max(z, 0.0001));
        let edge = mix(vec3<f32>(0.92, 0.88, 0.79), vec3<f32>(0.012, 0.016, 0.04), smoothstep(0.03, 0.18, l));
        col = mix(col, edge, 0.78 * lip);
    }
    let r2 = dot(c, c) * 2.0;
    col *= 1.0 - 0.22 * r2 * r2;
    // A little dither so the sky's long gradients don't band at 8 bits.
    // (in the display's own steps: sRGB, a triangle-shaped noise of one step)
    let n1 = fract(sin(dot(frag.xy, vec2<f32>(12.9898, 78.233))) * 43758.5453);
    let n2 = fract(sin(dot(frag.xy, vec2<f32>(39.3467, 11.135))) * 24634.6345);
    let srgb = pow(max(col, vec3<f32>(0.0)), vec3<f32>(1.0 / 2.2)) + vec3<f32>((n1 + n2 - 1.0) / 255.0);
    col = pow(max(srgb, vec3<f32>(0.0)), vec3<f32>(2.2));
    if post.balance1.w > 0.5 {
        col = srgb_encode(clamp(col, vec3<f32>(0.0), vec3<f32>(1.0)));
    }
    return vec4<f32>(col, 1.0);
}
