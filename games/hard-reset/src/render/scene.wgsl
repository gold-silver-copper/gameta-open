// HARD RESET's scene: instanced primitives with procedural materials, lit
// by the sun (two cascades), the sky and up to 32 lamps. A grid of the
// room's filled cells (vox_tex) keeps each light in its own space.

struct Light { pos: vec4<f32>, col: vec4<f32> }
struct Panel { x: vec4<f32>, y: vec4<f32>, z: vec4<f32> }

struct Globals {
    view_proj: mat4x4<f32>,
    inv_view_proj: mat4x4<f32>,
    shadow: array<mat4x4<f32>, 2>,
    eye: vec4<f32>,      // xyz, time
    sun_dir: vec4<f32>,  // toward the sun, daylight
    sun_col: vec4<f32>,  // rgb, rain
    sky_col: vec4<f32>,  // zenith rgb, snow
    hor_col: vec4<f32>,  // horizon rgb, fog density
    vox_min: vec4<f32>,  // the grid's corner, a cell's size
    vox_dim: vec4<f32>,  // cells each way
    misc: vec4<f32>,     // a shadow texel, night 0..1, bins per pixel
    lights: array<Light, 32>,
    panels: array<Panel, 128>,
    light_bins: array<vec4<u32>, 32>, // column, row, distance, unused
}

@group(0) @binding(0) var<uniform> g: Globals;
@group(0) @binding(1) var shadow_map: texture_depth_2d_array;
@group(0) @binding(2) var shadow_samp: sampler_comparison;
@group(0) @binding(3) var vox_tex: texture_3d<f32>;
@group(0) @binding(4) var lin_samp: sampler;

struct VIn {
    @location(0) pos: vec3<f32>,
    @location(1) nrm: vec3<f32>,
    @location(2) m0: vec4<f32>,
    @location(3) m1: vec4<f32>,
    @location(4) m2: vec4<f32>,
    @location(5) m3: vec4<f32>,
    @location(6) color: vec4<f32>,
    @location(7) params: vec4<f32>,
}

struct VOut {
    @builtin(position) @invariant clip: vec4<f32>,
    @location(0) wpos: vec3<f32>,
    @location(1) nrm: vec3<f32>,
    @location(2) lpos: vec3<f32>,
    @location(3) @interpolate(flat) half: vec3<f32>,
    @location(4) @interpolate(flat) color: vec4<f32>,
    @location(5) @interpolate(flat) params: vec4<f32>,
    @location(6) @interpolate(flat) ax: vec3<f32>,
    @location(7) @interpolate(flat) ay: vec3<f32>,
    @location(8) @interpolate(flat) az: vec3<f32>,
}

@vertex
fn vs_main(v: VIn) -> VOut {
    var o: VOut;
    let s = max(vec3<f32>(length(v.m0.xyz), length(v.m1.xyz), length(v.m2.xyz)), vec3<f32>(1e-6));
    let w = v.m0.xyz * v.pos.x + v.m1.xyz * v.pos.y + v.m2.xyz * v.pos.z + v.m3.xyz;
    let ln = v.nrm / (s * s);
    o.clip = g.view_proj * vec4<f32>(w, 1.0);
    o.wpos = w;
    o.nrm = normalize(v.m0.xyz * ln.x + v.m1.xyz * ln.y + v.m2.xyz * ln.z);
    o.lpos = v.pos * s;
    o.half = s;
    o.color = v.color;
    o.params = v.params;
    o.ax = v.m0.xyz / s.x;
    o.ay = v.m1.xyz / s.y;
    o.az = v.m2.xyz / s.z;
    return o;
}

// Posed surfaces already arrive in world space. A negative bevel marks
// continuous cloth coordinates, and bit 5 selects the ghost treatment.
@vertex
fn vs_body(
    @location(0) pos: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) color: vec3<f32>,
    @location(4) material: f32,
) -> VOut {
    var o: VOut;
    o.clip = g.view_proj * vec4<f32>(pos, 1.0);
    o.wpos = pos;
    o.nrm = normal;
    o.lpos = vec3<f32>(uv, 0.0);
    o.color = vec4<f32>(color, 0.0);
    let ghost = step(32.0, material);
    o.params = vec4<f32>(material - 32.0 * ghost, -1.0, 0.0, 1.0 + ghost);
    return o;
}

struct SkyOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) ndc: vec2<f32>,
}

@vertex
fn vs_sky(@builtin(vertex_index) i: u32) -> SkyOut {
    var o: SkyOut;
    o.clip = fullscreen(i);
    o.ndc = o.clip.xy;
    return o;
}

// ---- noise

