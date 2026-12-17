//! A form as a lens's model: its parts are the lens's switches, its rows compare what the
//! composed form does against the pinned law.

use super::offer::Offer;
use super::{Form, Run};
use crate::{Lens, Model, Observable, Plot, Removes, Stage, Switch};

/// Where each part of [`Model::parts`] is at work in the picture.
pub type Spots = fn(&Run) -> Vec<Option<[f32; 2]>>;
/// Each node at work in the flat picture, and its place on the stage.
pub type Places = fn(&Run) -> Vec<(usize, [f32; 2])>;

/// What a lens made of a form adds to the form: its rows, its picture and plot.
pub struct Spec {
    /// The form, built once per model.
    pub form: fn() -> Form,
    /// Its integrals' step, in the form's own time.
    pub h: crate::Step,
    /// Seconds of the form's time per second of the viewer's.
    pub pace: fn(&Run) -> f64,
    /// The rows: what the run measures, against the pinned law.
    pub rows: fn(&Run) -> Vec<Observable>,
    pub draw: fn(&Run, &mut Stage),
    pub plot: fn(&Run) -> Plot,
    /// After each step, for what a lens keeps as it runs ([`Run::log`]).
    pub after: Option<fn(&mut Run)>,
    /// Where in the picture each part of [`Model::parts`] is at work.
    pub spots: Spots,
    /// The picture in three dimensions, for a field.
    pub solid: Option<fn(&Run) -> crate::solid::Solid>,
    /// Where in the flat picture each node is at work: the node, and its place on the stage.
    /// Clicking there names the formula; unfolding, its card rises from there.
    pub places: Places,
    /// The lower lenses it holds as parts, if any.
    pub subs: Option<Subs>,
    /// The rows, picture and plot read from the held lenses too, in place of `rows`, `draw`
    /// and `plot`, when what the lens measures is done by a lens it holds.
    pub held_view: Option<HeldView>,
    /// Its inputs are its holder's to give (a sum of vectors a lens feeds): held, it takes
    /// no sliders ([`Model::settable`]).
    pub fed: bool,
}

impl Spec {
    /// What every form's lens must say, and nothing else: its step 0.01, the viewer's own
    /// pace, nothing after each step, no spots, no solid, no held lenses. A lens adds what it
    /// has: `Spec { h: step!(1e-3), ..Spec::new(form, rows, draw, plot, places) }`.
    pub const fn new(
        form: fn() -> Form,
        rows: fn(&Run) -> Vec<Observable>,
        draw: fn(&Run, &mut Stage),
        plot: fn(&Run) -> Plot,
        places: Places,
    ) -> Self {
        Self {
            form,
            h: crate::step!(0.01),
            pace: real_time,
            rows,
            draw,
            plot,
            after: None,
            spots: nowhere,
            solid: None,
            places,
            subs: None,
            held_view: None,
            fed: false,
        }
    }
}

/// A lens's rows, picture and plot from its run and the lenses it holds.
#[derive(Clone, Copy)]
pub struct HeldView {
    pub rows: fn(&Run, &Held) -> Vec<Observable>,
    pub draw: fn(&Run, &Held, &mut Stage),
    pub plot: fn(&Run, &Held) -> Plot,
}

impl Algebra {
    /// The node at work nearest `at` on the stage, within `reach`.
    pub fn node_at(&self, at: [f32; 2], reach: f32) -> Option<usize> {
        (self.spec.places)(&self.run)
            .into_iter()
            .map(|(i, p)| (i, (p[0] - at[0]).hypot(p[1] - at[1])))
            .filter(|(_, d)| *d <= reach)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(i, _)| i)
    }
}

/// The viewer's own pace.
pub fn real_time(_: &Run) -> f64 {
    1.
}

/// Where on the stage the node a letter names is at work: `X.at([0.4, 0.6])`.
#[derive(Clone, Copy, Debug)]
pub struct Spot {
    pub name: &'static str,
    pub at: [f32; 2],
}

