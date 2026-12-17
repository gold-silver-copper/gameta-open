//! A body falling through air: its speed stepped in time from its weight and the air's drag,
//! which grows as the square of the speed. It comes to the speed where they balance; without
//! the drag it only speeds up.

use crate::algebra::{self, Algebra, Build, Form, Letter, Run, Spec};
use crate::kit::{self, Graph};
use crate::math::calculus::limit_of;
use crate::math::number::square_root_of;
use crate::phys::constants::STANDARD_GRAVITY;
use crate::phys::dynamics::drag::drag_part;
use crate::phys::dynamics::weight::weight_part;
use crate::phys::kinematics::measure::{kept, time};
use crate::phys::letters::{A, F, M, RHO, V, X};
use crate::units::*;
use crate::{Anchor, Axis, Lens, Observable, Param, Plot, Range, Row, Slider, Stage, Trace, ink};

/// The fall as the run has it, for the picture: the numbers set, the drag there or not, the
/// time, the height fallen, the speed down and the speeds kept.
struct Fall {
    mass: Q<Kilogram>,
    /// Drag coefficient times the area facing the air.
    area: Q<SquareMetre>,
    /// Air's density, set by the student.
    air: Q<KilogramPerCubicMetre>,
    drag: bool,
    time: Q<Second>,
    fallen: Q<Metre>,
    speed: Q<MetrePerSecond>,
    speeds: Vec<(Q<Second>, Q<MetrePerSecond>)>,
}

const MASS: Slider<Kilogram> = Slider::new(0, Range::new("mass", 40., 120., 80.));
const AREA: Slider<SquareMetre> = Slider::new(1, Range::new("drag area (C A)", 0.1, 1., 0.4));
const AIR: Slider<KilogramPerCubicMetre> = Slider::new(2, Range::new("air density", 0.4, 1.3, 1.2));

pub const FALL_PARAMS: &[Param] = &[MASS.param, AREA.param, AIR.param];

const CA: Letter<SquareMetre> = Letter::new("CA");
const GL: Letter<MetrePerSecondSquared> = Letter::new("g");
const W: Letter<Newton> = Letter::new("W");
const D: Letter<Newton> = Letter::new("D");

/// Gravity.
const G: Q<MetrePerSecondSquared> = STANDARD_GRAVITY;
/// A metre a second and a second, the units the laws' numbers are read in.
const MPS: Q<MetrePerSecond> = Q::new(1.);
const SECOND: Q<Second> = Q::new(1.);
/// Seconds of a fall before it starts again.
pub const FALL_FOR: f64 = 25.;
const LONGEST: Q<Second> = Q::new(FALL_FOR);

/// The fall's scene: one scene unit a metre for the body; the weight's arrow length; the
/// air's streaks drawn risen 0.05 units for each metre fallen round a column 5 units tall,
/// and 0.012 units long for each m/s.
pub const FALL_WEIGHT: f64 = 1.3;
pub const FALL_AIR: f64 = 0.05;
pub const FALL_COLUMN: f64 = 5.;
pub const FALL_STREAK: f64 = 0.012;

