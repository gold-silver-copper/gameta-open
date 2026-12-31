//! Shortest ways by sea and by wire, as whole tables.
//!
//! The truth and every desk each hold a [`Chart`] made by the same function
//! from what each of them knows, so a forecast differs from the outcome only
//! where the knowledge does.

use super::atlas::{Medium, Place, Power, atlas};
use super::rules::{coal_ticks, mail_ticks, steam_ticks, wire_ticks};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

/// Longer than any real way.
pub const NEVER: u32 = 1 << 24;

/// One telegraph line as somebody knows it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Wire {
    pub a: Place,
    pub b: Place,
    pub nm: u32,
    pub medium: Medium,
    pub owner: Option<Power>,
    pub open: bool,
    pub up: bool,
}

/// Least cost and next step between every two places.
#[derive(Clone, Debug, PartialEq)]
pub struct Table {
    n: usize,
    cells: Vec<(u32, Place)>,
}

impl Table {
    /// `ways` are directed: from, to, cost.
    fn new(ways: impl Iterator<Item = (Place, Place, u32)>) -> Table {
        let n = atlas().sites.len();
        let mut cells = vec![(NEVER, Place::default()); n * n];
        for (i, p) in atlas().places().enumerate() {
            if let Some(c) = cells.get_mut(i * n + i) {
                *c = (0, p);
            }
        }
        for (a, b, cost) in ways {
            if let Some(c) = cells.get_mut(usize::from(a.0) * n + usize::from(b.0))
                && cost < c.0
            {
                *c = (cost, b);
            }
        }
        for k in 0..n {
            let Some(through) = cells.get(k * n..k * n + n).map(<[_]>::to_vec) else {
                continue;
            };
            for row in cells.chunks_exact_mut(n) {
                let Some(&(to_k, step)) = row.get(k) else {
                    continue;
                };
                if to_k >= NEVER {
                    continue;
                }
                for (c, t) in row.iter_mut().zip(&through) {
                    if to_k + t.0 < c.0 {
                        *c = (to_k + t.0, step);
                    }
                }
            }
        }
        Table { n, cells }
    }

    fn cell(&self, a: Place, b: Place) -> (u32, Place) {
        self.cells
            .get(usize::from(a.0) * self.n + usize::from(b.0))
            .copied()
            .unwrap_or((NEVER, b))
    }

    /// Ticks from `a` to `b`, or [`NEVER`].
    pub fn ticks(&self, a: Place, b: Place) -> u32 {
        self.cell(a, b).0
    }

    pub fn next(&self, a: Place, b: Place) -> Option<Place> {
        let (cost, step) = self.cell(a, b);
        (cost < NEVER && a != b).then_some(step)
    }

    /// Every stop after `a`, ending with `b`; empty when there is no way.
    pub fn path(&self, a: Place, b: Place) -> Vec<Place> {
        let mut out = Vec::new();
        let mut at = a;
        while let Some(next) = self.next(at, b) {
            out.push(next);
            at = next;
            if out.len() > self.n {
                break;
            }
        }
        out
    }
}

/// How one hop of a message goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hop {
    /// By the wire with this number.
    Wire(usize),
    /// By mail steamer.
    Steamer,
}

/// The tables one power plans with.
#[derive(Clone, Debug, PartialEq)]
pub struct Chart {
    /// Squadrons by the fastest way, coaling included.
    pub fast: Arc<Table>,
    /// Squadrons, avoiding ports where a rival would see them.
    pub quiet: Arc<Table>,
    /// Steaming alone, no stops: the least time a squadron could take.
    pub steam: Arc<Table>,
    /// Messages by any wire or mail steamer.
    pub post: Arc<Table>,
    /// Messages, never over a rival's wire.
    pub own_post: Arc<Table>,
}

impl Chart {
    /// `owner` tells who holds a port now; `closed` is a power at war with
    /// `me`, whose ports and wires are shut.
    pub fn new(
        me: Power,
        owner: &dyn Fn(Place) -> Option<Power>,
        closed: &dyn Fn(Power) -> bool,
        wires: &[Wire],
    ) -> Chart {
        let sail = |quiet: bool| {
            Table::new(atlas().seas.iter().flat_map(move |s| {
                [(s.a, s.b), (s.b, s.a)].map(|(a, b)| {
                    let host = owner(b);
                    let shut = host.is_some_and(closed);
                    let mut cost = steam_ticks(s.nm, 100) + coal_ticks(me, host);
                    if shut {
                        cost += 40;
                    }
                    if quiet && host.is_some_and(|h| h != me) {
                        cost += 60;
                    }
                    (a, b, cost)
                })
            }))
        };
        Chart {
            fast: Arc::new(sail(false)),
            quiet: Arc::new(sail(true)),
            steam: Arc::new(Table::new(atlas().seas.iter().flat_map(|s| {
                [(s.a, s.b), (s.b, s.a)].map(|(a, b)| (a, b, steam_ticks(s.nm, 100)))
            }))),
            post: posts(me, closed, wires, false),
            own_post: posts(me, closed, wires, true),
        }
    }

    /// The same seas with other wires.
    pub fn rewired(&self, me: Power, closed: &dyn Fn(Power) -> bool, wires: &[Wire]) -> Chart {
        Chart {
            post: posts(me, closed, wires, false),
            own_post: posts(me, closed, wires, true),
            ..self.clone()
        }
    }

    pub fn sail(&self, quiet: bool) -> &Table {
        if quiet { &self.quiet } else { &self.fast }
    }

    pub fn message(&self, own: bool) -> &Table {
        if own { &self.own_post } else { &self.post }
    }
}

fn posts(me: Power, closed: &dyn Fn(Power) -> bool, wires: &[Wire], own: bool) -> Arc<Table> {
    let steamers = atlas().seas.iter().map(|s| (s.a, s.b, mail_ticks(s.nm)));
    let lines = wires
        .iter()
        .filter(|w| {
            let foreign = w.owner.filter(|o| *o != me);
            w.open && w.up && !foreign.is_some_and(|o| own || closed(o))
        })
        .map(|w| (w.a, w.b, wire_ticks(w.nm)));
    Arc::new(Table::new(
        steamers
            .chain(lines)
            .flat_map(|(a, b, t)| [(a, b, t), (b, a, t)]),
    ))
}

/// How a message covers the hop from `a` to `b`: the usable wire, or a steamer.
pub fn hop(
    wires: &[Wire],
    me: Power,
    own: bool,
    closed: &dyn Fn(Power) -> bool,
    a: Place,
    b: Place,
) -> Hop {
    wires
        .iter()
        .position(|w| {
            let foreign = w.owner.filter(|o| *o != me);
            w.open
                && w.up
                && ((w.a == a && w.b == b) || (w.a == b && w.b == a))
                && !foreign.is_some_and(|o| own || closed(o))
        })
        .map_or(Hop::Steamer, Hop::Wire)
}

/// Sea miles between neighbours.
pub fn sea_miles(a: Place, b: Place) -> Option<u32> {
    atlas()
        .seas
        .iter()
        .find(|s| (s.a == a && s.b == b) || (s.a == b && s.b == a))
        .map(|s| s.nm)
}
