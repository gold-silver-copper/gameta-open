// The ground: the world's colour for each kind of ground, with the detail of
// that ground drawn on top near the eye. Every detail is a height (metres)
// and a change of colour that averages out to nothing, faded out before its
// cells shrink to a few pixels, so the ground keeps its colour at a distance
// and never sparkles or streaks, at a glancing angle either. The heights tilt
// the normal through the screen-space slope of the height.

// Attributes are taken at the centroid: with multisampling an edge pixel's
// centre can lie off the triangle, and extrapolated normals can vanish.
struct TerrainOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) @interpolate(perspective, centroid) world: vec3<f32>,
    @location(1) @interpolate(perspective, centroid) normal: vec4<f32>,
    @location(2) @interpolate(perspective, centroid) colour: vec4<f32>,
    @location(3) @interpolate(perspective, centroid) flats: vec4<f32>,
    @location(4) @interpolate(perspective, centroid) rock: vec4<f32>,
};

@vertex
fn vs_main(
    @location(0) pos: vec3<f32>,
    @location(1) normal: vec4<f32>,
    @location(2) colour: vec4<f32>,
    @location(3) flats: vec4<f32>,
    @location(4) rock: vec4<f32>,
) -> TerrainOut {
    var out: TerrainOut;
    out.clip = frame.view_proj * vec4(pos, 1.0);
    out.world = pos;
    out.normal = normal;
    out.colour = colour;
    out.flats = flats;
    out.rock = rock;
    return out;
}

// The low scrub shrinks away as plants over these distances across the
// ground from the eye (plants.rs), and the ground takes it over as they do.
const SCRUB_FADE: f32 = 130.0;
const SCRUB_REACH: f32 = 170.0;

// Weight of a pattern with cells `cell` metres wide where one pixel covers
// `footprint` metres of ground: gone before a cell shrinks below about four
// pixels, so detail never sparkles, at a distance or at a glancing angle.
fn detail(cell: f32, footprint: f32) -> f32 {
    return 1.0 - smoothstep(0.12 * cell, 0.3 * cell, footprint);
}

// Two numbers in 0..1 for an integer cell, from one hash: integer
// multiplies are dear on some GPUs, and stones need many cells.
fn hash22(c: vec2<f32>) -> vec2<f32> {
    let i = vec2<u32>(bitcast<u32>(i32(c.x)), bitcast<u32>(i32(c.y)));
    var h = i.x * 0x8da6b343u ^ i.y * 0xd8163841u;
    h = (h ^ (h >> 16u)) * 0x7feb352du;
    h ^= h >> 15u;
    return vec2(f32(h & 0xffffu), f32(h >> 16u)) / 65536.0;
}

// The nearest and second nearest of a field of jittered points, in cells, and
// the nearest one's cell: stones, crack polygons and blocks are all made of it.
struct Cells {
    near: f32,
    second: f32,
    id: vec2<f32>,
    // From the nearest point to the sample, in cells.
    off: vec2<f32>,
};

fn cells(p: vec2<f32>) -> Cells {
    let i = floor(p);
    let f = p - i;
    var out = Cells(9.0, 9.0, i, vec2(0.0));
    for (var y = -1; y <= 1; y++) {
        for (var x = -1; x <= 1; x++) {
            let o = vec2(f32(x), f32(y));
            let r = f - o - hash22(i + o);
            let d = dot(r, r);
            if d < out.near {
                out.second = out.near;
                out.near = d;
                out.id = i + o;
                out.off = r;
            } else if d < out.second {
                out.second = d;
            }
        }
    }
    out.near = sqrt(out.near);
    out.second = sqrt(out.second);
    return out;
}

// What one kind of ground adds: height in metres and a colour factor.
struct Layer {
    h: f32,
    tint: vec3<f32>,
};

