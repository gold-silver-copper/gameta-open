// The ground close to a local camera, in 3D: nested rings round the point
// under the camera (a geometry clipmap: each ring twice the cell of the
// one inside it, its vertices on a fixed Web Mercator lattice, its outer
// cells morphing into the next ring's), lifted by Terrarium elevation
// from a cascade of streamed tile windows, coloured by the USGS aerial
// photographs over the US and Sentinel-2 elsewhere (Blue Marble where no
// tile is), lit by the Sun, Black Marble's city lights at night (DMSP
// where no tile is yet), hazed into the sky with distance.
//
// Precision: everything is placed relative to the eye. The rings' centre
// comes from f64 on the CPU; each vertex is an exact small offset from it
// in the centre's east-north-up frame, so metres hold at any distance from
// the Earth's centre.

import package::engine::math::{PI, sat};
import package::engine::hash::hash21;
import package::engine::geo::{GEO, EARTH_M, black_marble_lights, geo_dir, grid_uv};
import package::engine::atmos::{atmos_haze, atmos_skylight, atmos_sunlight};
import package::geo::tiles::{TileLevel, tile_has, tile_inside, tile_uv};

const HLEVELS: u32 = 6u;
const ILEVELS: u32 = 8u;
const LLEVELS: u32 = 3u;

struct Terrain {
    // The centre relative to the eye (world units), its latitude (rad).
    centre: vec4<f32>,
    // East, north, up at the centre (world), with its longitude (rad),
    // Mercator y (ln tan(pi/4 + lat/2)), cos(lat).
    east: vec4<f32>,
    north: vec4<f32>,
    up: vec4<f32>,
    // Cells across a ring, rings, unused, opacity.
    grid: vec4<f32>,
    // The Sun in the centre's east-north-up, exposure.
    sun: vec4<f32>,
    // The eye's height (m), night lights' gain, and the centre in lamp
    // units (zoom-22 Web Mercator tiles, about 9 m cos(lat)) modulo 4096.
    eye: vec4<f32>,
    // Per ring: its centre from the centre (longitude, Mercator y; rad),
    // its cell (rad), the elevation zoom it samples.
    rings: array<vec4<f32>, 14>,
    // Per level: the window, relative to the centre (the centre's tile x
    // and y within it).
    hlv: array<TileLevel, 6>,
    ilv: array<TileLevel, 8>,
    llv: array<TileLevel, 3>,
};

@group(2) @binding(0) var<uniform> T: Terrain;
@group(2) @binding(1) var heights: texture_2d_array<f32>;
@group(2) @binding(2) var imagery: texture_2d_array<f32>;
@group(2) @binding(3) var smp: sampler;
@group(2) @binding(4) var marble: texture_2d<f32>;
@group(2) @binding(5) var lights: texture_2d<f32>;
@group(2) @binding(6) var night: texture_2d_array<f32>;

struct VOut {
    @builtin(position) clip: vec4<f32>,
    // Longitude and Mercator y from the centre (rad).
    @location(0) d: vec2<f32>,
    // From the eye, in the centre's east-north-up (world units).
    @location(1) rel: vec3<f32>,
    // The ring inside this one (its centre, half its width; rad), or
    // none (width 0).
    @location(2) @interpolate(flat) hole: vec3<f32>,
};

// Tiles per radian at zoom z.
fn per_rad(z: f32) -> f32 {
    return exp2(z) / (2.0 * PI);
}

// Where (dlon, dmerc) from the centre falls in level `v`'s window (tiles),
// or (-1, -1) when its tile is not there.
fn in_window(v: TileLevel, d: vec2<f32>) -> vec2<f32> {
    let k = per_rad(v.a.x);
    let m = vec2<f32>(v.a.y + d.x * k, v.a.z - d.y * k);
    if (!tile_has(v, m)) { return vec2<f32>(-1.0); }
    return m;
}

fn texel(p: vec2<i32>, l: u32) -> f32 {
    return textureLoad(heights, clamp(p, vec2<i32>(0), vec2<i32>(1023)), l, 0).r;
}

