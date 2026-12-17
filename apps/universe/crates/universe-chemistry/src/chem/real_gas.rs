//! A real gas: van der Waals's two corrections, seen in pressure's box. Its molecules are hard
//! spheres of their own size, so each has less room than the box (b) and they meet the walls
//! more often than an ideal gas's would; and each pulls on the others by the intermolecular
//! forces' own law (London's dispersion, called), so those about to meet a wall are held back by
//! those behind them and push it less (a). The walls' push, counted, against van der Waals's
//! equation with b worked apart from the spheres' size and a from London's closed form.

use super::intermolecular_forces::dispersion;
use crate::kit::{self, Graph};
use crate::math::number::square_root_of;
use crate::phys::constants::{ELECTRON_MASS, ELEMENTARY, PERMITTIVITY, PLANCK};
use crate::phys::law::ideal_gas;
use crate::phys::{Measured, Molecules, Pressure};
use crate::units::*;
use crate::{
    AVOGADRO, Anchor, Axis, Model, Observable, Param, Plot, Range, Row, Slider, Stage, Switch, ink,
};

/// The sliders, each in its unit.
const PUT_IN: Slider<count::Molecules> = Slider::new(
    0,
    Range::new("model atoms put in", 60., 400., 400.)
        .whole()
        .sym("n"),
);
const TEMPERATURE: Slider<Kelvin> =
    Slider::new(1, Range::new("temperature", 150., 600., 150.).sym("T"));

pub const PARAMS: &[Param] = &[PUT_IN.param, TEMPERATURE.param];

/// Xenon: where two atoms touch (twice its van der Waals radius), nm, and its molar mass.
pub const CONTACT: f64 = 0.44;
pub const MASS: f64 = 131.3;
/// Xenon's polarisability (α/4πε₀, a volume: 4.04 Å³).
pub const POLARISABILITY: Q<CubicNanometre> = Q::new(0.004_04);
/// How far the pull is followed, nm; the distances its law is read at from contact out to
/// there (as the gas is filled), the pull between two of them the energy's fall across.
pub const REACH: f64 = 1.5;
const TABLE: usize = 120;
/// The pull changes slowly beside a tick: it is given as one kick every tenth of a ps.
const PULL_EVERY: Q<Picosecond> = Q::new(0.1);
/// Where two atoms touch when their own volume is taken away, nm: small enough that their room
/// is a few thousandths of the box's, large enough that they still meet and share their motion
/// (points would keep the speeds they were given for ever).
const POINT: f64 = 0.12;
/// The window the walls' push is read over, ps; the most windows kept; the kernel's picoseconds
/// a second of the viewer's time.
const WINDOW: f64 = 4.;
const WINDOWS: usize = 3000;
const PACE: f64 = 60.;
const MOMENTUM: Q<DaltonNanometrePerPicosecond> = Q::new(1.);
const PS: Q<Picosecond> = Q::new(1.);
const NM: Q<Nanometre> = Q::new(1.);
const MOLECULE: Q<MoleculeCount> = Q::new(1.);
const KJ_MOL: Q<KilojoulePerMole> = Q::new(1.);
const PASCAL: Q<Pascal> = Q::new(1.);

/// A model gas in pressure's box: atoms of xenon's size, mass and polarisability, whose pull
/// (Coulomb's dipoles, called) is about half xenon's measured well, so it is not xenon: at
/// 150 K xenon itself would condense, the model gas does not.
#[derive(Clone)]
pub struct RealGas {
    pub p: Pressure,
    pub put_in: Q<count::Molecules>,
    /// Whether the atoms pull on each other, and whether they have their own size.
    pub pull: bool,
    pub own: bool,
    seed: u64,
    /// The dispersion energy of two atoms at each distance of the table, from contact out to
    /// [`REACH`] (its law called at each; see [`RealGas::pull_at`]).
    table: Vec<Q<KilojoulePerMole>>,
    /// The time since the pull was last given.
    owed: Q<Picosecond>,
    pushed: Q<DaltonNanometrePerPicosecond>,
    span: Q<Picosecond>,
    /// The walls' push in each window read since the box was filled.
    pub pushes: crate::Tape<Q<Megapascal>>,
}

