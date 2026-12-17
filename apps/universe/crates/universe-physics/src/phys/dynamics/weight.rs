//! A block on a spring scale, on a world of a chosen pull, made of its formulas: its weight is
//! its mass times the pull of free fall there, w = m·g; the scale's spring is squeezed until it
//! pushes back as hard, and reads the weight.

use crate::algebra::{self, Algebra, Build, Form, Letter, N, Run, Spec};
use crate::kit::{self, Graph};
use crate::math::number::{product, times_in};
use crate::phys::dynamics::accel;
use crate::phys::kinematics::height_after;
use crate::phys::kinematics::measure::logged;
use crate::phys::letters::{A, C, F, G, K, M, V, Y};
use crate::units::*;
use crate::{Axis, Observable, Param, Plot, Range, Row, Slider, Stage, Trace, ink};

const MASS: Slider<Kilogram> = Slider::new(0, Range::new("mass", 0.5, 10., 4.));
const PULL: Slider<MetrePerSecondSquared> =
    Slider::new(1, Range::new("free fall's pull", 1.6, 25., 9.8));

pub const WEIGHT_PARAMS: &[Param] = &[MASS.param, PULL.param];

const W: Letter<Newton> = Letter::new("w");
const PUSH: Letter<Newton> = Letter::new("k·y");
const DAMP: Letter<Newton> = Letter::new("c·v");

/// The second a fall is watched over.
const SECOND: Q<Second> = Q::new(1.);

/// The scale's spring and its damper.
const STIFF: f64 = 2000.;
const DAMPER: f64 = 120.;

/// A body's weight as this lens makes it: its mass times free fall's pull, w = m·g, by
/// multiplication's own law, named by `l`. A lens whose body has a weight is made of this.
pub fn weight_of<'b>(
    b: &'b Build<Second>,
    m: N<'b, <Kilogram as Unit>::D>,
    g: N<'b, <MetrePerSecondSquared as Unit>::D>,
    l: Letter<Newton>,
) -> N<'b, <Newton as Unit>::D> {
    b.named(times_in(b, m, g), l)
}

/// [`weight_of`] as a part of another lens, marked there as this lens: its own law, run.
pub fn weight_part<'b>(
    b: &'b Build<Second>,
    m: N<'b, <Kilogram as Unit>::D>,
    g: N<'b, <MetrePerSecondSquared as Unit>::D>,
    l: Letter<Newton>,
    name: &'static str,
) -> N<'b, <Newton as Unit>::D> {
    b.part("weight", name, 0., || weight_of(b, m, g, l))
}

static LAW: crate::law::Law = crate::law::Law::new("weight");

/// Weight's own law, as a law called: a mass `m` where things fall at `g` weighs m·g, by
/// multiplication's own law.
pub fn weighs(m: Q<Kilogram>, g: Q<MetrePerSecondSquared>) -> Q<Newton> {
    LAW.gives(product(m, g).to())
}

/// w = m·g, the scale's push k·y and its damper c·v, F = w − k·y − c·v, a = F/m, v = ∫a dt,
/// y = ∫v dt (down).
pub fn weight_form() -> Form {
    let b = Build::<Second>::new();
    let m = b.slider(MASS, M);
    let g = b.slider(PULL, G);
    let w = weight_of(&b, m, g, W);
    let k = b.constant_as(STIFF, K);
    let c = b.constant_as(DAMPER, C);
    let y = b.integral_as(Y);
    let v = b.integral_as(V);
    let push = b.named(b.mul(k, y), PUSH);
    let damp = b.named(b.mul(c, v), DAMP);
    let f = b.named(w - push - damp, F);
    let a = b.named(accel(&b, f, m), A);
    b.feed(v, a);
    b.feed(y, v);
    b.root(y);
    b.finish()
}

