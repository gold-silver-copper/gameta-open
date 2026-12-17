// The dub stage's last pass, after the film's own (glow, rays, lens,
// transitions, film curve): a wide bloom from the glow, the frame before
// kept as trails (the bright parts linger and, in a drop, stream outward a
// little), the drop's flash. Writes the picture twice: to the screen, and
// to the texture the next frame reads as the one before.

struct C {
    res: vec2<f32>,
    // how much of the frame before stays (0 none), how far it streams out
    trail: f32,
    zoom: f32,
    bloom: f32,
    flash: f32,
    t: f32,
    pad0: f32,
};
@group(0) @binding(0) var<uniform> c: C;
@group(0) @binding(1) var smp: sampler;
@group(0) @binding(2) var now: texture_2d<f32>;
@group(0) @binding(3) var before: texture_2d<f32>;
@group(0) @binding(4) var glow: texture_2d<f32>;

@vertex
fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    return fullscreen(i);
}

struct Out {
    @location(0) screen: vec4<f32>,
    @location(1) keep: vec4<f32>,
};

@fragment
fn fs(@builtin(position) frag: vec4<f32>) -> Out {
    let uv = frag.xy / c.res;
    var col = textureSampleLevel(now, smp, uv, 0.0).rgb;
    // bloom: the glow (already a quarter size and soft) spread wide, on a
    // spiral, each pixel turned its own way so no ring shows
    var b = vec3<f32>(0.0);
    let spin = hash2(frag.xy) * 6.2831853;
    for (var i = 0; i < 12; i++) {
        let f = f32(i) + 0.5;
        let r = sqrt(f / 12.0) * 0.07;
        let a = f * 2.39996 + spin;
        b += textureSampleLevel(glow, smp, uv + vec2<f32>(cos(a), sin(a) * c.res.x / c.res.y) * r, 0.0).rgb;
    }
    b /= 12.0;
    col += b / (1.0 + b) * c.bloom;
    // trails: the frame before, a touch nearer the middle in a drop
    let puv = (uv - 0.5) * (1.0 - c.zoom) + 0.5;
    let prev = textureSampleLevel(before, smp, puv, 0.0).rgb;
    // what lingers fades out of the dim parts first: only bright things
    // leave trails, the dark keeps its edges
    col = max(col, max(prev * c.trail - vec3<f32>(0.06), vec3<f32>(0.0)));
    // the flash on the screen only: kept, it would build on itself
    let lit = min(col + vec3<f32>(c.flash), vec3<f32>(1.0));
    return Out(vec4<f32>(lit, 1.0), vec4<f32>(col, 1.0));
}
