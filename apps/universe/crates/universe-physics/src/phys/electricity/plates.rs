use crate::Switch;
use crate::kit::{self, Graph};
use crate::math::functions::along_line;
use crate::math::{Method, Stepper};
use crate::phys::electricity::field_of_drop;
use crate::units::*;
use crate::{Axis, Lens, Model, Observable, Param, Plot, Range, Row, Slider, Stage, Trace, ink};

/// An electron flying between two charged plates.
#[derive(Clone)]
pub struct Plates {
    /// Across, cm, its speed, cm/ns; toward the positive plate, cm, its speed.
    pub s: Stepper,
    pub volts: Q<Volt>,
    pub gap: Q<Centimetre>,
    /// Speed coming in.
    pub speed: Q<MegametrePerSecond>,
    pub field: bool,
    /// At the plates' end: how far toward the plate, cm, and the energy gained, eV (the last
    /// flight's at these settings, kept while the next flies).
    exit: Option<[f64; 2]>,
    /// Where the electron met a plate, cm along it (none yet; infinitely far: it got past).
    hit: Option<Q<Centimetre>>,
    path: Vec<[f64; 2]>,
    pub rest: Q<Second>,
}

/// The sliders, each in its unit.
const VOLTS: Slider<Volt> = Slider::new(
    0,
    Range::new("voltage across the plates", 5., 200., 40.).sym("V"),
);
const GAP: Slider<Centimetre> = Slider::new(1, Range::new("plates apart", 1., 4., 2.));
const SPEED: Slider<MegametrePerSecond> =
    Slider::new(2, Range::new("speed coming in", 2., 20., 6.));

pub const PLATE_PARAMS: &[Param] = &[VOLTS.param, GAP.param, SPEED.param];
/// The plates' length, cm; an electron's charge over its mass, C/kg.
pub const PLATE_LENGTH: f64 = 4.;
pub const CHARGE_OVER_MASS: f64 = 1.758_820_01e11;
/// The same, as quantities.
const LENGTH: Q<Centimetre> = Q::new(PLATE_LENGTH);
const E_OVER_M: Q<CoulombPerKilogram> = Q::new(CHARGE_OVER_MASS);
/// The units the stepper keeps the flight in: a centimetre, and an electronvolt of energy.
const CM: Q<Centimetre> = Q::new(1.);
const EV: Q<ElectronVolt> = Q::new(1.);
const VOLT: Q<Volt> = Q::new(1.);

impl Plates {
    pub(crate) fn new() -> Self {
        let mut p = Self {
            s: Stepper::new(vec![0.; 4], crate::step!(0.005), Method::Symplectic),
            volts: VOLTS.start(),
            gap: GAP.start(),
            speed: SPEED.start(),
            field: true,
            exit: None,
            hit: None,
            path: Vec::new(),
            rest: Q::new(0.),
        };
        p.again();
        p
    }
    pub fn again(&mut self) {
        self.exit = None;
        self.fly();
        self.s.what = (
            "across",
            crate::units::measure::<crate::units::Centimetre>(),
        );
    }
    /// The electron sent in again at the same settings: the last flight's end kept until this
    /// one has its own.
    fn fly(&mut self) {
        // 10⁶ m/s is 0.1 cm/ns.
        self.s.restart(vec![-1., self.speed.value() * 0.1, 0., 0.]);
        (self.hit, self.rest) = (None, Q::new(0.));
        self.path.clear();
    }
    /// The field between the plates: the potential's even fall across the gap, by its own law.
    pub fn strength(&self) -> Q<VoltPerMetre> {
        field_of_drop(self.volts, self.gap.to())
    }
    /// [`Plates::strength`] worked out apart, for the laws the rows are held to.
    fn field_apart(&self) -> Q<VoltPerMetre> {
        (self.volts / self.gap).to()
    }
    /// The pull's acceleration, cm/ns², as the stepper moves it.
    pub fn pull(&self) -> f64 {
        (E_OVER_M * self.strength())
            .to::<MetrePerSecondSquared>()
            .value()
            * 1e-16
    }
    /// The law: how far toward the plate at the plates' end, q V L² / (2 m d v²).
    pub fn law(&self) -> Q<Centimetre> {
        let t = LENGTH / self.speed;
        (E_OVER_M * self.field_apart() * t * t * 0.5).to()
    }
    /// The energy the field gives over the law's sideways way: q E y.
    pub fn law_energy(&self) -> Q<ElectronVolt> {
        (self.field_apart() * self.law() * crate::phys::constants::ELEMENTARY).to()
    }
    /// The energy of motion, eV, at speeds in cm/ns.
    pub fn energy(vx: f64, vy: f64) -> f64 {
        let v2 = (vx * vx + vy * vy) * 1e14;
        0.5 * v2 / CHARGE_OVER_MASS
    }
    pub fn advance(&mut self, dt: crate::Dt) {
        let a = if self.field { self.pull() } else { 0. };
        let mut left = crate::bounded(dt, self.s.h);
        while left > crate::Dt::ZERO && self.hit.is_none() {
            let h = left.at_most(self.s.h.s());
            left -= h;
            let before = self.s.y.first().copied().unwrap_or(0.);
            self.s.advance(h, &|_, y, d| {
                if let ([x, vx, _, vy], [dx, dvx, dy, dvy]) = (y, d) {
                    *dx = *vx;
                    *dy = *vy;
                    *dvx = 0.;
                    *dvy = if (0. ..PLATE_LENGTH).contains(x) {
                        a
                    } else {
                        0.
                    };
                }
            });
            if let [x, vx, y, vy] = *self.s.y.as_slice() {
                self.path.push([x, y]);
                if (0. ..=PLATE_LENGTH).contains(&x) && y >= self.gap.value() / 2. {
                    self.hit = Some(CM * x);
                }
                if before < PLATE_LENGTH && x >= PLATE_LENGTH {
                    let v0 = self.speed.value() * 0.1;
                    let gained = Self::energy(vx, vy) - Self::energy(v0, 0.);
                    self.exit = Some([y, gained]);
                }
                if x > PLATE_LENGTH + 3. {
                    self.hit = Some(Q::new(f64::INFINITY));
                }
            }
        }
    }
}