fn rows(run: &Run) -> Vec<Observable> {
    let v = &run.params;
    // The weight, worked from the sliders apart from the cards.
    let law: Q<Newton> = (MASS.read(v) * PULL.read(v)).to();
    // The block has come to rest on the scale once what is left of its push, and its damper's,
    // is a hundredth of its weight: until then the scale still swings and reads nothing yet.
    let resting = run.q(F).value().abs() < 0.01 * law.value()
        && run.q(DAMP).value().abs() < 0.01 * law.value();
    vec![
        Row::new("the scale reads", run.q(PUSH))
            .against(law)
            .row()
            .waiting_if(!resting),
        // Its own law, as other lenses call it.
        Row::new("weight, m·g", weighs(MASS.read(v), PULL.read(v)))
            .against(run.q(PUSH))
            .row()
            .waiting_if(!resting),
        // The pull is free fall's: let go, a body falls ½·g·t², by free fall's own law.
        Row::new(
            "½·g, the fall in a second",
            -height_after(Q::new(0.), Q::new(0.), PULL.read(v), SECOND),
        )
        .against((PULL.read(v) * SECOND * SECOND).to::<Metre>() * 0.5)
        .row(),
        Row::new("squeezed", run.q(Y).to::<Millimetre>()).row(),
        // The second law while the pan still moves: (w − k·y − c·v)/m, worked apart from the
        // sliders and where the pan is and how fast.
        moving(
            run,
            Row::new("speeding up", run.q(A))
                .against(
                    ((law
                        - (Q::<NewtonPerMetre>::new(STIFF) * run.q(Y)).to::<Newton>()
                        - (Q::<KilogramPerSecond>::new(DAMPER) * run.q(V)).to::<Newton>())
                        / MASS.read(v))
                    .to(),
                )
                .row(),
        ),
    ]
}

/// Below this speed the pan rests: its speeding up is no size to judge.
const RESTS: Q<MetrePerSecond> = Q::new(1e-6);

/// The row while the pan moves, unscored once it rests.
fn moving(run: &Run, o: Observable) -> Observable {
    if run.q(V).abs() > RESTS {
        o
    } else {
        o.unscored()
    }
}

fn after(run: &mut Run) {
    if run.t() > 1.5 && run.q(V).value().abs() < 1e-5 {
        // The readings on this world: the first entry is the pull they were read under.
        let (m, w, g) = (run.q(M).value(), run.q(PUSH).value(), run.q(G).value());
        if run.log.first().is_none_or(|p| p[1] != g) {
            run.log = vec![[-1., g]];
        }
        run.log.retain(|p| p[0] < 0. || (p[0] - m).abs() > 1e-9);
        run.log.push([m, w]);
    }
}

const X: f32 = 0.7;
const BASE: f32 = 0.8;

fn draw(run: &Run, stage: &mut Stage) {
    kit::support(stage, [X - 0.25, BASE], [X + 0.25, BASE], 1.);
    // The scale: a pan on a spring, squeezed as far as the model squeezes it (drawn ten
    // times larger), and its dial.
    let y = run.q(Y).value() as f32 * 10.;
    let pan = BASE - 0.22 + y;
    kit::Spring {
        from: [X, BASE],
        to: [X, pan],
        coils: 8,
        radius: 0.04,
    }
    .draw(stage);
    stage.line(
        [X - 0.14, pan],
        [X + 0.14, pan],
        kit::pen::LINE,
        ink::MUTED,
        1.,
        0.,
    );
    let side = 0.05 + 0.025 * (run.q(M).value() as f32).cbrt();
    kit::block(
        stage,
        [X - side, pan - 2. * side],
        [X + side, pan],
        ink::COOL,
        0.,
    );
    let law = (MASS.read(&run.params) * PULL.read(&run.params)).to::<Newton>();
    let most = (MASS.max() * PULL.max()).to::<Newton>();
    kit::Dial::of(([1.25, 0.4], 0.13), most, run.q(PUSH), Some(law), ink::COOL)
        .below()
        .draw(stage);
    // Its weight, down, as long as the model's w.
    let per = 0.0015;
    let w = run.q(W).value() as f32;
    kit::push(
        stage,
        [X + side + 0.04, pan - side],
        [0., w * per],
        ink::HOT,
    );
    kit::note(
        stage,
        "red: its weight; the spring squeezed ten times larger than it is",
    );
}

