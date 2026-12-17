use crate::bio::hormone::Hormone;
use crate::kit;
use crate::units::*;
use crate::{
    Anchor, Axis, Lens, Level, Model, Observable, Param, Plot, Series, Stage, Switch, Tape, Trace,
    ink, value,
};
// Illustrative three-compartment axis. All concentrations use the hormone part's ng/L.
// No autocrine feedback: cortisol feeds back across compartments at the CRH source.
const P: &[Param] =
    &[Param::new("hypothalamic drive", 0., 4., 2.).of::<NanogramPerLitrePerMinute>()];
const ROW: &str = "cortisol, running mean";
struct AxisModel {
    glands: [Hormone; 3],
    drive: f64,
    on: bool,
    minutes: f64,
    history: Tape,
}
fn relay(c: f64) -> f64 {
    2. * c / (10. + c)
}
fn equilibrium(d: f64) -> f64 {
    crate::kit::bisect(0., 40., 50, |c| {
        let crh = d / (1. + c / 10.) / 0.05;
        let acth = relay(crh) / 0.05;
        relay(acth) > 0.05 * c
    })
}
impl AxisModel {
    fn new(seed: u64) -> Self {
        let glands = std::array::from_fn(|i| {
            let mut h = Hormone::new(seed ^ (i as u64 + 1));
            h.half = f64::MAX;
            h
        });
        Self {
            glands,
            drive: 2.,
            on: true,
            minutes: 0.,
            history: Tape::new(360),
        }
    }
}
impl Model for AxisModel {
    fn set(&mut self, v: &[f64]) {
        self.drive = value(v, P, 0);
    }
    fn switch(&mut self, i: usize, on: bool) {
        if i == 0 {
            self.on = on;
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        let mut left = dt.at_most(0.1) * 20.;
        while left.s() > 1e-10 {
            let h = left.at_most(0.25);
            let [a, b, c] = &mut self.glands;
            let rates = [
                self.drive / (1. + c.now() / 10.),
                relay(a.now()),
                relay(b.now()),
            ];
            for (g, r) in self.glands.iter_mut().zip(rates) {
                g.most = if self.on { r } else { 0. };
                g.advance(h);
            }
            left -= h;
            self.minutes += h.s();
        }
        let [_, _, c] = &self.glands;
        self.history.push_timed([self.minutes, c.now()]);
    }
    fn observables(&self) -> Vec<Observable> {
        let [a, b, c] = &self.glands;
        vec![
            Observable::new(ROW, c.level)
                .of::<NanogramPerLitre>()
                .against(equilibrium(self.drive)),
            Observable::new("CRH", a.now()).of::<NanogramPerLitre>(),
            Observable::new("ACTH", b.now()).of::<NanogramPerLitre>(),
            Observable::new("elapsed", self.minutes).of::<Minute>(),
        ]
    }
    fn draw(&self, s: &mut Stage) {
        // Where the three glands are: a person, the hypothalamus and pituitary under the
        // brain, an adrenal gland capping each kidney.
        let skin = [0.55, 0.5, 0.62];
        s.disc([0.2, 0.2], 0.1, kit::shade(skin, 0.6), 1., 0.);
        s.rect(
            [0.17, 0.28],
            [0.23, 0.34],
            0.01,
            kit::shade(skin, 0.6),
            1.,
            0.,
        );
        s.rect(
            [0.08, 0.33],
            [0.32, 0.86],
            0.06,
            kit::shade(skin, 0.6),
            1.,
            0.,
        );
        for x in [0.15f32, 0.25] {
            s.disc([x, 0.66], 0.03, kit::shade(ink::HOT, 0.45), 1., 0.);
            s.disc([x, 0.625], 0.014, ink::GOLD, 1., 0.);
        }
        s.disc([0.215, 0.23], 0.012, ink::PINK, 1., 0.);
        s.disc([0.222, 0.262], 0.009, ink::VIOLET, 1., 0.);
        // The chain itself, magnified: each gland glowing as its hormone stands now, the
        // vessels carrying it as many molecules as its level.
        let [a, b, c] = &self.glands;
        let level = |g: &Hormone| (g.now() / (10. + g.now())) as f32;
        let hyp = [0.62f32, 0.2f32];
        let pit = [0.88f32, 0.42f32];
        let adr = [1.3f32, 0.72f32];
        let vessel = |s: &mut Stage, from: [f32; 2], to: [f32; 2], n: usize, col: crate::Rgb| {
            s.line(from, to, 0.016, kit::shade(ink::HOT, 0.75), 0.9, 0.);
            s.line(from, to, 0.011, kit::shade(ink::HOT, 0.55), 0.9, 0.);
            for k in 0..n.min(60) {
                let [u, v] = kit::spread(k);
                let at = [
                    from[0] + (to[0] - from[0]) * u + (v - 0.5) * 0.012,
                    from[1] + (to[1] - from[1]) * u + (v - 0.5) * 0.012,
                ];
                s.disc(at, 0.0045, col, 1., 0.6);
            }
        };
        let molecules = |g: &Hormone| (g.now() * 1.5).round().max(0.) as usize;
        vessel(
            s,
            [hyp[0] + 0.03, hyp[1] + 0.06],
            [pit[0] - 0.02, pit[1] - 0.06],
            molecules(a),
            ink::PINK,
        );
        vessel(
            s,
            [pit[0] + 0.05, pit[1] + 0.04],
            [adr[0] - 0.08, adr[1] - 0.04],
            molecules(b),
            ink::VIOLET,
        );
        // Cortisol back in the blood to the hypothalamus.
        let back = [
            [adr[0] + 0.02, adr[1] - 0.1],
            [1.42, 0.3],
            [1.2, 0.1],
            [hyp[0] + 0.12, hyp[1] - 0.06],
        ];
        for w in back.windows(2) {
            if let [p, q] = w {
                vessel(s, *p, *q, molecules(c) / 3, ink::GOLD);
            }
        }
        // The hypothalamus: brain tissue at the floor of the brain.
        s.disc(hyp, 0.085, kit::shade(ink::PINK, 0.65), 1., 0.);
        s.disc(
            hyp,
            0.07,
            ink::mix(kit::shade(ink::PINK, 0.5), ink::PINK, level(a)),
            1.,
            1.2 * level(a),
        );
        // The pituitary on its stalk.
        s.line(
            [hyp[0] + 0.05, hyp[1] + 0.06],
            [pit[0] - 0.03, pit[1] - 0.05],
            0.008,
            kit::shade(ink::VIOLET, 0.6),
            1.,
            0.,
        );
        s.disc(pit, 0.06, kit::shade(ink::VIOLET, 0.65), 1., 0.);
        s.disc(
            [pit[0] + 0.012, pit[1]],
            0.045,
            ink::mix(kit::shade(ink::VIOLET, 0.5), ink::VIOLET, level(b)),
            1.,
            1.2 * level(b),
        );
        // The adrenal gland on its kidney: the cortex round the medulla.
        s.disc(
            [adr[0], adr[1] + 0.13],
            0.11,
            kit::shade(ink::HOT, 0.45),
            1.,
            0.,
        );
        s.disc(
            [adr[0] - 0.06, adr[1] + 0.13],
            0.035,
            kit::shade(ink::HOT, 0.75),
            1.,
            0.,
        );
        s.disc(
            adr,
            0.07,
            ink::mix(kit::shade(ink::GOLD, 0.6), ink::GOLD, level(c)),
            1.,
            1.2 * level(c),
        );
        s.disc(
            [adr[0], adr[1] + 0.012],
            0.032,
            kit::shade(ink::WARM, 0.5),
            1.,
            0.,
        );
        for (at, label) in [
            (hyp, "Hypothalamus"),
            (pit, "Pituitary"),
            (adr, "Adrenal cortex"),
        ] {
            s.tag([at[0], at[1] - 0.105], label, ink::INK, Anchor::Middle);
        }
        for (at, text, col) in [
            (
                [0.82f32, 0.27f32],
                format!("CRH {} ng/L", crate::short(a.now())),
                ink::PINK,
            ),
            (
                [1.14, 0.52],
                format!("ACTH {} ng/L", crate::short(b.now())),
                ink::VIOLET,
            ),
            (
                [1.46, 0.2],
                format!("cortisol {} ng/L", crate::short(c.now())),
                ink::GOLD,
            ),
        ] {
            s.tag(at, text, col, Anchor::Middle);
        }
        // The drive, a handle along the foot.
        s.line([0.16, 0.93], [1.44, 0.93], 0.004, ink::DIM, 1., 0.);
        s.disc(
            [0.16 + 1.28 * self.drive as f32 / 4., 0.93],
            0.022,
            ink::GOLD,
            1.,
            0.,
        );
    }
    fn grab(&self, p: [f32; 2]) -> Option<(usize, f64)> {
        (p[1] > 0.84).then_some((0, 4. * (p[0] as f64 - 0.16) / 1.28))
    }
    fn plot(&self) -> Plot {
        let t = self.minutes;
        let p = equilibrium(self.drive);
        Plot {
            x: Axis::new("elapsed", (t - 120.).max(0.), t.max(120.)).of::<crate::units::Minute>(),
            y: Axis::new("cortisol", 0., 40.).of::<crate::units::NanogramPerLitre>(),
            series: vec![
                Series::theory(
                    "steady drive",
                    Trace::Line,
                    vec![[(t - 120.).max(0.), p], [t.max(120.), p]],
                ),
                Series::measured(
                    "adrenal output",
                    Trace::Line,
                    self.history.to_vec(),
                    ink::GOLD,
                ),
            ],
        }
    }
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        self.glands
            .iter()
            .map(|g| ("hormone", g as &dyn Model))
            .collect()
    }
    fn spots(&self) -> Vec<Option<[f32; 2]>> {
        vec![Some([0.62, 0.2]), Some([0.88, 0.42]), Some([1.3, 0.72])]
    }
    /// The glands themselves in three dimensions (`solid/hpa.wgsl`): each glowing as its
    /// hormone stands, the vessels between them carrying as many molecules as each level.
    fn solid(&self) -> Option<crate::solid::Solid> {
        use crate::solid::{Solid, View};
        let mut s = Solid::new(
            "hpa",
            View {
                at: [0.1, 0.0, 0.0],
                distance: 5.9,
                yaw: 0.25,
                pitch: 0.2,
            },
        );
        let [a, b, c] = &self.glands;
        for (i, g) in [a, b, c].into_iter().enumerate() {
            s.put(i, glow(g));
            s.put(3 + i, molecules(g) as f32);
        }
        for (at, text) in [
            ([-1.55f32, 1.8, 0.], "Hypothalamus"),
            ([-1.05, -0.05, 0.], "Pituitary"),
            ([1.38, -0.05, 0.], "Adrenal cortex"),
        ] {
            s.label(at, text, ink::INK);
        }
        for (at, text, col) in [
            (
                [-0.95f32, 0.95, 0.2],
                format!("CRH {} ng/L", crate::short(a.now())),
                ink::PINK,
            ),
            (
                [-0.3, -0.75, 0.2],
                format!("ACTH {} ng/L", crate::short(b.now())),
                ink::VIOLET,
            ),
            (
                [1.2, 1.35, -0.6],
                format!("cortisol {} ng/L", crate::short(c.now())),
                ink::GOLD,
            ),
        ] {
            s.label(at, text, col);
        }
        s.spots = vec![
            Some([-1.55, 1.3, 0.]),
            Some([-1.05, 0.3, 0.]),
            Some([1.38, -0.42, 0.]),
        ];
        Some(s)
    }
}

