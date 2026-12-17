//! A dumbbell fixed on an axle at a tilt and spun, made of its formulas: in the plane of the rod
//! and the axle its inertia is a matrix, I_ρρ = Σm·z² + I_b, I_zz = Σm·ρ² + I_b, I_ρz = −Σm·ρ·z
//! (I_b the two solid balls' own, 2/5·m·b² each about any line through its middle); its
//! eigenvalues, (trace ± √((I_ρρ − I_zz)² + 4I_ρz²))/2, are the principal moments, and the
//! eigenvector of the least lies along the rod. Spun about the axle at ω, L⃗ = I·ω⃗ does not lie
//! along the axle but across the rod, and turning with it, the bearings must turn it with
//! τ = ω·|L_ρ|.

use crate::algebra::{self, Algebra, Build, Form, Letter, Matrix, Run, Spec, Vector};
use crate::kit::{self, Graph};
use crate::math::linear::{acting, eigenvalues, spectral_of, toward};
use crate::math::number::size_of;
use crate::math::trigonometry::angle_to;
use crate::phys::kinematics::measure::angle_of;
use crate::phys::letters::{M, TAU, W};
use crate::phys::rotation::{angular_momentum, inertia_of};
use crate::units::*;
use crate::{Anchor, Axis, Observable, Param, Plot, Range, Row, Slider, Stage, ink};

/// The sliders, each in its unit.
const TILT: Slider<Degree> = Slider::new(
    0,
    Range::new("rod's tilt from the axle", 0., 80., 30.).sym("α"),
);
const SPIN: Slider<RadianPerSecond> = Slider::new(1, Range::new("spin", 0.5, 6., 2.));
const MASS: Slider<Kilogram> = Slider::new(2, Range::new("each ball's mass", 0.1, 2., 0.5));
const HALF_ROD: Slider<Metre> = Slider::new(3, Range::new("half the rod", 0.1, 0.5, 0.3));

pub const INERTIA_TENSOR_PARAMS: &[Param] = &[TILT.param, SPIN.param, MASS.param, HALF_ROD.param];

/// The letters of the form, each with the unit it is read in.
const ALPHA_DEG: Letter<Degree> = Letter::new("α in °");
const ALPHA: Letter<Radian> = Letter::new("α");
const A: Letter<Metre> = Letter::new("a");
const RHO: Letter<Metre> = Letter::new("ρ");
const Z: Letter<Metre> = Letter::new("z");
const TWO: Letter<Pure> = Letter::new("2");
const FIFTHS: Letter<Pure> = Letter::new("4/5");
const B: Letter<Metre> = Letter::new("b");
const OWN: Letter<KilogramSquareMetre> = Letter::new("I_b");
const IRR: Letter<KilogramSquareMetre> = Letter::new("I_ρρ");
const IZZ: Letter<KilogramSquareMetre> = Letter::new("I_zz");
const IRZ: Letter<KilogramSquareMetre> = Letter::new("I_ρz");
const TRACE: Letter<KilogramSquareMetre> = Letter::new("trace");
const BIG: Letter<KilogramSquareMetre> = Letter::new("λ₁");
const SMALL: Letter<KilogramSquareMetre> = Letter::new("λ₂");
const FREE: Letter<Radian> = Letter::new("free axis's tilt");
const LR: Letter<KilogramSquareMetrePerSecond> = Letter::new("L_ρ");
const LZ: Letter<KilogramSquareMetrePerSecond> = Letter::new("L_z");

/// Each ball's radius: a solid ball, not a point, so its moment about the rod is real.
const BALL: Q<Metre> = Q::new(0.04);

