//! Discrete extent for net silicon nitride formation, not a reaction-rate model. The
//! reactants are weighed, as in Chemistry 2e's own example (2.00 g of Si, 1.50 g of N₂), and
//! each mass is an amount by the mole's own law; a ball in the tube is 2 mmol.

use super::moles::amount_of;
use crate::math::{MassAction, Reaction};
use crate::units::*;
use crate::{
    Anchor, Axis, Lens, Model, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Switch,
    Trace, ink,
};

const SILICON: Slider<Gram> = Slider::new(0, Range::new("Si weighed", 0.4, 2.5, 2.));
const NITROGEN: Slider<Gram> = Slider::new(1, Range::new("N₂ weighed", 0.3, 2., 1.5));
const PARAMS: &[Param] = &[SILICON.param, NITROGEN.param];
const NAMES: &[(&str, crate::Rgb)] = &[("Si", SI), ("N₂", N), ("Si₃N₄", ink::GREEN)];
const YIELD: &str = "Si₃N₄ made";
/// The molar masses Chemistry 2e works the example with ("Reaction Yields", m68714).
const SI_MOLAR: Q<GramPerMole> = Q::new(28.09);
const N2_MOLAR: Q<GramPerMole> = Q::new(28.02);
/// The amount a ball in the tube stands for.
const BALL: Q<Millimole> = Q::new(2.);

struct Limiting {
    reaction: MassAction,
    masses: [Q<Gram>; 2],
    on: bool,
}

/// The balls a weighed mass of a substance of molar mass `molar` fills, its amount by the mole's
/// law, a ball 2 mmol.
fn balls(m: Q<Gram>, molar: Q<GramPerMole>) -> u64 {
    let n = amount_of(m, molar).to::<Millimole>().value() / BALL.value();
    n.round().max(0.) as u64
}

/// The same, worked apart for the law: the mass over the molar mass, by hand.
fn balls_apart(m: Q<Gram>, molar: Q<GramPerMole>) -> u64 {
    (m.value() / molar.value() * 1000. / BALL.value())
        .round()
        .max(0.) as u64
}

impl Limiting {
    fn new(seed: u64) -> Self {
        let masses = [SILICON.start(), NITROGEN.start()];
        Self {
            reaction: MassAction::new(
                seed,
                NAMES,
                &[balls(masses[0], SI_MOLAR), balls(masses[1], N2_MOLAR), 0],
                vec![Reaction::new(&[0, 0, 0, 1, 1], &[2], 1.)],
            ),
            masses,
            on: true,
        }
    }

    /// The most Si₃N₄ the masses weighed can make, in balls, worked apart: the fewer of the
    /// silicon's threes and the nitrogen's twos.
    fn capacity(&self) -> u64 {
        let [si, n2] = self.masses;
        (balls_apart(si, SI_MOLAR) / 3).min(balls_apart(n2, N2_MOLAR) / 2)
    }

    /// What `n` balls hold.
    fn held(n: u64) -> Q<Millimole> {
        BALL * n as f64
    }

    /// The ways one batch can still be taken from what is left (none once one reagent is
    /// used up).
    fn ways(&self) -> f64 {
        self.reaction.e.reactions.first().map_or(0., |r| {
            let mut unit = r.clone();
            unit.k = crate::rate!(1.);
            self.reaction.e.propensity(&unit)
        })
    }
}

/// The atoms' colours: silicon tan, nitrogen blue.
const SI: crate::Rgb = [0.78, 0.7, 0.58];
const N: crate::Rgb = [0.35, 0.5, 1.0];

/// Where each of `n` silicon atoms lies, heaped in the boat's left half: rows on the boat,
/// each a little shorter than the one beneath.
fn silicon_heap(n: u64) -> Vec<[f32; 2]> {
    heap(n, 0.46, 0.55, 10, 0.04)
}

