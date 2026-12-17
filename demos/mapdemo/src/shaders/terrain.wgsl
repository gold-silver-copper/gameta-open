// A raymarched flight over the baked elevation around `terr.xy`
// (lat, lon), with draped contours, a graticule and a LIDAR scan.
// One world unit is 10 km on the ground; the engine's camera is in metres.

import package::common::{DEG, lin3, ridged, sphere_dir};
import package::engine::math::{PI, TAU, sat};
import package::engine::noise::gnoise;
import package::engine::view::eng;
import package::map::aa;
import package::scene::{FOut, G, V, detail_tex, drape, full_tri, image_at, lin, ov, ray_dir, world_uv};

const UNIT_KM: f32 = 10.0;

@vertex
fn vs_full(@builtin(vertex_index) vi: u32) -> FOut {
    return full_tri(vi);
}

fn terr_latlon(xz: vec2<f32>) -> vec2<f32> {
    let flat = V.terr.x;
    let flon = V.terr.y;
    let lat = flat - xz.y * UNIT_KM / 6371.0;
    let lon = flon + xz.x * UNIT_KM / (6371.0 * max(cos(flat), 0.1));
    return vec2<f32>(lat, lon);
}

// The zoom-8 patch where it covers, else the world grid.
fn terr_km(xz: vec2<f32>) -> f32 {
    let ll = terr_latlon(xz);
    let d = G.detail;
    let duv = vec2<f32>((ll.y - d.z) / (d.w - d.z), (d.y - ll.x) / (d.y - d.x));
    if (all(duv > vec2<f32>(0.0)) && all(duv < vec2<f32>(1.0))) {
        return textureSampleLevel(detail_tex, lin, duv, 0.0).r;
    }
    let uv = vec2<f32>(ll.y / TAU + 0.5, 0.5 - ll.x / PI);
    return world_uv(uv).r;
}

fn terr_h(xz: vec2<f32>) -> f32 {
    let km = terr_km(xz);
    let land = max(km, 0.0);
    let rough = smoothstep(0.3, 2.0, land);
    let detail = (ridged(vec3<f32>(xz * 3.0, 1.0), 3) - 0.4) * 0.04 * rough;
    return max(land * V.terr.z / UNIT_KM + detail, 0.0);
}

fn terr_h_cheap(xz: vec2<f32>) -> f32 {
    return max(max(terr_km(xz), 0.0) * V.terr.z / UNIT_KM, 0.0);
}

fn sky(rd: vec3<f32>, sun: vec3<f32>) -> vec3<f32> {
    let h = sat(rd.y);
    var c = mix(vec3<f32>(0.32, 0.38, 0.48), vec3<f32>(0.04, 0.12, 0.32), pow(h, 0.5));
    let s = sat(dot(rd, sun));
    c = c + vec3<f32>(1.0, 0.7, 0.4) * (pow(s, 8.0) * 0.15 + pow(s, 600.0) * 4.0);
    return c;
}

