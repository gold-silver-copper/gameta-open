// The map: one 0.5-degree mesh in the aspect frame, morphed between two
// projections in the vertex shader, shaded per pixel from the baked world
// texture, with procedural GIS overlays; and the unfolding polyhedron,
// shaded the same way.

import package::common::{DEG, HALF_PI, N_CITIES, P_CYLINDER, P_GLOBE, dir_lat, dir_lon, hue, lin3, magma, proj_up, proj_valid, project, sphere_dir, turbo, viridis, wind_psi};
import package::engine::hash::hash11;
import package::engine::math::{PI, TAU, sat};
import package::engine::noise::{fbm, gnoise};
import package::engine::view::eng;
import package::scene::{G, POLY, S_ANTIQUE, S_HOLO, S_VECTOR, V, atmosphere, cloud_cov, country_at, country_colour, country_value, geo_uv, hires, image_at, ov, population, world_at, world_tex, world_uv};

const NX: u32 = 720u;
const NY: u32 = 360u;

struct MOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) adir: vec3<f32>,     // aspect-frame direction
    @location(1) wpos: vec3<f32>,
    @location(2) up: vec3<f32>,
    @location(3) cpos: vec3<f32>,
    @location(4) bary: vec3<f32>,     // polyhedron face edges (1 = none)
};

fn place(i: i32, p: vec3<f32>) -> vec3<f32> {
    if (i == P_GLOBE || i == P_CYLINDER) { return p; }
    return vec3<f32>(p.xy * V.proj.w + V.pan.xy, p.z);
}

fn spike_height(g: vec3<f32>) -> f32 {
    var s = 0.0;
    let n = u32(G.counts.x);
    for (var i = 0u; i < N_CITIES; i = i + 1u) {
        if (i >= n) { break; }
        let c = G.cities[i];
        let d = length(g - c.xyz);
        s = s + c.w * exp(-d * d * 4000.0);
    }
    return s;
}

@vertex
fn vs_map(@builtin(vertex_index) vi: u32) -> MOut {
    let div = max(u32(V.misc.w), 1u);
    let nx = NX / div;
    let ny = NY / div;
    let quad = vi / 6u;
    let corner = vi % 6u;
    let gx = quad % nx;
    let gy = quad / nx;
    let cx = f32((22u >> corner) & 1u);
    let cy = f32((52u >> corner) & 1u);
    let lon = -PI + (f32(gx) + cx) * TAU / f32(nx);
    let lat = -HALF_PI + (f32(gy) + cy) * PI / f32(ny);
    let clon = -PI + (f32(gx) + 0.5) * TAU / f32(nx);
    let clat = -HALF_PI + (f32(gy) + 0.5) * PI / f32(ny);
    let ia = i32(V.proj.x);
    let ib = i32(V.proj.y);
    let m = V.proj.z;
    let pa = place(ia, project(ia, lat, lon, clat, clon));
    let pb = place(ib, project(ib, lat, lon, clat, clon));
    var pos = mix(pa, pb, m);
    let up = normalize(mix(proj_up(ia, pa), proj_up(ib, pb), m) + vec3<f32>(0.0, 0.0, 1e-4));
    let g = normalize((V.rot * vec4<f32>(sphere_dir(lat, lon), 0.0)).xyz);
    var disp = 0.0;
    if (V.pan.z > 0.0) {
        let w = world_at(g);
        disp = disp + select(w.r * 0.25, w.r, w.r > 0.0) * V.pan.z;
    }
    if (V.pan.w > 0.0) {
        let id = country_at(g);
        if (id > 0u) { disp = disp + (0.15 + max(country_value(id), 0.0)) * V.pan.w; }
    }
    if (V.style.w > 0.0) {
        disp = disp + spike_height(g) * V.style.w;
    }
    pos = pos + up * disp;
    var o: MOut;
    o.clip = eng.view_proj * vec4<f32>(pos, 1.0);
    o.adir = sphere_dir(lat, lon);
    o.bary = vec3<f32>(1.0);
    o.wpos = pos;
    o.up = up;
    o.cpos = o.clip.xyw;
    return o;
}

// ---------------------------------------------------------------- per-pixel helpers

var<private> GX: vec3<f32>;
var<private> GY: vec3<f32>;
var<private> PXR: f32;

// Screen distance in pixels of a field value `d` whose gradient over the
// sphere is `grad`.
fn px_of(d: f32, grad: vec3<f32>) -> f32 {
    let gx = dot(grad, GX);
    let gy = dot(grad, GY);
    return abs(d) / max(length(vec2<f32>(gx, gy)), 1e-9);
}

fn px_scalar(d: f32, sgrad: vec2<f32>) -> f32 {
    return abs(d) / max(length(sgrad), 1e-9);
}

fn aa(px: f32, w: f32) -> f32 {
    return 1.0 - smoothstep(w - 0.7, w + 0.7, px);
}

fn lon_grad(g: vec3<f32>) -> vec3<f32> {
    return vec3<f32>(g.z, 0.0, -g.x) / max(g.x * g.x + g.z * g.z, 1e-8);
}

fn lat_grad(g: vec3<f32>) -> vec3<f32> {
    return vec3<f32>(0.0, 1.0 / max(sqrt(1.0 - g.y * g.y), 1e-4), 0.0);
}

