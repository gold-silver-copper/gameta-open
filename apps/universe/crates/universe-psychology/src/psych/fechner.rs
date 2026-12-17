use super::weber::{STANDARDS, Weber};
use crate::Switch;
use crate::kit;
use crate::{Anchor, Axis, Lens, Model, Observable, Param, Plot, Series, Stage, Trace, ink};

/// How strong a weight feels, counted in steps just noticed: the weights' sense beneath
/// (its differences noticed at each standard, measured), each step from 100 g on the
/// difference noticed there. Fechner: if the step grows with the weight, the steps grow as
/// the logarithm.
#[derive(Clone)]
pub struct Fechner {
    pub sense: Weber,
}

pub const FECHNER_PARAMS: &[Param] =
    &[Param::new("noise of the sense", 0.04, 0.3, 0.1).word("share of the weight")];
/// Where the counting starts and ends, g.
pub const FROM: f64 = 100.;
pub const TO: f64 = 1000.;

impl Fechner {
    pub fn new(seed: u64) -> Self {
        let mut sense = Weber::new(seed);
        for _ in 0..40_000 {
            sense.trial();
        }
        Self { sense }
    }
    /// The differences noticed at the standards, measured: (standard, difference, its chance
    /// spread), g.
    pub fn points(&self) -> Vec<[f64; 3]> {
        STANDARDS
            .iter()
            .enumerate()
            .filter_map(|(i, s)| self.sense.noticed_fit(i).map(|(d, sd)| [*s, d, sd]))
            .collect()
    }
    /// The difference noticed at a weight, g: a straight line through the measured ones.
    pub fn noticed_at(&self, w: f64) -> Option<f64> {
        line_at(&self.points(), w)
    }
    /// The steps from 100 g, each the difference noticed where it starts: (weight, steps).
    pub fn ladder(&self) -> Vec<[f64; 2]> {
        ladder(&self.points())
    }
    /// Steps measured to reach a weight (interpolated on the ladder).
    pub fn steps_to(&self, target: f64) -> Option<f64> {
        steps_to(&ladder(&self.points()), target)
    }
    /// The chance spread of the steps to a weight: each standard's noticed difference moved
    /// by its own spread (they are counted apart, so their effects add as squares).
    pub fn steps_spread(&self, target: f64) -> Option<f64> {
        let pts = self.points();
        let base = steps_to(&ladder(&pts), target)?;
        let mut var = 0.;
        for i in 0..pts.len() {
            let mut moved = pts.clone();
            if let Some(p) = moved.get_mut(i) {
                p[1] += p[2];
            }
            var += (steps_to(&ladder(&moved), target)? - base).powi(2);
        }
        Some(var.sqrt())
    }
    /// Fechner's law: ln(I / I₀) / ln(1 + k), k the sense's noticed difference over the weight.
    pub fn law(&self, w: f64) -> f64 {
        let k = self.sense.law(500.) / 500.;
        (w / FROM).ln() / (1. + k).ln()
    }
}

/// A straight line through (standard, difference) points, read at a weight, g.
fn line_at(pts: &[[f64; 3]], w: f64) -> Option<f64> {
    if pts.len() < 3 {
        return None;
    }
    let n = pts.len() as f64;
    let (sx, sy) = pts.iter().fold((0., 0.), |(a, b), p| (a + p[0], b + p[1]));
    let (mx, my) = (sx / n, sy / n);
    let (sxy, sxx) = pts.iter().fold((0., 0.), |(a, b), p| {
        (a + (p[0] - mx) * (p[1] - my), b + (p[0] - mx).powi(2))
    });
    let slope = sxy / sxx.max(1e-12);
    Some((my + slope * (w - mx)).max(0.5))
}

/// The steps from 100 g on the line through the points: (weight, steps).
fn ladder(pts: &[[f64; 3]]) -> Vec<[f64; 2]> {
    let mut out = vec![[FROM, 0.]];
    let mut w = FROM;
    let mut k = 0.;
    while w < TO && k < 400. {
        let Some(d) = line_at(pts, w) else { break };
        w += d;
        k += 1.;
        out.push([w, k]);
    }
    out
}

/// Steps to reach a weight, interpolated on a ladder.
fn steps_to(l: &[[f64; 2]], target: f64) -> Option<f64> {
    l.windows(2).find_map(|p| match p {
        [a, b] if a[0] <= target && target <= b[0] => {
            Some(a[1] + (target - a[0]) / (b[0] - a[0]).max(1e-9))
        }
        _ => None,
    })
}

