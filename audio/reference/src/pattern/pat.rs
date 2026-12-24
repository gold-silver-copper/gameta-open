//! The core: a pattern is a value, and what it means is one function,
//! [`Pat::query`]: the events whose parts lie in a span of exact time, a
//! cycle being a bar. Only what both genres build is a variant; everything
//! else (Euclid, a run of copies) is a plain function over these, and every
//! musical decision is made by the genre in plain Rust before or after.

use crate::pattern::time::{Q, Refused, Span};

/// An event: the whole it belongs to, the part of it queried, its value.
#[derive(Clone, Debug, PartialEq)]
pub struct Ev<T> {
    pub whole: Span,
    pub part: Span,
    pub v: T,
}

impl<T> Ev<T> {
    /// Whether the query holds its start (a note to play).
    pub fn onset(&self) -> bool {
        self.whole.from() == self.part.from()
    }
}

/// A pattern.
#[derive(Clone, Debug, PartialEq)]
pub enum Pat<T> {
    Silence,
    /// One event filling every cycle.
    Pure(T),
    /// The cycle shared among the children by weight, each squeezed in.
    Seq(Vec<(u32, Pat<T>)>),
    Stack(Vec<Pat<T>>),
    /// Later by so much.
    Shift(Q, Box<Pat<T>>),
}

/// `f` applied to both ends of a span (an increasing map).
fn remap(s: Span, f: &impl Fn(Q) -> Result<Q, Refused>) -> Result<Span, Refused> {
    Span::new(f(s.from())?, f(s.to())?)
}

fn moved<T>(e: Ev<T>, f: &impl Fn(Q) -> Result<Q, Refused>) -> Result<Ev<T>, Refused> {
    Ok(Ev {
        whole: remap(e.whole, f)?,
        part: remap(e.part, f)?,
        v: e.v,
    })
}

/// The bars a span touches, each with the piece of it inside.
fn cycles(a: Span) -> Result<Vec<(i64, Span)>, Refused> {
    let mut out = Vec::new();
    let mut c = a.from().floor();
    while Q::bars(c) < a.to() {
        if let Some(sub) = a.sect(Span::new(Q::bars(c), Q::bars(c + 1))?) {
            out.push((c, sub));
        }
        c += 1;
    }
    Ok(out)
}

impl<T: Clone> Pat<T> {
    /// Its events whose parts lie in `a`. Refused only where a time would
    /// pass what a time holds.
    pub fn query(&self, a: Span) -> Result<Vec<Ev<T>>, Refused> {
        match self {
            Pat::Silence => Ok(Vec::new()),
            Pat::Pure(v) => cycles(a)?
                .into_iter()
                .map(|(c, sub)| {
                    Ok(Ev {
                        whole: Span::new(Q::bars(c), Q::bars(c + 1))?,
                        part: sub,
                        v: v.clone(),
                    })
                })
                .collect(),
            Pat::Seq(kids) => {
                // (Summed wide: no weights can overflow it.)
                let total: u64 = kids.iter().map(|k| u64::from(k.0)).sum();
                let mut out = Vec::new();
                if kids.iter().any(|k| k.0 == 0) {
                    return Err(Refused("a sequence with a child of no weight".into()));
                }
                for (c, sub) in cycles(a)? {
                    let start = Q::bars(c);
                    let wide = |x: u64| {
                        i64::try_from(x).map_err(|_| Refused("weights past a time".into()))
                    };
                    let mut at = 0u64;
                    for (w, p) in kids {
                        let s = Q::bars(wide(at)?).over(Q::bars(wide(total)?))?;
                        at += u64::from(*w);
                        let e = Q::bars(wide(at)?).over(Q::bars(wide(total)?))?;
                        let slot = Span::new(start.plus(s)?, start.plus(e)?)?;
                        let Some(x) = sub.sect(slot) else { continue };
                        let len = e.minus(s)?;
                        // (Child time: its cycle `c` squeezed into the slot.)
                        let to = |t: Q| start.plus(t.minus(slot.from())?.over(len)?);
                        let from = |t: Q| slot.from().plus(t.minus(start)?.scale(len)?);
                        for ev in p.query(remap(x, &to)?)? {
                            out.push(moved(ev, &from)?);
                        }
                    }
                }
                Ok(out)
            }
            Pat::Stack(kids) => {
                let mut out = Vec::new();
                for p in kids {
                    out.extend(p.query(a)?);
                }
                Ok(out)
            }
            Pat::Shift(by, p) => {
                let inner = remap(a, &|t: Q| t.minus(*by))?;
                p.query(inner)?
                    .into_iter()
                    .map(|e| moved(e, &|t: Q| t.plus(*by)))
                    .collect()
            }
        }
    }
}

// ---- Library: plain functions over the core ----------------------------------

/// Equal parts of a bar.
pub fn seq<T>(kids: Vec<Pat<T>>) -> Pat<T> {
    Pat::Seq(kids.into_iter().map(|k| (1, k)).collect())
}

pub fn shift<T>(by: Q, p: Pat<T>) -> Pat<T> {
    Pat::Shift(by, Box::new(p))
}

/// `v` on every `step`th of `n` equal steps of a bar, from step `at`.
pub fn every<T: Clone>(n: usize, at: usize, step: usize, v: T) -> Pat<T> {
    seq((0..n)
        .map(|i| {
            if i >= at && (i - at).is_multiple_of(step.max(1)) {
                Pat::Pure(v.clone())
            } else {
                Pat::Silence
            }
        })
        .collect())
}

/// `k` strokes spread over `n` steps as evenly as they go, the first struck.
pub fn euclid(k: usize, n: usize) -> Vec<bool> {
    (0..n).map(|i| (i * k) % n.max(1) < k).collect()
}

/// The onsets of `p` in `a`, in time order.
pub fn onsets<T: Clone>(p: &Pat<T>, a: Span) -> Result<Vec<Ev<T>>, Refused> {
    let mut v: Vec<Ev<T>> = p.query(a)?.into_iter().filter(Ev::onset).collect();
    v.sort_by_key(|x| x.part.from());
    Ok(v)
}
