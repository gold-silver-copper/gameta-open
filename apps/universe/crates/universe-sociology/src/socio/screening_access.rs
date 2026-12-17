use crate::kit;
use crate::psych::screening::Screening;
use crate::units::*;
use crate::{
    Anchor, Axis, Dice, Lens, Level, Model, Observable, Param, Plot, Series, Stage, Switch, Trace,
    ink, value,
};

const ROW: &str = "cases detected per resident";
const RAIL: kit::Rail = kit::Rail::new(0, [0.15, 1.45], 0.9, 0.84, (0., 100.));
const PARAMS: &[Param] = &[Param::new("clinic coverage", 0., 100., 60.).of::<Percent>()];
struct District {
    clinic: Screening,
    dice: Dice,
    coverage: f64,
    open: bool,
    residents: usize,
    recent: crate::Tape<Option<u8>>,
    clock: crate::Carry,
}
impl District {
    fn clear(&mut self) {
        self.clock = crate::Carry::default();
        self.clinic.clear();
        self.residents = 0;
        self.recent.clear();
    }
    fn yield_rate(&self) -> f64 {
        self.clinic.counts.first().copied().unwrap_or_default() as f64
            / self.residents.max(1) as f64
    }
    fn prediction(&self, coverage: f64) -> f64 {
        coverage * self.clinic.common * self.clinic.rates().0 / 100.
    }
    fn visit(&mut self) {
        self.residents += 1;
        let outcome = if self.open && self.dice.chance(self.coverage / 100.) {
            self.clinic.person();
            self.clinic.recent.last()
        } else {
            None
        };
        self.recent.push(outcome);
    }
}
impl District {
    /// The latest residents as drawn: where each stands (in the forecourt if screened, on the
    /// street if not), its colour and glow.
    fn placed(&self) -> Vec<([f32; 2], crate::Rgb, f32)> {
        self.recent
            .iter()
            .enumerate()
            .map(|(i, o)| {
                let x = 0.12 + 1.36 * i as f32 / 47. + 0.006 * ((i * 7) % 3) as f32;
                match o {
                    None => ([x, 0.76], ink::DIM, 0.),
                    Some(0) => ([x, 0.56], ink::GOLD, 0.6),
                    Some(_) => ([x, 0.56], ink::COOL, 0.),
                }
            })
            .collect()
    }
}
impl Model for District {
    fn set(&mut self, v: &[f64]) {
        let c = value(v, PARAMS, 0);
        if c != self.coverage {
            self.coverage = c;
            self.clear();
        }
    }
    fn switch(&mut self, i: usize, on: bool) {
        if i == 0 && on != self.open {
            self.open = on;
            self.clear();
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        let dt = dt.at_most(0.1);
        if self.open {
            self.clinic.test.step(dt);
        }
        for _ in 0..crate::kit::trials(&mut self.clock, dt, crate::rate!(400.)) {
            self.visit();
        }
    }
    fn observables(&self) -> Vec<Observable> {
        let found = self.clinic.counts.first().copied().unwrap_or_default() as f64;
        let (residents, p) = (self.residents as f64, self.prediction(self.coverage));
        vec![
            // No case detected yet, within chance: none measured.
            Observable::share(ROW, "share", found, residents, p),
            Observable::new("residents sampled", self.residents as f64).word("people"),
            Observable::new("screened", self.clinic.counts.iter().sum::<u64>() as f64)
                .word("people"),
        ]
    }
    fn draw(&self, s: &mut Stage) {
        // The clinic's long front with its doors; the latest residents along the street, oldest
        // first. Each one the clinic reached stands in its forecourt (gold where a case was
        // found), the others pass by on the street.
        let wall = [0.30, 0.33, 0.40];
        s.rect([0.1, 0.16], [1.5, 0.44], 0.006, wall, 1., 0.);
        s.rect(
            [0.08, 0.13],
            [1.52, 0.17],
            0.006,
            kit::shade(wall, 0.4),
            1.,
            0.,
        );
        for k in 0..6 {
            let x = 0.24 + 0.224 * k as f32;
            s.rect(
                [x - 0.035, 0.32],
                [x + 0.035, 0.44],
                0.004,
                ink::WALL,
                1.,
                0.,
            );
            s.rect(
                [x - 0.05, 0.21],
                [x + 0.05, 0.27],
                0.004,
                [0.62, 0.74, 0.86],
                0.5,
                0.,
            );
        }
        let c = [0.8, 0.235];
        s.rect(
            [c[0] - 0.045, c[1] - 0.014],
            [c[0] + 0.045, c[1] + 0.014],
            0.003,
            ink::HOT,
            1.,
            0.3,
        );
        s.rect(
            [c[0] - 0.014, c[1] - 0.045],
            [c[0] + 0.014, c[1] + 0.045],
            0.003,
            ink::HOT,
            1.,
            0.3,
        );
        s.rect([0.06, 0.44], [1.54, 0.6], 0.004, [0.2, 0.21, 0.25], 1., 0.);
        s.rect([0.06, 0.66], [1.54, 0.8], 0.004, [0.14, 0.15, 0.18], 1., 0.);
        for (at, color, glow) in self.placed() {
            let mut person = kit::Figure::new(at, 0.075, color);
            person.glow = glow;
            person.draw(s);
        }
        s.tag([0.1, 0.84], "Not screened", ink::DIM, Anchor::Start);
        s.tag([0.62, 0.84], "Screened", ink::COOL, Anchor::Start);
        s.tag([1.04, 0.84], "Case found", ink::GOLD, Anchor::Start);
        RAIL.draw(s, self.coverage, 0.025, ink::COOL);
    }
    fn grab(&self, at: [f32; 2]) -> Option<(usize, f64)> {
        // Below the labels over it.
        RAIL.grab(at)
    }
    fn plot(&self) -> Plot {
        Plot {
            x: Axis::new("clinic coverage", 0., 100.).of::<crate::units::Percent>(),
            y: Axis::new(ROW, 0., self.clinic.common).word("share"),
            series: vec![
                Series::theory(
                    "covered residents",
                    Trace::Line,
                    vec![[0., 0.], [100., self.prediction(100.)]],
                ),
                Series::measured(
                    "district",
                    Trace::Dots,
                    vec![[self.coverage, self.yield_rate()]],
                    ink::GOLD,
                ),
            ],
        }
    }
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        vec![("screening", &self.clinic)]
    }
    fn spots(&self) -> Vec<Option<[f32; 2]>> {
        vec![Some([0.8, 0.42])]
    }
    fn poke(&mut self) {
        self.clear();
    }
}
pub const LENS: Lens = Lens {
    scale: Some(3),
    built_from: &["screening"],
    params: PARAMS,
    switches: &[Switch::part("clinic screening", "screening", &[ROW])],
    poke: Some("New district sample"),
    ..Lens::new(
        "screening-access",
        "Clinic coverage and case detection",
        Level::Sociology,
        "10A",
        |seed| {
            let mut clinic = Screening::new(seed);
            clinic.set(&[0.2, 2.5, 1.25]);
            Box::new(District {
                clinic,
                dice: Dice::new(seed ^ 908),
                coverage: 60.,
                open: true,
                residents: 0,
                recent: crate::Tape::new(48),
                clock: crate::Carry::default(),
            })
        },
    )
};
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn universal_access_recovers_the_screened_cohort() {
        let mut m = LENS.start(29);
        m.set(&[100.]);
        for _ in 0..6000 {
            m.step(crate::dt!(1. / 60.));
        }
        let rows = m.observables();
        assert_eq!(rows[1].value(), rows[2].value());
        assert!((rows[0].value() - 0.2 * 0.89435).abs() < 0.009);
        m.set(&[0.]);
        m.step(crate::dt!(0.1));
        assert_eq!(m.observables()[2].value(), 0.);
    }
    #[test]
    fn the_screened_stand_in_the_forecourt_and_the_found_shine() {
        let mut d = District {
            clinic: Screening::new(3),
            dice: Dice::new(4),
            coverage: 60.,
            open: true,
            residents: 0,
            recent: crate::Tape::new(48),
            clock: crate::Carry::default(),
        };
        d.clinic.set(&[0.2, 2.5, 1.25]);
        for _ in 0..300 {
            d.step(crate::dt!(1. / 60.));
            let placed = d.placed();
            assert_eq!(placed.len(), d.recent.len());
            for (o, (at, color, _)) in d.recent.iter().zip(&placed) {
                assert_eq!(at[1] < 0.6, o.is_some());
                assert_eq!(*color == ink::GOLD, *o == Some(0));
            }
        }
    }
}
