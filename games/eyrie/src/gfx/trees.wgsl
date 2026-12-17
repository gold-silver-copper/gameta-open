// The woods: one mesh, instanced, shaped per tree into a conifer's cone or
// a broadleaf's lumpy crown, swaying in the wind, lit like the land.

struct TOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) color: vec3<f32>,
};

struct Placed {
    p: vec3<f32>,
    n: vec3<f32>,
    c: vec3<f32>,
};

fn place(v: vec4<f32>, inst: vec4<f32>, vi: u32) -> Placed {
    let conifer = inst.w < 0.0;
    let tall = abs(inst.w);
    let seed = hash2(inst.xz);
    let ang = seed * 6.2832;
    let s = sin(ang);
    let c = cos(ang);
    var local: vec3<f32>;
    var n: vec3<f32>;
    var col: vec3<f32>;
    let leaf = albedo(inst.xz).rgb;
    // Stand on the ground as drawn, and reach deeper with distance, where
    // the drawn ground is coarser.
    let ground = drawn_height(inst.xz);
    let sink = 0.05 + min(length(inst.xz - u.cam.xz) / 6000.0, 0.4);
    if (v.w > 0.5) {
        // Trunk.
        let y = select(v.y * tall, -sink * tall, v.y < 0.0);
        local = vec3<f32>(v.x * 0.035 * tall, y, v.z * 0.035 * tall);
        n = normalize(vec3<f32>(v.x, 0.0, v.z));
        col = vec3<f32>(0.09, 0.065, 0.045);
    } else {
        let base = select(0.32, 0.12, conifer);
        let crown = tall * (1.0 - base);
        // Winter strips the broadleaf to a thin, twiggy crown.
        let winter = u.weather.x > 2.5;
        let bare = winter && !conifer;
        let rad = tall * select(0.36, 0.2, conifer) * select(1.0, 0.8, bare);
        var r: f32;
        if (conifer) {
            r = (1.0 - v.y) * 1.05 + 0.04;
            n = normalize(vec3<f32>(v.x, 0.55, v.z));
        } else {
            let k = 2.0 * v.y - 1.0;
            r = sqrt(max(1.0 - k * k, 0.0)) * (0.8 + 0.4 * hash3(vec3<f32>(inst.xz, f32(vi))));
            n = normalize(vec3<f32>(v.x * r, k * 0.8, v.z * r));
        }
        local = vec3<f32>(v.x * r * rad, base * tall + v.y * crown, v.z * r * rad);
        // The crown sways in the wind, more at the top.
        let gust = sin(u.cam.w * 1.3 + seed * 40.0) * 0.5 + 0.5;
        local += vec3<f32>(u.wind.x, 0.0, u.wind.y) * (0.004 * tall * v.y * gust);
        let tone = 0.75 + 0.5 * hash2(inst.zx + 3.1);
        col = leaf * tone * select(1.0, 0.7, conifer);
        if (bare) {
            col = vec3<f32>(0.11, 0.09, 0.075) * tone;
        } else if (!conifer && u.weather.x > 1.5) {
            // Autumn: some crowns turn early, gold to rust.
            let turn = hash2(inst.xz + 5.5);
            col = mix(col, mix(vec3<f32>(0.45, 0.28, 0.05), vec3<f32>(0.32, 0.09, 0.03), turn) * tone, smoothstep(0.3, 0.7, turn));
        }
        // Snow settles on the upper side of the boughs.
        let snow = min(u.rock.w * 1.5, 1.0) * smoothstep(0.2, 0.7, n.y) * select(0.85, 0.4, bare);
        col = mix(col, vec3<f32>(0.85, 0.88, 0.92), snow);
    }
    let rot = vec3<f32>(local.x * c - local.z * s, local.y, local.x * s + local.z * c);
    let nr = vec3<f32>(n.x * c - n.z * s, n.y, n.x * s + n.z * c);
    var o: Placed;
    o.p = vec3<f32>(inst.x, ground, inst.z) + rot;
    o.n = nr;
    o.c = col;
    return o;
}