/// α = α in ° · π/180; each ball at ±(ρ, z) = ±a·(sin α, cos α) in the rod's plane; the two
/// balls' own I_b = 4/5·m·b²; I_ρρ = 2m·z² + I_b, I_zz = 2m·ρ² + I_b, I_ρz = −2m·ρ·z;
/// λ = (trace ± √((I_ρρ − I_zz)² + 4I_ρz²))/2;
/// the least's eigenvector (−I_ρz, I_ρρ − λ₂) and its tilt; L⃗ = I·ω⃗: L_ρ = I_ρz·ω,
/// L_z = I_zz·ω; the bearings' turning τ = ω·|L_ρ|. The root is L_z.
pub fn inertia_tensor_form() -> Form {
    let b = Build::<Second>::new();
    let deg = b.slider(TILT, ALPHA_DEG);
    let alpha = b.named(
        b.scaled(deg, &[b.convert(std::f64::consts::PI / 180.)]),
        ALPHA,
    );
    let w = b.slider(SPIN, W);
    let m = b.slider(MASS, M);
    let a = b.slider(HALF_ROD, A);
    // Each mass's place, (ρ, z) = a·(sin α, cos α): the arrow of length a a quarter turn less
    // α from ρ (the vector's own law).
    let quarter = b.number(std::f64::consts::FRAC_PI_2);
    let [rho, z] = toward(&b, a, quarter - alpha).xs;
    let rho = b.named(rho, RHO);
    let z = b.named(z, Z);
    let two = b.constant_as(2., TWO);
    b.hush(two);
    // Σm·r² of the two balls' middles about each axis, and the two balls' own about any line
    // through their middles, 2 · 2/5·m·b², each by the moment of inertia's own law (one part).
    let fifths = b.constant_as(0.8, FIFTHS);
    b.hush(fifths);
    let size = b.constant_as(BALL.value(), B);
    let own = b.named(inertia_of(&b, fifths, m, size), OWN);
    let points_rr = inertia_of(&b, two, m, z);
    let points_zz = inertia_of(&b, two, m, rho);
    for n in [points_rr, own] {
        b.join(n, points_zz);
    }
    let irr = b.named(points_rr + own, IRR);
    let izz = b.named(points_zz + own, IZZ);
    let irz = b.named(-b.mul4(two, m, rho, z), IRZ);
    let trace = b.named(irr + izz, TRACE);
    b.hush(trace);
    // The principal moments: the inertia matrix's eigenvalues (the eigenvalues' own law).
    let tensor = Matrix::new(&b, [[irr, irz], [irz, izz]]);
    let [big, small] = eigenvalues(&b, tensor);
    b.named(big, BIG);
    let small = b.named(small, SMALL);
    b.named(angle_to(&b, -irz, irr - small), FREE);
    // L = I·ω⃗ with ω⃗ along the axle: the matrix acting on (0, ω) (the matrix's own law).
    let none = b.zero();
    let [lr, lz] = acting(&b, tensor, Vector::new(&b, [none, w])).xs;
    let lr = b.named(lr, LR);
    let lz = b.named(lz, LZ);
    // The bearings turn L round with the axle: τ = ω·|L_ρ| (order's own law for the size).
    b.named(b.mul(w, size_of(&b, lr)), TAU);
    b.root(lz);
    b.finish()
}

/// 2·m·a², the balls' middles' moment about any axis across the rod.
fn across(run: &Run) -> Q<KilogramSquareMetre> {
    let a = run.q(A);
    (run.q(M) * a * a).to::<KilogramSquareMetre>() * 2.
}

/// The two balls' own moment about any line through their middles, 2 · 2/5·m·b², apart.
fn own(run: &Run) -> Q<KilogramSquareMetre> {
    (run.q(M) * BALL * BALL).to::<KilogramSquareMetre>() * 0.8
}

/// The spectral theorem's own code on the run's inertia matrix: its eigenvalues and, square
/// to each other, its axes; none if it finds none.
fn axes(run: &Run) -> Option<([f64; 2], [[f64; 2]; 2])> {
    let (irr, izz, irz) = (run.q(IRR).value(), run.q(IZZ).value(), run.q(IRZ).value());
    spectral_of([[irr, irz], [irz, izz]])
}

