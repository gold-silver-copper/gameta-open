// The shared projection every geographic layer draws through (bind group
// 1 of each geo pipeline): a point on the Earth (geographic direction and
// altitude) to a place in the view's world, for the globe or any map, and
// the morph between two of them. `geo.rs` (proj.rs) keeps the same maths on
// the CPU, for picking and labels: change both together.
//
// Each side of the morph has its own aspect frame: `rot` turns a direction
// of the aspect frame into a geographic one. The globe is the unit sphere
// in its aspect frame (its origin faces the camera, on +z); a flat map lies
// in the z = 0 plane, its fitted xy minus `pan`, times `scale`.
//
// Seams and lobes: every projected point carries an `anchor` (a nearby
// point it belongs with: a mesh cell's centre, a segment's start). Its
// longitude is unwrapped to the anchor's side of the seam, and an
// interrupted map projects it on the anchor's lobe; `valid` < 0 then marks
// what lies past the seam or the lobe's edge, so nothing is drawn across a
// cut.

import package::engine::math::{PI, TAU, sat};
import package::engine::view::eng;

const HALF_PI: f32 = 1.57079633;
const DEG: f32 = 0.01745329;
const SQRT2: f32 = 1.41421356;
const EARTH_M: f32 = 6371000.0;

// Projection ids (kept in step with `Projection` in proj.rs).
const P_GLOBE: i32 = 0;
const P_EQUIRECT: i32 = 1;
const P_MERCATOR: i32 = 2;
const P_ROBINSON: i32 = 3;
const P_MOLLWEIDE: i32 = 4;
const P_WINKEL: i32 = 5;
const P_EQUAL_EARTH: i32 = 6;
const P_AEQD: i32 = 7;
const P_LCC: i32 = 8;
const P_GOODE: i32 = 9;

// Mercator's latitude limit, radians (81.4 degrees).
const MERC_LIMIT: f32 = 1.42;

struct Geo {
    // Aspect frame to geographic, per side, and for the surface mesh.
    rot_a: mat4x4<f32>,
    rot_b: mat4x4<f32>,
    rot_m: mat4x4<f32>,
    // Projection a, projection b, morph (0 = a), globe weight (0..1).
    proj: vec4<f32>,
    // Per side: scale, pan x, pan y (fitted map units), how interrupted
    // Goode's map is (1 at rest; it closes its gaps in a morph).
    fit_a: vec4<f32>,
    fit_b: vec4<f32>,
    // Per side, the Lambert cone: n, F, rho0, hemisphere (1 or -1).
    lcc_a: vec4<f32>,
    lcc_b: vec4<f32>,
    // The direction to the Sun (geographic), its strength.
    sun: vec4<f32>,
    // Seconds on the app's clock, altitude exaggeration, mesh cells
    // across and down.
    time: vec4<f32>,
    // The camera's distance to what it looks at (world units: lifts scale
    // with it, a local camera's height), pixels per 1080 rows, the local
    // camera's weight (0..1), unused.
    view: vec4<f32>,
    // The view-projection with the eye at the origin: what is drawn close
    // to a local camera goes in relative to the eye (from f64 on the CPU).
    rel_vp: mat4x4<f32>,
    // The surface mesh's cells drawn: first column, first row, columns
    // (wrapping past the last), rows (engine::geo::cells).
    cells: vec4<f32>,
};

@group(1) @binding(0) var<uniform> GEO: Geo;

// ---------------------------------------------------------------- directions

// The direction of latitude `lat`, longitude `lon` (radians): y to the
// north pole, z through (0, 0), x through (0, 90 E), as the engine's globe.
fn geo_dir(lat: f32, lon: f32) -> vec3<f32> {
    let c = cos(lat);
    return vec3<f32>(c * sin(lon), sin(lat), c * cos(lon));
}

fn geo_deg(lat: f32, lon: f32) -> vec3<f32> {
    return geo_dir(lat * DEG, lon * DEG);
}

