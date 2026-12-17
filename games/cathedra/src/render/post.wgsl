// From light to picture (LOOK.md): each pixel of the small picture is
// pressed to the nearest of the palette's 64 colours and shown as a square
// of whole screen pixels. Nothing is blended and no pattern is laid: one
// colour gives way to the next at a line.

struct Post {
    // exposure, the square's side in screen pixels, unused, unused
    tone: vec4<f32>,
}
@group(0) @binding(0) var<uniform> post: Post;
@group(0) @binding(1) var scene: texture_2d<f32>;
// The nearest palette colour for each of 32x32x32 colours (pixel::press).
@group(0) @binding(2) var press: texture_2d<f32>;

@vertex
fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    return fullscreen(i);
}

@fragment
fn compose(@builtin(position) at: vec4<f32>) -> @location(0) vec4<f32> {
    let size = vec2<i32>(textureDimensions(scene));
    let px = clamp(vec2<i32>(floor(at.xy / post.tone.y)), vec2<i32>(0), size - 1);
    let lit = textureLoad(scene, px, 0).rgb * post.tone.x;
    let c = srgb_encode(clamp(lit, vec3<f32>(0.0), vec3<f32>(1.0)));
    let i = vec3<i32>(round(c * 31.0));
    return vec4<f32>(textureLoad(press, vec2<i32>(i.r + i.b * 32, i.g), 0).rgb, 1.0);
}
