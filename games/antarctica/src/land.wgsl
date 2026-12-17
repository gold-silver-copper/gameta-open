// The land and the sky. Everything is drawn around the eye at the origin:
// x east on the map, y up, z south on the map; metres on the ground.

struct Shelter {
    pose: vec4<f32>,
    size: vec4<f32>,
}

struct Frame {
    view_proj: mat4x4<f32>,
    // xyz: towards the sun (drawing axes); w: its height in degrees.
    sun: vec4<f32>,
    // rgb: sunlight as it reaches the ground; a: unused.
    sun_color: vec4<f32>,
    zenith: vec4<f32>,
    horizon: vec4<f32>,
    // x: ground metres per map metre here; y: the eye's height above sea level;
    // z: seconds (for nothing that moves yet); w: the Earth's radius for the bend.
    misc: vec4<f32>,
    // xy: the wind's way along the ground (drawing x, z); z: how thick the air is (metres to fade by e).
    // w: expose field film (alpha carries the pigment separation).
    wind: vec4<f32>,
    // inverse of view_proj without the eye's motion, for the sky's rays
    inv_view_proj: mat4x4<f32>,
    // xyz: towards the moon; w: the share of its face lit.
    moon: vec4<f32>,
    // xyz: towards the sun itself (its disc and glow), whatever lights the land; w: its height in degrees.
    sun_disc: vec4<f32>,
    // x: how bright the aurora is; y: the height (radians) of the middle of
    // its band; zw: the way to the band along the ground (drawing x, z).
    aurora: vec4<f32>,
    // xy: the frame's ground origin in 128 m cells (east, south; whole numbers), for patterns fixed to the world;
    // z: the eye's height above the ground under it, metres.
    origin: vec4<f32>,
    // xy: eye in the drifting ice sheet (km), z: km below it, w: drifting snow cover.
    cirrus: vec4<f32>,
    close_map: vec4<f32>,
    // Tangents of the footing plane; w: on skis, grounded respectively.
    right: vec4<f32>,
    back: vec4<f32>,
    // xyz: sole from eye, w: lift above the footing plane.
    soles: array<vec4<f32>, 2>,
    // East/north eye in the wrapping print map, inverse width, visible radius.
    tracks: vec4<f32>,
    lamp: vec4<f32>,
    hut: vec4<f32>,
    tractor: vec4<f32>,
    shelters: array<Shelter, 8>,
    pier: vec4<f32>,
}

@group(0) @binding(0) var<uniform> frame: Frame;
@group(0) @binding(1) var pressure: texture_2d<f32>;
@group(0) @binding(2) var wrap: sampler;

struct LandIn {
    @location(0) pos: vec3<f32>,
    @location(1) normal: vec4<f32>,
    @location(2) extra: vec4<f32>,
    // xyz: the node's corner from the eye (map metres east, metres up, map
    // metres south); w: how far the node is through fading from the land it
    // was to the land it is (0 to 1; 32 m data arriving).
    @location(3) offset: vec4<f32>,
    // The stretch's way: its doubled angle's cosine and sine, -1..1.
    @location(5) axis: vec4<f32>,
    // xy: the node's corner from the frame's ground origin (map metres east, south), for patterns fixed to the ground;
    // zw: how far from the eye (map metres) the node's vertices begin to go over to its parent's land, and where they are wholly it.
    @location(4) anchor: vec4<f32>,
    // What was shown here before this mesh replaced another (32 m data
    // arriving, the sun moving): the height, the normal and rock, and extra.
    // The vertex fades from these to its own as offset.w goes 0 to 1.
    @location(6) before: f32,
    @location(7) before_normal: vec4<f32>,
    @location(8) before_extra: vec4<f32>,
    // What the node's parent draws here: the height, the normal and rock,
    // and the height of them shown before (as `before`). Far from the eye
    // the vertex shows these instead of its own.
    @location(9) coarse: f32,
    @location(10) coarse_normal: vec4<f32>,
    @location(11) before_coarse: f32,
}

struct LandOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) rock: f32,
    @location(3) sun: f32,
    @location(4) sea: f32,
    @location(5) height: f32,
    @location(6) ground: vec2<f32>,
    // x: how fast the ice stretches (flow steps, 0..1); y: blue ice (0..1).
    @location(7) flow: vec2<f32>,
    // The stretch's way: its doubled angle's cosine and sine.
    @location(8) axis: vec2<f32>,
}

@vertex
fn vs_land(v: LandIn) -> LandOut {
    let k = frame.misc.x;
    let t = v.offset.w;
    // Far enough from the eye the vertex goes over to the land the node's
    // parent would draw here, and is wholly that where the parent takes the
    // node's place: no height jumps then, whichever data each was built
    // from (chunks.rs's `morph`, the same sum).
    let away = length(vec3<f32>(v.pos.xz + v.offset.xz, frame.origin.z));
    let far = smoothstep(v.anchor.z, v.anchor.w, away);
    let y = mix(mix(v.before, v.pos.y, t), mix(v.before_coarse, v.coarse, t), far);
    let normal = mix(mix(v.before_normal, v.normal, t), v.coarse_normal, far);
    let extra = mix(v.before_extra, v.extra, t);
    var w = vec3<f32>(
        (v.pos.x + v.offset.x) * k,
        y + v.offset.y,
        (v.pos.z + v.offset.z) * k,
    );
    // The Earth bends away under the horizon.
    w.y -= dot(w.xz, w.xz) / (2.0 * frame.misc.w);
    var o: LandOut;
    o.clip = frame.view_proj * vec4<f32>(w, 1.0);
    o.world = w;
    o.normal = normal.xyz;
    o.rock = normal.w;
    o.sun = extra.x;
    o.sea = extra.y;
    o.flow = extra.zw;
    o.axis = v.axis.xy;
    o.height = y;
    o.ground = (v.pos.xz + v.anchor.xy) * k;
    return o;
}

// The sky's colour looking along `dir` (unit, drawing axes).
fn sky(dir: vec3<f32>) -> vec3<f32> {
    let up = clamp(dir.y, 0.0, 1.0);
    var c = mix(frame.horizon.rgb, frame.zenith.rgb, pow(up, 0.45));
    // Below the horizon line: the far haze over the ice.
    if (dir.y < 0.0) {
        c = frame.horizon.rgb * (0.9 + 0.1 * exp(dir.y * 8.0));
    }
    let mu = max(dot(dir, frame.sun_disc.xyz), 0.0);
    // The glow around the sun, wide and warm near the horizon, lingering
    // just after it has set; the land's light may be the moon's meanwhile.
    let above = smoothstep(-6.0, 2.0, frame.sun_disc.w);
    let low = smoothstep(2.0, 30.0, frame.sun_disc.w);
    let glow = mix(vec3<f32>(1.55, 0.78, 0.42), vec3<f32>(2.3, 2.2, 2.05), low);
    c += glow * (pow(mu, 6.0) * 0.25 + pow(mu, 64.0) * 0.35) * above;
    return c;
}

// A high layer of ice crystals. Broad fronts with combed-out tails; use
// the same projection for the sky and for a slope looking up at the sun.
fn ice_cloud(at: vec3<f32>, ray: vec3<f32>) -> f32 {
    let lift = frame.cirrus.z - at.y * 0.001;
    if (lift <= 0.0 || ray.y <= 0.02) { return 0.0; }
    let p = frame.cirrus.xy + (at.xz * 0.001 + ray.xz * (lift / ray.y)) / frame.misc.x;
    let q = mat2x2<f32>(0.8, -0.6, 0.6, 0.8) * p;
    let front = value_noise(q * 0.095);
    let fold = value_noise(q * vec2<f32>(0.14, 0.32));
    let r = vec2<f32>(q.x, q.y + 1.6 * fold + 2.3 * front);
    let wisp = value_noise(r * vec2<f32>(0.24, 1.6));
    let ice = value_noise(r * vec2<f32>(0.8, 5.7));
    let coverage = 0.42 * front + 0.26 * fold + 0.21 * wisp + 0.11 * ice;
    return smoothstep(0.42 - 0.15 * frame.cirrus.w, 0.78, coverage)
         * smoothstep(0.02, 0.16, ray.y) * smoothstep(0.0, 0.6, lift);
}

fn pearl(cover: f32) -> vec3<f32> {
    return frame.horizon.rgb * 0.78 + frame.sun_color.rgb * (0.56 - 0.32 * cover);
}

fn transmission(at: vec3<f32>) -> f32 {
    return 1.0 - 0.62 * ice_cloud(at, frame.sun.xyz);
}

