// RUSHNYK — Procedural Carpatho-Rusyn homespun linen, 3D twisted-strand
// cross-stitch (*khrestyk*), crystallographic wallpaper morphing, 3D wind-billowed
// ceremonial Tree of Life cloth, 3D stepped *kylym* tapestry loom tunnel, and
// Carpathian indigo twilight panorama.

import package::engine::math::{PI, TAU, sat};
import package::engine::view::{eng, ray};
import package::engine::hash::{hash11, hash21};
import package::engine::noise::{gnoise, fbm};

struct RushnykU {
    // mode (0..4), scene_t, morph_ab (p2mm->cmm), morph_bc (cmm->p4m)
    scene: vec4<f32>,
    // stitch_reveal (0..1.25), cells_per_unit, billow_amp, billow_speed
    stitch: vec4<f32>,
    // primary crimson/indigo RGB, metallic glint strength
    pal_a: vec4<f32>,
    // secondary charcoal/navy RGB, thread contrast
    pal_b: vec4<f32>,
    // ochre/saffron gold RGB, gold emissive boost
    pal_c: vec4<f32>,
    // forest pine RGB, linen warmth
    pal_d: vec4<f32>,
    // ivory/pearl RGB, unused
    pal_e: vec4<f32>,
    // unbleached linen RGB, exposure
    linen: vec4<f32>,
    // bass, mid, high, beat_pulse
    audio: vec4<f32>,
    // pan_x, pan_y, scroll_speed, twilight_amt
    env: vec4<f32>,
};

@group(1) @binding(0) var<uniform> R: RushnykU;
@group(1) @binding(1) var pat_kryvulka: texture_2d<f32>;
@group(1) @binding(2) var pat_wall: texture_2d_array<f32>;
@group(1) @binding(3) var pat_tree: texture_2d<f32>;
@group(1) @binding(4) var pat_kylym: texture_2d<f32>;

struct VOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) ndc: vec2<f32>,
};

@vertex
fn vs_cloth(@builtin(vertex_index) vi: u32) -> VOut {
    let x = f32((vi << 1u) & 2u) * 2.0 - 1.0;
    let y = f32(vi & 2u) * 2.0 - 1.0;
    var o: VOut;
    o.pos = vec4<f32>(x, y, 0.0, 1.0);
    o.ndc = vec2<f32>(x, y);
    return o;
}

// ------------------------------------------------------------------ palettes

fn thread_colour(id: i32) -> vec3<f32> {
    if (id == 1) { return R.pal_a.rgb; }
    if (id == 2) { return R.pal_b.rgb; }
    if (id == 3) { return R.pal_c.rgb; }
    if (id == 4) { return R.pal_d.rgb; }
    if (id == 5) { return R.pal_e.rgb; }
    // Metallic gold brocade thread (id == 6)
    return vec3<f32>(0.96, 0.68, 0.16);
}

// ------------------------------------------------------------------ linen micro-weave

struct YarnSample {
    albedo: vec3<f32>,
    normal: vec3<f32>,
    ao: f32,
    height: f32,
    metallic: f32,
    emissive: vec3<f32>,
    roughness: f32,
};

// Authentic 4x4 homespun Carpathian hemp/linen evenweave beneath each stitch cell.
fn eval_linen(cell_uv: vec2<f32>, base_col: vec3<f32>) -> YarnSample {
    let wuv = cell_uv * 4.0;
    let wi = floor(wuv);
    let wf = fract(wuv) - 0.5;

    // Homespun slub thickness variation along each individual warp and weft strand
    let slub_x = 0.055 * sin(cell_uv.y * 1.9 + hash11(wi.x * 1.37) * TAU)
               + 0.03 * (hash11(wi.x * 7.13) - 0.5);
    let slub_y = 0.055 * sin(cell_uv.x * 1.9 + hash11(wi.y * 1.73) * TAU)
               + 0.03 * (hash11(wi.y * 5.91) - 0.5);

    let r_warp = 0.37 + slub_x;
    let r_weft = 0.37 + slub_y;

    // Distance from warp (vertical, along Y) and weft (horizontal, along X) centerlines
    let dx = abs(wf.x);
    let dy = abs(wf.y);

    let warp_cov = 1.0 - smoothstep(r_warp - 0.07, r_warp + 0.05, dx);
    let weft_cov = 1.0 - smoothstep(r_weft - 0.07, r_weft + 0.05, dy);

    // Over-under interlacing parity
    let parity = (i32(wi.x) + i32(wi.y)) & 1;
    let warp_top = parity == 0;

    // Arch height of each yarn passing over or under the crossing
    let arch_w = cos(wf.y * PI);
    let arch_f = cos(wf.x * PI);

    let h_warp = select(0.28 - 0.16 * arch_w, 0.58 + 0.24 * arch_w, warp_top)
               * sqrt(max(0.0, 1.0 - min(1.0, (dx / max(r_warp, 0.1)) * (dx / max(r_warp, 0.1)))));
    let h_weft = select(0.58 + 0.24 * arch_f, 0.28 - 0.16 * arch_f, warp_top)
               * sqrt(max(0.0, 1.0 - min(1.0, (dy / max(r_weft, 0.1)) * (dy / max(r_weft, 0.1)))));

    let use_warp = (h_warp >= h_weft && warp_cov > 0.05) || weft_cov <= 0.05;
    let cov = max(warp_cov, weft_cov);

    // Subtle flax fiber twist striations and organic color shift per yarn
    var n_loc = vec3<f32>(0.0, 0.0, 1.0);
    var tint = 1.0;
    if (use_warp) {
        let twist = sin(wuv.y * 14.0 + wf.x * 16.0 + hash11(wi.x * 3.1) * TAU);
        let nx = clamp(wf.x / max(r_warp, 0.15), -0.95, 0.95) * 0.78 + twist * 0.08;
        let ny = select(-0.24, 0.24, warp_top) * sin(wf.y * PI);
        n_loc = normalize(vec3<f32>(nx, ny, 0.65));
        tint = 0.93 + 0.14 * hash11(wi.x * 2.31) + 0.04 * twist;
    } else {
        let twist = sin(wuv.x * 14.0 + wf.y * 16.0 + hash11(wi.y * 3.7) * TAU);
        let ny = clamp(wf.y / max(r_weft, 0.15), -0.95, 0.95) * 0.78 + twist * 0.08;
        let nx = select(0.24, -0.24, warp_top) * sin(wf.x * PI);
        n_loc = normalize(vec3<f32>(nx, ny, 0.65));
        tint = 0.93 + 0.14 * hash11(wi.y * 2.71) + 0.04 * twist;
    }

    // Subtle needle-pierce eye at cross-stitch cell corners (evenweave Aida/linen pore)
    let cf = fract(cell_uv);
    let corner_d = length(min(cf, 1.0 - cf));
    let pore_ao = smoothstep(0.03, 0.18, corner_d);

    let gap_ao = mix(0.16, 1.0, cov) * mix(0.55, 1.0, pore_ao);
    let macro_var = 0.95 + 0.10 * gnoise(vec3<f32>(cell_uv * 0.08, 1.7));

    var s: YarnSample;
    s.albedo = base_col * tint * macro_var * mix(0.62, 1.0, cov);
    s.normal = n_loc;
    s.ao = gap_ao;
    s.height = max(h_warp, h_weft) * 0.35;
    s.metallic = 0.0;
    s.emissive = vec3<f32>(0.0);
    s.roughness = 0.78;
    return s;
}

