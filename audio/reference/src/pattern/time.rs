//! Exact musical time: a rational number of bars. Arithmetic is checked: a
//! result past what the type holds is refused, never turned into another
//! time. A constant's denominator is checked by the compiler.

use std::cmp::Ordering;
use std::fmt;

/// Why something could not be written or lowered, in words.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Refused(pub String);

impl fmt::Display for Refused {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Refused {}

/// Refused, in words.
pub fn refuse<T>(why: impl Into<String>) -> Result<T, Refused> {
    Err(Refused(why.into()))
}

/// `n / d` bars, reduced, `d > 0`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Q {
    n: i64,
    d: i64,
}

const fn gcd(a: i128, b: i128) -> i128 {
    let (mut a, mut b) = (if a < 0 { -a } else { a }, if b < 0 { -b } else { b });
    while b != 0 {
        let t = a % b;
        a = b;
        b = t;
    }
    if a == 0 { 1 } else { a }
}

/// `n / d` reduced, or none where it does not fit (`d` is positive).
const fn reduce(n: i128, d: i128) -> Option<Q> {
    let g = gcd(n, d);
    let (n, d) = (n / g, d / g);
    if n < i64::MIN as i128 || n > i64::MAX as i128 || d > i64::MAX as i128 || d <= 0 {
        return None;
    }
    Some(Q {
        n: n as i64,
        d: d as i64,
    })
}

impl Q {
    pub const ZERO: Q = Q { n: 0, d: 1 };
    pub const BAR: Q = Q { n: 1, d: 1 };

    /// `n` whole bars.
    pub const fn bars(n: i64) -> Q {
        Q { n, d: 1 }
    }

    /// `n` sixteenths of a bar of four beats.
    pub const fn sixteenths(n: i64) -> Q {
        match reduce(n as i128, 16) {
            Some(q) => q,
            None => Q::ZERO,
        }
    }

    /// `N / D` bars; a denominator that is not positive does not compile.
    pub const fn ratio<const N: i64, const D: i64>() -> Q {
        const { assert!(D > 0, "a time's denominator is positive") };
        match reduce(N as i128, D as i128) {
            Some(q) => q,
            None => Q::ZERO,
        }
    }

    pub fn num(self) -> i64 {
        self.n
    }

    pub fn den(self) -> i64 {
        self.d
    }

    /// The bar this time is in.
    pub fn floor(self) -> i64 {
        self.n.div_euclid(self.d)
    }

    pub fn to_f64(self) -> f64 {
        self.n as f64 / self.d as f64
    }

    fn of(n: i128, d: i128, what: &str) -> Result<Q, Refused> {
        if d == 0 {
            return refuse(format!("{what}: a division by nothing"));
        }
        let (n, d) = if d < 0 { (-n, -d) } else { (n, d) };
        reduce(n, d).ok_or_else(|| Refused(format!("{what}: past what a time holds")))
    }

    pub fn plus(self, o: Q) -> Result<Q, Refused> {
        let (a, b, c, d) = (self.n as i128, self.d as i128, o.n as i128, o.d as i128);
        Q::of(a * d + c * b, b * d, "a sum of times")
    }

    pub fn minus(self, o: Q) -> Result<Q, Refused> {
        let (a, b, c, d) = (self.n as i128, self.d as i128, o.n as i128, o.d as i128);
        Q::of(a * d - c * b, b * d, "a difference of times")
    }

    pub fn scale(self, o: Q) -> Result<Q, Refused> {
        Q::of(
            self.n as i128 * o.n as i128,
            self.d as i128 * o.d as i128,
            "a product of times",
        )
    }

    /// This time over `o`; refused for `o` zero.
    pub fn over(self, o: Q) -> Result<Q, Refused> {
        Q::of(
            self.n as i128 * o.d as i128,
            self.d as i128 * o.n as i128,
            "a quotient of times",
        )
    }

    /// `k` times this time.
    pub fn times(self, k: i64) -> Result<Q, Refused> {
        self.scale(Q::bars(k))
    }
}

impl Ord for Q {
    fn cmp(&self, o: &Q) -> Ordering {
        (self.n as i128 * o.d as i128).cmp(&(o.n as i128 * self.d as i128))
    }
}

impl PartialOrd for Q {
    fn partial_cmp(&self, o: &Q) -> Option<Ordering> {
        Some(self.cmp(o))
    }
}

/// A stretch of time `from..to`, never empty or reversed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Span {
    from: Q,
    to: Q,
}

impl Span {
    /// Refused where it is empty or reversed.
    pub fn new(from: Q, to: Q) -> Result<Span, Refused> {
        if from < to {
            Ok(Span { from, to })
        } else {
            refuse(format!("an empty or reversed span {from:?}..{to:?}"))
        }
    }

    pub fn from(self) -> Q {
        self.from
    }

    pub fn to(self) -> Q {
        self.to
    }

    pub fn len(self) -> Result<Q, Refused> {
        self.to.minus(self.from)
    }

    /// Where two spans overlap; none where they only touch.
    pub fn sect(self, o: Span) -> Option<Span> {
        let (from, to) = (self.from.max(o.from), self.to.min(o.to));
        (from < to).then_some(Span { from, to })
    }

    pub fn holds(self, t: Q) -> bool {
        self.from <= t && t < self.to
    }
}
