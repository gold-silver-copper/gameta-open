use super::{Frame, angle_to, degrees_of, from_polar_in, pure, squared_size};
use crate::algebra::{self, Build, Complex, Form, Letter, Run, Spec};
use crate::math::number::{formed, square_root, to_the_real};
use crate::math::vector_calculus::marked_as_one;
use crate::units::{Pure, Q, Radian};
use crate::{
    Anchor, Axis, Lens, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Trace, ink,
};
use std::f64::consts::{PI, TAU};

const LENGTH_Z: Slider<Pure> = Slider::new(0, Range::new("length of z", 0.3, 1.5, 1.2).sym("r₁"));
const ANGLE_Z: Slider<Radian> = Slider::new(1, Range::new("angle of z", -PI, PI, 0.5).sym("θ₁"));
const LENGTH_W: Slider<Pure> = Slider::new(2, Range::new("length of w", 0.3, 2., 1.4).sym("r₂"));
const ANGLE_W: Slider<Radian> = Slider::new(3, Range::new("angle of w", -PI, PI, 1.1).sym("θ₂"));

pub(crate) const CPROD_PARAMS: &[Param] =
    &[LENGTH_Z.param, ANGLE_Z.param, LENGTH_W.param, ANGLE_W.param];

const RZ: Letter<Pure> = Letter::new("r₁");
const AZ: Letter<Radian> = Letter::new("θ₁");
const RW: Letter<Pure> = Letter::new("r₂");
const AW: Letter<Radian> = Letter::new("θ₂");
const SHARE: Letter<Pure> = Letter::new("share done");
const SIZE: Letter<Pure> = Letter::new("|z·w|");
const ANGLE: Letter<Radian> = Letter::new("angle of z·w");
const RE: Letter<Pure> = Letter::new("re z·w");
const IM: Letter<Pure> = Letter::new("im z·w");
const II: Letter<Pure> = Letter::new("bd·i²");
/// A whole turn.
const TURNED: Q<Radian> = Q::new(TAU);

/// Seconds the multiplication takes to turn and stretch z into z·w.
const TURN: f64 = 3.;

/// z times w, where each is a length and an angle: z = r₁(cos θ₁ + i sin θ₁). The product
/// (a + b·i)(c + d·i) = ac + ad·i + bc·i + bd·i², with i² = −1, is z turned by w's angle and
/// stretched by w's length. It is shown done a share s at a time: z times w to the power s.
pub fn cprod_form() -> Form {
    let b = Build::<Pure>::new();
    let rz = b.slider(LENGTH_Z, RZ);
    let az = b.slider(ANGLE_Z, AZ);
    let rw = b.slider(LENGTH_W, RW);
    let aw = b.slider(ANGLE_W, AW);
    let s = b.constant_as(0., SHARE);
    b.hush(s);
    // Each put on the plane by polar coordinates' own law.
    let [zx, zy] = from_polar_in(&b, rz, az).xs;
    let z = Complex::new(zx, zy);
    b.name::<Pure>(z.re, "re z");
    b.name::<Pure>(z.im, "im z");
    let rws = b.name::<Pure>(to_the_real(&b, rw, s), "r₂ˢ");
    let aws = b.name::<Radian>(aw * s, "s·θ₂");
    let [wx, wy] = from_polar_in(&b, rws, aws).xs;
    b.join(wx, zx);
    b.join(wy, zx);
    let w = Complex::new(wx, wy);
    b.hush(rws);
    b.hush(aws);
    b.name::<Pure>(w.re, "re w");
    b.name::<Pure>(w.im, "im w");
    let ii = b.named(z.im * w.im, II);
    b.mark(ii, "i² = −1", 0., None);
    let p = Complex::new(z.re * w.re - ii, z.re * w.im + z.im * w.re);
    b.named(p.re, RE);
    b.named(p.im, IM);
    // Its length: the root of its size squared, the complex number's own law; its angle by
    // the inverse tangent's.
    b.named(square_root(&b, squared_size(&b, p.re, p.im)), SIZE);
    b.named(angle_to(&b, p.im, p.re), ANGLE);
    b.root(p.re);
    b.finish()
}

