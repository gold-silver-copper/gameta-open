// The three palette ramps distinguish the launch bodies. Further out,
// each planet draws its own mineral colour from the same ramps.
const TETRA_TONE: f32 = 0.34;
const EAST_TONE: f32 = 0.67;

// A single bent parameter plane. The wave runs for ~4 kilometres in z:
// start high on the lower period-three bulb, accelerate down its flank,
// cross the neck and climb the great wall of the main cardioid. One unit
// of Re(c) is 2 km. The upper lip curls up toward vertical.
fn mandel_wave(p: vec3<f32>, swell: f32, tide: f32) -> Sample {
    let s = -p.z;
    let rise = smax(0.0, s - 2240.0, 540.0);
    let v = -0.813 + 0.000133 * s + 0.00076 * rise;
    let bend = smoothstep(1390.0, 2200.0, s);
    let scale = mix(2000.0, 0.495 * s, bend);
    let fall = smin(1.18 * max(0.0, s - 5.0), 272.0 + 0.204 * s, 100.0);
    // The vertical part of the wave is extruded in depth rather than
    // up, so its satellite bulbs keep their full plan in silhouette.
    let y = mix(1.0 - fall + 1.48 * rise, s * (0.189 + 0.50 * v), smoothstep(1670.0, 2590.0, s));
    let angle = (p.y / max(s, 1430.0) - 0.189) * 2.0;
    let c = vec2<f32>(p.x / scale + mix(-0.122561, 0.04, bend), mix(v, angle, bend));
    let over = p.y - y;
    let bound = max(max(abs(over + 130.0) - 468.0, 0.9 * (abs(p.x + 1360.0) - 2840.0)), abs(s - 1970.0) - 2390.0);
    if bound > 80.0 {
        return sample_new(0.28 * bound, 0.14);
    }

    // Main cardioid c = lambda/2 - lambda²/4. Recover |lambda| without
    // a complex square root. The period-two disc has centre -1.
    let w = vec2<f32>(1.0, 0.0) - 4.0 * c;
    let rho = length(w);
    let mu = sqrt(max(0.0, 1.0 + rho - sqrt(max(0.0, 2.0 * (rho + w.x)))));
    let disc = 4.0 * length(c + vec2<f32>(1.0, 0.0));
    let level = min(mu, disc);
    var coast = 0.0;
    var band = 0.0;
    if level < 1.0 {
        // Approximate depth into the basin by local conformal scale.
        coast = (level - 1.0) * select(500.0, 550.0 * sqrt(rho), mu < disc);
        band = 0.5 + 0.34 * cos(23.0 * level) + 0.16 * cos(49.0 * level);
    } else {
        var z = vec2<f32>(0.0);
        var dz = z;
        for (var i = 0; i < 32; i++) {
            dz = 2.0 * vec2<f32>(z.x * dz.x - z.y * dz.y, z.x * dz.y + z.y * dz.x) + vec2<f32>(1.0, 0.0);
            z = vec2<f32>(z.x * z.x - z.y * z.y, 2.0 * z.x * z.y) + c;
            let m = dot(z, z);
            if m > 64.0 {
                // Exterior distance estimate. Take short steps and give
                // the thin wakes a rim wide enough to survive meshing.
                coast = 0.20 * scale * sqrt(m) * log(m) / max(length(dz), 1.0);
                band = 0.5 + 0.5 * cos(1.4 * f32(i) - log(log(m)) * 2.0);
                break;
            }
        }
    }
    let basin = max(0.0, -coast);
    // Follow the equipotentials. Superpose short scallops on the
    // larger shelves instead of cutting straight lanes across them.
    let carousel = basin * 0.047 + 1.7 * sin(c.y * 14.0 + tide);
    let terraces = 31.0 * sin(carousel) + 8.0 * sin(3.0 * carousel);
    let relief = min(320.0, basin * 0.55 + smoothstep(0.0, 32.0, basin) * terraces);
    let lip = smoothstep(-18.0, -1.0, coast - 4.0);
    let tones = 0.088 + 0.111 * band + 0.035 * cos(carousel) + 0.036 * smoothstep(-270.0, 0.0, coast);
    var tone = mix(tones, 0.235 + 0.08 * band, lip);
    var glow = 0.095 * lip;
    var lift = relief;
    if s < 2060.0 {
        // A hollow in the period-three bulb. The walls trace the bulb's
        // narrowing contour, then release into the main basin.
        let radial = abs(p.x);
        let estuary = smoothstep(80.0, 530.0, s);
        let edge = 18.0 + estuary * (64.0 + 42.0 * sin(s * 0.009 + tide));
        let crest = max(0.0, (radial - edge) * 1.48);
        let width = 202.0 - 0.00012 * (s - 475.0) * (s - 475.0) - 92.0 * estuary;
        let bank = max(0.0, smin(crest, width + swell * sin(0.003 * s), 32.0));
        // Nested rings of the period-three bulb, with a broad inlet
        // between the two sides and a breaking crest at its neck.
        let radius = length((c - vec2<f32>(-0.122561, -0.744862)) * 2000.0);
        let shelf = radius * 0.069 + tide;
        let cut = 1.0 - smoothstep(0.1, 1.2, abs(sin(shelf)));
        let wave = estuary * (1.0 - smoothstep(980.0, 1290.0, s));
        let reefs = (14.0 * sin(shelf) + 8.0 * sin(shelf * 2.0)) * wave;
        let channel = 1.0 - smoothstep(1250.0, 2060.0, s);
        lift = mix(relief, bank + reefs, channel);
        let rim = smoothstep(-22.0, -3.0, crest - width);
        let seam = 1.0 - smoothstep(0.0, 7.0, abs(crest - 17.0));
        let tip = 1.0 - smoothstep(0.0, 4.0, abs(s - 5.0));
        let tint = 0.095 + 0.10 * smoothstep(8.0, 165.0, radial) + 0.06 * wave * cut;
        tone = mix(tone, min(0.315, tint + 0.115 * max(rim, max(tip, seam))), channel);
        glow = mix(glow, 0.17 * rim + 0.05 * seam, channel);
    }
    let local = vec2<f32>(p.x + s, p.x - s) * 0.70710678;
    // Cut the eastern channel by half-spaces, not a height blend. A
    // height blend can rise 180 m in 34 m near this wall, letting a
    // single ray step skip right over the lip. Both faces below are
    // distance bounds (0.67 < 1 / sqrt(1 + 1.1²)).
    let margin = 38.0 - abs(local.y);
    let floor = (p.y - 1.0 + 1.1 * max(0.0, local.x - 12.0)) * 0.67;
    let gate = min(margin, local.x - 24.0);
    let fork = min(gate, max(floor, local.x - 212.0));
    let cut = smoothstep(-6.0, 2.0, fork);
    tone = mix(tone, 0.212, cut);
    let shore = (coast - 3.0) * 0.5;
    // The launch needs open headroom, but increasing the step length
    // above it also skips the adjacent bank on oblique rays. Cut the
    // known-empty column out explicitly: the bank starts at |x| = 18,
    // the first swell at s = 80. Never stride beyond that column.
    let headroom = min(p.y - 1.0, min(18.0 - abs(p.x), 80.0 - s));
    let top = max((over - lift) * 0.34, headroom);
    let depth = (-over - 102.0 - relief * 0.56 + min(lift, 0.0)) * 0.31;
    // Punch through at the tiny isthmus between the secondary bulb
    // and cardioid. The high lips on either side still carry across.
    let eye = vec2<f32>(p.x, (s - 1200.0) * 0.27);
    let flume = 66.0 - length(eye);
    let island = max(max(shore, top), max(depth, max(flume, fork)));
    // Where the eastern crease first leaves the lip, it sits a few
    // metres *above* the main fall. Carry the same plane across the gap.
    let spur = max(max(floor, -p.y - 68.0), max(6.0 - p.x, abs(local.y) - 14.0));
    return Sample(min(island, spur), tone, glow);
}