/// Where each of `n` Si₃N₄ units lies, heaped in the boat's right half.
fn nitride_heap(n: u64) -> Vec<[f32; 2]> {
    heap(n, 0.92, 0.545, 5, 0.075)
}

fn heap(n: u64, x0: f32, y0: f32, row: usize, step: f32) -> Vec<[f32; 2]> {
    let mut out = Vec::new();
    let (mut width, mut level) = (row, 0usize);
    while (out.len() as u64) < n && width > 0 {
        let shift = (row - width) as f32 * step / 2.;
        for i in 0..width {
            if out.len() as u64 >= n {
                break;
            }
            out.push([
                x0 + shift + i as f32 * step,
                y0 - level as f32 * step * 0.85,
            ]);
        }
        width -= 1;
        level += 1;
    }
    out
}

/// Where each of `n` N₂ molecules is, spread through the gas above the boat (a fixed place
/// for each, so a molecule keeps its place while there are as many).
fn gas_places(n: u64) -> Vec<[f32; 2]> {
    (0..n as usize)
        .map(|i| {
            let [u, v] = crate::kit::spread(i * 3 + 7);
            [0.18 + 1.24 * u, 0.31 + 0.14 * v]
        })
        .collect()
}

/// One Si₃N₄ unit: three silicons in a row, four nitrogens round them.
fn nitride(stage: &mut Stage, at: [f32; 2]) {
    use crate::kit::ball;
    for k in 0..4 {
        let p = [
            at[0] - 0.021 + 0.042 * (k % 2) as f32,
            at[1] - 0.018 + 0.036 * (k / 2) as f32,
        ];
        ball(stage, p, 0.011, N, 0.);
    }
    for k in 0..3 {
        ball(
            stage,
            [at[0] - 0.024 + 0.024 * k as f32, at[1]],
            0.014,
            SI,
            0.,
        );
    }
}

impl Model for Limiting {
    fn set(&mut self, values: &[f64]) {
        let masses = [SILICON.read(values), NITROGEN.read(values)];
        if self.masses != masses {
            self.masses = masses;
            self.poke();
        }
    }

    fn switch(&mut self, i: usize, on: bool) {
        if i == 0 && self.on != on {
            self.on = on;
            self.poke();
        }
    }

    fn step(&mut self, dt: crate::Dt) {
        // Scale the event rate for illustration: a near-constant number of extent
        // trials per viewer second as long as one complete batch remains.
        let ways = self.ways();
        self.reaction
            .e
            .set_rate(0, if self.on && ways > 0. { 3. / ways } else { 0. });
        self.reaction.advance(dt.at_most(0.1));
    }

    fn observables(&self) -> Vec<Observable> {
        let count = |i| Self::held(self.reaction.count(i));
        let made = Row::new(YIELD, count(2))
            .against(Self::held(self.capacity()))
            .row();
        vec![
            // The yield is the whole run's: measured once the reaction can run no more (a
            // reagent used up), or never could.
            made.waiting_if(self.on && self.ways() > 0.),
            Row::new("Si remaining", count(0)).row(),
            Row::new("N₂ remaining", count(1)).row(),
        ]
    }

