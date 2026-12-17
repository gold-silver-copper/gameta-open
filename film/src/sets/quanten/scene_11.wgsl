// Scene 11 (finale): the condensate of sim/s11.rs as a glowing liquid: its
// surface's height is the density |psi|^2, its colour the phase (round the
// wheel once round every vortex). The rotating trap pulls quantised
// vortices in from the rim; each is a hole down to the floor with a point
// of light at its bottom; they settle into a triangular lattice and, on
// the final downbeat, everything is still. gstate: psi (re, im) on 256 x
// 256 over x, y in -10..10, world x = 0.42 x, z = 0.42 y.

const Z11_S: f32 = 0.42;
const Z11_H: f32 = 1.05;

fn z11_c(i: i32, j: i32) -> vec2<f32> {
    let ii = clamp(i, 0, 255);
    let jj = clamp(j, 0, 255);
    let k = (jj * 256 + ii) * 2;
    return vec2<f32>(G(k), G(k + 1));
}

// psi at a world point, bilinearly
fn z11_psi(x: f32, z: f32) -> vec2<f32> {
    let g = vec2<f32>(x, z) / Z11_S / 20.0 * 256.0 + 128.0 - 0.5;
    let i = vec2<i32>(floor(g));
    let f = g - vec2<f32>(i);
    let a = z11_c(i.x, i.y);
    let b = z11_c(i.x + 1, i.y);
    let c = z11_c(i.x, i.y + 1);
    let d = z11_c(i.x + 1, i.y + 1);
    return mix(mix(a, b, f.x), mix(c, d, f.x), f.y);
}

fn z11_rho(x: f32, z: f32) -> f32 {
    let g = vec2<f32>(x, z) / Z11_S / 20.0 * 256.0 + 128.0 - 0.5;
    let i = vec2<i32>(floor(g));
    let f = g - vec2<f32>(i);
    let a = z11_c(i.x, i.y);
    let b = z11_c(i.x + 1, i.y);
    let c = z11_c(i.x, i.y + 1);
    let d = z11_c(i.x + 1, i.y + 1);
    return mix(mix(dot(a, a), dot(b, b), f.x), mix(dot(c, c), dot(d, d), f.x), f.y);
}

fn z11_h(x: f32, z: f32) -> f32 {
    return Z11_H * z11_rho(x, z) / 10.0;
}

fn z11_hue(a: f32) -> vec3<f32> {
    return 0.5 + 0.5 * cos(a + vec3<f32>(0.0, -2.1, -4.2));
}

fn map_11(p: vec3<f32>) -> vec2<f32> {
    // the trap's ring, far out in the dark (the liquid is drawn in vol)
    return U2(sd_torus(p - vec3<f32>(0.0, -0.02, 0.0), 4.0, 0.025), 1.0);
}

// The camera: low across the still cloud, rising as the vortices come, over
// the lattice at the end, and stopping with the clock on the last downbeat.
fn z11_cam() -> array<vec3<f32>, 2> {
    let s = clamp(T / LEN, 0.0, 1.0);
    // the orbit's angle: the integral of a speed that falls to zero
    let k = clamp((s - 0.7) / 0.3, 0.0, 1.0);
    let a = 0.6 + 1.3 * (min(s, 0.7) + 0.3 * (k - k * k * k + 0.5 * k * k * k * k));
    let rise = smoothstep(0.08, 0.8, s);
    let r = mix(6.6, 5.0, rise);
    let y = mix(0.75, 6.2, rise * rise);
    let eye = vec3<f32>(r * sin(a), y, r * cos(a));
    let at = vec3<f32>(0.0, mix(0.35, 0.0, rise), 0.0);
    return array<vec3<f32>, 2>(eye, at);
}

fn look_11() -> Look {
    let c = z11_cam();
    var l = z00_look(c[0], c[1]);
    l.fov = mix(0.95, 0.8, smoothstep(0.6, 1.0, T / LEN));
    l.top = vec3<f32>(0.01, 0.012, 0.03);
    l.key_col = vec3<f32>(0.05, 0.052, 0.065);
    return l;
}