fn dist_grad(g: vec3<f32>, c: vec3<f32>, cd: f32, d: f32) -> vec3<f32> {
    return -(c - g * cd) / max(sin(d), 1e-5);
}

fn temperature(g: vec3<f32>, km: f32, t: f32) -> f32 {
    let lat = dir_lat(g);
    let season = 7.0 * sin(lat) * sin(t * 0.4);
    return 29.0 - 52.0 * pow(abs(sin(lat)), 1.5) - 6.5 * max(km, 0.0) + 5.0 * gnoise(g * 3.0 + vec3<f32>(0.0, t * 0.03, 0.0)) + season;
}

struct Px {
    g: vec3<f32>,
    lat: f32,
    lon: f32,
    km: f32,
    img: vec4<f32>,
    id: u32,
    hill: f32,
    coast_px: f32,
    contour_px: f32,
    temp: f32,
    temp_px: f32,
    frag: vec2<f32>,
};

struct Shade {
    col: vec3<f32>,   // linear albedo-ish colour
    emit: vec3<f32>,  // HDR emission added after lighting
    lit: f32,         // how much day/night and hillshade apply
};

// Linear colour: Blue Marble on land, depth-tinted water, sea ice from the imagery.
fn satellite_colour(p: Px) -> vec3<f32> {
    let hr = hires(p.g, PXR);
    if (hr.w > 0.0 && p.km > -0.3) {
        return mix(p.img.rgb * 0.85, hr.rgb * 1.1, hr.w);
    }
    let img = p.img.rgb * 0.85;
    if (p.km < 0.0) {
        let depth = -p.km;
        var c = mix(vec3<f32>(0.10, 0.48, 0.58), vec3<f32>(0.04, 0.20, 0.42), smoothstep(0.02, 0.6, depth));
        c = mix(c, vec3<f32>(0.01, 0.07, 0.22), smoothstep(0.8, 5.0, depth));
        let lum = dot(p.img.rgb, vec3<f32>(0.3, 0.5, 0.2));
        let ice = smoothstep(0.12, 0.35, lum);
        return mix(lin3(c), img, ice);
    }
    return img;
}

fn hypso(km: f32) -> vec3<f32> {
    if (km < 0.0) {
        let d = floor(-km) / 6.0;
        return mix(vec3<f32>(0.72, 0.86, 0.95), vec3<f32>(0.22, 0.42, 0.72), sat(d));
    }
    var c = mix(vec3<f32>(0.34, 0.58, 0.34), vec3<f32>(0.72, 0.80, 0.50), smoothstep(0.0, 0.6, km));
    c = mix(c, vec3<f32>(0.88, 0.76, 0.48), smoothstep(0.5, 1.5, km));
    c = mix(c, vec3<f32>(0.66, 0.44, 0.30), smoothstep(1.4, 3.0, km));
    c = mix(c, vec3<f32>(0.96, 0.96, 0.98), smoothstep(3.2, 4.8, km));
    return c;
}

