// The world image enlarged onto the picture by a whole number: each of the
// picture's pixels shows the image's pixel it falls in, no filtering.

struct Up {
    // How many of the picture's pixels a pixel of the image takes, where
    // in the image the picture's top left falls (the picture's pixels),
    // the image's size used, and whether the picture stores what it is
    // given (it is not an sRGB format), so the image is encoded here.
    k: i32,
    ox: i32,
    oy: i32,
    w: i32,
    h: i32,
    linear_target: i32,
    pad1: i32,
    pad2: i32,
}

@group(0) @binding(0) var image: texture_2d<f32>;
@group(0) @binding(1) var<uniform> up: Up;

@vertex
fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    return fullscreen(i);
}

@fragment
fn fs(@builtin(position) at: vec4<f32>) -> @location(0) vec4<f32> {
    let s = vec2<i32>(floor(at.xy)) + vec2<i32>(up.ox, up.oy);
    let p = clamp(s / up.k, vec2<i32>(0, 0), vec2<i32>(up.w - 1, up.h - 1));
    let c = textureLoad(image, p, 0).rgb;
    return vec4<f32>(select(c, srgb_encode(c), up.linear_target != 0), 1.0);
}
