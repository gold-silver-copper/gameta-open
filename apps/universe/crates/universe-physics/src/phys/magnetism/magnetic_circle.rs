//! A charge in a magnetic field: its place and velocity stepped in small steps, the force
//! always across its motion (q v × B). It goes round in a circle of radius m v / (q B), in a
//! time 2π m / (q B) that does not depend on its speed; without the field it goes straight.

use crate::algebra::{self, Algebra, Build, Form, Letter, Run, Spec, Vector};
use crate::kit::{self, Graph};
use crate::math::linear::{along_axis, cross_of, dot_of};
use crate::math::trigonometry::{angle, long_side, radius_through};
use crate::math::{Method, Stepper};
use crate::phys::constants::{ELEMENTARY, PROTON_MASS};
use crate::phys::dynamics::centripetal_of;
use crate::phys::magnetism::push_in_plane;
use crate::units::*;
use crate::{
    Anchor, Axis, Lens, Model, Observable, Param, Plot, Range, Row, Slider, Stage, Tape, Trace, ink,
};
use std::f64::consts::PI;

#[derive(Clone)]
pub struct Magnet {
    /// x, y (cm) and their speeds (cm/µs).
    pub s: Stepper,
    pub field: Q<Millitesla>,
    pub speed: Q<KilometrePerSecond>,
    pub on: bool,
    /// The particle's mass (its charge is one proton's).
    pub mass: Q<ProtonMass>,
    pub path: Tape,
    /// Farthest apart two places on the path so far (the circle's width); how far the
    /// velocity has turned.
    pub width: Q<Centimetre>,
    pub angle: Q<Radian>,
    tried: Vec<[f64; 2]>,
}

/// The units the stepper keeps the flight in: a centimetre, a microsecond; and a millitesla,
/// a radian.
const CM: Q<Centimetre> = Q::new(1.);
const MICROSECOND: Q<Microsecond> = Q::new(1.);
const MILLITESLA: Q<Millitesla> = Q::new(1.);
const RADIAN: Q<Radian> = Q::new(1.);
const ONE: Q<Pure> = Q::new(1.);

/// The sliders, each in its unit.
const FIELD: Slider<Millitesla> = Slider::new(0, Range::new("field B", 1., 10., 4.));
const SPEED: Slider<KilometrePerSecond> = Slider::new(1, Range::new("speed", 100., 1000., 400.));

pub const MAGNET_PARAMS: &[Param] = &[FIELD.param, SPEED.param];

/// The letters of the form, each with the unit it is read in.
const B: Letter<Millitesla> = Letter::new("B");
const V: Letter<KilometrePerSecond> = Letter::new("v");
const QM: Letter<CoulombPerKilogram> = Letter::new("q/m");
const W: Letter<PerMicrosecond> = Letter::new("ω");
const V0: Letter<CentimetrePerMicrosecond> = Letter::new("v₀");
const R: Letter<Centimetre> = Letter::new("r");
const X: Letter<Centimetre> = Letter::new("x");
const Y: Letter<Centimetre> = Letter::new("y");
const VX: Letter<CentimetrePerMicrosecond> = Letter::new("vx");
const VY: Letter<CentimetrePerMicrosecond> = Letter::new("vy");
const AX: Letter<CentimetrePerMicrosecondSquared> = Letter::new("ax");
const AY: Letter<CentimetrePerMicrosecondSquared> = Letter::new("ay");

/// The radius of the circle a charge of one proton's at `speed` makes in `field`: m v / (q B).
pub fn cyclotron_radius(
    mass: Q<ProtonMass>,
    speed: Q<KilometrePerSecond>,
    field: Q<Millitesla>,
) -> Q<Centimetre> {
    (mass * speed / (ELEMENTARY * field)).to()
}

