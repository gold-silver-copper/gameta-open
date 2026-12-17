//! Enzymes, molecule by molecule: an enzyme and its substrate meet and part
//! (an equilibrium), and now and then the pair turns the substrate into
//! product. Counted turnovers trace the Michaelis-Menten hyperbola; an
//! inhibitor that takes the same site moves it right.

use crate::Switch;
use crate::chem::{equilibrium::Equilibrium, first_order::PER_MICROMOLAR};
use crate::kit;
use crate::math::MassAction;
use crate::math::Reaction;
use crate::phys::meetings::Meetings;
use crate::units::*;
use crate::{Anchor, Axis, Model, Observable, Param, Plot, Series, Stage, Trace, ink};

/// Enzyme kinds: E, S, ES, P, I, EI.
const E: usize = 0;
const S: usize = 1;
const P: usize = 3;
const I: usize = 4;
/// Enzymes in the volume.
const ENZYMES: u64 = 60;
const KF: f64 = 1.;
const KR: f64 = 10.;
/// The rate's running mean's window, s.
const AVERAGED: f64 = 2.;
/// The inhibitor's binding: on, 1/(µM s); off, 1/s.
pub const KI_ON: f64 = 1.;
pub const KI_OFF: f64 = 5.;

/// The enzymes' grid in three dimensions, columns by rows, and where the shader reads their
/// states.
pub const GRID: [usize; 2] = [10, 6];
pub const SLOTS: usize = 8;
/// The count of molecules that fills every place round the enzymes: 100 µM.
pub const CROWD: f64 = 100. * PER_MICROMOLAR;

#[derive(Clone)]
pub struct Enzyme {
    pub eq: Equilibrium,
    /// Substrate and inhibitor held at these, µM.
    pub s: f64,
    pub i: f64,
    pub kcat: f64,
    /// Product a second, µM/s (a running mean), and at each [S] tried.
    pub v: f64,
    mean: crate::kit::Running,
    pub tried: Vec<[f64; 2]>,
    /// Product made since the start, molecules.
    pub made: u64,
    /// Time since the substrate, kcat or the enzymes' work was last set: the enzymes come to
    /// their steady share holding a substrate from then ([`Enzyme::steady`]).
    pub since: f64,
}

const ENZ_PARAMS: &[Param] = &[
    // The substrate's concentration is the law's a, the turnover its k_cat: one quantity each,
    // the slider and the letter.
    Param::new("[S]", 1., 100., 20.)
        .of::<Micromolar>()
        .log()
        .sym("a"),
    Param::new("turnover kcat", 2., 30., 10.)
        .of::<PerSecond>()
        .sym("k_cat"),
];

