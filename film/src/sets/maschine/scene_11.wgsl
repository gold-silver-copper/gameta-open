// Scene 11: das Finale. One great machine: a wall of meshing gears, a
// three-throw crankshaft driving its pistons, a flywheel and a Watt
// governor whose balls rise with the speed. The camera pulls back to see
// the whole; on the last bars everything runs down and stops dead on the
// final downbeat, a still and gleaming frame left for the caption.

// The beat everything stops on: the last downbeat a beat or more before the end.
fn s11_stop() -> f32 { return max(4.0 * floor((LEN * 125.0 / 60.0 - 1.5) / 4.0), 12.0); }

// The machine's turned angle (one turn a beat at full speed) and its speed.
fn s11_drive() -> vec2<f32> {
    let bs = s11_stop();
    let bd = bs - 8.0;
    if (B < 4.0) { return vec2<f32>(B * B / 8.0, B / 4.0) * vec2<f32>(TAU, 1.0); }
    if (B < bd) { return vec2<f32>(2.0 + (B - 4.0), 1.0) * vec2<f32>(TAU, 1.0); }
    let x = min(B - bd, 8.0);
    return vec2<f32>(2.0 + (bd - 4.0) + x - x * x / 16.0, 1.0 - x / 8.0) * vec2<f32>(TAU, 1.0);
}

fn s11_gear(p: vec3<f32>, c: vec2<f32>, n: f32, r: f32, a: f32) -> f32 {
    let q = p - vec3<f32>(c, -2.6);
    let b = max(length(q.xy) - r - 0.12, abs(q.z) - 0.2);
    if (b > 0.1) { return b; }
    return min(sd_gear(q.xzy, n, r, 0.12, a), sd_cyl(q.xzy, r * 0.16, 0.22));
}

