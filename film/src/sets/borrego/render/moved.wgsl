// Meshes the GPU moves (render/dynamic.rs), read from one array of moves bound as group 1:
// a carried mesh's placing (three rows of [turn | shift] per slot), a skin's node tetrahedra
// (three rows of [deformation | corner], then three of the normals' cofactors, after the
// part's time), or a figure's bones (two quaternions each: a dual quaternion).
@group(1) @binding(0) var<storage, read> moves: array<vec4<f32>>;

// A vertex is on a skin when this bit of its first bone is set.
const SKIN_BIT: u32 = 0x80000000u;

// `p` (w 1) or a direction (w 0) placed by the rows from `i`.
fn rows(i: u32, p: vec3<f32>, w: f32) -> vec3<f32> {
    let v = vec4(p, w);
    return vec3(dot(moves[i], v), dot(moves[i + 1u], v), dot(moves[i + 2u], v));
}

fn carry(slot: u32, p: vec3<f32>, w: f32) -> vec3<f32> {
    return rows(slot * 3u, p, w);
}

fn qmul(a: vec4<f32>, b: vec4<f32>) -> vec4<f32> {
    return vec4(
        a.w * b.xyz + b.w * a.xyz + cross(a.xyz, b.xyz),
        a.w * b.w - dot(a.xyz, b.xyz),
    );
}

fn qrotate(q: vec4<f32>, v: vec3<f32>) -> vec3<f32> {
    let b2 = dot(q.xyz, q.xyz);
    return v * (q.w * q.w - b2) + q.xyz * (dot(v, q.xyz) * 2.0) + cross(q.xyz, v) * (q.w * 2.0);
}

struct Bent {
    pos: vec3<f32>,
    normal: vec3<f32>,
};

// A skin or figure vertex moved, for the part whose moves start at `base`. A skin's triangle
// torn by its time collapses to a point, which draws nothing.
fn bend(base: u32, pos: vec3<f32>, normal: vec3<f32>, bones: vec2<u32>, share: f32) -> Bent {
    var out: Bent;
    if (bones.x & SKIN_BIT) != 0u {
        let t = base + 1u + (bones.x & ~SKIN_BIT) * 6u;
        if moves[base].x >= share {
            out.pos = vec3(0.0);
            out.normal = normal;
            return out;
        }
        out.pos = rows(t, pos, 1.0);
        let n = rows(t + 3u, normal, 0.0);
        out.normal = select(normal, normalize(n), dot(n, n) > 1e-24);
        return out;
    }
    // A figure: the dual quaternion `share` of bone a and the rest of bone b, the shorter way
    // round, as vehicles::draw::Dual::blend does.
    let ra = moves[base + bones.x * 2u];
    let da = moves[base + bones.x * 2u + 1u];
    let rb = moves[base + bones.y * 2u];
    let db = moves[base + bones.y * 2u + 1u];
    let sb = select(1.0 - share, share - 1.0, dot(ra, rb) < 0.0);
    var real = ra * share + rb * sb;
    var dual = da * share + db * sb;
    let len = length(real);
    if len < 1e-6 {
        real = ra;
        dual = da;
    } else {
        real = real / len;
        dual = dual / len;
    }
    let shift = qmul(dual, vec4(-real.xyz, real.w)) * 2.0;
    out.pos = qrotate(real, pos) + shift.xyz;
    out.normal = qrotate(real, normal);
    return out;
}
