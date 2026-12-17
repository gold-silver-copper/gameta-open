//! Counting atoms by weighing them: atoms of one element drawn one at a time from the mix its
//! isotopes have in nature, each weighed, counted by counting's own law; their mean mass, the
//! ratio of their mass to their count (the ratio's own law), is the element's average atomic
//! mass in u, and so its molar mass in g/mol. A weighed sample is then as many moles as its mass
//! over that molar mass (the ratio again): n = m/M, N = n·N_A.
//!
//! The isotopes' masses and shares are the pinned atomic-masses appendix's (`nuclides`); the
//! sample starts as Chemistry 2e's own example, 5.00 g of copper.

use crate::math::functions::ln;
use crate::math::number::{count_up, ratio, real_power, square_root_of};
use crate::nuclides::{ABUNDANCES, abundance, nuclide};
use crate::units::*;
use crate::{
    Anchor, Axis, Count, Dice, Lens, Model, Observable, Param, Plot, Range, Row, Slider, Stage,
    Switch, Tape, Trace, ink,
};

/// One isotope: its name, its mass (u) and its share of the element's atoms in nature.
#[derive(Clone, Copy, Debug)]
pub struct Isotope {
    pub name: &'static str,
    pub mass: Q<Dalton>,
    pub share: Q<Pure>,
}

/// An element as nature mixes its isotopes: its atomic number and each isotope's mass number
/// with its name.
#[derive(Clone, Copy, Debug)]
pub struct Element {
    pub name: &'static str,
    pub symbol: &'static str,
    pub z: u32,
    pub isotopes: &'static [(u32, &'static str)],
}

const COPPER: Element = Element {
    name: "copper",
    symbol: "Cu",
    z: 29,
    isotopes: &[(63, "⁶³Cu"), (65, "⁶⁵Cu")],
};

/// The elements whose isotopes' masses and shares the pinned appendix prints.
pub const ELEMENTS: [Element; 4] = [
    Element {
        name: "carbon",
        symbol: "C",
        z: 6,
        isotopes: &[(12, "¹²C"), (13, "¹³C")],
    },
    Element {
        name: "chlorine",
        symbol: "Cl",
        z: 17,
        isotopes: &[(35, "³⁵Cl"), (37, "³⁷Cl")],
    },
    COPPER,
    Element {
        name: "silver",
        symbol: "Ag",
        z: 47,
        isotopes: &[(107, "¹⁰⁷Ag"), (109, "¹⁰⁹Ag")],
    },
];

/// The element's isotopes, each its mass and its share as the pinned appendix prints them.
pub fn isotopes_of(e: Element) -> Vec<Isotope> {
    e.isotopes
        .iter()
        .filter_map(|(a, name)| {
            Some(Isotope {
                name,
                mass: nuclide(e.z, *a)?.mass(),
                share: abundance(e.z, *a)?.to::<Pure>(),
            })
        })
        .collect()
}

const ELEMENT: Slider<Pure> = Slider::new(0, Range::new("element", 0., 3., 2.).whole());
const SAMPLE: Slider<Gram> = Slider::new(1, Range::new("sample weighed", 0.5, 50., 5.));
const PARAMS: &[Param] = &[ELEMENT.param, SAMPLE.param];

const DALTON: Q<Dalton> = Q::new(1.);
const ONE_ATOM: Q<MoleculeCount> = Q::new(1.);
const MOLE: Q<Mole> = Q::new(1.);
/// Atoms drawn a second, and the most kept drawing.
const DRAWS: f64 = 40.;
const MOST: u64 = 20_000;
/// The isotopes' inks, lightest first.
const INKS: [Rgb; 3] = [ink::COOL, ink::GOLD, ink::PINK];
/// The rows the switch breaks.
const MEAN: &str = "mean mass of an atom";
const AMOUNT: &str = "amount in the sample";

type Rgb = crate::Rgb;

/// Atoms drawn and weighed, and a sample weighed on the balance.
pub struct Moles {
    element: usize,
    sample: Q<Gram>,
    dice: Dice,
    /// Atoms drawn of each isotope.
    drawn: [u64; 3],
    /// The last few drawn, by isotope, newest last.
    recent: crate::Tape<usize>,
    clock: crate::Carry,
    /// Whether the atoms are weighed one by one (taken away: each is taken as the lightest).
    weighed: bool,
    trace: Tape,
}

impl Moles {
    pub fn new(seed: u64) -> Self {
        Self {
            element: ELEMENT.start().value() as usize,
            sample: SAMPLE.start(),
            dice: Dice::new(seed),
            drawn: [0; 3],
            recent: crate::Tape::new(12),
            clock: crate::Carry::default(),
            weighed: true,
            trace: Tape::new(600),
        }
    }

