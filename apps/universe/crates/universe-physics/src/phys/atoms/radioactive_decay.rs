//! Nuclei that decay one by one (the exponential, heard as a counter's clicks): the lens's own
//! are polonium-210, their half-life the alpha decay model's, run days to a second.

use super::alpha_decay::{EARNED, Emitter, apart, half_life_of};
use super::kernel;
use crate::Switch;
use crate::kit::Graph;
use crate::math::calculus::grow;
use crate::math::functions::ln;
use crate::math::probability::poisson;
use crate::math::{Counts, Decays};
use crate::nuclides::measured_half_life;
use crate::nuclides::{Nuclide, nuclide};
use crate::phys::atoms::{binding, binding_law};
use crate::units::*;
use crate::{
    Anchor, Axis, Count, Model, Observable, Param, Plot, Range, Row, Slider, Stage, Trace, ink,
};
use std::f64::consts::LN_2;

/// The sliders, each in its unit: a holder's sample is set by its half-life; the lens's own
/// polonium has its half-life from the alpha decay model, and is run so many days a second.
const HALF_LIFE: Slider<Second> = Slider::new(0, Range::new("half-life", 1., 20., 6.));
const DAYS_A_SECOND: Slider<Day> = Slider::new(0, Range::new("days run each second", 0.5, 6., 2.));
const NUCLEI: Slider<count::Nuclei> = Slider::new(
    1,
    Range::new("nuclei", 200., 1600., 1200.).whole().sym("N_0"),
);

const WHOLE: Q<Pure> = Q::new(1.);

/// The decay law N = N₀ e^(−λt), λ = ln 2 / t½: the share of the nuclei left after `t`.
pub fn share_left<T: Unit<D = Time>>(half_life: Q<T>, t: Q<T>) -> Q<Pure> {
    // The halves gone: two times in one unit, a ratio.
    WHOLE * (-LN_2 * (t.si() / half_life.si())).exp()
}

/// The decay law N = N₀ e^(−λt): the nuclei left after `t`.
pub fn nuclei_left<T: Unit<D = Time>>(n0: Q<Pure>, half_life: Q<T>, t: Q<T>) -> Q<Pure> {
    n0 * share_left(half_life, t).value()
}

/// The radioactive decay lens's nuclei: polonium-210, each giving off an α (a helium-4 nucleus)
/// and leaving lead-206, all three of the table (Z, A).
const PARENT: (u32, u32) = (84, 210);
const DAUGHTER: (u32, u32) = (82, 206);
const ALPHA: (u32, u32) = (2, 4);

/// The energy each α decay gives off, each nucleus's binding by `bind`: what binds the daughter
/// and the α, less what bound the parent.
fn each_decay(bind: fn(&Nuclide) -> Q<MegaelectronVolt>) -> Q<MegaelectronVolt> {
    let of = |(z, a): (u32, u32)| nuclide(z, a).map_or(Q::new(f64::NAN), |n| bind(&n));
    of(DAUGHTER) + of(ALPHA) - of(PARENT)
}

/// A sample of nuclei and a counter that hears a share of their decays.
#[derive(Clone)]
pub struct Sample {
    pub nuclei: Decays,
    pub counter: Counts,
    /// Whether each nucleus's end is thrown for (the exponential's coin): taken away, the time
    /// runs on and none ends.
    pub coin: bool,
    /// The table's polonium-210 when the nuclei are the radioactive decay lens's own (each decay
    /// giving off the energy their bindings free, at the alpha decay model's half-life); a
    /// holder's sample is of no one nuclide.
    pub model: Option<Polonium>,
    /// When half the last whole sample had gone, at these settings (a sample run out is begun
    /// again, and its half-life measured stays read until the next has its own).
    /// In the sample's own time unit (how many of them): a pure number.
    pub last_halved: Option<Q<Pure>>,
}

/// Polonium-210 as the lens runs it.
#[derive(Clone, Copy, Debug)]
pub struct Polonium {
    /// The half-life by tunnelling (`alpha_decay::find`), by Gamow's closed form apart, and as
    /// measured.
    pub half_life: Q<Day>,
    pub gamow: Q<Day>,
    pub measured: Option<Q<Day>>,
    pub days_a_second: Q<Day>,
}

