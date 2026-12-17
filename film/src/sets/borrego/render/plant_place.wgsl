// Places a plant mesh vertex (built one metre tall at the origin) on its
// instance: `a` is position and yaw, `b` is height, width share and tint.
fn plant_turn(v: vec3<f32>, a: vec4<f32>) -> vec3<f32> {
    let c = cos(a.w);
    let s = sin(a.w);
    return vec3(c * v.x - s * v.z, v.y, s * v.x + c * v.z);
}

fn plant_place(v: vec3<f32>, a: vec4<f32>, b: vec4<f32>) -> vec3<f32> {
    return a.xyz + plant_turn(v * vec3(b.y, 1.0, b.y), a) * b.x;
}

// How far the wind `wind` (way it blows in xy, seconds in z) pushes vertex `v`
// of the plant on instance `a`, `b`: tops move most, each plant in its own
// time, in gusts that roll across the desert downwind.
fn plant_sway(v: vec3<f32>, a: vec4<f32>, b: vec4<f32>, wind: vec4<f32>) -> vec3<f32> {
    let along = vec3(wind.x, 0.0, wind.y);
    let phase = dot(a.xz, vec2(0.37, 0.23)) - dot(a.xz, wind.xy) * 0.08;
    let gust = 0.6 + 0.4 * sin(wind.z * 0.7 - dot(a.xz, wind.xy) * 0.02);
    let wave = sin(wind.z * 1.9 + phase) + 0.4 * sin(wind.z * 4.7 + phase * 1.7);
    let bend = b.w * 0.06 * sqrt(b.x) * v.y * v.y * gust;
    return along * bend * (0.8 + wave * 0.6);
}

fn plant_normal(n: vec3<f32>, a: vec4<f32>, b: vec4<f32>) -> vec3<f32> {
    return normalize(plant_turn(n / vec3(b.y, 1.0, b.y), a));
}

// Turns `v` by the quaternion `q`.
fn quat_turn(q: vec4<f32>, v: vec3<f32>) -> vec3<f32> {
    let t = 2.0 * cross(q.xyz, v);
    return v + q.w * t + cross(q.xyz, t);
}

// Places a plant or stem mesh vertex on its instance: `a` is position, `b` is height (the
// mesh's scale), width share and tint, `q` how it is turned.
fn plant_place_turned(v: vec3<f32>, a: vec4<f32>, b: vec4<f32>, q: vec4<f32>) -> vec3<f32> {
    return a.xyz + quat_turn(q, v * vec3(b.y, 1.0, b.y)) * b.x;
}

fn plant_normal_turned(n: vec3<f32>, b: vec4<f32>, q: vec4<f32>) -> vec3<f32> {
    return normalize(quat_turn(q, n / vec3(b.y, 1.0, b.y)));
}