    fn of(&self) -> Element {
        ELEMENTS.get(self.element).copied().unwrap_or(COPPER)
    }

    /// One atom drawn from nature's mix.
    fn draw_one(&mut self) {
        let isotopes = isotopes_of(self.of());
        let mut u = self.dice.unit() * isotopes.iter().map(|i| i.share.value()).sum::<f64>();
        let mut k = isotopes.len().saturating_sub(1);
        for (i, iso) in isotopes.iter().enumerate() {
            if u < iso.share.value() {
                k = i;
                break;
            }
            u -= iso.share.value();
        }
        if let Some(d) = self.drawn.get_mut(k) {
            *d += 1;
        }
        self.recent.push(k);
    }

    /// The atoms drawn, counted one more at a time (counting's own law).
    pub fn counted(&self) -> f64 {
        let n: u64 = self.drawn.iter().sum();
        count_up(u32::try_from(n).unwrap_or(u32::MAX))
    }

    /// Their mass together, as the balance weighs them atom by atom, u.
    fn weight(&self) -> f64 {
        let isotopes = isotopes_of(self.of());
        let lightest = isotopes.first().map_or(0., |i| i.mass.value());
        isotopes
            .iter()
            .zip(self.drawn)
            .map(|(i, n)| {
                n as f64
                    * if self.weighed {
                        i.mass.value()
                    } else {
                        lightest
                    }
            })
            .sum()
    }

    /// The mean mass of an atom drawn: their mass over their count (the ratio's own law), u.
    pub fn mean(&self) -> Q<Dalton> {
        let n = self.counted();
        if n <= 0. {
            return DALTON * 0.;
        }
        DALTON * ratio(self.weight(), n)
    }

    /// The molar mass: the mean mass of an atom, a mole of them (its number in g/mol is its
    /// number in u).
    pub fn molar_mass(&self) -> Q<GramPerMole> {
        (self.mean() / ONE_ATOM).to()
    }

    /// The moles in the sample: its mass over the molar mass the atoms drawn give (the mole's
    /// own law).
    pub fn amount(&self) -> Q<Mole> {
        amount_of(self.sample, self.molar_mass())
    }

    /// The average mass worked apart, the book's law: Σ (fractional abundance × isotopic mass),
    /// from the pinned isotopes directly (never through the mole's own law it checks).
    pub fn average(&self) -> Q<Dalton> {
        DALTON * average_apart(self.of())
    }

    /// The spread chance gives the mean of the atoms drawn so far, u (apart).
    fn mean_spread(&self) -> Q<Dalton> {
        let e = self.of();
        let avg = average_apart(e);
        let var: f64 = isotopes_of(e)
            .iter()
            .map(|i| i.share.value() * (i.mass.value() - avg) * (i.mass.value() - avg))
            .sum();
        let n: u64 = self.drawn.iter().sum();
        DALTON * square_root_of(var / (n.max(1) as f64))
    }

    fn restart(&mut self) {
        self.drawn = [0; 3];
        self.recent.clear();
        self.clock = crate::Carry::default();
        self.trace.clear();
    }
}

static LAW: crate::law::Law = crate::law::Law::new("moles");

/// The mole's own law, as a law called: the moles in a sample of mass `m` of a substance of
/// molar mass `molar`, m/M (the ratio's own law); none when the molar mass is none.
pub fn amount_of(m: Q<Gram>, molar: Q<GramPerMole>) -> Q<Mole> {
    let n = if molar.value() > 0. {
        ratio(m.value(), molar.value())
    } else {
        0.
    };
    LAW.gives(MOLE * n)
}

/// The mole's own law for an element, as a law called: its average atomic mass, Σ (fractional
/// abundance × isotopic mass) over every isotope of element `z` the pinned appendix prints
/// (Chemistry 2e's average atomic mass); none when it prints none.
pub fn average_mass(z: u32) -> Option<Q<Dalton>> {
    let isotopes: Vec<(f64, f64)> = ABUNDANCES
        .iter()
        .filter(|(x, _, _)| *x == z)
        .filter_map(|(_, a, _)| {
            Some((
                abundance(z, *a)?.to::<Pure>().value(),
                nuclide(z, *a)?.mass().value(),
            ))
        })
        .collect();
    // Over the shares printed: an isotope too rare to print (oxygen's ¹⁷O) is left out of both.
    let printed: f64 = isotopes.iter().map(|(s, _)| s).sum();
    let mass = (printed > 0.)
        .then(|| DALTON * (isotopes.iter().map(|(s, m)| s * m).sum::<f64>() / printed));
    LAW.gives(mass)
}

