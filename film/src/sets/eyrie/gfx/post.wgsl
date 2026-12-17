// The finished frame: the radial blur of speed, exposure and a filmic
// curve, cloud whiteout, the vignette, and the game's own 2D layer on top.

@group(1) @binding(0) var hdr: texture_2d<f32>;
@group(1) @binding(1) var overlay: texture_2d<f32>;
@group(1) @binding(2) var bloom: texture_2d<f32>;
@group(1) @binding(3) var wide: texture_2d<f32>;

struct POut {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs_post(@builtin(vertex_index) v: u32) -> POut {
    var o: POut;
    o.uv = fullscreen_uv(v);
    o.clip = fullscreen(v);
    return o;
}

@fragment
fn fs_post(i: POut) -> @location(0) vec4<f32> {
    var c = textureSampleLevel(hdr, smooth_s, i.uv, 0.0).rgb;
    let blur = u.screen.z;
    if (blur > 0.002) {
        let to = u.fx.xy - i.uv;
        var s = c;
        for (var k = 1; k < 8; k++) {
            s += textureSampleLevel(hdr, smooth_s, i.uv + to * blur * f32(k) / 7.0, 0.0).rgb;
        }
        c = s / 8.0;
    }
    c += textureSampleLevel(bloom, smooth_s, i.uv, 0.0).rgb * 0.45
        + textureSampleLevel(wide, smooth_s, i.uv, 0.0).rgb * 0.5;
    // Light shafts: the bright sky smeared toward the sun, where it is on
    // screen or near it.
    let s = u.view_proj * vec4<f32>(u.cam.xyz + u.sun.xyz * 1000.0, 1.0);
    if (s.w > 0.0) {
        let sun_uv = vec2<f32>(s.x / s.w * 0.5 + 0.5, 0.5 - s.y / s.w * 0.5);
        let to = sun_uv - i.uv;
        var shafts = vec3<f32>(0.0);
        var w = 1.0;
        for (var k = 0; k < 24; k++) {
            let q = i.uv + to * (f32(k) / 24.0);
            shafts += textureSampleLevel(bloom, smooth_s, q, 0.0).rgb * w;
            w *= 0.93;
        }
        let near = 1.0 - smoothstep(0.3, 1.2, length(to * vec2<f32>(u.up.w, 1.0)));
        c += shafts / 24.0 * near * 0.9 * u.sun.w;
    }
    c = aces(c * u.sun_col.w);
    // Inside a cloud the world whites out.
    c = mix(c, vec3<f32>(0.86, 0.87, 0.9) * (0.4 + 0.6 * u.sun.w), u.fx.z);
    c = mix(c, u.tint.rgb, u.tint.a);
    let q = i.uv - 0.5;
    c *= 1.0 - u.screen.w * dot(q, q) * 1.6;
    let o = textureLoad(overlay, vec2<i32>(i.clip.xy), 0);
    c = c * o.a + o.rgb;
    if (u.fx.w > 0.5) {
        c = srgb_encode(c);
    }
    return vec4<f32>(c, 1.0);
}

// Bloom: the bright part of the frame, small and soft.
@fragment
fn fs_bright(i: POut) -> @location(0) vec4<f32> {
    let px = 1.0 / vec2<f32>(textureDimensions(hdr));
    var s = vec3<f32>(0.0);
    for (var y = -2; y <= 2; y++) {
        for (var x = -2; x <= 2; x++) {
            let c = textureSampleLevel(hdr, smooth_s, i.uv + vec2<f32>(f32(x), f32(y)) * px * 3.0, 0.0).rgb;
            s += max(c * u.sun_col.w - vec3<f32>(1.2), vec3<f32>(0.0));
        }
    }
    return vec4<f32>(s / 25.0, 1.0);
}

// The half-resolution cumulus, already premultiplied, laid over the scene.
@fragment
fn fs_cloud_mix(i: POut) -> @location(0) vec4<f32> {
    return textureSampleLevel(hdr, smooth_s, i.uv, 0.0);
}

// The wide bloom: the bloom (bound as `hdr`) blurred over a disc of about
// eight of its texels.
@fragment
fn fs_blur(i: POut) -> @location(0) vec4<f32> {
    let px = 1.0 / vec2<f32>(textureDimensions(hdr));
    var s = vec3<f32>(0.0);
    var w = 0.0;
    for (var y = -3; y <= 3; y++) {
        for (var x = -3; x <= 3; x++) {
            let d = vec2<f32>(f32(x), f32(y));
            let k = exp(-dot(d, d) / 6.0);
            s += textureSampleLevel(hdr, smooth_s, i.uv + d * px * 2.5, 0.0).rgb * k;
            w += k;
        }
    }
    return vec4<f32>(s / w, 1.0);
}
