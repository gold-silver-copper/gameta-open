// `terrain.rs` in WGSL: gradient noise over the plane and its fractal
// sums, on lattices anchored to the floating origin.

// `terrain::GRADIENTS`.
fn terrain_gradient(i: u32) -> vec2<f32> {
    let h = 0.70710677;
    switch i {
        case 0u: { return vec2<f32>(1.0, 0.0); }
        case 1u: { return vec2<f32>(-1.0, 0.0); }
        case 2u: { return vec2<f32>(0.0, 1.0); }
        case 3u: { return vec2<f32>(0.0, -1.0); }
        case 4u: { return vec2<f32>(h, h); }
        case 5u: { return vec2<f32>(-h, h); }
        case 6u: { return vec2<f32>(h, -h); }
        default: { return vec2<f32>(-h, -h); }
    }
}

const NOISE_SLOPE: f32 = 3.2;

// `terrain::noise` at an origin-local point of the plane, on frame `k` of
// region `r` (`GpuFrame::octaves`: its size.x the wavelength, its cells
// anchored at the origin as this octave turns it).
fn terrain_noise(r: u32, k: u32, at: vec2<f32>, salt: u32) -> f32 {
    let f = regions[r].frames[k];
    let size = f.size.x;
    let q = f.offset.xz + at;
    let i = floor(q / size);
    let cell = vec3<i32>(f.index.x + i32(i.x), 0, f.index.z + i32(i.y));
    let ff = (q - (i + 0.5) * size) / size + vec2<f32>(0.5);
    var c: array<f32, 4>;
    for (var n = 0; n < 4; n++) {
        let di = n & 1;
        let dj = n >> 1u;
        let h = hash_cell(cell + vec3<i32>(di, 0, dj), salt);
        c[n] = dot(terrain_gradient(cell_index(h * 8.0, 8u)), ff - vec2<f32>(f32(di), f32(dj)));
    }
    let fade = ff * ff * ff * (ff * (ff * 6.0 - 15.0) + 10.0);
    let bottom = c[0] + (c[1] - c[0]) * fade.x;
    let top = c[2] + (c[3] - c[2]) * fade.x;
    return (bottom + (top - bottom) * fade.y) * 1.4;
}

// A fractal sum of `terrain_noise` (`terrain::Octaves`), its octaves on
// frames `frame..frame + count` of its region.
struct Octaves {
    wavelength: f32,
    count: u32,
    gain: f32,
    salt: u32,
    frame: u32,
}

// A fractal sum whose longest wavelength is `grow` times as authored
// (`Visit::grow`), taking as many more octaves as bring its finest back to
// its authored wavelength (its frames hold `terrain::GROWN` more).
fn octaves_grown(o: Octaves, grow: f32) -> Octaves {
    let more = min(grown_levels(grow, 2.0), TERRAIN_GROWN);
    return Octaves(o.wavelength, o.count + more, o.gain, o.salt, o.frame);
}

// `Octaves::resolved`.
fn octaves_resolved(o: Octaves, cell: f32) -> Octaves {
    var count = 1u;
    var wavelength = o.wavelength;
    while count < o.count && wavelength * 0.5 > cell * 4.0 {
        count += 1u;
        wavelength *= 0.5;
    }
    return Octaves(o.wavelength, count, o.gain, o.salt, o.frame);
}

// `Octaves::fbm` (`ridged` false) or `Octaves::ridged`, at an origin-local
// point of the plane.
fn octaves_sum(r: u32, o: Octaves, at: vec2<f32>, ridged: bool) -> f32 {
    var total = 0.0;
    var w = 1.0;
    for (var i = 0u; i < o.count; i++) {
        total += w;
        w *= o.gain;
    }
    var p = at;
    var weight = 1.0 / max(total, 1e-6);
    var sum = 0.0;
    for (var i = 0u; i < o.count; i++) {
        let n = terrain_noise(r, o.frame + i, p, o.salt + i * 0x9E37u);
        if ridged {
            let crest = 1.0 - min(abs(n), 1.0);
            sum += crest * crest * weight;
        } else {
            sum += n * weight;
        }
        // The 3-4-5 turn from one octave to the next.
        p = vec2<f32>(p.x * 0.8 - p.y * 0.6, p.x * 0.6 + p.y * 0.8);
        weight *= o.gain;
    }
    return sum;
}

// `Octaves::slope`.
fn octaves_slope(o: Octaves) -> f32 {
    var total = 0.0;
    var w = 1.0;
    for (var i = 0u; i < o.count; i++) {
        total += w;
        w *= o.gain;
    }
    var weight = 1.0 / max(total, 1e-6);
    var wavelength = o.wavelength;
    var slope = 0.0;
    for (var i = 0u; i < o.count; i++) {
        slope += weight * NOISE_SLOPE / wavelength;
        wavelength *= 0.5;
        weight *= o.gain;
    }
    return 2.0 * slope;
}
