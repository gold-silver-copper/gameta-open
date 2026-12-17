//! Hydrogen's orbitals from their formulas: ψ_nlm built by the symbolic core from the special
//! functions of mathematics (an associated Laguerre polynomial, a solid spherical harmonic from
//! a Legendre polynomial), checked to satisfy Hψ = Eψ by the rules, and drawn in three
//! dimensions by the very expression the checks were made on (a program the shader runs). The
//! lens it rests on, the search for hydrogen's levels, gives the level's energy, set against
//! the energy the formula has.

use crate::chem::orbital::{BOHR, Orbital};
use crate::math::number::square_root_of;
use crate::math::special::{self, Checked};
use crate::math::vector_calculus::in_spherical;
use crate::phys::KE2;
use crate::sym::{self, Book, Tree};
use crate::units::*;
use crate::{
    Anchor, Axis, Lens, Model, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Switch,
    ink,
};
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

const LEVEL_N: Slider<Pure> = Slider::new(0, Range::new("level n", 1., 3., 2.).whole());
const TURNS_L: Slider<Pure> = Slider::new(1, Range::new("turns l", 0., 2., 1.).whole());
const TURNS_M: Slider<Pure> = Slider::new(2, Range::new("turns about z, m", -2., 2., 0.).whole());

pub const ORBITALS_PARAMS: &[Param] = &[LEVEL_N.param, TURNS_L.param, TURNS_M.param];

/// An electron volt and a node: the rows' units.
const EV: Q<ElectronVolt> = Q::new(1.);
const NODE: Q<count::Nodes> = Q::new(1.);

/// A hartree, eV: the energy unit of the formulas (Bohr radii and hartrees), k e²/a₀.
fn hartree() -> f64 {
    KE2 / BOHR
}

/// One orbital, built and checked once.
#[derive(Clone, Debug)]
pub struct Built {
    pub psi: Tree,
    pub book: Book,
    pub xyz: [u16; 3],
    pub checked: Checked,
    /// ψ as the shader's program.
    pub program: Vec<f32>,
    /// The largest |ψ| found, and the radius (Bohr radii) out to which ψ² stays above 10⁻⁴ of
    /// its largest.
    pub top: f64,
    pub reach: Q<BohrRadius>,
    /// √(∫ψ² dV) of the formula: midpoint sums over r, cos θ and φ, out to 5n² + 4 Bohr radii.
    pub size: f64,
}

impl Built {
    /// ψ as a student reads it: r for √(x² + y² + z²).
    pub fn shown(&self) -> String {
        let mut book = self.book.clone();
        let r = book.var("r", crate::units::Dim::ONE, 1.);
        let xyz = self.xyz.map(|v| Tree::leaf(sym::S::Var(v)));
        let root = special::radius(&xyz);
        fn swap(t: &Tree, what: &Tree, by: &Tree) -> Tree {
            if t == what {
                return by.clone();
            }
            Tree {
                op: t.op,
                kids: t.kids.iter().map(|k| swap(k, what, by)).collect(),
                tag: t.tag,
            }
        }
        swap(&self.psi, &root, &r).show(&book)
    }
}

/// The orbitals built so far, by n, l, m.
/// The orbitals built, each under what was asked wrong as it was built ([`crate::law::asked`]):
/// one built while a law gave wrong answers is never read when none does.
type Kept = HashMap<((usize, usize, i64), crate::law::Asked), Built>;

fn kept() -> &'static Mutex<Kept> {
    static KEPT: OnceLock<Mutex<Kept>> = OnceLock::new();
    KEPT.get_or_init(|| Mutex::new(HashMap::new()))
}

static LAW: crate::law::Law = crate::law::Law::new("orbitals");

/// Hydrogen's orbitals' own law, as a law called: ψ_nlm (real; m < 0 the sine's) at `p`, in
/// Bohr radii from the proton, by its formula built and checked, over its size: ∫ψ² dV = 1.
/// Nothing where the formula cannot be built.
pub fn orbital_at(n: usize, l: usize, m: i64, p: [f64; 3]) -> f64 {
    let at = || {
        kept().lock().ok().and_then(|k| {
            k.get(&((n, l, m), crate::law::asked()))
                .map(|b| sym::program::run(&b.program, p) / b.size)
        })
    };
    let v = at().or_else(|| built(n, l, m).and_then(|_| at()));
    LAW.gives(v.unwrap_or(0.))
}

