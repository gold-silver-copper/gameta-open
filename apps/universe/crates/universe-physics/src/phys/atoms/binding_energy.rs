//! A nucleus of Z protons and N neutrons weighs less than its parts apart: the mass missing,
//! Δm = Z·m(¹H) + N·m(n) − m(atom) (atomic masses, so the electrons cancel), is the energy that
//! binds it, Δm·c². Its nucleons are packed alike in every nucleus, so its radius grows as the
//! cube root of their number, r = r₀·A^(1/3). The nucleus is taken from the measured table: for
//! the slider's A, the table's nuclide of nearest A, the most bound per nucleon of that A.

use crate::kit::{self, Graph};
use crate::law::Law;
use crate::math::number::{power_of, root_of};
use crate::nuclides::{NUCLIDES, Nuclide, nuclide};
use crate::phys::relativity::energy_of_mass;
use crate::units::*;
use crate::{
    Anchor, Axis, Count, Model, Observable, Param, Plot, Range, Row, Slider, Stage, Switch, Trace,
    ink,
};

/// The nucleons the nucleus has.
const NUCLEONS: Slider<count::Nucleons> =
    Slider::new(0, Range::new("nucleons, A", 2., 243., 56.).whole().sym("A"));

pub const BINDING_PARAMS: &[Param] = &[NUCLEONS.param];

/// The radius of one nucleon's share, r₀.
pub const NUCLEON_RADIUS: Q<Femtometre> = Q::new(1.2);

/// How long the nucleons take to come together.
const GATHER: Q<Second> = Q::new(1.6);
/// How long the flash lasts once they have.
const FLASH: Q<Second> = Q::new(1.);
/// The energy of a dalton's mass, u c² (CODATA 2018).
pub const DALTON_ENERGY: Q<MegaelectronVolt> = Q::new(931.494_102_42);
const ONE: Q<Pure> = Q::new(1.);
/// A cubic femtometre.
const FM3: Q<CubicMetre> = Q::new(1e-45);

/// The masses of a hydrogen atom and of a neutron, from the table.
fn parts_masses() -> (Q<Dalton>, Q<Dalton>) {
    let mass = |z, a| nuclide(z, a).map_or(Q::new(f64::NAN), |n: Nuclide| n.mass());
    (mass(1, 1), mass(0, 1))
}

/// What the parts of `n` weigh apart: Z hydrogen atoms and N neutrons.
pub fn parts_mass(n: &Nuclide) -> Q<Dalton> {
    let (h, neutron) = parts_masses();
    h * f64::from(n.z) + neutron * f64::from(n.a - n.z)
}

static LAW: Law = Law::new("binding-energy");

/// The binding energy's own law, as a law called: the energy that binds `n`, its mass missing
/// as energy.
pub fn binding(n: &Nuclide) -> Q<MegaelectronVolt> {
    LAW.gives(energy_of_mass((parts_mass(n) - n.mass()).to()).to())
}

/// The nucleus's own size, as a law called: the radius of `a` nucleons packed alike,
/// r₀·A^(1/3) (the cube root by the roots' own law).
pub fn nuclear_radius(a: u32) -> Q<Femtometre> {
    LAW.gives(NUCLEON_RADIUS * root_of(f64::from(a), 3))
}

/// The nuclei of the table with a binding (not the neutron, not hydrogen-1).
fn bound() -> impl Iterator<Item = &'static Nuclide> {
    NUCLIDES.iter().filter(|n| n.z >= 1 && n.a >= 2)
}

/// The table's nucleus for `a` nucleons: the nearest A it has, the most bound per nucleon of it.
pub fn chosen(a: f64) -> Option<Nuclide> {
    let nearest = bound()
        .map(|n| f64::from(n.a))
        .min_by(|x, y| (x - a).abs().total_cmp(&(y - a).abs()))?;
    bound()
        .filter(|n| f64::from(n.a) == nearest)
        .max_by(|x, y| binding(x).value().total_cmp(&binding(y).value()))
        .copied()
}

pub struct Nucleus {
    nucleus: Option<Nuclide>,
    /// The mass missing is energy (mass-energy).
    mass_is_energy: bool,
    /// The radius goes as the cube root of A (roots).
    cube_root: bool,
    /// How long since the nucleons began to gather.
    t: Q<Second>,
}

impl Nucleus {
    pub(crate) fn new() -> Self {
        Self {
            nucleus: chosen(NUCLEONS.param.start()),
            mass_is_energy: true,
            cube_root: true,
            t: Q::new(0.),
        }
    }

