//! An alpha particle rattles inside its nucleus and knocks on the wall the daughter's charge
//! makes around it. Its energy, Q, is less than the wall is high, so each knock it gets through
//! only by tunnelling, with the chance e^(−2G), G = ∫κ dr across the wall: the half-life is the
//! knocks a second times that chance, λ, and t½ = ln 2 / λ. Every step is a lower concept's own
//! law, called: Q from the bindings, the wall from Coulomb's push and the energy kept against
//! it, κ from the finite well, ∫ from the integral's strips, the chance from tunnelling, the
//! speed from kinetic energy, the radius from the nucleus's size, ln 2 from the logarithm.
//! Against the half-lives measured, from 0.3 µs to fourteen billion years.

use super::binding_energy::{binding, draw_named, nuclear_radius};
use crate::kit::{self, Graph};
use crate::law::Law;
use crate::math::calculus::area_of;
use crate::math::functions::ln;
use crate::nuclides::{HALF_LIVES, Nuclide, measured_half_life, nuclide};
use crate::phys::constants::ELEMENTARY;
use crate::phys::electricity::push;
use crate::phys::energy::{kept_along, speed_carrying};
use crate::phys::quantum::{chance_through, dying_rate_of};
use crate::units::*;
use crate::{Anchor, Axis, Model, Observable, Param, Plot, Range, Row, Slider, Stage, Trace, ink};

/// The parent's protons and nucleons: the emitter of the list nearest (Z first, then A).
const PROTONS: Slider<count::Charges> = Slider::new(
    0,
    Range::new("the parent's protons, Z", 84., 96., 90.)
        .whole()
        .sym("Z"),
);
const NUCLEONS: Slider<count::Nucleons> = Slider::new(
    1,
    Range::new("the parent's nucleons, A", 210., 244., 232.)
        .whole()
        .sym("A"),
);

pub const ALPHA_DECAY_PARAMS: &[Param] = &[PROTONS.param, NUCLEONS.param];

/// The emitters the slider reaches: every even-even nucleus of the measured list, its ground
/// state to the daughter's (0⁺ to 0⁺), where the alpha carries no turning of its own. The two
/// of odd A are on the plot only: their alpha must change how the nucleons are arranged, which
/// this model leaves out, and they live hundreds of times longer than it says.
fn even_even() -> impl Iterator<Item = (u32, u32)> {
    HALF_LIVES
        .iter()
        .filter(|m| m.z % 2 == 0 && m.a % 2 == 0)
        .map(|m| (m.z, m.a))
}

/// The factor the model earns against the half-lives measured: every even-even emitter of the
/// list is within it (the worst, polonium-210 at the closed shell of 126 neutrons, a factor 40;
/// 50 leaves it a margin of a quarter).
pub const EARNED: f64 = 50.;

/// The emitter nearest the sliders' Z and A.
fn emitter_near(z: f64, a: f64) -> Option<(u32, u32)> {
    even_even().min_by(|x, y| {
        let d = |(pz, pa): (u32, u32)| ((f64::from(pz) - z).abs(), (f64::from(pa) - a).abs());
        d(*x)
            .partial_cmp(&d(*y))
            .unwrap_or(std::cmp::Ordering::Equal)
    })
}

const ONE: Q<Pure> = Q::new(1.);
const SECOND: Q<Second> = Q::new(1.);
const METRE: Q<Metre> = Q::new(1.);
const JOULE: Q<Joule> = Q::new(1.);
const MEV: Q<MegaelectronVolt> = Q::new(1.);
const FM: Q<Femtometre> = Q::new(1.);
const PER_SECOND: Q<PerSecond> = Q::new(1.);
/// How many slices the wall is summed over, and how far out the push is summed for the energy
/// kept against it (each slice twice as far as the last).
const SLICES: usize = 200;
const DOUBLINGS: i32 = 36;

