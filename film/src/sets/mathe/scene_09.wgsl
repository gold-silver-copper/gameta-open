// Scene 09 (mandelbrot): a deep zoom into a mini-Mandelbrot of period 188
// (sim/s09.rs), down to a frame 1.6e-11 high. Every pixel is iterated as an
// offset from the nucleus' orbit (perturbation, rebased onto the orbit's
// start when the offset outgrows it), with the derivative for a distance
// estimate: smooth colour, the boundary's relief lit by its normal
// (z / z'), a fine glow where the set is nearer than a pixel. A round
// panel shows the Julia set of the nucleus c*, which the zoom comes to
// resemble. All of it in vol_09; the set itself is empty.

fn map_09(p: vec3<f32>) -> vec2<f32> {
    return U2(100.0, -1.0);
}

fn look_09() -> Look {
    var l = look_default(vec3<f32>(0.0, 0.0, -3.0), vec3<f32>(0.0));
    l.fov = 0.9;
    return l;
}

fn m09_mul(a: vec2<f32>, b: vec2<f32>) -> vec2<f32> {
    return vec2<f32>(a.x * b.x - a.y * b.y, a.x * b.y + a.y * b.x);
}

fn m09_ref(n: i32) -> vec2<f32> {
    return vec2<f32>(D(16 + 2 * n), D(17 + 2 * n));
}

// The palette, by smooth iteration count: ink blue, ivory, gold, ember.
fn m09_pal(x: f32) -> vec3<f32> {
    let k = fract(x);
    let w = 0.5 - 0.5 * cos(TAU * k);
    // night blue to steel to gold, and back through ember
    let a = vec3<f32>(0.01, 0.02, 0.06);
    let b = vec3<f32>(0.12, 0.3, 0.55);
    let c = vec3<f32>(0.95, 0.72, 0.36);
    let d = mix(mix(a, b, smoothstep(0.0, 0.5, w)), c, smoothstep(0.5, 1.0, w));
    return d * (0.85 + 0.15 * cos(TAU * (x * 0.5 + vec3<f32>(0.0, 0.1, 0.25))));
}

// Light on the boundary's relief: u the unit normal (z / z').
fn m09_relief(u: vec2<f32>, ang: f32) -> f32 {
    let v = vec2<f32>(cos(ang), sin(ang));
    let h = 1.4;
    return clamp((dot(u, v) + h) / (1.0 + h), 0.0, 1.0);
}

// The colour of escape: n iterations, z where it escaped, der its
// derivative per pixel.
fn m09_colour(n: f32, z: vec2<f32>, der: vec2<f32>, light: f32, shift: f32) -> vec3<f32> {
    let lz = log(dot(z, z)) * 0.5;
    let nu = n + 1.0 - log2(max(lz, 1e-6));
    let de = lz * length(z) / max(length(der), 1e-30);
    let u = normalize(m09_mul(z, vec2<f32>(der.x, -der.y)));
    let rel = m09_relief(u, light);
    let base = m09_pal(sqrt(nu) * 0.11 + shift);
    var c = base * (0.15 + 0.85 * rel * rel);
    c += vec3<f32>(1.0, 0.93, 0.8) * pow(rel, 30.0) * 0.35;
    // near the set (a pixel or two): the filaments, bright and fine
    let edge = 1.0 - smoothstep(0.0, 1.6, de);
    c = mix(c, vec3<f32>(1.0, 0.86, 0.6), edge * 0.6);
    return c;
}