@vertex
fn vs_tree(@builtin(vertex_index) vi: u32, @location(0) v: vec4<f32>, @location(1) inst: vec4<f32>) -> TOut {
    let pl = place(v, inst, vi);
    var o: TOut;
    o.world = pl.p;
    o.normal = pl.n;
    o.color = pl.c;
    o.clip = u.view_proj * vec4<f32>(pl.p, 1.0);
    let d = length(inst.xyz - u.cam.xyz);
    // Far trees thin out tree by tree (not pixel by pixel, which crawls).
    let fade = 1.0 - smoothstep(1800.0, 2800.0, d);
    if (hash2(inst.xz + 0.37) > fade) {
        o.clip = vec4<f32>(2.0, 2.0, 0.0, 1.0);
    }
    return o;
}

@vertex
fn vs_tree_shadow(@builtin(vertex_index) vi: u32, @location(0) v: vec4<f32>, @location(1) inst: vec4<f32>) -> @builtin(position) vec4<f32> {
    return u.shadow_vp * vec4<f32>(place(v, inst, vi).p, 1.0);
}

@fragment
fn fs_tree(i: TOut) -> @location(0) vec4<f32> {
    let n = normalize(i.normal);
    let wrap = max((dot(n, u.sun.xyz) + 0.35) / 1.35, 0.0);
    let shade = min(sun_seen(i.world + n * 0.8), terrain_shadow(i.world + vec3<f32>(0.0, 2.0, 0.0)))
        * cloud_shade(i.world);
    let v = normalize(u.cam.xyz - i.world);
    // Leaves glow a little with the sun behind them.
    let through = pow(max(dot(-v, u.sun.xyz), 0.0), 4.0) * 0.35;
    let sky_light = u.ambient.rgb * (0.55 + 0.45 * n.y) * 1.5;
    let lit = i.color * (u.sun_col.rgb * (wrap + through) * shade * 1.15 + sky_light);
    return vec4<f32>(haze(lit, i.world), 1.0);
}

// Grass and heather near the camera, made in the shader on a grid that
// moves with it: three blades a tuft, where the ground is green and open,
// leaning with the wind. Only drawn when flying low (weather.z).
const GRASS_N: u32 = 180u;
const GRASS_S: f32 = 0.9;

@vertex
fn vs_grass(@builtin(vertex_index) v: u32, @builtin(instance_index) i: u32) -> TOut {
    var o: TOut;
    o.clip = vec4<f32>(2.0, 2.0, 0.0, 1.0);
    let half = f32(GRASS_N) * 0.5;
    let gi = vec2<f32>(f32(i % GRASS_N), f32(i / GRASS_N)) - half;
    let cell = floor(u.cam.xz / GRASS_S) + gi;
    let seed = hash2(cell);
    let xz = (cell + vec2<f32>(seed, hash2(cell + 7.7))) * GRASS_S;
    let dist = length(xz - u.cam.xz);
    let fade = 1.0 - smoothstep(half * GRASS_S * 0.6, half * GRASS_S * 0.95, dist);
    let a = albedo(xz);
    let green = smoothstep(0.0, 0.04, a.g - max(a.r, a.b) * 0.92);
    let h = drawn_height(xz);
    let open = (1.0 - smoothstep(0.2, 0.5, a.a)) * smoothstep(1.0, 2.5, h);
    if (hash2(cell + 3.1) > green * open * fade * u.weather.z) {
        return o;
    }
    let blade = f32(v / 3u);
    let k = v % 3u;
    let ang = seed * 6.2832 + blade * 2.1;
    let side = vec3<f32>(cos(ang), 0.0, sin(ang));
    let tall = (0.3 + 0.6 * hash2(cell + blade)) * (1.0 - 0.6 * min(u.rock.w * 1.5, 1.0));
    let w = 0.07;
    let sway = vec3<f32>(u.wind.x, 0.0, u.wind.y) * (0.012 + 0.008 * sin(u.cam.w * 2.3 + seed * 30.0 + blade));
    var p = vec3<f32>(xz.x, h, xz.y) + side * (blade - 1.0) * 0.06;
    var shade = 0.55;
    if (k == 0u) {
        p -= side * w;
    } else if (k == 1u) {
        p += side * w;
    } else {
        p += vec3<f32>(0.0, tall, 0.0) + sway * tall * 4.0 + side.zyx * vec3<f32>(0.1, 0.0, -0.1) * tall;
        shade = 1.15;
    }
    o.world = p;
    o.normal = normalize(vec3<f32>(side.z, 1.6, -side.x));
    o.color = a.rgb * shade * (0.85 + 0.3 * hash2(cell + 9.2));
    o.clip = u.view_proj * vec4<f32>(p, 1.0);
    return o;
}

