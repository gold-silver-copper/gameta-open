// HDR to the screen: exposure, a filmic curve, an old print's grade, a vignette,
// a breath of grain, and the red edge of danger.

struct Post {
    params: vec4<f32>,    // exposure, danger, time, hurt
    screen: vec4<f32>,    // w, h, storm, cold
    sun: vec4<f32>,       // sun uv, visibility
    sun_color: vec4<f32>, // rgb, 1 when the target wants encoded colours
};

@group(0) @binding(0) var<uniform> p: Post;
@group(0) @binding(1) var hdr: texture_2d<f32>;
@group(0) @binding(2) var samp: sampler;

struct Out {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs(@builtin(vertex_index) vi: u32) -> Out {
    var o: Out;
    o.clip = fullscreen(vi);
    o.uv = fullscreen_uv(vi);
    return o;
}

@fragment
fn fs(i: Out) -> @location(0) vec4<f32> {
    var c = textureSample(hdr, samp, i.uv).rgb;
    // a soft glow around the brightest things (cheap: a few taps)
    let px = 1.0 / p.screen.xy;
    var glow = vec3<f32>(0.0);
    for (var k = 1; k <= 4; k = k + 1) {
        let r = f32(k * k) * 3.0;
        glow = glow + max(textureSample(hdr, samp, i.uv + vec2<f32>(r, 0.0) * px).rgb - 1.5, vec3<f32>(0.0));
        glow = glow + max(textureSample(hdr, samp, i.uv - vec2<f32>(r, 0.0) * px).rgb - 1.5, vec3<f32>(0.0));
        glow = glow + max(textureSample(hdr, samp, i.uv + vec2<f32>(0.0, r) * px).rgb - 1.5, vec3<f32>(0.0));
        glow = glow + max(textureSample(hdr, samp, i.uv - vec2<f32>(0.0, r) * px).rgb - 1.5, vec3<f32>(0.0));
    }
    c = c + glow * 0.02;
    // sun shafts: march toward the sun gathering the bright sky between,
    // so ridges and clouds cast rays through the haze
    if (p.sun.z > 0.01) {
        let to_sun = p.sun.xy - i.uv;
        var uv = i.uv;
        let stepv = to_sun / 28.0;
        var light = 0.0;
        var decay = 1.0;
        for (var k = 0; k < 28; k = k + 1) {
            uv = uv + stepv;
            let s = textureSample(hdr, samp, clamp(uv, vec2<f32>(0.0), vec2<f32>(1.0))).rgb;
            let bright = max(dot(s, vec3<f32>(0.3, 0.5, 0.2)) - 2.0, 0.0);
            light = light + bright * decay;
            decay = decay * 0.96;
        }
        let near = 1.0 - smoothstep(0.0, 0.9, length(to_sun * vec2<f32>(p.screen.x / p.screen.y, 1.0)));
        c = c + p.sun_color.rgb * light * 0.01 * p.sun.z * near;
    }
    c = c * p.params.x;
    var m = aces(c);
    // an old print: muted colour, warm paper in the lights, cool ink in
    // the shadows, blacks lifted a little like a worn photograph
    let l = dot(m, vec3<f32>(0.299, 0.587, 0.114));
    m = mix(vec3<f32>(l), m, 0.72);
    m = m + vec3<f32>(0.03, 0.012, -0.025) * l + vec3<f32>(-0.006, 0.0, 0.012) * (1.0 - l);
    m = vec3<f32>(0.025, 0.02, 0.015) + m * 0.96;
    // vignette, darker when hurt or freezing
    let d = length(i.uv - 0.5);
    let vig = 1.0 - smoothstep(0.35, 0.9, d) * (0.45 + 0.4 * p.params.w + 0.3 * p.screen.w);
    m = m * vig;
    // danger: the edges bleed red
    m = mix(m, vec3<f32>(0.5, 0.0, 0.0), smoothstep(0.3, 0.8, d) * p.params.y * 0.6);
    // frost creeping in from the corners when cold
    m = mix(m, vec3<f32>(0.85, 0.92, 1.0), smoothstep(0.45, 0.8, d + hash21(floor(i.uv * 200.0)) * 0.1) * p.screen.w * 0.5);
    // The grain is in proportion to the light: the same step added to a dark coat as to
    // bright snow made dark things crawl from frame to frame while snow stood still.
    let lum = dot(m, vec3<f32>(0.2126, 0.7152, 0.0722));
    let grain = (hash21(i.uv * p.screen.xy + p.params.z * 61.0) - 0.5) * 0.04 * (0.08 + 0.92 * lum);
    var out = clamp(m + grain, vec3<f32>(0.0), vec3<f32>(1.0));
    if (p.sun_color.w > 0.5) {
        out = srgb_encode(out);
    }
    return vec4<f32>(out, 1.0);
}