// Wind ripples: crests across the wind, a gentle slope facing it and a steep
// one in its lee, wandering and breaking up so no two lines run straight.
fn ripples(p: vec2<f32>, wavelength: f32, footprint: f32) -> f32 {
    let w = detail(wavelength, footprint);
    if w <= 0.0 { return 0.0; }
    let wind = frame.wind.xy;
    let side = vec2(-wind.y, wind.x);
    let wander = cell_noise(p / (wavelength * 9.0)) * 3.0 + cell_noise(p / (wavelength * 3.1)) * 0.6;
    let along = dot(p, wind) / wavelength + wander + 0.15 * sin(dot(p, side) / (wavelength * 4.0));
    let f = fract(along);
    let profile = select((1.0 - f) / 0.3, f / 0.7, f < 0.7);
    let crest = smoothstep(0.0, 1.0, profile);
    let broken = smoothstep(0.25, 0.6, cell_noise(p / (wavelength * 5.0) + 7.0));
    return (crest - 0.5) * broken * w;
}

// Pebbles: one in most cells, each its own size, height and tone.
// `fill` is how much of a cell a stone covers, `share` how many cells hold
// one. Returns the stone's height
// share in x, its tone in y and whether one lies here in z.
fn pebbles(p: vec2<f32>, cell: f32, fill: f32, share: f32, footprint: f32) -> vec3<f32> {
    let w = detail(cell, footprint);
    if w <= 0.0 { return vec3(0.0); }
    let c = cells(p / cell);
    let r = hash22(c.id + 3.0);
    let size = fill * mix(0.55, 1.0, r.x);
    // Stones are longer one way than the other.
    let stretch = c.off * vec2(1.0, 1.0 + 0.6 * r.y);
    let edge = length(stretch);
    let dome = sqrt(max(1.0 - (edge / size) * (edge / size), 0.0));
    let here = select(0.0, 1.0, fract(r.x * 7.31 + r.y * 3.17) < share);
    return vec3(dome * here * w, fract(r.y * 13.7), here * w);
}

// The many rocks a wash carries, by colour: pale granite, dark basalt,
// rusty sandstone, white quartz.
fn wash_stone(t: f32) -> vec3<f32> {
    if t < 0.35 { return vec3(1.15, 1.1, 1.05); }
    if t < 0.6 { return vec3(0.55, 0.55, 0.58); }
    if t < 0.85 { return vec3(1.05, 0.82, 0.66); }
    return vec3(1.45, 1.42, 1.38);
}

// A wash bed: rippled sand, gravel, and cobbles in some of it.
fn wash(p: vec2<f32>, d: f32) -> Layer {
    var out = Layer(0.0, vec3(1.0));
    if detail(0.22, d) <= 0.0 { return out; }
    let r = ripples(p, 0.09, d);
    out.h += 0.006 * r;
    out.tint *= 1.0 + 0.05 * r;
    let gravel = pebbles(p, 0.035, 0.42, 0.85, d);
    out.h += 0.006 * gravel.x;
    out.tint *= mix(vec3(1.0), wash_stone(gravel.y), 0.55 * gravel.x);
    // Cobbles lie scattered where the last flood dropped them, thicker in
    // some stretches, half buried in the sand.
    let patches = cell_noise(p / 4.0);
    let cobble = pebbles(p, 0.2, 0.38, 0.15 + 0.5 * smoothstep(0.4, 0.8, patches), d);
    let lift = cobble.x * cobble.z;
    out.h += 0.035 * lift;
    out.tint *= mix(vec3(1.0), wash_stone(cobble.y) * 0.95, smoothstep(0.0, 0.25, lift));
    return out;
}

