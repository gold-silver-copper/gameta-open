use crate::model::{
    Binary::{Div, Mul, Sub},
    Domain,
    Expr::{self, Binary, Constant, Input as Var, Unary},
    F_NAME, FARADAY_CONSTANT, GAS_CONSTANT, Input, Model, Output, R_NAME, SourceEquation,
    Unary::Ln,
    Unit,
};

const R: Expr = Constant(R_NAME, GAS_CONSTANT);
const F: Expr = Constant(F_NAME, FARADAY_CONSTANT);
const T: Input = Input {
    symbol: "T",
    unit: Unit::Kelvin,
    default: 298.15,
    domain: Domain::Positive,
};
const C: Input = Input {
    symbol: "[ion outside cell]",
    unit: Unit::Molar,
    default: 0.005,
    domain: Domain::Positive,
};
const E: Output = Output {
    symbol: "E",
    unit: Unit::Volt,
};

pub static NERNST_CELL: Model = Model {
    key: "nernst-cell",
    source: SourceEquation {
        passage_key: "openstax:chemistry-2e:m68824#fs-idm251393488",
    },
    inputs: &[
        Input {
            symbol: "E_cell°",
            unit: Unit::Volt,
            default: 0.0,
            domain: Domain::Any,
        },
        T,
        Input {
            symbol: "n",
            unit: Unit::One,
            default: 2.0,
            domain: Domain::PositiveInteger,
        },
        Input {
            symbol: "Q",
            unit: Unit::One,
            default: 0.1,
            domain: Domain::Positive,
        },
    ],
    output: Output {
        symbol: "E_cell",
        ..E
    },
    expr: &Binary(
        Sub,
        &Var(0),
        &Binary(Mul, &CELL_FACTOR, &Unary(Ln, &Var(3))),
    ),
};

const CELL_FACTOR: Expr = Binary(Div, &Binary(Mul, &R, &Var(1)), &Binary(Mul, &Var(2), &F));
const MEMBRANE_FACTOR: Expr = Binary(Div, &Binary(Mul, &R, &Var(0)), &Binary(Mul, &Var(1), &F));

pub static NERNST_MEMBRANE: Model = Model {
    key: "nernst-membrane",
    source: SourceEquation {
        // English Wikipedia, Nernst equation, revision 1386174514.
        passage_key: "enwiki:Nernst_equation#Applications_in_biology",
    },
    inputs: &[
        T,
        Input {
            symbol: "z",
            unit: Unit::One,
            default: 1.0,
            domain: Domain::NonzeroInteger,
        },
        C,
        Input {
            symbol: "[ion inside cell]",
            default: 0.140,
            ..C
        },
    ],
    output: E,
    expr: &Binary(
        Mul,
        &MEMBRANE_FACTOR,
        &Unary(Ln, &Binary(Div, &Var(2), &Var(3))),
    ),
};

pub static MODELS: [Model; 2] = [NERNST_CELL, NERNST_MEMBRANE];