impl Enzyme {
    pub fn new(seed: u64) -> Self {
        let m = MassAction::new(
            seed,
            &[
                ("E", ink::WARM),
                ("S", ink::COOL),
                ("ES", ink::GOLD),
                ("P", ink::GREEN),
                ("I", ink::HOT),
                ("EI", ink::PINK),
            ],
            &[ENZYMES, 0, 0, 0, 0, 0],
            vec![
                Reaction::new(&[E, S], &[2], 0.),
                Reaction::new(&[2], &[E, S], 0.),
                Reaction::new(&[2], &[E, P], 10.),
                Reaction::new(&[E, I], &[5], KI_ON / PER_MICROMOLAR),
                Reaction::new(&[5], &[E, I], KI_OFF),
            ],
        );
        // Binding is a meeting: its rate constant comes from the gas beneath, over a barrier
        // of 28.9 kJ/mol at 300 K (about 1 / (µM s)).
        let mut gas = Meetings::new(seed ^ 21);
        gas.advance(crate::dt!(30.));
        let mut eq = Equilibrium::with(m, KF, KR).met(gas, 28.9);
        eq.drained = true;
        let mut e = Self {
            eq,
            s: 20.,
            i: 0.,
            kcat: 10.,
            v: 0.,
            mean: crate::kit::Running::default(),
            tried: Vec::new(),
            made: 0,
            since: 0.,
        };
        e.hold();
        e
    }
    /// Top the substrate and the inhibitor back up to their concentrations; take the product away.
    fn hold(&mut self) {
        let m = &mut self.eq.m;
        for (kind, c) in [(S, self.s), (I, self.i)] {
            let want = (c * PER_MICROMOLAR).round() as i64;
            let now = m.count(kind) as i64;
            m.add(kind, want - now);
        }
        let p = m.count(P) as i64;
        self.made += p as u64;
        m.add(P, -p);
    }
    /// Whether no product has been made yet while the enzymes can make it: no rate measured.
    pub fn unmeasured(&self) -> bool {
        self.made == 0 && self.eq.m.e.reactions.get(2).is_some_and(|r| r.k.per() > 0.)
    }
    /// The time the enzymes take to come to their steady share holding a substrate (and
    /// blocked by the inhibitor) after a change: an enzyme's state returns at
    /// k_f[S] + k_r + k_cat (and at k_i,on[I] + k_i,off for the inhibitor), five of the
    /// slower's times.
    fn steady_after(&self) -> f64 {
        let holding = self.eq.kf() * self.s + KR + self.kcat;
        let blocked = if self.i > 0. {
            KI_ON * self.i + KI_OFF
        } else {
            holding
        };
        5. / holding.min(blocked).max(1e-9)
    }
    /// Whether the enzymes have come to their steady share since the last change.
    pub fn steady(&self) -> bool {
        self.since >= self.steady_after()
    }
    /// The rate row: product a second against the law `law`, waiting while unmeasured or until
    /// a window of the running mean has passed since the enzymes came steady.
    pub fn rate_row(&self, law: f64) -> Observable {
        let row = Observable::new("rate", self.v)
            .of::<MicromolarPerSecond>()
            .against(law);
        let averaged = self.since >= self.steady_after() + AVERAGED;
        row.waiting_if(self.unmeasured() || !averaged)
    }
    pub fn km(&self) -> f64 {
        (KR + self.kcat) / self.eq.kf()
    }
    pub fn vmax(&self) -> f64 {
        self.kcat * ENZYMES as f64 / PER_MICROMOLAR
    }
    /// Michaelis-Menten, with a competitive inhibitor's factor on Km.
    pub fn law(&self, s: f64) -> f64 {
        let ki = KI_OFF / KI_ON;
        self.vmax() * s / (self.km() * (1. + self.i / ki) + s)
    }
    pub fn advance(&mut self, dt: crate::Dt) {
        self.eq.stir(dt);
        let before = self.made;
        let mut left = crate::bounded(dt, crate::step!(0.01));
        while left > crate::Dt::ZERO {
            let h = left.at_most(0.01);
            left -= h;
            self.eq.m.advance(h);
            self.hold();
        }
        let rate = (self.made - before) as f64 / PER_MICROMOLAR / dt.s().max(1e-9);
        // Over about two seconds ([`AVERAGED`]), from the first measurement once the enzymes
        // are steady (not from zero, nor from the climb to it).
        self.since += dt.s();
        if self.steady() {
            self.mean.add(rate, dt, crate::step!(AVERAGED));
        } else {
            self.mean = crate::kit::Running::default();
        }
        self.v = self.mean.value;
        self.eq.record();
    }
    /// The enzymes in three dimensions: each in its place on a grid of [`GRID`], free,
    /// holding a substrate in its site or blocked there by an inhibitor, as many of each as
    /// the model counts; the substrate and the inhibitor around them as dense as their
    /// counts. `D(0)` enzymes, `D(1)` holding, `D(2)` blocked, `D(3)` and `D(4)` the
    /// substrate's and the inhibitor's counts over [`CROWD`], `D(SLOTS + k)` enzyme k's state
    /// (0 free, 1 holding, 2 blocked); with `out` more enzymes put out of work by something
    /// bound away from the site (state 3, after the others): `D(5)` their count.
    pub fn solid_with(&self, out: u64) -> crate::solid::Solid {
        use crate::solid::{Solid, View};
        let m = &self.eq.m;
        let (free, bound, blocked) = (m.count(E), m.count(2), m.count(5));
        let n = free
            .saturating_add(bound)
            .saturating_add(blocked)
            .saturating_add(out) as usize;
        let mut s = Solid::new(
            "enzymes",
            View {
                at: [0., 0.15, 0.15],
                distance: 6.3,
                yaw: 0.5,
                pitch: 0.52,
            },
        );
        s.put(0, n as f32);
        s.put(1, bound as f32);
        s.put(2, blocked as f32);
        s.put(3, (m.count(S) as f64 / CROWD) as f32);
        s.put(4, (m.count(I) as f64 / CROWD) as f32);
        s.put(5, out as f32);
        let runs = [(1., bound), (2., blocked), (3., out)].map(|(v, c)| (v, c as usize));
        s.put_scattered(SLOTS, n, &runs);
        // The enzymes' colours, each with its count.
        let mut key = vec![
            (format!("{free} free"), ink::WARM),
            (format!("{bound} holding a substrate"), ink::GOLD),
        ];
        if out > 0 {
            key.push((format!("{out} put out of work"), ink::VIOLET));
        } else {
            key.push((format!("{blocked} blocked"), ink::PINK));
        }
        s.key(&key);
        s.flat.tag(
            [0.06, 0.93],
            format!("substrate {} µM", crate::short(self.s)),
            ink::COOL,
            Anchor::Start,
        );
        if self.i > 0. {
            s.flat.tag(
                [0.5, 0.93],
                format!("inhibitor {} µM", crate::short(self.i)),
                ink::HOT,
                Anchor::Start,
            );
        }
        s
    }
    fn note(&mut self) {
        let s = self.s;
        self.tried.retain(|p| (p[0] / s - 1.).abs() > 0.04);
        self.tried.push([s, self.v]);
    }
    fn set_rates(&mut self) {
        self.eq.m.e.set_rate(2, self.kcat);
    }
}

