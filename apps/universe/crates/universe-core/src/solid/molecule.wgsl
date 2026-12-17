// A molecule as the model holds it: D(0) atoms, each at D(16 + 6i..): x, y, z,
// radius, material, the size of its partial charge (0..1, a glow); D(1) bonds at
// D(64 + 4j..): the two atoms' indices, the order, the radius; D(2) electron
// domains at D(96 + 4k..): a direction (unit) and a length, drawn as glowing
// lobes from atom 0 (a bond of order 0 is a coil spring); D(7) arrows at D(120 + 8a..): from xyz, to xyz, kind (0 a
// bond's dipole, 1 the net moment). With D(3) = ±1 an electron shared by two
// protons on the x axis D(4) apart: ψ = ψ1s(r_a) ± ψ1s(r_b), its ψ1s at D(5)
// samples out to D(6) (D(200 + i), over its largest), drawn as a glowing cloud
// coloured by ψ's sign. The floor lies at D(8); everything solid lies within
// D(9) of the origin. With D(10) > 0 a panel stands behind: a curve of D(10)
// samples at D(340 + k) (0..1 up), a ball on it at D(11), D(12) (0..1 across, up).

const MOL_ATOMS: i32 = 16;
const MOL_BONDS: i32 = 64;
const MOL_LOBES: i32 = 96;
const MOL_ARROWS: i32 = 120;
const MOL_PSI: i32 = 200;
const MOL_CURVE: i32 = 340;
const MOL_PANEL: vec3<f32> = vec3<f32>(0.0, 0.9, -2.6);
const MOL_PANEL_HALF: vec3<f32> = vec3<f32>(2.0, 0.85, 0.03);

fn mol_atom(i: i32) -> vec3<f32> { return vec3<f32>(D(MOL_ATOMS + 6 * i), D(MOL_ATOMS + 6 * i + 1), D(MOL_ATOMS + 6 * i + 2)); }

fn mol_arrow(p: vec3<f32>, a: vec3<f32>, b: vec3<f32>, r: f32) -> f32 {
    let ab = b - a;
    let len = length(ab);
    if (len < 1e-4) { return 1e3; }
    let dir = ab / len;
    let head = min(0.22, len * 0.45);
    let shaft = sd_capsule(p, a, b - dir * head, r);
    // The head: a cone from b back along the shaft.
    let q = p - b;
    let along = -dot(q, dir);
    let across = length(q + dir * along);
    let rad = r * 3.2 * clamp(along / head, 0.0, 1.0);
    var cone = max(across - rad, -along);
    cone = max(cone, along - head);
    return min(shaft, cone * 0.7);
}

// A coil spring from a to b: `turns` turns of radius `rad`, its wire `wire` thick.
fn mol_coil(p: vec3<f32>, a: vec3<f32>, b: vec3<f32>, rad: f32, wire: f32, turns: f32) -> f32 {
    let ab = b - a;
    let len = max(length(ab), 1e-4);
    let ax = ab / len;
    let side = normalize(cross(ax, select(vec3<f32>(0.0, 1.0, 0.0), vec3<f32>(0.0, 0.0, 1.0), abs(ax.y) > 0.9)));
    let up = cross(ax, side);
    let q = p - a;
    let x = dot(q, ax);
    let y = dot(q, side);
    let z = dot(q, up);
    let pitch = len / turns;
    let x0 = atan2(z, y) / TAU * pitch;
    let k = round((x - x0) / pitch);
    let dx = x - x0 - k * pitch;
    var d = length(vec2<f32>(length(vec2<f32>(y, z)) - rad, dx)) - wire;
    d = max(d, max(-x, x - len));
    return d * 0.6;
}

