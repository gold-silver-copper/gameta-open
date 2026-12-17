// The GPU state a scene's Compute made, read with G(i) (zeros without one).
@group(0) @binding(2) var<storage, read> gstate: array<f32>;
fn G(i: i32) -> f32 { return gstate[clamp(i, 0, i32(arrayLength(&gstate)) - 1)]; }
fn GN() -> i32 { return i32(arrayLength(&gstate)); }

// The film's thread: a constellation of neurons that grows scene by scene
// (grow 0..1), lit by the learning (pulse 0..1), centred at c with radius r.
// Add its glow in vol_NN: c = c * (1 - a) + rgb.
fn brain(ro: vec3<f32>, rd: vec3<f32>, tmax: f32, c: vec3<f32>, r: f32, grow: f32, pulse: f32) -> vec4<f32> {
    // where the ray passes the sphere: march a few points across it
    let oc = ro - c;
    let b = dot(oc, rd);
    let h = b * b - dot(oc, oc) + r * r * 1.2;
    if (h < 0.0) { return vec4<f32>(0.0); }
    let sh = sqrt(h);
    let t0 = max(-b - sh, 0.0);
    let t1 = min(-b + sh, tmax);
    let n = i32(8.0 + grow * 120.0);
    var glow = vec3<f32>(0.0);
    for (var i = 0; i < 128; i++) {
        if (i >= n) { break; }
        let fi = f32(i);
        // a Fibonacci sphere, breathing a little
        let y = 1.0 - 2.0 * (fi + 0.5) / f32(n);
        let rr = sqrt(max(1.0 - y * y, 0.0));
        let a = fi * 2.39996;
        let p = c + vec3<f32>(rr * cos(a), y, rr * sin(a)) * r * (0.85 + 0.15 * hash(vec3<f32>(fi, 1.0, 2.0)));
        // the ray's nearest approach to the neuron
        let tp = clamp(dot(p - ro, rd), t0, t1);
        let d = length(ro + rd * tp - p);
        let fire = 0.4 + 0.6 * pulse * step(0.6, hash(vec3<f32>(fi, floor(B), 3.0)));
        glow += vec3<f32>(0.5, 0.8, 1.0) * fire * 0.0009 / (d * d + 0.0006);
    }
    return vec4<f32>(glow, 0.0);
}