fn fbm(p: vec2<f32>) -> f32 {
    var s = 0.0;
    var a = 0.5;
    var q = p;
    for (var i = 0; i < 4; i++) {
        s += a * value_noise(q);
        q = q * 2.03 + vec2<f32>(17.3, 9.1);
        a *= 0.5;
    }
    return s / 0.9375;
}

// 1 on a joint between cells of x, 0 away from it; w is the joint's part of a cell.
fn seam(x: f32, w: f32) -> f32 {
    let f = fract(x);
    return 1.0 - smoothstep(0.0, w, min(f, 1.0 - f));
}


// ---- sky

fn sky_soft(d: vec3<f32>) -> vec3<f32> {
    var c = mix(g.hor_col.rgb, g.sky_col.rgb, smoothstep(0.0, 0.55, d.y));
    c = mix(c, g.hor_col.rgb * 0.3, 1.0 - smoothstep(-0.25, 0.0, d.y));
    let s = max(dot(d, g.sun_dir.xyz), 0.0);
    return c + g.sun_col.rgb * (0.12 * pow(s, 12.0));
}

fn sky_full(d: vec3<f32>) -> vec3<f32> {
    var c = sky_soft(d);
    let night = g.misc.y;
    let storm = g.sun_col.w + g.sky_col.w;
    let s = max(dot(d, g.sun_dir.xyz), 0.0);
    c += g.sun_col.rgb * (smoothstep(0.9993, 0.9997, s) * 12.0 + pow(s, 600.0) * 2.0) * (1.0 - storm);
    if d.y > 0.01 {
        let p = d.xz / (d.y + 0.12);
        let drift = vec2<f32>(g.eye.w * 0.006, 0.0);
        let cover = smoothstep(0.42 - storm * 0.4, 0.8 - storm * 0.3, fbm(p * 0.9 + drift));
        let cloud = g.hor_col.rgb * 0.9 + g.sun_col.rgb * 0.08;
        c = mix(c, cloud, cover * smoothstep(0.01, 0.2, d.y) * 0.75);
        let star = step(0.9965, hash2(floor(p * 160.0)));
        c += vec3<f32>(star * night * (1.0 - cover) * 1.5 * smoothstep(0.05, 0.3, d.y));
    }
    // a far skyline of slab blocks
    let az = atan2(d.x, d.z) * 22.0;
    let id = floor(az);
    let h = hash2(vec2<f32>(id, 7.0));
    let top = 0.05 + 0.2 * h * h;
    let gap = step(0.08, fract(az)) * step(fract(az), 0.92);
    if d.y < top * gap && d.y > -0.02 {
        var b = g.hor_col.rgb * mix(0.32, 0.55, hash2(vec2<f32>(id, 3.0)));
        let cell = vec2<f32>(floor(fract(az) * 7.0), floor(d.y * 260.0));
        let lit = step(0.72, hash2(cell + vec2<f32>(id * 13.0, 1.0)));
        b += vec3<f32>(1.0, 0.72, 0.4) * lit * night * 0.8;
        c = mix(b, c, 0.25);
    }
    return c;
}

@fragment
fn fs_sky(in: SkyOut) -> @location(0) vec4<f32> {
    let far = g.inv_view_proj * vec4<f32>(in.ndc, 0.5, 1.0);
    let d = normalize(far.xyz / far.w - g.eye.xyz);
    return vec4<f32>(sky_full(d), 1.0);
}

// ---- the grid

fn grid_uv(p: vec3<f32>) -> vec3<f32> {
    return (p - g.vox_min.xyz) / (g.vox_dim.xyz * g.vox_min.w);
}

fn occ(u: vec3<f32>) -> f32 {
    if any(u < vec3<f32>(0.0)) || any(u > vec3<f32>(1.0)) {
        return 0.0;
    }
    return textureSampleLevel(vox_tex, lin_samp, u, 0.0).r;
}

// Start in grid coordinates and convert the world-space ray once. Sample
// each step at its midpoint, without accumulating drift across steps.
fn march(start: vec3<f32>, ray: vec3<f32>, n: i32) -> f32 {
    var t = 1.0;
    let stride = ray / (g.vox_dim.xyz * g.vox_min.w * f32(n));
    for (var i = 0; i < n; i++) {
        let u = start + stride * (f32(i) + 0.5);
        t *= 1.0 - clamp(occ(u) * 1.4, 0.0, 1.0);
        if t < 0.02 {
            break;
        }
    }
    return t;
}

// One soft disc per triangle. A flake follows a world-space path determined
// by its index and simulation time, so scrubbing the replay needs no history.
struct Flake {
    @builtin(position) clip: vec4<f32>,
    @location(0) disc: vec2<f32>,
    @location(1) @interpolate(flat) center: vec3<f32>,
    @location(2) @interpolate(flat) fade: f32,
}

