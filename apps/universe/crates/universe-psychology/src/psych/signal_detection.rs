//! Above biology: a listener deciding whether a faint tone was there (the
//! sense's response is noisy; with a criterion, hits and false alarms follow
//! from two normal laws), and a town where infection passes when people meet
//! (chance meetings among counted people: the epidemic's curve and its final
//! size).

use crate::algebra::ensemble;
use crate::kit;
use crate::math::{Gaussian, share_below, z_of_share};
use crate::{
    Anchor, Axis, Dice, Lens, Model, Observable, Param, Plot, Series, Stage, Switch, Trace, curve,
    ink,
};

/// Trials of a faint tone: some with it, some without; a response each, and a yes or no.
#[derive(Clone)]
pub struct Detection {
    pub noise: Gaussian,
    pub signal: Gaussian,
    pub d: f64,
    pub criterion: f64,
    pub hits: f64,
    pub misses: f64,
    pub alarms: f64,
    pub rejections: f64,
    pub clock: crate::Carry,
    pub tried: Vec<[f64; 2]>,
    pub dice: Dice,
    pub last: Option<(bool, f64)>,
    /// The response varies by chance (the Gaussian); off, it is the tone's strength alone.
    pub noisy: bool,
}

pub const SDT_PARAMS: &[Param] = &[
    Param::new("how strong the tone, d′", 0., 3., 1.5),
    Param::new("criterion", -1.5, 3., 0.75),
];

/// The responses each kind of trial keeps, its last.
const KEPT: usize = 3000;

impl Detection {
    pub fn new(seed: u64) -> Self {
        Self {
            noise: Gaussian {
                values: crate::Tape::new(KEPT),
                ..Gaussian::fed(("response", crate::units::Given::of::<crate::units::Pure>()))
            },
            signal: Gaussian {
                values: crate::Tape::new(KEPT),
                ..Gaussian::fed(("response", crate::units::Given::of::<crate::units::Pure>()))
            },
            d: 1.5,
            criterion: 0.75,
            hits: 0.,
            misses: 0.,
            alarms: 0.,
            rejections: 0.,
            clock: crate::Carry::default(),
            tried: Vec::new(),
            dice: Dice::new(seed),
            last: None,
            noisy: true,
        }
    }
    pub fn clear(&mut self) {
        self.clock = crate::Carry::default();
        (self.hits, self.misses, self.alarms, self.rejections) = (0., 0., 0., 0.);
        self.noise.values.clear();
        self.signal.values.clear();
    }
    pub fn trial(&mut self) {
        let present = self.dice.chance(0.5);
        let shift = if present { self.d } else { 0. };
        let x = if self.noisy { self.dice.normal() } else { 0. } + shift;
        let yes = x > self.criterion;
        match (present, yes) {
            (true, true) => self.hits += 1.,
            (true, false) => self.misses += 1.,
            (false, true) => self.alarms += 1.,
            (false, false) => self.rejections += 1.,
        }
        // Each law's part sees its own responses about its own middle.
        let g = if present {
            &mut self.signal
        } else {
            &mut self.noise
        };
        g.values.push(x - shift);
        g.sigma = 1.;
        self.last = Some((present, x));
    }
    pub fn hit_rate(&self) -> f64 {
        self.hits / (self.hits + self.misses).max(1.)
    }
    pub fn alarm_rate(&self) -> f64 {
        self.alarms / (self.alarms + self.rejections).max(1.)
    }
}

/// Where the two laws' middle (d/2) stands across the picture, and the width of a unit of
/// response: the scale the picture draws and the pointer reads.
const MIDDLE: f64 = 1.05;
const UNIT: f64 = 0.09;

