// `made.rs` in WGSL: gears, hexagonal galleries, crystals and arcs, for
// the made worlds' containers.

// `made::polar_fold`: into one of `n` sectors about y, its middle on +x.
fn polar_fold(p: vec3<f32>, n: f32) -> vec3<f32> {
    let sector = TAU / n;
    let a = rem_euclid(atan2(p.z, p.x) + sector * 0.5, sector) - sector * 0.5;
    let r = length(p.xz);
    return vec3<f32>(r * cos(a), p.y, r * sin(a));
}

// `made::Gear`.
struct Gear {
    radius: f32,
    teeth: f32,
    depth: f32,
    thick: f32,
    rim: f32,
    spokes: f32,
    axle: f32,
    least: f32,
}

// `Gear::at`: (d, distance to the hub's middle).
fn gear_at(g: Gear, p: vec3<f32>) -> vec2<f32> {
    let rho = length(p.xz);
    let ring2 = vec2<f32>(abs(rho - (g.radius - g.rim * 0.5)) - g.rim * 0.5, abs(p.y) - g.thick);
    let ring = length(max(ring2, vec2<f32>(0.0))) + min(max(ring2.x, ring2.y), 0.0);
    let pitch = PI * g.radius / g.teeth;
    var tooth: f32;
    if pitch * 0.84 >= g.least {
        let q = polar_fold(p, g.teeth);
        tooth = cuboid(
            q - vec3<f32>(g.radius + g.depth * 0.5 - g.rim * 0.1, 0.0, 0.0),
            vec3<f32>(g.depth * 0.5 + g.rim * 0.1, g.thick * 0.9, pitch * 0.42),
        );
    } else {
        let band = vec2<f32>(abs(rho - g.radius - g.depth * 0.5) - g.depth * 0.5, abs(p.y) - g.thick * 0.9);
        tooth = length(max(band, vec2<f32>(0.0))) + min(max(band.x, band.y), 0.0);
    }
    let hub_r = max(g.radius * 0.16, g.rim);
    var spoke: f32;
    if g.rim * 0.9 >= g.least {
        let s = polar_fold(p, g.spokes);
        spoke = cuboid(
            s - vec3<f32>(g.radius * 0.5, 0.0, 0.0),
            vec3<f32>(g.radius * 0.5 - g.rim * 0.5, g.thick * 0.7, g.rim * 0.45),
        );
    } else {
        spoke = cylinder_y(p, g.radius, g.thick * 0.7);
    }
    let hub = cylinder_y(p, hub_r, g.thick * 1.4);
    let shaft = cylinder_y(p, hub_r * 0.45, g.axle);
    return vec2<f32>(min(ring, min(tooth, min(spoke, min(hub, shaft)))), length(p));
}

// A point's cell in a hexagonal grid and its offset from the cell's
// centre (`made::hex_cell`).
struct HexCell {
    index: vec2<i32>,
    local: vec2<f32>,
}

// `made::hex_cell` on frame `k` of region `r`, which `GpuFrame::hex`
// packed: the apothem (size.x), the origin's lattice coordinates' whole
// part (index.xy) and the rest (offset.xy).
fn hex_cell(r: u32, k: u32, p: vec3<f32>) -> HexCell {
    let f = regions[r].frames[k];
    let a = f.size.x;
    let b1 = vec2<f32>(2.0 * a, 0.0);
    let b2 = vec2<f32>(a, a * sqrt(3.0));
    let det = b1.x * b2.y - b1.y * b2.x;
    let q = p.xz;
    let u = f.offset.x + (q.x * b2.y - q.y * b2.x) / det;
    let v = f.offset.y + (b1.x * q.y - b1.y * q.x) / det;
    let u0 = floor(u);
    let v0 = floor(v);
    var best = 3.4e38;
    var out = HexCell(vec2<i32>(0), vec2<f32>(0.0));
    for (var du = 0; du < 2; du++) {
        for (var dv = 0; dv < 2; dv++) {
            let i = u0 + f32(du);
            let j = v0 + f32(dv);
            let offset = b1 * (u - i) + b2 * (v - j);
            let d = dot(offset, offset);
            if d < best {
                best = d;
                out = HexCell(f.index.xy + vec2<i32>(i32(i), i32(j)), offset);
            }
        }
    }
    return out;
}

// `made::hex_norm`: (the hexagonal norm, the wall direction it is along).
struct HexNorm {
    d: f32,
    n: vec2<f32>,
}

fn hex_norm(q: vec2<f32>) -> HexNorm {
    let half = sqrt(3.0) * 0.5;
    let normals = array<vec2<f32>, 3>(vec2<f32>(1.0, 0.0), vec2<f32>(0.5, half), vec2<f32>(-0.5, half));
    var best = HexNorm(-3.4e38, vec2<f32>(1.0, 0.0));
    for (var k = 0; k < 3; k++) {
        let n = normals[k];
        let d = abs(dot(q, n));
        if d > best.d {
            best = HexNorm(d, n * select(-1.0, 1.0, dot(q, n) >= 0.0));
        }
    }
    return best;
}

// `made::crystal`: (d, distance to its tip).
fn crystal(p: vec3<f32>, base: vec3<f32>, axis: vec3<f32>, length_: f32, radius: f32) -> vec2<f32> {
    let q = p - base;
    let along = dot(q, axis);
    let across = q - axis * along;
    let t = clamp(along / length_, 0.0, 1.0);
    let r = radius * min((1.0 - t) * 3.0, 1.0);
    let u = any_orthonormal(axis);
    let v = cross(axis, u);
    let hex = hex_norm(vec2<f32>(dot(across, u), dot(across, v))).d;
    let slope = 3.0 * radius / length_;
    let side = (hex - r) / sqrt(1.0 + slope * slope);
    let ends = abs(along - length_ * 0.5) - length_ * 0.5;
    let d2 = vec2<f32>(side, ends);
    let d = length(max(d2, vec2<f32>(0.0))) + min(max(d2.x, d2.y), 0.0);
    return vec2<f32>(d, length(q - axis * length_));
}

// `made::arc`: (distance to the arc, how far along it the nearest point is).
fn arc(q: vec2<f32>, radius: f32, start: f32, span: f32) -> vec2<f32> {
    let a = atan2(q.y, q.x);
    let rel = rem_euclid(a - start, TAU);
    if rel <= span {
        return vec2<f32>(abs(length(q) - radius), rel / span);
    }
    let first = vec2<f32>(cos(start), sin(start)) * radius;
    let last = vec2<f32>(cos(start + span), sin(start + span)) * radius;
    let ds = length(q - first);
    let de = length(q - last);
    if ds < de {
        return vec2<f32>(ds, 0.0);
    }
    return vec2<f32>(de, 1.0);
}
