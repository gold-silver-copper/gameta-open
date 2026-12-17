// Ridgeline's field (`ridgeline.rs`): floating ranges on a body-centred
// lattice, ridged terrain over each and its root hanging under it.

const RIDGELINE_FOOT: f32 = 30.0;
const RIDGELINE_RIM: f32 = 24.0;

// The range of one head.
fn ridgeline_range(r: u32, h: Head, cell: f32) -> Sample {
    let scale = ridgeline_scale(r);
    let reach = ridgeline_reach(r);
    let relief = ridgeline_relief(r);
    let root = ridgeline_root(r);
    let sharp = ridgeline_sharp(r);
    let long = ridgeline_long(r);
    let wide = ridgeline_wide(r);
    let salt = ridgeline_salt(r);
    let basalt = ridgeline_basalt(r);
    let ridged = octaves_resolved(octaves_grown(Octaves(ridgeline_wavelength(r), ridgeline_octaves(r), ridgeline_gain(r), 0u, RIDGELINE_RIDGES), ridgeline_grow(r)), cell / scale);
    let rising = Octaves(ridged.wavelength, ridged.count, ridged.gain, ridgeline_rising(r), RIDGELINE_RIDGES);
    let hanging = Octaves(ridged.wavelength, ridged.count, ridged.gain, ridgeline_hanging(r), RIDGELINE_RIDGES);
    let local = h.local;
    // The ridges in the range's own frame, unscaled metres.
    let at = (h.centre.xz + local.xz) / scale;
    // Sharpened: the low ground flat, the crests thrown up to peaks.
    let crest = max((octaves_sum(r, rising, at, true) - sharp) / (1.0 - sharp), 0.0);
    let keel = max((octaves_sum(r, hanging, at, true) - sharp) / (1.0 - sharp), 0.0);
    let height = 0.6 + 0.4 * hash_cell(h.id, salt ^ 0x6Eu);
    // The range falls away to its rim, its peaks gathered along its spine.
    let angle = hash_cell(h.id, salt ^ 0xA1u) * PI;
    let axis = vec2<f32>(cos(angle), sin(angle));
    let flat = local.xz / scale;
    let u = dot(flat, axis) / long;
    let v = (flat.x * axis.y - flat.y * axis.x) / wide;
    let fall = max(1.0 - u * u - v * v, 0.0);
    let y = local.y / scale;
    let top = fall * RIDGELINE_FOOT + fall * fall * relief * height * crest - RIDGELINE_RIM;
    let bottom = fall * RIDGELINE_FOOT + fall * fall * root * keel - RIDGELINE_RIM;
    // Each height's steepest, a metre.
    let rise = (2.0 * RIDGELINE_FOOT + 4.0 * relief) / wide + relief * octaves_slope(rising) / (1.0 - sharp);
    let hang = (2.0 * RIDGELINE_FOOT + 4.0 * root) / wide + root * octaves_slope(hanging) / (1.0 - sharp);
    let steep = max(rise, hang);
    let lean = sqrt(1.0 + steep * steep);
    let envelope = max(max((sqrt(u * u + v * v) - 1.0) * wide, y - RIDGELINE_FOOT - relief), -RIDGELINE_FOOT - root - y);
    let d = max(max(y - top, -bottom - y) / lean, envelope) * scale;
    // Painted by height: the snowline over the rim, the root's tips under it.
    var tone: f32;
    if y > 0.0 {
        tone = 0.1 + 0.85 * clamp(y / (RIDGELINE_FOOT + relief * height), 0.0, 1.0);
    } else {
        tone = 0.1 + 0.4 * clamp(-y / (RIDGELINE_FOOT + root), 0.0, 1.0);
    }
    var glow = 0.0;
    if basalt && y > 0.0 {
        glow = clamp(1.0 - (tone - 0.1) / 0.1, 0.0, 1.0) * 0.8;
    }
    return Sample(max(d, length(local) - reach), tone, glow);
}

fn ridgeline_field(r: u32, p: vec3<f32>, cell: f32) -> Sample {
    let reach = ridgeline_reach(r);
    let salt = ridgeline_salt(r);
    let period = regions[r].frames[RIDGELINE_GRID].size.x;
    var nearest = AIR;
    for (var grid = 0u; grid < 2u; grid++) {
        let h = head_in(r, RIDGELINE_GRID, grid, p, period, salt, false, reach);
        nearest = head_join(nearest, ridgeline_range(r, h, cell), h);
    }
    return nearest;
}
