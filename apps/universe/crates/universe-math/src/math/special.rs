//! Named special functions, each at the rung of mathematics where it is first needed and each
//! checked against the differential equation that defines it, symbolically: the derivatives by
//! the rules, the result brought to the normal form, which must be zero.
//!
//! - The Legendre polynomials by Rodrigues' formula, P_l(t) = 1/(2ˡ l!) dˡ/dtˡ (t² − 1)ˡ, and the
//!   m-th derivative of one, Q = dᵐP_l/dtᵐ (the polynomial in an associated Legendre function
//!   P_lᵐ(t) = (1 − t²)^(m/2) Q(t)): (1 − t²)Q″ − 2(m + 1)tQ′ + (l(l + 1) − m(m + 1))Q = 0.
//! - The solid spherical harmonics rˡY_lm, as polynomials in x, y and z: ∇²(rˡY_lm) = 0.
//! - The associated Laguerre polynomials L_kᵅ(x) = Σᵢ (−1)ⁱ C(k + α, k − i) xⁱ/i!:
//!   xy″ + (α + 1 − x)y′ + ky = 0.
//! - Hydrogen's orbitals in Bohr radii and hartrees, ψ = e^(−r/n) L_(n−l−1)^(2l+1)(2r/n) rˡY_lm:
//!   −½∇²ψ − ψ/r = −ψ/(2n²), with r = √(x² + y² + z²).

use crate::sym::{self, Book, Normal, Rat, Rewrite, S, Tree};

/// A named special function and the lens of mathematics it lives at.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Special {
    pub name: &'static str,
    pub rung: &'static str,
}

pub static SPECIAL: &[Special] = &[
    Special {
        name: "Legendre polynomial",
        rung: "sine",
    },
    Special {
        name: "associated Legendre function",
        rung: "sine",
    },
    Special {
        name: "solid spherical harmonic",
        rung: "sine",
    },
    Special {
        name: "associated Laguerre polynomial",
        rung: "growth",
    },
];

fn binom(n: i64, k: i64) -> i64 {
    if k < 0 || k > n {
        return 0;
    }
    (1..=k).fold(1i64, |acc, i| acc.saturating_mul(n - k + i) / i)
}

fn fact(n: i64) -> i64 {
    (1..=n).fold(1i64, |a, i| a.saturating_mul(i))
}

fn sum(terms: Vec<Tree>) -> Tree {
    let mut it = terms.into_iter();
    match it.next() {
        Some(first) => it.fold(first, Tree::plus),
        None => Tree::int(0),
    }
}

/// A polynomial with these coefficients (lowest power first) in `x`.
pub fn polynomial(c: &[Rat], x: &Tree) -> Tree {
    sum(c
        .iter()
        .enumerate()
        .filter(|(_, r)| r.n != 0)
        .map(|(i, r)| {
            let k = Tree::leaf(S::Num(*r));
            match i {
                0 => k,
                1 => Tree::times(k, x.clone()),
                _ => Tree::times(k, Tree::pow(x.clone(), Tree::int(i as i64))),
            }
        })
        .collect())
}

/// The associated Laguerre polynomial L_kᵅ(x).
pub fn laguerre(k: usize, alpha: usize, x: &Tree) -> Tree {
    let (k, a) = (k as i64, alpha as i64);
    let c: Vec<Rat> = (0..=k)
        .map(|i| {
            let sign = if i % 2 == 0 { 1 } else { -1 };
            Rat::new(sign * binom(k + a, k - i), fact(i)).unwrap_or(Rat::ZERO)
        })
        .collect();
    polynomial(&c, x)
}