/// The two masses' angular momentum about the axle, Σ r × p, each going round at ω·ρ (by
/// angular momentum's own law).
fn spin_about_axle(run: &Run) -> Q<KilogramSquareMetrePerSecond> {
    let (rho, z, m, w) = (run.q(RHO), run.q(Z), run.q(M), run.q(W));
    let speed: Q<MetrePerSecond> = (w * rho).to();
    let place = QV::of([rho, Q::new(0.), z]);
    let going = QV::of([
        Q::new(0.),
        (m * speed).to::<KilogramMetrePerSecond>(),
        Q::new(0.),
    ]);
    angular_momentum(place, going).get(2) * 2.
}

fn rows(run: &Run) -> Vec<Observable> {
    let alpha = run.q(ALPHA_DEG);
    let w = run.q(W);
    let tilt = angle_of(run.q(LR).abs(), run.q(LZ));
    let a = alpha.to::<Radian>().value();
    // The moments apart: the balls' middles' across the rod, and the balls' own.
    let (across, own) = (across(run), own(run));
    // L⃗'s tilt apart: L_ρ = 2ma²·ω·sin α cos α across, L_z = (2ma²·sin² α + I_b)·ω along.
    let law_tilt = angle_of(across * (a.sin() * a.cos()), across * a.sin().powi(2) + own);
    // The spectral theorem's axes: the least moment's axis (its second), its tilt from the
    // axle against the rod's, worked apart.
    let theorem = match axes(run) {
        Some(([largest, _], [_, least])) => {
            let degree: Q<Degree> = Q::new(1.);
            let unit: Q<KilogramSquareMetre> = Q::new(1.);
            let tilt_found = degree * least[0].atan2(least[1]).to_degrees().abs();
            vec![
                Row::new("the largest moment, the spectral theorem's", unit * largest)
                    .against(across + own)
                    .checks("spectral")
                    .row(),
                // An axis's direction: the same whatever the length of the arrow found.
                Row::new("its least moment's axis, from the axle", tilt_found)
                    .against(alpha)
                    .row(),
            ]
        }
        None => vec![Row::new("the spectral theorem finds no axes", Q::<Degree>::new(0.)).row()],
    };
    vec![
        Row::new("largest principal moment", run.q(BIG))
            .against(across + own)
            .row(),
        // About the rod only the balls' own: 2 · 2/5·m·b².
        Row::new("least principal moment", run.q(SMALL))
            .against(own)
            .row(),
        Row::new("free axis's tilt", run.q(FREE).to::<Degree>())
            .against(alpha)
            .row(),
        Row::new("L's tilt from the axle", tilt.to::<Degree>())
            .against(law_tilt.to())
            .row(),
        Row::new("bearings' turning", run.q(TAU))
            .against((across * w * w).to::<NewtonMetre>() * (a.sin() * a.cos()))
            .row(),
        // Each ball's r × p about the axle, and its own spin about its middle, I_b·ω.
        Row::new(
            "L_z, the balls' r × p and spin added",
            spin_about_axle(run) + (own * w).to::<KilogramSquareMetrePerSecond>(),
        )
        .against(run.q(LZ))
        .row(),
    ]
    .into_iter()
    .chain(theorem)
    .collect()
}

/// The rod's middle on the stage, stage units a metre, how far the view looks down.
const MIDDLE: [f32; 2] = [0.5, 0.5];
const SCALE: f32 = 0.7;
const LOOK: f64 = 0.35;

/// A point (x, y, z) metres from the middle, on the stage (seen from a little above).
fn view(p: [f64; 3]) -> [f32; 2] {
    let (c, s) = (LOOK.cos(), LOOK.sin());
    [
        MIDDLE[0] + SCALE * p[0] as f32,
        MIDDLE[1] - SCALE * (p[2] * c + p[1] * s) as f32,
    ]
}

/// The rod's azimuth now, ωt, and the unit vectors along ρ (level, the rod's way) and z.
fn frame(run: &Run) -> [f64; 2] {
    let phi = run.q(W).value() * run.t();
    [phi.cos(), phi.sin()]
}