impl Model for Plates {
    fn set(&mut self, values: &[f64]) {
        let v = (VOLTS.read(values), GAP.read(values), SPEED.read(values));
        if v != (self.volts, self.gap, self.speed) {
            (self.volts, self.gap, self.speed) = v;
            self.again();
        }
    }
    fn switch(&mut self, index: usize, on: bool) {
        if index == 0 && on != self.field {
            self.field = on;
            self.again();
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        // Slowed so the flight takes about two seconds.
        let pace = (PLATE_LENGTH + 4.) / (self.speed.value() * 0.1) / 2.;
        self.advance(dt.at_most(0.1) * pace);
        if self.hit.is_some() {
            self.rest = self.rest + Q::<Second>::from_si(dt.s());
            if self.rest > Q::new(1.5) {
                self.fly();
            }
        }
    }
    fn observables(&self) -> Vec<Observable> {
        let (x, y) = match *self.s.y.as_slice() {
            [x, _, y, _] => (x, y),
            _ => (0., 0.),
        };
        let mut out = match self.exit {
            Some([dy, gained]) => vec![
                Row::new("pulled aside by the plates' end", CM * dy)
                    .against(self.law())
                    .row(),
                Row::new("energy gained", EV * gained)
                    .against(self.law_energy())
                    .row(),
            ],
            // Not out of the plates yet (in flight, or met a plate): it has been pulled aside,
            // and gained, at least what it has so far (judged once that passes the law's).
            None => {
                let gained = match *self.s.y.as_slice() {
                    [_, vx, _, vy] => {
                        Self::energy(vx, vy) - Self::energy(self.speed.value() * 0.1, 0.)
                    }
                    _ => 0.,
                };
                vec![
                    Row::new("pulled aside by the plates' end", CM * y)
                        .against(self.law())
                        .row()
                        .not_by(),
                    Row::new("energy gained", EV * gained)
                        .against(self.law_energy())
                        .row()
                        .not_by(),
                    Row::new("across", CM * x).row(),
                    Row::new("pulled aside", CM * y).row(),
                ]
            }
        };
        if let Some(x) = self.hit.filter(|x| x.value().is_finite()) {
            out.push(Row::new("met the plate at", x).row());
        }
        // The potential falls along a line across the gap: from the middle, E volts a metre.
        // What the electron has crossed of it (to where it left the plates), against the
        // energy it has gained an e.
        if let [_, vx, y, vy] = *self.s.y.as_slice() {
            let gained = Self::energy(vx, vy) - Self::energy(self.speed.value() * 0.1, 0.);
            let y = self.exit.map_or(y, |[dy, _]| dy);
            let crossed = along_line(0., self.strength().value(), (CM * y).to::<Metre>().value());
            out.push(
                Row::new("potential crossed", VOLT * crossed)
                    .against(VOLT * gained)
                    .row(),
            );
        }
        out.push(
            Row::new("field between the plates", self.strength())
                .against(self.field_apart())
                .row(),
        );
        out
    }
    fn draw(&self, stage: &mut Stage) {
        // An electron gun firing between two charged plates (− above, + below, their charge
        // marked while the field is on), the field's lines from + to −, the electron's path
        // where the model has it, and the glowing screen it strikes.
        let k = 0.15f32;
        let at = |x: f64, y: f64| [0.3 + x as f32 * k, 0.5 + y as f32 * k];
        let g = self.gap.value() / 2.;
        for (y, c, out) in [(-g, ink::COOL, -1f32), (g, ink::HOT, 1.)] {
            let a = at(0., y);
            let b = at(PLATE_LENGTH, y);
            kit::block(
                stage,
                [a[0], a[1] + out.min(0.) * 0.025],
                [b[0], b[1] + out.max(0.) * 0.025],
                ink::MUTED,
                0.,
            );
            if self.field {
                for i in 0..10 {
                    let x = a[0] + (b[0] - a[0]) * (i as f32 + 0.5) / 10.;
                    kit::sign(stage, [x, a[1] - out * 0.012], 0.014, out > 0., c);
                }
            }
        }
        if self.field {
            // The field's lines, from the positive plate to the negative.
            for i in 1..8 {
                let x = PLATE_LENGTH * f64::from(i) / 8.;
                stage.arrow(at(x, g * 0.8), at(x, -g * 0.8), 0.0012, ink::DIM, 0.7, 0.);
            }
        }
        // The gun.
        let mouth = at(-0.3, 0.);
        kit::block(
            stage,
            [0.06, mouth[1] - 0.035],
            [mouth[0], mouth[1] + 0.035],
            ink::WALL,
            0.,
        );
        stage.disc([mouth[0] - 0.02, mouth[1]], 0.01, ink::GOLD, 1., 0.6);
        // The screen.
        let sx = at(PLATE_LENGTH + 3., 0.)[0];
        kit::block(
            stage,
            [sx, at(0., -2.2)[1]],
            [sx + 0.02, at(0., 2.2)[1]],
            kit::shade(ink::GREEN, 0.6),
            0.,
        );
        let pts: Vec<[f32; 2]> = self
            .path
            .iter()
            .step_by(4)
            .map(|p| at(p[0], p[1]))
            .collect();
        kit::glow_path(stage, &pts, 0.0015, ink::GOLD, 0.8);
        if let Some(last) = self
            .path
            .last()
            .filter(|p| p[0] >= PLATE_LENGTH + 3. - 0.05)
        {
            stage.disc(at(PLATE_LENGTH + 3., last[1]), 0.012, ink::GREEN, 1., 2.);
        }
        if let [x, _, y, _] = *self.s.y.as_slice() {
            kit::ball(stage, at(x, y), 0.008, ink::GOLD, 1.);
        }
        kit::note(stage, "an electron between two plates");
    }
    fn plot(&self) -> Plot {
        // The law's path: pulled aside as the square of the time between the plates.
        let (e, v) = (self.strength(), self.speed);
        Graph::<Centimetre, Centimetre>::new(
            Axis::new("across", 0., PLATE_LENGTH),
            Axis::new("pulled aside", 0., (self.law().value() * 1.2).max(0.1)),
        )
        .law(move |x| {
            let t = x / v;
            (E_OVER_M * e * t * t * 0.5).to()
        })
        .measured(
            "its path",
            Trace::Line,
            self.path
                .iter()
                .filter(|p| (0. ..=PLATE_LENGTH).contains(&p[0]))
                .step_by(4)
                .map(|p| (CM * p[0], CM * p[1])),
            ink::GOLD,
        )
        .done()
    }
    fn poke(&mut self) {
        self.again();
    }
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        vec![("small-step", &self.s)]
    }
    fn solid(&self) -> Option<crate::solid::Solid> {
        Some(self.solid_state())
    }
}