// Value noise fixed to the world: `p` is map metres from the frame's origin,
// `wave` the lattice's step in metres (a power of two from 1 to 2048, so
// the origin, whole 4096 m, is whole steps). Each lattice point is numbered
// on the world's grid, wrapped at 1024 (exact in an f32; the pattern comes
// round every 1024 steps, too far to see), so the noise stays where it lies
// when the origin moves.
fn world_cell(c: vec2<f32>) -> f32 {
    return hash2(c - 1024.0 * floor(c / 1024.0));
}

fn world_noise(p: vec2<f32>, wave: f32) -> f32 {
    let g = p / wave;
    let i = floor(g);
    let f = g - i;
    let u = f * f * (3.0 - 2.0 * f);
    let c = i + frame.origin.xy * (128.0 / wave);
    let a = world_cell(c);
    let b = world_cell(c + vec2<f32>(1.0, 0.0));
    let d = world_cell(c + vec2<f32>(0.0, 1.0));
    let e = world_cell(c + vec2<f32>(1.0, 1.0));
    return mix(mix(a, b, u.x), mix(d, e, u.x), u.y);
}

// Piecewise linear on triangles so breaks in the crust or the stone
// stay angular. As for world_noise, cells is the origin in units of
// 128 m, transformed like q: it must be whole steps of the lattice.
fn strata(q: vec2<f32>, cells: vec2<f32>, pitch: f32) -> f32 {
    let at = floor(q / pitch) + cells * (128.0 / pitch);
    let f = fract(q / pitch);
    // Reflect the upper triangle onto the lower. The diagonal endpoints
    // stay put, so only the third vertex (and its weight) depends on it.
    let upper = f.x + f.y > 1.0;
    let a = world_cell(at + select(0.0, 1.0, upper));
    let b = world_cell(at + vec2<f32>(1.0, 0.0));
    let c = world_cell(at + vec2<f32>(0.0, 1.0));
    let uv = select(f, 1.0 - f.yx, upper);
    return a + dot(uv, vec2<f32>(b - a, c - a)) - 0.5;
}

// A cut has a long axis and a much shorter one running across the
// beds. Skew in three dimensions so the grain doesn't smear down a wall.
// Use the same dyadic basis on whole origin cells and on the residual.
// xy tilt the face, z darkens a fracture, w picks up frost on its lip.
fn cleavage(p: vec2<f32>, h: f32, pixel: f32, rock: f32) -> vec4<f32> {
    if rock <= 0.0 || pixel >= 48.0 { return vec4<f32>(0.0); }
    let basis = mat2x2<f32>(-0.875, 0.25, 0.75, 0.375);
    let joints = mat2x2<f32>(0.875, 0.5, 0.75, -0.125);
    let u = basis * p + vec2<f32>(0.25, 0.85) * h;
    let v = joints * p + vec2<f32>(0.1, 0.58) * h;
    let a = basis * frame.origin.xy;
    let b = joints * frame.origin.xy;
    let large = 1.0 - smoothstep(10.0, 48.0, pixel);
    let middle = 1.0 - smoothstep(2.0, 12.0, pixel);
    let small = 1.0 - smoothstep(0.5, 4.0, pixel);
    let vein = strata(u, a, 64.0);
    let face = strata(v, b, 32.0);
    let slip = strata(u + vec2<f32>(27.0, 9.0) * face, a, 16.0);
    let chip = strata(v + vec2<f32>(5.0, -8.0) * slip, b, 8.0);
    let depth = vein + middle * (0.43 * slip + 0.26 * face) + small * 0.39 * chip;
    let width = 0.009 + min(0.11, pixel * 0.018);
    let scale = smoothstep(-width, width, depth);
    let crack = 1.0 - smoothstep(0.0, 0.04 + width, abs(depth));
    let glint = smoothstep(0.09, 0.28, depth) * smoothstep(0.12, 0.34, face + 0.83 * chip * small);
    return vec4<f32>(large * (scale - 0.5) * 0.32 + middle * face * 0.4 + small * chip * 0.31,
                     middle * slip * 0.36 + large * vein * 0.34,
                     0.50 * slip * middle + 0.45 * chip * small - 0.34 * crack * middle, glint * middle);
}

// Wind packs the snow into long ribs. Stretch the local relief by sampling
// up and downwind, not by rotating the whole map about the frame origin:
// when the wind veers, even a distant rib stays on the same patch of ice.
fn drift(p: vec2<f32>, wind: vec2<f32>) -> f32 {
    let r = 0.5 * world_noise(p, 2.0)
          + 0.3 * world_noise(p - wind * 1.5, 2.0)
          + 0.2 * world_noise(p + wind * 1.5, 2.0);
    // A rounded trough and a narrow, worn lip where the crust breaks.
    return 0.5 - sqrt((r - 0.52) * (r - 0.52) + 0.0025) * 2.8;
}

// Short runs of fluting in the hard crust. Each metre of snow has its
// own pitch and phase. Bend the ends and cross-fade neighbouring runs so
// lips fork and die out. xy: slope across the map; z: crest to hollow.
fn fluting(p: vec2<f32>, wind: vec2<f32>) -> vec3<f32> {
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    let across = vec2<f32>(-wind.y, wind.x);
    var result = vec3<f32>(0.0);
    for (var j = 0; j < 4; j++) {
        let corner = vec2<f32>(f32(j % 2), f32(j / 2));
        let w = mix(1.0 - u, u, corner);
        let seed = world_cell(floor(p) + corner);
        let d = f - corner;
        let t = dot(d, wind);
        let bend = (seed - 0.5) * 0.32;
        let phase = (dot(d, across) + bend * t * t) * (19.0 + 21.0 * seed) + seed * 37.0;
        let h = sin(phase);
        let slope = (across + wind * (2.0 * bend * t)) * cos(phase) * (1.0 + 0.65 * h);
        result += w.x * w.y * vec3<f32>(slope, h + 0.325 * (h * h - 0.5));
    }
    return result;
}

// Broken, wind-cut tongues of compact snow. One tip at each metre
// lattice point; a bent shoulder, a cold undercut and a widening tail.
// Each fits inside [-1,1] around its anchor so four corners suffice.
fn scour(p: vec2<f32>, wind: vec2<f32>, pixel: f32) -> f32 {
    let side = vec2<f32>(-wind.y, wind.x);
    let f = fract(p);
    // This grid wraps with close_map, including the fracture noise.
    let chipped = world_noise(p * 13.0, 1.0) - 0.5;
    var height = 0.0;
    for (var j = 0; j < 4; j++) {
        let corner = vec2<f32>(f32(j % 2), f32(j / 2));
        let seed = world_cell(floor(p) + corner + 29.0);
        let jitter = vec2<f32>(world_cell(floor(p) + corner), world_cell(floor(p) + corner + 7.0));
        let d = f - corner + 0.36 * (jitter - 0.5);
        let t = dot(wind, d) / (0.24 + 0.37 * seed);
        let crosswind = dot(side, d) + (seed - 0.5) * (0.32 - 0.43 * t * t);
        let taper = max(0.0, 1.0 - t * t);
        let width = (0.05 + 0.10 * fract(seed * 6.0)) * taper;
        let edge = abs(crosswind + 0.064 * chipped) - width;
        let core = 1.0 - smoothstep(-0.05 - pixel, 0.01 + pixel, edge);
        let lip = 1.0 - smoothstep(0.0, 0.031 + pixel, abs(edge));
        let surviving = smoothstep(0.05, 0.54, fract(seed * 31.0));
        height += (0.13 * lip - 0.10 * core) * taper * taper * (0.88 + 0.77 * chipped) * surviving;
    }
    return height;
}

// Distance from the boot and, if worn, the flat part of the runner.
fn sole_distance(p: vec2<f32>) -> f32 {
    let toe = length(vec2<f32>(p.x, p.y - clamp(p.y, -0.15, 0.025))) - 0.08;
    let runner = length(vec2<f32>(p.x, p.y - clamp(p.y, -0.80, 0.89))) - 0.055;
    return select(toe, min(toe, runner), frame.right.w > 0.0);
}