std::thread_local! {
    static MISSED: std::cell::RefCell<Option<Vec<&'static str>>> = const { std::cell::RefCell::new(None) };
}

/// Each spot's node and place, a lens's [`Places`] in one call: the spots named by letters
/// of the form, never by a string typed again. A letter that names no node of the form has
/// no place, and is heard by [`missing_places`].
pub fn places(run: &Run, spots: &[Spot]) -> Vec<(usize, [f32; 2])> {
    spots
        .iter()
        .filter_map(|s| {
            let found = run.form.named(s.name).map(|i| (i, s.at));
            if found.is_none() {
                MISSED.with(|m| m.borrow_mut().as_mut().map(|m| m.push(s.name)));
            }
            found
        })
        .collect()
}

/// `f` run, and every spot [`places`] found no node for while it ran (on this thread).
pub fn missing_places<R>(f: impl FnOnce() -> R) -> (R, Vec<&'static str>) {
    let before = MISSED.with(|m| m.replace(Some(Vec::new())));
    let out = f();
    let missed = MISSED.with(|m| m.replace(before)).unwrap_or_default();
    (out, missed)
}

/// No places.
pub fn unplaced(_: &Run) -> Vec<(usize, [f32; 2])> {
    Vec::new()
}

/// No spots.
pub fn nowhere(_: &Run) -> Vec<Option<[f32; 2]>> {
    Vec::new()
}

/// The lower lenses a form holds as parts, each its own model run beside the form.
pub type Held = Vec<(&'static str, Box<dyn Model>)>;

/// The lower lenses a form holds: made fresh with every restart, then fed from the form's
/// run (their parameters set from its numbers) and stepped as it steps.
#[derive(Clone, Copy)]
pub struct Subs {
    pub make: fn() -> Held,
    /// Set each held model from the run and step it by the viewer's `dt`.
    pub feed: fn(&Run, &mut Held, crate::Dt),
}

/// A lens's model made of a form.
pub struct Algebra {
    pub spec: &'static Spec,
    pub run: Run,
    /// The lower lenses it holds, run beside it.
    pub held: Held,
    /// Whether it has integrals, moved on by its small-step part.
    built_from_steps: bool,
    /// The parts that are lenses it does not hold, offered as those lenses.
    offered: Vec<Offer>,
    /// Started (or started again from outside: a slider, a switch, a poke) and not stepped
    /// since: it has measured nothing yet. A restart the run makes itself (its `after`) is not.
    fresh: bool,
}

impl Algebra {
    /// The lenses its form's parts are offered as: each that lens's own law, marked at the
    /// place it offers itself ([`crate::gate::refused_marks`]), not a model it holds.
    pub fn offered(&self) -> Vec<&'static str> {
        self.offered.iter().map(|o| o.key).collect()
    }
}

impl Clone for Algebra {
    fn clone(&self) -> Self {
        let mut a = Self::with_run(self.spec, self.run.clone());
        a.feed(crate::Dt::ZERO);
        a.fresh = self.fresh;
        a
    }
}

