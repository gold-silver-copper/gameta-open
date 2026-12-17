// PI, TAU, `sat` and `rsi` (a ray against a sphere round the origin).
const PI: f32 = 3.14159265;
const TAU: f32 = 6.28318531;

fn sat(x: f32) -> f32 { return clamp(x, 0.0, 1.0); }

// Where the ray ro + t rd enters and leaves the sphere of radius r round
// the origin (x > y when it misses).
fn rsi(ro: vec3<f32>, rd: vec3<f32>, r: f32) -> vec2<f32> {
    let b = dot(ro, rd);
    let c = dot(ro, ro) - r * r;
    let d = b * b - c;
    if (d < 0.0) { return vec2<f32>(1e9, -1e9); }
    let s = sqrt(d);
    return vec2<f32>(-b - s, -b + s);
}