// Seven bisections leave 40 m tips on a 7.24 km strut. Look end-on down
// the top edge; the other edge runs across the whole sky seen from below.
fn ember(p: vec3<f32>) -> Sample {
    let q = vec3<f32>((p.z + p.x) * 0.70710678, p.y, (p.z - p.x) * 0.70710678);
    let leaf = sierpinski(q / 2560.0, 7u, 2.0);
    let face = leaf.x * 2560.0 - 6.0;
    let top = leaf.z * 2560.0 - 24.5;
    // Mark the nested joints along the great edge. A broad running
    // surface at the root of each pair narrows at the next generation.
    let joint = abs(fract(p.z * (0.70710678 / 80.0) + 0.5) - 0.5);
    let seam = smoothstep(-6.0, 0.0, top - face);
    let trim = smoothstep(0.10, 0.46, joint);
    let tone = TETRA_TONE + 0.045 + 0.14 * leaf.y + 0.07 * smoothstep(-2560.0, 2560.0, p.y);
    let ridge = 0.409 + 0.129 * trim + 0.103 * smoothstep(2.5, 5.3, abs(p.x));
    return Sample(max(face, top), mix(tone, ridge, seam), 0.074 * seam * trim);
}

// One tilted Menger sponge. The two smallest coordinates pick the
// closest of three crossing tunnels. Chamfer each cut into a riding lip.
fn amethyst(p: vec3<f32>, tilt: f32) -> Sample {
    let q = vec3<f32>(p.x * cos(tilt) - p.y * sin(tilt), p.x * sin(tilt) + p.y * cos(tilt), p.z);
    let outer = fold_cube(q);
    var d = max(outer.x - 1296.0, (outer.x + outer.y - 2480.0) * 0.7071);
    var h = 432.0;
    var tone = 0.90;
    var edge = 0.0;
    for (var i = 0; i < 4; i++) {
        let a = fold_cube(rem_euclid3(q + vec3<f32>(3.0 * h), 6.0 * h) - vec3<f32>(3.0 * h));
        let bevel = (2.19 * h - 1.4 * a.y - a.z) * 0.581;
        let cut = min(h - a.y, bevel);
        if cut > d {
            tone = EAST_TONE + 0.04 + 0.036 * f32(i);
            edge = smoothstep(-8.0, 0.0, h - a.y - bevel);
            d = cut;
        }
        h /= 3.0;
    }
    return Sample(d, mix(tone, 1.0, edge), 0.22 * edge);
}

