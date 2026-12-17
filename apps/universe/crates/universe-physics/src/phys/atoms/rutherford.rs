use crate::Switch;
use crate::kit::{self, Graph};
use crate::math::number::square_root_of;
use crate::math::trigonometry::{angle, conic_r, to_polar};
use crate::math::{Method, Stepper};
use crate::nuclides::nuclide;
use crate::phys::constants::{self, ELEMENTARY};
use crate::phys::electricity::push;
use crate::phys::energy::momentum_left_of;
use crate::phys::quantum::kernel::hbar;
use crate::phys::rotation::angular_momentum;
use crate::units::*;
use crate::{
    Anchor, Axis, Lens, Model, Observable, Param, Plot, Range, Row, Slider, Stage, Trace, ink,
};

/// The sliders, each in its unit.
const ENERGY: Slider<MegaelectronVolt> = Slider::new(0, Range::new("alpha's energy", 3., 10., 5.));
const AIM: Slider<Femtometre> =
    Slider::new(1, Range::new("aimed off the middle by", 0., 200., 40.));
const CHARGES: Slider<count::Charges> = Slider::new(
    2,
    Range::new("charges in the nucleus", 20., 92., 79.).whole(),
);

const FM: Q<Femtometre> = Q::new(1.);
const RADIAN: Q<Radian> = Q::new(1.);
/// How long a finished shot is shown before the next.
const SHOWN: Q<Second> = Q::new(1.5);

/// An alpha's mass, a helium-4 atom's from the table.
fn alpha_mass() -> Q<Kilogram> {
    nuclide(2, 4).map_or(Q::new(6.646_5e-27), |n| n.mass().to())
}

/// Where a head-on alpha (charge 2e) stops before a nucleus of `z` charges: all its energy in
/// the push, d = 2z·ke²/E.
pub fn head_on(energy: Q<MegaelectronVolt>, z: Q<count::Charges>) -> Q<Femtometre> {
    (constants::COULOMB * ELEMENTARY * ELEMENTARY * (2. * z.value()) / energy).to()
}

/// Rutherford's angle turned through by an alpha aimed `aim` off the middle: 2 atan(d / 2b).
pub fn turned_law(d: Q<Femtometre>, aim: Q<Femtometre>) -> Q<Radian> {
    let x: Q<Pure> = (d / (aim.max(Q::new(1e-9)) * 2.)).to();
    RADIAN * (2. * x.value().atan())
}

/// The nearest approach of a shot aimed `aim` off the middle: (d/2)(1 + √(1 + (2b/d)²)).
pub fn nearest_law(d: Q<Femtometre>, aim: Q<Femtometre>) -> Q<Femtometre> {
    let x: Q<Pure> = (aim * 2. / d).to();
    d * (0.5 * (1. + (1. + x.value().powi(2)).sqrt()))
}

/// An alpha particle flung past a nucleus: pushed away as the inverse square.
pub struct Rutherford {
    /// Place, fm, and velocity, in units of the speed far away: x, vx, y, vy.
    pub s: Stepper,
    pub energy: Q<MegaelectronVolt>,
    pub aim: Q<Femtometre>,
    pub z: Q<count::Charges>,
    pub charged: bool,
    pub closest: Q<Femtometre>,
    /// Which way it is heading now, from the way it came in.
    heading: Q<Radian>,
    /// The angle turned through, rad, once it is far away again.
    turned: Option<Q<Radian>>,
    /// The last finished shot's angle turned through, rad, and its nearest approach, fm.
    last: Option<[f64; 2]>,
    path: Vec<[f64; 2]>,
    old: crate::Tape<Vec<[f64; 2]>>,
    shots: crate::Tape<[f64; 2]>,
    /// How long the finished shot has been shown.
    pub rest: Q<Second>,
}

pub const RUTH_PARAMS: &[Param] = &[ENERGY.param, AIM.param, CHARGES.param];
/// e²/(4πε₀), MeV fm; where a shot starts, fm.
pub const COULOMB: f64 = 1.439_964_5;
pub const FAR: f64 = 400.;

