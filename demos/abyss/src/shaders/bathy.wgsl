// A flight over a site's real seafloor (AWS Terrain Tiles, zoom 8, about
// 600 m a sample), lit only by sonar: each ping's wavefront sweeps out
// from the vehicle and paints the floor in the multibeam's false colour
// by depth, with contours every 100 m. Near the bottom the floodlights
// come on and a single glowing animal sings the melody.
//
// A survey ship at the surface pings on the music: each ping is a fan of
// beams across its track that paints a stripe of floor in false colour;
// behind the ship the swath is mapped, ahead and outside it the floor is
// only a faint grid. In the trench the bathyscaphe Trieste sinks through
// it with its lamps on.
//
// Units: x east and z south in km, y = elevation in km times site2.x.
// a: sonar, contours, depth colour, floodlights
// b: the singer, swath reveal (1: only the swath is mapped), fan, sea level
// c: colour range: shallowest, deepest (km); ship along-track (km), swath start
// d: track direction xz, track origin xz (km)
// e: the bathyscaphe: position (scene units), amount
// f: its lamps, Everest ruler, deep ruler, Everest ruler's offset across (km)

import package::engine::math::sat;
import package::engine::view::eng;
import package::base::{P, FOut, SceneOut, full, site_tex, ray_dir, depth_of, scene_out};
import package::vents::fbm2;

@vertex
fn vs_full(@builtin(vertex_index) vi: u32) -> FOut {
    return full(vi);
}

fn site_km(xz: vec2<f32>) -> f32 {
    let px = P.site.zw + xz / P.site.y;
    let dims = textureDimensions(site_tex).xy;
    let size = vec2<f32>(dims);
    let uv = px / size;
    // Bilinear by hand: the sampler's filter keeps only a few bits of the
    // position inside a texel, which close up turns slopes into stairs.
    let f = px - 0.5;
    let i = floor(f);
    let w = f - i;
    let hi = vec2<i32>(dims) - 1;
    let i0 = clamp(vec2<i32>(i), vec2<i32>(0), hi);
    let i1 = clamp(vec2<i32>(i) + 1, vec2<i32>(0), hi);
    let layer = i32(P.site.x);
    let a = textureLoad(site_tex, i0, layer, 0).r;
    let b = textureLoad(site_tex, vec2<i32>(i1.x, i0.y), layer, 0).r;
    let c = textureLoad(site_tex, vec2<i32>(i0.x, i1.y), layer, 0).r;
    let d = textureLoad(site_tex, i1, layer, 0).r;
    let km = mix(mix(a, b, w.x), mix(c, d, w.x), w.y);
    // Past the edge of the data the floor falls away out of sight.
    let out = max(max(-uv.x, uv.x - 1.0), max(-uv.y, uv.y - 1.0));
    return km - max(out, 0.0) * 400.0;
}

// The floor below the data's resolution: sediment and scattered rock,
// made up, only seen near the bottom (in metres-scale units).
fn fine(xz: vec2<f32>) -> f32 {
    let m = xz * 1000.0;
    // 2D value noise (fbm2, vents.wgsl): a heightfield needs no more.
    let ripple = fbm2(m * 0.02, 3) * 4.0 + fbm2(m * 0.15 + 3.0, 2) * 0.6;
    return ripple * 0.001;
}

fn floor_y(xz: vec2<f32>, near: f32) -> f32 {
    var km = site_km(xz);
    if (near > 0.0) { km = km + fine(xz) * near; }
    return km * P.site2.x;
}

// The multibeam palette: red in the shallows through yellow, green, cyan
// and blue to violet in the deep.
fn multibeam(depth_km: f32) -> vec3<f32> {
    let x = sat((depth_km - P.c.x) / max(P.c.y - P.c.x, 0.1));
    let k = array<vec3<f32>, 6>(
        vec3<f32>(1.0, 0.15, 0.08), vec3<f32>(1.0, 0.75, 0.1), vec3<f32>(0.25, 0.95, 0.25),
        vec3<f32>(0.1, 0.85, 1.0), vec3<f32>(0.15, 0.3, 1.0), vec3<f32>(0.45, 0.1, 0.8));
    var kk = k;
    let f = x * 5.0;
    let i = min(i32(floor(f)), 4);
    return mix(kk[i], kk[i + 1], f - f32(i));
}