impl Fall {
    /// The law: the speed where drag balances weight, √(2 m g / (ρ C A)), the root by the
    /// roots' own law.
    fn terminal(&self) -> Q<MetrePerSecond> {
        let square: Q<MetrePerSecond> = (self.mass * G * 2. / (self.air * self.area * MPS)).to();
        MPS * square_root_of(square.value())
    }
    /// Where the law's speed goes as the fall goes on without end, by the limit's own law.
    fn speed_far_on(&self) -> Q<MetrePerSecond> {
        MPS * limit_of(|u| self.law(SECOND / u).value(), 0., 0.1, 30)
    }
    /// Where drag balances weight, worked apart: √(2mg/ρCA).
    fn apart(&self) -> Q<MetrePerSecond> {
        (self.mass * G * 2. / (self.air * self.area)).sqrt().to()
    }
    /// The law's speed at time t, from rest: v_t tanh(g t / v_t), worked apart. It does not
    /// read the switch: with the drag gone the body falls past it.
    fn law(&self, t: Q<Second>) -> Q<MetrePerSecond> {
        let vt = self.apart();
        let turn: Q<Pure> = (G * t / vt).to();
        vt * turn.value().tanh()
    }
    /// The weight.
    fn weight(&self) -> Q<Newton> {
        (self.mass * G).to()
    }
    fn rows(&self) -> Vec<Observable> {
        let mut out = vec![
            Row::new("speed down", self.speed)
                .against(self.law(self.time))
                .row(),
            Row::new("time", self.time).row(),
            Row::new("fallen", self.fallen).row(),
        ];
        if self.drag {
            let apart = self.apart();
            out.push(
                Row::new("where drag balances weight", self.terminal())
                    .against(apart)
                    .row(),
            );
            out.push(
                Row::new("the speed's limit, far on", self.speed_far_on())
                    .against(apart)
                    .row(),
            );
        }
        out
    }
    fn draw(&self, stage: &mut Stage) {
        // A skydiver falling, spread as wide as the drag area set; the air streaming up past
        // as far as they have fallen (so as fast as they fall); their weight and the drag
        // drawn to one scale; a speed dial with a gold tick at the terminal speed.
        let v = self.speed.value();
        let fallen = self.fallen.value() as f32;
        for k in 0..48 {
            let x = 0.08 + 1.44 * ((k * 37 % 48) as f32 / 48.);
            let y = ((k as f32 * 0.131 - fallen * 0.02).rem_euclid(1.)) * 0.92 + 0.04;
            let len = (0.0025 * v) as f32;
            stage.line([x, y], [x, y + len], 0.0015, ink::MUTED, 0.35, 0.);
        }
        let c = [0.62f32, 0.42f32];
        let spread = 0.05 + 0.09 * self.area.value().sqrt() as f32;
        let body = kit::shade(ink::WARM, 0.1);
        // Arms and legs out, the torso, the head.
        for side in [-1f32, 1.] {
            stage.line(
                [c[0], c[1] - 0.01],
                [c[0] + side * spread, c[1] - 0.05],
                0.007,
                body,
                1.,
                0.,
            );
            stage.line(
                [c[0], c[1] + 0.04],
                [c[0] + side * spread * 0.7, c[1] + 0.1],
                0.008,
                body,
                1.,
                0.,
            );
        }
        stage.line(
            [c[0], c[1] - 0.03],
            [c[0], c[1] + 0.045],
            0.016,
            ink::WARM,
            1.,
            0.,
        );
        kit::ball(stage, [c[0], c[1] - 0.055], 0.017, ink::GOLD, 0.);
        let weight = self.weight().value();
        let drag = self.drag_force().value();
        let k = 0.3 / weight;
        stage.arrow(
            [c[0] - 0.012, c[1]],
            [c[0] - 0.012, c[1] + (weight * k) as f32],
            0.005,
            ink::HOT,
            0.9,
            0.3,
        );
        if drag > 0. {
            stage.arrow(
                [c[0] + 0.012, c[1]],
                [c[0] + 0.012, c[1] - (drag * k) as f32],
                0.005,
                ink::GREEN,
                0.9,
                0.3,
            );
        }
        stage.tag(
            [c[0] - 0.03, c[1] + (weight * k) as f32],
            format!("weight {} N", crate::short(weight)),
            ink::HOT,
            Anchor::End,
        );
        if drag > 0. {
            stage.tag(
                [c[0] + 0.03, c[1] - (drag * k) as f32],
                format!("drag {} N", crate::short(drag)),
                ink::GREEN,
                Anchor::Start,
            );
        }
        let top = if self.drag {
            self.terminal() * 1.4
        } else {
            (G * Q::<Second>::new(FALL_FOR)).to()
        };
        let (top, law) = (
            crate::phys::nice_end(top),
            self.drag.then(|| self.terminal()),
        );
        kit::Dial::of(([1.3, 0.32], 0.12), top, self.speed, law, ink::COOL)
            .below()
            .draw(stage);
        stage.tag(
            [0.06, 0.07],
            format!(
                "{} s, {} m fallen",
                crate::short(self.time.value()),
                crate::short(fallen)
            ),
            ink::INK,
            Anchor::Start,
        );
    }
    fn plot(&self) -> Plot {
        let top = if self.drag {
            self.terminal().value() * 1.3
        } else {
            G.value() * FALL_FOR
        };
        let g = Graph::<Second, MetrePerSecond>::new(
            Axis::new("time", 0., FALL_FOR),
            Axis::new("speed down", 0., top),
        )
        .measured("steps", Trace::Line, self.speeds.clone(), ink::COOL);
        if self.drag {
            g.law(|t| self.law(t))
                .level("drag balances weight", self.terminal())
                .done()
        } else {
            g.law_named("g t", |t| (G * t).to()).done()
        }
    }
    /// The air's drag now, N (none when it is taken away).
    fn drag_force(&self) -> Q<Newton> {
        let v = self.speed;
        if self.drag {
            (self.air * self.area * v * v).to::<Newton>() * 0.5
        } else {
            Q::new(0.)
        }
    }