impl Rutherford {
    pub(crate) fn new() -> Self {
        let mut r = Self {
            s: Stepper::new(vec![0.; 4], crate::step!(0.5), Method::Symplectic),
            energy: ENERGY.start(),
            aim: AIM.start(),
            z: CHARGES.start(),
            charged: true,
            closest: Q::new(f64::INFINITY),
            heading: Q::new(0.),
            turned: None,
            last: None,
            path: Vec::new(),
            old: crate::Tape::new(6),
            shots: crate::Tape::new(60),
            rest: Q::new(0.),
        };
        r.again();
        r
    }
    /// The nearest a head-on shot gets, fm: where all its energy is in the push.
    pub fn head_on(&self) -> f64 {
        head_on(self.energy, self.z).value()
    }
    /// Half the head-on distance, fm, from Coulomb's push: the push at a femtometre times a
    /// femtometre squared is k·q₁·q₂, over twice the energy.
    fn coulomb_half(&self) -> f64 {
        let fm: Q<Metre> = FM.to();
        let alpha = ELEMENTARY * 2.;
        let nucleus = ELEMENTARY * self.z.value();
        let strength = push(alpha, nucleus, fm) * fm * fm;
        let half: Q<Metre> = (strength / (self.energy.to::<Joule>() * 2.)).to();
        half.to::<Femtometre>().value()
    }
    /// The law: the angle turned through, 2 atan(d / 2b), rad.
    pub fn law_at(&self, aim: f64) -> f64 {
        turned_law(head_on(self.energy, self.z), FM * aim).value()
    }
    pub fn again(&mut self) {
        if self.path.len() > 2 {
            self.old.push(std::mem::take(&mut self.path));
        }
        // Far away its speed is one; here it has already paid for the push it stands in,
        // and it flies so that its turning about the nucleus is that of the aim.
        let d = if self.charged {
            2. * self.coulomb_half()
        } else {
            0.
        };
        let from = 10. * FAR;
        let v = square_root_of((1. - d / from).max(0.01));
        self.s.restart(vec![-from, v, self.aim.value() / v, 0.]);
        self.s.what = (
            "across",
            crate::units::measure::<crate::units::Femtometre>(),
        );
        // Unseen, up to the edge of the picture.
        let mut n = 0;
        while self.s.first() < -FAR && n < 40_000 {
            self.tick(self.s.h.s());
            n += 1;
        }
        (self.closest, self.turned, self.rest) = (Q::new(f64::INFINITY), None, Q::new(0.));
        self.path.clear();
    }
    pub fn tick(&mut self, dt: f64) -> f64 {
        let half = if self.charged {
            self.coulomb_half()
        } else {
            0.
        };
        self.s
            .advance(crate::Dt::new(dt).unwrap_or_default(), &|_, y, d| {
                if let ([x, vx, yy, vy], [dx, dvx, dy, dvy]) = (y, d) {
                    let r2 = (x * x + yy * yy).max(1e-6);
                    let r = square_root_of(r2);
                    *dx = *vx;
                    *dy = *vy;
                    *dvx = half * x / (r2 * r);
                    *dvy = half * yy / (r2 * r);
                }
            });
        match *self.s.y.as_slice() {
            [x, _, y, _] => to_polar(x, y)[0],
            _ => 0.,
        }
    }
    pub fn advance(&mut self, dt: crate::Dt) {
        if self.turned.is_some() {
            return;
        }
        let t = self.s.t;
        let r = self.tick(dt.s());
        self.closest = self.closest.min(FM * r);
        if let [x, vx, y, vy] = *self.s.y.as_slice() {
            self.heading = RADIAN * angle(vy, vx);
            // A step of no time keeps nothing more on the path.
            if self.s.t > t {
                self.path.push([x, y]);
            }
            if r > FAR * 1.05 && x * vx + y * vy > 0. {
                // Out of the picture: on until the push is all spent, then read the heading.
                let mut far = r;
                let mut n = 0;
                while far < 20. * FAR && n < 40_000 {
                    far = self.tick(self.s.h.s());
                    n += 1;
                }
                if let [_, vx, _, vy] = *self.s.y.as_slice() {
                    self.heading = RADIAN * angle(vy, vx);
                    let a = self.heading.value();
                    self.turned = Some(RADIAN * a);
                    self.last = Some([a, self.closest.value()]);
                    self.shots.push([self.aim.value(), a.to_degrees()]);
                }
            }
        }
    }
}