/// van der Waals's b for spheres touching at `contact`: the room one takes from another's
/// centre, half the sphere of radius `contact` round it, 2π σ³/3 a molecule.
pub fn own_volume(contact: Q<Nanometre>) -> Q<CubicNanometre> {
    (contact * contact * contact * (2. * std::f64::consts::PI / 3.)).to()
}

/// London's dispersion energy of two atoms of `polarisability` touching at `contact`, worked
/// apart in its closed form: (3/4) ħω₀ α²/σ⁶, ω₀ the cloud's own rate on the spring
/// e²/(4πε₀α) (a mole of pairs).
pub fn depth(polarisability: Q<CubicNanometre>, contact: Q<Nanometre>) -> Q<KilojoulePerMole> {
    let alpha = polarisability.to::<CubicMetre>().value();
    let k = ELEMENTARY.value() * ELEMENTARY.value()
        / (4. * std::f64::consts::PI * PERMITTIVITY.value() * alpha);
    let hbar = PLANCK.value() / (2. * std::f64::consts::PI);
    let rate = (k / ELECTRON_MASS.value()).sqrt();
    let sigma = contact.to::<Metre>().value();
    let joules = 0.75 * hbar * rate * alpha * alpha / sigma.powi(6);
    KJ_MOL * (joules * AVOGADRO / 1e3)
}

/// van der Waals's a for atoms touching at `contact` that pull as London's r⁻⁶ of `depth` at
/// contact, out to [`REACH`]: b ε (1 − (σ/reach)³), a pair of molecules' worth.
pub fn pull_constant(depth: Q<KilojoulePerMole>, contact: Q<Nanometre>) -> f64 {
    let s = contact.value() / REACH;
    own_volume(contact).value() * depth.value() * (1. - s * s * s)
}

