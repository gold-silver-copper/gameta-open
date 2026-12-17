//! Le Châtelier's principle: an equilibrium pushed shifts back. A + B ⇌ C as a gas in a
//! cylinder whose piston holds the pressure set: the volume is where the gas's own pressure,
//! by the ideal gas law (pressure's own law, called), is the piston's. Squeezed, every
//! concentration rises, Q falls below K and more C forms, the side of fewer molecules; A
//! added (the push), Q falls too and more C forms. Either way Q comes back to K.

use crate::chem::equilibrium::Equilibrium;
use crate::kit;
use crate::math::functions::exp;
use crate::math::number::square_root_of;
use crate::math::{MassAction, Reaction};
use crate::phys::law;
use crate::phys::thermal::ideal_pressure;
use crate::units::*;
use crate::{
    AVOGADRO, Anchor, Axis, Lens, Model, Observable, Param, Plot, Range, Row, Series, Slider,
    Stage, Switch, Tape, Trace, ink,
};

const PRESSURE: Slider<Kilopascal> = Slider::new(
    0,
    Range::new("piston's pressure", 50., 400., 100.)
        .log()
        .sym("P"),
);
const PARAMS: &[Param] = &[PRESSURE.param];
/// A and B at the start, molecules each; what a push of A adds.
const START: u64 = 800;
const PUSH: i64 = 400;
/// The rate constants: forward, 1/(µM s), and backward, 1/s; K is their ratio.
const KF: f64 = 5e-5;
const KR: f64 = 0.5;
/// The gas's temperature.
const KELVIN: Q<Kelvin> = Q::new(300.);
/// The reaction's time a push takes to settle (some seven times its slowest relaxation).
const SETTLE: Q<Second> = Q::new(8.);
/// The cylinder's floor on the stage.
const FLOOR: f32 = 0.92;
/// Molecules a glyph in the cylinder.
const PER_GLYPH: u64 = 10;
const SECOND: Q<Second> = Q::new(1.);
const MICROMOLAR: Q<Micromolar> = Q::new(1.);
const PER_MICROMOLAR: Q<PerMicromolar> = Q::new(1.);
const MOLE: Q<Mole> = Q::new(1.);
const CUBIC_METRE: Q<CubicMetre> = Q::new(1.);
const PASCAL: Q<Pascal> = Q::new(1.);

/// A + B ⇌ C in a gas held at a pressure.
#[derive(Clone)]
pub struct LeChatelier {
    pub eq: Equilibrium,
    pub pressure: Q<Kilopascal>,
    /// Whether a piston holds the pressure; without it the cylinder is a rigid box that keeps
    /// the volume it had.
    pub piston: bool,
    /// The cylinder's volume now, where the gas presses as hard as the piston.
    pub volume: Q<CubicMetre>,
    /// The reaction's time since the last push (the pressure set, A added).
    pub since: Q<Second>,
    /// Since the push settled: how long, and [C] and Q summed over that time.
    pub kept: Q<Second>,
    pub c_sum: Q<Micromolar>,
    pub q_sum: Q<PerMicromolar>,
    /// [C] over time.
    pub tape: Tape,
}

/// The balance the law gives: the molecules of C where Q = K, for `ta` of A and `tb` of B in
/// all (free or in C) held at the pressure `p`, worked apart: each concentration is its share
/// of the gas's, P/RT (the pinned ideal gas law), so K = x n / (a b c), with a = ta − x,
/// b = tb − x, n = ta + tb − x and c = P/RT; found by halving. Also the gas's concentration.
pub fn balance(ta: f64, tb: f64, p: Q<Kilopascal>) -> (f64, Q<Micromolar>) {
    let rt = law::ideal_gas(MOLE, KELVIN, CUBIC_METRE);
    let c: Q<Micromolar> = (MOLE / CUBIC_METRE * (p.to::<Pascal>() / rt).value()).to();
    let k = KF / KR * c.value();
    let off = |x: f64| x * (ta + tb - x) - k * (ta - x) * (tb - x);
    (crate::kit::bisect(0., ta.min(tb), 80, |m| off(m) < 0.), c)
}