// Occlusion of the diffuse sky and the key light, separately. Project
// onto the same tangent plane used to pose the feet. No decal geometry
// to fight the triangles of the terrain as the data change underneath.
fn contact_shade(at: vec3<f32>) -> vec2<f32> {
    let r = frame.right.xyz;
    let b = frame.back.xyz;
    // Intersect the eye ray with the footing plane. A coarser triangle
    // below it still receives the shadow under the projected runner;
    // don't paint a cliff or the ground far below a ledge.
    let up = cross(b, r);
    let sole0 = frame.soles[0];
    let plane = dot(sole0.xyz, up) - sole0.w;
    let level = dot(at, up);
    let registered = 1.0 - smoothstep(0.35, 0.85, abs(level - plane));
    let foot = at * (plane / min(-0.1, level));
    let sun = frame.sun.xyz;
    let towards = vec2<f32>(dot(r, sun), dot(b, sun)) / max(0.22, dot(up, sun));
    var shade = vec2<f32>(0.0);
    for (var j = 0; j < 2; j++) {
        let sole = frame.soles[j];
        let d = foot - sole.xyz;
        let p = vec2<f32>(dot(d, r), dot(d, b));
        let gap = max(0.0, sole.w - 0.045 * frame.right.w);
        let sky = exp(-max(0.0, sole_distance(p)) * 18.0 - gap * 10.0);
        let offset = towards * (gap + 0.028);
        let edge = sole_distance(p + offset);
        let beam = 1.0 - smoothstep(-0.014, 0.043 + gap * 0.55, edge);
        shade = max(shade, vec2<f32>(0.52 * sky, 0.69 * beam));
    }
    return registered * shade;
}

// How much rock share a spot of the ground needs to be bare, 0.08 to 0.92:
// patches from half a kilometre down to a couple of metres, each size left
// out where a pixel (`foot` map metres across) is too big to show it, so
// far off the edge is the line where the share is a half.
fn bare_from(p: vec2<f32>, foot: f32) -> f32 {
    var t = 0.0;
    var wave = 512.0;
    var amp = 0.30;
    for (var k = 0; k < 5; k++) {
        let seen = 1.0 - smoothstep(0.15 * wave, 0.5 * wave, foot);
        t += amp * (world_noise(p, wave) - 0.5) * seen;
        wave *= 0.25;
        amp *= 0.8;
    }
    return 0.5 + 0.84 * t;
}

// A pixel's own noise, -0.5 to 0.5: a 255th of it hides the steps of 8-bit
// colour in the sky's and the snow's slow gradients (they showed as rings
// round the sun).
fn grain(px: vec2<f32>) -> f32 {
    return hash2(px + vec2<f32>(0.5, 0.5)) - 0.5;
}

// Light to the screen: bright snow rolls off softly instead of clipping.
fn expose(c: vec3<f32>) -> vec3<f32> {
    return vec3<f32>(1.0) - exp(-c * 1.15);
}

// The front lights fall across the actual slope. Fog still applies after
// this pass; turning in the seat leaves the pool of light on the snow.
fn headlight(at: vec3<f32>, n: vec3<f32>) -> vec3<f32> {
    let dist2 = dot(at, at);
    if (frame.lamp.w <= 0.0 || dist2 > 22500.0 || dist2 < 0.01) {
        return vec3<f32>(0.0);
    }
    let ray = at * inverseSqrt(dist2);
    let aim = dot(frame.lamp.xyz, ray);
    let cone = 0.24 * smoothstep(0.80, 0.98, aim) + 0.76 * smoothstep(0.96, 1.0, aim);
    let incidence = sqrt(max(dot(n, -ray), 0.0));
    let falloff = (1.0 - smoothstep(4900.0, 22500.0, dist2)) / (1.0 + dist2 / 400.0);
    return vec3<f32>(2.2, 1.68, 1.06) * (frame.lamp.w * cone * incidence * falloff);
}

// A low box sweeps a hexagon in raking light: test the two axes of
// the box and the one perpendicular to the cast. Occlusion of the sky
// remains local even when the direct shadow stretches out for metres.
fn box_shade(p: vec2<f32>, half_span: vec2<f32>, sweep: vec2<f32>) -> vec2<f32> {
    let q = p - sweep * 0.5;
    let normal = vec2<f32>(sweep.y, -sweep.x) / max(length(sweep), 0.001);
    let edge = abs(q) - half_span - abs(sweep) * 0.5;
    let side = select(-1.0, abs(dot(q, normal)) - dot(half_span, abs(normal)), dot(sweep, sweep) > 0.0001);
    let d = max(side, max(edge.x, edge.y));
    let gap = length(max(abs(p) - half_span, vec2<f32>(0.0)));
    let beam = 1.0 - smoothstep(-0.09, 0.12, d);
    // Even in a mountain shadow the brightest part of the sky is
    // displaced towards the sun. Lose this direction in a whiteout.
    let key = smoothstep(0.0, 0.8, length(frame.sun_color.rgb));
    let sky = mix(0.075, 0.26, key) * beam * (1.0 - frame.cirrus.w);
    return vec2<f32>(max(0.70 * exp(-gap * 3.4), sky), 0.92 * beam);
}

// Shielded work lamps at fifteen metre intervals along both rails.
fn wharf(at: vec3<f32>) -> vec3<f32> {
    let p = at - frame.pier.xyz;
    if frame.pier.w == 0.0 || abs(p.x) > 10.0 || abs(p.z) > 34.0 || abs(p.y) > 3.0 {
        return vec3<f32>(0.0);
    }
    let row = clamp(round((27.6 - p.z) / 15.0), 0.0, 3.0);
    let d = vec2<f32>(abs(p.x) - 3.34, p.z - 27.6 + row * 15.0);
    let on = (1.0 - smoothstep(-6.0, 1.0, frame.sun_disc.w)) * (1.0 - smoothstep(1.4, 2.2, p.y));
    return vec3<f32>(1.5, 0.68, 0.17) * on * exp(-0.36 * dot(d, d));
}

// The glow under the high side panes and at the two ramp lights is
// on the receiving surface. It enters the same fog as the surface.
fn spill(at: vec3<f32>, ground: bool) -> vec3<f32> {
    let p = at - frame.hut.xyz;
    let night = 1.0 - smoothstep(-6.0, 1.0, frame.sun_disc.w);
    var wash = vec3<f32>(0.0);
    if night > 0.0 && ground {
        for (var i = 0; i < 8; i++) {
            let b = frame.shelters[i];
            if b.size.x == 0.0 { break; }
            if b.size.w > 0.0 {
                let wall = abs(at.xz - b.pose.xy);
                let d = vec2<f32>(wall.x - b.size.x, max(wall.y - 2.15, 0.0));
                wash += vec3<f32>(0.50, 0.22, 0.065) * night * exp(-0.26 * dot(d, d));
            }
        }
    }
    if frame.hut.w <= 0.0 || night <= 0.0 || dot(p, p) > 196.0 {
        return wash;
    }
    let row = vec3<f32>(abs(p.x) - 3.0, p.y - 2.11, max(abs(p.z) - 1.75, 0.0));
    let lamp = vec3<f32>(abs(p.x) - 1.0, p.y - 0.35, p.z + 8.0);
    let window = smoothstep(-0.06, 0.12, row.x) * exp(-0.21 * dot(row, row));
    // Downward shades keep the foot lights on the snow, not the slats.
    let rail = select(0.0, exp(-0.88 * dot(lamp, lamp)), ground);
    return wash + vec3<f32>(1.0, 0.52, 0.16) * night * (0.29 * window + 0.32 * rail);
}

fn shelter(at: vec2<f32>) -> vec2<f32> {
    let shift = -frame.sun.xz / max(frame.sun.y, 0.16);
    var shade = vec2<f32>(0.0);
    let r = frame.tractor.zw;
    let q = at - frame.tractor.xy;
    if dot(r, r) > 0.5 && dot(q, q) < 400.0 {
        let local = transpose(mat2x2<f32>(r, vec2<f32>(-r.y, r.x)));
        let under = local * q;
        shade = box_shade(under, vec2<f32>(1.22, 2.09), local * shift * 2.25);
        let belts = abs(vec2<f32>(abs(under.x) - 0.9, under.y)) - vec2<f32>(0.33, 1.70);
        shade.x = max(shade.x, 0.94 * exp(-length(max(belts, vec2<f32>(0.0))) * 6.0));
    }
    for (var i = 0; i < 8; i++) {
        let b = frame.shelters[i];
        if b.size.x == 0.0 { break; }
        let delta = at - b.pose.xy;
        if dot(delta, delta) > 3600.0 { continue; }
        let axis = b.pose.zw;
        let local = transpose(mat2x2<f32>(axis, vec2<f32>(-axis.y, axis.x)));
        let sweep = local * shift * b.size.z;
        let below = local * delta;
        // The high wing shades the snow at the projected position, not
        // the entire swath between it and the aircraft's skis.
        if b.size.w < 0.0 {
            let mask = box_shade(below - sweep, b.size.xy, vec2<f32>(0.0));
            shade = max(shade, mask * vec2<f32>(0.27, 1.0));
        } else {
            shade = max(shade, box_shade(below, b.size.xy, sweep));
        }
    }
    let p = at - frame.hut.xz;
    if frame.hut.w > 0.0 && dot(p, p) < 900.0 {
        shade = max(shade, box_shade(p, vec2<f32>(3.1), shift * 3.45));
    }
    return shade;
}

