//! Two glands in a row: the first lets out a hormone A that drives the second, which lets out
//! B in proportion to A; B, in the blood, shuts the first gland. Each hormone is cleared
//! molecule by molecule, a first-order reaction. Both levels settle where letting out equals
//! clearing; a weaker target gland is met by more A, and B moves less than it would alone.

use crate::chem::first_order::{Clock, FirstOrder};
use crate::math::Decays;
use crate::units::*;
use crate::{
    Anchor, Axis, Dice, Lens, Level, Model, Observable, Param, Plot, Series, Stage, Switch, Tape,
    Trace, ink, value,
};

/// Molecules a ng/L; minutes a second of the viewer's; the step, min.
const PER: f64 = 100.;
const PACE: f64 = 6.;
const STEP: f64 = 0.05;
/// The first gland's most, ng/L a minute; the level of B halving it, ng/L; the steepness.
const MOST: f64 = 2.;
const HALF: f64 = 10.;
const STEEP: i32 = 2;
/// Clearances, 1/min.
const CLEAR_A: f64 = 0.2;
const CLEAR_B: f64 = 0.05;

pub const AXIS_PARAMS: &[Param] =
    &[
        Param::new("the second gland's response to A", 0.01, 0.1, 0.05)
            .of::<PerMinute>()
            .log(),
    ];

#[derive(Clone)]
pub struct EndocrineAxis {
    pub a: FirstOrder,
    pub b: FirstOrder,
    pub gain: f64,
    pub feedback: bool,
    /// Whether B is cleared from the blood.
    pub clearing: bool,
    pub t: f64,
    /// Time-summed levels since the averaging began, and its span, min.
    pub sum: [f64; 2],
    pub span: f64,
    pub dice: Dice,
    /// The part of a tick owed to the next frame.
    pub owed: crate::Carry,
    pub trace: [Tape; 2],
}

/// Ended molecules let go of, the reaction's clock started over now and then.
fn tidy(d: &mut Decays) {
    if d.count() > 4 * d.left() + 2000 || d.time() > 5. / d.rate.per().max(1e-9) {
        d.start_over();
    }
}

impl EndocrineAxis {
    pub fn new(seed: u64) -> Self {
        let mut e = Self {
            a: FirstOrder::of(
                seed,
                0,
                CLEAR_A,
                PER,
                (crate::units::Given::of::<NanogramPerLitre>(), Clock::Minute),
            ),
            b: FirstOrder::of(
                seed ^ 0xb,
                0,
                CLEAR_B,
                PER,
                (crate::units::Given::of::<NanogramPerLitre>(), Clock::Minute),
            ),
            gain: 0.05,
            feedback: true,
            clearing: true,
            t: 0.,
            sum: [0.; 2],
            span: 0.,
            dice: Dice::new(seed ^ 0xa715),
            owed: crate::Carry::default(),
            trace: [Tape::new(600), Tape::new(600)],
        };
        e.restart();
        e
    }
    fn restart(&mut self) {
        self.t = 0.;
        self.owed = crate::Carry::default();
        self.sum = [0.; 2];
        self.span = 0.;
        self.trace.iter_mut().for_each(Tape::clear);
    }
    /// The first gland's output at a level of B, ng/L a minute.
    fn first(&self, b: f64) -> f64 {
        if self.feedback {
            MOST / (1. + (b / HALF).powi(STEEP))
        } else {
            MOST
        }
    }
    /// Where both settle, independent of the stepping: A = S(B) / kA and B = g A / kB, so B
    /// solves g S(B) / (kA kB) = B, found by halving. With B's hold on the first gland.
    pub fn law(&self) -> (f64, f64) {
        let s = |b: f64| MOST / (1. + (b / HALF).powi(STEEP));
        let f = |b: f64| self.gain * s(b) / (CLEAR_A * CLEAR_B) - b;
        let (mut lo, mut hi) = (0., 1000.);
        for _ in 0..80 {
            let m = (lo + hi) / 2.;
            if f(m) > 0. {
                lo = m;
            } else {
                hi = m;
            }
        }
        let b = (lo + hi) / 2.;
        (s(b) / CLEAR_A, b)
    }
    /// Minutes before the averaging begins.
    fn settle() -> f64 {
        5. / CLEAR_B
    }
    fn levels(&self) -> (f64, f64) {
        (self.a.conc(), self.b.conc())
    }
    fn tick(&mut self, h: crate::Dt) {
        let (a, b) = self.levels();
        let mean_a = self.first(b) * PER * h.s();
        let out_a = self.dice.poisson(mean_a);
        let out_b = self.dice.poisson(self.gain * a * PER * h.s());
        if out_a > 0 {
            self.a.sample.nuclei.add(out_a);
        }
        if out_b > 0 {
            self.b.sample.nuclei.add(out_b);
        }
        self.a.sample.advance(h);
        if self.clearing {
            self.b.sample.advance(h);
        }
        self.t += h.s();
        if self.t > Self::settle() {
            let (a, b) = self.levels();
            self.sum[0] += a * h.s();
            self.sum[1] += b * h.s();
            self.span += h.s();
        }
    }
    fn averages(&self) -> Option<(f64, f64)> {
        (self.span > 10.).then(|| (self.sum[0] / self.span, self.sum[1] / self.span))
    }
}

