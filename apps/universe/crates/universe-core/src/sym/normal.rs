//! A canonical form for sums of products of powers and exponentials, so that "this is zero"
//! is decided exactly: every tree the rules leave (with no derivative undone) is expanded into
//! terms, each an exact fraction times symbols to whole powers times one exponential; terms
//! that are the same product are added. What is not a sum, product, whole power or exponential
//! (a sine, a logarithm, a square root …) is kept whole as one factor, its inside put in this
//! form first, so two of them that are equal read the same.
//!
//! A square root of a sum, ρ = √s, is a factor known by s: deciding zero, its powers are kept
//! to ρ⁰ and ρ¹ (ρ² is s) once the whole is cleared of ρ in its denominators by multiplying it
//! by a power of ρ (zero stays zero).

use super::tree::{Rat, S, Tree};
use std::collections::BTreeMap;

/// Powers are kept in twelfths, so a square root, a cube root and a fourth root of a product
/// of symbols are powers too.
const UNIT: i64 = 12;

/// A product: each factor's key and its power (in twelfths), and the exponential's exponent
/// (its terms by product key, each with its fraction).
#[derive(Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct Mono {
    pub pow: BTreeMap<String, i64>,
    pub exp: BTreeMap<String, (i64, i64)>,
}

/// A sum of products, each with its fraction.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Poly(pub BTreeMap<Mono, (i64, i64)>);

fn rat((n, d): (i64, i64)) -> Rat {
    Rat::new(n, d).unwrap_or(Rat::ZERO)
}

fn pair(r: Rat) -> (i64, i64) {
    (r.n, r.d)
}

impl Poly {
    fn constant(r: Rat) -> Poly {
        let mut p = Poly::default();
        if r.n != 0 {
            p.0.insert(Mono::default(), pair(r));
        }
        p
    }
    fn factor(key: String, power: i64) -> Poly {
        let mut m = Mono::default();
        m.pow.insert(key, power.saturating_mul(UNIT));
        let mut p = Poly::default();
        p.0.insert(m, (1, 1));
        p
    }
    pub fn is_zero(&self) -> bool {
        self.0.is_empty()
    }
    fn add(&self, o: &Poly) -> Option<Poly> {
        let mut out = self.0.clone();
        for (m, c) in &o.0 {
            let now = out.get(m).map_or(Rat::ZERO, |c| rat(*c)).plus(rat(*c))?;
            if now.n == 0 {
                out.remove(m);
            } else {
                out.insert(m.clone(), pair(now));
            }
        }
        Some(Poly(out))
    }
    fn mul(&self, o: &Poly) -> Option<Poly> {
        let mut out = Poly::default();
        for (a, ca) in &self.0 {
            for (b, cb) in &o.0 {
                let mut m = a.clone();
                for (k, e) in &b.pow {
                    let v = m.pow.get(k).copied().unwrap_or(0).checked_add(*e)?;
                    if v == 0 {
                        m.pow.remove(k);
                    } else {
                        m.pow.insert(k.clone(), v);
                    }
                }
                for (k, c) in &b.exp {
                    let v = m.exp.get(k).map_or(Rat::ZERO, |c| rat(*c)).plus(rat(*c))?;
                    if v.n == 0 {
                        m.exp.remove(k);
                    } else {
                        m.exp.insert(k.clone(), pair(v));
                    }
                }
                let c = rat(*ca).times(rat(*cb))?;
                let mut term = Poly::default();
                term.0.insert(m, pair(c));
                out = out.add(&term)?;
            }
        }
        Some(out)
    }
    /// The one product it is, with its fraction (none for a sum).
    fn single(&self) -> Option<(&Mono, Rat)> {
        match self.0.iter().next() {
            Some((m, c)) if self.0.len() == 1 => Some((m, rat(*c))),
            _ => None,
        }
    }
    fn powi(&self, n: i64) -> Option<Poly> {
        if n >= 0 {
            let mut out = Poly::constant(Rat::ONE);
            for _ in 0..n.min(24) {
                out = out.mul(self)?;
            }
            return (n <= 24).then_some(out);
        }
        // A negative power: only of one product.
        let (m, c) = self.single()?;
        let inv = Rat::new(c.d, c.n)?.powi(-n)?;
        let mut mono = Mono::default();
        for (k, e) in &m.pow {
            mono.pow.insert(k.clone(), e.checked_mul(n)?);
        }
        for (k, e) in &m.exp {
            mono.exp
                .insert(k.clone(), pair(rat(*e).times(Rat::int(n))?));
        }
        let mut out = Poly::default();
        out.0.insert(mono, pair(inv));
        Some(out)
    }
    /// Its coefficients as a polynomial in the one symbol `v`, lowest power first (none if it
    /// is not one).
    pub fn coefficients(&self, v: u16) -> Option<Vec<Rat>> {
        let key = format!("v{v}");
        let mut out: Vec<Rat> = Vec::new();
        for (m, c) in &self.0 {
            if !m.exp.is_empty() || m.pow.keys().any(|k| *k != key) {
                return None;
            }
            let tw = m.pow.get(&key).copied().unwrap_or(0);
            if tw % UNIT != 0 {
                return None;
            }
            let e = usize::try_from(tw / UNIT).ok()?;
            if out.len() <= e {
                out.resize(e + 1, Rat::ZERO);
            }
            if let Some(slot) = out.get_mut(e) {
                *slot = rat(*c);
            }
        }
        Some(out)
    }
    /// One product to a fractional power, when every power stays a whole number of twelfths
    /// and its fraction has an exact root.
    fn powr(&self, e: Rat) -> Option<Poly> {
        let (m, c) = self.single()?;
        let c = c.pow(e)?;
        let mut mono = Mono::default();
        for (k, p) in &m.pow {
            let v = p.checked_mul(e.n)?;
            if v % e.d != 0 {
                return None;
            }
            mono.pow.insert(k.clone(), v / e.d);
        }
        for (k, x) in &m.exp {
            mono.exp.insert(k.clone(), pair(rat(*x).times(e)?));
        }
        let mut out = Poly::default();
        out.0.insert(mono, pair(c));
        Some(out)
    }
    /// A canonical text of it (the key of a factor made of it).
    pub fn key(&self) -> String {
        let mut s = String::new();
        for (m, (n, d)) in &self.0 {
            s.push_str(&format!("{n}/{d}"));
            for (k, e) in &m.pow {
                s.push_str(&format!("[{k}]^{e}"));
            }
            for (k, (n, d)) in &m.exp {
                s.push_str(&format!("e^({n}/{d}{k})"));
            }
            s.push(';');
        }
        s
    }
}