// Desert pavement: a mosaic of stones packed tight, dark with varnish on top,
// pale silt between them.
fn pavement(p: vec2<f32>, d: f32) -> Layer {
    var out = Layer(0.0, vec3(1.0));
    let w = detail(0.05, d);
    // Seen from afar the mosaic is its own mean colour, which the world's
    // colour already is.
    if w <= 0.0 { return out; }
    let c = cells(p / 0.05);
    let gap = smoothstep(0.02, 0.12, c.second - c.near);
    let flat = smoothstep(0.0, 1.0, gap);
    let tone = cell_hash(c.id + 5.0);
    let varnish = mix(vec3(0.62, 0.55, 0.52), vec3(1.3, 1.08, 0.92), tone);
    out.tint = mix(vec3(1.8, 1.75, 1.6), varnish, flat);
    out.tint = mix(vec3(1.0), out.tint, w);
    out.h = 0.004 * flat * w;
    return out;
}

// A dry lake's crust: plates of clay parted by cracks, their edges curled
// up a little, with finer cracks inside the big plates.
fn playa(p: vec2<f32>, d: f32) -> Layer {
    var out = Layer(0.0, vec3(1.0));
    if detail(6.0, d) <= 0.0 { return out; }
    let mottle = cell_noise(p / 6.0) * 0.6 + cell_noise(p / 1.3) * 0.4;
    out.tint *= 0.94 + 0.12 * mottle * detail(1.3, d);
    let big = detail(0.9, d);
    if big > 0.0 {
        let c = cells(p / 0.9);
        let gap = c.second - c.near;
        // A crack never thinner than a pixel, so it does not sparkle; drawn
        // fainter as it widens to keep the ground's mean colour.
        let width = max(0.02, d / 0.9);
        let crack = 1.0 - smoothstep(0.0, width, gap);
        let shade = 0.02 / width;
        out.tint *= 1.0 - 0.55 * crack * min(shade, 1.0) * big;
        out.h += (0.006 * smoothstep(0.0, 0.3, 0.3 - gap) - 0.01 * crack) * big;
        let fine = detail(0.25, d);
        if fine > 0.0 {
            let f = cells(p / 0.25 + 31.0);
            let fwidth = max(0.03, d / 0.25);
            let small = 1.0 - smoothstep(0.0, fwidth, f.second - f.near);
            out.tint *= 1.0 - 0.25 * small * min(0.03 / fwidth, 1.0) * fine;
            out.h -= 0.003 * small * fine;
        }
    }
    return out;
}

// Wind-blown sand: smooth but for ripples.
fn dune(p: vec2<f32>, d: f32) -> Layer {
    let r = ripples(p, 0.12, d);
    let coarse = ripples(p * 0.37 + 13.0, 0.12, d * 0.37);
    return Layer(0.012 * r + 0.006 * coarse, vec3(1.0 + 0.04 * r));
}

// A bed's colour among the beds of soft rock: tan, grey-green, rust, cream.
fn bed_colour(t: f32) -> vec3<f32> {
    if t < 0.3 { return vec3(1.0, 0.95, 0.88); }
    if t < 0.5 { return vec3(0.86, 0.88, 0.84); }
    if t < 0.7 { return vec3(1.12, 0.86, 0.7); }
    if t < 0.85 { return vec3(1.18, 1.12, 1.0); }
    return vec3(0.75, 0.7, 0.66);
}

// Mudstone badlands: beds of different colours laid down one on another,
// and a crust of swollen clay. (The rills are the ground's own gullies.)
fn mudstone(p: vec3<f32>, face: vec2<f32>, d: f32) -> Layer {
    var out = Layer(0.0, vec3(1.0));
    let thick = 1.4;
    let bw = detail(thick * 2.0, d);
    if bw <= 0.0 { return out; }
    let warp = cell_noise(p.xz / 60.0) * 6.0 + cell_noise(p.xz / 9.0) * 0.6;
    let y = p.y + warp;
    let bed = floor(y / thick);
    let within = fract(y / thick);
    let colour = bed_colour(cell_hash(vec2(bed, 3.0)));
    // A thin harder bed stands out as a darker line at the top of some beds.
    let ledge = smoothstep(0.85, 0.95, within) * step(0.6, cell_hash(vec2(bed, 9.0)));
    out.tint = mix(vec3(1.0), colour * (1.0 - 0.25 * ledge), bw);
    let pw = detail(0.05, d);
    if pw > 0.0 {
        let c = cells(face / 0.05);
        out.h += 0.004 * (1.0 - c.near) * pw;
    }
    return out;
}