impl Model for EndocrineAxis {
    fn set(&mut self, values: &[f64]) {
        let g = value(values, AXIS_PARAMS, 0);
        if g != self.gain {
            self.gain = g;
            self.restart();
        }
    }
    fn switch(&mut self, index: usize, on: bool) {
        let which = match index {
            0 => &mut self.feedback,
            1 => &mut self.clearing,
            _ => return,
        };
        if *which != on {
            *which = on;
            self.restart();
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        for _ in 0..crate::kit::trials(&mut self.owed, dt, crate::rate!(PACE / STEP)) {
            self.tick(crate::dt!(STEP));
        }
        tidy(&mut self.a.sample.nuclei);
        tidy(&mut self.b.sample.nuclei);
        let (a, b) = self.levels();
        self.trace[0].push_timed([self.t, a]);
        self.trace[1].push_timed([self.t, b]);
    }
    fn observables(&self) -> Vec<Observable> {
        let (la, lb) = self.law();
        let (a, b) = self.levels();
        let mut out = match self.averages() {
            Some((ma, mb)) => vec![
                Observable::new("B in the blood, averaged", mb)
                    .of::<NanogramPerLitre>()
                    .against(lb),
                Observable::new("A in the blood, averaged", ma)
                    .of::<NanogramPerLitre>()
                    .against(la),
            ],
            None => vec![
                Observable::new("B in the blood, now", b).of::<NanogramPerLitre>(),
                Observable::new("A in the blood, now", a).of::<NanogramPerLitre>(),
            ],
        };
        out.push(
            Observable::new("first gland lets out", self.first(b))
                .of::<NanogramPerLitrePerMinute>(),
        );
        out.push(Observable::new("time", self.t).of::<Minute>());
        out
    }
    fn draw(&self, stage: &mut Stage) {
        let (a, b) = self.levels();
        // The glands.
        let first = [0.3, 0.3];
        let second = [0.3, 0.72];
        let open = (self.first(b) / MOST) as f32;
        stage.disc(
            first,
            0.09,
            ink::mix(ink::DIM, ink::VIOLET, open),
            0.8,
            0.6 * open,
        );
        stage.tag([0.3, 0.16], "first gland", ink::MUTED, Anchor::Middle);
        stage.tag(
            [0.3, 0.31],
            format!("{} ng/L a min", crate::short(self.first(b))),
            ink::INK,
            Anchor::Middle,
        );
        let drive = (self.gain * a / MOST).clamp(0., 1.) as f32;
        stage.disc(
            second,
            0.09,
            ink::mix(ink::DIM, ink::GOLD, drive.max(0.2)),
            0.8,
            0.5 * drive,
        );
        stage.tag([0.3, 0.86], "second gland", ink::MUTED, Anchor::Middle);
        stage.tag(
            [0.3, 0.73],
            format!("{} ng/L a min", crate::short(self.gain * a)),
            ink::INK,
            Anchor::Middle,
        );
        // The blood: a vessel holding both hormones, a dot each ng/L.
        stage.rect([0.6, 0.12], [1.5, 0.9], 0.04, ink::HOT, 0.08, 0.);
        stage.pile(
            [0.63, 0.16],
            [1.47, 0.5],
            (a * 10.).round() as usize,
            0.03,
            ink::VIOLET,
        );
        stage.pile(
            [0.63, 0.54],
            [1.47, 0.86],
            (b * 10.).round() as usize,
            0.03,
            ink::GOLD,
        );
        stage.tag(
            [1.05, 0.1],
            format!(
                "A {a} ng/L · B {b} ng/L, a dot each 0.1 ng/L",
                a = crate::short(a),
                b = crate::short(b)
            ),
            ink::INK,
            Anchor::Middle,
        );
        stage.arrow([0.4, 0.3], [0.6, 0.3], 0.003, ink::VIOLET, 0.8, 0.);
        stage.arrow([0.6, 0.38], [0.36, 0.64], 0.003, ink::VIOLET, 0.8, 0.);
        stage.arrow([0.4, 0.72], [0.6, 0.72], 0.003, ink::GOLD, 0.8, 0.);
        if self.feedback {
            // B's hold on the first gland: a bar where it acts.
            stage.path(
                &[[0.6, 0.6], [0.5, 0.5], [0.42, 0.38]],
                0.003,
                ink::GOLD,
                0.8,
                0.3,
            );
            stage.line([0.39, 0.41], [0.45, 0.35], 0.005, ink::GOLD, 1., 0.5);
        }
    }
    fn plot(&self) -> Plot {
        let (la, lb) = self.law();
        let [ta, tb] = [self.trace[0].to_vec(), self.trace[1].to_vec()];
        let t0 = ta.first().map_or(0., |p| p[0]);
        let t1 = self.t.max(t0 + 1.);
        Plot {
            x: Axis::new("time", t0, t1).of::<crate::units::Minute>(),
            y: Axis::fit("level", ta.iter().chain(&tb).map(|p| p[1]).chain([la, lb]))
                .of::<crate::units::NanogramPerLitre>(),
            series: vec![
                Series::measured("A", Trace::Line, ta, ink::VIOLET),
                Series::measured("B", Trace::Line, tb, ink::GOLD),
                Series::theory("A settles", Trace::Level, vec![[t0, la]]).tinted(ink::VIOLET),
                Series::theory("B settles", Trace::Level, vec![[t0, lb]]).tinted(ink::GOLD),
            ],
        }
    }
    fn poke(&mut self) {
        for f in [&mut self.a, &mut self.b] {
            f.sample.nuclei.restart(0);
        }
        self.restart();
    }
    fn spots(&self) -> Vec<Option<[f32; 2]>> {
        vec![Some([1.05, 0.33]), Some([1.05, 0.7])]
    }
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        vec![("first-order", &self.a), ("first-order", &self.b)]
    }
    /// The two glands and the vessel they let into, in three dimensions: the first glowing
    /// as strongly as it lets A out now, the second as it lets B out (each a share of the
    /// first's most), A (violet) and B (gold) in the blood as dense as their levels. `D(1)` 2
    /// glands, `D(2)`, `D(3)` their shares, `D(4)`, `D(5)` the levels over twice the glands
    /// scene's half level.
    fn solid(&self) -> Option<crate::solid::Solid> {
        use crate::solid::{Solid, View};
        let mut s = Solid::new(
            "glands",
            View {
                at: [0., 0.6, 0.],
                distance: 4.4,
                yaw: 0.2,
                pitch: 0.35,
            },
        );
        let (a, b) = self.levels();
        let (out_a, out_b) = (self.first(b), self.gain * a);
        let half = crate::bio::hormone::LEVEL_HALF;
        s.put(1, 2.);
        s.put(2, (out_a / MOST) as f32);
        s.put(3, (out_b / MOST).min(1.) as f32);
        s.put(4, (a / half * 0.5) as f32);
        s.put(5, (b / half * 0.5) as f32);
        s.label(
            [-1.3, 1.6, 0.],
            format!(
                "first gland, A {out_a} ng/L a min",
                out_a = crate::short(out_a)
            ),
            ink::VIOLET,
        );
        s.label(
            [1.1, 1.6, 0.],
            format!(
                "second gland, B {out_b} ng/L a min",
                out_b = crate::short(out_b)
            ),
            ink::GOLD,
        );
        s.label(
            [0.0, 0.7, 0.3],
            format!(
                "A {a}, B {b} ng/L",
                a = crate::short(a),
                b = crate::short(b)
            ),
            ink::INK,
        );
        s.spots = vec![Some([-0.6, 0.25, 0.]), Some([0.6, 0.25, 0.])];
        Some(s)
    }
    crate::inside!(a, b);
}

