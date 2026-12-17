// THE DUB STAGE: TERMINAL COLLECTIVE's lab with the music on. Every
// machine on the long desk as in the film's finale (scene_09), each screen
// a visualizer of its own (`art`, grid 200 + slot):
//   Tek 4014 (5)  the waveform as storage-tube vectors, the last frames'
//                 traces fading, the bass bowing the trace with the wub
//   VT100 (0)     the spectrum in characters (screens.rs)
//   PET (2)       the spectrum as PETSCII blocks, mirrored from the middle
//   3278 (4)      the bands as a list of green bars and a log (screens.rs)
//   VT220 (3)     a waterfall of the bands in ASCII shades, lit by the lead
//   ADM-3A (1)    the drum pattern, a step a sixteenth (screens.rs)
//   Teletype      a line a beat on its paper (screens.rs, grid 7)
// The parts each move their own thing: the kick the lamp and the haze, the
// snare tears the screens, the bass bends the Tek's trace and the room's
// light, the lead lights the VT220, the pads the sky in the window.
// The camera is the shot's (cut.rs): `au.shot.x` names it, T and LEN are
// the shot's own seconds.

struct Au {
    // the song's beat, its bpm, seconds of wall clock, the song's hue
    clock: vec4<f32>,
    // kick, snare, bass, lead (0..1)
    hits: vec4<f32>,
    // pads, build (0..1), the drop's flash, the section's energy
    mood: vec4<f32>,
    // camera, its variation (0..1), the section's kind, beats since it began
    shot: vec4<f32>,
    // the wub's LFO, the camera's shake, the Tek's erase flash, 1 in a drop
    more: vec4<f32>,
    bands: array<vec4<f32>, 6>,
    // the last 8 frames' waveforms, 128 samples each, newest first
    waves: array<vec4<f32>, 256>,
    // the bands' history, a row a sixteenth, 32 rows of 24, newest first
    spec: array<vec4<f32>, 192>,
};
@group(0) @binding(5) var<uniform> au: Au;

// Component i of q (a switch, not an index into a vector: what every
// backend builds the same).
fn comp4(q: vec4<f32>, i: i32) -> f32 {
    switch i {
        case 0: { return q.x; }
        case 1: { return q.y; }
        case 2: { return q.z; }
        default: { return q.w; }
    }
}
fn band(i: i32) -> f32 {
    let k = clamp(i, 0, 23);
    return comp4(au.bands[k / 4], k % 4);
}
fn wave(h: i32, i: i32) -> f32 {
    let k = clamp(h, 0, 7) * 128 + clamp(i, 0, 127);
    return comp4(au.waves[k / 4], k % 4);
}
fn spec(r: i32, b: i32) -> f32 {
    let k = clamp(r, 0, 31) * 24 + clamp(b, 0, 23);
    return comp4(au.spec[k / 4], k % 4);
}

const D_ASR: vec3<f32> = vec3<f32>(-3.05, -0.74, 0.05);
const D_TEK: vec3<f32> = vec3<f32>(-2.30, -0.74, 0.0);
const D_ADM: vec3<f32> = vec3<f32>(-1.30, 0.0, 0.0);
const D_PET: vec3<f32> = vec3<f32>(0.68, 0.0, 0.03);
const D_IBM: vec3<f32> = vec3<f32>(-0.65, 0.0, -0.15);
const D_IBM_KB: vec3<f32> = vec3<f32>(-0.65, 0.0, 0.30);
const D_VT100: vec3<f32> = vec3<f32>(0.0, 0.0, -0.08);
const D_VT220: vec3<f32> = vec3<f32>(1.32, 0.0, -0.12);
const D_LK201: vec3<f32> = vec3<f32>(1.32, 0.0, 0.17);

fn map_dub(p: vec3<f32>) -> vec2<f32> {
    var res = lab(p, 1.75, 0.45, NO_CHAIR);
    res = un(res, asr33(local(p, D_ASR, 0.30), 7));
    res = un(res, tek4014(local(p, D_TEK, 0.25), 45.0));
    res = un(res, adm3a(p - D_ADM, 41.0));
    res = un(res, pet(p - D_PET, 42.0));
    res = un(res, ibm3278(p - D_IBM, 44.0));
    res = un(res, ibm_kb(p - D_IBM_KB));
    res = un(res, vt100(p - D_VT100, 40.0));
    res = un(res, vt100_kb(p - D_VT100 - VT100_KB_AT));
    res = un(res, vt220(p - D_VT220, 43.0));
    res = un(res, lk201(p - D_LK201));
    return res;
}

