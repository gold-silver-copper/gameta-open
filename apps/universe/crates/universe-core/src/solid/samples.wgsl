// Blood drawn every hour, a tube each in a rack (SM_N, the newest on the
// right): each tube's plasma as red as its drug, D(16 + i) (the measured
// mg/L over the scale the model's side names; −1: not drawn yet); in front of
// a tube, a tablet where a dose was taken in that hour, D(48 + i) = 1.

const SM_N: i32 = 24;
const SM_GAP: f32 = 0.2;
const SM_R: f32 = 0.07;
const SM_LIQ: f32 = 0.42;

fn sm_index(x: f32) -> i32 {
    return clamp(i32(round(x / SM_GAP + f32(SM_N - 1) * 0.5)), 0, SM_N - 1);
}

fn map_samples(p: vec3<f32>) -> vec2<f32> {
    var o = U2(p.y + 0.3, 0.0);
    let i = sm_index(p.x);
    let x = (f32(i) - f32(SM_N - 1) * 0.5) * SM_GAP;
    let q = p - vec3<f32>(x, 0.0, 0.0);
    let half = f32(SM_N) * SM_GAP * 0.5;
    // The rack: a block with a hole for each tube.
    let rack = max(sd_rbox(p - vec3<f32>(0.0, -0.12, 0.0), vec3<f32>(half + 0.05, 0.1, 0.14), 0.02), -(length(q.xz) - SM_R - 0.01));
    o = un(o, U2(rack, 30.0));
    let c = D(16 + i);
    if (c > -0.5) {
        // The tube (its near half cut away), its stopper, its plasma.
        let wall = max(max(abs(length(q.xz) - SM_R) - 0.008, abs(q.y - 0.3) - 0.42), q.z);
        o = un(o, U2(wall, 13.0));
        o = un(o, U2(sd_cyl(q - vec3<f32>(0.0, 0.74, 0.0), SM_R + 0.012, 0.05), 11.0));
        o = un(o, U2(sd_cyl(q - vec3<f32>(0.0, (SM_LIQ - 0.12) * 0.5, 0.0), SM_R - 0.01, (SM_LIQ + 0.12) * 0.5), 14.0));
    }
    if (D(48 + i) > 0.5) {
        // A tablet in front.
        let t = q - vec3<f32>(0.0, -0.27, 0.32);
        o = un(o, U2(sd_rbox(t, vec3<f32>(0.07, 0.025, 0.045), 0.02), 30.0));
    }
    // No nearer than the next tube's slot.
    let inner = SM_GAP * 0.5 - abs(q.x);
    if (abs(p.x) < half) { o.x = min(o.x, max(inner, 0.0) + 0.02); }
    return o;
}

fn vol_samples(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> { return vec4<f32>(0.0); }
// The plasma: straw-coloured with no drug, deep red at the scale's top.
fn paint_samples(p: vec3<f32>) -> vec3<f32> {
    let c = clamp(D(16 + sm_index(p.x)), 0.0, 1.0);
    return mix(vec3<f32>(0.5, 0.42, 0.16), vec3<f32>(1.3, 0.03, 0.06), c);
}
