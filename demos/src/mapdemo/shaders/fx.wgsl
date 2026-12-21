// Full-screen effects: volumetric clouds round the globe, the chrome
// logo, and the Mercator tunnel.

import package::common::{DEG, sphere_dir};
import package::engine::hash::hash21;
import package::engine::logo::logo_dots;
import package::engine::math::{PI, rsi, sat};
import package::engine::noise::gnoise;
import package::engine::view::eng;
import package::scene::{FOut, V, cloud_cov, full_tri, image_at, ray_dir, world_at};

@vertex
fn vs_full(@builtin(vertex_index) vi: u32) -> FOut {
    return full_tri(vi);
}

// ---------------------------------------------------------------- clouds

const CLOUD_R0: f32 = 1.004;
const CLOUD_R1: f32 = 1.022;

fn cloud_density(p: vec3<f32>, t: f32) -> f32 {
    let h = (length(p) - CLOUD_R0) / (CLOUD_R1 - CLOUD_R0);
    if (h <= 0.0 || h >= 1.0) { return 0.0; }
    let geo = normalize((V.rot * vec4<f32>(p, 0.0)).xyz);
    let cov = cloud_cov(geo, t, 4);
    if (cov < 0.02) { return 0.0; }
    let profile = smoothstep(0.0, 0.18, h) * (1.0 - smoothstep(0.35 + 0.5 * cov, 1.0, h));
    let detail = gnoise(geo * 95.0 + vec3<f32>(t * 0.05, 0.0, 0.0)) * 0.6 + gnoise(geo * 260.0) * 0.3;
    return sat(cov * profile * 1.9 - (detail * 0.5 + 0.5) * 0.75);
}

@fragment
fn fs_clouds(in: FOut) -> @location(0) vec4<f32> {
    let amt = V.fx2.w * V.env.x;
    if (amt <= 0.0) { discard; }
    let ro = eng.eye.xyz;
    let rd = ray_dir(in.ndc);
    let outer = rsi(ro, rd, CLOUD_R1);
    if (outer.x > outer.y || outer.y < 0.0) { discard; }
    var t0 = max(outer.x, 0.0);
    var t1 = outer.y;
    let ground = rsi(ro, rd, 1.0);
    if (ground.x < ground.y && ground.x > 0.0) { t1 = min(t1, ground.x); }
    let steps = 14;
    let ds = (t1 - t0) / f32(steps);
    let sun_w = normalize((transpose(V.rot) * vec4<f32>(eng.sun.xyz, 0.0)).xyz);
    let mu = dot(rd, sun_w);
    let g = 0.55;
    let hg = (1.0 - g * g) / pow(1.0 + g * g - 2.0 * g * mu, 1.5) / (4.0 * PI);
    let t = eng.clock.x;
    var tr = 1.0;
    var col = vec3<f32>(0.0);
    var s = t0 + ds * hash21(in.pos.xy);
    for (var i = 0; i < steps; i = i + 1) {
        let p = ro + rd * s;
        let d = cloud_density(p, t);
        if (d > 0.01) {
            let n = normalize(p);
            let sunh = dot(n, sun_w);
            // Light reaching it through the cloud above, towards the sun.
            var od = 0.0;
            for (var j = 1; j <= 2; j = j + 1) {
                let q = p + sun_w * (f32(j) * 0.0075);
                let hq = (length(q) - CLOUD_R0) / (CLOUD_R1 - CLOUD_R0);
                let geo = normalize((V.rot * vec4<f32>(q, 0.0)).xyz);
                od = od + cloud_cov(geo, t, 2) * sat(1.0 - hq) * 0.0075;
            }
            let tl = exp(-od * 900.0);
            let day = smoothstep(-0.12, 0.12, sunh);
            let tint = mix(vec3<f32>(1.0, 0.42, 0.18), vec3<f32>(1.0, 0.97, 0.93), smoothstep(-0.02, 0.3, sunh));
            let lum = tint * day * tl * (0.55 + 4.0 * hg) * 1.25 + vec3<f32>(0.035, 0.05, 0.09) * (0.25 + 0.75 * day);
            let a = 1.0 - exp(-d * ds * 1500.0);
            col = col + tr * a * lum;
            tr = tr * (1.0 - a);
            if (tr < 0.03) { break; }
        }
        s = s + ds;
    }
    return vec4<f32>(col * amt, (1.0 - tr) * amt);
}