/// One alpha decay: the parent, the daughter and the alpha, from the table.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Emitter {
    pub parent: Nuclide,
    pub daughter: Nuclide,
    pub alpha: Nuclide,
}

impl Emitter {
    pub fn of(z: u32, a: u32) -> Option<Self> {
        Some(Self {
            parent: nuclide(z, a)?,
            daughter: nuclide(z.checked_sub(2)?, a.checked_sub(4)?)?,
            alpha: nuclide(2, 4)?,
        })
    }

    /// The alpha and the daughter as one body: their reduced mass, by the centre of mass's
    /// own law.
    fn reduced_mass(&self) -> Q<Kilogram> {
        crate::phys::energy::reduced_mass(self.alpha.mass().to(), self.daughter.mass().to())
    }
}

/// What the model finds for one emitter, every number through the lower concepts' laws.
#[derive(Clone, Debug)]
pub struct Found {
    pub q: Q<MegaelectronVolt>,
    /// Where the wall begins (the alpha and the daughter touching) and where it falls to Q.
    pub inner: Q<Femtometre>,
    pub outer: Q<Femtometre>,
    /// The wall's height at its start.
    pub top: Q<MegaelectronVolt>,
    /// 2G, the exponent of the chance through.
    pub exponent: Q<Pure>,
    pub knocks: Q<PerSecond>,
    /// The chance through the wall at each knock, e^(−2G), by tunnelling's law.
    pub chance: Q<Pure>,
    pub half_life: Q<Second>,
    /// The wall, sampled from where it begins: r and V(r).
    pub wall: Vec<(Q<Femtometre>, Q<MegaelectronVolt>)>,
}

/// The energy the alpha keeps against the daughter's push at `r` from its centre: the push
/// (Coulomb's law) summed by potential energy's own law from far away in to `r`, stretch by
/// stretch, each twice as far out as the last.
fn wall_at(e: &Emitter, r: Q<Femtometre>) -> Q<MegaelectronVolt> {
    let (qa, qd) = (
        ELEMENTARY * f64::from(e.alpha.z),
        ELEMENTARY * f64::from(e.daughter.z),
    );
    let force = |x: f64| push(qa, qd, METRE * x).value();
    let r0 = r.to::<Metre>().value();
    let kept: f64 = (0..DOUBLINGS)
        .map(|k| {
            let near = r0 * 2f64.powi(k);
            kept_along(force, 2. * near, near)
        })
        .sum();
    (JOULE * kept).to()
}

static LAW: Law = Law::new("alpha-decay");

/// The α decay model's half-life of `e`, as a law called: by Gamow's tunnelling through the
/// Coulomb wall ([`find`]), for the lenses that take a half-life from it.
pub fn half_life_of(e: &Emitter) -> Q<Second> {
    LAW.gives(find(e).half_life)
}

