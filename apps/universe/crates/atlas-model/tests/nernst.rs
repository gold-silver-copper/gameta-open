#![allow(clippy::unwrap_used)]

use atlas_model::*;

fn constants() -> Constants {
    // Exact SI definitions: R = N_A · k_B, F = N_A · e.
    let avogadro = 6.022_140_76e23;
    let boltzmann = 1.380_649e-23;
    let charge = 1.602_176_634e-19;
    [
        (
            R_NAME.into(),
            Quantity::new(avogadro * boltzmann, GAS_CONSTANT).unwrap(),
        ),
        (
            F_NAME.into(),
            Quantity::new(avogadro * charge, FARADAY_CONSTANT).unwrap(),
        ),
    ]
    .into()
}

fn quantities(model: &Model, displayed: &[f64]) -> Vec<Quantity> {
    assert_eq!(model.inputs.len(), displayed.len());
    model
        .inputs
        .iter()
        .zip(displayed)
        .map(|(i, &x)| i.unit.to_si(x).unwrap())
        .collect()
}

fn solve(model: &Model, displayed: &[f64]) -> Result<f64, Error> {
    Ok(model
        .evaluate(&quantities(model, displayed), &constants())?
        .si)
}

#[test]
fn openstax_examples_match_the_printed_precision() {
    // m68824: Co/Fe example fs-idm240817536 (printed Q = 0.077),
    // zinc concentration cell fs-idp211103648. Equation fs-idm642366960.
    for (e0, q, expected, half_digit) in [
        (-0.17, 0.077, -0.14, 0.005),
        (0.0, 0.10 / 0.50, 0.021, 0.0005),
    ] {
        let e = solve(&NERNST_CELL, &[e0, 298.0, 2.0, q]).unwrap();
        assert!((e - expected).abs() <= half_digit, "{e} vs {expected}");
    }
}

#[test]
fn equilibrium_and_ratio_laws() {
    assert_eq!(solve(&NERNST_CELL, &[0.75, 298.0, 2.0, 1.0]), Ok(0.75));
    let membrane =
        |z, outside, inside| solve(&NERNST_MEMBRANE, &[298.0, z, outside, inside]).unwrap();
    assert_eq!(membrane(1.0, 0.02, 0.02), 0.0);
    let e = membrane(1.0, 0.02, 0.1);
    assert!(e < 0.0);
    assert!((e + membrane(1.0, 0.1, 0.02)).abs() < 1e-12);
    assert!((e - membrane(1.0, 0.04, 0.2)).abs() < 1e-12);
    assert_eq!(e, -membrane(-1.0, 0.02, 0.1));
}

#[test]
fn nonphysical_inputs_fail_even_if_the_ratio_would_be_positive() {
    for invalid in [0.0, -0.1] {
        assert_eq!(
            solve(&NERNST_CELL, &[0.0, 298.0, 2.0, invalid]),
            Err(Error::Domain)
        );
        for (out, inside) in [(invalid, 0.1), (0.1, invalid), (invalid, invalid)] {
            assert_eq!(
                solve(&NERNST_MEMBRANE, &[298.0, 1.0, out, inside]),
                Err(Error::Domain)
            );
        }
    }
    assert_eq!(
        solve(&NERNST_MEMBRANE, &[298.0, 0.0, 0.2, 0.1]),
        Err(Error::Domain)
    );
}

#[test]
fn inference_rejects_missing_faraday_factor() {
    for model in MODELS {
        assert_eq!(model.check_units(), Ok(VOLTAGE));
    }
    use Expr::{Binary, Constant, Input};
    use atlas_model::Binary::{Div, Mul};
    let wrong = Model {
        expr: &Binary(
            Div,
            &Binary(Mul, &Constant(R_NAME, GAS_CONSTANT), &Input(1)),
            &Input(2),
        ),
        ..NERNST_CELL
    };
    assert!(matches!(
        wrong.check_units(),
        Err(Error::Dimension(VOLTAGE, _))
    ));
}

#[test]
fn conversions_and_transcendentals_check_dimensions() {
    for (unit, displayed, si) in [(Unit::Molar, 0.1, 100.0), (Unit::Kelvin, 298.15, 298.15)] {
        let q = unit.to_si(displayed).unwrap();
        assert!((q.si - si).abs() < 1e-12);
        for op in [Unary::Ln, Unary::Exp] {
            assert!(matches!(op.apply(q), Err(Error::Dimension(NUMBER, _))));
        }
    }
    assert_eq!(
        Unary::Ln.apply(Unit::One.to_si(0.0).unwrap()),
        Err(Error::Domain)
    );
}