impl Polonium {
    fn new() -> Option<Self> {
        let e = Emitter::of(PARENT.0, PARENT.1)?;
        Some(Self {
            half_life: half_life_of(&e).to(),
            gamow: apart(&e).half_life.to(),
            measured: measured_half_life(PARENT.0, PARENT.1).map(|t| t.to()),
            days_a_second: DAYS_A_SECOND.start(),
        })
    }
}

pub const POLONIUM_PARAMS: &[Param] = &[DAYS_A_SECOND.param, NUCLEI.param];

impl Sample {
    pub fn new(seed: u64) -> Self {
        Self {
            nuclei: Decays::new(seed, 1200, crate::rate!(LN_2 / 6.)),
            counter: Counts::new(seed ^ 7, crate::rate!(0.), crate::step!(1.), false),
            coin: true,
            model: None,
            last_halved: None,
        }
    }
    /// The lens's own sample: polonium-210, decaying at the rate ln 2 / t½ the alpha decay
    /// model gives, counted in days.
    pub fn polonium(seed: u64) -> Self {
        let mut s = Self::new(seed);
        s.model = Polonium::new();
        s.nuclei.unit = crate::units::Given::of::<Day>();
        if let Some(p) = s.model {
            s.nuclei.rate = crate::Rate::or_none(ln(2.) / p.half_life.value());
        }
        s.afresh();
        s
    }
    /// A fresh sample, and a fresh counter: no click of the last sample is heard in its window.
    pub fn afresh(&mut self) {
        self.last_halved = self.nuclei.halved().map(Q::new).or(self.last_halved);
        self.nuclei.fresh();
        self.counter = Counts::new(0, crate::rate!(0.), self.counter.window(), false);
    }
    /// Run the sample `dt`; how many nuclei decayed.
    pub fn advance(&mut self, dt: crate::Dt) -> usize {
        let n = if self.coin {
            self.nuclei.advance(dt)
        } else {
            self.nuclei.wait(dt);
            0
        };
        self.counter.feed(n, dt);
        n
    }
    /// Decays a unit of the sample's time (in `R`) the law expects now: λN.
    pub fn activity_law<R: Unit<D = Frequency>>(&self) -> Q<R> {
        kernel::decay_constant::<R>(&self.nuclei) * self.nuclei.left() as f64
    }
    /// The rows, read in the time unit `T` the sample runs in (seconds here; a holder may run
    /// it in minutes or hours): the nuclei left against the decay law, the activity a counter
    /// hears against λN (each a count, with Poisson's spread), and when half had gone against
    /// the half-life.
    fn rows_in<T: Named + Unit<D = Time>, R: Named + Unit<D = Frequency>>(
        &self,
        activity: &'static str,
    ) -> Vec<Observable>
    where
        R::K: Over<T::K>,
    {
        let d = &self.nuclei;
        let left = Count::new("nuclei left", d.left() as u64, "nuclei");
        let law = kernel::half_life::<T>(d);
        // Each nucleus is left with the chance e^(−λt): the count left is binomial.
        let t = kernel::run_time::<T>(d);
        let share = share_left(law, t);
        let window = kernel::window::<T>(&self.counter).max(Q::new(1e-9));
        // The decays the law expects in the last window (since the start, if sooner), a unit
        // of time: each of the N₀ decays in it with the chance the law leaves it at the window's
        // start less at its end, a binomial count. A sample fed nuclei has no one N₀: λN.
        let (expected, spread): (Q<R>, Q<R>) = if d.fed() {
            let e = self.activity_law::<R>();
            (e, (e / window).sqrt().to())
        } else {
            let from = (t - window).max(Q::new(0.));
            let p = (share_left(law, from) - share_left(law, t)).value();
            let n0 = d.count() as f64;
            let per = |count: f64| Q::<R>::from_si(count / window.si());
            (per(n0 * p), per((n0 * p * (1. - p)).sqrt()))
        };
        let mut out = vec![
            if d.fed() {
                left.row()
            } else {
                left.of_trials(d.count() as u64, share.value()).row()
            },
            // A count of events in one window: Poisson, its spread the square root.
            Row::new(activity, kernel::heard::<R>(&self.counter))
                .against(expected)
                .spread(spread)
                .row(),
        ];
        // The nuclei expected left, by growth's own law run backwards (y′ = −λy), and the
        // chance a counter's window hears none of the clicks expected in it, by Poisson's.
        let expected_left = grow(d.count() as f64, -d.rate.per(), d.time());
        out.push(
            Row::new(
                "nuclei expected left, by y′ = −λy",
                Q::<Pure>::new(1.) * expected_left,
            )
            .against(Q::<Pure>::new(1.) * (d.count() as f64) * share.value())
            .row(),
        );
        // In a hundredth of the window, about one click is expected: the chance of none is of a
        // size to see (in the whole window it is e^(−139) at the start).
        let in_part = |rate: Q<R>| rate.si() * window.si() / 100.;
        let none = (-in_part(expected)).exp();
        out.push(
            Row::new(
                "chance a hundredth of a window hears none",
                WHOLE * poisson(in_part(kernel::heard::<R>(&self.counter)), 0),
            )
            .against(WHOLE * none)
            .spread(WHOLE * (none * in_part(spread)))
            .row(),
        );
        if self.model.is_some() && !d.fed() {
            // The decays so far each gave off what the bindings free (the binding energy's own
            // law); apart, the expected decays N₀(1 − e^(−λt)), a binomial count.
            let n0 = d.count() as f64;
            let gone = 1. - share.value();
            let decayed = d.count().saturating_sub(d.left()) as f64;
            let each = each_decay(binding_law);
            out.push(
                Row::new("energy the decays gave off", each_decay(binding) * decayed)
                    .against(each * (n0 * gone))
                    .spread(each * (n0 * gone * (1. - gone)).sqrt())
                    .row(),
            );
        }
        if !d.fed() && d.count() > 0 {
            // When the count crosses N₀/2 is chance too: the count's spread there, √N₀/2,
            // over how fast it falls, λN₀/2, is 1/(λ√N₀). Not half gone yet: past the time
            // run (judged once the law's half-life is passed). An empty sample has no half
            // to lose.
            let spread = law / LN_2 / (d.count().max(1) as f64).sqrt();
            let halved =
                kernel::half_gone::<T>(d).or(self.last_halved.map(|h| Q::<T>::new(1.) * h.value()));
            let row = Row::new("half gone at", halved.unwrap_or(kernel::run_time::<T>(d)));
            let row = row.against(law);
            out.push(match halved {
                Some(_) => row.spread(spread).row(),
                None => row.row().not_by(),
            });
        }
        if let Some(p) = self.model {
            // The half-life by tunnelling, against Gamow's closed form apart, and against the
            // half-life measured, within the factor the model earns: polonium-210's 126
            // neutrons close a shell, which holds its alpha tighter than the model knows.
            out.push(
                Row::new("Po-210's half-life, by tunnelling", p.half_life)
                    .against(p.gamow)
                    .row(),
            );
            if let Some(m) = p.measured {
                out.push(
                    Row::new("Po-210's half-life, as measured", p.half_life)
                        .against(m)
                        .within_factor(EARNED)
                        .row(),
                );
            }
        }
        out
    }
    /// The count against the decay law over the time run so far, its time in `T`.
    fn plot_in<T: Named + Unit<D = Time>>(&self) -> Plot {
        let d = &self.nuclei;
        let end = (d.time().max(1. / d.rate.per().max(1e-9))).max(1e-9) * 1.05;
        let n0 = WHOLE * d.count() as f64;
        let half = kernel::half_life::<T>(d);
        let g = Graph::<T, Pure>::new(
            Axis::new("time", 0., end),
            Axis::new("nuclei left", 0., n0.value().max(1.) * 1.05),
        )
        .measured("left", Trace::Line, kernel::trace::<T>(d), ink::VIOLET);
        if !d.fed() {
            g.law(|t| nuclei_left(n0, half, t)).done()
        } else {
            g.done()
        }
    }
}