// Where rock detail is laid: on the axis planes the surface faces most, so a
// cliff is not streaked by a pattern drawn from above. (A frame turned with
// the slope would multiply its turning by coordinates kilometres long.)
// Returns each plane's share, for the planes facing x, y and z: a plane's
// share shrinks smoothly to nothing as it falls `ROCK_BLEND` behind the
// plane the surface faces most, so none is ever dropped while it shows.
const ROCK_BLEND: f32 = 0.12;

fn rock_shares(n: vec3<f32>) -> vec3<f32> {
    let m = abs(n);
    let gap = max(m - vec3(max(m.x, max(m.y, m.z)) - ROCK_BLEND), vec3(0.0));
    let w = gap * gap;
    return w / (w.x + w.y + w.z);
}

// Granite: coarse crystals, black mica and pale feldspar, over sheets
// parted by joints and streaked dark with varnish down the slope.
fn granite(face: vec2<f32>, d: f32) -> Layer {
    var out = Layer(0.0, vec3(1.0));
    // Joints part the rock into big rounded masses; only some open wide.
    let jw = detail(4.0, d);
    if jw > 0.0 {
        let c = cells(face / 4.0);
        let open_joint = smoothstep(0.3, 0.7, cell_noise(face / 6.0));
        let joint = 1.0 - smoothstep(0.0, max(0.025, d / 4.0), c.second - c.near);
        out.tint *= 1.0 - 0.3 * joint * open_joint * jw;
        out.h += 0.12 * smoothstep(0.0, 0.5, c.second - c.near) * jw;
    }
    let sw = detail(0.3, d);
    if sw > 0.0 {
        let streak = cell_noise(vec2(face.x / 0.3, face.y / 4.0));
        out.tint *= 1.0 - 0.25 * smoothstep(0.55, 0.9, streak) * sw;
    }
    // Feldspar in 12 mm crystals, flecked with 8 mm flakes of mica, each
    // faded at its own size.
    let cw = detail(0.012, d);
    if cw > 0.0 {
        let spar = cell_noise(face / 0.012);
        out.tint *= 1.0 + 0.2 * (spar - 0.5) * cw;
        out.h += 0.001 * spar * cw;
        let fw = detail(0.008, d);
        if fw > 0.0 {
            let mica = step(0.82, cell_hash(face / 0.008));
            out.tint *= mix(vec3(1.0), mix(vec3(1.15, 1.08, 1.03), vec3(0.35), mica), fw * 0.7);
        }
    }
    return out;
}

// Scree: angular blocks of the rock above, lying loose and tilted.
fn scree(face: vec2<f32>, d: f32) -> Layer {
    var out = Layer(0.0, vec3(1.0));
    let w = detail(0.25, d);
    if w <= 0.0 { return out; }
    let c = cells(face / 0.25);
    let top = smoothstep(0.0, 0.2, c.second - c.near);
    let tilt = hash22(c.id + 4.0) - 0.5;
    let slab = top * (0.6 + dot(c.off, tilt));
    out.h = 0.06 * slab * w;
    out.tint = mix(vec3(1.0), vec3(0.65 + 0.55 * cell_hash(c.id + 8.0)) * mix(0.6, 1.0, top), w);
    return out;
}

// Plain desert soil: grit, coarse sand and a few stones half sunk in it.
fn soil(p: vec2<f32>, d: f32) -> Layer {
    var out = Layer(0.0, vec3(1.0));
    let w = detail(0.2, d);
    if w <= 0.0 { return out; }
    out.tint *= 1.0 + 0.12 * (cell_noise(p / 0.2) - 0.5) * w;
    let gw = detail(0.02, d);
    if gw > 0.0 {
        let grit = cell_hash(p / 0.02);
        out.tint *= 1.0 + 0.22 * (grit - 0.5) * gw;
        out.h += 0.0015 * grit * gw;
    }
    let stones = pebbles(p, 0.08, 0.32, 0.25, d);
    out.h += 0.006 * stones.x;
    out.tint *= mix(vec3(1.0), wash_stone(stones.y) * 0.85, 0.5 * stones.x);
    return out;
}