pub const ENDOCRINE_AXIS: Lens = Lens {
    scale: Some(-1),
    built_from: &["first-order"],
    params: AXIS_PARAMS,
    switches: &[
        Switch::term(
            "B's hold on the first gland",
            &["B in the blood, averaged", "A in the blood, averaged"],
        )
        .after(50.),
        Switch::part(
            "B cleared from the blood",
            "first-order",
            &["B in the blood, averaged"],
        )
        .after(50.),
    ],
    poke: Some("Empty the blood"),
    ..Lens::new(
        "endocrine-axis",
        "Two glands held by the second's hormone",
        Level::Biology,
        "3A",
        |seed| Box::new(EndocrineAxis::new(seed)),
    )
};

#[cfg(test)]
mod tests {
    use super::*;

    /// A run started again by a change owes nothing of the last run's tick: a little over half
    /// a tick before the change and half a tick after it make no tick under the new setting.
    #[test]
    fn a_run_started_again_owes_no_part_of_a_tick() {
        let mut m = EndocrineAxis::new(3);
        let half = 0.5 * STEP / PACE;
        m.step(crate::Dt::new(1.2 * half).unwrap());
        m.switch(0, false);
        m.step(crate::Dt::new(half).unwrap());
        assert_eq!(m.t, 0.);
    }