// Separate value planes in broad relief, with a short transition at each
// break and a little light moving within the plane.
fn planes(v: f32, steps: f32) -> f32 {
    let x = v * steps;
    return mix(x, floor(x) + smoothstep(0.34, 0.66, fract(x)), 0.84) / steps;
}

const SNOW: vec3<f32> = vec3<f32>(0.90, 0.93, 0.97);
const ROCK: vec3<f32> = vec3<f32>(0.102, 0.119, 0.135);
const SEA: vec3<f32> = vec3<f32>(0.012, 0.022, 0.035);
// Bare glacier ice, the snow scoured off it: darker than snow and blue.
const BLUE_ICE: vec3<f32> = vec3<f32>(0.50, 0.66, 0.82);

// Linear alpha on the negative only. With four terrain samples the
// resolve is 4 * sum(density) + mean(ink). The latter occupies at most
// two bits: even a sliver of newly visible land keeps its true weight.
// Reserve zero for sky. See film.rs for the inverse.
fn film_alpha(ink: f32, density: f32) -> f32 {
    return (16.0 * density + select(1.0, ink, density > 0.0)) / 255.0;
}

@fragment
fn fs_land(i: LandOut) -> @location(0) vec4<f32> {
    let dist = length(i.world);
    let view = i.world / max(dist, 0.001);
    var n = normalize(i.normal);
    // Snow or rock: where the map's rock share is in between, the ground's
    // own patches decide (noise fixed to the world: a snow patch stays where
    // it lies as the eye moves), and steep ground sheds its snow first. The
    // edge is a pixel wide.
    let map = i.ground / frame.misc.x;
    let foot_map = length(fwidth(i.world.xz)) / frame.misc.x;
    let steep = smoothstep(0.18, 0.42, 1.0 - n.y) * smoothstep(0.03, 0.2, i.rock);
    let share = clamp(smoothstep(0.2, 0.6, i.rock) + 0.6 * steep, 0.0, 1.0);
    let bare = share - bare_from(map, foot_map);
    let rock = clamp(bare / max(fwidth(bare), 1e-4) + 0.5, 0.0, 1.0);
    let sea = step(0.5, i.sea);
    // Rock in a few broad steps of light, softened at each step's edge;
    // snow smooth (stepped, its gentle rolls drew bands across it).
    let ndl = dot(n, frame.sun.xyz);
    // Sastrugi: irregular ridges stretched along the wind, a few metres
    // apart. The sun rakes them smoothly; add small cuts in the crust
    // only where a pixel covers well under a ridge.
    let along = frame.wind.xy;
    let foot = foot_map * frame.misc.x;
    // The pixel's steps on the ground, taken here where every pixel of a
    // quad runs (a derivative inside a branch some skip is undefined).
    let step_x = dpdx(i.world.xz);
    let step_y = dpdy(i.world.xz);
    let fine = 1.0 - smoothstep(0.25, 0.9, foot);
    let e = 0.05;
    let r0 = drift(map, along);
    let tilt = (vec2<f32>(drift(map + vec2<f32>(e, 0.0), along),
                          drift(map + vec2<f32>(0.0, e), along)) - r0) / e;
    // Blue ice where its map has it: smooth, no snow ridges on it.
    let blue = smoothstep(0.3, 0.7, i.flow.y) * (1.0 - rock) * (1.0 - sea);
    let snowy = (1.0 - rock) * (1.0 - sea) * (1.0 - blue) * fine;
    let close = frame.close_map.xy + i.world.xz / frame.misc.x;
    var crust = vec3<f32>(0.0);
    if (foot_map < 0.024 && snowy > 0.0) {
        let ribs = fluting(close, along);
        // Seen along the wind at grazing incidence, foreshortening turns
        // successive lips into long radial stripes. Resolve their narrow
        // crest only when both the pixel and the incidence permit it.
        let seen = (1.0 - smoothstep(0.008, 0.024, foot_map))
                 * smoothstep(0.38, 0.82, dot(n, -view));
        crust = vec3<f32>(ribs.xy * 0.105, ribs.z * 0.073) * seen;
        // The crust breaks into little clods. Sample on a rotated grid,
        // with integer coefficients so a wrap of close_map is invisible.
        let q = mat2x2<f32>(32.0, 24.0, -24.0, 32.0) * close;
        let flakes = strata(q, vec2<f32>(0.0), 1.0);
        crust.z += planes(flakes, 3.0) * 0.24 * (1.0 - smoothstep(0.004, 0.015, foot_map));
    }
    // A shallow depression in the actual snow. The footprint moves with
    // the terrain as a finer mesh arrives; it cannot float over a hollow.
    let radius = frame.tracks.w;
    let away = dist / frame.misc.x;
    if (away < radius && snowy > 0.0 && n.y > 0.79) {
        let uv = (frame.tracks.xy + i.world.xz * vec2<f32>(1.0, -1.0) / frame.misc.x) * frame.tracks.z;
        let cut = textureSampleLevel(pressure, wrap, uv, 0.0).r;
        let fade = 1.0 - smoothstep(radius - 3.0, radius, away);
        crust.z -= 0.43 * cut * fade;
        if (foot_map < 0.055) {
            let dx = textureSampleLevel(pressure, wrap, uv, 0.0, vec2<i32>(1, 0)).r
                   - textureSampleLevel(pressure, wrap, uv, 0.0, vec2<i32>(-1, 0)).r;
            let dy = textureSampleLevel(pressure, wrap, uv, 0.0, vec2<i32>(0, 1)).r
                   - textureSampleLevel(pressure, wrap, uv, 0.0, vec2<i32>(0, -1)).r;
            let slope = 0.49 * fade * (1.0 - smoothstep(0.016, 0.055, foot_map));
            crust += vec3<f32>(-dx, dy, 0.0) * slope;
        }
    }
    // Preserve the broken tips, not radial smears at grazing incidence.
    if foot_map < 0.10 && snowy > 0.0 {
        let clear = 1.0 - smoothstep(0.02, 0.10, foot_map);
        let warp = vec2<f32>(world_noise(close, 1.0), world_noise(close + 37.0, 1.0));
        // The same ridge as at distance, now chipped along its lip.
        let bank = close + (warp - 0.5) * 0.69;
        let chip = strata(bank, vec2<f32>(0.0), 0.25);
        let run = r0 + chip * 0.21;
        let edge = 0.02 + 1.6 * foot_map;
        let lip = smoothstep(0.23 - edge, 0.23 + edge, run);
        let trough = 1.0 - smoothstep(0.0, 0.09 + edge, abs(run - 0.14));
        let height = 0.12 * lip - 0.15 * trough + 0.14 * chip;
        crust.z += (height + 1.8 * scour(bank, along, foot_map * 0.58)) * clear;
    }
    let facing = smoothstep(0.18, 0.65, dot(n, -view));
    let grade = tilt * (0.06 + 0.060 * facing) + crust.xy;
    let nd = normalize(n - vec3<f32>(grade.x, 0.0, grade.y) * snowy);
    let sun = mix(max(ndl, 0.0), max(dot(nd, frame.sun.xyz), 0.0), snowy);
    let albedo = mix(mix(mix(SNOW, BLUE_ICE, blue), ROCK, rock), SEA, sea);
    // The whole sky lights what the sun does not: mostly its bright lower
    // half, so snow in shade is a pale blue snow, not a dark hole.
    let ambient = mix(frame.horizon.rgb, frame.zenith.rgb, 0.35 + 0.3 * n.y) * 0.75;
    // There is still a key in mountain shade: light returned from the
    // high ice sheet inland. Its direction belongs to the continent, not
    // the eye. It becomes diffuse as the air fills with blown snow.
    let polar = -(frame.origin.xy * 128.0 + map);
    let bounce_dir = normalize(vec3<f32>(polar.x, 620000.0, polar.y));
    let pixel = max(foot_map, fwidth(i.height));
    let cut = cleavage(map, i.height, pixel, rock);
    let stone_n = normalize(n + cut.x * vec3<f32>(0.14, -0.12, 0.72) + cut.y * vec3<f32>(0.48, 0.66, -0.14));
    let sky_weight = clamp(0.35 + 0.82 * dot(stone_n, bounce_dir), 0.0, 1.0);
    let plane = planes(sky_weight, 3.0);
    let fill = mix(vec3<f32>(0.12, 0.35, 0.62), vec3<f32>(3.5, 3.45, 2.87), plane * (0.28 + 0.72 * plane));
    // Transmission across a snowfield. A gust that drops visibility from
    // 50 to 20 km shouldn't suddenly darken the ground at our feet.
    let clear_air = exp(-300.0 / frame.wind.z);
    let diffuse = ambient * mix(vec3<f32>(1.0), fill, rock * clear_air);
    // The ridges also by how high or low each bit lies (the hollows a little
    // darker): a side light on their slopes alone drew them as streaks.
    // (A low sun rakes them through their slopes' light above, by itself.)
    let ridge = mix(r0, planes(r0, 4.0), 0.58 * (1.0 - smoothstep(0.02, 0.13, foot_map)));
    let relief = 1.0 + ((0.14 + 0.19 * facing) * (ridge - 0.15) + crust.z) * snowy;
    // Snow lets light through: where it turns from the sun the light does
    // not stop at the edge of the shade but runs on a little, bluer (the
    // red is taken up inside the snow). Shade itself is the sky's colour.
    let snow = (1.0 - rock) * (1.0 - sea) * (1.0 - blue);
    let through = 0.15 * exp(-abs(ndl) * 8.0) * i.sun * snow;
    var shade = shelter(i.world.xz);
    if (frame.back.w > 0.0 && dist < 3.5) {
        shade = max(shade, contact_shade(i.world) * (1.0 - smoothstep(2.7, 3.5, dist)));
    }
    let direct = frame.sun_color.rgb * transmission(i.world) * (1.0 - shade.y);
    let facets = planes(max(dot(stone_n, frame.sun.xyz), 0.0), 4.0);
    let lit = mix(sun, facets, rock) * i.sun;
    var c = albedo * (direct * (lit + through * vec3<f32>(0.55, 0.85, 1.0)) + diffuse * (1.0 - shade.x) + headlight(i.world, nd) * (1.0 - shade.x)) * relief;
    c *= 1.0 + rock * (cut.z + vec3<f32>(0.47, 0.04, -0.27) * lit);
    // Snow scatters light back into the shade. Where the wind has
    // polished the blue ice, reflect the sky instead, strongest edge-on.
    let flank = clamp(0.56 + dot(n, bounce_dir) - bounce_dir.y, 0.0, 1.0);
    // Only the sun lights the distant snowfield, even when the moon
    // takes over as the local key (frame.sun).
    let polar_light = vec3<f32>(0.40, 0.45, 0.23) * clear_air * smoothstep(0.0, 0.15, frame.sun_disc.y);
    let bounce = (0.14 + polar_light * flank) * frame.horizon.rgb * (1.0 - shade.x);
    c += (bounce + spill(i.world, true) + wharf(i.world)) * snow * relief;
    if blue > 0.0 {
        // A pale seam of trapped air just under the polished surface.
        // The turbidity stays put; the cirrus slides across it as we ski.
        let ripple = world_noise(map, 1.0) - 0.5;
        let band = world_noise(map, 4.0) - 0.5 + 0.15 * ripple;
        let seam = 1.0 - smoothstep(0.0, 0.022 + foot_map, abs(band));
        let close_ice = blue * (1.0 - smoothstep(0.035, 0.24, foot_map));
        c *= 1.0 + close_ice * vec3<f32>(0.13, 0.088, 0.055) * (seam + band + ripple);
        let reflected = reflect(view, n);
        let gloss = pow(1.0 - clamp(dot(-view, n), 0.0, 1.0), 4.0);
        let cloud = ice_cloud(i.world, reflected);
        let mirror = mix(sky(reflected), pearl(cloud), 0.41 * cloud * smoothstep(300.0, 14000.0, frame.wind.z));
        c = mix(c, mirror, blue * (0.10 + 0.36 * gloss));
        c += blue * direct * i.sun * pow(max(0.0, dot(reflected, frame.sun.xyz)), 185.0);
    }
    // Wind keeps the wall bare except for a little rime on broken
    // ledges. Use the crest of a contact, not all stone above a height.
    let rime = rock * smoothstep(0.42, 0.82, stone_n.y) * cut.w;
    c += rime * (ambient * (1.0 - shade.x) * vec3<f32>(0.14, 0.19, 0.22) + direct * lit * 0.06);
    // Close chips, cut along and across the same submerged layers.
    if rock > 0.0 && pixel < 1.0 {
        let layer = map + vec2<f32>(0.25, -0.75) * i.height;
        let joint = strata(layer, frame.origin.xy, 4.0);
        let flake = strata(layer + joint, frame.origin.xy, 0.5);
        let small = 1.0 - smoothstep(0.045, 0.20, pixel);
        let tip = 1.0 - smoothstep(0.009, 0.044, pixel);
        let sharp = 1.0 - smoothstep(0.004, 0.017, pixel);
        let dust = mat2x2<f32>(23.0, -15.0, 15.0, 23.0) * close + vec2<f32>(-9.0, 12.0) * i.height;
        let sand = strata(dust, vec2<f32>(0.0), 1.0) * sharp;
        let block = strata(close + vec2<f32>(0.5, 0.25) * i.height, vec2<f32>(0.0), 0.125) * tip;
        let mineral = flake * small + 0.78 * block + 0.38 * sand;
        let edge = planes(mineral, 2.0);
        let vein = 1.0 - smoothstep(0.0, 0.047 + pixel, abs(joint + 0.32 * mineral));
        let tone = 0.31 * joint + 0.55 * edge + 0.38 * sand - 0.37 * vein * small;
        let fleck = vec3<f32>(1.14, 0.95, 0.68) * clamp(tone, -0.61, 0.52);
        c *= 1.0 + rock * fleck * (1.0 - smoothstep(0.1, 1.0, pixel));
    }
    // Sparkle: near the eye, the few crystals whose faces throw the sun
    // straight at it flash. Each grain is a cell of the ground a pixel or
    // two across (the pixel's narrow way: seen low over the snow it is
    // long), fixed to the ground, its face tilted a little its own way
    // from the snow's: so the flashes gather where the snow mirrors the
    // sun and thin out away from there. A grain is judged from its own
    // middle, not the pixel's, so it flashes whole, and changes only as
    // the eye truly moves.
    let near = 1.0 - smoothstep(25.0, 110.0, dist);
    if (near > 0.0) {
        let narrow = min(length(step_x), length(step_y)) / frame.misc.x;
        let size = 0.004 * exp2(ceil(log2(max(narrow, 1e-4) / 0.004)));
        let wrapped = fract(close / 64.0) * 64.0;
        let cell = floor(wrapped / size);
        let off = ((cell + 0.5) * size - wrapped) * frame.misc.x;
        let to_grain = normalize(i.world + vec3<f32>(off.x, 0.0, off.y));
        let r = vec3<f32>(hash2(cell), hash2(cell + 17.3), hash2(cell + 41.7)) * 2.0 - 1.0;
        let facet = normalize(n + 0.3 * r);
        let half_way = normalize(frame.sun.xyz - to_grain);
        let flash = smoothstep(0.93, 1.0, pow(max(dot(facet, half_way), 0.0), 200.0));
        // Only the sun's own beam flashes, not its light scattered by
        // drifting snow: what is left of the beam after its slant way down
        // through the air, taken as a kilometre deep (the same air that
        // fades the land with distance). None in a whiteout.
        let beam = exp(-1000.0 / max(frame.sun.y, 0.02) / frame.wind.z);
        c += direct * flash * 2.0 * i.sun * beam * near * snow * fine;
    }
    // Crevasses where the ice stretches faster than it can bear (from about a
    // hundredth a year): slots across the stretch, some tens of metres apart,
    // opening and closing along their length, dark blue inside. Each is drawn
    // only where a pixel is smaller than it; further off the field shows as
    // the slots' share of darkness.
    let fq = i.flow.x * 255.0;
    let rate = select(0.0, pow(10.0, -4.0 + max(fq - 1.0, 0.0) / 254.0 * 4.0), fq >= 0.5);
    // The regional flow map doesn't resolve a freight yard. Don't draw
    // invented crevasses through the packed strip or under the buildings.
    var drifted = 1.0;
    if frame.pier.w > 0.0 {
        let yard = i.world.xz - frame.pier.xz - vec2<f32>(0.0, 41.0);
        let apron = length(yard - vec2<f32>(0.0, 8.0)) - 49.0;
        let strip = length(yard - vec2<f32>(clamp(yard.x, -940.0, 0.0), -1.0)) - 18.0;
        drifted = smoothstep(0.0, 28.0, min(apron, strip));
    }
    let crack = smoothstep(0.006, 0.03, rate) * (1.0 - rock) * (1.0 - sea) * drifted;
    if (crack > 0.0 && dot(i.axis, i.axis) > 0.01) {
        // The stretch's way (the doubled angle blends without a seam).
        let a = 0.5 * atan2(i.axis.y, i.axis.x);
        // On the map (east, north), in drawing axes (x, z south).
        let sdir = vec2<f32>(cos(a), -sin(a));
        // Slots are drawn in cells of 128 m, each measured from its own
        // middle and blended with its neighbours, so a turn in the stretch's
        // way never swings a field about a far point. The cells are counted
        // on the world's grid (the frame's origin is whole cells from it).
        let cell = 128.0;
        // In map metres (the drawing's scale taken off), as the origin is.
        let map = i.ground / frame.misc.x;
        let g = map / cell - 0.5;
        let base = floor(g);
        let f = g - base;
        // Each cell's weight among the four around the point.
        var w4: array<f32, 4>;
        var wsum = 0.0;
        for (var k = 0; k < 4; k++) {
            let o = vec2<f32>(f32(k & 1), f32(k >> 1));
            let wb = mix(1.0 - f, f, o);
            w4[k] = pow(wb.x * wb.y, 3.0);
            wsum += w4[k];
        }
        // How far a pixel reaches across the slots (they run across sdir):
        // the pixel's own steps on the ground, projected, so neither the
        // way flipping (it does, through north-south) nor its turning
        // (scaled by the distance from the origin) can widen it.
        let across_px = (abs(dot(step_x, sdir)) + abs(dot(step_y, sdir))) / frame.misc.x;
        var slot = 0.0;
        var depth = 0.0;
        var lip = 0.0;
        for (var k = 0; k < 4; k++) {
            let o = vec2<f32>(f32(k & 1), f32(k >> 1));
            let c_id = base + o;
            let mid = (c_id + 0.5) * cell;
            let q = map - mid;
            // The cell's own number on the world's grid, exact (under 25,000).
            let seed = hash2(c_id + frame.origin.xy);
            let spacing = 26.0 + 14.0 * seed;
            // The same either way along the axis (its sign flips as the
            // stretch turns through a right angle): mirrored about the middle.
            let s_ = abs(dot(q, sdir)) / spacing + seed * 7.0;
            let t_ = abs(dot(q, vec2<f32>(-sdir.y, sdir.x)));
            let row = floor(s_);
            // Each crevasse wanders a little and opens and closes along its run.
            let wander = (value_noise(vec2<f32>(row * 7.31 + seed * 31.0, t_ / 60.0)) - 0.5) * 0.4;
            // Where the ice stretches less, fewer stretches of a row are open.
            let lo = 0.3 + 0.4 * (1.0 - crack);
            let open = smoothstep(lo, lo + 0.45, value_noise(vec2<f32>(row * 3.17 + 11.0 + seed * 17.0, t_ / 45.0)));
            // A cell's slots narrow to nothing where its neighbours take
            // over: they end in points rather than fading, and where two
            // cells' slots meet each is whole (the darker wins).
            let taper = smoothstep(0.1, 0.5, w4[k] / wsum);
            let width = 3.0 * open * (0.4 + 0.6 * crack) * taper * drifted;
            let off = abs(fract(s_ + wander) - 0.5) * spacing;
            // A hard edge a pixel wide, measured across the slot.
            let edge = max(across_px, 0.02);
            let sl = (1.0 - smoothstep(width - edge, width + edge, off)) * step(0.05, width);
            let d = sl * (1.0 - off / max(width, 0.01));
            let lp = smoothstep(width, width + 0.3, off) * (1.0 - smoothstep(width + 0.3, width + 1.0, off)) * step(0.05, width);
            slot = max(slot, sl);
            depth = max(depth, d);
            lip = max(lip, lp);
        }
        depth = depth / max(slot, 1e-4);
        lip *= 1.0 - slot;
        // Each is drawn only where a pixel is smaller than it; further off the
        // field shows as the slots' share of darkness.
        let seen = 1.0 - smoothstep(1.0, 4.0, foot);
        let deep = vec3<f32>(0.03, 0.10, 0.20) * (frame.sun_color.rgb * 0.3 + ambient) * (1.0 - 0.75 * depth);
        let near_c = mix(c * (1.0 + 0.08 * lip), deep, slot);
        let far_c = c * (1.0 - 0.06 * crack);
        // The rate sets how many slots open and how wide, never how see-through
        // they are: a slot is an opening wherever there is one.
        c = mix(far_c, near_c, seen);
    }
    // Contours every 50 m of real height, near enough to read.
    let hc = i.height / 50.0;
    let fw = max(fwidth(hc), 1e-5);
    let line = 1.0 - clamp(abs(fract(hc + 0.5) - 0.5) / fw, 0.0, 1.0);
    let readable = (1.0 - smoothstep(2000.0, 25000.0, dist)) * (1.0 - sea) * clamp(0.02 / fw, 0.0, 1.0);
    c *= 1.0 - 0.18 * line * readable;
    // Short, wind-driven wavelets catch bands of sky at grazing angles.
    // Fade to the ink of the distant channel before individual crests alias.
    if sea > 0.0 && foot < 4.0 {
        let swell = vec2<f32>(dot(map, along), dot(map, vec2<f32>(-along.y, along.x)));
        let phase = frame.misc.z * 0.41;
        let wave = value_noise(swell * vec2<f32>(1.6, 0.28) - vec2<f32>(phase, 0.0));
        let glint = smoothstep(0.46, 0.86, wave);
        c += frame.horizon.rgb * (0.035 + 0.18 * glint) * (1.0 - smoothstep(0.5, 4.0, foot));
    }
    // The sea catches the sun as a line.
    let r = reflect(view, vec3<f32>(0.0, 1.0, 0.0));
    c += sea * direct * pow(max(dot(r, frame.sun.xyz), 0.0), 300.0) * 2.0;
    // The air between: the sky's colour, thicker the further.
    let veil = 0.21 * (1.0 - exp(-dist / 6600.0)) * smoothstep(5000.0, 80000.0, frame.wind.z);
    let fog = 1.0 - exp(-dist / frame.wind.z) * (1.0 - veil);
    c = mix(c, sky(view), fog);
    let seen_c = expose(c);
    // An opaque window as usual. Only on film, distinguish open water,
    // glacier ice, snow and stone even where their colours coincide.
    if frame.wind.w > 0.0 {
        let ink = select(select(2.0, 3.0, rock > 0.5), 1.0, blue > 0.5);
        let density = round(15.0 * smoothstep(0.10, 0.72, 1.0 - fog));
        return vec4<f32>(seen_c, film_alpha(select(ink, 0.0, sea > 0.5), density));
    }
    return vec4<f32>(seen_c + grain(i.clip.xy) * (0.25 + 2.0 * seen_c) / 255.0, 1.0);
}