/// Where the nuclei start in the scene `nuclei`'s data; two floats each.
pub const NUC_AT: usize = 16;

/// Each unit of `d` as the scene shows it: 1 still there (or `kind` for a holder's own
/// kind), 3 decayed, and how far through the flash of its decay it is (the flat picture's
/// flash, 0.15 of a mean life).
pub fn nucleus_kinds(d: &Decays, kind: u8) -> Vec<(u8, f64)> {
    let flash = 0.15 / d.rate.per().max(1e-9);
    d.units()
        .iter()
        .zip(d.ended())
        .map(|(u, e)| (if u.is_some() { kind } else { 3 }, e / flash))
        .collect()
}

/// The sample in three dimensions: a bead for each nucleus in a square lattice, green while
/// it is there, gold for a daughter, dark once decayed for good; each decay a white flash
/// and a ring; on a lead dish under a counter's tube glowing as `glow` (0 to 1).
pub fn nuclei_solid(kinds: &[(u8, f64)], glow: f64) -> crate::solid::Solid {
    use crate::solid::{Solid, View};
    let n = kinds.len();
    let side = (n as f64).sqrt().ceil().max(1.);
    let gap = (4. / side).min(0.3);
    let mut s = Solid::new(
        "nuclei",
        View {
            at: [0., 0.25, 0.],
            distance: 6.6,
            yaw: 0.45,
            pitch: 0.72,
        },
    );
    s.put(0, n as f32);
    s.put(1, side as f32);
    s.put(2, gap as f32);
    s.put(5, glow.clamp(0., 1.) as f32);
    for (i, (k, f)) in kinds.iter().enumerate() {
        s.put(NUC_AT + 2 * i, f32::from(*k));
        s.put(NUC_AT + 2 * i + 1, f.min(9.) as f32);
    }
    s.spots = vec![Some([0., 0.1, 0.])];
    s
}

