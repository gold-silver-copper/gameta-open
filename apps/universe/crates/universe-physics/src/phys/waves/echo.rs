use crate::kit::{self, Graph};
use crate::math::Field;
use crate::math::functions::exp;
use crate::math::number::ratio;
use crate::phys::waves::sound_speed_of;
use crate::units::*;
use crate::{
    Anchor, Axis, Lens, Model, Observable, Param, Plot, Range, Row, Slider, Stage, Tape, Trace, ink,
};

/// A pulse of sound sent into the body: it comes back from a boundary, and the time it
/// takes tells how deep the boundary is.
#[derive(Clone)]
pub struct Echo {
    /// The tissue: a string of pieces, the pulse sent in at its near end.
    pub tissue: Field,
    pub depth: Q<Centimetre>,
    /// The speed of sound in the tissue set: what the depth is read with, and the law's.
    pub sound: Q<MetrePerSecond>,
    /// The speed the pulse goes at: the tissue's √(B/ρ) by sound's own law.
    pub goes: Q<MetrePerSecond>,
    /// When the pulse passed the listening place going in, and coming back, s.
    out: Option<Q<Second>>,
    back: Option<Q<Second>>,
    /// The strongest shift the pulse going in made at the listening place (string lengths).
    pub peak: Q<Pure>,
    /// The strongest sound heard since the echo could first be back, and when.
    best: (f64, f64),
    pub heard: Tape,
    /// The time the finished run has rested before the next pulse.
    pub rest: Q<Second>,
    /// Whether the wave equation steps the tissue (each piece pulled by its neighbours);
    /// taken away, the pulse never leaves the probe.
    pub waves: bool,
    /// The strongest sound the last finished run heard back (string lengths).
    last: Option<Q<Pure>>,
}

/// The sliders, each in its unit.
const DEPTH: Slider<Centimetre> =
    Slider::new(0, Range::new("boundary's depth", 2., 20., 6.).sym("d"));
const SOUND: Slider<MetrePerSecond> = Slider::new(
    1,
    Range::new("speed of sound in the tissue", 1400., 1600., 1500.).sym("v"),
);
/// How long a finished run rests before the next pulse.
const RESTS: Q<Second> = Q::new(1.5);
/// The deepest boundary the plot reaches.
const DEEPEST: Q<Centimetre> = Q::new(21.);

/// The tissue's density, kg/m³ (soft tissue): its stiffness is what makes sound go at the
/// speed set, B = ρ·v².
const TISSUE: f64 = 1060.;

/// The speed sound goes at in the tissue where it goes at `v` as set: its stiffness B = ρ·v²
/// and density ρ, through sound's own law √(B/ρ).
fn going(v: Q<MetrePerSecond>) -> Q<MetrePerSecond> {
    let stiff = TISSUE * v.value() * v.value();
    // The law's number, in metres a second (SI by construction).
    Q::from_si(sound_speed_of(stiff, TISSUE))
}

/// An echo from a boundary at depth `d` comes back after 2d/v.
pub fn echo_time(d: Q<Centimetre>, v: Q<MetrePerSecond>) -> Q<Microsecond> {
    (d / v * 2.).to()
}

pub const ECHO_PARAMS: &[Param] = &[DEPTH.param, SOUND.param];
/// Where along the string the listening is done; the string beyond is the tissue.
pub const SKIN: f64 = 0.1;
/// The height of the pulse the probe sends, in the string's lengths.
pub const PULSE: f64 = 0.02;

