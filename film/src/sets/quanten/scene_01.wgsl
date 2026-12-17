// Scene 01 (doppelspalt): one particle's wave, computed whole on the GPU
// (512 x 512 cells, split-step Fourier, sim/s01.rs): a glowing liquid
// whose height is |psi|^2 and whose hue is the phase rolls in from the
// source, breaks through the two slits of a cast-iron wall and fans out in
// interference. On the black screen at the end single particles land, one
// by one where Born's rule draws them from what the screen absorbed, then
// in thousands: the fringes build dot by dot.
// World: a cell is 1/64; grid x -> X (256 at 0), grid y -> Z (the wall,
// row 164, at 0; the screen, row 420, at 4).

const Z01_CS: f32 = 0.015625;
const Z01_EX: i32 = 524352;

fn map_01(p: vec3<f32>) -> vec2<f32> {
    var r = z00_floor(p, -0.004);
    // the wall with its two slits (rows 164..172; slits at x 256 +- 26, 10 wide)
    var wall = sd_box(p - vec3<f32>(0.0, 0.16, 0.0625), vec3<f32>(3.6, 0.16, 0.0625));
    let q = vec3<f32>(abs(p.x) - 26.0 * Z01_CS, p.y - 0.16, p.z - 0.0625);
    wall = max(wall, -sd_box(q, vec3<f32>(5.0 * Z01_CS, 0.5, 0.2)));
    r = un(r, U2(wall, 6.0));
    // the screen, black, in a chrome frame
    r = un(r, U2(sd_box(p - vec3<f32>(0.0, 1.0, 4.09), vec3<f32>(3.5, 1.0, 0.05)), 2.0));
    let fo = sd_box(p - vec3<f32>(0.0, 1.03, 4.1), vec3<f32>(3.56, 1.06, 0.07));
    let fi = sd_box(p - vec3<f32>(0.0, 1.03, 4.1), vec3<f32>(3.5, 1.0, 0.2));
    r = un(r, U2(max(fo, -fi), 7.0));
    // the source: a brass muzzle behind the packet
    let s = p - vec3<f32>(0.0, 0.08, -2.64);
    r = un(r, U2(sd_cyl(vec3<f32>(s.x, s.z, s.y), 0.06, 0.06), 1.0));
    return r;
}

fn look_01() -> Look {
    let s = T / max(LEN, 1.0);
    // low by the source as the wavefronts roll out; up over the wall as
    // the fan opens; along the fan; up behind the wall to see it all
    let k1 = smoothstep(0.1, 0.4, s);
    let k2 = smoothstep(0.42, 0.62, s);
    let k3 = smoothstep(0.66, 0.9, s);
    var eye = mix(vec3<f32>(0.9, 0.45, -3.3), vec3<f32>(-0.6, 2.6, -2.2), k1);
    var at = mix(vec3<f32>(-0.2, 0.05, -0.8), vec3<f32>(0.0, 0.0, 1.4), k1);
    eye = mix(eye, vec3<f32>(-3.2, 0.9, 2.0), k2);
    at = mix(at, vec3<f32>(0.0, 0.2, 2.6), k2);
    eye = mix(eye, vec3<f32>(0.0, 2.35, -0.6) + vec3<f32>(0.4 * sin(T * 0.2), 0.0, 0.0), k3);
    at = mix(at, vec3<f32>(0.0, 0.55, 3.2), k3);
    var l = z00_look(eye, at);
    l.fov = mix(1.05, 1.0, k3);
    l.key_col = vec3<f32>(0.0);
    l.top = vec3<f32>(0.004, 0.005, 0.01);
    l.bottom = vec3<f32>(0.0005);
    return l;
}

fn vol_01(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> {
    let lq = z00_liquid(ro, rd, tmax, vec2<f32>(-4.0, -2.5625), Z01_CS, 512, 512, vec2<f32>(24.0, 20.0), vec2<f32>(488.0, 420.0), 0.42);
    var c = lq.c;
    var a = lq.a;
    if (a < 0.5) {
        let fl = z00_dark(ro, rd, tmax, -0.004);
        c = fl.rgb;
        a = fl.a;
    }
    // the screen: the dots, and over it the absorbed distribution
    let ts = z00_plane(ro, rd, vec3<f32>(0.0, 0.0, 1.0), 4.039);
    if (ts > 0.0 && ts < min(tmax + 0.02, lq.t)) {
        let p = ro + rd * ts;
        let gx = p.x / Z01_CS + 256.0;
        let gy = p.y / 2.0 * 128.0;
        if (gx > 32.0 && gx < 480.0 && gy > 0.0 && gy < 128.0) {
            let cell = floor(vec2<f32>(gx, gy));
            let n = G(Z01_EX + i32(cell.y) * 512 + i32(cell.x));
            if (n > 0.0) {
                let j = vec2<f32>(hash(vec3<f32>(cell, 1.0)), hash(vec3<f32>(cell, 2.0))) * 0.5 + 0.25;
                let d = length(fract(vec2<f32>(gx, gy)) - j);
                let k = 1.0 - exp(-n * 0.45);
                c += vec3<f32>(0.75, 0.9, 1.0) * (smoothstep(0.34, 0.08, d) * 2.6 + 0.12) * k;
                a = max(a, 0.9 * k);
            }
            // the newest detections flash
            let nh = G(8);
            for (var i = 0; i < 16; i++) {
                let b = Z01_EX + 66048 + i * 4;
                let age = nh - 1.0 - G(b + 2);
                if (age < 0.0 || age > 15.0 || nh < 0.5) { continue; }
                let hp = vec2<f32>((G(b) - 256.0) * Z01_CS, G(b + 1) * 2.0);
                let dl = length(p.xy - hp);
                let fl = select(0.25, 1.0, nh < 40.0) * M().w;
                c += vec3<f32>(0.8, 0.9, 1.0) * fl * 0.0004 / (dl * dl + 0.0004);
            }
        } else if (gx > 32.0 && gx < 480.0 && p.y > 2.1 && p.y < 2.7) {
            // |psi|^2 as the screen received it, once the dots are many
            let fy = clamp(gx, 0.0, 511.0);
            let i0 = i32(floor(fy));
            let v = mix(G(Z01_EX + 65536 + i0), G(Z01_EX + 65536 + min(i0 + 1, 511)), fract(fy));
            let y = p.y - 2.13;
            let on = smoothstep(800.0, 6000.0, G(8));
            c += vec3<f32>(1.0, 0.62, 0.25) * z00_glow(y - v * 0.5, 0.008) * 1.8 * on;
            c += vec3<f32>(1.0, 0.5, 0.15) * step(y, v * 0.5) * step(0.0, y) * 0.08 * on;
        }
    }
    // the muzzle's glow, while the packet leaves it
    let m = z00_rp(ro, rd, vec3<f32>(0.0, 0.12, -2.53), min(tmax, lq.t));
    c += vec3<f32>(0.4, 0.7, 1.4) * 0.0008 / (m * m + 0.001) * (1.0 - smoothstep(0.0, 0.25, T / max(LEN, 1.0)));
    return vec4<f32>(c, a);
}