impl Model for Fechner {
    fn set(&mut self, values: &[f64]) {
        self.sense.set(values);
    }
    fn switch(&mut self, index: usize, on: bool) {
        self.sense.switch(index, on);
    }
    fn step(&mut self, dt: crate::Dt) {
        self.sense.step(dt);
    }
    fn observables(&self) -> Vec<Observable> {
        let mut out = Vec::new();
        if let Some(s) = self.steps_to(TO) {
            let sd = self.steps_spread(TO).unwrap_or(0.);
            out.push(
                Observable::new("steps from 100 g to 1000 g", s)
                    .against(self.law(TO))
                    .spread(sd),
            );
        }
        if let Some(s) = self.steps_to(200.) {
            let sd = self.steps_spread(200.).unwrap_or(0.);
            out.push(
                Observable::new("steps from 100 g to 200 g", s)
                    .against(self.law(200.))
                    .spread(sd),
            );
        }
        out.push(Observable::new(
            "trials of the sense",
            self.sense.trials as f64,
        ));
        out
    }
    fn draw(&self, stage: &mut Stage) {
        // A staircase: one tread a step just noticed, as wide as the grams it takes; on each
        // tread its weight, a block as large as it is heavy.
        let l = self.ladder();
        let top = l.last().map_or(1., |p| p[1]).max(1.);
        let right = l.last().map_or(TO, |p| p[0]).max(TO);
        let f = kit::Frame::in_box([0.1, 0.18], [1.5, 0.88], (FROM, right), (0., top));
        for (a, b) in l.iter().zip(l.iter().skip(1)) {
            let c = ink::mix(ink::PINK, ink::GOLD, (a[0] / right) as f32);
            // The tread from a's corner to the step up to b.
            let [p, q, r] = [f.at(*a), f.at([b[0], a[1]]), f.at(*b)];
            stage.line(p, q, 0.004, c, 0.9, 0.4);
            stage.line(q, r, 0.002, c, 0.6, 0.);
            kit::Weight::new([(p[0] + q[0]) / 2., p[1] - 0.003], a[0], 0.0042).draw(stage);
        }
        stage.tag([0.1, 0.93], "100 g", ink::MUTED, Anchor::Start);
        stage.tag(
            [1.5, 0.93],
            format!("{} g", crate::short(right)),
            ink::MUTED,
            Anchor::End,
        );
        stage.tag(
            [0.1, 0.1],
            format!("{} steps, each just noticed", l.len().saturating_sub(1)),
            ink::INK,
            Anchor::Start,
        );
    }
    fn plot(&self) -> Plot {
        Plot {
            x: Axis::new("weight", 0., TO * 1.05).of::<crate::units::Gram>(),
            y: Axis::new("steps just noticed, from 100 g", 0., self.law(TO) * 1.6),
            series: vec![
                Series::measured("counted", Trace::Line, self.ladder(), ink::PINK),
                Series::law("the law", FROM, TO, 80, |w| self.law(w)),
            ],
        }
    }
    fn poke(&mut self) {
        self.sense.poke();
    }
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        vec![("weber", &self.sense)]
    }
    crate::inside!(sense);
}

pub const FECHNER: Lens = Lens {
    scale: Some(0),
    built_from: &["weber"],
    params: FECHNER_PARAMS,
    switches: &[Switch::part(
        "noise that grows with the weight",
        "weber",
        &["steps from 100 g to 1000 g", "steps from 100 g to 200 g"],
    )],
    poke: Some("Ask again"),
    ..Lens::new(
        "fechner",
        "How heavy it feels, in steps",
        crate::Level::Psychology,
        "6A",
        |seed| Box::new(Fechner::new(seed)),
    )
};

#[cfg(test)]
mod fechner_tests {
    use super::*;

    #[test]
    fn steps_just_noticed_grow_as_the_logarithm_when_the_step_grows_with_the_weight() {
        let mut f = Fechner::new(4);
        for _ in 0..80_000 {
            f.sense.trial();
        }
        let (a, b) = (
            f.steps_to(200.).unwrap_or(0.),
            f.steps_to(1000.).unwrap_or(0.),
        );
        assert!((b / f.law(1000.) - 1.).abs() < 0.15, "{b} {}", f.law(1000.));
        // Logarithmic: 100 to 200 g takes about as many steps as 500 to 1000 g would, a
        // third of the way from 100 to 1000.
        assert!((a / b - 2f64.ln() / 10f64.ln()).abs() < 0.07, "{a} {b}");
        let mut flat = Fechner::new(4);
        flat.switch(0, false);
        for _ in 0..120_000 {
            flat.sense.trial();
        }
        let (a, b) = (
            flat.steps_to(200.).unwrap_or(0.),
            flat.steps_to(1000.).unwrap_or(1.),
        );
        // Steps of one size: in proportion to the weight added, a ninth of the way.
        assert!((a / b - 1. / 9.).abs() < 0.05, "{a} {b}");
    }
    #[test]
    fn the_steps_scatter_about_the_law_by_their_stated_spread() {
        let (mut read, mut spread) = (Vec::new(), 0.);
        for seed in 0..24 {
            let mut f = Fechner::new(seed);
            for _ in 0..80_000 {
                f.sense.trial();
            }
            read.push(f.steps_to(200.).unwrap_or(0.));
            spread += f.steps_spread(200.).unwrap_or(0.) / 24.;
        }
        let n = read.len() as f64;
        let mean = read.iter().sum::<f64>() / n;
        let sd = (read.iter().map(|d| (d - mean).powi(2)).sum::<f64>() / (n - 1.)).sqrt();
        let law = Fechner::new(0).law(200.);
        assert!((mean - law).abs() < 3. * sd / n.sqrt(), "{mean} {law} {sd}");
        assert!((sd / spread - 1.).abs() < 0.4, "{sd} against {spread}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_weight_stands_on_every_tread_just_noticed() {
        let f = Fechner::new(2);
        let mut stage = Stage::default();
        f.draw(&mut stage);
        // Each weight has one knob: a ball whose middle disc is brass.
        let knobs = stage
            .sprites
            .iter()
            .filter(|p| p.shape == crate::Shape::Disc && p.color == kit::Weight::BRASS)
            .count();
        assert_eq!(knobs, f.ladder().len() - 1);
    }
}