/// The element's average atomic mass, u: the mole's law for its atomic number.
pub fn average_of(e: Element) -> f64 {
    average_mass(e.z).map_or(0., |m| m.value())
}

/// The same, worked apart: Σ (share × mass) / Σ share over the element's isotopes as the
/// appendix prints them.
fn average_apart(e: Element) -> f64 {
    let all = isotopes_of(e);
    let printed: f64 = all.iter().map(|i| i.share.value()).sum();
    all.iter()
        .map(|i| i.share.value() * i.mass.value())
        .sum::<f64>()
        / printed
}

impl Model for Moles {
    fn set(&mut self, values: &[f64]) {
        let element = ELEMENT.read(values).value() as usize;
        self.sample = SAMPLE.read(values);
        if element != self.element {
            self.element = element;
            self.restart();
        }
    }

    fn switch(&mut self, index: usize, on: bool) {
        if index == 0 && on != self.weighed {
            self.weighed = on;
            self.restart();
        }
    }

    fn step(&mut self, dt: crate::Dt) {
        for _ in 0..crate::kit::trials(&mut self.clock, dt, crate::rate!(DRAWS)) {
            if self.drawn.iter().sum::<u64>() < MOST {
                self.draw_one();
            }
        }
        let n: u64 = self.drawn.iter().sum();
        if n > 0 {
            self.trace.push_timed([n as f64, self.mean().value()]);
        }
    }

    fn observables(&self) -> Vec<Observable> {
        let n: u64 = self.drawn.iter().sum();
        let avg = self.average();
        let spread = self.mean_spread();
        let law_amount = MOLE * (self.sample.value() / avg.value());
        // The amount's spread: the mean's, as a share of it.
        let share = spread.value() / avg.value();
        vec![
            Row::new(MEAN, self.mean())
                .against(avg)
                .spread(spread)
                .row()
                .waiting_if(n == 0),
            Row::new(AMOUNT, self.amount())
                .against(law_amount)
                .spread(law_amount * share)
                .row()
                .waiting_if(n == 0),
            Count::new("atoms drawn", n, "atoms").row(),
            Row::new("molar mass", self.molar_mass()).row(),
        ]
    }