fn geo_lat(g: vec3<f32>) -> f32 { return asin(clamp(g.y, -1.0, 1.0)); }
fn geo_lon(g: vec3<f32>) -> f32 { return atan2(g.x, g.z); }

// East and north at `g` (unit, tangent).
fn geo_east(g: vec3<f32>) -> vec3<f32> {
    let e = vec3<f32>(g.z, 0.0, -g.x);
    let l = length(e);
    if (l < 1e-6) { return vec3<f32>(1.0, 0.0, 0.0); }
    return e / l;
}

fn geo_north(g: vec3<f32>) -> vec3<f32> {
    return cross(g, geo_east(g));
}

// `g` moved `d` radians along the great circle heading `h` (radians from
// north, clockwise).
fn geo_travel(g: vec3<f32>, h: f32, d: f32) -> vec3<f32> {
    let dir = geo_north(g) * cos(h) + geo_east(g) * sin(h);
    return normalize(g * cos(d) + dir * sin(d));
}

// ---------------------------------------------------------------- the maps

fn mollweide_theta(phi: f32) -> f32 {
    var th = phi;
    let tgt = PI * sin(phi);
    for (var i = 0; i < 12; i = i + 1) {
        let d = 2.0 + 2.0 * cos(2.0 * th);
        th = th - (2.0 * th + sin(2.0 * th) - tgt) / max(d, 1e-3);
        th = clamp(th, -HALF_PI, HALF_PI);
    }
    return th;
}

fn p_mollweide(phi: f32, lam: f32) -> vec2<f32> {
    let th = mollweide_theta(phi);
    return vec2<f32>(2.0 * SQRT2 / PI * lam * cos(th), SQRT2 * sin(th));
}

fn p_robinson(phi: f32, lam: f32) -> vec2<f32> {
    var xs = array<f32, 20>(1.0000, 0.9986, 0.9954, 0.9900, 0.9822, 0.9730, 0.9600, 0.9427, 0.9216, 0.8962,
        0.8679, 0.8350, 0.7986, 0.7597, 0.7186, 0.6732, 0.6213, 0.5722, 0.5322, 0.5322);
    var ys = array<f32, 20>(0.0000, 0.0620, 0.1240, 0.1860, 0.2480, 0.3100, 0.3720, 0.4340, 0.4958, 0.5571,
        0.6176, 0.6769, 0.7346, 0.7903, 0.8435, 0.8936, 0.9394, 0.9761, 1.0000, 1.0000);
    let a = clamp(abs(phi) / DEG / 5.0, 0.0, 18.0);
    let i = min(u32(floor(a)), 17u);
    let f = a - f32(i);
    let x = mix(xs[i], xs[i + 1u], f);
    let y = mix(ys[i], ys[i + 1u], f);
    return vec2<f32>(0.8487 * x * lam, 1.3523 * y * sign(phi));
}

fn p_winkel(phi: f32, lam: f32) -> vec2<f32> {
    let a = acos(clamp(cos(phi) * cos(lam * 0.5), -1.0, 1.0));
    var sinc = 1.0;
    if (a > 1e-4) { sinc = sin(a) / a; }
    let x = 0.5 * (lam * (2.0 / PI) + 2.0 * cos(phi) * sin(lam * 0.5) / sinc);
    let y = 0.5 * (phi + sin(phi) / sinc);
    return vec2<f32>(x, y);
}

fn p_equal_earth(phi: f32, lam: f32) -> vec2<f32> {
    let a1 = 1.340264;
    let a2 = -0.081106;
    let a3 = 0.000893;
    let a4 = 0.003796;
    let th = asin(0.8660254 * sin(phi));
    let t2 = th * th;
    let t6 = t2 * t2 * t2;
    let x = 2.0 * 1.7320508 * lam * cos(th) / (3.0 * (9.0 * a4 * t6 * t2 + 7.0 * a3 * t6 + 3.0 * a2 * t2 + a1));
    let y = th * (a1 + a2 * t2 + t6 * (a3 + a4 * t2));
    return vec2<f32>(x, y);
}

