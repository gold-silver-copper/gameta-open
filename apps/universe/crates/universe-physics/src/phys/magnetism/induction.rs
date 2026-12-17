use crate::Switch;
use crate::kit::{self, Graph};
use crate::math::linear::dot_of;
use crate::math::number::{power_of, real_power, square_root_of};
use crate::math::{Method, Stepper};
use crate::phys::constants::STANDARD_GRAVITY;
use crate::phys::electricity::current_through;
use crate::phys::magnetism::drive_of;
use crate::units::count::Turns;
use crate::units::*;
use crate::{
    Anchor, Axis, Lens, Model, Observable, Param, Plot, Range, Row, Slider, Stage, Trace, ink,
};

/// A magnet dropped through a coil closed through its own resistance: the voltage round the
/// coil is how fast the magnet's field through it changes (Faraday), the current it drives
/// pulls back on the magnet (Lenz), and what the fall loses is the coil's heat.
#[derive(Clone)]
pub struct Induction {
    /// The magnet's height above the coil's middle, m, and its speed.
    pub fall: Stepper,
    pub turns: Q<Turns>,
    pub drop: Q<Centimetre>,
    pub strength: Q<Microweber>,
    pub gravity: bool,
    pub last_flux: Q<Weber>,
    /// The voltage now: from the change of the field through the coil over the last moment.
    pub emf: Q<Volt>,
    /// The strongest voltage coming in and going out.
    peaks: [Q<Volt>; 2],
    /// The fall as it went.
    trace: Vec<Sample>,
    pub rest: Q<Second>,
    /// The heat the coil's current has made in its resistance so far, ∫ I²R dt.
    pub heat: Q<Joule>,
}

/// A moment of the fall: when, the voltage round the coil, the magnet's height and speed.
#[derive(Clone, Copy)]
struct Sample {
    t: Q<Second>,
    emf: Q<Volt>,
    height: Q<Metre>,
    speed: Q<MetrePerSecond>,
}

/// The sliders, each in its unit.
const TURNS: Slider<Turns> = Slider::new(
    0,
    Range::new("turns of the coil", 10., 500., 200.)
        .whole()
        .sym("N"),
);
const DROP: Slider<Centimetre> = Slider::new(1, Range::new("dropped from", 5., 50., 20.).sym("h"));
const STRENGTH: Slider<Microweber> = Slider::new(
    2,
    Range::new("magnet's field through a turn", 10., 100., 50.).sym("Φ₀"),
);
/// A volt and a second: the units the voltage and the time of the fall are taken in.
const VOLT: Q<Volt> = Q::new(1.);
const SECOND: Q<Second> = Q::new(1.);
const WATT: Q<Watt> = Q::new(1.);

pub const IND_PARAMS: &[Param] = &[TURNS.param, DROP.param, STRENGTH.param];
/// The coil's radius, m.
pub const COIL: f64 = 0.02;
/// The coil's resistance, closing it, and the magnet's mass.
const RESISTANCE: Q<Ohm> = Q::new(5.);
const MAGNET: Q<Gram> = Q::new(10.);
/// The gravity it falls in, m/s².
const G: f64 = STANDARD_GRAVITY.value();

