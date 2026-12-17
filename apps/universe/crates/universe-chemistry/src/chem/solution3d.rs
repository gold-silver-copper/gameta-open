//! A beaker of solution in three dimensions: each molecule a lens counts drawn as the molecule
//! it is, its atoms as balls at six tenths of their van der Waals radii and their bonds at their
//! lengths, in the `solution` scene. Laid out as `solid/solution.wgsl` reads it.

use crate::solid::{Solid, View};

/// The water's lattice of places, one molecule a place: from `LO` in steps of `GAP`.
pub const NX: usize = 13;
pub const NY: usize = 8;
pub const NZ: usize = 13;
pub const GAP: f32 = 0.3;
pub const LO: [f32; 3] = [-1.95, -1.0, -1.95];
/// The beaker's inner radius.
pub const RADIUS: f32 = 2.0;
/// The scene's lengths an ångström of a molecule.
pub const ANGSTROM: f32 = 0.04;
/// What each place holds, at `CELLS + k`: 0 nothing, else 1 + the kind's index + 16 × the
/// molecule's turn's code.
pub const CELLS: usize = 16;
/// Each kind's atoms, `MAX_ATOMS` slots of five numbers (x, y, z and radius in the scene's
/// lengths, element) a kind; the kind's atom count at `1 + j`.
pub const TEMPLATES: usize = 1400;
pub const MAX_KINDS: usize = 8;
pub const MAX_ATOMS: usize = 16;
/// A burette over the beaker: 1 at `BURETTE` when it stands there, how full (0 to 1 of its
/// graduated length) at `BURETTE + 1`.
pub const BURETTE: usize = 12;

/// What an atom is drawn as.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Element {
    C,
    H,
    O,
    Cl,
    /// The nucleophile's atom, drawn as iodine.
    Nu,
    /// The carbocation's carbon, which carries the charge.
    CPlus,
    /// A lobe of the carbocation's empty p orbital (drawn as a faint glow, not a ball).
    Lobe,
    /// A sodium ion.
    Na,
    /// Where an ion's negative or positive charge sits (drawn as a soft glow, not a ball).
    Minus,
    Plus,
}

impl Element {
    /// Six tenths of the van der Waals radius, Å (iodine's for the nucleophile).
    pub fn radius(self) -> f64 {
        0.6 * match self {
            Self::C | Self::CPlus => 1.70,
            Self::H => 1.20,
            Self::O => 1.52,
            Self::Cl => 1.75,
            Self::Nu => 1.98,
            Self::Lobe => 1.5,
            // Na⁺'s ionic radius, 1.02 Å.
            Self::Na => 1.7,
            Self::Minus | Self::Plus => 4.,
        }
    }
    pub fn code(self) -> f32 {
        match self {
            Self::C => 0.,
            Self::H => 1.,
            Self::O => 2.,
            Self::Cl => 3.,
            Self::Nu => 4.,
            Self::CPlus => 5.,
            Self::Lobe => 6.,
            Self::Na => 7.,
            Self::Minus => 8.,
            Self::Plus => 9.,
        }
    }
}

/// A weak acid's beaker: its kinds in the order its holders count them, and their names.
pub const ACID_KINDS: [(Kind, &str); 4] = [
    (Kind::AceticAcid, "HA"),
    (Kind::Acetate, "A⁻"),
    (Kind::Hydronium, "H₃O⁺"),
    (Kind::Sodium, "Na⁺"),
];

/// The molecules a lens can count.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    MethylChloride,
    Hydroxide,
    Methanol,
    Chloride,
    TertButylChloride,
    TertButylCation,
    TertButylNu,
    Nucleophile,
    AceticAcid,
    Acetate,
    Hydronium,
    Sodium,
}

