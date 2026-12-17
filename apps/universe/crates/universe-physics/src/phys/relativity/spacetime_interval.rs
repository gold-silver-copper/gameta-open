//! One event, a flash at the Moon some seconds after a ship passed the Earth, seen from a frame
//! whose speed swings to and fro. Its place and its time in that frame change with the speed,
//! but x′² − (ct′)², the square of the interval, does not: the event slides along a hyperbola.

use super::kernel::{metres, share};
use crate::algebra::{self, Algebra, Build, Form, Letter, Run, Spec, Vector};
use crate::kit::{self, Graph};
use crate::math::linear::{dot, spectral_of};
use crate::math::trigonometry::conic_r;
use crate::math::trigonometry::sine;
use crate::phys::constants::LIGHT;
use crate::phys::relativity::boosted;
use crate::phys::relativity::spacetime::Diagram;
use crate::units::*;
use crate::{Anchor, Axis, Observable, Param, Plot, Range, Row, Slider, Stage, Trace, ink};

/// When the flash at the Moon goes off, by the Earth's clocks.
const WHEN: Slider<Second> = Slider::new(0, Range::new("flash at the Moon, after", 1.5, 3., 2.));

pub const SPACETIME_INTERVAL_PARAMS: &[Param] = &[WHEN.param];

/// The Earth to the Moon, m: where the event is.
const MOON: Q<Metre> = crate::phys::relativity::MOON;
/// The most the frame's speed swings to, a share of light's.
const SWING: f64 = 0.8;

const C: Letter<MetrePerSecond> = Letter::new("c");
const T_E: Letter<Second> = Letter::new("t₁");
const X_E: Letter<Metre> = Letter::new("x₁");
const W: Letter<RadianPerSecond> = Letter::new("ω");
const BETA: Letter<Pure> = Letter::new("β");
const V: Letter<MetrePerSecond> = Letter::new("v");
const X_P: Letter<Metre> = Letter::new("x′");
const CT_P: Letter<Metre> = Letter::new("ct′");
const S2: Letter<SquareMetre> = Letter::new("Δs²");

/// β = 0.8·sin(ωt), v = β·c; the event (x₁, t₁) in the frame moving at v, (x′, t′), carried by
/// Lorentz, and ct′ = c·t′; its interval squared Δs² = (x′, ct′)·(x′, −ct′) = x′² − (ct′)².
pub fn spacetime_interval_form() -> Form {
    let b = Build::<Second>::new();
    let c = b.constant_as(LIGHT.value(), C);
    let te = b.slider(WHEN, T_E);
    let xe = b.constant_as(MOON.value(), X_E);
    let w = b.constant_as(0.6, W);
    let reach = b.number(SWING);
    let t = b.t();
    let beta = b.named(b.mul(reach, sine(&b, b.mul(w, t))), BETA);
    let v = b.named(b.mul(beta, c), V);
    let (xp, tp) = boosted(&b, v, (xe, te));
    b.named(xp, X_P);
    let ctp = b.named(b.mul(c, tp), CT_P);
    let event = Vector::new(&b, [xp, ctp]);
    let mirror = Vector::new(&b, [xp, -ctp]);
    b.named(dot(&b, event, mirror), S2);
    b.root(xp);
    b.finish()
}

/// The square of the interval in the Earth's frame, apart: x₁² − (c·t₁)².
fn earth_interval(te: Q<Second>) -> Q<SquareMetre> {
    let cte = (LIGHT * te).to::<Metre>();
    (MOON * MOON - cte * cte).to()
}

/// The event on its hyperbola: (ct′)² − x′² = a², a² = −Δs², its focus at ct′ = √2·a; its
/// distance from the focus by the conic's own law, r = a/(1 − √2·cos θ), θ from the ct′ axis
/// (the conic's angle from its nearest point, θ + π).
fn by_the_conic(run: &Run) -> Q<Metre> {
    let a = (-earth_interval(run.q(T_E)).value()).max(0.).sqrt();
    let (x, ct) = (run.q(X_P).value(), run.q(CT_P).value());
    let theta = x.atan2(ct - std::f64::consts::SQRT_2 * a);
    metres(conic_r(
        a,
        std::f64::consts::SQRT_2,
        theta + std::f64::consts::PI,
    ))
}

