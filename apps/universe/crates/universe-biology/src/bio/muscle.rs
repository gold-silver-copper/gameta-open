use super::refractory::{PULSE, PULSE_FOR};
use crate::bio::action_potential::Spike;
use crate::math::{Method, Stepper};
use crate::units::*;
use crate::{
    Anchor, Axis, Lens, Level, Model, Observable, Param, Plot, Series, Stage, Tape, Trace, ink,
};

/// A nerve driving a muscle: each impulse sets off a twitch, and twitches that come
/// before the last has died away add up.
#[derive(Clone)]
pub struct Muscle {
    pub nerve: Spike,
    /// What an impulse lets loose in the fibre, and the pull that follows it, mN.
    pub pull: Stepper,
    pub rate: f64,
    pub decay: f64,
    pub t: f64,
    pub next: f64,
    pub pulse: f64,
    pub above: bool,
    pub impulses: u32,
    /// The pull summed over time since it settled, and for how long, ms.
    pub sum: f64,
    pub span: f64,
    pub counted: u32,
    pub low: f64,
    pub high: f64,
    pub trace: Tape,
}

pub const MUSCLE_PARAMS: &[Param] = &[
    Param::new("nerve pulses a second", 1., 80., 10.).of::<PerSecond>(),
    Param::new("a twitch dies away in", 20., 120., 60.).of::<Millisecond>(),
];
/// What one impulse adds, mN; how fast the pull follows, ms.
pub const KICK: f64 = 10.;
pub const FOLLOW: f64 = 15.;

impl Muscle {
    pub fn new(seed: u64) -> Self {
        let mut nerve = Spike::new(seed);
        nerve.pulsing = false;
        nerve.stimulus = 0.;
        let mut pull = Stepper::new(vec![0., 0.], crate::step!(0.05), Method::Euler);
        pull.what = (
            "let loose in the fibre",
            crate::units::measure::<crate::units::Millinewton>(),
        );
        Self {
            nerve,
            pull,
            rate: 10.,
            decay: 60.,
            t: 0.,
            next: 5.,
            pulse: 0.,
            above: false,
            impulses: 0,
            sum: 0.,
            span: 0.,
            counted: 0,
            low: f64::INFINITY,
            high: 0.,
            trace: Tape::new(700),
        }
    }
    pub fn force(&self) -> f64 {
        self.pull.y.get(1).copied().unwrap_or(0.)
    }
    /// The law: twitches add, so the mean pull is the pulses a second times one twitch's
    /// kick times how long it lasts.
    pub fn law(&self) -> f64 {
        self.rate * KICK * self.decay / 1000.
    }
    pub fn mean(&self) -> Option<f64> {
        (self.span > 400.).then_some(self.sum / self.span)
    }
    pub fn fresh(&mut self) {
        (self.sum, self.span, self.counted) = (0., 0., 0);
        (self.low, self.high) = (f64::INFINITY, 0.);
        self.t = 0.;
        self.next = 5.;
    }
    /// Run `ms` of the muscle's time.
    pub fn advance(&mut self, ms: crate::Dt) {
        let (t1, t2) = (self.decay, FOLLOW);
        let mut left = crate::bounded(ms, crate::step!(0.05));
        while left.s() > 1e-9 {
            let h = left.at_most(0.05);
            left -= h;
            if self.t >= self.next {
                self.next += 1000. / self.rate;
                self.pulse = PULSE_FOR;
            }
            self.nerve.external = if self.pulse > 0. { PULSE } else { 0. };
            self.pulse -= h.s();
            self.nerve.run(h);
            let v = self.nerve.s.first();
            if v >= 0. && !self.above {
                self.impulses += 1;
                if let Some(c) = self.pull.y.first_mut() {
                    *c += KICK;
                }
                if self.t > 5. * t1 {
                    self.counted += 1;
                }
            }
            self.above = v >= 0.;
            self.pull.advance(h, &|_, y, d| {
                if let ([c, f], [dc, df]) = (y, d) {
                    *dc = -c / t1;
                    *df = (c - f) / t2;
                }
            });
            self.t += h.s();
            if self.t > 5. * t1 {
                let f = self.force();
                self.sum += f * h.s();
                self.span += h.s();
                (self.low, self.high) = (self.low.min(f), self.high.max(f));
            }
        }
        self.trace.push_timed([self.t, self.force()]);
    }
}