/// The normal form, with the square roots of sums it has met (each one's key and its inside).
#[derive(Clone, Debug, Default)]
pub struct Normal {
    roots: std::cell::RefCell<Vec<(String, Poly)>>,
}

impl Normal {
    pub fn new() -> Self {
        Self::default()
    }
    /// The same as [`Normal::new`]: every square root of a sum is known by what it is the root
    /// of (kept for the callers that name the one they mean).
    pub fn root(_: &Tree) -> Option<Normal> {
        Some(Normal::new())
    }
    /// `t` in the normal form (none where it has a derivative undone, or an overflow).
    pub fn poly(&self, t: &Tree) -> Option<Poly> {
        let kid = |i: usize| t.kids.get(i);
        match t.op {
            S::Num(r) => Some(Poly::constant(r)),
            S::Real(b) => Some(Poly::factor(format!("real{b}"), 1)),
            S::Var(v) => Some(Poly::factor(format!("v{v}"), 1)),
            S::Add => self.poly(kid(0)?)?.add(&self.poly(kid(1)?)?),
            S::Mul => self.poly(kid(0)?)?.mul(&self.poly(kid(1)?)?),
            S::Pow => {
                let base = self.poly(kid(0)?)?;
                let e = kid(1)?.num()?;
                if e.is_int() {
                    if let Some(p) = base.powi(e.n) {
                        return Some(p);
                    }
                    // A sum to a negative power: a factor of its own.
                    return Some(Poly::factor(format!("({})", base.key()), e.n));
                }
                // A product of symbols to a fractional power: their powers multiplied.
                if let Some(p) = base.powr(e) {
                    return Some(p);
                }
                // The square root of a sum: a factor of its own to a whole power, known by its
                // inside (so its square is that inside again).
                if e.d == 2 {
                    let key = format!("√({})", base.key());
                    let mut roots = self.roots.borrow_mut();
                    if !roots.iter().any(|(k, _)| *k == key) {
                        roots.push((key.clone(), base));
                    }
                    return Some(Poly::factor(key, e.n));
                }
                Some(Poly::factor(format!("({})^{}/{}", base.key(), e.n, e.d), 1))
            }
            S::Exp => {
                let inside = self.poly(kid(0)?)?;
                let mut m = Mono::default();
                for (mono, c) in &inside.0 {
                    let mut one = Poly::default();
                    one.0.insert(mono.clone(), (1, 1));
                    m.exp.insert(one.key(), *c);
                }
                let mut p = Poly::default();
                p.0.insert(m, (1, 1));
                Some(p)
            }
            S::Sin | S::Cos | S::Ln | S::Abs => Some(Poly::factor(
                format!("{}({})", t.op.word(), self.poly(kid(0)?)?.key()),
                1,
            )),
            S::D | S::Int => None,
        }
    }
    /// Whether `t` is zero: its normal form, cleared of each square root in its denominators
    /// (multiplied by a power of it; zero stays zero) and each root kept to its first power
    /// (its square is its inside), has no term.
    pub fn is_zero(&self, t: &Tree) -> Option<bool> {
        let mut p = self.poly(t)?;
        let roots = self.roots.borrow().clone();
        // Outer roots first: an inside may hold a root met before it.
        for (key, inside) in roots.iter().rev() {
            let low =
                p.0.keys()
                    .filter_map(|m| m.pow.get(key).copied())
                    .min()
                    .unwrap_or(0)
                    / UNIT;
            if low < 0 {
                p = p.mul(&Poly::factor(key.clone(), -low))?;
            }
            let mut out = Poly::default();
            for (m, c) in &p.0 {
                let k = m.pow.get(key).copied().unwrap_or(0) / UNIT;
                let mut rest = m.clone();
                rest.pow.remove(key);
                if k % 2 == 1 {
                    rest.pow.insert(key.clone(), UNIT);
                }
                let mut term = Poly::default();
                term.0.insert(rest, *c);
                out = out.add(&term.mul(&inside.powi(k / 2)?)?)?;
            }
            p = out;
        }
        Some(p.is_zero())
    }
}
