// The ocean from orbit: NOAA's sea-surface temperature over the real
// bathymetry's relief, the land dark, and the two dive sites marked.
// The globe has radius 1, north up (+y); longitude 0 faces +z.
// a: temperature reveal, relief, unused x2
// c, d: a dive site (lat, lon in degrees), its marker's strength

import package::engine::math::{PI, TAU, sat, rsi};
import package::engine::hash::hash13;
import package::engine::view::eng;
import package::base::{P, FOut, SceneOut, full, world_tex, sst_tex, wrap, ray_dir, depth_of, scene_out};

@vertex
fn vs_full(@builtin(vertex_index) vi: u32) -> FOut {
    return full(vi);
}

fn geo_dir(lat: f32, lon: f32) -> vec3<f32> {
    let c = cos(lat);
    return vec3<f32>(c * sin(lon), sin(lat), c * cos(lon));
}

// Elevation (km) from the Web Mercator world mosaic.
fn world_km(lat: f32, lon: f32) -> f32 {
    let l = clamp(lat, -1.4844, 1.4844);
    let y = (1.0 - log(tan(PI * 0.25 + l * 0.5)) / PI) * 0.5;
    return textureSampleLevel(world_tex, wrap, vec2<f32>(lon / TAU + 0.5, y), 0.0).r;
}

fn sst_at(lat: f32, lon: f32) -> f32 {
    return textureSampleLevel(sst_tex, wrap, vec2<f32>(lon / TAU + 0.5, lat / PI + 0.5), 0.0).r;
}

// A thermal colour map from -2 C (deep violet) to 32 C (hot red-white).
fn thermal(c: f32) -> vec3<f32> {
    let x = sat((c + 2.0) / 34.0);
    let a = vec3<f32>(0.10, 0.02, 0.35);
    let b = vec3<f32>(0.02, 0.35, 0.95);
    let cc = vec3<f32>(0.05, 0.85, 0.70);
    let d = vec3<f32>(0.95, 0.85, 0.15);
    let e = vec3<f32>(1.00, 0.25, 0.05);
    if (x < 0.25) { return mix(a, b, x / 0.25); }
    if (x < 0.5) { return mix(b, cc, (x - 0.25) / 0.25); }
    if (x < 0.75) { return mix(cc, d, (x - 0.5) / 0.25); }
    return mix(d, e, (x - 0.75) / 0.25);
}

fn stars(rd: vec3<f32>) -> vec3<f32> {
    let p = rd * 300.0;
    let i = floor(p);
    let h = hash13(i);
    let f = fract(p) - 0.5;
    let s = smoothstep(0.12, 0.0, length(f)) * step(0.985, h);
    return vec3<f32>(0.8, 0.9, 1.0) * s * (h - 0.985) * 120.0;
}

fn marker(g: vec3<f32>, site: vec4<f32>) -> vec3<f32> {
    if (site.z <= 0.0) { return vec3<f32>(0.0); }
    let s = geo_dir(site.x * PI / 180.0, site.y * PI / 180.0);
    let d = acos(clamp(dot(g, s), -1.0, 1.0));
    let t = eng.clock.x;
    let ring = exp(-pow((d - fract(t * 0.7) * 0.12) * 120.0, 2.0)) * (1.0 - fract(t * 0.7));
    let dotc = smoothstep(0.012, 0.006, d);
    return vec3<f32>(1.6, 1.0, 0.35) * (ring * 2.0 + dotc * 3.0) * site.z;
}

@fragment
fn fs_globe(in: FOut) -> SceneOut {
    let ro = eng.eye.xyz;
    let rd = ray_dir(in.ndc);
    let sun = normalize(eng.sun.xyz);
    let hit = rsi(ro, rd, 1.0);
    let atmo = rsi(ro, rd, 1.025);
    var c = stars(rd) * 0.6;
    var depth = eng.lens.w;
    if (hit.x < hit.y && hit.x > 0.0) {
        let p = ro + rd * hit.x;
        let g = normalize(p);
        let lat = asin(clamp(g.y, -1.0, 1.0));
        let lon = atan2(g.x, g.z);
        let km = world_km(lat, lon);
        // Relief: the slope of the seafloor and land, lit from the north-west.
        let e = 0.004;
        let kx = world_km(lat, lon + e / max(cos(lat), 0.2)) - km;
        let ky = world_km(lat + e, lon) - km;
        let shade = sat(0.65 + (-kx * 0.6 + ky * 0.8) * 2.2 * P.a.y);
        let light = 0.35 + 0.75 * sat(dot(g, sun) + 0.25);
        let sst = sst_at(lat, lon);
        if (km > 0.0 || sst < -4.0) {
            // Land: dark, by height.
            c = mix(vec3<f32>(0.09, 0.085, 0.075), vec3<f32>(0.3, 0.27, 0.22), sat(km / 3.0)) * shade * light;
        } else {
            // The ocean: depth as darkness, temperature as colour.
            let deep = sat(-km / 6.0);
            let bathy = mix(vec3<f32>(0.10, 0.25, 0.40), vec3<f32>(0.01, 0.03, 0.09), sqrt(deep));
            let temp = thermal(sst) * (0.55 + 0.45 * (1.0 - deep));
            c = mix(bathy, temp, P.a.x) * shade * light;
            // Glint.
            let refl = reflect(rd, g);
            c = c + vec3<f32>(1.0, 0.9, 0.8) * pow(sat(dot(refl, sun)), 120.0) * 0.6;
        }
        c = c + marker(g, P.c) + marker(g, P.d);
        // Limb haze.
        let limb = pow(1.0 - sat(dot(g, -rd)), 3.0);
        c = mix(c, vec3<f32>(0.25, 0.5, 1.0) * light, limb * 0.6);
        depth = depth_of(p);
    }
    // The thin blue atmosphere round the edge.
    if (atmo.x < atmo.y && atmo.y > 0.0) {
        let mid = ro + rd * max(0.5 * (atmo.x + atmo.y), 0.0);
        let h = sat((length(mid) - 1.0) / 0.025);
        var glow = (1.0 - h) * 0.6;
        if (hit.x < hit.y && hit.x > 0.0) { glow = glow * 0.25; }
        c = c + vec3<f32>(0.25, 0.55, 1.2) * glow * (0.3 + 0.7 * sat(dot(normalize(mid), sun) + 0.3));
    }
    return scene_out(c, depth);
}
