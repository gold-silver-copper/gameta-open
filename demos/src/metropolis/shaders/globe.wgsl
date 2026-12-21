// What METROPOLIS adds to the engine's Earth (`engine::layers::Globe`,
// Blue Marble by day, the city lights by night, the terminator where the
// Sun really is): the stars behind it, and on it the great-circle route of
// the flight and the four cities marked.

import package::engine::math::rsi;
import package::engine::hash::hash13;
import package::engine::view::eng;
import package::common::{V, FOut, fullscreen, fbm2, ray_dir};
import package::sky::expose;

fn gdir(lat: f32, lon: f32) -> vec3<f32> {
    let c = cos(lat);
    return vec3<f32>(c * sin(lon), sin(lat), c * cos(lon));
}

fn space_stars(rd: vec3<f32>) -> vec3<f32> {
    let q = rd * 300.0;
    let i = floor(q);
    let r = hash13(i);
    let f = fract(q) - 0.5;
    let s = step(0.992, r) * smoothstep(0.3, 0.0, length(f)) * (0.3 + 2.0 * hash13(i + 3.0));
    let band = exp(-pow(dot(rd, normalize(vec3<f32>(0.3, 0.9, 0.2))) * 3.0, 2.0)) * 0.012;
    return vec3<f32>(0.85, 0.9, 1.1) * s + vec3<f32>(0.5, 0.45, 0.6) * band * fbm2(rd.xy * 9.0 + rd.z * 3.0, 3);
}

@vertex
fn vs_globe(@builtin(vertex_index) vi: u32) -> FOut {
    return fullscreen(vi);
}

// Under the Earth: the stars.
@fragment
fn fs_stars(in: FOut) -> @location(0) vec4<f32> {
    return expose(space_stars(ray_dir(in.ndc)));
}

// Over it (added): the route, drawn as far as the flight has come, and
// the cities.
@fragment
fn fs_route(in: FOut) -> @location(0) vec4<f32> {
    let rd = ray_dir(in.ndc);
    let ro = eng.eye.xyz;
    let hit = rsi(ro, rd, 1.0);
    if (!(hit.x < hit.y && hit.x > 0.0)) { discard; }
    let p = normalize(ro + rd * hit.x);
    let t = eng.clock.x;
    var add = vec3<f32>(0.0);
    let a = gdir(V.arc.x, V.arc.y);
    let b = gdir(V.arc.z, V.arc.w);
    let total = acos(clamp(dot(a, b), -1.0, 1.0));
    if (total > 0.001 && V.globe.x > 0.0) {
        let nrm = normalize(cross(a, b));
        let off = asin(clamp(dot(p, nrm), -1.0, 1.0));
        let inplane = normalize(p - nrm * dot(p, nrm));
        let along = atan2(dot(cross(a, inplane), nrm), dot(a, inplane));
        let shown = total * V.globe.x;
        let on = step(0.0, along) * step(along, shown);
        let w = 0.0035;
        let line_ = exp(-pow(off / w, 2.0)) * on;
        let head = exp(-(pow(off, 2.0) + pow(along - shown, 2.0)) / (w * w * 6.0));
        let dash = 0.6 + 0.4 * step(0.5, fract(along * 90.0 - t * 3.0));
        add = add + vec3<f32>(1.0, 0.75, 0.3) * line_ * dash * 3.0 + vec3<f32>(1.5, 1.3, 1.0) * head * 12.0;
    }
    if (V.globe.w > 0.0) {
        var cities = array<vec2<f32>, 4>(
            vec2<f32>(35.690, 139.700), vec2<f32>(48.864, 2.2975),
            vec2<f32>(40.756, -73.985), vec2<f32>(25.1965, 55.274));
        for (var i = 0; i < 4; i = i + 1) {
            let c = cities[i] * 0.01745329;
            let q = gdir(c.x, c.y);
            let d = acos(clamp(dot(p, q), -1.0, 1.0));
            let ring = exp(-pow((d - 0.012 - 0.01 * fract(t * 0.8)) / 0.002, 2.0)) * (1.0 - fract(t * 0.8));
            let dot_ = exp(-pow(d / 0.004, 2.0));
            add = add + vec3<f32>(0.4, 1.0, 1.6) * (dot_ * 5.0 + ring * 2.0) * V.globe.w;
        }
    }
    return vec4<f32>(expose(add).rgb, 0.0);
}