impl Model for Sample {
    fn set(&mut self, values: &[f64]) {
        let n = NUCLEI.read(values).value() as usize;
        let rate = match &mut self.model {
            Some(p) => {
                p.days_a_second = DAYS_A_SECOND.read(values);
                self.nuclei.rate
            }
            None => crate::Rate::or_none(LN_2 / HALF_LIFE.read(values).value()),
        };
        if rate != self.nuclei.rate || n != self.nuclei.count() {
            self.nuclei.rate = rate;
            self.nuclei.restart(n);
            self.afresh();
            self.last_halved = None;
        }
    }
    fn switch(&mut self, index: usize, on: bool) {
        if index == 0 && on != self.nuclei.memoryless {
            self.nuclei.memoryless = on;
            self.poke();
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        let scale = self.model.map_or(1., |p| p.days_a_second.value());
        self.advance(dt.at_most(0.1) * scale);
        // Six half-lives, ln 2 / λ each, in the sample's own unit of time.
        if self.nuclei.time() > 6. * LN_2 / self.nuclei.rate.per().max(1e-12) {
            self.afresh();
        }
    }
    fn observables(&self) -> Vec<Observable> {
        // Rows of the activity are counts a unit of the sample's time; the count of nuclei a
        // window, Poisson's.
        match self.nuclei.unit.measure().symbol {
            "h" => self.rows_in::<Hour, PerHour>("ending, last hour"),
            "min" => self.rows_in::<Minute, PerMinute>("ending, last minute"),
            "day" => self.rows_in::<Day, PerDay>("ending, last day"),
            "yr" => self.rows_in::<Year, PerYear>("ending, last year"),
            _ => self.rows_in::<Second, Becquerel>("activity, last second"),
        }
    }
    fn draw(&self, stage: &mut Stage) {
        self.nuclei
            .draw_units(stage, [0.1, 0.12], [1.1, 0.78], [ink::GREEN, ink::DIM]);
        self.counter.draw_strip(stage, 0.88, 0.1, 1.5);
        stage.tag(
            [1.2, 0.2],
            format!("{} {}", crate::short(self.nuclei.time()), self.nuclei.unit),
            ink::INK,
            Anchor::Start,
        );
        stage.tag(
            [1.2, 0.27],
            format!("{} left", self.nuclei.left()),
            ink::GREEN,
            Anchor::Start,
        );
        stage.tag(
            [0.1, 0.83],
            "counter: each decay a click",
            ink::MUTED,
            Anchor::Start,
        );
    }
    fn plot(&self) -> Plot {
        match self.nuclei.unit.measure().symbol {
            "h" => self.plot_in::<Hour>(),
            "min" => self.plot_in::<Minute>(),
            "day" => self.plot_in::<Day>(),
            "yr" => self.plot_in::<Year>(),
            _ => self.plot_in::<Second>(),
        }
    }
    fn poke(&mut self) {
        self.afresh();
        self.last_halved = None;
    }
    fn spots(&self) -> Vec<Option<[f32; 2]>> {
        vec![Some([0.6, 0.45])]
    }
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        vec![("exponential", &self.nuclei)]
    }
    fn solid(&self) -> Option<crate::solid::Solid> {
        // The counter's tube glows as the share of the starting activity it heard last.
        let start = self.nuclei.rate.per() * self.nuclei.count() as f64;
        let glow = self.counter.recent_rate().per() / start.max(1e-9);
        let mut s = nuclei_solid(&nucleus_kinds(&self.nuclei, 1), glow);
        s.flat.tag(
            [0.06, 0.07],
            format!(
                "{} {}; {} left",
                crate::short(self.nuclei.time()),
                self.nuclei.unit,
                self.nuclei.left()
            ),
            ink::GREEN,
            Anchor::Start,
        );
        s.flat.tag(
            [0.06, 0.14],
            format!(
                "counter: {} {}",
                crate::short(self.counter.recent_rate().per()),
                if self.nuclei.unit.measure().symbol == "s" {
                    "Bq".to_string()
                } else {
                    format!("a {}", self.nuclei.unit)
                }
            ),
            ink::WARM,
            Anchor::Start,
        );
        Some(s)
    }
    crate::inside!(switch: nuclei);
    // Through a holder: whether each unit's chance stays the same at every age, the units
    // left where they are.
    fn switch_held(&mut self, index: usize, on: bool) {
        if index == 0 {
            self.nuclei.memoryless = on;
        }
    }
    // In its units: whether a coin is thrown for each at all (the exponential's switch 1, which
    // its own form has and the units do not run).
    fn changed_inside(&mut self, _: usize, _: &[usize], change: crate::Change<'_>) {
        if let crate::Change::Switch { index: 1, on } = change {
            self.coin = on;
        }
    }
}

