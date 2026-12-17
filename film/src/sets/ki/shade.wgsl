// The march and the studio light.

fn calc_normal(p: vec3<f32>) -> vec3<f32> {
    let e = vec2<f32>(0.0015, 0.0);
    return normalize(vec3<f32>(
        map(p + e.xyy).x - map(p - e.xyy).x,
        map(p + e.yxy).x - map(p - e.yxy).x,
        map(p + e.yyx).x - map(p - e.yyx).x));
}

fn march(ro: vec3<f32>, rd: vec3<f32>, far: f32) -> vec2<f32> {
    var t = 0.0;
    var m = -1.0;
    for (var i = 0; i < 160; i++) {
        let h = map(ro + rd * t);
        if (h.x < 0.0008 * t + 0.0005) { m = h.y; break; }
        t += h.x * 0.85;
        if (t > far) { break; }
    }
    return vec2<f32>(t, m);
}

fn soft_shadow(ro: vec3<f32>, rd: vec3<f32>) -> f32 {
    var res = 1.0;
    var t = 0.02;
    for (var i = 0; i < 40; i++) {
        let h = map(ro + rd * t).x;
        res = min(res, 10.0 * h / t);
        t += clamp(h, 0.02, 0.4);
        if (res < 0.01 || t > 12.0) { break; }
    }
    return clamp(res, 0.0, 1.0);
}

fn ao(p: vec3<f32>, n: vec3<f32>) -> f32 {
    var occ = 0.0;
    var w = 1.0;
    for (var i = 1; i <= 5; i++) {
        let h = 0.03 * f32(i);
        occ += w * (h - map(p + n * h).x);
        w *= 0.7;
    }
    return clamp(1.0 - 2.5 * occ, 0.0, 1.0);
}

struct Mat { albedo: vec3<f32>, metal: f32, rough: f32, glow: vec3<f32> };

fn material(m: f32, p: vec3<f32>) -> Mat {
    let id = i32(m + 0.5);
    let grain = hash(floor(p * 400.0)) * 0.04;
    switch id {
        case 0: { return Mat(vec3<f32>(0.62, 0.64, 0.66) + grain, 1.0, 0.28, vec3<f32>(0.0)); }
        case 1: { return Mat(vec3<f32>(0.85, 0.65, 0.3), 1.0, 0.22, vec3<f32>(0.0)); }
        case 2: { return Mat(vec3<f32>(0.02, 0.02, 0.022), 0.0, 0.25, vec3<f32>(0.0)); }
        case 3: { return Mat(vec3<f32>(0.62, 0.04, 0.03), 0.0, 0.3, vec3<f32>(0.0)); }
        case 4: { return Mat(vec3<f32>(0.85, 0.84, 0.8), 0.0, 0.35, vec3<f32>(0.0)); }
        case 5: { return Mat(vec3<f32>(0.85, 0.45, 0.3), 1.0, 0.25, vec3<f32>(0.0)); }
        case 6: { return Mat(vec3<f32>(0.18, 0.18, 0.19) + grain * 2.0, 0.6, 0.65, vec3<f32>(0.0)); }
        case 7: { return Mat(vec3<f32>(0.95, 0.95, 0.96), 1.0, 0.06, vec3<f32>(0.0)); }
        case 8: { return Mat(vec3<f32>(0.1), 0.0, 0.5, vec3<f32>(1.7, 0.42, 0.04)); }
        case 9: { return Mat(vec3<f32>(0.1), 0.0, 0.5, vec3<f32>(0.6, 1.4, 4.0)); }
        case 11: { return Mat(vec3<f32>(0.12, 0.22, 0.75), 1.0, 0.18, vec3<f32>(0.0)); }
        case 12: { return Mat(vec3<f32>(0.62, 0.52, 0.3) + grain, 0.0, 0.55, vec3<f32>(0.0)); }
        case 13: { return Mat(vec3<f32>(0.3, 0.33, 0.3) + grain, 0.0, 0.5, vec3<f32>(0.0)); }
        default: { return Mat(vec3<f32>(0.9), 0.0, 0.5, vec3<f32>(1.2, 1.25, 1.3)); }
    }
}

// The studio around everything: a backdrop gradient and long softbox
// stripes, what polished metal reflects.
fn studio(rd: vec3<f32>, l: Look) -> vec3<f32> {
    var c = mix(l.bottom, l.top, smoothstep(-0.4, 0.6, rd.y));
    // Three long softboxes round the set and one overhead: what polished
    // metal shows as its bright bands.
    let az = atan2(rd.z, rd.x);
    let boxes = smoothstep(0.86, 0.95, cos(az * 3.0 + 0.7)) * smoothstep(-0.15, 0.25, rd.y) * smoothstep(0.85, 0.6, rd.y);
    let top = smoothstep(0.8, 0.95, rd.y);
    c += l.key_col * (boxes * 2.2 + top * 1.4);
    // The key's own bloom, and a cool kicker opposite it.
    c += l.key_col * pow(max(dot(rd, l.key), 0.0), 30.0) * 4.0;
    c += vec3<f32>(0.5, 0.65, 0.9) * pow(max(dot(rd, -vec3<f32>(l.key.x, -0.3, l.key.z)), 0.0), 12.0) * 0.8;
    return c;
}