// The kinds of rock detail, each laid on the planes of `rock_shares`.
const MUDSTONE: u32 = 0u;
const GRANITE: u32 = 1u;
const SCREE: u32 = 2u;

fn rock_on(kind: u32, p: vec3<f32>, face: vec2<f32>, d: f32) -> Layer {
    if kind == MUDSTONE { return mudstone(p, face, d); }
    if kind == GRANITE { return granite(face, d); }
    return scree(face, d);
}

// The detail of `kind`, blended over the planes it shows on.
fn rock_layer(kind: u32, p: vec3<f32>, shares: vec3<f32>, d: f32) -> Layer {
    var out = Layer(0.0, vec3(0.0));
    if shares.x > 0.0 {
        let l = rock_on(kind, p, p.zy, d);
        out = Layer(out.h + l.h * shares.x, out.tint + l.tint * shares.x);
    }
    if shares.y > 0.0 {
        let l = rock_on(kind, p, p.xz, d);
        out = Layer(out.h + l.h * shares.y, out.tint + l.tint * shares.y);
    }
    if shares.z > 0.0 {
        let l = rock_on(kind, p, p.xy, d);
        out = Layer(out.h + l.h * shares.z, out.tint + l.tint * shares.z);
    }
    return out;
}

@fragment
fn fs_main(in: TerrainOut) -> @location(0) vec4<f32> {
    let p = in.world;
    // The ground one pixel spans, along its longer side: long when seen edge on.
    let d = max(length(dpdx(p)), length(dpdy(p)));
    let n0 = normalize(in.normal.xyz);
    let base = pow(in.colour.rgb, vec3(2.2));
    let rock = in.colour.a;
    let wash_share = in.flats.x;
    let pave_share = in.flats.y;
    let playa_share = in.flats.z;
    let sand_share = in.flats.w;
    let scree_share = in.rock.x;
    // Beds show where rock is soft and bare, granite where it is hard and bare.
    let open = (1.0 - wash_share) * (1.0 - pave_share) * (1.0 - playa_share) * (1.0 - sand_share);
    let clay_share = in.rock.y * open * max(rock, 0.5);
    let crystal_share = in.rock.z * rock * open;
    let rocky = rock * open;

    // Patches of lighter and darker ground at every distance; the world's
    // own colours carry most of the variety.
    var tint = vec3(0.92 + 0.16 * (cell_noise(p.xz / 180.0) * 0.6 + cell_noise(p.xz / 37.0) * 0.4));
    var h = 0.0;
    // Patterns laid from above stretch down steep faces: loose ground does
    // not lie there anyway.
    let level = smoothstep(0.55, 0.8, n0.y);
    // What is left of the ground under the kinds that cover it is plain soil.
    let bare = (1.0 - rocky) * open * level;
    if bare > 0.02 {
        let l = soil(p.xz, d);
        h += l.h * bare;
        tint *= mix(vec3(1.0), l.tint, bare);
    }
    let wash_on = wash_share * level;
    if wash_on > 0.02 {
        let l = wash(p.xz, d);
        h += l.h * wash_on;
        tint *= mix(vec3(1.0), l.tint, wash_on);
    }
    let pave_on = pave_share * level;
    if pave_on > 0.02 {
        let l = pavement(p.xz, d);
        h += l.h * pave_on;
        tint *= mix(vec3(1.0), l.tint, pave_on);
    }
    let playa_on = playa_share * level;
    if playa_on > 0.02 {
        let l = playa(p.xz, d);
        h += l.h * playa_on;
        tint *= mix(vec3(1.0), l.tint, playa_on);
    }
    // Dune slip faces stand at 34°: sand keeps its ripples further up.
    let sand_on = sand_share * smoothstep(0.45, 0.7, n0.y);
    if sand_on > 0.02 {
        let l = dune(p.xz, d);
        h += l.h * sand_on;
        tint *= mix(vec3(1.0), l.tint, sand_on);
    }
    let shares = rock_shares(n0);
    if clay_share > 0.02 {
        let l = rock_layer(MUDSTONE, p, shares, d);
        h += l.h * clay_share;
        tint *= mix(vec3(1.0), l.tint, clay_share);
    }
    if crystal_share > 0.02 {
        let l = rock_layer(GRANITE, p, shares, d);
        h += l.h * crystal_share;
        tint *= mix(vec3(1.0), l.tint, crystal_share);
    }
    let rubble = rocky * scree_share;
    if rubble > 0.02 {
        let l = rock_layer(SCREE, p, shares, d);
        h += l.h * rubble;
        tint *= mix(vec3(1.0), l.tint, rubble);
    }
    // Other bare rock shows its layering.
    let layered = rocky * (1.0 - in.rock.z) * (1.0 - in.rock.y);
    if layered > 0.02 {
        let band = sin(p.y * 0.9 + cell_noise(p.xz / 25.0) * 6.0) * 0.5 + 0.5;
        tint *= mix(vec3(1.0), vec3(0.82 + 0.3 * band), layered * detail(7.0, d));
    }

    // Scrub too far off for the plants to be drawn: dark crowns, each with
    // its shadow on the side away from the sun, then their mean colour once
    // a pixel spans several. The plants shrink away as this comes in, so
    // between them they always cover the same share of the ground.
    let canopy = in.rock.w * smoothstep(SCRUB_FADE, SCRUB_REACH, distance(p.xz, frame.cam.xz));
    if canopy > 0.002 {
        let scrub = vec3(0.1, 0.1, 0.065) / max(base, vec3(0.02));
        let shadow_share = 0.6 * (1.0 - frame.sun_dir.y);
        let mean = mix(vec3(1.0), scrub, canopy) * (1.0 - 0.6 * min(canopy * shadow_share * 2.0, 0.5));
        let dw = detail(3.0, d);
        var near_look = vec3(1.0);
        if dw > 0.0 {
            let c = cells(p.xz / 3.0);
            let r = sqrt(canopy / PI) * mix(0.6, 1.4, cell_hash(c.id + 2.0));
            let edge = max(d / 3.0, 0.02);
            let crown = 1.0 - smoothstep(r - edge, r + edge, c.near);
            let away = normalize(vec2(-frame.sun_dir.x, -frame.sun_dir.z)) * r * 1.2 * shadow_share;
            let dark = 1.0 - smoothstep(r - edge, r + edge, length(c.off - away));
            near_look = mix(vec3(1.0 - 0.6 * dark * (1.0 - crown)), scrub, crown);
        }
        tint *= mix(mean, near_look, dw);
    }

    // The detail's height tilts the normal: its slope across the screen,
    // carried back onto the surface (Mikkelsen's surface gradient).
    let sx = dpdx(p);
    let sy = dpdy(p);
    let r1 = cross(sy, n0);
    let r2 = cross(n0, sx);
    let det = dot(sx, r1);
    let grad = sign(det) * (dpdx(h) * r1 + dpdy(h) * r2);
    let n = normalize(abs(det) * n0 - grad);
    // Cracks and the troughs of ripples, where the detail dips below the
    // surface, see less of the sky.
    let crevice = clamp(1.0 + h * 12.0, 0.6, 1.0);
    let seen = (1.0 - in.normal.w) * crevice;
    let albedo = clamp(base * tint, vec3(0.0), vec3(0.95));
    return vec4(shade_bumped(albedo, n, n0, p, 0.0, seen), 1.0);
}
