use crate::Switch;
use crate::chem::vapour::Raoult;
use crate::kit;
use crate::units::*;
use crate::{
    Anchor, Axis, Lens, Model, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Trace,
    ink,
};

/// Two liquids mixed: the vapour above is richer in the one that leaves more readily.
#[derive(Clone)]
pub struct Distillation {
    /// Each liquid's vapour, as the vapour lens counts it with the other sharing the surface.
    pub a: Raoult,
    pub b: Raoult,
    pub share: Q<Pure>,
    pub pure: (Q<Kilopascal>, Q<Kilopascal>),
    pub readier: bool,
    tried: Vec<[f64; 2]>,
}

const SHARE: Slider<Pure> = Slider::new(
    0,
    Range::new("A's share of the liquid", 0.05, 0.95, 0.4).sym("X_A"),
);
const PURE_A: Slider<Kilopascal> =
    Slider::new(1, Range::new("pure A's vapour pressure", 1., 10., 8.));
const PURE_B: Slider<Kilopascal> =
    Slider::new(2, Range::new("pure B's vapour pressure", 1., 10., 2.));
pub const DIST_PARAMS: &[Param] = &[SHARE.param, PURE_A.param, PURE_B.param];
/// The spread A's share of the vapour is judged within.
const WITHIN: Q<Pure> = Q::new(0.02);
const ONE: Q<Pure> = Q::new(1.);
const SECOND: Q<Second> = Q::new(1.);

impl Distillation {
    pub fn new(seed: u64) -> Self {
        let mut d = Self {
            a: Raoult::new(seed),
            b: Raoult::new(seed + 1),
            share: SHARE.start(),
            pure: (PURE_A.start(), PURE_B.start()),
            readier: true,
            tried: Vec::new(),
        };
        d.tune();
        d
    }
    pub fn pures(&self) -> (Q<Kilopascal>, Q<Kilopascal>) {
        if self.readier {
            self.pure
        } else {
            (self.pure.1, self.pure.1)
        }
    }
    pub fn tune(&mut self) {
        let (pa, pb) = self.pures();
        self.a.hold(ONE - self.share, pa);
        self.b.hold(self.share, pb);
    }
    /// The law: A's share of the vapour, x P*ₐ / (x P*ₐ + (1 − x) P*ᵦ).
    pub fn law_at(&self, share: f64) -> f64 {
        let (pa, pb) = (self.pure.0.value(), self.pure.1.value());
        share * pa / (share * pa + (1. - share) * pb)
    }
    /// A's share of the vapour, from the two vapours measured.
    pub fn vapour(&self) -> f64 {
        let (a, b) = (self.a.measured().value(), self.b.measured().value());
        a / (a + b).max(1e-9)
    }
    /// The vapour's colour: gold for A, blue for B, mixed in the vapour's shares.
    pub fn vapour_ink(&self) -> crate::Rgb {
        ink::mix(ink::COOL, ink::GOLD, self.vapour() as f32)
    }
    pub fn advance(&mut self, dt: Q<Second>) {
        self.a.advance(dt);
        self.b.advance(dt);
        if self.a.read() && self.b.read() {
            let p = [self.share.value(), self.vapour()];
            crate::kit::keep(&mut self.tried, p, 0.03);
        }
    }
}