impl Model for Enzyme {
    fn set(&mut self, values: &[f64]) {
        let [s, kcat] = crate::kit::read(values, ENZ_PARAMS);
        if kcat != self.kcat {
            self.kcat = kcat;
            self.set_rates();
            self.tried.clear();
            self.since = 0.;
        }
        if s != self.s {
            self.since = 0.;
        }
        self.s = s;
    }
    fn switch(&mut self, index: usize, on: bool) {
        if index == 0 && on != self.eq.drained {
            self.since = 0.;
            self.eq.m.e.set_rate(2, if on { self.kcat } else { 0. });
            self.eq.drained = on;
            self.tried.clear();
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        self.advance(dt.at_most(0.1));
        self.note();
    }
    fn observables(&self) -> Vec<Observable> {
        vec![
            self.rate_row(self.law(self.s)),
            Observable::new("enzymes holding a substrate", self.eq.m.count(2) as f64),
            Observable::new("Km", self.km()).of::<Micromolar>(),
            Observable::new("Vmax", self.vmax()).of::<MicromolarPerSecond>(),
        ]
    }
    fn draw(&self, stage: &mut Stage) {
        // The enzymes in a ring of places: empty, holding a substrate, or blocked.
        let m = &self.eq.m;
        let (free, bound, blocked) = (
            m.count(E) as usize,
            m.count(2) as usize,
            m.count(5) as usize,
        );
        let n = (free + bound + blocked).max(1);
        for k in 0..n {
            let a = std::f32::consts::TAU * k as f32 / n as f32;
            let at = [0.8 + 0.32 * a.cos(), 0.5 + 0.32 * a.sin()];
            let (c, glow) = if k < bound {
                (ink::GOLD, 1.2)
            } else if k < bound + blocked {
                (ink::PINK, 0.6)
            } else {
                (ink::WARM, 0.2)
            };
            stage.ring(at, 0.018, 0.004, c, 1., glow);
            if k < bound {
                stage.disc(at, 0.008, ink::COOL, 1., 0.6);
            }
        }
        // Substrate all around, as many dots as its concentration.
        let dots = (self.s * 6.).min(600.) as usize;
        for k in 0..dots {
            let f = k as f32 * 0.618_034;
            let r = 0.12 + 0.38 * ((k * 7919 % 1000) as f32 / 1000.);
            let a = std::f32::consts::TAU * f.fract();
            stage.disc(
                [0.8 + r * 1.6 * a.cos(), 0.5 + r * a.sin()],
                0.0035,
                ink::COOL,
                0.6,
                0.2,
            );
        }
        kit::note(
            stage,
            format!("{} enzymes; {} holding a substrate", n, bound),
        );
    }
    fn plot(&self) -> Plot {
        Plot {
            x: Axis::new("[S]", 0., 100.).of::<crate::units::Micromolar>(),
            y: Axis::new("rate", 0., self.vmax() * 1.2).of::<crate::units::MicromolarPerSecond>(),
            series: vec![
                Series::measured("counted", Trace::Dots, self.tried.clone(), ink::GOLD),
                Series::law("the law", 0., 100., 80, |s| self.law(s)),
                Series::theory("Vmax", Trace::Level, vec![[0., self.vmax()]]),
            ],
        }
    }
    fn poke(&mut self) {
        self.tried.clear();
    }
    fn spots(&self) -> Vec<Option<[f32; 2]>> {
        vec![Some([0.8, 0.18])]
    }
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        vec![("equilibrium", &self.eq)]
    }
    fn solid(&self) -> Option<crate::solid::Solid> {
        let mut s = self.solid_with(0);
        // The binding and letting go: at one enzyme's site.
        s.spots = vec![Some(site(crate::solid::scattered(0, ENZYMES as usize)))];
        Some(s)
    }
    crate::inside!(eq);
}

