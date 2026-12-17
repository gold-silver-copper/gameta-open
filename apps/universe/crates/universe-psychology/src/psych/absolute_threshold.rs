use crate::math::share_below;
use crate::psych::signal_detection::Detection;
use crate::units::*;
use crate::{
    Anchor, Axis, Lens, Level, Model, Observable, Param, Plot, Series, Stage, Switch, Trace, ink,
};
const P: &[Param] = &[
    Param::new("listener sensitivity", 0.8, 2., 1.).word("d′/mPa"),
    Param::new("criterion", 0.8, 2.5, 1.5).word("noise SD"),
];
const ROW: &str = "50% detection amplitude";
const LEVELS: usize = 7;
// The method of constant stimuli: a fixed set of tone amplitudes, each tested many times
// in noise (half the trials hold no tone). The listener's response is the detection part's.
fn amplitude(i: usize) -> f64 {
    0.25 + 0.5 * i as f64
}
/// Where amplitude `i`'s tone is drawn.
fn column(i: usize) -> f32 {
    0.56 + 0.14 * i as f32
}
struct Threshold {
    levels: [Detection; LEVELS],
    settings: [f64; 2],
    on: bool,
    clock: crate::Carry,
}
impl Threshold {
    fn new(seed: u64) -> Self {
        let mut m = Self {
            levels: std::array::from_fn(|i| Detection::new(seed ^ (i as u64 * 104_729 + 3))),
            settings: [1., 1.5],
            on: true,
            clock: crate::Carry::default(),
        };
        m.poke();
        m
    }
    fn hits(&self) -> [f64; LEVELS] {
        std::array::from_fn(|i| self.levels.get(i).map_or(0., Detection::hit_rate))
    }
    // Read off the measured curve: straight lines between neighbouring amplitudes.
    fn crossing(&self) -> f64 {
        let h = self.hits();
        if h.first().is_some_and(|&p| p >= 0.5) {
            return amplitude(0);
        }
        (h.windows(2).enumerate())
            .find_map(|(i, w)| match *w {
                [a, b] if b >= 0.5 && a < 0.5 => Some(amplitude(i) + 0.5 * (0.5 - a) / (b - a)),
                _ => None,
            })
            .unwrap_or(amplitude(LEVELS - 1))
    }
    fn tones(&self) -> f64 {
        self.levels.iter().map(|d| d.hits + d.misses).sum::<f64>() / LEVELS as f64
    }
}
impl Model for Threshold {
    fn set(&mut self, v: &[f64]) {
        let s = crate::kit::read(v, P);
        if s != self.settings {
            self.settings = s;
            self.poke();
        }
    }
    fn poke(&mut self) {
        self.clock = crate::Carry::default();
        let [gain, c] = self.settings;
        for (i, d) in self.levels.iter_mut().enumerate() {
            d.d = gain * amplitude(i);
            d.criterion = c;
            d.clear();
        }
    }
    fn switch(&mut self, i: usize, on: bool) {
        if i == 0 && on != self.on {
            self.on = on;
            self.poke();
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        for _ in 0..crate::kit::trials(&mut self.clock, dt, crate::rate!(60.)) {
            if self.on {
                for d in &mut self.levels {
                    d.trial();
                }
            }
        }
    }
    fn observables(&self) -> Vec<Observable> {
        let [gain, c] = self.settings;
        // Where the tone's mean response meets the criterion, the hit rate is one half.
        let law = c / gain;
        let tones = self.tones();
        let threshold = Observable::new(ROW, self.crossing())
            .of::<Millipascal>()
            .against(law);
        let silent: f64 = self.levels.iter().map(|d| d.alarms + d.rejections).sum();
        let said: f64 = self.levels.iter().map(|d| d.alarms).sum();
        vec![
            // Its chance spread, from the tone trials at each amplitude; none without trials.
            if tones > 0. {
                threshold.spread(0.5 / tones.sqrt() / (gain * crate::math::normal(0., 1.)))
            } else {
                threshold
            },
            // No yes without a tone yet, within chance: none measured.
            Observable::share("yes with no tone", "share", said, silent, share_below(-c)),
            Observable::new("tone trials at each amplitude", self.tones()).word("trials"),
        ]
    }
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        self.levels
            .iter()
            .map(|d| ("signal-detection", d as &dyn Model))
            .collect()
    }
    fn part_mut(&mut self, at: usize) -> Option<&mut dyn Model> {
        self.levels.get_mut(at).map(|d| d as &mut dyn Model)
    }
    /// The listener's ingredients only: its sensitivity and criterion are this lens's sliders.
    fn hand(&self, at: usize) -> Option<crate::Hand> {
        (at < LEVELS).then_some(crate::Hand::Switch)
    }
    // One listener: what is taken away at one amplitude is taken away at every one.
    fn changed_inside(&mut self, _: usize, rest: &[usize], change: crate::Change<'_>) {
        for d in &mut self.levels {
            crate::change_inside(d, rest, change);
        }
        self.poke();
    }
    fn spots(&self) -> Vec<Option<[f32; 2]>> {
        (0..LEVELS)
            .map(|i| Some([0.24 + 0.17 * i as f32, 0.5]))
            .collect()
    }
    fn draw(&self, s: &mut Stage) {
        // The ear the tones reach; then each amplitude's tone as its pressure wave, drawn to
        // scale in mPa, its crest blurred by the listener's noise (one noise SD each way, so
        // narrower the more sensitive the listener), against the criterion it must pass; under
        // each, the share of its trials heard.
        crate::kit::Ear::new([0.025, 0.47], 0.44).draw(s);
        s.tag(
            [0.12, 0.1],
            "Tone detected, at each amplitude",
            ink::COOL,
            Anchor::Start,
        );
        let [gain, c] = self.settings;
        let (axis, k) = (0.48f32, 0.05f32);
        let criterion = axis - k * (c / gain) as f32;
        let noise = k / gain as f32;
        let h = self.hits();
        for (i, p) in h.iter().enumerate() {
            let x = column(i);
            let a = amplitude(i) as f32;
            let col = if *p >= 0.5 { ink::GOLD } else { ink::COOL };
            let crest = axis - k * a;
            s.rect(
                [x - 0.055, crest - noise],
                [x + 0.055, crest + noise],
                0.01,
                ink::MUTED,
                0.22,
                0.,
            );
            let wave: Vec<[f32; 2]> = (0..=48)
                .map(|j| {
                    let t = j as f32 / 48.;
                    [
                        x - 0.055 + 0.11 * t,
                        axis - k * a * (std::f32::consts::TAU * 2. * t).sin(),
                    ]
                })
                .collect();
            s.path(&wave, 0.004, col, 1., 0.3);
            let (m0, m1) = (0.7f32, 0.82f32);
            crate::kit::gauge(s, x, 0.03, [m0, m1], *p as f32, col);
            s.tag(
                [x, m0 - 0.02],
                format!("{} %", crate::short(100. * p)),
                col,
                Anchor::Middle,
            );
            s.tag(
                [x, m1 + 0.045],
                crate::short(amplitude(i)),
                ink::MUTED,
                Anchor::Middle,
            );
        }
        s.line(
            [column(0) - 0.07, axis],
            [column(LEVELS - 1) + 0.07, axis],
            0.002,
            ink::DIM,
            0.8,
            0.,
        );
        s.line(
            [column(0) - 0.07, criterion],
            [column(LEVELS - 1) + 0.07, criterion],
            0.003,
            ink::VIOLET,
            1.,
            0.3,
        );
        s.tag(
            [column(0) - 0.07, criterion - 0.03],
            "criterion",
            ink::VIOLET,
            Anchor::Start,
        );
        let at = column(0) + (column(1) - column(0)) * ((self.crossing() - 0.25) / 0.5) as f32;
        s.line([at, 0.84], [at, 0.66], 0.004, ink::GREEN, 1., 0.4);
        s.tag(
            [0.12, 0.92],
            "Tone amplitude (mPa)",
            ink::MUTED,
            Anchor::Start,
        );
        // Across from the title, where nothing is drawn (beside the amplitudes it met the bars).
        s.tag(
            [1.5, 0.1],
            format!("Measured threshold {} mPa", crate::short(self.crossing())),
            ink::GREEN,
            Anchor::End,
        );
    }
    fn plot(&self) -> Plot {
        let [gain, c] = self.settings;
        let h = self.hits();
        Plot {
            x: Axis::new("tone amplitude", 0., 3.5).of::<crate::units::Millipascal>(),
            y: Axis::new("tone detected", 0., 1.).word("share"),
            series: vec![
                Series::law("normal response past the criterion", 0., 3.5, 70, |a| {
                    share_below(gain * a - c)
                }),
                Series::measured(
                    "detected",
                    Trace::Dots,
                    h.iter()
                        .enumerate()
                        .map(|(i, &p)| [amplitude(i), p])
                        .collect(),
                    ink::GOLD,
                ),
            ],
        }
    }
}
pub const LENS: Lens = Lens {
    scale: Some(0),
    params: P,
    built_from: &["signal-detection"],
    switches: &[Switch::part("noisy listener", "signal-detection", &[ROW])],
    poke: Some("Test again"),
    ..Lens::new(
        "absolute-threshold",
        "Absolute threshold by constant stimuli",
        Level::Psychology,
        "6A",
        |seed| Box::new(Threshold::new(seed)),
    )
};
#[cfg(test)]
mod tests {
    use super::*;
    /// The listener's noise taken away inside it at one amplitude is gone at every one.
    #[test]
    fn the_listener_is_reached_inside_it() {
        let mut t = Threshold::new(3);
        let off = crate::Change::Switch {
            index: 0,
            on: false,
        };
        assert!(crate::change_inside(&mut t, &[2], off));
        assert!(t.levels.iter().all(|d| !d.noisy));
    }
    #[test]
    fn a_switch_already_in_that_state_does_not_test_again() {
        let mut t = Threshold::new(4);
        for _ in 0..20 {
            t.step(crate::dt!(0.1));
        }
        let tones = t.tones();
        assert!(tones > 0.);
        t.switch(0, true);
        assert_eq!(t.tones(), tones);
        t.switch(0, false);
        assert_eq!(t.tones(), 0.);
    }
    #[test]
    fn the_half_way_amplitude_moves_with_the_criterion_over_the_sensitivity() {
        let mut m = Threshold::new(29);
        let mut found = Vec::new();
        for s in [[1., 1.5], [2., 1.5], [1., 2.5]] {
            m.set(&s);
            for _ in 0..1500 {
                m.step(crate::dt!(0.1));
            }
            found.push(m.crossing());
        }
        // Doubling sensitivity halves the threshold; a stricter criterion raises it.
        assert!((found[0] - 1.5).abs() < 0.06, "{found:?}");
        assert!((found[1] / found[0] - 0.5).abs() < 0.04, "{found:?}");
        assert!((found[2] - 2.5).abs() < 0.08, "{found:?}");
    }
    #[test]
    fn each_tone_shows_its_heard_share_and_the_criterion_sits_at_the_law() {
        let mut m = Threshold::new(3);
        for _ in 0..100 {
            m.step(crate::dt!(0.1));
        }
        let mut stage = Stage::default();
        m.draw(&mut stage);
        let text: Vec<&str> = stage.tags.iter().map(|t| t.text.as_str()).collect();
        for p in m.hits() {
            assert!(text.contains(&format!("{} %", crate::short(100. * p)).as_str()));
        }
        let criterion = stage
            .tags
            .iter()
            .find(|t| t.text == "criterion")
            .map(|t| t.at[1]);
        let [gain, c] = m.settings;
        assert_eq!(criterion, Some(0.48 - 0.05 * (c / gain) as f32 - 0.03));
    }
}
