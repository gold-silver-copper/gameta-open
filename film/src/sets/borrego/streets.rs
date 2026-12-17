//! The town in the solver: only what is near a vehicle is live. Buildings' solids become fixed
//! colliders within reach of a vehicle; street furniture becomes a soft body (`furniture.rs`)
//! when a vehicle comes near and goes back to being drawn standing when it leaves, unless it was
//! knocked about. Knocked props stay live as long as the budget allows and a vehicle is not too
//! far; past that they are cleared away for good, as a town crew would.
//!
//! A power line's wires between two poles stay drawn standing while both poles stand (nothing
//! else reaches them nine metres up); once either pole is knocked they come alive, hung from
//! the live poles' bodies and from still points at the others.

use crate::sets::borrego::furniture::{self, Built, Design, Hold, Holder, Tie};
use crate::sets::borrego::sim::{Sim, Thing};
use borrego_world::{Block, Prop, Town, World};
use glam::{DQuat, DVec3};
use std::collections::VecDeque;
use xpbd::{Body, BodyId, Collider, Material, Shape, Statics};

/// Furniture comes alive within this distance of a vehicle, or of where it will be in
/// `AHEAD` seconds (m, beyond the furniture's own reach)...
const WAKE: f64 = 3.0;
pub const AHEAD: f64 = 0.8;
/// ...goes back to standing beyond this one, if nothing moved it...
const SLEEP: f64 = 25.0;
/// ...and, knocked about, is cleared away beyond this one.
const CLEAR: f64 = 250.0;
/// Building solids are colliders within this distance of a vehicle, and stop beyond the next.
const SOLID: f64 = 15.0;
const UNSOLID: f64 = 30.0;
/// The most props live at once: past it the one farthest from anything moving goes back to
/// standing, or is cleared if knocked.
const MOST_LIVE: usize = 40;
/// How long a change in what is live is kept, for the replay (s): longer than its 10 s.
const LOG_SECONDS: f64 = 12.0;
/// A body this far from where it was built has been knocked about (m).
const KNOCKED: f64 = 0.05;

/// What a prop or wire is doing.
#[derive(Debug)]
enum State {
    /// Drawn standing, not in the solver.
    Standing,
    /// In the solver as its focus body (its first) names it.
    Live {
        focus: BodyId,
        bodies: Vec<BodyId>,
        rest: Vec<DVec3>,
        /// What its tied ends hang from now, and the beams tied there.
        hung: Box<[Hold; 2]>,
        ties: [Vec<Tie>; 2],
        anchor: Option<BodyId>,
        /// What others' tied ends can hang from on this.
        holder: Option<Holder>,
    },
    /// Cleared away after it was knocked about.
    Gone,
}

/// A prop or wire span: its design, where it stands and how far it reaches.
struct Item {
    design: Design,
    centre: DVec3,
    reach: f64,
    state: State,
    /// The props its `Tied` ends hang from.
    ties: [Option<usize>; 2],
}

/// When something went into or out of the standing drawing.
#[derive(Clone, Copy, Debug)]
struct Change {
    time: f64,
    is_span: bool,
    index: usize,
}

impl Item {
    fn new(design: Design, ties: [Option<usize>; 2]) -> Item {
        let points: Vec<DVec3> = design
            .pieces
            .iter()
            .map(|p| design.frame.apply(p.pose.pos))
            .chain(design.nodes.iter().map(|n| design.frame.apply(n.at)))
            .chain(std::iter::once(design.frame.pos))
            .collect();
        let centre = points.iter().copied().sum::<DVec3>() / points.len().max(1) as f64;
        let reach = points
            .iter()
            .map(|p| p.distance(centre))
            .fold(0.0, f64::max);
        Item {
            design,
            centre,
            reach,
            state: State::Standing,
            ties,
        }
    }

    /// How far the nearest of `near` is, on the level, beyond the item's reach.
    fn distance(&self, near: &[DVec3]) -> f64 {
        near.iter()
            .map(|p| DVec3::new(p.x - self.centre.x, 0.0, p.z - self.centre.z).length())
            .fold(f64::INFINITY, f64::min)
            - self.reach
    }

    fn live(&self) -> Option<BodyId> {
        match &self.state {
            State::Live { focus, .. } => Some(*focus),
            _ => None,
        }
    }

    /// Whether anything of it has moved from where it was built, or is gone from the solver.
    fn knocked(&self, sim: &Sim) -> bool {
        let State::Live { bodies, rest, .. } = &self.state else {
            return false;
        };
        bodies.iter().zip(rest).any(|(id, at)| {
            sim.phys
                .body(*id)
                .is_none_or(|b| b.position.distance(*at) > KNOCKED)
        })
    }