struct SkyOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) ndc: vec2<f32>,
}

@vertex
fn vs_sky(@builtin(vertex_index) i: u32) -> SkyOut {
    var o: SkyOut;
    o.clip = fullscreen(i);
    o.ndc = o.clip.xy;
    return o;
}

@fragment
fn fs_sky(i: SkyOut) -> @location(0) vec4<f32> {
    let far = frame.inv_view_proj * vec4<f32>(i.ndc, 0.0001, 1.0);
    let dir = normalize(far.xyz / far.w);
    var c = sky(dir);
    // The sun's disc, hard-edged.
    let mu = dot(dir, frame.sun_disc.xyz);
    let disc = smoothstep(0.999955, 0.99997, mu);
    c = mix(c, vec3<f32>(1.0, 0.98, 0.94) * 3.0 * (0.3 + 0.7 * smoothstep(-1.0, 3.0, frame.sun_disc.w)), disc);
    // The moon's disc, its lit share as its brightness.
    let mm = dot(dir, frame.moon.xyz);
    let mdisc = smoothstep(0.99997, 0.999985, mm);
    c = mix(c, vec3<f32>(0.85, 0.86, 0.9) * (0.15 + 1.2 * frame.moon.w), mdisc * step(0.0, frame.moon.y));
    c += vec3<f32>(0.5, 0.55, 0.65) * pow(max(mm, 0.0), 2000.0) * 0.15 * frame.moon.w;
    // The aurora: curtains along an arc in the band's direction, rays
    // drifting, green below and red-violet above.
    if (frame.aurora.x > 0.001 && dir.y > 0.0) {
        let t = frame.misc.z;
        let a = normalize(frame.aurora.zw);
        let p = vec2<f32>(-a.y, a.x);
        let hn = normalize(dir.xz + vec2<f32>(1e-5, 0.0));
        let u = atan2(dot(hn, p), dot(hn, a));
        let elev = asin(clamp(dir.y, 0.0, 1.0));
        let fold = value_noise(vec2<f32>(u * 5.0 + t * 0.03, t * 0.011));
        let base = frame.aurora.y - 0.12 + 0.10 * fold;
        let above = elev - base;
        let curtain = smoothstep(0.0, 0.015, above) * exp(-max(above, 0.0) / 0.22);
        let rays = 0.45 + 0.55 * value_noise(vec2<f32>(u * 90.0 + t * 0.25, t * 0.05));
        let along = exp(-u * u / 1.1);
        let col = mix(vec3<f32>(0.12, 1.0, 0.45), vec3<f32>(0.75, 0.15, 0.55), smoothstep(0.08, 0.35, above));
        c += col * curtain * rays * along * frame.aurora.x;
    }
    // Stars where the sky is dark enough.
    let dark = 1.0 - smoothstep(0.02, 0.12, dot(frame.zenith.rgb, vec3<f32>(0.3, 0.6, 0.1)));
    if (dark > 0.0 && dir.y > 0.0) {
        let g = dir * 700.0;
        let cell = floor(g);
        let h = hash2(cell.xy + cell.z * 17.0);
        let star = step(0.9975, h) * smoothstep(0.5, 0.0, length(fract(g) - 0.5));
        c += vec3<f32>(0.8, 0.85, 1.0) * star * dark * (0.4 + 0.6 * hash2(cell.zx));
    }
    let cover = ice_cloud(vec3<f32>(0.0), dir);
    let haze = smoothstep(300.0, 14000.0, frame.wind.z);
    c = mix(c, pearl(cover), cover * 0.91 * haze);
    // A 22 degree halo in thin cirrus. Chord distance instead of acos;
    // red light bends least, so the inside rim is warm.
    let delta = (distance(dir, frame.sun_disc.xyz) - vec3<f32>(0.375, 0.382, 0.39));
    let ring = exp(-delta * delta * 2200.0);
    let veil = cover * (1.0 - cover);
    c += ring * veil * haze * smoothstep(0.0, 0.08, frame.sun_disc.y) * 0.86;
    let seen_c = expose(c);
    // Uncovered sky leaves the film's material channel clear.
    if frame.wind.w > 0.0 { return vec4<f32>(seen_c, 0.0); }
    return vec4<f32>(seen_c + grain(i.clip.xy) * (0.25 + 2.0 * seen_c) / 255.0, 1.0);
}

