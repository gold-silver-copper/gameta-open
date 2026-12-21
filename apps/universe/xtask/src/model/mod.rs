//! Source-keyed equations, evaluated in SI. The pack supplies all constants and prose.

mod definitions;
mod quantity;

pub use definitions::{MODELS, NERNST_CELL, NERNST_MEMBRANE};
pub use quantity::*;

use std::collections::BTreeMap;

pub type Constants = BTreeMap<String, Quantity>;
pub const R_NAME: &str = "molar gas constant";
pub const F_NAME: &str = "Faraday constant";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    Dimension(Dimension, Dimension),
    DimensionOverflow,
    NonFinite,
    Domain,
    InputCount,
    InputIndex(usize),
    MissingConstant(&'static str),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{self:?}")
    }
}

impl std::error::Error for Error {}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Domain {
    Any,
    Positive,
    PositiveInteger,
    NonzeroInteger,
}

#[derive(Clone, Copy, Debug)]
pub struct Input {
    pub symbol: &'static str,
    pub unit: Unit,
    /// In display units.
    pub default: f64,
    pub domain: Domain,
}

impl Input {
    pub fn quantity(&self, displayed: f64) -> Result<Quantity, Error> {
        self.check(self.unit.to_si(displayed)?)
    }

    fn check(&self, value: Quantity) -> Result<Quantity, Error> {
        let value = value.require(self.unit.dimension())?;
        let x = value.si;
        if match self.domain {
            Domain::Any => false,
            Domain::Positive => x <= 0.0,
            Domain::PositiveInteger => x <= 0.0 || x.fract() != 0.0,
            Domain::NonzeroInteger => x == 0.0 || x.fract() != 0.0,
        } {
            return Err(Error::Domain);
        }
        Ok(value)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Output {
    pub symbol: &'static str,
    pub unit: Unit,
}

#[derive(Clone, Copy, Debug)]
pub struct SourceEquation {
    pub passage_key: &'static str,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Expr {
    Input(usize),
    Constant(&'static str, Dimension),
    Unary(Unary, &'static Expr),
    Binary(Binary, &'static Expr, &'static Expr),
}

#[derive(Clone, Copy, Debug)]
pub struct Model {
    pub key: &'static str,
    pub source: SourceEquation,
    pub inputs: &'static [Input],
    pub output: Output,
    pub expr: &'static Expr,
}

pub fn model(key: &str) -> Option<&'static Model> {
    MODELS.iter().find(|model| model.key == key)
}

impl Model {
    fn input(&self, index: usize) -> Result<&Input, Error> {
        self.inputs.get(index).ok_or(Error::InputIndex(index))
    }

    pub fn defaults(&self) -> Result<Vec<Quantity>, Error> {
        self.inputs.iter().map(|i| i.quantity(i.default)).collect()
    }

    pub fn check_units(&self) -> Result<Dimension, Error> {
        let dimension = self.infer(self.expr)?;
        Quantity::new(0.0, dimension)?.require(self.output.unit.dimension())?;
        Ok(dimension)
    }

    fn infer(&self, expr: &Expr) -> Result<Dimension, Error> {
        match *expr {
            Expr::Input(i) => Ok(self.input(i)?.unit.dimension()),
            Expr::Constant(_, dimension) => Ok(dimension),
            Expr::Unary(op, arg) => op.dimension(self.infer(arg)?),
            Expr::Binary(op, l, r) => op.dimension(self.infer(l)?, self.infer(r)?),
        }
    }

    /// Inputs follow `inputs` order. Evaluation enforces physical domains.
    pub fn evaluate(&self, values: &[Quantity], constants: &Constants) -> Result<Quantity, Error> {
        if self.inputs.len() != values.len() {
            return Err(Error::InputCount);
        }
        for (input, &value) in self.inputs.iter().zip(values) {
            input.check(value)?;
        }
        self.eval(self.expr, values, constants)?
            .require(self.output.unit.dimension())
    }

    fn eval(
        &self,
        expr: &Expr,
        values: &[Quantity],
        constants: &Constants,
    ) -> Result<Quantity, Error> {
        match *expr {
            Expr::Input(i) => values.get(i).copied().ok_or(Error::InputIndex(i)),
            Expr::Constant(name, dimension) => constants
                .get(name)
                .copied()
                .ok_or(Error::MissingConstant(name))?
                .require(dimension),
            Expr::Unary(op, arg) => op.apply(self.eval(arg, values, constants)?),
            Expr::Binary(op, l, r) => op.apply(
                self.eval(l, values, constants)?,
                self.eval(r, values, constants)?,
            ),
        }
    }
}