fn seg_dist(ro: vec3<f32>, rd: vec3<f32>, a: vec3<f32>, b: vec3<f32>) -> vec2<f32> {
    // Closest approach between the ray and segment ab: (distance, ray t).
    let ab = b - a;
    let ao = ro - a;
    let d1 = dot(rd, ab);
    let ab2 = max(dot(ab, ab), 1e-8);
    let denom = ab2 - d1 * d1;
    var s = 0.0;
    if (abs(denom) > 1e-9) { s = sat((dot(ao, ab) * 1.0 - dot(ao, rd) * d1) / denom); }
    let q = a + ab * s;
    let tr = max(dot(q - ro, rd), 0.0);
    return vec2<f32>(length(ro + rd * tr - q), tr);
}


// The multibeam fan's half angle (a typical deep-water system: +-65 deg).
const FAN_TAN: f32 = 2.1445;

fn track_frame() -> mat2x2<f32> {
    let d = normalize(P.d.xy + vec2<f32>(1e-6, 0.0));
    return mat2x2<f32>(d, vec2<f32>(-d.y, d.x));
}

// (along, across) in km of a point's xz.
fn track_coords(xz: vec2<f32>) -> vec2<f32> {
    let d = normalize(P.d.xy + vec2<f32>(1e-6, 0.0));
    let r = xz - P.d.zw;
    return vec2<f32>(dot(r, d), dot(r, vec2<f32>(-d.y, d.x)));
}

fn ship_pos() -> vec3<f32> {
    let d = normalize(P.d.xy + vec2<f32>(1e-6, 0.0));
    let xz = P.d.zw + d * P.c.z;
    return vec3<f32>(xz.x, 0.0, xz.y);
}

// ---- the bathyscaphe Trieste, in metres round its centre, x forward:
// a float of petrol 15 m long, the crew sphere slung beneath it, a
// conning tower, stabilising fins. Proportions from photographs; the
// shapes are simple.
fn sub_sdf(p: vec3<f32>) -> f32 {
    let hx = clamp(p.x, -6.0, 6.0);
    var d = length(p - vec3<f32>(hx, 0.0, 0.0)) - 1.9 * (1.0 - 0.25 * pow(abs(hx) / 6.0, 4.0));
    d = min(d, length(p - vec3<f32>(0.6, -2.6, 0.0)) - 1.08);
    let neck = abs(p - vec3<f32>(0.6, -1.7, 0.0)) - vec3<f32>(0.35, 0.8, 0.35);
    d = min(d, length(max(neck, vec3<f32>(0.0))) - 0.05);
    let tower = abs(p - vec3<f32>(0.3, 2.2, 0.0)) - vec3<f32>(0.9, 0.6, 0.45);
    d = min(d, length(max(tower, vec3<f32>(0.0))) - 0.1);
    let fin = abs(p - vec3<f32>(-6.4, 0.0, 0.0)) - vec3<f32>(0.6, 1.6, 0.06);
    d = min(d, length(max(fin, vec3<f32>(0.0))) - 0.04);
    let fin2 = abs(p - vec3<f32>(-6.4, 0.0, 0.0)) - vec3<f32>(0.6, 0.06, 1.6);
    d = min(d, length(max(fin2, vec3<f32>(0.0))) - 0.04);
    return d;
}

// The lamps hang under the sphere, pointing down.
fn lamp_pos() -> vec3<f32> {
    return P.e.xyz + vec3<f32>(0.0, -0.0036, 0.0);
}

