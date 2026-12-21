use crate::model::Error;

/// Exponents in SI base order: kg, m, s, A, K, mol, cd.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Dimension(pub [i8; 7]);

pub const NUMBER: Dimension = Dimension([0; 7]);
pub const VOLTAGE: Dimension = Dimension([1, 2, -3, -1, 0, 0, 0]);
pub const TEMPERATURE: Dimension = Dimension([0, 0, 0, 0, 1, 0, 0]);
pub const CONCENTRATION: Dimension = Dimension([0, -3, 0, 0, 0, 1, 0]);
pub const GAS_CONSTANT: Dimension = Dimension([1, 2, -2, 0, -1, -1, 0]);
pub const FARADAY_CONSTANT: Dimension = Dimension([0, 0, 1, 1, 0, -1, 0]);

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Quantity {
    pub si: f64,
    pub dimension: Dimension,
}

impl Quantity {
    pub fn new(si: f64, dimension: Dimension) -> Result<Self, Error> {
        if !si.is_finite() {
            return Err(Error::NonFinite);
        }
        Ok(Self { si, dimension })
    }

    pub(crate) fn require(self, dimension: Dimension) -> Result<Self, Error> {
        if self.dimension != dimension {
            return Err(Error::Dimension(dimension, self.dimension));
        }
        Self::new(self.si, dimension)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unit {
    One,
    Volt,
    Kelvin,
    Molar,
}

impl Unit {
    pub const fn dimension(self) -> Dimension {
        match self {
            Self::One => NUMBER,
            Self::Volt => VOLTAGE,
            Self::Kelvin => TEMPERATURE,
            Self::Molar => CONCENTRATION,
        }
    }

    /// The display unit's size in SI.
    const fn scale(self) -> f64 {
        match self {
            Self::Molar => 1000.0,
            Self::One | Self::Volt | Self::Kelvin => 1.0,
        }
    }

    pub fn to_si(self, value: f64) -> Result<Quantity, Error> {
        Quantity::new(value * self.scale(), self.dimension())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unary {
    Ln,
    Exp,
}

impl Unary {
    pub fn dimension(self, arg: Dimension) -> Result<Dimension, Error> {
        if arg != NUMBER {
            return Err(Error::Dimension(NUMBER, arg));
        }
        Ok(NUMBER)
    }

    pub fn apply(self, arg: Quantity) -> Result<Quantity, Error> {
        let arg = arg.require(NUMBER)?.si;
        if self != Self::Exp && arg <= 0.0 {
            return Err(Error::Domain);
        }
        Quantity::new(
            match self {
                Self::Ln => arg.ln(),
                Self::Exp => arg.exp(),
            },
            NUMBER,
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Binary {
    Add,
    Sub,
    Mul,
    Div,
}

impl Binary {
    pub fn dimension(self, left: Dimension, right: Dimension) -> Result<Dimension, Error> {
        if matches!(self, Self::Add | Self::Sub) {
            return if left == right {
                Ok(left)
            } else {
                Err(Error::Dimension(left, right))
            };
        }
        let mut result = left;
        for (l, r) in result.0.iter_mut().zip(right.0) {
            *l = match self {
                Self::Mul => l.checked_add(r),
                _ => l.checked_sub(r),
            }
            .ok_or(Error::DimensionOverflow)?;
        }
        Ok(result)
    }

    pub fn apply(self, left: Quantity, right: Quantity) -> Result<Quantity, Error> {
        let dimension = self.dimension(left.dimension, right.dimension)?;
        let l = left.require(left.dimension)?.si;
        let r = right.require(right.dimension)?.si;
        let value = match self {
            Self::Add => l + r,
            Self::Sub => l - r,
            Self::Mul => l * r,
            Self::Div if r == 0.0 => return Err(Error::Domain),
            Self::Div => l / r,
        };
        Quantity::new(value, dimension)
    }
}