// ---------------------------------------------------------------- logo

fn logo_sdf(q: vec3<f32>) -> f32 { return logo_dots(q, vec3<f32>(0.4, 0.4, 0.5), 0.16); }

fn env(ro: vec3<f32>, r: vec3<f32>) -> vec3<f32> {
    let hit = rsi(ro, r, 1.0);
    if (hit.x < hit.y && hit.x > 0.0) {
        let p = ro + r * hit.x;
        let geo = normalize((V.rot * vec4<f32>(p, 0.0)).xyz);
        let sun_w = normalize((transpose(V.rot) * vec4<f32>(eng.sun.xyz, 0.0)).xyz);
        let day = 0.15 + 0.85 * sat(dot(normalize(p), sun_w) + 0.2);
        return image_at(geo).rgb * day * 1.4 + vec3<f32>(0.05, 0.1, 0.25);
    }
    // A studio sky for chrome: a hot horizon, deep blue above, a dark
    // floor with a glowing grid, and two light strips.
    let horizon = vec3<f32>(1.6, 0.75, 0.3);
    let zenith = vec3<f32>(0.06, 0.16, 0.5);
    var sky = mix(horizon, zenith, smoothstep(0.0, 0.55, r.y));
    if (r.y < 0.0) {
        let fl = r.xz / max(-r.y, 0.05);
        let gp = abs(fract(fl * 1.5) - 0.5);
        let grid = 1.0 - smoothstep(0.0, 0.06, min(gp.x, gp.y));
        sky = mix(horizon * 0.6, vec3<f32>(0.01, 0.01, 0.03), smoothstep(0.0, 0.25, -r.y)) + vec3<f32>(0.2, 0.6, 1.4) * grid * exp(r.y * 4.0);
    }
    let strips = smoothstep(0.04, 0.0, abs(r.y - 0.42)) * 4.0 + smoothstep(0.03, 0.0, abs(r.x - 0.6)) * smoothstep(-0.2, 0.3, r.y) * 2.0;
    return sky + vec3<f32>(1.0, 0.97, 0.92) * strips;
}

@fragment
fn fs_logo(in: FOut) -> @location(0) vec4<f32> {
    let amt = V.fx2.z;
    if (amt <= 0.0) { discard; }
    let ro = eng.eye.xyz;
    let rd = ray_dir(in.ndc);
    // The logo hangs 1.6 units in front of the camera, swaying.
    let fwd = normalize(-ro);
    let right = normalize(cross(fwd, vec3<f32>(0.0, 1.0, 0.0)));
    let up = cross(right, fwd);
    let t = eng.clock.x;
    let yaw = sin(t * 0.55) * 0.35;
    let pitch = sin(t * 0.4) * 0.12;
    let r1 = right * cos(yaw) + fwd * sin(yaw);
    let f1 = fwd * cos(yaw) - right * sin(yaw);
    let u1 = up * cos(pitch) - f1 * sin(pitch);
    let f2 = f1 * cos(pitch) + up * sin(pitch);
    let scale = 0.03;
    let center = ro + fwd * 1.6;
    // Into logo space: x right, y up, z towards the camera.
    let to_l = mat3x3<f32>(vec3<f32>(r1.x, u1.x, -f2.x), vec3<f32>(r1.y, u1.y, -f2.y), vec3<f32>(r1.z, u1.z, -f2.z));
    let o = to_l * (ro - center) / scale;
    let d = to_l * rd;
    // Bounding box: skip rays that miss it.
    let bmin = vec3<f32>(-24.5, -4.5, -42.0);
    let bmax = vec3<f32>(24.5, 4.5, 1.0);
    let inv = 1.0 / d;
    let ta = (bmin - o) * inv;
    let tb = (bmax - o) * inv;
    let tn = max(max(min(ta.x, tb.x), min(ta.y, tb.y)), min(ta.z, tb.z));
    let tf = min(min(max(ta.x, tb.x), max(ta.y, tb.y)), max(ta.z, tb.z));
    if (tn > tf || tf < 0.0) { discard; }
    var s = max(tn, 0.0);
    var hit = false;
    for (var i = 0; i < 90; i = i + 1) {
        let h = logo_sdf(o + d * s);
        if (h < 0.002) { hit = true; break; }
        s = s + h * 0.9;
        if (s > tf) { break; }
    }
    if (!hit) { discard; }
    let q = o + d * s;
    let e = 0.004;
    let nl = normalize(vec3<f32>(
        logo_sdf(q + vec3<f32>(e, 0.0, 0.0)) - logo_sdf(q - vec3<f32>(e, 0.0, 0.0)),
        logo_sdf(q + vec3<f32>(0.0, e, 0.0)) - logo_sdf(q - vec3<f32>(0.0, e, 0.0)),
        logo_sdf(q + vec3<f32>(0.0, 0.0, e)) - logo_sdf(q - vec3<f32>(0.0, 0.0, e))));
    let n = normalize(r1 * nl.x + u1 * nl.y - f2 * nl.z);
    let wp = center + (r1 * q.x + u1 * q.y - f2 * q.z) * scale;
    let refl = reflect(rd, n);
    let fres = 0.55 + 0.45 * pow(1.0 - sat(dot(n, -rd)), 4.0);
    var c = env(wp, refl) * fres * vec3<f32>(1.0, 0.98, 1.02);
    let sun_w = normalize((transpose(V.rot) * vec4<f32>(eng.sun.xyz, 0.0)).xyz);
    c = c + vec3<f32>(1.0, 0.95, 0.85) * pow(sat(dot(refl, sun_w)), 60.0) * 6.0;
    c = c + vec3<f32>(0.2, 0.8, 1.4) * pow(1.0 - sat(dot(n, -rd)), 3.0) * (0.6 + V.env.z);
    return vec4<f32>(c * amt, amt);
}