impl LeChatelier {
    pub fn new(seed: u64) -> Self {
        let m = MassAction::new(
            seed,
            &[("A", ink::COOL), ("B", ink::WARM), ("C", ink::GREEN)],
            &[START, START, 0],
            vec![
                Reaction::new(&[0, 1], &[2], 0.),
                Reaction::new(&[2], &[0, 1], 0.),
            ],
        );
        let mut l = Self {
            eq: Equilibrium::with(m, KF, KR),
            pressure: PRESSURE.start(),
            piston: true,
            volume: Q::new(0.),
            since: Q::new(0.),
            kept: Q::new(0.),
            c_sum: Q::new(0.),
            q_sum: Q::new(0.),
            tape: Tape::new(600),
        };
        l.press();
        l
    }
    /// The molecules of A, B and C now.
    fn counts(&self) -> [f64; 3] {
        [0, 1, 2].map(|i| self.eq.m.count(i) as f64)
    }
    /// The piston: the volume where the gas's pressure, by pressure's own law of its moles at
    /// its temperature, is the piston's (the pressure is inversely as the volume, so the law
    /// at one cubic metre gives it); the equilibrium told how many molecules are a micromolar
    /// there.
    fn press(&mut self) {
        if self.piston || self.volume <= Q::new(0.) {
            let [a, b, c] = self.counts();
            let moles = (a + b + c) / AVOGADRO;
            let at_one = PASCAL * ideal_pressure(moles, KELVIN.value(), 1.);
            self.volume = CUBIC_METRE * (at_one / self.pressure.to::<Pascal>()).value();
        }
        let litres: Q<Litre> = self.volume.to();
        self.eq.per = PER_MICROMOLAR * (AVOGADRO * 1e-6 * litres.value());
        self.eq.rates();
    }
    /// A, B and C in all (free or in C).
    fn totals(&self) -> (f64, f64) {
        let [a, b, c] = self.counts();
        (a + c, b + c)
    }
    /// Where the piston stands on the stage: as high over the floor as the volume, against
    /// the most the slider gives (the least pressure, no C), drawn 0.75 high.
    pub fn piston(&self) -> f32 {
        let most = {
            let moles = 2. * START as f64 / AVOGADRO;
            let p = PRESSURE.min().to::<Pascal>().value();
            ideal_pressure(moles, KELVIN.value(), 1.) / p
        };
        FLOOR - 0.75 * (self.volume.value() / most).clamp(0.04, 1.) as f32
    }
    /// Whether the last push has had its time to settle.
    fn settled(&self) -> bool {
        self.since >= SETTLE
    }
    fn pushed(&mut self) {
        (self.since, self.kept) = (Q::new(0.), Q::new(0.));
        (self.c_sum, self.q_sum) = (Q::new(0.), Q::new(0.));
    }
    /// The run on for `dt` of the reaction's time, the piston following the gas.
    pub fn advance(&mut self, dt: crate::Dt) {
        let mut left = crate::bounded(dt, crate::step!(0.01));
        while left.s() > 1e-12 {
            let h = left.at_most(0.01);
            left -= h;
            self.press();
            self.eq.m.advance(h);
            self.since = self.since + SECOND * h.s();
            if self.settled() {
                self.kept = self.kept + SECOND * h.s();
                self.c_sum = self.c_sum + MICROMOLAR * (self.eq.c(2) * h.s());
                self.q_sum = self.q_sum + PER_MICROMOLAR * (self.eq.quotient() * h.s());
            }
        }
        self.press();
        self.eq.record();
        self.tape.push_timed([self.eq.m.e.time, self.eq.c(2)]);
    }
}

