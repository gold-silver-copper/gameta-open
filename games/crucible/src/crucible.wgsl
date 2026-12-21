// Crucible: Outpost Kestrel — unified reversed-Z Cold Alpine Dusk shader.
// Smooth/baked vertex normals + material IDs + ambient occlusion, 4-tap PCF
// sun shadow map, 4 world-space dynamic lights (vehicle headlights, gatehouse
// floodlight, watchtower sodium light, bunker interior tungsten), weapon muzzle
// flash, procedural terrain/asphalt/concrete/metal/timber surfaces, atmospheric
// alpine twilight fog, ACES tone mapping, and recessed Bunker CRT pass.

struct Frame {
    clip: mat4x4f,
    sun: mat4x4f,
    eye: vec4f,                // pos xyz, time s
    light: vec4f,              // sun dir xyz, intensity
    flash: vec4f,              // muzzle flash pos xyz, strength w
    fx: vec4f,                 // encode_srgb, blood_loss, unused, unused
    lights_pos: array<vec4f, 4>, // xyz = world pos, w = inv_range_sq
    lights_col: array<vec4f, 4>, // rgb = linear radiance, w = unused
}

@group(0) @binding(0) var<uniform> f: Frame;
@group(0) @binding(1) var shade: texture_depth_2d;
@group(0) @binding(2) var shadow_filter: sampler_comparison;

struct Vertex {
    @builtin(position) clip: vec4f,
    @location(0) p: vec3f,
    @location(1) n: vec3f,
    @location(2) color: vec3f,
    @location(3) @interpolate(flat) mat_id: u32,
    @location(4) ao_rough: vec2f,
}

@vertex fn shadow(
    @location(0) pos: vec3f,
    @location(1) _norm: vec3f,
    @location(2) _rgb_mat: u32,
    @location(3) _ao_rough: u32,
) -> @builtin(position) vec4f {
    return f.sun * vec4f(pos, 1.0);
}

@vertex fn main(
    @location(0) pos: vec3f,
    @location(1) norm: vec3f,
    @location(2) rgb_mat: u32,
    @location(3) ao_rough: u32,
) -> Vertex {
    let mat_id = (rgb_mat >> 24u) & 255u;
    let rgb = vec3f(vec3u(rgb_mat >> 16u, rgb_mat >> 8u, rgb_mat) & vec3u(255u)) / 255.0;
    let ao = f32(ao_rough & 255u) / 255.0;
    let rough = f32((ao_rough >> 8u) & 255u) / 255.0;
    return Vertex(
        f.clip * vec4f(pos, 1.0),
        pos,
        norm,
        rgb,
        mat_id,
        vec2f(ao, rough),
    );
}

fn finish_tone(linear_rgb: vec3f) -> vec3f {
    // Subtle cold-shadow / warm-highlight alpine dusk grade before ACES
    let graded = linear_rgb * vec3f(0.97, 1.0, 1.04) + vec3f(0.0, 0.001, 0.003);
    let mapped = aces(max(graded, vec3f(0.0)));
    return select(mapped, srgb_encode(mapped), f.fx.x > 0.5);
}