impl Echo {
    pub(crate) fn new() -> Self {
        let mut e = Self {
            tissue: Field::new(1.),
            depth: DEPTH.start(),
            sound: SOUND.start(),
            goes: going(SOUND.start()),
            out: None,
            back: None,
            peak: Q::new(0.),
            best: (0., 0.),
            heard: Tape::new(700),
            rest: Q::new(0.),
            waves: true,
            last: None,
        };
        e.again();
        e
    }
    /// The string's speed, in its own lengths a second: the tissue is 0.9 of it.
    pub fn speed(&self) -> f64 {
        let lengths: Q<PerSecond> = (self.goes / self.depth * (1. - SKIN)).to();
        lengths.value()
    }
    pub fn again(&mut self) {
        if self.over() {
            // The kernel's height, in string lengths: a pure number (SI by construction).
            self.last = Some(Q::from_si(self.best.0));
        }
        self.tissue = Field::new(self.speed());
        (self.out, self.back, self.peak, self.rest) = (None, None, Q::new(0.), Q::new(0.));
        self.best = (0., 0.);
        self.heard.clear();
    }
    /// The time from the pulse passing going in to the echo passing (the string's time is in
    /// seconds).
    pub fn took(&self) -> Option<Q<Microsecond>> {
        Some((self.back? - self.out?).to())
    }
    /// Whether the run is over: the echo has had time to come back and pass.
    pub fn over(&self) -> bool {
        self.tissue.time >= 2.6 / self.speed()
    }
    /// The depth read off the echo, cm.
    pub fn read(&self) -> Option<f64> {
        self.depth_read().map(Q::value)
    }
    /// The same, as a quantity: v t / 2.
    pub fn depth_read(&self) -> Option<Q<Centimetre>> {
        Some((self.sound * self.took()? / 2.).to())
    }
    /// Run `dt` seconds of the tissue's time.
    pub fn advance(&mut self, dt: crate::Dt) {
        let c = self.speed();
        let (centre, wide) = (0.12 / c, 0.03 / c);
        // Tissue of no speed (or none a number holds) carries nothing.
        let Some(step) = crate::Step::new(0.25 / c / 240.) else {
            return;
        };
        let (h, mut left) = (step.dt(), crate::bounded(dt, step));
        while left.s() > 0. {
            left -= h;
            if self.waves {
                // The probe's pulse, a bump PULSE·e^(−x·x) (the exponential's own).
                self.tissue.advance(h, |t| {
                    let x = (t - centre) / wide;
                    Some(PULSE * exp(-x * x))
                });
            } else {
                self.tissue.time += h.s();
            }
            let (t, u) = (self.tissue.time, self.tissue.at(SKIN).abs());
            // The pulse going in passes first; what passes after the string's far end has
            // had time to answer is the echo.
            let first = t < 0.6 / c;
            if first && u > self.peak.value() {
                (self.peak, self.out) = (Q::from_si(u), Some(Q::from_si(t)));
            }
            if t > 1.2 / c && self.back.is_none() {
                if u > self.best.0 {
                    self.best = (u, t);
                } else if self.best.0 > 0.2 * self.peak.value() && u < 0.5 * self.best.0 {
                    // Past its strongest: that was the echo.
                    self.back = Some(Q::from_si(self.best.1));
                }
            }
        }
        self.heard
            .push_timed([self.tissue.time * 1e6, self.tissue.at(SKIN) * 1000.]);
    }
}

/// The tissue's scene: the boundary's depth drawn (whatever the depth set), the block's half
/// width, how many places down the sound is given at, and the shift the strongest colour
/// stands for (in the string's lengths).
pub const TISSUE_DEEP: f64 = 1.4;
pub const TISSUE_WIDE: f64 = 0.7;
pub const TISSUE_PLACES: usize = 64;
pub const TISSUE_SHIFT: f64 = 0.012;

impl Echo {
    /// The probe on the tissue in three dimensions: the sound in the tissue on the cut face,
    /// gold or blue as the model pushes each piece one way or the other, from the skin down
    /// to the boundary; the probe's face lit as loud as it hears now.
    pub fn solid_state(&self) -> crate::solid::Solid {
        use crate::solid::{Solid, View};
        let mut s = Solid::new(
            "tissue",
            View {
                at: [0., -0.55, 0.],
                distance: 3.6,
                yaw: 0.45,
                pitch: 0.25,
            },
        );
        s.put(0, TISSUE_DEEP as f32);
        s.put(1, TISSUE_WIDE as f32);
        s.put(2, TISSUE_PLACES as f32);
        s.put(3, (self.tissue.at(SKIN).abs() / PULSE) as f32);
        for i in 0..TISSUE_PLACES {
            let x = SKIN + (1. - SKIN) * i as f64 / (TISSUE_PLACES - 1) as f64;
            s.put(
                16 + i,
                (self.tissue.at(x) / TISSUE_SHIFT).clamp(-1., 1.) as f32,
            );
        }
        let w = TISSUE_WIDE as f32;
        s.label(
            [w + 0.1, -(TISSUE_DEEP as f32), w],
            format!("boundary {} cm deep", crate::short(self.depth.value())),
            ink::WARM,
        );
        s.label([w + 0.1, 0., w], "skin", ink::DIM);
        kit::note(
            &mut s.flat,
            "the probe, the tissue cut open, a boundary inside; gold and blue: the tissue pushed each way",
        );
        s.spots = vec![Some([0., -(TISSUE_DEEP as f32) * 0.5, w])];
        s
    }
}

