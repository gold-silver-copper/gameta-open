// DAS WERK's glue: the uniform, the two shots (A, the one before, and B,
// this one), the morph between them, and the frame. The shots' own files
// are renamed to map_A/look_A and map_B/look_B when the shader is put
// together; core.wgsl and shade.wgsl come without their own uniform and
// fragment entry.

struct U {
    res: vec2<f32>,
    t: f32,
    len: f32,
    scene: f32,
    bpm: f32,
    // 0: only B; 0..1: A morphing into B
    k: f32,
    t_prev: f32,
    len_prev: f32,
    morph: f32,
    pad0: f32,
    pad1: f32,
};
@group(0) @binding(0) var<uniform> u: U;

@vertex
fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    return fullscreen(i);
}

fn clock(t: f32, len: f32) {
    T = t;
    LEN = len;
    B = t * u.bpm / 60.0;
    BAR = B / 4.0;
}

// How far the morph has gone, eased; 1 when there is none.
fn kk() -> f32 {
    let k = clamp(u.k, 0.0, 1.0);
    return k * k * (3.0 - 2.0 * k);
}

fn map(p: vec3<f32>) -> vec2<f32> {
    let k = kk();
    clock(u.t, u.len);
    if (k >= 1.0 || u.morph < 0.5) {
        return map_B(p);
    }
    clock(u.t_prev, u.len_prev);
    let a = map_A(p);
    clock(u.t, u.len);
    let b = map_B(p);
    // A convex mix of two distances is still a distance bound: the one
    // machine melts into the other.
    let d = mix(a.x, b.x, k);
    let m = select(a.y, b.y, abs(b.x) * (1.0 - k) < abs(a.x) * k || k > 0.85);
    return vec2<f32>(d, m);
}

fn look() -> Look {
    let k = kk();
    clock(u.t, u.len);
    let lb = look_B();
    if (k >= 1.0 || u.morph < 0.5) {
        return lb;
    }
    clock(u.t_prev, u.len_prev);
    let la = look_A();
    clock(u.t, u.len);
    // The camera glides from one framing to the other; its target leads.
    let ke = k;
    let kt = smoothstep(0.0, 0.8, k);
    return Look(
        mix(la.eye, lb.eye, ke),
        mix(la.at, lb.at, kt),
        mix(la.fov, lb.fov, ke),
        mix(la.top, lb.top, ke),
        mix(la.bottom, lb.bottom, ke),
        normalize(mix(la.key, lb.key, ke)),
        mix(la.key_col, lb.key_col, ke),
        mix(la.blueprint, lb.blueprint, ke),
    );
}

fn bp_grid(fc: vec2<f32>) -> vec2<f32> { return fc / 24.0; }

@fragment
fn fs(@builtin(position) frag: vec4<f32>) -> @location(0) vec4<f32> {
    clock(u.t, u.len);
    var c = render(frag.xy);
    c = aces(c * 1.1);
    c += (hash(vec3<f32>(frag.xy, u.t)) - 0.5) * 0.015;
    return vec4<f32>(clamp(c, vec3<f32>(0.0), vec3<f32>(1.0)), 1.0);
}
