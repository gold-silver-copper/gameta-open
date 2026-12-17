// Things the simulation moves: meshes rebuilt in world space each frame. Either side of a
// thin part may face the eye.
//
// A colour's alpha says what the surface is made of (vehicles::draw::Surface): paint, plastic,
// rubber, cloth, metal, chrome, glass or a lamp. Each catches the sun with its own roughness,
// and metals tint their reflection of the sky with their colour. Alpha 255 is plain matte,
// lit exactly as the ground and plants are. SURFACES, ROUGH, METAL, LAMP and SHADOW_ONLY come
// from the vehicles crate's table (render/dynamic.rs writes them in front of this file).
struct BodyOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) @interpolate(perspective, centroid) world: vec3<f32>,
    @location(1) @interpolate(perspective, centroid) normal: vec3<f32>,
    @location(2) @interpolate(perspective, centroid) colour: vec3<f32>,
    @location(3) @interpolate(flat) surface: u32,
    // Where it is from GRAIN_ORIGIN: small numbers, so the grain keeps its precision far from
    // the world's origin.
    @location(4) @interpolate(perspective, centroid) local: vec3<f32>,
};

@vertex
fn vs_main(
    @location(0) pos: vec3<f32>,
    @location(1) normal: vec4<f32>,
    @location(2) colour: vec4<f32>,
) -> BodyOut {
    return body_out(pos, normal.xyz, colour);
}

// Meshes carried by bodies stay on the GPU in their body's frame and are placed by its pose
// this frame (moved.wgsl).
@vertex
fn vs_carried(
    @location(0) pos: vec3<f32>,
    @location(1) normal: vec4<f32>,
    @location(2) colour: vec4<f32>,
    @location(3) slot: u32,
) -> BodyOut {
    return body_out(carry(slot, pos, 1.0), carry(slot, normal.xyz, 0.0), colour);
}

// Skins and figures stay on the GPU too, bent by this frame's moves of their part, which start
// at the instance index.
@vertex
fn vs_bent(
    @location(0) pos: vec3<f32>,
    @location(1) normal: vec4<f32>,
    @location(2) colour: vec4<f32>,
    @location(3) bones: vec2<u32>,
    @location(4) share: f32,
    @builtin(instance_index) base: u32,
) -> BodyOut {
    let b = bend(base, pos, normal.xyz, bones, share);
    return body_out(b.pos, b.normal, colour);
}

fn body_out(pos: vec3<f32>, normal: vec3<f32>, colour: vec4<f32>) -> BodyOut {
    var out: BodyOut;
    out.clip = frame.view_proj * vec4(pos, 1.0);
    out.world = pos;
    // CPU, carried and bent vertices all come through here, so all carry it.
    out.local = pos - GRAIN_ORIGIN;
    out.normal = normal;
    out.colour = pow(colour.rgb, vec3(2.2));
    out.surface = u32(round(colour.a * 255.0));
    // What only casts a shadow (a walker's own head) is put outside the view here, so the scene
    // never draws it; the shadow pass draws these same triangles.
    if out.surface == SHADOW_ONLY { out.clip = vec4(2.0, 2.0, 2.0, 1.0); }
    return out;
}

// The sun's highlight off a surface of `rough`ness: GGX, with Smith's visibility. Scaled by pi
// to match diffuse light here, which leaves out Lambert's 1/pi.
fn highlight(n: vec3<f32>, v: vec3<f32>, l: vec3<f32>, rough: f32) -> f32 {
    let h = normalize(v + l);
    let a = rough * rough;
    let a2 = a * a;
    let nh = max(dot(n, h), 0.0);
    let nl = max(dot(n, l), 0.0);
    let nv = max(dot(n, v), 1e-3);
    let d = a2 / (PI * pow(nh * nh * (a2 - 1.0) + 1.0, 2.0));
    let k = a * 0.5;
    let vis = 0.25 / ((nl * (1.0 - k) + k) * (nv * (1.0 - k) + k));
    return PI * d * vis * nl;
}

// A surface's fine relief (vehicles::draw::Grain) at `p`: the normal it turns `n` to, and how
// much lighter or darker it makes the colour there. Laid out on the face's own axes: along it
// level, and up it (up the slope on a roof). Every term, colour as well as relief, fades to its
// average where a pixel's `footprint` reaches half its own size, so nothing sparkles far off.
// `p` is measured from GRAIN_ORIGIN, near the town, so it keeps its precision.
struct Grained {
    n: vec3<f32>,
    tint: f32,
};

// 1 where a pixel covers under a quarter of a detail `size` across, 0 from a half.
fn shown(size: f32, footprint: f32) -> f32 {
    return 1.0 - smoothstep(0.25 * size, 0.5 * size, footprint);
}

// Value noise with cells `size` across, centred on 0 and faded by the footprint.
fn patches(uv: vec2<f32>, size: f32, footprint: f32) -> f32 {
    return (cell_noise(uv / size) - 0.5) * shown(size, footprint);
}