fn map_molecule(p: vec3<f32>) -> vec2<f32> {
    var o = U2(p.y - D(8), 0.0);
    if (D(10) > 0.5) {
        o = un(o, U2(sd_box(p - MOL_PANEL, MOL_PANEL_HALF), 14.0));
    }
    // Far from every atom, bond and arrow: no nearer than the ball round them all (D(9)).
    let bound = length(p) - D(9);
    if (bound > 0.2) { return un(o, U2(bound, 0.0)); }
    let na = i32(D(0));
    for (var i = 0; i < 8; i++) {
        if (i >= na) { break; }
        let b = MOL_ATOMS + 6 * i;
        o = un(o, U2(sd_sphere(p - mol_atom(i), D(b + 3)), D(b + 4)));
    }
    let nb = i32(D(1));
    for (var j = 0; j < 8; j++) {
        if (j >= nb) { break; }
        let b = MOL_BONDS + 4 * j;
        let pa = mol_atom(i32(D(b)));
        let pb = mol_atom(i32(D(b + 1)));
        let order = D(b + 2);
        let r = D(b + 3);
        // Single, double or triple: sticks side by side across the bond.
        let ax = normalize(pb - pa + vec3<f32>(1e-5));
        let side = normalize(cross(ax, select(vec3<f32>(0.0, 1.0, 0.0), vec3<f32>(0.0, 0.0, 1.0), abs(ax.y) > 0.9)));
        var d = 1e3;
        if (order < 0.5) {
            // A bond drawn as the spring it is in the model.
            o = un(o, U2(mol_coil(p, pa, pb, r * 2.2, r * 0.45, 9.0), 11.0));
            continue;
        }
        for (var s = 0; s < 3; s++) {
            if (f32(s) >= order) { break; }
            let off = (f32(s) - (order - 1.0) * 0.5) * r * 2.6;
            d = min(d, sd_capsule(p, pa + side * off, pb + side * off, r));
        }
        o = un(o, U2(d, 6.0));
    }
    let nr = i32(D(7));
    for (var a = 0; a < 6; a++) {
        if (a >= nr) { break; }
        let b = MOL_ARROWS + 8 * a;
        let tail = vec3<f32>(D(b), D(b + 1), D(b + 2));
        let tip = vec3<f32>(D(b + 3), D(b + 4), D(b + 5));
        let net = D(b + 6) > 0.5;
        o = un(o, U2(mol_arrow(p, tail, tip, select(0.022, 0.04, net)), select(2.0, 18.0, net)));
    }
    return o;
}

fn mol_psi(r: f32) -> f32 {
    let n = D(5);
    let x = r / D(6) * n - 0.5;
    if (x >= n - 1.0) { return 0.0; }
    let xc = max(x, 0.0);
    let i = floor(xc);
    return mix(D(MOL_PSI + i32(i)), D(MOL_PSI + i32(i) + 1), xc - i);
}

