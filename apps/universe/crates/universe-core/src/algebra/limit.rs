//! A limit as an object: the approach (the function's values as x comes toward a point from
//! each side, or as n grows), what the values settle to, and the bound: for a tolerance ε,
//! how near (δ) x must come, or how far (N) n must go, for every value to stay within ε. A
//! lens draws the approach and the bound; the verdict says when there is no limit: the sides
//! settle apart, the values grow without bound, or they never settle.
//!
//! Everything is measured from the function's own values: the approach halves the distance
//! each step; the settled value is where successive values change least (before rounding
//! takes over at the smallest steps); the bound is checked on the approach's points and on a
//! fine grid inside it.

/// Where x goes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Toward {
    /// x → a, from both sides.
    At(f64),
    /// x → ∞.
    Infinity,
}

/// What the approach shows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Verdict {
    /// The values settle to this number (from both sides).
    Settles(f64),
    /// Each side settles, to different numbers: (from below, from above).
    SidesDiffer(f64, f64),
    /// The values grow past any bound, with this sign (0 when the sides' signs differ).
    Unbounded(f64),
    /// The values never settle.
    Wanders,
}

/// A side's values as x comes toward the point: (x, f(x)), the farthest first.
pub type Approach = Vec<[f64; 2]>;

/// A limit, measured.
#[derive(Clone, Debug, PartialEq)]
pub struct Limit {
    pub toward: Toward,
    /// From below (x < a); empty toward infinity.
    pub below: Approach,
    /// From above (x > a); toward infinity, as x grows.
    pub above: Approach,
    pub verdict: Verdict,
}

/// Relative change between neighbouring values under which a side has settled.
const SETTLED: f64 = 1e-7;
/// A size past which values have no bound.
const HUGE: f64 = 1e12;

/// How one side's values end.
#[derive(Clone, Copy, Debug, PartialEq)]
enum End {
    At(f64),
    Grows(f64),
    Wanders,
}

fn end(side: &Approach) -> End {
    let ys: Vec<f64> = side.iter().map(|p| p[1]).collect();
    let tail = ys.get(ys.len().saturating_sub(4)..).unwrap_or_default();
    if tail.len() >= 2 && tail.iter().all(|y| y.is_infinite() || y.abs() > HUGE) {
        let s = tail.iter().map(|y| y.signum()).sum::<f64>() / tail.len() as f64;
        return End::Grows(if s.abs() > 0.99 { s.signum() } else { 0. });
    }
    // Neighbouring values come together as the approach nears; at the smallest steps
    // rounding may pull them apart again. The settled value is where they change least, from
    // the first step they are within the tolerance until they leave it.
    let mut best: Option<(f64, f64)> = None;
    for k in 0..ys.len().saturating_sub(2) {
        let (Some(a), Some(b), Some(c)) = (ys.get(k), ys.get(k + 1), ys.get(k + 2)) else {
            break;
        };
        let gap = (a - b).abs() + (b - c).abs();
        if gap <= SETTLED * b.abs().max(1.) {
            if best.is_none_or(|(g, _)| gap < g) {
                best = Some((gap, *b));
            }
        } else if best.is_some() {
            break;
        }
    }
    best.map_or(End::Wanders, |(_, v)| End::At(v))
}

impl Limit {
    /// The limit of `f` as x goes `toward`, starting `reach` away (or at `reach`, toward
    /// infinity) and halving the distance (doubling x) `steps` times.
    pub fn of(f: impl Fn(f64) -> f64, toward: Toward, reach: f64, steps: usize) -> Self {
        let reach = reach.abs().max(f64::MIN_POSITIVE);
        let ks = 0..=steps.min(60) as i32;
        let (below, above): (Approach, Approach) = match toward {
            Toward::At(a) => (
                ks.clone()
                    .map(|k| a - reach * 0.5f64.powi(k))
                    .map(|x| [x, f(x)])
                    .collect(),
                ks.map(|k| a + reach * 0.5f64.powi(k))
                    .map(|x| [x, f(x)])
                    .collect(),
            ),
            Toward::Infinity => (
                Vec::new(),
                ks.map(|k| reach * 2f64.powi(k))
                    .map(|x| [x, f(x)])
                    .collect(),
            ),
        };
        let verdict = match (toward, end(&below), end(&above)) {
            (Toward::Infinity, _, End::At(v)) => Verdict::Settles(v),
            (Toward::Infinity, _, End::Grows(s)) => Verdict::Unbounded(s),
            (_, End::At(l), End::At(r)) if (l - r).abs() <= 1e3 * SETTLED * l.abs().max(1.) => {
                Verdict::Settles((l + r) / 2.)
            }
            (_, End::At(l), End::At(r)) => Verdict::SidesDiffer(l, r),
            (_, End::Grows(l), End::Grows(r)) => Verdict::Unbounded(if l == r { l } else { 0. }),
            _ => Verdict::Wanders,
        };
        Self {
            toward,
            below,
            above,
            verdict,
        }
    }