@vertex
fn vs_snow(@builtin(vertex_index) i: u32, @builtin(instance_index) id: u32) -> Flake {
    let seed = vec2<f32>(f32(id % 128u), f32(id / 128u));
    let origin = vec3<f32>(hash2(seed), hash2(seed + 31.7), hash2(seed + 67.3));
    let size = hash2(seed + 17.1);
    let t = g.eye.w;
    let phase = origin.y * 6.2832 + t * (0.8 + size);
    let drift = vec3<f32>(0.32 * t + 0.45 * sin(t * 0.65) + 0.19 * sin(phase),
        -(0.55 + 0.75 * size) * t, 0.12 * t + 0.22 * cos(phase));
    // Pick the nearest copy of a repeating 28 m volume. Fade before it wraps.
    let offset = (fract(origin + (drift - g.eye.xyz) / 28.0 + 0.5) - 0.5) * 28.0;
    let dist = length(offset);
    let fade = smoothstep(0.6, 1.8, dist) * (1.0 - smoothstep(9.0, 14.0, dist));
    let center = g.eye.xyz + offset;
    let clip = g.view_proj * vec4<f32>(center, 1.0);
    let rows = transpose(g.view_proj);
    let scale = vec2<f32>(length(rows[0].xyz), length(rows[1].xyz));
    let radius = min(0.012 + 0.017 * size, max(clip.w, 0.0) * 0.009);
    let disc = fullscreen(i).xy;
    let xy = clip.xy + disc * radius * scale * vec2<f32>(0.84, 1.0);
    return Flake(vec4<f32>(xy, clip.zw), disc, center, fade * (0.35 + 0.35 * size));
}

@fragment
fn fs_snow(in: Flake) -> @location(0) vec4<f32> {
    let soft = 1.0 - smoothstep(0.03, 1.0, dot(in.disc, in.disc));
    if soft * in.fade <= 0.0 {
        return vec4<f32>(0.0);
    }
    // Test the flake's column all the way up, not the camera's. Visit
    // every cell so even a single occupied roof layer stops snow below it.
    let cell = vec3<i32>(floor((in.center - g.vox_min.xyz) / g.vox_min.w));
    let dim = vec3<i32>(g.vox_dim.xyz);
    if all(cell.xz >= vec2<i32>(0)) && all(cell.xz < dim.xz) {
        for (var y = max(cell.y, 0); y < dim.y; y++) {
            if textureLoad(vox_tex, vec3<i32>(cell.x, y, cell.z), 0).r > 0.0 {
                return vec4<f32>(0.0);
            }
        }
    }
    let alpha = soft * in.fade;
    let light = vec3<f32>(0.82, 0.91, 1.0) * (0.13 + 1.45 * g.sun_dir.w);
    return vec4<f32>(light * alpha, alpha);
}

// Slab test on the segment from the lamp to the shaded point. Unlike the
// static march this uses no cell-sized bias that could skip a thin door.
fn screened(index: i32, count: i32, ray: vec3<f32>) -> bool {
    for (var j = 0; j < count; j++) {
        let panel = g.panels[index * 4 + j];
        // The lamp is furthest outside the first slab. If both endpoints
        // are on that side, skip the other axes and all three reciprocals.
        let dx = dot(ray, panel.x.xyz);
        let x = panel.x.w;
        if abs(x) > 1.0 && abs(x) + sign(x) * dx > 1.00001 {
            continue;
        }
        let origin = vec3<f32>(x, panel.y.w, panel.z.w);
        let d = vec3<f32>(dx, dot(ray, panel.y.xyz), dot(ray, panel.z.xyz));
        let inv = vec3<f32>(1.0) / select(d, vec3<f32>(1e-6), abs(d) < vec3<f32>(1e-6));
        let a = (-vec3<f32>(1.0) - origin) * inv;
        let b = (vec3<f32>(1.0) - origin) * inv;
        let lo = min(a, b);
        let hi = max(a, b);
        let enter = max(max(lo.x, lo.y), max(lo.z, 0.0));
        let leave = min(min(hi.x, hi.y), min(hi.z, 1.0));
        if enter < leave { return true; }
    }
    return false;
}

