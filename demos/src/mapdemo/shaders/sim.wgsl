// Wind particles: each has a trail of PART_H points (newest first) and a
// state slot (age, lifetime) after all the trails.

import package::common::{N_PART, PART_H, PART_SPEED, wind_vel};
import package::engine::math::PI;
import package::engine::noise::hash33;
import package::engine::view::eng;

// One step of `dt` demo seconds, ending at the engine's clock.
struct Sim {
    dt: f32,
    shift: f32,
    count: f32,
    unused: f32,
};

@group(1) @binding(0) var<storage, read_write> P: array<vec4<f32>>;
@group(1) @binding(1) var<uniform> S: Sim;

@compute @workgroup_size(64)
fn cs_sim(@builtin(global_invocation_id) id: vec3<u32>) {
    let p = id.x;
    if (p >= N_PART) { return; }
    let base = p * PART_H;
    let si = N_PART * PART_H + p;
    var st = P[si];
    var head = P[base].xyz;
    st.x = st.x + S.dt;
    if (st.x > st.y || dot(head, head) < 0.5) {
        let h = hash33(vec3<f32>(f32(p) * 1.37, fract(eng.clock.x * 0.01) * 711.0, f32(p) * 0.11 + 3.0));
        let z = h.x;
        let phi = h.y * PI;
        let rr = sqrt(max(1.0 - z * z, 0.0));
        head = vec3<f32>(rr * cos(phi), z, rr * sin(phi));
        st = vec4<f32>(0.0, 2.5 + (h.z * 0.5 + 0.5) * 4.0, 0.0, 0.0);
        for (var k = 0u; k < PART_H; k = k + 1u) {
            P[base + k] = vec4<f32>(head, 0.0);
        }
        P[si] = st;
        return;
    }
    if (S.shift > 0.5) {
        for (var k = PART_H - 1u; k >= 1u; k = k - 1u) {
            P[base + k] = P[base + k - 1u];
        }
    }
    // Midpoint step along the wind.
    let v1 = wind_vel(head, eng.clock.x);
    let mid = normalize(head + v1 * S.dt * 0.5 * PART_SPEED);
    let v2 = wind_vel(mid, eng.clock.x);
    head = normalize(head + v2 * S.dt * PART_SPEED);
    P[base] = vec4<f32>(head, length(v2));
    P[si] = st;
}
