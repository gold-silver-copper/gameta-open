use crate::Switch;
use crate::math::MassAction;
use crate::math::Reaction;
use crate::units::*;
use crate::{Anchor, Axis, Lens, Model, Observable, Param, Plot, Series, Stage, Tape, Trace, ink};

/// A town: the well, the sick and the recovered, meeting by chance.
#[derive(Clone)]
pub struct Epidemic {
    pub m: MassAction,
    pub r0: f64,
    pub days: f64,
    pub immune: f64,
    pub n: u64,
    pub recovering: bool,
    pub peak: f64,
    pub curve: Tape,
}

pub const SIR_PARAMS: &[Param] = &[
    Param::new("R0", 0.8, 5., 2.5),
    Param::new("sick for", 3., 14., 7.).of::<Day>(),
    Param::new("immune at the start", 0., 0.9, 0.).word("share"),
];
pub(crate) const TOWN: u64 = 2000;
const FIRST: u64 = 10;

impl Epidemic {
    pub fn new(seed: u64) -> Self {
        let mut e = Self {
            m: MassAction::new(
                seed,
                &[
                    ("well", ink::COOL),
                    ("sick", ink::HOT),
                    ("recovered", ink::DIM),
                ],
                &[TOWN, 0, 0],
                vec![
                    Reaction::new(&[0, 1], &[1, 1], 0.),
                    Reaction::new(&[1], &[2], 0.),
                ],
            ),
            r0: 2.5,
            days: 7.,
            immune: 0.,
            n: TOWN,
            recovering: true,
            peak: 0.,
            curve: Tape::new(600),
        };
        e.again();
        e
    }
    pub fn again(&mut self) {
        let gamma = 1. / self.days;
        // A meeting passes it on at β / N a pair, β = R0 γ.
        self.m.e.set_rate(0, self.r0 * gamma / self.n as f64);
        self.m
            .e
            .set_rate(1, if self.recovering { gamma } else { 0. });
        let immune = (self.immune * self.n as f64).round() as u64;
        self.m.refill(&[self.n - immune - FIRST, FIRST, immune]);
        self.peak = FIRST as f64 / self.n as f64;
        self.curve.clear();
    }
    /// The well and sick shares at the start, `immune` of the town immune.
    pub fn shares(&self, immune: f64) -> (f64, f64) {
        let i0 = FIRST as f64 / self.n as f64;
        let immune = (immune * self.n as f64).round() / self.n as f64;
        (1. - immune - i0, i0)
    }
    /// The final size at `r0` with `immune` of the town immune: the share ever sick,
    /// z = s0 (1 - e^(-R0 z)) + i0 (by iteration).
    pub fn final_size(&self, r0: f64, immune: f64) -> f64 {
        let (s0, i0) = self.shares(immune);
        let mut zz = 1.;
        for _ in 0..500 {
            zz = s0 * (1. - (-r0 * zz).exp()) + i0;
        }
        zz
    }
    /// The peak share sick: i0 + s0 - (1 + ln(R0 s0)) / R0, when R0 s0 > 1.
    pub fn peak_law(&self) -> f64 {
        let (s0, i0) = self.shares(self.immune);
        if self.r0 * s0 > 1. {
            i0 + s0 - (1. + (self.r0 * s0).ln()) / self.r0
        } else {
            i0
        }
    }
    /// The chance spread of the peak share sick (one standard deviation): the town's
    /// meetings and recoveries come one at a time, so the share sick at the law's peak
    /// scatters; carried by the linear noise approximation (the covariance of the well and
    /// sick shares grows as JΣ + ΣJᵀ + D/N along the law's path, from a start known
    /// exactly) to the day the law's sick stop rising.
    pub fn peak_spread(&self) -> f64 {
        self.noise_along(self.r0, self.immune, false)
    }
    /// The chance spread of the share ever sick once the sickness has died out (one standard
    /// deviation): the same linear noise approximation carried on along the law's path until
    /// the sick are gone; the share ever sick is one less the immune less the well, so its
    /// spread is the well share's. It grows without bound as R0 times the well share at the
    /// start nears one, where the approximation no longer holds.
    pub fn final_spread(&self, r0: f64, immune: f64) -> f64 {
        self.noise_along(r0, immune, true)
    }
    /// The spread of the sick share at the law's peak, or (`to_end`) of the well share once
    /// the law's sick are gone.
    fn noise_along(&self, r0: f64, immune: f64, to_end: bool) -> f64 {
        let (mut s, mut i) = self.shares(immune);
        let gamma = 1. / self.days;
        let beta = r0 / self.days;
        let n = self.n as f64;
        let [mut pss, mut psi, mut pii] = [0f64; 3];
        let dt = 0.002 * self.days;
        for _ in 0..200_000 {
            let (ds, di) = (-beta * s * i, beta * s * i - gamma * i);
            if (!to_end && di <= 0.) || (to_end && di <= 0. && i < 1e-7) {
                break;
            }
            let (a, b, c, d) = (-beta * i, -beta * s, beta * i, beta * s - gamma);
            let (meet, heal) = (beta * s * i, gamma * i);
            let nss = 2. * (a * pss + b * psi) + meet / n;
            let nsi = c * pss + (a + d) * psi + b * pii - meet / n;
            let nii = 2. * (c * psi + d * pii) + (meet + heal) / n;
            pss += dt * nss;
            psi += dt * nsi;
            pii += dt * nii;
            s += dt * ds;
            i += dt * di;
        }
        if to_end { pss } else { pii }.max(0.).sqrt()
    }
    /// Run `days`, the highest share sick and the curve kept.
    pub fn advance(&mut self, days: crate::Dt) {
        self.m.advance(days);
        let sick = self.m.count(1) as f64 / self.n as f64;
        self.peak = self.peak.max(sick);
        self.curve.push_timed([self.m.e.time, sick]);
    }
    /// The share ever sick so far.
    pub fn ever(&self) -> f64 {
        let immune = (self.immune * self.n as f64).round();
        (self.m.count(1) as f64 + self.m.count(2) as f64 - immune) / self.n as f64
    }
}

