use crate::math::{Counts, Decays, poisson};
use crate::units::*;
use crate::{
    Anchor, Axis, Lens, Level, Model, Observable, Param, Plot, Series, Stage, Switch, Trace, ink,
    value,
};
const P: &[Param] = &[
    Param::new("admissions", 1., 12., 5.).word("patients/day"),
    Param::new("mean stay", 1., 8., 4.).of::<Day>(),
    Param::new("staffed beds", 4., 60., 24.)
        .word("beds")
        .whole(),
];
const ROW: &str = "occupied beds, time mean";
const DAYS_A_SECOND: f64 = 30.;
// Admissions arrive by chance at a steady rate; each patient's stay ends by chance at a
// steady rate, independent of how full the ward is. Nobody is turned away.
struct Ward {
    arrivals: Counts,
    stays: Decays,
    settings: [f64; 3],
    on: [bool; 2],
    days: f64,
    bed_days: f64,
    over_days: f64,
    tally: Vec<f64>,
}
/// A bed side on, its foot at `at` (left end, floor), `w` long: legs, frame, mattress, a
/// pillow at the head; a patient lying in it under a blanket of colour `c` when `taken`.
fn bed(s: &mut Stage, at: [f32; 2], w: f32, taken: bool, c: crate::Rgb) {
    let [x, y] = at;
    let h = (w * 0.6).min(0.075);
    let frame = [0.62, 0.64, 0.7];
    s.line(
        [x + w * 0.05, y],
        [x + w * 0.05, y - h * 0.5],
        0.003,
        frame,
        1.,
        0.,
    );
    s.line(
        [x + w * 0.95, y],
        [x + w * 0.95, y - h * 0.5],
        0.003,
        frame,
        1.,
        0.,
    );
    s.line([x, y - h * 1.3], [x, y - h * 0.4], 0.004, frame, 1., 0.);
    s.rect(
        [x, y - h * 0.68],
        [x + w, y - h * 0.42],
        0.004,
        [0.88, 0.9, 0.93],
        1.,
        0.,
    );
    s.rect(
        [x + w * 0.04, y - h * 0.86],
        [x + w * 0.24, y - h * 0.66],
        0.006,
        [0.96, 0.96, 0.98],
        1.,
        0.,
    );
    if taken {
        s.disc(
            [x + w * 0.16, y - h * 0.9],
            h * 0.2,
            [0.86, 0.68, 0.56],
            1.,
            0.,
        );
        s.rect(
            [x + w * 0.26, y - h * 0.98],
            [x + w * 0.96, y - h * 0.62],
            h * 0.15,
            c,
            1.,
            0.2,
        );
    }
}
fn tail(m: f64, beds: f64) -> f64 {
    1. - (0..=beds as usize).map(|k| poisson(m, k)).sum::<f64>()
}
impl Ward {
    fn new(seed: u64) -> Self {
        let mut w = Self {
            arrivals: Counts::new(seed, crate::rate!(5.), crate::step!(1.), true),
            stays: Decays::new(seed ^ 0x5eed, 0, crate::rate!(0.25)),
            settings: [5., 4., 24.],
            on: [true; 2],
            days: 0.,
            bed_days: 0.,
            over_days: 0.,
            tally: Vec::new(),
        };
        w.poke();
        w
    }
    fn load(&self) -> f64 {
        self.settings[0] * self.settings[1]
    }
    fn mean(&self) -> f64 {
        self.bed_days / self.days.max(1e-9)
    }
    /// The census as drawn: patients in staffed beds, and those beyond them waiting.
    fn placed(census: usize, beds: usize) -> (usize, usize) {
        (census.min(beds), census.saturating_sub(beds))
    }
}
impl Model for Ward {
    fn set(&mut self, v: &[f64]) {
        let s = [value(v, P, 0), value(v, P, 1), value(v, P, 2).round()];
        if s != self.settings {
            self.settings = s;
            self.poke();
        }
    }
    fn poke(&mut self) {
        let [rate, stay, _] = self.settings;
        self.arrivals.set_rate(crate::Rate::or_none(rate));
        self.arrivals.clear();
        self.stays.rate = crate::Rate::or_none(1. / stay);
        self.stays.restart(0);
        // Start near the steady state: the mean census already in beds.
        self.stays.add(self.load().round() as usize);
        self.days = 0.;
        self.bed_days = 0.;
        self.over_days = 0.;
        self.tally = vec![0.; 80];
    }
    fn switch(&mut self, i: usize, on: bool) {
        if let Some(s) = self.on.get_mut(i)
            && *s != on
        {
            *s = on;
            self.poke();
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        let mut left = dt.at_most(0.1) * DAYS_A_SECOND;
        while left.s() > 1e-9 {
            let h = left.at_most(0.05);
            left -= h;
            if self.on[0] {
                self.arrivals.step(h / DAYS_A_SECOND);
            }
            self.stays.add(self.arrivals.take_new());
            let before = self.stays.left() as f64;
            if self.on[1] {
                self.stays.advance(h);
            }
            let census = 0.5 * (before + self.stays.left() as f64);
            self.days += h.s();
            self.bed_days += h.s() * census;
            if self.stays.left() as f64 > self.settings[2] {
                self.over_days += h.s();
            }
            if let Some(t) = self.tally.get_mut(self.stays.left()) {
                *t += h.s();
            }
        }
        if self.stays.count() > 4 * self.stays.left() + 64 {
            // Ended patients are dropped from the ward's list so it does not grow without end.
            self.stays.compact(crate::Dt::ZERO);
        }
    }
    fn observables(&self) -> Vec<Observable> {
        let m = self.load();
        let [_, stay, beds] = self.settings;
        // A time mean of a census that forgets itself over about one mean stay.
        let sd = (2. * m * stay / self.days.max(stay)).sqrt();
        // A share of days, its spread from the census's memory of about one stay.
        let q = tail(m, beds);
        let sd_over = (q * (1. - q) * 2. * stay / self.days.max(stay)).sqrt();
        let mean = Observable::new(ROW, self.mean())
            .word("beds")
            .against(m)
            .spread(sd);
        let over = Observable::new(
            "days over staffed beds",
            self.over_days / self.days.max(1e-9),
        )
        .word("share")
        .against(q)
        .spread(sd_over.max(1e-3));
        // No day over yet, within chance over the census's memories (two stays each): none
        // measured.
        let unseen = crate::none_yet(self.over_days, q, self.days / (2. * stay));
        vec![
            // No day followed yet: no mean measured.
            mean.waiting_if(self.days <= 0.),
            over.waiting_if(unseen),
            Observable::new("patients in beds now", self.stays.left() as f64).word("beds"),
            Observable::new("days followed", self.days).of::<Day>(),
        ]
    }
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        vec![("poisson", &self.arrivals), ("exponential", &self.stays)]
    }
    fn spots(&self) -> Vec<Option<[f32; 2]>> {
        vec![Some([0.2, 0.2]), Some([0.8, 0.45])]
    }
    fn draw(&self, s: &mut Stage) {
        // Admissions arriving by chance (each a mark as it comes) at the ward's door; the
        // ward side on, its staffed beds in two rows, a patient in a bed for each in the
        // census; those beyond the staffed beds wait on trolleys in the corridor.
        s.tag([0.1, 0.1], "Admissions", ink::COOL, Anchor::Start);
        self.arrivals.draw_strip(s, 0.2, 0.1, 0.45);
        s.rect([0.3, 0.36], [0.46, 0.74], 0.01, [0.3, 0.32, 0.38], 1., 0.);
        s.rect(
            [0.32, 0.39],
            [0.44, 0.74],
            0.006,
            [0.55, 0.68, 0.8],
            0.45,
            0.2,
        );
        s.line([0.46, 0.2], [0.52, 0.2], 0.006, ink::DIM, 1., 0.);
        let beds = self.settings[2] as usize;
        let census = self.stays.left();
        let (in_bed, waiting) = Self::placed(census, beds);
        s.tag(
            [0.56, 0.1],
            format!("Ward: {census} patients, {beds} staffed beds"),
            ink::COOL,
            Anchor::Start,
        );
        let (x0, x1) = (0.54f32, 1.52f32);
        s.rect([x0, 0.15], [x1, 0.76], 0.01, [0.17, 0.18, 0.22], 1., 0.);
        let per_row = beds.div_ceil(3).max(1);
        let w = (x1 - x0 - 0.04) / per_row as f32;
        for k in 0..beds {
            let (row, col) = (k / per_row, k % per_row);
            let floor = 0.34 + 0.2 * row as f32;
            let x = x0 + 0.02 + w * col as f32;
            bed(s, [x, floor], w * 0.9, k < in_bed, ink::GOLD);
        }
        s.rect([x0, 0.8], [x1, 0.9], 0.006, [0.13, 0.13, 0.16], 1., 0.);
        let tw = (x1 - x0 - 0.04) / waiting.max(12) as f32;
        for k in 0..waiting {
            bed(
                s,
                [x0 + 0.02 + tw * k as f32, 0.89],
                tw * 0.9,
                true,
                ink::HOT,
            );
        }
        s.tag([0.56, 0.95], "Patient", ink::GOLD, Anchor::Start);
        s.tag([0.82, 0.95], "Beyond staffed beds", ink::HOT, Anchor::Start);
    }
    fn plot(&self) -> Plot {
        let m = self.load();
        let top = (m + 4. * m.sqrt() + 4.).min(79.) as usize;
        let days = self.days.max(1e-9);
        Plot {
            x: Axis::new("patients in beds", -0.5, top as f64 + 0.5).word("beds"),
            y: Axis::new("share of days", 0., 0.3).word("share"),
            series: vec![
                Series::measured(
                    "days at each census",
                    Trace::Bars,
                    (0..=top)
                        .map(|k| [k as f64, self.tally.get(k).copied().unwrap_or(0.) / days])
                        .collect(),
                    ink::GOLD,
                ),
                Series::theory(
                    "Poisson at the mean census",
                    Trace::Dots,
                    (0..=top).map(|k| [k as f64, poisson(m, k)]).collect(),
                ),
            ],
        }
    }
}
pub const LENS: Lens = Lens {
    scale: Some(0),
    params: P,
    built_from: &["poisson", "exponential"],
    switches: &[
        Switch::part("admissions by chance", "poisson", &[ROW]),
        Switch::part("discharges by chance", "exponential", &[ROW]),
    ],
    poke: Some("Follow again"),
    ..Lens::new(
        "ward-beds",
        "Occupied beds in a hospital ward",
        Level::Sociology,
        "9A",
        |seed| Box::new(Ward::new(seed)),
    )
};
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_patient_in_the_census_has_a_bed_or_a_trolley() {
        let mut m = Ward::new(3);
        m.set(&[12., 8., 10.]);
        for _ in 0..600 {
            m.step(crate::dt!(1. / 60.));
            let census = m.stays.left();
            let mut stage = Stage::default();
            m.draw(&mut stage);
            let blankets = |c: crate::Rgb| {
                stage
                    .sprites
                    .iter()
                    .filter(|p| p.shape == crate::Shape::Box && p.color == c)
                    .count()
            };
            let (in_bed, waiting) = Ward::placed(census, 10);
            assert_eq!(blankets(ink::GOLD), in_bed);
            assert_eq!(blankets(ink::HOT), waiting);
            assert_eq!(in_bed + waiting, census);
        }
    }
    fn run(m: &mut Ward, seconds: f64) {
        for _ in 0..(seconds * 60.) as usize {
            m.step(crate::dt!(1. / 60.));
        }
    }
    #[test]
    fn census_settles_on_admissions_times_stay_and_its_poisson_tail() {
        let mut m = Ward::new(17);
        m.set(&[6., 3., 22.]);
        run(&mut m, 120.);
        // Little's law: mean census = admissions a day × mean stay, whatever the steps.
        assert!((m.mean() - 18.).abs() < 0.6, "{}", m.mean());
        let over = m.over_days / m.days;
        assert!((over - tail(18., 22.)).abs() < 0.04, "{over}");
        // Twice the stay at half the admissions: the same census.
        m.set(&[3., 6., 22.]);
        run(&mut m, 120.);
        assert!((m.mean() - 18.).abs() < 0.8, "{}", m.mean());
    }
}
