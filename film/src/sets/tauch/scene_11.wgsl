// Scene 11: finale. The whole boat in the deep, her starboard plating cut
// open from bow to stern to show the frames and everything inside; she
// glides past under way, screws turning with her speed, and comes to rest
// on the last downbeat.

var<private> t11_z: f32;
var<private> t11_spin: f32;

fn map_11(p: vec3f) -> vec2f {
    let q = p - vec3f(0.0, 0.05 * sin(T * 0.7) * (1.0 - T / LEN), t11_z);
    return t00_boat(q, 0.0, 4.5, t11_spin);
}

fn look_11() -> Look {
    let s = clamp(T / LEN, 0.0, 1.0);
    // a cubic run-in: speed falls to nothing exactly at the end
    let k = 1.0 - s;
    t11_z = -14.0 * k * k * k;
    t11_spin = 14.0 * 6.0 * k * k * k;
    let a = 0.25 + 0.5 * s;
    let at = vec3f(0.0, 0.25, mix(-3.0, -0.3, s));
    var l = t00_look(at + vec3f(8.6 * cos(a), 1.5 + 1.2 * s, 8.6 * sin(a) + 1.0), at);
    l.fov = 0.95;
    return l;
}