// The elevation (m) at window position `m` (tiles) of height level `l`.
// It reads only texels of the tile `m` is in (a neighbour's slot may hold
// an earlier window's heights until its own tile arrives).
fn height_at(m: vec2<f32>, l: u32) -> f32 {
    let tile = floor(m) * 256.0;
    let p = clamp(m * 256.0 - 0.5, tile, tile + 255.0);
    let i = vec2<i32>(floor(p));
    let f = fract(p);
    let a = mix(texel(i, l), texel(i + vec2<i32>(1, 0), l), f.x);
    let b = mix(texel(i + vec2<i32>(0, 1), l), texel(i + vec2<i32>(1, 1), l), f.x);
    return mix(a, b, f.y);
}

// The finest height level no finer than zoom `zmax` that has the point,
// and where: (level, m).
fn height_level(d: vec2<f32>, zmax: f32) -> vec3<f32> {
    for (var l = 0u; l < HLEVELS; l = l + 1u) {
        if (T.hlv[l].a.x > zmax + 0.5) { continue; }
        let m = in_window(T.hlv[l], d);
        if (m.x >= 0.0) { return vec3<f32>(f32(l), m); }
    }
    return vec3<f32>(-1.0);
}

fn elevation(d: vec2<f32>, zmax: f32) -> f32 {
    let h = height_level(d, zmax);
    if (h.x < 0.0) { return 0.0; }
    return max(height_at(h.yz, u32(h.x)), 0.0);
}

// Latitude from the centre's for a Mercator y `dm` from its: the series
// near (exact to millimetres within a few hundred km), else directly.
fn dlat_of(dm: f32) -> f32 {
    let lat0 = T.centre.w;
    if (abs(dm) > 0.05) {
        return 2.0 * atan(exp(T.north.w + dm)) - PI / 2.0 - lat0;
    }
    let c = T.up.w;
    let s = sin(lat0);
    return dm * (c - dm * (0.5 * s * c - dm * c * (s * s - c * c) / 6.0));
}

@vertex
fn vs_terrain(@builtin(vertex_index) vi: u32, @builtin(instance_index) ring: u32) -> VOut {
    let n = u32(T.grid.x);
    let r = T.rings[ring];
    let quad = vi / 6u;
    let corner = vi % 6u;
    let half = f32(n / 2u);
    let qx = f32(quad % n) - half;
    let qy = f32(quad / n) - half;
    let q = vec2<f32>(qx + f32((22u >> corner) & 1u), qy + f32((52u >> corner) & 1u));
    var out: VOut;
    out.hole = vec3<f32>(0.0);
    if (ring > 0u) {
        // Cells wholly inside the ring within are left out.
        let inner = T.rings[ring - 1u];
        let hw = half * inner.z;
        let lo = r.xy + vec2<f32>(qx, qy) * r.z - inner.xy;
        let hi = lo + r.z;
        out.hole = vec3<f32>(inner.xy, hw);
        let keep = hw * (1.0 - 1.0 / 128.0);
        if (all(lo >= vec2<f32>(-keep)) && all(hi <= vec2<f32>(keep))) {
            out.clip = vec4<f32>(0.0, 0.0, 0.0, 1.0);
            out.d = vec2<f32>(0.0);
            out.rel = vec3<f32>(0.0);
            return out;
        }
    }
    // The outer eighth of the ring morphs its odd vertices onto the next
    // ring's lattice, reaching it at the edge.
    let edge = half - max(abs(q.x), abs(q.y));
    let morph = 1.0 - sat((edge - 1.0) / max(half * 0.25, 1.0));
    let odd = q - 2.0 * floor(q * 0.5);
    let qm = q - odd * morph;
    let d = r.xy + qm * r.z;
    let h = mix(elevation(d, r.w), elevation(d, r.w - 1.0), morph);
    let dlon = d.x;
    let dlat = dlat_of(d.y);
    let lat0 = T.centre.w;
    let lat = clamp(lat0 + dlat, -1.55, 1.55);
    // The point's offset from the centre in its east-north-up, exactly.
    let sl = sin(dlon * 0.5);
    let sa = sin(dlat * 0.5);
    let cl = cos(lat);
    let x = cl * sin(dlon);
    let y = sin(dlat) + cl * sin(lat0) * 2.0 * sl * sl;
    let z = -2.0 * sa * sa - cl * cos(lat0) * 2.0 * sl * sl;
    let k = h / EARTH_M;
    let o = vec3<f32>(x, y, z) * (1.0 + k) + vec3<f32>(0.0, 0.0, k);
    let rel = T.centre.xyz + T.east.xyz * o.x + T.north.xyz * o.y + T.up.xyz * o.z;
    out.clip = GEO.rel_vp * vec4<f32>(rel, 1.0);
    out.d = d;
    out.rel = vec3<f32>(dot(rel, T.east.xyz), dot(rel, T.north.xyz), dot(rel, T.up.xyz));
    return out;
}