    fn take_out(&mut self, sim: &mut Sim, to: State) {
        if let State::Live { focus, .. } = std::mem::replace(&mut self.state, to) {
            sim.remove(focus);
        }
    }

    /// Hangs its tied ends from `holds` where they no longer hang from that.
    fn follow(&mut self, sim: &mut Sim, holds: [Hold; 2]) -> Result<(), xpbd::Error> {
        let State::Live {
            focus,
            hung,
            ties,
            anchor,
            ..
        } = &mut self.state
        else {
            return Ok(());
        };
        let now = sim.time;
        for ((was, hold), ties) in hung.iter_mut().zip(holds).zip(ties.iter_mut()) {
            if *was != hold {
                *was = hold;
                if let Some((phys, parts)) = sim.thing_mut(*focus) {
                    furniture::rehang(phys, parts, ties, *anchor, hold, now)?;
                }
            }
        }
        Ok(())
    }

    /// What it hangs from at each slot after prop `leaving` goes: as it was, but for `hold`
    /// where it is tied to that prop.
    fn holds_without(&self, leaving: usize, hold: Hold) -> Option<[Hold; 2]> {
        let State::Live { hung, .. } = &self.state else {
            return None;
        };
        self.ties.contains(&Some(leaving)).then(|| {
            let mut holds = **hung;
            for (slot, tie) in holds.iter_mut().zip(self.ties) {
                if tie == Some(leaving) {
                    *slot = hold;
                }
            }
            holds
        })
    }

    fn put_in(&mut self, sim: &mut Sim, holds: [Hold; 2]) -> Result<(), xpbd::Error> {
        let group = sim.new_group();
        let Built {
            bodies,
            parts,
            rest,
            anchor,
            ties,
            holder,
            ..
        } = self.design.build(&mut sim.phys, group, holds)?;
        let Some(&focus) = bodies.first() else {
            return Ok(());
        };
        sim.add(Thing {
            bodies: bodies.clone(),
            parts,
            focus,
            ride: None,
            street: true,
        });
        self.state = State::Live {
            focus,
            bodies,
            rest,
            hung: Box::new(holds),
            ties,
            anchor,
            holder,
        };
        Ok(())
    }
}

/// The town's props, wires and building colliders, and which are live.
pub struct Streets {
    props: Vec<Item>,
    /// Wires, tied to the two props (poles) each spans.
    spans: Vec<Item>,
    /// Every building solid, and the collider bodies of those near a vehicle (by number).
    solids: Vec<Block>,
    live: Statics<usize>,
    /// Bumped whenever what is drawn standing changes.
    version: u64,
    /// What is out of the standing drawing now, the solver having it: props, then spans.
    hidden: (Vec<bool>, Vec<bool>),
    /// What the renderer should leave out: that, or as it was at the replay's time.
    shown: (Vec<bool>, Vec<bool>),
    /// When `hidden` changed, oldest first, as far back as the replay reaches.
    log: VecDeque<Change>,
    /// The solver refused to build something: said once.
    complained: bool,
}

impl Streets {
    pub fn new(world: &World) -> Streets {
        let Some(town) = world.town() else {
            return Streets {
                props: Vec::new(),
                spans: Vec::new(),
                solids: Vec::new(),
                live: Statics::default(),
                version: 0,
                hidden: (Vec::new(), Vec::new()),
                shown: (Vec::new(), Vec::new()),
                log: VecDeque::new(),
                complained: false,
            };
        };
        // A run tied to the one before hangs its first bay from that run's last post.
        let props: Vec<Item> = designs(town)
            .into_iter()
            .zip(town.props())
            .enumerate()
            .map(|(i, (d, prop))| {
                let tied = matches!(prop, Prop::Fence { tied: true, .. });
                Item::new(d, [tied.then(|| i.wrapping_sub(1)), None])
            })
            .collect();
        let spans: Vec<Item> = span_designs(town)
            .into_iter()
            .map(|(d, [a, b])| Item::new(d, [Some(a), Some(b)]))
            .collect();
        let solids = town
            .buildings()
            .iter()
            .flat_map(|b| b.blocks.iter().copied())
            .collect();
        let hidden = (vec![false; props.len()], vec![false; spans.len()]);
        let shown = hidden.clone();
        Streets {
            props,
            spans,
            solids,
            live: Statics::default(),
            version: 0,
            hidden,
            shown,
            log: VecDeque::new(),
            complained: false,
        }
    }