// Paint and fittings. Surface coordinates are local to a single panel.
// See render::Finish. Matte ink (0) is never given a varnish highlight.
const ENAMEL = 1u;
const TIMBER = 2u;
const WOOL = 3u;
const GLAZING = 4u;
const PANE = 5u;
const DIAL = 6u;
const TRACK = 7u;
const WINDOW = 8u;
const BEACON = 9u;
const SIDING = 10u;
struct ThingIn {
    @location(0) pos: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) color: vec3<f32>,
    @location(3) finish: u32,
    @location(4) face: vec4<f32>,
}

struct ThingOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) color: vec3<f32>,
    @location(3) @interpolate(flat) finish: u32,
    @location(4) face: vec4<f32>,
}

@vertex
fn vs_thing(v: ThingIn) -> ThingOut {
    var w = v.pos;
    w.y -= dot(w.xz, w.xz) / (2.0 * frame.misc.w);
    var o: ThingOut;
    o.clip = frame.view_proj * vec4<f32>(w, 1.0);
    o.world = w;
    o.normal = v.normal;
    o.color = v.color;
    o.finish = v.finish;
    o.face = v.face;
    return o;
}

// Approximate the solid angle hidden by furniture at the receiving plane.
fn footprint(p: vec2<f32>, span: vec2<f32>, radius: f32) -> f32 {
    return exp(-length(max(abs(p) - span, vec2<f32>(0.0))) / radius);
}