impl Model for Echo {
    fn set(&mut self, values: &[f64]) {
        let v = (DEPTH.read(values), SOUND.read(values));
        if v != (self.depth, self.sound) {
            (self.depth, self.sound) = v;
            self.goes = going(self.sound);
            self.again();
            self.last = None;
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        let dt = dt.at_most(0.1);
        if !self.over() {
            // There and back in about four seconds.
            self.advance(dt * 2.6 / self.speed() / 4.);
        } else {
            self.rest = self.rest + Q::<Second>::from_si(dt.s());
            if self.rest > RESTS {
                self.again();
            }
        }
    }
    fn observables(&self) -> Vec<Observable> {
        let (depth, sound) = (self.depth, self.sound);
        let mut out = Vec::new();
        if let Some(took) = self.took() {
            out.push(
                Row::new("echo comes back after", took)
                    .against(echo_time(depth, sound))
                    .row(),
            );
        }
        if let Some(d) = self.depth_read() {
            out.push(Row::new("depth read off the echo", d).against(depth).row());
        }
        // The strongest heard back over the pulse sent, the ratio's own (the last run's, or
        // this one's so far): a pure number (SI by construction).
        let heard = self.last.map_or(self.best.0, Q::value);
        let share = Q::<Pure>::from_si(ratio(heard, PULSE));
        if let Some(h) = self.last.map(|_| share) {
            // A boundary that holds the tissue still sends all of the pulse back: the
            // strongest heard after the pulse went in, against the height sent.
            out.push(
                Row::new("last echo's height, of the pulse sent", h)
                    .against(Q::new(1.))
                    .row(),
            );
        }
        out.push(
            Row::new(
                "time",
                // The kernel's number, in seconds (SI by construction).
                Q::<Second>::from_si(self.tissue.time).to::<Microsecond>(),
            )
            .row(),
        );
        out
    }
    fn switch(&mut self, index: usize, on: bool) {
        if index == 0 && on != self.waves {
            self.waves = on;
            self.again();
            self.last = None;
        }
    }
    fn draw(&self, stage: &mut Stage) {
        // The probe on the skin at the left, the tissue, the boundary at the right; the
        // sound as bright bands where the tissue is shifted.
        let at = |x: f64| 0.2 + 1.2 * ((x - SKIN) / (1. - SKIN)) as f32;
        kit::wash(stage, [at(SKIN), 0.25], [at(1.), 0.6], ink::WARM, 0.25);
        kit::block(stage, [at(1.), 0.2], [at(1.) + 0.1, 0.65], ink::WARM, 0.);
        // The sound in the tissue: the tissue pushed one way warm, the other cool, as far as
        // the model shifts each piece.
        let pts = self.tissue.points();
        kit::Field {
            min: [at(SKIN), 0.26],
            max: [at(1.), 0.59],
            cell: [0.005, 0.33],
            color: ink::GOLD,
            low: Some(ink::COOL),
        }
        .draw(stage, |q| {
            let x = SKIN + f64::from((q[0] - 0.2) / 1.2) * (1. - SKIN);
            let i = pts.partition_point(|p| p[0] < x);
            pts.get(i.min(pts.len().saturating_sub(1)))
                .map_or(0., |p| (p[1] / 0.012).clamp(-1., 1.) as f32)
        });
        // The probe pressed to the skin, its cable.
        kit::block(stage, [0.08, 0.33], [at(SKIN), 0.52], ink::MUTED, 0.);
        stage.path(
            &[[0.08, 0.43], [0.04, 0.43], [0.04, 0.2]],
            kit::pen::LINE,
            ink::DIM,
            1.,
            0.,
        );
        stage.tag(
            [at(1.) + 0.1, 0.71],
            format!("boundary {} cm deep", crate::short(self.depth.value())),
            ink::WARM,
            Anchor::End,
        );
        // Under it, what the probe hears over time.
        let pts = self.heard.to_vec();
        let end = 2.6 / self.speed() * 1e6;
        let trace: Vec<[f32; 2]> = pts
            .iter()
            .map(|p| [0.2 + 1.2 * (p[0] / end) as f32, 0.82 - 0.004 * p[1] as f32])
            .collect();
        stage.line([0.2, 0.82], [1.4, 0.82], 0.001, ink::WALL, 1., 0.);
        stage.path(&trace, 0.0025, ink::GOLD, 1., 0.4);
        stage.tag(
            [0.1, 0.12],
            "the probe, the tissue, a boundary inside",
            ink::MUTED,
            Anchor::Start,
        );
        stage.tag(
            [0.2, 0.95],
            "what the probe hears",
            ink::MUTED,
            Anchor::Start,
        );
    }
    fn plot(&self) -> Plot {
        let v = self.sound;
        let pts: Vec<_> = self.took().map(|t| (self.depth, t)).into_iter().collect();
        let top = echo_time(DEEPEST, v);
        Graph::<Centimetre, Microsecond>::new(
            Axis::new("boundary's depth", 0., 21.),
            Axis::new("echo comes back after", 0., top.value()),
        )
        .measured("heard", Trace::Dots, pts, ink::GOLD)
        .law(|d| echo_time(d, v))
        .done()
    }
    fn poke(&mut self) {
        self.again();
    }
    fn spots(&self) -> Vec<Option<[f32; 2]>> {
        vec![Some([0.8, 0.42])]
    }
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        vec![("wave-equation", &self.tissue)]
    }
    crate::inside!(tissue);
    fn solid(&self) -> Option<crate::solid::Solid> {
        Some(self.solid_state())
    }
}