impl Algebra {
    /// A model of `spec` holding a run already made.
    pub fn with_run(spec: &'static Spec, run: Run) -> Self {
        let built_from_steps = !run.integrals().is_empty();
        let held = spec.subs.map_or(Vec::new(), |s| (s.make)());
        let offered = offers(&run, &held);
        Self {
            spec,
            run,
            held,
            built_from_steps,
            offered,
            fresh: true,
        }
    }
    pub fn new(spec: &'static Spec, params: &[crate::Param]) -> Self {
        Self::seeded(spec, params, 0)
    }
    /// A model of `spec` whose draws are keyed by `seed`: the same seed, the same run.
    pub fn seeded(spec: &'static Spec, params: &[crate::Param], seed: u64) -> Self {
        let start: Vec<f64> = params.iter().map(|p| p.start).collect();
        let mut run = Run::new((spec.form)(), &start, spec.h);
        if seed != 0 {
            run.seed = seed;
            run.restart();
        }
        let mut a = Self::with_run(spec, run);
        a.settle();
        a.feed(crate::Dt::ZERO);
        a
    }
    /// The member drawn nearest `at` on the stage, within `reach`, if the run is an
    /// ensemble whose members the picture placed.
    pub fn member_at(&self, at: [f32; 2], reach: f32) -> Option<usize> {
        self.run
            .spots
            .iter()
            .enumerate()
            .map(|(i, p)| (i, (p[0] - at[0]).hypot(p[1] - at[1])))
            .filter(|(_, d)| *d <= reach)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(i, _)| i)
    }
    /// The run's own settings for what it is now (its step, its method), before it moves.
    fn settle(&mut self) {
        if let Some(f) = self.spec.after {
            f(&mut self.run);
        }
    }
    /// The held lenses, fed from the run and stepped by `dt`.
    fn feed(&mut self, dt: crate::Dt) {
        if let Some(s) = self.spec.subs {
            (s.feed)(&self.run, &mut self.held, dt);
        }
        for o in &mut self.offered {
            o.read(&self.run);
        }
    }
    /// Back to the start, the held lenses made afresh.
    pub fn again(&mut self) {
        self.run.restart();
        self.begun();
    }
    /// Its run just started again: measured afresh, the held lenses made afresh.
    fn begun(&mut self) {
        self.fresh = true;
        self.settle();
        self.held = self.spec.subs.map_or(Vec::new(), |s| (s.make)());
        self.offered = offers(&self.run, &self.held);
        self.feed(crate::Dt::ZERO);
    }
}

/// The form's parts that name a lens not held under that name, each offered as that lens: only
/// a part made by that lens's own law (marked at the place it offers itself). A mark made
/// elsewhere names a lens it uses, a door to it, not a part it holds.
fn offers(run: &Run, held: &Held) -> Vec<Offer> {
    run.form
        .parts()
        .into_iter()
        .filter_map(|i| {
            let part = run.form.nodes.get(i)?.part?;
            let key = part.lens?;
            crate::gate::offers(key, part.at).then_some((i, key))
        })
        .filter(|(_, k)| !held.iter().any(|(h, _)| h == k))
        .map(|(i, k)| Offer::new(k, i, run))
        .collect()
}

