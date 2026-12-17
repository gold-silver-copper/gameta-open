// Two layers drawn into their own HDR and depth targets, combined into the
// frame: a cross-fade, the hexagon wipe between the two live pictures, or
// by depth (each pixel from the nearer layer, in metres), each by `amount`.
// DEPTH_T is filled in by the renderer (multisampled or not).

import package::engine::wipe::hex_wipe;

struct Mix {
    // Mode (0 fade, 1 hexagon wipe, 2 depth), amount 0..1, aspect.
    mode: vec4<f32>,
    // Per layer: near, far (0: infinite reversed Z), metres per unit.
    za_lens: vec4<f32>,
    zb_lens: vec4<f32>,
};

@group(1) @binding(0) var<uniform> M: Mix;
@group(1) @binding(1) var ca: texture_2d<f32>;
@group(1) @binding(2) var cb: texture_2d<f32>;
@group(1) @binding(3) var za: DEPTH_T;
@group(1) @binding(4) var zb: DEPTH_T;

struct FOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs_mix(@builtin(vertex_index) vi: u32) -> FOut {
    let x = f32((vi << 1u) & 2u);
    let y = f32(vi & 2u);
    var o: FOut;
    o.pos = vec4<f32>(x * 2.0 - 1.0, 1.0 - y * 2.0, 0.0, 1.0);
    o.uv = vec2<f32>(x, y);
    return o;
}

// Metres from the eye of a depth-buffer value.
fn metres(d: f32, lens: vec4<f32>) -> f32 {
    if (lens.y == 0.0) {
        if (d <= 0.0) { return 1e30; }
        return lens.x / d * lens.z;
    }
    if (d >= 1.0) { return 1e30; }
    return lens.x * lens.y / (lens.y - d * (lens.y - lens.x)) * lens.z;
}

@fragment
fn fs_mix(in: FOut) -> @location(0) vec4<f32> {
    let p = vec2<i32>(in.pos.xy);
    let a = textureLoad(ca, p, 0).rgb;
    let b = textureLoad(cb, p, 0).rgb;
    let k = clamp(M.mode.y, 0.0, 1.0);
    var col = mix(a, b, k);
    if (M.mode.x > 0.5 && M.mode.x < 1.5) {
        let w = hex_wipe(in.uv, M.mode.z, k);
        col = mix(a, b, w.x) + vec3<f32>(0.3, 0.9, 1.6) * w.y * 2.0;
    } else if (M.mode.x > 1.5) {
        let ma = metres(textureLoad(za, p, 0), M.za_lens);
        let mb = metres(textureLoad(zb, p, 0), M.zb_lens);
        // Where neither layer drew anything, fade; else the nearer wins.
        let both_empty = ma > 1e29 && mb > 1e29;
        let near = select(a, b, mb < ma);
        col = select(mix(a, near, k), mix(a, b, k), both_empty);
    }
    return vec4<f32>(col, 1.0);
}