fn places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let [c, s] = frame(run);
    let (rho, z) = (run.q(RHO).value(), run.q(Z).value());
    let ball = view([rho * c, rho * s, z]);
    algebra::places(
        run,
        &[
            M.at(ball),
            A.at(view([rho * c / 2., rho * s / 2., z / 2.])),
            RHO.at(view([rho * c / 2., rho * s / 2., -0.04])),
            Z.at(view([0.04, 0., z / 2.])),
            ALPHA_DEG.at(view([0.03, 0., 0.12])),
            ALPHA.at(view([0.06, 0., 0.15])),
            W.at(view([0., 0., 0.55])),
            IRR.at([0.15, 0.2]),
            IZZ.at([0.15, 0.26]),
            IRZ.at([0.15, 0.32]),
            TRACE.at([0.15, 0.38]),
            BIG.at([0.15, 0.44]),
            SMALL.at([0.15, 0.5]),
            FREE.at(view([-rho * c * 0.7, -rho * s * 0.7, -z * 0.7])),
            LR.at([0.85, 0.3]),
            LZ.at([0.85, 0.36]),
            TAU.at([0.85, 0.42]),
        ],
    )
}

fn draw(run: &Run, stage: &mut Stage) {
    // The upright axle through the rod's middle, ω⃗ along it; the rod at the model's tilt,
    // turned to ωt, its two balls; its free axis (the least moment's eigenvector, at the
    // model's tilt) dashed along it; L⃗ from the middle at the model's L_ρ and L_z, turning
    // with the rod; a hint of the circles the balls go round.
    let [c, s] = frame(run);
    let (rho, z) = (run.q(RHO).value(), run.q(Z).value());
    stage.line(
        view([0., 0., -0.6]),
        view([0., 0., 0.6]),
        kit::pen::LINE,
        ink::WALL,
        1.,
        0.,
    );
    for h in [-0.6, 0.6] {
        let p = view([0., 0., h]);
        kit::block(
            stage,
            [p[0] - 0.02, p[1] - 0.01],
            [p[0] + 0.02, p[1] + 0.01],
            ink::MUTED,
            0.,
        );
    }
    for side in [-1., 1.] {
        let ring: Vec<[f32; 2]> = (0..=48)
            .map(|k| {
                let a = std::f64::consts::TAU * f64::from(k) / 48.;
                view([rho * a.cos(), rho * a.sin(), side * z])
            })
            .collect();
        stage.path(&ring, kit::pen::HAIR, ink::DIM, 0.5, 0.);
    }
    let (p, q) = (view([rho * c, rho * s, z]), view([-rho * c, -rho * s, -z]));
    stage.line(p, q, kit::pen::LINE, ink::INK, 1., 0.);
    let free = run.q(FREE).value();
    let a = run.q(A).value() * 1.25;
    let along = [a * free.sin() * c, a * free.sin() * s, a * free.cos()];
    for k in 0..16 {
        let (u, v) = (f64::from(k) / 8. - 1., (f64::from(k) + 0.5) / 8. - 1.);
        stage.line(
            view([along[0] * u, along[1] * u, along[2] * u]),
            view([along[0] * v, along[1] * v, along[2] * v]),
            kit::pen::HAIR,
            ink::GOLD,
            0.9,
            0.,
        );
    }
    let mass = 0.012 + 0.012 * (run.q(M) / MASS.max()).to::<Pure>().value() as f32;
    kit::ball(stage, p, mass, ink::WARM, 0.3);
    kit::ball(stage, q, mass, ink::WARM, 0.3);
    let w = run.q(W).value();
    stage.arrow(
        view([0., 0., 0.]),
        view([0., 0., 0.06 * w]),
        kit::pen::LINE,
        ink::COOL,
        1.,
        0.3,
    );
    let k = 0.35
        / ((across(run) + own(run)) * SPIN.max())
            .to::<KilogramSquareMetrePerSecond>()
            .value();
    let (lr, lz) = (run.q(LR).value() * k, run.q(LZ).value() * k);
    stage.arrow(
        view([0., 0., 0.]),
        view([lr * c, lr * s, lz]),
        kit::pen::BOLD,
        ink::VIOLET,
        1.,
        0.5,
    );
    stage.tag(
        [0.5, 0.95],
        "blue: ω along the axle; violet: L = Iω; gold: the free axis",
        ink::MUTED,
        Anchor::Middle,
    );
}