    /// A second of a screen of any frame rate runs the model its pace's worth, to a tick.
    #[test]
    fn a_fast_screen_runs_the_model_as_far_as_a_slow_one() {
        let mut m = EndocrineAxis::new(3);
        for _ in 0..300 {
            m.step(crate::dt!(1. / 300.));
        }
        assert!((m.t - PACE).abs() <= STEP + 1e-9, "{}", m.t);
    }

    #[test]
    fn each_gland_glows_with_what_it_lets_out_and_the_blood_holds_both() {
        let mut e = EndocrineAxis::new(3);
        for _ in 0..20 {
            e.step(crate::dt!(0.1));
            let s = e.solid().unwrap();
            let (a, b) = e.levels();
            let d = |i: usize| f64::from(s.data.get(i).copied().unwrap_or(f32::NAN));
            assert!((d(2) - e.first(b) / MOST).abs() < 1e-6);
            assert!((d(4) - a / crate::bio::hormone::LEVEL_HALF * 0.5).abs() < 1e-6);
            assert!((d(5) - b / crate::bio::hormone::LEVEL_HALF * 0.5).abs() < 1e-6);
        }
    }

    fn settled(gain: f64, feedback: bool) -> (f64, f64, (f64, f64)) {
        let mut e = EndocrineAxis::new(12);
        e.set(&[gain]);
        e.feedback = feedback;
        for _ in 0..600 {
            e.step(crate::dt!(0.1));
        }
        let (a, b) = e.averages().unwrap_or((0., 0.));
        (a, b, e.law())
    }

    #[test]
    fn both_levels_settle_where_letting_out_meets_clearing_and_the_loop_holds_b() {
        let (a, b, (la, lb)) = settled(0.05, true);
        // Independently of the steps: B solves g S(B) / (kA kB) = B; here near 6.8 ng/L.
        assert!((lb - 6.82).abs() < 0.05, "{lb}");
        assert!((a / la - 1.).abs() < 0.05, "A {a} {la}");
        assert!((b / lb - 1.).abs() < 0.05, "B {b} {lb}");
        // A weaker second gland: A rises to meet it, and B falls by far less than the gain.
        let (a2, b2, (la2, lb2)) = settled(0.025, true);
        assert!((a2 / la2 - 1.).abs() < 0.05, "A {a2} {la2}");
        assert!((b2 / lb2 - 1.).abs() < 0.05, "B {b2} {lb2}");
        assert!(a2 > 1.15 * a, "{a2} {a}");
        // Alone, B would halve with the gain; held by the loop it falls less.
        assert!(b2 > 0.55 * b, "{b2} {b}");
    }
}
