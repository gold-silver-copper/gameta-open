use crate::bio::hardy_weinberg::Population;
use crate::{
    Anchor, Axis, Inside, Lens, Level, Model, Observable, Param, Plot, Series, Stage, Trace, ink,
};

/// A small population with two forms of a gene and nothing favouring either: by chance
/// alone one form is lost in the end, and each takes over as often as its share at the start.
#[derive(Clone)]
pub struct Fixation {
    pub population: Population,
    pub size: f64,
    pub start: f64,
}

pub const FIX_PARAMS: &[Param] = &[
    Param::new("individuals", 10., 60., 20.).whole(),
    Param::new("A at the start", 0.1, 0.9, 0.3).word("share"),
];

impl Fixation {
    pub fn new(seed: u64) -> Self {
        let mut population = Population::new(seed);
        population.set(&[20., 0.3]);
        Self {
            population,
            size: 20.,
            start: 0.3,
        }
    }
    /// The runs that have ended, and the share of them A took over.
    pub fn runs(&self) -> (f64, f64) {
        let [lost, kept] = self.population.ended.map(|c| c as f64);
        (lost + kept, kept / (lost + kept).max(1.))
    }
}

impl Model for Fixation {
    fn set(&mut self, values: &[f64]) {
        let v = crate::kit::read(values, FIX_PARAMS);
        if v != [self.size, self.start] {
            [self.size, self.start] = v;
            self.population.set(&v);
            self.population.ended = [0; 2];
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        // Six generations for each one the lens beneath would show.
        for _ in 0..6 {
            self.population.step(dt);
        }
    }
    fn observables(&self) -> Vec<Observable> {
        let [lost, kept] = self.population.ended.map(|c| c as f64);
        let runs = lost + kept;
        let h = self.population.history();
        let (n, now) = h.last().map_or((0., self.start), |l| (l[0], l[1]));
        let p = self.start;
        vec![
            Observable::share("runs A took over, of those ended", "share", kept, runs, p),
            Observable::new("runs ended", runs),
            self.population.mixed_row(),
            Observable::new("A now", now).word("share"),
            Observable::new("generation, this run", n),
        ]
    }
    fn draw(&self, stage: &mut Stage) {
        // The newest generation as pairs; under them A's share over this run, between the
        // two ends it can stick at.
        self.population
            .draw_pairs(stage, [[0.3, 0.16], [0.052, 0.06]], 20, 0.009, [0.95; 3]);
        let h = self.population.history();
        let end = h.last().map_or(40., |p| p[0]).max(40.);
        let strip = crate::kit::Frame::in_box([0.15, 0.5], [1.45, 0.9], (0., end), (0., 1.));
        stage.line([0.15, 0.9], [1.45, 0.9], 0.002, ink::VIOLET, 0.8, 0.2);
        stage.line([0.15, 0.5], [1.45, 0.5], 0.002, ink::GOLD, 0.8, 0.2);
        strip.curve(stage, &h, 0.003, ink::INK, 1.);
        let [lost, kept] = self.population.ended;
        stage.tag(
            [0.15, 0.08],
            format!("gold A, violet a; A took over {kept} times and was lost {lost}"),
            ink::INK,
            Anchor::Start,
        );
    }
    fn plot(&self) -> Plot {
        let (runs, kept) = self.runs();
        let mut series = vec![Series::theory(
            "a fair game",
            Trace::Line,
            vec![[0., 0.], [1., 1.]],
        )];
        if runs > 0. {
            series.insert(
                0,
                Series::measured("counted", Trace::Dots, vec![[self.start, kept]], ink::GOLD),
            );
        }
        Plot {
            x: Axis::new("A at the start", 0., 1.).word("share"),
            y: Axis::new("runs A took over", 0., 1.).word("share"),
            series,
        }
    }
    fn poke(&mut self) {
        self.population.poke();
        self.population.ended = [0; 2];
    }
    fn spots(&self) -> Vec<Option<[f32; 2]>> {
        vec![Some([0.8, 0.25])]
    }
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        vec![("hardy-weinberg", &self.population)]
    }
    fn solid(&self) -> Option<crate::solid::Solid> {
        // A small population as ladybirds, each wing case one of its two alleles.
        let mut s =
            self.population
                .garden(crate::bio::hardy_weinberg::Organism::Ladybirds, 10, 0.42);
        let (runs, kept) = self.runs();
        s.flat.tag(
            [0.06, 0.07 + 0.075 * 3.],
            format!(
                "A {}; kept in {kept} of {runs} runs",
                crate::short(self.population.p()),
                kept = crate::short(kept),
                runs = crate::short(runs)
            ),
            ink::INK,
            Anchor::Start,
        );
        Some(s)
    }
    crate::inside!(population);
}

pub const FIXATION: Lens = Lens {
    scale: Some(2),
    built_from: &["hardy-weinberg"],
    params: FIX_PARAMS,
    inside: &[Inside::new(
        "hardy-weinberg",
        0,
        &["Aa a generation, mean share"],
    )],
    poke: Some("Count afresh"),
    ..Lens::new(
        "drift",
        "Chance alone keeps or loses a form",
        Level::Biology,
        "1C",
        |seed| Box::new(Fixation::new(seed)),
    )
};

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_form_takes_over_as_often_as_its_share_at_the_start() {
        let mut f = Fixation::new(4);
        f.set(&[10., 0.3]);
        while f.runs().0 < 300. {
            f.step(crate::dt!(0.1));
        }
        let (runs, kept) = f.runs();
        assert!((kept - 0.3).abs() < 4. * (0.21 / runs).sqrt(), "{kept}");
    }
}