impl RealGas {
    pub fn new(seed: u64) -> Self {
        let mut g = Self {
            p: Pressure::new(seed),
            put_in: PUT_IN.start(),
            pull: true,
            own: true,
            seed,
            table: Vec::new(),
            owed: PS * 0.,
            pushed: MOMENTUM * 0.,
            span: PS * 0.,
            pushes: crate::Tape::new(WINDOWS),
        };
        g.fill();
        g
    }
    /// The atoms' radius: half the contact distance, or a point's while their own volume is
    /// taken away.
    pub fn radius(&self) -> f64 {
        if self.own { CONTACT / 2. } else { POINT / 2. }
    }
    /// The square of the distance of the table's `i`th entry, nm², evenly spaced from
    /// contact's to the reach's (so a pair is found in it by the square of its distance).
    fn table_at(i: usize) -> f64 {
        let (lo, hi) = (CONTACT * CONTACT, REACH * REACH);
        lo + (hi - lo) * i as f64 / TABLE as f64
    }
    /// The pull between two atoms whose distance squared is `rr` nm², over that distance
    /// (kJ/mol a nm², toward each other): twice the dispersion energy's fall across the
    /// table's step there (F/r = −dE/dr / r = −2 dE/d(r²)); none nearer than contact or beyond
    /// the reach.
    fn pull_at(&self, rr: f64) -> f64 {
        let lo = CONTACT * CONTACT;
        let step = (REACH * REACH - lo) / TABLE as f64;
        if rr < lo || rr >= REACH * REACH {
            return 0.;
        }
        let k = (((rr - lo) / step) as usize).min(TABLE - 1);
        match (self.table.get(k), self.table.get(k + 1)) {
            (Some(near), Some(far)) => 2. * (*far - *near).value() / step,
            _ => 0.,
        }
    }
    /// The box filled again: the atoms on a lattice, each at the speed of the temperature (none
    /// moving while the motion is taken away); the pull's law read at each distance.
    pub fn fill(&mut self) {
        self.table = (0..=TABLE)
            .map(|i| dispersion(POLARISABILITY, NM * square_root_of(Self::table_at(i))))
            .collect();
        let r = self.radius();
        let m = self.p.gas.mm();
        let n = self.put_in.value() as usize;
        m.radius = r;
        m.balls = Molecules::new(self.seed, n, m.size, r, MASS).balls;
        m.mass = [MASS; 2];
        self.p.speed_all();
        // The new atoms owe the pull nothing of the old ones' time.
        self.owed = PS * 0.;
        self.clear();
    }
    fn clear(&mut self) {
        self.pushed = MOMENTUM * 0.;
        self.span = PS * 0.;
        self.pushes.clear();
    }
    /// Each pair within the pull's reach drawn together along their line for `h` ps: the
    /// pull over the mass (kJ/mol a nm over g/mol is nm/ps², 1 kJ/g = 1 nm²/ps²).
    fn pulled(&mut self, h: f64) {
        let m = self.p.gas.m();
        // The atoms sorted into cells as wide as the reach at least: a pair within it lies in
        // one cell or two neighbouring ones.
        let side = m.size.map(|s| ((s / REACH) as isize).max(1));
        let cell = |p: [f64; 3]| -> [isize; 3] {
            let mut c = [0; 3];
            for (((c, x), s), n) in c.iter_mut().zip(p).zip(m.size).zip(side) {
                *c = ((x / s * n as f64) as isize).clamp(0, n - 1);
            }
            c
        };
        let [nx, ny, nz] = side;
        let index = |[x, y, z]: [isize; 3]| -> Option<usize> {
            let inside = (0..nx).contains(&x) && (0..ny).contains(&y) && (0..nz).contains(&z);
            inside.then_some(((x * ny + y) * nz + z) as usize)
        };
        let mut grid = vec![Vec::new(); (nx * ny * nz) as usize];
        for (i, b) in m.balls.iter().enumerate() {
            if let Some(g) = index(cell(b.p)).and_then(|k| grid.get_mut(k)) {
                g.push(i);
            }
        }
        let mut kicks = Vec::new();
        for (i, a) in m.balls.iter().enumerate() {
            let [x, y, z] = cell(a.p);
            let near = (0..27)
                .filter_map(|k: isize| index([x + k / 9 - 1, y + k / 3 % 3 - 1, z + k % 3 - 1]));
            let partners = near.flat_map(|g| grid.get(g).into_iter().flatten());
            for &j in partners.filter(|j| **j > i) {
                let Some(b) = m.balls.get(j) else {
                    continue;
                };
                let d = [b.p[0] - a.p[0], b.p[1] - a.p[1], b.p[2] - a.p[2]];
                let dd = d[0] * d[0] + d[1] * d[1] + d[2] * d[2];
                let f = self.pull_at(dd);
                if f != 0. {
                    kicks.push((i, j, d.map(|c| c * f / MASS * h)));
                }
            }
        }
        let m = self.p.gas.mm();
        for (i, j, k) in kicks {
            if let Some(x) = m.balls.get_mut(i) {
                for (v, c) in x.v.iter_mut().zip(k) {
                    *v += c;
                }
            }
            if let Some(y) = m.balls.get_mut(j) {
                for (v, c) in y.v.iter_mut().zip(k) {
                    *v -= c;
                }
            }
        }
    }
    /// One tick: the atoms pull on each other; the six walls' push counted (each atom meeting one
    /// gives twice its momentum across); then the gas moves.
    pub fn tick(&mut self, h: crate::Dt) {
        self.owed = self.owed + PS * h.s();
        if self.pull && self.owed >= PULL_EVERY {
            self.pulled(self.owed.value());
        }
        if self.owed >= PULL_EVERY {
            self.owed = PS * 0.;
        }
        let m = self.p.gas.mm();
        let r = m.radius;
        for b in &m.balls {
            for ((x, v), side) in b.p.iter().zip(b.v).zip(m.size) {
                let next = x + v * h.s();
                if (v > 0. && next > side - r) || (v < 0. && next < r) {
                    self.pushed = self.pushed + MOMENTUM * (2. * MASS * v.abs());
                }
            }
        }
        m.tick(h);
        self.span = self.span + PS * h.s();
        if self.span.value() >= WINDOW {
            let [x, y, z] = m.size.map(|s| NM * (s - 2. * r));
            let area = (x * y + y * z + z * x) * 2.;
            self.pushes.push((self.pushed / (self.span * area)).to());
            self.pushed = MOMENTUM * 0.;
            self.span = PS * 0.;
        }
    }
    /// The walls' push measured: the mean of the windows.
    pub fn measured(&self) -> Q<Megapascal> {
        let n = self.pushes.len().max(1) as f64;
        self.pushes.iter().fold(MPA0, |s, p| s + *p) / n
    }
    /// The ideal gas law's pressure of `n` molecules in the room `v`, at the temperature set.
    fn ideal_in(&self, n: f64, v: Q<CubicNanometre>) -> Q<Megapascal> {
        ideal_gas(MOLECULE * n, self.p.gas.temperature(), v).to()
    }
    /// van der Waals's pressure of `n` molecules, worked apart: n R T / (V − n b) − a (n/V)²,
    /// V the room the centres move in, b from the contact distance, a from London's closed
    /// form at contact (kJ/mol nm³ a pair, so a (n/V)² is kJ/mol a nm³: 10²⁷/N_A kPa).
    pub fn law(&self, n: f64) -> Q<Megapascal> {
        let v = self.p.gas.m().space();
        let room = self.ideal_in(n, v - own_volume(NM * CONTACT) * n);
        let a = pull_constant(depth(POLARISABILITY, NM * CONTACT), NM * CONTACT);
        let per_nm3 = n / v.value();
        let held = PASCAL * (a * per_nm3 * per_nm3 * 1e30 / AVOGADRO);
        room - held.to()
    }
    /// The ideal gas law's pressure of `n` molecules in the box, worked apart.
    pub fn ideal(&self, n: f64) -> Q<Megapascal> {
        self.ideal_in(n, self.p.gas.m().space())
    }
}

