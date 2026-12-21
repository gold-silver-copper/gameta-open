// Operation Iron Ridge theater shader: PCF sun shadow map, slope-blended
// terrain & brutalist compound materials, glowing ballistic tracers,
// dynamic blast/muzzle flash illumination and billowing smoke clouds.

struct Frame {
    clip: mat4x4f,
    sun: mat4x4f,
    eye: vec4f,     // origin xyz, time s
    light: vec4f,   // sun direction xyz, daylight
    flash: vec4f,   // nearest blast/muzzle light xyz, intensity w
    fx: vec4f,      // suppression, bleed, gamma, unused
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

fn material_albedo(p: vec3f, n: vec3f, color: vec3f) -> vec3f {
    var base = color;
    let coord = select(select(p.xy, p.zy, abs(n.x) > 0.6), p.xz, abs(n.y) > 0.65);
    let macro_n = value_noise(p.xz * 0.085);
    let med_n = value_noise(coord * 1.4);
    let fine_n = hash2(floor(coord * 28.0));

    // Steppe grass + rocky shale on steep ridge slopes
    if distance(base, vec3f(94.0, 109.0, 68.0) / 255.0) < 0.015 {
        let dry_meadow = mix(vec3f(0.28, 0.34, 0.20), vec3f(0.46, 0.43, 0.26), macro_n);
        let shale = vec3f(0.36, 0.35, 0.32) * (0.82 + 0.34 * med_n);
        let slope = smoothstep(0.76, 0.92, abs(n.y));
        base = mix(shale, dry_meadow, slope);
        base *= 0.86 + 0.24 * med_n + 0.05 * fine_n;
        return base;
    }

    // Weathered asphalt road with faint dashed centerline
    if distance(base, vec3f(59.0, 61.0, 63.0) / 255.0) < 0.015 {
        let ew_center = 42.0 + 3.2 * sin(p.x * 0.032);
        let dash = step(0.45, fract(p.x * 0.16)) * (1.0 - smoothstep(0.08, 0.22, abs(p.z - ew_center)));
        base = mix(base * (0.82 + 0.25 * med_n), vec3f(0.68, 0.64, 0.48), dash * 0.65);
        return base * (0.94 + 0.08 * fine_n);
    }

    // Reinforced concrete panels
    if distance(base, vec3f(138.0, 135.0, 125.0) / 255.0) < 0.02 {
        let seam = fract(coord * vec2f(0.5, 0.65));
        let joint = select(0.76, 1.0, seam.x > 0.025 && seam.y > 0.03);
        return base * joint * (0.88 + 0.18 * med_n + 0.05 * fine_n);
    }

    // Sandbags & Hesco bastions
    if distance(base, vec3f(155.0, 137.0, 103.0) / 255.0) < 0.04 {
        let bag = coord * vec2f(1.8, 3.8);
        let row = fract(bag + vec2f(floor(bag.y) * 0.5, 0.0));
        let crease = select(0.68, 1.0, row.x > 0.05 && row.y > 0.09);
        return base * crease * (0.9 + 0.16 * med_n);
    }

    return base * (0.9 + 0.14 * med_n + 0.04 * fine_n);
}

@fragment fn paint(v: Vertex) -> @location(0) vec4f {
    let p = v.p;
    let d = p - f.eye.xyz;
    let dist = length(d);
    let dir = d / max(dist, 0.0001);
    let t = f.eye.w;

    // Sky dome (crisp Eastern European autumn afternoon overcast-sun horizon)
    if all(v.color == vec3f(0.0)) {
        let horizon = vec3f(0.62, 0.69, 0.75);
        let zenith = vec3f(0.24, 0.37, 0.54);
        var sky = mix(horizon, zenith, smoothstep(-0.04, 0.58, dir.y));
        let at = dir.xz / max(0.08, dir.y + 0.12);
        let c1 = value_noise(at * 0.75 + vec2f(t * 0.014, t * 0.004));
        let c2 = value_noise(at * 2.2 - vec2f(t * 0.008, 0.0));
        let clouds = smoothstep(0.42, 0.78, c1 * 0.68 + c2 * 0.32);
        sky = mix(sky, vec3f(0.84, 0.86, 0.87), clouds * 0.52 * smoothstep(0.0, 0.25, dir.y));
        let sun_dot = max(dot(dir, f.light.xyz), 0.0);
        sky += vec3f(1.1, 0.82, 0.52) * pow(sun_dot, 36.0) * 0.85;
        sky += vec3f(0.45, 0.38, 0.28) * pow(sun_dot, 6.0) * 0.25;
        return vec4f(pow(aces(sky), vec3f(f.fx.z)), 1.0);
    }

    // Emissive combat highlights: glowing tracers, muzzle flashes, blast fireballs
    let is_emissive = (v.color.r > 0.96 && v.color.g > 0.30)
        || (v.color.g > 0.96 && v.color.r > 0.50);
    if is_emissive {
        let glow = v.color * 3.2;
        return vec4f(pow(aces(glow), vec3f(f.fx.z)), 1.0);
    }

    let raw_n = cross(dpdx(p), dpdy(p));
    let normal = normalize(select(raw_n, vec3f(0.0, 1.0, 0.0), dot(raw_n, raw_n) < 1e-12));
    let n = select(normal, -normal, dot(normal, d) > 0.0);

    // Translucent drifting tactical smoke clouds
    if distance(v.color, vec3f(207.0, 213.0, 216.0) / 255.0) < 0.012 {
        let puff_n = value_noise(p.xy * 0.65 + vec2f(t * 0.15, p.z * 0.45));
        let shade_s = 0.58 + 0.42 * max(dot(n, f.light.xyz), 0.0);
        let smoke_rgb = vec3f(0.76, 0.78, 0.79) * shade_s * (0.85 + 0.25 * puff_n);
        let fog = 1.0 - exp(-dist * 0.0028);
        let out_rgb = mix(smoke_rgb, vec3f(0.62, 0.69, 0.75), fog);
        return vec4f(pow(aces(out_rgb), vec3f(f.fx.z)), 0.78);
    }

    // Transparent glass panes
    if distance(v.color, vec3f(122.0, 150.0, 156.0) / 255.0) < 0.012 {
        let fresnel = pow(max(1.0 - abs(dot(dir, n)), 0.0), 3.0);
        let glass_rgb = mix(vec3f(0.32, 0.44, 0.49), vec3f(0.78, 0.85, 0.90), fresnel);
        return vec4f(pow(aces(glass_rgb), vec3f(f.fx.z)), 0.22 + 0.52 * fresnel);
    }

    let sun_vis = sample_shadow(p, n);
    let ndl = max(dot(n, f.light.xyz), 0.0);
    let sky_hemi = mix(vec3f(0.24, 0.26, 0.24), vec3f(0.46, 0.56, 0.70), n.y * 0.5 + 0.5);
    let direct = vec3f(1.48, 1.32, 1.08) * ndl * sun_vis * f.light.w;

    // Dynamic blast / muzzle flash illumination
    let to_flash = f.flash.xyz - p;
    let flash_l = vec3f(1.8, 0.95, 0.35) * f.flash.w * max(dot(n, normalize(to_flash)), 0.25)
        / (1.0 + dot(to_flash, to_flash) * 0.045);

    let albedo = material_albedo(p, n, v.color);
    var rgb = albedo * (sky_hemi * 0.72 + direct + flash_l);

    // Distance aerial perspective haze (Chernarus ridge depth)
    let haze_col = vec3f(0.58, 0.66, 0.73);
    let fog = 1.0 - exp(-dist * 0.0026);
    rgb = mix(rgb, haze_col, fog * 0.85);

    // Subtle desaturation under severe blood loss / suppression
    let luma = dot(rgb, vec3f(0.299, 0.587, 0.114));
    let desat = clamp(f.fx.y * 0.55 + f.fx.x * 0.22, 0.0, 0.65);
    rgb = mix(rgb, vec3f(luma), desat);

    return vec4f(pow(aces(max(rgb, vec3f(0.0))), vec3f(f.fx.z)), 1.0);
}
