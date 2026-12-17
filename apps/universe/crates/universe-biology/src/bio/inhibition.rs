use super::enzyme::{Enzyme, KI_OFF, KI_ON};
use crate::units::*;
use crate::{Model, Observable, Param, Plot, Series, Stage};

/// An enzyme with a competitive inhibitor about.
#[derive(Clone)]
pub struct Inhibited {
    pub enzyme: Enzyme,
}

pub const INH_PARAMS: &[Param] = &[
    Param::new("[S]", 1., 100., 20.)
        .of::<Micromolar>()
        .log()
        .sym("a"),
    Param::new("[I]", 0., 20., 10.).of::<Micromolar>(),
];

impl Model for Inhibited {
    fn set(&mut self, values: &[f64]) {
        let [s, i] = crate::kit::read(values, INH_PARAMS);
        if i != self.enzyme.i {
            self.enzyme.i = i;
            self.enzyme.tried.clear();
        }
        self.enzyme.s = s;
    }
    /// Held, its [S] and [I] are its holder's (the pathway's, every step): no sliders.
    fn settable(&self) -> bool {
        false
    }
    fn step(&mut self, dt: crate::Dt) {
        self.enzyme.step(dt);
    }
    fn observables(&self) -> Vec<Observable> {
        let e = &self.enzyme;
        let ki = KI_OFF / KI_ON;
        vec![
            e.rate_row(e.law(e.s)),
            Observable::new("enzymes blocked", e.eq.m.count(5) as f64),
            Observable::new("apparent Km", e.km() * (1. + e.i / ki)).of::<Micromolar>(),
            Observable::new("Ki", ki).of::<Micromolar>(),
        ]
    }
    fn draw(&self, stage: &mut Stage) {
        self.enzyme.draw(stage);
    }
    fn plot(&self) -> Plot {
        let mut p = self.enzyme.plot();
        let mut free = self.enzyme.clone();
        free.i = 0.;
        p.series
            .push(Series::law("no inhibitor", 0., 100., 80, |s| free.law(s)));
        p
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
        let mut s = self.enzyme.solid_with(0);
        // The enzyme lens beneath is the whole field of them.
        s.spots = vec![Some([0., 0.6, 0.])];
        Some(s)
    }
    crate::inside!(enzyme);
}

pub const INHIBITION: crate::Lens = crate::Lens {
    scale: Some(-8),
    built_from: &["enzyme"],
    formula: Some("enzyme-inhibition"),
    params: INH_PARAMS,
    inside: &[crate::Inside::new("enzyme", 0, &["rate"])],
    binds: &[crate::Bind::same("enzyme", 0, 0)],
    poke: Some("Clear the curve"),
    ..crate::Lens::new(
        "inhibition",
        "A competitive inhibitor",
        crate::Level::Biology,
        "1A",
        |seed| {
            let mut enzyme = Enzyme::new(seed);
            enzyme.i = 10.;
            Box::new(Inhibited { enzyme })
        },
    )
};