pub const RADIOACTIVE: crate::Lens = crate::Lens {
    scale: Some(-14),
    formula: Some("radioactive-decay"),
    params: POLONIUM_PARAMS,
    switches: &[Switch::part(
        "no memory",
        "exponential",
        &["nuclei left", "ending, last day", "half gone at"],
    )],
    poke: Some("A fresh sample"),
    ..crate::phys::spine::lens_of("radioactive-decay", "4E", |seed| {
        Box::new(Sample::polonium(seed))
    })
};

#[cfg(test)]
mod tests {
    use super::*;

    /// A sample kept in years (dating's) is read in years, its activity a year.
    #[test]
    fn a_sample_in_years_is_read_in_years() {
        let mut s = Sample::new(1);
        s.nuclei.unit = Given::of::<Year>();
        s.afresh();
        s.advance(crate::dt!(1.));
        let o = s.observables();
        assert!(
            o.iter().any(|r| r.name() == "ending, last year"),
            "{:?}",
            o.iter().map(|r| r.name()).collect::<Vec<_>>()
        );
        let x = s.plot().x;
        assert_eq!(x.unit.symbol, "yr");
    }

    /// An empty sample has no half to lose: past the law's half-life it shows no time half
    /// were gone at.
    #[test]
    fn an_empty_sample_shows_no_half_gone_at() {
        let mut s = Sample::new(1);
        s.nuclei.restart(0);
        s.advance(crate::dt!(10.));
        let names: Vec<_> = s.observables().iter().map(|r| r.name()).collect();
        assert!(!names.contains(&"half gone at"), "{names:?}");
    }

    /// The law of the nuclei started with is drawn for a sample that keeps them (switch taken
    /// away or not: the student sees it fail), never for one fed new nuclei (no one N₀).
    #[test]
    fn the_law_is_drawn_only_for_the_nuclei_started_with() {
        let law = |s: &Sample| s.plot().series.iter().any(|x| x.theory);
        let mut s = Sample::new(1);
        assert!(law(&s));
        s.nuclei.memoryless = false;
        assert!(law(&s));
        s.nuclei.add(1);
        s.nuclei.memoryless = true;
        assert!(!law(&s));
    }

    #[test]
    fn the_counter_hears_the_activity_and_the_half_life_is_kept() {
        let mut s = Sample::new(1);
        s.set(&[6., 1600.]);
        s.advance(crate::dt!(6.));
        let left = s.nuclei.left() as f64;
        assert!((left - 800.).abs() < 70., "{left}");
        // Chemistry 2e, example 21.6 style: after three half-lives an eighth is left.
        let mut s = Sample::new(2);
        s.set(&[6., 1600.]);
        s.advance(crate::dt!(18.));
        assert!((s.nuclei.left() as f64 - 200.).abs() < 45.);
    }

