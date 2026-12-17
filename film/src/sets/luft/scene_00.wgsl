// Scene 00: titel. A general-arrangement drawing: one aircraft in three
// views (side, top, front) drawing itself line by line from left to
// right on the blueprint, then the drawing turns to metal, the
// propellers start and the camera swings round the three.

const L00_S: f32 = 0.6;
var<private> l00_sweep: f32;
var<private> l00_prop: f32;
var<private> l00_turn: f32;

// the aircraft: nose at +x, y up, span z
fn l00_plane(p: vec3f) -> vec2f {
    let x = p.x;
    let rf = mix(0.1, 0.42, smoothstep(-3.8, -0.6, x)) * (1.0 - 0.3 * smoothstep(1.6, 2.2, x));
    var fus = (length(p.yz) - rf) * 0.9;
    fus = max(fus, max(-3.9 - x, x - 2.2));
    var r = U2(fus, 13.0);
    let cowl = max(length(p.yz) - 0.44, abs(x - 1.7) - 0.4);
    r = un(r, U2(max(cowl, -(length(p.yz) - 0.25)), 2.0));
    let can = length((p - vec3f(-0.2, 0.36, 0.0)) * vec3f(0.45, 1.0, 1.0)) - 0.22;
    r = un(r, U2(max(can, 0.35 - p.y), 7.0));
    // wings, tailplane, fin: tapered slabs
    let t = clamp(abs(p.z) / 3.6, 0.0, 1.0);
    let c = mix(1.4, 0.7, t);
    let wq = vec3f(x - 0.15 + 0.2 * t, p.y + 0.22 - 0.25 * t, p.z);
    let wing = max(max(abs(wq.x) - c * 0.5, abs(wq.y) - 0.06 * (1.0 - t * 0.5)), abs(p.z) - 3.6) * 0.9;
    r = un(r, U2(wing, 13.0));
    let tt = clamp(abs(p.z) / 1.2, 0.0, 1.0);
    let tail = max(max(abs(x + 3.65) - mix(0.35, 0.2, tt), abs(p.y) - 0.035), abs(p.z) - 1.2);
    r = un(r, U2(tail, 13.0));
    let ft = clamp(p.y / 0.8, 0.0, 1.0);
    let fin = max(max(abs(x + 3.7 + 0.15 * ft) - mix(0.35, 0.18, ft), abs(p.z) - 0.03), abs(p.y - 0.4) - 0.4);
    r = un(r, U2(fin, 13.0));
    // the propeller and spinner
    let ps = sector(rot2(l00_prop) * p.yz, 3.0);
    let blade = sd_box(vec3f(x - 2.2, ps.y, ps.x - 0.65), vec3f(0.025, 0.06 + 0.03 * (1.0 - ps.x), 0.6));
    r = un(r, U2(blade, 2.0));
    r = un(r, U2(length((p - vec3f(2.2, 0.0, 0.0)) * vec3f(0.6, 1.0, 1.0)) - 0.15, 7.0));
    // the gear legs and wheels, down
    let gq = vec3f(x - 0.3, p.y + 0.6, abs(p.z) - 1.0);
    r = un(r, U2(sd_capsule(gq, vec3f(0.0, 0.35, 0.0), vec3f(0.0, -0.1, 0.0), 0.03), 7.0));
    r = un(r, U2(length(vec2f(length(gq.xy + vec2f(0.0, 0.1)) - 0.17, gq.z * 1.4)) - 0.06, 2.0));
    return r;
}

fn map_00(p: vec3f) -> vec2f {
    var r = U2(1e5, 6.0);
    // three views, laid out like the sheet: side top-left, top below it, front right
    let b = max(abs(p.x + 1.0) - 7.5, abs(p.y) - 5.0);
    if (b > 0.5) { return U2(b, 6.0); }
    let s1 = (p - vec3f(-2.4, 2.5, 0.0)) / L00_S;
    let v1 = vec3f(rot2(l00_turn) * s1.xz, s1.y).xzy;
    var a = l00_plane(v1);
    a.x *= L00_S;
    // the top view: the aircraft lying with its top towards the viewer
    let s2 = (p - vec3f(-2.4, -1.3, 0.0)) / L00_S;
    let v2 = vec3f(s2.x, s2.z, -s2.y);
    let v2r = vec3f(v2.x, rot2(l00_turn) * v2.yz);
    var a2 = l00_plane(v2r);
    a2.x *= L00_S;
    a = un(a, a2);
    // the front view: nose towards the viewer
    let s3 = (p - vec3f(3.4, 0.6, 0.0)) / L00_S;
    let v3 = vec3f(s3.z, s3.y, -s3.x);
    let v3r = vec3f(rot2(-l00_turn) * v3.xz, v3.y).xzy;
    var a3 = l00_plane(v3r);
    a3.x *= L00_S;
    a = un(a, a3);
    // drawn so far: everything left of the pen
    a.x = max(a.x, p.x - l00_sweep);
    r = un(r, a);
    // the pen: a glowing line where it draws
    if (l00_sweep < 6.1) {
        r = un(r, U2(max(abs(p.x - l00_sweep) - 0.02, max(abs(p.y) - 4.2, abs(p.z) - 0.02)), 9.0));
    }
    return r;
}

fn look_00() -> Look {
    l00_sweep = mix(-5.6, 6.2, smoothstep(0.3, 6.5, T));
    let metal = smoothstep(7.0, 9.5, T);
    l00_prop = max(T - 8.5, 0.0) * max(T - 8.5, 0.0) * 4.0;
    l00_turn = 0.6 * smoothstep(9.0, 15.0, T);
    let k = smoothstep(8.5, 15.0, T);
    let eye = mix(vec3f(0.5, 0.3, 10.5), vec3f(5.0, 3.0, 8.5), k);
    var l = look_default(eye, vec3f(0.6 - 0.8 * k, 0.0, 0.0));
    l.fov = mix(0.95, 0.9, k);
    l.blueprint = 1.0 - metal;
    l.key = normalize(vec3f(0.4, 0.8, 0.6));
    return l;
}
