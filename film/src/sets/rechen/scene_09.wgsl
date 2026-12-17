// Scene 09: trommel. Drum memory: a drum spinning a quarter turn a beat,
// six tracks of magnetised spots (copper a one, blued steel a zero) passing
// under a row of read/write heads; each beat one head writes, a blue flash
// on the head and on the spot it sets.

const R09_N: f32 = 48.0;

fn r09_angle(b: f32) -> f32 { return b * TAU * 0.25; }

fn map_09(p: vec3<f32>) -> vec2<f32> {
    var res = U2(p.y + 1.0, 2.0);
    let bb = sd_box(p - vec3<f32>(0.0, 0.1, 0.0), vec3<f32>(2.0, 1.25, 0.95));
    if (bb > 0.1) { return un(res, U2(bb, 2.0)); }
    let A = r09_angle(B);
    // the drum, axis x
    let yz = rot2(A) * p.yz;
    let drum = sd_cyl(vec3<f32>(p.y, p.x, p.z), 0.7, 1.55) - 0.01;
    var m = 6.0;
    let sw = TAU / R09_N;
    if (drum < 0.01) {
        let k = clamp(round((p.x + 1.25) / 0.5), 0.0, 5.0);
        let tx = p.x + 1.25 - k * 0.5;
        let phi = atan2(yz.y, yz.x);
        let s = floor(phi / sw);
        let v = (phi - (s + 0.5) * sw) * 0.7;
        if (abs(tx) < 0.15 && abs(v) < 0.022) {
            var bit = hash(vec3<f32>(k, s, 9.0)) > 0.5;
            m = select(11.0, 5.0, bit);
            // the spot this track's head wrote at its last beat
            let bw = floor((floor(B) - k) / 6.0) * 6.0 + k;
            if (bw >= 0.0) {
                let aw = r09_angle(bw);
                let sw0 = floor((aw - floor(aw / TAU) * TAU + PI) / sw) - R09_N * 0.5;
                if (abs(s - sw0) < 0.5 || abs(s - sw0 - R09_N) < 0.5 || abs(s - sw0 + R09_N) < 0.5) {
                    m = select(5.0, 9.0, B - bw < 0.5);
                }
            }
        }
        // the gaps between tracks: bright bands
        if (abs(tx) > 0.2) { m = 0.0; }
    }
    res = un(res, U2(drum, m));
    // its end flanges and axle, the bearing stands
    let fl = sd_cyl(vec3<f32>(p.y, abs(p.x) - 1.57, p.z), 0.76, 0.03) - 0.01;
    res = un(res, U2(fl, 1.0));
    res = un(res, U2(sd_cyl(vec3<f32>(p.y, p.x, p.z), 0.08, 1.9), 7.0));
    let st = sd_rbox(vec3<f32>(abs(p.x) - 1.8, p.y + 0.5, p.z), vec3<f32>(0.08, 0.5, 0.25), 0.03);
    res = un(res, U2(st, 6.0));
    res = un(res, U2(sd_rbox(p - vec3<f32>(0.0, -0.97, 0.0), vec3<f32>(2.0, 0.04, 0.7), 0.02), 6.0));
    // the heads on a beam over the top: black bodies, copper windings,
    // chrome pole tips a hair over the surface
    let k = clamp(round((p.x + 1.25) / 0.5), 0.0, 5.0);
    let hq = vec3<f32>(p.x + 1.25 - k * 0.5, p.y - 0.95, p.z);
    res = un(res, U2(sd_rbox(hq, vec3<f32>(0.1, 0.18, 0.1), 0.02), 2.0));
    res = un(res, U2(sd_cyl(vec3<f32>(hq.x, hq.z, hq.y + 0.0).xzy, 0.07, 0.09) - 0.0, 5.0));
    let writing = k == floor(B) % 6.0 && fract(B) < 0.5;
    res = un(res, U2(sd_cyl(hq + vec3<f32>(0.0, 0.2, 0.0), 0.03, 0.05), select(7.0, 9.0, writing)));
    res = un(res, U2(sd_rbox(p - vec3<f32>(0.0, 1.17, 0.0), vec3<f32>(1.75, 0.04, 0.08), 0.01), 1.0));
    return res;
}

fn look_09() -> Look {
    let k = clamp(T / max(LEN, 1.0), 0.0, 1.0);
    let x = mix(-1.6, 1.2, k);
    var l = r00_look(vec3<f32>(x, 1.5, 1.75), vec3<f32>(x * 0.6 + 0.2, 0.55, 0.0));
    l.fov = 0.85;
    l.key = normalize(vec3<f32>(-0.3, 0.8, 0.6));
    return l;
}