impl Model for LeChatelier {
    fn set(&mut self, values: &[f64]) {
        let p = PRESSURE.read(values);
        if p != self.pressure {
            self.pressure = p;
            self.press();
            self.pushed();
        }
    }
    fn switch(&mut self, index: usize, on: bool) {
        if index == 0 && on != self.piston {
            self.piston = on;
            self.press();
            self.pushed();
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        self.advance(dt.at_most(0.1));
    }
    fn observables(&self) -> Vec<Observable> {
        let (ta, tb) = self.totals();
        let (x, c) = balance(ta, tb, self.pressure);
        let (a, b, n) = (ta - x, tb - x, ta + tb - x);
        // At balance x wanders by chance with the variance 1/D, D = d ln Q / dx =
        // 1/x + 1/a + 1/b − 1/n (n with the volume, as the piston follows the gas), and comes
        // back at the rate λ = kr x D (the backward steps a second, kr x, as many as the
        // forward ones there); [C], x c / n, moves by c (ta + tb)/n² for each, and ln Q by D.
        // Averaged over a time T a wandering of that kind spreads by its own spread times
        // √(2/(λT) (1 − (1 − e^(−λT))/(λT))).
        let d = 1. / x.max(1.) + 1. / a.max(1.) + 1. / b.max(1.) - 1. / n.max(1.);
        let sd = square_root_of(1. / d.max(1e-12));
        let lt = KR * x * d * self.kept.value();
        let averaged = square_root_of(2. / lt.max(1e-9) * (1. - (1. - exp(-lt)) / lt.max(1e-9)));
        let k = PER_MICROMOLAR * (KF / KR);
        let kept = self.kept.value().max(1e-9);
        let unmeasured = self.kept < SECOND;
        let joined = Row::new("C, averaged", self.c_sum / kept)
            .against(c * (x / n))
            .spread(c * ((ta + tb) / (n * n) * sd * averaged))
            .row()
            .waiting_if(unmeasured);
        let quotient = Row::new("Q, averaged", self.q_sum / kept)
            .against(k)
            .spread(k * (square_root_of(d.max(0.)) * averaged))
            .row()
            .waiting_if(unmeasured);
        let volume: Q<CubicNanometre> = self.volume.to();
        vec![
            joined,
            quotient,
            Row::new("C", MICROMOLAR * self.eq.c(2)).row(),
            Row::new("A", MICROMOLAR * self.eq.c(0)).row(),
            Row::new("B", MICROMOLAR * self.eq.c(1)).row(),
            Row::new("cylinder's volume", volume).row(),
        ]
    }
    /// The cylinder: its piston as high as the volume, pressed down by the pressure set
    /// (weights on it, one for each 25 kPa); in the gas each A, B and C as counted; beside it
    /// Q's needle against K.
    fn draw(&self, stage: &mut Stage) {
        use super::bench::{Glyph, glyphs, quotient_scale};
        let (x0, x1, floor, top) = (0.12, 0.78, FLOOR, self.piston());
        // The walls and the floor.
        stage.rect([x0 - 0.02, 0.12], [x0, floor], 0., ink::WALL, 0.9, 0.);
        stage.rect([x1, 0.12], [x1 + 0.02, floor], 0., ink::WALL, 0.9, 0.);
        stage.rect(
            [x0 - 0.02, floor],
            [x1 + 0.02, floor + 0.02],
            0.,
            ink::WALL,
            0.9,
            0.,
        );
        kit::wash(stage, [x0, top], [x1, floor], ink::COOL, 0.06);
        // The piston and its weights.
        stage.rect([x0, top - 0.03], [x1, top], 0.004, ink::MUTED, 0.95, 0.);
        // Without the piston, a lid fixed where it was: no weights.
        let weights = if self.piston {
            (self.pressure.value() / 25.).round() as usize
        } else {
            0
        };
        let cx = (x0 + x1) / 2.;
        stage.rect(
            [cx - 0.01, top - 0.08],
            [cx + 0.01, top - 0.03],
            0.,
            ink::MUTED,
            0.9,
            0.,
        );
        for i in 0..weights.min(16) {
            let y = top - 0.08 - 0.012 * (i as f32 + 1.);
            stage.rect(
                [cx - 0.07, y],
                [cx + 0.07, y + 0.01],
                0.003,
                ink::DIM,
                0.9,
                0.,
            );
        }
        if self.piston {
            stage.tag(
                [cx + 0.09, top - 0.045],
                format!("{} kPa", crate::short(self.pressure.value())),
                ink::INK,
                Anchor::Start,
            );
        } else {
            for x in [x0, x1] {
                stage.rect(
                    [x - 0.025, top - 0.035],
                    [x + 0.025, top + 0.005],
                    0.004,
                    ink::WALL,
                    0.95,
                    0.,
                );
            }
            stage.tag(
                [cx + 0.09, top - 0.045],
                "lid fixed",
                ink::MUTED,
                Anchor::Start,
            );
        }
        // The molecules, each glyph in a place of its own.
        let [a, b, c] = [0, 1, 2].map(|i| glyphs(self.eq.m.count(i), PER_GLYPH));
        let kinds = [
            (a, Glyph::Ball(ink::COOL)),
            (b, Glyph::Ball(ink::WARM)),
            (c, Glyph::Pair(ink::COOL, ink::WARM)),
        ];
        let mut k = 0;
        for (n, glyph) in kinds {
            for _ in 0..n {
                // Evenly spread, each nudged a little of its own way (as `kit::scatter` does),
                // so a thin layer shows no rows.
                let [u, v] = kit::spread(k);
                let [ju, jv] = kit::spread(k.wrapping_mul(7919).wrapping_add(104_729));
                let (w, h) = (x1 - x0 - 0.04, floor - top - 0.04);
                let at = [
                    (x0 + 0.02 + u * w + (ju - 0.5) * 0.03).clamp(x0 + 0.02, x1 - 0.02),
                    (top + 0.02 + v * h + (jv - 0.5) * 0.03).clamp(top + 0.02, floor - 0.02),
                ];
                glyph.draw(stage, at, 0.008, u * 6.);
                k += 1;
            }
        }
        let volume: Q<CubicNanometre> = self.volume.to();
        kit::legend(
            stage,
            [0.9, 0.1],
            &[
                (format!("A {} µM", crate::short(self.eq.c(0))), ink::COOL),
                (format!("B {} µM", crate::short(self.eq.c(1))), ink::WARM),
                (
                    format!("C = A–B {} µM", crate::short(self.eq.c(2))),
                    ink::GREEN,
                ),
                (
                    format!("volume {} nm³", crate::short(volume.value())),
                    ink::INK,
                ),
                (format!("one drawn: {PER_GLYPH} molecules"), ink::MUTED),
            ],
        );
        quotient_scale(
            stage,
            [0.9, 0.5],
            [1.56, 0.88],
            self.eq.quotient(),
            KF / KR,
            "1/µM",
        );
    }
    fn plot(&self) -> Plot {
        let pts = self.tape.to_vec();
        let t0 = pts.first().map_or(0., |p| p[0]);
        let t1 = self.eq.m.e.time.max(t0 + 1.);
        let (ta, tb) = self.totals();
        let (x, c) = balance(ta, tb, self.pressure);
        let law = (c * (x / (ta + tb - x))).value();
        let top = pts.iter().map(|p| p[1]).fold(law, f64::max) * 1.2;
        Plot {
            x: Axis::new("time", t0, t1).of::<Second>(),
            y: Axis::new("C", 0., top.max(1.)).of::<Micromolar>(),
            series: vec![
                Series::measured("C", Trace::Line, pts, ink::GREEN),
                Series::theory("where it settles", Trace::Level, vec![[t0, law]]),
            ],
        }
    }
    /// The concentration push: more A.
    fn poke(&mut self) {
        self.eq.m.add(0, PUSH);
        self.press();
        self.pushed();
    }
    fn spots(&self) -> Vec<Option<[f32; 2]>> {
        vec![Some([0.45, 0.7])]
    }
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        vec![("equilibrium", &self.eq)]
    }
    crate::inside!(eq);
}

