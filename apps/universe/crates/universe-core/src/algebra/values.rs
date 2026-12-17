//! Complex numbers, vectors and matrices as typed values of a form: each is a fixed set of
//! nodes of the form being built ([`N`]), and its size and its unit are in its type. A
//! vector of three is not added to a vector of two, a matrix of 2 by 3 does not act on a
//! vector of two, and a complex length is not added to a complex time: none compiles. Every
//! value is still made of the form's own nodes, so it runs, draws, prints and goes to the GPU
//! as any formula does.
//!
//! ```
//! use universe_core::algebra::{Build, Complex, Matrix, Vector};
//! use universe_core::units::Pure;
//! let b = Build::<Pure>::new();
//! let x = b.param::<Pure>(0, "x");
//! let v = Vector::new(&b, [x, b.number(2.)]);
//! let turn = Matrix::rotation(&b, b.number(0.5));
//! let w: Vector<'_, _, 2> = turn.apply(v);
//! let z = Complex::new(x, b.number(1.));
//! let _ = (w.dot(v), z * z);
//! ```
//!
//! A vector of three does not add to a vector of two:
//!
//! ```compile_fail
//! use universe_core::algebra::{Build, Vector};
//! use universe_core::units::Pure;
//! let b = Build::<Pure>::new();
//! let one = b.number(1.);
//! let _ = Vector::new(&b, [one, one, one]) + Vector::new(&b, [one, one]);
//! ```
//!
//! A 2 by 3 matrix does not act on a vector of two:
//!
//! ```compile_fail
//! use universe_core::algebra::{Build, Matrix, Vector};
//! use universe_core::units::Pure;
//! let b = Build::<Pure>::new();
//! let one = b.number(1.);
//! let m = Matrix::new(&b, [[one, one, one], [one, one, one]]);
//! let _ = m.apply(Vector::new(&b, [one, one]));
//! ```
//!
//! Matrices multiply only when the inner sizes agree:
//!
//! ```compile_fail
//! use universe_core::algebra::{Build, Matrix};
//! use universe_core::units::Pure;
//! let b = Build::<Pure>::new();
//! let one = b.number(1.);
//! let a = Matrix::new(&b, [[one, one, one], [one, one, one]]);
//! let _ = a * a;
//! ```

use super::typed::zero_in;
use super::{Build, Form, N, Pack};
use crate::units::{Dimension, One, Per, Root, Times, Unit};
use std::cell::RefCell;

/// A complex number re + i·im, both parts of dimension `D`.
pub struct Complex<'b, D> {
    pub re: N<'b, D>,
    pub im: N<'b, D>,
}

/// A vector of `K` components of dimension `D`, in the form it was made in.
pub struct Vector<'b, D, const K: usize> {
    pub xs: [N<'b, D>; K],
    form: &'b RefCell<Form>,
}

/// A matrix of `R` rows and `C` columns of dimension `D`, in the form it was made in.
pub struct Matrix<'b, D, const R: usize, const C: usize> {
    pub rows: [[N<'b, D>; C]; R],
    form: &'b RefCell<Form>,
}

// Copied as their nodes are, whatever the dimension.
impl<D> Clone for Complex<'_, D> {
    fn clone(&self) -> Self {
        *self
    }
}
impl<D> Copy for Complex<'_, D> {}
impl<D, const K: usize> Clone for Vector<'_, D, K> {
    fn clone(&self) -> Self {
        *self
    }
}
impl<D, const K: usize> Copy for Vector<'_, D, K> {}
impl<D, const R: usize, const C: usize> Clone for Matrix<'_, D, R, C> {
    fn clone(&self) -> Self {
        *self
    }
}
impl<D, const R: usize, const C: usize> Copy for Matrix<'_, D, R, C> {}

/// The dimension of a square: `D` times itself, whose root is `D` again.
pub trait Squares: Dimension + Times<Self, Out = Self::Sq> + Sized {
    type Sq: Dimension + Root<Out = Self>;
}
impl<D, S> Squares for D
where
    D: Dimension + Times<D, Out = S>,
    S: Dimension + Root<Out = D>,
{
    type Sq = S;
}