    /// The fall in three dimensions: the skydiver spread as wide as the drag area set, their
    /// weight and the drag to one scale, the air streaming up past them as far as they have
    /// fallen and as fast as they fall; their speed.
    fn solid_state(&self) -> crate::solid::Solid {
        use crate::solid::{Solid, View};
        let mut s = Solid::new(
            "fall",
            View {
                at: [0., -0.1, 0.],
                distance: 4.4,
                yaw: 0.5,
                pitch: 0.25,
            },
        );
        let v = self.speed.value();
        let fallen = self.fallen.value();
        let weight = self.weight().value();
        let drag = self.drag_force().value();
        let k = FALL_WEIGHT / weight;
        s.put(0, (0.5 + 1.6 * self.area.value().sqrt()) as f32);
        s.put(1, FALL_WEIGHT as f32);
        s.put(2, (drag * k) as f32);
        s.put(3, (fallen * FALL_AIR).rem_euclid(FALL_COLUMN) as f32);
        s.put(4, (v * FALL_STREAK) as f32);
        s.put(6, FALL_COLUMN as f32);
        s.label(
            [-0.25, -0.16 - FALL_WEIGHT as f32, 0.],
            format!("weight {weight} N", weight = crate::short(weight)),
            ink::HOT,
        );
        if drag > 0. {
            s.label(
                [0.3, 0.16 + (drag * k) as f32, 0.],
                format!("drag {drag} N", drag = crate::short(drag)),
                ink::GREEN,
            );
        }
        s.label(
            [0.9, 0.35, 0.],
            format!("{v} m/s down", v = crate::short(v)),
            ink::COOL,
        );
        s.flat.tag(
            [0.06, 0.07],
            format!(
                "{} s, {} m fallen; the air streams up past",
                crate::short(self.time.value()),
                crate::short(fallen)
            ),
            ink::INK,
            Anchor::Start,
        );
        s.spots = vec![Some([0., 0.2, 0.])];
        s
    }
}

/// The fall as a form: the height fallen x = ∫v dt, the speed v = ∫a dt, the weight W = m·g
/// (made as weight makes it), the drag D = 0.5·ρ·CA·v² (made as drag makes it), the force
/// left F = W − D and a = F/m.
pub fn fall_form() -> Form {
    let b = Build::<Second>::new();
    let m = b.slider(MASS, M);
    let ca = b.slider(AREA, CA);
    let rho = b.slider(AIR, RHO);
    let g = b.constant_as(G.value(), GL);
    let x = b.integral_as(X);
    let v = b.integral_as(V);
    let w = weight_part(&b, m, g, W, "its weight");
    let d = drag_part(&b, rho, ca, v, D, "the air's drag");
    let net = b.named(w - d, F);
    let a = b.named(net / m, A);
    b.feed(x, v);
    b.feed(v, a);
    b.root(v);
    b.finish()
}

