// The kidney's filter: the glomerulus, a ball of capillary loops, inside the
// capsule's cup (its front cut away), the arteriole in and out at the top, the
// tubule leaving at the foot, open on top. Beside it a piece of one loop's
// wall, cut open, with the three pressures across it as arrows to one scale
// (1.0 = 80 mm Hg): the blood's out of the capillary D(0) (red), the
// capsule's back D(1) (blue), the blood's proteins' pull back D(2) (gold). In
// the tubule, filtrate drops as dense as the filtration rate D(3) (over
// 250 mL/min), moved along by the volume filtered D(4).

const CP_R: f32 = 0.95;
const CP_AT: vec3<f32> = vec3<f32>(0.0, 0.9, 0.0);
// One loop's wall, drawn beside the capsule, with the pressures across it.
const CP_WALL: vec3<f32> = vec3<f32>(1.55, 0.15, 0.2);

fn cp_loops(q: vec3<f32>) -> f32 {
    var d = 1e3;
    for (var i = 0; i < 6; i++) {
        let a = f32(i) * 1.047;
        let r1 = rot2(a);
        let r2 = rot2(0.6 + f32(i) * 0.9);
        var p = vec3<f32>((r1 * q.xz).x, q.y, (r1 * q.xz).y);
        p = vec3<f32>(p.x, (r2 * p.yz).x, (r2 * p.yz).y);
        d = smin(d, sd_torus(p - vec3<f32>(0.22, 0.0, 0.0), 0.3, 0.07), 0.05);
    }
    return d;
}

// An arrow from `start` along `dir`, `len` long: a shaft and a tapering head.
fn cp_arrow(p: vec3<f32>, start: vec3<f32>, dir: vec3<f32>, len: f32) -> f32 {
    let l = max(len, 0.1);
    let base = start + dir * (l - 0.1);
    let shaft = sd_capsule(p, start, base, 0.018);
    let t = clamp(dot(p - base, dir) / 0.1, 0.0, 1.0);
    let head = (length(p - base - dir * t * 0.1) - 0.045 * (1.0 - t)) * 0.7;
    return min(shaft, head);
}

fn map_corpuscle(p: vec3<f32>) -> vec2<f32> {
    var o = U2(p.y + 0.4, 0.0);
    let q = p - CP_AT;
    // The capsule: a cup, open at the top for the arterioles, its front quarter cut away.
    let shell = abs(length(q) - CP_R) - 0.035;
    let cup = max(shell, min(q.z - 0.05, q.x + 0.1));
    o = un(o, U2(max(cup, q.y - 0.75), 6.0));
    // The glomerulus and its arterioles.
    let b = length(q) - 0.75;
    if (b < 0.1) { o = un(o, U2(cp_loops(q), 20.0)); } else { o = un(o, U2(b, 20.0)); }
    o = un(o, U2(sd_capsule(q, vec3<f32>(-0.15, 0.4, 0.0), vec3<f32>(-0.5, 1.5, 0.0), 0.1), 20.0));
    o = un(o, U2(sd_capsule(q, vec3<f32>(0.15, 0.4, 0.0), vec3<f32>(0.45, 1.5, 0.05), 0.075), 20.0));
    // The tubule from the capsule's foot, out along the floor.
    let t0 = vec3<f32>(0.3, -0.88, 0.0);
    let t1 = vec3<f32>(1.0, -1.2, 0.2);
    let t2 = vec3<f32>(2.2, -1.2, 0.3);
    let tube = min(sd_capsule(q, t0, t1, 0.12), sd_capsule(q, t1, t2, 0.12));
    o = un(o, U2(max(abs(tube) - 0.015, select(-1.0, q.y + 1.18, q.x > 1.05)), 6.0));
    // One loop's wall beside it: a piece of capillary, the blood's pressure pushing out of
    // it (up), the capsule's and the proteins' pushing back in (down), to one scale.
    let a = q - CP_WALL;
    if (length(a) < 1.4) {
        o = un(o, U2(max(abs(sd_capsule(a, vec3<f32>(-0.45, 0.0, 0.0), vec3<f32>(0.45, 0.0, 0.0), 0.16)) - 0.015, a.z - 0.0), 20.0));
        let up = vec3<f32>(0.0, 1.0, 0.0);
        o = un(o, U2(cp_arrow(a, vec3<f32>(-0.25, 0.0, 0.05), up, D(0) * 0.9), 5.0));
        o = un(o, U2(cp_arrow(a, vec3<f32>(0.05, D(1) * 0.9 + 0.18, 0.05), -up, D(1) * 0.9), 4.0));
        o = un(o, U2(cp_arrow(a, vec3<f32>(0.3, D(2) * 0.9 + 0.18, 0.05), -up, D(2) * 0.9), 18.0));
    }
    // The filtrate in the tubule.
    let s = dot(q - t1, normalize(t2 - t1));
    if (tube < 0.05 && s > 0.0) {
        let shifted = s - D(4) * 0.2;
        let k = floor(shifted / 0.1);
        let c = t1 + normalize(t2 - t1) * ((k + 0.5) * 0.1 + D(4) * 0.2);
        if (hash(vec3<f32>(k, 2.0, 5.0)) < D(3) && s < 1.15) {
            o = un(o, U2(sd_sphere(q - c - vec3<f32>(0.0, -0.03, 0.0), 0.035), 4.0));
        }
        o.x = min(o.x, 0.05);
    }
    return o;
}

fn vol_corpuscle(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> { return vec4<f32>(0.0); }
fn paint_corpuscle(p: vec3<f32>) -> vec3<f32> { return vec3<f32>(0.0); }