// Boulders: a sphere pushed about by noise into a stone, its base sunk and
// flattened, each one its own shape (seeded by where it lies).
fn rock_point(v: vec4<f32>, inst: vec4<f32>) -> Placed {
    let seed = vec3<f32>(inst.xz * 0.37, 0.0);
    let d = normalize(v.xyz);
    let lump = noise3(d * 1.7 + seed) * 0.55 + noise3(d * 4.1 + seed * 2.0) * 0.25;
    var r = 0.65 + lump;
    let squash = 0.55 + 0.35 * hash2(inst.xz + 1.9);
    var local = d * r * inst.w;
    local.y *= squash;
    // Facets: flat faces, cleaved stone rather than a blob.
    local = floor(local * (3.0 / inst.w) + 0.5) * (inst.w / 3.0) * 0.35 + local * 0.65;
    let ang = hash2(inst.zx) * 6.2832;
    let s = sin(ang);
    let c = cos(ang);
    let rot = vec3<f32>(local.x * c - local.z * s, local.y, local.x * s + local.z * c);
    var o: Placed;
    let ground = drawn_height(inst.xz);
    o.p = vec3<f32>(inst.x, ground - inst.w * 0.25, inst.z) + rot;
    o.n = normalize(vec3<f32>(d.x * c - d.z * s, d.y / squash, d.x * s + d.z * c));
    let strata = 0.8 + 0.35 * value_noise(vec2<f32>(o.p.y * 1.3, (o.p.x + o.p.z) * 0.2));
    let lichen = smoothstep(0.6, 0.8, noise3(o.p * 0.9)) * step(0.0, d.y);
    o.c = mix(u.rock.rgb * strata, vec3<f32>(0.32, 0.36, 0.16), lichen * 0.5);
    // Snow caps the stones in a snowy season.
    let snow = min(u.rock.w * 1.5, 1.0) * smoothstep(0.35, 0.75, d.y);
    o.c = mix(o.c, vec3<f32>(0.88, 0.9, 0.95), snow);
    return o;
}

@vertex
fn vs_rock(@location(0) v: vec4<f32>, @location(1) inst: vec4<f32>) -> TOut {
    let pl = rock_point(v, inst);
    var o: TOut;
    o.world = pl.p;
    o.normal = pl.n;
    o.color = pl.c;
    o.clip = u.view_proj * vec4<f32>(pl.p, 1.0);
    if (length(inst.xz - u.cam.xz) > 1600.0 * clamp(inst.w / 2.0, 0.4, 1.0)) {
        o.clip = vec4<f32>(2.0, 2.0, 0.0, 1.0);
    }
    return o;
}

@vertex
fn vs_rock_shadow(@location(0) v: vec4<f32>, @location(1) inst: vec4<f32>) -> @builtin(position) vec4<f32> {
    return u.shadow_vp * vec4<f32>(rock_point(v, inst).p, 1.0);
}

@fragment
fn fs_rock(i: TOut) -> @location(0) vec4<f32> {
    let n = normalize(i.normal);
    let lam = max(dot(n, u.sun.xyz), 0.0);
    let shade = min(sun_seen(i.world + n * 0.5), terrain_shadow(i.world + vec3<f32>(0.0, 1.0, 0.0)))
        * cloud_shade(i.world);
    let sky_light = u.ambient.rgb * (0.5 + 0.5 * n.y) * 1.5;
    let lit = i.color * (u.sun_col.rgb * lam * shade * 1.2 + sky_light);
    return vec4<f32>(haze(lit, i.world), 1.0);
}