/// The fall as the run has it; the drag there or not as the form has it.
fn fall_of(run: &Run) -> Fall {
    Fall {
        mass: run.q(M),
        area: run.q(CA),
        air: run.q(RHO),
        drag: run.form.named(D.name).is_some_and(|i| run.present(i)),
        time: time(run),
        fallen: run.q(X),
        speed: run.q(V),
        speeds: kept(run, V),
    }
}

/// From rest again when the fall is over.
fn fall_after(run: &mut Run) {
    if time::<Second>(run) > LONGEST {
        run.restart();
    }
}

fn fall_rows(run: &Run) -> Vec<Observable> {
    fall_of(run).rows()
}
fn fall_draw(run: &Run, stage: &mut Stage) {
    fall_of(run).draw(stage);
}
fn fall_plot(run: &Run) -> Plot {
    fall_of(run).plot()
}
fn fall_solid(run: &Run) -> crate::solid::Solid {
    fall_of(run).solid_state()
}

/// The weight and the drag at their arrows' heads, the force left and a on the body, the
/// speed at the dial, the mass on the body, the drag area at a hand, the air in its streaks.
fn fall_places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let c = [0.62f32, 0.42f32];
    let w = run.q(W).value().max(1e-9);
    let k = (0.3 / w) as f32;
    let spread = 0.05 + 0.09 * run.q(CA).value().sqrt() as f32;
    algebra::places(
        run,
        &[
            W.at([c[0] - 0.012, c[1] + w as f32 * k]),
            GL.at([c[0] - 0.012, c[1] + 0.15]),
            D.at([c[0] + 0.012, c[1] - run.q(D).value() as f32 * k]),
            F.at([c[0], c[1]]),
            A.at([c[0], c[1] + 0.02]),
            M.at([c[0], c[1] + 0.04]),
            CA.at([c[0] + spread, c[1] - 0.05]),
            RHO.at([0.2, 0.5]),
            V.at([1.3, 0.32]),
            X.at([0.1, 0.07]),
        ],
    )
}

fn fall_spots(_: &Run) -> Vec<Option<[f32; 2]>> {
    vec![Some([0.8, 0.5])]
}

pub static FALL_SPEC: Spec = Spec {
    after: Some(fall_after),
    spots: fall_spots,
    solid: Some(fall_solid),
    ..Spec::new(fall_form, fall_rows, fall_draw, fall_plot, fall_places)
};