/// √(∫ψ² dV) of a program in x, y, z out to `far`: the integral in spherical coordinates by
/// changing coordinates' own law (its pieces by the integral's), the root by the root's.
fn size_of(program: &[f32], far: f64) -> f64 {
    use crate::math::trigonometry::{cos, sin};
    let squared = |r: f64, th: f64, ph: f64| {
        let across = r * sin(th);
        let v = sym::program::run(program, [across * cos(ph), across * sin(ph), r * cos(th)]);
        v * v
    };
    square_root_of(in_spherical(squared, far, 72)).max(1e-300)
}

/// ψ_nlm, built and checked (once in a run; kept).
pub fn built(n: usize, l: usize, m: i64) -> Option<Built> {
    let kept = kept();
    if let Some(b) = kept
        .lock()
        .ok()
        .and_then(|k| k.get(&((n, l, m), crate::law::asked())).cloned())
    {
        return Some(b);
    }
    let rules = sym::compile(crate::math::rules::all()).ok()?;
    let (book, xyz, t, _) = special::book();
    let q = special::legendre_q(l, m.unsigned_abs() as usize, t, &rules)?;
    let xyz_t = xyz.map(|v| Tree::leaf(sym::S::Var(v)));
    let psi = special::hydrogen(n, l, m, &xyz_t, &q);
    let checked = special::check(n, l, m, &rules);
    let program = sym::program::compile(&psi, xyz, &book.values())?;
    // Its size: |ψ| over a grid through the ball, out to 5n² Bohr radii.
    let far = 5. * (n * n) as f64 + 4.;
    let mut top: f64 = 0.;
    let mut by_r = vec![0f64; 64];
    for i in 0..24 {
        for j in 0..24 {
            for k in 0..24 {
                let p = [i, j, k].map(|c| (f64::from(c) + 0.5) / 24. * 2. * far - far);
                let v = sym::program::run(&program, p).abs();
                top = top.max(v);
                let r = square_root_of(p[0] * p[0] + p[1] * p[1] + p[2] * p[2]);
                let at = ((r / far) * 64.) as usize;
                if let Some(s) = by_r.get_mut(at) {
                    *s = s.max(v);
                }
            }
        }
    }
    let top = top.max(1e-300);
    let last = by_r
        .iter()
        .rposition(|v| v * v >= 1e-4 * top * top)
        .unwrap_or(63);
    let reach = (last + 1) as f64 / 64. * far;
    let size = size_of(&program, far);
    let b = Built {
        psi,
        book,
        xyz,
        checked,
        program,
        top,
        reach: Q::<BohrRadius>::new(1.) * reach,
        size,
    };
    if let Ok(mut k) = kept.lock() {
        k.insert(((n, l, m), crate::law::asked()), b.clone());
    }
    Some(b)
}

/// Hydrogen's orbitals from their formulas, on the search for its levels.
#[derive(Clone)]
pub struct Orbitals {
    /// The search for the levels (the lens beneath).
    pub levels: Orbital,
    pub n: usize,
    pub l: usize,
    pub m: i64,
    pub built: Option<Built>,
}

impl Orbitals {
    pub fn new(seed: u64) -> Self {
        let mut o = Self {
            levels: Orbital::new(seed),
            n: 0,
            l: 0,
            m: 0,
            built: None,
        };
        o.set(&[2., 1., 0.]);
        o
    }
    /// The energy ψ has by Hψ/ψ at a point off its nodes, eV.
    pub fn formula_energy(&self) -> f64 {
        let Some(b) = &self.built else {
            return f64::NAN;
        };
        // A point where ψ is well away from 0: along a slant, at the ψ² ring's distance.
        let r = (self.n * self.n) as f64;
        let p = [0.43 * r, 0.31 * r, 0.62 * r];
        special::local_energy(&b.psi, b.xyz, &b.book, p) * hartree()
    }
    /// Bohr's levels, eV: −(k e²/2a₀)/n².
    pub fn law(&self) -> f64 {
        -hartree() / (2. * (self.n * self.n) as f64)
    }
    /// ψ along a line through the proton (a slant that misses the nodal planes), at distance s
    /// in Bohr radii (negative: the other way), over its largest.
    pub fn along(&self, s: f64) -> f64 {
        let Some(b) = &self.built else { return 0. };
        let d = [0.48, 0.36, 0.8];
        sym::program::run(&b.program, d.map(|c| c * s)) / b.top
    }
    /// How many times ψ changes sign along the slant outward (its radial nodes).
    pub fn nodes(&self) -> usize {
        let Some(b) = &self.built else { return 0 };
        let steps = 2000;
        let mut last = 0.;
        let mut count = 0;
        for i in 1..=steps {
            let v = self.along(b.reach.value() * 1.5 * f64::from(i) / f64::from(steps));
            if v * last < 0. {
                count += 1;
            }
            if v != 0. {
                last = v;
            }
        }
        count
    }
    fn mark(c: Option<bool>) -> &'static str {
        match c {
            Some(true) => "proved",
            Some(false) => "refuted",
            None => "out of reach",
        }
    }
}