// ---------------------------------------------------------------- tunnel
// Log-polar meets Mercator: depth down the tunnel is log(radius), which is
// Mercator's y, so the Earth wraps the walls conformally and repeats
// forever as you fly in.

@fragment
fn fs_tunnel(in: FOut) -> @location(0) vec4<f32> {
    let rd = ray_dir(in.ndc);
    let q = rd.xy / max(-rd.z, 1e-3);
    let r = max(length(q), 1e-4);
    let t = eng.clock.x;
    let a = atan2(q.y, q.x);
    let depth = -log(r) * 1.1 + t * 0.9;
    let tile = floor(depth / 6.0);
    let y = (fract(depth / 6.0) * 6.0) - 3.0;
    let lat = atan(sinh(y));
    let lon = a + t * 0.2 + depth * 0.25;
    let g = sphere_dir(lat, lon);
    let img = image_at(g);
    let w = world_at(g);
    // Alternate day and night, tile by tile.
    let night = step(0.5, fract(tile * 0.5));
    var col = mix(img.rgb * 1.2, vec3<f32>(1.0, 0.62, 0.26) * img.a * 2.5 + vec3<f32>(0.0, 0.004, 0.012), night);
    if (w.r < 0.0 && night < 0.5) {
        col = mix(col, vec3<f32>(0.02, 0.1, 0.3), 0.4);
    }
    // Graticule, every 15 degrees.
    let gl = fract(vec2<f32>(lat, lon) / (15.0 * DEG) + 0.5) - 0.5;
    let fw = fwidth(vec2<f32>(lat, a)) / (15.0 * DEG);
    let line_ = max(1.0 - smoothstep(0.0, 1.5 * fw.x, abs(gl.x)), 1.0 - smoothstep(0.0, 1.5 * fw.y, abs(gl.y)));
    col = mix(col, vec3<f32>(0.3, 0.9, 1.3), line_ * 0.6);
    // Rings where one Earth hands over to the next.
    let seam = exp(-abs(y + 3.0) * 6.0) + exp(-abs(y - 3.0) * 6.0);
    col = col + vec3<f32>(0.3, 0.8, 1.6) * seam * (1.0 + V.env.z * 2.0);
    // Dark far away, a light at the end.
    col = col * smoothstep(0.0, 0.35, r) + vec3<f32>(1.0, 0.95, 0.9) * exp(-r * 25.0) * (0.6 + V.env.z);
    return vec4<f32>(col, 1.0);
}