impl Model for Distillation {
    fn set(&mut self, values: &[f64]) {
        let (share, a, b) = (SHARE.read(values), PURE_A.read(values), PURE_B.read(values));
        if (a, b) != self.pure {
            self.tried.clear();
        }
        if share != self.share || (a, b) != self.pure {
            self.share = share;
            self.pure = (a, b);
            self.tune();
        }
    }
    fn switch(&mut self, index: usize, on: bool) {
        if index == 0 && on != self.readier {
            self.readier = on;
            self.tried.clear();
            self.tune();
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        self.advance(SECOND * (dt.at_most(0.1).s() * 2.));
    }
    fn observables(&self) -> Vec<Observable> {
        let share = Row::new("A's share of the vapour", ONE * self.vapour());
        vec![
            if self.a.read() && self.b.read() {
                share
                    .against(ONE * self.law_at(self.share.value()))
                    .spread(WITHIN)
                    .row()
            } else {
                share.row()
            },
            Row::new("A's share of the liquid", self.share).row(),
            Row::new("A's vapour", self.a.measured()).row(),
            Row::new("B's vapour", self.b.measured()).row(),
        ]
    }
    /// A still: the boiling flask on its heater, its liquid A (gold) and B (blue) in their
    /// shares, the molecules of each in the vapour above as counted; the vapour rises to
    /// the still head and runs down the condenser into the receiver, which collects a liquid
    /// as rich in A as the vapour the model measures.
    fn draw(&self, stage: &mut Stage) {
        use super::bench::{Flask, Glyph, Shape, bench, stand, tube};
        use crate::kit::{pen, spread};
        bench(stage, 0.04, 1.56, 0.92);
        // The heater.
        stage.rect([0.14, 0.86], [0.5, 0.92], 0.01, ink::WALL, 1., 0.);
        stage.rect([0.18, 0.855], [0.46, 0.865], 0.004, ink::HOT, 0.8, 0.6);
        let mut f = Flask::new(Shape::Round, [0.32, 0.85], 0.4, 0.42);
        f.level = 0.42;
        let share = self.share.value();
        f.tint = ink::mix(ink::GOLD, ink::COOL, 1. - share as f32);
        f.strength = 0.2;
        stand(stage, 0.06, 0.92, 0.1, [0.32 - f.neck() - 0.02, 0.38]);
        f.draw_liquid(stage);
        for i in 0..200 {
            let at = f.place(spread(i), 0.016);
            let a = f64::from(spread(i * 7 + 3)[0]) < share;
            Glyph::Ball(if a { ink::GOLD } else { ink::COOL }).draw(stage, at, 0.007, 0.);
        }
        let mut above = f;
        above.level = 1.;
        let (top, surface) = (f.shoulder() + 0.02, f.surface() - 0.02);
        let crowds = [(&self.a, ink::GOLD, 0usize), (&self.b, ink::COOL, 1usize)];
        for (crowd, c, k) in crowds {
            for i in 0..(crowd.molecules.e.count(1) as usize).min(300) {
                let [u, v] = spread(i * 2 + k);
                let y = top + (surface - top) * v;
                let at = above.place(
                    [u, (y - above.surface()) / (above.foot[1] - above.surface())],
                    0.015,
                );
                Glyph::Ion(c).draw(stage, at, 0.014, 0.);
            }
        }
        f.draw_glass(stage);
        // The still head, the condenser with its water jacket, the receiver.
        let head = [0.32, f.mouth() - 0.1];
        tube(
            stage,
            &[[0.32, f.mouth()], head, [0.5, head[1]], [1.18, 0.5]],
            0.014,
            self.vapour_ink(),
            0.25,
        );
        // The jacket round the condenser, cold water in at the low end, out at the high.
        let (j0, j1) = ([0.62, head[1] + 0.045], [1.06, 0.45]);
        stage.line(j0, j1, 0.03, ink::COOL, 0.18, 0.);
        crate::kit::glow_path(stage, &[j0, j1], pen::HAIR, ink::COOL, 0.4);
        stage.tag([0.84, 0.17], "condenser", ink::MUTED, Anchor::Middle);
        let mut r = Flask::new(Shape::Conical, [1.24, 0.92], 0.28, 0.22);
        r.level = 0.55;
        r.tint = self.vapour_ink();
        r.strength = 0.6;
        r.draw_liquid(stage);
        for i in 0..40 {
            let at = r.place(spread(i), 0.014);
            let a = f64::from(spread(i * 7 + 3)[0]) < self.vapour();
            Glyph::Ball(if a { ink::GOLD } else { ink::COOL }).draw(stage, at, 0.007, 0.);
        }
        r.draw_glass(stage);
        kit::legend(
            stage,
            [0.62, 0.62],
            &[
                (
                    format!("A's share of the liquid {} %", crate::short(share * 100.)),
                    ink::GOLD,
                ),
                (
                    format!("of the vapour {} %", crate::short(self.vapour() * 100.)),
                    ink::GOLD,
                ),
                (
                    format!("A's vapour {} kPa", crate::short(self.a.measured().value())),
                    ink::GOLD,
                ),
                (
                    format!("B's vapour {} kPa", crate::short(self.b.measured().value())),
                    ink::COOL,
                ),
            ],
        );
        stage.tag([1.08, 0.86], "receiver", ink::MUTED, Anchor::End);
    }
    fn plot(&self) -> Plot {
        let mut pts = self.tried.clone();
        if self.a.read() && self.b.read() {
            pts.push([self.share.value(), self.vapour()]);
        }
        Plot {
            x: Axis::new("A's share of the liquid", 0., 1.),
            y: Axis::new("A's share of the vapour", 0., 1.05),
            series: vec![
                Series::measured("measured", Trace::Dots, pts, ink::GOLD),
                Series::law("the law", 0., 1., 80, |x| self.law_at(x)),
                Series::theory("no richer", Trace::Line, vec![[0., 0.], [1., 1.]]).tinted(ink::DIM),
            ],
        }
    }
    fn spots(&self) -> Vec<Option<[f32; 2]>> {
        vec![Some([0.26, 0.6]), Some([0.38, 0.6])]
    }
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        vec![("vapour", &self.a), ("vapour", &self.b)]
    }
    crate::inside!(a, b);
}

pub const DISTILLATION: Lens = Lens {
    scale: Some(-9),
    formula: Some("raoult"),
    params: DIST_PARAMS,
    switches: &[Switch::term(
        "A leaving more readily",
        &["A's share of the vapour"],
    )],
    inside: &[crate::Inside::new(
        "vapour",
        0,
        &["A's share of the vapour"],
    )],
    ..super::spine::lens_of("distillation", "5C", |seed| {
        Box::new(Distillation::new(seed))
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_vapour_is_richer_in_the_readier_liquid() {
        let mut d = Distillation::new(8);
        d.advance(Q::new(300.));
        let (got, law) = (d.vapour(), d.law_at(0.4));
        assert!((law - 0.4 * 8. / (0.4 * 8. + 0.6 * 2.)).abs() < 1e-9);
        assert!((got - law).abs() < 0.04 && got > 0.6, "{got} {law}");
        let mut same = Distillation::new(8);
        same.switch(0, false);
        same.advance(Q::new(300.));
        assert!((same.vapour() - 0.4).abs() < 0.05, "{}", same.vapour());
    }
}

#[cfg(test)]
mod picture_tests {
    use super::*;

    #[test]
    fn the_receiver_is_as_rich_in_a_as_the_vapour_measured() {
        let mut d = Distillation::new(5);
        d.advance(Q::new(10.));
        let want = ink::mix(ink::COOL, ink::GOLD, d.vapour() as f32);
        assert_eq!(d.vapour_ink(), want);
        let mut stage = Stage::default();
        d.draw(&mut stage);
        let v = format!("of the vapour {} %", crate::short(d.vapour() * 100.));
        assert!(stage.tags.iter().any(|t| t.text == v));
    }
}