// One wing of the cusp. In cross section the central run falls away
// into a pair of surf faces and curls back up into two luminous lips.
fn crescent(across: f32, vertical: f32, width: f32, ends: f32, paint: f32) -> Sample {
    let u = abs(across);
    let lift = smax(0.0, 1.32 * (u - width * 0.50), 12.0);
    let edge = (u - width) * 0.96;
    let slab = (abs(vertical + 13.0 - lift) - 13.0) * 0.48;
    let rim = smoothstep(-9.0, -1.0, edge);
    let line = 1.0 - smoothstep(0.0, 4.0, abs(u - width * 0.42));
    let tone = 0.10 + 0.12 * smoothstep(0.0, width, u) + 0.10 * max(line, rim);
    return Sample(max(max(slab, edge), ends), tone + paint, 0.28 * rim + 0.1 * line);
}

// Land at the same approach in the local frame of each planet. The
// opening looks straight into Menger's first off-centre tunnel, or at
// the nearest petals of an escape-time body. These are isolated bodies,
// never an infinite field clipped to one region of a larger patchwork.
const ORBIT_JULIA: u32 = 0u;
const ORBIT_MENGER: u32 = 1u;
const ORBIT_BULB: u32 = 2u;
fn outer_orbit() -> u32 {
    return world.seeds.y % 3u;
}