/// No pressure.
const MPA0: Q<Megapascal> = Q::new(0.);

impl Model for RealGas {
    fn set(&mut self, values: &[f64]) {
        let (n, t) = (PUT_IN.read(values), TEMPERATURE.read(values));
        if self.p.retune(t) {
            self.clear();
        }
        if n != self.put_in {
            self.put_in = n;
            self.fill();
        }
    }
    fn switch(&mut self, index: usize, on: bool) {
        match index {
            0 if on != self.pull => {
                self.pull = on;
                self.fill();
            }
            1 if on != self.own => {
                self.own = on;
                self.fill();
            }
            _ => {}
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        for h in crate::ticks(dt.at_most(0.1) * PACE, crate::step!(crate::phys::TICK)) {
            self.tick(h);
        }
        // The gas held at the temperature set, as the box's walls would hold it.
        let t = self.p.gas.temperature().value();
        if self.p.moving {
            self.p.gas.mm().thermostat(t, None);
        }
        self.p.gas.read();
    }
    fn observables(&self) -> Vec<Observable> {
        let n = self.put_in.value();
        vec![
            Row::new("pressure on the walls", self.measured())
                .against(self.law(n))
                .row()
                .waiting_if(self.pushes.len() < 2),
            Row::new("an ideal gas's pressure", self.ideal(n)).row(),
        ]
    }
    fn conditions(&self) -> Vec<Observable> {
        let contact = self.table.first().copied().unwrap_or(KJ_MOL * 0.);
        vec![Row::new("London energy at contact", contact).row()]
    }
    fn draw(&self, stage: &mut Stage) {
        let m = self.p.gas.m();
        m.draw_box(stage, 0.105, |_, _| ink::VIOLET);
        stage.tag(
            [1.54, 0.12],
            format!("walls {} MPa", crate::short(self.measured().value())),
            ink::INK,
            Anchor::End,
        );
        stage.tag(
            [1.54, 0.17],
            format!(
                "ideal {} MPa",
                crate::short(self.ideal(self.put_in.value()).value())
            ),
            ink::MUTED,
            Anchor::End,
        );
        kit::note(
            stage,
            "a model gas: atoms of xenon's size and mass, pulling on each other",
        );
    }
    fn plot(&self) -> Plot {
        let n = self.put_in;
        let top = self.law(PUT_IN.max().value()).value() * 1.1;
        Graph::<count::Molecules, Megapascal>::new(
            Axis::new("model atoms", 0., 410.),
            Axis::new("pressure", 0., top),
        )
        .law_named("van der Waals", |n| self.law(n.value()))
        .law_named("ideal gas", |n| self.ideal(n.value()))
        .now((n, self.measured()), ink::VIOLET)
        .done()
    }
    fn poke(&mut self) {
        self.fill();
    }
    fn spots(&self) -> Vec<Option<[f32; 2]>> {
        vec![Some([0.8, 0.55])]
    }
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        vec![("pressure", &self.p)]
    }
    /// The box in three dimensions, each atom where the model has it at its own size, and
    /// the walls' push beside the ideal gas's.
    fn solid(&self) -> Option<crate::solid::Solid> {
        let m = self.p.gas.m();
        let top = crate::phys::top_speed(self.p.gas.temperature(), m.first_mass());
        let mut s = super::box3d::solid(
            m,
            |b| ((super::box3d::speed(b) / top) as f32, 0.),
            &[],
            0.,
            super::box3d::view(false),
        );
        s.flat.tag(
            [0.06, 0.07],
            format!("walls {} MPa", crate::short(self.measured().value())),
            ink::INK,
            Anchor::Start,
        );
        s.flat.tag(
            [0.06, 0.12],
            format!(
                "ideal {} MPa",
                crate::short(self.ideal(self.put_in.value()).value())
            ),
            ink::MUTED,
            Anchor::Start,
        );
        s.spots = vec![Some([0., 0., 0.])];
        Some(s)
    }
    crate::inside!(p);
}

