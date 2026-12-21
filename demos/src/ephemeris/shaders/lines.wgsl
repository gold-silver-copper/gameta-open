// Line segments as screen-space quads: constellation figures, the
// graticule, the ecliptic, orbits and traced paths. Each belongs to a
// group with its own alpha, width and reveal.

import package::engine::math::sat;
import package::common::{V, SEGS, to_view, to_world, pixel, project, drawable, edge_fade, to_ndc, air};


struct LineOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) across: f32,
    @location(1) col: vec4<f32>,
    @location(2) hw: f32,
};

fn seg_dir(p: vec3<f32>, space: f32) -> vec3<f32> {
    if (space > 0.5) { return p - V.lcam.xyz; }
    return p - V.scam.xyz;
}

@vertex
fn vs_line(@builtin(vertex_index) vi: u32, @builtin(instance_index) ii: u32) -> LineOut {
    var o: LineOut;
    o.pos = vec4<f32>(0.0, 0.0, 2.0, 1.0);
    o.across = 0.0;
    o.hw = 0.0;
    o.col = vec4<f32>(0.0);
    let s = SEGS[ii];
    let gi = u32(clamp(s.a.w, 0.0, 15.0));
    let g = V.groups[gi];
    if (g.x <= 0.001 || s.b.w > g.w) { return o; }
    let da = normalize(to_view(seg_dir(s.a.xyz, g.y)));
    let db = normalize(to_view(seg_dir(s.b.xyz, g.y)));
    if (!drawable(da) || !drawable(db)) { return o; }
    let pa = project(da);
    let pb = project(db);
    // Across the seam of an all-sky map: skip.
    if (abs(pa.x - pb.x) > 0.6 * max(V.scale.x, V.scale.y)) { return o; }
    let dir = pb - pa;
    let len = length(dir);
    var n = vec2<f32>(0.0, 1.0);
    if (len > 1e-7) { n = vec2<f32>(-dir.y, dir.x) / len; }
    let k = vi % 6u;
    var corner = array<vec2<f32>, 6>(vec2<f32>(0.0, -1.0), vec2<f32>(1.0, -1.0), vec2<f32>(0.0, 1.0),
                                     vec2<f32>(1.0, -1.0), vec2<f32>(1.0, 1.0), vec2<f32>(0.0, 1.0));
    let c = corner[k];
    let w = g.z * pixel() * 0.5 + pixel();
    // Extend along the line by half a width so joints close.
    var t = vec2<f32>(0.0);
    if (len > 1e-7) { t = dir / len * w * (c.x * 2.0 - 1.0); }
    let p = mix(pa, pb, c.x) + n * c.y * w + t * 0.5;
    o.pos = vec4<f32>(to_ndc(p), 0.5, 1.0);
    o.across = c.y * (g.z * 0.5 + 1.0);
    o.hw = g.z * 0.5;
    // Fade a freshly revealed segment in.
    let fresh = sat((g.w - s.b.w) * 30.0);
    // Lines on the sky fade into the haze and vanish behind the ground.
    var haze = 1.0;
    if (V.atmo.x > 0.0) { haze = air(to_world(mix(da, db, c.x))).trans; }
    // Out among the stars, figures seen from the side stretch across the
    // whole sky: let the longest go.
    var long_fade = 1.0;
    if (g.y < 0.5 && dot(V.scam.xyz, V.scam.xyz) > 1.0) { long_fade = 1.0 - smoothstep(0.25, 0.6, len); }
    o.col = vec4<f32>(s.col.rgb, s.col.a * g.x * fresh * haze * long_fade * edge_fade(mix(da, db, c.x)));
    return o;
}

@fragment
fn fs_line(in: LineOut) -> @location(0) vec4<f32> {
    let v = sat(in.hw + 0.5 - abs(in.across));
    return vec4<f32>(in.col.rgb * in.col.a * v, 0.0);
}