fn room_light(p: vec3<f32>, n: vec3<f32>) -> vec3<f32> {
    let wall = abs(p.xz) - vec2<f32>(2.88, 2.92);
    let floor_gap = max(0.0, p.y);
    let north = smoothstep(0.1, 3.0, -p.z);
    let door = 1.0 - smoothstep(0.78, 1.32, abs(p.x));
    let opening = door + (1.0 - door) * smoothstep(0.79, 1.38, p.y);
    var occlusion = 0.0;
    if p.y < 0.06 && n.y > 0.5 {
        let corners = max(wall.x, wall.y - north * door);
        occlusion = max(0.65 * exp(min(corners, 0.0) * 4.0),
            0.82 * footprint(p.xz - vec2<f32>(-1.94, -2.50), vec2<f32>(0.88, 0.395), 0.23));
        occlusion = max(occlusion, 0.70 * footprint(p.xz - vec2<f32>(2.32, 0.78), vec2<f32>(0.53, 1.18), 0.22));
        occlusion = max(occlusion, 0.72 * footprint(p.xz - vec2<f32>(-2.28, 2.23), vec2<f32>(0.43, 0.42), 0.19));
    } else if abs(p.y - 0.915) < 0.002 && p.z < -2.0 && n.y > 0.5 {
        occlusion = 0.76 * footprint(p.xz - vec2<f32>(-2.24, -2.59), vec2<f32>(0.445, 0.24), 0.095);
        if frame.hut.w > 1.0 {
            occlusion = max(occlusion, 0.72 * footprint(p.xz - vec2<f32>(-1.46, -2.34), vec2<f32>(0.27, 0.16), 0.063));
        }
    } else {
        occlusion = 0.5 * exp(-floor_gap * 5.0) + 0.42 * exp(-max(0.0, 2.71 - p.y) * 5.0);
        if abs(p.z + 2.92) < 0.01 {
            occlusion += 0.47 * footprint(p.xy - vec2<f32>(1.94, 0.42), vec2<f32>(0.18, 0.13), 0.095);
            occlusion += 0.33 * exp(-abs(p.y - 1.05) * 9.0) + 0.22 * smoothstep(2.32, 2.90, abs(p.x));
        }
    }
    let wash = frame.horizon.rgb * (0.035 + north * (0.18 + 0.72 * opening))
        * (0.21 + 0.68 * max(0.0, -n.z) + 0.47 * max(0.0, n.y));
    var warm = 0.18 + 0.09 * max(0.0, -n.y);
    for (var j = -1; j <= 1; j += 2) {
        let beam = vec3<f32>(0.0, 2.36, f32(j) * 1.38) - p;
        let d2 = max(0.01, dot(beam, beam));
        warm += (0.18 + 1.75 * max(0.0, dot(beam, n) * inverseSqrt(d2))) / (1.0 + 0.52 * d2);
    }
    let stove = p - vec3<f32>(-2.28, 0.45, 1.7);
    let fire = 0.75 / (1.0 + 3.0 * dot(stove, stove));
    return (wash + vec3<f32>(1.0, 0.67, 0.36) * warm + vec3<f32>(1.0, 0.28, 0.04) * fire) * (1.0 - min(occlusion, 0.88));
}