fn vol_molecule(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> {
    var col = vec3<f32>(0.0);
    var alpha = 0.0;
    // Electron domains: soft lobes from the central atom along their directions.
    let nl = i32(D(2));
    let c = mol_atom(0);
    for (var k = 0; k < 6; k++) {
        if (k >= nl) { break; }
        let b = MOL_LOBES + 4 * k;
        let dir = vec3<f32>(D(b), D(b + 1), D(b + 2));
        let len = D(b + 3);
        let mid = c + dir * len * 0.55;
        let hit = ball(ro, rd, mid, len * 0.62);
        if (hit.y < hit.x || hit.y < 0.0) { continue; }
        let t0 = max(hit.x, 0.0);
        let t1 = min(hit.y, tmax);
        var acc = 0.0;
        for (var s = 0; s < 12; s++) {
            let t = mix(t0, t1, (f32(s) + 0.5) / 12.0);
            let q = ro + rd * t - c;
            let along = dot(q, dir);
            let across = length(q - dir * along);
            // A teardrop: narrow at the atom, widest two thirds out.
            let f = clamp(along / len, 0.0, 1.0);
            let w = len * 0.42 * sqrt(f * (1.0 - f * f * f));
            acc += exp(-pow(across / max(w, 1e-3), 2.0) * 2.0) * step(0.0, along);
        }
        let g = acc * (t1 - t0) / 12.0;
        col += lin(vec3<f32>(0.45, 0.87, 0.56)) * g * 0.55;
        alpha += g * 0.25;
    }
    // Partial charges: a halo round each atom as big as its share.
    let na = i32(D(0));
    for (var i = 0; i < 8; i++) {
        if (i >= na) { break; }
        let q = D(MOL_ATOMS + 6 * i + 5);
        if (q <= 0.0) { continue; }
        let pc = mol_atom(i);
        let r = D(MOL_ATOMS + 6 * i + 3);
        let oc = ro - pc;
        let tb = -dot(oc, rd);
        if (tb < 0.0 || tb > tmax + r * 3.0) { continue; }
        let d = length(oc + rd * tb);
        col += lin(vec3<f32>(1.0, 0.78, 0.35)) * q * 0.5 * exp(-pow(d / (r * 1.9), 2.0) * 1.5);
    }
    // The shared electron: |ψa ± ψb|², glowing, gold where ψ < 0.
    let sgn = D(3);
    if (abs(sgn) > 0.5) {
        let half = D(4) * 0.5;
        let reach = D(6) + half;
        let hit = ball(ro, rd, vec3<f32>(0.0), reach);
        if (hit.y > hit.x && hit.y > 0.0) {
            let t0 = max(hit.x, 0.0);
            let t1 = min(hit.y, tmax);
            let n = 72;
            let dt = (t1 - t0) / f32(n);
            var trans = 1.0;
            for (var s = 0; s < n; s++) {
                let p = ro + rd * (t0 + (f32(s) + 0.5) * dt);
                let psi = (mol_psi(length(p - vec3<f32>(-half, 0.0, 0.0))) + sgn * mol_psi(length(p - vec3<f32>(half, 0.0, 0.0)))) * 0.5;
                let rho = psi * psi;
                let tint = select(lin(vec3<f32>(1.0, 0.78, 0.35)), lin(vec3<f32>(0.44, 0.73, 1.0)), psi >= 0.0);
                // The density, and a bright shell where it falls to a tenth of its largest.
                let shell = exp(-pow((rho - 0.1) / 0.025, 2.0));
                col += tint * (rho * 4.0 + shell * 1.2) * dt * trans;
                trans *= exp(-(rho * 1.6 + shell * 0.3) * dt);
            }
            alpha = max(alpha, 1.0 - trans);
        }
    }
    return vec4<f32>(col, clamp(alpha, 0.0, 0.85));
}

// The panel's face: the model's curve, and its state now as a ball on it.
fn paint_molecule(p: vec3<f32>) -> vec3<f32> {
    let q = (p - MOL_PANEL).xy / MOL_PANEL_HALF.xy;
    let u = (q.x * 0.5 + 0.5 - 0.05) / 0.9;
    let v = (q.y * 0.5 + 0.5 - 0.08) / 0.84;
    var col = vec3<f32>(0.012, 0.016, 0.03);
    if (u < 0.0 || u > 1.0 || v < 0.0 || v > 1.0) { return vec3<f32>(0.006, 0.008, 0.014); }
    let n = D(10);
    let x = u * (n - 1.0);
    let i = floor(x);
    let c = mix(D(MOL_CURVE + i32(i)), D(MOL_CURVE + i32(min(i + 1.0, n - 1.0))), x - i);
    let w = 0.012 + abs(D(MOL_CURVE + i32(min(i + 1.0, n - 1.0))) - D(MOL_CURVE + i32(i))) * 0.5;
    col += lin(vec3<f32>(0.72, 0.64, 1.0)) * 1.4 * (1.0 - smoothstep(w * 0.5, w, abs(v - c)));
    let m = length(vec2<f32>((u - D(11)) * 2.2, v - D(12)));
    col += lin(vec3<f32>(1.0, 0.78, 0.35)) * 2.5 * (1.0 - smoothstep(0.02, 0.035, m));
    return col;
}