// How bright the tubes are: brighter as the music is, every one at full
// in a drop; the VT220 follows the lead.
fn tube(k: i32) -> f32 {
    let base = 0.7 + 0.3 * au.mood.w + 0.2 * au.more.w;
    if (k == 3) { return 0.3 + 1.0 * au.hits.w + 0.2 * au.more.w; }
    return base;
}

fn screen_dub(k: i32) -> Screen {
    switch k {
        case 0: { return placed(vt100_screen(200, tube(0)), D_VT100, 0.0); }
        case 1: { return placed(adm3a_screen(201, tube(1)), D_ADM, 0.0); }
        case 2: { return placed(pet_screen(202, tube(2)), D_PET, 0.0); }
        case 3: { return placed(vt220_screen(203, tube(3)), D_VT220, 0.0); }
        case 4: { return placed(ibm3278_screen(204, tube(4)), D_IBM, 0.0); }
        default: {
            var s = placed(tek_screen(tube(5)), D_TEK, 0.25);
            s.grid = 205;
            return s;
        }
    }
}

fn decal_dub(p: vec3<f32>, m: f32) -> vec4<f32> {
    var d = vec4<f32>(0.0);
    if (p.x < -1.9) {
        d += asr_decal(local(p, D_ASR, 0.30), m, 7) + tek_decal(local(p, D_TEK, 0.25), m);
    } else if (p.x < -0.98) {
        d += adm3a_decal(p - D_ADM, m);
    } else if (p.x < -0.32) {
        d += ibm3278_decal(p - D_IBM, m) * select(1.0, 0.0, m > 29.5 && m < 31.5)
            + ibm3278_decal(p - D_IBM_KB, m) * select(0.0, 1.0, m > 29.5 && m < 31.5);
    } else if (p.x < 0.34) {
        d += vt100_decal(p - D_VT100, m) + vt100_kb_decal(p - D_VT100 - VT100_KB_AT, m);
    } else if (p.x < 1.0) {
        d += pet_decal(p - D_PET, m);
    } else {
        d += vt220_decal(p - D_VT220, m) + lk201_decal(p - D_LK201, m);
    }
    return vec4<f32>(d.xyz, min(d.w, 1.0));
}

// ---------- the camera ----------

// A colour round the hue wheel.
fn hue_col(h: f32) -> vec3<f32> {
    return 0.5 + 0.5 * cos(TAU * (h + vec3<f32>(0.0, 0.33, 0.67)));
}

// Where the Teletype's paper is, as a screen for the camera to look at.
fn paper_spot() -> Screen {
    let c = D_ASR + turn(vec3<f32>(-0.03, 0.97, -0.08), 0.30);
    let n = turn(normalize(vec3<f32>(0.0, 0.35, 1.0)), 0.30);
    return Screen(c, n, vec3<f32>(0.0, 1.0, 0.0), vec2<f32>(0.11, 0.08), vec3<f32>(1.0, 0.8, 0.5), 7, 0.0, 1.0);
}