@fragment
fn fs_thing(i: ThingOut) -> @location(0) vec4<f32> {
    let dist = length(i.world);
    let view = i.world / max(dist, 0.001);
    let n = normalize(i.normal);
    let p = i.world - frame.hut.xyz;
    let interior = frame.hut.w > 0.0 && max(abs(p.x), abs(p.z)) < 3.0 && p.y >= -0.01 && p.y < 2.8;
    let peak = max(i.color.r, max(i.color.g, i.color.b));
    let night = 1.0 - smoothstep(-6.0, 1.0, frame.sun_disc.w);
    let glow = night * max(peak - 1.0, 0.0) * 0.32 / max(peak, 1.0);
    let dash = vec3<f32>(0.135, 0.075, 0.046) * frame.lamp.w * (1.0 - smoothstep(0.8, 1.6, dist));
    let ambient = mix(frame.horizon.rgb, frame.zenith.rgb, 0.35 + 0.3 * n.y) * 0.6;
    let beam = frame.sun_color.rgb * transmission(i.world);
    // Packed snow and the loose lips are ribbons above the terrain.
    // Receive its shadow, but never project the hull's shadow onto itself.
    var shade = vec2<f32>(0.0);
    if i.finish == TRACK {
        shade = shelter(i.world.xz);
    }
    let direct = beam * max(dot(n, frame.sun.xyz), 0.0) * (1.0 - shade.y);
    let lamps = headlight(i.world, n) * smoothstep(1.1, 2.0, dist);
    var light = direct + (ambient + lamps) * (1.0 - shade.x) + dash + vec3<f32>(glow);
    if interior {
        light = room_light(p, n) + vec3<f32>(max(peak - 1.0, 0.0) * 0.24);
    }
    // Light from the two sill lamps spills onto the ramp, not the hills.
    if !interior && frame.hut.w > 0.0 && night > 0.0 {
        let lamp = vec3<f32>(abs(p.x) - 0.93, p.y - 2.47, p.z + 3.09);
        // The ramp runs north (-Z). Taper to zero before the last slat.
        let reach = 1.0 - smoothstep(2.5, 4.8, -lamp.z);
        let hood = (1.0 - smoothstep(0.0, 0.24, lamp.z)) * (1.0 - smoothstep(1.3, 2.4, abs(lamp.x)));
        let porch = reach * hood / (1.0 + 0.45 * dot(lamp, lamp));
        light += vec3<f32>(1.0, 0.55, 0.18) * porch * night + spill(i.world, i.finish == TRACK);
    }
    if !interior && frame.pier.w > 0.0 {
        light += wharf(i.world);
    }
    let face = i.face;
    let pixel = max(length(fwidth(face.xy)), 0.0001);
    let edge = max(0.0, min(face.z - abs(face.x), face.w - abs(face.y)));
    let rim = 1.0 - smoothstep(0.0, 0.006 + 0.64 * pixel, edge);
    let grazing = pow(1.0 - clamp(dot(-view, n), 0.0, 1.0), 3.0);
    let ray = reflect(view, n);
    let sky_light = sky(ray);
    let fog = 1.0 - exp(-dist / frame.wind.z);
    var c = i.color * light;
    // Polar night: light off the snow still describes the edge of
    // black rubber and the silhouettes of the driver's controls.
    if !interior {
        c += frame.horizon.rgb * (0.045 + 0.084 * grazing) * night * (1.0 - shade.x);
    }
    if i.finish == BEACON {
        // The warm core is the real lens. Only its softly tapered skirt
        // is drawn here, behind intervening objects and lost in bad air.
        let q = face.xy / face.zw;
        let skirt = max(0.0, exp(-5.0 * dot(q, q)) - 0.007);
        let visible = (1.0 - fog) * (0.075 + 0.49 * night);
        return vec4<f32>(expose(vec3<f32>(2.7, 0.37, 0.043)), skirt * visible);
    } else if i.finish == DIAL {
        let radius = length(face.xy);
        let bevel = smoothstep(0.74, 1.0, radius);
        let glint = smoothstep(0.16, 0.29, face.y + 0.28 * face.x);
        c += sky_light * (0.038 * glint + 0.012) * (1.0 - bevel);
        c += night * vec3<f32>(0.048, 0.019, 0.005) * bevel;
    } else if i.finish == PANE || i.finish == WINDOW {
        // Hoarfrost survives at the cold seals, never across the driver's sight line.
        let lace = value_noise(round(face.xy * 185.0) * 0.45) * (1.0 - smoothstep(0.004, 0.014, pixel));
        let frost = 1.0 - smoothstep(0.001, face.w * (0.029 + 0.034 * lace), edge);
        let reflection = sky_light + vec3<f32>(0.33, 0.20, 0.09) * night;
        let tint = mix(reflection, vec3<f32>(0.82, 0.95, 1.0) * (0.15 + 1.5 * frame.horizon.rgb), frost);
        // Warm light scattered by the frost on the *outside* of a hut
        // pane. From inside the radio operator sees unimpeded polar air.
        let outward = i.finish == WINDOW && dot(n, p) > 0.0;
        let backlit = select(0.0, night, outward);
        let warm = vec3<f32>(1.8, 0.75, 0.24) * (0.74 + 0.24 * frost + 0.15 * face.y / face.w);
        let pane = mix(tint, warm, backlit);
        let opacity = 0.045 + 0.19 * grazing + 0.56 * frost;
        // Unresolved glass reads as a warm stripe. As the room becomes
        // legible the operator can see the benches through the clearer centre.
        let scatter = mix(0.15 + 0.42 * frost, 0.74, smoothstep(9.0, 44.0, dist));
        return vec4<f32>(expose(mix(pane, sky(view), fog)), mix(opacity, scatter, backlit));
    } else if i.finish == GLAZING {
        let skyline = smoothstep(-0.17, -0.09, ray.y);
        // Keep the cab behind dark glass legible. The sky dominates only
        // at a glancing angle; lit window panes carry their own light.
        c += sky_light * (0.032 + 0.095 * skyline + 0.42 * grazing) * (1.0 - 0.6 * rim);
    } else if i.finish == ENAMEL {
        let broad = smoothstep(-0.65, 0.74, ray.y);
        let coat = select(sky_light, light, interior);
        let sheen = 0.006 + 0.023 * broad + 0.047 * grazing;
        let bevel = rim * (1.0 - smoothstep(0.003, 0.021, pixel));
        let value = smoothstep(-0.8, 0.83, face.y / max(0.001, face.w));
        // Brush bands in the paint only; the printer's strokes are matte.
        let facet = value + (round(value * 6.0) / 6.0 - value) * 0.58;
        let lip = smoothstep(0.0, 0.85, face.y / max(face.w, 0.001));
        c *= 0.77 + 0.25 * facet;
        // A broken line of bare metal at the folded edge, never a
        // continuous outline. Lose the wear before it can sparkle.
        let wear = smoothstep(0.51, 0.81, value_noise(floor(face.xy * 120.0) * 0.36));
        let nick = wear * (1.0 - smoothstep(0.002, 0.008, pixel));
        c += coat * (sheen + bevel * (0.013 + 0.12 * lip + 0.19 * nick));
        if !interior {
            c += beam * pow(max(0.0, dot(ray, frame.sun.xyz)), 65.0) * 0.16;
        }
    } else if i.finish == SIDING {
        // Half-round flutes on sheet iron. Rain streaks trace back to the
        // ridge fasteners. Both are panel-local and fade before aliasing.
        let uv = select(face.xy, face.yx, abs(n.x) > 0.5);
        let ridge = uv.x * 5.25;
        let rust = value_noise(vec2<f32>(floor(ridge), floor(uv.y * 14.0) * 0.04));
        let flute = 0.5 + 0.5 * cos(ridge * 6.283);
        let close = 1.0 - smoothstep(0.048, 0.12, pixel);
        c *= 1.0 + (0.42 * flute - 0.21) * close;
        c = mix(c, light * vec3<f32>(0.17, 0.045, 0.012), close * smoothstep(0.65, 0.9, rust) * flute);
        c += sky_light * (0.025 + grazing * (0.16 + 0.15 * flute * close));
    } else if i.finish == TIMBER {
        let board = select(face.xy, face.yx, face.w > face.z);
        // Mill marks belong to a particular plank. Sample in eight mm
        // chips, fading to continuous grain before they become subpixel.
        let across = select(p.z - face.y, p.y - face.y, abs(n.z) > 0.5);
        let offset = select(0.0, select(across, p.y, abs(n.y) > 0.5), frame.hut.w > 0.0);
        let uv = mix(round(board * 125.0) / 125.0, board, smoothstep(0.002, 0.006, pixel)) + offset;

        let knot = value_noise(uv * vec2<f32>(2.0, 5.0));
        let cut = uv.y * 57.0 + 2.9 * knot;
        let late = smoothstep(0.46, 0.83, value_noise(vec2<f32>(uv.x * 2.0, cut)));
        let grain = mix(0.35, late, 1.0 - smoothstep(0.005, 0.020, pixel));
        c *= (0.98 + 0.16 * knot - grain * vec3<f32>(0.20, 0.28, 0.33)) * (1.0 - 0.24 * rim);
        c += light * (0.05 + 0.14 * grazing) * (1.0 - grain);
    } else if i.finish == WOOL {
        let nap = value_noise(round(face.xy * 170.0) * 0.52) - 0.5;
        c *= 0.94 + 0.43 * nap * (1.0 - smoothstep(0.003, 0.012, pixel));
        c += light * (0.019 + grazing * 0.18);
    }
    return vec4<f32>(expose(mix(c, sky(view), fog)), 1.0);
}
