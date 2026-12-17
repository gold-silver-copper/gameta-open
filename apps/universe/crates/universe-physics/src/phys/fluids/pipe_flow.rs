//! A law that comes out of small steps: a liquid in a pipe as many thin shells, each dragged
//! by its neighbours and pushed by the pressure, settling into the parabola whose flow goes as
//! the fourth power of the radius.

use crate::algebra::{self, Algebra, Build, Form, Letter, Run, Spec};
use crate::kit::{self, Graph};
use crate::math::number::{power_of, squared};
use crate::math::vector_calculus::double_integral;
use crate::math::{Method, Stepper};
use crate::phys::fluids::{column_of, spreading};
use crate::phys::law::{self, poiseuille};
use crate::phys::letters::{G, RHO, U, X};
use crate::units::*;
use crate::{Axis, Model, Observable, Param, Plot, Range, Row, Slider, Stage, Tape, ink};
use std::f64::consts::PI;

/// The sliders, each in its unit.
const RADIUS: Slider<Millimetre> = Slider::new(0, Range::new("radius", 0.5, 2., 1.));
const DROP: Slider<PascalPerMetre> =
    Slider::new(1, Range::new("pressure drop a metre", 10., 200., 80.));
const VISCOSITY: Slider<MilliPascalSecond> = Slider::new(2, Range::new("viscosity", 1., 10., 4.));

/// The letters of the form, each with the unit it is read in.
const R_MM: Letter<Millimetre> = Letter::new("r");
const DP: Letter<PascalPerMetre> = Letter::new("ΔP");
const ETA: Letter<MilliPascalSecond> = Letter::new("η");
const DR: Letter<Metre> = Letter::new("Δr");
const R: Letter<Metre> = Letter::new("r′");
const S: Letter<Pure> = Letter::new("s");
const BEYOND: Letter<MetrePerSecond> = Letter::new("u₊");
const NU: Letter<SquareMetrePerSecond> = Letter::new("ν");
const DRAG: Letter<MetrePerSecondSquared> = Letter::new("drag");
const RATE: Letter<MetrePerSecondSquared> = Letter::new("du/dt");
const L: Letter<Metre> = Letter::new("L");
const HEAD: Letter<Metre> = Letter::new("h");
const COLUMN: Letter<Pascal> = Letter::new("ρgh");

pub const SHELLS: usize = 40;

/// A liquid in a pipe, as shells from the axis to the wall.
#[derive(Clone)]
pub struct Pipe {
    pub s: Stepper,
    /// Radius, mm; pressure drop over a metre, Pa; viscosity, mPa s.
    /// The bore.
    pub radius: Q<Millimetre>,
    pub dp: Q<PascalPerMetre>,
    pub eta: Q<MilliPascalSecond>,
    pub drag: bool,
    pub flows: Tape,
    dots: Vec<[f64; 2]>,
    /// Sheets of dye laid across the pipe as it runs: how far each shell of each has been
    /// carried, mm (the picture's; the model's speeds carry them).
    dye: Vec<Vec<f64>>,
}

/// Sheets of dye laid in a run, 0.6 of the settling time apart.
pub const SHEETS: usize = 4;

const PIPE_PARAMS: &[Param] = &[RADIUS.param, DROP.param, VISCOSITY.param];
pub const DENSITY: f64 = 1000.;

