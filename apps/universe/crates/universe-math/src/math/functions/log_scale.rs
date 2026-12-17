use crate::algebra::{self, Build, Form, Letter, N, Run, Spec};
use crate::math::functions::{ln_of, rise_over_run};
use crate::math::number::{caption, formed, given, shifted};
use crate::units::{One, Pure, Unit};
use crate::{
    Anchor, Axis, Lens, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Trace, ink,
};

/// The sliders: the number placed on the scale, and a factor it is multiplied by.
const NUMBER: Slider<Pure> = Slider::new(0, Range::new("number", 1., 999., 37.).sym("x"));
const FACTOR: Slider<Pure> = Slider::new(1, Range::new("factor", 1.5, 10., 3.).sym("r"));

pub(crate) const SCALE_PARAMS: &[Param] = &[NUMBER.param, FACTOR.param];

/// The letters of the form.
const X: Letter<Pure> = Letter::new("x");
const R: Letter<Pure> = Letter::new("r");
const TENTH: Letter<Pure> = Letter::new("x/10");
const TEN: Letter<Pure> = Letter::new("10x");
const HUNDRED: Letter<Pure> = Letter::new("100x");
const RX: Letter<Pure> = Letter::new("r·x");
const AT_TENTH: Letter<Pure> = Letter::new("log(x/10)");
const AT_X: Letter<Pure> = Letter::new("log x");
const AT_TEN: Letter<Pure> = Letter::new("log 10x");
const AT_HUNDRED: Letter<Pure> = Letter::new("log 100x");
const AT_RX: Letter<Pure> = Letter::new("log r·x");

/// Where `x` (above 0) sits on a scale of tens: its logarithm (the logarithm's own law) over
/// the logarithm of ten, log₁₀ x.
fn place<'b, T: Unit>(f: &'b Build<T>, x: N<'b, One>) -> N<'b, One> {
    ln_of(f, x) * f.number(1. / std::f64::consts::LN_10)
}

/// A logarithmic scale as a form: each number at log₁₀ of it, its logarithm (the logarithm's
/// own law) over the logarithm of ten; x with its point moved a place left, one and two places
/// right (the decimals' own law), x/10, 10x and 100x, each a step further along; and r·x, as
/// far from x as r is from 1, wherever x is.
pub fn log_scale_form() -> Form {
    let f = Build::<Pure>::new();
    let x = f.slider(NUMBER, X);
    let r = f.slider(FACTOR, R);
    let moved = [(-1, TENTH), (1, TEN), (2, HUNDRED)].map(|(p, l)| f.named(shifted(&f, x, p), l));
    let [tenth, ten, hundred] = moved;
    // The point moved three ways is the decimals' one part.
    f.join(ten, tenth);
    f.join(hundred, tenth);
    let rx = f.named(r * x, RX);
    let at = [
        (tenth, AT_TENTH),
        (x, AT_X),
        (ten, AT_TEN),
        (hundred, AT_HUNDRED),
        (rx, AT_RX),
    ]
    .map(|(v, l)| f.named(place(&f, v), l));
    // Every logarithm taken is the logarithm's one part.
    let [first, rest @ ..] = at;
    for p in rest {
        f.join(p, first);
    }
    let [_, at_x, ..] = at;
    f.root(at_x);
    f.finish()
}

/// The places on the scale of x moved k places (k from −1 to 2), from the form.
fn places_moved(run: &Run) -> [f64; 4] {
    [AT_TENTH, AT_X, AT_TEN, AT_HUNDRED].map(|l| run.get(l.name))
}

/// A step up the scale for a place the point moves, against 1; the steps per place read off
/// the graph of the places (the graph's own law), against 1; and the step from x to r·x
/// against log₁₀ r, worked out apart.
fn scale_rows(run: &Run) -> Vec<Observable> {
    let at = places_moved(run);
    let moved = |k: f64| {
        let i = (k.round() + 1.).clamp(0., 3.) as usize;
        at.get(i).copied().unwrap_or(f64::NAN)
    };
    let one = given::<Pure>(1.);
    let r = run.slider(FACTOR).value();
    vec![
        Row::new("x's place on the scale", run.q(AT_X)).row(),
        Row::new(
            "a place moved, a step up",
            given::<Pure>(moved(1.) - moved(0.)),
        )
        .against(one)
        .row(),
        Row::new(
            "a place moved, a step down",
            given::<Pure>(moved(0.) - moved(-1.)),
        )
        .against(one)
        .row(),
        Row::new(
            "a second place moved, a step up",
            given::<Pure>(moved(2.) - moved(1.)),
        )
        .against(one)
        .row(),
        Row::new(
            "steps per place, off the graph",
            given::<Pure>(rise_over_run(moved, -1., 3.)),
        )
        .against(one)
        .row(),
        Row::new("the step from x to r·x", run.q(AT_RX) - run.q(AT_X))
            .against(given::<Pure>(r.log10()))
            .row(),
    ]
}

/// The scale runs from 10⁻¹ to 10⁵: a place a sixth of its width.
const LO: f64 = -1.;
const HI: f64 = 5.;
const X0: f32 = 0.12;
const X1: f32 = 1.48;
const SCALE_Y: f32 = 0.34;
const LINE_Y: f32 = 0.74;

