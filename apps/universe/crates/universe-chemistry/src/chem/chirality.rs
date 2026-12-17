//! Lactic acid and its mirror image: one carbon holding four different groups, which no turn
//! brings onto its reflection. Which hand a molecule is, however it lies, is the sign of the
//! triple product of its first three groups (the cross product's own law): looked at with the
//! lightest group away, the rest run one way round or the other. Polarised light through a
//! tube of them is turned a little by each, one way for one hand and the other way for the
//! other, and an analyser behind lets through what Malus's law of filters gives.

use crate::math::linear::{cross_of, dot_of};
use crate::math::trigonometry::{cos, sin};
use crate::phys::optics::{malus, passes};
use crate::units::*;
use crate::{
    Anchor, Axis, Count, Dice, Lens, Model, Observable, Param, Plot, Range, Row, Series, Slider,
    Stage, Switch, Trace, ink,
};

const SHARE: Slider<Pure> = Slider::new(0, Range::new("share of (S)-lactic acid", 0., 1., 0.8));
const PATH: Slider<Decimetre> = Slider::new(1, Range::new("tube's length", 0.5, 2., 2.).sym("l"));
const CONC: Slider<GramPerMillilitre> =
    Slider::new(2, Range::new("concentration", 0.1, 1., 0.8).sym("c"));
const ANALYSER: Slider<Degree> = Slider::new(3, Range::new("analyser turned by", 45., 135., 70.));
const PARAMS: &[Param] = &[SHARE.param, PATH.param, CONC.param, ANALYSER.param];
/// (S)-lactic acid's specific rotation, [α]_D = +3.82 degrees per decimetre of tube per gram
/// a millilitre, as Organic Chemistry prints it ((+)-lactic acid; its mirror image −3.82).
const SPECIFIC: f64 = 3.82;
/// The molecules the beam meets, and how many come into the tube a second.
const MOLECULES: usize = 400;
const FILL_A_SECOND: f64 = 100.;
/// The photons a second the lamp sends through.
const PHOTONS_A_SECOND: f64 = 4000.;
const ROTATION: &str = "rotation of the light, α";
const THROUGH: &str = "light through the analyser";
const S_COUNT: &str = "(S) molecules";
const DEGREE: Q<Degree> = Q::new(1.);

type Vec3 = [f64; 3];

/// (S)-lactic acid's four groups about its carbon, by priority: OH, COOH, CH₃, H. With the H
/// pointing away from the eye (−z), OH, COOH and CH₃ run counter-clockwise: (S).
const S_FORM: [Vec3; 4] = [
    [0., 0.942_809, 0.333_333],
    [-0.816_497, -0.471_405, 0.333_333],
    [0.816_497, -0.471_405, 0.333_333],
    [0., 0., -1.],
];

/// Which hand a molecule's groups `g` are, however it lies: (S) when the triple product of its
/// first three groups is positive (the cross product's own law, then the dot product's).
fn is_s(g: &[Vec3; 4]) -> bool {
    triple(g) > 0.
}

/// The triple product of a molecule's first three groups, a·(b×c): the cross product's own
/// law, then the dot product's. Its sign is the hand; its size the same for every molecule.
fn triple(g: &[Vec3; 4]) -> f64 {
    let [a, b, c, _] = *g;
    dot_of(cross_of(a, b), c)
}

/// The (S) form's triple product, worked apart: the determinant of its first three groups.
fn s_volume() -> f64 {
    let [a, b, c, _] = S_FORM;
    a[0] * (b[1] * c[2] - b[2] * c[1]) - a[1] * (b[0] * c[2] - b[2] * c[0])
        + a[2] * (b[0] * c[1] - b[1] * c[0])
}

const TRIPLE: &str = "mean triple product of the first three groups";
const ONE: Q<Pure> = Q::new(1.);

/// A molecule's groups turned by the angles `t` (about z, then y, then z again).
fn turned(g: &[Vec3; 4], [p, q, r]: [f64; 3]) -> [Vec3; 4] {
    let about_z = |v: Vec3, a: f64| {
        [
            cos(a) * v[0] - sin(a) * v[1],
            sin(a) * v[0] + cos(a) * v[1],
            v[2],
        ]
    };
    let about_y = |v: Vec3, a: f64| {
        [
            cos(a) * v[0] + sin(a) * v[2],
            v[1],
            -sin(a) * v[0] + cos(a) * v[2],
        ]
    };
    g.map(|v| about_z(about_y(about_z(v, p), q), r))
}