@fragment
fn fs_terrain(in: FOut) -> @location(0) vec4<f32> {
    let ro = eng.eye.xyz / (UNIT_KM * 1000.0);
    let rd = ray_dir(in.ndc);
    let ndc_w = length(fwidth(in.ndc));
    let sun = normalize(vec3<f32>(-0.5, 0.35, -0.6));
    let t_now = eng.clock.x;
    var t = 0.05;
    var hit = false;
    var water = false;
    let tmax = 260.0;
    // Water plane.
    var tw = 1e9;
    if (rd.y < 0.0) { tw = -ro.y / rd.y; }
    // March against a cheap upper bound (texture height plus the most the
    // detail noise can add); only near it pay for the detailed height.
    for (var i = 0; i < 180; i = i + 1) {
        let p = ro + rd * t;
        let hb = terr_h_cheap(p.xz) + 0.03;
        var dh = p.y - hb;
        if (dh < 0.05) {
            dh = p.y - terr_h(p.xz);
            if (dh < 0.002 * t) { hit = true; break; }
        }
        if (t > tmax || t > tw) { break; }
        t = t + max(dh * 0.5, 0.004 * t + 0.01);
    }
    if (hit) {
        // Refine.
        var lo = t * 0.9;
        var hi = t;
        for (var j = 0; j < 6; j = j + 1) {
            let m = 0.5 * (lo + hi);
            let p = ro + rd * m;
            if (p.y - terr_h(p.xz) < 0.0) { hi = m; } else { lo = m; }
        }
        t = hi;
    }
    if (!hit && tw < tmax) {
        hit = true;
        water = true;
        t = tw;
    }
    var col = sky(rd, sun);
    if (hit) {
        let p = ro + rd * t;
        let e = 0.04 + t * 0.0015;
        var n = vec3<f32>(0.0, 1.0, 0.0);
        if (!water) {
            let hx = terr_h(p.xz + vec2<f32>(e, 0.0)) - terr_h(p.xz - vec2<f32>(e, 0.0));
            let hz = terr_h(p.xz + vec2<f32>(0.0, e)) - terr_h(p.xz - vec2<f32>(0.0, e));
            n = normalize(vec3<f32>(-hx, 2.0 * e, -hz));
        }
        let km = terr_km(p.xz);
        let elev_km = max(p.y * UNIT_KM / max(V.terr.z, 0.01), 0.0);
        let ll = terr_latlon(p.xz);
        var base: vec3<f32>;
        if (water) {
            let depth = sat(-km / 3.0);
            base = mix(vec3<f32>(0.05, 0.3, 0.38), vec3<f32>(0.01, 0.06, 0.16), depth);
        } else {
            // Drape the Blue Marble; snow on the high, gentle slopes.
            let slope = 1.0 - n.y;
            let d = G.detail;
            let duv = vec2<f32>((ll.y - d.z) / (d.w - d.z), (d.y - ll.x) / (d.y - d.x));
            if (all(duv > vec2<f32>(0.0)) && all(duv < vec2<f32>(1.0))) {
                base = textureSampleLevel(drape, lin, duv, 0.0).rgb * 1.15;
            } else {
                base = image_at(sphere_dir(ll.x, ll.y)).rgb * 1.1;
            }
            base = mix(base, lin3(vec3<f32>(0.45, 0.40, 0.36)), smoothstep(0.35, 0.7, slope) * 0.5);
            let snow = smoothstep(5.3, 6.2, elev_km + gnoise(vec3<f32>(p.xz * 2.0, 0.0)) * 0.4) * (1.0 - smoothstep(0.45, 0.75, slope));
            base = mix(base, vec3<f32>(0.9, 0.92, 0.96), snow);
        }
        let dif = sat(dot(n, sun));
        let sh = 0.25 + 0.85 * dif;
        col = base * sh * vec3<f32>(1.0, 0.95, 0.88) + base * vec3<f32>(0.10, 0.14, 0.2);
        if (water) {
            let r = reflect(rd, vec3<f32>(0.0, 1.0, 0.0));
            let fres = 0.04 + 0.96 * pow(1.0 - sat(-rd.y), 5.0);
            let wave = gnoise(vec3<f32>(p.xz * 2.0, t_now * 0.5)) * 0.05;
            col = mix(col, sky(normalize(r + vec3<f32>(wave, 0.0, wave)), sun), fres);
        }
        // Pixel footprint for line widths.
        let pix = t * ndc_w * 0.45;
        let grad_y = max(sqrt(max(1.0 - n.y * n.y, 0.0)) / max(n.y, 0.08), 0.02);
        // Contours every 200 m, index every 1000 m.
        if (!water) {
            let zm = elev_km * 1000.0;
            let per_px = grad_y * pix * UNIT_KM * 1000.0 / max(V.terr.z, 0.01) + 1e-3;
            let c1 = abs(fract(zm / 200.0 + 0.5) - 0.5) * 200.0 / per_px;
            let c5 = abs(fract(zm / 1000.0 + 0.5) - 0.5) * 1000.0 / per_px;
            let cl = max(aa(c1, 0.4) * 0.25, aa(c5, 0.8) * 0.7);
            col = mix(col, lin3(vec3<f32>(0.35, 0.18, 0.06)), cl * V.misc.w);
        }
        // Graticule every degree.
        let deg = ll / DEG;
        let per_deg = pix * UNIT_KM / 111.0;
        let gl = min(abs(fract(deg.x + 0.5) - 0.5) / per_deg, abs(fract(deg.y + 0.5) - 0.5) / (per_deg / max(cos(ll.x), 0.1)));
        col = mix(col, vec3<f32>(1.0, 0.9, 0.6), aa(gl, 0.7) * 0.6 * ov(0u));
        // LIDAR sweep: a bright line across the ground plus a point cloud behind it.
        let lid = V.terr.w;
        if (lid > 0.0) {
            let scan_z = ro.z - 30.0 + fract(t_now * 0.12) * 60.0;
            let dz = (p.z - scan_z);
            let band = exp(-abs(dz) * 6.0);
            let cell = fract(p.xz * 6.0);
            let pts = step(length(cell - 0.5), 0.12) * step(0.0, -dz) * exp(dz * 0.08);
            col = mix(col, col * 0.4, lid * 0.5);
            col = col + vec3<f32>(0.2, 1.0, 0.9) * (band * 3.0 + pts * 0.6) * lid;
        }
        // Fog.
        let fog = 1.0 - exp(-t * 0.006);
        col = mix(col, sky(normalize(vec3<f32>(rd.x, 0.02, rd.z)), sun), fog);
    }
    return vec4<f32>(col, 1.0);
}