/// Where the place `p` (a logarithm of ten) is drawn on the scale.
fn on_scale(p: f64) -> f32 {
    X0 + (X1 - X0) * ((p - LO) / (HI - LO)).clamp(-0.02, 1.02) as f32
}

/// Where the number `v` is drawn on the plain line below, from 0 to 1000.
fn on_line(v: f64) -> f32 {
    X0 + (X1 - X0) * (v / 1000.).clamp(-0.02, 1.02) as f32
}

/// The numbers placed, from the form: x/10, x, 10x, 100x and r·x, each with its place.
fn marks(run: &Run) -> [(f64, f64, [f32; 3]); 5] {
    let p = places_moved(run);
    [
        (run.get("x/10"), p[0], ink::DIM),
        (run.get("x"), p[1], ink::VIOLET),
        (run.get("10x"), p[2], ink::GOLD),
        (run.get("100x"), p[3], ink::GOLD),
        (run.get("r·x"), run.get("log r·x"), ink::GREEN),
    ]
}

fn scale_draw(run: &Run, stage: &mut Stage) {
    // The scale of tens: equal steps for each place, every decade ticked and named.
    stage.line(
        [on_scale(LO), SCALE_Y],
        [on_scale(HI), SCALE_Y],
        0.003,
        ink::MUTED,
        0.9,
        0.,
    );
    for k in (LO as i32)..=(HI as i32) {
        let x = on_scale(f64::from(k));
        stage.line(
            [x, SCALE_Y - 0.03],
            [x, SCALE_Y + 0.03],
            0.002,
            ink::MUTED,
            0.9,
            0.,
        );
        stage.tag(
            [x, SCALE_Y + 0.08],
            crate::short(10f64.powi(k)),
            ink::MUTED,
            Anchor::Middle,
        );
        // The tens between, closer and closer towards the next ten.
        for m in 2..10 {
            let t = on_scale(f64::from(k) + f64::from(m).log10());
            if f64::from(k) + 1. <= HI {
                stage.line(
                    [t, SCALE_Y - 0.012],
                    [t, SCALE_Y + 0.012],
                    0.0015,
                    ink::DIM,
                    0.8,
                    0.,
                );
            }
        }
    }
    // The plain line below: 0 to 1000, the same numbers bunched near 0.
    stage.line(
        [on_line(0.), LINE_Y],
        [on_line(1000.), LINE_Y],
        0.003,
        ink::MUTED,
        0.9,
        0.,
    );
    for (v, end) in [(0., Anchor::Start), (1000., Anchor::End)] {
        stage.tag(
            [on_line(v), LINE_Y + 0.07],
            crate::short(v),
            ink::MUTED,
            end,
        );
    }
    for (v, p, color) in marks(run) {
        stage.disc([on_scale(p), SCALE_Y], 0.015, color, 1., 0.6);
        if v <= 1000. {
            stage.disc([on_line(v), LINE_Y], 0.012, color, 0.9, 0.4);
            stage.line(
                [on_scale(p), SCALE_Y + 0.02],
                [on_line(v), LINE_Y - 0.02],
                0.0012,
                color,
                0.35,
                0.,
            );
        }
    }
    caption(
        stage,
        [X0, 0.16],
        "a scale of tens: each place moved is one step".to_owned(),
        ink::INK,
        Anchor::Start,
    );
    caption(
        stage,
        [X0, 0.9],
        "the same numbers on a plain line".to_owned(),
        ink::MUTED,
        Anchor::Start,
    );
}

fn scale_plot(run: &Run) -> Plot {
    let measured: Vec<[f64; 2]> = marks(run).iter().map(|(v, p, _)| [*v, *p]).collect();
    let most = measured.iter().map(|p| p[0]).fold(10., f64::max) * 1.1;
    Plot {
        x: Axis::new("number", 0., most),
        y: Axis::new("place on the scale", LO, (most.log10() + 0.2).max(1.)),
        series: vec![
            Series::measured("each number's place", Trace::Dots, measured, ink::VIOLET),
            Series::law("log₁₀ of it, by hand", 0.1, most, 200, f64::log10),
        ],
    }
}

fn scale_places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let p = places_moved(run);
    let above = SCALE_Y - 0.09;
    algebra::places(
        run,
        &[
            AT_TENTH.at([on_scale(p[0]), above]),
            AT_X.at([on_scale(p[1]), above]),
            AT_TEN.at([on_scale(p[2]), above]),
            AT_HUNDRED.at([on_scale(p[3]), above]),
            AT_RX.at([on_scale(run.get("log r·x")), SCALE_Y + 0.15]),
            X.at([on_line(run.get("x")), LINE_Y - 0.08]),
        ],
    )
}

pub static LOG_SCALE_SPEC: Spec = Spec::new(
    log_scale_form,
    scale_rows,
    scale_draw,
    scale_plot,
    scale_places,
);

pub const LOG_SCALE: Lens = Lens {
    params: SCALE_PARAMS,
    switches: algebra::FROM_PARTS,
    ..crate::math::spine::lens_of("log-scale", |_| formed(&LOG_SCALE_SPEC, SCALE_PARAMS))
};