// ------------------------------------------------------------------ 3D cross-stitch (khrestyk)

fn eval_arm(
    f: vec2<f32>,
    over: bool,
    prog: f32,
    seed: f32,
    thick: f32,
) -> vec4<f32> {
    // Returns vec4(coverage, height, twist, across_norm)
    if (prog <= 0.001) {
        return vec4<f32>(0.0);
    }
    let c = f - vec2<f32>(0.5);
    // Diagonal coordinates: under-arm '\' goes (-0.5,+0.5)->(+0.5,-0.5); over-arm '/' goes (-0.5,-0.5)->(+0.5,+0.5)
    let along = select((c.x - c.y) * 0.70710678, (c.x + c.y) * 0.70710678, over);
    let across = select((c.x + c.y) * 0.70710678, (c.x - c.y) * 0.70710678, over);

    let half_len = 0.56;
    let tip = mix(-half_len, half_len, sat(prog));
    let in_len = (1.0 - smoothstep(tip - 0.05, tip + 0.04, along))
               * smoothstep(-half_len - 0.04, -half_len + 0.05, along);

    // Slight natural taper near the 4 corner needle holes
    let end_taper = sqrt(max(0.08, 1.0 - min(0.95, (along / 0.62) * (along / 0.62))));
    let half_w = thick * (0.78 + 0.28 * end_taper);
    let ad = abs(across);
    let cov = (1.0 - smoothstep(half_w - 0.055, half_w + 0.035, ad)) * in_len;

    // Cylindrical plump cross-section + arch over center crossing
    let cross_n = clamp(across / max(half_w, 0.08), -1.0, 1.0);
    let cyl = sqrt(max(0.0, 1.0 - cross_n * cross_n));
    let arch = select(
        0.55 + 0.22 * end_taper - 0.14 * exp(-along * along * 20.0),
        0.74 + 0.42 * end_taper + 0.14 * exp(-along * along * 14.0),
        over,
    );
    // 6-strand helical embroidery floss twist!
    let twist = sin(along * 26.0 + across * 14.0 + seed * TAU);
    let h = cov * (arch * (0.55 + 0.45 * cyl) + 0.05 * twist);
    return vec4<f32>(cov, h, twist, cross_n);
}

