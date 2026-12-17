// Scene 00 (titel): free nucleotides diffusing (s00.rs, Brownian steps)
// and joining the strand's free end; the strand coils as it grows.
// Also the set's shared ray helpers: molecules are traced analytically in
// the volume pass (spheres and capsules, nearest hit wins), one bounded
// loop per pixel, never per march step.

var<private> q00_t: f32;
var<private> q00_n: vec3<f32>;
var<private> q00_c: vec3<f32>;
var<private> q00_e: f32;
var<private> q00_g: vec3<f32>;
var<private> q00_hit: bool;

fn q00_begin(tmax: f32) {
    q00_t = tmax;
    q00_n = vec3<f32>(0.0, 1.0, 0.0);
    q00_c = vec3<f32>(0.0);
    q00_e = 0.0;
    q00_g = vec3<f32>(0.0);
    q00_hit = false;
}
// The distance from the ray to point c, if c is in front of the current hit.
fn q00_near(ro: vec3<f32>, rd: vec3<f32>, c: vec3<f32>) -> f32 {
    let oc = c - ro;
    let t = dot(oc, rd);
    if (t < 0.0 || t > q00_t + 1.0) { return 1e9; }
    return length(oc - rd * t);
}
fn q00_sph(ro: vec3<f32>, rd: vec3<f32>, c: vec3<f32>, r: f32, col: vec3<f32>, e: f32) {
    let oc = ro - c;
    let b = dot(oc, rd);
    let h = b * b - dot(oc, oc) + r * r;
    if (h > 0.0) {
        let t = -b - sqrt(h);
        if (t > 0.0 && t < q00_t) {
            q00_t = t;
            q00_n = (oc + rd * t) / r;
            q00_c = col;
            q00_e = e;
            q00_hit = true;
        }
    }
}
fn q00_cap(ro: vec3<f32>, rd: vec3<f32>, a: vec3<f32>, b: vec3<f32>, r: f32, col: vec3<f32>, e: f32) {
    let ba = b - a;
    let oa = ro - a;
    let baba = dot(ba, ba);
    let bard = dot(ba, rd);
    let baoa = dot(ba, oa);
    let rdoa = dot(rd, oa);
    let oaoa = dot(oa, oa);
    let qa = baba - bard * bard;
    var qb = baba * rdoa - baoa * bard;
    var qc = baba * oaoa - baoa * baoa - r * r * baba;
    var h = qb * qb - qa * qc;
    if (h < 0.0 || baba < 1e-8) { return; }
    var t = (-qb - sqrt(h)) / max(qa, 1e-8);
    let y = baoa + t * bard;
    if (!(y > 0.0 && y < baba)) {
        var oc = ro - b;
        if (y <= 0.0) { oc = oa; }
        qb = dot(rd, oc);
        qc = dot(oc, oc) - r * r;
        h = qb * qb - qc;
        if (h <= 0.0) { return; }
        t = -qb - sqrt(h);
    }
    if (t > 0.0 && t < q00_t) {
        let p = ro + rd * t;
        let pa = p - a;
        let k = clamp(dot(pa, ba) / baba, 0.0, 1.0);
        q00_t = t;
        q00_n = normalize(pa - ba * k);
        q00_c = col;
        q00_e = e;
        q00_hit = true;
    }
}
// A soft glow round point c (call after the solids).
fn q00_glow(ro: vec3<f32>, rd: vec3<f32>, c: vec3<f32>, r: f32, col: vec3<f32>) {
    let oc = c - ro;
    let t = dot(oc, rd);
    if (t < 0.0 || t > q00_t) { return; }
    let d2 = max(dot(oc, oc) - t * t, 0.0);
    q00_g += col * (r * r / (d2 + r * r * 0.15)) * 0.15;
}
// A translucent protein shell: glow by the length of ray inside it.
fn q00_ghost(ro: vec3<f32>, rd: vec3<f32>, c: vec3<f32>, r: f32, col: vec3<f32>) {
    let oc = ro - c;
    let b = dot(oc, rd);
    let h = b * b - dot(oc, oc) + r * r;
    if (h <= 0.0) { return; }
    let s = sqrt(h);
    let t0 = max(-b - s, 0.0);
    let t1 = min(-b + s, q00_t);
    if (t1 <= t0) { return; }
    let k = (t1 - t0) / (2.0 * r);
    q00_g += col * (k * 0.35 + pow(1.0 - k, 6.0) * 0.5 * step(-b - s, q00_t));
}
// Ends the trace: the nearest hit lit by a warm key and a cool sky, with glow before it.
fn q00_end(rd: vec3<f32>, fog: vec3<f32>, fogd: f32) -> vec4<f32> {
    if (!q00_hit) {
        if (q00_t < 59.0) { return vec4<f32>(q00_g, 0.0); }
        // nothing at all on this ray: the deep water of the cell
        let bg = mix(fog * 0.6, fog * 2.2 + vec3<f32>(0.0, 0.01, 0.025), smoothstep(-0.6, 0.8, rd.y));
        return vec4<f32>(bg + q00_g, 1.0);
    }
    let n = q00_n;
    let key = normalize(vec3<f32>(0.5, 0.8, 0.35));
    let dif = max(dot(n, key), 0.0);
    let sky = 0.45 + 0.35 * n.y;
    let r = reflect(rd, n);
    let spec = pow(max(dot(r, key), 0.0), 36.0) * 0.5;
    let rim = pow(1.0 - max(dot(n, -rd), 0.0), 2.5);
    var c = q00_c * (dif * vec3<f32>(1.05, 0.98, 0.9) + sky * vec3<f32>(0.22, 0.3, 0.42)) + spec * vec3<f32>(1.0) + rim * vec3<f32>(0.3, 0.45, 0.7) * 0.6;
    c += q00_c * q00_e;
    c = mix(c, fog, 1.0 - exp(-q00_t * fogd));
    return vec4<f32>(c + q00_g, 1.0);
}
// A base's colour: A green, C blue, G gold, T red, U (4) magenta.
fn q00_base(b: f32) -> vec3<f32> {
    let i = i32(b + 0.5);
    if (i == 0) { return vec3<f32>(0.2, 0.78, 0.32); }
    if (i == 1) { return vec3<f32>(0.2, 0.42, 1.0); }
    if (i == 2) { return vec3<f32>(1.0, 0.72, 0.12); }
    if (i == 3) { return vec3<f32>(0.95, 0.22, 0.18); }
    return vec3<f32>(0.95, 0.3, 0.75);
}
// The empty map: everything is traced in the volume pass.
fn q00_none() -> vec2<f32> { return U2(100.0, 0.0); }
fn q00_look(eye: vec3<f32>, at: vec3<f32>, top: vec3<f32>, bottom: vec3<f32>) -> Look {
    var l = look_default(eye, at);
    l.top = top;
    l.bottom = bottom;
    return l;
}