impl<'b, D: Dimension> Complex<'b, D> {
    pub fn new(re: N<'b, D>, im: N<'b, D>) -> Self {
        Self { re, im }
    }
    /// The number r·(cos θ + i·sin θ).
    pub fn polar<T: Unit>(b: &'b Build<T>, r: N<'b, D>, theta: N<'b, One>) -> Self
    where
        D: Times<One, Out = D>,
    {
        Self {
            re: r * b.cos(theta),
            im: r * b.sin(theta),
        }
    }
    /// re − i·im.
    pub fn conj(self) -> Self {
        Self {
            re: self.re,
            im: -self.im,
        }
    }
    /// re² + im².
    pub fn norm_sq(self) -> N<'b, D::Sq>
    where
        D: Squares,
    {
        self.re * self.re + self.im * self.im
    }
    /// |z|.
    pub fn abs<T: Unit>(self, b: &'b Build<T>) -> N<'b, D>
    where
        D: Squares,
    {
        b.sqrt(self.norm_sq())
    }
    /// The angle from the real axis, in radians.
    pub fn arg<T: Unit>(self, b: &'b Build<T>) -> N<'b, One> {
        b.atan2(self.im, self.re)
    }
    /// The number times a real `k`.
    pub fn scale<E>(self, k: N<'b, E>) -> Complex<'b, <D as Times<E>>::Out>
    where
        D: Times<E>,
    {
        Complex {
            re: self.re * k,
            im: self.im * k,
        }
    }
    /// Both parts named, for their cards.
    pub fn name<T: Unit, U: Unit<D = D>>(
        self,
        b: &'b Build<T>,
        re: &'static str,
        im: &'static str,
    ) -> Self {
        Self {
            re: b.name::<U>(self.re, re),
            im: b.name::<U>(self.im, im),
        }
    }
    /// Shown on the board as one card, a point of its plane, named `name` in the unit `U`.
    pub fn shown<T: Unit, U: Unit<D = D>>(self, b: &'b Build<T>, name: &'static str) -> Self {
        let n = b.pack::<D>(Pack::Complex, &[self.re.id, self.im.id]);
        b.name::<U>(n, name);
        self
    }
    /// Its value in a run's values: [re, im].
    pub fn value(&self, values: &[f64]) -> [f64; 2] {
        [at(values, self.re.id), at(values, self.im.id)]
    }
    /// The quotient by `w`: z·w̄/|w|².
    pub fn over<E>(
        self,
        w: Complex<'b, E>,
    ) -> Complex<'b, <<D as Times<E>>::Out as Per<E::Sq>>::Out>
    where
        E: Squares,
        D: Times<E>,
        <D as Times<E>>::Out: Per<E::Sq>,
    {
        let p = self * w.conj();
        let n = w.norm_sq();
        Complex {
            re: p.re / n,
            im: p.im / n,
        }
    }
}

impl<'b> Complex<'b, One> {
    /// e^(iθ) = cos θ + i·sin θ.
    pub fn turn<T: Unit>(b: &'b Build<T>, theta: N<'b, One>) -> Self {
        Self {
            re: b.cos(theta),
            im: b.sin(theta),
        }
    }
    /// e^z = e^re·(cos im + i·sin im).
    pub fn exp<T: Unit>(self, b: &'b Build<T>) -> Self {
        Self::turn(b, self.im).scale(b.exp(self.re))
    }
    /// zⁿ by de Moivre: |z|ⁿ·(cos nθ + i·sin nθ).
    pub fn pow<T: Unit>(self, b: &'b Build<T>, n: N<'b, One>) -> Self {
        let r = b.pow(self.abs(b), n);
        Self::turn(b, self.arg(b) * n).scale(r)
    }
}

impl<'b, D: Dimension> std::ops::Add for Complex<'b, D> {
    type Output = Self;
    fn add(self, w: Self) -> Self {
        Self {
            re: self.re + w.re,
            im: self.im + w.im,
        }
    }
}

impl<'b, D: Dimension> std::ops::Sub for Complex<'b, D> {
    type Output = Self;
    fn sub(self, w: Self) -> Self {
        Self {
            re: self.re - w.re,
            im: self.im - w.im,
        }
    }
}

impl<'b, D: Dimension> std::ops::Neg for Complex<'b, D> {
    type Output = Self;
    fn neg(self) -> Self {
        Self {
            re: -self.re,
            im: -self.im,
        }
    }
}

/// (a + bi)(c + di) = (ac − bd) + (ad + bc)i.
impl<'b, D, E> std::ops::Mul<Complex<'b, E>> for Complex<'b, D>
where
    D: Times<E>,
{
    type Output = Complex<'b, <D as Times<E>>::Out>;
    fn mul(self, w: Complex<'b, E>) -> Self::Output {
        Complex {
            re: self.re * w.re - self.im * w.im,
            im: self.re * w.im + self.im * w.re,
        }
    }
}

fn at(values: &[f64], i: usize) -> f64 {
    values.get(i).copied().unwrap_or(0.)
}

/// The sum of `xs`, all of one dimension, in `form` (zero when there are none).
fn total<'b, D: Dimension>(
    form: &'b RefCell<Form>,
    xs: impl IntoIterator<Item = N<'b, D>>,
) -> N<'b, D> {
    xs.into_iter()
        .reduce(|s, x| s + x)
        .unwrap_or_else(|| zero_in(form))
}

/// `a` and `b` (as long as each other) joined entry by entry by `f`.
fn zip<X: Copy, const K: usize>(a: [X; K], b: [X; K], f: impl Fn(X, X) -> X) -> [X; K] {
    let mut b = b.into_iter();
    a.map(|x| f(x, b.next().unwrap_or(x)))
}

impl<'b, D: Dimension, const K: usize> Vector<'b, D, K> {
    pub fn new<T: Unit>(b: &'b Build<T>, xs: [N<'b, D>; K]) -> Self {
        Self { xs, form: &b.form }
    }
    fn of<E>(&self, xs: [N<'b, E>; K]) -> Vector<'b, E, K> {
        Vector {
            xs,
            form: self.form,
        }
    }
    /// Shown on the board as one card, an arrow, named `name` in the unit `U`.
    pub fn shown<T: Unit, U: Unit<D = D>>(self, b: &'b Build<T>, name: &'static str) -> Self {
        let ids: Vec<usize> = self.xs.iter().map(|x| x.id).collect();
        let n = b.pack::<D>(Pack::Vector, &ids);
        b.name::<U>(n, name);
        self
    }
    /// Its components' values in a run's values.
    pub fn value(&self, values: &[f64]) -> [f64; K] {
        self.xs.map(|x| at(values, x.id))
    }
    /// Every component times `k`.
    pub fn scale<E>(self, k: N<'b, E>) -> Vector<'b, <D as Times<E>>::Out, K>
    where
        D: Times<E>,
    {
        self.of(self.xs.map(|x| x * k))
    }
    /// The dot product: the sum of the components' products.
    pub fn dot<E>(self, w: Vector<'b, E, K>) -> N<'b, <D as Times<E>>::Out>
    where
        D: Times<E>,
    {
        total(self.form, self.xs.into_iter().zip(w.xs).map(|(a, b)| a * b))
    }
    /// Its length.
    pub fn norm<T: Unit>(self, b: &'b Build<T>) -> N<'b, D>
    where
        D: Squares,
    {
        b.sqrt(self.dot(self))
    }
}

impl<'b, D: Dimension> Vector<'b, D, 2> {
    /// The vector of length r at angle θ from the x axis.
    pub fn polar<T: Unit>(b: &'b Build<T>, r: N<'b, D>, theta: N<'b, One>) -> Self
    where
        D: Times<One, Out = D>,
    {
        Self::new(b, [r * b.cos(theta), r * b.sin(theta)])
    }
    /// Its angle from the x axis.
    pub fn angle<T: Unit>(self, b: &'b Build<T>) -> N<'b, One> {
        let [x, y] = self.xs;
        b.atan2(y, x)
    }
}

impl<'b, D: Dimension> Vector<'b, D, 3> {
    /// The cross product.
    pub fn cross<E>(self, w: Vector<'b, E, 3>) -> Vector<'b, <D as Times<E>>::Out, 3>
    where
        D: Times<E>,
    {
        let [a, b, c] = self.xs;
        let [d, e, f] = w.xs;
        self.of([b * f - c * e, c * d - a * f, a * e - b * d])
    }
}

impl<'b, D: Dimension, const K: usize> std::ops::Add for Vector<'b, D, K> {
    type Output = Self;
    fn add(self, w: Self) -> Self {
        self.of(zip(self.xs, w.xs, |a, b| a + b))
    }
}

impl<'b, D: Dimension, const K: usize> std::ops::Sub for Vector<'b, D, K> {
    type Output = Self;
    fn sub(self, w: Self) -> Self {
        self.of(zip(self.xs, w.xs, |a, b| a - b))
    }
}

impl<'b, D: Dimension, const K: usize> std::ops::Neg for Vector<'b, D, K> {
    type Output = Self;
    fn neg(self) -> Self {
        self.of(self.xs.map(|x| -x))
    }
}

impl<'b, D: Dimension, const R: usize, const C: usize> Matrix<'b, D, R, C> {
    pub fn new<T: Unit>(b: &'b Build<T>, rows: [[N<'b, D>; C]; R]) -> Self {
        Self {
            rows,
            form: &b.form,
        }
    }
    fn of<E, const R2: usize, const C2: usize>(
        &self,
        rows: [[N<'b, E>; C2]; R2],
    ) -> Matrix<'b, E, R2, C2> {
        Matrix {
            rows,
            form: self.form,
        }
    }
    /// Shown on the board as one card (a 2 by 2: what it makes of the unit square), named
    /// `name` in the unit `U`.
    pub fn shown<T: Unit, U: Unit<D = D>>(self, b: &'b Build<T>, name: &'static str) -> Self {
        let ids: Vec<usize> = self.rows.iter().flatten().map(|x| x.id).collect();
        let n = b.pack::<D>(Pack::Matrix(R), &ids);
        b.name::<U>(n, name);
        self
    }
    /// Its entries' values in a run's values, row by row.
    pub fn value(&self, values: &[f64]) -> [[f64; C]; R] {
        self.rows.map(|row| row.map(|x| at(values, x.id)))
    }
    /// The rows as vectors.
    pub fn row_vectors(&self) -> [Vector<'b, D, C>; R] {
        self.rows.map(|xs| Vector {
            xs,
            form: self.form,
        })
    }
    /// Rows made columns.
    pub fn transpose(self) -> Matrix<'b, D, C, R> {
        let form = self.form;
        self.of(std::array::from_fn(|j| {
            self.rows
                .map(|row| row.get(j).copied().unwrap_or_else(|| zero_in(form)))
        }))
    }
    /// The matrix acting on `v`: each row's dot product with it.
    pub fn apply<E>(self, v: Vector<'b, E, C>) -> Vector<'b, <D as Times<E>>::Out, R>
    where
        D: Times<E>,
    {
        Vector {
            xs: self.row_vectors().map(|row| row.dot(v)),
            form: self.form,
        }
    }
    /// Every entry times `k`.
    pub fn scale<E>(self, k: N<'b, E>) -> Matrix<'b, <D as Times<E>>::Out, R, C>
    where
        D: Times<E>,
    {
        self.of(self.rows.map(|row| row.map(|x| x * k)))
    }
}

/// The product AM: first M, then A (row i of A with column j of M).
impl<'b, D, E, const R: usize, const C: usize, const K: usize> std::ops::Mul<Matrix<'b, E, C, K>>
    for Matrix<'b, D, R, C>
where
    D: Dimension + Times<E>,
    E: Dimension,
{
    type Output = Matrix<'b, <D as Times<E>>::Out, R, K>;
    fn mul(self, m: Matrix<'b, E, C, K>) -> Self::Output {
        let cols = m.transpose().row_vectors();
        self.of(self.row_vectors().map(|row| cols.map(|col| row.dot(col))))
    }
}

impl<'b> Matrix<'b, One, 2, 2> {
    /// The turn by θ.
    pub fn rotation<T: Unit>(b: &'b Build<T>, theta: N<'b, One>) -> Self {
        let (c, s) = (b.cos(theta), b.sin(theta));
        Self::new(b, [[c, -s], [s, c]])
    }
}

impl<'b, D: Dimension> Matrix<'b, D, 2, 2> {
    /// ad − bc: how the matrix scales an area.
    pub fn det(self) -> N<'b, D::Sq>
    where
        D: Squares,
    {
        let [[a, b], [c, d]] = self.rows;
        a * d - b * c
    }
    /// a + d.
    pub fn trace(self) -> N<'b, D> {
        let [[a, _], [_, d]] = self.rows;
        a + d
    }
    /// The two eigenvalues, the roots of λ² − (a + d)λ + (ad − bc) = 0: m ± √(m² − det) with
    /// m half the trace; a pair of complex ones m ± i√(det − m²) when m² < det. The larger
    /// real part (or the positive imaginary part) first.
    pub fn eigenvalues<T: Unit>(self, b: &'b Build<T>) -> [Complex<'b, D>; 2]
    where
        D: Squares + Times<One, Out = D>,
        D::Sq: Times<One, Out = D::Sq>,
    {
        let half = b.number(0.5);
        let m = self.trace() * half;
        let disc = m * m - self.det();
        // Its positive and negative parts, each never below zero: (|d| ± d)/2.
        let size = b.abs(disc);
        let real = b.sqrt((size + disc) * half);
        let imag = b.sqrt((size - disc) * half);
        [Complex::new(m + real, imag), Complex::new(m - real, -imag)]
    }
}

impl<'b, D: Dimension> Matrix<'b, D, 3, 3> {
    /// The determinant: how the matrix scales a volume.
    pub fn det3(self) -> N<'b, <D::Sq as Times<D>>::Out>
    where
        D: Squares,
        D::Sq: Times<D>,
    {
        let [r0, r1, r2] = self.row_vectors();
        r1.cross(r2).dot(r0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::algebra::{At, Chance, Form};
    use crate::units::Pure;

    fn run(f: &Form, params: &[f64]) -> Vec<f64> {
        let w = vec![1.; f.nodes.len()];
        f.eval(&At {
            t: 0.,
            here: [0.; 3],
            params,
            state: &[],
            site: 0,
            weight: &w,
            chance: Chance::NONE,
        })
    }

    #[test]
    fn complex_products_turn_and_stretch_and_euler_s_turn_is_the_exponential() {
        let b = Build::<Pure>::new();
        let z = Complex::new(b.param::<Pure>(0, "a"), b.param::<Pure>(1, "b"));
        let w = Complex::new(b.param::<Pure>(2, "c"), b.param::<Pure>(3, "d"));
        let p = z * w;
        let (pa, pz, pw) = (p.arg(&b), z.arg(&b), w.arg(&b));
        let (pr, zr, wr) = (p.abs(&b), z.abs(&b), w.abs(&b));
        let q = p.over(w);
        let theta = b.param::<Pure>(4, "θ");
        let i_theta = Complex::new(b.zero::<One>(), theta);
        let (e1, e2) = (i_theta.exp(&b), Complex::turn(&b, theta));
        let n = b.number(5.);
        let (z5, zzzzz) = (z.pow(&b, n), z * z * z * z * z);
        let f = b.with(|f| f.clone());
        for params in [[0.3, 1.2, -0.7, 0.4, 2.1], [-1.5, -0.2, 0.9, -1.1, -0.6]] {
            let v = run(&f, &params);
            let g = |i: usize| v[i];
            // The sizes multiply and the angles add (to a whole turn).
            assert!((g(pr.id) - g(zr.id) * g(wr.id)).abs() < 1e-12);
            let turn = (g(pa.id) - g(pz.id) - g(pw.id)) / std::f64::consts::TAU;
            assert!((turn - turn.round()).abs() < 1e-12, "{turn}");
            // Dividing undoes multiplying.
            assert!((q.value(&v)[0] - params[0]).abs() < 1e-12);
            assert!((q.value(&v)[1] - params[1]).abs() < 1e-12);
            // e^(iθ) is cos θ + i sin θ; de Moivre's fifth power is the product of five.
            assert_eq!(e1.value(&v), e2.value(&v));
            for k in 0..2 {
                assert!((z5.value(&v)[k] - zzzzz.value(&v)[k]).abs() < 1e-10);
            }
        }
    }

    #[test]
    fn matrices_compose_scale_areas_and_have_their_eigenvalues() {
        let b = Build::<Pure>::new();
        let p = |i: usize| b.param::<Pure>(i, "m");
        let a = Matrix::new(&b, [[p(0), p(1)], [p(2), p(3)]]);
        let c = Matrix::new(&b, [[p(4), p(5)], [p(6), p(7)]]);
        let v = Vector::new(&b, [p(8), p(9)]);
        let (ac, ca) = (a * c, c * a);
        let both = ac.apply(v);
        let one_then = a.apply(c.apply(v));
        let (da, dc, dac) = (a.det(), c.det(), ac.det());
        let [l1, l2] = a.eigenvalues(&b);
        let one = b.number(1.);
        let zero = b.zero::<One>();
        let id3 = Matrix::new(
            &b,
            [[one, zero, zero], [zero, one, zero], [zero, zero, one]],
        );
        let m3 = Matrix::new(
            &b,
            [[p(0), p(1), p(2)], [p(3), p(4), p(5)], [p(6), p(7), p(8)]],
        );
        let (d3, d3t, did) = (m3.det3(), m3.transpose().det3(), id3.det3());
        let turned = Matrix::rotation(&b, p(10)).apply(v);
        let (vn, tn) = (v.norm(&b), turned.norm(&b));
        let f = b.with(|f| f.clone());
        for params in [
            [2., 1., 1., 3., 0.5, -1., 2., 0.25, 1.5, -0.5, 0.7],
            // A turn and stretch: complex eigenvalues.
            [1., -2., 3., 1., 1., 1., 0., 2., -0.3, 2.2, -2.5],
        ] {
            let v_ = run(&f, &params);
            let g = |i: usize| v_[i];
            // Row by column, as written out by hand.
            let (am, cm, acm) = (a.value(&v_), c.value(&v_), ac.value(&v_));
            for i in 0..2 {
                for j in 0..2 {
                    let want = am[i][0] * cm[0][j] + am[i][1] * cm[1][j];
                    assert!((acm[i][j] - want).abs() < 1e-12);
                }
            }
            // (AC)v = A(Cv); det(AC) = det A · det C; AC is not CA.
            for k in 0..2 {
                assert!((both.value(&v_)[k] - one_then.value(&v_)[k]).abs() < 1e-12);
            }
            assert!((g(dac.id) - g(da.id) * g(dc.id)).abs() < 1e-10);
            assert!(ac.value(&v_) != ca.value(&v_));
            // Each eigenvalue makes det(A − λI) zero, as complex numbers.
            let [[m00, m01], [m10, m11]] = a.value(&v_);
            for l in [l1, l2] {
                let [re, im] = l.value(&v_);
                // (m00 − λ)(m11 − λ) − m01·m10 with λ = re + i·im.
                let (ar, br) = (m00 - re, m11 - re);
                let real = ar * br - im * im - m01 * m10;
                let imag = -im * (ar + br);
                assert!(real.abs() < 1e-10 && imag.abs() < 1e-10, "{real} {imag}");
            }
            // The 3 by 3 determinant is its transpose's; the identity's is 1; a turn keeps a length.
            assert!((g(d3.id) - g(d3t.id)).abs() < 1e-10);
            assert_eq!(g(did.id), 1.);
            assert!((g(vn.id) - g(tn.id)).abs() < 1e-12);
        }
    }

    #[test]
    fn a_power_a_size_and_an_angle_have_the_gradient_of_their_values() {
        // Against central differences at points away from where each bends.
        let mut f = Form::new();
        let (x, y) = (f.axis(0), f.axis(1));
        let one = f.c(1.);
        let x2 = f.square(x);
        let base = f.sum(&[one, x2]);
        let p = f.pow(base, y);
        let three = f.c(3.);
        let cube = f.pow(x, three);
        let s = f.abs(x);
        let a = f.atan2(y, x);
        let all = f.sum(&[p, cube, s, a]);
        f.root = all;
        let w = vec![1.; f.nodes.len()];
        let at = |here: [f64; 3]| At {
            t: 0.,
            here,
            params: &[],
            state: &[],
            site: 0,
            weight: &w,
            chance: Chance::NONE,
        };
        for here in [[0.7, -0.4, 0.], [-1.3, 0.8, 0.], [-0.4, -1.1, 0.]] {
            let (v, g) = f.eval_grad(&at(here))[f.root];
            assert_eq!(v, f.eval(&at(here))[f.root]);
            for k in 0..2 {
                let h = 1e-6;
                let (mut lo, mut hi) = (here, here);
                lo[k] -= h;
                hi[k] += h;
                let d = (f.eval(&at(hi))[f.root] - f.eval(&at(lo))[f.root]) / (2. * h);
                assert!((d - g[k]).abs() < 1e-6, "{here:?} {k}: {d} {}", g[k]);
            }
            // A negative to a whole power keeps its sign.
            assert!((f.eval(&at(here))[cube] - here[0].powi(3)).abs() < 1e-12);
        }
    }
}