fn eval_cell(
    cell_uv: vec2<f32>,
    cell_data: vec4<f32>,
    reveal_progress: f32,
    linen_col: vec3<f32>,
    pulse: f32,
    morph_spark: f32,
) -> YarnSample {
    var base = eval_linen(cell_uv, linen_col);

    let col_id = i32(round(cell_data.r * 255.0));
    if (col_id <= 0) {
        return base;
    }

    let order = cell_data.g;
    let kind = i32(round(cell_data.b * 255.0));
    let relief = cell_data.a;

    // Live animated stitching progress for this individual cell!
    let local_prog = sat((reveal_progress - order) * 14.0);
    if (local_prog <= 0.001) {
        return base;
    }

    let f = fract(cell_uv);
    let cell_id = floor(cell_uv);
    let seed = hash21(cell_id);
    let is_gold = (col_id == 6) || (kind == 2);
    let thread_col = thread_colour(col_id) * (0.94 + 0.12 * seed);

    // Kind 1: Flat-weave *kylym* ribbed wool tapestry (full cell horizontal wool weft!)
    if (kind == 1) {
        let rib_y = fract(f.y * 2.0) - 0.5;
        let warp_dip = cos(f.x * TAU) * 0.15;
        let wool_fuzz = sin(f.x * 28.0 + f.y * 12.0 + seed * TAU) * 0.12;
        let ny = clamp(rib_y * 1.65, -0.9, 0.9);
        let nx = sin(f.x * TAU) * 0.25 + wool_fuzz * 0.2;
        var out: YarnSample;
        out.albedo = thread_col * (0.90 + 0.18 * (1.0 - abs(rib_y) * 1.3) + 0.08 * warp_dip);
        out.normal = normalize(vec3<f32>(nx, ny, 0.72));
        out.ao = 0.80 + 0.20 * (1.0 - abs(rib_y) * 1.4);
        out.height = 0.55 + 0.35 * relief + 0.12 * (1.0 - abs(rib_y) * 2.0);
        out.metallic = select(0.04, 0.82, is_gold);
        out.emissive = select(vec3<f32>(0.0), vec3<f32>(0.9, 0.55, 0.10) * (0.35 + 0.65 * pulse), is_gold);
        out.roughness = select(0.82, 0.26, is_gold);
        return out;
    }

    // Kind 3: *Merezhka* openwork drawn-thread hemstitch
    if (kind == 3) {
        let bar_x = abs(f.x - 0.5);
        let bar_y = abs(f.y - 0.5);
        let in_bar = (1.0 - smoothstep(0.14, 0.22, bar_x)) * (1.0 - smoothstep(0.36, 0.44, bar_y));
        base.ao = mix(base.ao * 0.38, 1.0, in_bar);
        base.albedo = mix(base.albedo * 0.45, thread_col, in_bar * 0.85);
        base.normal = normalize(mix(base.normal, vec3<f32>((f.x - 0.5) * 2.0, 0.0, 0.8), in_bar));
        return base;
    }

    // Kind 0 / 2: Authentic 3D Cross-Stitch X (*khrestyk*)
    let arm1_prog = sat(local_prog * 2.15);
    let arm2_prog = sat((local_prog - 0.44) * 1.82);
    let thick = 0.225 + 0.03 * relief + select(0.0, 0.015 * pulse, is_gold);

    let a1 = eval_arm(f, false, arm1_prog, seed, thick);
    let a2 = eval_arm(f, true, arm2_prog, seed + 0.37, thick * 1.04);

    // Contact shadow cast onto linen beneath the plump yarn
    let c = f - vec2<f32>(0.5);
    let d1 = abs((c.x + c.y) * 0.7071);
    let d2 = abs((c.x - c.y) * 0.7071);
    let sh1 = (1.0 - smoothstep(thick, thick + 0.15, d1)) * step(0.05, arm1_prog);
    let sh2 = (1.0 - smoothstep(thick, thick + 0.15, d2)) * step(0.05, arm2_prog);
    let linen_shadow = 1.0 - 0.64 * max(sh1, sh2);
    base.ao = base.ao * linen_shadow;
    base.albedo = base.albedo * mix(0.50, 1.0, linen_shadow);

    // Determine whether over-arm or under-arm wins at this fragment
    let cov = max(a1.x, a2.x);
    if (cov <= 0.01) {
        return base;
    }

    let use_over = a2.x > 0.25 || a2.y > a1.y;
    let arm = select(a1, a2, use_over);
    // Tangent along arm and perpendicular across arm
    let t_dir = select(vec2<f32>(0.7071, -0.7071), vec2<f32>(0.7071, 0.7071), use_over);
    let p_dir = select(vec2<f32>(0.7071, 0.7071), vec2<f32>(0.7071, -0.7071), use_over);

    // 3D twisted strand normal in cloth tangent space
    let slope_across = arm.w * 0.85;
    let slope_along = arm.z * 0.22;
    let n_xy = p_dir * slope_across + t_dir * slope_along;
    let n_yarn = normalize(vec3<f32>(n_xy.x, n_xy.y, 0.56));

    // Under-arm gets soft contact occlusion where the over-arm crosses above it!
    let under_ao = select(1.0 - 0.36 * sh2, 1.0, use_over);
    let yarn_shade = (0.86 + 0.16 * arm.z) * under_ao;

    // Active needle-tip golden glint right on the live stitching frontier!
    let frontier = sin(sat(local_prog) * PI);
    let needle_glow = vec3<f32>(1.8, 0.95, 0.28) * pow(frontier, 3.0) * (0.45 + 0.7 * pulse)
                    + vec3<f32>(1.4, 0.82, 0.25) * morph_spark;

    let gold_glow = select(
        vec3<f32>(0.0),
        vec3<f32>(0.95, 0.62, 0.12) * (0.20 + 0.45 * R.pal_c.w + 0.45 * pulse),
        is_gold,
    );

    var out: YarnSample;
    out.albedo = mix(base.albedo, thread_col * yarn_shade, cov);
    out.normal = normalize(mix(base.normal, n_yarn, cov));
    out.ao = mix(base.ao, 0.78 + 0.22 * under_ao, cov);
    out.height = mix(base.height, arm.y * (0.8 + 0.4 * relief), cov);
    out.metallic = mix(0.0, select(0.06, 0.88, is_gold), cov);
    out.emissive = (needle_glow + gold_glow) * cov;
    out.roughness = mix(base.roughness, select(0.46, 0.20, is_gold), cov);
    return out;
}