// Lamp units a radian of longitude (and of Mercator y).
const LAMP_K: f32 = 667544.2; // 2^22 / (2 pi)

// Street lamps at `d`: in each 2-unit cell (about 16 m) a lamp, lit
// with a chance that grows with `density` (0..1, how lit the place is),
// set at random in it; the camera's moves leave them in place. `light`
// is the lamps themselves, seen as points (a pixel at least, dimmer as
// they shrink, their mean where a cell is under a pixel), with their
// tone; `pool` is the light they throw on the ground round them.
struct Lamps {
    light: vec3<f32>,
    pool: f32,
};

fn lamps(d: vec2<f32>, density: f32) -> Lamps {
    let p = vec2<f32>(T.eye.z + d.x * LAMP_K, T.eye.w - d.y * LAMP_K) / 2.0;
    let cell = floor(p);
    let on = step(hash21(cell), density * 0.5);
    let j = vec2<f32>(hash21(cell + 7.1), hash21(cell + 3.3)) - 0.5;
    let r = length(fract(p) - 0.5 - j * 0.8);
    let px = max(max(fwidth(p.x), fwidth(p.y)), 1e-5);
    let re = max(0.025, px * 0.6);
    let point = smoothstep(re + px, re, r) * 0.025 * 0.025 / (re * re) * 20.0;
    // The mean of a lit cell's point (20 x its area), and of the pool.
    let far = sat(px * 2.0 - 0.6);
    let tone = mix(vec3<f32>(1.0, 0.6, 0.28), vec3<f32>(0.85, 0.9, 1.0), step(0.55, hash21(cell + 1.9)));
    var o: Lamps;
    o.light = mix(tone * on * point, vec3<f32>(1.0, 0.7, 0.42) * density * 0.5 * 0.04, far);
    o.pool = mix(on * exp(-r * r / 0.05), density * 0.5 * 0.16, far);
    return o;
}

// Level `l`'s imagery at window position `m`, filtered by the pixel's
// footprint (`gx`, `gy`: d across a pixel).
fn imagery_at(l: u32, m: vec2<f32>, gx: vec2<f32>, gy: vec2<f32>) -> vec3<f32> {
    let v = T.ilv[l];
    let k = per_rad(v.a.x) / v.a.w;
    let ux = vec2<f32>(gx.x, -gx.y) * k;
    let uy = vec2<f32>(gy.x, -gy.y) * k;
    let lod = log2(max(min(length(ux), length(uy)) * v.a.w * 256.0, 1e-6));
    return textureSampleGrad(imagery, smp, tile_uv(m, v.a.w, lod), l, ux, uy).rgb;
}

// The ground's colour at (dlon, dmerc): the finest imagery level that has
// it, blended into the next one near its window's edge; else Blue Marble.
fn albedo(d: vec2<f32>, gx: vec2<f32>, gy: vec2<f32>, lat: f32, lon: f32) -> vec3<f32> {
    var first = -1;
    var m1 = vec2<f32>(0.0);
    for (var l = 0u; l < ILEVELS; l = l + 1u) {
        let m = in_window(T.ilv[l], d);
        if (m.x < 0.0) { continue; }
        if (first < 0) {
            first = i32(l);
            m1 = m;
            let inside = tile_inside(T.ilv[l], m);
            if (inside >= 0.75) { break; }
            continue;
        }
        let c1 = imagery_at(u32(first), m1, gx, gy);
        let c2 = imagery_at(l, m, gx, gy);
        return mix(c2, c1, sat(tile_inside(T.ilv[first], m1) / 0.75)) * 1.05;
    }
    if (first >= 0) {
        return imagery_at(u32(first), m1, gx, gy) * 1.05;
    }
    let g = geo_dir(lat, lon);
    return textureSampleLevel(marble, smp, grid_uv(g, vec4<f32>(90.0, -90.0, -180.0, 180.0)), 0.0).rgb;
}