impl Magnet {
    pub(crate) fn new() -> Self {
        let mut m = Self {
            s: Stepper::new(vec![0.; 4], crate::step!(1e-4), Method::Euler),
            field: FIELD.start(),
            speed: SPEED.start(),
            on: true,
            mass: Q::new(1.),
            path: Tape::new(900),
            width: Q::new(0.),
            angle: Q::new(0.),
            tried: Vec::new(),
        };
        m.again();
        m
    }
    pub fn again(&mut self) {
        // In cm and µs: a km/s is a tenth of a cm/µs.
        // Started a radius from the middle, so that it circles round the middle (or, with no
        // field, crosses it).
        let r = self.radius().value();
        let start = if self.on { [0., r] } else { [-1.1 * r, 0.] };
        let v0 = self.speed.to::<CentimetrePerMicrosecond>().value();
        self.s.restart(vec![start[0], start[1], v0, 0.]);
        self.s.what = ("x", crate::units::measure::<crate::units::Centimetre>());
        self.path.clear();
        self.width = Q::new(0.);
        self.angle = Q::new(0.);
    }
    /// The place (cm) and velocity (cm/µs) the stepper holds.
    pub(crate) fn flight(&self) -> ([f64; 2], [f64; 2]) {
        match *self.s.y.as_slice() {
            [x, y, vx, vy] => ([x, y], [vx, vy]),
            _ => ([0.; 2], [0.; 2]),
        }
    }
    /// Angular rate, 1/µs: q B / m.
    pub fn omega(&self) -> f64 {
        if self.on {
            (ELEMENTARY * self.field / self.mass)
                .to::<PerMicrosecond>()
                .value()
        } else {
            0.
        }
    }
    /// The law: the radius m v / (q B).
    pub fn radius(&self) -> Q<Centimetre> {
        cyclotron_radius(self.mass, self.speed, self.field)
    }
    /// The law: once round in 2π m / (q B).
    pub fn period(&self) -> Q<Microsecond> {
        (self.mass / (ELEMENTARY * self.field) * (2. * PI)).to()
    }
    /// The circle's width measured, halved: the radius.
    pub fn measured_radius(&self) -> Q<Centimetre> {
        self.width / 2.
    }
    /// Turns made, measured from the velocity's own turning.
    pub fn turns(&self) -> f64 {
        self.angle.value() / (2. * PI)
    }
    pub fn advance(&mut self, micros: crate::Dt) {
        let w = self.omega();
        self.s.h =
            crate::Step::new(if w > 0. { (0.002 / w).min(0.01) } else { 0.01 }).unwrap_or(self.s.h);
        let mut left = crate::bounded(micros, crate::step!(0.05));
        while left.s() > 1e-12 {
            let h = left.at_most(0.05);
            left -= h;
            let (_, [bx, by]) = self.flight();
            self.s.advance(h, &|_, y, d| {
                if let ([_, _, vx, vy], [dx, dy, dvx, dvy]) = (y, d) {
                    *dx = *vx;
                    *dy = *vy;
                    // The force across the motion: a = (q/m) v × B, B out of the page.
                    *dvx = w * vy;
                    *dvy = -w * vx;
                }
            });
            let (p, [ax, ay]) = self.flight();
            // How far the velocity turned: the angle back from its cross and dot products
            // with the one before.
            let (v0, v1) = ([bx, by, 0.], [ax, ay, 0.]);
            let [.., across] = cross_of(v0, v1);
            let turned = angle(across, dot_of(v0, v1));
            self.angle = self.angle + RADIAN * turned.abs();
            for q in self.path.to_vec() {
                self.width = self.width.max(CM * long_side(p[0] - q[0], p[1] - q[1]));
            }
            self.path.push(p);
        }
    }
}

/// A magnet's pole face from `min` to `max` behind the page, its field into the page
/// marked ⊗ every `gap`.
pub fn field_into_page(stage: &mut Stage, min: [f32; 2], max: [f32; 2], gap: f32) {
    stage.rect(min, max, 0.03, kit::shade(ink::VIOLET, 0.8), 0.6, 0.);
    kit::outline(
        stage,
        min,
        max,
        kit::pen::HAIR,
        kit::shade(ink::VIOLET, 0.4),
        0.8,
    );
    let (nx, ny) = (
        ((max[0] - min[0]) / gap).floor() as usize,
        ((max[1] - min[1]) / gap).floor() as usize,
    );
    for i in 0..nx {
        for j in 0..ny {
            let c = [
                min[0] + (i as f32 + 0.5) * (max[0] - min[0]) / nx as f32,
                min[1] + (j as f32 + 0.5) * (max[1] - min[1]) / ny as f32,
            ];
            let r = 0.011;
            stage.ring(c, r, kit::pen::HAIR, ink::VIOLET, 0.45, 0.);
            let d = r * 0.6;
            stage.line(
                [c[0] - d, c[1] - d],
                [c[0] + d, c[1] + d],
                kit::pen::HAIR,
                ink::VIOLET,
                0.45,
                0.,
            );
            stage.line(
                [c[0] - d, c[1] + d],
                [c[0] + d, c[1] - d],
                kit::pen::HAIR,
                ink::VIOLET,
                0.45,
                0.,
            );
        }
    }
}