impl Model for Orbitals {
    fn set(&mut self, values: &[f64]) {
        let [n, l, m] = [LEVEL_N, TURNS_L, TURNS_M].map(|s| s.read(values).value());
        let n = (n as usize).clamp(1, 3);
        let l = (l as usize).min(n - 1);
        let m = (m as i64).clamp(-(l as i64), l as i64);
        if (n, l, m) != (self.n, self.l, self.m) {
            (self.n, self.l, self.m) = (n, l, m);
            self.levels.set(&[n as f64]);
            self.built = built(n, l, m);
        }
    }
    fn switch(&mut self, index: usize, on: bool) {
        self.levels.switch(index, on);
    }
    fn step(&mut self, dt: crate::Dt) {
        self.levels.step(dt);
    }
    fn observables(&self) -> Vec<Observable> {
        vec![
            Row::new("the level's energy, searched", self.levels.energy)
                .against(EV * self.formula_energy())
                .row(),
            Row::new("energy by Hψ/ψ, the formula", EV * self.formula_energy())
                .against(EV * self.law())
                .row(),
            Row::new("shells where ψ is 0", NODE * self.nodes() as f64)
                .against(NODE * (self.n - self.l - 1) as f64)
                .row(),
        ]
    }
    fn draw(&self, stage: &mut Stage) {
        // A slice of ψ² through the proton (the plane of z and the slant), gold where ψ is
        // negative, blue where positive; the proton in the middle.
        let Some(b) = &self.built else { return };
        let (cx, cy, half) = (0.62f32, 0.5f32, 0.42f32);
        let cells = 46;
        for i in 0..cells {
            for j in 0..cells {
                let u = (f64::from(i) + 0.5) / f64::from(cells) * 2. - 1.;
                let w = (f64::from(j) + 0.5) / f64::from(cells) * 2. - 1.;
                let reach = b.reach.value();
                let p = [0.6 * u * reach, 0.8 * u * reach, -w * reach];
                let v = sym::program::run(&b.program, p) / b.top;
                let a = v.abs() as f32;
                if a < 0.02 {
                    continue;
                }
                let at = [cx + half * u as f32, cy + half * w as f32];
                let col = if v >= 0. { ink::COOL } else { ink::GOLD };
                stage.disc(at, half / cells as f32 * 1.1, col, a.min(1.), 0.4);
            }
        }
        stage.disc([cx, cy], 0.008, ink::HOT, 1., 1.);
        let c = b.checked;
        stage.tag(
            [0.06, 0.08],
            format!(
                "Hψ = Eψ by the rules: {} · Laguerre {} · Legendre {} · ∇²(rˡY) = 0 {}",
                Self::mark(c.schrodinger),
                Self::mark(c.laguerre),
                Self::mark(c.legendre),
                Self::mark(c.harmonic)
            ),
            ink::MUTED,
            Anchor::Start,
        );
        let mut f = b.shown();
        if f.chars().count() > 90 {
            f = f.chars().take(88).collect::<String>() + "…";
        }
        stage.tag([0.06, 0.95], format!("ψ = {f}"), ink::INK, Anchor::Start);
        stage.tag(
            [cx + half, cy + half + 0.03],
            format!("{} nm across", crate::short(2. * b.reach.value() * BOHR)),
            ink::MUTED,
            Anchor::End,
        );
    }
    fn plot(&self) -> Plot {
        let reach = self.built.as_ref().map_or(10., |b| b.reach.value());
        Plot {
            x: Axis::new(
                "distance along a line through the proton",
                -reach * BOHR,
                reach * BOHR,
            )
            .of::<crate::units::Nanometre>(),
            y: Axis::new("ψ, of its largest", -1.05, 1.05),
            series: vec![Series::law(
                "the formula",
                -reach * BOHR,
                reach * BOHR,
                400,
                |s| self.along(s / BOHR),
            )],
        }
    }
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        vec![("orbital", &self.levels)]
    }
    fn spots(&self) -> Vec<Option<[f32; 2]>> {
        vec![Some([0.62, 0.5])]
    }
    fn solid(&self) -> Option<crate::solid::Solid> {
        let b = self.built.as_ref()?;
        let mut s = crate::solid::Solid::new(
            "hydrogen",
            crate::solid::View {
                at: [0., 0., 0.],
                distance: 2.6,
                yaw: 0.6,
                pitch: 0.35,
            },
        );
        let ball = 1.0f32;
        s.put(0, (b.reach.value() / f64::from(ball)) as f32);
        s.put(1, (1. / b.top) as f32);
        s.put(2, ball);
        s.put(3, 14.);
        s.put(8, (b.program.len() / 2) as f32);
        for (i, v) in b.program.iter().enumerate() {
            s.put(9 + i, *v);
        }
        // The checks and the formula, on the picture's own stage as the flat picture has them.
        let mut flat = Stage::default();
        self.draw(&mut flat);
        s.flat.tags = flat.tags;
        s.labels.push(crate::solid::Label {
            at: [0., 0., 0.],
            text: "proton".to_owned(),
            color: ink::HOT,
        });
        s.spots = vec![Some([0., 0., 0.])];
        Some(s)
    }
    crate::inside!(levels);
}