// Azimuthal equidistant round the aspect origin. Near the antipode the
// azimuth is undefined, so it comes from the anchor instead.
fn p_aeqd(phi: f32, lam: f32, cphi: f32, clam: f32) -> vec2<f32> {
    let c = acos(clamp(cos(phi) * cos(lam), -1.0, 1.0));
    var d = vec2<f32>(cos(phi) * sin(lam), sin(phi));
    if (length(d) < 0.03) {
        d = vec2<f32>(cos(cphi) * sin(clam), sin(cphi));
    }
    return d / max(length(d), 1e-6) * c;
}

// Lambert conformal conic, its cone `k` (n, F, rho0, hemisphere) from
// proj.rs; a southern cone is the northern one mirrored.
fn p_lcc(phi: f32, lam: f32, k: vec4<f32>) -> vec2<f32> {
    let p = clamp(phi * k.w, -50.0 * DEG, 89.5 * DEG);
    let r = k.y / pow(tan(PI / 4.0 + p / 2.0), k.x);
    let th = k.x * lam;
    return vec2<f32>(r * sin(th), (k.z - r * cos(th)) * k.w);
}

// Goode's homolosine: the lobe's central meridian, and its edges, for a
// point (by its anchor).
fn goode_lobe(cphi: f32, clam: f32) -> vec3<f32> {
    if (cphi >= 0.0) {
        if (clam < -40.0 * DEG) { return vec3<f32>(-100.0, -180.0, -40.0) * DEG; }
        return vec3<f32>(30.0, -40.0, 180.0) * DEG;
    }
    if (clam < -100.0 * DEG) { return vec3<f32>(-160.0, -180.0, -100.0) * DEG; }
    if (clam < -20.0 * DEG) { return vec3<f32>(-60.0, -100.0, -20.0) * DEG; }
    if (clam < 80.0 * DEG) { return vec3<f32>(20.0, -20.0, 80.0) * DEG; }
    return vec3<f32>(140.0, 80.0, 180.0) * DEG;
}

fn p_goode(phi: f32, lam: f32, cphi: f32, clam: f32, cut: f32) -> vec2<f32> {
    let l0 = goode_lobe(cphi, clam).x * cut;
    let dl = lam - l0;
    let lim = 40.7417 * DEG;
    var xy: vec2<f32>;
    if (abs(phi) < lim) {
        xy = vec2<f32>(dl * cos(phi), phi);
    } else {
        let m = p_mollweide(phi, dl);
        xy = vec2<f32>(m.x, m.y - 0.0528 * sign(phi));
    }
    return vec2<f32>(xy.x + l0, xy.y);
}

// A flat map's fitted xy (every map fills about the same frame).
fn flat_xy(i: i32, phi: f32, lam: f32, cphi: f32, clam: f32, k: vec4<f32>, cut: f32) -> vec2<f32> {
    switch (i) {
        case 2: {
            let p = clamp(phi, -MERC_LIMIT, MERC_LIMIT);
            return vec2<f32>(lam, log(tan(PI / 4.0 + p / 2.0))) * 0.62;
        }
        case 3: { return p_robinson(phi, lam) * 0.9; }
        case 4: { return p_mollweide(phi, lam) * 0.86; }
        case 5: { return p_winkel(phi, lam) * 0.93; }
        case 6: { return p_equal_earth(phi, lam) * 0.9; }
        case 7: { return p_aeqd(phi, lam, cphi, clam) * 0.43; }
        case 8: { return p_lcc(phi, lam, k) * 0.5; }
        case 9: { return p_goode(phi, lam, cphi, clam, cut) * 0.76; }
        default: { return vec2<f32>(lam, phi) * 0.76; }
    }
}

