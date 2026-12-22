// The march, the light and the materials. Materials (a map's second component):
//   0 floor   1 protein, free   2 protein, holding   3 protein, blocked
//   4 substrate   5 inhibitor   6 lipid head   7 lipid tail   8 glowing hot
//   9 potassium   10 sodium   11 channel   12 pump   13 pale glass
//   14 a surface painted by the scene's field (paint_NAME)   15 negative charge   16 positive charge
//   17 a channel lit by the scene's field (paint_NAME)   18 haem holding oxygen
//   19 tense protein   20 relaxed protein   21 haem empty

fn calc_normal(p: vec3<f32>) -> vec3<f32> {
    let e = vec2<f32>(0.0012, 0.0);
    return normalize(vec3<f32>(
        map(p + e.xyy).x - map(p - e.xyy).x,
        map(p + e.yxy).x - map(p - e.yxy).x,
        map(p + e.yyx).x - map(p - e.yyx).x));
}

fn march(ro: vec3<f32>, rd: vec3<f32>, far: f32) -> vec2<f32> {
    var t = 0.0;
    var m = -1.0;
    for (var i = 0; i < 240; i++) {
        let h = map(ro + rd * t);
        if (h.x < 0.0006 * t + 0.0004) { m = h.y; break; }
        t += h.x * 0.9;
        if (t > far) { break; }
    }
    return vec2<f32>(t, m);
}

fn soft_shadow(ro: vec3<f32>, rd: vec3<f32>) -> f32 {
    var res = 1.0;
    var t = 0.02;
    for (var i = 0; i < 48; i++) {
        let h = map(ro + rd * t).x;
        res = min(res, 9.0 * h / t);
        t += clamp(h, 0.015, 0.35);
        if (res < 0.01 || t > 10.0) { break; }
    }
    return clamp(res, 0.0, 1.0);
}

fn ao(p: vec3<f32>, n: vec3<f32>) -> f32 {
    var occ = 0.0;
    var w = 1.0;
    for (var i = 1; i <= 5; i++) {
        let h = 0.025 * f32(i);
        occ += w * (h - map(p + n * h).x);
        w *= 0.7;
    }
    return clamp(1.0 - 3.0 * occ, 0.0, 1.0);
}

struct Mat { albedo: vec3<f32>, metal: f32, rough: f32, glow: vec3<f32>, sss: f32 };

fn lin(c: vec3<f32>) -> vec3<f32> { return pow(c, vec3<f32>(2.2)); }

fn material(m: f32, p: vec3<f32>) -> Mat {
    let id = i32(m + 0.5);
    let grain = hash(floor(p * 300.0)) * 0.03;
    switch id {
        case 0: { return Mat(vec3<f32>(0.03, 0.04, 0.065), 0.0, 0.8, vec3<f32>(0.0), 0.0); }
        case 1: { return Mat(lin(INK_WARM) * 0.8 + grain, 0.0, 0.55, vec3<f32>(0.0), 0.6); }
        case 2: { return Mat(lin(INK_GOLD) * 0.9 + grain, 0.0, 0.45, lin(INK_GOLD) * 0.12, 0.6); }
        case 3: { return Mat(lin(INK_PINK) * 0.8 + grain, 0.0, 0.5, lin(INK_PINK) * 0.06, 0.6); }
        case 4: { return Mat(lin(INK_SUBSTRATE), 0.0, 0.15, lin(INK_SUBSTRATE) * 0.35, 0.0); }
        case 5: { return Mat(lin(INK_INHIBITOR), 0.0, 0.15, lin(INK_INHIBITOR) * 0.35, 0.0); }
        case 6: { return Mat(lin(INK_LIPID) * 0.85 + grain, 0.0, 0.4, vec3<f32>(0.0), 0.4); }
        case 7: {
            // tails: thin upright strands
            let st = 0.55 + 0.45 * smoothstep(0.2, 0.5, abs(fract((p.x + p.z * 0.37) * 14.0) - 0.5));
            return Mat(lin(INK_LIPID) * vec3<f32>(0.46, 0.43, 0.38) * st, 0.0, 0.7, vec3<f32>(0.0), 0.3);
        }
        case 8: { return Mat(vec3<f32>(0.1), 0.0, 0.5, vec3<f32>(3.0, 0.7, 0.4), 0.0); }
        case 9: { return Mat(lin(INK_POTASSIUM), 0.0, 0.2, lin(INK_POTASSIUM) * 0.5, 0.0); }
        case 10: { return Mat(lin(INK_SODIUM), 0.0, 0.2, lin(INK_SODIUM) * 0.5, 0.0); }
        case 11: { return Mat(lin(INK_MEMBRANE_PROTEIN) * 0.55 + grain, 0.0, 0.45, vec3<f32>(0.0), 0.5); }
        case 12: { return Mat(lin(INK_MEMBRANE_PROTEIN) * 0.8 + grain, 0.0, 0.45, vec3<f32>(0.0), 0.5); }
        case 13: { return Mat(lin(INK_MUTED) * 0.3, 0.0, 0.08, vec3<f32>(0.0), 0.0); }
        case 15: { return Mat(vec3<f32>(0.1), 0.0, 0.4, lin(INK_NEGATIVE) * 1.6, 0.0); }
        case 16: { return Mat(vec3<f32>(0.1), 0.0, 0.4, lin(INK_POSITIVE) * 1.6, 0.0); }
        case 17: { return Mat(lin(INK_MEMBRANE_PROTEIN) * 0.45 + grain, 0.0, 0.45, paint(p), 0.5); }
        case 18: { return Mat(lin(INK_GOLD), 0.0, 0.3, lin(INK_GOLD) * 1.4, 0.0); }
        case 19: { return Mat(lin(INK_COOL) * 0.6 + grain, 0.0, 0.5, vec3<f32>(0.0), 0.6); }
        case 20: { return Mat(lin(INK_HOT) * 0.65 + grain, 0.0, 0.5, vec3<f32>(0.0), 0.6); }
        case 21: { return Mat(vec3<f32>(0.08, 0.03, 0.03), 0.0, 0.4, vec3<f32>(0.0), 0.0); }
        case 14: { return Mat(vec3<f32>(0.02, 0.025, 0.04), 0.0, 0.3, paint(p), 0.0); }
        default: { return Mat(vec3<f32>(0.8), 0.0, 0.3, vec3<f32>(0.0), 0.0); }
    }
}