    #[test]
    fn the_activitys_law_is_the_expected_count_whatever_the_count_seen() {
        // Five half-lives in, each seed has left its own few nuclei; the activity heard is judged
        // against the decay law's expected count in the window, the same for every seed (not
        // λ times the nuclei seen, which the decays just heard have lowered), and the counts
        // heard average to it.
        let (mut laws, mut heard) = (Vec::new(), Vec::new());
        for seed in 0..100 {
            let mut s = Sample::new(seed);
            s.set(&[6., 1200.]);
            for _ in 0..30 * 60 {
                s.step(crate::dt!(1. / 60.));
            }
            let rows = s.observables();
            let row = rows.iter().find(|o| o.name() == "activity, last second");
            laws.push(row.and_then(|o| o.predicted()).unwrap_or(f64::NAN));
            heard.push(row.map_or(f64::NAN, |o| o.value()));
        }
        let law = laws.first().copied().unwrap_or(f64::NAN);
        assert!(
            laws.iter().all(|l| (l - law).abs() <= 1e-9 * law.abs()),
            "{laws:?}"
        );
        let mean = heard.iter().sum::<f64>() / heard.len() as f64;
        assert!(
            (mean - law).abs() < 4. * (law / 100.).sqrt(),
            "{mean} {law}"
        );
    }

    #[test]
    fn each_polonium_decay_gives_off_what_the_bindings_free() {
        // Polonium-210's α decay frees 5.407 MeV (the nuclear tables' Q value).
        let q = each_decay(binding).value();
        assert!((q - 5.407).abs() < 0.01, "{q}");
        let mut s = (RADIOACTIVE.make)(3);
        for _ in 0..600 {
            s.step(crate::dt!(1. / 60.));
        }
        let rows = s.observables();
        let row = rows
            .iter()
            .find(|o| o.name() == "energy the decays gave off");
        assert!(row.and_then(|o| o.off()).is_some_and(|off| off <= 0.05));
    }

    #[test]
    fn the_lenss_polonium_decays_at_the_alpha_models_half_life() {
        let s = Sample::polonium(4);
        let Some(p) = s.model else { panic!("Po-210") };
        let e = Emitter::of(84, 210).unwrap_or_else(|| panic!("Po-210"));
        let t: Q<Day> = half_life_of(&e).to();
        // 3.4 days by tunnelling, against 138.4 measured: a factor 40, within the 100 earned.
        assert!((p.half_life.value() / t.value() - 1.).abs() < 1e-12);
        assert!((kernel::half_life::<Day>(&s.nuclei).value() / t.value() - 1.).abs() < 1e-9);
        assert!((3. ..4.).contains(&t.value()), "{t:?}");
        let m = p.measured.map_or(0., |m| m.value());
        assert!((m - 138.376).abs() < 1e-9 && m / t.value() > 30. && m / t.value() < EARNED);
        // Run two days a second for five seconds: ten days, about three half-lives.
        let mut s = (RADIOACTIVE.make)(4);
        s.set(&[2., 1600.]);
        for _ in 0..300 {
            s.step(crate::dt!(1. / 60.));
        }
        let rows = s.observables();
        for name in [
            "Po-210's half-life, by tunnelling",
            "Po-210's half-life, as measured",
            "nuclei left",
        ] {
            let row = rows.iter().find(|o| o.name() == name);
            assert!(
                row.and_then(|o| o.off()).is_some_and(|off| off <= 0.05),
                "{name}"
            );
        }
        let left = rows.iter().find(|o| o.name() == "nuclei left");
        let left = left.map_or(0., |o| o.value());
        assert!(left < 400. && left > 100., "{left}");
    }

    #[test]
    fn nuclei_that_wear_out_leave_the_decay_law() {
        // With memory the chance grows with age: the count leaves N₀e^(−λt).
        let off = |memoryless: bool| {
            let mut s = Sample::new(5);
            s.set(&[6., 1600.]);
            s.switch(0, memoryless);
            for _ in 0..(9. * 60.) as usize {
                s.step(crate::dt!(1. / 60.));
            }
            let rows = s.observables();
            let row = rows.iter().find(|o| o.name() == "nuclei left").copied();
            row.and_then(|o| o.off()).unwrap_or(f64::NAN)
        };
        assert!(off(true) < 0.05, "{}", off(true));
        assert!(off(false) > 0.1, "{}", off(false));
        // The law itself: a half-life halves, two quarter.
        let n = nuclei_left(Q::new(1000.), Q::<Second>::new(6.), Q::new(12.)).value();
        assert!((n - 250.).abs() < 1e-9);
    }
}