/// The plates' scene: scene units a centimetre; the screen, cm past the plates' end.
pub const PLATES_SCALE: f64 = 0.45;
pub const PLATES_SCREEN: f64 = 3.;

impl Plates {
    /// Where the electron struck the screen, cm toward the positive plate, if it has.
    pub fn struck(&self) -> Option<f64> {
        self.path
            .last()
            .filter(|p| p[0] >= PLATE_LENGTH + PLATES_SCREEN - 0.05)
            .map(|p| p[1])
    }
    /// The plates in three dimensions: the negative plate above and the positive below
    /// (coloured while charged, the field's lines between them from + to −), the gun, the
    /// electron and its path where the model has them, the screen glowing where it struck.
    pub fn solid_state(&self) -> crate::solid::Solid {
        use crate::solid::{Solid, View};
        let k = PLATES_SCALE;
        let at = |x: f64, y: f64| [(x * k) as f32, (-y * k) as f32];
        let mut s = Solid::new(
            "plates",
            View {
                at: [1.2, -0.05, 0.],
                distance: 5.2,
                yaw: 0.42,
                pitch: 0.2,
            },
        );
        s.put(0, k as f32);
        s.put(1, (self.gap.value() / 2. * k) as f32);
        s.put(2, (PLATE_LENGTH * k) as f32);
        s.put(3, if self.field { 1. } else { 0. });
        if let [x, _, y, _] = *self.s.y.as_slice()
            && x < PLATE_LENGTH + PLATES_SCREEN
        {
            let [ex, ey] = at(x, y);
            s.put(4, ex);
            s.put(5, ey);
            s.put(6, 1.);
        }
        s.put(7, ((PLATE_LENGTH + PLATES_SCREEN) * k) as f32);
        if let Some(y) = self.struck() {
            s.put(8, 1.);
            s.put(9, at(0., y)[1]);
        }
        let last = self.path.len().saturating_sub(1);
        let pts: Vec<[f32; 2]> = (0..64)
            .filter_map(|i| self.path.get(i * last / 63))
            .map(|p| at(p[0], p[1]))
            .collect();
        s.put(10, pts.len() as f32);
        for (i, p) in pts.iter().enumerate() {
            s.put(16 + 2 * i, p[0]);
            s.put(17 + 2 * i, p[1]);
        }
        let g = (self.gap.value() / 2. * k) as f32;
        let mid = (PLATE_LENGTH * k / 2.) as f32;
        if self.field {
            s.label([mid, g + 0.12, 0.6], "−", ink::COOL);
            s.label([mid, -g - 0.12, 0.6], "+", ink::HOT);
        }
        s.label(
            [mid, -g - 0.3, 0.6],
            if self.field {
                format!(
                    "{} V across, {} cm apart",
                    crate::short(self.volts.value()),
                    crate::short(self.gap.value())
                )
            } else {
                format!("uncharged, {} cm apart", crate::short(self.gap.value()))
            },
            ink::DIM,
        );
        if let Some(y) = self.struck() {
            s.label(
                [
                    ((PLATE_LENGTH + PLATES_SCREEN) * k) as f32,
                    at(0., y)[1] + 0.12,
                    0.1,
                ],
                format!("{} cm toward +", crate::short(y)),
                ink::GREEN,
            );
        }
        kit::note(&mut s.flat, "an electron between two plates");
        let [ex, ey] = match *self.s.y.as_slice() {
            [x, _, y, _] => at(x, y),
            _ => [0., 0.],
        };
        s.spots = vec![Some([ex, ey, 0.])];
        s
    }
}