impl Model for Magnet {
    fn set(&mut self, values: &[f64]) {
        let v = (FIELD.read(values), SPEED.read(values));
        if v != (self.field, self.speed) {
            (self.field, self.speed) = v;
            self.again();
        }
    }
    fn switch(&mut self, index: usize, on: bool) {
        if index == 0 && on != self.on {
            self.on = on;
            self.again();
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        // A turn in about three seconds.
        self.advance(dt.at_most(0.1) * self.period().value() / 3.);
        if self.turns() >= 1. {
            let (b, r) = (self.field.value(), self.measured_radius().value());
            self.tried.retain(|q| (q[0] - b).abs() > 0.1);
            self.tried.push([b, r]);
        }
        if self.turns() > 3. || self.s.t > 4. * self.period().value() {
            self.again();
        }
    }
    fn observables(&self) -> Vec<Observable> {
        let mut out = Vec::new();
        let t = MICROSECOND * self.s.t;
        if self.turns() >= 0.5 {
            out.push(
                Row::new("radius of the circle", self.measured_radius())
                    .against(self.radius())
                    .row(),
            );
        }
        if self.turns() > 0.01 && self.on {
            out.push(
                Row::new("time for a turn", t / self.turns())
                    .against(self.period())
                    .row(),
            );
        }
        // How far the velocity has turned, against the field's ω t: without the field it does not.
        if self.s.t > 0. {
            let turned = self.angle.to::<Degree>();
            let law = Q::<Degree>::new(360.) * (t / self.period()).value();
            out.push(Row::new("turned through", turned).against(law).row());
        }
        out.push(Row::new("time", t).row());
        out
    }
    fn draw(&self, stage: &mut Stage) {
        // The magnet's pole face behind the page, the field going into the page marked ⊗
        // across it while it is on; the proton's path from the middle.
        if self.on {
            field_into_page(stage, [0.08, 0.06], [1.52, 0.96], 0.12);
        }
        let reach = (self.radius().value() * 2.4).max(1e-6);
        let k = 0.8 / reach;
        let at = |p: [f64; 2]| [(0.8 + p[0] * k) as f32, (0.5 + p[1] * k) as f32];
        let pts: Vec<[f32; 2]> = self.path.to_vec().iter().map(|p| at(*p)).collect();
        stage.path(&pts, 0.003, ink::GOLD, 0.9, 0.4);
        let (p, v) = self.flight();
        stage.disc(at(p), 0.012, ink::HOT, 1., 0.9);
        let vl = v[0].hypot(v[1]).max(1e-12);
        let a = at(p);
        let [vx, vy] = [(v[0] / vl) as f32, (v[1] / vl) as f32];
        kit::push(stage, a, [vx * 0.08, vy * 0.08], ink::INK);
        if self.on {
            // The force, across the velocity, as computed: (vy, −vx).
            kit::push(stage, a, [vy * 0.06, -vx * 0.06], ink::GREEN);
        }
        kit::note(stage, "a proton; ⊗: B into the page");
        stage.tag(
            [1.54, 0.07],
            "white: velocity · green: force",
            ink::MUTED,
            Anchor::End,
        );
    }
    fn plot(&self) -> Plot {
        let top = self.radius_at(Q::new(1.)).value() * 1.05;
        Graph::<Millitesla, Centimetre>::new(
            Axis::new("field B", 0., 10.5),
            Axis::new("radius", 0., top),
        )
        .law(|b| self.radius_at(b.max(Q::new(0.8))))
        .measured(
            "measured",
            Trace::Dots,
            self.tried.iter().map(|[b, r]| (MILLITESLA * *b, CM * *r)),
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

/// One charge in the magnet scene: where it is and its velocity and force (scene units, in
/// the plane), its ink (1 warm, 2 blue, 3 orange), and whether it has landed.
pub struct MagCharge {
    at: [f64; 2],
    v: [f64; 2],
    f: [f64; 2],
    pub ink: f32,
    pub landed: bool,
}

impl MagCharge {
    /// A charge drawn at `at`, its speed and pull as arrows `v` and `f`, in the scene's units.
    pub fn new(at: [f64; 2], v: [f64; 2], f: [f64; 2], ink: f32, landed: bool) -> Self {
        Self {
            at,
            v,
            f,
            ink,
            landed,
        }
    }
    /// Where it is, cm across and up.
    pub fn at(&self) -> [f64; 2] {
        self.at
    }
}

/// The magnet scene's buffer: `mode` 1 a charge circling, 2 a spectrometer with its slit at
/// `slit`; the poles' radius and half gap; the charges and their paths, in scene units of the
/// plane (the model's x, y as the scene's x, z).
pub fn magnet_solid(
    mode: f32,
    on: bool,
    poles: [f32; 2],
    slit: f32,
    charges: &[MagCharge],
    paths: &[Vec<[f64; 2]>],
) -> crate::solid::Solid {
    use crate::solid::{Solid, View};
    let mut s = Solid::new(
        "magnet",
        View {
            at: [0., -0.1, 0.2],
            distance: 6.4,
            yaw: 0.,
            pitch: 0.62,
        },
    );
    s.put(0, mode);
    s.put(1, if on { 1. } else { 0. });
    s.put(2, poles[0]);
    s.put(3, poles[1]);
    s.put(4, charges.len().min(2) as f32);
    s.put(5, slit);
    for (j, c) in charges.iter().take(2).enumerate() {
        let b = 8 + 10 * j;
        let vals = [c.at[0], c.at[1], c.v[0], c.v[1], c.f[0], c.f[1]];
        for (i, v) in vals.iter().enumerate() {
            s.put(b + i, *v as f32);
        }
        s.put(b + 6, c.ink);
        s.put(b + 7, 0.07);
        s.put(b + 8, if c.landed { 1. } else { 0. });
    }
    // Each path at most 120 points, taken evenly along it, ending where the charge is.
    let m = paths.iter().map(Vec::len).max().unwrap_or(0).min(120);
    s.put(30, m as f32);
    s.put(31, paths.len().min(2) as f32);
    for (j, path) in paths.iter().take(2).enumerate() {
        let n = path.len();
        for i in 0..m {
            let k = if m > 1 && n > 0 {
                i * (n - 1) / (m - 1)
            } else {
                0
            };
            let q = path.get(k).or(path.last()).copied().unwrap_or([0.; 2]);
            s.put(40 + 240 * j + 2 * i, q[0] as f32);
            s.put(40 + 240 * j + 2 * i + 1, q[1] as f32);
        }
    }
    s
}

impl Magnet {
    /// The charge between the poles in three dimensions: its circle drawn 1.25 scene units
    /// across whatever its radius (the radius written beside it), its velocity and the force
    /// q v × B the model turns it by.
    pub fn solid_state(&self) -> crate::solid::Solid {
        let k = 1.25 / self.radius().value().max(1e-9);
        let ([x, y], [vx, vy]) = self.flight();
        let w = self.omega();
        let v = vx.hypot(vy).max(1e-12);
        let f = (w * vy).hypot(w * vx);
        let charge = MagCharge {
            at: [x * k, y * k],
            v: [vx / v * 0.55, vy / v * 0.55],
            f: if f > 0. {
                [w * vy / f * 0.45, -w * vx / f * 0.45]
            } else {
                [0.; 2]
            },
            ink: 1.,
            landed: false,
        };
        let path: Vec<[f64; 2]> = self
            .path
            .to_vec()
            .iter()
            .map(|p| [p[0] * k, p[1] * k])
            .collect();
        let mut s = magnet_solid(1., self.on, [1.95, 0.75], 0., &[charge], &[path]);
        let at = [(x * k) as f32, 0., (y * k) as f32];
        s.label(
            [at[0], 0.15, at[2]],
            format!("{} km/s", crate::short(self.speed.value())),
            ink::GOLD,
        );
        s.label([-1.4, 1.15, -0.6], "N", ink::HOT);
        s.label([-1.4, -1.05, 1.2], "S", ink::COOL);
        if self.on {
            s.label(
                [1.6, 1.0, -0.4],
                format!("B {} mT", crate::short(self.field.value())),
                ink::VIOLET,
            );
        }
        kit::note(
            &mut s.flat,
            format!(
                "a proton; the law's radius {} cm; measured {} cm",
                crate::short(self.radius().value()),
                crate::short(self.measured_radius().value())
            ),
        );
        s.spots = vec![Some(at)];
        s
    }
    pub fn radius_at(&self, b: Q<Millitesla>) -> Q<Centimetre> {
        cyclotron_radius(self.mass, self.speed, b)
    }
}

/// The charge as a form, in cm and µs: ω = q/m·B·10⁻⁹ (the field's part), its start a
/// radius r = v₀/ω from the middle at v₀ = 0.1·v (km/s to cm/µs), x = ∫vx dt, y = ∫vy dt,
/// vx = ∫ω·vy dt, vy = ∫−ω·vx dt (the force q v × B across the motion, B out of the page).
pub fn magnet_form() -> Form {
    let b = Build::<Microsecond>::new();
    let field = b.slider(FIELD, B);
    let speed = b.slider(SPEED, V);
    let qm = b.constant_as((ELEMENTARY / PROTON_MASS).value(), QM);
    let units = b.convert(1e-9);
    let w = b.named(b.mul3(qm, field, units), W);
    let tenth = b.convert(0.1);
    let v0 = b.named(b.mul(tenth, speed), V0);
    let r = b.named(v0 / w, R);
    let x = b.integral_as(X);
    let y = b.integral::<Centimetre>(Some(r));
    b.named(y, Y);
    let vx = b.integral::<CentimetrePerMicrosecond>(Some(v0));
    b.named(vx, VX);
    let vy = b.integral_as(VY);
    // The force across the motion, the magnetic force on the moving charge: a = (q/m)·v × B,
    // B out of the page.
    // In SI, so the arrows' zero parts are of one size with the rest.
    let si = |n| b.scaled(n, &[b.convert(1e4)]);
    let tesla = b.scaled(field, &[b.convert(1e-3)]);
    // The field an arrow straight out of the page, its one part; the charge moves in the
    // page, so the push stays in it.
    let [out] = along_axis::<_, _, 1>(&b, tesla, 0).xs;
    let moving = Vector::new(&b, [si(vx), si(vy)]);
    let [px, py] = push_in_plane(&b, moving, out).xs;
    let ax = b.named(b.mul(qm, px), AX);
    let ay = b.named(b.mul(qm, py), AY);
    b.feed(x, vx);
    b.feed(y, vy);
    b.feed(vx, ax);
    b.feed(vy, ay);
    b.root(y);
    b.finish()
}

/// The places and the velocities the run has kept since it started.
fn kept(run: &Run) -> (Vec<[f64; 2]>, Vec<[f64; 2]>) {
    (run.paired_history(X, Y), run.paired_history(VX, VY))
}

/// The writer's charge, holding what the run has: its numbers and state, the path it has
/// kept, the circle's width and the turns read off it, the radii found at each field.
fn magnet_of(run: &Run) -> Magnet {
    let mut m = Magnet::new();
    (m.field, m.speed) = (run.q(B), run.q(V));
    m.on = run.form.named(W.name).is_some_and(|i| run.present(i));
    m.s.t = run.t();
    m.s.y = vec![
        run.q(X).value(),
        run.q(Y).value(),
        run.q(VX).value(),
        run.q(VY).value(),
    ];
    let (path, vel) = kept(run);
    m.path.clear();
    for p in &path {
        m.path.push(*p);
    }
    // Farthest apart two of at most 200 places taken evenly along the path, and the last.
    let some: Vec<[f64; 2]> = path
        .iter()
        .step_by((path.len() / 200).max(1))
        .chain(path.last())
        .copied()
        .collect();
    m.width = CM
        * some
            .iter()
            .flat_map(|p| {
                some.iter()
                    .map(move |q| long_side(p[0] - q[0], p[1] - q[1]))
            })
            .fold(0., f64::max);
    m.angle = RADIAN
        * vel
            .windows(2)
            .map(|w| match w {
                [a, b] => {
                    let (a, b) = ([a[0], a[1], 0.], [b[0], b[1], 0.]);
                    let [.., across] = cross_of(a, b);
                    angle(across, dot_of(a, b)).abs()
                }
                _ => 0.,
            })
            .sum::<f64>();
    m.tried = run.log.clone();
    m
}

/// A step a fiftieth of a radian of turning; the radius found at this field kept once round;
/// from the start again after three turns (or, with no field, four of its turns' time).
fn magnet_after(run: &mut Run) {
    let m = magnet_of(run);
    let w = (ELEMENTARY * m.field / PROTON_MASS)
        .to::<PerMicrosecond>()
        .value();
    run.steps.h = crate::Step::new((0.002 / w.max(1e-12)).min(0.01)).unwrap_or(run.steps.h);
    if m.turns() >= 1. {
        let (b, r) = (m.field.value(), m.measured_radius().value());
        run.log.retain(|q| (q[0] - b).abs() > 0.1);
        run.log.push([b, r]);
    }
    if m.turns() > 3. || run.t() > 4. * m.period().value() {
        run.restart();
    }
}

/// A turn in about three seconds.
fn magnet_pace(run: &Run) -> f64 {
    let b = run.q(B).max(Q::new(1e-9));
    (PROTON_MASS / (ELEMENTARY * b) * (2. * PI))
        .to::<Microsecond>()
        .value()
        / 3.
}

fn magnet_rows(run: &Run) -> Vec<Observable> {
    let m = magnet_of(run);
    let mut out = m.observables();
    let path = m.path.to_vec();
    if m.on && path.len() > 2 {
        // The circle through three places on the path so far (the circle's own law), against
        // the law's radius.
        let (a, b, c) = (
            path.first().copied().unwrap_or_default(),
            path.get(path.len() / 2).copied().unwrap_or_default(),
            path.last().copied().unwrap_or_default(),
        );
        out.push(
            Row::new("radius through three places", CM * radius_through(a, b, c))
                .against(m.radius())
                .row(),
        );
        // The push the circle needs, m·v²/r on the circle measured (the centripetal force's
        // own law), against the magnetic push q·v·B.
        // Once half round, the circle's width is measured whole; till then its radius by
        // the law.
        let r = if m.turns() >= 0.5 {
            m.measured_radius().to::<Metre>()
        } else {
            m.radius().to::<Metre>()
        };
        if r.value() > 0. {
            let needs = centripetal_of(m.mass.to(), m.speed.to(), r);
            let pushes: Q<Newton> = (ELEMENTARY * m.speed * m.field).to();
            out.push(
                Row::new(
                    "push the circle needs, of q·v·B",
                    ONE * (needs / pushes).value(),
                )
                .against(ONE)
                .row(),
            );
        }
    }
    out
}
fn magnet_draw(run: &Run, stage: &mut Stage) {
    magnet_of(run).draw(stage);
}
fn magnet_plot(run: &Run) -> Plot {
    magnet_of(run).plot()
}
fn magnet_solid_of(run: &Run) -> crate::solid::Solid {
    magnet_of(run).solid_state()
}

/// The place, the velocity and the force at the proton; the radius from the middle to it;
/// the field on the pole face.
fn magnet_places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let m = magnet_of(run);
    let k = 0.8 / (m.radius().value() * 2.4).max(1e-6);
    let at = |p: [f64; 2]| [(0.8 + p[0] * k) as f32, (0.5 + p[1] * k) as f32];
    let p = at([run.q(X).value(), run.q(Y).value()]);
    algebra::places(
        run,
        &[
            X.at(p),
            Y.at(p),
            VX.at([p[0] + 0.04, p[1]]),
            VY.at([p[0], p[1] + 0.04]),
            AX.at([p[0] + 0.03, p[1] - 0.03]),
            AY.at([p[0] - 0.03, p[1] + 0.03]),
            R.at([(p[0] + 0.8) / 2., (p[1] + 0.5) / 2.]),
            W.at([0.2, 0.15]),
            B.at([0.15, 0.1]),
            V0.at([0.8, 0.5]),
        ],
    )
}

fn magnet_spots(run: &Run) -> Vec<Option<[f32; 2]>> {
    magnet_of(run).spots()
}

pub static MAGNET_SPEC: Spec = Spec {
    pace: magnet_pace,
    after: Some(magnet_after),
    spots: magnet_spots,
    solid: Some(magnet_solid_of),
    ..Spec::new(
        magnet_form,
        magnet_rows,
        magnet_draw,
        magnet_plot,
        magnet_places,
    )
};

pub const MAGNET: Lens = Lens {
    scale: Some(0),
    formula: Some("cyclotron-radius"),
    params: MAGNET_PARAMS,
    switches: algebra::FROM_PARTS,
    poke: Some("Start again"),
    ..crate::phys::spine::lens_of("magnetic-circle", "4C", |_| {
        Box::new(Algebra::new(&MAGNET_SPEC, MAGNET_PARAMS))
    })
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_magnet_scene_holds_the_charge_its_velocity_and_the_force_across_it() {
        let mut m = Magnet::new();
        for _ in 0..40 {
            m.step(crate::dt!(1. / 60.));
        }
        let sc = m.solid_state();
        let d = |i: usize| f64::from(sc.data.get(i).copied().unwrap_or(f32::NAN));
        let y = |i: usize| m.s.y.get(i).copied().unwrap_or(f64::NAN);
        let k = 1.25 / m.radius().value();
        assert!((d(8) - y(0) * k).abs() < 1e-5 && (d(9) - y(1) * k).abs() < 1e-5);
        // The velocity along the model's, the force square to it, as q v × B: (ω vy, −ω vx).
        let (v, f) = ([d(10), d(11)], [d(12), d(13)]);
        assert!((v[0] * y(3) - v[1] * y(2)).abs() < 1e-4);
        assert!((v[0] * f[0] + v[1] * f[1]).abs() < 1e-5);
        assert!(f[0] * y(3) >= 0. && -f[1] * y(2) >= 0.);
        assert_eq!(d(1), 1.);
        m.switch(0, false);
        assert_eq!(m.solid_state().data.get(1).copied(), Some(0.));
    }

    #[test]
    fn it_circles_at_m_v_over_q_b_in_a_time_that_does_not_depend_on_its_speed() {
        let mut m = Magnet::new();
        // Closed forms for a proton at 400 km/s in 4 mT: r = m v / (q B), T = 2π m / (q B).
        let (mp, q) = (1.672_621_923_69e-27, 1.602_176_634e-19);
        let r = mp * 400e3 / (q * 4e-3) * 100.;
        let t = 2. * PI * mp / (q * 4e-3) * 1e6;
        assert!((m.radius().value() / r - 1.).abs() < 1e-9);
        assert!((m.period().value() / t - 1.).abs() < 1e-9);
        m.advance(crate::Dt::new(t * 1.05).unwrap());
        let measured = m.measured_radius().value();
        assert!((measured / r - 1.).abs() < 0.02, "{measured} {r}");
        assert!((m.turns() - 1.05).abs() < 0.02, "{}", m.turns());
        let mut fast = Magnet::new();
        fast.set(&[4., 800.]);
        assert!((fast.period() - m.period()).value().abs() < 1e-12);
        assert!(((fast.radius() / m.radius()).value() - 2.).abs() < 1e-9);
        let mut straight = Magnet::new();
        straight.switch(0, false);
        straight.advance(crate::dt!(1.));
        assert!(straight.turns() < 1e-9);
    }

    #[test]
    fn the_formed_charge_circles_at_m_v_over_q_b_and_without_the_field_goes_straight() {
        let mut a = Algebra::new(&MAGNET_SPEC, MAGNET_PARAMS);
        let law = Magnet::new();
        let (radius, period) = (law.radius().value(), law.period().value());
        let w = 2. * PI / period;
        // A third of a turn a second: 3.2 s is past one turn.
        for _ in 0..192 {
            a.step(crate::dt!(1. / 60.));
            // On the circle of the law's radius round the middle, turned through ω t.
            let (x, y, t) = (a.run.get("x"), a.run.get("y"), a.run.t());
            assert!((x.hypot(y) / radius - 1.).abs() < 1e-6, "{t}");
            assert!((x - radius * (w * t).sin()).abs() < 1e-5 * radius);
        }
        let m = magnet_of(&a.run);
        assert!((m.measured_radius().value() / radius - 1.).abs() < 0.01);
        assert!((m.turns() * period / a.run.t() - 1.).abs() < 1e-3);
        assert_eq!(a.run.log.len(), 1);
        a.switch(0, false);
        for _ in 0..60 {
            a.step(crate::dt!(1. / 60.));
        }
        assert!(magnet_of(&a.run).turns() < 1e-9);
        assert!(a.run.get("vy").abs() < 1e-12);
    }
}