/// A molecule's mirror image: its groups reflected through a plane.
fn mirrored(g: &[Vec3; 4]) -> [Vec3; 4] {
    g.map(|[x, y, z]| [-x, y, z])
}

struct Polarimeter {
    share: Q<Pure>,
    path: Q<Decimetre>,
    conc: Q<GramPerMillilitre>,
    analyser: Q<Degree>,
    dice: Dice,
    /// The molecules in the tube, each its groups as it lies.
    tube: Vec<[Vec3; 4]>,
    owed: Q<Second>,
    handed: bool,
    /// Photons sent since the tube was full and the analyser last turned, and those through.
    sent: u64,
    through: u64,
    light_owed: Q<Second>,
}

impl Polarimeter {
    fn new(seed: u64) -> Self {
        Self {
            share: SHARE.start(),
            path: PATH.start(),
            conc: CONC.start(),
            analyser: ANALYSER.start(),
            dice: Dice::new(seed),
            tube: Vec::new(),
            owed: Q::new(0.),
            handed: true,
            sent: 0,
            through: 0,
            light_owed: Q::new(0.),
        }
    }

    /// One molecule into the tube: (S) by the share, or its mirror image, lying any way.
    fn add(&mut self) {
        let s = self.dice.chance(self.share.value());
        let form = if s { S_FORM } else { mirrored(&S_FORM) };
        let tau = std::f64::consts::TAU;
        let angles = [
            self.dice.range(0., tau),
            self.dice.range(0., tau / 2.),
            self.dice.range(0., tau),
        ];
        self.tube.push(turned(&form, angles));
    }

    /// The (S) molecules in the tube, told by their hand; none told apart when the hand is
    /// taken away.
    fn s_count(&self) -> usize {
        self.tube.iter().filter(|g| is_s(g)).count()
    }

    /// The light's turn through the tube: each molecule turns it by its hand's share of the
    /// specific rotation, (S) one way, (R) the other; with no hand told, a molecule and its
    /// mirror image turn it alike, which no turn is.
    fn rotation(&self) -> Q<Degree> {
        let n = self.tube.len();
        if n == 0 || !self.handed {
            return DEGREE * 0.;
        }
        let s = self.s_count() as f64;
        let excess = (2. * s - n as f64) / MOLECULES as f64;
        DEGREE * (SPECIFIC * self.path.value() * self.conc.value() * excess)
    }

    /// The rotation by the law, apart: α = [α]·l·c, of the excess of (S) the share gives.
    fn law(&self) -> Q<Degree> {
        DEGREE * (SPECIFIC * self.path.value() * self.conc.value() * (2. * self.share.value() - 1.))
    }

    fn full(&self) -> bool {
        self.tube.len() >= MOLECULES
    }
}