    /// What the standing drawing leaves out (props, then wire spans), and a number that
    /// changes whenever that does.
    pub fn hidden(&self) -> (&[bool], &[bool], u64) {
        (&self.shown.0, &self.shown.1, self.version)
    }

    /// How many props, wire spans and building solids are in the solver.
    pub fn live(&self) -> (usize, usize, usize) {
        (
            self.props.iter().filter(|p| p.live().is_some()).count(),
            self.spans.iter().filter(|s| s.live().is_some()).count(),
            self.live.len(),
        )
    }

    fn complain(&mut self, e: xpbd::Error) {
        if !self.complained {
            eprintln!("cannot bring a piece of the town into the solver: {e}");
            self.complained = true;
        }
    }

    /// What holds a tied end whose other end is prop `i`.
    fn hold_of(&self, i: Option<usize>, sim: &Sim) -> Hold {
        let Some(p) = i.and_then(|i| self.props.get(i)) else {
            return Hold::Still;
        };
        match &p.state {
            State::Standing => Hold::Still,
            State::Gone => Hold::Cut,
            State::Live { holder, .. } => holder
                .filter(|h| sim.phys.body(h.body).is_some())
                .map_or(Hold::Cut, Hold::On),
        }
    }

    fn holds(&self, ties: [Option<usize>; 2], sim: &Sim) -> [Hold; 2] {
        ties.map(|t| self.hold_of(t, sim))
    }

    /// Brings into the solver what is near any of `near` (what moves through the town) and
    /// takes out what is far.
    pub fn update(&mut self, sim: &mut Sim, near: &[DVec3]) {
        self.update_solids(sim, near);
        let mut changed = false;
        let mut failed = None;
        for i in 0..self.props.len() {
            let Some(ties) = self.props.get(i).map(|p| p.ties) else {
                continue;
            };
            let holds = self.holds(ties, sim);
            let Some(item) = self.props.get_mut(i) else {
                continue;
            };
            let d = item.distance(near);
            let leaves = match item.state {
                State::Standing if d < WAKE => {
                    if let Err(e) = item.put_in(sim, holds) {
                        failed = Some(e);
                    }
                    changed = true;
                    None
                }
                State::Live { .. } if d > SLEEP && !item.knocked(sim) => Some(State::Standing),
                State::Live { .. } if d > CLEAR => Some(State::Gone),
                _ => None,
            };
            if let Some(to) = leaves {
                self.take_prop_out(sim, i, to);
                changed = true;
            }
        }
        changed |= self.over_budget(sim, near);
        // Whatever hangs from something that changed hangs from it as it is now.
        for i in 0..self.props.len() {
            let Some(ties) = self.props.get(i).map(|p| p.ties) else {
                continue;
            };
            let holds = self.holds(ties, sim);
            if let Some(item) = self.props.get_mut(i)
                && let Err(e) = item.follow(sim, holds)
            {
                failed = Some(e);
            }
        }
        for k in 0..self.spans.len() {
            let Some(ties) = self.spans.get(k).map(|s| s.ties) else {
                continue;
            };
            let holds = self.holds(ties, sim);
            let gone = holds.contains(&Hold::Cut);
            let held = holds.iter().any(|h| matches!(h, Hold::On(_)));
            // Nothing else reaches a wire nine metres up: it needs to be live only once a pole
            // that holds it has been knocked.
            let pole_knocked = ties
                .iter()
                .flatten()
                .any(|&i| self.props.get(i).is_some_and(|p| p.knocked(sim)));
            let wanted = pole_knocked && held;
            let Some(item) = self.spans.get_mut(k) else {
                continue;
            };
            let knocked = item.knocked(sim);
            match &item.state {
                State::Standing if gone => {
                    item.state = State::Gone;
                    changed = true;
                }
                State::Standing if wanted => {
                    if let Err(e) = item.put_in(sim, holds) {
                        failed = Some(e);
                    }
                    changed = true;
                }
                State::Live { .. } if !knocked && !wanted => {
                    item.take_out(sim, State::Standing);
                    changed = true;
                }
                State::Live { .. } if knocked && !held && item.distance(near) > CLEAR => {
                    item.take_out(sim, State::Gone);
                    changed = true;
                }
                State::Live { .. } => {
                    if let Err(e) = item.follow(sim, holds) {
                        failed = Some(e);
                    }
                }
                _ => {}
            }
        }
        if let Some(e) = failed {
            self.complain(e);
        }
        if changed {
            self.note_changes(sim.time);
        }
    }