fn style_shade(s: i32, p: Px) -> Shade {
    var o: Shade;
    o.emit = vec3<f32>(0.0);
    o.lit = 1.0;
    let land = p.km >= 0.0;
    let coast = aa(p.coast_px, 1.0);
    switch (s) {
        case 0: {
            o.col = satellite_colour(p);
        }
        case 1: {
            o.col = lin3(hypso(p.km));
        }
        case 2: {
            if (land) {
                o.col = lin3(country_colour(p.id));
            } else {
                o.col = lin3(vec3<f32>(0.66, 0.79, 0.90) - 0.08 * smoothstep(0.0, 3.0, -p.km));
            }
            o.lit = 0.35;
        }
        case 3: {
            let cv = country_value(p.id);
            if (land && cv >= 0.0) {
                let v = floor(min(cv, 0.999) * 6.0) / 5.0;
                o.col = lin3(viridis(v));
            } else if (land) {
                o.col = lin3(vec3<f32>(0.42, 0.42, 0.44));
            } else {
                o.col = lin3(vec3<f32>(0.18, 0.20, 0.24));
            }
            o.lit = 0.2;
        }
        case 4: {
            o.col = lin3(turbo((p.temp + 35.0) / 70.0)) * select(0.8, 1.0, land);
            let iso = aa(px_scalar(fract(p.temp / 5.0 + 0.5) - 0.5, vec2<f32>(p.temp_px / 5.0, 0.0)), 0.6);
            o.col = mix(o.col, vec3<f32>(0.0), iso * 0.35);
            o.lit = 0.3;
        }
        case 5: {
            let pop = population(p.g);
            o.col = select(vec3<f32>(0.0, 0.002, 0.008), vec3<f32>(0.008, 0.01, 0.016), land);
            o.emit = vec3<f32>(1.0, 0.62, 0.26) * pop * 2.0 * select(0.0, 1.0, land)
                + vec3<f32>(0.1, 0.2, 0.35) * coast * 0.15;
            o.lit = 0.0;
        }
        case 6: {
            o.col = select(vec3<f32>(0.0), vec3<f32>(0.0, 0.025, 0.018), land);
            let c = aa(p.coast_px, 1.3);
            let glow = exp(-p.coast_px * 0.25) * 0.3;
            let topo = aa(p.contour_px, 0.5) * select(0.0, 0.35, land);
            o.emit = vec3<f32>(0.15, 1.0, 0.55) * (c * 2.2 + glow + topo);
            o.lit = 0.0;
        }
        case 7: {
            let paper = 0.93 + 0.1 * fbm(vec3<f32>(p.frag * 0.006, 2.0), 4);
            if (land) {
                var c = vec3<f32>(0.85, 0.74, 0.52);
                c = mix(c, country_colour(p.id) * vec3<f32>(0.95, 0.85, 0.65), 0.28);
                c = mix(c, vec3<f32>(0.62, 0.48, 0.30), smoothstep(1.2, 3.5, p.km) * 0.6);
                // Mountain hatching.
                let hatch = step(0.6, fract((p.frag.x + p.frag.y) * 0.18)) * smoothstep(0.9, 2.2, p.km);
                c = mix(c, vec3<f32>(0.35, 0.25, 0.15), hatch * 0.4);
                o.col = lin3(c * paper);
            } else {
                let rip = aa(px_scalar(fract(-p.km * 5.0 + 0.5) - 0.5, vec2<f32>(p.contour_px * 5.0, 0.0)), 0.5)
                    * (1.0 - smoothstep(0.05, 0.9, -p.km));
                let c = mix(vec3<f32>(0.72, 0.72, 0.60), vec3<f32>(0.40, 0.33, 0.24), rip * 0.5);
                o.col = lin3(c * paper);
            }
            o.col = mix(o.col, lin3(vec3<f32>(0.25, 0.15, 0.08)), coast * 0.9);
            o.lit = 0.4;
        }
        case 8: {
            if (land) {
                o.col = lin3(vec3<f32>(0.80, 0.78, 0.74));
            } else {
                let d = -p.km;
                let band = floor(d * 2.0) / 12.0;
                o.col = lin3(mix(vec3<f32>(0.78, 0.92, 0.96), vec3<f32>(0.03, 0.12, 0.38), sat(band)));
                let edge = aa(px_scalar(fract(d * 2.0 + 0.5) - 0.5, vec2<f32>(p.contour_px * 2.0, 0.0)), 0.5);
                o.col = mix(o.col, o.col * 0.7, edge);
            }
        }
        case 9: {
            let scan = 0.6 + 0.4 * step(0.5, fract(p.frag.y * 0.25));
            o.col = select(vec3<f32>(0.0, 0.01, 0.02), vec3<f32>(0.0, 0.05, 0.08) * scan, land);
            let c = aa(p.coast_px, 1.2);
            let topo = aa(p.contour_px, 0.5) * select(0.0, 0.5, land);
            o.emit = vec3<f32>(0.2, 0.85, 1.4) * (c * 1.8 + topo * scan + exp(-p.coast_px * 0.15) * 0.25);
            o.lit = 0.0;
        }
        case 10: {
            let hatch = step(0.82, fract((p.frag.x - p.frag.y) * 0.125)) * select(0.0, 1.0, land);
            let c = aa(p.coast_px, 1.0);
            let topo = aa(p.contour_px, 0.45) * select(0.0, 1.0, land);
            o.col = lin3(vec3<f32>(0.06, 0.20, 0.42) + vec3<f32>(0.8) * (hatch * 0.25 + topo * 0.25 + c * 0.9));
            o.lit = 0.0;
        }
        case 11: {
            if (land) {
                // A visible-light greenness index from the Blue Marble: (G - R) / (G + R).
                let ndvi = sat(((p.img.g - p.img.r) / (p.img.g + p.img.r + 0.02) + 0.05) / 0.4);
                var c = mix(vec3<f32>(0.62, 0.42, 0.28), vec3<f32>(0.90, 0.82, 0.40), smoothstep(0.0, 0.35, ndvi));
                c = mix(c, vec3<f32>(0.30, 0.62, 0.16), smoothstep(0.3, 0.6, ndvi));
                c = mix(c, vec3<f32>(0.02, 0.32, 0.06), smoothstep(0.6, 0.95, ndvi));
                o.col = lin3(c);
            } else {
                o.col = lin3(vec3<f32>(0.03, 0.05, 0.12));
            }
            o.lit = 0.5;
        }
        default: {
            let v = sat((p.km + 7.0) / 13.0);
            o.col = vec3<f32>(v * v * v) * 0.7;
        }
    }
    return o;
}

fn style_ink(s: i32) -> vec3<f32> {
    switch (s) {
        case 1, 2, 7, 8: { return vec3<f32>(0.05, 0.04, 0.03); }
        case 6: { return vec3<f32>(0.2, 1.0, 0.6); }
        case 9: { return vec3<f32>(0.3, 0.9, 1.2); }
        default: { return vec3<f32>(0.85, 0.9, 1.0); }
    }
}

// ---------------------------------------------------------------- fragment