fn satellite(p: vec3<f32>, tilt: f32, best: Sample) -> Sample {
    let orbit = outer_orbit();
    if orbit == ORBIT_MENGER {
        let cube = p + vec3<f32>(-864.0 * sin(tilt), -864.0 * cos(tilt), 1296.0);
        if abs(cube.z) - 1296.0 >= best.d { return best; }
        return sample_or(best, amethyst(cube, tilt));
    }
    let latitude = select(780.0, 490.0, orbit == ORBIT_JULIA);
    let q = p + vec3<f32>(0.0, -latitude, 1340.0);
    let radius = length(q);
    let envelope = radius - 1810.0;
    if envelope >= best.d { return best; }
    if envelope > 220.0 { return sample_new(envelope, 0.87); }
    var d = 0.0;
    var value = 0.0;
    if orbit == ORBIT_JULIA {
        let c = vec4<f32>(-0.2, 0.75, 0.0, 0.1);
        let j = julia4(q.yzx / 1296.0, c, 0.09 + tilt * 0.33, 0.08, 9u);
        d = j.x * 740.0 - 9.0;
        value = j.y;
    } else {
        let bulb = mandelbulb(q / 1500.0, 8.0, 8u);
        d = bulb.x * 1110.0 - 7.0;
        value = bulb.y;
    }
    // Keep the mouth open all the way through, not a cylindrical pit
    // with a blind end. The petal behind each gap is real terrain.
    let angle = p.z * 0.013 + tilt * TAU;
    let lip = 151.0 + 16.0 * sin(angle) + 9.0 * sin(angle * 3.0);
    let axis = p.xy - vec2<f32>(0.0, 28.0);
    let shell = length(axis);
    var channel = (lip - shell) * 0.84;
    if orbit == ORBIT_JULIA {
        // A three-fluted bore twists through the two shells of Julia.
        // Shrink the flutes to zero at the axis to bound angular slope.
        let phi = atan2(axis.y, select(axis.x, 1.0, shell == 0.0));
        let flute = 0.15 * min(shell, 145.0) * cos(3.0 * phi + p.z * 0.003);
        channel = (lip - shell + flute) * 0.68;
    }
    let rim = smoothstep(-14.0, 0.0, channel - d);
    let tide = 0.5 + 0.5 * cos(angle * 2.0);
    let tone = 0.70 + 0.17 * value + 0.09 * smoothstep(885.0, 1630.0, radius);
    let edge = 0.725 + 0.075 * tide + 0.13 * (1.0 - smoothstep(0.0, 0.23, abs(sin(angle))));
    let skin = Sample(max(max(d, envelope), channel), mix(tone, edge, rim), 0.13 * (1.0 - value) + 0.056 * rim);
    return sample_or(best, skin);
}

// Classify the winning surface before painting it. The ribbon is a
// transfer, not an early landfall on the planet it leads to.
const ORBIT_HOME: u32 = 3u;
const ORBIT_TETRA: u32 = 4u;
const ORBIT_ARC: u32 = 5u;
struct PlanetHit {
    surface: Sample,
    body: u32,
}

fn launch_system(r: u32, p: vec3<f32>) -> PlanetHit {
    // Leave the expensive home field behind. The hull includes the folded
    // wings, the lowest strut, the longest approach and the tilted cube.
    let hull = max3(abs(p - vec3<f32>(1400.0, -2200.0, -3900.0)) - vec3<f32>(6000.0, 5700.0, 4800.0));
    if hull > 256.0 { return PlanetHit(sample_new(hull, 0.5), ORBIT_ARC); }
    let s = -p.z;
    let swell = planets_swell(r);
    var scene = mandel_wave(p, swell, planets_phase(r));

    // The right lip unrolls to meet the visitor. The last stretch
    // levels out inside its opening, regardless of the length of the arc.
    let east = 0.70710678 * (s + p.x);
    let side = 0.70710678 * (p.x - s);
    let reach = planets_reach(r);
    let path = max(0.0, east - 12.0);
    let plunge = smin(path * 1.1, 238.0 + min(path / reach, 1.0) * 582.0, 104.0);
    let wave = smoothstep(360.0, 720.0, path) * smoothstep(0.0, 680.0, reach - path);
    let rise = 1.0 - plunge - swell * sin(path * 0.005) * wave;
    let span = 40.0 + planets_flare(r) * smoothstep(160.0, 900.0, east);
    let landing = select(685.0, 315.0, outer_orbit() == ORBIT_MENGER);
    let wing = crescent(side, p.y - rise, span, max(105.0 - east, east - reach - landing), EAST_TONE);
    var body = ORBIT_HOME;
    if wing.d < scene.d {
        scene = wing;
        body = ORBIT_ARC;
    }
    // Fold the tetrahedron up about its long edge like an open book.
    // Two families of the very same self-similar struts become soaring
    // banks and holds. Leave the first vertex open to land on, then
    // roll down the spine in long swells. This is a shear (Jacobian
    // determinant one), not a strip of pavement through the fractal.
    let root = smoothstep(1850.0, 2660.0, s);
    let curl = root * (1.0 - smoothstep(4460.0, 5700.0, s));
    let across = smin(166.0, max(0.0, abs(p.x) - 18.0), 38.0);
    let swell_z = 0.009 * s + planets_phase(r);
    let edge_y = -0.055 * max(0.0, s - 1830.0)
        + root * (21.0 * sin(swell_z) + 4.0 * cos(3.0 * swell_z));
    let wing_y = 2.74 * across * curl;
    let tetra = p - vec3<f32>(0.0, -2560.0 - planets_drop(r) + wing_y + edge_y, -4600.0);
    // |dy/dx| <= 2.74; |dy/dz| < 1.27. Keep the folded estimate
    // short enough even on a wing in the steep part of the bend.
    if (abs(tetra.y) - 2565.0) * 0.29 < scene.d {
        var below = ember(tetra);
        below.d *= 0.29;
        if below.d < scene.d {
            scene = below;
            body = ORBIT_TETRA;
        }
    }
    let port = vec3<f32>(side, p.y + 820.0, reach - east);
    let hit = satellite(port, planets_tilt(r), scene);
    return PlanetHit(hit, select(body, outer_orbit(), hit.d < scene.d));
}