// > 0 where a flat map shows a point (with its unwrapped longitude).
fn flat_valid(i: i32, phi: f32, lam: f32, cphi: f32, clam: f32, k: vec4<f32>, cut: f32) -> f32 {
    if (i == P_GOODE && cut <= 0.0) { return PI - abs(lam); }
    switch (i) {
        case 7: { return 1.0; }
        case 2: { return min(PI - abs(lam), MERC_LIMIT - abs(phi)); }
        case 8: { return min(PI - abs(lam), phi * k.w + 50.0 * DEG); }
        case 9: {
            let e = goode_lobe(cphi, clam);
            return min(lam - e.y, e.z - lam);
        }
        default: { return PI - abs(lam); }
    }
}

struct SideP {
    pos: vec3<f32>,
    up: vec3<f32>,
    valid: f32,
};

fn side(i: i32, rot: mat4x4<f32>, fit: vec4<f32>, k: vec4<f32>, g: vec3<f32>, anchor: vec3<f32>) -> SideP {
    let a = (transpose(rot) * vec4<f32>(g, 0.0)).xyz;
    var o: SideP;
    if (i == P_GLOBE) {
        o.pos = a;
        o.up = a;
        o.valid = 1.0;
        return o;
    }
    let c = (transpose(rot) * vec4<f32>(anchor, 0.0)).xyz;
    let phi = asin(clamp(a.y, -1.0, 1.0));
    var lam = atan2(a.x, a.z);
    let cphi = asin(clamp(c.y, -1.0, 1.0));
    let clam = atan2(c.x, c.z);
    if (lam - clam > PI) { lam = lam - TAU; } else if (clam - lam > PI) { lam = lam + TAU; }
    let xy = flat_xy(i, phi, lam, cphi, clam, k, fit.w);
    o.pos = vec3<f32>((xy - fit.yz) * fit.x, 0.0);
    o.up = vec3<f32>(0.0, 0.0, 1.0);
    o.valid = flat_valid(i, phi, lam, cphi, clam, k, fit.w);
    return o;
}

// ---------------------------------------------------------------- the view

struct GeoP {
    // Where it is in the view's world, which way is up there.
    pos: vec3<f32>,
    up: vec3<f32>,
    // < 0: past a seam or a lobe's edge (not drawn).
    valid: f32,
};

// The point in direction `g`, `alt_m` metres up, through the view's
// projection (the morph of its two sides), on `anchor`'s side of any cut.
fn geo_at(g: vec3<f32>, alt_m: f32, anchor: vec3<f32>) -> GeoP {
    let m = GEO.proj.z;
    let a = side(i32(GEO.proj.x), GEO.rot_a, GEO.fit_a, GEO.lcc_a, g, anchor);
    var o: GeoP;
    o.pos = a.pos;
    o.up = a.up;
    o.valid = a.valid;
    if (m > 0.0) {
        let b = side(i32(GEO.proj.y), GEO.rot_b, GEO.fit_b, GEO.lcc_b, g, anchor);
        o.pos = mix(a.pos, b.pos, m);
        o.up = normalize(mix(a.up, b.up, m) + vec3<f32>(0.0, 0.0, 1e-4));
        // Each side's cuts hold while it has any weight in the picture:
        // what is torn on either side is not drawn across the tear.
        o.valid = min(select(1.0, a.valid, m < 1.0), b.valid);
    }
    o.pos = o.pos + o.up * (alt_m / EARTH_M * GEO.time.y);
    return o;
}

// A point projected on its own (a point instance: its own anchor).
fn geo_point(g: vec3<f32>, alt_m: f32) -> GeoP {
    return geo_at(g, alt_m, g);
}

// A lift off the surface that looks the same at every zoom: `k` of the
// camera's distance (layers stack by it without fighting for depth).
fn geo_lift(k: f32) -> f32 {
    return k * GEO.view.x;
}

fn geo_clip(p: GeoP, lift: f32) -> vec4<f32> {
    return eng.view_proj * vec4<f32>(p.pos + p.up * lift, 1.0);
}