impl Detection {
    /// The two laws of the response, the counted responses under them, the criterion.
    fn draw_laws(&self, stage: &mut Stage) {
        let d = self.d;
        let to_x = |x: f64| (MIDDLE + (x - d / 2.) * UNIT) as f32;
        // Densities 0..0.5 over the 70 bins of 0.15 from −3.5, standing on 0.85.
        let fr = kit::Frame::in_box([to_x(-3.5), 0.15], [to_x(7.), 0.85], (-3.5, 7.), (0., 0.5));
        for (g, shift, color) in [
            (&self.noise, 0., ink::COOL),
            (&self.signal, self.d, ink::PINK),
        ] {
            let shifted: Vec<f64> = g.values.iter().map(|v| v + shift).collect();
            let bars = ensemble::density_bars(&shifted, -3.5, 7., 70);
            fr.bars(stage, &bars, 0.15, color, 0.35);
            let law = curve(-3.5, 6.5, 120, |x| crate::math::normal(x - shift, 1.));
            fr.curve(stage, &law, 0.003, color, 0.9);
        }
        let cx = to_x(self.criterion);
        stage.line([cx, 0.2], [cx, 0.9], 0.004, ink::GOLD, 1., 0.8);
        stage.tag(
            [cx + 0.01, 0.22],
            "yes to the right",
            ink::GOLD,
            Anchor::Start,
        );
        stage.tag(
            [0.62, 0.07],
            "blue: no tone; pink: a tone",
            ink::MUTED,
            Anchor::Start,
        );
        if let Some((present, x)) = self.last {
            let c = if present { ink::PINK } else { ink::COOL };
            stage.disc([to_x(x), 0.9], 0.012, c, 1., 1.5);
        }
    }
}

