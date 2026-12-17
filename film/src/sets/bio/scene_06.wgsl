// Scene 06 (schwarm): the murmuration (s06.rs). 900 starlings at dusk:
// each bird is a dark speck against the sky. The sim sorts them into a
// 16^3 grid; the volume pass walks the ray through that grid cell by cell
// (each cell once) and looks only at the birds in the cells it crosses.
// The falcon is a dark wedge on its own heading. Also the grid walk
// (b06_cloud) the finale uses.

// Walks the ray through a 16^3 grid (origin lo, cell cs) whose cell
// starts are D(0..4097) and items D(base + stride * k). mode 0: dark birds
// (radius r); mode 1: lit cells coloured by their fate (component 3).
fn b06_cloud(ro: vec3<f32>, rd: vec3<f32>, tmax: f32, lo: f32, cs: f32, base: i32, stride: i32, r: f32, mode: i32) -> vec4<f32> {
    let hi = lo + cs * 16.0;
    // the ray's span inside the grid box
    let inv = 1.0 / select(rd, vec3<f32>(1e-6), abs(rd) < vec3<f32>(1e-6));
    let t0 = (vec3<f32>(lo) - ro) * inv;
    let t1 = (vec3<f32>(hi) - ro) * inv;
    let tn = max(max(min(t0.x, t1.x), min(t0.y, t1.y)), min(t0.z, t1.z));
    let tf = min(min(max(t0.x, t1.x), max(t0.y, t1.y)), max(t0.z, t1.z));
    var c = vec3<f32>(0.0);
    var a = 0.0;
    if (tf < max(tn, 0.0)) { return vec4<f32>(0.0); }
    var t = max(tn, 0.0) + 1e-4;
    let pe = (ro + rd * t - vec3<f32>(lo)) / cs;
    var cell = clamp(vec3<i32>(floor(pe)), vec3<i32>(0), vec3<i32>(15));
    let stp = vec3<i32>(sign(rd));
    let next = (vec3<f32>(cell) + max(sign(rd), vec3<f32>(0.0))) * cs + vec3<f32>(lo);
    var tm = (next - ro) * inv;
    let td = abs(cs * inv);
    for (var it = 0; it < 48; it++) {
        if (t > min(tf, tmax) || a > 0.97) { break; }
        let id = (cell.z * 16 + cell.y) * 16 + cell.x;
        let s0 = i32(D(id));
        let s1 = min(i32(D(id + 1)), s0 + 24);
        for (var k = s0; k < s1; k++) {
            let b = base + k * stride;
            let p = vec3<f32>(D(b), D(b + 1), D(b + 2));
            let q = b00_pt(ro, rd, p);
            if (q.y > tmax || q.x > r) { continue; }
            if (mode == 0) {
                let cover = (1.0 - smoothstep(r * 0.45, r, q.x)) * (1.0 - a);
                c += vec3<f32>(0.03, 0.025, 0.03) * cover;
                a += cover;
            } else {
                // a lit sphere: its normal where the ray meets it
                let z = sqrt(max(r * r - q.x * q.x, 0.0));
                let hit = ro + rd * (q.y - z);
                let n = normalize(hit - p);
                let f = D(b + 3);
                let col = select(select(vec3<f32>(1.2, 0.3, 0.15), vec3<f32>(0.95, 0.92, 0.85), f < 1.5), vec3<f32>(0.15, 0.35, 1.1), f < 0.5);
                let lit = 0.25 + 0.9 * max(dot(n, normalize(vec3<f32>(0.4, 0.8, 0.5))), 0.0) + 0.5 * pow(1.0 - max(dot(n, -rd), 0.0), 3.0);
                let cover = (1.0 - smoothstep(r * 0.85, r, q.x)) * (1.0 - a);
                c += col * lit * cover;
                a += cover;
            }
        }
        // the next cell along the ray
        if (tm.x < tm.y && tm.x < tm.z) {
            t = tm.x; tm.x += td.x; cell.x += stp.x;
        } else if (tm.y < tm.z) {
            t = tm.y; tm.y += td.y; cell.y += stp.y;
        } else {
            t = tm.z; tm.z += td.z; cell.z += stp.z;
        }
        if (any(cell < vec3<i32>(0)) || any(cell > vec3<i32>(15))) { break; }
    }
    return vec4<f32>(c, a);
}

fn map_06(p: vec3<f32>) -> vec2<f32> {
    var res = U2(p.y + 9.0, 13.0);
    // the falcon: body and swept wings on its heading
    let h = vec3<f32>(D(7000), D(7001), D(7002));
    let v = normalize(vec3<f32>(D(7004), D(7005), D(7006)) + vec3<f32>(1e-4, 0.0, 0.0));
    let q = p - h;
    let b = length(q) - 0.5;
    if (b > res.x) { return res; }
    let side = normalize(cross(v, vec3<f32>(0.0, 1.0, 0.0)));
    let up = cross(side, v);
    let l = vec3<f32>(dot(q, side), dot(q, up), dot(q, v));
    var d = sd_capsule(l, vec3<f32>(0.0, 0.0, -0.18), vec3<f32>(0.0, 0.0, 0.16), 0.04);
    let flap = 0.06 * sin(T * 14.0);
    let wing = sd_capsule(vec3<f32>(abs(l.x), l.y, l.z), vec3<f32>(0.0, 0.0, 0.02), vec3<f32>(0.32, flap, -0.12), 0.018);
    d = min(d, wing);
    return un(res, U2(d, 2.0));
}

fn look_06() -> Look {
    let c = vec3<f32>(D(7010), D(7011), D(7012));
    let a = T * 0.05 + 0.6;
    var l = look_default(c * 0.5 + vec3<f32>(11.0 * sin(a), -2.0, 11.0 * cos(a)), c * 0.8);
    l.top = vec3<f32>(0.16, 0.24, 0.45);
    l.bottom = vec3<f32>(1.1, 0.55, 0.28);
    l.key = normalize(vec3<f32>(0.2, 0.15, -1.0));
    l.key_col = vec3<f32>(1.0, 0.75, 0.5);
    l.fov = 1.0;
    return l;
}

fn vol_06(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> {
    // a low sun behind the flock
    let sun = pow(max(dot(rd, normalize(vec3<f32>(0.2, 0.12, -1.0))), 0.0), 200.0) * vec3<f32>(3.0, 1.8, 0.8);
    let birds = b06_cloud(ro, rd, tmax, -8.0, 1.0, 4100, 3, 0.05, 0);
    return vec4<f32>(birds.rgb + sun * (1.0 - birds.a), birds.a);
}