    /// The energy given off as the parts come together.
    pub fn released(&self) -> Q<MegaelectronVolt> {
        match self.nucleus {
            Some(n) if self.mass_is_energy => binding(&n),
            _ => Q::new(0.),
        }
    }

    pub fn radius(&self) -> Q<Femtometre> {
        let a = self.nucleus.map_or(0., |n| f64::from(n.a));
        NUCLEON_RADIUS * if self.cube_root { root_of(a, 3) } else { a }
    }

    /// How many nucleons a cubic metre of the nucleus holds: A over its ball's volume.
    pub fn density(&self) -> Q<PerCubicMetre> {
        let a = self.nucleus.map_or(0., |n| f64::from(n.a));
        let ball = FM3 * (4. / 3. * std::f64::consts::PI * power_of(self.radius().value(), 3));
        (ONE * a / ball).to()
    }

    /// Holds the nucleus `n` (a reaction's heaviest), gathering it afresh when it changes.
    pub fn hold(&mut self, n: Option<Nuclide>) {
        if n != self.nucleus {
            self.nucleus = n;
            self.t = Q::new(0.);
        }
    }

    fn gathered(&self) -> f64 {
        let share: Q<Pure> = (self.t / GATHER).to();
        share.value().clamp(0., 1.)
    }
}

/// The binding energy, apart: Δm in u times 931.494 10242 MeV for each u.
pub fn binding_law(n: &Nuclide) -> Q<MegaelectronVolt> {
    let z = f64::from(n.z);
    let neutrons = f64::from(n.a - n.z);
    let missing = z * 1.007_825 + neutrons * 1.008_665 - n.mass().value();
    DALTON_ENERGY * missing
}

/// The radius, apart: r₀ times the cube root of A.
pub fn radius_law(a: u32) -> Q<Femtometre> {
    NUCLEON_RADIUS * f64::from(a).powf(1. / 3.)
}

/// Where the i-th of `a` nucleons sits in a ball of radius 1: spread evenly through it, its
/// depth last.
fn packed(i: usize, a: usize) -> [f32; 3] {
    let s = (i as f32 + 0.5) / a as f32;
    let r = s.cbrt();
    let golden = std::f32::consts::PI * (3. - 5f32.sqrt());
    let z = 1. - 2. * ((i as f32 * 0.618_034).fract());
    let ring = (1. - z * z).max(0.).sqrt();
    let phi = golden * i as f32;
    [r * ring * phi.cos(), r * ring * phi.sin(), r * z]
}

/// A nucleus of `a` nucleons, `z` of them protons, drawn at `centre` as nucleons of radius r₀
/// packed in a ball of radius `radius`, back to front; protons warm, neutrons cool. `fm` is
/// the stage's length for one femtometre.
pub fn draw_nucleus(stage: &mut Stage, centre: [f32; 2], a: u32, z: u32, radius: f32, fm: f32) {
    let (a, z) = (a.max(1) as usize, z as usize);
    let big = (radius - NUCLEON_RADIUS.value() as f32 * fm).max(0.);
    let mut balls: Vec<([f32; 3], bool)> = (0..a)
        .map(|i| (packed(i, a), (i + 1) * z / a > i * z / a))
        .collect();
    balls.sort_by(|p, q| p.0[2].total_cmp(&q.0[2]));
    for (p, proton) in balls {
        let at = [centre[0] + big * p[0], centre[1] + big * p[1]];
        let c = if proton { ink::HOT } else { ink::COOL };
        kit::ball(stage, at, 0.9 * NUCLEON_RADIUS.value() as f32 * fm, c, 0.);
    }
}

/// A balance whose beam, `arm` each side of `pivot`, is tipped by `tilt` (radians): a pan at
/// each end, the left's text in warm and the right's in cool under it.
pub fn draw_balance(stage: &mut Stage, pivot: [f32; 2], arm: f32, tilt: f32, texts: [String; 2]) {
    let (dx, dy) = (arm * tilt.cos(), arm * tilt.sin());
    let (left, right) = (
        [pivot[0] - dx, pivot[1] + dy],
        [pivot[0] + dx, pivot[1] - dy],
    );
    stage.line(left, right, kit::pen::LINE, ink::INK, 0.9, 0.);
    stage.line(pivot, [pivot[0], 0.62], kit::pen::LINE, ink::DIM, 0.9, 0.);
    let [l, r] = texts;
    for (end, text, c) in [(left, l, ink::HOT), (right, r, ink::COOL)] {
        let pan = [end[0], end[1] + 0.06];
        stage.line(end, pan, kit::pen::HAIR, ink::DIM, 0.9, 0.);
        let (from, to) = ([pan[0] - 0.05, pan[1]], [pan[0] + 0.05, pan[1]]);
        stage.line(from, to, kit::pen::LINE, c, 0.9, 0.);
        stage.tag([pan[0], pan[1] + 0.05], text, c, Anchor::Middle);
    }
}

