// Puts the gathered picture into the scene pass. While a pixel has few
// samples behind it, a small edge-aware blur (by depth) quiets the noise;
// as the samples gather, the blur fades out.

@group(1) @binding(0) var col: texture_2d<f32>;
@group(1) @binding(1) var dep: texture_2d<f32>;

@vertex
fn vs_show(@builtin(vertex_index) vi: u32) -> @builtin(position) vec4<f32> {
    let x = f32((vi << 1u) & 2u) * 2.0 - 1.0;
    let y = f32(vi & 2u) * 2.0 - 1.0;
    return vec4<f32>(x, y, 0.0, 1.0);
}

@fragment
fn fs_show(@builtin(position) frag: vec4<f32>) -> @location(0) vec4<f32> {
    let size = vec2<i32>(textureDimensions(col));
    let p = clamp(vec2<i32>(frag.xy), vec2<i32>(0), size - 1);
    let c = textureLoad(col, p, 0);
    let blur = clamp(1.0 - c.w / 48.0, 0.0, 1.0);
    if (blur <= 0.0) {
        return vec4<f32>(c.xyz, 1.0);
    }
    let d0 = textureLoad(dep, p, 0).x;
    var sum = c.xyz;
    var wsum = 1.0;
    for (var j = -2; j <= 2; j++) {
        for (var i = -2; i <= 2; i++) {
            if (i == 0 && j == 0) { continue; }
            let q = clamp(p + vec2<i32>(i, j), vec2<i32>(0), size - 1);
            let d = textureLoad(dep, q, 0).x;
            let s = textureLoad(col, q, 0).xyz;
            let dz = abs(d - d0) / max(d0, 0.01);
            let w = exp(-f32(i * i + j * j) * 0.25) * exp(-dz * dz * 4000.0) * blur;
            sum = sum + s * w;
            wsum = wsum + w;
        }
    }
    return vec4<f32>(sum / wsum, 1.0);
}