/// How long each proof runs the gas: the walls' push read over 15 s is the push read over 30 s
/// within 0.003 of the law at every seed tried (9, the gate's, and 1-4), so each proof separates
/// a wrong part by the margin it had at 30 s, in half the time.
const PROOF: f64 = 15.;

pub const LENS: crate::Lens = crate::Lens {
    scale: Some(-9),
    formula: Some("van-der-waals"),
    params: PARAMS,
    switches: &[
        Switch::part(
            "the pull between atoms",
            "intermolecular-forces",
            &["pressure on the walls"],
        )
        .after(PROOF),
        Switch::term("the atoms' own volume", &["pressure on the walls"]).after(PROOF),
    ],
    inside: &[crate::Inside::new("pressure", 0, &["pressure on the walls"]).after(PROOF)],
    poke: Some("Fill again"),
    ..super::spine::lens_of("real-gas", "4B", |seed| Box::new(RealGas::new(seed)))
};

#[cfg(test)]
mod tests {
    use super::*;

    /// A box filled again pulls its new atoms only for time they have spent in it: the time
    /// owed to the pull is cleared with the old atoms.
    #[test]
    fn a_box_filled_again_owes_its_atoms_no_pull() {
        let mut m = RealGas::new(1);
        m.tick(crate::dt!(0.05));
        assert!(m.owed.value() > 0.);
        m.switch(1, !m.own);
        assert_eq!(m.owed.value(), 0.);
    }