// ------------------------------------------------------------------ pattern fetchers

fn load_kryvulka(cell: vec2<i32>) -> vec4<f32> {
    let x = ((cell.x % 128) + 128) % 128;
    let y = (((cell.y + 64) % 128) + 128) % 128;
    return textureLoad(pat_kryvulka, vec2<i32>(x, y), 0);
}

fn load_wall(cell: vec2<i32>, layer: i32) -> vec4<f32> {
    let x = ((cell.x % 128) + 128) % 128;
    let y = ((cell.y % 128) + 128) % 128;
    return textureLoad(pat_wall, vec2<i32>(x, y), layer, 0);
}

fn load_tree(cell: vec2<i32>) -> vec4<f32> {
    if (cell.x < 0 || cell.x >= 192 || cell.y < 0 || cell.y >= 256) {
        return vec4<f32>(0.0, 1.0, 0.0, 0.0);
    }
    return textureLoad(pat_tree, cell, 0);
}

fn load_kylym(cell: vec2<i32>) -> vec4<f32> {
    let x = ((cell.x % 128) + 128) % 128;
    let y = ((cell.y % 128) + 128) % 128;
    return textureLoad(pat_kylym, vec2<i32>(x, y), 0);
}

// ------------------------------------------------------------------ 3D billowing cloth surface

fn cloth_z(p: vec2<f32>, t: f32, amp: f32, hanging: bool) -> f32 {
    if (amp <= 0.0001) {
        return 0.0;
    }
    // Gentle organic wind billow; if hanging (Scene 3), slightly pinned near top rod (y=+2.0)
    let pin = select(1.0, sat((2.15 - p.y) * 0.45), hanging);
    let w1 = sin(p.y * 1.55 - t * 1.35 + p.x * 0.55) * 0.54;
    let w2 = sin(p.x * 2.10 + p.y * 0.95 - t * 1.85) * 0.28;
    let w3 = cos(p.y * 3.40 - p.x * 1.30 - t * 2.40) * 0.14;
    let breath = sin(t * 0.75 + p.x * 0.9) * 0.08 * (1.0 + R.audio.x * 0.4);
    return amp * pin * (w1 + w2 + w3 + breath);
}

fn cloth_normal(p: vec2<f32>, t: f32, amp: f32, hanging: bool) -> vec3<f32> {
    let e = 0.015;
    let dzdx = (cloth_z(p + vec2<f32>(e, 0.0), t, amp, hanging) - cloth_z(p - vec2<f32>(e, 0.0), t, amp, hanging)) / (2.0 * e);
    let dzdy = (cloth_z(p + vec2<f32>(0.0, e), t, amp, hanging) - cloth_z(p - vec2<f32>(0.0, e), t, amp, hanging)) / (2.0 * e);
    return normalize(vec3<f32>(-dzdx, -dzdy, 1.0));
}

struct ClothHit {
    hit: bool,
    t: f32,
    p: vec3<f32>,
};

fn intersect_cloth(ro: vec3<f32>, rd: vec3<f32>, wt: f32, amp: f32, hanging: bool) -> ClothHit {
    var res: ClothHit;
    res.hit = false;
    res.t = 0.0;
    res.p = vec3<f32>(0.0);

    if (abs(rd.z) < 0.0005) {
        return res;
    }

    // Flat analytical plane when wind billow is off!
    if (amp <= 0.0005) {
        let d = -ro.z / rd.z;
        if (d > 0.01 && d < 60.0) {
            res.hit = true;
            res.t = d;
            res.p = ro + rd * d;
        }
        return res;
    }

    let z_max = amp * 1.35 + 0.02;
    let t_a = (z_max - ro.z) / rd.z;
    let t_b = (-z_max - ro.z) / rd.z;
    let t_min = max(0.02, min(t_a, t_b));
    let t_max = min(60.0, max(t_a, t_b));
    if (t_max <= t_min) {
        return res;
    }

    let steps = 32;
    let dt = (t_max - t_min) / f32(steps);
    var t_prev = t_min;
    var p_prev = ro + rd * t_prev;
    var f_prev = p_prev.z - cloth_z(p_prev.xy, wt, amp, hanging);

    for (var i = 1; i <= steps; i = i + 1) {
        let t_cur = t_min + f32(i) * dt;
        let p_cur = ro + rd * t_cur;
        let f_cur = p_cur.z - cloth_z(p_cur.xy, wt, amp, hanging);
        if (f_prev * f_cur <= 0.0) {
            // 6 steps of binary bisection for smooth, exact ray-cloth hit
            var lo = t_prev;
            var hi = t_cur;
            var flo = f_prev;
            for (var k = 0; k < 6; k = k + 1) {
                let mid = 0.5 * (lo + hi);
                let pm = ro + rd * mid;
                let fm = pm.z - cloth_z(pm.xy, wt, amp, hanging);
                if (flo * fm <= 0.0) {
                    hi = mid;
                } else {
                    lo = mid;
                    flo = fm;
                }
            }
            let tf = 0.5 * (lo + hi);
            res.hit = true;
            res.t = tf;
            res.p = ro + rd * tf;
            return res;
        }
        t_prev = t_cur;
        f_prev = f_cur;
    }
    return res;
}

// ------------------------------------------------------------------ lighting