impl Model for Detection {
    fn set(&mut self, values: &[f64]) {
        let [d, c] = kit::read(values, SDT_PARAMS);
        if d != self.d {
            self.tried.clear();
        }
        if (d, c) != (self.d, self.criterion) {
            (self.d, self.criterion) = (d, c);
            self.clear();
        }
    }
    fn switch(&mut self, index: usize, on: bool) {
        if index == 0 && on != self.noisy {
            self.noisy = on;
            self.tried.clear();
            self.clear();
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        for _ in 0..kit::trials(&mut self.clock, dt, crate::rate!(120.)) {
            self.trial();
        }
        if self.hits + self.misses > 50. {
            let p = [self.alarm_rate(), self.hit_rate()];
            self.tried.retain(|q| (q[0] - p[0]).abs() > 0.03);
            self.tried.push(p);
        }
    }
    fn observables(&self) -> Vec<Observable> {
        let (h, f) = (self.hit_rate(), self.alarm_rate());
        // None of a kind of answer yet, within chance: none measured.
        let (tones, silences) = (self.hits + self.misses, self.alarms + self.rejections);
        let (hit_law, alarm_law) = (
            1. - share_below(self.criterion - self.d),
            1. - share_below(self.criterion),
        );
        // A share of a few trials is not yet spread as the bell its spread describes: scored
        // once n·p(1 − p) ≥ 5, the binomial's usual rule for that; d′ once both shares are.
        let few = |n: f64, p: f64| n * p * (1. - p) < 5.;
        let spread = |n: f64, p: f64| (p * (1. - p) / n.max(1.)).sqrt();
        let (few_tones, few_silences) = (few(tones, hit_law), few(silences, alarm_law));
        // d′ scatters as the two z's do: each share's spread times z's slope there.
        let slope = |p: f64| (z_of_share(p + 1e-4) - z_of_share(p - 1e-4)) / 2e-4;
        let d_spread = (slope(hit_law) * spread(tones, hit_law))
            .hypot(slope(alarm_law) * spread(silences, alarm_law));
        vec![
            Observable::new("hits", h)
                .word("share")
                .against(hit_law)
                .spread(spread(tones, hit_law))
                .waiting_if(few_tones),
            Observable::new("false alarms", f)
                .word("share")
                .against(alarm_law)
                .spread(spread(silences, alarm_law))
                .waiting_if(few_silences),
            Observable::new("d′ from the answers", z_of_share(h) - z_of_share(f))
                .against(self.d)
                .spread(d_spread)
                .waiting_if(few_tones || few_silences),
            Observable::new(
                "trials",
                self.hits + self.misses + self.alarms + self.rejections,
            ),
        ]
    }
    fn draw(&self, stage: &mut Stage) {
        self.draw_laws(stage);
        // The listener in headphones: the last trial's tone (or none) in the ear cups, and the
        // answer it gave, yes when its response passed the criterion.
        let skin = [0.85, 0.68, 0.55];
        let head = [0.3f32, 0.42f32];
        stage.rect(
            [0.2, 0.55],
            [0.4, 0.8],
            0.06,
            kit::shade(ink::COOL, 0.45),
            1.,
            0.,
        );
        stage.rect(
            [0.27, 0.5],
            [0.33, 0.58],
            0.01,
            kit::shade(skin, 0.15),
            1.,
            0.,
        );
        stage.disc(head, 0.11, skin, 1., 0.);
        stage.disc([head[0] + 0.105, head[1] + 0.02], 0.02, skin, 1., 0.);
        stage.disc(
            [head[0] - 0.02, head[1] - 0.06],
            0.09,
            [0.3, 0.22, 0.18],
            1.,
            0.,
        );
        stage.disc(
            [head[0] + 0.06, head[1] - 0.01],
            0.008,
            [0.1, 0.08, 0.08],
            1.,
            0.,
        );
        // The headphones: a band over the head, a cup on the ear.
        let band: Vec<[f32; 2]> = (0..=24)
            .map(|i| {
                let a = std::f32::consts::PI * (1.05 + 0.9 * i as f32 / 24.);
                [head[0] + 0.125 * a.cos(), head[1] + 0.125 * a.sin()]
            })
            .collect();
        stage.path(&band, 0.008, ink::WALL, 1., 0.);
        let cup = [head[0] - 0.005, head[1] + 0.01];
        stage.rect(
            [cup[0] - 0.035, cup[1] - 0.05],
            [cup[0] + 0.035, cup[1] + 0.05],
            0.025,
            ink::WALL,
            1.,
            0.,
        );
        let Some((present, x)) = self.last else {
            return;
        };
        if present {
            for k in 1..=3 {
                let r = 0.025 * k as f32;
                let arc: Vec<[f32; 2]> = (0..=10)
                    .map(|i| {
                        let a = -0.8 + 1.6 * i as f32 / 10.;
                        [cup[0] - 0.05 - r * a.cos(), cup[1] + r * a.sin()]
                    })
                    .collect();
                stage.path(&arc, 0.003, ink::PINK, 1. - 0.25 * k as f32, 0.6);
            }
        }
        stage.tag(
            [0.3, 0.16],
            if present { "a tone" } else { "no tone" },
            if present { ink::PINK } else { ink::COOL },
            Anchor::Middle,
        );
        let yes = x > self.criterion;
        for (label, at, on) in [("yes", [0.18f32, 0.88f32], yes), ("no", [0.42, 0.88], !yes)] {
            stage.rect(
                [at[0] - 0.06, at[1] - 0.035],
                [at[0] + 0.06, at[1] + 0.035],
                0.012,
                if on { ink::GOLD } else { ink::WALL },
                if on { 1. } else { 0.6 },
                if on { 0.5 } else { 0. },
            );
            stage.tag(
                at,
                label,
                if on { [0.1, 0.08, 0.08] } else { ink::MUTED },
                Anchor::Middle,
            );
        }
        let verdict = match (present, yes) {
            (true, true) => "a hit",
            (true, false) => "a miss",
            (false, true) => "a false alarm",
            (false, false) => "a correct rejection",
        };
        stage.tag([0.3, 0.95], verdict, ink::INK, Anchor::Middle);
    }
    fn plot(&self) -> Plot {
        let d = self.d;
        let roc: Vec<[f64; 2]> = curve(-4., 4., 120, |c| c)
            .iter()
            .map(|p| [1. - share_below(p[0]), 1. - share_below(p[0] - d)])
            .collect();
        Plot {
            x: Axis::new("false alarms", 0., 1.).word("share"),
            y: Axis::new("hits", 0., 1.).word("share"),
            series: vec![
                Series::theory("d′ now", Trace::Line, roc),
                Series::theory("chance", Trace::Line, vec![[0., 0.], [1., 1.]]),
                Series::measured("answers", Trace::Dots, self.tried.clone(), ink::PINK),
            ],
        }
    }
    fn poke(&mut self) {
        self.clear();
        self.tried.clear();
    }
    fn grab(&self, at: [f32; 2]) -> Option<(usize, f64)> {
        (at[1] > 0.1 && at[1] < 0.95).then(|| (1, (f64::from(at[0]) - MIDDLE) / UNIT + self.d / 2.))
    }
    fn spots(&self) -> Vec<Option<[f32; 2]>> {
        vec![Some([0.6, 0.43]), Some([0.95, 0.43])]
    }
    /// Views only, with no hand inside (`part_mut`): a trial draws its own response, and the two
    /// laws hold the responses counted under them, so nothing taken away inside them reaches
    /// a response.
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        vec![("gaussian", &self.noise), ("gaussian", &self.signal)]
    }
}