    fn run(g: &mut RealGas, seconds: f64) {
        for _ in 0..(seconds * 60.) as usize {
            g.step(crate::dt!(1. / 60.));
        }
    }
    fn started(seed: u64) -> RealGas {
        let mut g = RealGas::new(seed);
        g.set(&LENS.defaults());
        g
    }

    #[test]
    fn the_atoms_push_as_van_der_waals_says_and_more_without_their_pull() {
        let mut g = started(3);
        run(&mut g, 30.);
        let n = g.put_in.value();
        let (with, law, ideal) = (g.measured(), g.law(n), g.ideal(n));
        // Within 5 %: in this small box the hard spheres crowd the walls a little, and van der
        // Waals's pull is the first term in ε/kT; both leave the push about 3 % under it.
        assert!(
            (with.value() / law.value() - 1.).abs() < 0.05,
            "{with:?} {law:?}"
        );
        assert!(with.value() > ideal.value() * 1.03, "{with:?} {ideal:?}");
        // Their pull taken away, only their own volume is left: they push about a tenth more.
        g.switch(0, false);
        run(&mut g, 30.);
        assert!(
            g.measured().value() > with.value() * 1.06,
            "{:?} {with:?}",
            g.measured()
        );
    }

    #[test]
    fn points_push_as_an_ideal_gas() {
        let mut g = started(5);
        g.switch(0, false);
        g.switch(1, false);
        run(&mut g, 30.);
        let n = g.put_in.value();
        let (got, ideal) = (g.measured(), g.ideal(n));
        assert!(
            (got.value() / ideal.value() - 1.).abs() < 0.04,
            "{got:?} {ideal:?}"
        );
        assert!(got.value() < g.law(n).value() * 0.95);
    }

    #[test]
    fn a_and_b_worked_apart_and_the_pull_law_agrees_at_contact() {
        let g = started(1);
        // b = 2π σ³ / 3 of σ = 0.44 nm.
        let b = own_volume(NM * CONTACT).value();
        assert!((b - 2. * std::f64::consts::PI / 3. * 0.44f64.powi(3)).abs() < 1e-12);
        // London's closed form against the dispersion law the model calls, at contact.
        let (apart, called) = (
            depth(POLARISABILITY, NM * CONTACT),
            dispersion(POLARISABILITY, NM * CONTACT),
        );
        assert!(
            (apart.value() + called.value()).abs() < 0.03 * apart.value(),
            "{apart:?} {called:?}"
        );
        // The pull read from the law: toward each other, strongest at contact, gone at the
        // reach.
        let at = |r: f64| g.pull_at(r * r) * r;
        assert!(at(0.45) > at(0.6) && at(0.6) > 0.);
        assert!(at(REACH) == 0. && at(0.4) == 0.);
        // Its size where the table is fine: London's r⁻⁶ fall, 6 ε σ⁶ / r⁷ at 0.6 nm.
        let london = 6. * apart.value() * (CONTACT / 0.6f64).powi(6) / 0.6;
        assert!((at(0.6) / london - 1.).abs() < 0.05, "{} {london}", at(0.6));
    }

    /// The gas is said to be the model's, not xenon (whose deeper well would condense it at
    /// the start's 150 K): the slider and the picture name model atoms.
    #[test]
    fn the_gas_is_named_the_model_gas() {
        assert!(!PUT_IN.param.name().contains("xenon"));
        let mut stage = Stage::default();
        RealGas::new(1).draw(&mut stage);
        let texts: Vec<&str> = stage.tags.iter().map(|t| t.text.as_str()).collect();
        assert!(texts.iter().any(|t| t.contains("model gas")), "{texts:?}");
        assert!(!texts.iter().any(|t| t.starts_with("xenon")), "{texts:?}");
    }
}