impl Model for Muscle {
    fn set(&mut self, values: &[f64]) {
        let v = crate::kit::read(values, MUSCLE_PARAMS);
        if v != [self.rate, self.decay] {
            [self.rate, self.decay] = v;
            self.pull.restart(vec![0., 0.]);
            self.trace.clear();
            self.fresh();
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        // A quarter of a second of the muscle's time a second.
        self.advance(dt.at_most(0.1) * 250.);
    }
    fn observables(&self) -> Vec<Observable> {
        let mut out = vec![Observable::new("pull now", self.force()).of::<Millinewton>()];
        if let Some(m) = self.mean() {
            out.insert(
                0,
                Observable::new("mean pull", m)
                    .of::<Millinewton>()
                    .against(self.law()),
            );
            out.push(
                Observable::new(
                    "impulses the nerve carried, a second",
                    f64::from(self.counted) / self.span * 1000.,
                )
                .of::<PerSecond>()
                .against(self.rate),
            );
            out.push(
                Observable::new("pull's rise and fall", self.high - self.low).of::<Millinewton>(),
            );
        }
        out
    }
    fn draw(&self, stage: &mut Stage) {
        // The nerve from the left, the fibre fattening as it pulls on a spring at the right.
        let f = (self.force() / (self.law().max(KICK) * 1.6)).min(1.) as f32;
        let v = self.nerve.s.first() as f32;
        let lit = ((v + 65.) / 100.).clamp(0., 1.);
        stage.line([0.1, 0.3], [0.45, 0.3], 0.004, ink::heat(lit), 1., lit);
        stage.disc([0.45, 0.3], 0.012, ink::heat(lit), 1., lit);
        let end = 1.15 - 0.2 * f;
        let fat = 0.05 + 0.05 * f;
        stage.rect(
            [0.45, 0.3 - fat],
            [end, 0.3 + fat],
            fat,
            ink::WARM,
            0.9,
            0.3 + 0.5 * f,
        );
        crate::phys::draw_spring(stage, [end, 0.3], [1.45, 0.3], 8, 0.025);
        stage.line([1.45, 0.2], [1.45, 0.4], 0.005, ink::WALL, 1., 0.);
        stage.line([0.1, 0.2], [0.1, 0.4], 0.005, ink::WALL, 1., 0.);
        // Below, the pull over the last while.
        // The last 1.5 s (older at the left edge), up to 1.1 times 1.8 times the law's pull.
        let (t1, top) = (self.t, self.law().max(KICK) * 1.8);
        let fr =
            crate::kit::Frame::in_box([0.1, 0.482], [1.45, 0.9], (t1 - 1500., t1), (0., 1.1 * top));
        let trace = self
            .trace
            .to_vec()
            .into_iter()
            .map(|p| [p[0].max(t1 - 1500.), p[1]]);
        stage.line([0.1, 0.9], [1.45, 0.9], 0.001, ink::WALL, 1., 0.);
        fr.curve(stage, &trace.collect::<Vec<_>>(), 0.003, ink::WARM, 1.);
        let law = fr.at([t1, self.law()])[1];
        stage.line([0.1, law], [1.45, law], 0.0015, ink::INK, 0.6, 0.);
        stage.tag(
            [0.1, 0.1],
            "a nerve, a muscle fibre, a spring it pulls on",
            ink::MUTED,
            Anchor::Start,
        );
        stage.tag(
            [0.1, 0.5],
            "its pull; the rule is the law's mean",
            ink::MUTED,
            Anchor::Start,
        );
    }
    fn plot(&self) -> Plot {
        let pts = self.trace.to_vec();
        let t0 = pts.first().map_or(0., |p| p[0]);
        let t1 = self.t.max(t0 + 1.);
        Plot {
            x: Axis::new("time", t0, t1).of::<crate::units::Millisecond>(),
            y: Axis::new("pull", 0., self.law().max(KICK) * 1.8).of::<crate::units::Millinewton>(),
            series: vec![
                Series::measured("the fibre", Trace::Line, pts, ink::WARM),
                Series::theory("the law's mean", Trace::Level, vec![[0., self.law()]]),
            ],
        }
    }
    fn spots(&self) -> Vec<Option<[f32; 2]>> {
        vec![Some([0.28, 0.3]), Some([0.8, 0.3])]
    }
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        vec![
            ("action-potential", &self.nerve),
            ("small-step", &self.pull),
        ]
    }
    /// One sarcomere of the fibre in three dimensions: its Z-discs drawn in as it pulls, as
    /// many myosin heads bound to the actin, of those the actin reaches, as the share of full
    /// pull; calcium a haze as strong as what is let loose; the nerve's ending lit by its
    /// voltage. `D(0)` the Z-discs' place, `D(1)` let loose over [`PULL_FULL`], `D(2)` the
    /// nerve's voltage, mV, `D(SC_HEADS + h)` head h: 1 bound.
    fn solid(&self) -> Option<crate::solid::Solid> {
        use crate::solid::{Solid, View};
        let mut s = Solid::new(
            "sarcomere",
            View {
                at: [0., 0.1, 0.],
                distance: 4.2,
                yaw: 0.55,
                pitch: 0.3,
            },
        );
        let (share, z) = self.shortening();
        let loose = self.pull.y.first().copied().unwrap_or(0.);
        s.put(0, z as f32);
        s.put(1, (loose / PULL_FULL).clamp(0., 1.) as f32);
        s.put(2, self.nerve.s.first() as f32);
        // The heads the actin reaches: those farther from the M-line than its ends.
        let reach: Vec<usize> = (0..9 * 2 * 2 * SC_K)
            .filter(|h| 0.14 + (h % SC_K) as f64 * 0.055 > z - 1.0 + 0.02)
            .collect();
        let bound = (share * reach.len() as f64).round() as usize;
        for h in 0..9 * 2 * 2 * SC_K {
            s.put(SC_HEADS + h, 0.);
        }
        for k in 0..bound {
            if let Some(h) = reach.get(crate::solid::scattered(k, reach.len())) {
                s.put(SC_HEADS + h, 1.);
            }
        }
        s.key(&[
            (format!("pull {} mN", crate::short(self.force())), ink::WARM),
            (
                format!("{bound} of {} heads in reach bound", reach.len()),
                ink::GOLD,
            ),
            (
                format!("calcium let loose {loose}", loose = crate::short(loose)),
                ink::GREEN,
            ),
        ]);
        s.label([-0.4, 1.7, -0.15], "the nerve", ink::MUTED);
        s.label([z as f32, -0.85, 0.], "Z-disc", ink::MUTED);
        s.spots = vec![Some([-0.25, 0.82, 0.]), Some([0., 0., 0.])];
        Some(s)
    }
    crate::inside!(nerve, pull);
}