// (colour, distance) of the bathyscaphe along the ray, if it is there.
fn draw_sub(ro: vec3<f32>, rd0: vec3<f32>, tmax: f32) -> vec4<f32> {
    if (P.e.w <= 0.0) { return vec4<f32>(0.0, 0.0, 0.0, -1.0); }
    let k = 1000.0;
    // Lying across the bottom scene's view: its length along z.
    let o = (ro - P.e.xyz).zyx * k;
    let rd = rd0.zyx;
    let b = dot(o, rd);
    let disc = b * b - (dot(o, o) - 81.0);
    if (disc < 0.0) { return vec4<f32>(0.0, 0.0, 0.0, -1.0); }
    let sq = sqrt(disc);
    var s = max(-b - sq, 0.0);
    let s1 = min(-b + sq, tmax * k);
    if (s > s1) { return vec4<f32>(0.0, 0.0, 0.0, -1.0); }
    var hit = false;
    for (var i = 0; i < 48; i = i + 1) {
        let h = sub_sdf(o + rd * s);
        if (h < 0.01) { hit = true; break; }
        s = s + h;
        if (s > s1) { break; }
    }
    if (!hit) { return vec4<f32>(0.0, 0.0, 0.0, -1.0); }
    let q = o + rd * s;
    let e = 0.02;
    let kk = vec2<f32>(1.0, -1.0);
    let n = normalize(kk.xyy * sub_sdf(q + kk.xyy * e) + kk.yyx * sub_sdf(q + kk.yyx * e) +
        kk.yxy * sub_sdf(q + kk.yxy * e) + kk.xxx * sub_sdf(q + kk.xxx * e));
    // Grey paint, a little rust; lit by the camera's own light and by the
    // glow its lamps throw back off the water.
    var alb = vec3<f32>(0.55, 0.57, 0.58);
    if (q.y < -1.5) { alb = vec3<f32>(0.75, 0.72, 0.62); }
    let key = sat(dot(n, -rd)) * 0.7 + pow(1.0 - sat(dot(n, -rd)), 3.0) * 0.6;
    let under = sat(-n.y) * P.f.x * 0.8;
    let col = alb * (key + under) * P.e.w * 0.8;
    return vec4<f32>(col, s / k);
}

// The lamps' light falling on a point of the floor (scene units), in the
// true (unexaggerated) geometry.
fn lamp_light(p: vec3<f32>, n: vec3<f32>) -> f32 {
    if (P.f.x <= 0.0) { return 0.0; }
    let l = (lamp_pos() - p) * vec3<f32>(1000.0, 1000.0 / P.site2.x, 1000.0);
    let dl = length(l);
    let ld = l / max(dl, 1e-3);
    let cone = smoothstep(0.15, 0.6, ld.y);
    return P.f.x * cone * sat(dot(n, ld) + 0.3) * 45.0 / (dl * dl + 30.0) * exp(-dl * 0.02);
}