fn shade_fabric(
    yarn: YarnSample,
    n_surf: vec3<f32>,
    rd: vec3<f32>,
    sun_dir: vec3<f32>,
    sun_col: vec3<f32>,
    sky_col: vec3<f32>,
    fill_col: vec3<f32>,
    sss_boost: f32,
) -> vec3<f32> {
    // Tangent-bitangent-normal frame on the cloth
    let t_vec = normalize(vec3<f32>(n_surf.z, 0.0, -n_surf.x));
    let b_vec = normalize(cross(n_surf, t_vec));
    let n = normalize(t_vec * yarn.normal.x + b_vec * yarn.normal.y + n_surf * yarn.normal.z);
    let v = -rd;
    let l = normalize(sun_dir);
    let h = normalize(l + v);

    // Wrapped diffuse for tactile raking sunlight & deep thread micro-shadows
    let ndl = dot(n, l);
    let diff = sat((ndl + 0.16) / 1.16);
    let wrap_back = sat((-ndl + 0.25) / 1.25) * sss_boost;

    // Warm fiber velvet rim + specular (metallic gold brocade catches HDR bloom!)
    let ndv = sat(dot(n, v));
    let ndh = sat(dot(n, h));
    let spec_pow = mix(22.0, 96.0, 1.0 - yarn.roughness);
    let spec_term = pow(ndh, spec_pow) * mix(0.14, 2.20, yarn.metallic);
    let spec_col = mix(vec3<f32>(1.0, 0.92, 0.78), yarn.albedo * 1.5 + vec3<f32>(0.55, 0.36, 0.08), yarn.metallic);

    // Grazing linen/silk sheen (subtle, preserves deep charcoal & crimson saturation)
    let sheen = pow(1.0 - ndv, 3.6) * (0.14 + 0.38 * sat(ndl + 0.25));

    // Backlit cloth subsurface transmission through unbleached homespun linen
    let sss = vec3<f32>(0.95, 0.56, 0.22) * wrap_back * (1.0 - yarn.metallic) * 0.14;

    let key = yarn.albedo * sun_col * diff * 0.88;
    let amb = yarn.albedo * (sky_col * (0.35 + 0.65 * sat(n.y * 0.5 + 0.5)) + fill_col * 0.22);
    let rim = (yarn.albedo * 0.75 + vec3<f32>(0.18, 0.14, 0.09)) * sun_col * sheen * 0.38;
    let spec = spec_col * sun_col * spec_term * (0.45 + 0.65 * R.pal_a.w);

    return (key + amb + rim + sss) * yarn.ao + spec + yarn.emissive;
}

// ------------------------------------------------------------------ backgrounds

// Scene 3 backdrop: Warm sunlit Carpathian wooden sanctuary / weaver's hall with golden sunbeams.
fn bg_workshop(rd: vec3<f32>, t: f32) -> vec3<f32> {
    let grad = sat(rd.y * 0.5 + 0.5);
    let base = mix(vec3<f32>(0.018, 0.010, 0.008), vec3<f32>(0.062, 0.036, 0.020), grad);
    // Diagonal golden afternoon sunbeams through Carpathian timber shutters
    let beam_coord = rd.x * 2.2 - rd.y * 1.35;
    let shaft1 = exp(-pow(beam_coord - 0.35, 2.0) * 7.5);
    let shaft2 = exp(-pow(beam_coord + 0.55, 2.0) * 11.0) * 0.60;
    let grain = 0.85 + 0.15 * gnoise(vec3<f32>(rd.xy * 5.0, t * 0.12));
    let sun_glow = vec3<f32>(0.85, 0.44, 0.14) * (shaft1 + shaft2) * 0.18 * grain;
    return base + sun_glow;
}

// Scene 5 backdrop: Deep velvety Carpathian indigo twilight mountain panorama with sunset glow & stars!
fn bg_carpathians(rd: vec3<f32>, t: f32) -> vec3<f32> {
    let y = rd.y;
    let zenith = vec3<f32>(0.007, 0.012, 0.048);
    let mid_sky = vec3<f32>(0.032, 0.030, 0.105);
    let horizon = vec3<f32>(0.68, 0.22, 0.08);
    let gold_band = vec3<f32>(1.05, 0.52, 0.14);

    var sky = mix(mid_sky, zenith, smoothstep(0.06, 0.56, y));
    sky = mix(horizon, sky, smoothstep(-0.08, 0.20, y));

    // Focused golden sunset glow low on the western Carpathian horizon
    let sun_dir = normalize(vec3<f32>(-0.46, 0.04, -0.88));
    let sun_amt = sat(dot(rd, sun_dir));
    sky = sky + gold_band * (pow(sun_amt, 8.0) * 0.48 + pow(sun_amt, 56.0) * 0.85);

    // Crisp twilight stars in the upper Carpathian indigo sky
    if (y > 0.10) {
        let sc = floor(rd.xy * 190.0);
        let sh = hash21(sc);
        if (sh > 0.991) {
            let tw = 0.55 + 0.45 * sin(t * 2.5 + sh * 90.0);
            let sf = smoothstep(0.10, 0.36, y);
            sky = sky + vec3<f32>(1.15, 1.05, 0.95) * tw * sf * 0.95;
        }
    }

    // 4 layered silhouetted Carpathian mountain ridges with cool-violet valley mist
    let az = atan2(rd.x, -rd.z);
    for (var layer = 0; layer < 4; layer = layer + 1) {
        let fl = f32(layer);
        let freq = 2.1 + fl * 1.4;
        let phase = fl * 3.7 + 1.1;
        let ridge = 0.02 - fl * 0.068
                  + (0.14 - fl * 0.022) * sin(az * freq + phase)
                  + (0.065 - fl * 0.01) * gnoise(vec3<f32>(az * (freq * 2.3) + phase, fl * 2.0, 0.5))
                  + 0.028 * gnoise(vec3<f32>(az * (freq * 5.2), fl * 4.1, 1.3));
        if (y < ridge) {
            let depth_f = fl / 3.0;
            let m_col = mix(vec3<f32>(0.042, 0.036, 0.095), vec3<f32>(0.008, 0.011, 0.034), depth_f);
            let mist = exp(-sat(ridge - y) * (18.0 - fl * 2.5)) * (0.42 - fl * 0.08);
            let mist_col = mix(vec3<f32>(0.36, 0.16, 0.22), vec3<f32>(0.08, 0.10, 0.24), depth_f);
            sky = mix(m_col, mist_col, mist);
        }
    }

    return sky;
}