fn vol_11(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> {
    var c = vec3<f32>(0.0);
    let ext = 4.15;
    // the slab the liquid lives in
    let tt = z00_plane(ro, rd, vec3<f32>(0.0, 1.0, 0.0), Z11_H * 1.15);
    let tb = z00_plane(ro, rd, vec3<f32>(0.0, 1.0, 0.0), 0.0);
    var t0 = max(select(0.0, tt, ro.y > Z11_H * 1.15 && tt > 0.0), 0.0);
    var t1 = min(select(tmax, tb, tb > 0.0), tmax);
    // and the box round it
    let inv = 1.0 / select(rd, vec3<f32>(1e-5), abs(rd) < vec3<f32>(1e-5));
    let bx0 = (vec3<f32>(-ext, -1.0, -ext) - ro) * inv;
    let bx1 = (vec3<f32>(ext, 3.0, ext) - ro) * inv;
    let bmin = min(bx0, bx1);
    let bmax = max(bx0, bx1);
    t0 = max(t0, max(bmin.x, bmin.z));
    t1 = min(t1, min(bmax.x, bmax.z));
    let ev = M().w;
    var hit = false;
    var th = 0.0;
    if (t1 > t0) {
        let n = 96;
        let dt = (t1 - t0) / f32(n);
        var t = t0 + dt * hash(vec3<f32>(rd * 911.0)) * 0.15;
        var prev = t;
        for (var i = 0; i < n; i++) {
            let p = ro + rd * t;
            if (p.y < z11_h(p.x, p.z)) { hit = true; break; }
            prev = t;
            t += dt;
        }
        if (hit) {
            var a = prev;
            var b = t;
            for (var k = 0; k < 6; k++) {
                let m = 0.5 * (a + b);
                let p = ro + rd * m;
                if (p.y < z11_h(p.x, p.z)) { b = m; } else { a = m; }
            }
            th = b;
        }
    }
    let l = look_11();
    if (hit && th < tmax) {
        let p = ro + rd * th;
        let e = 0.03;
        let hx = z11_h(p.x + e, p.z) - z11_h(p.x - e, p.z);
        let hz = z11_h(p.x, p.z + e) - z11_h(p.x, p.z - e);
        let nr = normalize(vec3<f32>(-hx, 2.0 * e, -hz));
        let ps = z11_psi(p.x, p.z);
        let rho = dot(ps, ps) / 10.0;
        let ph = atan2(ps.y, ps.x);
        let hue = mix(z11_hue(ph), vec3<f32>(0.6, 0.7, 1.0), 0.2);
        // a liquid of light: glowing from within by its density, its colour
        // the phase, a glassy sheen on top
        let fres = 0.04 + 0.96 * pow(1.0 - max(dot(nr, -rd), 0.0), 5.0);
        let r = reflect(rd, nr);
        let env = studio(r, l);
        let depth = smoothstep(0.0, 0.55, rho);
        // deep: a molten gold-white; thin (the rim, round each core): the
        // phase's own colour shows through
        let body = mix(vec3<f32>(0.15, 0.3, 0.8), vec3<f32>(0.85, 0.62, 0.36), smoothstep(0.15, 0.95, rho));
        var col = mix(hue, body, 0.35 + 0.55 * depth) * (0.08 + 0.6 * depth);
        col += vec3<f32>(0.5, 0.75, 1.0) * pow(max(dot(nr, l.key), 0.0), 60.0) * 1.4;
        col = col * (1.0 - fres) + env * fres * 0.6;
        // the walls of a vortex core glow hotter
        let steep = 1.0 - nr.y;
        col += hue * steep * 0.8 * (0.5 + 0.5 * depth);
        // at the bottom of a vortex core, inside the cloud: a point of light
        let x = p.x / Z11_S;
        let y = p.z / Z11_S;
        let inside = smoothstep(9.0, 6.0, 0.5 * (0.39 * x * x + 0.33 * y * y));
        // on the last downbeat the clock stops and the cores burn on, a
        // constellation in the still liquid
        let fin = smoothstep(LEN - 2.5, LEN - 0.5, T);
        col *= 1.0 - 0.35 * fin;
        col += vec3<f32>(0.7, 0.9, 1.6) * inside * exp(-rho * 40.0) * (2.0 + 3.0 * fin) * (1.0 + ev);
        return vec4<f32>(col * (1.0 + 0.15 * ev), 1.0);
    }
    // the floor under the cloud: the cores' points of light, and the
    // cloud's glow spilled round it
    if (tb > 0.0 && tb <= tmax + 0.03) {
        let p = ro + rd * tb;
        if (abs(p.x) < ext && abs(p.z) < ext) {
            let x = p.x / Z11_S;
            let y = p.z / Z11_S;
            let vtf = 0.5 * (0.39 * x * x + 0.33 * y * y);
            let inside = smoothstep(9.0, 6.0, vtf);
            let rho = z11_rho(p.x, p.z) / 10.0;
            let ps = z11_psi(p.x, p.z);
            let core = inside * exp(-rho * 60.0);
            c += (vec3<f32>(0.7, 0.9, 1.6) * core * 2.5 + z11_hue(atan2(ps.y, ps.x)) * rho * 0.2) * (1.0 + ev);
        }
    }
    // the cloud's halo in the air
    let dc = z00_rp(ro, rd, vec3<f32>(0.0, 0.4, 0.0), tmax);
    c += vec3<f32>(0.25, 0.3, 0.55) * z00_glow(dc, 3.2) * 0.06;
    return vec4<f32>(c, 0.0);
}