/// A nucleus drawn at `centre` as [`draw_nucleus`] draws it, its name under it.
pub fn draw_named(stage: &mut Stage, centre: [f32; 2], n: &Nuclide, radius: f32, fm: f32) {
    draw_nucleus(stage, centre, n.a, n.z, radius, fm);
    let under = [centre[0], centre[1] + radius + 0.05];
    stage.tag(under, name(n), ink::MUTED, Anchor::Middle);
}

/// A nucleus's name: its symbol and nucleons, the neutron n.
pub fn name(n: &Nuclide) -> String {
    if n.z == 0 {
        "n".into()
    } else {
        format!("{}-{}", n.symbol, n.a)
    }
}

/// The stage's length for one femtometre.
const FM: f32 = 0.034;
const CENTRE: [f32; 2] = [0.42, 0.5];

impl Model for Nucleus {
    fn set(&mut self, values: &[f64]) {
        self.hold(chosen(NUCLEONS.read(values).value()));
    }
    fn switch(&mut self, index: usize, on: bool) {
        match index {
            0 => self.mass_is_energy = on,
            1 => self.cube_root = on,
            _ => {}
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        // The flash fades for a second after they gather; then all is still.
        if self.t < GATHER + FLASH {
            self.t = self.t + Q::new(1.) * dt.at_most(0.1).s();
        }
    }
    fn observables(&self) -> Vec<Observable> {
        let Some(n) = self.nucleus else {
            return Vec::new();
        };
        let a = f64::from(n.a);
        let law = binding_law(&n);
        vec![
            Row::new("binding energy", self.released())
                .against(law)
                .row(),
            Row::new("binding energy per nucleon", self.released() / a)
                .against(law / a)
                .row(),
            Row::new("mass missing", parts_mass(&n) - n.mass()).row(),
            Row::new("radius", self.radius())
                .against(radius_law(n.a))
                .row(),
            // Packed alike: as many nucleons a cubic metre in every nucleus, 3/(4πr₀³).
            Row::new("nucleons a cubic metre", self.density())
                .against(
                    (ONE / (FM3
                        * (4. / 3. * std::f64::consts::PI * NUCLEON_RADIUS.value().powi(3))))
                    .to(),
                )
                .row(),
            Count::new("protons, Z", u64::from(n.z), "protons").row(),
        ]
    }
    fn draw(&self, stage: &mut Stage) {
        let Some(n) = self.nucleus else {
            return;
        };
        let g = self.gathered() as f32;
        // The nucleus at the model's radius; before they gather, each nucleon comes from
        // three times as far.
        let r = self.radius().value() as f32 * FM;
        let r0 = NUCLEON_RADIUS.value() as f32 * FM;
        let spread = r0 + (r - r0) * (1. + 2. * (1. - g) * (1. - g));
        draw_nucleus(stage, CENTRE, n.a, n.z, spread, FM);
        if g >= 1. {
            let r = self.radius().value() as f32 * FM;
            stage.ring(CENTRE, r + 0.004, kit::pen::HAIR, ink::MUTED, 0.6, 0.);
            let since: Q<Pure> = ((self.t - GATHER) / FLASH).to();
            let flash = (1. - since.value() as f32).max(0.);
            if self.released().value() > 0. && flash > 0. {
                stage.disc(CENTRE, r * 1.4, ink::GOLD, 0.25 * flash, 3.);
            }
        }
        // The scale: five femtometres.
        stage.line(
            [0.12, 0.9],
            [0.12 + 5. * FM, 0.9],
            kit::pen::LINE,
            ink::MUTED,
            0.8,
            0.,
        );
        stage.tag([0.12, 0.94], "5 fm", ink::MUTED, Anchor::Start);
        kit::note(
            stage,
            format!("{}-{}: Z = {}, N = {}", n.symbol, n.a, n.z, n.a - n.z),
        );
        // The balance: the parts apart on the left pan, the atom on the right; the beam tips
        // toward the heavier, its tilt fifty times the share of mass missing.
        let parts = parts_mass(&n).value();
        let whole = n.mass().value();
        let tilt = (50. * (parts - whole) / parts) as f32;
        let pivot = [1.08, 0.42];
        draw_balance(
            stage,
            pivot,
            0.22,
            tilt,
            [
                format!("{} H-1 + {} n: {} u", n.z, n.a - n.z, crate::short(parts)),
                format!("{}-{}: {} u", n.symbol, n.a, crate::short(whole)),
            ],
        );
        stage.tag([pivot[0], 0.68], "tilt ×50", ink::MUTED, Anchor::Middle);
        stage.tag(
            [pivot[0], 0.78],
            format!(
                "{} u missing: {} MeV",
                crate::short(parts - whole),
                crate::short(self.released().value())
            ),
            ink::GOLD,
            Anchor::Middle,
        );
    }
    fn plot(&self) -> Plot {
        // The binding energy per nucleon of every nucleus of the table, against A.
        let per = |n: &Nuclide| binding(n) / f64::from(n.a);
        let now = self
            .nucleus
            .map(|n| (ONE * f64::from(n.a), self.released() / f64::from(n.a)));
        let mut g = Graph::<Pure, MegaelectronVolt>::new(
            Axis::new("nucleons, A", 0., 240.),
            Axis::new("binding energy per nucleon", 0., 10.),
        )
        .measured(
            "the table",
            Trace::Dots,
            bound().map(|n| (ONE * f64::from(n.a), per(n))),
            ink::DIM,
        );
        // The top of the curve, apart: iron-56's binding per nucleon from its printed mass.
        if let Some(fe) = nuclide(26, 56) {
            g = g.level("Fe-56, the most bound", binding_law(&fe) / 56.);
        }
        if let Some(p) = now {
            g = g.now(p, ink::GOLD);
        }
        g.done()
    }
    fn poke(&mut self) {
        self.t = Q::new(0.);
    }
}

pub const BINDING_ENERGY: crate::Lens = crate::Lens {
    scale: Some(-15),
    formula: Some("binding-energy"),
    params: BINDING_PARAMS,
    switches: &[
        Switch::term(
            "the mass missing is energy",
            &["binding energy", "binding energy per nucleon"],
        ),
        Switch::term("radius as the cube root of A", &["radius"]),
    ],
    poke: Some("Again"),
    ..crate::phys::spine::lens_of("binding-energy", "4E", |_| Box::new(Nucleus::new()))
};

#[cfg(test)]
mod tests {
    use super::*;