const ORBIT_GYROID: u32 = 6u;
const ORBIT_BOX: u32 = 7u;
const ORBIT_GASKET: u32 = 8u;
const ORBIT_HYBRID: u32 = 9u;
const ORBIT_VICSEK: u32 = 10u;
const ORBIT_VAULTS: u32 = 11u;
const ORBIT_DIAMOND: u32 = 12u;
const ORBIT_FOAM: u32 = 13u;
const ORBIT_HALO: u32 = 14u;
const ORBIT_OCTA: u32 = 15u;
const ORBIT_LOTUS: u32 = 16u;

// Two recursive folds with quite different end shapes: six octahedra
// at the vertices of an octahedron, or a rosette of rings whose petals
// are themselves rosettes in a perpendicular plane.
fn octaflake(p: vec3<f32>) -> Sample {
    var q = p;
    var size = 2048.0;
    for (var i = 0; i < 6; i++) {
        size *= 0.5;
        q = fold_cube(q) - vec3<f32>(size, 0.0, 0.0);
    }
    let d = (dot(abs(q), vec3<f32>(1.0)) - size) * 0.57735;
    return Sample(d - 12.0, 0.25 + 0.65 * abs(q.z) / size, 0.13);
}

fn lotus(p: vec3<f32>, habit: f32) -> Sample {
    var q = p;
    var scale = 1400.0;
    var bloom = AIR;
    for (var i = 0; i < 4; i++) {
        let tube = torus_y(q, scale, scale * (0.11 + 0.05 * habit));
        bloom = sample_or(bloom, Sample(tube, 0.22 * f32(i), 0.05 * f32(i)));
        let petal = op_polar(folded(q), 8.0).p - vec3<f32>(scale, 0.0, 0.0);
        q = petal.zxy;
        scale *= 0.37;
    }
    return bloom;
}