    /// The settled value, if there is one.
    pub fn value(&self) -> Option<f64> {
        match self.verdict {
            Verdict::Settles(v) => Some(v),
            _ => None,
        }
    }

    /// The bound for tolerance `eps`: toward a point, the largest distance δ of the approach
    /// within which every value is within `eps` of the limit (checked again on a grid of
    /// `fine` points inside it, halving δ until all pass); toward infinity, the least x of the
    /// approach past which every value is. None when there is no limit or no such point.
    pub fn bound(&self, f: impl Fn(f64) -> f64, eps: f64, fine: usize) -> Option<f64> {
        let l = self.value()?;
        let within = |y: f64| (y - l).abs() < eps;
        match self.toward {
            Toward::Infinity => {
                // The first x after which every value of the approach is within.
                let k = self
                    .above
                    .iter()
                    .rposition(|p| !within(p[1]))
                    .map_or(0, |k| k + 1);
                let n = self.above.get(k)?[0];
                let grid_ok = (1..=fine).all(|j| within(f(n * (1. + j as f64 / fine as f64))));
                grid_ok.then_some(n)
            }
            Toward::At(a) => {
                let dist = |p: &[f64; 2]| (p[0] - a).abs();
                let first_in = |side: &Approach| {
                    side.iter()
                        .rposition(|p| !within(p[1]))
                        .map_or(Some(0), |k| (k + 1 < side.len()).then_some(k + 1))
                };
                let kb = first_in(&self.below)?;
                let ka = first_in(&self.above)?;
                let mut delta = self
                    .below
                    .get(kb)
                    .map(dist)?
                    .min(self.above.get(ka).map(dist)?);
                for _ in 0..60 {
                    let ok = (1..=fine).all(|j| {
                        let h = delta * j as f64 / fine as f64;
                        within(f(a - h)) && within(f(a + h))
                    });
                    if ok {
                        return Some(delta);
                    }
                    delta /= 2.;
                }
                None
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn limits_settle_where_they_should_and_their_bound_is_the_one_the_function_has() {
        // sin x / x → 1; |sin x/x − 1| ≈ x²/6, so within ε = 10⁻³ needs |x| < √0.006.
        let f = |x: f64| x.sin() / x;
        let l = Limit::of(f, Toward::At(0.), 1., 40);
        assert!((l.value().unwrap() - 1.).abs() < 1e-9, "{:?}", l.verdict);
        let d = l.bound(f, 1e-3, 400).unwrap();
        let exact = 0.006f64.sqrt();
        assert!(d <= exact && d > exact / 2., "{d} {exact}");
        // (1 − cos x)/x² → ½, though rounding ruins the smallest steps.
        let g = |x: f64| (1. - x.cos()) / (x * x);
        let l = Limit::of(g, Toward::At(0.), 1., 50);
        assert!((l.value().unwrap() - 0.5).abs() < 1e-6, "{:?}", l.verdict);
        // The slope of x³ at 2, as the limit of its difference quotient, is 12.
        let q = |h: f64| ((2. + h).powi(3) - 8.) / h;
        let l = Limit::of(q, Toward::At(0.), 0.5, 40);
        assert!((l.value().unwrap() - 12.).abs() < 1e-6);
        // (1 + 1/n)ⁿ → e as n grows, and from some N on it stays within 10⁻³ (N near e/2000).
        let e = |n: f64| (1. + 1. / n).powf(n);
        let l = Limit::of(e, Toward::Infinity, 1., 40);
        assert!((l.value().unwrap() - std::f64::consts::E).abs() < 1e-6);
        let n = l.bound(e, 1e-3, 100).unwrap();
        assert!((1359. / 2. ..=4. * 1359.).contains(&n), "{n}");
        assert!((e(n * 1.5) - std::f64::consts::E).abs() < 1e-3);
    }

    #[test]
    fn where_there_is_no_limit_the_verdict_says_why() {
        let sign = Limit::of(|x: f64| x / x.abs(), Toward::At(0.), 1., 30);
        assert_eq!(sign.verdict, Verdict::SidesDiffer(-1., 1.));
        assert_eq!(sign.bound(|x: f64| x / x.abs(), 0.1, 10), None);
        let up = Limit::of(|x: f64| 1. / (x * x), Toward::At(0.), 1., 50);
        assert_eq!(up.verdict, Verdict::Unbounded(1.));
        let apart = Limit::of(|x: f64| 1. / x, Toward::At(0.), 1., 50);
        assert_eq!(apart.verdict, Verdict::Unbounded(0.));
        let wild = Limit::of(|x: f64| (1. / x).sin(), Toward::At(0.), 1., 40);
        assert_eq!(wild.verdict, Verdict::Wanders);
        let grows = Limit::of(|x: f64| x * x, Toward::Infinity, 1., 50);
        assert_eq!(grows.verdict, Verdict::Unbounded(1.));
        // The approach is the function's own values, nearer each step.
        for side in [&up.below, &up.above] {
            for w in side.windows(2) {
                assert!(w[1][0].abs() < w[0][0].abs());
                assert_eq!(w[1][1], 1. / (w[1][0] * w[1][0]));
            }
        }
    }
}