pub const ECHO: Lens = Lens {
    scale: Some(-2),
    params: ECHO_PARAMS,
    switches: &[crate::Switch::part(
        "the neighbours' pull",
        "wave-equation",
        &["last echo's height, of the pulse sent"],
    )],
    poke: Some("Another pulse"),
    ..crate::phys::spine::lens_of("echo", "4D", |_| Box::new(Echo::new()))
};

#[cfg(test)]
mod tests {
    use super::*;
    /// A run of no time hears nothing more.
    #[test]
    fn a_run_of_no_time_hears_nothing_more() {
        let mut e = Echo::new();
        e.advance(crate::dt!(1e-6));
        let n = e.heard.len();
        e.advance(crate::dt!(0.));
        assert_eq!(e.heard.len(), n);
    }
    #[test]
    fn an_echo_comes_back_after_twice_the_depth_over_the_speed() {
        for depth in [3., 6., 15.] {
            let mut e = Echo::new();
            e.set(&[depth, 1500.]);
            e.advance(crate::Dt::new(2.6 / e.speed()).unwrap());
            let read = e.read().unwrap_or(f64::NAN);
            assert!((read / depth - 1.).abs() < 0.03, "{depth}: {read}");
            // A held boundary sends all of the pulse back (less the ~4 % the grid's stepping
            // spreads out of a pulse seven pieces wide over its 1.8 lengths of travel).
            assert!(
                (e.best.0 / PULSE - 1.).abs() < 0.05,
                "{depth}: {}",
                e.best.0
            );
        }
        // The cut face shows the tissue's shift at every place from the skin to the boundary.
        let mut e = Echo::new();
        e.advance(crate::Dt::new(1. / e.speed()).unwrap());
        let s = e.solid_state();
        let d = |i: usize| f64::from(s.data.get(i).copied().unwrap_or(f32::NAN));
        for i in 0..TISSUE_PLACES {
            let x = SKIN + (1. - SKIN) * i as f64 / (TISSUE_PLACES - 1) as f64;
            let want = (e.tissue.at(x) / TISSUE_SHIFT).clamp(-1., 1.);
            assert!((d(16 + i) - want).abs() < 1e-5);
        }
        assert!((0..TISSUE_PLACES).any(|i| d(16 + i).abs() > 0.5));
        // Without the wave equation stepping the tissue, nothing reaches the listening place.
        let mut still = Echo::new();
        still.switch(0, false);
        still.advance(crate::Dt::new(2.6 / still.speed()).unwrap());
        assert!(still.over() && still.back.is_none() && still.best.0 == 0.);
    }
}
