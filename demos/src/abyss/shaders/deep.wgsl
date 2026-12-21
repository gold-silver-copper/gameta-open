// Open water below the sunlit zone: the last blue from above, and
// jellyfish drifting in it that make their own light. Units are metres.
// a: residual daylight (0..1, already compressed), jellyfish, their glow
//    (0 lit only from above .. 1 bioluminescent), midnight

import package::engine::math::{TAU, sat};
import package::engine::hash::hash13;
import package::engine::view::eng;
import package::base::{P, FOut, SceneOut, full, ray_dir, depth_of, scene_out};

@vertex
fn vs_full(@builtin(vertex_index) vi: u32) -> FOut {
    return full(vi);
}

const JCELL: vec3<f32> = vec3<f32>(15.0, 11.0, 13.0);

struct Jelly {
    d: f32,
    rim: f32,     // 0 at the crown, 1 at the bell's rim
    tent: f32,    // 1 on a tentacle
    cell: f32,    // the cell's hash
};

fn ellipsoid(p: vec3<f32>, r: vec3<f32>) -> f32 {
    let k0 = length(p / r);
    let k1 = length(p / (r * r));
    return k0 * (k0 - 1.0) / max(k1, 1e-4);
}

fn jelly_at(p: vec3<f32>) -> Jelly {
    var j: Jelly;
    j.d = 1e3;
    j.rim = 0.0;
    j.tent = 0.0;
    j.cell = 0.0;
    let id = floor(p / JCELL);
    let h = hash13(id + vec3<f32>(7.0, 3.0, 1.0));
    j.cell = h;
    if (h > P.a.y * 0.6) { return j; }
    let jit = (vec3<f32>(hash13(id + 1.7), hash13(id + 9.1), hash13(id + 4.4)) - 0.5) * vec3<f32>(5.0, 3.0, 4.0);
    var q = p - (id + 0.5) * JCELL - jit;
    let t = eng.clock.x;
    let R = 0.9 + 1.1 * fract(h * 37.0);
    // Swimming: the bell contracts and the jelly rises a little each beat.
    let ph = fract(t * (0.35 + 0.2 * fract(h * 11.0)) + h * 5.0);
    let squeeze = exp(-ph * 5.0) * (1.0 - exp(-ph * 40.0));
    q.y = q.y - ph * 0.3;
    // A slow tilt.
    let tilt = sin(t * 0.3 + h * 20.0) * 0.25;
    q = vec3<f32>(q.x * cos(tilt) - q.y * sin(tilt), q.x * sin(tilt) + q.y * cos(tilt), q.z);
    let rr = vec3<f32>(R * (1.0 - 0.18 * squeeze), R * (0.65 + 0.1 * squeeze), R * (1.0 - 0.18 * squeeze));
    let outer = ellipsoid(q, rr);
    let inner = ellipsoid(q - vec3<f32>(0.0, -0.12 * R, 0.0), rr * vec3<f32>(0.86, 0.8, 0.86));
    var bell = max(outer, -inner);
    bell = max(bell, -(q.y + 0.05 * R));
    j.d = bell;
    j.rim = sat(1.0 - q.y / (rr.y + 1e-3));
    // Eight tentacles trailing from the rim, waving.
    let ang = atan2(q.z, q.x);
    let sector = TAU / 8.0;
    let a = (fract(ang / sector + 0.5) - 0.5) * sector;
    let rad = length(q.xz);
    let ty = -q.y;
    let wave = sin(ty * 1.6 - t * 2.0 + h * 9.0) * 0.12 * ty * 0.3;
    let tx = vec2<f32>(rad * cos(a) - rr.x * (0.85 - 0.05 * ty) - wave, rad * sin(a));
    let len = R * (2.5 + 2.0 * fract(h * 3.0));
    let tent = length(tx) - 0.025 - 0.02 * sat(1.0 - ty);
    let tcap = max(tent, max(-q.y - len, q.y + 0.05 * R));
    if (tcap < j.d) {
        j.d = tcap;
        j.tent = 1.0;
        j.rim = 1.0;
    }
    return j;
}

