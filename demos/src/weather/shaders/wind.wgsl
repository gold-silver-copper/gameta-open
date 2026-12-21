// The winds as particles: a compute pass carries each one along the GFS
// wind of the moment (the jet at 250 hPa or the surface at 10 m), sped up
// W.part.y times, and respawns it where it dies; each draws as a short
// streamline traced back through the field, coloured by speed.

import package::engine::math::{PI, sat};
import package::engine::hash::hash13;
import package::engine::view::eng;
import package::wx::{W, wind_at};

import package::windc::{Particle, step_on};

@group(2) @binding(0) var<storage, read_write> parts: array<Particle>;

fn respawn(i: u32, t: f32) -> vec4<f32> {
    let a = hash13(vec3<f32>(f32(i), t, 1.7));
    let b = hash13(vec3<f32>(f32(i), t, 9.1));
    let c = hash13(vec3<f32>(f32(i), t, 4.3));
    // Evenly over the sphere.
    return vec4<f32>(asin(a * 2.0 - 1.0), (b * 2.0 - 1.0) * PI, 0.0, 1.5 + c * 2.5);
}

@compute @workgroup_size(64)
fn cs_wind(@builtin(global_invocation_id) id: vec3<u32>) {
    let i = id.x;
    if (i >= arrayLength(&parts)) { return; }
    var q = parts[i].p;
    let dt = W.part.x;
    q = vec4<f32>(step_on(q.xy, dt * W.part.y), q.z + dt, q.w);
    let w = wind_at(q.xy);
    // Calm air thins out: slow particles die young.
    let slow = 1.0 - sat(length(w) / select(25.0, 5.0, W.wind.w > 0.5));
    if (q.z > q.w * (1.0 - 0.6 * slow)) {
        q = respawn(i, eng.clock.x);
    }
    parts[i].p = q;
}

