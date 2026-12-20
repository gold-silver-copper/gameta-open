// Bakes each stave layer's strokes into a distance field once: the
// distance from each texel to the nearest segment, less its half-width.

struct Seg {
    a: vec2<f32>,
    b: vec2<f32>,
    w: f32,
    layer: u32,
};

@group(0) @binding(0) var<storage, read> segs: array<Seg>;
@group(0) @binding(1) var<uniform> ranges: array<vec4<u32>, 5>;
@group(0) @binding(2) var out: texture_storage_2d_array<r32float, write>;

const RES: u32 = 1024u;

@compute @workgroup_size(8, 8, 1)
fn bake(@builtin(global_invocation_id) g: vec3<u32>) {
    if (g.x >= RES || g.y >= RES || g.z >= 5u) { return; }
    let q = (vec2<f32>(g.xy) + 0.5) / f32(RES) * 2.0 - 1.0;
    let r = ranges[g.z];
    var d = 1000.0;
    for (var i = r.x; i < r.y; i++) {
        let s = segs[i];
        let pa = q - s.a;
        let ba = s.b - s.a;
        let h = clamp(dot(pa, ba) / max(dot(ba, ba), 1e-12), 0.0, 1.0);
        d = min(d, length(pa - ba * h) - s.w);
    }
    textureStore(out, vec2<i32>(g.xy), i32(g.z), vec4<f32>(d, 0.0, 0.0, 0.0));
}
