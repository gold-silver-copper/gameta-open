// The scenes' sprites: discs, rings, strokes and boxes by their distance fields, each with
// the light it throws around itself. One instance a sprite, in physical pixels.
struct In {
    @location(0) a: vec2<f32>,
    @location(1) b: vec2<f32>,
    // size, glow, shape (0 disc, 1 ring, 2 stroke, 3 box), ring thickness
    @location(2) p: vec4<f32>,
    // straight sRGB colour and opacity
    @location(3) color: vec4<f32>,
    @location(4) screen: vec2<f32>,
}

struct Out {
    @builtin(position) pos: vec4<f32>,
    @location(0) at: vec2<f32>,
    @location(1) @interpolate(flat) a: vec2<f32>,
    @location(2) @interpolate(flat) b: vec2<f32>,
    @location(3) @interpolate(flat) p: vec4<f32>,
    @location(4) @interpolate(flat) color: vec4<f32>,
}

// How far a sprite's light reaches before it has faded to a third.
fn reach(p: vec4<f32>) -> f32 {
    return (p.x * 1.1 + 1.2) * sqrt(max(p.y, 0.0));
}

@vertex fn vs(@builtin(vertex_index) i: u32, in: In) -> Out {
    let corners = array<vec2<f32>, 6>(
        vec2<f32>(-1.0, -1.0), vec2<f32>(1.0, -1.0), vec2<f32>(1.0, 1.0),
        vec2<f32>(-1.0, -1.0), vec2<f32>(1.0, 1.0), vec2<f32>(-1.0, 1.0),
    );
    let corner = corners[i];
    let margin = 4.0 * reach(in.p) + 2.0;
    var at: vec2<f32>;
    if in.p.z > 2.5 {
        let half = abs(in.b - in.a) * 0.5 + vec2<f32>(margin);
        at = (in.a + in.b) * 0.5 + corner * half;
    } else if in.p.z > 1.5 {
        let d = in.b - in.a;
        let len = length(d);
        var axis = vec2<f32>(1.0, 0.0);
        if len > 1e-4 {
            axis = d / len;
        }
        let side = vec2<f32>(-axis.y, axis.x);
        let half = vec2<f32>(len * 0.5 + in.p.x + margin, in.p.x + margin);
        at = (in.a + in.b) * 0.5 + axis * corner.x * half.x + side * corner.y * half.y;
    } else {
        at = in.a + corner * (in.p.x + in.p.w + margin);
    }
    var out: Out;
    out.pos = vec4<f32>(at.x / in.screen.x * 2.0 - 1.0, 1.0 - at.y / in.screen.y * 2.0, 0.0, 1.0);
    out.at = at;
    out.a = in.a;
    out.b = in.b;
    out.p = in.p;
    out.color = in.color;
    return out;
}

fn distance_to(at: vec2<f32>, a: vec2<f32>, b: vec2<f32>, p: vec4<f32>) -> f32 {
    if p.z > 2.5 {
        let half = abs(b - a) * 0.5;
        let r = min(p.x, min(half.x, half.y));
        let q = abs(at - (a + b) * 0.5) - half + vec2<f32>(r);
        return length(max(q, vec2<f32>(0.0))) + min(max(q.x, q.y), 0.0) - r;
    } else if p.z > 1.5 {
        let ab = b - a;
        let t = clamp(dot(at - a, ab) / max(dot(ab, ab), 1e-6), 0.0, 1.0);
        return length(at - a - ab * t) - p.x;
    } else if p.z > 0.5 {
        return abs(length(at - a) - p.x) - p.w * 0.5;
    }
    return length(at - a) - p.x;
}

@fragment fn fs(in: Out) -> @location(0) vec4<f32> {
    let d = distance_to(in.at, in.a, in.b, in.p);
    let core = clamp(0.5 - d, 0.0, 1.0);
    let glow = max(in.p.y, 0.0);
    let far = max(reach(in.p), 0.5);
    // The light is gone where the sprite's quad ends.
    let halo = min(glow, 2.0) * 0.3 * exp(-max(d, 0.0) / far) * (1.0 - smoothstep(2.5 * far, 4.0 * far, d));
    let color = to_target(in.color.rgb);
    // A lit body is a little whiter at its heart.
    let heart = clamp(-d / max(in.p.x, 1.0), 0.0, 1.0) * min(glow, 2.0) * 0.16;
    let body = mix(color, vec3<f32>(1.0), heart);
    let light = body * core + color * halo * (1.0 - core);
    return vec4<f32>(light * in.color.a, core * in.color.a);
}