fn sample_shadow(p: vec3f, n: vec3f) -> f32 {
    let q = (f.sun * vec4f(p + n * 0.075, 1.0)).xyz;
    if max(abs(q.x), abs(q.y)) > 0.985 || q.z <= 0.0 || q.z >= 1.0 {
        return 1.0;
    }
    let uv = q.xy * vec2f(0.5, -0.5) + 0.5;
    let texel = 1.0 / 2048.0;
    let z = q.z - 0.00042;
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
    let view_dir = d / max(dist, 0.0001);
    let to_eye = -view_dir;
    let t = f.eye.w;
    let mat = v.mat_id;

    // 0: Moody Cold Alpine Dusk Sky Dome
    if mat == 0u {
        let horizon = vec3f(0.18, 0.23, 0.29);
        let mid_sky = vec3f(0.07, 0.105, 0.165);
        let zenith = vec3f(0.022, 0.036, 0.072);
        var sky = mix(horizon, mid_sky, smoothstep(-0.02, 0.24, view_dir.y));
        sky = mix(sky, zenith, smoothstep(0.20, 0.68, view_dir.y));

        // Layered drifting twilight overcast deck
        let at = view_dir.xz / max(0.09, view_dir.y + 0.14);
        let c1 = value_noise(at * 0.65 + vec2f(t * 0.007, t * 0.003));
        let c2 = value_noise(at * 1.9 - vec2f(t * 0.005, 0.0));
        let clouds = smoothstep(0.36, 0.80, c1 * 0.66 + c2 * 0.34);
        let cloud_lit = mix(vec3f(0.13, 0.16, 0.21), vec3f(0.36, 0.31, 0.27), pow(max(dot(view_dir, f.light.xyz), 0.0), 3.0));
        sky = mix(sky, cloud_lit, clouds * 0.62 * smoothstep(-0.01, 0.22, view_dir.y));

        // Low silver-amber dusk sun glow on the horizon ridge
        let sun_dot = max(dot(view_dir, f.light.xyz), 0.0);
        sky += vec3f(0.95, 0.54, 0.26) * pow(sun_dot, 8.0) * 0.38;
        sky += vec3f(1.55, 1.08, 0.62) * pow(sun_dot, 64.0) * 0.95;
        return vec4f(finish_tone(sky), 1.0);
    }

    // 6: Emissive (headlights, floodlight lamps, beacon, tracers, star muzzle flash)
    if mat == 6u {
        let glow = srgb_decode(v.color) * 4.2;
        return vec4f(finish_tone(glow), 1.0);
    }

    // Smooth vertex normal when provided, fallback to screen-space geometric normal
    let n_len_sq = dot(v.n, v.n);
    var n = v.n;
    if n_len_sq < 0.01 {
        let raw_n = cross(dpdx(p), dpdy(p));
        n = normalize(select(raw_n, vec3f(0.0, 1.0, 0.0), dot(raw_n, raw_n) < 1e-12));
    } else {
        n = n * inverseSqrt(n_len_sq);
    }
    if dot(n, view_dir) > 0.0 {
        n = -n;
    }

    // 8: Translucent smoke plume
    if mat == 8u {
        let puff = value_noise(p.xy * 0.65 + vec2f(t * 0.12, p.z * 0.4));
        let shade_s = 0.28 + 0.52 * max(dot(n, f.light.xyz), 0.0);
        return vec4f(finish_tone(vec3f(0.24, 0.27, 0.30) * shade_s * (0.82 + 0.28 * puff)), 0.72);
    }

    // 7: Architectural / Guard-Booth Glass Pane
    if mat == 7u {
        let fresnel = pow(max(1.0 - abs(dot(view_dir, n)), 0.0), 2.6);
        let warm_in = select(vec3f(0.06, 0.09, 0.11), vec3f(0.32, 0.21, 0.10), p.z < -6.0 || p.z > 15.0);
        let reflect_sky = vec3f(0.22, 0.28, 0.36);
        let glass = mix(warm_in, reflect_sky, fresnel);
        return vec4f(finish_tone(glass), 0.32 + 0.50 * fresnel);
    }

    let coord = select(select(p.xy, p.zy, abs(n.x) > 0.6), p.xz, abs(n.y) > 0.65);
    let macro_n = value_noise(p.xz * 0.065);
    let med_n = value_noise(coord * 1.45);
    let fine_n = hash2(floor(coord * 24.0));
    var albedo = srgb_decode(v.color);
    var rough = clamp(v.ao_rough.y, 0.18, 0.98);
    var spec_strength = 0.08;

    if mat == 1u {
        // Alpine pine-needle tundra, dark wet granite cliff faces & high-altitude frost
        let pine_moss = mix(vec3f(0.036, 0.052, 0.030), vec3f(0.068, 0.066, 0.042), macro_n);
        let granite = vec3f(0.062, 0.066, 0.072) * (0.76 + 0.42 * med_n);
        let frost = vec3f(0.24, 0.27, 0.31) * (0.88 + 0.16 * med_n);
        var ground = mix(granite, pine_moss, smoothstep(0.72, 0.90, abs(n.y)));
        let snow_mask = smoothstep(11.5, 24.0, p.y) * smoothstep(0.62, 0.86, abs(n.y));
        ground = mix(ground, frost, snow_mask * 0.72);
        albedo = ground * (0.86 + 0.22 * med_n);
        rough = 0.92;
        spec_strength = 0.04;
    } else if mat == 2u {
        // Dark wet weathered tarmac highway & outpost courtyard apron
        let wet = smoothstep(0.35, 0.75, value_noise(p.xz * 0.18));
        var road = albedo * (0.76 + 0.28 * med_n + 0.10 * fine_n);
        if p.z > 21.5 {
            let rx = select(0.0, 4.6 * sin((p.z - 54.0) * 0.042), p.z > 54.0);
            let dist_c = abs(p.x - rx);
            let dash = step(0.42, fract(p.z * 0.14)) * (1.0 - smoothstep(0.06, 0.14, dist_c));
            let edge_l = 1.0 - smoothstep(0.05, 0.12, abs(dist_c - 3.35));
            road = mix(road, vec3f(0.34, 0.26, 0.09), dash * 0.72);
            road = mix(road, vec3f(0.24, 0.25, 0.24), edge_l * 0.42);
        }
        // Weathered white stop line just south of checkpoint gate
        if abs(p.z - 22.0) < 0.22 && abs(p.x) < 3.4 {
            road = mix(road, vec3f(0.30, 0.30, 0.28), 0.55);
        }
        albedo = road;
        rough = mix(0.68, 0.32, wet);
        spec_strength = mix(0.10, 0.28, wet);
    } else if mat == 3u {
        // Reinforced poured concrete & masonry: lift seams + aggregate + base moisture
        let lift = 1.0 - 0.16 * (1.0 - smoothstep(0.0, 0.06, abs(fract(p.y * 0.85) - 0.5)));
        let base_damp = mix(0.72, 1.0, smoothstep(0.0, 0.58, p.y));
        albedo *= lift * base_damp * (0.84 + 0.22 * med_n + 0.08 * fine_n);
        rough = 0.86;
        spec_strength = 0.05;
    } else if mat == 4u {
        // Matte painted tactical vehicle / brushed steel / carbine receiver
        albedo *= 0.90 + 0.12 * med_n + 0.05 * fine_n;
        spec_strength = 0.26;
    } else if mat == 5u {
        // Weathered timber barricade & crates
        let grain = value_noise(vec2f(coord.x * 1.4, coord.y * 7.5));
        albedo *= 0.82 + 0.28 * grain;
        rough = 0.84;
        spec_strength = 0.06;
    } else if mat == 9u {
        // Character uniform & tactical kit (clean silhouette readability)
        albedo *= 0.90 + 0.14 * med_n;
        rough = 0.78;
        spec_strength = 0.12;
    } else {
        albedo *= 0.88 + 0.16 * med_n;
    }

    // Key directional dusk sun + 4-tap PCF shadows
    let sun_vis = sample_shadow(p, n);
    let ndl = max(dot(n, f.light.xyz), 0.0);
    let sun_col = vec3f(1.25, 0.98, 0.76) * f.light.w;
    var lighting = sun_col * ndl * sun_vis;

    // Specular highlight from sun (Blinn-Phong)
    let half_s = normalize(f.light.xyz + to_eye);
    let shininess = mix(96.0, 8.0, rough);
    let spec_s = pow(max(dot(n, half_s), 0.0), shininess) * spec_strength * sun_vis * f.light.w;
    var spec_accum = sun_col * spec_s;

    // Cold twilight sky / dark charcoal ground hemisphere ambient, modulated by vertex AO
    let ao = clamp(v.ao_rough.x, 0.28, 1.0);
    let sky_hemi = mix(vec3f(0.032, 0.038, 0.046), vec3f(0.11, 0.15, 0.22), n.y * 0.5 + 0.5) * ao;
    lighting += sky_hemi;

    // 4 dynamic world lights (headlight beam pool, gatehouse floodlight, watchtower, bunker)
    for (var i = 0u; i < 4u; i = i + 1u) {
        let lp = f.lights_pos[i];
        let lc = f.lights_col[i].rgb;
        if lp.w > 0.0 {
            let to_l = lp.xyz - p;
            let d2 = dot(to_l, to_l);
            let atten = 1.0 / (1.0 + d2 * lp.w);
            let ldir = to_l * inverseSqrt(max(d2, 0.0001));
            let l_ndl = max(dot(n, ldir), 0.0);
            // Soft wrap inside enclosed bunker/floodlit pools
            let wrap = max(l_ndl, 0.12 * smoothstep(0.0, 0.4, atten));
            lighting += lc * wrap * atten;
            let h_l = normalize(ldir + to_eye);
            let sp = pow(max(dot(n, h_l), 0.0), shininess) * spec_strength * atten;
            spec_accum += lc * sp;
        }
    }

    // Dynamic weapon muzzle flash
    if f.flash.w > 0.01 {
        let to_fl = f.flash.xyz - p;
        let fd2 = dot(to_fl, to_fl);
        let fl_dir = to_fl * inverseSqrt(max(fd2, 0.0001));
        let fl_att = f.flash.w / (1.0 + fd2 * 0.09);
        lighting += vec3f(3.4, 1.85, 0.65) * max(dot(n, fl_dir), 0.22) * fl_att;
    }

    // Subtle rim silhouette separation on characters & matte vehicle metal
    if mat == 4u || mat == 9u {
        let rim = pow(max(1.0 - max(dot(n, to_eye), 0.0), 0.0), 3.2);
        spec_accum += vec3f(0.14, 0.19, 0.26) * rim * ao * 0.55;
    }

    var rgb = albedo * lighting + spec_accum;

    // Height-aware cold alpine twilight fog (stays crisp inside the bunker!)
    let fog_density = select(0.0058, 0.0018, p.z < -8.0 && abs(p.x) < 7.6 && p.y < 3.5);
    let fog = 1.0 - exp(-dist * fog_density);
    let fog_col = mix(vec3f(0.15, 0.20, 0.26), vec3f(0.24, 0.23, 0.24), pow(max(dot(view_dir, f.light.xyz), 0.0), 4.0) * 0.45);
    rgb = mix(rgb, fog_col, fog * 0.86);

    // Blood-loss desaturation when wounded
    let luma = dot(rgb, vec3f(0.299, 0.587, 0.114));
    rgb = mix(rgb, vec3f(luma), clamp(f.fx.y * 0.55, 0.0, 0.6));

    return vec4f(finish_tone(rgb), 1.0);
}

// =========================================================================
// Diegetic 3D In-World Command Bunker CRT Terminal Pass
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
    let centered = (v.uv - vec2f(0.5)) * 2.0;
    let bezel_vig = clamp(1.0 - dot(centered, centered) * 0.24, 0.45, 1.0);
    let glow = (s * scan * 1.15 + vec3f(0.003, 0.012, 0.006)) * bezel_vig;
    return vec4f(finish_tone(glow), 1.0);
}