// The beam of the lamps in the water, drawn as a cone of glow.
fn lamp_beam(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec3<f32> {
    if (P.f.x <= 0.0) { return vec3<f32>(0.0); }
    let apex = lamp_pos();
    let len = 0.06 * P.site2.x;
    let sd = seg_dist(ro, rd, apex, apex - vec3<f32>(0.0, len, 0.0));
    if (sd.y > tmax) { return vec3<f32>(0.0); }
    let q = ro + rd * sd.y;
    let down = sat((apex.y - q.y) / len);
    let width = 0.0004 + down * len * 0.45 / P.site2.x;
    let g = exp(-pow(sd.x / width, 2.0)) * (1.0 - down) * (0.3 + 0.7 * sat(down * 8.0));
    // Close by, the beam is a haze round the camera rather than a cone.
    let near = mix(0.25, 1.0, smoothstep(0.03, 0.2, length(ro - apex)));
    return vec3<f32>(0.85, 0.9, 0.8) * g * P.f.x * 0.35 * near;
}

@fragment
fn fs_bathy(in: FOut) -> SceneOut {
    let ro = eng.eye.xyz;
    let rd = ray_dir(in.ndc);
    let exag = P.site2.x;
    let near_detail = max(P.a.w, P.g.z);
    var s = 0.002;
    var hit = false;
    let tmax = 260.0;
    // From above the sea, start the march at the highest the floor gets.
    if (ro.y > 2.0 && rd.y < 0.0) { s = max(s, (ro.y - 2.0) / -rd.y); }
    for (var i = 0; i < 200; i = i + 1) {
        let p = ro + rd * s;
        let h = floor_y(p.xz, near_detail * sat(1.0 - s * 2.0));
        let dh = p.y - h;
        if (dh < 0.0005 * s + 0.0001) { hit = true; break; }
        s = s + max(dh * 0.45, 0.0008 * s + 0.00008);
        if (s > tmax) { break; }
    }
    var c = vec3<f32>(0.0);
    var depth = eng.lens.w;
    if (hit) {
        var lo = s * 0.9;
        var hi = s;
        for (var j = 0; j < 6; j = j + 1) {
            let m = 0.5 * (lo + hi);
            let p = ro + rd * m;
            if (p.y < floor_y(p.xz, near_detail * sat(1.0 - m * 2.0))) { hi = m; } else { lo = m; }
        }
        s = hi;
    }
    // Screen-space derivatives, taken where every pixel of a quad is
    // still running (inside the branch they are undefined).
    let pw = ro + rd * min(s, tmax);
    let cz = -pw.y / exag * 10.0;
    let fw = max(fwidth(cz), 1e-4);
    let kfw = fw * 0.1;
    let gw = max(fwidth(pw.xz), vec2<f32>(1e-4));
    let ship = ship_pos();
    let age = P.pulse.z;
    let speed = 40.0;
    let front = age * speed;
    if (hit) {
        let p = ro + rd * s;
        let nd = near_detail * sat(1.0 - s * 2.0);
        let e = max(0.0004, s * 0.002);
        let n = normalize(vec3<f32>(
            floor_y(p.xz - vec2<f32>(e, 0.0), nd) - floor_y(p.xz + vec2<f32>(e, 0.0), nd),
            2.0 * e,
            floor_y(p.xz - vec2<f32>(0.0, e), nd) - floor_y(p.xz + vec2<f32>(0.0, e), nd)));
        let depth_km = -p.y / exag;
        // Shaded relief: a low sun from the north-west and a softer fill,
        // the way survey charts light their sonar mosaics.
        let key = sat(dot(n, normalize(vec3<f32>(-0.6, 0.55, -0.55))));
        let fill = sat(dot(n, normalize(vec3<f32>(0.5, 0.8, 0.4))));
        let shade = 0.18 + 0.95 * key + 0.25 * fill;
        // Mapped: inside the swath the ship has covered (or all of it).
        let tc = track_coords(p.xz);
        let half = max(depth_km, 0.1) * FAN_TAN;
        var mapped = 1.0;
        if (P.b.y > 0.5) {
            mapped = smoothstep(P.c.w, P.c.w + 0.5, tc.x) * (1.0 - smoothstep(P.c.z - 0.2, P.c.z + 0.2, tc.x))
                * (1.0 - smoothstep(half * 0.92, half, abs(tc.y)));
        }
        let colour = mix(vec3<f32>(0.5), multibeam(depth_km), P.a.z);
        var base = colour * shade * mapped * 0.85;
        // Contours every 100 m, heavier every kilometre.
        let line_ = 1.0 - smoothstep(0.0, 1.5 * fw, abs(fract(cz + 0.5) - 0.5));
        let kline = 1.0 - smoothstep(0.0, 2.0 * kfw, abs(fract(depth_km + 0.5) - 0.5));
        base = base * (1.0 - line_ * 0.35 * P.a.y) + vec3<f32>(1.0) * kline * 0.5 * P.a.y * mapped;
        // A kilometre grid on the floor: all there is of the unmapped floor.
        let g = abs(fract(p.xz + 0.5) - 0.5);
        let grid = max(1.0 - smoothstep(0.0, 1.2 * gw.x, g.x), 1.0 - smoothstep(0.0, 1.2 * gw.y, g.y));
        base = base + vec3<f32>(0.15, 0.45, 0.7) * grid * (0.12 + 0.4 * (1.0 - mapped)) * P.a.y * shade;
        base = base + vec3<f32>(0.02, 0.05, 0.08) * shade * (1.0 - mapped);
        // The ping: a wavefront from the ship. On the swath's newest stripe
        // it lights the floor as it arrives, centre beams first.
        let dist = length(p - ship);
        let behind = front - dist;
        let ring = exp(-pow(behind / (0.25 + dist * 0.02), 2.0));
        let stripe = exp(-pow((tc.x - P.c.z) / 0.5, 2.0)) * step(abs(tc.y), half);
        let flash = (ring * 3.0 + exp(-max(behind, 0.0) / speed * 3.0) * step(0.0, behind) * 0.8) * stripe;
        let swept = ring * 0.6 * mapped;
        c = base * (P.g.x + flash * 2.0 + swept) * P.a.x + multibeam(depth_km) * flash * 0.6 * P.a.x;
        c = c * exp(-length(p - ro) * (0.006 + P.g.y));
        // Floodlights on the vehicle, close in.
        let dcam = length(p - ro);
        let lamp = P.a.w * 2.4 / (1.0 + pow(dcam / 0.06, 2.0));
        let sed = mix(vec3<f32>(0.55, 0.52, 0.46), vec3<f32>(0.75, 0.72, 0.62), sat(fine(p.xz) * 400.0 + 0.5));
        c = c + sed * lamp * sat(dot(n, -rd) + 0.2);
        // The bathyscaphe's lamps on the ooze.
        c = c + sed * lamp_light(p, n);
        depth = depth_of(p);
    }
    // The water itself: particulate catching the floodlights.
    c = c + vec3<f32>(0.02, 0.04, 0.06) * P.a.w * (1.0 - exp(-min(s, 0.3) * 6.0));
    let s_scene = select(tmax, s, hit);
    // The fan: the ping's beams in the water, a sheet across the track
    // under the ship, lit as the wavefront passes down it.
    if (P.b.z > 0.0) {
        let dir = normalize(P.d.xy + vec2<f32>(1e-6, 0.0));
        let den = dot(rd.xz, dir);
        let ro_t = track_coords(ro.xz);
        if (abs(den) > 1e-4) {
            let tp = (P.c.z - ro_t.x) / den;
            if (tp > 0.0 && tp < s_scene) {
                let q = ro + rd * tp;
                let qd = -q.y / exag;
                let across = track_coords(q.xz).y;
                if (qd > 0.0 && abs(across) < qd * FAN_TAN) {
                    let theta = atan2(across, qd);
                    let beams = abs(fract(theta * 40.0 + 0.5) - 0.5);
                    let beam = 1.0 - smoothstep(0.05, 0.25, beams);
                    let dist = length(q - ship);
                    let wave = exp(-pow((front - dist) / 0.5, 2.0)) * 2.5 + exp(-max(front - dist, 0.0) / speed * 4.0) * step(dist, front) * 0.5;
                    let edge_on = 0.12 / max(abs(den), 0.12);
                    let col = vec3<f32>(0.25, 1.0, 0.85) * (beam * 0.7 + 0.15) * (wave + 0.25) * edge_on;
                    c = c + col * P.b.z;
                }
            }
        }
    }
    // Sea level: a faint sheet with a grid, the ship on it.
    if (P.b.w > 0.0 && abs(rd.y) > 1e-4) {
        let t0 = -ro.y / rd.y;
        if (t0 > 0.0 && t0 < s_scene) {
            let q = ro + rd * t0;
            let g = abs(fract(q.xz / 5.0 + 0.5) - 0.5) * 5.0;
            let lw = t0 * 0.0012 + 0.01;
            let gl = max(1.0 - smoothstep(0.0, lw, g.x), 1.0 - smoothstep(0.0, lw, g.y));
            let fade = exp(-t0 * 0.012);
            let sheet = vec3<f32>(0.1, 0.35, 0.55) * (0.06 + gl * 0.35) * fade;
            if (ro.y > 0.0) {
                // From above, the sea darkens what lies under it.
                c = c * 0.75;
            }
            c = c + sheet * P.b.w;
        }
        // The ship: a bright point on the surface.
        let sd = seg_dist(ro, rd, ship, ship + vec3<f32>(0.0, 0.01, 0.0));
        if (sd.y < s_scene) {
            c = c + vec3<f32>(1.6, 1.3, 0.7) * (exp(-sd.x / (0.02 + sd.y * 0.002)) * 1.5) * P.b.w;
        }
    }
    // Rulers hanging from the surface: Everest (8,849 m) beside the
    // trench, and the deepest point's own depth.
    if (P.f.y > 0.0 || P.f.z > 0.0) {
        let tf = track_frame();
        // Everest stood on the floor beside the deepest point.
        let ev_xz = P.d.zw + tf[1] * P.f.w;
        let ev_bot = vec3<f32>(ev_xz.x, site_km(ev_xz) * exag, ev_xz.y);
        let ev_top = ev_bot + vec3<f32>(0.0, 8.849 * exag, 0.0);
        let de_xz = P.d.zw;
        let de_top = vec3<f32>(de_xz.x, 0.0, de_xz.y);
        let de_bot = vec3<f32>(de_xz.x, site_km(de_xz) * exag, de_xz.y);
        let ev = seg_dist(ro, rd, ev_top, ev_bot);
        let de = seg_dist(ro, rd, de_top, de_bot);
        if (ev.y < s_scene + 0.5) {
            let q = ro + rd * ev.y;
            let tick = 1.0 - smoothstep(0.0, 0.06, abs(fract((q.y - ev_bot.y) / exag + 0.5) - 0.5) * 2.0);
            let w = 0.004 + ev.y * 0.0012;
            c = c + vec3<f32>(1.6, 1.1, 0.5) * exp(-ev.x / w) * (0.7 + tick * 2.0) * P.f.y;
        }
        if (de.y < s_scene + 0.5) {
            let q = ro + rd * de.y;
            let tick = 1.0 - smoothstep(0.0, 0.06, abs(fract(-q.y / exag + 0.5) - 0.5) * 2.0);
            let w = 0.004 + de.y * 0.0012;
            c = c + vec3<f32>(0.5, 1.2, 1.6) * exp(-de.x / w) * (0.7 + tick * 2.0) * P.f.z;
        }
    }
    // The bathyscaphe and its beam.
    let sub = draw_sub(ro, rd, s_scene);
    if (sub.w > 0.0) {
        c = sub.xyz + lamp_beam(ro, rd, sub.w) * 0.5;
        depth = depth_of(ro + rd * sub.w);
    } else {
        c = c + lamp_beam(ro, rd, s_scene);
    }
    // Its marker light, so it can be followed from far off.
    if (P.e.w > 0.0) {
        let top = P.e.xyz + vec3<f32>(0.0, 0.0035, 0.0);
        let md = seg_dist(ro, rd, top, top + vec3<f32>(0.0, 1e-5, 0.0));
        if (md.y < s_scene) {
            let blink = 0.6 + 0.4 * step(0.5, fract(eng.clock.x * 0.5));
            c = c + vec3<f32>(1.6, 1.2, 0.6) * exp(-md.x / (0.0002 + md.y * 0.002)) * 1.5 * blink * P.e.w * smoothstep(0.08, 0.4, md.y);
        }
    }
    // The singer: one glowing animal whose path is the last melody.
    if (P.b.x > 0.0) {
        let fwd = ray_dir(vec2<f32>(0.0, 0.0));
        let right = normalize(cross(fwd, vec3<f32>(0.0, 1.0, 0.0)));
        let anchor = ro + fwd * 0.22 + vec3<f32>(0.0, -0.01, 0.0);
        var notes = P.notes;
        var prev = vec3<f32>(0.0);
        var light = vec3<f32>(0.0);
        for (var i = 0; i < 8; i = i + 1) {
            let pair = notes[i / 2];
            var age = pair.x;
            var midi = pair.y;
            if (i % 2 == 1) { age = pair.z; midi = pair.w; }
            if (age > 12.0) { break; }
            let pos = anchor + right * (0.06 - age * 0.022) + vec3<f32>(0.0, (midi - 74.0) * 0.0022, 0.0)
                + fwd * sin(age * 0.8 + 1.0) * 0.02;
            let fade = exp(-age * 0.35);
            if (i == 0) {
                let d = seg_dist(ro, rd, pos, pos + vec3<f32>(0.0, 1e-4, 0.0));
                if (d.y < s) {
                    let head = exp(-d.x / 0.0012) * 3.0 + 0.0006 / (d.x + 0.0004);
                    light = light + vec3<f32>(0.4, 1.3, 1.6) * head * (1.0 + P.pulse.y * 2.0);
                }
            } else {
                let d = seg_dist(ro, rd, prev, pos);
                if (d.y < s) {
                    light = light + vec3<f32>(0.15, 0.8, 1.2) * (exp(-d.x / 0.0006) * 1.2 + 0.00015 / (d.x + 0.0005)) * fade;
                }
            }
            prev = pos;
        }
        c = c + light * P.b.x;
    }
    return scene_out(c, depth);
}
