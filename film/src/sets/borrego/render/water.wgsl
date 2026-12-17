// Standing water: the sea, lakes and the oasis pools. Clear and sandy where
// shallow, deep blue-green where deep, mirroring the sky at a glancing view,
// with the sun's glitter on moving ripples and a line of foam at the shore.
struct WaterOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) @interpolate(perspective, centroid) world: vec3<f32>,
    @location(1) @interpolate(perspective, centroid) depth: f32,
};

@vertex
fn vs_main(
    @location(0) pos: vec3<f32>,
    @location(1) normal: vec4<f32>,
    @location(2) colour: vec4<f32>,
) -> WaterOut {
    var out: WaterOut;
    out.clip = frame.view_proj * vec4(pos, 1.0);
    out.world = pos;
    out.depth = colour.a;
    return out;
}

// The slope of ripples about `wavelength` metres long, drifting downwind:
// the gradient of two layers of noise sliding past each other, so no train
// of waves lines up into a pattern. Faded out where a pixel spans them.
fn ripples(p: vec2<f32>, wavelength: f32, footprint: f32) -> vec2<f32> {
    let w = 1.0 - smoothstep(0.15 * wavelength, 0.5 * wavelength, footprint);
    if w <= 0.0 { return vec2(0.0); }
    // Deep-water waves travel at sqrt(g / k).
    let speed = sqrt(9.81 * wavelength / 6.2832);
    let drift = frame.wind.xy * speed * frame.wind.z;
    let q = (p - drift) / wavelength;
    let r = (p - drift * 0.7) / wavelength * 1.37 + 31.0;
    return (noise_slope(q) + 1.37 * noise_slope(r)) * 0.05 * w;
}

@fragment
fn fs_main(in: WaterOut) -> @location(0) vec4<f32> {
    let p = in.world;
    let footprint = max(length(dpdx(p)), length(dpdy(p)));
    // Ripples run with the wind, more of them and larger on deep open water.
    let open = smoothstep(0.1, 0.8, in.depth);
    var slope = ripples(p.xz, 0.25, footprint) + ripples(p.xz, 0.9, footprint);
    slope += ripples(p.xz, 3.5, footprint) * open * 1.5;
    let n = normalize(vec3(-slope.x, 1.0, -slope.y));
    let to_eye = normalize(frame.cam.xyz - p);
    // What lies under the water: its sandy bed, sinking into blue-green as
    // the water deepens.
    let shallow = vec3(0.24, 0.21, 0.15);
    let deep = vec3(0.012, 0.04, 0.05);
    let body = mix(shallow, deep, sqrt(in.depth));
    let lit = body * (frame.sun_colour.rgb * frame.sun_dir.y * 0.5 + frame.sky_light.rgb);
    let fresnel = 0.02 + 0.98 * pow(1.0 - max(dot(n, to_eye), 0.0), 5.0);
    let mirrored = reflect(-to_eye, n);
    let glint = frame.sun_colour.rgb * 60.0
        * pow(max(dot(mirrored, frame.sun_dir.xyz), 0.0), 600.0);
    let reflection = sky_colour(vec3(mirrored.x, abs(mirrored.y), mirrored.z)) + glint;
    var colour = mix(lit, reflection, fresnel);
    // Foam where small waves break on the shore.
    let foam = (1.0 - smoothstep(0.0, 0.04, in.depth)) * smoothstep(0.4, 0.7, cell_noise(p.xz * 1.5 + frame.wind.z * 0.3));
    colour = mix(colour, vec3(0.8) * (frame.sun_colour.rgb * frame.sun_dir.y + frame.sky_light.rgb), foam * 0.6);
    return vec4(apply_haze(colour, p), 1.0);
}