/// The coefficients of Q = dᵐP_l/dtᵐ in t (symbol `t` of `book`), by Rodrigues' formula: the
/// derivatives by the rules, each step brought to the normal form.
pub fn legendre_q(l: usize, m: usize, t: u16, rules: &[Rewrite]) -> Option<Vec<Rat>> {
    let tv = Tree::leaf(S::Var(t));
    let mut f = Tree::pow(
        Tree::minus(Tree::pow(tv.clone(), Tree::int(2)), Tree::int(1)),
        Tree::int(l as i64),
    );
    for _ in 0..l + m {
        let d = sym::derivative(&f, t, rules)?;
        f = polynomial(&Normal::new().poly(&d)?.coefficients(t)?, &tv);
    }
    let scale = Rat::new(
        1,
        2i64.checked_pow(u32::try_from(l).ok()?)?
            .checked_mul(fact(l as i64))?,
    )?;
    let c = Normal::new().poly(&f)?.coefficients(t)?;
    c.into_iter().map(|r| r.times(scale)).collect()
}

/// The solid spherical harmonic rˡY_lm (real; m < 0 the sine's, unnormalised) in x, y, z,
/// from Q = dᵐP_l/dtᵐ (`q`, see [`legendre_q`]): r^(l−m) Q(z/r) times the real or imaginary
/// part of (x + iy)^|m|.
pub fn harmonic(l: usize, m: i64, xyz: &[Tree; 3], q: &[Rat]) -> Tree {
    let [x, y, z] = xyz;
    let mm = m.unsigned_abs() as i64;
    let s = sum(xyz
        .iter()
        .map(|a| Tree::pow(a.clone(), Tree::int(2)))
        .collect());
    // r^(l−m) Q(z/r) = Σ q_j z^j (x² + y² + z²)^((l − m − j)/2).
    let top = l as i64 - mm;
    let radial = sum(q
        .iter()
        .enumerate()
        .filter(|(j, r)| r.n != 0 && (top - *j as i64) % 2 == 0 && top >= *j as i64)
        .map(|(j, r)| {
            let k = (top - j as i64) / 2;
            Tree::times(
                Tree::leaf(S::Num(*r)),
                Tree::times(
                    Tree::pow(z.clone(), Tree::int(j as i64)),
                    Tree::pow(s.clone(), Tree::int(k)),
                ),
            )
        })
        .collect());
    // (x + iy)^|m|: the real part for m ≥ 0, the imaginary part for m < 0.
    let turn = sum((0..=mm)
        .filter(|j| if m >= 0 { j % 2 == 0 } else { j % 2 == 1 })
        .map(|j| {
            let sign = if (j / 2) % 2 == 0 { 1 } else { -1 };
            Tree::times(
                Tree::int(sign * binom(mm, j)),
                Tree::times(
                    Tree::pow(x.clone(), Tree::int(mm - j)),
                    Tree::pow(y.clone(), Tree::int(j)),
                ),
            )
        })
        .collect());
    Tree::times(radial, turn)
}

/// r = √(x² + y² + z²).
pub fn radius(xyz: &[Tree; 3]) -> Tree {
    Tree::sqrt(sum(xyz
        .iter()
        .map(|a| Tree::pow(a.clone(), Tree::int(2)))
        .collect()))
}

/// Hydrogen's orbital ψ_nlm in Bohr radii (unnormalised), 1 ≤ n, l < n, |m| ≤ l.
pub fn hydrogen(n: usize, l: usize, m: i64, xyz: &[Tree; 3], q: &[Rat]) -> Tree {
    let r = radius(xyz);
    let fall = Tree::un(
        S::Exp,
        Tree::times(
            Tree::leaf(S::Num(Rat::new(-1, n as i64).unwrap_or(Rat::ZERO))),
            r.clone(),
        ),
    );
    let two_r = Tree::times(
        Tree::leaf(S::Num(Rat::new(2, n as i64).unwrap_or(Rat::ZERO))),
        r,
    );
    let lag = laguerre(n - l - 1, 2 * l + 1, &two_r);
    Tree::times(fall, Tree::times(lag, harmonic(l, m, xyz, q))).tidy()
}

/// ∇²f in x, y, z by the rules (none if a derivative is left undone).
pub fn laplacian(f: &Tree, xyz: [u16; 3], rules: &[Rewrite]) -> Option<Tree> {
    let mut terms = Vec::new();
    for v in xyz {
        let d = sym::derivative(f, v, rules)?;
        terms.push(sym::derivative(&d, v, rules)?);
    }
    Some(sum(terms))
}

