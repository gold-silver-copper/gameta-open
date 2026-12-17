// The small picture shown big: each of its pixels a square of k x k screen
// pixels, read one texel at a time, nothing blended on the way up.

struct Blit {
    // x: k; y: 1 when the target stores what it is given (no sRGB encoding).
    how: vec4<f32>,
};

@group(0) @binding(0) var<uniform> blit: Blit;
@group(0) @binding(1) var small: texture_2d<f32>;

@vertex
fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    return fullscreen(i);
}

@fragment
fn fs(@builtin(position) at: vec4<f32>) -> @location(0) vec4<f32> {
    let most = vec2<i32>(textureDimensions(small)) - 1;
    let texel = clamp(vec2<i32>(floor(at.xy / blit.how.x)), vec2<i32>(0), most);
    let colour = textureLoad(small, texel, 0).rgb;
    if blit.how.y > 0.5 {
        return vec4<f32>(srgb_encode(colour), 1.0);
    }
    return vec4<f32>(colour, 1.0);
}
