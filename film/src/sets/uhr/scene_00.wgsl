// Scene 00: titel. The movement as a technical drawing, drawn outwards
// from the barrel like a compass stroke; then the lines turn to gilt brass,
// rubies and blued steel, and the train starts ticking.

var<private> u00_r: f32;  // how far the drawing has reached
var<private> u00_bp: f32; // how much blueprint

fn map_00(p: vec3<f32>) -> vec2<f32> {
    let rv = length(p.xz - vec2<f32>(-0.4, 0.0)) - u00_r;
    if (rv > 0.4) { return U2(rv - 0.3, 1.0); }
    let sd = (p.x * 0.8 + p.z * 0.6) / 0.3;
    let sv = abs(fract(sd) - 0.5) * 2.0;
    var res = U2(p.y + 0.2 - 0.004 * (1.0 - sv * sv), 0.0);
    if (p.y - 0.65 < res.x) {
        res = u02_movement(p, res);
    }
    res.x = max(res.x, rv);
    return res;
}

fn look_00() -> Look {
    let k = clamp(T / max(LEN, 1.0), 0.0, 1.0);
    // the train stands still while drawn, then runs
    u02_time(max(B - 18.0, 0.0));
    u00_r = mix(0.0, 6.5, smoothstep(0.02, 0.5, k));
    u00_bp = 1.0 - smoothstep(0.5, 0.72, k);
    let at = vec3<f32>(mix(1.6, 2.4, k), 0.0, 0.25);
    let eye = at + vec3<f32>(mix(0.0, -1.2, k), mix(6.5, 4.2, k), mix(-0.6, -2.6, k));
    var l = look_default(eye, at);
    l.fov = 0.9;
    l.top = vec3<f32>(0.09, 0.075, 0.06);
    l.bottom = vec3<f32>(0.008, 0.006, 0.004);
    l.key = normalize(vec3<f32>(0.5, 0.85, -0.4));
    l.key_col = vec3<f32>(1.0, 0.93, 0.82) * 1.1;
    l.blueprint = u00_bp;
    return l;
}