fn look_dub() -> Look {
    let cam = i32(au.shot.x + 0.5);
    let v = au.shot.y;
    let k = clamp(T / max(LEN, 0.01), 0.0, 1.0);
    let build = au.mood.y;
    let kick = au.hits.x;
    let bass = au.hits.z;
    let drop = au.more.w;
    // which way this shot drifts
    let dir = select(-1.0, 1.0, fract(v * 7.0) > 0.5);
    var eye = vec3<f32>(0.0);
    var at = vec3<f32>(0.0);
    var fov = 0.7;
    var subject = screen_dub(0);
    if (cam == 0) {
        // the whole wall, from the room: drifting sideways, nearer in a build
        let x = -0.85 + (v - 0.5) * 1.4 + dir * (k - 0.5) * 0.5;
        eye = vec3<f32>(x, 0.45 + v * 0.35, 3.7 - build * 1.4);
        at = vec3<f32>(-0.85 + (v - 0.5) * 0.4, 0.05, -0.2);
        fov = 0.78;
        subject = screen_dub(i32(v * 5.0) % 5);
    } else if (cam == 1) {
        // along the desk at the screens' height, at a walk
        let travel = min(LEN * u.bpm / 60.0 / 32.0, 1.0) * 2.6;
        let x0 = mix(-2.9, 1.2, v);
        let x = clamp(x0 + dir * (k - 0.5) * travel, -3.0, 1.4);
        eye = vec3<f32>(x, 0.3, 1.2 - build * 0.4);
        at = vec3<f32>(x + 0.3 * dir, 0.12, -0.15);
        fov = 0.66;
        var order = array<i32, 5>(1, 4, 0, 2, 3);
        let near = clamp(i32(round((x + 1.3) / 0.65)), 0, 4);
        subject = screen_dub(order[near]);
        if (x < -1.8) { subject = screen_dub(5); }
    } else {
        // close on one machine: off to a side, a little above, pushing in
        var s = screen_dub(5);
        var dist = 1.05;
        switch cam {
            case 3: { s = screen_dub(0); dist = 0.55; }
            case 4: { s = screen_dub(2); dist = 0.5; }
            case 5: { s = screen_dub(4); dist = 0.62; }
            case 6: { s = screen_dub(3); dist = 0.55; }
            case 7: { s = screen_dub(1); dist = 0.55; }
            case 8: { s = paper_spot(); dist = 0.75; }
            default: {}
        }
        let rt = normalize(cross(s.up, s.n));
        let a = (v - 0.5) * 1.1 + dir * (k - 0.5) * 0.3;
        let lift = 0.08 + 0.25 * fract(v * 3.7);
        let out = normalize(s.n * cos(a) + rt * sin(a) + vec3<f32>(0.0, lift, 0.0));
        dist *= mix(1.1, 0.9, k) * (1.0 - 0.4 * build);
        eye = s.c + out * dist;
        at = s.c - rt * sin(a) * 0.05 * dist;
        fov = 0.62;
        subject = s;
        // the paper has no light of its own: the Tek beside it lights it
        if (cam == 8) { subject = screen_dub(5); }
    }
    // the kick shakes the camera, in a drop
    let shake = au.more.y;
    let tt = au.clock.z;
    let jolt = vec3<f32>(sin(tt * 71.0), sin(tt * 53.0 + 1.0), sin(tt * 61.0 + 2.0)) * shake;
    eye += jolt;
    at += jolt * 0.4;
    var l = night(eye, at, subject);
    l.fov = fov * (1.0 - 0.12 * build);
    l.roll = sin(au.clock.x * PI * 0.25) * 0.04 * build + jolt.x * 1.5;
    l.aperture = select(0.02, 0.0, cam <= 1);
    // the kick: the lamp and the haze
    l.key_col = l.key_col * (0.45 + 1.6 * kick);
    BULB = vec3<f32>(0.3 + 1.6 * kick);
    l.haze = 0.3 + 0.25 * kick + 0.3 * build + 0.1 * drop;
    // the bass: the screen's light on the room swells and sways with the wub
    let rt = normalize(cross(subject.up, subject.n));
    l.glow_pos = l.glow_pos + rt * (au.more.x - 0.5) * 0.3 * bass;
    l.glow_col = subject.phos * subject.power * (0.2 + 0.25 * bass + 0.1 * build);
    l.amb = l.amb * (1.0 + bass) + vec3<f32>(0.008, 0.0, 0.014) * bass;
    // the pads: the night in the window glows the song's colour
    SKY = vec3<f32>(1.0) + au.mood.x * 5.0 * hue_col(au.clock.w);
    l.exposure = 1.0 + 0.8 * au.mood.z + 0.1 * build;
    return l;
}

// ---------- the screens' pictures ----------

// The PET: 40 x 25 cells of 8 x 8 dots; the bands as columns of PETSCII
// blocks mirrored from the middle (the bass there), filled solid, checked
// or striped by height, the top cell an eighth-block; a marquee of blocks
// along the top row; reverse video on a drop's kicks.
fn petscii(tuv: vec2<f32>) -> f32 {
    let c = floor(tuv * vec2<f32>(40.0, 25.0));
    let f = fract(tuv * vec2<f32>(40.0, 25.0));
    let px = floor(f * 8.0);
    let level = 24.0 - c.y;
    var lit = 0.0;
    if (c.y < 1.0) {
        // the marquee: a block a cell, scrolling with the sixteenths
        let h = hash1(c.x + floor(au.clock.x * 4.0) * 3.0);
        let kind = i32(h * 4.0);
        if (kind == 0) { lit = 1.0; }
        if (kind == 1) { lit = step(4.0, px.y); }
        if (kind == 2) { lit = f32((i32(px.x) + i32(px.y)) % 2); }
    } else {
        let b = i32(abs(c.x - 19.5) * 1.2);
        let h = band(b) * 22.0 * (0.8 + 0.4 * au.hits.x);
        if (level + 1.0 <= floor(h)) {
            lit = 1.0;
            if (level > 14.0) { lit = f32((i32(px.x) + i32(px.y)) % 2); }
            else if (level > 8.0) { lit = step(px.x, 5.5) * step(0.5, px.x); }
        } else if (level < h) {
            lit = step(7.0 - px.y, fract(h) * 8.0);
        }
    }
    let flip = step(0.6, au.hits.x) * au.more.w;
    lit = mix(lit, 1.0 - lit, flip);
    // each dot a soft square on its scan line
    let dot = 0.75 + 0.25 * cos((fract(f.y * 8.0) - 0.5) * PI);
    return lit * dot * 0.45;
}