fn deep_body(kind: u32, q: vec3<f32>, habit: f32) -> Sample {
    if kind == ORBIT_MENGER { return amethyst(q, habit); }
    if kind == ORBIT_TETRA {
        // The outer tetrahedra have fewer splits and broader ridges than
        // the launch spine: they are approached from every direction.
        let tip = sierpinski(q / 1180.0, 5u, 2.0);
        return Sample(tip.x * 1180.0 - 22.0, tip.y, 0.16 * tip.y);
    }
    if kind == ORBIT_HOME {
        var wave = mandel_wave(q * 1.65 + vec3<f32>(-1100.0, 90.0, -2460.0), 38.0 * habit, TAU * habit);
        wave.d /= 1.65;
        return wave;
    }
    if kind == ORBIT_GYROID {
        let g = tpms(q, 1280.0 + 800.0 * habit, 74.0, 0.0, TPMS_GYROID);
        return Sample(g.x, g.y, 0.1);
    }
    if kind == ORBIT_JULIA {
        let j = julia4(q / 1470.0, vec4<f32>(-0.2, 0.75, 0.0, 0.1), 0.08 + 0.2 * habit, 0.08, 9u);
        return Sample(j.x * 860.0 - 12.0, j.y, 0.12 * (1.0 - j.y));
    }
    if kind == ORBIT_BOX {
        let m = mandelbox(q / 790.0, 2.85 + 0.39 * habit, 9u);
        return Sample(m.x * 790.0 - 9.0, m.y, 0.2 * (1.0 - m.y));
    }
    if kind == ORBIT_GASKET {
        let a = apollonian(q / 1960.0, 1.72 + habit * 0.25, 5u);
        return Sample(a.x * 1960.0 - 6.0, a.y, 0.2 * (1.0 - a.y));
    }
    if kind == ORBIT_HYBRID {
        // Alternate box and sphere folds with the bulb power map in a
        // single orbit. The two traps compete to colour the same skin.
        let h = hybrid(q / 5900.0, 5.0, 2.0 + 0.28 * habit, 10u);
        return Sample(h.x * 5900.0 - 10.0, h.y, 0.12);
    }
    if kind == ORBIT_VICSEK {
        let v = boxes(q / 1930.0, 0x55u, 4u);
        return Sample(v.x * 1930.0 - 24.0, v.y, 0.17 * v.y);
    }
    if kind == ORBIT_VAULTS {
        let v = vaults(q / 1560.0, 4u, 0.46 + 0.09 * habit);
        return Sample(v.x * 1560.0, v.y, 0.15 * v.y);
    }
    if kind == ORBIT_DIAMOND {
        // Carve a smaller diamond surface through a larger one.
        let a = tpms(q, 2670.0, 420.0, 0.0, TPMS_DIAMOND);
        let b = tpms(q, 890.0, 155.0, 0.0, TPMS_DIAMOND);
        return Sample(max(a.x, -b.x), b.y, 0.14);
    }
    if kind == ORBIT_FOAM {
        let f = foam(q / 2080.0, 4u, 0.054, 0.006);
        let ports = vaults(q / 1740.0, 2u, 0.39);
        return Sample(max(f.x * 2080.0, ports.x * 1740.0), 0.45 + 0.45 * f.z, f.y * 0.22);
    }
    if kind == ORBIT_HALO {
        // Compose inversion with a torus: the arch's cross-section is a
        // real Apollonian packing, including the passages through it.
        let a = apollonian(q / 860.0, 1.85, 4u);
        return Sample(max(torus_y(q, 1390.0, 680.0), a.x * 860.0 - 6.0), a.y, 0.18);
    }
    if kind == ORBIT_OCTA { return octaflake(q); }
    if kind == ORBIT_LOTUS { return lotus(q, habit); }
    let bulb = mandelbulb(q / 1670.0, 8.0, 8u);
    return Sample(bulb.x * 1180.0 - 10.0, bulb.y, 0.12 * (1.0 - bulb.y));
}

// Join the two closest surfaces, regardless of the order of the corners.
// A gyroid in world space modulates the throat. Its period divides the
// pitch, so even the blend stays in phase across a floating origin.
const JOIN: f32 = 216.0;
fn confluence(a: PlanetHit, b: Sample, phase: vec3<f32>) -> PlanetHit {
    if b.d >= a.surface.d + JOIN { return a; }
    let width = 144.0 + 48.0 * dot(sin(phase), cos(phase.yzx));
    let weight = 0.5 * max(0.0, 1.0 - (b.d - a.surface.d) / width);
    let seam = 4.0 * weight * (1.0 - weight);
    let d = smin(a.surface.d, b.d, width);
    let tone = mix(a.surface.tone, b.tone, weight);
    let glow = mix(a.surface.glow, b.glow, weight) + 0.28 * seam;
    return PlanetHit(Sample(d, tone, min(1.0, glow)), a.body);
}