/// The reading against the mass: a line through nothing, as steep as the pull.
fn plot(run: &Run) -> Plot {
    let g = PULL.read(&run.params);
    Graph::<Kilogram, Newton>::new(
        Axis::new("mass", 0., MASS.max().value()),
        Axis::new(
            "the scale reads",
            0.,
            (MASS.max() * g).to::<Newton>().value(),
        ),
    )
    .law(|m| (m * g).to())
    .measured(
        "read",
        Trace::Dots,
        logged::<Kilogram, Newton>(run).into_iter().skip(1),
        ink::COOL,
    )
    .done()
}

fn places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let y = run.q(Y).value() as f32 * 10.;
    let pan = BASE - 0.22 + y;
    algebra::places(
        run,
        &[
            M.at([X, pan - 0.05]),
            G.at([X + 0.2, pan - 0.15]),
            W.at([X + 0.15, pan]),
            K.at([X - 0.06, (BASE + pan) / 2.]),
            PUSH.at([X + 0.06, (BASE + pan) / 2.]),
            C.at([X - 0.1, BASE - 0.03]),
            DAMP.at([X + 0.1, BASE - 0.03]),
            Y.at([X - 0.15, pan]),
            V.at([X - 0.15, pan - 0.05]),
            F.at([X, pan - 0.15]),
            A.at([X - 0.05, pan - 0.15]),
        ],
    )
}

pub static WEIGHT_SPEC: Spec = Spec {
    h: crate::step!(1e-4),
    after: Some(after),
    ..Spec::new(weight_form, rows, draw, plot, places)
};

/// Where this lens offers its law as a part of another's form: its one entry point,
/// [`weight_part`], called once ([`crate::Lens::offer`]).
fn offered() -> Form {
    let b = Build::<Second>::new();
    let m = b.constant_as(1., M);
    let g = b.constant_as(9.8, G);
    weight_part(&b, m, g, W, "weight");
    b.finish()
}
pub const WEIGHT: crate::Lens = crate::Lens {
    scale: Some(0),
    params: WEIGHT_PARAMS,
    // Judged half a second after setting it down, while the pan still moves.
    switches: &[crate::Switch::term(algebra::PARTS, algebra::EVERY_ROW).after(0.5)],
    poke: Some("Set it down again"),
    offer: Some(offered),
    formula: Some("weight"),
    ..crate::phys::spine::lens_of("weight", "4A", |_| {
        Box::new(Algebra::new(&WEIGHT_SPEC, WEIGHT_PARAMS))
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    fn weighed(values: &[f64], off: Option<usize>) -> Algebra {
        let mut m = Algebra::new(&WEIGHT_SPEC, WEIGHT_PARAMS);
        m.set(values);
        if let Some(k) = off {
            m.switch(k, false);
        }
        for _ in 0..(2 * 60) {
            m.step(crate::dt!(1. / 60.));
        }
        m
    }

    #[test]
    fn the_scale_reads_the_mass_times_the_pull() {
        for (m, g) in [(4., 9.8), (10., 1.6), (0.5, 25.)] {
            let r = weighed(&[m, g], None);
            // w = m g, worked here.
            let reads = r.run.q(PUSH).value();
            assert!((reads - m * g).abs() < 1e-3 * m * g, "{m} {g}: {reads}");
        }
    }

    #[test]
    fn without_any_part_it_switches_the_scale_reads_nothing() {
        // Its form has two switches: multiplication's m·g and the second law.
        let parts = weighed(&[4., 9.8], None).run.form.parts().len();
        assert_eq!(parts, 2);
        for k in 0..parts {
            let reads = weighed(&[4., 9.8], Some(k)).run.q(PUSH).value();
            assert!(reads.abs() < 1e-9, "{k}: {reads}");
        }
    }
}
