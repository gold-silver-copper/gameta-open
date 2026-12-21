// Player-height perspective. The overhead tile bounds and sight mask have
// no meaning here: visibility comes directly from the eye's first hit.
import package::shaders::bricks::data::{F_TOP, Pass, Seen, W_NONE, Who, view, tile_lights, tile_sun_roof};
import package::shaders::bricks::walk::{clipped_ray};
import package::shaders::bricks::pixel::{daylight, picture};
import package::shaders::bricks::shade::{light_of};
import package::shaders::bricks::smoke::{transmit};

fn first_pixel(pixel: vec2<u32>) -> vec3<f32> {
    let size = vec2<f32>(f32(view.size_x), f32(view.size_y));
    let uv = (2.0 * vec2<f32>(pixel) + 1.0 - size) * (view.half_tan / size.y);
    let forward = vec3<f32>(view.dir_x, view.dir_y, view.dir_z);
    let right = normalize(vec3<f32>(forward.y, -forward.x, 0.0));
    let dir = normalize(forward + uv.x * right - uv.y * cross(right, forward));
    let eye = vec3<f32>(view.eye_x, view.eye_y, view.hv);
    let horizon = vec3<f32>(0.73, 0.79, 0.83);
    let sky = mix(horizon, vec3<f32>(0.25, 0.46, 0.68), sqrt(max(dir.z, 0.0)));
    let floor_t = eye.z / max(-dir.z, 0.00001);
    let far_t = view.far_m * view.d;
    let end = min(far_t, floor_t);
    let hit = clipped_ray(eye, dir, end, Pass(false, false, 0u, 0u, false, false), 0.30 * view.d);
    let ground = vec2<i32>(floor(eye.xy + dir.xy * end));
    var s = Seen(ground.x, ground.y, -1, F_TOP, Who(W_NONE, 0u), 0.0);
    var depth = end;
    var rgb = sky;
    if hit.k >= 0 || floor_t < far_t {
        if hit.k >= 0 {
            s = Seen(hit.x, hit.y, hit.k, hit.face, hit.who, f32(hit.k) + 0.5);
            depth = length(vec3<f32>(f32(hit.x), f32(hit.y), f32(hit.k)) + 0.5 - eye);
        }
        tile_lights = 0xffffffffu;
        tile_sun_roof = 255u;
        rgb = picture(s, light_of(s)).rgb;
        let distance_m = depth / view.d;
        let fog = max(smoothstep(0.72, 1.0, depth / far_t), 1.0 - exp(-view.haze * distance_m));
        rgb = mix(rgb, horizon, fog);
    }
    if view.n_clouds > 0u {
        rgb = mix(vec3<f32>(0.43), rgb, transmit(eye / view.d, (eye + dir * depth) / view.d));
    }
    return daylight(rgb);
}