fn planet_at(r: u32, at: vec3<f32>) -> PlanetHit {
    var best = launch_system(r, at + planets_origin(r).xyz);
    var second = AIR;
    let pitch = regions[r].frames[PLANETS_ORBITS].size.x;
    let cell = cell_in(r, PLANETS_ORBITS, at + vec3<f32>(pitch * 0.5));
    // The cubic lattice splits into two interpenetrating face-centred
    // lattices by parity. Nearest on one is the rounded cell. Nearest
    // on the other is across the face nearest this point. Their Voronoi
    // cells are rhombic dodecahedra, so just TWO giant bodies can overlap.
    let a = abs(cell.local);
    let x = a.x >= max(a.y, a.z);
    let y = !x && a.y >= a.z;
    let side = vec3<f32>(select(0.0, 1.0, x), select(0.0, 1.0, y), select(0.0, 1.0, !x && !y));
    let dir = side * select(vec3<f32>(-1.0), vec3<f32>(1.0), cell.local >= vec3<f32>(0.0));
    let wide = max3(a);
    let runner = max3(a * (vec3<f32>(1.0) - side));
    // For every omitted centre, the two largest absolute components
    // sum to at least pitch + wide - runner. The join reaches JOIN/4
    // beyond the raw surfaces. Leave it a full support at the bisector.
    let inset = 432.0;
    var limit = (inset + wide - runner) * 0.70710678 - JOIN * 0.25;
    for (var i = 0; i < 2; i++) {
        let offset = dir * f32(i);
        let id = cell.index + vec3<i32>(offset);
        let local = cell.local - offset * pitch;
        // Keep the crest visible and the two starting lines open.
        if id.x == 0 && id.y == 1 && id.z == -1 { continue; }
        if id.y == 0 || id.y == -1 {
            if id.x == 0 && (id.z == -1 || id.z == -2) { continue; }
            if id.x == 1 && id.z == -1 { continue; }
            if id.x == 0 && id.z == 0 && id.y == 0 { continue; }
        }
        let bits = hash_bits(id, world.seeds.y);
        let habit = f32(bits & 255u) / 255.0;
        let size = 1.30 + 0.18 * habit;
        let scatter = vec3<f32>(f32((bits >> 8u) & 255u), f32((bits >> 16u) & 255u), f32(bits >> 24u));
        let p = local - (scatter / 127.5 - 1.0) * 112.0;
        let u = abs(local);
        let cage = (max3(u + u.yzx) - (pitch - inset)) * 0.70710678;
        let bound = smax(length(p) - 2112.0 * size, cage, 390.0);
        if bound >= min(second.d, best.surface.d + JOIN) { continue; }
        if bound > 384.0 {
            limit = min(limit, bound - JOIN);
            continue;
        }
        let salt = hash_bits(id, world.seeds.y ^ 0x5B71u);
        let family = (salt >> 8u) % ORBIT_LOTUS;
        let kind = select(family, family + 1u, family >= ORBIT_ARC);
        let q = quat_rotate(turn_of(id, world.seeds.y ^ 0x9C83u), p) / size;
        var rock = deep_body(kind, q, habit);
        rock.d = max(bound, rock.d * size);
        let band = f32(salt % 3u) * 0.335;
        let vein = 0.5 + 0.5 * sin(0.017 * length(q) + 7.0 * rock.tone);
        rock.tone = band + 0.08 + 0.18 * clamp(rock.tone, 0.0, 1.0) + 0.06 * vein;
        if rock.d < best.surface.d {
            second = best.surface;
            best = PlanetHit(rock, kind);
        } else if rock.d < second.d {
            second = rock;
        }
    }
    var hit = confluence(best, second, cell.local * (TAU * 2.0 / pitch));
    if hit.surface.d > limit { return PlanetHit(sample_new(limit, 0.5), ORBIT_ARC); }
    // |d smin / d width| <= 1/4. Allow for the extra gradient from the
    // varying width in the distance estimate used to step the ray.
    hit.surface.d *= 0.93;
    return hit;
}

fn planets_field(r: u32, at: vec3<f32>, cell: f32) -> Sample {
    return planet_at(r, at).surface;
}
