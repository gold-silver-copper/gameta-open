// The scene, multisampled: each sample is tone mapped before they are averaged, so an edge
// against the bright sky blends as it will be seen rather than in light, where the sky's
// samples outweigh the rest and the edge stays jagged.
@group(0) @binding(1) var hdr: texture_multisampled_2d<f32>;
// The scene's depth, reversed: 0 is the sky.
@group(0) @binding(2) var depth: texture_multisampled_2d<f32>;

@vertex
fn vs_main(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    return fullscreen(i);
}

// Khronos' PBR Neutral curve: colours come out as lit up to the highlights,
// which roll off into white instead of clipping or shifting hue, so the
// desert's sand keeps its colour in the harsh sun. Its toe is a quarter of
// Khronos' own: theirs takes up to 0.04 off every colour, which left shade
// (lit only by the sky and the ground, a few hundredths) black.
fn neutral(c: vec3<f32>) -> vec3<f32> {
    let start = 0.76;
    let desaturation = 0.15;
    let x = min(c.r, min(c.g, c.b));
    let offset = 0.25 * select(0.04, x - 6.25 * x * x, x < 0.08);
    let col = c - offset;
    let peak = max(col.r, max(col.g, col.b));
    if peak < start { return col; }
    let d = 1.0 - start;
    let new_peak = 1.0 - d * d / (peak + d - start);
    let g = 1.0 - 1.0 / (desaturation * (peak - new_peak) + 1.0);
    return mix(col * (new_peak / peak), vec3(new_peak), g);
}

// How far off the scene at pixel `p` is: 1 from 300 m out, 0 inside 80 m, 1
// for the sky. Reversed depth with an infinite far plane is near / distance.
fn far_at(p: vec2<f32>, size: vec2<f32>) -> f32 {
    let z = textureLoad(depth, vec2<i32>(clamp(p, vec2(0.0), size - 1.0)), 0).r;
    return 1.0 - smoothstep(0.1 / 300.0, 0.1 / 80.0, z);
}

// Heat shimmer: air over hot ground bends light that skims it, so what lies
// far off near the horizon wavers. Near things are not looked at through
// enough of that air, so they stay still. Returns the shift in pixels.
fn shimmer(pos: vec2<f32>, size: vec2<f32>) -> vec2<f32> {
    let ndc = vec2(pos.x / size.x * 2.0 - 1.0, 1.0 - pos.y / size.y * 2.0);
    let p = frame.sky_from_clip * vec4(ndc, 1.0, 1.0);
    let dir = normalize(p.xyz / p.w);
    let band = smoothstep(-0.05, -0.012, dir.y) * (1.0 - smoothstep(0.0, 0.006, dir.y));
    if band <= 0.0 { return vec2(0.0); }
    let far = far_at(pos, size);
    if far <= 0.0 { return vec2(0.0); }
    let heat = smoothstep(0.2, 0.6, frame.sun_dir.y);
    let t = frame.wind.z;
    // Noise fixed to the view's direction, so it stays on the land as the
    // eye turns: cells 30 pixels wide and 4 high, rising with the hot air.
    let round = normalize(dir.xz) * 33.0;
    let wobble = vec2(
        cell_noise(round + vec2(dir.y * 250.0, dir.y * 90.0 - t * 7.0)),
        cell_noise(round * 1.3 + vec2(dir.y * 330.0 + 5.0, dir.y * 120.0 - t * 9.0)),
    ) - 0.5;
    let shift = wobble * vec2(3.0, 7.0) * band * far * heat * size.y / 1080.0;
    // A far pixel beside something near must not bring it in: the filtered
    // sample reads the texels round where it lands, so all of them must be
    // far too.
    let low = floor(pos + shift - 0.5) + 0.5;
    let high = low + 1.0;
    let landing = min(
        min(far_at(low, size), far_at(high, size)),
        min(far_at(vec2(low.x, high.y), size), far_at(vec2(high.x, low.y), size)),
    );
    return shift * landing;
}

// The scene's samples per pixel, as the renderer makes them (`shaders::tonemap` sets it, and
// with one sample the textures above are plain 2D ones). Not asked of the texture: GL ES
// has no way to.
const SAMPLES: i32 = 4;

// The scene at texel `t` as it will be seen: each sample tone mapped, then averaged.
fn seen_at(t: vec2<i32>, size: vec2<i32>) -> vec3<f32> {
    let p = clamp(t, vec2(0), size - 1);
    var sum = vec3(0.0);
    for (var s = 0; s < SAMPLES; s++) {
        sum += neutral(textureLoad(hdr, p, s).rgb * frame.sun_colour.w);
    }
    return sum / f32(SAMPLES);
}

// A light grade after the curve: a little more contrast round the middle tones, so the flat
// desert light does not look washed out, and the corners a touch darker, as a lens leaves them.
fn grade(c: vec3<f32>, pos: vec2<f32>, size: vec2<f32>) -> vec3<f32> {
    // In display brightness (about gamma 2.2), where the eye judges middle grey; the output
    // is linear, made sRGB by the target.
    let v = pow(max(c, vec3(0.0)), vec3(1.0 / 2.2));
    let lifted = v * v * (3.0 - 2.0 * v);
    // Only above the shade, so it is not pressed back towards black.
    let contrast = pow(mix(v, lifted, 0.22 * smoothstep(vec3(0.2), vec3(0.45), v)), vec3(2.2));
    let q = (pos / size - 0.5) * vec2(size.x / size.y, 1.0);
    let vignette = 1.0 - 0.22 * smoothstep(0.35, 1.05, length(q));
    return contrast * vignette;
}

@fragment
fn fs_main(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let size = vec2<f32>(textureDimensions(hdr));
    let isize = vec2<i32>(textureDimensions(hdr));
    let shift = shimmer(pos.xy, size);
    var c: vec3<f32>;
    if all(shift == vec2(0.0)) {
        c = seen_at(vec2<i32>(pos.xy), isize);
    } else {
        // Shimmered: the four texels round where it lands, blended.
        let at = pos.xy + shift - 0.5;
        let t = vec2<i32>(floor(at));
        let f = fract(at);
        let top = mix(seen_at(t, isize), seen_at(t + vec2(1, 0), isize), f.x);
        let bottom = mix(seen_at(t + vec2(0, 1), isize), seen_at(t + vec2(1, 1), isize), f.x);
        c = mix(top, bottom, f.y);
    }
    return vec4(grade(c, pos.xy, size), 1.0);
}
