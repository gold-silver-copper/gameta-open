// Scene 10 (beschleuniger): the collider ring (s10.rs) with its two
// bunches running opposite ways, and the detector cut open at the
// crossing point, seen end-on. After each crossing the sim's tracks grow
// out from the beam in the transverse plane: charged ones as circles of
// radius pT/(0.3 B), red positive, blue negative, the soft ones curling
// inside the tracker; neutrals as dashed gold lines. The calorimeter's
// towers light by the energy each caught.

const N10_RING: f32 = 9.0;

fn n10_bunch(a: f32) -> vec3<f32> {
    return vec3<f32>(-N10_RING + N10_RING * cos(a), 0.0, N10_RING * sin(a));
}

fn map_10(p: vec3<f32>) -> vec2<f32> {
    var r = U2(p.y + 3.2, 2.0);
    // the ring's beam pipe, and a tunnel floor under it
    let rp = p - vec3<f32>(-N10_RING, 0.0, 0.0);
    r = un(r, U2(sd_torus(rp, N10_RING, 0.08), 7.0));
    // the detector: shells along z, the half toward the camera cut away
    let q = vec3<f32>(p.x, p.z + 1.6, p.y);
    if (abs(q.y) < 1.65) {
        let rr = length(p.xy);
        var shells = abs(rr - 1.95) - 0.06;
        shells = min(shells, abs(rr - 1.25) - 0.02);
        // the muon iron: segmented wedges
        let s = sector(p.xy, 12.0);
        shells = min(shells, max(abs(rr - 2.6) - 0.3, abs(s.y) - 0.5));
        shells = max(shells, abs(q.y) - 1.6);
        r = un(r, U2(shells, 6.0));
        r = un(r, U2(max(abs(rr - 1.95) - 0.061, abs(q.y) - 1.6), 11.0));
    }
    // the beam pipe through it
    r = un(r, U2(sd_cyl(vec3<f32>(p.x, p.z, p.y), 0.05, 4.0), 7.0));
    return r;
}

fn look_10() -> Look {
    let k = smoothstep(0.5, 3.0, T);
    let far = vec3<f32>(-4.0, 13.0, 11.0);
    let a = 0.35 + 0.1 * sin(T * 0.1);
    let near = vec3<f32>(4.2 * sin(a), 1.6, 4.2 * cos(a) + 0.8);
    var l = look_default(mix(far, near, k), mix(vec3<f32>(-6.0, 0.0, 0.0), vec3<f32>(0.0, 0.0, 0.0), k));
    l.fov = 1.0;
    l.top = vec3<f32>(0.02, 0.025, 0.035);
    l.bottom = vec3<f32>(0.003);
    return l;
}

fn vol_10(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> {
    var c = vec3<f32>(0.0);
    let ang = D(0);
    let since = D(1);
    // the bunches, approaching and leaving the crossing
    for (var s = 0; s < 2; s++) {
        let a = select(-ang, ang, s == 0);
        let p = n10_bunch(a);
        let d = n00_pt(ro, rd, p, tmax);
        let col = select(vec3<f32>(1.4, 0.7, 0.3), vec3<f32>(0.4, 0.7, 1.6), s == 0);
        c += col * (n00_glow(d, 0.05) * 2.0 + n00_glow(d, 0.3) * 0.25);
    }
    // the crossing's flash
    let d0 = n00_pt(ro, rd, vec3<f32>(0.0), 60.0);
    c += vec3<f32>(2.0, 1.8, 1.4) * exp(-since * 6.0) * n00_glow(d0, 0.15) * 2.0;
    if (abs(rd.z) > 1e-4) {
        let tp = -ro.z / rd.z;
        if (tp > 0.0 && tp < tmax + 0.02) {
            let q = (ro + rd * tp).xy;
            let rq = length(q);
            if (rq < 1.85) {
                let n = i32(D(2));
                let grow = since * 3.0;
                for (var i = 0; i < 96; i++) {
                    if (i >= n) { break; }
                    let b = 16 + i * 4;
                    let phi = D(b);
                    let pt = D(b + 1);
                    let ch = D(b + 2);
                    let R = D(b + 3);
                    let dir = vec2<f32>(cos(phi), sin(phi));
                    if (abs(ch) < 0.5) {
                        // a neutral: straight to the calorimeter, dashed
                        let along = dot(q, dir);
                        let d = length(q - dir * along);
                        if (along > 0.0 && along < min(grow, 1.3)) {
                            let dash = step(0.5, fract(along * 14.0));
                            c += vec3<f32>(1.4, 1.1, 0.3) * exp(-d * d * 40000.0) * dash * 0.8;
                        }
                        continue;
                    }
                    let cen = ch * R * vec2<f32>(-dir.y, dir.x);
                    let d = abs(length(q - cen) - R);
                    if (d > 0.02) { continue; }
                    // how far along the circle from the origin this point is
                    let a0 = atan2(-cen.y, -cen.x);
                    let a1 = atan2(q.y - cen.y, q.x - cen.x);
                    let sw = fract(ch * (a1 - a0) / TAU) * TAU * R;
                    if (sw < grow && rq < 1.3) {
                        let col = select(vec3<f32>(0.35, 0.55, 1.6), vec3<f32>(1.6, 0.35, 0.2), ch > 0.0);
                        c += col * exp(-d * d * 60000.0) * (0.6 + 0.4 * min(pt, 5.0) / 5.0) * 1.2;
                    }
                }
                // the calorimeter's towers
                if (rq > 1.3 && rq < 1.85) {
                    let k = i32(fract(atan2(q.y, q.x) / TAU) * 64.0) % 64;
                    let e = D(512 + k);
                    let h = min(0.03 * e, 0.5);
                    let lit = smoothstep(0.3, 0.6, since);
                    if (rq < 1.32 + h * lit) {
                        c += mix(vec3<f32>(0.2, 0.8, 0.3), vec3<f32>(1.8, 1.4, 0.3), min(e / 15.0, 1.0)) * 0.8;
                    }
                }
            }
        }
    }
    return vec4<f32>(c, 0.0);
}