@fragment
fn fs_terrain(in: VOut) -> @location(0) vec4<f32> {
    // The ring inside draws there. The rings overlap by a quarter of the
    // inner one's cell: meeting exactly, rounding left cracks between them.
    let inner = abs(in.d - in.hole.xy);
    let hw = in.hole.z * (1.0 - 1.0 / 128.0);
    if (in.hole.z > 0.0 && inner.x < hw && inner.y < hw) { discard; }
    let gx = dpdx(in.d);
    let gy = dpdy(in.d);
    let lat = 2.0 * atan(exp(in.d.y + T.north.w)) - PI / 2.0;
    let lon = T.east.w + in.d.x;
    var c = albedo(in.d, gx, gy, lat, lon);
    // The normal from the elevation's slope at its finest level.
    var nrm = vec3<f32>(0.0, 0.0, 1.0);
    let hl = height_level(in.d, 99.0);
    if (hl.x >= 0.0) {
        let l = u32(hl.x);
        let m = hl.yz;
        let step = 1.0 / 256.0;
        let he = height_at(m + vec2<f32>(step, 0.0), l) - height_at(m - vec2<f32>(step, 0.0), l);
        let hn = height_at(m - vec2<f32>(0.0, step), l) - height_at(m + vec2<f32>(0.0, step), l);
        // Metres per texel there.
        let mpt = 2.0 * PI * EARTH_M * cos(lat) / (exp2(T.hlv[l].a.x) * 256.0);
        nrm = normalize(vec3<f32>(-max(he, -1e5) / (2.0 * mpt), -hn / (2.0 * mpt), 1.0));
    }
    let sun = T.sun.xyz;
    let s = sun.z;
    let day = smoothstep(-0.12, 0.08, s);
    let zen = vec3<f32>(0.0, 0.0, 1.0);
    let direct = max(dot(nrm, sun), 0.0);
    let sky = atmos_skylight(zen, sun, 0.0) * (0.6 + 0.4 * nrm.z);
    let sunc = atmos_sunlight(zen, sun, 0.0);
    var lit = c * (sunc * direct + sky);
    // City lights in the dark: Black Marble's (about 500 m a texel) at
    // its finest level that has the point, else DMSP's (kilometres). They
    // light what is built and paved in them (Sentinel-2's bright ground:
    // roofs, roads, car parks), not trees or water, so streets show.
    let lum = dot(c, vec3<f32>(0.3, 0.6, 0.1));
    let dark = (1.0 - day) * (1.0 - day);
    var li = vec3<f32>(-1.0);
    for (var l = 0u; l < LLEVELS; l = l + 1u) {
        let m = in_window(T.llv[l], in.d);
        if (m.x < 0.0) { continue; }
        li = black_marble_lights(textureSampleLevel(night, smp, tile_uv(m, 4.0, 0.0), l, 0.0).rgb);
        break;
    }
    if (li.x < 0.0) {
        let g = geo_dir(lat, lon);
        let dm = textureSampleLevel(lights, smp, grid_uv(g, vec4<f32>(90.0, -90.0, -180.0, 180.0)), 0.0).rgb;
        li = dm * dm * vec3<f32>(1.25, 0.8, 0.42) * 0.6;
    }
    // Built and paved ground (not trees, scrub or water) carries lamps,
    // as many as the lights there say. Their light falls on the ground
    // (so the streets, roofs and car parks show) and they shine
    // themselves, points down to a pixel far away.
    let built = smoothstep(0.08, 0.25, lum);
    let level = max(li.x, max(li.y, li.z));
    let lamp = lamps(in.d, sat(level * 2.5) * built);
    let ground = c * (li * 0.1 + vec3<f32>(1.0, 0.75, 0.5) * lamp.pool * 0.3);
    lit = lit + (ground + lamp.light * 0.1) * T.eye.y * dark;
    lit = lit * T.sun.w;
    let dist = length(in.rel) * EARTH_M;
    let col = atmos_haze(lit, dist, normalize(in.rel), vec3<f32>(0.0, 0.0, 1.0), sun, T.eye.x);
    let a = T.grid.w;
    return vec4<f32>(col * a, a);
}