@fragment
fn fs_map(in: MOut) -> @location(0) vec4<f32> {
    let t = eng.clock.x;
    let ia = i32(V.proj.x);
    let ib = i32(V.proj.y);
    let a = normalize(in.adir);
    let alat = asin(clamp(a.y, -1.0, 1.0));
    let alon = atan2(a.x, a.z);
    let mb = min(in.bary.x, min(in.bary.y, in.bary.z));
    let mbw = fwidth(mb);
    let g = normalize((V.rot * vec4<f32>(a, 0.0)).xyz);
    GX = dpdx(g);
    GY = dpdy(g);
    PXR = max(0.5 * (length(GX) + length(GY)), 1e-7);
    let wdx = dpdx(in.wpos);
    let wdy = dpdy(in.wpos);
    let uv = geo_uv(g);
    let w = world_uv(uv);
    let km = w.r;
    let kmg = vec2<f32>(dpdx(km), dpdy(km));
    let bd = w.a;
    let bdg = vec2<f32>(dpdx(bd), dpdy(bd));
    var psi = 0.0;
    var psig = vec2<f32>(0.0);
    if (ov(9u) > 0.0) {
        psi = wind_psi(g, t);
        psig = vec2<f32>(dpdx(psi), dpdy(psi));
    }
    var temp = 0.0;
    var tempg = vec2<f32>(0.0);
    if (V.style.x == 4.0 || V.style.y == 4.0) {
        temp = temperature(g, km, t);
        tempg = vec2<f32>(dpdx(temp), dpdy(temp));
    }
    let ndc = in.cpos.xy / in.cpos.z;
    let ndcw = fwidth(ndc.x);

    let valid = mix(proj_valid(ia, alat, alon), proj_valid(ib, alat, alon), V.proj.z);
    if (valid < 0.0) { discard; }

    let lat = dir_lat(g);
    let lon = dir_lon(g);

    // Hillshade from the elevation texture.
    let dims = vec2<f32>(textureDimensions(world_tex));
    let du = 1.0 / dims.x;
    let dv = 1.0 / dims.y;
    let he = world_uv(uv + vec2<f32>(du, 0.0)).r;
    let hn = world_uv(uv - vec2<f32>(0.0, dv)).r;
    let dx_km = 40000.0 * du * max(cos(lat), 0.05);
    let dy_km = 20000.0 * dv;
    let exag = 18.0;
    let n_loc = normalize(vec3<f32>(-(he - km) / dx_km * exag, -(hn - km) / dy_km * exag, 1.0));
    let l_loc = normalize(vec3<f32>(-1.0, 1.0, 1.2));
    var hill = sat(dot(n_loc, l_loc) / dot(vec3<f32>(0.0, 0.0, 1.0), l_loc));
    if (km < 0.0) { hill = mix(1.0, hill, 0.3); }

    var p: Px;
    p.g = g;
    p.lat = lat;
    p.lon = lon;
    p.km = km;
    p.img = image_at(g);
    p.id = country_at(g);
    p.hill = hill;
    p.coast_px = px_scalar(km, kmg);
    let ci = select(1.0, 0.5, km > 0.0);
    p.contour_px = px_scalar((fract(km / ci + 0.5) - 0.5) * ci, kmg);
    p.temp = temp;
    p.temp_px = length(tempg);
    p.frag = in.clip.xy;

    var sa = i32(V.style.x);
    var sb = i32(V.style.y);
    var smix = V.style.z;
    if (V.misc.x > -1.5 && ndc.x > V.misc.x) {
        sa = i32(V.misc.y);
        sb = sa;
        smix = 0.0;
    }
    let A = style_shade(sa, p);
    let B = style_shade(sb, p);
    var col = mix(A.col, B.col, smix);
    var emit = mix(A.emit, B.emit, smix);
    let lit = mix(A.lit, B.lit, smix);
    let ink = mix(style_ink(sa), style_ink(sb), smix);

    // Clouds sit on the surface layer.
    let ocl = ov(13u);
    var cloud = 0.0;
    if (ocl > 0.0) {
        let ang = t * 0.015;
        let cg = vec3<f32>(g.x * cos(ang) - g.z * sin(ang), g.y, g.x * sin(ang) + g.z * cos(ang));
        let c = fbm(cg * 2.4 + vec3<f32>(0.0, 0.0, t * 0.01), 5) + 0.1 * cos(lat * 7.0);
        cloud = smoothstep(0.1, 0.5, c) * ocl;
        col = mix(col, vec3<f32>(0.9, 0.92, 0.95), cloud * 0.9);
    }

    // Shadows of the volumetric clouds.
    let ovc = V.fx2.w;
    if (ovc > 0.0) {
        let toward = normalize(g + eng.sun.xyz * 0.012);
        let sh = cloud_cov(toward, t, 3);
        col = col * (1.0 - 0.55 * sh * ovc);
    }

    // Relief light from the displaced mesh.
    let relief = sat(V.pan.z * 8.0 + V.pan.w * 3.0 + V.style.w * 3.0);
    if (relief > 0.0) {
        var nd = normalize(cross(wdx, wdy));
        let vdir = normalize(eng.eye.xyz - in.wpos);
        if (dot(nd, vdir) < 0.0) { nd = -nd; }
        let sun_w = normalize((transpose(V.rot) * vec4<f32>(eng.sun.xyz, 0.0)).xyz);
        let lw = normalize(mix(vec3<f32>(-0.45, 0.6, 0.65), sun_w, V.env.x));
        col = col * mix(1.0, 0.25 + 0.95 * sat(dot(nd, lw)), relief);
    } else {
        col = col * mix(1.0, 0.55 + 0.6 * hill, lit);
    }

    // Day and night.
    let dn = ov(14u);
    let sd = dot(g, eng.sun.xyz);
    let day = smoothstep(-0.10, 0.14, sd);
    if (dn > 0.0) {
        let light = mix(1.0, 0.035 + 0.965 * day * sat(sd * 1.6 + 0.35), dn * lit + dn * (1.0 - lit) * 0.6);
        col = col * light;
        let pop = population(g);
        emit = emit + vec3<f32>(1.0, 0.64, 0.28) * pop * 1.5 * (1.0 - day) * dn * step(0.0, km) * (1.0 - cloud * 0.7);
        emit = emit + vec3<f32>(1.0, 0.45, 0.15) * exp(-abs(sd) * 30.0) * 0.06 * dn;
    }

    // Ocean glint and atmosphere rim on the globe.
    let gw = V.env.x;
    if (gw > 0.0) {
        let nrm = normalize(in.up);
        let vdir = normalize(eng.eye.xyz - in.wpos);
        let sun_w = normalize((transpose(V.rot) * vec4<f32>(eng.sun.xyz, 0.0)).xyz);
        let h = normalize(vdir + sun_w);
        let spec = pow(sat(dot(nrm, h)), 350.0) * select(0.1, 0.8, km < 0.0) * (1.0 - cloud) * dn;
        emit = emit + vec3<f32>(1.0, 0.92, 0.8) * spec * gw * 0.35 * lit;
    }

    // Aurora: curtains round the geomagnetic poles, on the night side.
    let oau = V.terr.z;
    if (oau > 0.0) {
        let mp = sphere_dir(80.7 * DEG, -72.7 * DEG);
        let mlat = asin(clamp(dot(g, mp), -1.0, 1.0));
        let e1 = normalize(cross(vec3<f32>(0.0, 0.0, 1.0), mp));
        let e2 = cross(mp, e1);
        let mlon = atan2(dot(g, e2), dot(g, e1));
        let ring = abs(mlat) - (67.0 + 2.5 * sin(mlon * 3.0 + t * 0.35)) * DEG;
        let band = exp(-pow(ring / (2.2 * DEG), 2.0));
        let fringe = exp(-pow((ring - 2.5 * DEG) / (2.0 * DEG), 2.0));
        let curtain = pow(sat(gnoise(vec3<f32>(mlon * 7.0, t * 0.45, 3.0)) * 0.6 + 0.55), 3.0);
        let rays = 0.6 + 0.4 * sin(mlon * 140.0 + gnoise(vec3<f32>(mlon * 20.0, t * 0.8, 0.0)) * 8.0);
        let night = 1.0 - smoothstep(-0.15, 0.05, sd);
        emit = emit + (vec3<f32>(0.15, 1.0, 0.45) * band + vec3<f32>(0.7, 0.2, 0.9) * fringe * 0.5)
            * curtain * rays * night * oau * (2.2 + V.env.w * 1.5);
    }

    // Atmosphere in front of the globe: in-scattered light and extinction.
    if (gw > 0.0 && V.env.y > 0.0) {
        let ro = eng.eye.xyz;
        let seg = in.wpos - ro;
        let sun_w = normalize((transpose(V.rot) * vec4<f32>(eng.sun.xyz, 0.0)).xyz);
        let at = atmosphere(ro, normalize(seg), length(seg), sun_w);
        let k = gw * V.env.y;
        col = mix(col, col * at.trans, k);
        emit = mix(emit, emit * at.trans, k) + at.scatter * k * 0.5;
    }

    // Polyhedron edges.
    if (mb < 0.999) {
        let edge = aa(mb / max(mbw, 1e-6), 1.2);
        emit = emit + vec3<f32>(0.3, 0.9, 1.6) * edge * POLY.params.y * 2.0;
        col = mix(col, col * 0.4, edge * POLY.params.y);
    }

    // ------------------------------------------------ overlays

    // Hexbin (in plate carree space).
    let ohx = ov(8u);
    if (ohx > 0.0) {
        let hs = 3.2;
        let q = vec2<f32>(lon, lat) / DEG / hs;
        let s = vec2<f32>(1.0, 1.7320508);
        let hh = s * 0.5;
        let va = q - s * floor(q / s) - hh;
        let vb = (q - hh) - s * floor((q - hh) / s) - hh;
        let gv = select(vb, va, dot(va, va) < dot(vb, vb));
        let ctr = (q - gv) * hs * DEG;
        let ed = max(dot(abs(gv), normalize(vec2<f32>(1.0, 1.7320508))), abs(gv.x));
        let cdir = sphere_dir(ctr.y, ctr.x);
        let cw = world_at(cdir);
        let dens = population(cdir) * 1.3;
        let edge_px = (0.5 - ed) * hs * DEG / PXR;
        let fill = smoothstep(0.5, 1.5, edge_px) * select(0.12, 0.92, cw.r > 0.0);
        let pulse = 1.0 + 0.3 * V.env.z;
        col = mix(col, lin3(magma(sat(dens * 1.4) * 0.9 + 0.08)) * pulse, fill * ohx);
    }

    // Thiessen polygons around the cities.
    let oth = ov(15u);
    if (oth > 0.0) {
        var f1 = 10.0;
        var f2 = 10.0;
        var best = 0u;
        let n = u32(G.counts.x);
        for (var i = 0u; i < N_CITIES; i = i + 1u) {
            if (i >= n) { break; }
            let d = length(g - G.cities[i].xyz);
            if (d < f1) { f2 = f1; f1 = d; best = i; } else if (d < f2) { f2 = d; }
        }
        let tint = mix(hue(hash11(f32(best) * 3.7)), vec3<f32>(1.0), 0.3);
        col = mix(col, col * lin3(tint) * 1.4, 0.45 * oth);
        let e = aa((f2 - f1) / PXR * 0.5, 0.9);
        col = mix(col, ink, e * oth * 0.9);
    }

    // Contours.
    let oco = ov(7u);
    if (oco > 0.0) {
        let index = abs(fract(km / (ci * 5.0) + 0.5) - 0.5) * ci * 5.0;
        let major = aa(px_scalar(index, kmg), 1.0);
        let minor = aa(p.contour_px, 0.5);
        let c = max(minor * 0.55, major) * select(0.5, 1.0, km > 0.0);
        col = mix(col, mix(lin3(vec3<f32>(0.45, 0.25, 0.1)), ink, 0.4), c * oco);
    }

    // Coastline.
    let oc = ov(1u);
    if (oc > 0.0) {
        col = mix(col, ink, aa(p.coast_px, 0.9) * oc);
    }

    // Borders.
    let ob = ov(2u);
    if (ob > 0.0 && km > 0.0) {
        let bpx = px_scalar(bd, bdg);
        let dash = select(1.0, step(0.4, fract((in.clip.x + in.clip.y) * 0.12)), sa == S_ANTIQUE);
        let b = aa(bpx, 0.8) * dash;
        let bc = select(ink, lin3(vec3<f32>(0.7, 0.1, 0.08)), sa == S_ANTIQUE);
        col = mix(col, bc, b * ob * 0.85);
    }

    // Graticule.
    let og = ov(0u);
    if (og > 0.0) {
        let cl = max(cos(lat), 1e-4);
        let lg = lon_grad(g);
        let ltg = lat_grad(g);
        let pole_cut = 1.0 - smoothstep(78.0 * DEG, 82.0 * DEG, abs(lat));
        let s1 = 10.0 * DEG;
        let lat1 = px_of(lat - round(lat / s1) * s1, ltg);
        let lon1 = px_of(lon - round(lon / s1) * s1, lg);
        let s3 = 30.0 * DEG;
        let lat3 = px_of(lat - round(lat / s3) * s3, ltg);
        let lon3 = px_of(lon - round(lon / s3) * s3, lg);
        let eq = px_of(lat, ltg);
        let pm = px_of(lon, lg);
        let minor = max(aa(lat1, 0.5), aa(lon1, 0.5) * pole_cut);
        let major = max(aa(lat3, 0.8), aa(lon3, 0.8));
        let axes = max(aa(eq, 1.2), aa(pm, 1.2));
        let gcol = mix(ink, vec3<f32>(1.0, 0.3, 0.2), axes * 0.6);
        col = mix(col, gcol, sat(minor * 0.35 + major * 0.6 + axes * 0.4) * og);
        emit = emit + gcol * sat(major + axes) * og * (0.12 * select(0.0, 1.0, sa == S_VECTOR || sa == S_HOLO) + V.env.w * 0.35);
    }

    // Web Mercator tiles.
    let otl = ov(6u);
    if (otl > 0.0 && abs(lat) < 85.05 * DEG) {
        let z = V.focus.w;
        let z0 = floor(z);
        let zf = z - z0;
        var tline = 0.0;
        var checker = 0.0;
        for (var k = 0; k < 2; k = k + 1) {
            let n = exp2(z0 + f32(k));
            let tx = (lon / TAU + 0.5) * n;
            let ty = (1.0 - log(tan(PI / 4.0 + lat / 2.0)) / PI) * 0.5 * n;
            let gx3 = lon_grad(g) * n / TAU;
            let gy3 = lat_grad(g) * (-n / (TAU * max(cos(lat), 1e-3)));
            let lx = px_of(tx - round(tx), gx3);
            let ly = px_of(ty - round(ty), gy3);
            let wk = select(1.0, zf, k == 1);
            tline = max(tline, max(aa(lx, 1.4), aa(ly, 1.4)) * wk);
            if (k == 0) {
                checker = f32((u32(floor(tx)) + u32(floor(ty))) % 2u);
            }
        }
        col = mix(col, col * vec3<f32>(0.8, 0.85, 1.0), checker * 0.3 * otl);
        col = mix(col, vec3<f32>(0.9, 0.35, 0.05), tline * otl);
        emit = emit + vec3<f32>(1.0, 0.6, 0.1) * tline * otl * 0.3;
    }

    // Tissot's indicatrix.
    let ots = ov(3u);
    if (ots > 0.0) {
        let st = 30.0 * DEG;
        let clat = clamp(round(lat / st) * st, -60.0 * DEG, 60.0 * DEG);
        let clon = round(lon / st) * st;
        let c = sphere_dir(clat, clon);
        let cd = clamp(dot(g, c), -1.0, 1.0);
        let d = acos(cd);
        let r = 6.0 * DEG;
        let ring = aa(px_of(d - r, dist_grad(g, c, cd, d)), 1.0);
        let inside = 1.0 - smoothstep(r - PXR, r + PXR, d);
        col = mix(col, lin3(vec3<f32>(0.95, 0.25, 0.2)), (inside * 0.45 + ring) * ots);
    }

    // Wind streamlines.
    let owd = ov(9u);
    if (owd > 0.0) {
        let sp = 0.012;
        let f = psi / sp;
        let li = round(f);
        let lpx = px_scalar((f - li) * sp, psig);
        let u = -cos(4.0 * lat);
        let dir = select(-1.0, 1.0, u > 0.0);
        let ph = fract(lon / TAU * 18.0 * dir + hash11(li * 1.7) - t * 0.35);
        let tail = smoothstep(0.0, 0.85, ph) * step(ph, 0.92);
        let lw = aa(lpx, 0.9) * tail;
        let speed = sat(abs(u) * 0.8 + 0.2);
        col = mix(col, lin3(turbo(speed * 0.7 + 0.2)), lw * owd);
        emit = emit + lin3(turbo(speed * 0.7 + 0.2)) * lw * owd * 0.6 * pow(tail, 4.0);
    }

    // Range rings and radar sweep around the focus.
    let org = ov(10u);
    if (org > 0.0) {
        let f = V.focus.xyz;
        let cd = clamp(dot(g, f), -1.0, 1.0);
        let d = acos(cd);
        let rs = 5.0 * DEG;
        let maxr = 45.0 * DEG;
        let inr = 1.0 - smoothstep(maxr - PXR, maxr + PXR, d);
        let ring = aa(px_of(d - round(d / rs) * rs, dist_grad(g, f, cd, d)), 0.8) * inr;
        let edge = aa(px_of(d - maxr, dist_grad(g, f, cd, d)), 1.4);
        var ax = vec3<f32>(0.0, 1.0, 0.0);
        if (abs(f.y) > 0.98) { ax = vec3<f32>(1.0, 0.0, 0.0); }
        let e = normalize(cross(ax, f));
        let nn = cross(f, e);
        let az = atan2(dot(g, e), dot(g, nn));
        let sw = fract((az - t * 1.7) / TAU);
        let trail = pow(1.0 - sw, 9.0) * inr;
        let rc = vec3<f32>(0.25, 1.0, 0.45);
        col = mix(col, col * 0.5 + rc * 0.2, inr * 0.35 * org);
        col = mix(col, rc, sat(ring * 0.6 + edge) * org);
        emit = emit + rc * (trail * 0.9 + ring * 0.2 + edge * 0.4) * org;
    }

    // Earthquakes: the real USGS catalogue (M4.5+, last 30 days), replayed
    // as the month loops; ripples grow from each new event, dots stay,
    // coloured by depth.
    let oq = ov(11u);
    let nq = u32(G.counts.z);
    if (oq > 0.0 && nq > 0u) {
        let month = fract(t / 16.0);
        for (var i = 0u; i < 128u; i = i + 1u) {
            if (i >= nq) { break; }
            let q = G.quakes[i];
            let qd = normalize(q.xyz);
            let cd = dot(g, qd);
            if (cd < 0.93) { continue; }
            let tq = G.quake_t[i / 4u][i % 4u];
            let age = (month - tq) * 16.0;
            if (age < 0.0) { continue; }
            let depth = (length(q.xyz) - 1.0) * 1000.0;
            let d = acos(clamp(cd, -1.0, 1.0));
            let gr = dist_grad(g, qd, cd, d);
            let mag = q.w;
            let dotr = 1.5 + (mag - 4.5) * 2.5;
            let core = aa(d / PXR, dotr);
            let r = age * 5.0 * DEG * (mag - 3.5);
            let ring = aa(px_of(d - r, gr), 1.2) * exp(-age * 0.9);
            let qc = lin3(turbo(1.0 - sat(depth / 600.0) * 0.85));
            col = mix(col, qc, sat(core + ring) * oq);
            emit = emit + qc * (core * (0.6 + exp(-age * 2.0) * 3.0) + ring * 1.5) * oq;
        }
    }

    // Satellite ground tracks and footprint.
    let osa = ov(12u);
    if (osa > 0.0) {
        let inc = 51.6 * DEG;
        for (var k = 0; k < 4; k = k + 1) {
            let om = -f32(k) * 0.42 - t * 0.04;
            let node = vec3<f32>(sin(om), 0.0, cos(om));
            let nrm = vec3<f32>(-cos(om) * sin(inc), cos(inc), sin(om) * sin(inc));
            let tr = aa(px_of(asin(clamp(dot(g, nrm), -1.0, 1.0)), nrm), 1.0);
            let fade = 1.0 - f32(k) * 0.24;
            let sc = vec3<f32>(1.0, 0.85, 0.2);
            col = mix(col, sc, tr * fade * osa * 0.8);
            if (k == 0) {
                let u = t * 0.55;
                let sp = node * cos(u) + cross(nrm, node) * sin(u);
                let cd = clamp(dot(g, sp), -1.0, 1.0);
                let d = acos(cd);
                let fr = 20.0 * DEG;
                let inside = 1.0 - smoothstep(fr - PXR, fr + PXR, d);
                let ring = aa(px_of(d - fr, dist_grad(g, sp, cd, d)), 1.2);
                let dot_ = aa(d / PXR, 5.0);
                col = mix(col, col + sc * 0.15, inside * osa);
                col = mix(col, sc, sat(ring + dot_) * osa);
                emit = emit + sc * (dot_ * 3.0 + ring * 0.5 + inside * 0.05) * osa;
            }
        }
    }

    // Great-circle routes between hubs and cities.
    let oro = ov(4u);
    let n_c = u32(G.counts.x);
    if (oro > 0.0 && n_c > 5u) {
        let n_routes = min(28u, n_c - 4u);
        for (var i = 0u; i < 28u; i = i + 1u) {
            if (i >= n_routes) { break; }
            let ca = G.cities[i % 4u].xyz;
            let cb = G.cities[4u + i].xyz;
            let ang = acos(clamp(dot(ca, cb), -1.0, 1.0));
            if (ang < 0.02) { continue; }
            let nrm = normalize(cross(ca, cb));
            let s = dot(g, nrm);
            let gp = g - nrm * s;
            let ta = atan2(dot(cross(ca, gp), nrm), dot(ca, gp));
            let u = ta / ang;
            let reveal = sat(oro * 1.6 - f32(i) * 0.02);
            if (u < 0.0 || u > reveal || dot(gp, ca + cb) < 0.0) { continue; }
            let lw = aa(px_of(s, nrm), 1.0);
            let head = fract(u * 1.5 - t * 0.4 - hash11(f32(i) * 3.1));
            let pulse = exp(-head * 10.0) * step(0.0, head);
            let rc = mix(vec3<f32>(1.0, 0.55, 0.15), vec3<f32>(0.3, 0.8, 1.0), hash11(f32(i)));
            col = mix(col, rc, lw * oro * 0.85);
            emit = emit + rc * lw * oro * (0.25 + pulse * 3.0);
        }
    }

    // Cities.
    let oci = ov(5u);
    if (oci > 0.0) {
        for (var i = 0u; i < N_CITIES; i = i + 1u) {
            if (i >= n_c) { break; }
            let c = G.cities[i];
            let dpx = length(g - c.xyz) / PXR;
            if (dpx > 60.0) { continue; }
            let r = 2.0 + 3.5 * c.w;
            let core = aa(dpx, r);
            let ph = fract(t * 0.5 + f32(i) * 0.137);
            let ring = aa(abs(dpx - r - ph * 18.0), 0.9) * (1.0 - ph);
            let cc = vec3<f32>(1.0, 0.95, 0.85);
            col = mix(col, cc, sat(core + ring * 0.6) * oci);
            emit = emit + cc * (core * 1.5 + ring * 0.5) * oci;
        }
    }

    // Swipe divider.
    if (V.misc.x > -1.5) {
        let dl = aa(abs(ndc.x - V.misc.x) / max(ndcw, 1e-6), 1.5);
        col = mix(col, vec3<f32>(1.0), dl);
        emit = emit + vec3<f32>(1.0) * dl * 0.5;
    }

    return vec4<f32>(col + emit, V.misc.z);
}