impl Model for Algebra {
    fn set(&mut self, values: &[f64]) {
        if self.run.set(values) {
            self.begun();
        }
    }
    fn settable(&self) -> bool {
        !self.spec.fed
    }
    fn switch(&mut self, index: usize, on: bool) {
        // No such part, or a part already in that state: nothing changes, so the run goes on.
        let at = self.run.form.parts().get(index).copied();
        if at.is_some_and(|i| self.run.present(i) != on) {
            self.run.weigh(index, if on { 1. } else { 0. });
            self.again();
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        let dt = dt.at_most(0.1);
        let pace = (self.spec.pace)(&self.run);
        // Measured once its clock has moved: a step of no time (a paused frame, or one shorter
        // than the integrator's own, kept for later) measures nothing.
        let t = self.run.t();
        self.run.step(dt * pace);
        self.fresh &= self.run.t() <= t;
        self.settle();
        self.feed(dt);
    }
    /// Its rows; none is judged while it has measured nothing yet: started or set and not
    /// stepped since, with a state its run builds up ([`Run::builds_up`]), each row is
    /// [`Observable::waiting`].
    fn observables(&self) -> Vec<Observable> {
        let rows = match self.spec.held_view {
            Some(v) => (v.rows)(&self.run, &self.held),
            None => (self.spec.rows)(&self.run),
        };
        if self.fresh && self.run.builds_up() {
            rows.into_iter().map(Observable::waiting).collect()
        } else {
            rows
        }
    }
    fn draw(&self, stage: &mut Stage) {
        match self.spec.held_view {
            Some(v) => (v.draw)(&self.run, &self.held, stage),
            None => (self.spec.draw)(&self.run, stage),
        }
    }
    fn plot(&self) -> Plot {
        match self.spec.held_view {
            Some(v) => (v.plot)(&self.run, &self.held),
            None => (self.spec.plot)(&self.run),
        }
    }
    fn poke(&mut self) {
        self.run.round += 1;
        self.again();
    }
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        let mut out: Vec<(&'static str, &dyn Model)> = Vec::new();
        if self.built_from_steps {
            out.push(("small-step", &self.run.steps));
        }
        out.extend(self.held.iter().map(|(k, m)| (*k, m.as_ref())));
        out.extend(self.offered.iter().map(|o| (o.key, o as &dyn Model)));
        out
    }
    fn spots(&self) -> Vec<Option<[f32; 2]>> {
        let mut out = (self.spec.spots)(&self.run);
        if !self.offered.is_empty() {
            // A part offered is at work where its formula is.
            let places = (self.spec.places)(&self.run);
            let before = usize::from(self.built_from_steps) + self.held.len();
            out.resize(before, None);
            out.extend(
                self.offered
                    .iter()
                    .map(|o| places.iter().find(|(i, _)| *i == o.node).map(|(_, p)| *p)),
            );
        }
        out
    }
    fn solid(&self) -> Option<crate::solid::Solid> {
        self.spec.solid.map(|f| {
            let mut s = f(&self.run);
            // One place a part, none for a part the picture in depth has no place for.
            s.spots.resize(self.parts().len(), None);
            s
        })
    }
    fn algebra(&self) -> Option<&Algebra> {
        Some(self)
    }
    fn algebra_mut(&mut self) -> Option<&mut Algebra> {
        Some(self)
    }
    fn part_mut(&mut self, at: usize) -> Option<&mut dyn Model> {
        let skip = usize::from(self.built_from_steps);
        let (_, m) = self.held.get_mut(at.checked_sub(skip)?)?;
        Some(m.as_mut())
    }
    /// Its held lenses' ingredients, never their sliders: it feeds them from its run.
    fn hand(&self, at: usize) -> Option<crate::Hand> {
        let skip = usize::from(self.built_from_steps);
        at.checked_sub(skip)
            .and_then(|j| self.held.get(j))
            .map(|_| crate::Hand::Switch)
    }
}

/// The name of the one switch a lens made of a form declares: its switches are its form's
/// parts, made by [`derived`].
pub const PARTS: &str = "\u{0}the form's parts";
/// A lens made of a form: `switches: algebra::FROM_PARTS`.
pub static FROM_PARTS: &[Switch] = &[Switch::term(PARTS, EVERY_ROW)];
/// A part's switch breaks whichever rows with a law it breaks; it must break one.
pub const EVERY_ROW: &[&str] = &["*"];

/// Whether a lens's switches come from its form.
pub fn is_formed(lens: &Lens) -> bool {
    lens.switches.first().is_some_and(|s| s.name == PARTS)
}

/// The lens with its switches made from its form's parts: one a part, in order, each taking
/// that part away; a part that is a lens it is built from removes that lens.
pub fn derived(lens: &'static Lens) -> &'static Lens {
    if !is_formed(lens) {
        return lens;
    }
    let model = (lens.make)(0);
    let Some(run) = model.algebra().map(|a| &a.run) else {
        return lens;
    };
    let after = lens.switches.first().map_or(20., |s| s.after);
    let switches: Vec<Switch> = run
        .form
        .parts()
        .iter()
        .filter_map(|&i| run.form.nodes.get(i).and_then(|n| n.part))
        .map(|p| Switch {
            name: p.name,
            removes: match p.lens {
                Some(k) if lens.built_from.contains(&k) => Removes::Part(k),
                _ => Removes::Term,
            },
            breaks: EVERY_ROW,
            after,
        })
        .collect();
    Box::leak(Box::new(Lens {
        switches: Box::leak(switches.into_boxed_slice()),
        ..*lens
    }))
}