impl Induction {
    pub(crate) fn new() -> Self {
        let mut i = Self {
            fall: Stepper::new(vec![0., 0.], crate::step!(0.00002), Method::Symplectic),
            turns: TURNS.start(),
            drop: DROP.start(),
            strength: STRENGTH.start(),
            gravity: true,
            last_flux: Q::new(0.),
            emf: Q::new(0.),
            peaks: [Q::new(0.); 2],
            trace: Vec::new(),
            rest: Q::new(0.),
            heat: Q::new(0.),
        };
        i.fall.what = (
            "height above the coil",
            crate::units::measure::<crate::units::Metre>(),
        );
        i.again();
        i
    }
    /// The field through one turn with the magnet at height z, Wb: all of it at the coil's
    /// middle, falling off as a small magnet's on its axis.
    pub fn flux(&self, z: f64) -> Q<Weber> {
        self.strength.to::<Weber>() * axial(z)
    }
    pub fn height(&self) -> f64 {
        self.fall.first()
    }
    pub fn speed(&self) -> f64 {
        self.fall.y.get(1).copied().unwrap_or(0.)
    }
    /// The voltage round the coil now.
    pub fn voltage(&self) -> Q<Volt> {
        self.emf
    }
    /// −N dΦ/dt for the magnet at height `z` (m) going at `v` (m/s): the field's slope
    /// along the axis, taken across a micrometre, times the speed; the field's fall-off
    /// worked out apart.
    fn drive(&self, z: f64, v: f64) -> Q<Volt> {
        let e = 1e-6;
        let through = |z: f64| self.strength.to::<Weber>().value() * axial_apart(z);
        let slope = (through(z + e) - through(z - e)) / (2. * e);
        VOLT * (-self.turns.value() * slope * v)
    }
    /// The law (Faraday): −N dΦ/dt, the slope of the field through the coil times the speed.
    pub fn law(&self) -> Q<Volt> {
        self.drive(self.height(), self.speed())
    }
    /// The current round the closed coil now: its voltage over its resistance (Ohm's law).
    pub fn current(&self) -> Q<Milliampere> {
        current_through(self.emf, RESISTANCE).to()
    }
    /// What the coil's pull takes from the fall each second: −F·v, F = −(N dΦ/dz)²·v/R along
    /// the fall.
    pub fn pull_power(&self) -> Q<Watt> {
        let (z, v) = (self.height(), self.speed());
        let linked = self.turns.value() * self.strength.to::<Weber>().value() * slope(z);
        let pull = -linked * linked * v / RESISTANCE.value();
        WATT * -dot_of([0., pull], [0., v])
    }
    /// The law (energy): what the fall has lost, the weight's work m g Δh less the energy of
    /// motion gained, ½ m (v² − v₀²), the speed it was let go at v₀ (gravity as it is).
    pub fn law_heat(&self) -> Q<Joule> {
        let m = MAGNET.to::<Kilogram>();
        let fallen = self.drop.to::<Metre>() - Q::<Metre>::from_si(self.height());
        let v = Q::<MetrePerSecond>::from_si(self.speed());
        let v0 = self.let_go();
        let gained = (m * (v * v - v0 * v0) * 0.5).to::<Joule>();
        (m * STANDARD_GRAVITY * fallen).to::<Joule>() - gained
    }
    /// The law (energy) for its speed: ½ m v² = ½ m v₀² + m g Δh less the coil's heat.
    pub fn law_speed(&self) -> Q<MetrePerSecond> {
        let m = MAGNET.to::<Kilogram>();
        let fallen = self.drop.to::<Metre>() - Q::<Metre>::from_si(self.height());
        let v0 = self.let_go();
        let v2 = v0 * v0 + STANDARD_GRAVITY * fallen * 2. - self.heat * 2. / m;
        v2.max(Q::new(0.)).sqrt().to()
    }
    /// The speed it is let go at: none in free fall; without gravity, the speed it would have
    /// had at the coil, kept.
    fn let_go(&self) -> Q<MetrePerSecond> {
        if self.gravity {
            Q::new(0.)
        } else {
            let v2: Q<JoulePerKilogram> = (STANDARD_GRAVITY * self.drop.to::<Metre>() * 2.).to();
            Q::from_si(square_root_of(v2.si()))
        }
    }
    pub fn again(&mut self) {
        let z = self.drop.to::<Metre>().value();
        // Without gravity it comes down at the speed it would have had at the coil.
        let v = -self.let_go().value();
        self.fall.restart(vec![z, v]);
        self.last_flux = self.flux(z);
        (self.emf, self.rest, self.heat) = (Q::new(0.), Q::new(0.), Q::new(0.));
        self.peaks = [Q::new(0.); 2];
        self.trace.clear();
    }
    /// Run `dt` seconds, in the stepper's own short steps.
    pub fn advance(&mut self, dt: crate::Dt) {
        let g = if self.gravity { G } else { 0. };
        // Lenz: the coil's current I = −N (dΦ/dz) v / R pulls on the magnet with
        // N (dΦ/dz) I, against its motion: (N dΦ/dz)² v / (R m), per metre a second.
        let linked = self.turns.value() * self.strength.to::<Weber>().value();
        let per = 1. / (RESISTANCE.value() * MAGNET.to::<Kilogram>().value());
        // Whole steps of the stepper's own; the rest owed to the next frame.
        self.fall.owed += crate::bounded(dt, self.fall.h).s();
        let steps = (self.fall.owed / self.fall.h.s()).floor();
        self.fall.owed -= steps * self.fall.h.s();
        if steps < 1. {
            return;
        }
        for _ in 0..steps as usize {
            self.fall.once(&|_, y, d| {
                if let ([z, v], [dz, dv]) = (y, d) {
                    let pull = linked * slope(*z);
                    *dz = *v;
                    *dv = -g - pull * pull * per * *v;
                }
            });
            let flux = self.flux(self.height());
            // Faraday: the drive round the turns from the field's change over the step.
            self.emf = drive_of(
                flux - self.last_flux,
                SECOND * self.fall.h.s(),
                self.turns.value(),
            );
            self.last_flux = flux;
            // Its current (Ohm's law) heating the coil, I²R over the step.
            let i = current_through(self.emf, RESISTANCE);
            self.heat = self.heat + (i * i * RESISTANCE * (SECOND * self.fall.h.s())).to::<Joule>();
            let slot = usize::from(self.height() < 0.);
            if let Some(p) = self.peaks.get_mut(slot)
                && self.emf.value().abs() > p.value().abs()
            {
                *p = self.emf;
            }
        }
        self.trace.push(Sample {
            t: SECOND * self.fall.t,
            emf: self.emf,
            height: Q::from_si(self.height()),
            speed: Q::from_si(self.speed()),
        });
    }
}