impl Pipe {
    pub fn new() -> Self {
        let dots = (0..90)
            .map(|i| {
                [
                    (i * 37 % 100) as f64 / 100.,
                    ((i * 61 % 97) as f64 / 97.) * 2. - 1.,
                ]
            })
            .collect();
        let mut p = Self {
            s: Stepper::new(vec![0.; SHELLS], crate::step!(1e-4), Method::Euler),
            radius: RADIUS.start(),
            dp: DROP.start(),
            eta: VISCOSITY.start(),
            drag: true,
            flows: Tape::new(600),
            dots,
            dye: Vec::new(),
        };
        p.again();
        p
    }
    pub fn again(&mut self) {
        self.s.restart(vec![0.; SHELLS]);
        self.s.what = (
            "speed on the axis",
            crate::units::measure::<crate::units::MetrePerSecond>(),
        );
        // Stable steps: well under dr² / (2ν).
        let dr = self.radius.si() / SHELLS as f64;
        let nu = self.eta.si() / DENSITY;
        self.s.h = crate::Step::new(0.2 * dr * dr / nu).unwrap_or(self.s.h);
        self.flows.clear();
        self.dye.clear();
    }
    /// The time the profile takes to set, s: about R² / ν.
    pub fn settle(&self) -> f64 {
        power_of(self.radius.si(), 2) / (self.eta.si() / DENSITY)
    }
    /// The flow once its profile has set (two settling times since a change), m³/s; none
    /// before then or while nothing flows.
    pub fn steady_flow(&self) -> Option<f64> {
        let q = self.flow();
        (q > 0. && self.s.t > 2. * self.settle()).then_some(q)
    }
    pub fn advance(&mut self, dt: crate::Dt) {
        let dr = self.radius.si() / SHELLS as f64;
        let nu = if self.drag {
            self.eta.si() / DENSITY
        } else {
            0.
        };
        let push = self.dp.value() / DENSITY;
        // Each shell: pushed by the pressure, dragged by the shells either side (the wall holds
        // the last at rest): ∂u/∂t = ΔP/(ρL) + ν (u'' + u'/r).
        self.s.advance(dt, &|_, u, du| {
            for (i, d) in du.iter_mut().enumerate() {
                let r = (i as f64 + 0.5) * dr;
                let here = u.get(i).copied().unwrap_or(0.);
                let inner = if i == 0 {
                    here
                } else {
                    u.get(i - 1).copied().unwrap_or(0.)
                };
                let outer = u.get(i + 1).copied().unwrap_or(-here);
                let lap = (outer - 2. * here + inner) / (dr * dr) + (outer - inner) / (2. * dr * r);
                *d = push + nu * lap;
            }
        });
        let (t, q) = (self.s.t, self.flow());
        self.flows.push_timed([t, q]);
        // The dye: each sheet's shells carried on at their speeds; a new sheet laid every
        // 0.6 of the settling time.
        for sheet in &mut self.dye {
            for (x, u) in sheet.iter_mut().zip(&self.s.y) {
                *x += u * dt.s() * 1e3;
            }
        }
        if self.dye.len() < SHEETS && t >= self.dye.len() as f64 * 0.6 * self.settle() {
            self.dye.push(vec![0.; SHELLS]);
        }
    }
    /// The fastest the law lets the liquid go, on the axis, m/s: ΔP R² / (4 η L).
    pub fn top_speed(&self) -> f64 {
        self.dp.value() * (self.radius.si()).powi(2) / (4. * self.eta.si())
    }
    /// The pipe cut open in three dimensions, all to one scale: the dye sheets stretched as far
    /// as each shell has carried them, glowing in each shell's speed.
    pub fn solid_state(&self) -> crate::solid::Solid {
        use crate::solid::{Solid, View};
        // The farthest a sheet can go on the axis in a run (three settling times at the law's
        // top speed), mm; one scale for the bore and the length, so both fit; the pipe as long
        // as that.
        let reach = self.top_speed() * 3. * self.settle() * 1e3;
        let k = (0.6 / self.radius.value()).min(4.6 / reach.max(1e-9)) as f32;
        let half = (reach as f32 * k / 2. + 0.45).clamp(1.2, 2.7);
        let mut s = Solid::new(
            "pipe",
            View {
                at: [0., -0.1, 0.],
                distance: 5.,
                yaw: 0.2,
                pitch: 0.32,
            },
        );
        s.put(0, self.radius.value() as f32 * k);
        s.put(1, k);
        s.put(2, self.dye.len() as f32);
        s.put(3, SHELLS as f32);
        s.put(4, -half + 0.25);
        s.put(5, half);
        let top = self.top_speed().max(1e-12);
        for (i, u) in self.s.y.iter().enumerate() {
            s.put(8 + i, (u / top) as f32);
        }
        for (j, sheet) in self.dye.iter().enumerate() {
            for (i, x) in sheet.iter().enumerate() {
                s.put(48 + 40 * j + i, *x as f32);
            }
        }
        let axis = self.s.first() * 1e3;
        if let Some(first) = self.dye.first() {
            let x = -half + 0.25 + first.first().copied().unwrap_or(0.) as f32 * k;
            s.label(
                [x, 0., 0.],
                format!("{axis} mm/s on the axis", axis = crate::short(axis)),
                ink::WARM,
            );
        }
        s.label(
            [-half, self.radius.value() as f32 * k + 0.1, 0.],
            format!("bore {} mm", crate::short(self.radius.value())),
            ink::MUTED,
        );
        s.flat.tag(
            [0.06, 0.07],
            format!(
                "flow {} mL/s; the law {} mL/s",
                crate::short(self.flow() * 1e6),
                crate::short(self.law().value() * 1e6)
            ),
            ink::INK,
            crate::Anchor::Start,
        );
        s
    }
    /// Flow, m³/s: the speed over the bore's cross-section added up across and round, a
    /// double integral's own law, ∫₀^R ∫₀^2π u(r)·r dθ dr (each shell's speed where it is).
    pub fn flow(&self) -> f64 {
        let r = self.radius.si();
        let dr = r / SHELLS as f64;
        let speed = |x: f64| {
            let i = ((x / dr) as usize).min(SHELLS - 1);
            self.s.y.get(i).copied().unwrap_or(0.)
        };
        double_integral(|x, _| speed(x) * x, [0., r], [0., 2. * PI], SHELLS)
    }
    /// The settled parabola's top, on the axis, apart: ΔP·R²/(4η) over a metre of pipe.
    pub fn law_on_axis(&self) -> Q<MetrePerSecond> {
        let r = self.radius.to::<Metre>();
        (self.dp * r * r / self.eta * 0.25).to()
    }
    pub fn law(&self) -> Q<CubicMetrePerSecond> {
        self.law_at(self.bore())
    }
    /// The bore, as a quantity.
    pub fn bore(&self) -> Q<Millimetre> {
        self.radius
    }
    /// The law at another radius: the pressure falls by ΔP over each metre of pipe, so the
    /// law over one metre.
    pub fn law_at(&self, radius: Q<Millimetre>) -> Q<CubicMetrePerSecond> {
        let metre = Q::<Metre>::new(1.);
        let drop: Q<Pascal> = (self.dp * metre).to();
        poiseuille(radius, metre, drop, self.eta)
    }
}

