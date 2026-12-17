// Scene 01: druckkoerper. The pressure hull from inside: plating rolled to
// a cylinder, a T-section ring frame every half metre, a bulkhead with a
// round door every few metres; the camera flies down the boat, a frame
// passing on each beat, the upper starboard quarter open to the light;
// then the starboard side is cut away to show the sections end to end.

const T01_R: f32 = 1.2;
const T01_GAP: f32 = 0.5;
const T01_BH: f32 = 6.0;

var<private> t01_cutx: f32;

fn t01_cut(d: vec2f, p: vec3f) -> vec2f {
    // always open: the upper starboard quarter; later all of x > t01_cutx
    let c = -min(max(-p.x + 0.15, -p.y + 0.35), t01_cutx - p.x);
    return U2(max(d.x, c), select(d.y, 3.0, c > d.x - 0.004));
}

fn map_01(p: vec3f) -> vec2f {
    let rr = length(p.xy);
    let bound = max(rr - T01_R - 0.1, abs(p.z - 14.0) - 22.0);
    if (bound > 0.2) { return U2(bound, 0.0); }
    var r = U2(1e5, 0.0);
    // the plating
    let plate = abs(rr - T01_R - 0.03) - 0.03;
    r = un(r, t01_cut(U2(plate, 6.0), p));
    // the ring frames: web and inner flange
    let kz = p.z - T01_GAP * round(p.z / T01_GAP);
    let web = max(abs(rr - 1.09) - 0.11, abs(kz) - 0.015);
    let flange = max(abs(rr - 0.98) - 0.012, abs(kz) - 0.06);
    r = un(r, t01_cut(U2(min(web, flange), 0.0), p));
    // rivets along each frame's foot
    let rv = sector(p.xy, 48.0);
    let riv = length(vec3f(rv.x - T01_R, rv.y, abs(kz) - 0.05)) - 0.016;
    r = un(r, t01_cut(U2(riv, 7.0), p));
    // bulkheads with a round door, its brass frame
    let bz = p.z - T01_BH * round(p.z / T01_BH);
    let dq = vec2f(p.x, p.y + 0.05);
    let door = length(dq * vec2f(1.0, 0.8)) - 0.48;
    let bh = max(max(abs(bz) - 0.03, rr - T01_R), -door);
    r = un(r, t01_cut(U2(bh, 6.0), p));
    let dr = length(vec2f(length(dq * vec2f(1.0, 0.8)) - 0.5, bz)) - 0.045;
    r = un(r, t01_cut(U2(dr, 1.0), p));
    // the deck and the pipes and cables running aft
    let deck = max(sd_box(vec3f(p.x, p.y + 0.72, 0.0), vec3f(0.95, 0.02, 1.0)), rr - T01_R);
    r = un(r, U2(deck, 2.0));
    let pq = vec2f(p.x + 0.82, p.y - 0.12);
    let py = pq.y - 0.11 * clamp(round(pq.y / 0.11), -1.0, 1.0);
    r = un(r, U2(length(vec2f(pq.x, py)) - 0.035, 5.0));
    let cq = vec2f(p.x - 0.9, p.y + 0.1);
    let cy = cq.y - 0.07 * clamp(round(cq.y / 0.07), -2.0, 2.0);
    r = un(r, t01_cut(U2(length(vec2f(cq.x, cy)) - 0.025, 2.0), p));
    return r;
}

fn look_01() -> Look {
    let s = T / LEN;
    let out = smoothstep(0.62, 0.85, s);
    t01_cutx = mix(3.0, 0.0, smoothstep(0.55, 0.7, s));
    let z = B * T01_GAP - 1.0;
    let sway = 0.12 * sin(B * PI / 8.0);
    let inside = vec3f(sway, -0.05 + 0.05 * sin(B * PI / 4.0), z);
    let outside = vec3f(5.5, 2.2, z - 4.0);
    let eye = mix(inside, outside, out);
    let at = mix(inside + vec3f(-sway * 2.0, 0.0, 3.0), vec3f(0.0, -0.1, z + 1.5), out);
    var l = t00_look(eye, at);
    l.fov = mix(1.25, 0.95, out);
    return l;
}