/// The share of a magnet's field through one turn with it at height `z` (m) on the coil's
/// axis, a small magnet's: (a²/(a² + z²))^{3/2}, and its slope along the axis, per metre;
/// the powers by their own law.
fn axial(z: f64) -> f64 {
    real_power(COIL * COIL / (COIL * COIL + z * z), 1.5)
}
fn slope(z: f64) -> f64 {
    -3. * power_of(COIL, 3) * z / real_power(COIL * COIL + z * z, 2.5)
}

/// [`axial`] worked out apart, for the law the rows are held to.
fn axial_apart(z: f64) -> f64 {
    (COIL * COIL / (COIL * COIL + z * z)).powf(1.5)
}

impl Model for Induction {
    fn set(&mut self, values: &[f64]) {
        let v = (TURNS.read(values), DROP.read(values), STRENGTH.read(values));
        if v != (self.turns, self.drop, self.strength) {
            (self.turns, self.drop, self.strength) = v;
            self.again();
        }
    }
    fn switch(&mut self, index: usize, on: bool) {
        if index == 0 && on != self.gravity {
            self.gravity = on;
            self.again();
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        let dt = dt.at_most(0.1);
        if self.height() > -0.25 {
            // A tenth as fast as life.
            self.advance(dt * 0.1);
        } else {
            self.rest = self.rest + SECOND * dt.s();
            if self.rest > Q::new(1.5) {
                self.again();
            }
        }
    }
    fn observables(&self) -> Vec<Observable> {
        let [coming, going] = self.peaks;
        let mut out = vec![
            Row::new("voltage round the coil", self.voltage().to::<Millivolt>())
                .against(self.law().to())
                .row(),
            Row::new("largest, coming in", coming.to::<Millivolt>()).row(),
            Row::new("largest, going out", going.to::<Millivolt>()).row(),
            Row::new("current round the coil", self.current())
                .against((self.emf / RESISTANCE).to())
                .row(),
            // The coil's pull on the magnet against its fall, −(N dΦ/dz)²·v/R up: what it
            // takes from the fall each second, −F·v (the dot product), against the heat it
            // makes, I²R, I from the voltage worked out apart.
            Row::new(
                "pull's work a second, −F·v",
                self.pull_power().to::<Milliwatt>(),
            )
            .against((self.emf * self.emf / RESISTANCE).to())
            .row(),
            Row::new(
                "magnet's speed",
                Q::<MetrePerSecond>::from_si(-self.speed()),
            )
            .against(self.law_speed())
            .row(),
        ];
        // The heat is scored once the magnet is through the coil's middle: far above it both
        // the heat and the fall's loss are next to nothing.
        if self.height() < 0. {
            out.push(
                Row::new("heat in the coil", self.heat.to::<Millijoule>())
                    .against(self.law_heat().to())
                    .row(),
            );
        }
        out
    }
    fn draw(&self, stage: &mut Stage) {
        // A glass tube standing upright, a copper coil wound round its middle (a winding
        // drawn for every ten turns), the bar magnet where the model has it (north red, south
        // blue) with its field's lines; the coil's ends to a meter whose needle swings either
        // way as the voltage round the coil (a gold tick at Faraday's law); beside it the
        // voltage over the fall.
        let (cx, half) = (0.42f32, 0.045f32);
        let y = |z: f64| 0.5 - 1.6 * z as f32;
        let m = y(self.height());
        let shown = (0.02..0.98).contains(&m);
        if shown {
            kit::FieldLines {
                charges: vec![([cx, m - 0.04], 1.), ([cx, m + 0.04], -1.)],
                per: 6,
                color: ink::VIOLET,
                arrows: false,
            }
            .draw(stage);
        }
        kit::glass(stage, [cx - half, 0.03], [cx + half, 0.97]);
        let windings = ((self.turns.value() / 10.).round() as usize).clamp(1, 50);
        let (c0, c1) = (0.44f32, 0.56f32);
        for i in 0..windings {
            let cy = c0 + (c1 - c0) * (i as f32 + 0.5) / windings as f32;
            stage.line(
                [cx - half - 0.02, cy + 0.004],
                [cx + half + 0.02, cy - 0.004],
                0.0028,
                ink::WARM,
                1.,
                0.25,
            );
        }
        if shown {
            kit::block(stage, [cx - 0.022, m - 0.06], [cx + 0.022, m], ink::HOT, 0.);
            kit::block(
                stage,
                [cx - 0.022, m],
                [cx + 0.022, m + 0.06],
                ink::COOL,
                0.,
            );
            stage.tag([cx, m - 0.03], "N", ink::INK, Anchor::Middle);
            stage.tag([cx, m + 0.03], "S", ink::INK, Anchor::Middle);
        }
        stage.tag(
            [cx + 0.1, c1 + 0.04],
            format!("{} turns", crate::short(self.turns.value())),
            ink::WARM,
            Anchor::Start,
        );
        // The meter, zero in the middle.
        let top = self
            .peaks
            .iter()
            .fold(1e-6f64, |a, p| a.max(p.value().abs()))
            * 1000.;
        let full = crate::phys::nice(top);
        let meter = kit::Dial {
            at: [0.78, 0.32],
            radius: 0.11,
            min: -full,
            max: full,
            value: self.emf.to::<Millivolt>().value(),
            law: Some(self.law().to::<Millivolt>().value()),
            unit: crate::units::measure::<crate::units::Millivolt>(),
            color: ink::GOLD,
            name: "V",
            below: true,
        };
        let lead = |stage: &mut Stage, pts: &[[f32; 2]]| {
            stage.path(pts, kit::pen::FINE, kit::shade(ink::WARM, 0.2), 1., 0.);
        };
        lead(stage, &[[cx + half + 0.02, c0], [0.6, c0], [0.7, 0.4]]);
        lead(stage, &[[cx + half + 0.02, c1], [0.64, c1], [0.86, 0.4]]);
        meter.draw(stage);
        // Its voltage over the fall.
        let t1 = self.trace.last().map_or(1., |p| p.t.value()).max(0.05);
        let top = top / 1000.;
        let pts: Vec<[f32; 2]> = self
            .trace
            .iter()
            .step_by(3)
            .map(|p| {
                [
                    0.98 + 0.52 * (p.t.value() / t1) as f32,
                    0.75 - 0.16 * (p.emf.value() / top) as f32,
                ]
            })
            .collect();
        stage.line([0.98, 0.75], [1.5, 0.75], 0.001, ink::WALL, 1., 0.);
        kit::glow_path(stage, &pts, 0.002, ink::GOLD, 1.);
        stage.tag(
            [0.98, 0.55],
            "voltage over the fall",
            ink::MUTED,
            Anchor::Start,
        );
        kit::note(
            stage,
            "a magnet falls through a coil; shown ten times slower",
        );
    }
    fn plot(&self) -> Plot {
        let top = self
            .peaks
            .iter()
            .fold(1e-6f64, |a, p| a.max(p.value().abs()))
            * 1000.;
        let t1 = self.trace.last().map_or(0.3, |p| p.t.value()).max(0.05);
        // The law over the same fall: the field's slope times the speed, at the heights and
        // speeds the magnet had then.
        Graph::<Second, Millivolt>::new(
            Axis::new("time", 0., t1),
            Axis::new("voltage round the coil", -top * 1.2, top * 1.2),
        )
        .law(|t| {
            let t = t.value();
            let at = self
                .trace
                .partition_point(|p| p.t.value() < t)
                .min(self.trace.len().saturating_sub(1));
            self.trace.get(at).map_or(Q::new(0.), |p| {
                self.drive(p.height.value(), p.speed.value()).to()
            })
        })
        .measured(
            "change of the field, a moment",
            Trace::Line,
            self.trace.iter().map(|p| (p.t, p.emf.to())),
            ink::GOLD,
        )
        .done()
    }
    fn poke(&mut self) {
        self.again();
    }
    fn spots(&self) -> Vec<Option<[f32; 2]>> {
        vec![Some([
            0.4,
            (0.5 - 1.6 * self.height() as f32).clamp(0.05, 0.95),
        ])]
    }
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        vec![("small-step", &self.fall)]
    }
    fn solid(&self) -> Option<crate::solid::Solid> {
        Some(self.solid_state())
    }
}