fn cprod_rows(run: &Run) -> Vec<Observable> {
    let (rz, az) = (run.slider(LENGTH_Z), run.slider(ANGLE_Z));
    let (rw, aw) = (run.slider(LENGTH_W), run.slider(ANGLE_W));
    let s = run.q(SHARE).value();
    let want = az + aw * s;
    let got = run.q(ANGLE);
    vec![
        Row::new("|z·w|", run.q(SIZE))
            .against(rz * rw.value().powf(s))
            .row(),
        Row::new(
            "angle of z·w",
            got - TURNED * ((got - want) / TURNED).to::<Pure>().value().round(),
        )
        .against(want)
        .row(),
        // The angle in degrees, by the radians lens's own law, against θ₁ + s·θ₂ apart.
        Row::new(
            "angle of z·w in degrees",
            pure(degrees_of(
                (got - TURNED * ((got - want) / TURNED).to::<Pure>().value().round()).value(),
            )),
        )
        .against(pure(want.value().to_degrees()))
        .row(),
        Row::new("re z·w", run.q(RE)).row(),
        Row::new("im z·w", run.q(IM)).row(),
    ]
}

const BOX: ([f32; 2], [f32; 2]) = ([0.3, 0.06], [1.3, 0.94]);

fn frame() -> Frame {
    Frame::fit(&[[-3.1, -3.1], [3.1, 3.1]], BOX)
}

fn arrow(stage: &mut Stage, fr: &Frame, p: [f64; 2], colour: crate::Rgb, name: &str) {
    let o = fr.at([0., 0.]);
    let q = fr.at(p);
    stage.arrow(o, q, 0.0035, colour, 1., 0.5);
    stage.tag(
        [q[0] + 0.015, q[1] - 0.02],
        name.to_string(),
        colour,
        Anchor::Start,
    );
}

fn cprod_draw(run: &Run, stage: &mut Stage) {
    let fr = frame();
    let o = fr.at([0., 0.]);
    fr.axes(stage, [3., 3.], 0.0018, ink::MUTED, 0.8);
    stage.ring(o, fr.len(1.), 0.0015, ink::WALL, 0.9, 0.);
    let (az, aw) = (run.slider(ANGLE_Z).value(), run.slider(ANGLE_W).value());
    let z = [run.get("re z"), run.get("im z")];
    let w = [run.get("re w"), run.get("im w")];
    let p = [run.get("re z·w"), run.get("im z·w")];
    let size = run.get("|z·w|");
    if size.is_finite() {
        stage.ring(o, fr.len(size), 0.0015, ink::GOLD, 0.35, 0.);
    }
    // w's angle laid on from z's: the product turns z by it.
    let s = run.get("share done");
    stage.path(&fr.arc(0.45, 0., az), 0.0025, ink::COOL, 0.8, 0.);
    stage.path(&fr.arc(0.6, az, s * aw), 0.0025, ink::GREEN, 0.8, 0.);
    arrow(stage, &fr, w, ink::GREEN, "w");
    arrow(stage, &fr, z, ink::COOL, "z");
    arrow(stage, &fr, p, ink::GOLD, "z·w");
    stage.tag(
        fr.at([-3., 2.8]),
        format!(
            "|z·w| = {} · {} = {}",
            crate::short(run.slider(LENGTH_Z).value()),
            crate::short(run.get("r₂ˢ")),
            crate::short(size)
        ),
        ink::INK,
        Anchor::Start,
    );
}