    /// Brings `hidden` up to what is live, noting when each changed for the replay.
    fn note_changes(&mut self, now: f64) {
        let spans = self.spans.iter();
        let props = self.props.iter();
        let flags = props.map(|p| (false, p)).chain(spans.map(|s| (true, s)));
        let (mut p, mut s) = (0, 0);
        for (is_span, item) in flags {
            let (slot, index) = if is_span {
                s += 1;
                (self.hidden.1.get_mut(s - 1), s - 1)
            } else {
                p += 1;
                (self.hidden.0.get_mut(p - 1), p - 1)
            };
            let hidden = !matches!(item.state, State::Standing);
            if let Some(slot) = slot
                && *slot != hidden
            {
                *slot = hidden;
                self.log.push_back(Change {
                    time: now,
                    is_span,
                    index,
                });
            }
        }
        while self.log.front().is_some_and(|c| c.time < now - LOG_SECONDS) {
            self.log.pop_front();
        }
    }

    /// Sets what `hidden()` gives: what was hidden at replay time `time`, or now if none.
    pub fn show_at(&mut self, time: Option<f64>) {
        let (mut props, mut spans) = self.hidden.clone();
        if let Some(t) = time {
            for c in self.log.iter().rev().take_while(|c| c.time > t) {
                let list = if c.is_span { &mut spans } else { &mut props };
                if let Some(flag) = list.get_mut(c.index) {
                    *flag = !*flag;
                }
            }
        }
        if props != self.shown.0 || spans != self.shown.1 {
            self.shown = (props, spans);
            self.version += 1;
        }
    }

    /// Past the budget, takes out the props farthest from anything moving: back to standing, or
    /// cleared if knocked. Says whether any went.
    fn over_budget(&mut self, sim: &mut Sim, near: &[DVec3]) -> bool {
        let mut changed = false;
        while self.props.iter().filter(|p| p.live().is_some()).count() > MOST_LIVE {
            let farthest = self
                .props
                .iter()
                .enumerate()
                .filter(|(_, p)| p.live().is_some())
                .max_by(|(_, a), (_, b)| a.distance(near).total_cmp(&b.distance(near)))
                .map(|(i, _)| i);
            let Some((i, item)) = farthest.and_then(|i| Some((i, self.props.get(i)?))) else {
                break;
            };
            let to = if item.knocked(sim) {
                State::Gone
            } else {
                State::Standing
            };
            self.take_prop_out(sim, i, to);
            changed = true;
        }
        changed
    }

    /// Takes prop `i` out of the solver. What hangs from it is hung first from what will be
    /// there instead, since its beams go with its bodies.
    fn take_prop_out(&mut self, sim: &mut Sim, i: usize, to: State) {
        let hold = match to {
            State::Gone => Hold::Cut,
            _ => Hold::Still,
        };
        let mut failed = None;
        for item in self.props.iter_mut().chain(self.spans.iter_mut()) {
            if let Some(holds) = item.holds_without(i, hold)
                && let Err(e) = item.follow(sim, holds)
            {
                failed = Some(e);
            }
        }
        if let Some(e) = failed {
            self.complain(e);
        }
        if let Some(item) = self.props.get_mut(i) {
            item.take_out(sim, to);
        }
    }

    fn update_solids(&mut self, sim: &mut Sim, near: &[DVec3]) {
        let gap = |block: &Block| {
            let c = block.centre.as_dvec3();
            let reach = f64::from(block.half.x.hypot(block.half.z));
            near.iter()
                .map(|p| DVec3::new(p.x - c.x, 0.0, p.z - c.z).length())
                .fold(f64::INFINITY, f64::min)
                - reach
        };
        // In within `SOLID` of a vehicle; out past `UNSOLID`.
        let live = &self.live;
        let wanted: Vec<usize> = self
            .solids
            .iter()
            .enumerate()
            .filter(|&(i, block)| {
                let d = gap(block);
                d < SOLID || (live.get(i).is_some() && d <= UNSOLID)
            })
            .map(|(i, _)| i)
            .collect();
        let blocks = &self.solids;
        let made = self.live.keep(&mut sim.phys, wanted, |i| {
            blocks.get(i).map(solid).transpose()
        });
        if let Err(e) = made {
            self.complain(e);
        }
    }
}