// ---------------------------------------------------------------- polyhedron
// Each of the 20 icosahedron faces is a triangle grid, POLY_S cells a side.
// The CPU gives each face its fold transform (hinged on its parent face);
// `params.x` inflates the folded solid to the sphere.

const POLY_S: u32 = 32u;

@vertex
fn vs_poly(@builtin(vertex_index) vi: u32) -> MOut {
    let per_face = POLY_S * POLY_S * 3u;
    let f = min(vi / per_face, 19u);
    let t = (vi % per_face) / 3u;
    let corner = vi % 3u;
    var r = u32(floor(sqrt(f32(t))));
    if (r * r > t) { r = r - 1u; }
    if ((r + 1u) * (r + 1u) <= t) { r = r + 1u; }
    let kk = t - r * r;
    var ij: vec2<u32>;
    if (kk % 2u == 0u) {
        let c = kk / 2u;
        if (corner == 0u) { ij = vec2<u32>(r, c); }
        else if (corner == 1u) { ij = vec2<u32>(r + 1u, c); }
        else { ij = vec2<u32>(r + 1u, c + 1u); }
    } else {
        let c = (kk - 1u) / 2u;
        if (corner == 0u) { ij = vec2<u32>(r, c); }
        else if (corner == 1u) { ij = vec2<u32>(r + 1u, c + 1u); }
        else { ij = vec2<u32>(r, c + 1u); }
    }
    let s = f32(POLY_S);
    let fi = f32(ij.x) / s;
    let fj = f32(ij.y) / s;
    let face = POLY.faces[f];
    let pf = face.a.xyz + fi * (face.b.xyz - face.a.xyz) + fj * (face.c.xyz - face.b.xyz);
    let sph = normalize(pf);
    let folded = (face.m * vec4<f32>(pf, 1.0)).xyz;
    let inflate = POLY.params.x;
    let pos = mix(folded, sph, inflate);
    let nf = normalize((face.m * vec4<f32>(cross(face.b.xyz - face.a.xyz, face.c.xyz - face.a.xyz), 0.0)).xyz);
    var o: MOut;
    o.clip = eng.view_proj * vec4<f32>(pos, 1.0);
    o.adir = sph;
    o.wpos = pos;
    o.up = normalize(mix(nf, sph, inflate));
    o.cpos = o.clip.xyw;
    o.bary = vec3<f32>(1.0 - fi, fi - fj, fj);
    return o;
}