fn sun_shadow(p: vec3<f32>, n: vec3<f32>) -> f32 {
    var layer = 0;
    var q = g.shadow[0] * vec4<f32>(p + n * 0.03, 1.0);
    if max(abs(q.x), abs(q.y)) > 0.97 || q.z > 1.0 || q.z < 0.0 {
        layer = 1;
        q = g.shadow[1] * vec4<f32>(p + n * 0.09, 1.0);
        if max(abs(q.x), abs(q.y)) > 0.99 || q.z > 1.0 || q.z < 0.0 {
            return 1.0;
        }
    }
    let uv = q.xy * vec2<f32>(0.5, -0.5) + 0.5;
    var s = 0.0;
    for (var y = -1; y <= 1; y++) {
        for (var x = -1; x <= 1; x++) {
            let o = vec2<f32>(f32(x), f32(y)) * g.misc.x * 1.2;
            s += textureSampleCompareLevel(shadow_map, shadow_samp, uv + o, layer, q.z - 0.0004);
        }
    }
    return s / 9.0;
}

// ---- materials

struct Surf {
    alb: vec3<f32>,  // what the instance's colour is multiplied by
    keep: f32,       // how much of the instance's colour shows (the rest is grey)
    rough: f32,
    metal: f32,
    h: f32,          // height, in metres
}