impl Default for Pipe {
    fn default() -> Self {
        Self::new()
    }
}

impl Model for Pipe {
    fn set(&mut self, values: &[f64]) {
        let (r, dp, eta) = (
            RADIUS.read(values),
            DROP.read(values),
            VISCOSITY.read(values),
        );
        if (r, dp, eta) != (self.radius, self.dp, self.eta) {
            (self.radius, self.dp, self.eta) = (r, dp, eta);
            self.again();
        }
    }
    fn switch(&mut self, index: usize, on: bool) {
        if index == 0 {
            self.drag = on;
            self.again();
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        // The profile sets in about four seconds of the viewer's time.
        self.advance(dt.at_most(0.1) * self.settle() / 4.);
        let top = self.s.y.first().copied().unwrap_or(0.).max(1e-12);
        for d in &mut self.dots {
            let shell = ((d[1].abs() * SHELLS as f64) as usize).min(SHELLS - 1);
            let u = self.s.y.get(shell).copied().unwrap_or(0.) / top;
            d[0] = (d[0] + u * dt.at_most(0.1).s() * 0.3).rem_euclid(1.);
        }
        if self.s.t > self.settle() * 3. {
            self.again();
        }
    }
    fn observables(&self) -> Vec<Observable> {
        // The profile is still setting until 0.6 of its settling time: its slowest shape fades
        // as e^(−5.78 t ν/R²), within 3 % by then.
        let setting = self.s.t < 0.6 * self.settle();
        vec![
            Row::new(
                "flow",
                // The kernel's number is in SI by construction.
                Q::<CubicMetrePerSecond>::from_si(self.flow()).to::<MillilitrePerSecond>(),
            )
            .against(self.law().to())
            .row()
            .waiting_if(setting),
            Row::new(
                "speed on the axis",
                // The kernel's number, in metres a second (SI by construction).
                Q::<MetrePerSecond>::from_si(self.s.first()).to::<MillimetrePerSecond>(),
            )
            .against(self.law_on_axis().to())
            .row()
            .waiting_if(setting),
            // The kernel's number, in seconds (SI by construction).
            Row::new("time", Q::<Second>::from_si(self.s.t)).row(),
        ]
    }
    fn draw(&self, stage: &mut Stage) {
        let half = (0.38 * self.radius.value() / 2.) as f32;
        let mut pipe = kit::Pipe::new(0.15, 1.45, 0.5, half);
        pipe.tracers = self
            .dots
            .iter()
            .map(|d| [d[0] as f32, d[1] as f32])
            .collect();
        // Each shell's speed and the law's parabola, to one scale.
        let law_top = self.dp.value() * (self.radius.si()).powi(2) / (4. * self.eta.si());
        let scale = 0.5 / law_top.max(self.s.first()).max(1e-12);
        pipe.profile = self.s.y.iter().map(|u| (u * scale) as f32).collect();
        pipe.law = (0..=20)
            .map(|k| (law_top * (1. - (k as f64 / 20.).powi(2)) * scale) as f32)
            .collect();
        pipe.draw(stage);
        kit::note(stage, "arrows: each shell's speed; line: the parabola");
    }
    fn plot(&self) -> Plot {
        let flow = |r: Q<Millimetre>| self.law_at(r).to::<MillilitrePerSecond>();
        Graph::<Millimetre, MillilitrePerSecond>::new(
            Axis::new("radius", 0., 2.1),
            Axis::new("flow", 0., flow(Q::new(2.)).value() * 1.1),
        )
        .law(flow)
        .now(
            (
                self.bore(),
                // The kernel's number is in SI by construction.
                Q::<CubicMetrePerSecond>::from_si(self.flow()).to(),
            ),
            ink::COOL,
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

/// One shell of the liquid and its coupling, run as a lattice of every shell from the axis to
/// the wall: its speed u = ∫ du/dt dt, du/dt = ΔP/ρ + ν·(r₊·(u₊ − u) − r₋·(u − u(j − 1)))/(r·Δr²)
/// with ν = η/ρ (viscosity's own), Δr² (power's own), its rings at r₋ = (j − 1)·Δr,
/// r = (j − ½)·Δr, r₊ = j·Δr; the push ΔP/ρ that of a column of the liquid as high as the
/// drop over a metre L makes it, h = ΔP·L/(ρg), its ρgh (pressure with depth's own) over
/// ρ·L; past the last shell the wall, at rest half a shell out:
/// u₊ = u(j + 1) − u·(1 − s(j + 1)), s = 1 in every shell (0 past the wall). x = ∫u dt is
/// how far the shell has carried its dye.
pub fn pipe_form() -> Form {
    let b = Build::<Second>::new();
    b.with(|f| f.lattice(SHELLS));
    let radius = b.slider(RADIUS, R_MM);
    let dp = b.slider(DROP, DP);
    let eta = b.slider(VISCOSITY, ETA);
    let rho = b.constant_as(DENSITY, RHO);
    let milli = b.convert(1e-3);
    let per = b.number(1. / SHELLS as f64);
    let dr = b.named(b.scaled(radius, &[milli, per]), DR);
    let j = b.site();
    let one = b.number(1.);
    let half = b.number(0.5);
    let jm = j - one;
    let r_in = b.mul(jm, dr);
    let jh = j - half;
    let r = b.named(b.mul(jh, dr), R);
    let r_out = b.mul(j, dr);
    // The speed first: the small steps show the first integral.
    let u = b.integral_as(U);
    let shell = b.named(b.integral::<Pure>(Some(one)), S);
    let zero = b.constant::<PerSecond>(0., "");
    b.feed(shell, zero);
    let next = b.neighbour(shell, 1, "s(j + 1)");
    // The shell markers are the lattice's bookkeeping: no cards.
    b.hush(shell);
    b.hush(next);
    let wall = one - next;
    let inner = b.neighbour(u, -1, "u(j − 1)");
    let outer = b.neighbour(u, 1, "u(j + 1)");
    let held = b.mul(u, wall);
    let beyond = b.named(outer - held, BEYOND);
    let out_gap = beyond - u;
    let in_gap = u - inner;
    let out_pull = b.mul(r_out, out_gap);
    let in_pull = b.mul(r_in, in_gap);
    let net = out_pull - in_pull;
    let eta_si = b.scaled(eta, &[milli]);
    let nu = b.named(spreading(&b, eta_si, rho), NU);
    let dr2 = squared(&b, dr);
    let below = b.mul(r, dr2);
    let top = b.mul(nu, net);
    let drag = b.named(top / below, DRAG);
    // The drop over a metre as a column of the liquid that pushes as hard: its height, and its
    // weight on each square metre by pressure with depth's own law.
    let g = b.constant_as(crate::phys::constants::STANDARD_GRAVITY.value(), G);
    let metre = b.constant_as(1., L);
    b.hush(g);
    b.hush(metre);
    let head = b.named(b.mul(dp, metre) / b.mul(rho, g), HEAD);
    let column = b.named(column_of(&b, rho, g, head), COLUMN);
    let push = column / b.mul(rho, metre);
    let rate = b.named(b.sum(&[push, drag]), RATE);
    b.feed(u, rate);
    let x = b.integral_as(X);
    b.feed(x, u);
    b.root(u);
    b.finish()
}

/// The writer's pipe, holding what the run has: its numbers, every shell's speed, the dye
/// sheets each carried as far as its shells have gone since it was laid (the run's log keeps
/// where every shell was as each sheet was laid: (sheet, x)), the tracers carried by their
/// shells.
fn pipe_of(run: &Run) -> Pipe {
    let mut p = pipe_of_numbers(run);
    p.drag = run.form.named(NU.name).is_some_and(|i| run.present(i));
    let along = |name: &str| run.form.named(name).map_or(Vec::new(), |i| run.along(i));
    p.s.y = along(U.name);
    p.s.t = run.t();
    let x = along(X.name);
    p.dye = (0..SHEETS)
        .map(|k| {
            run.log
                .iter()
                .filter(|e| e[0] == k as f64)
                .zip(&x)
                .map(|(e, now)| (now - e[1]) * 1e3)
                .collect::<Vec<f64>>()
        })
        .filter(|sheet| !sheet.is_empty())
        .collect();
    // At the law's top speed a tracer on the axis crosses 0.3 of the pipe a second.
    let lap = (p.top_speed() * p.settle() / 1.2).max(1e-12);
    for d in &mut p.dots {
        let shell = ((d[1].abs() * SHELLS as f64) as usize).min(SHELLS - 1);
        d[0] = (d[0] + x.get(shell).copied().unwrap_or(0.) / lap).rem_euclid(1.);
    }
    p
}

/// The profile sets in about four seconds of the viewer's time.
fn pipe_pace(run: &Run) -> f64 {
    pipe_of_numbers(run).settle() / 4.
}
fn pipe_of_numbers(run: &Run) -> Pipe {
    let mut p = Pipe::new();
    (p.radius, p.dp, p.eta) = (run.q(R_MM), run.q(DP), run.q(ETA));
    p
}

/// Its steps well under Δr²/(2ν); a dye sheet laid every 0.6 of the settling time; from rest
/// after three.
fn pipe_after(run: &mut Run) {
    let p = pipe_of_numbers(run);
    let dr = p.radius.si() / SHELLS as f64;
    run.steps.h = crate::Step::new(0.2 * dr * dr / (p.eta.si() / DENSITY)).unwrap_or(run.steps.h);
    if run.t() > p.settle() * 3. {
        run.restart();
    }
    // Sheets kept from before a restart are gone with it.
    let due = ((run.t() / (0.6 * p.settle())).floor() as usize + 1).min(SHEETS);
    if run.log.len() / SHELLS > due {
        run.log.clear();
    }
    let laid = run.log.len() / SHELLS;
    if laid < SHEETS && run.t() >= laid as f64 * 0.6 * p.settle() {
        let x = run.form.named(X.name).map_or(Vec::new(), |i| run.along(i));
        run.log.extend(x.into_iter().map(|v| [laid as f64, v]));
    }
}

fn pipe_rows(run: &Run) -> Vec<Observable> {
    pipe_of(run).observables()
}
fn pipe_draw(run: &Run, stage: &mut Stage) {
    pipe_of(run).draw(stage);
}
fn pipe_plot(run: &Run) -> Plot {
    pipe_of(run).plot()
}
fn pipe_solid(run: &Run) -> crate::solid::Solid {
    pipe_of(run).solid_state()
}

pub static PIPE_SPEC: Spec = Spec {
    h: crate::step!(1e-4),
    pace: pipe_pace,
    after: Some(pipe_after),
    solid: Some(pipe_solid),
    ..Spec::new(
        pipe_form,
        pipe_rows,
        pipe_draw,
        pipe_plot,
        algebra::unplaced,
    )
};

pub const PIPE: crate::Lens = crate::Lens {
    scale: Some(-3),
    formula: Some(law::POISEUILLE.key),
    params: PIPE_PARAMS,
    switches: algebra::FROM_PARTS,
    poke: Some("From rest"),
    ..crate::phys::spine::lens_of("pipe-flow", "4B", |_| {
        Box::new(Algebra::new(&PIPE_SPEC, PIPE_PARAMS))
    })
};

#[cfg(test)]
mod tests {
    use super::*;

    /// A run of no time keeps no more of the flow.
    #[test]
    fn a_run_of_no_time_keeps_no_more_of_the_flow() {
        let mut p = Pipe::new();
        p.advance(crate::dt!(0.1));
        let n = p.flows.len();
        p.advance(crate::dt!(0.));
        assert_eq!(p.flows.len(), n);
    }

    #[test]
    fn shells_settle_into_the_parabola_and_the_flow_goes_as_the_fourth_power() {
        for r in [0.6, 1.2] {
            let mut p = Pipe::new();
            p.set(&[r, 80., 4.]);
            let t = p.settle() * 2.;
            p.advance(crate::Dt::new(t).unwrap());
            // Poiseuille's flow computed apart: π R⁴ ΔP / (8 η L), L = 1 m.
            let law = PI * (r * 1e-3f64).powi(4) * 80. / (8. * 4e-3);
            assert!(
                (p.flow() / law - 1.).abs() < 0.03,
                "{r}: {} {law}",
                p.flow()
            );
        }
        let q = |r: f64| {
            poiseuille(
                Q::<Metre>::new(r),
                Q::<Metre>::new(1.),
                Q::<Pascal>::new(1.),
                Q::<PascalSecond>::new(1.),
            )
            .value()
        };
        assert!((q(2.) / q(1.) - 16.).abs() < 1e-9);
        // The scene reads each shell's speed and each dye sheet's travel as the model has them.
        let mut p = Pipe::new();
        for _ in 0..200 {
            p.step(crate::dt!(1. / 60.));
        }
        let sc = p.solid_state();
        let d = |i: usize| sc.data.get(i).copied().unwrap_or(f32::NAN);
        assert_eq!(d(2), p.dye.len() as f32);
        assert!(p.dye.len() >= 2);
        for (i, u) in p.s.y.iter().enumerate() {
            assert_eq!(d(8 + i), (u / p.top_speed()) as f32);
        }
        for (j, sheet) in p.dye.iter().enumerate() {
            for (i, x) in sheet.iter().enumerate() {
                assert_eq!(d(48 + 40 * j + i), *x as f32);
            }
            // The axis is carried farthest, the wall's shell least.
            assert!(sheet.first() >= sheet.last());
        }
        let mut free = Pipe::new();
        free.switch(0, false);
        free.advance(crate::Dt::new(free.settle() * 2.).unwrap());
        assert!(free.flow() > 3. * free.law().value());
    }

    #[test]
    fn the_speed_on_the_axis_is_scored_by_the_settled_parabola() {
        let mut p = Pipe::new();
        p.set(&[1.2, 80., 4.]);
        p.advance(crate::Dt::new(p.settle() * 2.).unwrap());
        let o = p
            .observables()
            .into_iter()
            .find(|o| o.name() == "speed on the axis");
        // Apart: ΔP·R²/(4η) over a metre, in mm/s.
        let law = 80. * 1.2e-3f64.powi(2) / (4. * 4e-3) * 1e3;
        assert!(
            o.and_then(|o| o.predicted())
                .is_some_and(|x| (x / law - 1.).abs() < 1e-9),
            "{o:?}"
        );
        assert!(o.and_then(|o| o.off()).is_some_and(|x| x < 0.03));
        let mut free = Pipe::new();
        free.switch(0, false);
        free.advance(crate::Dt::new(free.settle() * 2.).unwrap());
        let o = free
            .observables()
            .into_iter()
            .find(|o| o.name() == "speed on the axis");
        assert!(o.and_then(|o| o.off()).is_some_and(|x| x > 0.5));
    }

    #[test]
    fn the_formed_shells_move_as_the_hand_steps_do_and_settle_into_the_law_s_flow() {
        let mut m = Algebra::new(&PIPE_SPEC, PIPE_PARAMS);
        let mut hand = Pipe::new();
        let settle = hand.settle();
        while m.run.t() < 2. * settle {
            m.step(crate::dt!(1. / 60.));
        }
        hand.advance(crate::Dt::new(m.run.t()).unwrap());
        let p = pipe_of(&m.run);
        assert_eq!(p.s.y.len(), SHELLS);
        for (a, b) in p.s.y.iter().zip(&hand.s.y) {
            assert!((a - b).abs() < 1e-3 * hand.top_speed(), "{a} {b}");
        }
        assert!((p.flow() / p.law().value() - 1.).abs() < 0.03);
        // The sheets laid so far, each carried farthest on the axis.
        assert_eq!(p.dye.len(), SHEETS);
        for sheet in &p.dye {
            assert_eq!(sheet.len(), SHELLS);
            assert!(sheet.first() >= sheet.last());
        }
        // Without the drag nothing holds it back.
        m.switch(0, false);
        while m.run.t() < 2. * settle {
            m.step(crate::dt!(1. / 60.));
        }
        let free = pipe_of(&m.run);
        assert!(!free.drag && free.flow() > 3. * free.law().value());
    }
}
