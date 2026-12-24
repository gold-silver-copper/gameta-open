//! A pathway of two enzymes, S to X to P, with the cell using P at a steady demand: the end
//! product P binds the first enzyme where its substrate goes. The pathway comes to make P
//! exactly as fast as it is used, and the levels of X and P settle where the two enzymes'
//! hyperbolas give that rate: no more of P is made than is used.

use crate::bio::{enzyme::Enzyme, enzyme::KI_OFF, enzyme::KI_ON, inhibition::Inhibited};
use crate::chem::first_order::PER_MICROMOLAR;
use crate::units::*;
use crate::{
    Anchor, Axis, Inside, Lens, Level, Model, Observable, Param, Plot, Series, Stage, Switch, Tape,
    Trace, ink,
};

/// Model seconds a second of the viewer's.
const PACE: f64 = 30.;
/// Both enzymes' turnover, 1/s.
const KCAT: f64 = 30.;
/// The running means' time, model seconds.
const MEAN: f64 = 30.;

pub const PATH_PARAMS: &[Param] = &[
    Param::new("[S], held", 20., 100., 50.).of::<Micromolar>(),
    Param::new("the cell's use of P", 0.2, 1.4, 0.8).of::<MicromolarPerSecond>(),
];

#[derive(Clone)]
pub struct Pathway {
    /// The first enzyme, with the end product as its inhibitor.
    pub first: Inhibited,
    /// The second enzyme, fed by the first.
    pub second: Enzyme,
    pub s: f64,
    pub demand: f64,
    /// The intermediate and the end product, µM.
    pub x: f64,
    pub p: f64,
    pub feedback: bool,
    pub t: f64,
    /// Running means of [X], [P] and the first enzyme's rate, from the first measurement.
    pub mean: [crate::kit::Running; 3],
    pub trace: Tape,
}

impl Pathway {
    pub fn new(seed: u64) -> Self {
        let mut first = Inhibited {
            enzyme: Enzyme::new(seed),
        };
        first.enzyme.set(&[50., KCAT]);
        let mut second = Enzyme::new(seed ^ 0x5eed);
        second.set(&[1., KCAT]);
        second.s = 0.;
        Self {
            first,
            second,
            s: 50.,
            demand: 0.8,
            x: 0.,
            p: 0.,
            feedback: true,
            t: 0.,
            mean: Default::default(),
            trace: Tape::new(600),
        }
    }
    fn restart(&mut self) {
        self.t = 0.;
        self.trace.clear();
        self.mean = Default::default();
    }
    /// When the levels have come to where they settle, from the start or the last setting: near
    /// there X and P move as dX/dt = v₁(P) − v₂(X), dP/dt = v₂(X) − D, so with
    /// a = ∂v₂/∂X = Vmax₂·Km₂/(Km₂ + X)² and b = −∂v₁/∂P (P raising the first enzyme's Km by
    /// 1 + P/Ki) they come back as λ² + aλ + ab = 0: at a/2 when they ring (a < 4b), at
    /// (a − √(a² − 4ab))/2 when they do not; without the feedback X alone, at a. Four of those
    /// times (within e⁻⁴, 2 %, of where they began apart). None where the enzymes cannot keep
    /// up (nothing settles).
    pub fn settled_by(&self) -> Option<f64> {
        let (Some(x), Some(p)) = self.settles() else {
            return None;
        };
        let (k2, v2) = (self.second.km(), self.second.vmax());
        let (k1, v1) = (self.first.enzyme.km(), self.first.enzyme.vmax());
        let ki = KI_OFF / KI_ON;
        let a = v2 * k2 / (k2 + x).powi(2);
        let b = v1 * self.s * k1 / ki / (k1 * (1. + p / ki) + self.s).powi(2);
        let rate = if !self.feedback {
            a
        } else if a < 4. * b {
            a / 2.
        } else {
            (a - (a * a - 4. * a * b).sqrt()) / 2.
        };
        (rate > 0.).then_some(4. / rate)
    }
    /// Where the levels settle, from the two hyperbolas alone: the second enzyme runs at
    /// the demand at [X] = Km D / (Vmax − D); the first, held back by P, at
    /// [P] = Ki ((Vmax [S] / D − [S]) / Km − 1). None where the enzymes cannot keep up.
    pub fn settles(&self) -> (Option<f64>, Option<f64>) {
        let d = self.demand;
        let (k2, v2) = (self.second.km(), self.second.vmax());
        let (k1, v1) = (self.first.enzyme.km(), self.first.enzyme.vmax());
        let ki = KI_OFF / KI_ON;
        let x = (d < v2).then_some(k2 * d / (v2 - d));
        let p = ki * ((v1 * self.s / d - self.s) / k1 - 1.);
        (x, (p > 0.).then_some(p))
    }
    fn chunk(&mut self, h: crate::Dt) {
        self.first.enzyme.s = self.s;
        self.first.enzyme.i = if self.feedback { self.p } else { 0. };
        self.second.s = self.x;
        let (a, b) = (self.first.enzyme.made, self.second.made);
        self.first.step(h);
        self.second.step(h);
        let made1 = self.first.enzyme.made.saturating_sub(a) as f64 / PER_MICROMOLAR;
        let made2 = self.second.made.saturating_sub(b) as f64 / PER_MICROMOLAR;
        self.x = (self.x + made1 - made2).max(0.);
        self.p = (self.p + made2 - self.demand * h.s()).max(0.);
        self.t += h.s();
        // The means are taken once the levels have settled (not over the climb to them).
        if self.settled_by().is_some_and(|by| self.t >= by) {
            for (m, v) in self.mean.iter_mut().zip([self.x, self.p, made1 / h.s()]) {
                m.add(v, h, crate::step!(MEAN));
            }
        }
    }
}