fn surface(mat: u32, uv: vec2<f32>, wall: f32, fine: f32) -> Surf {
    var s: Surf;
    s.alb = vec3<f32>(1.0);
    s.keep = 1.0;
    s.rough = 0.6;
    s.metal = 0.0;
    s.h = 0.0;
    switch mat {
        case 0u: { // concrete, cast against boards
            let n1 = fbm(uv * 1.7);
            let pores = value_noise(uv * 70.0) * fine;
            let boards = seam(uv.y / 0.18, 0.06) * wall;
            let joints = max(seam(uv.x / 2.4, 0.004), seam(uv.y / 2.4, 0.004));
            let tv = (fract(uv / vec2<f32>(1.2, 0.9)) - 0.5) * vec2<f32>(1.2, 0.9);
            let tie = (1.0 - smoothstep(0.018, 0.03, length(tv))) * wall;
            let tone = hash2(vec2<f32>(floor(uv.y / 0.18), floor(uv.x / 2.4)));
            let streak = smoothstep(0.55, 0.85, value_noise(vec2<f32>(uv.x * 4.0, uv.y * 0.35))) * wall;
            s.alb = vec3<f32>(mix(0.8, 1.06, n1) * mix(0.95, 1.03, tone * wall) * (1.0 - 0.35 * tie)
                * (1.0 - 0.2 * streak) * (1.0 - 0.3 * joints));
            s.rough = 0.88 - 0.12 * streak;
            s.h = (n1 * 0.4 + pores * 0.12 - boards * 0.5 - tie * 1.2 - joints) * 0.006;
        }
        case 1u: { // plaster
            let n1 = fbm(uv * 6.0);
            s.alb = vec3<f32>(mix(0.94, 1.03, n1));
            s.rough = 0.92;
            s.h = (n1 * 0.5 + value_noise(uv * 40.0) * 0.2 * fine) * 0.0015;
        }
        case 2u: { // wood, in boards along u
            let row = floor(uv.y / 0.14);
            let off = hash2(vec2<f32>(row, 1.0)) * 1.8;
            let board = floor((uv.x + off) / 1.8);
            let tone = hash2(vec2<f32>(row, board));
            let grain = fbm(vec2<f32>(uv.x * 2.0 + tone * 9.0, uv.y * 42.0));
            let gap = max(seam(uv.y / 0.14, 0.035), seam((uv.x + off) / 1.8, 0.003));
            s.alb = vec3<f32>(mix(0.8, 1.1, grain) * mix(0.86, 1.06, tone) * (1.0 - 0.5 * gap));
            s.rough = 0.5 + 0.2 * grain;
            s.h = (grain * 0.3 * fine - gap) * 0.002;
        }
        case 3u: { // brushed metal
            let streak = value_noise(vec2<f32>(uv.x * 3.0, uv.y * 240.0));
            s.alb = vec3<f32>(mix(0.9, 1.05, streak));
            s.rough = 0.3 + 0.14 * streak;
            s.metal = 1.0;
            s.h = streak * fine * 0.0003;
        }
        case 5u: { // woven cloth
            let wv = 0.5 + 0.5 * sin(uv.x * 420.0) * sin(uv.y * 420.0);
            let fold = fbm(uv * 4.0);
            s.alb = vec3<f32>(mix(0.86, 1.04, fold) * mix(1.0, 0.88 + 0.12 * wv, fine));
            s.rough = 0.95;
            s.h = (wv * fine * 0.3 + fold) * 0.0015;
        }
        case 6u: { // glazed tile
            let gr = max(seam(uv.x / 0.15, 0.035), seam(uv.y / 0.15, 0.035));
            let tone = hash2(floor(uv / 0.15));
            s.alb = vec3<f32>(mix(0.93, 1.03, tone));
            s.keep = 1.0 - gr * 0.85;
            s.rough = mix(0.1, 0.8, gr);
            s.h = -gr * 0.0012;
        }
        case 7u: { // plastic
            s.rough = 0.42;
            s.h = value_noise(uv * 300.0) * fine * 0.00006;
        }
        case 8u: { // rubber
            s.alb = vec3<f32>(0.92 + 0.12 * value_noise(uv * 50.0));
            s.rough = 0.9;
            s.h = value_noise(uv * 90.0) * fine * 0.0006;
        }
        case 9u: { // a lamp's diffuser
            s.rough = 0.35;
        }
        case 10u: { // brick
            let row = floor(uv.y / 0.075);
            let ux = uv.x / 0.215 + 0.5 * fract(row * 0.5) * 2.0;
            let m = max(seam(ux, 0.045), seam(uv.y / 0.075, 0.13));
            let tone = hash2(vec2<f32>(floor(ux), row));
            s.alb = vec3<f32>(mix(0.72, 1.12, tone) * (0.9 + 0.2 * fbm(uv * 14.0)));
            s.keep = 1.0 - m * 0.9;
            s.rough = 0.9;
            s.h = (tone * 0.2 - m) * 0.004;
        }
        case 11u: { // stone paving
            let row = floor(uv.y / 0.3);
            let ux = uv.x / 0.6 + 0.5 * fract(row * 0.5) * 2.0;
            let m = max(seam(ux, 0.012), seam(uv.y / 0.3, 0.024));
            let tone = hash2(vec2<f32>(floor(ux), row));
            s.alb = vec3<f32>(mix(0.82, 1.08, tone) * (0.88 + 0.24 * fbm(uv * 8.0)) * (1.0 - 0.45 * m));
            s.rough = 0.78;
            s.h = (value_noise(uv * 30.0) * 0.15 * fine - m) * 0.004;
        }
        case 12u: { // leather
            let n1 = fbm(uv * 30.0);
            let crease = smoothstep(0.45, 0.55, value_noise(uv * 90.0)) * fine;
            s.alb = vec3<f32>(mix(0.84, 1.05, n1));
            s.rough = 0.48 + 0.2 * n1;
            s.h = (n1 * 0.6 + crease * 0.4) * 0.0012;
        }
        case 14u: { // leaves
            let n1 = fbm(uv * 9.0);
            let leaf = value_noise(uv * 45.0);
            s.alb = vec3<f32>(mix(0.9, 1.1, n1), 1.0, mix(0.8, 1.0, n1)) * mix(0.6, 1.25, leaf);
            s.rough = 0.7;
            s.h = leaf * 0.01;
        }
        case 15u: { // asphalt
            let sp = value_noise(uv * 160.0) * fine;
            let n1 = fbm(uv * 2.0);
            s.alb = vec3<f32>(mix(0.8, 1.1, n1) * (0.85 + 0.3 * sp));
            s.rough = 0.92;
            s.h = (sp + n1 * 0.3) * 0.003;
        }
        case 16u: { // carpet
            let n1 = value_noise(uv * 260.0) * fine;
            s.alb = vec3<f32>((0.85 + 0.25 * n1) * mix(0.92, 1.03, fbm(uv * 2.0)));
            s.rough = 1.0;
            s.h = n1 * 0.002;
        }
        case 17u: { // paper
            s.alb = vec3<f32>(0.96 + 0.06 * fbm(uv * 20.0));
            s.rough = 0.8;
        }
        case 18u: { // skin: soft colour variation, fine pores
            let pores = value_noise(uv * 510.0) * fine;
            let flush = value_noise(uv * 32.0) - 0.5;
            s.alb = vec3<f32>(1.0 + flush * 0.08, 0.98, 0.97);
            s.rough = 0.56 + 0.1 * pores;
            s.h = pores * 0.00008;
        }
        case 19u: { // hair, strands along the cut
            let strand = value_noise(uv * vec2<f32>(450.0, 12.0));
            s.alb = vec3<f32>(0.77 + strand * 0.48);
            s.rough = 0.38 + strand * 0.15;
            s.h = strand * fine * 0.00035;
        }
        case 20u: { // indigo twill, diagonal ribs
            let rib = sin((uv.x + uv.y * 0.62) * 1800.0) * fine;
            s.alb = vec3<f32>(0.93 + rib * 0.06 + 0.1 * value_noise(uv * 62.0));
            s.rough = 0.84;
            s.h = rib * 0.00012;
        }
        case 21u: { // brushed shirt cotton
            let nap = value_noise(uv * 320.0) * fine;
            s.rough = 0.96;
            s.alb = vec3<f32>(0.96 + nap * 0.08);
            s.h = nap * 0.00018;
        }
        default: {}
    }
    return s;
}