impl Model for Rutherford {
    fn set(&mut self, values: &[f64]) {
        let v = (ENERGY.read(values), AIM.read(values), CHARGES.read(values));
        if v != (self.energy, self.aim, self.z) {
            if (v.0, v.2) != (self.energy, self.z) {
                self.shots.clear();
                self.old.clear();
            }
            (self.energy, self.aim, self.z) = v;
            self.last = None;
            self.again();
        }
    }
    fn switch(&mut self, index: usize, on: bool) {
        if index == 0 && on != self.charged {
            self.charged = on;
            self.last = None;
            self.shots.clear();
            self.old.clear();
            self.again();
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        self.advance(dt.at_most(0.1) * 300.);
        if self.turned.is_some() {
            self.rest = self.rest + Q::new(1.) * dt.s();
            if self.rest > SHOWN {
                self.again();
            }
        }
    }
    fn observables(&self) -> Vec<Observable> {
        let (d, aim) = (head_on(self.energy, self.z), self.aim);
        let most = Q::new(9999.);
        let mut out = vec![
            Row::new("nearest so far", self.closest.min(most)).row(),
            Row::new("a head-on shot stops at", d).row(),
        ];
        // The alpha's momentum far away, √(2mE), and the size of its turning about the nucleus
        // now, r × p, against the start's, m·v·b: kept by a push along the line to the nucleus.
        let m = alpha_mass();
        let far: Q<KilogramMetrePerSecond> = (m * self.energy.to::<Joule>() * 2.).sqrt().to();
        if let [x, vx, y, vy] = *self.s.y.as_slice() {
            let fm = FM.to::<Metre>().value();
            let r = QV::<Metre, 3>::new([x * fm, y * fm, 0.]);
            let p = QV::<KilogramMetrePerSecond, 3>::new([vx, vy, 0.]) * far.value();
            let [.., lz] = angular_momentum(r, p).values();
            out.push(
                Row::new(
                    "its turning about the nucleus, in ħ",
                    Q::<Pure>::new(1.) * (lz.abs() / hbar().value()),
                )
                .against(((far * aim.to::<Metre>()) / hbar()).to())
                .row(),
            );
        }
        // What the alpha's momentum in leaves the nucleus once the alpha's out (the last shot's,
        // or now, so far) has its share.
        let p_in = QV::<KilogramMetrePerSecond, 2>::new([far.value(), 0.]);
        let heading = self.last.map_or(self.heading.value(), |[a, _]| a);
        let p_out = QV::<KilogramMetrePerSecond, 2>::new([
            far.value() * heading.cos(),
            far.value() * heading.sin(),
        ]);
        let [kx, ky] = momentum_left_of(p_in, &[p_out]).values();
        let recoil = Row::new(
            "the nucleus's recoil",
            Q::<KilogramMetrePerSecond>::new(1.).to::<KiloelectronVoltPerC>() * kx.hypot(ky),
        );
        out.push(match self.last {
            Some(_) => recoil
                .against(
                    (far * (2. * (turned_law(d, aim).value() / 2.).sin()))
                        .to::<KiloelectronVoltPerC>(),
                )
                .row(),
            None => recoil.row(),
        });
        if aim.value() > 0. {
            // Its path a hyperbola about the nucleus: l = 2b²/d, e = √(1 + (2b/d)²), the
            // nucleus at its outer focus; once a shot is past, set against how near it came.
            let (b, dd) = (aim.value(), d.value().max(1e-9));
            let e = (1. + (2. * b / dd).powi(2)).sqrt();
            let nearest = Row::new(
                "nearest, its hyperbola's",
                FM * conic_r(-2. * b * b / dd, e, std::f64::consts::PI),
            );
            out.push(match self.last {
                Some([_, near]) => nearest.against(FM * near).row(),
                None => nearest.row(),
            });
        }
        if let Some([a, near]) = self.last {
            out.insert(
                0,
                Row::new("turned through, last shot", (RADIAN * a).to::<Degree>())
                    .against(turned_law(d, aim).to())
                    .row(),
            );
            out.insert(
                1,
                Row::new("nearest, last shot", (FM * near).min(most))
                    .against(nearest_law(d, aim))
                    .row(),
            );
        }
        out
    }
    fn draw(&self, stage: &mut Stage) {
        // The nucleus's push filled round it (as strong as its energy against the alpha's,
        // full where a head-on shot stops); the paths of the last shots and of this one; a
        // round screen where each past shot struck, at the angle it was turned through.
        let k = 0.7 / FAR as f32;
        let at = |p: &[f64; 2]| [0.8 + p[0] as f32 * k, 0.5 - p[1] as f32 * k];
        if self.charged {
            let stop = self.head_on();
            // Discs one inside another: where a point is under more of them the push is
            // stronger, as (head-on distance / distance)³, all of them at the head-on ring.
            let r0 = stop as f32 * k;
            for j in 1..=16 {
                let x = j as f32 / 16.;
                stage.disc([0.8, 0.5], r0 / x.cbrt(), ink::GOLD, 0.05, 0.);
            }
            stage.ring([0.8, 0.5], r0, 0.0015, ink::GOLD, 0.6, 0.);
        }
        let screen = 0.4f32;
        stage.ring(
            [0.8, 0.5],
            screen,
            0.004,
            kit::shade(ink::GREEN, 0.5),
            0.8,
            0.,
        );
        for shot in self.shots.iter() {
            let a = shot[1].to_radians() as f32;
            // The way it left, as the model has it.
            let p = [0.8 + screen * a.cos(), 0.5 - screen * a.sin()];
            stage.disc(p, 0.008, ink::GREEN, 0.9, 1.);
        }
        for old in self.old.iter() {
            let pts: Vec<[f32; 2]> = old.iter().step_by(6).map(at).collect();
            stage.path(&pts, 0.0015, ink::DIM, 0.7, 0.);
        }
        let pts: Vec<[f32; 2]> = self.path.iter().step_by(4).map(at).collect();
        kit::glow_path(stage, &pts, 0.0018, ink::COOL, 0.9);
        stage.line([0.1, 0.5], [1.5, 0.5], 0.001, ink::WALL, 0.8, 0.);
        if self.charged {
            kit::ball(stage, [0.8, 0.5], 0.016, ink::HOT, 0.8);
            stage.tag(
                [0.8, 0.47],
                format!("+{}", crate::short(self.z.value())),
                ink::INK,
                Anchor::Middle,
            );
        } else {
            stage.ring([0.8, 0.5], 0.014, 0.002, ink::DIM, 0.8, 0.);
        }
        if let (Some(p), None) = (self.path.last(), self.turned) {
            kit::ball(stage, at(p), 0.01, ink::COOL, 0.8);
        }
        kit::note(
            stage,
            "an alpha particle; gold: the nucleus's push, full where a head-on shot stops",
        );
        stage.tag(
            [0.8, 0.5 + screen + 0.04],
            "screen",
            ink::GREEN,
            Anchor::Middle,
        );
    }
    fn plot(&self) -> Plot {
        let d = head_on(self.energy, self.z);
        let degree = Q::<Degree>::new(1.);
        Graph::<Femtometre, Degree>::new(
            Axis::new("aimed off the middle by", 0., 200.),
            Axis::new("turned through", 0., 180.),
        )
        .measured(
            "shots",
            Trace::Dots,
            self.shots.iter().map(|s| (FM * s[0], degree * s[1])),
            ink::COOL,
        )
        .law(|b| turned_law(d, b.max(Q::new(1.))).to())
        .done()
    }
    fn poke(&mut self) {
        self.again();
    }
    fn grab(&self, at: [f32; 2]) -> Option<(usize, f64)> {
        (at[0] < 0.5).then(|| (1, f64::from((0.5 - at[1]) / (0.7 / FAR as f32)).max(0.)))
    }
    fn spots(&self) -> Vec<Option<[f32; 2]>> {
        vec![None]
    }
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        vec![("small-step", &self.s)]
    }
    fn solid(&self) -> Option<crate::solid::Solid> {
        Some(self.solid_state())
    }
}