/// The pull, and what is let loose, that the sarcomere scene shows as full, mN.
pub const PULL_FULL: f64 = 100.;
/// Where the scene reads each myosin head; heads a half of each of the nine filaments a side.
pub const SC_HEADS: usize = 16;
pub const SC_K: usize = 12;

impl Muscle {
    /// The share of full pull now, and the Z-discs' distance from the M-line it gives: the
    /// fibre shortens against its spring as it pulls.
    pub fn shortening(&self) -> (f64, f64) {
        let share = (self.force() / PULL_FULL).clamp(0., 1.);
        (share, 1.3 - 0.25 * share)
    }
}

pub const MUSCLE: Lens = Lens {
    scale: Some(-3),
    built_from: &["action-potential", "small-step"],
    params: MUSCLE_PARAMS,
    inside: &[crate::Inside::new(
        "action-potential",
        0,
        &["mean pull", "impulses the nerve carried, a second"],
    )],
    ..Lens::new(
        "muscle",
        "A muscle's twitches add up",
        Level::Biology,
        "3B",
        |seed| Box::new(Muscle::new(seed)),
    )
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sarcomere_binds_heads_and_shortens_as_the_model_pulls() {
        let mut m = Muscle::new(2);
        m.set(&[40., 60.]);
        let mut most = 0;
        for _ in 0..60 {
            m.advance(crate::dt!(20.));
            let s = m.solid().unwrap();
            let (share, z) = m.shortening();
            assert_eq!(s.data.first().copied(), Some(z as f32));
            assert_eq!(s.data.get(2).copied(), Some(m.nerve.s.first() as f32));
            let heads = s.data.get(SC_HEADS..).unwrap_or(&[]);
            let bound = heads.iter().filter(|v| **v == 1.).count();
            let reach = (0..9 * 2 * 2 * SC_K)
                .filter(|h| 0.14 + (h % SC_K) as f64 * 0.055 > z - 1.0 + 0.02)
                .count();
            assert_eq!(bound, (share * reach as f64).round() as usize);
            most = most.max(bound);
        }
        assert!(most > 50, "{most}");
    }
    #[test]
    fn twitches_add_to_the_rate_times_one_twitch() {
        let run = |rate: f64| {
            let mut m = Muscle::new(4);
            m.set(&[rate, 60.]);
            m.advance(crate::dt!(2500.));
            (m.mean().unwrap_or(f64::NAN), m.law(), m.high - m.low)
        };
        let (slow, law_slow, ripple_slow) = run(5.);
        let (fast, law_fast, ripple_fast) = run(40.);
        assert!((slow / law_slow - 1.).abs() < 0.08, "{slow} {law_slow}");
        assert!((fast / law_fast - 1.).abs() < 0.08, "{fast} {law_fast}");
        // Faster: more pull, and smoother for its size.
        assert!(fast > 6. * slow && ripple_fast / fast < 0.5 * ripple_slow / slow);
    }
}