fn map_00(p: vec3<f32>) -> vec2<f32> {
    return q00_none();
}

fn look_00() -> Look {
    let a = T * 0.12;
    let r = 9.5 - T * 0.12;
    return q00_look(vec3<f32>(r * sin(a), 1.2, r * cos(a)), vec3<f32>(0.0, 0.3, 0.0), vec3<f32>(0.03, 0.06, 0.12), vec3<f32>(0.0, 0.0, 0.01));
}

fn vol_00(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> {
    q00_begin(tmax);
    let phos = vec3<f32>(0.92, 0.92, 0.96);
    for (var i = 0; i < 56; i++) {
        let c = vec3<f32>(D(i * 5), D(i * 5 + 1), D(i * 5 + 2));
        if (q00_near(ro, rd, c) > 0.7) { continue; }
        let bound = D(i * 5 + 4) >= 0.0;
        // the base points to the axis when bound, tumbles when free
        var dir = normalize(vec3<f32>(-c.x, 0.0, -c.z) + vec3<f32>(1e-3));
        if (!bound) {
            let h = f32(i) * 1.7 + T * (0.6 + hash(vec3<f32>(f32(i))));
            dir = normalize(vec3<f32>(sin(h), cos(h * 1.3), sin(h * 0.7 + 1.0)));
        }
        let bc = q00_base(D(i * 5 + 3));
        q00_sph(ro, rd, c, 0.2, phos, select(0.15, 0.4, bound));
        q00_cap(ro, rd, c + dir * 0.18, c + dir * 0.72, 0.13, bc, 0.25);
    }
    // the backbone of the strand
    let n = i32(D(400));
    for (var k = 1; k < 56; k++) {
        if (k >= n) { break; }
        let a = vec3<f32>(D(401 + k * 3 - 3), D(402 + k * 3 - 3), D(403 + k * 3 - 3));
        let b = vec3<f32>(D(401 + k * 3), D(402 + k * 3), D(403 + k * 3));
        if (q00_near(ro, rd, (a + b) * 0.5) > 0.6) { continue; }
        q00_cap(ro, rd, a, b, 0.07, vec3<f32>(0.9, 0.9, 0.95), 0.3);
    }
    // the new bond flashes at the free end
    if (n > 0) {
        let e = vec3<f32>(D(401 + n * 3 - 3), D(402 + n * 3 - 3), D(403 + n * 3 - 3));
        q00_glow(ro, rd, e, 0.5, vec3<f32>(1.0, 0.8, 0.5) * (0.3 + 2.0 * M().w));
    }
    var v = q00_end(rd, vec3<f32>(0.01, 0.02, 0.05), 0.04);
    // a fine dust of water in the light
    let dust = pow(hash(floor(rd * 300.0)), 60.0) * 0.4;
    v = vec4<f32>(v.rgb + vec3<f32>(0.4, 0.6, 1.0) * dust * (1.0 - v.a), v.a);
    return v;
}