    fn at(a: f64) -> Nucleus {
        let mut m = Nucleus::new();
        m.set(&[a]);
        m.step(crate::dt!(1. / 60.));
        m
    }

    #[test]
    fn helium_iron_and_uranium_are_bound_as_measured_and_iron_most_of_all() {
        // Closed forms apart (the table's masses by hand, 931.494 MeV to the u):
        // He-4: (2·1.007825 + 2·1.008665 − 4.002603) u = 0.030377 u, 28.296 MeV.
        let he = at(4.);
        let e = he.released().value();
        assert!((e - 28.296).abs() < 0.01, "{e}");
        // Fe-56: 26·1.007825 + 30·1.008665 − 55.934939 = 0.528461 u, 8.790 MeV a nucleon.
        let fe = at(56.);
        assert_eq!(fe.nucleus.map(|n| (n.z, n.a)), Some((26, 56)));
        let per = fe.released().value() / 56.;
        assert!((per - 8.790).abs() < 0.005, "{per}");
        // U-238: 7.570 MeV a nucleon.
        let u = at(238.);
        let per = u.released().value() / 238.;
        assert!((per - 7.570).abs() < 0.01, "{per}");
        // The most bound per nucleon of the whole table is iron-56.
        let top = bound()
            .max_by(|x, y| {
                (binding(x).value() / f64::from(x.a))
                    .total_cmp(&(binding(y).value() / f64::from(y.a)))
            })
            .map(|n| (n.z, n.a));
        assert_eq!(top, Some((26, 56)));
    }

    #[test]
    fn the_radius_grows_as_the_cube_root_so_every_nucleus_is_as_dense() {
        for a in [4., 27., 56., 120., 208.] {
            let m = at(a);
            assert_eq!(m.nucleus.map(|n| f64::from(n.a)), Some(a));
            let r = m.radius().value();
            assert!((r - 1.2 * a.cbrt()).abs() < 1e-9, "{a}: {r}");
            let density = a / (4. / 3. * std::f64::consts::PI * r.powi(3));
            assert!((density - 0.138_2).abs() < 1e-3, "{a}: {density}");
        }
    }

    #[test]
    fn without_mass_as_energy_or_the_cube_root_a_row_breaks() {
        for part in 0..2 {
            let mut m = Nucleus::new();
            m.switch(part, false);
            m.step(crate::dt!(1. / 60.));
            let broken = m
                .observables()
                .iter()
                .any(|o| o.off().is_some_and(|off| off > 0.05));
            assert!(broken, "part {part}");
        }
    }
}
