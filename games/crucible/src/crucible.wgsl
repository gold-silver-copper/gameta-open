// Crucible unified reversed-Z shader: 4-tap PCF sun shadow map, slope-blended
// alpine terrain + tarmac highway, voxphys masonry & BeamNG soft-body vehicle
// shading, glowing tracers/flashes, translucent glass/smoke, and live 3D CRT quad.

struct Frame {
    clip: mat4x4f,
    sun: mat4x4f,
    eye: vec4f,    // pos xyz, time s
    light: vec4f,  // sun dir xyz, intensity
    flash: vec4f,  // dynamic flash xyz, strength w
    fx: vec4f,     // gamma, blood_loss, unused, unused
}

@group(0) @binding(0) var<uniform> f: Frame;
@group(0) @binding(1) var shade: texture_depth_2d;
@group(0) @binding(2) var shadow_filter: sampler_comparison;

struct Vertex {
    @builtin(position) clip: vec4f,
    @location(0) p: vec3f,
    @location(1) color: vec3f,
}

@vertex fn shadow(@location(0) v: vec4f) -> @builtin(position) vec4f {
    return f.sun * vec4f(v.xyz, 1.0);
}

@vertex fn main(@location(0) v: vec4f) -> Vertex {
    let n = u32(v.w);
    let rgb = vec3f(vec3u(n >> 16u, n >> 8u, n) & vec3u(255u)) / 255.0;
    return Vertex(f.clip * vec4f(v.xyz, 1.0), v.xyz, rgb);
}

fn sample_shadow(p: vec3f, n: vec3f) -> f32 {
    let q = (f.sun * vec4f(p + n * 0.08, 1.0)).xyz;
    if max(abs(q.x), abs(q.y)) > 0.99 || q.z <= 0.0 || q.z >= 1.0 {
        return 1.0;
    }
    let uv = q.xy * vec2f(0.5, -0.5) + 0.5;
    let texel = 1.0 / 2048.0;
    let z = q.z - 0.00045;
    var s = 0.0;
    s += textureSampleCompareLevel(shade, shadow_filter, uv + vec2f(-texel, -texel), z);
    s += textureSampleCompareLevel(shade, shadow_filter, uv + vec2f( texel, -texel), z);
    s += textureSampleCompareLevel(shade, shadow_filter, uv + vec2f(-texel,  texel), z);
    s += textureSampleCompareLevel(shade, shadow_filter, uv + vec2f( texel,  texel), z);
    return s * 0.25;
}