/// The scattering scene: scene units a femtometre (the picture's edge, `FAR`, 1.4 units
/// out), the ground's height where the push's energy is the alpha's, and the most it rises
/// (as a multiple of that).
pub const RUTH_SCALE: f64 = 1.4 / FAR;
pub const RUTH_RISE: f64 = 0.35;
pub const RUTH_CAP: f64 = 3.;

/// `n` points evenly through a path, laid in the scene's plane (z = −y).
fn ruth_points(path: &[[f64; 2]], n: usize) -> Vec<[f32; 2]> {
    if path.is_empty() {
        return Vec::new();
    }
    let last = path.len() - 1;
    (0..n)
        .filter_map(|i| path.get(i * last / (n - 1).max(1)))
        .map(|p| [(p[0] * RUTH_SCALE) as f32, (-p[1] * RUTH_SCALE) as f32])
        .collect()
}

impl Rutherford {
    /// The alpha over the nucleus's push in three dimensions: the ground as high as the
    /// push's energy against the alpha's at each place (d / r, d the head-on stopping
    /// distance), gold where they are equal; the alpha's path painted on it and the alpha on
    /// it where the model has it; the last shots' paths dim; a round screen with a mark where
    /// each past shot left, at the angle the model turned it through.
    pub fn solid_state(&self) -> crate::solid::Solid {
        use crate::solid::{Solid, View};
        let k = RUTH_SCALE;
        let mut s = Solid::new(
            "rutherford",
            View {
                at: [0., 0.15, 0.],
                distance: 3.9,
                yaw: 0.,
                pitch: 0.62,
            },
        );
        s.put(0, k as f32);
        s.put(
            1,
            if self.charged {
                self.head_on() as f32
            } else {
                0.
            },
        );
        s.put(2, RUTH_RISE as f32);
        s.put(9, (FAR * 1.05 * k) as f32);
        s.put(10, RUTH_CAP as f32);
        let here = match (self.path.last(), self.turned) {
            (Some(p), None) => Some(*p),
            _ => None,
        };
        if let Some(p) = here {
            s.put(3, (p[0] * k) as f32);
            s.put(4, (-p[1] * k) as f32);
            s.put(5, 1.);
        }
        let now = ruth_points(&self.path, 64);
        s.put(6, now.len() as f32);
        for (i, p) in now.iter().enumerate() {
            s.put(16 + 2 * i, p[0]);
            s.put(17 + 2 * i, p[1]);
        }
        let olds: Vec<Vec<[f32; 2]>> = self
            .old
            .iter()
            .rev()
            .take(6)
            .map(|o| ruth_points(o, 16))
            .collect();
        s.put(7, olds.len() as f32);
        for (j, o) in olds.iter().enumerate() {
            for (i, p) in o.iter().enumerate() {
                s.put(144 + 2 * (j * 16 + i), p[0]);
                s.put(145 + 2 * (j * 16 + i), p[1]);
            }
        }
        let shots: Vec<f64> = self
            .shots
            .iter()
            .rev()
            .take(60)
            .map(|a| a[1].to_radians())
            .collect();
        s.put(8, shots.len() as f32);
        for (i, a) in shots.iter().enumerate() {
            s.put(336 + i, *a as f32);
        }
        s.put(395, 0.);
        if self.charged {
            let top = (RUTH_RISE * RUTH_CAP) as f32 + 0.12;
            s.label(
                [0., top, 0.],
                format!("+{}", crate::short(self.z.value())),
                ink::INK,
            );
            let d = (self.head_on() * k) as f32;
            s.label(
                [d * 0.71, RUTH_RISE as f32 + 0.02, d * 0.71],
                format!("{} fm", crate::short(self.head_on())),
                ink::GOLD,
            );
        }
        let screen = (FAR * 1.05 * k) as f32;
        s.label([0., 0.18, screen], "screen", ink::GREEN);
        kit::note(
            &mut s.flat,
            if self.charged {
                "the ground as high as the nucleus's push against the alpha's energy; gold: equal, where a head-on shot stops"
            } else {
                "no charge on the nucleus: no push"
            },
        );
        // The stepping at the alpha.
        s.spots = vec![here.map(|p| [(p[0] * k) as f32, 0.05, (-p[1] * k) as f32])];
        s
    }
}