/// The checks of hydrogen's orbital ψ_nlm: each special function against its equation, then
/// Hψ = Eψ, each symbolically (Some(true) proved, Some(false) refuted, None out of reach).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Checked {
    pub laguerre: Option<bool>,
    pub legendre: Option<bool>,
    pub harmonic: Option<bool>,
    pub schrodinger: Option<bool>,
}

/// A book with x, y, z (and t, ρ for the one-variable checks), their places.
pub fn book() -> (Book, [u16; 3], u16, u16) {
    let mut b = Book::new();
    let one = crate::units::Dim::ONE;
    let mut at = |name: &str, v: f64| match b.var(name, one, v).op {
        S::Var(i) => i,
        _ => 0,
    };
    let (x, y, z) = (at("x", 0.7), at("y", -0.4), at("z", 0.5));
    let (t, rho) = (at("t", 0.3), at("ρ", 1.2));
    (b, [x, y, z], t, rho)
}

/// Every check of ψ_nlm.
pub fn check(n: usize, l: usize, m: i64, rules: &[Rewrite]) -> Checked {
    let (_, xyz, t, rho) = book();
    let mm = m.unsigned_abs() as usize;
    let var = |v: u16| Tree::leaf(S::Var(v));
    let xyz_t = [var(xyz[0]), var(xyz[1]), var(xyz[2])];
    let zero = |e: Option<Tree>, normal: &Normal| e.and_then(|e| normal.is_zero(&e));
    // Laguerre: xy″ + (α + 1 − x)y′ + ky = 0, in ρ.
    let (k, a) = (n - l - 1, 2 * l + 1);
    let y = laguerre(k, a, &var(rho));
    let laguerre_ok = (|| {
        let d1 = sym::derivative(&y, rho, rules)?;
        let d2 = sym::derivative(&d1, rho, rules)?;
        Some(Tree::plus(
            Tree::plus(
                Tree::times(var(rho), d2),
                Tree::times(Tree::minus(Tree::int(a as i64 + 1), var(rho)), d1),
            ),
            Tree::times(Tree::int(k as i64), y.clone()),
        ))
    })();
    let laguerre = zero(laguerre_ok, &Normal::new());
    // Legendre: (1 − t²)Q″ − 2(m + 1)tQ′ + (l(l + 1) − m(m + 1))Q = 0.
    let q = legendre_q(l, mm, t, rules);
    let legendre = q.as_ref().and_then(|q| {
        let f = polynomial(q, &var(t));
        let d1 = sym::derivative(&f, t, rules)?;
        let d2 = sym::derivative(&d1, t, rules)?;
        let e = Tree::plus(
            Tree::plus(
                Tree::times(
                    Tree::minus(Tree::int(1), Tree::pow(var(t), Tree::int(2))),
                    d2,
                ),
                Tree::times(Tree::int(-2 * (mm as i64 + 1)), Tree::times(var(t), d1)),
            ),
            Tree::times(Tree::int((l * (l + 1)) as i64 - (mm * (mm + 1)) as i64), f),
        );
        Normal::new().is_zero(&e)
    });
    let Some(q) = q else {
        return Checked {
            laguerre,
            legendre,
            harmonic: None,
            schrodinger: None,
        };
    };
    // ∇²(rˡY_lm) = 0.
    let h = harmonic(l, m, &xyz_t, &q);
    let harmonic_ok = zero(laplacian(&h, xyz, rules), &Normal::new());
    // −½∇²ψ − ψ/r + ψ/(2n²) = 0, r = √(x² + y² + z²).
    let psi = hydrogen(n, l, m, &xyz_t, &q);
    let r = radius(&xyz_t);
    let s = sum(xyz_t
        .iter()
        .map(|a| Tree::pow(a.clone(), Tree::int(2)))
        .collect());
    let schrodinger = Normal::root(&s).and_then(|normal| {
        let lap = laplacian(&psi, xyz, rules)?;
        let e = Tree::plus(
            Tree::plus(
                Tree::times(Tree::frac(-1, 2), lap),
                Tree::negate(Tree::over(psi.clone(), r)),
            ),
            Tree::times(Tree::frac(1, 2 * (n * n) as i64), psi.clone()),
        );
        normal.is_zero(&e)
    });
    Checked {
        laguerre,
        legendre,
        harmonic: harmonic_ok,
        schrodinger,
    }
}