@fragment fn paint(v: Vertex) -> @location(0) vec4f {
    let p = v.p;
    let d = p - f.eye.xyz;
    let dist = length(d);
    let dir = d / max(dist, 0.0001);
    let t = f.eye.w;

    // Sky dome
    if all(v.color == vec3f(0.0)) {
        let horizon = vec3f(0.64, 0.72, 0.79);
        let zenith = vec3f(0.20, 0.35, 0.54);
        var sky = mix(horizon, zenith, smoothstep(-0.04, 0.56, dir.y));
        let at = dir.xz / max(0.08, dir.y + 0.12);
        let c1 = value_noise(at * 0.72 + vec2f(t * 0.012, t * 0.004));
        let c2 = value_noise(at * 2.1 - vec2f(t * 0.008, 0.0));
        let clouds = smoothstep(0.42, 0.78, c1 * 0.68 + c2 * 0.32);
        sky = mix(sky, vec3f(0.87, 0.89, 0.91), clouds * 0.50 * smoothstep(0.0, 0.25, dir.y));
        let sun_dot = max(dot(dir, f.light.xyz), 0.0);
        sky += vec3f(1.15, 0.86, 0.55) * pow(sun_dot, 36.0) * 0.9;
        return vec4f(pow(aces(sky), vec3f(f.fx.x)), 1.0);
    }

    // Emissive tracers & muzzle flashes
    if v.color.r > 0.96 && v.color.g > 0.68 {
        return vec4f(pow(aces(v.color * 3.0), vec3f(f.fx.x)), 1.0);
    }

    let raw_n = cross(dpdx(p), dpdy(p));
    let normal = normalize(select(raw_n, vec3f(0.0, 1.0, 0.0), dot(raw_n, raw_n) < 1e-12));
    let n = select(normal, -normal, dot(normal, d) > 0.0);

    // Translucent smoke cloud
    if distance(v.color, vec3f(207.0, 213.0, 216.0) / 255.0) < 0.012 {
        let puff = value_noise(p.xy * 0.7 + vec2f(t * 0.14, p.z * 0.45));
        let shade_s = 0.6 + 0.4 * max(dot(n, f.light.xyz), 0.0);
        return vec4f(pow(aces(vec3f(0.76, 0.78, 0.79) * shade_s * (0.85 + 0.25 * puff)), vec3f(f.fx.x)), 0.78);
    }

    // Glass pane
    if distance(v.color, vec3f(122.0, 150.0, 156.0) / 255.0) < 0.012 {
        let fresnel = pow(max(1.0 - abs(dot(dir, n)), 0.0), 3.0);
        let glass = mix(vec3f(0.32, 0.45, 0.50), vec3f(0.80, 0.87, 0.92), fresnel);
        return vec4f(pow(aces(glass), vec3f(f.fx.x)), 0.24 + 0.52 * fresnel);
    }

    let coord = select(select(p.xy, p.zy, abs(n.x) > 0.6), p.xz, abs(n.y) > 0.65);
    let macro_n = value_noise(p.xz * 0.08);
    let med_n = value_noise(coord * 1.5);
    let fine_n = hash2(floor(coord * 28.0));
    var albedo = v.color;

    // Slope-blended alpine meadow & cliff shale
    if distance(albedo, vec3f(86.0, 105.0, 65.0) / 255.0) < 0.015 {
        let meadow = mix(vec3f(0.26, 0.34, 0.19), vec3f(0.45, 0.43, 0.26), macro_n);
        let shale = vec3f(0.38, 0.37, 0.35) * (0.82 + 0.34 * med_n);
        albedo = mix(shale, meadow, smoothstep(0.76, 0.92, abs(n.y))) * (0.88 + 0.2 * med_n);
    } else if distance(albedo, vec3f(59.0, 61.0, 63.0) / 255.0) < 0.015 {
        let rx = select(0.0, 5.5 * sin((p.z - 20.0) * 0.042), p.z >= 20.0);
        let dash = step(0.45, fract(p.z * 0.15)) * (1.0 - smoothstep(0.08, 0.22, abs(p.x - rx)));
        albedo = mix(albedo * (0.82 + 0.24 * med_n), vec3f(0.72, 0.67, 0.46), dash * 0.68);
    } else {
        albedo *= 0.90 + 0.14 * med_n + 0.05 * fine_n;
    }

    let sun_vis = sample_shadow(p, n);
    let ndl = max(dot(n, f.light.xyz), 0.0);
    let sky_hemi = mix(vec3f(0.24, 0.27, 0.25), vec3f(0.46, 0.57, 0.72), n.y * 0.5 + 0.5);
    let direct = vec3f(1.48, 1.32, 1.08) * ndl * sun_vis * f.light.w;
    let to_flash = f.flash.xyz - p;
    let flash_l = vec3f(1.8, 0.95, 0.35) * f.flash.w * max(dot(n, normalize(to_flash)), 0.25)
        / (1.0 + dot(to_flash, to_flash) * 0.05);

    var rgb = albedo * (sky_hemi * 0.72 + direct + flash_l);
    let fog = 1.0 - exp(-dist * 0.0024);
    rgb = mix(rgb, vec3f(0.60, 0.68, 0.76), fog * 0.85);
    let luma = dot(rgb, vec3f(0.299, 0.587, 0.114));
    rgb = mix(rgb, vec3f(luma), clamp(f.fx.y * 0.55, 0.0, 0.6));
    return vec4f(pow(aces(max(rgb, vec3f(0.0))), vec3f(f.fx.x)), 1.0);
}

// =========================================================================
// Diegetic 3D In-World Bunker CRT Terminal Pass (samples live `engine/tui`)
// =========================================================================
@group(1) @binding(0) var crt_tex: texture_2d<f32>;
@group(1) @binding(1) var crt_samp: sampler;

struct CrtVert {
    @builtin(position) clip: vec4f,
    @location(0) uv: vec2f,
}

@vertex fn crt_vs(@location(0) pos: vec3f, @location(1) uv: vec2f) -> CrtVert {
    return CrtVert(f.clip * vec4f(pos, 1.0), uv);
}

@fragment fn crt_fs(v: CrtVert) -> @location(0) vec4f {
    let s = textureSample(crt_tex, crt_samp, v.uv).rgb;
    let scan = 0.88 + 0.12 * sin(v.uv.y * 384.0 * 3.14159);
    let glow = s * scan * 1.25 + vec3f(0.01, 0.04, 0.02);
    return vec4f(pow(aces(glow), vec3f(f.fx.x)), 1.0);
}