impl Model for Epidemic {
    fn set(&mut self, values: &[f64]) {
        let [r0, days, imm] = crate::kit::read(values, SIR_PARAMS);
        if (r0, days, imm) != (self.r0, self.days, self.immune) {
            (self.r0, self.days, self.immune) = (r0, days, imm);
            self.again();
        }
    }
    fn switch(&mut self, index: usize, on: bool) {
        if index == 0 && on != self.recovering {
            self.recovering = on;
            self.again();
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        // Ten days a second.
        self.advance(dt.at_most(0.1) * 10.);
        if self.m.e.time > 250. || (self.m.count(1) == 0 && self.m.e.time > 30.) {
            self.again();
        }
    }
    fn observables(&self) -> Vec<Observable> {
        let mut ever = Observable::new("ever sick", self.ever()).word("share");
        // Final once the sick are nearly gone, or no one is left well to fall sick.
        if (self.m.count(1) < 3 || self.m.count(0) == 0) && self.m.e.time > 20. {
            ever = ever.against(self.final_size(self.r0, self.immune));
        }
        // The sick rise while R0 times the well share is over one (dI/dt = (βs − γ)I): until
        // then the highest so far is not yet the peak.
        let rising = self.recovering
            && self.r0 * self.m.count(0) as f64 / self.n as f64 > 1.
            && self.m.count(1) > 0;
        vec![
            Observable::new("sick now", self.m.count(1) as f64 / self.n as f64).word("share"),
            Observable::new("highest so far", self.peak)
                .word("share")
                .against(self.peak_law())
                .spread(self.peak_spread())
                .waiting_if(rising),
            ever,
            Observable::new("day", self.m.e.time),
        ]
    }
    fn draw(&self, stage: &mut Stage) {
        let (s, i) = (self.m.count(0) as usize, self.m.count(1) as usize);
        stage.grid([0.1, 0.12], [1.5, 0.92], self.n as usize, |k| {
            Some(if k < s {
                (ink::COOL, 0.8, 0.2)
            } else if k < s + i {
                (ink::HOT, 1., 1.2)
            } else {
                (ink::DIM, 0.6, 0.)
            })
        });
        stage.tag(
            [0.1, 0.07],
            format!(
                "day {}: {s} well, {i} sick, {} recovered",
                crate::short(self.m.e.time),
                self.m.count(2)
            ),
            ink::INK,
            Anchor::Start,
        );
    }
    fn plot(&self) -> Plot {
        let end = self.m.e.time.max(60.);
        Plot {
            x: Axis::new("day", 0., end),
            y: Axis::new("sick", 0., (self.peak_law() * 1.4).clamp(0.05, 1.)).word("share"),
            series: vec![
                Series::measured("sick", Trace::Line, self.curve.to_vec(), ink::HOT),
                Series::theory("the law's peak", Trace::Level, vec![[0., self.peak_law()]]),
            ],
        }
    }
    fn poke(&mut self) {
        self.again();
    }
    fn spots(&self) -> Vec<Option<[f32; 2]>> {
        vec![Some([0.8, 0.3])]
    }
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        vec![("mass-action", &self.m)]
    }
    /// The town in three dimensions: every person a figure at a house's door, well (blue),
    /// sick (glowing red), recovered (dim) or immune from the start (green), as many of each
    /// as the model counts now.
    fn solid(&self) -> Option<crate::solid::Solid> {
        use crate::socio::town::{Person, people};
        let immune = self.immune_count();
        let (s, i, r) = (self.m.count(0), self.m.count(1), self.m.count(2) - immune);
        let [cols, rows, per] = HOUSES;
        let mut out = people(
            cols,
            rows,
            per,
            &[
                (Person::Well, s),
                (Person::Sick, i),
                (Person::Recovered, r),
                (Person::Immune, immune),
            ],
        );
        let mut key = vec![
            (format!("{s} well"), ink::COOL),
            (format!("{i} sick"), ink::HOT),
            (format!("{r} recovered"), [0.75, 0.68, 0.52]),
        ];
        if immune > 0 {
            key.push((format!("{immune} immune from the start"), ink::GREEN));
        }
        out.key(&key);
        out.flat.tag(
            [0.06, 0.93],
            format!("day {}", crate::short(self.m.e.time)),
            ink::MUTED,
            Anchor::Start,
        );
        out.spots = vec![Some([0., 0.3, 0.])];
        Some(out)
    }
}