/// −½∇²ψ/ψ − 1/r at a point, the Laplacian by central differences of the tree: the energy
/// ψ has there, in hartrees.
pub fn local_energy(psi: &Tree, xyz: [u16; 3], book: &Book, p: [f64; 3]) -> f64 {
    let mut vals = book.values();
    let mut at = |q: [f64; 3]| {
        for (v, c) in xyz.iter().zip(q) {
            if let Some(s) = vals.get_mut(usize::from(*v)) {
                *s = c;
            }
        }
        psi.eval(&vals)
    };
    let h = 1e-3;
    let mid = at(p);
    let mut lap = 0.;
    for i in 0..3 {
        let mut a = p;
        let mut b = p;
        if let (Some(x), Some(y)) = (a.get_mut(i), b.get_mut(i)) {
            *x += h;
            *y -= h;
        }
        lap += (at(a) - 2. * mid + at(b)) / (h * h);
    }
    let r = (p[0] * p[0] + p[1] * p[1] + p[2] * p[2]).sqrt();
    -0.5 * lap / mid - 1. / r
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sym::compile;

    #[test]
    fn each_special_function_lives_at_a_lens_of_mathematics() {
        for s in SPECIAL {
            assert!(
                super::super::lenses().any(|l| l.key == s.rung),
                "{}",
                s.name
            );
        }
    }

    #[test]
    fn hydrogen_s_orbitals_satisfy_their_equations_by_the_rules_and_at_points() {
        let rules = compile(super::super::rules::all()).unwrap();
        let (b, xyz, t, _) = book();
        let xyz_t = xyz.map(|v| Tree::leaf(S::Var(v)));
        for (n, l, m) in [
            (1, 0, 0),
            (2, 0, 0),
            (2, 1, 0),
            (2, 1, 1),
            (3, 1, -1),
            (3, 2, 0),
            (3, 2, 2),
        ] {
            let c = check(n, l, m, &rules);
            assert_eq!(c.laguerre, Some(true), "{n}{l}{m} {c:?}");
            assert_eq!(c.legendre, Some(true), "{n}{l}{m} {c:?}");
            assert_eq!(c.harmonic, Some(true), "{n}{l}{m} {c:?}");
            eprintln!("{n}{l}{m}: {c:?}");
            // At points: the energy −1/(2n²) hartree wherever ψ is not 0.
            let q = legendre_q(l, m.unsigned_abs() as usize, t, &rules).unwrap();
            let psi = hydrogen(n, l, m, &xyz_t, &q);
            for p in [[0.7, -0.4, 0.5], [1.3, 0.9, -2.1], [-0.2, 2.4, 1.1]] {
                let e = local_energy(&psi, xyz, &b, p);
                assert!(
                    (e + 0.5 / (n * n) as f64).abs() < 1e-3,
                    "{n}{l}{m} at {p:?}: {e}"
                );
            }
        }
        // A wrong energy is refuted: 1s against −1/8.
        let q = legendre_q(0, 0, t, &rules).unwrap();
        let psi = hydrogen(1, 0, 0, &xyz_t, &q);
        let s = sym::Tree::plus(
            Tree::pow(xyz_t[0].clone(), Tree::int(2)),
            Tree::plus(
                Tree::pow(xyz_t[1].clone(), Tree::int(2)),
                Tree::pow(xyz_t[2].clone(), Tree::int(2)),
            ),
        );
        let lap = laplacian(&psi, xyz, &rules).unwrap();
        let wrong = Tree::plus(
            Tree::plus(
                Tree::times(Tree::frac(-1, 2), lap),
                Tree::negate(Tree::over(psi.clone(), radius(&xyz_t))),
            ),
            Tree::times(Tree::frac(1, 8), psi),
        );
        assert_eq!(Normal::root(&s).unwrap().is_zero(&wrong), Some(false));
    }
}
