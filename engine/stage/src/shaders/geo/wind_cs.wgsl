// The wind particles' step (geo::wind): along the wind, and respawned
// where they die.

import package::engine::math::{PI, sat};
import package::engine::hash::hash13;
import package::engine::geo::GEO;
import package::geo::wind::{Particle, W, step_on, wind_at};

fn respawn(i: u32, t: f32) -> vec4<f32> {
    let a = hash13(vec3<f32>(f32(i), t, 1.7));
    let b = hash13(vec3<f32>(f32(i), t, 9.1));
    let c = hash13(vec3<f32>(f32(i), t, 4.3));
    return vec4<f32>(asin(a * 2.0 - 1.0), (b * 2.0 - 1.0) * PI, 0.0, 1.5 + c * 2.5);
}

@group(2) @binding(3) var<storage, read_write> parts: array<Particle>;

@compute @workgroup_size(64)
fn cs_wind(@builtin(global_invocation_id) id: vec3<u32>) {
    let i = id.x;
    if (i >= u32(W.p.x) || i >= arrayLength(&parts)) { return; }
    var q = parts[i].p;
    let dt = W.look.w;
    q = vec4<f32>(step_on(q.xy, dt * W.look.z), q.z + dt, q.w);
    let w = wind_at(q.xy);
    let slow = 1.0 - sat(length(w) / (W.p.y * 0.3));
    if (q.z > q.w * (1.0 - 0.6 * slow)) {
        q = respawn(i, GEO.time.x + f32(i) * 1e-3);
    }
    parts[i].p = q;
}