/// A building solid as a fixed collider.
fn solid(block: &Block) -> Result<Body, xpbd::Error> {
    let shape = match block.shape {
        borrego_world::Shape::Gable | borrego_world::Shape::Drum => {
            let c = block.centre.as_dvec3();
            let points: Vec<DVec3> = block.corners().iter().map(|p| p.as_dvec3() - c).collect();
            Shape::hull(&points)?
        }
        borrego_world::Shape::Box => Shape::cuboid(block.half.as_dvec3())?,
    };
    let rot = match block.shape {
        // A hull is built round its world-aligned points already.
        borrego_world::Shape::Gable | borrego_world::Shape::Drum => DQuat::IDENTITY,
        borrego_world::Shape::Box => {
            DQuat::from_rotation_y(f64::from((-block.right.y).atan2(block.right.x)))
        }
    };
    let material = Material::new(0.7, 0.55, 0.05);
    Ok(Body::fixed(block.centre.as_dvec3(), rot).with_collider(Collider::new(shape, material)))
}

/// Every prop's design, in the town's order.
pub fn designs(town: &Town) -> Vec<Design> {
    town.props()
        .iter()
        .enumerate()
        .map(|(i, p)| furniture::design(p, i))
        .collect()
}

/// Every wire span's design, with the props of its two poles.
pub fn span_designs(town: &Town) -> Vec<(Design, [usize; 2])> {
    town.spans()
        .iter()
        .filter_map(|&(a, b)| {
            let (pa, pb) = (town.props().get(a)?, town.props().get(b)?);
            Some((furniture::span(pa, pb), [a, b]))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fence(from: f32, tied: bool) -> Design {
        furniture::design(
            &Prop::Fence {
                kind: borrego_world::Fence::Wood,
                posts: (0..=6)
                    .map(|k| glam::Vec3::new(from + k as f32 * 2.5, 0.0, 0.0))
                    .collect(),
                tied,
            },
            0,
        )
    }

    /// Two runs of a fence live, and the one the other is tied to goes back to standing: the
    /// other still hangs whole, from where that post stands, and is not knocked.
    #[test]
    fn a_holder_leaving_leaves_what_hung_from_it_hanging() {
        let mut streets = Streets {
            props: vec![
                Item::new(fence(0.0, false), [None, None]),
                Item::new(fence(15.0, true), [Some(0), None]),
            ],
            spans: Vec::new(),
            solids: Vec::new(),
            live: Statics::default(),
            version: 0,
            hidden: (vec![false; 2], Vec::new()),
            shown: (vec![false; 2], Vec::new()),
            log: VecDeque::new(),
            complained: false,
        };
        let mut sim = Sim::default();
        let ground = xpbd::Plane::tilted(DVec3::ZERO, 0.0, Material::new(0.6, 0.5, 0.1));
        let at = |x: f64| DVec3::new(x, 0.0, 1.0);
        streets.update(&mut sim, &[at(7.5), at(22.5)]);
        assert_eq!(streets.live(), (2, 0, 0));
        streets.update(&mut sim, &[at(52.0)]);
        assert!(matches!(streets.props[0].state, State::Standing));
        assert!(matches!(streets.props[1].state, State::Live { .. }));
        let State::Live { ties, .. } = &streets.props[1].state else {
            panic!("not live");
        };
        assert_eq!(ties[0].len(), 3);
        assert!(ties[0].iter().all(|t| t.is_hung(&sim.phys)));
        for _ in 0..300 {
            sim.phys.step(crate::sets::borrego::sim::DT, Some(&ground)).unwrap();
        }
        assert!(!streets.props[1].knocked(&sim), "the run came loose");
    }

    /// The replay sees the standing drawing as it was: a prop live since time 5 stands at 3.
    #[test]
    fn the_replay_shows_what_stood_then() {
        let mut s = Streets {
            props: Vec::new(),
            spans: Vec::new(),
            solids: Vec::new(),
            live: Statics::default(),
            version: 0,
            hidden: (vec![true, false], vec![true]),
            shown: (vec![false, false], vec![false]),
            log: VecDeque::from([
                Change {
                    time: 5.0,
                    is_span: false,
                    index: 0,
                },
                Change {
                    time: 7.0,
                    is_span: true,
                    index: 0,
                },
            ]),
            complained: false,
        };
        s.show_at(Some(3.0));
        assert_eq!(s.hidden().0, [false, false]);
        assert_eq!(s.hidden().1, [false]);
        let version = s.hidden().2;
        s.show_at(Some(6.0));
        assert_eq!(s.hidden().0, [true, false]);
        assert_eq!(s.hidden().1, [false]);
        assert!(s.hidden().2 > version);
        s.show_at(None);
        assert_eq!(s.hidden().1, [true]);
    }
}