    /// A sealed quartz tube in a furnace, as silicon nitride is made from silicon powder and
    /// nitrogen: the silicon atoms left heaped in a boat, the N₂ molecules left in the gas
    /// (two nitrogens bonded), the Si₃N₄ made heaped beside the silicon (three silicons and
    /// four nitrogens), each as many as the model counts; under it the reaction as the model
    /// runs it, and what is left of each, the one used up marked.
    fn draw(&self, stage: &mut Stage) {
        use crate::kit::{ball, glass};
        let counts = [
            self.reaction.count(0),
            self.reaction.count(1),
            self.reaction.count(2),
        ];
        // The furnace: its body above and below the tube, the heating coils glowing in it.
        for (y0, y1) in [(0.16f32, 0.25f32), (0.65, 0.74)] {
            stage.rect(
                [0.3, y0],
                [1.3, y1],
                0.01,
                crate::kit::shade(ink::WALL, 0.8),
                1.,
                0.,
            );
            for i in 0..14 {
                let x = 0.34 + 0.07 * i as f32;
                stage.line([x, y0 + 0.015], [x, y1 - 0.015], 0.004, ink::HOT, 0.55, 0.6);
            }
        }
        stage.tag([0.8, 0.13], "furnace", ink::MUTED, Anchor::Middle);
        // The tube, sealed at both ends, and the boat in it.
        glass(stage, [0.12, 0.27], [1.48, 0.63]);
        stage.rect(
            [0.42, 0.575],
            [1.26, 0.605],
            0.008,
            [0.55, 0.5, 0.45],
            0.9,
            0.,
        );
        for at in silicon_heap(counts[0]) {
            ball(stage, at, 0.019, SI, 0.);
        }
        for at in nitride_heap(counts[2]) {
            nitride(stage, at);
        }
        for at in gas_places(counts[1]) {
            stage.line(
                [at[0] - 0.014, at[1]],
                [at[0] + 0.014, at[1]],
                0.005,
                ink::MUTED,
                1.,
                0.,
            );
            ball(stage, [at[0] - 0.014, at[1]], 0.014, N, 0.);
            ball(stage, [at[0] + 0.014, at[1]], 0.014, N, 0.);
        }
        // The reaction as the model runs it: how many of each it takes and makes.
        let r = self.reaction.e.reactions.first();
        let takes = |k: usize| r.map_or(0, |r| r.uses.iter().filter(|x| **x == k).count());
        let makes = r.map_or(0, |r| r.makes.iter().filter(|x| **x == 2).count());
        stage.tag(
            [0.8, 0.79],
            format!("{} Si + {} N₂ → {} Si₃N₄", takes(0), takes(1), makes),
            ink::INK,
            Anchor::Middle,
        );
        let mmol = |n: u64| Self::held(n).value();
        for (k, ((name, color), count)) in NAMES.iter().zip(counts).enumerate() {
            let x = 0.3 + 0.5 * k as f32;
            stage.tag([x, 0.86], *name, *color, Anchor::Middle);
            let line = if k == 2 {
                format!(
                    "{} mmol made of {} possible",
                    crate::short(mmol(count)),
                    crate::short(mmol(self.capacity()))
                )
            } else if count == 0 {
                "used up".to_string()
            } else {
                format!("{} mmol left", crate::short(mmol(count)))
            };
            let ink_line = if k < 2 && count == 0 {
                ink::HOT
            } else {
                ink::INK
            };
            stage.tag([x, 0.92], line, ink_line, Anchor::Middle);
        }
    }

    fn plot(&self) -> Plot {
        let points = self
            .reaction
            .e
            .trace(2)
            .into_iter()
            .map(|[t, n]| [t, n * BALL.value()])
            .collect();
        let left = self.reaction.e.trace(2).first().map_or(0., |p| p[0]);
        let most = Self::held(self.capacity()).value();
        Plot {
            x: Axis::new("model time", left, self.reaction.e.time.max(left + 4.))
                .of::<crate::units::Second>(),
            y: Axis::new("Si₃N₄", 0., most + BALL.value()).of::<Millimole>(),
            series: vec![
                Series::theory("stoichiometric ceiling", Trace::Level, vec![[0., most]]),
                Series::measured("formed", Trace::Line, points, ink::GREEN),
            ],
        }
    }

    fn grab(&self, [x, y]: [f32; 2]) -> Option<(usize, f64)> {
        // Up and down across the tube: in the boat sets the silicon, in the gas the N₂.
        if !(0.12..=1.48).contains(&x) {
            return None;
        }
        let i = if y > 0.5 { 0 } else { 1 };
        PARAMS.get(i).map(|p| (i, p.at(((0.63 - y) / 0.36) as f64)))
    }