fn bump(n: vec3<f32>, p: vec3<f32>, h: f32) -> vec3<f32> {
    let dpx = dpdx(p);
    let dpy = dpdy(p);
    let r1 = cross(dpy, n);
    let r2 = cross(n, dpx);
    let det = dot(dpx, r1);
    let m = abs(det) * n - sign(det) * (dpdx(h) * r1 + dpdy(h) * r2);
    if dot(m, m) < 1e-24 {
        return n;
    }
    return normalize(m);
}

// Diffuse and GGX specular for light from l, times n.l.
fn shade(n: vec3<f32>, v: vec3<f32>, l: vec3<f32>, rough: f32, f0: vec3<f32>, diff: vec3<f32>) -> vec3<f32> {
    let ndl = max(dot(n, l), 0.0);
    let ndv = max(dot(n, v), 1e-3);
    let hv = normalize(v + l);
    let ndh = max(dot(n, hv), 0.0);
    let a = max(rough * rough, 0.02);
    let a2 = a * a;
    let dd = ndh * ndh * (a2 - 1.0) + 1.0;
    let k = (rough + 1.0) * (rough + 1.0) / 8.0;
    let vis = 0.25 / ((ndv * (1.0 - k) + k) * (ndl * (1.0 - k) + k));
    let f = f0 + (vec3<f32>(1.0) - f0) * pow(1.0 - max(dot(hv, v), 0.0), 5.0);
    let spec = min(f * (a2 / (dd * dd)) * vis, vec3<f32>(24.0));
    return (diff + spec) * ndl;
}

// Which two of a point's coordinates texture a face whose normal is n.
fn face_uv(p: vec3<f32>, n: vec3<f32>) -> vec2<f32> {
    let a = abs(n);
    if a.y >= a.x && a.y >= a.z {
        return p.xz;
    }
    if a.x > a.z {
        return p.zy;
    }
    return p.xy;
}

fn ghost_hole(in: VOut) -> bool {
    let px = vec2<i32>(in.clip.xy);
    return in.params.w > 1.5 && ((px.x + px.y) & 1) == 0;
}

// Only this cheap pass writes depth. The lighting pass can reject hidden
// fragments early, with no discard or shader-written depth.
@fragment
fn fs_depth(in: VOut) -> @location(0) vec4<f32> {
    if ghost_hole(in) {
        discard;
    }
    return vec4<f32>(0.0);
}