/// The model for one emitter.
pub fn find(e: &Emitter) -> Found {
    // Q: what binds the daughter and the alpha, less what bound the parent.
    let q = binding(&e.daughter) + binding(&e.alpha) - binding(&e.parent);
    // The wall begins where the alpha and the daughter touch.
    let inner = nuclear_radius(e.daughter.a) + nuclear_radius(e.alpha.a);
    let top = wall_at(e, inner);
    // Where the wall falls to Q, by halving between its start and far out.
    let (mut lo, mut hi) = (inner, inner * 1e3);
    for _ in 0..50 {
        let mid = (lo + hi) / 2.;
        if wall_at(e, mid) > q {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    let outer = (lo + hi) / 2.;
    let mu = e.reduced_mass();
    let width = (outer - inner).max(Q::new(0.));
    // G = ∫κ dr from where the wall begins to where it falls to Q, κ by the finite well's law
    // at the wall's height there. The integral's strips are laid in u, r = R + (b − R)(2u − u²),
    // dr = 2(b − R)(1 − u) du, so they crowd where κ falls to 0 at b.
    let along = |u: f64| -> f64 {
        let r = inner + width * (2. * u - u * u);
        let kappa = dying_rate_of(mu, wall_at(e, r).to(), q.to()).value();
        kappa * (width.to::<Metre>() * (2. * (1. - u))).value()
    };
    let g = area_of(along, 0., 1., SLICES);
    let wall: Vec<(Q<Femtometre>, Q<MegaelectronVolt>)> = (0..=40)
        .map(|i| {
            let r = inner + width * (1.2 * f64::from(i) / 40.);
            (r, wall_at(e, r))
        })
        .collect();
    let exponent = ONE * (2. * g);
    let v = speed_carrying(mu, q.to());
    let knocks: Q<PerSecond> = (v / (inner.to::<Metre>() * 2.)).to();
    let chance = ONE * chance_through(g);
    let rate = knocks * chance.value();
    let half_life = (SECOND * ln(2.)) / rate.to::<PerSecond>().value().max(1e-300);
    Found {
        q,
        inner,
        outer,
        top,
        exponent,
        knocks,
        chance,
        half_life,
        wall,
    }
}

/// The same, apart, by Gamow's closed form: the masses as printed (931.494 102 42 MeV to the
/// u), r₀ = 1.2 fm, the wall 2Z·1.439 964 5 MeV fm / r, b where it falls to Q,
/// 2G = (2√(2μc²Q)/ħc)·b·(acos √x − √(x(1 − x))), x = R/b, ħc = 197.326 980 4 MeV fm, the
/// alpha knocking v/2R times a second at v = c√(2Q/μc²), t½ = ln 2 / (knocks · e^(−2G)).
pub struct Apart {
    pub q: Q<MegaelectronVolt>,
    pub inner: Q<Femtometre>,
    pub outer: Q<Femtometre>,
    pub top: Q<MegaelectronVolt>,
    pub exponent: Q<Pure>,
    pub knocks: Q<PerSecond>,
    pub half_life: Q<Second>,
}

pub fn apart(e: &Emitter) -> Apart {
    let m = |n: &Nuclide| n.mass().value();
    let q = (m(&e.parent) - m(&e.daughter) - m(&e.alpha)) * 931.494_102_42;
    let r = |a: u32| 1.2 * f64::from(a).cbrt();
    let inner = r(e.daughter.a) + r(4);
    let z = f64::from(e.daughter.z);
    let outer = 2. * z * 1.439_964_5 / q;
    let x = inner / outer;
    let mu = m(&e.alpha) * m(&e.daughter) / (m(&e.alpha) + m(&e.daughter)) * 931.494_102_42;
    let exponent = 2. * (2. * mu * q).sqrt() / 197.326_980_4
        * outer
        * (x.sqrt().acos() - (x * (1. - x)).sqrt());
    let knocks = 299_792_458e15 * (2. * q / mu).sqrt() / (2. * inner);
    Apart {
        q: MEV * q,
        inner: FM * inner,
        outer: FM * outer,
        top: MEV * (2. * z * 1.439_964_5 / inner),
        exponent: ONE * exponent,
        knocks: PER_SECOND * knocks,
        half_life: SECOND * (std::f64::consts::LN_2 / (knocks * (-exponent).exp())),
    }
}

/// A time row in a unit of its size: microseconds below a second, seconds below a day, days
/// below a year, years above.
fn time_row(name: &'static str, t: Q<Second>, law: Q<Second>, factor: f64) -> Observable {
    fn made<U: Named + Unit<D = Time>>(
        name: &'static str,
        t: Q<Second>,
        law: Q<Second>,
        factor: f64,
    ) -> Observable {
        let row = Row::new(name, t.to::<U>()).against(law.to::<U>());
        if factor > 1. {
            row.within_factor(factor)
        } else {
            row
        }
        .row()
    }
    match law.value() {
        s if s < 1. => made::<Microsecond>(name, t, law, factor),
        s if s < 86_400. => made::<Second>(name, t, law, factor),
        s if s < 3.155_76e7 => made::<Day>(name, t, law, factor),
        _ => made::<Year>(name, t, law, factor),
    }
}

pub struct AlphaDecay {
    emitter: Option<Emitter>,
    found: Option<Found>,
    /// The alpha's place across the nucleus, as a share of a crossing, shown slowed.
    phase: Q<Pure>,
}

impl AlphaDecay {
    pub(crate) fn new() -> Self {
        let mut m = Self {
            emitter: None,
            found: None,
            phase: Q::new(0.),
        };
        m.choose(emitter_near(PROTONS.param.start(), NUCLEONS.param.start()));
        m
    }

    fn choose(&mut self, at: Option<(u32, u32)>) {
        let e = at.and_then(|(z, a)| Emitter::of(z, a));
        if e != self.emitter || self.found.is_none() {
            self.emitter = e;
            self.found = e.as_ref().map(find);
        }
    }

    pub fn found(&self) -> Option<&Found> {
        self.found.as_ref()
    }
}

/// log₁₀ of a half-life in seconds, for the plot.
fn decades(t: Q<Second>) -> Q<Pure> {
    ONE * t.value().max(1e-300).log10()
}

impl Model for AlphaDecay {
    fn set(&mut self, values: &[f64]) {
        let at = emitter_near(PROTONS.read(values).value(), NUCLEONS.read(values).value());
        self.choose(at);
    }
    fn step(&mut self, dt: crate::Dt) {
        self.phase = ONE * (self.phase.value() + dt.at_most(0.1).s() * 0.8).fract();
    }
    fn observables(&self) -> Vec<Observable> {
        let (Some(e), Some(f)) = (self.emitter, self.found.as_ref()) else {
            return Vec::new();
        };
        let law = apart(&e);
        let mut rows = vec![
            Row::new("the wall's top, where they touch", f.top)
                .against(law.top)
                .row(),
            Row::new("the wall's width, b − R", f.outer - f.inner)
                .against(law.outer - law.inner)
                .row(),
            Row::new("Gamow's exponent, 2G", f.exponent)
                .against(law.exponent)
                .row(),
            time_row("half-life, by Gamow's law", f.half_life, law.half_life, 0.),
        ];
        if let Some(t) = measured_half_life(e.parent.z, e.parent.a) {
            rows.push(time_row("half-life, as measured", f.half_life, t, EARNED));
        }
        rows
    }
    /// The energy the decay frees, Q, from the bindings, and how often the alpha knocks on the
    /// wall: what the wall, the chance and the half-life read.
    fn conditions(&self) -> Vec<Observable> {
        self.found
            .iter()
            .flat_map(|f| {
                [
                    Row::new("energy released, Q", f.q).row(),
                    Row::new("knocks on the wall a second", f.knocks).row(),
                ]
            })
            .collect()
    }
    fn draw(&self, stage: &mut Stage) {
        let (Some(e), Some(f)) = (self.emitter, self.found.as_ref()) else {
            return;
        };
        // The daughter, the alpha rattling across it.
        let fm_px = 0.012_f32;
        let r = nuclear_radius(e.daughter.a).value() as f32 * fm_px;
        let centre = [0.3_f32, 0.48_f32];
        draw_named(stage, centre, &e.daughter, r, fm_px);
        let across = (std::f64::consts::TAU * self.phase.value()).sin() as f32 * r;
        let at = [centre[0] + across, centre[1]];
        stage.ring(at, 0.025, kit::pen::LINE, ink::GOLD, 0.9, 0.3);
        stage.tag([at[0], at[1] - 0.04], "α", ink::GOLD, Anchor::Middle);
        stage.tag(
            [centre[0], centre[1] + r + 0.1],
            format!("{} knocks a second", crate::short(f.knocks.value())),
            ink::MUTED,
            Anchor::Middle,
        );
        // The wall the alpha meets, V(r), from where it begins out past where it falls to Q.
        let (a, b) = ([0.62_f32, 0.2_f32], [1.42_f32, 0.62_f32]);
        let far = f.outer.value() * 1.2;
        let top = f.top.value();
        let paper = kit::Frame::in_box(a, b, (0., far), (0., top * 1.1));
        let to = |x: f64, y: f64| paper.at([x, y.clamp(0., top * 1.1)]);
        stage.line(to(0., 0.), to(far, 0.), kit::pen::HAIR, ink::DIM, 0.8, 0.);
        let curve: Vec<[f32; 2]> = std::iter::once(to(f.inner.value(), top))
            .chain(f.wall.iter().map(|(r, v)| to(r.value(), v.value())))
            .collect();
        stage.line(
            to(f.inner.value(), 0.),
            to(f.inner.value(), top),
            kit::pen::HAIR,
            ink::INK,
            0.9,
            0.,
        );
        stage.path(&curve, kit::pen::LINE, ink::INK, 0.9, 0.);
        let q = f.q.value();
        stage.line(to(0., q), to(far, q), kit::pen::HAIR, ink::MUTED, 0.8, 0.);
        stage.line(
            to(f.inner.value(), q),
            to(f.outer.value(), q),
            kit::pen::LINE,
            ink::GOLD,
            0.9,
            0.4,
        );
        stage.tag(to(f.inner.value(), 0.), "R", ink::MUTED, Anchor::Middle);
        stage.tag(to(f.outer.value(), 0.), "b", ink::MUTED, Anchor::Middle);
        stage.tag(
            [
                to(f.inner.value(), top)[0] + 0.01,
                to(f.inner.value(), top)[1],
            ],
            format!("{top} MeV", top = crate::short(top)),
            ink::MUTED,
            Anchor::Start,
        );
        stage.tag(
            [to(far, q)[0], to(far, q)[1] - 0.025],
            format!("Q = {q} MeV", q = crate::short(q)),
            ink::MUTED,
            Anchor::End,
        );
        stage.tag(
            [(a[0] + b[0]) / 2., b[1] + 0.05],
            format!("{far} fm from the centre", far = crate::short(far)),
            ink::MUTED,
            Anchor::Middle,
        );
        kit::note(
            stage,
            format!(
                "{} → {} + α: {} of the knocks get through",
                super::binding_energy::name(&e.parent),
                super::binding_energy::name(&e.daughter),
                crate::short(f.chance.value())
            ),
        );
    }
    fn plot(&self) -> Plot {
        // Geiger and Nuttall's plot: the half-life against Q, measured, every emitter of the
        // list, beside Gamow's law worked apart for each.
        let point = |(z, a): (u32, u32)| {
            let e = Emitter::of(z, a)?;
            let law = apart(&e);
            let t = measured_half_life(z, a)?;
            Some((law.q, decades(t), law))
        };
        let even: Vec<_> = even_even().filter_map(point).collect();
        let odd: Vec<_> = HALF_LIVES
            .iter()
            .filter(|m| m.a % 2 == 1)
            .filter_map(|m| point((m.z, m.a)))
            .collect();
        let mut g = Graph::<MegaelectronVolt, Pure>::new(
            Axis::new("energy released, Q", 4., 9.2),
            Axis::new("half-life, log₁₀ of seconds", -8., 19.),
        )
        .law_dots(
            "Gamow's law",
            even.iter().map(|(q, _, l)| (*q, decades(l.half_life))),
        )
        .measured(
            "measured, even Z and A",
            Trace::Dots,
            even.iter().map(|(q, t, _)| (*q, *t)),
            ink::COOL,
        )
        .measured(
            "measured, odd A",
            Trace::Dots,
            odd.iter().map(|(q, t, _)| (*q, *t)),
            ink::HOT,
        );
        if let Some(f) = &self.found {
            g = g.now((f.q, decades(f.half_life)), ink::GOLD);
        }
        g.done()
    }
}

pub const ALPHA_DECAY: crate::Lens = crate::Lens {
    scale: Some(-15),
    formula: Some("half-life"),
    params: ALPHA_DECAY_PARAMS,
    ..crate::phys::spine::lens_of("alpha-decay", "4E", |_| Box::new(AlphaDecay::new()))
};

#[cfg(test)]
mod tests {
    use super::*;

    fn every() -> Vec<(Emitter, Found)> {
        even_even()
            .filter_map(|(z, a)| Emitter::of(z, a))
            .map(|e| {
                let f = find(&e);
                (e, f)
            })
            .collect()
    }

    #[test]
    fn every_step_through_the_called_laws_is_gamows_closed_form() {
        for (e, f) in every() {
            let law = apart(&e);
            let near = |got: f64, want: f64, what: &str| {
                assert!(
                    (got / want - 1.).abs() < 2e-3,
                    "{}-{} {what}: {got} {want}",
                    e.parent.symbol,
                    e.parent.a
                );
            };
            near(f.q.value(), law.q.value(), "Q");
            near(f.top.value(), law.top.value(), "top");
            near(f.outer.value(), law.outer.value(), "b");
            near(f.exponent.value(), law.exponent.value(), "2G");
            near(f.knocks.value(), law.knocks.value(), "knocks");
            // e^(−2G) multiplies any miss in 2G: a thousandth of 2G ≈ 80 is a factor e^0.08.
            assert!(
                (f.half_life.value() / law.half_life.value()).ln().abs() < 0.15,
                "{}-{}",
                e.parent.symbol,
                e.parent.a
            );
        }
    }

    #[test]
    fn the_model_meets_every_measured_half_life_within_the_factor_it_earns() {
        let all = every();
        assert_eq!(all.len(), 18);
        let (mut shortest, mut longest) = (f64::MAX, 0_f64);
        for (e, f) in &all {
            let Some(t) = measured_half_life(e.parent.z, e.parent.a) else {
                panic!("{}", e.parent.a)
            };
            let apart = (f.half_life.value() / t.value()).log10();
            assert!(
                apart.abs() < EARNED.log10(),
                "{}-{}: {apart}",
                e.parent.symbol,
                e.parent.a
            );
            shortest = shortest.min(t.value());
            longest = longest.max(t.value());
        }
        // From polonium-212's 0.3 µs to thorium-232's 14 billion years: 24 orders.
        assert!((longest / shortest).log10() > 24.);
        // Uranium-235, of odd A, which the sliders leave out, lives longer than the model
        // says by more than it earns.
        let e = Emitter::of(92, 235).unwrap_or_else(|| panic!("U-235"));
        let t = measured_half_life(92, 235).map_or(0., |t| t.value());
        assert!(t / find(&e).half_life.value() > EARNED);
    }

    #[test]
    fn a_higher_q_means_a_shorter_life() {
        // Geiger and Nuttall: among one element's isotopes, more energy, a shorter half-life.
        let po: Vec<(f64, f64)> = every()
            .iter()
            .filter(|(e, _)| e.parent.z == 84)
            .map(|(_, f)| (f.q.value(), f.half_life.value()))
            .collect();
        assert!(po.len() >= 4);
        for x in &po {
            for y in &po {
                if x.0 > y.0 {
                    assert!(x.1 < y.1, "{po:?}");
                }
            }
        }
    }

    #[test]
    fn the_sliders_reach_every_emitter() {
        let mut seen: Vec<(u32, u32)> = Vec::new();
        for z in 84..=96 {
            for a in 210..=244 {
                if let Some(at) = emitter_near(f64::from(z), f64::from(a)) {
                    seen.push(at);
                }
            }
        }
        seen.sort_unstable();
        seen.dedup();
        assert_eq!(seen.len(), even_even().count());
    }
}