fn cprod_plot(run: &Run) -> Plot {
    let (rz, az, rw, aw) = (
        run.slider(LENGTH_Z).value(),
        run.slider(ANGLE_Z).value(),
        run.slider(LENGTH_W).value(),
        run.slider(ANGLE_W).value(),
    );
    // The product's path as the share done goes from 0 to 1: a spiral from z to z·w.
    let path: Vec<[f64; 2]> = (0..=60)
        .map(|i| {
            let u = f64::from(i) / 60.;
            let (r, a) = (rz * rw.powf(u), az + u * aw);
            [r * a.cos(), r * a.sin()]
        })
        .collect();
    Plot {
        x: Axis::new("re", -3., 3.),
        y: Axis::new("im", -3., 3.),
        series: vec![
            Series::theory("z·wˢ", Trace::Line, path),
            Series::measured(
                "z·w",
                Trace::Dots,
                vec![[run.get("re z·w"), run.get("im z·w")]],
                ink::GOLD,
            ),
        ],
    }
}

fn cprod_places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let fr = frame();
    let (az, aw) = (run.slider(ANGLE_Z).value(), run.slider(ANGLE_W).value());
    let s = run.get("share done");
    let half = |x: &str, y: &str| fr.at([run.get(x) / 2., run.get(y) / 2.]);
    let p = [run.get("re z·w"), run.get("im z·w")];
    algebra::places(
        run,
        &[
            RZ.at(half("re z", "im z")),
            AZ.at(fr.at([0.45 * (az / 2.).cos(), 0.45 * (az / 2.).sin()])),
            RW.at(half("re w", "im w")),
            AW.at(fr.at([
                0.6 * (az + s * aw / 2.).cos(),
                0.6 * (az + s * aw / 2.).sin(),
            ])),
            II.at(fr.at([p[0] * 0.8, p[1] * 0.8])),
            RE.at(fr.at([p[0], 0.])),
            IM.at(fr.at([0., p[1]])),
            SIZE.at(half("re z·w", "im z·w")),
            ANGLE.at(fr.at([0.8 * p[1].atan2(p[0]).cos(), 0.8 * p[1].atan2(p[0]).sin()])),
        ],
    )
}

pub static COMPLEX_PRODUCT_SPEC: Spec = Spec {
    after: Some(|run| run.set_const("share done", (run.t() / TURN).clamp(0., 1.))),
    ..Spec::new(cprod_form, cprod_rows, cprod_draw, cprod_plot, cprod_places)
};

pub const COMPLEX_PRODUCT: Lens = Lens {
    formula: Some("complex-product"),
    params: CPROD_PARAMS,
    switches: algebra::FROM_PARTS,
    offer: Some(offered),
    poke: Some("Multiply again"),
    ..crate::math::spine::lens_of("complex-product", |_| {
        formed(&COMPLEX_PRODUCT_SPEC, CPROD_PARAMS)
    })
};

static LAW: crate::law::Law = crate::law::Law::new("complex-product");

/// The complex product's own law, as a law called: (a + ib)·(c + id) = (ac − bd) + i(ad + bc).
pub fn complex_times(z: [f64; 2], w: [f64; 2]) -> [f64; 2] {
    LAW.gives([z[0] * w[0] - z[1] * w[1], z[0] * w[1] + z[1] * w[0]])
}

/// The complex product's own law, as a part of another lens's form: `z`·`w`, marked there as
/// this lens (both parts taken away together).
pub fn complex_product_in<'b, T, D, E>(
    b: &'b crate::algebra::Build<T>,
    z: crate::algebra::Complex<'b, D>,
    w: crate::algebra::Complex<'b, E>,
) -> crate::algebra::Complex<'b, <D as crate::units::Times<E>>::Out>
where
    T: crate::units::Unit,
    D: crate::units::Dimension + crate::units::Times<E>,
    E: crate::units::Dimension,
{
    let (re, im) = b.entry("complex-product", || {
        let p = z * w;
        marked_as_one(b, &[p.re, p.im], "the product", "complex-product");
        (p.re, p.im)
    });
    crate::algebra::Complex::new(re, im)
}

/// [`complex_product_in`], called once ([`crate::Lens::offer`]).
fn offered() -> crate::algebra::Form {
    let b = crate::algebra::Build::<crate::units::Pure>::new();
    let z = crate::algebra::Complex::new(b.number(1.), b.number(2.));
    complex_product_in(&b, z, z);
    b.finish()
}