@fragment
fn fs_main(in: VOut) -> @location(0) vec4<f32> {
    let flag = in.params.w;
    let mat = u32(in.params.x + 0.5);
    let gn = normalize(in.nrm);
    var n = gn;
    // a box's edges, rounded in the normal alone
    let r = in.params.y;
    if r > 0.0 {
        let q = max(abs(in.lpos) - (in.half - vec3<f32>(r)), vec3<f32>(0.0));
        if dot(q, q) > 0.0 {
            let ln = normalize(q) * sign(in.lpos);
            n = normalize(in.ax * ln.x + in.ay * ln.y + in.az * ln.z);
        }
    }
    var tp = in.wpos;
    var pn = gn;
    if flag > 0.5 {
        tp = in.lpos;
        pn = vec3<f32>(dot(gn, in.ax), dot(gn, in.ay), dot(gn, in.az));
    }
    let uv = select(face_uv(tp, pn), tp.xy, r < 0.0);
    let wall = 1.0 - smoothstep(0.5, 0.8, abs(pn.y));
    let to_eye = g.eye.xyz - in.wpos;
    let dist = length(to_eye);
    let v = to_eye / max(dist, 1e-4);
    let fine = clamp(1.4 - dist / 9.0, 0.0, 1.0);
    var s = surface(mat, uv, wall, fine);
    n = bump(n, in.wpos, s.h);

    // chipped paint and scuffs, where the instance is worn
    let wear = in.params.z;
    if wear > 0.0 {
        let chip = smoothstep(1.0 - wear * 0.7, 1.08 - wear * 0.7, fbm(uv * 23.0) + 0.25 * fbm(uv * 90.0));
        s.keep *= 1.0 - chip;
        s.metal = max(s.metal, chip);
        s.rough = mix(s.rough + wear * 0.15 * fbm(uv * 9.0), 0.38, chip);
    }

    let cell = g.vox_min.w;
    let p0 = in.wpos + gn * (cell * 1.8);
    let start = grid_uv(p0);
    let up_dir = normalize(gn + vec3<f32>(0.0, 1.2, 0.0));
    let open = march(start, up_dir * 6.0, 5);
    let ao = 1.0 - 0.5 * occ(grid_uv(in.wpos + gn * (cell * 1.4)));

    // rain wets what the sky sees
    let rain = g.sun_col.w;
    let wet = rain * open * smoothstep(0.3, 0.9, gn.y);
    if wet > 0.0 {
        let puddle = smoothstep(0.5, 0.7, fbm(in.wpos.xz * 0.6)) * wet;
        s.rough = mix(s.rough, 0.07, max(wet * 0.45, puddle));
        n = normalize(mix(n, gn, puddle));
    }

    var alb = mix(vec3<f32>(0.45), in.color.rgb, s.keep) * s.alb * mix(1.0, 0.6, wet);
    // A matte dusting on exposed, upward-facing scenery, not on the
    // character or preview equipment. Keep the underlying grain and relief.
    let snow = g.sky_col.w * open * smoothstep(0.45, 0.95, gn.y);
    if snow > 0.0 && flag < 0.5 && mat != 9u {
        let sky = march(start, vec3<f32>(0.0, 12.0, 0.0), 16);
        let drift = value_noise(in.wpos.xz * 0.8);
        let powder = snow * sky * (0.18 + 0.34 * drift);
        alb = mix(alb, vec3<f32>(0.79, 0.86, 0.94), powder);
        s.rough = mix(s.rough, max(s.rough, 0.94), powder);
        s.metal *= 1.0 - powder;
    }
    alb = clamp(alb, vec3<f32>(0.0), vec3<f32>(1.0));
    let f0 = mix(vec3<f32>(0.04), alb, s.metal);
    let diff = alb * (1.0 - s.metal);
    let ndv = max(dot(n, v), 0.0);

    // the sun
    var col = vec3<f32>(0.0);
    if dot(n, g.sun_dir.xyz) > 0.0 && dot(gn, g.sun_dir.xyz) > 0.0 {
        col = shade(n, v, g.sun_dir.xyz, s.rough, f0, diff) * g.sun_col.rgb * sun_shadow(in.wpos, gn);
    }

    // the sky, daylight through the windows, and a floor of bounce
    var through = vec3<f32>(0.0);
    if open < 1.0 {
        let sun_flat = normalize(vec3<f32>(g.sun_dir.x, 0.25, g.sun_dir.z));
        let win_dir = normalize(gn * 0.5 + sun_flat);
        let win = march(start, win_dir * 8.0, 6) * (1.0 - open);
        through = (g.hor_col.rgb + g.sun_col.rgb * 0.1) * (0.6 * win * max(dot(n, win_dir), 0.25));
    }
    let hemi = mix(g.hor_col.rgb, g.sky_col.rgb, n.y * 0.5 + 0.5);
    let fill = hemi * 0.12 + vec3<f32>(0.006);
    let amb = hemi * open + through + fill;
    col += diff * amb * ao;
    // cloth and hair catch light at grazing angles, which is what makes a
    // sleeve read as round
    if mat == 18u {
        col += diff * amb * vec3<f32>(0.32, 0.15, 0.11) * (1.0 - ndv);
    }
    if mat == 5u || mat == 16u || mat == 19u || mat == 20u || mat == 21u {
        col += diff * (amb + g.sun_col.rgb * 0.05) * (pow(1.0 - ndv, 3.0) * 1.4);
    }

    // what a glossy surface mirrors: the sky where it shows, the room where not
    let rd = reflect(-v, n);
    let seen = march(start, rd * 5.0, 4);
    let env = mix(fill * 2.5, sky_soft(rd), seen);
    let fr = f0 + (max(vec3<f32>(1.0 - s.rough), f0) - f0) * pow(1.0 - ndv, 5.0);
    col += env * fr * (1.0 - s.rough * 0.75) * ao;

    // the lamps
    var lamp = vec3<f32>(0.0);
    // Low bit first keeps the original accumulation order. Each mask is
    // conservative; the exact range and surface tests still follow.
    let tile = min(vec2<u32>(in.clip.xy * g.misc.zw), vec2<u32>(31u));
    let band = min(u32(dist * 0.5), 31u);
    var mask = g.light_bins[tile.x].x & g.light_bins[tile.y].y & g.light_bins[band].z;
    while mask != 0u {
        let i = i32(firstTrailingBit(mask));
        mask &= mask - 1u;
        let light = g.lights[i];
        let d = light.pos.xyz - in.wpos;
        let dist2 = dot(d, d);
        // The fixture's own glow has a separate reach, even for tiny lamps.
        if mat == 9u && dist2 < 1.3 * 1.3 {
            lamp = max(lamp, light.col.rgb * (1.0 - smoothstep(0.5, 1.3, sqrt(dist2))));
        }
        if dist2 >= light.pos.w * light.pos.w || dot(n, d) <= 0.0 {
            continue;
        }
        if light.col.w > 0.0 && screened(i, i32(light.col.w), gn * 0.006 - d) {
            continue;
        }
        let vis = march(start, (light.pos.xyz - p0) * 0.9, 12);
        if vis == 0.0 {
            continue;
        }
        let far = sqrt(dist2);
        let l = d / max(far, 1e-3);
        let w = 1.0 - far / light.pos.w;
        let near = max(far, 0.3);
        let att = w * w / (1.0 + near * near * 0.6);
        col += shade(n, v, l, s.rough, f0, diff) * light.col.rgb * (att * vis);
    }

    // what glows of itself
    col += alb * in.color.a;
    if mat == 9u {
        col += alb * (min(lamp, vec3<f32>(1.5)) * 5.0 + vec3<f32>(0.03));
    }
    if flag > 1.5 {
        col = col * 0.4 + vec3<f32>(0.25, 0.9, 1.0) * (0.5 + 1.5 * pow(1.0 - ndv, 2.0));
    }

    let fog = 1.0 - exp(-dist * g.hor_col.w);
    col = mix(col, g.hor_col.rgb * 0.9, fog);
    // A hole can still tie the depth of a different surface. Adding zero
    // leaves both that surface and its first-hit alpha untouched.
    return select(vec4<f32>(col, 1.0), vec4<f32>(0.0), ghost_hole(in));
}

