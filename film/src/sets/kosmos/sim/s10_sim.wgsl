// Scene 10 (pulsar): a millisecond pulsar's magnetosphere, 131,072 charges
// on the GPU. The star (radius RNS) spins about y; its magnetic dipole is
// tilted ALPHA from the spin axis. Inside the light cylinder (RL = c /
// Omega, where corotation would reach light speed) the plasma corotates and
// slides along the dipole's field lines, r = L sin^2(theta): lines that
// close inside RL hold trapped plasma bouncing pole to pole; lines that
// would close beyond it are open, and their charges stream out from the
// polar caps at near light speed, past RL into a wind that winds into a
// spiral as the star turns under it. Lengths in units where the star's
// radius is RNS = 0.12 and RL = 0.57 (a 1 ms pulsar: RL = 48 km, R = 10
// km). The spin is shown 500 times slower: one turn a beat (0.5 s).
// A: [L, psi, s, open], V: [speed, phase of the wind, brightness, 0].

const N: u32 = 131072u;
const RNS: f32 = 0.12;
const RL: f32 = 0.57;
const ALPHA: f32 = 0.6;

fn spin() -> f32 { return P[11]; }
fn magaxis(ph: f32) -> vec3<f32> { return vec3<f32>(sin(ALPHA) * cos(ph), cos(ALPHA), sin(ALPHA) * sin(ph)); }

// A point on the field line of shell L at magnetic azimuth psi, at
// magnetic colatitude th, in the magnetic frame (z along the dipole).
fn fline(L: f32, psi: f32, th: f32) -> vec3<f32> {
    let r = L * sin(th) * sin(th);
    return vec3<f32>(sin(th) * cos(psi), sin(th) * sin(psi), cos(th)) * r;
}
// From the magnetic frame to the world at spin phase ph.
fn toworld(q: vec3<f32>, ph: f32) -> vec3<f32> {
    // the magnetic z to world y, then tilt about x by ALPHA, then turn
    // about y so the axis lands on magaxis(ph)
    let w0 = vec3<f32>(q.x, q.z, q.y);
    let w = vec3<f32>(w0.x, w0.y * cos(ALPHA) - w0.z * sin(ALPHA), w0.y * sin(ALPHA) + w0.z * cos(ALPHA));
    let c = cos(ph - KPI * 0.5);
    let s = sin(ph - KPI * 0.5);
    return vec3<f32>(w.x * c - w.z * s, w.y, w.x * s + w.z * c);
}

@compute @workgroup_size(256)
fn init(@builtin(global_invocation_id) id: vec3<u32>) {
    touch();
    let i = id.x;
    if (i >= N) { return; }
    let open = rnd(i, 1u) < 0.45;
    var L = 0.0;
    if (open) { L = RL * (1.0 + 3.0 * rnd(i, 2u)); } else { L = mix(RNS * 1.15, RL * 0.98, pow(rnd(i, 2u), 0.7)); }
    let psi = rnd(i, 3u) * KTAU;
    A[i] = vec4<f32>(L, psi, rnd(i, 4u), select(0.0, 1.0, open));
    V[i] = vec4<f32>(0.3 + 0.7 * rnd(i, 5u), 0.0, rnd(i, 6u), 0.0);
}

@compute @workgroup_size(256)
fn draw(@builtin(global_invocation_id) id: vec3<u32>) {
    touch();
    let i = id.x;
    if (i >= N) { return; }
    var a = A[i];
    let vv = V[i];
    let dt = P[9];
    let ph = spin();
    let c = cam();
    let L = a.x;
    let psi = a.y;
    // where the line leaves the star: sin^2(th0) = RNS / L
    let th0 = asin(sqrt(clamp(RNS / L, 0.0, 1.0)));
    var p = vec3<f32>(0.0);
    var col = vec3<f32>(0.0);
    let hemi = select(1.0, -1.0, fract(f32(i) * 0.5) > 0.25);
    if (a.w < 0.5) {
        // trapped: bouncing between the footpoints, slow near the mirror
        a.z = fract(a.z + dt * vv.x * 0.35);
        let s = 0.5 - 0.5 * cos(a.z * KTAU);
        let th = mix(th0, KPI - th0, s);
        p = toworld(fline(L, psi, th), ph);
        let warm = smoothstep(RL, RNS, L);
        col = mix(vec3<f32>(0.1, 0.35, 0.5), vec3<f32>(0.4, 0.7, 1.0), warm) * 0.03;
    } else {
        // open: out from the polar cap along the line until it crosses the
        // light cylinder, then a wind lagging behind the turning star
        a.z = a.z + dt * vv.x * 0.6;
        if (a.z > 1.0) { a.z = fract(a.z); }
        let s = a.z;
        let thl = asin(sqrt(clamp(RL / L, 0.0, 1.0)));
        let thc = mix(th0, thl * 1.0, min(s * 2.5, 1.0));
        var th = thc;
        if (hemi < 0.0) { th = KPI - thc; }
        var q = fline(L, psi, th);
        let lagd = max(s * 2.5 - 1.0, 0.0);
        p = toworld(q, ph);
        if (lagd > 0.0) {
            // beyond RL: out at light speed, the field line it rode left
            // behind as the star turns (an Archimedean spiral)
            let rad = length(p) + lagd * RL * 3.0;
            let back = ph - lagd * 3.0 * 1.0;
            p = toworld(q, back) / max(length(q), 1e-4) * rad;
        }
        let cap = exp(-s * 6.0);
        col = mix(vec3<f32>(0.55, 0.45, 1.0), vec3<f32>(1.0, 0.9, 1.0), cap) * (0.035 + 0.1 * cap) * exp(-lagd * 0.7);
    }
    A[i] = a;
    splat(c, p, col * (0.6 + 0.8 * vv.z), 0.0, 0.003);
    if (i == 0u) {
        // the pulse: the beam (the open lines' cone round the magnetic
        // axis) sweeping over the observer's direction
        let obs = normalize(vec3<f32>(P[12], P[13], P[14]));
        let m = magaxis(ph);
        let ang = acos(clamp(dot(m, obs), -1.0, 1.0));
        let pulse = exp(-ang * ang / (0.12 * 0.12));
        hput(8u, ph);
        hput(9u, pulse);
        MT[0] = ang;
        MT[1] = pulse;
        MT[2] = floor(ph / KTAU);
        MT[3] = pulse;
        MT[4] = ph;
        MT[5] = RL / RNS;
        MT[6] = ALPHA;
        MT[7] = ang;
    }
}