fn map_11(p: vec3<f32>) -> vec2<f32> {
    let dv = s11_drive();
    let a = dv.x;
    // the plinth and the floor
    var r = U2(p.y + 1.6, 2.0);
    let plinth = sd_rbox(p - vec3<f32>(0.0, -1.3, -0.6), vec3<f32>(6.5, 0.3, 2.9), 0.05);
    r = un(r, U2(max(plinth, -sd_box(p - vec3<f32>(-3.6, -1.0, 0.0), vec3<f32>(0.3, 0.45, 1.75))), 6.0));

    // the gear wall: a train of meshing gears (module 0.1), axis z
    {
        let w = sd_box(p - vec3<f32>(0.0, 2.6, -2.65), vec3<f32>(6.6, 2.8, 0.4));
        if (w > 0.15) {
            r = un(r, U2(w, 1.0));
        } else {
            let g0 = vec2<f32>(0.0, 2.6);
            let a0 = a * 0.5;
            let d1 = 0.35;
            let g1 = g0 + vec2<f32>(cos(d1), sin(d1)) * 2.4;
            let a1 = mesh_angle(a0, 32.0, 16.0, d1);
            let d2 = -0.5;
            let g2 = g1 + vec2<f32>(cos(d2), sin(d2)) * 2.0;
            let a2 = mesh_angle(a1, 16.0, 24.0, d2);
            let d3 = 3.6;
            let g3 = g0 + vec2<f32>(cos(d3), sin(d3)) * 2.8;
            let a3 = mesh_angle(a0, 32.0, 24.0, d3);
            let d4 = 2.3;
            let g4 = g3 + vec2<f32>(cos(d4), sin(d4)) * 1.8;
            let a4 = mesh_angle(a3, 24.0, 12.0, d4);
            let d5 = 3.6;
            let g5 = g3 + vec2<f32>(cos(d5), sin(d5)) * 2.0;
            let a5 = mesh_angle(a3, 24.0, 16.0, d5);
            var gw = U2(s11_gear(p, g0, 32.0, 1.6, a0), 1.0);
            gw = un(gw, U2(s11_gear(p, g1, 16.0, 0.8, a1), 0.0));
            gw = un(gw, U2(s11_gear(p, g2, 24.0, 1.2, a2), 5.0));
            gw = un(gw, U2(s11_gear(p, g3, 24.0, 1.2, a3), 0.0));
            gw = un(gw, U2(s11_gear(p, g4, 12.0, 0.6, a4), 1.0));
            gw = un(gw, U2(s11_gear(p, g5, 16.0, 0.8, a5), 1.0));
            // the back wall the gears are hung on
            gw = un(gw, U2(sd_rbox(p - vec3<f32>(0.0, 2.6, -2.95), vec3<f32>(6.5, 2.8, 0.08), 0.03), 2.0));
            r = un(r, gw);
        }
    }

    // the crankshaft along x with three throws, the pistons above
    let cb = sd_box(p - vec3<f32>(-0.6, 0.6, 0.0), vec3<f32>(4.9, 2.4, 1.9));
    if (cb > 0.15) {
        r = un(r, U2(cb, 0.0));
    } else {
        let qy = rot2(-a) * p.yz;
        let main = max(length(p.yz) - 0.14, abs(p.x + 0.6) - 3.6);
        r = un(r, U2(main, 7.0));
        let i = clamp(round(p.x / 1.6), -1.0, 1.0);
        let xi = i * 1.6;
        let th = a + i * TAU / 3.0;
        let pin = 0.38 * vec2<f32>(cos(th), sin(th));
        // the throw: two webs and the pin, in the turning frame
        let ry = rot2(-(th)) * p.yz;
        let web = sd_rbox(vec3<f32>(abs(p.x - xi) - 0.26, ry.x - 0.2, ry.y), vec3<f32>(0.06, 0.38, 0.22), 0.05);
        let cpin = max(length(p.yz - pin) - 0.1, abs(p.x - xi) - 0.3);
        r = un(r, U2(min(web, cpin), 0.0));
        // the rod and the piston
        let py = pin.x + sqrt(1.7 * 1.7 - pin.y * pin.y);
        let rod = sd_capsule(p, vec3<f32>(xi, pin.x, pin.y), vec3<f32>(xi, py, 0.0), 0.07);
        r = un(r, U2(rod, 0.0));
        let pis = sd_cyl(p - vec3<f32>(xi, py + 0.15, 0.0), 0.36, 0.25);
        r = un(r, U2(pis, 7.0));
        // open cylinder sleeves, cut away in front
        let sl = vec3<f32>(p.x - xi, p.y - 2.05, p.z);
        var sleeve = max(abs(length(sl.xz) - 0.42) - 0.04, abs(sl.y) - 0.6);
        sleeve = max(sleeve, sl.z);
        r = un(r, U2(sleeve, 3.0));
        // main bearings
        let bx = vec3<f32>(p.x - 2.4 * clamp(round(p.x / 2.4), -1.0, 1.0) + 0.0, p.y + 0.45, p.z);
        r = un(r, U2(max(sd_rbox(bx, vec3<f32>(0.14, 0.55, 0.3), 0.04), -(length(p.yz) - 0.15)), 6.0));
        // the flywheel on the end
        let f = vec3<f32>(p.x + 3.6, qy);
        let rim = sd_torus(vec3<f32>(f.y, f.x, f.z), 1.45, 0.14);
        let sp = sector(f.yz, 6.0);
        let spoke = max(sd_box(vec3<f32>(sp.x - 0.75, f.x, sp.y), vec3<f32>(0.7, 0.05, 0.05)), 0.0);
        let hub = sd_cyl(vec3<f32>(f.y, f.x, f.z), 0.25, 0.14);
        r = un(r, U2(min(spoke, hub), 6.0));
        r = un(r, U2(rim, 3.0));
    }

    // the Watt governor beside it, its balls rising with the speed
    let gq = p - vec3<f32>(4.0, 0.0, 0.6);
    let gb = sd_box(gq - vec3<f32>(0.0, 1.0, 0.0), vec3<f32>(1.4, 2.3, 1.4));
    if (gb > 0.15) {
        r = un(r, U2(gb, 1.0));
    } else {
        let ga = a * 0.75;
        let rq = vec3<f32>(rot2(ga) * gq.xz, 0.0);
        let g = vec3<f32>(abs(rq.x), gq.y, rq.y);
        let spd = dv.y;
        let al = mix(0.22, 1.05, spd * spd);
        let top = vec3<f32>(0.08, 2.6, 0.0);
        let ball = top + vec3<f32>(sin(al), -cos(al), 0.0) * 1.1;
        let sleeve_y = 2.6 - 2.0 * cos(al) * 0.55 - 0.1;
        let mid = top + vec3<f32>(sin(al), -cos(al), 0.0) * 0.55;
        r = un(r, U2(sd_cyl(gq - vec3<f32>(0.0, 1.0, 0.0), 0.05, 1.9), 7.0));
        r = un(r, U2(min(sd_capsule(g, top, ball, 0.035), sd_capsule(g, mid, vec3<f32>(0.08, sleeve_y, 0.0), 0.03)), 0.0));
        r = un(r, U2(length(g - ball) - 0.24, 1.0));
        r = un(r, U2(sd_cyl(gq - vec3<f32>(0.0, sleeve_y, 0.0), 0.12, 0.08), 1.0));
        r = un(r, U2(sd_cyl(gq - vec3<f32>(0.0, 2.65, 0.0), 0.12, 0.08), 7.0));
        r = un(r, U2(sd_rbox(gq - vec3<f32>(0.0, -0.75, 0.0), vec3<f32>(0.5, 0.25, 0.5), 0.05), 3.0));
    }
    return r;
}

fn look_11() -> Look {
    let bs = s11_stop();
    let tend = bs * 60.0 / 125.0;
    let k = smoothstep(0.0, tend, T);
    let a = mix(0.75, 0.32, k);
    let d = mix(5.5, 15.5, k);
    let at = vec3<f32>(0.0, mix(1.2, 1.7, k), -0.5);
    let eye = at + vec3<f32>(sin(a) * d, mix(1.6, 3.2, k), cos(a) * d);
    var l = look_default(eye, at);
    l.fov = 0.9;
    l.key = normalize(vec3<f32>(0.5, 0.85, 0.55));
    return l;
}