/// The coil scene's scale, scene units a metre.
pub const COIL_SCALE: f64 = 12.;

impl Induction {
    /// The full scale of the meter, mV: a round number above the largest voltage so far.
    pub fn full_scale(&self) -> f64 {
        let top = self
            .peaks
            .iter()
            .fold(1e-6f64, |a, p| a.max(p.value().abs()))
            * 1000.;
        crate::phys::nice(top)
    }
    /// The magnet falling through the coil in three dimensions, to the model's scale (the
    /// coil's radius is the model's; the bar's length and the winding's length are the
    /// picture's): the bar at the model's height, its field's lines, the meter's needle at
    /// the voltage round the coil with a gold tick at Faraday's law.
    pub fn solid_state(&self) -> crate::solid::Solid {
        use crate::solid::{Solid, View};
        let k = COIL_SCALE;
        let mut s = Solid::new(
            "coil",
            View {
                at: [0.55, 0.25, 0.],
                distance: 4.3,
                yaw: 0.,
                pitch: 0.12,
            },
        );
        let coil = (COIL * k) as f32;
        let y = (self.height() * k) as f32;
        let full = self.full_scale();
        // The needle's swing: a full scale either way is 1.05 rad from upright.
        let swing = |mv: f64| (mv / full).clamp(-1.1, 1.1) * 1.05;
        s.put(0, k as f32);
        s.put(1, coil);
        s.put(2, coil * 0.8);
        s.put(3, (self.turns.value() / 10.).round().clamp(1., 50.) as f32);
        s.put(4, y);
        s.put(5, coil * 1.1);
        s.put(6, if (-3.2..6.).contains(&y) { 1. } else { 0. });
        s.put(8, swing(self.emf.to::<Millivolt>().value()) as f32);
        s.put(9, swing(self.law().to::<Millivolt>().value()) as f32);
        s.put(10, coil * 0.78);
        s.put(11, 6.);
        s.put(12, -3.2);
        s.label(
            [1.3, 0.72, 0.1],
            format!("{} mV", crate::short(self.emf.to::<Millivolt>().value())),
            ink::GOLD,
        );
        // The scale's ends to as many places as a small scale needs.
        let dp = (-full.log10().floor()).clamp(0., 6.) as usize;
        s.label([0.98, 0.0, 0.1], format!("−{full:.dp$} mV"), ink::MUTED);
        s.label([1.62, 0.0, 0.1], format!("+{full:.dp$} mV"), ink::MUTED);
        s.label(
            [-coil - 0.1, 0., 0.],
            format!("{} turns", crate::short(self.turns.value())),
            ink::WARM,
        );
        kit::note(
            &mut s.flat,
            format!(
                "magnet {} cm {} the coil, falling {} m/s; ten times slower",
                crate::short(self.height().abs() * 100.),
                if self.height() < 0. { "below" } else { "above" },
                crate::short(-self.speed())
            ),
        );
        s.spots = vec![Some([0., y, 0.])];
        s
    }
}