/// The event's distance from the hyperbola's focus, measured apart.
fn from_the_focus(run: &Run) -> Q<Metre> {
    let a = (-earth_interval(run.q(T_E)).value()).max(0.).sqrt();
    let (x, ct) = (run.q(X_P).value(), run.q(CT_P).value());
    metres(x.hypot(ct - std::f64::consts::SQRT_2 * a))
}

/// The spectral theorem's own code run on the swinging frame's boost [[γ, −γβ], [−γβ, γ]] (the
/// same across its diagonal): the larger stretch it finds, and the boost acting on the line
/// it finds, how long it comes out (the line one long); none when it finds nothing.
fn light_stretch(beta: f64) -> Option<(f64, f64)> {
    let gamma = 1. / (1. - beta * beta).max(1e-12).sqrt();
    let m = [[gamma, -gamma * beta], [-gamma * beta, gamma]];
    let ([top, _], [q, _]) = spectral_of(m)?;
    let [x, y] = [
        m[0][0] * q[0] + m[0][1] * q[1],
        m[1][0] * q[0] + m[1][1] * q[1],
    ];
    Some((top, (x * x + y * y).sqrt()))
}

fn rows(run: &Run) -> Vec<Observable> {
    let beta = run.q(BETA).value();
    let theorem = match light_stretch(beta) {
        Some((found, measured)) => vec![
            Row::new(
                "the boost's stretch along light's path, the spectral theorem's",
                Q::<Pure>::new(1.) * found,
            )
            .row(),
            Row::new(
                "the boost on that path, how long",
                Q::<Pure>::new(1.) * measured,
            )
            .against(Q::<Pure>::new(1.) * ((1. + beta.abs()) / (1. - beta.abs()).max(1e-12)).sqrt())
            .checks("spectral")
            .row(),
        ],
        None => vec![Row::new("the spectral theorem finds no stretch", Q::<Pure>::new(0.)).row()],
    };
    let mut out = theorem;
    out.extend([
        Row::new(
            "the event from the hyperbola's focus, the conic's",
            by_the_conic(run),
        )
        .against(from_the_focus(run))
        .row(),
        Row::new("interval², the swinging frame", run.q(S2))
            .against(earth_interval(run.q(T_E)))
            .row(),
        Row::new("frame's speed, share of light's", run.q(BETA))
            .against(share(SWING * (0.6 * run.t()).sin()))
            .row(),
        Row::new("event's place, the frame's", run.q(X_P)).row(),
        Row::new(
            "event's time, the frame's",
            (run.q(CT_P) / LIGHT).to::<Second>(),
        )
        .row(),
    ]);
    out
}

fn diagram() -> Diagram {
    Diagram {
        origin: [0.62, 0.9],
        size: 0.42,
        reach: Q::new(1.6e9),
    }
}

fn places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let d = diagram();
    let event = d.at(run.q(X_P), (run.q(CT_P) / LIGHT).to());
    algebra::places(
        run,
        &[
            X_P.at([event[0], event[1] + 0.04]),
            CT_P.at([event[0] + 0.05, event[1]]),
            S2.at([event[0] - 0.06, event[1]]),
            BETA.at([0.2, 0.2]),
            V.at([0.26, 0.2]),
            W.at([0.32, 0.2]),
            T_E.at([0.2, 0.28]),
            X_E.at([0.26, 0.28]),
            C.at([0.32, 0.28]),
        ],
    )
}