const TETRA_COS: f64 = -1. / 3.;
const C_H: f64 = 1.09;
const C_C: f64 = 1.54;
const C_CL: f64 = 1.78;
const C_O: f64 = 1.43;
const O_H: f64 = 0.96;
const C_I: f64 = 2.14;
/// The carboxyl group: C=O, C–O(H), and the carboxylate's two equal C–O.
const C_DOUBLE_O: f64 = 1.21;
const C_OH: f64 = 1.34;
const C_O_MINUS: f64 = 1.26;
const C_C_ACID: f64 = 1.52;
const O_H_PLUS: f64 = 0.98;

/// A unit vector in the x–y plane at `deg` degrees from +x.
fn planar(deg: f64) -> [f64; 3] {
    let a = deg.to_radians();
    [a.cos(), a.sin(), 0.]
}

/// A carboxyl carbon at the origin with its methyl along −x, and its oxygens.
fn carboxyl(atoms: &mut Vec<([f64; 3], Element)>, ionized: bool) {
    atoms.push(([0.; 3], Element::C));
    methyl(atoms, [-C_C_ACID, 0., 0.], [1., 0., 0.]);
    if ionized {
        // O–C–O at 125°, the charge shared by both oxygens.
        for s in [1., -1.] {
            atoms.push((mul(planar(s * 62.5), C_O_MINUS), Element::O));
        }
        atoms.push((mul(planar(0.), C_O_MINUS * 0.6), Element::Minus));
    } else {
        atoms.push((mul(planar(60.), C_DOUBLE_O), Element::O));
        let o = mul(planar(-60.), C_OH);
        atoms.push((o, Element::O));
        // C–O–H at 107°, the hydrogen toward the carbonyl's side.
        atoms.push((add(o, mul(planar(13.), O_H)), Element::H));
    }
}
/// C–C in the flat carbocation.
const C_C_PLUS: f64 = 1.47;

