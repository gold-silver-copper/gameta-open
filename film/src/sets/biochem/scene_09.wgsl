// Scene 09 (membran): the lipid model (s09.rs) in its plane: heads white,
// tails amber, joined by their bonds; found through the sim's cell grid
// near where the ray crosses the plane. The K+ channel's two walls stand
// in the middle; K+ violet, Na+ yellow.

fn q09_bead(i: i32) -> vec3<f32> { return vec3<f32>(D(i * 3), D(i * 3 + 1), 0.0); }

fn map_09(p: vec3<f32>) -> vec2<f32> {
    let q = vec3<f32>(abs(p.x) - 1.05, p.y, p.z);
    return U2(sd_rbox(q, vec3<f32>(0.5, 2.6, 1.0), 0.25), 11.0);
}

fn look_09() -> Look {
    let a = 0.25 * sin(T * 0.1);
    var l = q00_look(vec3<f32>(14.0 * sin(a) + T * 0.1, 2.0 + 1.5 * sin(T * 0.13), 14.0 * cos(a)), vec3<f32>(T * 0.1, 0.0, 0.0), vec3<f32>(0.02, 0.06, 0.12), vec3<f32>(0.0, 0.01, 0.03));
    l.fov = 1.1;
    return l;
}

fn vol_09(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> {
    q00_begin(tmax);
    if (abs(rd.z) > 1e-3) {
        let t = -ro.z / rd.z;
        if (t > 0.0) {
            let x = ro + rd * t;
            let cx = i32(floor((x.x + 12.0) / 1.2));
            let cy = i32(floor((x.y + 6.6) / 1.2));
            for (var j = -1; j <= 1; j++) {
                for (var i = -1; i <= 1; i++) {
                    let gx = cx + i;
                    let gy = cy + j;
                    if (gx < 0 || gx >= 20 || gy < 0 || gy >= 11) { continue; }
                    let c = 1000 + (gy * 20 + gx) * 6;
                    for (var s = 0; s < 6; s++) {
                        let k = i32(D(c + s)) - 1;
                        if (k < 0) { break; }
                        let p = q09_bead(k);
                        let role = k % 3;
                        if (role == 0) {
                            q00_sph(ro, rd, p, 0.5, vec3<f32>(0.9, 0.92, 1.0), 0.05);
                        } else {
                            q00_sph(ro, rd, p, 0.44, vec3<f32>(1.0, 0.62, 0.2), 0.1);
                        }
                        if (role < 2) {
                            let n = q09_bead(k + 1);
                            if (length(n - p) < 2.0) { q00_cap(ro, rd, p, n, 0.18, vec3<f32>(0.9, 0.75, 0.5), 0.0); }
                        }
                    }
                }
            }
        }
    }
    for (var i = 0; i < 40; i++) {
        let c = vec3<f32>(D(800 + i * 3), D(801 + i * 3), 0.0);
        let k = D(802 + i * 3);
        if (q00_near(ro, rd, c) > 0.5) { continue; }
        q00_sph(ro, rd, c, select(0.42, 0.34, k > 0.5), select(vec3<f32>(0.7, 0.35, 1.0), vec3<f32>(1.0, 0.9, 0.3), k > 0.5), 0.6);
    }
    // the filter glows as a K+ goes through
    q00_glow(ro, rd, vec3<f32>(0.0, 0.0, 0.0), 0.7, vec3<f32>(0.7, 0.4, 1.0) * M().w * 2.0);
    return q00_end(rd, vec3<f32>(0.0, 0.015, 0.035), 0.03);
}