    /// A jar of the element's atoms as nature mixes its isotopes, the last few drawn falling to
    /// the tally, a bar for each isotope as tall as its count with its mass; the mean mass the
    /// tally gives; and the balance with the weighed sample and the moles and atoms in it.
    fn draw(&self, stage: &mut Stage) {
        use crate::kit::{ball, glass};
        let e = self.of();
        // The jar: sixty atoms in nature's shares.
        glass(stage, [0.08, 0.3], [0.44, 0.86]);
        let mut placed = 0usize;
        for (k, iso) in isotopes_of(e).iter().enumerate() {
            let c = INKS.get(k).copied().unwrap_or(ink::INK);
            let many = (iso.share.value() * 60.).round() as usize;
            for _ in 0..many {
                let [u, v] = crate::kit::spread(placed + 1);
                ball(stage, [0.11 + 0.3 * u, 0.4 + 0.42 * v], 0.011, c, 0.);
                placed += 1;
            }
        }
        stage.tag(
            [0.26, 0.92],
            format!("{} as found", e.name),
            ink::MUTED,
            Anchor::Middle,
        );
        // The last atoms drawn, falling from the jar's mouth to the tally.
        for (i, k) in self.recent.iter().rev().enumerate() {
            let c = INKS.get(*k).copied().unwrap_or(ink::INK);
            let f = i as f32 / 12.;
            ball(
                stage,
                [0.46 + 0.12 * f, 0.36 + 0.1 * f],
                0.012,
                c,
                0.4 * (1. - f),
            );
        }
        // The tally: a bar for each isotope.
        let most = self.drawn.iter().copied().max().unwrap_or(0).max(1) as f32;
        let w = 0.44 / isotopes_of(e).len().max(1) as f32;
        for (k, (iso, n)) in isotopes_of(e).iter().zip(self.drawn).enumerate() {
            let c = INKS.get(k).copied().unwrap_or(ink::INK);
            let x = 0.56 + w * k as f32;
            let top = 0.8 - 0.4 * n as f32 / most;
            stage.rect([x + 0.01, top], [x + w - 0.01, 0.8], 0.004, c, 0.85, 0.2);
            stage.tag([x + w / 2., 0.84], iso.name, c, Anchor::Middle);
            stage.tag(
                [x + w / 2., 0.88],
                format!("{} u", crate::short(iso.mass.value())),
                ink::MUTED,
                Anchor::Middle,
            );
            stage.tag([x + w / 2., top - 0.02], format!("{n}"), c, Anchor::Middle);
        }
        let n: u64 = self.drawn.iter().sum();
        stage.tag(
            [0.78, 0.22],
            format!("{n} atoms, mean {} u", crate::short(self.mean().value())),
            ink::INK,
            Anchor::Middle,
        );
        // The balance: its pan, the sample heaped on it, its reading.
        let (cx, pan) = (1.3f32, 0.6f32);
        stage.rect([1.08, 0.78], [1.52, 0.86], 0.01, ink::WALL, 1., 0.);
        stage.line([cx, pan], [cx, 0.78], 0.006, ink::MUTED, 1., 0.);
        stage.line(
            [cx - 0.14, pan],
            [cx + 0.14, pan],
            0.008,
            ink::MUTED,
            1.,
            0.,
        );
        let heap = square_root_of(self.sample.value() / SAMPLE.max().value()) as f32;
        let c = INKS.get(1).copied().unwrap_or(ink::GOLD);
        for i in 0..(6. + 40. * heap) as usize {
            let [u, v] = crate::kit::spread(i + 300);
            let x = cx + (u - 0.5) * (0.06 + 0.16 * heap) * (1. - 0.6 * v);
            ball(stage, [x, pan - 0.012 - 0.09 * heap * v], 0.01, c, 0.);
        }
        stage.rect([1.18, 0.8], [1.42, 0.845], 0.004, ink::WALL, 1., 0.);
        stage.tag(
            [cx, 0.835],
            format!("{} g", crate::short(self.sample.value())),
            ink::GREEN,
            Anchor::Middle,
        );
        let atoms = self.amount().to::<MoleculeCount>().value();
        let (mantissa, power) = sci(atoms);
        stage.tag(
            [cx, 0.3],
            format!(
                "{} g ÷ {} g/mol = {} mol",
                crate::short(self.sample.value()),
                crate::short(self.molar_mass().value()),
                crate::short(self.amount().value())
            ),
            ink::INK,
            Anchor::Middle,
        );
        stage.tag(
            [cx, 0.36],
            format!(
                "= {mantissa} × 10{} atoms",
                superscript(power),
                mantissa = crate::short(mantissa)
            ),
            ink::INK,
            Anchor::Middle,
        );
    }

    fn plot(&self) -> Plot {
        let pts = self.trace.to_vec();
        let n = self.drawn.iter().sum::<u64>().max(10) as f64;
        let e = self.of();
        let lo = isotopes_of(e)
            .iter()
            .map(|i| i.mass.value())
            .fold(f64::MAX, f64::min);
        let hi = isotopes_of(e)
            .iter()
            .map(|i| i.mass.value())
            .fold(f64::MIN, f64::max);
        crate::kit::LawPlot::new(
            Axis::new("atoms drawn", 0., n).word("atoms"),
            Axis::new("mean mass of an atom", lo, hi).of::<Dalton>(),
        )
        .level("Σ abundance × mass", self.average().value())
        .measured("mean drawn", Trace::Line, pts, ink::GOLD)
        .done()
    }

    fn poke(&mut self) {
        self.restart();
    }
}

/// `p` in superscript digits, its sign too.
pub(super) fn superscript(p: i32) -> String {
    let digits = ['⁰', '¹', '²', '³', '⁴', '⁵', '⁶', '⁷', '⁸', '⁹'];
    let sign = if p < 0 { "⁻" } else { "" };
    let body: String = p
        .unsigned_abs()
        .to_string()
        .chars()
        .filter_map(|c| c.to_digit(10).and_then(|d| digits.get(d as usize)))
        .collect();
    format!("{sign}{body}")
}

/// `x` as a mantissa and a power of ten (x above 0), by the logarithm's law and the power's.
pub(super) fn sci(x: f64) -> (f64, i32) {
    if x <= 0. {
        return (0., 0);
    }
    let p = (ln(x) / ln(10.)).floor();
    (x / real_power(10., p), p as i32)
}

