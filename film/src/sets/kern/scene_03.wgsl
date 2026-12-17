// Scene 03 (nebelkammer): the chamber's floor seen from above at a slant,
// black velvet in a brass frame, lit from the side. The droplet field of
// s03.rs (ionisation deposited by each track, diffusing, falling,
// evaporating) is drawn as condensed droplets: their density on a log
// scale, so the alphas' thick short stubs, the electrons' thin curls and
// the muons' faint straight lines all show. Each live track's head is a
// small spark. The needle with its source sits at the left.

fn n03_f(x: i32, y: i32) -> f32 {
    if (x < 0 || y < 0 || x >= 160 || y >= 90) { return 0.0; }
    return D(y * 160 + x);
}
fn n03_field(q: vec2<f32>) -> f32 {
    let g = vec2<f32>((q.x + 3.2) / 6.4 * 160.0, (q.y + 1.8) / 3.6 * 90.0) - 0.5;
    let i = vec2<i32>(floor(g));
    let f = fract(g);
    let a = mix(n03_f(i.x, i.y), n03_f(i.x + 1, i.y), f.x);
    let b = mix(n03_f(i.x, i.y + 1), n03_f(i.x + 1, i.y + 1), f.x);
    return mix(a, b, f.y);
}

fn map_03(p: vec3<f32>) -> vec2<f32> {
    var r = U2(sd_box(p - vec3<f32>(0.0, -0.06, 0.0), vec3<f32>(3.3, 0.05, 1.9)), 2.0);
    let fr = max(sd_box(p - vec3<f32>(0.0, 0.0, 0.0), vec3<f32>(3.45, 0.09, 2.05)), -sd_box(p, vec3<f32>(3.25, 0.3, 1.85)));
    r = un(r, U2(fr, 1.0));
    r = un(r, U2(p.y + 0.4, 6.0));
    // the needle and its holder
    r = un(r, U2(sd_capsule(p, vec3<f32>(-3.45, 0.06, 0.0), vec3<f32>(-2.62, 0.06, 0.0), 0.018), 0.0));
    r = un(r, U2(sd_box(p - vec3<f32>(-3.45, 0.06, 0.0), vec3<f32>(0.08, 0.06, 0.08)), 1.0));
    return r;
}

fn look_03() -> Look {
    let a = 0.15 * sin(T * 0.07);
    var l = look_default(vec3<f32>(4.6 * sin(a), 4.4, 4.6 * cos(a) + 0.4), vec3<f32>(0.0, 0.0, 0.1));
    l.fov = 1.0;
    l.top = vec3<f32>(0.02);
    l.bottom = vec3<f32>(0.002);
    l.key = normalize(vec3<f32>(-0.9, 0.35, 0.1));
    l.key_col = vec3<f32>(0.8, 0.78, 0.7);
    return l;
}

fn vol_03(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> {
    var c = vec3<f32>(0.0);
    let h = n00_floor(ro, rd, 0.0, tmax);
    if (h.z > 0.0 && abs(h.x) < 3.2 && abs(h.y) < 1.8) {
        let q = vec2<f32>(h.x, -h.y);
        let f = n03_field(q);
        // the density on a log scale: muons ~1e-4, electrons ~1e-3, alphas ~0.1
        let b = clamp((log(f + 1e-6) / log(10.0) + 4.6) / 3.8, 0.0, 1.0);
        let fine = floor(q * 140.0);
        let drop = step(1.0 - b * 0.95, hash(vec3<f32>(fine, 3.0)));
        let fr = fract(q * 140.0) - 0.5;
        let dot2 = exp(-dot(fr, fr) * 9.0);
        c += vec3<f32>(0.95, 0.95, 0.9) * (drop * dot2 * 1.1 + b * b * b * 0.35);
        // the source's own faint glow
        let s = length(q - vec2<f32>(-2.6, 0.0));
        c += vec3<f32>(1.0, 0.5, 0.2) * exp(-s * s * 200.0) * 0.6;
    }
    // the heads of the live tracks
    let n = i32(D(14400));
    for (var i = 0; i < 32; i++) {
        if (i >= n) { break; }
        let b = 14416 + i * 4;
        let p = vec3<f32>(D(b), 0.02, -D(b + 1));
        let d = n00_pt(ro, rd, p, tmax + 0.05);
        let k = D(b + 2);
        let col = select(select(vec3<f32>(0.7, 0.9, 1.0), vec3<f32>(0.5, 0.8, 1.0), k > 0.5), vec3<f32>(1.0, 0.7, 0.4), k < 0.5);
        c += col * n00_glow(d, 0.012) * 1.2;
    }
    return vec4<f32>(c, 0.0);
}