pub const DETECTION: Lens = Lens {
    scale: Some(0),
    built_from: &["gaussian"],
    params: SDT_PARAMS,
    switches: &[Switch::part(
        "noise in the response",
        "gaussian",
        &["hits", "false alarms"],
    )],
    poke: Some("Clear the answers"),
    ..Lens::new(
        "signal-detection",
        "Hearing a faint tone",
        crate::Level::Psychology,
        "6A",
        |seed| Box::new(Detection::new(seed)),
    )
};

#[cfg(test)]
mod tests {
    use super::*;

    /// Each kind of trial keeps its last 3,000 responses, as it always has.
    #[test]
    fn each_kind_keeps_its_last_three_thousand_responses() {
        let mut d = Detection::new(2);
        for _ in 0..800 {
            d.step(crate::dt!(0.1));
        }
        assert_eq!((d.noise.values.len(), d.signal.values.len()), (3000, 3000));
    }

    /// The criterion grabbed where it is drawn is the criterion it is: the drawing and the
    /// pointer read one scale.
    #[test]
    fn the_criterion_grabbed_where_it_is_drawn_is_itself() {
        let d = Detection::new(2);
        for c in [-1., 0.75, 2.5] {
            let x = (1.05 + (c - d.d / 2.) * 0.09) as f32;
            let got = d.grab([x, 0.5]);
            assert!(
                got.is_some_and(|(i, v)| i == 1 && (v - c).abs() < 1e-3),
                "{c}: {got:?}"
            );
        }
    }

    #[test]
    fn the_listener_hears_the_last_trials_tone_and_answers_by_the_criterion() {
        let mut d = Detection::new(2);
        for _ in 0..60 {
            d.step(crate::dt!(0.05));
            let Some((present, x)) = d.last else { continue };
            let mut stage = Stage::default();
            d.draw(&mut stage);
            let yes = x > d.criterion;
            let word = match (present, yes) {
                (true, true) => "a hit",
                (true, false) => "a miss",
                (false, true) => "a false alarm",
                (false, false) => "a correct rejection",
            };
            assert!(stage.tags.iter().any(|t| t.text == word));
            let waves = stage
                .sprites
                .iter()
                .filter(|p| p.shape == crate::Shape::Line && p.color == ink::PINK && p.a[0] < 0.55)
                .count();
            assert_eq!(waves > 0, present);
        }
    }

    #[test]
    fn hits_and_false_alarms_follow_the_two_normal_laws() {
        let mut d = Detection::new(1);
        d.set(&[1.5, 0.5]);
        for _ in 0..20_000 {
            d.trial();
        }
        assert!((d.hit_rate() - (1. - share_below(0.5 - 1.5))).abs() < 0.015);
        assert!((d.alarm_rate() - (1. - share_below(0.5))).abs() < 0.015);
        assert!((z_of_share(d.hit_rate()) - z_of_share(d.alarm_rate()) - 1.5).abs() < 0.08);
        assert!((share_below(1.959_964) - 0.975).abs() < 1e-6);
        assert!((z_of_share(0.975) - 1.959_964).abs() < 1e-4);
    }
}
