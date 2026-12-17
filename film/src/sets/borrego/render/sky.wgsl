struct SkyOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) ndc: vec2<f32>,
};

@vertex
fn vs_main(@builtin(vertex_index) i: u32) -> SkyOut {
    var out: SkyOut;
    // At depth 0: the far plane, with reversed depth.
    out.clip = fullscreen(i);
    out.ndc = out.clip.xy;
    return out;
}

@fragment
fn fs_main(in: SkyOut) -> @location(0) vec4<f32> {
    let p = frame.sky_from_clip * vec4(in.ndc, 1.0, 1.0);
    let dir = normalize(p.xyz / p.w);
    // Below the horizon the far land fades into the haze, which is the sky
    // just above the horizon: one colour, so no line shows between them.
    var colour = haze_colour(dir);
    // The sun's disc, a little larger than the real half degree, darker at
    // its rim where its light crosses more of its own air.
    let mu = dot(dir, frame.sun_dir.xyz);
    let disc = smoothstep(0.99996, 0.99999, mu);
    let limb = 0.6 + 0.4 * smoothstep(0.99996, 0.999995, mu);
    colour += frame.sun_colour.rgb * 4000.0 * disc * limb;
    return vec4(colour, 1.0);
}
