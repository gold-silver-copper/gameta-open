// A neuron: its cell body lit by its voltage D(0) (cool at rest, hot when it
// fires), eight dendrites, its axon leaving to the right lit as it fires.
// D(1) excitatory synapses, each an incoming axon's ending on a dendrite's
// tip, glowing green as strongly as their summed current now D(3) (over all
// eight at their height); D(2) inhibitory synapses on the cell body's lower
// side, glowing violet as strongly as theirs D(4) (over all six).

const NR_C: vec3<f32> = vec3<f32>(-0.4, 0.75, 0.0);
const NR_R: f32 = 0.34;

fn nr_dir(k: i32) -> vec3<f32> {
    let a = 0.35 + f32(k) * 0.33;
    let tilt = select(-0.35, 0.35, k % 2 == 0);
    return normalize(vec3<f32>(-cos(a) * 0.9, sin(a), tilt));
}

fn nr_ibouton(j: i32) -> vec3<f32> {
    let a = 3.6 + f32(j) * 0.32;
    return NR_C + vec3<f32>(cos(a), sin(a), 0.25 * sin(f32(j) * 2.1)) * (NR_R + 0.05);
}

fn map_neuron(p: vec3<f32>) -> vec2<f32> {
    var o = U2(p.y + 1.4, 0.0);
    // The cell body, its dendrites and its axon, one membrane.
    var body = sd_sphere(p - NR_C, NR_R);
    let reach = length(p - NR_C);
    if (reach < 1.25) {
        for (var k = 0; k < 8; k++) {
            let d = nr_dir(k);
            body = smin(body, sd_capsule(p, NR_C + d * 0.2, NR_C + d * 1.05, 0.045), 0.12);
        }
    } else {
        body = min(body, reach - 1.15);
    }
    let hill = NR_C + vec3<f32>(0.3, -0.12, 0.0);
    body = smin(body, sd_capsule(p, hill, vec3<f32>(1.5, 0.6, 0.0), 0.055), 0.15);
    o = un(o, U2(body, 14.0));
    // Excitatory endings on the dendrites' tips, their axons coming in from beyond.
    let ne = i32(round(D(1)));
    if (reach > 2.0) { return un(o, U2(reach - 1.95, 0.0)); }
    for (var k = 0; k < 8; k++) {
        if (k >= ne) { break; }
        let d = nr_dir(k);
        let tip = NR_C + d * 1.17;
        let far = tip + normalize(d + vec3<f32>(0.0, 0.4, 0.3)) * 0.7;
        o = un(o, U2(min(length(p - tip) - 0.09, sd_capsule(p, tip, far, 0.025)), 17.0));
    }
    // Inhibitory endings on the cell body's lower side.
    let ni = i32(round(D(2)));
    for (var j = 0; j < 6; j++) {
        if (j >= ni) { break; }
        let at = nr_ibouton(j);
        let out = normalize(at - NR_C);
        o = un(o, U2(min(length(p - at) - 0.08, sd_capsule(p, at, at + out * 0.8 + vec3<f32>(0.0, -0.2, 0.3), 0.025)), 17.0));
    }
    return o;
}

fn vol_neuron(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> { return vec4<f32>(0.0); }

fn paint_neuron(p: vec3<f32>) -> vec3<f32> {
    // An ending: green above (excitatory), violet below (inhibitory), as strong as its current.
    let r = length(p - NR_C);
    let ending_e = p.y > NR_C.y + 0.2 && r > 1.05;
    let ending_i = p.y < NR_C.y - 0.1 && r > NR_R + 0.02 && p.x < NR_C.x + 0.1;
    if (ending_e) { return lin(vec3<f32>(0.45, 0.87, 0.56)) * (0.1 + 3.0 * clamp(D(3), 0.0, 1.0)); }
    if (ending_i) { return lin(vec3<f32>(0.72, 0.64, 1.0)) * (0.1 + 3.0 * clamp(D(4), 0.0, 1.0)); }
    let t = clamp((D(0) + 90.0) / 150.0, 0.0, 1.0);
    let c = lin(vec3<f32>(0.44, 0.73, 1.0));
    let w = lin(vec3<f32>(0.95, 0.95, 0.9));
    let h = lin(vec3<f32>(1.0, 0.40, 0.36));
    let col = select(mix(w, h, t * 2.0 - 1.0), mix(c, w, t * 2.0), t < 0.5);
    return col * (0.08 + 1.2 * t * t);
}
