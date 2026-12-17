use crate::bio::enzyme::Enzyme;
use crate::units::*;
use crate::{Axis, Lens, Level, Model, Observable, Param, Plot, Series, Stage, Trace, ink};

/// Enzymes put out of work by something that does not take the substrate's place: the
/// most they can do falls, and the substrate it takes to half fill them does not move.
#[derive(Clone)]
pub struct Noncompetitive {
    pub enzyme: Enzyme,
    pub out: f64,
    /// Enzymes taken out so far.
    pub gone: i64,
}

pub const NONC_PARAMS: &[Param] = &[
    Param::new("[S]", 1., 100., 20.).of::<Micromolar>().log(),
    Param::new("enzymes put out of work", 0., 0.8, 0.5).word("share"),
];
pub const WORKERS: f64 = 60.;

impl Noncompetitive {
    pub fn new(seed: u64) -> Self {
        let mut n = Self {
            enzyme: Enzyme::new(seed),
            out: 0.5,
            gone: 0,
        };
        n.tune();
        n
    }
    /// Take free enzymes away (or give them back) until the share out of work is right.
    pub fn tune(&mut self) {
        let want = (self.out * WORKERS).round() as i64;
        let free = self.enzyme.eq.m.count(0) as i64;
        let take = (want - self.gone).min(free);
        self.enzyme.eq.m.add(0, -take);
        self.gone += take;
    }
    /// The law: Michaelis and Menten's, with only the working share of the enzymes.
    pub fn law(&self, s: f64) -> f64 {
        (1. - self.out) * self.enzyme.law(s)
    }
}

impl Model for Noncompetitive {
    fn set(&mut self, values: &[f64]) {
        let [s, out] = crate::kit::read(values, NONC_PARAMS);
        self.enzyme.s = s;
        if out != self.out {
            self.out = out;
            self.enzyme.tried.clear();
        }
        self.tune();
    }
    fn step(&mut self, dt: crate::Dt) {
        self.tune();
        self.enzyme.step(dt);
    }
    fn observables(&self) -> Vec<Observable> {
        let e = &self.enzyme;
        vec![
            e.rate_row(self.law(e.s)),
            Observable::new("the most they can do", (1. - self.out) * e.vmax())
                .of::<MicromolarPerSecond>(),
            Observable::new("substrate that half fills them", e.km()).of::<Micromolar>(),
            Observable::new("enzymes at work", WORKERS - self.gone as f64),
        ]
    }
    fn draw(&self, stage: &mut Stage) {
        self.enzyme.draw(stage);
    }
    fn plot(&self) -> Plot {
        let mut pts = self.enzyme.tried.clone();
        pts.push([self.enzyme.s, self.enzyme.v]);
        Plot {
            x: Axis::new("[S]", 0., 100.).of::<crate::units::Micromolar>(),
            y: Axis::new("rate", 0., self.enzyme.vmax() * 1.1)
                .of::<crate::units::MicromolarPerSecond>(),
            series: vec![
                Series::measured("counted", Trace::Dots, pts, ink::GOLD),
                Series::law("the law", 0., 100., 80, |s| self.law(s)),
                Series::law("with every enzyme at work", 0., 100., 80, |s| {
                    self.enzyme.law(s)
                })
                .tinted(ink::DIM),
            ],
        }
    }
    fn poke(&mut self) {
        self.enzyme.tried.clear();
    }
    fn spots(&self) -> Vec<Option<[f32; 2]>> {
        vec![Some([1.05, 0.34])]
    }
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        vec![("enzyme", &self.enzyme)]
    }
    fn solid(&self) -> Option<crate::solid::Solid> {
        // The enzymes at work as the enzyme lens shows them, and those put out of work
        // beside them, each with the molecule that holds it on its flank.
        let mut s = self.enzyme.solid_with(self.gone.max(0) as u64);
        s.spots = vec![Some(crate::bio::enzyme::site(crate::solid::scattered(
            0,
            WORKERS as usize,
        )))];
        Some(s)
    }
    crate::inside!(enzyme);
}

pub const NONCOMPETITIVE: Lens = Lens {
    scale: Some(-8),
    built_from: &["enzyme"],
    formula: Some("michaelis-menten"),
    params: NONC_PARAMS,
    inside: &[crate::Inside::new("enzyme", 0, &["rate"])],
    poke: Some("Clear the curve"),
    ..Lens::new(
        "noncompetitive",
        "Enzymes put out of work",
        Level::Biology,
        "1A",
        |seed| Box::new(Noncompetitive::new(seed)),
    )
};

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_scene_shows_as_many_put_out_of_work_as_the_model_took() {
        let mut n = Noncompetitive::new(3);
        for out in [0.5, 0.2, 0.8] {
            n.set(&[20., out]);
            for _ in 0..20 {
                n.step(crate::dt!(0.05));
                let Some(s) = n.solid() else {
                    panic!("no solid")
                };
                let states = s.data.get(crate::bio::enzyme::SLOTS..).unwrap_or(&[]);
                let of = |v: f32| states.iter().filter(|x| **x == v).count() as i64;
                assert_eq!(of(3.), n.gone);
                assert_eq!(s.data.get(5).copied(), Some(n.gone as f32));
                assert_eq!(of(1.), n.enzyme.eq.m.count(2) as i64);
                assert_eq!(states.len(), WORKERS as usize);
            }
        }
    }
    #[test]
    fn enzymes_put_out_of_work_lower_the_most_and_leave_the_half_filling_alone() {
        let mut n = Noncompetitive::new(6);
        n.set(&[80., 0.5]);
        for _ in 0..1500 {
            n.step(crate::dt!(1. / 60.));
        }
        let (v, law) = (n.enzyme.v, n.law(80.));
        assert!((v / law - 1.).abs() < 0.12, "{v} {law}");
        assert!((law / n.enzyme.law(80.) - 0.5).abs() < 1e-9);
    }
}