fn shade(p: vec3<f32>, rd: vec3<f32>, n: vec3<f32>, mt: Mat, l: Look) -> vec3<f32> {
    let sh = soft_shadow(p + n * 0.01, l.key);
    let occ = ao(p, n);
    let dif = max(dot(n, l.key), 0.0) * sh * 1.25;
    let fill = 0.6 + 0.4 * n.y;
    let rim = pow(1.0 - max(dot(n, -rd), 0.0), 3.0);
    let r = reflect(rd, n);
    let env = studio(r, l) * (0.4 + 0.6 * occ);
    let spec = pow(max(dot(r, l.key), 0.0), mix(200.0, 8.0, mt.rough)) * sh;
    let f0 = mix(vec3<f32>(0.04), mt.albedo, mt.metal);
    let fres = f0 + (1.0 - f0) * pow(1.0 - max(dot(n, -rd), 0.0), 5.0);
    let diffuse = mt.albedo * (1.0 - mt.metal) * (dif * l.key_col + fill * 0.28 * occ);
    // Metal sees the studio; rough metal sees a blurred, dimmer one (and
    // some of its own colour lit by the key).
    let blur = mix(1.0, 0.45, mt.rough);
    let refl = env * fres * blur + l.key_col * spec * fres * 2.5 + mt.albedo * mt.metal * dif * 0.25;
    let kick = pow(max(dot(n, -vec3<f32>(l.key.x, -0.2, l.key.z)), 0.0), 3.0) * vec3<f32>(0.35, 0.45, 0.6) * occ;
    return diffuse + refl + rim * 0.12 * occ + kick * 0.5 + mt.glow;
}

// How far the ray went before it met the set (far: nothing), for the focus.
var<private> HIT: f32 = 1e4;

fn render(fc: vec2<f32>) -> vec3<f32> {
    let l = look();
    let uv = (fc - 0.5 * u.res) / u.res.y * vec2<f32>(1.0, -1.0);
    let fw = normalize(l.at - l.eye);
    let rt = normalize(cross(fw, vec3<f32>(0.0, 1.0, 0.0)));
    let up = cross(rt, fw);
    let rd = normalize(fw * (1.0 / tan(l.fov * 0.5)) * 0.5 + uv.x * rt + uv.y * up);
    let h = march(l.eye, rd, 60.0);
    // Seen directly, the set is its backdrop with the softboxes and the
    // key's bloom barely there; only reflections see them full.
    var c = mix(mix(l.bottom, l.top, smoothstep(-0.4, 0.6, rd.y)), studio(rd, l), 0.12);
    if (h.y >= 0.0) {
        let p = l.eye + rd * h.x;
        let n = calc_normal(p);
        let mt = material(h.y, p);
        c = shade(p, rd, n, mt, l);
        // depth haze into the backdrop
        c = mix(c, l.bottom, smoothstep(12.0, 50.0, h.x));
        if (l.blueprint > 0.0) {
            // the blueprint: white edges where the normal turns, on blue
            let e = 1.0 - smoothstep(0.0, 0.35, abs(dot(n, -rd)));
            let bp = vec3<f32>(0.08, 0.2, 0.45) + vec3<f32>(0.85, 0.9, 1.0) * e;
            c = mix(c, bp, l.blueprint);
        }
    } else if (l.blueprint > 0.0) {
        let g = abs(fract(fc * 15.0 / u.res.y) - 0.5);
        let grid = smoothstep(0.47, 0.5, max(g.x, g.y));
        c = mix(c, vec3<f32>(0.08, 0.2, 0.45) + grid * 0.12, l.blueprint);
    }
    // Fields, waves, clouds: glow in front of whatever the ray met.
    let v = vol(l.eye, rd, min(h.x, 60.0));
    c = c * (1.0 - clamp(v.a, 0.0, 1.0)) + v.rgb;
    HIT = select(1e4, h.x, h.y >= 0.0);
    return c;
}

@fragment
fn fs(@builtin(position) frag: vec4<f32>) -> @location(0) vec4<f32> {
    T = u.t;
    LEN = u.len;
    B = u.t * u.bpm / 60.0;
    BAR = B / 4.0;
    // One ray, jittered each frame (the film's resolve gathers them), then
    // a soft tone curve and a touch of grain. Alpha carries the ray's blur:
    // 0.5 in focus, below it nearer, above it farther.
    var c = render(frag.xy + u.jit);
    c = aces(c * 1.1);
    c += (hash(vec3<f32>(frag.xy, u.t)) - 0.5) * 0.015;
    let coc = clamp(DOF.y * (HIT - DOF.x) / max(HIT, 1e-3), -1.0, 1.0);
    return vec4<f32>(clamp(c, vec3<f32>(0.0), vec3<f32>(1.0)), 0.5 + 0.5 * coc);
}