fn plot(run: &Run) -> Plot {
    let (m, a, w) = (run.q(M), run.q(A), run.q(W));
    let most: Q<NewtonMetre> = (m * a * a * w * w).to::<NewtonMetre>() * 2.;
    Graph::<Degree, NewtonMetre>::new(
        Axis::new("rod's tilt from the axle", 0., 90.),
        Axis::new("bearings' turning", 0., most.value() * 0.55),
    )
    .law(move |deg| {
        let r = deg.to::<Radian>().value();
        most * (r.sin() * r.cos())
    })
    .now((run.q(ALPHA_DEG), run.q(TAU)), ink::VIOLET)
    .done()
}

pub static INERTIA_TENSOR_SPEC: Spec = Spec::new(inertia_tensor_form, rows, draw, plot, places);

pub const INERTIA_TENSOR: crate::Lens = crate::Lens {
    scale: Some(0),
    params: INERTIA_TENSOR_PARAMS,
    switches: algebra::FROM_PARTS,
    ..crate::phys::spine::lens_of("inertia-tensor", "4A", |_| {
        Box::new(Algebra::new(&INERTIA_TENSOR_SPEC, INERTIA_TENSOR_PARAMS))
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    fn spun(values: &[f64], off: Option<usize>) -> Algebra {
        let mut m = Algebra::new(&INERTIA_TENSOR_SPEC, INERTIA_TENSOR_PARAMS);
        m.set(values);
        if let Some(i) = off {
            m.switch(i, false);
        }
        m.step(crate::dt!(1. / 60.));
        m
    }

    fn row(m: &Algebra, name: &str) -> Option<Observable> {
        m.observables().into_iter().find(|o| o.name() == name)
    }

    #[test]
    fn the_principal_moments_are_the_balls_own_along_the_rod_and_two_m_a_squared_more_across() {
        for (deg, w, mass, a) in [(30., 2., 0.5, 0.3), (75., 6., 2., 0.5), (5., 0.5, 0.1, 0.1)] {
            let m = spun(&[deg, w, mass, a], None);
            // Apart: the balls' own 2·(2/5)·m·b², b = 4 cm; λ = own and 2ma² + own;
            // L_z = (2ma² sin²α + own)ω, L_ρ = −2ma²ω sin α cos α.
            let (r, big, own) = (
                f64::to_radians(deg),
                2. * mass * a * a,
                0.8 * mass * 0.04 * 0.04,
            );
            assert!((m.run.q(BIG).value() / (big + own) - 1.).abs() < 1e-12);
            assert!((m.run.q(SMALL).value() / own - 1.).abs() < 1e-9);
            assert!((m.run.q(FREE).value() - r).abs() < 1e-9, "{deg}");
            let lz = (big * r.sin().powi(2) + own) * w;
            assert!((m.run.q(LZ).value() - lz).abs() < 1e-12 * big * w);
            assert!((m.run.q(LR).value() + big * w * r.sin() * r.cos()).abs() < 1e-12 * big * w);
            let tau = big * w * w * r.sin() * r.cos();
            assert!((m.run.q(TAU).value() / tau - 1.).abs() < 1e-9);
        }
        // Upright or level about the axle, L lies along ω and the bearings feel nothing.
        let m = spun(&[0., 2., 0.5, 0.3], None);
        assert!(m.run.q(TAU).value().abs() < 1e-12);
    }

    #[test]
    fn taking_away_each_part_breaks_a_row() {
        let form = inertia_tensor_form();
        for (key, name) in [
            ("moment-of-inertia", "L's tilt from the axle"),
            ("eigen", "largest principal moment"),
            ("inverse-trig", "free axis's tilt"),
            ("matrix", "L's tilt from the axle"),
        ] {
            let i = crate::phys::kinematics::measure::switch_of(&form, key);
            let m = spun(&[30., 2., 0.5, 0.3], i);
            assert!(
                row(&m, name).and_then(|o| o.off()).is_some_and(|x| x > 0.2),
                "{key}"
            );
        }
    }
}