/// The town's houses, columns by rows, and the people at each door: one figure a person.
pub const HOUSES: [usize; 3] = [25, 20, 4];

impl Epidemic {
    /// Those immune from the start (counted among the recovered by the model).
    pub fn immune_count(&self) -> u64 {
        ((self.immune * self.n as f64).round() as u64).min(self.m.count(2))
    }
}

pub const EPIDEMIC: Lens = Lens {
    scale: Some(4),
    built_from: &["mass-action"],
    formula: Some("sir"),
    params: SIR_PARAMS,
    switches: &[Switch::term("recovery", &["highest so far", "ever sick"])],
    poke: Some("Ten sick again"),
    ..Lens::new(
        "epidemic",
        "An epidemic in a town",
        crate::Level::Sociology,
        "9B",
        |seed| Box::new(Epidemic::new(seed)),
    )
};

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_epidemic_peaks_and_ends_where_the_sir_law_says_and_immunity_stops_it() {
        let mut e = Epidemic::new(2);
        for _ in 0..400 {
            e.m.advance(crate::dt!(0.5));
            let sick = e.m.count(1) as f64 / e.n as f64;
            e.peak = e.peak.max(sick);
        }
        assert!(
            (e.ever() - e.final_size(e.r0, e.immune)).abs() < 0.05,
            "{} {}",
            e.ever(),
            e.final_size(e.r0, e.immune)
        );
        assert!(
            (e.peak - e.peak_law()).abs() < 0.04,
            "{} {}",
            e.peak,
            e.peak_law()
        );
        // R0 2.5: about 89% ever sick.
        assert!(
            (e.final_size(e.r0, e.immune) - 0.893).abs() < 0.01,
            "{}",
            e.final_size(e.r0, e.immune)
        );
        let mut herd = Epidemic::new(3);
        herd.set(&[2.5, 7., 0.7]);
        herd.m.advance(crate::dt!(200.));
        assert!(herd.ever() < 0.05, "{}", herd.ever());
    }

    #[test]
    fn a_switch_already_in_that_state_does_not_start_again() {
        let mut e = Epidemic::new(5);
        for _ in 0..20 {
            e.step(crate::dt!(0.1));
        }
        let day = e.m.e.time;
        e.switch(0, true);
        assert_eq!(e.m.e.time, day);
        e.switch(0, false);
        assert_eq!(e.m.e.time, 0.);
    }

    #[test]
    fn the_peak_scatters_about_its_law_by_the_stated_spread() {
        let mut peaks = Vec::new();
        for seed in 0..40 {
            let mut e = Epidemic::new(seed);
            while e.m.count(1) > 0 && e.m.e.time < 250. {
                e.advance(crate::dt!(0.25));
            }
            // Only towns where it took hold (the first sick can all recover at once).
            if e.ever() > 0.5 {
                peaks.push(e.peak);
            }
        }
        let e = Epidemic::new(0);
        let n = peaks.len() as f64;
        let mean = peaks.iter().sum::<f64>() / n;
        let sd = (peaks.iter().map(|p| (p - mean).powi(2)).sum::<f64>() / (n - 1.)).sqrt();
        assert!(n > 30., "{n}");
        assert!(
            (sd / e.peak_spread() - 1.).abs() < 0.35,
            "{sd} {}",
            e.peak_spread()
        );
        assert!((mean - e.peak_law()).abs() < e.peak_spread(), "{mean}");
    }

    #[test]
    fn the_town_shows_every_person_in_the_state_the_model_counts() {
        use crate::socio::town::{Person, shown};
        let mut e = Epidemic::new(4);
        e.set(&[2.5, 7., 0.3]);
        let [cols, rows, per] = HOUSES;
        assert_eq!(cols * rows * per, TOWN as usize);
        for _ in 0..40 {
            e.step(crate::dt!(0.1));
            let s = e.solid().unwrap();
            let states = shown(&s);
            let count = |p: Person| states.iter().filter(|v| **v == p as u8 as f32).count() as u64;
            let immune = e.immune_count();
            assert_eq!(immune, 600);
            assert_eq!(count(Person::Well), e.m.count(0));
            assert_eq!(count(Person::Sick), e.m.count(1));
            assert_eq!(count(Person::Recovered), e.m.count(2) - immune);
            assert_eq!(count(Person::Immune), immune);
            assert_eq!(states.len(), TOWN as usize);
        }
    }
}