pub const LE_CHATELIER: Lens = Lens {
    scale: Some(-8),
    formula: Some("gas-molarity"),
    params: PARAMS,
    switches: &[Switch::term("the piston", &["C, averaged"]).after(40.)],
    // Judged after 40 s, as the equilibrium it holds is: its balance averaged over 32 s.
    inside: &[crate::Inside::new("equilibrium", 0, &["C, averaged"]).after(40.)],
    poke: Some("Add A"),
    ..super::spine::lens_of("le-chatelier", "5E", |seed| {
        Box::new(LeChatelier::new(seed))
    })
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_balance_holds_k_and_squeezing_moves_it_to_the_fewer_molecules() {
        let (ta, tb) = (800., 800.);
        let mut last = 0.;
        for p in [25., 100., 400.] {
            let (x, c) = balance(ta, tb, Q::new(p));
            let (a, b, n) = (ta - x, tb - x, ta + tb - x);
            // Each concentration its share of the gas's: Q = [C]/([A][B]) is K there.
            let q = (x / n) / ((a / n) * (b / n) * c.value());
            assert!((q / (KF / KR) - 1.).abs() < 1e-9, "{p} kPa: {q}");
            // Squeezed, more of A and B are joined in C.
            assert!(x > last && x < ta, "{p} kPa: {x}");
            last = x;
        }
        // The gas's concentration is P/RT: 100 kPa at 300 K is 40.1 mM.
        let (_, c) = balance(ta, tb, Q::new(100.));
        assert!((c.value() / 40_090. - 1.).abs() < 1e-3, "{}", c.value());
    }

    #[test]
    fn a_squeeze_and_a_push_of_a_each_make_more_c_and_q_comes_back_to_k() {
        let mut l = LeChatelier::new(5);
        l.advance(crate::dt!(10.));
        let at_100 = l.eq.m.count(2);
        let row = |l: &LeChatelier, name: &str| {
            let o = l.observables();
            let r = o.iter().find(|r| r.name() == name).copied();
            r.map(|r| (r.value(), r.predicted().unwrap_or(0.), r.sd().unwrap_or(0.)))
        };
        for name in ["C, averaged", "Q, averaged"] {
            let (v, law, sd) = row(&l, name).unwrap_or_default();
            assert!(
                sd > 0. && (v - law).abs() < 4. * sd,
                "{name}: {v} {law} {sd}"
            );
        }
        l.set(&[300.]);
        l.advance(crate::dt!(10.));
        let at_300 = l.eq.m.count(2);
        assert!(at_300 > at_100 + 40, "{at_100} {at_300}");
        l.poke();
        l.advance(crate::dt!(10.));
        assert!(l.eq.m.count(2) > at_300 + 40, "{}", l.eq.m.count(2));
        let (v, law, sd) = row(&l, "Q, averaged").unwrap_or_default();
        assert!((v - law).abs() < 4. * sd, "{v} {law} {sd}");
        // The gas presses on the piston as hard as the piston on it.
        let [a, b, c] = l.counts();
        let p = ideal_pressure((a + b + c) / AVOGADRO, 300., l.volume.value());
        assert!((p / 300e3 - 1.).abs() < 1e-9, "{p}");
    }

    #[test]
    fn without_the_piston_the_box_keeps_its_volume_and_its_pressure_falls() {
        let mut l = LeChatelier::new(7);
        l.switch(0, false);
        let v = l.volume;
        l.set(&[300.]);
        l.advance(crate::dt!(10.));
        // Rigid: the volume it had, whatever the piston's pressure is set to; A and B joining
        // into C leave fewer molecules to press, so the gas's own pressure falls below the
        // start's 100 kPa.
        assert_eq!(l.volume, v);
        let [a, b, c] = l.counts();
        let p = ideal_pressure((a + b + c) / AVOGADRO, 300., v.value());
        assert!(p < 0.85 * 100e3, "{p}");
    }

    #[test]
    fn without_the_backward_step_nothing_comes_apart() {
        let mut l = LeChatelier::new(2);
        l.eq.switch(0, false);
        l.advance(crate::dt!(30.));
        assert!(l.eq.m.count(0) < 20 && l.eq.m.count(2) > 780);
    }
}