// Glass and water: premultiplied over what is behind.
@fragment
fn fs_glass(in: VOut) -> @location(0) vec4<f32> {
    let mat = u32(in.params.x + 0.5);
    let to_eye = g.eye.xyz - in.wpos;
    let v = normalize(to_eye);
    var n = normalize(in.nrm);
    if dot(n, v) < 0.0 {
        n = -n;
    }
    var alpha = 0.1;
    let rain = g.sun_col.w;
    if mat == 13u {
        let t = g.eye.w;
        let p = in.wpos.xz;
        let w = vec2<f32>(
            value_noise(p * 3.0 + vec2<f32>(t * 0.3, t * 0.2)) - 0.5,
            value_noise(p * 3.0 + vec2<f32>(40.0 - t * 0.25, t * 0.35)) - 0.5,
        );
        n = normalize(n + vec3<f32>(w.x, 0.0, w.y) * (0.14 + 0.5 * rain));
        alpha = 0.8;
    } else {
        alpha += fbm(face_uv(in.wpos, n) * 2.5) * 0.07;
    }
    let ndv = max(dot(n, v), 0.0);
    let fres = 0.04 + 0.96 * pow(1.0 - ndv, 5.0);
    let rd = reflect(-v, n);
    let p0 = in.wpos + n * (g.vox_min.w * 1.8);
    let seen = march(grid_uv(p0), rd * 5.0, 4);
    let hemi = mix(g.hor_col.rgb, g.sky_col.rgb, 0.5);
    let env = mix(hemi * 0.3, sky_soft(rd), seen);
    var spec = 0.0;
    if dot(n, g.sun_dir.xyz) > 0.0 {
        let hv = normalize(v + g.sun_dir.xyz);
        spec = pow(max(dot(n, hv), 0.0), 500.0) * 6.0 * sun_shadow(in.wpos, n);
    }
    let a = clamp(alpha + fres * 0.85, 0.0, 1.0);
    let body = in.color.rgb * hemi * 0.35 * alpha;
    return vec4<f32>(body + env * fres + g.sun_col.rgb * spec, a);
}

// Light effects, added: a beam, a spark, a ring, an orb, a marker.
@fragment
fn fs_fx(in: VOut) -> @location(0) vec4<f32> {
    let kind = u32(in.params.x + 0.5);
    let v = normalize(g.eye.xyz - in.wpos);
    let ndv = abs(dot(normalize(in.nrm), v));
    let d = length(in.lpos.xy / max(in.half.xy, vec2<f32>(1e-5)));
    var k = 0.0;
    switch kind {
        case 0u: {
            k = pow(ndv, 1.5) * 2.5;
        }
        case 1u: {
            k = exp(-d * d * 5.0) * 2.0 - 0.014;
        }
        case 2u: {
            let e = (d - 0.78) / 0.09;
            k = exp(-e * e) * 1.6;
        }
        case 3u: {
            k = pow(ndv, 3.0) * 2.0 + pow(1.0 - ndv, 2.0) * 0.8;
        }
        default: {
            let up = in.lpos.y / max(in.half.y, 1e-5);
            k = (0.25 + pow(1.0 - ndv, 2.0)) * (1.0 - smoothstep(-1.0, 1.0, up));
        }
    }
    return vec4<f32>(in.color.rgb * max(k, 0.0) * in.color.a, 1.0);
}