// The VT220: the bands' last 22 sixteenths as a waterfall of ASCII shades
// (" .:-=+*#%@"), the newest at the top under the heading line.
fn shade_char(v: f32) -> u32 {
    let k = clamp(i32(v * 10.0), 0, 9);
    var chars = array<u32, 10>(32u, 46u, 58u, 45u, 61u, 43u, 42u, 35u, 37u, 64u);
    return chars[k];
}

fn waterfall(tuv: vec2<f32>) -> f32 {
    let cells = tuv * vec2<f32>(80.0, 24.0);
    let c = floor(cells);
    if (c.y < 2.0) { return 0.0; }
    let row = i32(c.y) - 2;
    let x = (c.x + 0.5) / 80.0 * 23.0;
    let b0 = i32(floor(x));
    let v = mix(spec(row, b0), spec(row, b0 + 1), fract(x));
    let ch = shade_char(pow(v, 2.4));
    let d = fract(cells) * vec2<f32>(6.0, 11.0);
    let lit = glyph_dot(ch, i32(d.x), i32(d.y) - 1);
    let o = fract(d) - 0.5;
    return lit * exp(-o.x * o.x * 1.5 - o.y * o.y * 5.0) * 1.2;
}

// The Tek: a point of the trace of frame h (0 the newest), the bass
// bowing it as the wub swings.
fn tek_pt(h: i32, i: i32) -> vec2<f32> {
    let x = f32(i) / 127.0;
    let bow = au.hits.z * 0.22 * sin(PI * x) * (au.more.x * 2.0 - 1.0);
    return vec2<f32>((0.06 + x * 0.88) * 1.357, 0.55 - wave(h, i) * 0.3 + bow);
}

fn tek_scope(uv: vec2<f32>, px: f32) -> f32 {
    let q = vec2<f32>(uv.x * 1.357, uv.y);
    let fi = clamp((uv.x - 0.06) / 0.88, 0.0, 1.0) * 127.0;
    let i0 = i32(floor(fi));
    let w = max(0.004, px * 1.3);
    var ink = 0.0;
    var fade = 1.0;
    for (var h = 0; h < 8; h++) {
        var d = 1e3;
        for (var j = -2; j <= 2; j++) {
            let a = tek_pt(h, i0 + j);
            let b = tek_pt(h, i0 + j + 1);
            let pa = q - a;
            let ba = b - a;
            let t = clamp(dot(pa, ba) / max(dot(ba, ba), 1e-8), 0.0, 1.0);
            d = min(d, length(pa - ba * t));
        }
        ink += exp(-(d * d) / (w * w)) * fade;
        fade *= 0.55;
    }
    // the storage tube's green flood, the erase's flash on a new section
    return min(ink, 1.6) + 0.05 + au.more.z * 0.9;
}

// Screen k's picture at uv (0..1 across the raster, y down), a pixel `px`
// of uv: what its machine shows, the snare tearing it, a build flickering
// it faster as it rises.
fn art(k: i32, uv0: vec2<f32>, px: f32) -> f32 {
    var uv = uv0;
    let snare = au.hits.y;
    let fr = floor(au.clock.z * 30.0);
    let row = floor(uv.y * 18.0 + hash1(fr) * 5.0);
    let tear = step(1.0 - snare * 0.55, hash1(row + fr * 1.3 + f32(k) * 7.0));
    uv.x += (hash1(row * 2.1 + fr) - 0.5) * 0.16 * snare * tear;
    let build = au.mood.y;
    let rate = mix(1.0, 16.0, build * build);
    let flick = 1.0 - build * 0.5 * step(0.5, fract(au.clock.x * rate + f32(k) * 0.37));
    let tuv = (uv - 0.05) / 0.9;
    let inside = all(tuv >= vec2<f32>(0.0)) && all(tuv <= vec2<f32>(1.0));
    var v = 0.0;
    if (k == 5) {
        v = tek_scope(uv, px);
    } else if (inside && k == 2) {
        v = petscii(tuv);
    } else if (inside && k == 3) {
        v = waterfall(tuv);
    }
    // every screen's text: the whole picture of the text ones, the
    // headings of the drawn ones
    if (inside && k != 2) { v += crt_text(k, tuv); }
    return v * flick;
}