pub const ENZYME: crate::Lens = crate::Lens {
    scale: Some(-8),
    built_from: &["equilibrium"],
    formula: Some("michaelis-menten"),
    params: ENZ_PARAMS,
    switches: &[Switch::term("the catalytic step", &["rate"])],
    inside: &[crate::Inside::new("equilibrium", 0, &["rate"])],
    poke: Some("Clear the curve"),
    ..crate::Lens::new(
        "enzyme",
        "Enzymes, turnover by turnover",
        crate::Level::Biology,
        "1A",
        |seed| Box::new(Enzyme::new(seed)),
    )
};

/// Where enzyme `slot`'s site is in the scene (the shader's grid: 0.56 apart, its top 0.2 up).
pub fn site(slot: usize) -> [f32; 3] {
    let [cols, rows] = GRID;
    let (c, r) = ((slot % cols) as f32, (slot / cols) as f32);
    [
        (c - (cols as f32 - 1.) / 2.) * 0.56,
        0.2,
        (r - (rows as f32 - 1.) / 2.) * 0.56,
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Enzymes put out of work in any number are drawn: no count of them overflows.
    #[test]
    fn any_count_put_out_of_work_is_drawn() {
        let s = Enzyme::new(1).solid_with(u64::MAX);
        assert!(!s.data.is_empty());
    }

    #[test]
    fn the_scene_reads_the_counts_the_model_holds() {
        let mut e = Enzyme::new(4);
        e.i = 10.;
        for _ in 0..30 {
            e.step(crate::dt!(0.1));
            let Some(s) = e.solid() else {
                panic!("no solid")
            };
            let m = &e.eq.m;
            let d = |i: usize| s.data.get(i).copied().unwrap_or(-1.);
            assert_eq!(d(0) as u64, m.count(E) + m.count(2) + m.count(5));
            assert_eq!(d(1) as u64, m.count(2));
            assert_eq!(d(2) as u64, m.count(5));
            assert!((f64::from(d(3)) - m.count(S) as f64 / CROWD).abs() < 1e-6);
            assert!((f64::from(d(4)) - m.count(I) as f64 / CROWD).abs() < 1e-6);
            let states = s.data.get(SLOTS..).unwrap_or(&[]);
            assert_eq!(states.len(), ENZYMES as usize);
            let of = |v: f32| states.iter().filter(|x| **x == v).count() as u64;
            assert_eq!(of(1.), m.count(2));
            assert_eq!(of(2.), m.count(5));
            assert_eq!(of(0.), m.count(E));
        }
        // Each enzyme has a place of its own on the grid.
        let n = ENZYMES as usize;
        let mut seen: Vec<usize> = (0..n).map(|k| crate::solid::scattered(k, n)).collect();
        seen.sort_unstable();
        seen.dedup();
        assert_eq!(seen.len(), n);
        assert!(GRID[0] * GRID[1] >= n);
    }

    fn measured(e: &mut Enzyme, s: f64) -> f64 {
        e.s = s;
        e.advance(crate::dt!(3.));
        let before = e.made;
        e.advance(crate::dt!(20.));
        (e.made - before) as f64 / PER_MICROMOLAR / 20.
    }

    #[test]
    fn counted_turnovers_trace_the_michaelis_menten_hyperbola() {
        let mut e = Enzyme::new(1);
        for s in [5., 20., 80.] {
            let v = measured(&mut e, s);
            assert!(
                (v / e.law(s) - 1.).abs() < 0.08,
                "[S] {s}: {v} against {}",
                e.law(s)
            );
        }
        // Km is (kr + kcat) / kf, not the binding constant alone; kf comes from the gas, near 1.
        assert!((e.km() - (KR + e.kcat) / e.eq.kf()).abs() < 1e-9);
        assert!((e.eq.kf() - 1.).abs() < 0.15, "{}", e.eq.kf());
    }

    #[test]
    fn a_competitive_inhibitor_raises_the_apparent_km() {
        let mut e = Enzyme::new(2);
        e.i = 10.;
        let v = measured(&mut e, 20.);
        assert!((v / e.law(20.) - 1.).abs() < 0.1, "{v} {}", e.law(20.));
        let mut free = Enzyme::new(2);
        let v0 = measured(&mut free, 20.);
        assert!(v < 0.8 * v0);
    }

    /// The rate shown from the first second is the rate measured so far, not a mean that
    /// starts from zero: over many runs its average at one second meets the law.
    #[test]
    fn the_running_rate_has_no_start_up_bias() {
        let runs = 40;
        let mut sum = 0.;
        let mut law = 0.;
        for seed in 0..runs {
            let mut e = Enzyme::new(seed);
            e.i = 10.;
            for _ in 0..60 {
                e.step(crate::dt!(1. / 60.));
            }
            sum += e.v;
            law = e.law(e.s);
        }
        let mean = sum / runs as f64;
        assert!((mean / law - 1.).abs() < 0.12, "{mean} against {law}");
    }
}