fn jelly_normal(p: vec3<f32>) -> vec3<f32> {
    let e = 0.01;
    return normalize(vec3<f32>(
        jelly_at(p + vec3<f32>(e, 0.0, 0.0)).d - jelly_at(p - vec3<f32>(e, 0.0, 0.0)).d,
        jelly_at(p + vec3<f32>(0.0, e, 0.0)).d - jelly_at(p - vec3<f32>(0.0, e, 0.0)).d,
        jelly_at(p + vec3<f32>(0.0, 0.0, e)).d - jelly_at(p - vec3<f32>(0.0, 0.0, e)).d));
}

// The colour a jelly glows: cyan and violet, a few deep red-orange.
fn jelly_hue(h: f32) -> vec3<f32> {
    let k = fract(h * 53.0);
    if (k < 0.45) { return vec3<f32>(0.2, 0.8, 1.2); }
    if (k < 0.85) { return vec3<f32>(0.6, 0.35, 1.3); }
    return vec3<f32>(1.3, 0.35, 0.15);
}

@fragment
fn fs_deep(in: FOut) -> SceneOut {
    let ro = eng.eye.xyz;
    let rd = ray_dir(in.ndc);
    let t = eng.clock.x;
    let day = P.a.x;
    let up = sat(rd.y * 0.5 + 0.5);
    // The water: the last of the daylight from above.
    var c = vec3<f32>(0.0, 0.045, 0.13) * day * (0.15 + 0.85 * pow(up, 3.0)) + vec3<f32>(0.0, 0.002, 0.006) * (1.0 - P.a.w);
    // Faint, broad shafts in the twilight.
    let shafts = pow(sat(0.5 + 0.5 * sin(rd.x * 9.0 + sin(rd.z * 7.0 + t * 0.1) * 2.0)), 6.0) * pow(up, 6.0);
    c = c + vec3<f32>(0.0, 0.05, 0.12) * shafts * day * 0.6;
    var depth = eng.lens.w;
    if (P.a.y > 0.0) {
        var s = 0.3;
        var glow = vec3<f32>(0.0);
        var hit = false;
        var j: Jelly;
        for (var i = 0; i < 80; i = i + 1) {
            let p = ro + rd * s;
            j = jelly_at(p);
            if (j.d < 0.004 * s + 0.002) { hit = true; break; }
            // Glow gathers near the animals.
            let g = exp(-j.d * 3.0) * 0.035;
            glow = glow + jelly_hue(j.cell) * g * (0.15 + 0.85 * P.a.z) * exp(-s * 0.05);
            s = s + clamp(j.d * 0.8, 0.02, 1.6);
            if (s > 55.0) { break; }
        }
        let bio = P.a.z;
        // A burglar alarm: on the snare, lights race round the rim.
        let alarm = P.hits.w;
        c = c + glow * (0.6 + 1.2 * P.pulse.w + alarm);
        if (hit) {
            let p = ro + rd * s;
            let n = jelly_normal(p);
            let fres = pow(1.0 - sat(abs(dot(n, rd))), 2.5);
            let hue = jelly_hue(j.cell);
            // Seen by the light from above: a translucent rim.
            let lit = vec3<f32>(0.25, 0.55, 0.9) * day * (0.3 + 0.7 * sat(n.y)) * (0.25 + fres);
            // Its own light: the rim brightest, a breath, flashes on the music.
            let ang = atan2(p.z, p.x);
            let spots = pow(sat(sin(ang * 16.0 - t * 9.0)), 8.0) * j.rim * alarm * 4.0;
            let breathe = 0.4 + 0.35 * sin(t * 1.3 + j.cell * 30.0);
            let own = hue * (fres * 1.6 + j.rim * 0.8 + j.tent * 0.6) * (breathe + P.pulse.w * 1.5 + spots) * bio;
            let body = lit + own * 1.2 + hue * 0.03;
            let fogk = exp(-s * 0.05);
            c = mix(c, body, fogk * (0.35 + 0.65 * fres + j.tent * 0.3));
            depth = depth_of(p);
        }
    }
    return scene_out(c, depth);
}