pub const LENS: Lens = Lens {
    scale: Some(-10),
    formula: Some("molar-mass"),
    params: PARAMS,
    switches: &[Switch::term("each atom weighed", &[MEAN, AMOUNT])],
    poke: Some("Draw afresh"),
    ..super::spine::lens_of("moles", "4E", |seed| Box::new(Moles::new(seed)))
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_average_lies_among_its_isotopes() {
        // Oxygen's printed shares sum to 99.96 % (¹⁷O's 0.04 % is not printed): weighed over
        // them unnormalised, its average fell below ¹⁶O's own mass.
        for &(z, _, _) in ABUNDANCES {
            let masses: Vec<f64> = ABUNDANCES
                .iter()
                .filter(|(x, _, _)| *x == z)
                .filter_map(|(_, a, _)| nuclide(z, *a).map(|n| n.mass().value()))
                .collect();
            let (lo, hi) = masses
                .iter()
                .fold((f64::MAX, f64::MIN), |(l, h), m| (l.min(*m), h.max(*m)));
            let avg = average_mass(z).map_or(0., |m| m.value());
            assert!((lo..=hi).contains(&avg), "{z}: {avg} not in {lo}..{hi}");
        }
        for e in ELEMENTS.iter().copied().chain([COPPER]) {
            let (a, b) = (average_of(e), average_apart(e));
            assert!((a / b - 1.).abs() < 1e-9, "{}: {a} {b}", e.z);
        }
    }

    #[test]
    fn the_average_mass_is_the_books() {
        // Chemistry 2e prints chlorine's 35.453 amu ("Atomic Structure and Symbolism") and
        // copper's 63.55 g/mol, 5.00 g of it 4.74 × 10²² atoms ("Formula Mass and the Mole
        // Concept"); the appendix's isotopes give them.
        let cl = average_of(ELEMENTS[1]);
        assert!((cl - 35.453).abs() < 0.002, "{cl}");
        let cu = average_of(COPPER);
        assert!((cu - 63.55).abs() < 0.005, "{cu}");
        let atoms = 5. / cu * crate::AVOGADRO;
        assert!((atoms / 1e22 - 4.74).abs() < 0.005, "{atoms}");
        // Every element's shares make the whole.
        for e in ELEMENTS {
            let s: f64 = isotopes_of(e).iter().map(|i| i.share.value()).sum();
            assert!((s - 1.).abs() < 1e-9, "{}", e.name);
        }
    }

    #[test]
    fn the_atoms_drawn_weigh_as_the_average_and_the_sample_is_its_mass_over_it() {
        for k in 0..ELEMENTS.len() {
            let mut m = Moles::new(3);
            m.set(&[k as f64, 12.]);
            for _ in 0..600 {
                m.step(crate::dt!(0.1));
            }
            let n = m.drawn.iter().sum::<u64>();
            assert!(n > 2000, "{n}");
            let (mean, avg, sd) = (m.mean(), m.average(), m.mean_spread());
            assert!(
                (mean.value() - avg.value()).abs() < 4. * sd.value(),
                "{} {} {}",
                mean.value(),
                avg.value(),
                sd.value()
            );
            // n·M is the mass weighed.
            let back = m.amount().value() * m.molar_mass().value();
            assert!((back - 12.).abs() < 1e-9, "{back}");
        }
    }

    #[test]
    fn an_elements_average_mass_is_the_moles_law_where_the_appendix_has_its_isotopes() {
        let cu = average_mass(29).map_or(0., |m| m.value());
        assert!((cu - 63.55).abs() < 0.005, "{cu}");
        // Helium's isotopes are not in the appendix's table of abundances.
        assert!(average_mass(2).is_none());
    }

    #[test]
    fn unweighed_atoms_all_weigh_as_the_lightest() {
        let mut m = Moles::new(5);
        m.switch(0, false);
        for _ in 0..200 {
            m.step(crate::dt!(0.1));
        }
        let lightest = isotopes_of(COPPER).first().map_or(0., |i| i.mass.value());
        assert!((m.mean().value() - lightest).abs() < 1e-9);
    }

    /// The rows' predictions are worked apart: the mole's own law asked wrong moves what the
    /// model measures, never what it is set against.
    #[test]
    fn the_predictions_do_not_call_the_moles_own_law() {
        let run = || {
            let mut m = Moles::new(3);
            for _ in 0..60 {
                m.step(crate::dt!(0.1));
            }
            m.observables()
                .iter()
                .map(|o| (o.value(), o.predicted()))
                .collect::<Vec<_>>()
        };
        let (right, wrong) = (run(), crate::law::wrong("moles", run));
        let laws = |v: &[(f64, Option<f64>)]| v.iter().map(|r| r.1).collect::<Vec<_>>();
        assert_eq!(laws(&right), laws(&wrong));
        assert_ne!(right, wrong);
    }
}