fn add(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
fn mul(a: [f64; 3], s: f64) -> [f64; 3] {
    [a[0] * s, a[1] * s, a[2] * s]
}
fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
fn unit(a: [f64; 3]) -> [f64; 3] {
    let l = crate::phys::dot(a, a).sqrt().max(1e-12);
    mul(a, 1. / l)
}

/// Three directions at the tetrahedral angle from `axis` and from each other.
fn tetra(axis: [f64; 3]) -> [[f64; 3]; 3] {
    let a = unit(axis);
    let helper = if a[0].abs() < 0.9 {
        [1., 0., 0.]
    } else {
        [0., 0., 1.]
    };
    let u = unit(cross(a, helper));
    let v = cross(a, u);
    let s = (1. - TETRA_COS * TETRA_COS).sqrt();
    [0., 1., 2.].map(|k: f64| {
        let phi = k * std::f64::consts::TAU / 3.;
        add(
            mul(a, TETRA_COS),
            add(mul(u, s * phi.cos()), mul(v, s * phi.sin())),
        )
    })
}

/// A carbon at `at` bonded along `out` (from it) to the rest, with hydrogens on its other
/// three tetrahedral places.
fn methyl(atoms: &mut Vec<([f64; 3], Element)>, at: [f64; 3], back: [f64; 3]) {
    atoms.push((at, Element::C));
    for d in tetra(back) {
        atoms.push((add(at, mul(d, C_H)), Element::H));
    }
}

/// A tert-butyl carbon at the origin with `head` bonded straight up (none for the flat
/// cation, whose methyls then lie in a plane round it).
fn tert_butyl(atoms: &mut Vec<([f64; 3], Element)>, head: Option<(f64, Element)>) {
    let up = [0., 1., 0.];
    match head {
        Some((bond, e)) => {
            atoms.push(([0.; 3], Element::C));
            atoms.push((mul(up, bond), e));
            for d in tetra(up) {
                let m = mul(d, C_C);
                methyl(atoms, m, mul(d, -1.));
            }
        }
        None => {
            atoms.push(([0.; 3], Element::CPlus));
            for k in 0..3 {
                let phi = k as f64 * std::f64::consts::TAU / 3.;
                let d = [phi.cos(), 0., phi.sin()];
                methyl(atoms, mul(d, C_C_PLUS), mul(d, -1.));
            }
            for s in [1., -1.] {
                atoms.push((mul(up, s * 1.05), Element::Lobe));
            }
        }
    }
}

impl Kind {
    /// Its atoms, Å, the middle of their reach at the origin.
    pub fn atoms(self) -> Vec<([f64; 3], Element)> {
        let up = [0., 1., 0.];
        let mut a = Vec::new();
        match self {
            Self::MethylChloride => {
                a.push(([0.; 3], Element::C));
                a.push((mul(up, C_CL), Element::Cl));
                for d in tetra(up) {
                    a.push((mul(d, C_H), Element::H));
                }
            }
            Self::Hydroxide => {
                a.push(([0.; 3], Element::O));
                a.push(([O_H, 0., 0.], Element::H));
                a.push(([0.; 3], Element::Minus));
            }
            Self::Methanol => {
                // C–O–H bent at 108.5°.
                let o = mul(up, C_O);
                let bend = (180f64 - 108.5).to_radians();
                a.push(([0.; 3], Element::C));
                a.push((o, Element::O));
                a.push((add(o, [O_H * bend.sin(), O_H * bend.cos(), 0.]), Element::H));
                for d in tetra(up) {
                    a.push((mul(d, C_H), Element::H));
                }
            }
            Self::Chloride => a.extend([([0.; 3], Element::Cl), ([0.; 3], Element::Minus)]),
            Self::Nucleophile => a.extend([([0.; 3], Element::Nu), ([0.; 3], Element::Minus)]),
            Self::TertButylChloride => tert_butyl(&mut a, Some((C_CL, Element::Cl))),
            Self::TertButylCation => tert_butyl(&mut a, None),
            Self::TertButylNu => tert_butyl(&mut a, Some((C_I, Element::Nu))),
            Self::AceticAcid => carboxyl(&mut a, false),
            Self::Acetate => carboxyl(&mut a, true),
            Self::Hydronium => {
                a.push(([0.; 3], Element::O));
                for d in tetra(up) {
                    a.push((mul(d, O_H_PLUS), Element::H));
                }
                a.push(([0.; 3], Element::Plus));
            }
            Self::Sodium => a.extend([([0.; 3], Element::Na), ([0.; 3], Element::Plus)]),
        }
        let (mut lo, mut hi) = ([f64::MAX; 3], [f64::MIN; 3]);
        for (p, e) in &a {
            for k in 0..3 {
                let (x, r) = (p.get(k).copied().unwrap_or(0.), e.radius());
                if let (Some(l), Some(h)) = (lo.get_mut(k), hi.get_mut(k)) {
                    *l = l.min(x - r);
                    *h = h.max(x + r);
                }
            }
        }
        let mid = [
            -(lo[0] + hi[0]) / 2.,
            -(lo[1] + hi[1]) / 2.,
            -(lo[2] + hi[2]) / 2.,
        ];
        a.into_iter().map(|(p, e)| (add(p, mid), e)).collect()
    }
}

/// A molecule's turn, coded in 18 bits: three angles about x, then y, then z, each in 64ths of
/// a full turn. The shader decodes the same code the same way.
fn code(kind: usize, i: usize) -> u32 {
    let mut x = (kind as u64 + 1)
        .wrapping_mul(0x9E37_79B9_7F4A_7C15)
        .wrapping_add((i as u64 + 1).wrapping_mul(0xBF58_476D_1CE4_E5B9));
    x ^= x >> 31;
    x = x.wrapping_mul(0xD6E8_FEB8_6659_FD93);
    x ^= x >> 29;
    (x & 0x3FFFF) as u32
}

/// The rotation a turn's code stands for: about x by its first angle, then y, then z.
pub fn rotation(code: u32) -> [[f32; 3]; 3] {
    let angle = |shift: u32| ((code >> shift) & 63) as f32 / 64. * std::f32::consts::TAU;
    let (a, b, g) = (angle(0), angle(6), angle(12));
    let (sa, ca, sb, cb, sg, cg) = (a.sin(), a.cos(), b.sin(), b.cos(), g.sin(), g.cos());
    // Rz(g) Ry(b) Rx(a).
    [
        [cg * cb, cg * sb * sa - sg * ca, cg * sb * ca + sg * sa],
        [sg * cb, sg * sb * sa + cg * ca, sg * sb * ca - cg * sa],
        [-sb, cb * sa, cb * ca],
    ]
}

/// Where an atom `p` (scene lengths from its molecule's middle) of a molecule turned by `code`
/// standing at place `k` is.
pub fn atom_at(k: usize, code: u32, p: [f32; 3]) -> [f32; 3] {
    let c = centre(k);
    let m = rotation(code);
    let mut out = c;
    for (o, row) in out.iter_mut().zip(m) {
        *o += row[0] * p[0] + row[1] * p[1] + row[2] * p[2];
    }
    out
}

/// The middle of place `k` of the lattice.
pub fn centre(k: usize) -> [f32; 3] {
    let mut out = LO;
    for (o, n) in out.iter_mut().zip([k % NX, (k / NX) % NY, k / (NX * NY)]) {
        *o += (n as f32 + 0.5) * GAP;
    }
    out
}

/// The places inside the beaker, in a fixed shuffled order: a kind's i-th molecule (of `kinds`
/// kinds, the kind `j`) stands at place `i * kinds + j`, so it keeps its place as counts change.
pub fn places() -> Vec<usize> {
    let mut p: Vec<usize> = (0..NX * NY * NZ)
        .filter(|k| {
            let c = centre(*k);
            (c[0] * c[0] + c[2] * c[2]).sqrt() + GAP * 0.75 < RADIUS
        })
        .collect();
    p.sort_by_key(|k| {
        let mut x = (*k as u64).wrapping_add(0x9E37_79B9_7F4A_7C15);
        x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        x ^ (x >> 31)
    });
    p
}

/// Where each kind's molecules stand: for kind `j` of `counts`, the places of its first
/// `counts[j]` molecules (fewer if the beaker has no more room for that kind).
pub fn standing(counts: &[usize]) -> Vec<Vec<usize>> {
    let p = places();
    let k = counts.len().max(1);
    counts
        .iter()
        .enumerate()
        .map(|(j, n)| (0..*n).filter_map(|i| p.get(i * k + j).copied()).collect())
        .collect()
}

/// The beaker's state for the shader: `counts[j]` molecules of `kinds[j]`, each the molecule
/// it is, turned its own fixed way at its own place.
pub fn solid(molecules: &[(usize, Kind)], view: View) -> Solid {
    let mut s = Solid::new("solution", view);
    let kinds = molecules.len().min(MAX_KINDS);
    s.put(0, kinds as f32);
    s.put(TEMPLATES + 5 * MAX_KINDS * MAX_ATOMS - 1, 0.);
    for (j, (_, kind)) in molecules.iter().take(kinds).enumerate() {
        let atoms = kind.atoms();
        s.put(1 + j, atoms.len().min(MAX_ATOMS) as f32);
        for (a, (p, e)) in atoms.iter().take(MAX_ATOMS).enumerate() {
            let at = TEMPLATES + 5 * (MAX_ATOMS * j + a);
            for (i, v) in p
                .iter()
                .map(|x| *x as f32 * ANGSTROM)
                .chain([e.radius() as f32 * ANGSTROM, e.code()])
                .enumerate()
            {
                s.put(at + i, v);
            }
        }
    }
    let counts: Vec<usize> = molecules.iter().take(kinds).map(|m| m.0).collect();
    for (j, places) in standing(&counts).iter().enumerate() {
        for (i, k) in places.iter().enumerate() {
            s.put(CELLS + k, (j as u32 + 1 + 16 * code(j, i)) as f32);
        }
    }
    s
}

/// What place `k` of the buffer `s` holds: its kind's index and its turn's code.
pub fn held(s: &Solid, k: usize) -> Option<(usize, u32)> {
    let v = s.data.get(CELLS + k).copied().unwrap_or(0.) as u32;
    ((v % 16) as usize).checked_sub(1).map(|j| (j, v / 16))
}

/// Names `molecules`' kinds (in their order) over each kind's first molecule, writes `lines`
/// down the picture's left, and puts the parts' spots at the first molecules of kinds `spots`.
pub fn dress(
    s: &mut Solid,
    counts: &[usize],
    names: &[&str],
    lines: Vec<(String, crate::Rgb)>,
    spots: &[usize],
) {
    let stand = standing(counts);
    let first = |j: usize| stand.get(j).and_then(|p| p.first()).map(|k| centre(*k));
    for (j, name) in names.iter().enumerate() {
        if let Some(c) = first(j) {
            s.label([c[0], c[1] + GAP * 0.6, c[2]], *name, crate::ink::INK);
        }
    }
    for (i, (t, col)) in lines.into_iter().enumerate() {
        s.flat
            .tag([0.06, 0.08 + 0.06 * i as f32], t, col, crate::Anchor::Start);
    }
    s.spots = spots.iter().map(|j| first(*j)).collect();
}

/// The view of the beaker: from the front, a little above.
pub fn view() -> View {
    View {
        at: [0., 0.2, 0.3],
        distance: 5.2,
        yaw: 0.45,
        pitch: 0.38,
    }
}

/// Stands a burette over the beaker of `s`, `full` (0 to 1) of its graduated length.
pub fn burette(s: &mut Solid, full: f64) {
    s.put(BURETTE, 1.);
    s.put(BURETTE + 1, full.clamp(0., 1.) as f32);
}

/// The view of the beaker with a burette over it: farther, and higher, to take in both.
pub fn view_with_burette() -> View {
    View {
        at: [0.2, 1.8, 0.0],
        distance: 8.6,
        yaw: 0.45,
        pitch: 0.3,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dist(a: [f64; 3], b: [f64; 3]) -> f64 {
        let d = [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
        crate::phys::dot(d, d).sqrt()
    }

    #[test]
    fn the_molecules_have_their_shapes_and_fit_their_places() {
        let all = [
            Kind::MethylChloride,
            Kind::Hydroxide,
            Kind::Methanol,
            Kind::Chloride,
            Kind::TertButylChloride,
            Kind::TertButylCation,
            Kind::TertButylNu,
            Kind::Nucleophile,
            Kind::AceticAcid,
            Kind::Acetate,
            Kind::Hydronium,
            Kind::Sodium,
        ];
        for k in all {
            for (p, e) in k.atoms() {
                let reach = crate::phys::dot(p, p).sqrt() + e.radius();
                assert!(reach * (ANGSTROM as f64) < GAP as f64 / 2., "{k:?}");
            }
        }
        // Methyl chloride: H–C–Cl at the tetrahedral angle.
        let a = Kind::MethylChloride.atoms();
        let (c, cl, h) = (a[0].0, a[1].0, a[2].0);
        let cos = crate::phys::dot(
            unit([cl[0] - c[0], cl[1] - c[1], cl[2] - c[2]]),
            unit([h[0] - c[0], h[1] - c[1], h[2] - c[2]]),
        );
        assert!((cos + 1. / 3.).abs() < 1e-9);
        assert!((dist(c, cl) - C_CL).abs() < 1e-9 && (dist(c, h) - C_H).abs() < 1e-9);
        // The carbocation is flat: its carbon and the three methyl carbons in one plane.
        let a = Kind::TertButylCation.atoms();
        let ys: Vec<f64> = a
            .iter()
            .filter(|(_, e)| matches!(e, Element::C | Element::CPlus))
            .map(|(p, _)| p[1])
            .collect();
        assert_eq!(ys.len(), 4);
        assert!(ys.iter().all(|y| (y - ys[0]).abs() < 1e-9));
        assert_eq!(Kind::TertButylChloride.atoms().len(), 14);
        // Acetic acid: eight atoms, the carboxyl flat (its carbons and oxygens in one plane);
        // acetate: one hydrogen fewer, its two C–O equal.
        let a = Kind::AceticAcid.atoms();
        assert_eq!(a.len(), 8);
        let heavy: Vec<[f64; 3]> = a
            .iter()
            .filter(|(_, e)| matches!(e, Element::C | Element::O))
            .map(|(p, _)| *p)
            .collect();
        assert!(heavy.iter().all(|p| (p[2] - heavy[0][2]).abs() < 1e-9));
        let a = Kind::Acetate.atoms();
        assert_eq!(a.len(), 8);
        // Each ion carries its charge; nothing else does.
        for k in all {
            let charged = k
                .atoms()
                .iter()
                .any(|(_, e)| matches!(e, Element::Minus | Element::Plus));
            let ion = matches!(
                k,
                Kind::Hydroxide
                    | Kind::Chloride
                    | Kind::Nucleophile
                    | Kind::Acetate
                    | Kind::Hydronium
                    | Kind::Sodium
            );
            assert_eq!(charged, ion, "{k:?}");
        }
        let (c, o1, o2) = (a[0].0, a[5].0, a[6].0);
        assert!((dist(c, o1) - C_O_MINUS).abs() < 1e-9 && (dist(c, o2) - C_O_MINUS).abs() < 1e-9);
        // tert-Butyl chloride: no two atoms closer than the shortest bond.
        let a = Kind::TertButylChloride.atoms();
        for (i, x) in a.iter().enumerate() {
            for y in a.iter().skip(i + 1) {
                assert!(dist(x.0, y.0) > 1.0);
            }
        }
    }

    #[test]
    fn the_buffer_holds_each_counted_molecule_at_its_place() {
        let mols = [
            (40, Kind::MethylChloride),
            (7, Kind::Hydroxide),
            (0, Kind::Chloride),
        ];
        let s = solid(&mols, view());
        let d = |i: usize| s.data.get(i).copied().unwrap_or(f32::NAN);
        let stand = standing(&[40, 7, 0]);
        assert_eq!((stand[0].len(), stand[1].len(), stand[2].len()), (40, 7, 0));
        assert_eq!((d(0), d(1), d(2), d(3)), (3., 5., 3., 2.));
        // The templates are the molecules' atoms in the scene's lengths.
        for (j, (_, kind)) in mols.iter().enumerate() {
            for (a, (p, e)) in kind.atoms().iter().enumerate() {
                let at = TEMPLATES + 5 * (MAX_ATOMS * j + a);
                assert_eq!(d(at), p[0] as f32 * ANGSTROM);
                assert_eq!(d(at + 3), e.radius() as f32 * ANGSTROM);
                assert_eq!(d(at + 4), e.code());
            }
        }
        let mut found = [0; 3];
        for k in 0..NX * NY * NZ {
            let Some((j, code)) = super::held(&s, k) else {
                continue;
            };
            found[j] += 1;
            assert!(stand[j].contains(&k));
            // Every atom of the turned molecule stays inside its place.
            let c = centre(k);
            for (p, e) in mols[j].1.atoms() {
                let q = atom_at(k, code, p.map(|x| x as f32 * ANGSTROM));
                let r = (0..3).map(|i| (q[i] - c[i]).powi(2)).sum::<f32>().sqrt();
                assert!(r + e.radius() as f32 * ANGSTROM < GAP / 2.);
            }
        }
        let held = found.iter().sum::<usize>();
        assert_eq!(found, [40, 7, 0]);
        assert_eq!(held, 47);
        // A kind's molecules keep their places as another kind's count changes.
        assert_eq!(standing(&[40, 30, 5])[0], stand[0]);
        // Room for every molecule the substitution lenses count.
        assert!(places().len() >= 4 * 200);
        // Within the 4096 numbers the renderer hands the shader.
        assert!(s.data.len() <= 4096);
    }
}