// ------------------------------------------------------------------ Scene 4: 3D Kylym Loom Tunnel

fn render_kylym_loom(ro: vec3<f32>, rd: vec3<f32>, t: f32) -> vec3<f32> {
    let bass = R.audio.x;
    let mid = R.audio.y;
    let high = R.audio.z;
    let pulse = R.audio.w;

    // Gentle loom sway along the tunnel
    let speed = 1.65;
    let z_scroll = t * speed;

    // Raymarch an octagonal/stepped-terrace Carpathian tapestry tunnel!
    var d = 0.12;
    var hit = false;
    var p = ro;
    var mat_id = 0; // 0 = tapestry wall, 1 = vertical golden warp string

    for (var i = 0; i < 64; i = i + 1) {
        p = ro + rd * d;
        // Subtle meandering tunnel curve
        let z_w = p.z - z_scroll;
        let curve = vec2<f32>(sin(z_w * 0.16) * 0.55, cos(z_w * 0.13) * 0.38);
        let q = p.xy - curve;

        // Octagonal stepped kylym cross-section (super-norm / chamfered box)
        let aq = abs(q);
        let oct_r = max(max(aq.x, aq.y), (aq.x + aq.y) * 0.72);
        // Stepped geometric terrace relief along Z (pulsing gently with bass!)
        let terrace = floor(fract(z_w * 0.38) * 6.0) / 6.0;
        let step_in = (0.14 + 0.12 * bass) * sin(terrace * PI);
        let wall_rad = 1.85 - step_in;
        let d_wall = wall_rad - oct_r;

        // Taut vertical golden loom warp threads (*osnova*) stretched along the tunnel flanks!
        let warp_z = fract(z_w * 0.85) - 0.5;
        let side_x = abs(q.x) - (1.28 + 0.06 * sin(q.y * 4.0 + t * 5.0));
        // Harp-like lateral vibration driven by high/mid energy
        let vib = sin(q.y * 7.5 + t * 18.0 + floor(z_w * 0.85) * 2.1) * (0.012 + 0.032 * high);
        let d_warp = length(vec2<f32>(side_x + vib, warp_z / 0.85)) - 0.016;

        let step_d = min(d_wall, d_warp);
        if (step_d < 0.008) {
            hit = true;
            mat_id = select(0, 1, d_warp < d_wall);
            break;
        }
        d = d + max(step_d * 0.65, 0.025);
        if (d > 26.0) {
            break;
        }
    }

    // Deep woad-indigo tunnel depth with focused glowing saffron-crimson loom heart
    let fog_col = vec3<f32>(0.032, 0.022, 0.068);
    let heart_col = vec3<f32>(0.95, 0.44, 0.12) * (0.55 + 0.45 * bass)
                  + vec3<f32>(0.16, 0.04, 0.12);

    if (!hit) {
        return heart_col * 0.85;
    }

    let z_w = p.z - z_scroll;
    let curve = vec2<f32>(sin(z_w * 0.16) * 0.55, cos(z_w * 0.13) * 0.38);
    let q = p.xy - curve;

    // Golden vibrating warp thread hit!
    if (mat_id == 1) {
        let gold = vec3<f32>(1.45, 0.94, 0.32) * (0.75 + 0.65 * high + 0.55 * pulse);
        let fog = exp(-d * 0.11);
        return mix(fog_col, gold, fog);
    }

    // Map octagonal perimeter angle + longitudinal Z to discrete stepped kylym tapestry cells
    let ang = atan2(q.y, q.x);
    let u_cell = (ang / TAU + 0.5) * 256.0;
    let v_cell = z_w * 34.0;
    let cell_uv = vec2<f32>(u_cell, v_cell);
    let cell_i = vec2<i32>(floor(cell_uv));
    let cdata = load_kylym(cell_i);

    let yarn = eval_cell(cell_uv, cdata, 1.5, R.linen.rgb, pulse, 0.0);

    // Compute inward-facing wall normal
    let aq = abs(q);
    var n_wall = normalize(vec3<f32>(-q.x, -q.y, 0.0));
    if (aq.x > aq.y * 1.4) {
        n_wall = vec3<f32>(-sign(q.x), 0.0, 0.0);
    } else if (aq.y > aq.x * 1.4) {
        n_wall = vec3<f32>(0.0, -sign(q.y), 0.0);
    } else {
        n_wall = normalize(vec3<f32>(-sign(q.x), -sign(q.y), 0.0));
    }

    // Traveling lantern lights pulsing down the loom corridor
    let l1_pos = vec3<f32>(curve.x, curve.y + 0.3, ro.z - 2.4);
    let l2_pos = vec3<f32>(curve.x, curve.y - 0.2, ro.z - 7.5);
    let l1_dir = normalize(l1_pos - p);
    let l2_dir = normalize(l2_pos - p);
    let att1 = 1.0 / (1.0 + 0.12 * dot(l1_pos - p, l1_pos - p));
    let att2 = 1.0 / (1.0 + 0.08 * dot(l2_pos - p, l2_pos - p));

    // Perturb wall normal by horizontal wool rib micro-normal
    let tan_v = normalize(cross(n_wall, vec3<f32>(0.0, 0.0, 1.0)));
    let n = normalize(n_wall * yarn.normal.z + tan_v * yarn.normal.x + vec3<f32>(0.0, 0.0, yarn.normal.y));

    let diff1 = sat(dot(n, l1_dir) * 0.75 + 0.25) * att1;
    let diff2 = sat(dot(n, l2_dir) * 0.75 + 0.25) * att2;
    let spec1 = pow(sat(dot(n, normalize(l1_dir - rd))), 28.0) * att1 * (0.3 + 1.2 * yarn.metallic);

    let warm_l1 = vec3<f32>(1.18, 0.86, 0.58) * (0.95 + 0.35 * bass + 0.25 * pulse);
    let warm_l2 = vec3<f32>(0.92, 0.44, 0.22) * (0.90 + 0.35 * mid);

    // Glowing dye pulse along gold/saffron terraces
    let col_id = i32(round(cdata.r * 255.0));
    let dye_pulse = select(0.0, 0.28 * mid + 0.22 * pulse, col_id == 3 || col_id == 6);

    var col = yarn.albedo * (warm_l1 * diff1 * 1.15 + warm_l2 * diff2 * 0.95 + vec3<f32>(0.055, 0.042, 0.075)) * yarn.ao;
    col = col + vec3<f32>(1.15, 0.82, 0.36) * spec1 + yarn.emissive + yarn.albedo * dye_pulse;

    let fog = exp(-d * 0.115);
    let far_glow = mix(fog_col, heart_col * 0.55, exp(-abs(q.x * q.x + q.y * q.y) * 0.45));
    return mix(far_glow, col, fog);
}