fn draw(run: &Run, stage: &mut Stage) {
    // The frame's own diagram, square: the event where the frame puts it, its path as the
    // frame's speed swings (from the form's history), and light's paths from the corner both
    // ways; a bar of the frame's speed.
    let d = diagram();
    let o = d.origin;
    stage.arrow(
        [o[0] - d.size, o[1]],
        [o[0] + d.size, o[1]],
        kit::pen::LINE,
        ink::GOLD,
        0.9,
        0.,
    );
    stage.arrow(
        o,
        [o[0], o[1] - 2. * d.size],
        kit::pen::LINE,
        ink::GOLD,
        0.9,
        0.,
    );
    stage.tag([o[0] + d.size + 0.02, o[1]], "x′", ink::GOLD, Anchor::Start);
    stage.tag(
        [o[0], o[1] - 2. * d.size - 0.02],
        "ct′",
        ink::GOLD,
        Anchor::Middle,
    );
    for side in [-1f32, 1.] {
        stage.line(
            o,
            [o[0] + side * d.size, o[1] - d.size],
            kit::pen::HAIR,
            ink::GOLD,
            0.5,
            0.,
        );
    }
    let path: Vec<[f32; 2]> = run
        .paired_history(X_P, CT_P)
        .iter()
        .map(|[x, ct]| d.at(metres(*x), (metres(*ct) / LIGHT).to()))
        .collect();
    stage.path(&path, kit::pen::FINE, ink::COOL, 0.7, 0.2);
    let event = d.at(run.q(X_P), (run.q(CT_P) / LIGHT).to());
    kit::ball(stage, event, 0.012, ink::GOLD, 1.5);
    // The frame's speed, a bar about the middle.
    let beta = run.q(BETA).value() as f32;
    stage.line([0.1, 0.5], [0.42, 0.5], kit::pen::HAIR, ink::DIM, 0.8, 0.);
    stage.line(
        [0.26, 0.48],
        [0.26, 0.52],
        kit::pen::HAIR,
        ink::DIM,
        0.8,
        0.,
    );
    kit::ball(stage, [0.26 + 0.16 * beta, 0.5], 0.01, ink::INK, 0.5);
    stage.tag(
        [0.26, 0.56],
        "the frame's speed",
        ink::MUTED,
        Anchor::Middle,
    );
    kit::note(
        stage,
        "gold: the event in the swinging frame; blue: where it has been",
    );
}

fn plot(run: &Run) -> Plot {
    // The event's time against its place in the frame: on the hyperbola ct′ = √(x′² − Δs²).
    let s2 = earth_interval(run.q(T_E));
    let pts = run
        .paired_history(X_P, CT_P)
        .iter()
        .map(|[x, ct]| (metres(*x), metres(*ct)))
        .collect::<Vec<_>>();
    Graph::<Metre, Metre>::new(
        Axis::new("event's place, the frame's", -1.2e9, 1.2e9),
        Axis::new("event's ct, the frame's", 0., 1.8e9),
    )
    .law(move |x| {
        let x2: Q<SquareMetre> = (x * x).to();
        (x2 - s2).max(Q::new(0.)).sqrt().to()
    })
    .measured("measured", Trace::Line, pts, ink::COOL)
    .done()
}

pub static SPACETIME_INTERVAL_SPEC: Spec =
    Spec::new(spacetime_interval_form, rows, draw, plot, places);

pub const SPACETIME_INTERVAL: crate::Lens = crate::Lens {
    scale: Some(8),
    params: SPACETIME_INTERVAL_PARAMS,
    switches: algebra::FROM_PARTS,
    poke: Some("Again"),
    ..crate::phys::spine::lens_of("spacetime-interval", "4E", |_| {
        Box::new(Algebra::new(
            &SPACETIME_INTERVAL_SPEC,
            SPACETIME_INTERVAL_PARAMS,
        ))
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    #[test]
    fn the_interval_is_the_same_in_every_frame_the_speed_swings_through() {
        let c = 299_792_458f64;
        for te in [1.5, 2., 3.] {
            let mut m = Algebra::new(&SPACETIME_INTERVAL_SPEC, SPACETIME_INTERVAL_PARAMS);
            m.set(&[te]);
            // Closed form apart: D² − (c t₁)².
            let law = 3.844e8f64.powi(2) - (c * te).powi(2);
            for _ in 0..600 {
                m.step(crate::dt!(1. / 60.));
                let s2 = m.run.q(S2).value();
                assert!((s2 / law - 1.).abs() < 1e-9, "{te}: {s2} {law}");
            }
        }
    }

    #[test]
    fn without_lorentz_or_the_product_the_interval_changes() {
        // The parts in the form's order: the sine, Lorentz, the dot product.
        for part in 1..3 {
            let mut m = Algebra::new(&SPACETIME_INTERVAL_SPEC, SPACETIME_INTERVAL_PARAMS);
            m.switch(part, false);
            for _ in 0..120 {
                m.step(crate::dt!(1. / 60.));
            }
            let off = m
                .observables()
                .iter()
                .find(|o| o.name() == "interval², the swinging frame")
                .and_then(|o| o.off())
                .unwrap_or(0.);
            assert!(off > 0.05, "part {part}: {off}");
        }
    }
}