pub const FALL: Lens = Lens {
    scale: Some(0),
    formula: Some("terminal-velocity"),
    params: FALL_PARAMS,
    switches: algebra::FROM_PARTS,
    poke: Some("Drop it again"),
    ..crate::phys::spine::lens_of("terminal-speed", "4A", |_| {
        Box::new(Algebra::new(&FALL_SPEC, FALL_PARAMS))
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    /// The closed forms, worked apart from the model: v_t = √(2mg/(ρ·CA)),
    /// v(t) = v_t tanh(g t / v_t) and the height fallen (v_t² / g) ln cosh(g t / v_t).
    fn closed(m: f64, ca: f64, rho: f64, t: f64) -> (f64, f64, f64) {
        let g = 9.806_65;
        let vt = (2. * m * g / (rho * ca)).sqrt();
        let turn = g * t / vt;
        (vt, vt * turn.tanh(), vt * vt / g * turn.cosh().ln())
    }

    fn stepped(m: &mut Algebra, seconds: f64) {
        for _ in 0..(seconds * 60.) as usize {
            m.step(crate::dt!(1. / 60.));
        }
    }

    /// A row's law is worked apart: asked wrong, no law the lens is built from moves a
    /// prediction (the speed down's law called the roots' law through the terminal speed).
    #[test]
    fn no_prediction_moves_with_a_law_asked_wrong() {
        let mut m = Algebra::new(&FALL_SPEC, FALL_PARAMS);
        stepped(&mut m, 2.);
        let laws = |rows: Vec<Observable>| {
            rows.iter()
                .map(|o| (o.name(), o.predicted()))
                .collect::<Vec<_>>()
        };
        let right = laws(fall_rows(&m.run));
        for key in FALL.built_from {
            let wrong = laws(crate::law::wrong(key, || fall_rows(&m.run)));
            assert_eq!(wrong, right, "{key}");
        }
    }

    #[test]
    fn the_fall_scene_holds_the_forces_and_the_air_the_model_has() {
        let mut m = Algebra::new(&FALL_SPEC, FALL_PARAMS);
        stepped(&mut m, 3.);
        let f = fall_of(&m.run);
        let s = f.solid_state();
        let d = |i: usize| f64::from(s.data.get(i).copied().unwrap_or(f32::NAN));
        let weight = f.weight().value();
        // The drag's arrow against the weight's is the model's drag against the weight.
        assert!((d(2) / d(1) - f.drag_force().value() / weight).abs() < 1e-5);
        assert!((d(4) - f.speed.value() * FALL_STREAK).abs() < 1e-5);
        let risen = (f.fallen.value() * FALL_AIR).rem_euclid(FALL_COLUMN);
        assert!((d(3) - risen).abs() < 1e-4);
        // The dial shows the speed.
        let mut stage = Stage::default();
        m.draw(&mut stage);
        let dial = format!("{} m/s", crate::short(f.speed.value()));
        assert!(stage.tags.iter().any(|t| t.text == dial));
        // Near the terminal speed the two arrows are as long as each other.
        stepped(&mut m, 17.);
        let s = fall_of(&m.run).solid_state();
        let d = |i: usize| f64::from(s.data.get(i).copied().unwrap_or(f32::NAN));
        assert!((d(2) / d(1) - 1.).abs() < 0.01);
    }

    #[test]
    fn the_formed_fall_comes_to_the_terminal_speed_and_without_drag_speeds_up_at_g() {
        let mut m = Algebra::new(&FALL_SPEC, FALL_PARAMS);
        for _ in 0..(20 * 60) {
            m.step(crate::dt!(1. / 60.));
            let t = m.run.t();
            let (_, v, fallen) = closed(80., 0.4, 1.2, t);
            assert!((m.run.q(V).value() - v).abs() < 1e-3, "{t}");
            assert!((m.run.q(X).value() - fallen).abs() < 1e-2, "{t}");
        }
        assert!((m.run.q(V).value() / closed(80., 0.4, 1.2, 0.).0 - 1.).abs() < 0.01);
        // The picture holds the run's numbers.
        let f = fall_of(&m.run);
        assert_eq!((f.speed, f.fallen), (m.run.q(V), m.run.q(X)));
        assert!((f.drag_force().value() - m.run.q(D).value()).abs() < 1e-9);
        // A quarter of the drag area, twice the terminal speed.
        let mut narrow = Algebra::new(&FALL_SPEC, FALL_PARAMS);
        narrow.set(&[80., 0.1, 1.2]);
        assert!((fall_of(&narrow.run).terminal().value() / f.terminal().value() - 2.).abs() < 1e-9);
        // Its parts in the form's order: the weight, then the drag.
        m.switch(1, false);
        stepped(&mut m, 5.);
        assert!((m.run.q(V).value() - 9.806_65 * m.run.t()).abs() < 1e-6);
        assert!(!fall_of(&m.run).drag);
        // Without its weight it does not fall at all.
        let mut m = Algebra::new(&FALL_SPEC, FALL_PARAMS);
        m.switch(0, false);
        stepped(&mut m, 1.);
        assert!(m.run.q(V).value().abs() < 1e-12);
    }
}