// ------------------------------------------------------------------ fragment entry

@fragment
fn fs_cloth(in: VOut) -> @location(0) vec4<f32> {
    let ro = eng.eye.xyz;
    let rd = ray(in.ndc);
    let mode = i32(round(R.scene.x));
    let t = eng.clock.x;
    let pulse = R.audio.w;
    let exposure = R.linen.w;

    // Scene 4: 3D Stepped Carpathian Kylym Loom Tunnel
    if (mode == 3) {
        let c = render_kylym_loom(ro, rd, t);
        return vec4<f32>(c * exposure, 1.0);
    }

    let is_hanging_rushnyk = (mode == 2 || mode == 4);
    let amp = R.stitch.z;
    let wt = t * R.stitch.w;

    let hit = intersect_cloth(ro, rd, wt, amp, is_hanging_rushnyk);

    // Background for missed rays (Scenes 3 & 5 show workshop sunbeams / Carpathian twilight)
    if (!hit.hit) {
        if (mode == 4) {
            return vec4<f32>(bg_carpathians(rd, t) * exposure, 1.0);
        }
        return vec4<f32>(bg_workshop(rd, t) * exposure, 1.0);
    }

    let p = hit.p;

    // For ceremonial hanging rushnyk (Scene 3 & Scene 5), bound the cloth ribbon + woven fringe tassels!
    if (is_hanging_rushnyk) {
        let half_w = 1.50;
        let half_h = 2.00;
        let fringe_len = 0.36;

        let in_body = abs(p.x) <= half_w && abs(p.y) <= half_h;
        let in_fringe = abs(p.x) <= half_w && abs(p.y) > half_h && abs(p.y) <= half_h + fringe_len;

        if (!in_body && !in_fringe) {
            if (mode == 4) {
                return vec4<f32>(bg_carpathians(rd, t) * exposure, 1.0);
            }
            return vec4<f32>(bg_workshop(rd, t) * exposure, 1.0);
        }

        // Authentic braided linen fringe tassels (*toroky*) along the bottom & top hems!
        if (in_fringe) {
            let fy = abs(p.y) - half_h;
            let sway = sin(fy * 8.0 + p.x * 5.0 - wt * 2.2) * 0.015 * (fy / fringe_len);
            let strand_u = (p.x + half_w + sway) * 32.0;
            let sf = abs(fract(strand_u) - 0.5);
            let strand_id = floor(strand_u);
            let len_var = fringe_len * (0.82 + 0.18 * hash11(strand_id * 3.17));
            let is_tassel = sf < 0.24 && fy < len_var;
            if (!is_tassel) {
                if (mode == 4) {
                    return vec4<f32>(bg_carpathians(rd, t) * exposure, 1.0);
                }
                return vec4<f32>(bg_workshop(rd, t) * exposure, 1.0);
            }
            // Alternating crimson and natural linen braided fringe cords
            let is_red = (i32(strand_id) % 5) == 0;
            let f_col = select(R.linen.rgb * 0.92, R.pal_a.rgb * 1.15, is_red);
            let n_s = cloth_normal(p.xy, wt, amp, true);
            let sun_d = normalize(eng.sun.xyz);
            let lit = 0.35 + 0.85 * sat(dot(n_s, sun_d) * 0.6 + 0.4);
            let fringe_c = f_col * lit * (0.85 + 0.2 * cos(sf * 12.0));
            return vec4<f32>(fringe_c * exposure, 1.0);
        }

        // Map ceremonial cloth body [-1.5, 1.5] x [-2.0, 2.0] -> exact 192 x 256 stitch grid!
        let u_grid = (p.x + half_w) / (2.0 * half_w) * 192.0;
        let v_grid = (p.y + half_h) / (2.0 * half_h) * 256.0;
        let cell_uv = vec2<f32>(u_grid, v_grid);
        let cell_i = vec2<i32>(floor(cell_uv));
        let cdata = load_tree(cell_i);

        let n_surf = cloth_normal(p.xy, wt, amp, true);
        let yarn = eval_cell(cell_uv, cdata, R.stitch.x, R.linen.rgb, pulse, 0.0);

        // Lighting: Scene 3 warm raking afternoon sunlight vs Scene 5 golden-hour Carpathian twilight!
        let twilight = R.env.w;
        let sun_col = mix(vec3<f32>(1.32, 1.05, 0.76), vec3<f32>(1.65, 0.88, 0.36), twilight);
        let sky_col = mix(vec3<f32>(0.22, 0.20, 0.18), vec3<f32>(0.12, 0.15, 0.36), twilight);
        let fill_col = mix(vec3<f32>(0.20, 0.13, 0.09), vec3<f32>(0.26, 0.12, 0.18), twilight);

        var col = shade_fabric(yarn, n_surf, rd, eng.sun.xyz, sun_col, sky_col, fill_col, 0.95);

        // Selvedge stitched border crispness near the left/right edges of the rushnyk
        let edge_fade = smoothstep(half_w, half_w - 0.025, abs(p.x));
        col = col * (0.72 + 0.28 * edge_fade);

        // Golden-hour rim halo along billowing folds in Scene 5
        if (mode == 4) {
            let rim = pow(1.0 - sat(abs(dot(n_surf, -rd))), 2.6);
            col = col + vec3<f32>(1.35, 0.72, 0.24) * rim * 0.42;
        }
        return vec4<f32>(col * exposure, 1.0);
    }

    // Scenes 1 & 2 (Infinite woven linen field):
    let scale = R.stitch.y;
    let cell_uv = (p.xy + R.env.xy) * scale;
    let cell_i = vec2<i32>(floor(cell_uv));

    var cdata = vec4<f32>(0.0, 1.0, 0.0, 0.0);
    var morph_spark = 0.0;

    if (mode == 0) {
        // Scene 1: Endless *Kryvulka* river meander runner!
        cdata = load_kryvulka(cell_i);
    } else {
        // Scene 2: Crystallographic Wallpaper Symmetries (p2mm -> cmm -> p4m)!
        let m_ab = R.scene.z;
        let m_bc = R.scene.w;
        // Diamond wave-front phase across cells so stitches morph crisply stitch-by-stitch!
        let local_c = vec2<f32>(f32(((cell_i.x % 128) + 128) % 128) - 63.5, f32(((cell_i.y % 128) + 128) % 128) - 63.5);
        let phase = sat((abs(local_c.x) + abs(local_c.y)) / 127.0);

        if (m_bc > 0.001) {
            let edge = m_bc * 1.24 - 0.12;
            let use_c = phase < edge;
            cdata = select(load_wall(cell_i, 1), load_wall(cell_i, 2), use_c);
            morph_spark = exp(-pow((phase - edge) * 14.0, 2.0)) * sin(sat(m_bc) * PI);
        } else if (m_ab > 0.001) {
            let edge = m_ab * 1.24 - 0.12;
            let use_b = phase < edge;
            cdata = select(load_wall(cell_i, 0), load_wall(cell_i, 1), use_b);
            morph_spark = exp(-pow((phase - edge) * 14.0, 2.0)) * sin(sat(m_ab) * PI);
        } else {
            cdata = load_wall(cell_i, 0);
        }
    }

    let n_surf = cloth_normal(p.xy, wt, amp, false);
    let yarn = eval_cell(cell_uv, cdata, R.stitch.x, R.linen.rgb, pulse, morph_spark);

    // Warm sunlit Carpathian raking sunlight for macro linen & wallpaper fields
    let sun_col = vec3<f32>(1.28, 1.04, 0.76) * (1.0 + 0.08 * pulse);
    let sky_col = vec3<f32>(0.24, 0.22, 0.20);
    let fill_col = vec3<f32>(0.22, 0.15, 0.10);

    var col = shade_fabric(yarn, n_surf, rd, eng.sun.xyz, sun_col, sky_col, fill_col, 0.45);

    // Subtle distance warmth so wide wallpaper panoramas feel sunlit and grounded
    let dist_fade = exp(-hit.t * 0.035);
    col = mix(vec3<f32>(0.18, 0.12, 0.09), col, dist_fade);

    return vec4<f32>(col * exposure, 1.0);
}