impl Model for Pathway {
    fn set(&mut self, values: &[f64]) {
        let [s, d] = crate::kit::read(values, PATH_PARAMS);
        if s != self.s || d != self.demand {
            self.s = s;
            self.demand = d;
            self.restart();
        }
    }
    fn switch(&mut self, index: usize, on: bool) {
        if index == 0 && on != self.feedback {
            self.feedback = on;
            self.restart();
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        let mut left = dt.at_most(0.1) * PACE;
        while left.s() > 1e-12 {
            let h = left.at_most(0.05);
            left -= h;
            self.chunk(h);
        }
        self.trace.push_timed([self.t, self.p]);
    }
    fn observables(&self) -> Vec<Observable> {
        let (x, p) = self.settles();
        let [mx, mp, mr] = self.mean.map(|m| m.value);
        let mut xo = Observable::new("[X], between the enzymes", mx).of::<Micromolar>();
        if let Some(x) = x {
            xo = xo.against(x);
        }
        let mut po = Observable::new("[P], the end product", mp).of::<Micromolar>();
        if let Some(p) = p {
            po = po.against(p);
        }
        // Not yet settled and run a tenth of an averaging time since: the means hold no
        // measurement of where the levels settle yet. Where nothing settles, at once.
        let from = self.settled_by().map_or(0., |by| by + MEAN / 10.);
        let settled = |o: Observable| o.waiting_if(self.t < from);
        vec![
            settled(po),
            settled(xo),
            settled(
                Observable::new("first enzyme's rate", mr)
                    .of::<MicromolarPerSecond>()
                    .against(self.demand),
            ),
            Observable::new("time", self.t).of::<Second>(),
        ]
    }
    fn draw(&self, stage: &mut Stage) {
        let y = 0.55;
        // Pools as piles of dots, a dot a micromolar; the enzymes as rings of places.
        let pool = |stage: &mut Stage, x0: f32, c: f64, color, name: &str| {
            stage.rect(
                [x0, y - 0.2],
                [x0 + 0.22, y + 0.2],
                0.02,
                ink::WALL,
                0.5,
                0.,
            );
            stage.pile(
                [x0 + 0.01, y - 0.19],
                [x0 + 0.21, y + 0.19],
                c.round().max(0.) as usize,
                0.02,
                color,
            );
            stage.tag(
                [x0 + 0.11, y + 0.26],
                format!("{name} {c} µM", c = crate::short(c)),
                color,
                Anchor::Middle,
            );
        };
        let ring = |stage: &mut Stage, cx: f32, e: &Enzyme, name: &str| {
            let m = &e.eq.m;
            let (free, bound, blocked) = (
                m.count(0) as usize,
                m.count(2) as usize,
                m.count(5) as usize,
            );
            let n = (free + bound + blocked).max(1);
            for j in 0..n {
                let a = std::f32::consts::TAU * j as f32 / n as f32;
                let r = if j % 2 == 0 { 0.09 } else { 0.065 };
                let c = if j < bound {
                    ink::GOLD
                } else if j < bound + blocked {
                    ink::PINK
                } else {
                    ink::WARM
                };
                stage.disc([cx + r * a.cos(), y + r * a.sin()], 0.008, c, 1., 0.5);
            }
            stage.tag(
                [cx, y + 0.13],
                format!("{name}: {bound} busy, {blocked} held by P"),
                ink::MUTED,
                Anchor::Middle,
            );
        };
        pool(stage, 0.02, self.s, ink::COOL, "S");
        stage.arrow([0.25, y], [0.31, y], 0.003, ink::DIM, 1., 0.);
        ring(stage, 0.42, &self.first.enzyme, "first");
        stage.arrow([0.53, y], [0.58, y], 0.003, ink::DIM, 1., 0.);
        pool(stage, 0.59, self.x, ink::VIOLET, "X");
        stage.arrow([0.82, y], [0.87, y], 0.003, ink::DIM, 1., 0.);
        ring(stage, 0.98, &self.second, "second");
        stage.arrow([1.09, y], [1.14, y], 0.003, ink::DIM, 1., 0.);
        pool(stage, 1.15, self.p, ink::PINK, "P");
        stage.arrow([1.38, y], [1.5, y], 0.003, ink::DIM, 1., 0.);
        stage.tag(
            [1.44, y - 0.04],
            format!("used {} µM/s", crate::short(self.demand)),
            ink::MUTED,
            Anchor::Middle,
        );
        if self.feedback {
            // P reaching back to the first enzyme's site.
            let arc: Vec<[f32; 2]> = (0..=24)
                .map(|k| {
                    let f = k as f32 / 24.;
                    [
                        1.26 - 0.84 * f,
                        y - 0.22 - 0.16 * (std::f32::consts::PI * f).sin(),
                    ]
                })
                .collect();
            stage.path(&arc, 0.003, ink::PINK, 0.8, 0.3);
            stage.disc([0.42, y - 0.21], 0.01, ink::PINK, 1., 0.6);
        }
    }
    fn plot(&self) -> Plot {
        let (_, p) = self.settles();
        let pts = self.trace.to_vec();
        let t0 = pts.first().map_or(0., |q| q[0]);
        let t1 = self.t.max(t0 + 1.);
        let mut series = vec![Series::measured("[P]", Trace::Line, pts.clone(), ink::PINK)];
        if let Some(p) = p {
            series.push(Series::theory(
                "where it settles",
                Trace::Level,
                vec![[t0, p]],
            ));
        }
        Plot {
            x: Axis::new("time", t0, t1).of::<crate::units::Second>(),
            y: Axis::fit("[P]", pts.iter().map(|q| q[1]).chain(p.map(|p| p * 1.2)))
                .of::<crate::units::Micromolar>(),
            series,
        }
    }
    fn poke(&mut self) {
        self.x = 0.;
        self.p = 0.;
        self.mean = Default::default();
        self.restart();
    }
    fn spots(&self) -> Vec<Option<[f32; 2]>> {
        vec![Some([0.42, 0.55]), Some([0.98, 0.55])]
    }
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        vec![("inhibition", &self.first), ("enzyme", &self.second)]
    }
    crate::inside!(first, second);
    /// Both enzymes' crowds as the enzyme lens draws them: the first's free, holding S or
    /// held by P in the same site, the second's free or holding X, as many of each as their
    /// models count; S, X and P mixed above as dense as their µM. `D(0)`, `D(1)` the two
    /// crowds, `D(2..5)` [S], [X], [P] over 100 µM, `D(16 + k)` the first's states,
    /// `D(80 + k)` the second's.
    fn solid(&self) -> Option<crate::solid::Solid> {
        use crate::solid::scattered;
        use crate::solid::{Solid, View};
        let mut s = Solid::new(
            "pathway",
            View {
                at: [0., 0.15, 0.],
                distance: 5.4,
                yaw: 0.,
                pitch: 0.85,
            },
        );
        let m1 = &self.first.enzyme.eq.m;
        let (bound, held) = (m1.count(2) as usize, m1.count(5) as usize);
        let n1 = m1.count(0) as usize + bound + held;
        let m2 = &self.second.eq.m;
        let busy = m2.count(2) as usize;
        let n2 = m2.count(0) as usize + busy;
        s.put(0, n1 as f32);
        s.put(1, n2 as f32);
        for (i, c) in [self.s, self.x, self.p].into_iter().enumerate() {
            s.put(2 + i, (c / 100.).clamp(0., 1.) as f32);
        }
        for k in 0..n1 {
            let state = if k < bound {
                1.
            } else if k < bound + held {
                2.
            } else {
                0.
            };
            s.put(16 + scattered(k, n1), state);
        }
        s.put_scattered(80, n2, &[(1., busy)]);
        s.label([-1.75, 0., 1.15], "first enzyme", ink::INK);
        s.label([1.75, 0., 1.15], "second enzyme", ink::INK);
        s.key(&[
            (
                format!(
                    "S {} µM, X {} µM, P {} µM",
                    crate::short(self.s),
                    crate::short(self.x),
                    crate::short(self.p)
                ),
                ink::INK,
            ),
            (
                format!("first: {bound} holding S, {held} held by P; second: {busy} holding X"),
                ink::MUTED,
            ),
        ]);
        s.spots = vec![Some([-1.75, 0., 0.]), Some([1.75, 0., 0.])];
        Some(s)
    }
}