pub const PLATES: Lens = Lens {
    scale: Some(-2),
    formula: Some("potential-energy"),
    params: PLATE_PARAMS,
    switches: &[Switch::term(
        "the field",
        &["pulled aside by the plates' end", "energy gained"],
    )],
    poke: Some("Another electron"),
    ..crate::phys::spine::lens_of("plates", "4C", |_| Box::new(Plates::new()))
};

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_plates_scene_holds_the_electron_its_path_and_where_it_struck() {
        let mut p = Plates::new();
        for _ in 0..600 {
            p.step(crate::dt!(1. / 60.));
            let s = p.solid_state();
            let d = |i: usize| f64::from(s.data.get(i).copied().unwrap_or(f32::NAN));
            let k = PLATES_SCALE;
            if let [x, _, y, _] = *p.s.y.as_slice()
                && d(6) == 1.
            {
                assert!((d(4) - x * k).abs() < 1e-5 && (d(5) + y * k).abs() < 1e-5);
            }
            if let (Some(a), Some(b)) = (p.path.first(), p.path.last()) {
                let n = d(10) as usize;
                assert!((d(16) - a[0] * k).abs() < 1e-5 && (d(17) + a[1] * k).abs() < 1e-5);
                assert!((d(14 + 2 * n) - b[0] * k).abs() < 1e-5);
            }
            if let Some(y) = p.struck() {
                assert!(d(8) == 1. && (d(9) + y * k).abs() < 1e-5);
            }
        }
    }
    #[test]
    fn an_electron_between_plates_is_pulled_aside_as_the_law_says_and_gains_q_times_the_voltage() {
        let mut p = Plates::new();
        p.advance(crate::dt!(20.));
        let [dy, gained] = p.exit.unwrap_or([f64::NAN; 2]);
        // Closed forms: y = (e/m)(V/d)L²/(2v²), and the energy gained e(V/d)y, in eV the
        // field times y.
        let want = 1.758_820_01e11 * (40. / 0.02) * 0.04f64.powi(2) / (2. * 6e6f64.powi(2));
        assert!((dy / 100. / want - 1.).abs() < 0.01, "{dy} {want}");
        assert!((gained / (2000. * dy / 100.) - 1.).abs() < 0.01, "{gained}");
        assert!((p.law().value() / 100. / want - 1.).abs() < 1e-9);
        let mut twice = Plates::new();
        twice.set(&[80., 2., 6.]);
        assert!(((twice.law() / p.law()).value() - 2.).abs() < 1e-9);
        let mut none = Plates::new();
        none.switch(0, false);
        none.advance(crate::dt!(20.));
        assert!(none.exit.is_some_and(|e| e[0].abs() < 1e-12));
    }
}