pub const ORBITALS: Lens = Lens {
    scale: Some(-10),
    params: ORBITALS_PARAMS,
    switches: &[Switch::part(
        "the search for the levels",
        "orbital",
        &["the level's energy, searched"],
    )],
    ..super::spine::lens_of("orbitals", "4E", |seed| Box::new(Orbitals::new(seed)))
};

#[cfg(test)]
mod tests {
    use super::*;

    /// The norm an orbital is divided by is worked by the integral's and the root's own code:
    /// each asked wrong moves the orbital called, and an orbital built under a wrong law is
    /// never read once none is asked.
    #[test]
    fn an_orbital_s_norm_runs_the_integral_and_the_root() {
        let at = [0.7, 0.2, -0.4];
        let right = orbital_at(1, 0, 0, at);
        for key in ["roots", "accumulation", "change-coordinates"] {
            let wrong = crate::law::wrong(key, || orbital_at(1, 0, 0, at));
            assert!((wrong / right - 1.).abs() > 0.05, "{key}: {wrong} {right}");
        }
        assert_eq!(orbital_at(1, 0, 0, at).to_bits(), right.to_bits());
    }

    #[test]
    fn the_formula_s_energy_is_bohr_s_and_the_search_s_and_the_shader_runs_the_formula() {
        for (n, l, m) in [(1., 0., 0.), (2., 1., 0.), (3., 2., -1.)] {
            let mut o = Orbitals::new(1);
            o.set(&[n, l, m]);
            let e = o.formula_energy();
            assert!(
                (e / o.law() - 1.).abs() < 1e-3,
                "{n}{l}{m}: {e} {}",
                o.law()
            );
            assert!(
                (o.levels.energy.value() / e - 1.).abs() < 0.05,
                "{} {e}",
                o.levels.energy.value()
            );
            assert_eq!(o.nodes(), (n - l - 1.) as usize, "{n}{l}{m}");
            let b = o.built.clone().unwrap();
            assert_eq!(b.checked.schrodinger, Some(true), "{n}{l}{m}");
            // The program the shader runs is the tree, at points.
            let mut vals = b.book.values();
            for p in [[0.5, 1.2, -0.7], [3.1, -0.4, 2.2]] {
                for (v, c) in b.xyz.iter().zip(p) {
                    vals[usize::from(*v)] = c;
                }
                let want = b.psi.eval(&vals);
                let got = sym::program::run(&b.program, p);
                assert!(
                    (want - got).abs() <= 1e-5 * want.abs().max(1e-6),
                    "{want} {got}"
                );
            }
            let s = o.solid().unwrap();
            assert_eq!(s.data.get(8).copied(), Some((b.program.len() / 2) as f32));
        }
    }
}