    fn poke(&mut self) {
        let [si, n2] = self.masses;
        self.reaction
            .refill(&[balls(si, SI_MOLAR), balls(n2, N2_MOLAR), 0]);
    }

    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        vec![("mass-action", &self.reaction)]
    }

    fn spots(&self) -> Vec<Option<[f32; 2]>> {
        vec![Some([0.98, 0.5])]
    }
}

pub const LENS: Lens = Lens {
    scale: Some(-9),
    formula: Some("silicon-nitride-stoichiometry"),
    params: PARAMS,
    switches: &[Switch::term("net reaction", &[YIELD]).after(20.)],
    poke: Some("Reload reactants"),
    ..super::spine::lens_of("limiting-reagent", "5B", |seed| {
        Box::new(Limiting::new(seed))
    })
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn either_feed_can_limit_without_losing_atoms() {
        let mut m = Limiting::new(19);
        // Grams of Si and of N₂; the balls they fill (2 mmol each); the Si₃N₄ made.
        for ([si, n2], [bs, bn], products) in [
            ([1.0, 1.9], [18, 34], 6),
            ([2.4, 0.6], [43, 11], 5),
            ([2.0, 1.5], [36, 27], 12),
        ] {
            m.set(&[si, n2]);
            for _ in 0..800 {
                m.step(crate::dt!(0.05));
            }
            let count = |i| m.reaction.count(i);
            assert_eq!(count(2), products);
            assert_eq!(count(0) + 3 * count(2), bs);
            assert_eq!(2 * count(1) + 4 * count(2), 2 * bn);
        }
    }

    #[test]
    fn the_book_weighs_silicon_and_nitrogen_with_these_molar_masses() {
        // Chemistry 2e's example as pinned: 2.00 g Si × 1 mol / 28.09 g, 1.50 g N₂ × 1 mol /
        // 28.02 g, the silicon limiting (0.0237 against 0.0268 mol of Si₃N₄).
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../corpus/openstax/chemistry-2e/m68714.cnxml"
        );
        let text = std::fs::read_to_string(path).unwrap_or_default();
        let at = |id: &str| {
            text.split(&format!("id=\"{id}\""))
                .nth(1)
                .and_then(|s| s.split("</equation>").next())
                .unwrap_or_default()
                .to_string()
        };
        assert!(at("fs-idp16604400").contains("28.09"));
        assert!(at("fs-idp42210944").contains("28.02"));
        assert_eq!((SI_MOLAR.value(), N2_MOLAR.value()), (28.09, 28.02));
        let m = Limiting::new(1);
        assert_eq!(m.capacity(), 12);
        assert!(balls(SILICON.start(), SI_MOLAR) / 3 < balls(NITROGEN.start(), N2_MOLAR) / 2);
    }
}

#[cfg(test)]
mod picture_tests {
    use super::*;

    #[test]
    fn the_tube_holds_the_models_counts() {
        let mut m = Limiting::new(2);
        for _ in 0..30 {
            m.step(crate::dt!(0.1));
        }
        let count = |i| m.reaction.count(i);
        assert_eq!(silicon_heap(count(0)).len() as u64, count(0));
        assert_eq!(gas_places(count(1)).len() as u64, count(1));
        assert_eq!(nitride_heap(count(2)).len() as u64, count(2));
        // The largest loads still fit their heaps.
        assert_eq!(silicon_heap(36).len(), 36);
        assert_eq!(nitride_heap(12).len(), 12);
        let mut stage = Stage::default();
        m.draw(&mut stage);
        let has = |t: String| stage.tags.iter().any(|x| x.text == t);
        assert!(has("3 Si + 2 N₂ → 1 Si₃N₄".to_string()));
        assert!(has(format!(
            "{} mmol made of {} possible",
            2 * count(2),
            2 * m.capacity()
        )));
    }
}