const KEY: vec3<f32> = vec3<f32>(0.48, 0.80, 0.36);
const KEY_COL: vec3<f32> = vec3<f32>(1.0, 0.96, 0.9);
const TOP: vec3<f32> = vec3<f32>(0.035, 0.045, 0.085);
const BOTTOM: vec3<f32> = vec3<f32>(0.006, 0.008, 0.016);

// The backdrop's top, tinted toward the level's colour as the flat picture's frame is.
fn top_col() -> vec3<f32> {
    return mix(TOP, lin(u.tint.xyz) * 0.08, 0.5 * u.tint.w);
}

// The studio round everything: a dark backdrop, a few long softboxes for gloss to show.
fn studio(rd: vec3<f32>) -> vec3<f32> {
    var c = mix(BOTTOM, top_col(), smoothstep(-0.4, 0.7, rd.y));
    let az = atan2(rd.z, rd.x);
    let boxes = smoothstep(0.88, 0.96, cos(az * 3.0 + 0.7)) * smoothstep(-0.1, 0.25, rd.y) * smoothstep(0.85, 0.6, rd.y);
    let top = smoothstep(0.82, 0.96, rd.y);
    c += KEY_COL * (boxes * 0.6 + top * 0.5);
    c += vec3<f32>(0.45, 0.6, 0.95) * pow(max(dot(rd, -vec3<f32>(KEY.x, -0.3, KEY.z)), 0.0), 10.0) * 0.4;
    return c;
}

fn shade(p: vec3<f32>, rd: vec3<f32>, n: vec3<f32>, mt: Mat) -> vec3<f32> {
    let sh = soft_shadow(p + n * 0.008, KEY);
    let occ = ao(p, n);
    let ndl = dot(n, KEY);
    let dif = max(ndl, 0.0) * sh * 1.3;
    // Light that soaks into soft matter and comes out on the shadow side.
    let wrap = max((ndl + 0.5) / 1.5, 0.0) * mt.sss * 0.25;
    let fill = (0.55 + 0.45 * n.y) * occ;
    let rim = pow(1.0 - max(dot(n, -rd), 0.0), 3.0) * occ;
    let r = reflect(rd, n);
    let env = studio(r) * (0.35 + 0.65 * occ);
    let spec = pow(max(dot(r, KEY), 0.0), mix(220.0, 10.0, mt.rough)) * sh;
    let f0 = mix(vec3<f32>(0.04), mt.albedo, mt.metal);
    let fres = f0 + (1.0 - f0) * pow(1.0 - max(dot(n, -rd), 0.0), 5.0);
    let diffuse = mt.albedo * (1.0 - mt.metal) * (dif * KEY_COL + wrap * KEY_COL + fill * 0.22);
    let refl = env * fres * mix(1.0, 0.08, mt.rough) + KEY_COL * spec * fres * 2.0;
    let kick = pow(max(dot(n, -vec3<f32>(KEY.x, -0.2, KEY.z)), 0.0), 3.0) * vec3<f32>(0.3, 0.42, 0.65) * occ;
    return diffuse + refl + rim * 0.10 * mt.albedo + kick * 0.35 * mt.albedo + mt.glow;
}

fn render(fc: vec2<f32>) -> vec3<f32> {
    let eye = u.eye.xyz;
    let uv = (fc - 0.5 * u.res) / u.res.y * vec2<f32>(1.0, -1.0);
    let fw = normalize(u.at.xyz - eye);
    let rt = normalize(cross(fw, vec3<f32>(0.0, 1.0, 0.0)));
    let up = cross(rt, fw);
    let rd = normalize(fw * (0.5 / tan(u.at.w * 0.5)) + uv.x * rt + uv.y * up);
    let h = march(eye, rd, 40.0);
    var c = mix(BOTTOM, top_col(), smoothstep(-0.4, 0.7, rd.y));
    if (h.y >= 0.0) {
        let p = eye + rd * h.x;
        let n = calc_normal(p);
        c = shade(p, rd, n, material(h.y, p));
        c = mix(c, BOTTOM, smoothstep(10.0, 30.0, h.x));
    }
    let v = vol(eye, rd, min(h.x, 40.0));
    return c * (1.0 - clamp(v.a, 0.0, 1.0)) + v.rgb;
}

@fragment
fn fs(@builtin(position) frag: vec4<f32>) -> @location(0) vec4<f32> {
    let c = aces(render(frag.xy + u.jit) * 1.1);
    return vec4<f32>(clamp(c, vec3<f32>(0.0), vec3<f32>(1.0)), 1.0);
}