fn grained(kind: u32, p: vec3<f32>, n: vec3<f32>, footprint: f32) -> Grained {
    var out = Grained(n, 1.0);
    if kind == GRAIN_NONE { return out; }
    let level = vec2(-n.z, n.x);
    var t = vec3(1.0, 0.0, 0.0);
    if length(level) > 0.2 { t = normalize(vec3(level.x, 0.0, level.y)); }
    let b = normalize(cross(t, n));
    let uv = vec2(dot(p, t), dot(p, b));
    if kind == GRAIN_PLASTER {
        // Dust washed down the wall by rare rain: faint streaks 40 cm apart.
        let streak = smoothstep(0.6, 0.9, cell_noise(vec2(uv.x * 2.5, uv.y * 0.12))) - 0.1;
        let walls = 1.0 - abs(n.y);
        out.tint = 1.0 + patches(uv, 1.4, footprint) * 0.24 + patches(uv, 0.32, footprint) * 0.12
            - 0.07 * streak * walls * shown(0.4, footprint);
        let s = noise_slope(uv * 14.0) * 0.03 * shown(0.07, footprint);
        out.n = normalize(n - t * s.x - b * s.y);
    } else if kind == GRAIN_RIBS {
        let ribs = shown(0.076, footprint);
        let phase = uv.x * 6.2832 / 0.076;
        out.n = normalize(n + t * sin(phase) * 0.45 * ribs);
        out.tint = 1.0 - 0.05 * cos(phase) * ribs + patches(uv, 1.25, footprint) * 0.16;
    } else if kind == GRAIN_COURSES {
        let row = floor(uv.y / 0.2);
        let x = uv.x + 0.2 * (row - 2.0 * floor(row * 0.5));
        let block = vec2(floor(x / 0.4), row);
        let to_joint = min(
            min(fract(uv.y / 0.2), 1.0 - fract(uv.y / 0.2)) * 0.2,
            min(fract(x / 0.4), 1.0 - fract(x / 0.4)) * 0.4,
        );
        let courses = shown(0.2, footprint);
        let joint = (1.0 - smoothstep(0.005, 0.005 + footprint, to_joint)) * courses;
        out.tint = (1.0 + (cell_hash(block) - 0.5) * 0.1 * courses) * (1.0 - 0.18 * joint)
            + patches(uv, 1.1, footprint) * 0.16;
    } else if kind == GRAIN_BOARDS {
        // Boards standing side by side, 15 cm wide, each its own shade, grain along them.
        let s = fract(uv.x / 0.15);
        let board = floor(uv.x / 0.15);
        let boards = shown(0.15, footprint);
        let gap = (1.0 - smoothstep(0.0, 0.04 + footprint / 0.15, min(s, 1.0 - s))) * boards;
        let grain = cell_noise(vec2(uv.x * 60.0, uv.y * 1.5)) - 0.5;
        out.tint = 1.0 + (cell_hash(vec2(board, 7.0)) - 0.5) * 0.18 * boards
            + grain * 0.16 * shown(0.017, footprint) - 0.3 * gap;
    } else if kind == GRAIN_TILES {
        // Half-round tiles in rows down the slope, 22 cm across, courses 32 cm apart.
        let tiles = shown(0.22, footprint);
        let phase = uv.x * 6.2832 / 0.22;
        let course = fract(uv.y / 0.32);
        let tile = vec2(floor(uv.x / 0.22), floor(uv.y / 0.32));
        out.n = normalize(n + t * sin(phase) * 0.6 * tiles);
        let lip = (1.0 - smoothstep(0.0, 0.12, course)) * tiles - 0.06 * tiles;
        out.tint = (1.0 + (cell_hash(tile) - 0.5) * 0.22 * tiles) * (1.0 - 0.3 * lip)
            - 0.06 * cos(phase) * tiles;
    } else if kind == GRAIN_GRAVEL {
        // Specks 2.2 cm across, gone by the time a pixel covers half of one.
        let speck = cell_hash(floor(uv * 45.0)) - 0.5;
        out.tint = 1.0 + speck * 0.45 * shown(0.022, footprint) + patches(uv, 2.0, footprint) * 0.28;
    }
    return out;
}

@fragment
fn fs_main(in: BodyOut, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    // How much of the surface a pixel covers here, taken before any branching.
    let footprint = length(fwidth(in.local));
    var n = normalize(in.normal);
    if !front { n = -n; }
    if in.surface >= SURFACES {
        return vec4(shade(in.colour, n, in.world, 0.0), 1.0);
    }
    if in.surface == LAMP {
        return vec4(apply_haze(in.colour * 6.0, in.world), 1.0);
    }
    // Copied into variables: WGSL indexes constant arrays only by constants.
    var roughs = ROUGH;
    var metals = METAL;
    var grains = GRAIN;
    let rough = roughs[in.surface];
    let metal = metals[in.surface];
    let solid = n;
    let g = grained(grains[in.surface], in.local, n, footprint);
    n = g.n;
    let albedo = in.colour * g.tint;
    let v = normalize(frame.cam.xyz - in.world);
    let sun = frame.sun_dir.xyz;
    let lit = sunlit(in.world, solid);
    // Reflectance head-on, and towards grazing (Schlick), less for rough surfaces.
    let f0 = mix(vec3(0.04), albedo, metal);
    let nv = max(dot(n, v), 0.0);
    let grazing = pow(1.0 - nv, 5.0);
    let fresnel = f0 + (max(vec3(1.0 - rough), f0) - f0) * grazing;
    // Diffuse: as the ground is lit, for what the surface does not reflect.
    let ground = land_light();
    let ambient = ambient_light(n, 1.0, lit);
    let ndl = max(dot(n, sun), 0.0);
    let diffuse = albedo * (1.0 - metal) * (frame.sun_colour.rgb * ndl * lit + ambient);
    // The sun's highlight, and the sky (or the lit ground below) seen in the surface, blurred
    // towards the light all round as the surface roughens.
    let spec = frame.sun_colour.rgb * highlight(n, v, sun, max(rough, 0.04)) * lit;
    let r = reflect(-v, n);
    let seen = select(ground, sky_colour(r), r.y > 0.0);
    let around = mix(ground, frame.sky_light.rgb, r.y * 0.5 + 0.5);
    let env = mix(seen, around, rough * rough);
    let colour = diffuse * (1.0 - fresnel * (1.0 - metal)) + fresnel * (spec + env);
    return vec4(apply_haze(colour, in.world), 1.0);
}