#[cfg(test)]
mod spread_tests {
    use super::*;

    #[test]
    fn the_rows_spreads_are_how_far_they_wander_by_chance() {
        for p in [100., 300.] {
            let (mut zs, n) = (Vec::new(), 40);
            for seed in 0..n {
                let mut l = LeChatelier::new(900 + seed);
                l.set(&[p]);
                for _ in 0..1200 {
                    l.step(crate::dt!(1. / 60.));
                }
                let o = l.observables();
                let z = |name: &str| {
                    o.iter()
                        .find(|r| r.name() == name)
                        .and_then(|r| Some((r.value() - r.predicted()?) / r.sd()?))
                        .unwrap_or(f64::INFINITY)
                };
                zs.push((z("C, averaged"), z("Q, averaged")));
            }
            let rms = |f: fn(&(f64, f64)) -> f64| {
                (zs.iter().map(|z| f(z) * f(z)).sum::<f64>() / n as f64).sqrt()
            };
            let mean = |f: fn(&(f64, f64)) -> f64| zs.iter().map(f).sum::<f64>() / n as f64;
            let (c, q) = (rms(|z| z.0), rms(|z| z.1));
            let (mc, mq) = (mean(|z| z.0), mean(|z| z.1));
            assert!(
                (0.65..1.5).contains(&c) && (0.65..1.5).contains(&q) && mc.abs() < 0.5,
                "{p} kPa: rms {c} {q}, mean {mc} {mq}"
            );
        }
    }
}

#[cfg(test)]
mod picture_tests {
    use super::*;

    #[test]
    fn the_piston_stands_lower_when_squeezed_and_the_cylinder_holds_the_counted_molecules() {
        let piston = |l: &LeChatelier| {
            let mut stage = Stage::default();
            l.draw(&mut stage);
            let tag = format!("{} kPa", crate::short(l.pressure.value()));
            stage.tags.iter().find(|t| t.text == tag).map(|t| t.at[1])
        };
        let mut l = LeChatelier::new(3);
        l.advance(crate::dt!(5.));
        let low = piston(&l).unwrap_or(0.);
        l.set(&[300.]);
        l.advance(crate::dt!(5.));
        let high = piston(&l).unwrap_or(0.);
        // Squeezed: the piston (and its label) further down.
        assert!(high > low + 0.1, "{low} {high}");
        assert!((high - (l.piston() - 0.045)).abs() < 1e-6);
        let mut stage = Stage::default();
        l.draw(&mut stage);
        let c = format!("C = A–B {} µM", crate::short(l.eq.c(2)));
        assert!(stage.tags.iter().any(|t| t.text == c), "{c}");
    }
}