pub const INDUCTION: Lens = Lens {
    scale: Some(-1),
    params: IND_PARAMS,
    switches: &[Switch::term("gravity speeding it", &["magnet's speed"])],
    poke: Some("Drop it again"),
    ..crate::phys::spine::lens_of("induction", "4C", |_| Box::new(Induction::new()))
};

#[cfg(test)]
mod tests {
    use super::*;

    /// A second of a screen of any frame rate runs the fall a tenth of a second's steps, to one.
    #[test]
    fn a_fast_screen_steps_the_fall_as_often_as_a_slow_one() {
        for hz in [60_u32, 144, 165] {
            let mut m = Induction::new();

            let before = m.fall.t / m.fall.h.s();
            for _ in 0..hz {
                m.step(crate::Dt::new(1. / f64::from(hz)).unwrap());
            }
            let ran = m.fall.t / m.fall.h.s() - before;
            assert!((ran - 0.1 / m.fall.h.s()).abs() <= 1., "{hz} Hz: {ran}");
        }
    }
    /// A step that takes no whole step of the stepper's samples nothing: the trace grows only
    /// as the fall runs.
    #[test]
    fn a_step_of_no_whole_step_adds_no_sample() {
        let mut m = Induction::new();
        m.step(crate::dt!(1. / 60.));
        let n = m.trace.len();
        for _ in 0..10 {
            m.step(crate::dt!(0.));
        }
        assert_eq!(m.trace.len(), n, "zero-time steps");
        let mut m = Induction::new();
        m.advance(crate::Dt::new(m.fall.h.s() * 0.25).unwrap());
        assert!(m.trace.is_empty(), "a quarter step: {}", m.trace.len());
    }
    #[test]
    fn the_coil_scene_holds_the_magnets_height_and_the_meter_reads_the_voltage() {
        let mut i = Induction::new();
        for _ in 0..90 {
            i.step(crate::dt!(1. / 60.));
        }
        let s = i.solid_state();
        let d = |k: usize| f64::from(s.data.get(k).copied().unwrap_or(f32::NAN));
        assert!((d(4) - i.height() * COIL_SCALE).abs() < 1e-5);
        assert!((d(1) - COIL * COIL_SCALE).abs() < 1e-6);
        let full = i.full_scale();
        assert!(
            (d(8) - (i.emf.to::<Millivolt>().value() / full).clamp(-1.1, 1.1) * 1.05).abs() < 1e-5
        );
        let law = i.law().value();
        assert!((d(9) - (law * 1000. / full).clamp(-1.1, 1.1) * 1.05).abs() < 1e-5);
        // The needle swings the way the voltage has its sign.
        assert!(d(8) * i.emf.value() >= 0.);
    }
    #[test]
    fn the_voltage_round_the_coil_is_the_fields_change_and_larger_going_out() {
        let mut i = Induction::new();
        let mut worst = 0f64;
        while i.height() > -0.2 {
            i.advance(crate::dt!(0.0005));
            let scale = i.peaks.iter().fold(1e-9f64, |a, p| a.max(p.value().abs()));
            // Closed form: −N dΦ/dz · v, Φ(z) = Φ₀ (a²/(a² + z²))^{3/2}, so
            // dΦ/dz = −3 Φ₀ a³ z / (a² + z²)^{5/2}.
            let (z, a, phi) = (i.height(), COIL, 50e-6);
            let slope = -3. * phi * a.powi(3) * z / (a * a + z * z).powf(2.5);
            let want = -200. * slope * i.speed();
            assert!((i.law().value() - want).abs() < 1e-6 * scale.max(1e-9) + 1e-9);
            worst = worst.max((i.emf.value() - want).abs() / scale);
        }
        assert!(worst < 0.05, "{worst}");
        // Faster on the way out: a larger voltage, the other way.
        assert!(
            i.peaks[1].value().abs() > i.peaks[0].value().abs()
                && i.peaks[0].value() * i.peaks[1].value() < 0.,
            "{:?}",
            i.peaks
        );
        let mut steady = Induction::new();
        steady.switch(0, false);
        while steady.height() > -0.2 {
            steady.advance(crate::dt!(0.0005));
        }
        // Without gravity it comes in and goes out at the coil's pace but for Lenz's pull:
        // slower going out, so a smaller voltage.
        let ratio = steady.peaks[1].value().abs() / steady.peaks[0].value().abs();
        assert!(ratio < 1. && ratio > 0.8, "{ratio}");
    }

    /// Lenz: the closed coil's current pulls back on the magnet, so it leaves slower than
    /// free fall would have it (the open coil it had let it fall freely: √(2 g Δh) to the
    /// metre a second), and what the fall loses, m g Δh − ½ m v², is the coil's heat ∫ I²R dt
    /// (to 1%, the steps' own error).
    /// Dropped 20 cm to 20 cm below the coil, free fall gives √(2 · 9.807 · 0.4) = 2.801 m/s.
    #[test]
    fn the_closed_coil_pulls_back_and_its_heat_is_what_the_fall_lost() {
        let mut i = Induction::new();
        while i.height() > -0.2 {
            i.advance(crate::dt!(0.0005));
        }
        let free = (2. * 9.806_65 * (0.2 - i.height())).sqrt();
        let speed = -i.speed();
        assert!(speed < free * 0.999 && speed > free * 0.8, "{speed} {free}");
        let (heat, law) = (i.heat.value(), i.law_heat().value());
        // To the steps' own error, steps of 20 µs.
        assert!(heat > 0. && (heat / law - 1.).abs() < 0.01, "{heat} {law}");
    }
}