fn m09_mandel(uv: vec2<f32>) -> vec3<f32> {
    let p = i32(D(0));
    let h = D(1);
    let ang = D(2);
    let px = h / u.res.y;
    let ca = cos(ang);
    let sa = sin(ang);
    let q = vec2<f32>(ca * uv.x - sa * uv.y, sa * uv.x + ca * uv.y) * h;
    let dc = vec2<f32>(D(3), D(4)) + q;
    let maxit = i32(D(5));
    var dz = vec2<f32>(0.0);
    var der = vec2<f32>(0.0);
    var n = 0;
    var zf = vec2<f32>(0.0);
    var esc = -1.0;
    var last = vec2<f32>(1e9);
    var i = 0;
    loop {
        if (i >= maxit) { break; }
        // the BLA: while the offset is small enough, skip 2^L steps at once
        // as d -> A d + B dc (levels 1..8, each valid below its radius)
        let m2 = dot(dz, dz);
        var L = 0;
        for (var k = 1; k <= 8; k++) {
            let r = D(400 + ((k - 1) * p + n) * 5 + 4);
            if (r * r > m2 && i + (1 << u32(k)) <= maxit) { L = k; } else { break; }
        }
        if (L > 0) {
            let b = 400 + ((L - 1) * p + n) * 5;
            let A = vec2<f32>(D(b), D(b + 1));
            let Bc = vec2<f32>(D(b + 2), D(b + 3));
            dz = m09_mul(A, dz) + m09_mul(Bc, dc);
            der = m09_mul(A, der) + Bc * px;
            let s = 1 << u32(L);
            n += s;
            i += s;
            if (n >= p) {
                n -= p;
                let moved = dz - last;
                if (dot(moved, moved) < 1e-8 * dot(dz, dz) + 1e-36) { break; }
                last = dz;
            }
            continue;
        }
        let Z = m09_ref(n);
        let z = Z + dz;
        der = 2.0 * m09_mul(z, der) + vec2<f32>(px, 0.0);
        dz = m09_mul(2.0 * Z + dz, dz) + dc;
        n += 1;
        i += 1;
        if (n >= p) {
            // a whole period of the reference: inside the minibrot the
            // offset settles onto a cycle of its own, so stop once it repeats
            n = 0;
            let moved = dz - last;
            if (dot(moved, moved) < 1e-8 * dot(dz, dz) + 1e-36) { break; }
            last = dz;
        }
        let z2 = m09_ref(n) + dz;
        let r2 = dot(z2, z2);
        if (r2 > 1e6) { zf = z2; esc = f32(i); break; }
        if (r2 < dot(dz, dz)) { dz = z2; n = 0; }
    }
    if (esc < 0.0) {
        // inside: deep ink, a faint sheen toward the rim
        return vec3<f32>(0.004, 0.006, 0.012);
    }
    return m09_colour(esc, zf, der, 0.8 + ang, 0.3 * log(h + 1e-30) / log(10.0) * 0.0);
}

// The Julia set of c*: the panel's picture.
fn m09_julia(w: vec2<f32>, c: vec2<f32>, px: f32) -> vec3<f32> {
    var z = w;
    var der = vec2<f32>(px, 0.0);
    var esc = -1.0;
    for (var i = 0; i < 300; i++) {
        der = 2.0 * m09_mul(z, der);
        z = m09_mul(z, z) + c;
        if (dot(z, z) > 1e6) { esc = f32(i + 1); break; }
    }
    if (esc < 0.0) { return vec3<f32>(0.004, 0.006, 0.012); }
    return m09_colour(esc, z, der, 0.8, 0.15);
}

fn vol_09(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> {
    let l = look_09();
    let fw = normalize(l.at - l.eye);
    let rt = normalize(cross(fw, vec3<f32>(0.0, 1.0, 0.0)));
    let up = cross(rt, fw);
    let f = 0.5 / tan(l.fov * 0.5);
    let cs = max(dot(rd, fw), 1e-3);
    let uv = vec2<f32>(dot(rd, rt), dot(rd, up)) * f / cs;
    // the Julia panel, lower left
    let jc = vec2<f32>(0.66, -0.26);
    let jr = 0.17;
    let jd = length(uv - jc);
    let ja = D(8);
    if (ja > 0.0 && jd < jr + 0.006) {
        var c = vec3<f32>(0.0);
        if (jd < jr) {
            let s = 1.5 / jr;
            c = m09_julia((uv - jc) * s, vec2<f32>(D(6), D(7)), s / u.res.y) * 0.9;
        }
        let ring = 1.0 - smoothstep(0.0, 1.5 / u.res.y, abs(jd - jr - 0.002));
        c += vec3<f32>(0.9, 0.85, 0.7) * ring * 0.6;
        let m = m09_mandel(uv);
        return vec4<f32>(mix(m, c, ja), 1.0);
    }
    var c = m09_mandel(uv);
    // a soft shadow round the panel
    if (ja > 0.0) {
        c *= 1.0 - 0.6 * ja * (1.0 - smoothstep(jr, jr + 0.05, jd));
    }
    return vec4<f32>(c, 1.0);
}