/// How strongly a gland glows: its hormone's level as a share of the most, x / (10 + x).
fn glow(g: &Hormone) -> f32 {
    (g.now() / (10. + g.now())) as f32
}

/// The molecules a vessel carries for a hormone's level (1.5 a ng/L, at most 60).
fn molecules(g: &Hormone) -> usize {
    ((g.now() * 1.5).round().max(0.) as usize).min(60)
}
pub const LENS: Lens = Lens {
    scale: Some(0),
    params: P,
    built_from: &["hormone"],
    switches: &[Switch::part("endocrine secretion", "hormone", &[ROW])],
    ..Lens::new(
        "stress-axis",
        "Stress drive through the HPA axis",
        Level::Psychology,
        "6C",
        |seed| Box::new(AxisModel::new(seed)),
    )
};
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_vessel_carries_as_many_molecules_as_its_hormone_stands() {
        let mut a = AxisModel::new(3);
        for _ in 0..60 {
            a.step(crate::dt!(0.05));
            let mut stage = Stage::default();
            a.draw(&mut stage);
            let dots = |c: crate::Rgb| {
                stage
                    .sprites
                    .iter()
                    .filter(|p| p.shape == crate::Shape::Disc && p.color == c && p.size == 0.0045)
                    .count()
            };
            let n = |g: &Hormone| ((g.now() * 1.5).round().max(0.) as usize).min(60);
            let [h, p, c] = &a.glands;
            assert_eq!(dots(ink::PINK), n(h));
            assert_eq!(dots(ink::VIOLET), n(p));
            assert_eq!(
                dots(ink::GOLD),
                3 * (((c.now() * 1.5).round() as usize / 3).min(60))
            );
        }
    }
    #[test]
    fn the_glands_glow_and_the_vessels_carry_what_the_model_holds() {
        let mut a = AxisModel::new(5);
        for _ in 0..80 {
            a.step(crate::dt!(0.05));
            let s = a.solid().expect("a solid");
            for (i, g) in a.glands.iter().enumerate() {
                assert_eq!(s.data[i], (g.now() / (10. + g.now())) as f32);
                assert_eq!(
                    s.data[3 + i] as usize,
                    ((g.now() * 1.5).round() as usize).min(60)
                );
            }
        }
    }
    #[test]
    fn sustained_drive_balances_and_withdrawal_clears_all_three_pools() {
        let mut a = AxisModel::new(30);
        for _ in 0..600 {
            a.step(crate::dt!(0.05));
        }
        let [_, _, c] = &a.glands;
        assert!((c.level - equilibrium(2.)).abs() < 1.3);
        a.set(&[0.]);
        for _ in 0..600 {
            a.step(crate::dt!(0.05));
        }
        assert!(a.glands.iter().all(|g| g.now() == 0.));
    }
}