// Faces the camera (false on the globe's far side).
fn geo_facing(p: GeoP) -> bool {
    return dot(p.up, eng.eye.xyz - p.pos) > 0.0;
}

// How much it faces the camera, 0 at the limb.
fn geo_limb(p: GeoP) -> f32 {
    return sat(dot(p.up, normalize(eng.eye.xyz - p.pos)) * 4.0);
}

// Pixels of the view's height a dot of `px` at 1080 rows is.
fn geo_px(px: f32) -> f32 {
    return px * GEO.view.y;
}

// The Sun's height at `g`: the cosine of its zenith angle.
fn geo_sun(g: vec3<f32>) -> f32 {
    return dot(g, GEO.sun.xyz);
}

// The light in a Black Marble texel (linear): the faint dark ground under
// it taken off, warmed like sodium and LED street light.
fn black_marble_lights(c: vec3<f32>) -> vec3<f32> {
    let l = max(dot(c, vec3<f32>(0.5, 0.4, 0.1)) - 0.004, 0.0);
    return l * vec3<f32>(1.2, 0.85, 0.5);
}

// ---------------------------------------------------------------- the surface

// One vertex of the surface mesh: cells of the mesh's aspect frame, so no
// cell crosses that side's seam; a cell's centre is its anchor.
struct Surf {
    @builtin(position) clip: vec4<f32>,
    // Geographic direction (normalise per pixel).
    @location(0) g: vec3<f32>,
    @location(1) valid: f32,
    @location(2) up: vec3<f32>,
};

// A vertex of the surface mesh: of the cells drawn (`GEO.cells`), cell
// `vi / 6` row by row, corner `vi % 6`. Columns wrap past the last (a
// range of cells may cross the mesh's seam).
fn surface(vi: u32, lift: f32) -> Surf {
    let nx = max(u32(GEO.time.z), 4u);
    let ny = max(u32(GEO.time.w), 2u);
    let w = max(u32(GEO.cells.z), 1u);
    let quad = vi / 6u;
    let corner = vi % 6u;
    let gx = (u32(GEO.cells.x) + quad % w) % nx;
    let gy = min(u32(GEO.cells.y) + quad / w, ny - 1u);
    let cx = f32((22u >> corner) & 1u);
    let cy = f32((52u >> corner) & 1u);
    let lon = -PI + (f32(gx) + cx) * TAU / f32(nx);
    let lat = -HALF_PI + (f32(gy) + cy) * PI / f32(ny);
    let clon = -PI + (f32(gx) + 0.5) * TAU / f32(nx);
    let clat = -HALF_PI + (f32(gy) + 0.5) * PI / f32(ny);
    let g = (GEO.rot_m * vec4<f32>(geo_dir(lat, lon), 0.0)).xyz;
    let anchor = (GEO.rot_m * vec4<f32>(geo_dir(clat, clon), 0.0)).xyz;
    let p = geo_at(g, 0.0, anchor);
    var o: Surf;
    o.clip = geo_clip(p, lift);
    o.g = g;
    o.valid = p.valid;
    o.up = p.up;
    return o;
}

// Texture coordinates of `g` on an equirectangular grid covering
// `bounds` (north, south, west, east degrees; rows north first). The
// longitude wraps into the grid's span.
fn grid_uv(g: vec3<f32>, bounds: vec4<f32>) -> vec2<f32> {
    let lat = geo_lat(g) / DEG;
    var lon = geo_lon(g) / DEG;
    let span = bounds.w - bounds.z;
    lon = bounds.z + (((lon - bounds.z) % 360.0) + 360.0) % 360.0;
    return vec2<f32>((lon - bounds.z) / max(span, 1e-3), (bounds.x - lat) / max(bounds.x - bounds.y, 1e-3));
}

// Inside the grid (with a little feather at a regional grid's edge).
fn grid_in(uv: vec2<f32>) -> f32 {
    let e = min(min(uv.x, 1.0 - uv.x), min(uv.y, 1.0 - uv.y));
    return sat(e * 200.0 + 1.0);
}