pub const FEEDBACK_INHIBITION: Lens = Lens {
    scale: Some(-8),
    built_from: &["inhibition", "enzyme"],
    formula: Some("enzyme-inhibition"),
    params: PATH_PARAMS,
    switches: &[Switch::part(
        "P binding the first enzyme",
        "inhibition",
        &["[P], the end product", "first enzyme's rate"],
    )
    .after(30.)],
    inside: &[Inside::new("enzyme", 0, &["[X], between the enzymes"]).after(30.)],
    poke: Some("Empty X and P"),
    ..Lens::new(
        "feedback-inhibition",
        "A pathway held back by its end product",
        Level::Biology,
        "1D",
        |seed| Box::new(Pathway::new(seed)),
    )
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_enzyme_holds_what_its_model_counts() {
        let mut w = Pathway::new(3);
        for _ in 0..200 {
            w.step(crate::dt!(0.05));
            let s = w.solid().unwrap();
            let d = |i: usize| s.data.get(i).copied().unwrap_or(f32::NAN);
            let m1 = &w.first.enzyme.eq.m;
            let n1 = (m1.count(0) + m1.count(2) + m1.count(5)) as usize;
            let of =
                |from: usize, n: usize, v: f32| (from..from + n).filter(|i| d(*i) == v).count();
            assert_eq!(of(16, n1, 1.) as u64, m1.count(2));
            assert_eq!(of(16, n1, 2.) as u64, m1.count(5));
            let m2 = &w.second.eq.m;
            let n2 = (m2.count(0) + m2.count(2)) as usize;
            assert_eq!(of(80, n2, 1.) as u64, m2.count(2));
            assert!(n1 <= 64 && n2 <= 64);
            assert_eq!(d(4), (w.p / 100.).clamp(0., 1.) as f32);
        }
    }

    #[test]
    fn the_pathway_makes_what_is_used_and_settles_where_the_hyperbolas_say() {
        let mut w = Pathway::new(5);
        for _ in 0..3000 {
            w.chunk(crate::dt!(0.1));
        }
        // Mean levels over the last stretch, against the closed forms of the steady state.
        let (mut x, mut p, mut v) = (0., 0., 0.);
        let before = w.first.enzyme.made;
        for _ in 0..2000 {
            w.chunk(crate::dt!(0.1));
            x += w.x / 2000.;
            p += w.p / 2000.;
        }
        v += (w.first.enzyme.made - before) as f64 / PER_MICROMOLAR / 200.;
        let (Some(xl), Some(pl)) = w.settles() else {
            panic!("no steady state");
        };
        eprintln!(
            "v {v} x {x} {xl} p {p} {pl} now {} kf {}",
            w.p,
            w.first.enzyme.eq.kf()
        );
        assert!((v / 0.8 - 1.).abs() < 0.05, "rate {v}");
        assert!((x / xl - 1.).abs() < 0.1, "[X] {x} {xl}");
        assert!((p / pl - 1.).abs() < 0.1, "[P] {p} {pl}");
        // Without the end product's hold, P runs up past where it settled.
        w.feedback = false;
        for _ in 0..600 {
            w.chunk(crate::dt!(0.1));
        }
        assert!(w.p > 2. * pl, "{} {pl}", w.p);
    }
}
