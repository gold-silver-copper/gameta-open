// Scene 08 (ringe): Saturn and 262,144 ring particles carved by five
// moons on the GPU (sim/s08_sim.wgsl). gstate: camera 0..8, time since
// the Cassini division opened 8, how open it is 9, the moons' positions
// from 16, the picture from 64, the rings' radial optical depth (256 bins
// over 1.2..2.45 Saturn radii) from 2073664. Saturn is drawn here: an
// oblate, banded ball lit by the sun, banded again by the rings' shadow.

const O08_SUN: vec3<f32> = vec3<f32>(0.88, 0.45, -0.22);

fn o08_tau(r: f32) -> f32 {
    let f = (r - 1.2) / 1.25 * 256.0;
    if (f < 0.0 || f >= 256.0) { return 0.0; }
    let i = i32(f);
    return mix(G(2073664 + i), G(2073664 + min(i + 1, 255)), fract(f));
}

fn map_08(p: vec3<f32>) -> vec2<f32> {
    return U2(1e4, 2.0);
}

fn look_08() -> Look {
    return o06_look();
}

// Saturn's clouds at latitude-ish y (on the unit ball): pale gold belts and
// zones, a little turbulence along them, the blue-grey north pole.
fn o08_bands(q: vec3<f32>) -> vec3<f32> {
    let lat = q.y;
    let lon = atan2(q.z, q.x);
    let w = lat + 0.012 * sin(lon * 7.0 + lat * 40.0 + T * 0.2) + 0.006 * sin(lon * 23.0 - lat * 90.0);
    let b = 0.5 + 0.5 * sin(w * 28.0) * 0.6 + 0.25 * sin(w * 61.0 + 1.0);
    let zone = vec3<f32>(0.8, 0.68, 0.47);
    let belt = vec3<f32>(0.52, 0.37, 0.22);
    var c = mix(belt, zone, clamp(b, 0.0, 1.0));
    c = mix(c, vec3<f32>(0.55, 0.62, 0.68), smoothstep(0.75, 0.95, lat));
    c = mix(c, vec3<f32>(0.78, 0.68, 0.5), smoothstep(-0.7, -0.95, lat) * 0.5);
    return c;
}

fn vol_08(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> {
    let im = o06_img(rd, 0.25, 2.0);
    let sun = normalize(O08_SUN);
    var c = o06_stars(rd, 1.0) * 0.6;
    // the planet: an oblate spheroid (polar radius 0.902)
    let sq = vec3<f32>(1.0, 1.0 / 0.902, 1.0);
    let o = ro * sq;
    let d = normalize(rd * sq);
    let b = dot(o, d);
    let h = b * b - dot(o, o) + 1.0;
    if (h > 0.0 && -b - sqrt(h) > 0.0) {
        let tq = -b - sqrt(h);
        let q = o + d * tq;
        let n = normalize(q * sq);
        let p = q / sq;
        let dif = max(dot(n, sun), 0.0);
        // the rings' shadow: where the sunward ray from here crosses the
        // ring plane, the light that the ring there lets through
        var tr = 1.0;
        if (abs(sun.y) > 1e-3 && p.y * sun.y < 0.0) {
            let s = -p.y / sun.y;
            let hit = p + sun * s;
            tr = exp(-o08_tau(length(hit.xz)) * 1.3 / max(abs(sun.y), 0.2));
        }
        let limb = pow(max(dot(n, -rd), 0.0), 0.35);
        // ringshine: the lit rings light the night side a little
        let shine = 0.025 * max(-n.y * sign(sun.y), 0.0) + 0.01;
        c = o08_bands(q) * (dif * tr * 1.25 * limb + shine);
        // the thin haze at the limb, lit
        c += vec3<f32>(0.5, 0.45, 0.35) * pow(1.0 - max(dot(n, -rd), 0.0), 4.0) * dif * 0.6;
    } else {
        // a faint scattering halo round the planet's lit limb
        let near = length(cross(ro, rd));
        c += vec3<f32>(0.9, 0.8, 0.6) * exp(-(near - 1.0) * 30.0) * step(1.0, near) * 0.02 * step(0.0, -dot(ro, rd));
    }
    // the moons: small icy balls, Mimas outside the rings
    for (var k = 0; k < 5; k++) {
        let mp = vec3<f32>(G(16 + k * 4), G(17 + k * 4), G(18 + k * 4));
        let rad = select(0.006, 0.0066 * 1.6, k == 0);
        let oc = ro - mp;
        let bb = dot(oc, rd);
        let hh = bb * bb - dot(oc, oc) + rad * rad * 9.0;
        if (hh > 0.0) {
            let tt = -bb - sqrt(max(bb * bb - dot(oc, oc) + rad * rad, 0.0));
            let n = normalize(oc + rd * tt);
            let core = step(0.0, bb * bb - dot(oc, oc) + rad * rad);
            c = mix(c, vec3<f32>(0.85, 0.85, 0.88) * (max(dot(n, sun), 0.0) + 0.02), core);
        }
    }
    // the rings over everything, hiding what is behind by their depth
    c = c * exp(-im.w * 1.2) + im.rgb * 1.5;
    return vec4<f32>(o06_tone(c), 1.0);
}