pub const RUTHERFORD: Lens = Lens {
    scale: Some(-13),
    formula: Some("coulomb"),
    params: RUTH_PARAMS,
    switches: &[Switch::term(
        "the nucleus's charge",
        &["turned through, last shot", "nearest, last shot"],
    )],
    poke: Some("Another shot"),
    ..crate::phys::spine::lens_of("rutherford", "4E", |_| Box::new(Rutherford::new()))
};

#[cfg(test)]
mod tests {
    use super::*;

    /// A step of no time keeps nothing more on the alpha's path.
    #[test]
    fn a_step_of_no_time_keeps_no_point_of_the_path() {
        let mut r = Rutherford::new();
        for _ in 0..10 {
            r.step(crate::dt!(1. / 60.));
        }
        let n = r.path.len();
        r.advance(crate::dt!(0.));
        assert_eq!(r.path.len(), n);
    }
    #[test]
    fn the_scattering_scene_holds_the_alpha_its_path_and_the_shots() {
        let mut r = Rutherford::new();
        for _ in 0..400 {
            r.step(crate::dt!(1. / 60.));
        }
        let s = r.solid_state();
        let d = |i: usize| f64::from(s.data.get(i).copied().unwrap_or(f32::NAN));
        let k = RUTH_SCALE;
        assert!((d(1) - r.head_on()).abs() < 1e-4);
        if let (Some(p), None) = (r.path.last(), r.turned) {
            assert!(d(5) == 1. && (d(3) - p[0] * k).abs() < 1e-5 && (d(4) + p[1] * k).abs() < 1e-5);
        }
        // The path's ends are the model's, and every shot's mark is at the angle it left by.
        let n = d(6) as usize;
        let (first, last) = (r.path.first().copied(), r.path.last().copied());
        if let (Some(a), Some(b)) = (first, last) {
            assert!((d(16) - a[0] * k).abs() < 1e-5 && (d(17) + a[1] * k).abs() < 1e-5);
            assert!(
                (d(14 + 2 * n) - b[0] * k).abs() < 1e-5 && (d(15 + 2 * n) + b[1] * k).abs() < 1e-5
            );
        }
        assert!(!r.shots.is_empty() && d(8) as usize == r.shots.len());
        for (i, shot) in r.shots.iter().rev().enumerate() {
            assert!((d(336 + i) - shot[1].to_radians()).abs() < 1e-5);
        }
        // Without the charge the ground is flat.
        let mut none = Rutherford::new();
        none.switch(0, false);
        assert!(none.solid_state().data.get(1).is_some_and(|v| *v == 0.));
    }
    #[test]
    fn an_alpha_turns_through_rutherfords_angle_and_goes_straight_past_no_charge() {
        for aim in [20., 40., 120.] {
            let mut r = Rutherford::new();
            r.set(&[5., aim, 79.]);
            for _ in 0..4000 {
                r.advance(crate::dt!(1.));
            }
            let a = r.turned.map_or(f64::NAN, Q::value);
            assert!(
                (a / r.law_at(aim) - 1.).abs() < 0.02,
                "{aim}: {a} {}",
                r.law_at(aim)
            );
            assert!(
                (r.closest.value() / nearest_law(head_on(r.energy, r.z), r.aim).value() - 1.).abs()
                    < 0.02,
                "{aim}: {:?}",
                r.closest
            );
        }
        let mut none = Rutherford::new();
        none.switch(0, false);
        for _ in 0..4000 {
            none.advance(crate::dt!(1.));
        }
        assert!(none.turned.is_some_and(|a| a.value().abs() < 1e-9));
    }
}