impl Model for Polarimeter {
    fn set(&mut self, values: &[f64]) {
        let v = (SHARE.read(values), PATH.read(values), CONC.read(values));
        let analyser = ANALYSER.read(values);
        if analyser != self.analyser {
            self.analyser = analyser;
            (self.sent, self.through) = (0, 0);
        }
        if v != (self.share, self.path, self.conc) {
            (self.share, self.path, self.conc) = v;
            self.poke();
        }
    }
    fn switch(&mut self, index: usize, on: bool) {
        if index == 0 && on != self.handed {
            self.handed = on;
            (self.sent, self.through) = (0, 0);
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        self.owed = self.owed + Q::<Second>::new(1.) * (dt.at_most(0.1).s() * FILL_A_SECOND);
        while self.owed.value() >= 1. && !self.full() {
            self.owed = self.owed - Q::new(1.);
            self.add();
        }
        // Once the tube is full, photons through it to the analyser, each let through by the
        // filter's own law at the angle between its swing and the analyser's axis.
        if self.full() {
            self.light_owed =
                self.light_owed + Q::<Second>::new(1.) * (dt.at_most(0.1).s() * PHOTONS_A_SECOND);
            let chance = passes(self.analyser - self.rotation()).value();
            while self.light_owed.value() >= 1. {
                self.light_owed = self.light_owed - Q::new(1.);
                self.sent += 1;
                if self.dice.chance(chance) {
                    self.through += 1;
                }
            }
        }
    }
    fn observables(&self) -> Vec<Observable> {
        let n = self.tube.len() as u64;
        let p = self.share.value();
        let alpha = self.rotation();
        // Each molecule (S) or not by chance: the excess spreads as a binomial's.
        let spread = DEGREE
            * (SPECIFIC
                * self.path.value()
                * self.conc.value()
                * 2.
                * (p * (1. - p) / MOLECULES as f64).sqrt());
        // The molecules' triple products, averaged: (S) +V, (R) −V, so (2p − 1)·V by the law,
        // each one (S) by chance.
        let v = s_volume();
        let mean = self.tube.iter().map(triple).sum::<f64>() / (n.max(1) as f64);
        vec![
            Row::new(TRIPLE, ONE * mean)
                .against(ONE * ((2. * p - 1.) * v))
                .spread(ONE * (2. * v.abs() * (p * (1. - p) / n.max(1) as f64).sqrt()))
                .row()
                .waiting_if(!self.full()),
            Count::new(S_COUNT, self.s_count() as u64, "molecules")
                .of_trials(n, p)
                .row(),
            Row::new(ROTATION, alpha)
                .against(self.law())
                .spread(spread)
                .row()
                .waiting_if(!self.full()),
            Count::new(THROUGH, self.through, "photons")
                .of_trials(self.sent, malus(self.analyser - alpha).value())
                .row()
                .waiting_if(self.sent == 0),
        ]
    }
    /// What the rotation reads beside the sliders: the specific rotation of the (S) form.
    fn conditions(&self) -> Vec<Observable> {
        vec![Row::new("(S)-lactic acid's [α], per dm per g/mL", DEGREE * SPECIFIC).row()]
    }
    fn draw(&self, stage: &mut Stage) {
        // The two hands, mirror images either side of a mirror, each named by its own sign.
        let draw_one = |stage: &mut Stage, at: [f32; 2], g: &[Vec3; 4]| {
            let colours = [ink::WARM, ink::GOLD, ink::MUTED, ink::INK];
            let names = ["OH", "COOH", "CH₃", "H"];
            let mut groups: Vec<(Vec3, crate::Rgb, &str)> = g
                .iter()
                .zip(colours)
                .zip(names)
                .map(|((v, c), n)| (*v, c, n))
                .collect();
            // The farthest from the eye first, so the nearer are drawn over them.
            groups.sort_by(|a, b| a.0[2].total_cmp(&b.0[2]));
            for (v, colour, name) in groups {
                let [x, y, z] = v;
                let p = [at[0] + 0.11 * x as f32, at[1] - 0.11 * y as f32];
                let near = (0.65 + 0.35 * z as f32).clamp(0.3, 1.);
                stage.line(at, p, 0.006, ink::MUTED, near, 0.);
                stage.disc(p, 0.026, colour, near, 0.3);
                stage.tag([p[0], p[1] - 0.04], name, colour, Anchor::Middle);
            }
            stage.disc(at, 0.022, ink::INK, 1., 0.2);
            let hand = if is_s(g) { "(S)" } else { "(R)" };
            stage.tag([at[0], at[1] + 0.2], hand, ink::INK, Anchor::Middle);
        };
        let shown = turned(&S_FORM, [0.4, 0.5, 0.]);
        draw_one(stage, [0.2, 0.32], &shown);
        draw_one(stage, [0.58, 0.32], &mirrored(&shown));
        stage.line([0.39, 0.1], [0.39, 0.56], 0.004, ink::COOL, 0.6, 0.3);
        stage.tag([0.39, 0.06], "mirror", ink::COOL, Anchor::Middle);
        // The polarimeter: sodium lamp, polariser, the tube, the analyser, the eye.
        let y = 0.78;
        let sodium = [1.0, 0.82, 0.2];
        stage.disc([0.08, y], 0.03, sodium, 1., 1.2);
        stage.line([0.08, y], [1.5, y], 0.01, sodium, 0.25, 0.4);
        let filter = |stage: &mut Stage, x: f32, turn: Q<Degree>| {
            let a = turn.to::<Radian>().value() as f32;
            let (s, c) = a.sin_cos();
            stage.ring([x, y], 0.06, 0.004, ink::MUTED, 0.9, 0.);
            stage.line(
                [x - 0.06 * s, y - 0.06 * c],
                [x + 0.06 * s, y + 0.06 * c],
                0.004,
                ink::INK,
                0.9,
                0.,
            );
        };
        filter(stage, 0.24, DEGREE * 0.);
        stage.rect(
            [0.36, y - 0.05],
            [1.12, y + 0.05],
            0.01,
            ink::COOL,
            0.25,
            0.,
        );
        let filled = self.tube.len().min(MOLECULES);
        for (k, g) in self.tube.iter().take(filled).enumerate() {
            let x = 0.38 + 0.72 * ((k * 37) % MOLECULES) as f32 / MOLECULES as f32;
            let dy = 0.04 * (((k * 61) % 9) as f32 / 8. - 0.5);
            let c = if is_s(g) { ink::GOLD } else { ink::VIOLET };
            stage.disc([x, y + dy], 0.004, c, 0.9, 0.);
        }
        filter(stage, 1.26, self.analyser);
        let through = (self.through as f64 / self.sent.max(1) as f64) as f32;
        stage.disc([1.44, y], 0.035, sodium, through, through);
        stage.tag(
            [1.44, y + 0.1],
            format!("{} % through", crate::short(through * 100.)),
            ink::INK,
            Anchor::Middle,
        );
        stage.tag(
            [0.74, y + 0.12],
            format!("α {}°", crate::signed(self.rotation().value())),
            ink::INK,
            Anchor::Middle,
        );
        stage.tag([1.5, 0.06], "gold (S), violet (R)", ink::MUTED, Anchor::End);
    }
    fn plot(&self) -> Plot {
        let alpha = self.rotation();
        Plot {
            x: Axis::new(
                "analyser turned by",
                ANALYSER.param.min(),
                ANALYSER.param.max(),
            )
            .of::<Degree>(),
            y: Axis::new("light through", 0., 1.05),
            series: vec![
                Series::law(
                    "Malus's law",
                    ANALYSER.param.min(),
                    ANALYSER.param.max(),
                    200,
                    move |phi| malus(DEGREE * phi - alpha).value(),
                ),
                Series::measured(
                    "counted",
                    Trace::Dots,
                    (self.sent > 0)
                        .then(|| {
                            [
                                self.analyser.value(),
                                self.through as f64 / self.sent as f64,
                            ]
                        })
                        .into_iter()
                        .collect(),
                    ink::GOLD,
                ),
            ],
        }
    }
    fn poke(&mut self) {
        self.tube.clear();
        self.owed = Q::new(0.);
        (self.sent, self.through) = (0, 0);
    }
    fn spots(&self) -> Vec<Option<[f32; 2]>> {
        Vec::new()
    }
}

pub const LENS: Lens = Lens {
    scale: Some(-10),
    formula: Some("specific-rotation"),
    params: PARAMS,
    switches: &[Switch::part("telling the hands apart", "cross-product", &[ROTATION]).after(6.)],
    poke: Some("Fill the tube again"),
    ..super::spine::lens_of("chirality", "5B", |seed| Box::new(Polarimeter::new(seed)))
};

#[cfg(test)]
mod tests {
    use super::*;

    /// The (S) form is (S) however it is turned, and its mirror image never is.
    #[test]
    fn a_hand_is_kept_by_every_turn_and_lost_in_the_mirror() {
        let mut dice = Dice::new(3);
        for _ in 0..200 {
            let t = [
                dice.range(0., 6.3),
                dice.range(0., 3.2),
                dice.range(0., 6.3),
            ];
            assert!(is_s(&turned(&S_FORM, t)));
            assert!(!is_s(&turned(&mirrored(&S_FORM), t)));
        }
    }

    /// A full tube of the pure (S) form turns the light by [α]·l·c; half and half, by nothing.
    #[test]
    fn the_tube_turns_the_light_by_the_specific_rotation() {
        let mut m = Polarimeter::new(1);
        m.set(&[1., 2., 0.5, 0.]);
        for _ in 0..60 {
            m.step(crate::dt!(0.1));
        }
        assert!(
            (m.rotation().value() - 3.82).abs() < 1e-9,
            "{:?}",
            m.rotation()
        );
        m.set(&[0.5, 2., 0.5, 0.]);
        for _ in 0..60 {
            m.step(crate::dt!(0.1));
        }
        assert!(m.rotation().value().abs() < 0.6, "{:?}", m.rotation());
    }
}
