//! The link gate: a lens is built from its parts only if taking each part away breaks a law.
//!
//! Every switch names what it removes and the rows it must break. With the switch on, each
//! named row agrees with its law; off, the row still carries a prediction, misses it by at
//! least twice the on-state miss and by more than agreement (beyond the row's chance spread
//! where it has one), and the measured value misses the on-state prediction too, so the
//! prediction is neither dropped nor recomputed from the switch. Every part a lens of any
//! level is built from, other than a numerical helper, must be removed by a switch that passes.
//! A part of a form proven by a marked node must be that part's own law running: a node marked
//! at the one place the part offers its law ([`Lens::offer`], its law's entry point). A mark on
//! fixed numbers, on a slider, or on arithmetic typed again (in the part's own file or not)
//! holds no instance of the part, so its switch fails ([`refused_marks`]).

use crate::{Inside, Lens, Model, Observable, Removes, Switch, lenses};
use std::panic::resume_unwind;

/// Numerical helpers: a lens built from these is not proven by them, and links to them are
/// not counted as links. The small step integrates smooth equations, the coin draws chance,
/// and chance meetings step counts of molecules by their rates.
pub const HELPERS: &[&str] = &["small-step", "coin", "mass-action"];

/// Lenses the gate does not yet hold, each with why. This list may only shrink: the gate
/// test fails if a lens here passes, or if a lens not here fails.
pub const UNPROVEN: &[(&str, Unproven)] = &[
    (
        "action-potential",
        Unproven::Unreached("membrane-potential"),
    ),
    ("age-standardization", Unproven::Unreached("screening")),
    ("amino-acid", Unproven::Unreached("two-state")),
    (
        "availability",
        Unproven::Unreached("exponential and poisson"),
    ),
    ("blocking", Unproven::Unreached("learning")),
    ("cascade", Unproven::Unreached("gaussian")),
    ("cell-division", Unproven::Unread("geometric")),
    ("circadian", Unproven::Unreached("sine")),
    ("conformity", Unproven::Unreached("decision")),
    ("copying-cycles", Unproven::Unreached("geometric")),
    ("crowd", Unproven::Unread("gaussian")),
    ("folding", Unproven::Unreached("two-state")),
    ("idea", Unproven::Unread("logistic")),
    ("insulin", Unproven::Unreached("enzyme and first-order")),
    ("jury", Unproven::Unreached("binomial and signal-detection")),
    ("lac-operon", Unproven::Unread("two-state")),
    ("length-bias", Unproven::Unreached("exponential")),
    ("linkage", Unproven::Unreached("poisson")),
    ("mobility", Unproven::Unreached("random-walk")),
    (
        "population",
        Unproven::Unreached("exponential and geometric"),
    ),
    ("recall-bias", Unproven::Unreached("forgetting")),
    ("recency", Unproven::Unreached("exponential")),
    ("renewal", Unproven::Unreached("learning")),
    ("screening", Unproven::Unreached("signal-detection")),
    ("screening-access", Unproven::Unreached("screening")),
    ("signal-detection", Unproven::Unreached("gaussian")),
    ("sleep-pressure", Unproven::Unreached("sine")),
    ("spacing", Unproven::Unreached("forgetting")),
    ("stress-axis", Unproven::Unreached("hormone")),
    ("visual-search", Unproven::Unreached("signal-detection")),
    ("ward-beds", Unproven::Unreached("exponential and poisson")),
    ("weber", Unproven::Unread("gaussian")),
];

/// Why a lens is not yet held by the gate (review 8.5, F2), naming the parts it holds;
/// chemistry and above are rebuilt later.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unproven {
    /// The gate cannot reach inside them to see them read.
    Unreached(&'static str),
    /// No row moves when they are changed inside.
    Unread(&'static str),
}

impl std::fmt::Display for Unproven {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let (parts, why) = match self {
            Unproven::Unreached(p) => (p, "the gate cannot reach inside to see it read"),
            Unproven::Unread(p) => (p, "no row moves when it is changed inside"),
        };
        write!(
            f,
            "review 8.5, F2: holds {parts} but {why}; chemistry and above are rebuilt later"
        )
    }
}

/// The on-state miss at or below which a row agrees with its law (two standard deviations of
/// chance for a counted row).
const AGREES: f64 = 0.05;

/// One switch, judged.
#[derive(Clone, Debug)]
pub struct Judged {
    pub by: By,
    pub removes: Removes,
    /// Why it fails, empty when it passes.
    pub faults: Vec<String>,
}

/// What a link is judged by.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum By {
    /// The lens's switch, by its index.
    Switch(usize),
    /// A proof inside a held part, by its index in [`Lens::inside`].
    Inside(usize),
    /// The part's law called, giving a wrong answer.
    Called,
    /// The part's theorem's code called, finding a wrong answer: its own check rows leave
    /// what the theorem promises ([`crate::law::Law::theorem`]).
    Theorem,
}

impl std::fmt::Display for By {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            By::Switch(i) => write!(f, "switch {i}"),
            By::Inside(i) => write!(f, "proof inside {i}"),
            By::Called => f.write_str("its law called"),
            By::Theorem => f.write_str("its theorem's code, checked"),
        }
    }
}

/// One lens, judged.
#[derive(Clone, Debug)]
pub struct Verdict {
    pub key: &'static str,
    pub switches: Vec<Judged>,
    /// Parts (not helpers) no passing switch removes.
    pub uncovered: Vec<&'static str>,
    /// Parts (not helpers) a passing switch removes.
    pub proven: Vec<&'static str>,
    /// Parts (not helpers) the running model holds but reads nothing of: each of the part's
    /// switches taken away inside the running lens (by the gate, in every instance held), no
    /// scored row moves. A part held and not read is no part ([`unread`]).
    pub unread: Vec<(&'static str, String)>,
}

impl Verdict {
    pub fn passes(&self) -> bool {
        self.uncovered.is_empty()
            && self.unread.is_empty()
            && self.switches.iter().all(|s| s.faults.is_empty())
    }
    /// Every fault, one line each.
    pub fn faults(&self) -> Vec<String> {
        let mut out: Vec<String> = self
            .switches
            .iter()
            .flat_map(|s| s.faults.iter().map(move |f| format!("{}: {f}", s.by)))
            .collect();
        out.extend(
            self.uncovered
                .iter()
                .map(|k| format!("no switch removes {k}")),
        );
        out.extend(self.unread.iter().map(|(_, why)| why.clone()));
        out
    }
}

/// Every step the gate has run a model, in this process, over every thread: the work a verdict
/// does, counted, so a test bounds it the same on every machine (a clock does not).
static STEPS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// The steps the gate has run models so far in this process (every thread's, every lens's).
pub fn steps_run() -> u64 {
    STEPS.load(std::sync::atomic::Ordering::Relaxed)
}

/// The longest a proof runs, seconds (the longest any lens asks is 200).
pub const LONGEST: f64 = 600.;

/// The gate's steps in `seconds`: sixty a second, one at least, at most [`LONGEST`]'s.
fn steps_in(seconds: f64) -> usize {
    (seconds.clamp(0., LONGEST) * 60.).round().max(1.) as usize
}

/// `m` run on for `seconds` at the gate's sixty steps a second (one at least), `each` done to it
/// before every step.
fn advance(m: &mut dyn Model, seconds: f64, mut each: impl FnMut(&mut dyn Model)) {
    let steps = steps_in(seconds);
    STEPS.fetch_add(steps as u64, std::sync::atomic::Ordering::Relaxed);
    for _ in 0..steps {
        each(m);
        m.step(crate::dt!(1. / 60.));
    }
}

/// `m` run on for `seconds` as [`advance`] runs it, its rows read over the run's last half
/// (at every thirty-second of the run from its half to its end): each row as it stood the last time
/// it was judged ([`Observable::off`] some), else as it last stood. A run with an ingredient
/// taken away is read so: a row its run measures only at times (a block that falls and is
/// set back, a throw that starts again) is judged at its last judged moment, not dropped by
/// where the run happens to stand at its end; a row judged at none of them is dropped. A row
/// not finite at any sample stays so (a fault is never replaced by a later reading), and a row
/// two rows of one sample share is kept twice, so no judge finds one row of it.
fn last_judged(
    m: &mut dyn Model,
    seconds: f64,
    mut each: impl FnMut(&mut dyn Model),
) -> Vec<Observable> {
    let steps = steps_in(seconds);
    STEPS.fetch_add(steps as u64, std::sync::atomic::Ordering::Relaxed);
    let marks: Vec<usize> = (16..=32).map(|k| steps * k / 32).collect();
    let mut kept: Vec<Observable> = Vec::new();
    let mut twice: Vec<Observable> = Vec::new();
    for done in 1..=steps {
        each(m);
        m.step(crate::dt!(1. / 60.));
        if !marks.contains(&done) {
            continue;
        }
        let rows = m.observables();
        for (i, o) in rows.iter().enumerate() {
            if rows.iter().take(i).any(|r| r.same_row(o)) {
                twice.push(*o);
                continue;
            }
            match kept.iter_mut().find(|k| k.same_row(o)) {
                Some(k) if !finite(k) => {}
                Some(k) if !finite(o) || o.off().is_some() || k.off().is_none() => *k = *o,
                Some(_) => {}
                None => kept.push(*o),
            }
        }
    }
    // In the order the run's last rows stand, the rows it no longer shows after them.
    let last = m.observables();
    let mut out: Vec<Observable> = Vec::new();
    for o in &last {
        if let Some(k) = kept.iter().find(|k| k.same_row(o))
            && !out.iter().any(|r| r.same_row(k))
        {
            out.push(*k);
        }
    }
    out.extend(
        kept.into_iter()
            .filter(|k| !last.iter().any(|o| o.same_row(k))),
    );
    for t in twice {
        if out.iter().filter(|r| r.same_row(&t)).count() < 2 {
            out.push(t);
        }
    }
    out
}

/// Whether every field a judge reads of `o`, and the miss it finds, is a finite number.
fn finite(o: &Observable) -> bool {
    o.value.is_finite()
        && o.size.is_finite()
        && o.factor.is_finite()
        && o.predicted.is_none_or(f64::is_finite)
        && o.spread.is_none_or(f64::is_finite)
        && o.off().is_none_or(f64::is_finite)
}

/// What no judge may pass in a run's rows, whether or not a judge pairs the row (a row of no
/// law, a row waiting): a field that is not a finite number, a row two rows share.
fn unsound(rows: &[Observable]) -> Vec<String> {
    let fault = |(i, o): (usize, &Observable)| {
        if !finite(o) {
            Some(format!("{}: a value that is not a finite number", o.name))
        } else if rows.iter().take(i).any(|r| r.same_row(o)) {
            Some(format!("{}: {}", o.name, One::MANY))
        } else {
            None
        }
    };
    rows.iter().enumerate().filter_map(fault).collect()
}

/// The rows of a lens run from its start (seed 9, the gate's) for `seconds`, with `take`
/// called once at the start (with false: the ingredient taken away).
pub fn observe(
    lens: &Lens,
    take: &(dyn Fn(&mut dyn Model, bool) + Sync),
    on: bool,
    seconds: f64,
) -> Vec<Observable> {
    run(lens, None, None, &|m| take(m, on), seconds, !on)
}

/// One run of a proof: `lens` from its start (seed 9, the gate's), at settings `at` when given,
/// `once` done to it, with lens `key`'s law giving a wrong answer at a node of the very form it
/// runs when `wrong` names it (`(key, node, place, the nodes joined to it too)`), for
/// `seconds`; its rows read at the end, or each at its last judged moment ([`last_judged`])
/// when `judged`. A run at other settings or with a node wrong starts again from its settings,
/// in the form whose instance the node names.
fn run(
    lens: &Lens,
    at: Option<&[f64]>,
    wrong: Option<(&'static str, usize, Place, bool)>,
    once: &dyn Fn(&mut dyn Model),
    seconds: f64,
    judged: bool,
) -> Vec<Observable> {
    let mut m = lens.start(9);
    if let Some(v) = at {
        m.set(v);
    }
    once(m.as_mut());
    let instance = m.algebra().map_or(0, |a| a.run.form.instance.0);
    let again = at.is_some() || wrong.is_some();
    let mut go = || {
        if let Some(a) = m.algebra_mut().filter(|_| again) {
            a.again();
        }
        if judged {
            return last_judged(m.as_mut(), seconds, |_| {});
        }
        advance(m.as_mut(), seconds, |_| {});
        m.observables()
    };
    match wrong {
        None => go(),
        Some((key, node, at, joined)) => {
            let node = crate::law::Node {
                instance,
                node,
                at,
                joined,
            };
            crate::law::wrong_node(key, node, go)
        }
    }
}

/// One row with the ingredient there (`a`) and taken away (`b`), by the gate's rule.
#[derive(Clone, Debug, PartialEq)]
pub enum Taken {
    /// The row leaves its law: off, it misses its prediction, and the on-state prediction,
    /// by more than agreement and twice the on-state miss.
    Breaks,
    /// The row stays on its law (or near enough to the on-state prediction).
    Holds,
    /// The row cannot be judged, and why.
    Fault(String),
    /// A value, prediction, spread or miss on or off is not a finite number: a fault of the
    /// model wherever it is, never hidden by another row that breaks.
    NotFinite(String),
}

/// The gate's rule for one row (see the module's head).
pub fn taken(a: &Observable, b: &Observable) -> Taken {
    let row = a.name;
    if !finite(a) || !finite(b) {
        return Taken::NotFinite(format!("{row}: a value that is not a finite number"));
    }
    let Some(p) = a.predicted else {
        return Taken::Fault(format!("{row}: no prediction"));
    };
    let Some(on) = a.off() else {
        return Taken::Fault(format!("{row}: not measured yet with the switch on"));
    };
    // The miss across the runs first: one of no number is a fault of the model, said though
    // the row also misses its law with the switch on.
    let cross = Observable {
        predicted: Some(p),
        ..*b
    }
    .off()
    .unwrap_or(0.);
    if !cross.is_finite() {
        return Taken::NotFinite(format!("{row}: a miss that is not a finite number"));
    }
    if on > AGREES {
        return Taken::Fault(format!(
            "{row}: misses its law by {on:.3} with the switch on"
        ));
    }
    let Some(off) = b.off() else {
        return Taken::Fault(format!("{row}: prediction dropped when off"));
    };
    let bar = AGREES.max(2. * on);
    if off <= bar || cross <= bar {
        Taken::Holds
    } else {
        Taken::Breaks
    }
}

/// Why taking an ingredient away (`take` with false) fails to break `breaks`, empty if it does.
fn check(
    lens: &Lens,
    take: &(dyn Fn(&mut dyn Model, bool) + Sync),
    breaks: &[&str],
    seconds: f64,
) -> Vec<String> {
    let mut out = Vec::new();
    if breaks.is_empty() {
        out.push("names no row it breaks".into());
    }
    let (with, without) = both(
        || observe(lens, take, true, seconds),
        || observe(lens, take, false, seconds),
    );
    out.extend(judged(&with, &without, breaks));
    out
}

/// Two runs of a proof side by side, each on its own thread (what a law is asked wrong, and
/// what it answered, are kept per thread); a run that panicked panics here.
fn both<A: Send, B: Send>(a: impl FnOnce() -> A + Send, b: impl FnOnce() -> B + Send) -> (A, B) {
    crate::threads::scope(|scope| {
        let b = scope.spawn(b);
        let a = a();
        (a, b.join().unwrap_or_else(|e| resume_unwind(e)))
    })
}

/// Why `without` (an ingredient taken away, or a law asked wrong) fails to break `breaks`
/// of `with`, empty if it breaks them.
fn judged(with: &[Observable], without: &[Observable], breaks: &[&str]) -> Vec<String> {
    if breaks == crate::algebra::EVERY_ROW {
        return every_row(with, without).faults();
    }
    let mut out = unsound(with);
    out.extend(unsound(without));
    for row in breaks {
        // The row named, one of the name in the run with the ingredient; the very row without
        // it.
        let mut named = with.iter().filter(|o| o.name == *row);
        let (Some(a), None) = (named.next(), named.next()) else {
            out.push(format!("{row}: no one row of the name"));
            continue;
        };
        match one(without, a) {
            One::Is(b) => out.extend(row_fault(a, b)),
            One::None => out.push(format!("{row}: no such row")),
            One::Many => out.push(format!("{row}: {}", One::MANY)),
        }
    }
    out
}

/// The row of `rows` that is `a` (by [`Observable::same_row`]): one, none, or more than one.
enum One<'a> {
    Is(&'a Observable),
    None,
    Many,
}

impl One<'_> {
    const MANY: &'static str = "two rows of one name and check: neither is judged";
}

fn one<'a>(rows: &'a [Observable], a: &Observable) -> One<'a> {
    let mut same = rows.iter().filter(|o| o.same_row(a));
    match (same.next(), same.next()) {
        (Some(b), None) => One::Is(b),
        (None, _) => One::None,
        (Some(_), Some(_)) => One::Many,
    }
}

/// Why row `a`, with an ingredient taken away (`b`), does not break, None if it does.
fn row_fault(a: &Observable, b: &Observable) -> Option<String> {
    match taken(a, b) {
        Taken::Breaks => None,
        Taken::Fault(why) | Taken::NotFinite(why) => Some(why),
        Taken::Holds => {
            let (on, off) = (a.off().unwrap_or(0.), b.off().unwrap_or(0.));
            Some(format!("{}: off misses only {off:.3} (on {on:.3})", a.name))
        }
    }
}

/// A part of a form taken away: every row with a law agrees with it while the part is
/// there, and at least one row breaks by the rule of [`check`] when it is gone.
fn every_row(with: &[Observable], without: &[Observable]) -> EveryRow {
    let (mut out, mut across) = (Vec::new(), Vec::new());
    let mut broke = false;
    for a in with
        .iter()
        .filter(|a| a.predicted.is_some() && a.off().is_some())
    {
        // A row two rows of a run share is judged as neither: a fault.
        if !matches!(one(with, a), One::Is(_)) {
            out.push(format!("{}: {}", a.name, One::MANY));
            continue;
        }
        // A scored row that goes, or drops its law, with the part taken away hides what the
        // part did to it: a fault, whatever another row does.
        let b = match one(without, a) {
            One::Is(b) => Some(b),
            One::None => None,
            One::Many => {
                out.push(format!("{}: {}", a.name, One::MANY));
                continue;
            }
        };
        let Some(b) = b else {
            if !a.value.is_finite() || a.off().is_some_and(|on| !on.is_finite()) {
                out.push(format!("{}: a value that is not a finite number", a.name));
            } else if a.off().is_some_and(|on| on > AGREES) {
                out.push(format!(
                    "{}: misses its law by {:.3} with the part there",
                    a.name,
                    a.off().unwrap_or(0.)
                ));
            } else {
                out.push(format!(
                    "{}: a scored row gone with the part taken away",
                    a.name
                ));
            }
            continue;
        };
        match taken(a, b) {
            Taken::Breaks => broke = true,
            Taken::Holds => {}
            // A miss of no number across the runs, as a row of none in one: no judge passes it.
            Taken::NotFinite(why) => across.push(why),
            Taken::Fault(_) if a.off().is_some_and(|on| on > AGREES) => out.push(format!(
                "{}: misses its law by {:.3} with the part there",
                a.name,
                a.off().unwrap_or(0.)
            )),
            Taken::Fault(why) => out.push(why),
        }
    }
    EveryRow {
        broke,
        faults: out,
        unsound: [unsound(with), unsound(without), across].concat(),
    }
}

/// What a part taken away did to every row with a law: whether one broke, and the faults
/// found on the way.
struct EveryRow {
    broke: bool,
    faults: Vec<String>,
    /// What no judge may pass in either run ([`unsound`]).
    unsound: Vec<String>,
}

impl EveryRow {
    /// A scored row broke in runs no judge may refuse: evidence of a read.
    fn read(&self) -> bool {
        self.broke && self.unsound.is_empty()
    }
    /// No row broke and nothing else is wrong: the part is read by no row.
    fn none_broke(&self) -> bool {
        !self.broke && self.faults.is_empty() && self.unsound.is_empty()
    }
    /// Why the part is not proven, empty if it is.
    fn faults(self) -> Vec<String> {
        if self.none_broke() {
            vec!["taking the part away breaks no row".into()]
        } else {
            [self.unsound, self.faults].concat()
        }
    }
}

/// A place in the source: where a law's entry point marks its node.
pub type Place = &'static std::panic::Location<'static>;

/// The places in the source where lens `key` offers its own law as a part (the marks its
/// [`Lens::offer`] form carries for it: one for each shape its law is offered in), none if it
/// offers none (asked once a key and kept).
pub fn offered_at(key: &str) -> Vec<Place> {
    use std::collections::HashMap;
    use std::sync::{Mutex, OnceLock};
    static PLACES: OnceLock<Mutex<HashMap<String, Vec<Place>>>> = OnceLock::new();
    let places = PLACES.get_or_init(|| Mutex::new(HashMap::new()));
    if let Some(at) = places.lock().ok().and_then(|m| m.get(key).cloned()) {
        return at;
    }
    // A lens not in the registry yet (while it is being filled) is asked again later.
    let Some(lens) = crate::lens(key) else {
        return Vec::new();
    };
    let at = offer_places(lens);
    if let Ok(mut m) = places.lock() {
        m.insert(key.to_owned(), at.clone());
    }
    at
}

/// Whether `at` is a place lens `key` offers its law from.
pub fn offers(key: &str, at: Place) -> bool {
    offered_at(key).contains(&at)
}

/// Where `lens`'s offer form marks it: its law's entry points.
fn offer_places(lens: &Lens) -> Vec<Place> {
    let Some(offer) = lens.offer else {
        return Vec::new();
    };
    let mut out: Vec<Place> = offer()
        .nodes
        .iter()
        .filter_map(|n| n.part)
        .filter(|p| p.lens == Some(lens.key))
        .map(|p| p.at)
        .collect();
    out.dedup();
    out
}

/// The concept of mathematics whose own law an operation of a form computes, if it is one: a
/// node of it made in a higher lens's own file is that law typed again, not called (the
/// census's `inline-law`). Plain arithmetic (sums, products, differences, quotients, the
/// negative) is the processor's, below every lens, and owned by none; so is the machinery
/// that steps and reads a form (its time, integrals, sliders, terms and members).
#[deny(clippy::wildcard_enum_match_arm)] // a new operation must be given its owner, or none
pub fn owner(op: &crate::algebra::Op) -> Option<&'static str> {
    use crate::algebra::{Op, Stat};
    Some(match op {
        Op::Sqrt => "roots",
        Op::Square | Op::Pow => "power",
        Op::Abs => "order",
        Op::Floor | Op::Remainder => "division",
        Op::Choose | Op::Factorial => "choosing",
        Op::Series => "sums",
        Op::Exp => "exponential-function",
        Op::Ln => "log-function",
        Op::Sin => "sine",
        Op::Cos => "cosine-tangent",
        Op::Atan2 => "inverse-trig",
        Op::Limit(..) => "limit",
        Op::Definite(_) => "accumulation",
        Op::Partial(_) => "partial-derivative",
        Op::Draw => "coin",
        Op::Gather(Stat::Mean | Stat::Spread) => "expectation",
        Op::Const { .. }
        | Op::Param { .. }
        | Op::Time
        | Op::Axis { .. }
        | Op::Sum
        | Op::Product
        | Op::Difference
        | Op::Quotient
        | Op::Neg
        | Op::Pack { .. }
        | Op::Solve { .. }
        | Op::Integral
        | Op::Index
        | Op::Prev
        | Op::Iterate
        | Op::Site
        | Op::Neighbour { .. }
        | Op::Place { .. }
        | Op::Item { .. }
        | Op::Less
        | Op::Hold
        | Op::Partner
        | Op::Other
        | Op::Gather(Stat::Sum) => return None,
    })
}

/// The parts of `lens`'s form (when it is made of one) marked as lenses it is built from where
/// no instance of that lens is: on a node of fixed numbers, on a slider, or on a node the
/// part's own law did not make (marked anywhere but the one place the part offers itself,
/// [`Lens::offer`]: its law typed again, not called). By the index of the switch each makes,
/// the lens, and why.
pub fn refused_marks(lens: &Lens) -> Vec<(usize, &'static str, String)> {
    let m = (lens.make)(0);
    m.algebra().map_or(Vec::new(), |a| {
        refused_in(&a.run.form, lens.switches, &offered_at)
    })
}

/// [`refused_marks`] of a form and its switches, a part's place of offer asked of `offered`.
fn refused_in(
    form: &crate::algebra::Form,
    switches: &[Switch],
    offered: &dyn Fn(&str) -> Vec<Place>,
) -> Vec<(usize, &'static str, String)> {
    // A formed lens's switches are its form's parts, in order (`algebra::derived`).
    form.parts()
        .iter()
        .enumerate()
        .filter_map(|(at, &i)| {
            let node = form.nodes.get(i)?;
            let part = node.part?;
            let key = part.lens?;
            let s = switches.get(at)?;
            if s.name != part.name || s.removes != Removes::Part(key) || HELPERS.contains(&key) {
                return None;
            }
            let why = if form.is_constant(i) {
                format!("marks {key} on a node of fixed numbers: no {key} is held or run")
            } else if matches!(node.op, crate::algebra::Op::Param(_)) {
                format!("marks {key} on a slider: no {key} is held or run")
            } else {
                let places = offered(key);
                match places.first() {
                    None => format!("marks {key}, which offers no law as a part: hold and run it"),
                    Some(place) if !places.contains(&part.at) => format!(
                        "marks {key} at {}, not by {key}'s own law (offered at {place}): its law \
                         is typed again, not called",
                        part.at
                    ),
                    Some(_) => return None,
                }
            };
            Some((at, key, why))
        })
        .collect()
}

fn faults(lens: &Lens, index: usize, s: &Switch) -> Vec<String> {
    let mut out = Vec::new();
    if let Removes::Part(k) = s.removes
        && !lens.built_from.contains(&k)
    {
        out.push(format!("removes {k}, which it is not built from"));
    }
    out.extend(
        refused_marks(lens)
            .into_iter()
            .filter(|(at, k, _)| *at == index && s.removes == Removes::Part(k))
            .map(|(_, _, why)| why),
    );
    let taken = check(lens, &|m, on| m.switch(index, on), s.breaks, s.after);
    // After a failed proof, the node of its form the switch takes away, when it is a part
    // marked as the lens it removes: resolved once, so the proof asks wrong the node it took
    // away.
    let marked = match s.removes {
        Removes::Part(_) if !taken.is_empty() => switch_node(lens, index).and_then(|(node, p)| {
            let k = p.lens.filter(|k| s.removes == Removes::Part(k))?;
            Some((k, node, p.at))
        }),
        _ => None,
    };
    out.extend(match marked {
        Some(wrong) => {
            // A form's part it cannot do without (a sine inside a length divided by: taken
            // to 0 it is no number) is proven by its law giving a wrong answer at that node
            // (and the nodes joined to it), never at another node of the same law.
            let wrong = asked_wrong(lens, wrong, s.breaks, s.after);
            if wrong.is_empty() {
                wrong
            } else {
                taken
                    .into_iter()
                    .chain(
                        wrong
                            .into_iter()
                            .map(|w| format!("with its law wrong, {w}")),
                    )
                    .collect()
            }
        }
        _ => taken,
    });
    out
}

/// The node of `lens`'s form its switch `index` takes away, and where its mark was made.
fn switch_node(lens: &Lens, index: usize) -> Option<(usize, crate::algebra::Part)> {
    let m = (lens.make)(0);
    let form = &m.algebra()?.run.form;
    let i = *form.parts().get(index)?;
    Some((i, form.nodes.get(i)?.part?))
}

/// Why `lens` run with a node of its form (`(key, node, place)`: a part marked as lens `key`),
/// and the nodes joined to it, giving a wrong answer fails to break `breaks`, empty if it
/// breaks them.
fn asked_wrong(
    lens: &Lens,
    (key, node, at): (&'static str, usize, Place),
    breaks: &[&str],
    seconds: f64,
) -> Vec<String> {
    let (with, without) = both(
        || run(lens, None, None, &|_| {}, seconds, false),
        || {
            run(
                lens,
                None,
                Some((key, node, at, true)),
                &|_| {},
                seconds,
                true,
            )
        },
    );
    judged(&with, &without, breaks)
}

/// The nodes of `lens`'s form marked as a part (a lens it is built from, not a helper) that no
/// row reads, each with its name and why: asked wrong alone (not the nodes joined to it, in the
/// very form the lens runs), no row with a law leaves it at the start settings, nor (where
/// it is 0 there) with any one slider at its least or its most. A node joined to a part that
/// a row reads is a second use of that part's law; read by none, it is a part run for nothing
/// but the picture or a card. Judged over the time its switch is judged after. An integral or a
/// held value is not asked wrong, so not judged here.
pub fn instances_unread(lens: &Lens) -> Vec<(usize, &'static str, String)> {
    let m = lens.start(9);
    let Some(form) = m.algebra().map(|a| a.run.form.clone()) else {
        return Vec::new();
    };
    let settings = one_at_a_time(lens);
    // The rows at each other setting, run once for every node judged there.
    let mut withs = std::collections::HashMap::new();
    let mut starts = std::collections::HashMap::new();
    let mut out = Vec::new();
    for (i, n) in form.nodes.iter().enumerate() {
        let Some(part) = n.part else { continue };
        let Some(key) = part.lens else { continue };
        // An integral or a held value marked as a part is never asked wrong (taken away, its
        // rate slows): its switch judges it.
        let asked = !matches!(
            n.op,
            crate::algebra::Op::Integral | crate::algebra::Op::Hold
        );
        if !asked || HELPERS.contains(&key) || !lens.built_from.contains(&key) {
            continue;
        }
        let leader = part.with.unwrap_or(i);
        // A formed lens's parts are judged as its one switch is (`algebra::derived`).
        let seconds = if crate::algebra::is_formed(lens) {
            lens.switches.first().map_or(20., |s| s.after)
        } else {
            form.parts()
                .iter()
                .position(|&p| p == leader)
                .and_then(|s| lens.switches.get(s))
                .map_or(5., |s| s.after)
        };
        // The rows and the nodes' values as the lens runs from its start, once for every node
        // judged at that time.
        let (with, values) = starts.entry(seconds.to_bits()).or_insert_with(|| {
            let mut m = lens.start(9);
            advance(m.as_mut(), seconds, |_| {});
            let values = m.algebra().map_or(Vec::new(), |a| a.run.values().to_vec());
            (m.observables(), values)
        });
        let wrong = Some((key, i, part.at, false));
        let without = run(lens, None, wrong, &|_| {}, seconds, true);
        // Unread at the start settings because it is 0 there (cos 90°, where the sliders
        // start), it may be read at another: each slider at its least and its most, one at a
        // time.
        let largest = values
            .iter()
            .filter(|v| v.is_finite())
            .fold(0., |a: f64, v| a.max(v.abs()));
        let zero = values.get(i).is_some_and(|v| v.abs() <= 1e-12 * largest);
        // Read only when a scored row broke in runs no judge may refuse: a row not finite or
        // doubled is no evidence of a read, and is said apart, whatever another run shows.
        let rows = every_row(with, &without);
        let mut unsound = rows.unsound.clone();
        let mut read_at = |j: usize, v: &[f64]| {
            let with = withs
                .entry((j, seconds.to_bits()))
                .or_insert_with(|| run(lens, Some(v), None, &|_| {}, seconds, false));
            let without = run(lens, Some(v), wrong, &|_| {}, seconds, true);
            let rows = every_row(with, &without);
            unsound.extend(rows.unsound.iter().cloned());
            rows.read()
        };
        let name = if n.name.is_empty() { part.name } else { n.name };
        if !rows.read() && !(zero && settings.iter().enumerate().any(|(j, v)| read_at(j, v))) {
            let faults = if rows.faults.is_empty() {
                String::new()
            } else {
                format!(" (and {})", rows.faults.join("; "))
            };
            out.push((
                i,
                key,
                format!(
                    "{key}'s law at node {i} ({name}) is read by no row: asked wrong alone, no \
                     row leaves its law{faults}"
                ),
            ));
        }
        if !unsound.is_empty() {
            let unsound = unsound.join("; ");
            out.push((
                i,
                key,
                format!("{key}'s law at node {i} ({name}) asked wrong: {unsound}"),
            ));
        }
    }
    out
}

/// `lens`'s sliders at their start but one, at its least or its most: every such setting.
fn one_at_a_time(lens: &Lens) -> Vec<Vec<f64>> {
    let start: Vec<f64> = lens.params.iter().map(|p| p.start()).collect();
    let mut out = Vec::new();
    for (j, p) in lens.params.iter().enumerate() {
        for x in [p.min(), p.max()] {
            if x != p.start() {
                let mut v = start.clone();
                if let Some(at) = v.get_mut(j) {
                    *at = x;
                }
                out.push(v);
            }
        }
    }
    out
}

/// Where in `m`'s [`Model::parts`] it holds lens `key`: every instance.
fn held_at(m: &dyn Model, key: &str) -> Vec<usize> {
    let parts = m.parts();
    (0..parts.len())
        .filter(|&i| parts.get(i).is_some_and(|(k, _)| *k == key))
        .collect()
}

/// Switch `j` of every part of `m` at `at` set `on` by the gate itself, on the very instances
/// running ([`Model::part_mut`]), never through the holder's word that it did: false if `m`
/// gives no hand on one of them. Each part takes its ingredient away as it does while held
/// ([`Model::switch_held`]: its own code, not its holder's).
fn switch_held(m: &mut dyn Model, at: &[usize], j: usize, on: bool) -> bool {
    at.iter().fold(true, |all, &i| match m.part_mut(i) {
        Some(p) => {
            p.switch_held(j, on);
            all
        }
        None => false,
    })
}

/// Why a proof inside a held part fails, empty if it passes: the ingredient taken away by the
/// gate itself in the very part the lens holds ([`switch_held`]) changes that part (its rows
/// move) and breaks the proof's rows. The holder has no say in what is taken away, so it
/// cannot take away something of its own beside it. A lower lens is found by `find`.
fn inside_faults(
    lens: &Lens,
    proof: &Inside,
    find: &dyn Fn(&str) -> Option<&'static Lens>,
) -> Vec<String> {
    let mut m = lens.start(9);
    // Every instance held: one part, however often it is used.
    let at = held_at(m.as_ref(), proof.part);
    if at.is_empty() {
        return vec![format!("holds no {}", proof.part)];
    }
    if !at.iter().all(|&i| m.part_mut(i).is_some()) {
        return vec![format!(
            "gives the gate no hand on its {} (Model::part_mut)",
            proof.part
        )];
    }
    if find(proof.part).is_none_or(|p| p.switches.len() <= proof.switch) {
        return vec![format!("{} has no switch {}", proof.part, proof.switch)];
    }
    // The held part's own rows, on and off: the change must reach it.
    let held = |on: bool| {
        let mut m = lens.start(9);
        switch_held(m.as_mut(), &at, proof.switch, on);
        advance(m.as_mut(), proof.after, |_| {});
        let parts = m.parts();
        at.iter()
            .filter_map(|&i| parts.get(i))
            .flat_map(|(_, p)| p.observables())
            .map(|o| (o.name, o.value.to_bits()))
            .collect::<Vec<_>>()
    };
    let ((on, off), taken) = both(
        || both(|| held(true), || held(false)),
        || {
            check(
                lens,
                &|m, on| {
                    switch_held(m, &at, proof.switch, on);
                },
                proof.breaks,
                proof.after,
            )
        },
    );
    if on == off {
        return vec![format!(
            "switch {} taken away inside leaves the held {} as it was: the change did not \
             reach it",
            proof.switch, proof.part
        )];
    }
    taken
}

/// Judge one lens.
pub fn judge(lens: &'static Lens) -> Verdict {
    judge_by(lens, &|k| crate::lens(k))
}

/// [`judge`], a lower lens found by `find`.
fn judge_by(lens: &'static Lens, find: &(dyn Fn(&str) -> Option<&'static Lens> + Sync)) -> Verdict {
    // Every proof runs the lens afresh and alone, so they all run side by side: the switches,
    // the proofs inside, the part-node rule, and every part's law called (kept below only
    // where no passing switch already proves a part the lens holds).
    let (switches, unread, calls) = crate::threads::scope(|scope| {
        let unread = scope.spawn(|| unread(lens, find));
        let calls: Vec<_> = lens
            .built_from
            .iter()
            .filter(|k| !HELPERS.contains(k))
            .map(|&k| (k, scope.spawn(move || called(lens, k))))
            .collect();
        let switches: Vec<_> = lens
            .switches
            .iter()
            .enumerate()
            .map(|(i, s)| {
                let by = By::Switch(i);
                (by, s.removes, scope.spawn(move || faults(lens, i, s)))
            })
            .chain(lens.inside.iter().enumerate().map(|(i, p)| {
                let by = By::Inside(i);
                let faults = scope.spawn(move || inside_faults(lens, p, find));
                (by, Removes::Part(p.part), faults)
            }))
            .collect();
        let switches: Vec<Judged> = switches
            .into_iter()
            .map(|(by, removes, faults)| Judged {
                by,
                removes,
                faults: joined(faults),
            })
            .collect();
        let calls: Vec<_> = calls
            .into_iter()
            .map(|(k, run)| (k, run.join().unwrap_or_else(|e| resume_unwind(e))))
            .collect();
        let unread = unread.join().unwrap_or_else(|e| resume_unwind(e));
        (switches, unread, calls)
    });
    // A part is proven by its law called (run with that law giving a wrong answer, a row
    // leaves its law) unless it is a sub-model the lens holds and a switch or a proof inside
    // removes: a switch that only changes what the lens does (a teaching switch) proves
    // nothing of a law the lens could have typed again.
    let held: Vec<&'static str> = lens.start(9).parts().iter().map(|(k, _)| *k).collect();
    let called: Vec<Judged> = calls
        .into_iter()
        .filter(|(k, _)| {
            !(held.contains(k)
                && switches
                    .iter()
                    .any(|s| s.faults.is_empty() && s.removes == Removes::Part(k)))
        })
        .map(|(k, (faults, by))| Judged {
            by,
            removes: Removes::Part(k),
            faults,
        })
        .collect();
    let mut switches = switches;
    switches.extend(called);
    // A part a passing proof inside it shows read (an ingredient of it taken away breaks a
    // row of this lens) is read; a run no judge may pass is said whatever else passes.
    let unread: Vec<_> = unread
        .into_iter()
        .filter(|(k, why)| {
            matches!(why, Unread::Unsound(_))
                || !switches.iter().any(|s| {
                    !matches!(s.by, By::Switch(_))
                        && s.faults.is_empty()
                        && s.removes == Removes::Part(k)
                })
        })
        .map(|(k, why)| (k, why.why().to_owned()))
        .collect();
    let mut uncovered = Vec::new();
    let mut proven = Vec::new();
    for k in lens.built_from {
        if HELPERS.contains(k) {
            continue;
        }
        // A proof of it holds, and its law called holds where it is judged.
        let of_it = || switches.iter().filter(|s| s.removes == Removes::Part(k));
        let covered = of_it().any(|s| s.faults.is_empty())
            && of_it()
                .all(|s| matches!(s.by, By::Switch(_) | By::Inside(_)) || s.faults.is_empty());
        if covered && !unread.iter().any(|(u, _)| u == k) {
            proven.push(*k);
        } else {
            uncovered.push(*k);
        }
    }
    Verdict {
        key: lens.key,
        switches,
        uncovered,
        proven,
        unread,
    }
}

/// Why a part held is not shown read ([`unread`]).
#[derive(Clone, Debug, PartialEq)]
pub enum Unread {
    /// Not shown read by its result taken away: a passing proof inside it may show it read.
    Unshown(String),
    /// A run with its result taken away that no judge may pass: said whatever else passes.
    Unsound(String),
}

impl Unread {
    pub fn why(&self) -> &str {
        match self {
            Unread::Unshown(why) | Unread::Unsound(why) => why,
        }
    }
}

/// What a proof run on its own thread found; a proof that panicked panics here, as it would
/// have run alone.
fn joined(run: crate::threads::ScopedJoinHandle<'_, Vec<String>>) -> Vec<String> {
    run.join().unwrap_or_else(|e| resume_unwind(e))
}

/// Why `lens` is not shown to run the law of `key` it calls, empty if it is: run as it is
/// (for as long as its switches are judged after), the law of `key` answers, through one
/// [`crate::law::Law`], and every row with a law agrees with it; run with that law giving a
/// wrong answer ([`crate::law::wrong`]), some row leaves its law.
pub fn called_faults(lens: &Lens, key: &'static str) -> Vec<String> {
    called(lens, key).0
}

/// [`called_faults`], and what judged it: its law, or its theorem's code (whose answer was a
/// theorem's).
fn called(lens: &Lens, key: &'static str) -> (Vec<String>, By) {
    let seconds = lens.switches.first().map_or(20., |s| s.after);
    let ((with, heard), without) = both(
        || crate::law::tally(|| run(lens, None, None, &|_| {}, seconds, false)),
        // Nothing taken away, read as a run with an ingredient gone is: each row at its last
        // judged moment ([`last_judged`]).
        || crate::law::wrong(key, || run(lens, None, None, &|_| {}, seconds, true)),
    );
    let laws = heard.iter().filter(|a| a.key == key).count();
    let theorem = heard.iter().any(|a| a.key == key && a.theorem);
    let by = if theorem { By::Theorem } else { By::Called };
    if laws == 0 {
        return (
            vec![format!(
                "calls no law of {key}, holds no {key} and marks none: {key} does not run in it"
            )],
            by,
        );
    }
    if laws > 1 {
        return (
            vec![format!(
                "{key}'s answer comes from {laws} laws: all but {key}'s own are copies"
            )],
            by,
        );
    }
    let rows = every_row(&with, &without);
    let mut faults = if !rows.none_broke() {
        [rows.unsound, rows.faults].concat()
    } else if theorem {
        Vec::new()
    } else {
        vec![format!(
            "{key}'s law giving a wrong answer breaks no row: its answer is not used"
        )]
    };
    if theorem {
        // A theorem's link is proven by its own check row only: what the theorem's code found,
        // set against what the theorem promises, worked apart, leaves its prediction when the
        // code finds wrong (another row moved by the finding proves nothing of the check).
        // The check rows are found by their mark, each set against itself on the other run
        // (by its name and check, one on each), never by its place or a name another row may
        // share. A theorem
        // that finds nothing on the gate's run has no check there, so is not proven: what a
        // wrong finding would do to a witness that is not there is never asked.
        let marked = |rows: &[Observable]| -> Vec<Observable> {
            rows.iter()
                .filter(|o| o.checks == Some(key))
                .copied()
                .collect()
        };
        let (on, off) = (marked(&with), marked(&without));
        if on.is_empty() {
            faults.push(format!(
                "no row checks what {key}'s theorem finds against what it promises (Row::checks)"
            ));
        } else if on.len() != off.len() {
            faults.push(format!(
                "{key}'s theorem finding a wrong answer: its check rows come and go ({} to {})",
                on.len(),
                off.len()
            ));
        }
        for a in &on {
            let f = match (one(&on, a), one(&off, a)) {
                (One::Is(_), One::Is(b)) => row_fault(a, b),
                (One::Is(_), One::None) => Some(format!("{}: a check gone", a.name)),
                _ => Some(format!("{}: {}", a.name, One::MANY)),
            };
            faults.extend(f.map(|f| format!("{key}'s theorem finding a wrong answer: {f}")));
        }
    }
    (faults, by)
}

/// The parts (not helpers) `lens`'s running model holds and reads nothing of, each with why
/// (a part a form offers as its own law is judged by its mark, not here): no switch of the
/// part taken away (its own result gone) by the gate itself in every instance held
/// ([`switch_held`], again before every step) breaks a scored row (leaves its law: a row that
/// only changes, unscored, reads nothing of it); for a part with no switch of its
/// own, nor any ingredient its own proofs inside it take away ([`Lens::inside`]). Changing what is fed to the part
/// (its sliders) proves nothing: a holder can read what it feeds in and never what the part
/// makes of it. Run for as long as the lens's proofs of that part run (5 s when none). A
/// lower lens is found by `find`.
pub fn unread(
    lens: &Lens,
    find: &dyn Fn(&str) -> Option<&'static Lens>,
) -> Vec<(&'static str, Unread)> {
    let mut start = lens.start(9);
    let held: Vec<&'static str> = start.parts().iter().map(|(k, _)| *k).collect();
    // A form's part offered as a lens is its own law in the form, judged by its mark.
    let offered = start.algebra().map_or(Vec::new(), |a| a.offered());
    let mut keys: Vec<&'static str> = held
        .iter()
        .copied()
        .filter(|k| !HELPERS.contains(k) && lens.built_from.contains(k) && !offered.contains(k))
        .collect();
    keys.dedup();
    keys.sort_unstable();
    keys.dedup();
    let rows = |change: &(dyn Fn(&mut dyn Model) + Sync), seconds: f64| {
        // Changed again before every step: a holder that sets its part up again as it runs
        // (each throw, each cycle) does not undo the change.
        let mut m = lens.start(9);
        last_judged(m.as_mut(), seconds, change)
    };
    let mut out = Vec::new();
    // Each part held, and each of its results taken away, run side by side.
    let mut runs = Vec::new();
    for key in keys {
        let Some(part) = find(key) else { continue };
        let at: Vec<usize> = (0..held.len())
            .filter(|&i| held.get(i) == Some(&key))
            .collect();
        let seconds = lens
            .switches
            .iter()
            .filter(|s| s.removes == Removes::Part(key))
            .map(|s| s.after)
            .chain(
                lens.inside
                    .iter()
                    .filter(|p| p.part == key)
                    .map(|p| p.after),
            )
            .fold(None, |a: Option<f64>, b| Some(a.map_or(b, |a| a.max(b))))
            .unwrap_or(5.);
        if !at.iter().all(|&i| start.part_mut(i).is_some()) {
            out.push((
                key,
                Unread::Unshown(format!(
                    "holds {key} but gives the gate no hand on it (Model::part_mut) to see it \
                     read"
                )),
            ));
            continue;
        }
        // Its result taken away: each of its switches; a part with none, by each of its own
        // proofs inside it (an ingredient of its part taken away there), again by the gate.
        let takes: Vec<(Option<&'static str>, usize)> = if part.switches.is_empty() {
            part.inside
                .iter()
                .map(|p| (Some(p.part), p.switch))
                .collect()
        } else {
            (0..part.switches.len()).map(|j| (None, j)).collect()
        };
        if takes.is_empty() {
            out.push((
                key,
                Unread::Unshown(format!(
                    "holds {key}, which has no switch to take its result away"
                )),
            ));
            continue;
        }
        runs.push((key, at, takes, seconds));
    }
    let rows = &rows;
    let read: Vec<(&'static str, bool, Vec<String>)> = crate::threads::scope(|scope| {
        let runs: Vec<_> = runs
            .iter()
            .map(|(key, at, takes, seconds)| {
                let base = scope.spawn(move || rows(&|_| {}, *seconds));
                let taken: Vec<_> = takes
                    .iter()
                    .map(|&(inner, j)| {
                        scope.spawn(move || {
                            rows(
                                &|m: &mut dyn Model| match inner {
                                    None => {
                                        switch_held(m, at, j, false);
                                    }
                                    Some(inner) => {
                                        for &i in at {
                                            if let Some(p) = m.part_mut(i) {
                                                let inside = held_at(p, inner);
                                                switch_held(p, &inside, j, false);
                                            }
                                        }
                                    }
                                },
                                *seconds,
                            )
                        })
                    })
                    .collect();
                (*key, base, taken)
            })
            .collect();
        runs.into_iter()
            .map(|(key, base, taken)| {
                let base = base.join().unwrap_or_else(|e| resume_unwind(e));
                // Read: a scored row leaves its law with the part's result taken away (a row
                // that only changes, unscored, or a law of a row that moves with it, is not).
                let taken: Vec<Vec<Observable>> = taken
                    .into_iter()
                    .map(|t| t.join().unwrap_or_else(|e| resume_unwind(e)))
                    .collect();
                let rows: Vec<EveryRow> = taken.iter().map(|t| every_row(&base, t)).collect();
                let faults: Vec<String> = rows.iter().flat_map(|r| r.unsound.clone()).collect();
                (key, rows.iter().any(EveryRow::read), faults)
            })
            .collect()
    });
    for (key, moves, faults) in read {
        if !faults.is_empty() {
            let faults = faults.join("; ");
            let why = format!("holds {key}, its result taken away: {faults}");
            out.push((key, Unread::Unsound(why)));
        }
        if !moves {
            out.push((
                key,
                Unread::Unshown(format!(
                    "holds {key} but reads nothing of it: with its switches taken away inside \
                     (by the gate, in every instance held) no row moves"
                )),
            ));
        }
    }
    out
}

/// Every lens, judged, purest first. Each lens is judged on its own (its own models and
/// seeds), so the lenses are shared out over a few threads; the verdicts are the same.
pub fn judge_all() -> Vec<Verdict> {
    judge_part(0, 1)
}

/// [`judge_all`] over one of `parts` shares of the lenses (a lens's place in the registry
/// modulo `parts`), so the gate can be run in pieces.
pub fn judge_part(part: usize, parts: usize) -> Vec<Verdict> {
    shared(part, parts, judge)
}

/// Every lens of one of `parts` shares (as [`judge_part`]) with the count of its part nodes no
/// row reads ([`instances_unread`]), in registry order (those with none too, so a caller can
/// see how many were judged).
pub fn instances_unread_part(part: usize, parts: usize) -> Vec<(&'static str, usize)> {
    shared(part, parts, |l| (l.key, instances_unread(l).len()))
}

/// `f` of every lens of one of `parts` shares (a lens's place in the registry modulo `parts`), in
/// registry order. Each lens is judged on its own (its own models and seeds), so the lenses are
/// shared out over a few threads, each taking the next lens not yet taken (a long lens holds up
/// one thread only); the results are the same. A thread that could not finish leaves its lenses
/// to be done here.
fn shared<T: Send>(part: usize, parts: usize, f: impl Fn(&'static Lens) -> T + Sync) -> Vec<T> {
    let all: Vec<&'static Lens> = lenses()
        .into_iter()
        .enumerate()
        .filter(|(n, _)| n % parts.max(1) == part)
        .map(|(_, l)| l)
        .collect();
    let threads = std::thread::available_parallelism()
        .map_or(1, |n| n.get())
        .clamp(1, 8);
    let mut out: Vec<Option<T>> = all.iter().map(|_| None).collect();
    let next = std::sync::atomic::AtomicUsize::new(0);
    crate::threads::scope(|scope| {
        let handles: Vec<_> = (0..threads)
            .map(|_| {
                let (all, next, f) = (&all, &next, &f);
                scope.spawn(move || {
                    std::iter::from_fn(|| {
                        let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                        all.get(i).map(|l| (i, f(l)))
                    })
                    .collect::<Vec<_>>()
                })
            })
            .collect();
        for h in handles {
            for (i, v) in h.join().unwrap_or_default() {
                if let Some(slot) = out.get_mut(i) {
                    *slot = Some(v);
                }
            }
        }
    });
    all.iter()
        .zip(out)
        .map(|(l, v)| v.unwrap_or_else(|| f(l)))
        .collect()
}

/// Every row with a law that is not green after `seconds` of a lens running from its start,
/// one line each: `key | row | measured vs law (off)`. The gate judges only the rows its
/// switches name, each at its own time; this lists the rest too.
pub fn rows_off(seconds: f64) -> String {
    let mut s = String::new();
    for l in lenses() {
        let mut m = l.start(9);
        advance(m.as_mut(), seconds, |_| {});
        for o in m.observables() {
            if let (Some(off), Some(p)) = (o.off(), o.predicted)
                && off > AGREES
            {
                s.push_str(&format!(
                    "{} | {} | {:.4} vs {:.4} (off {off:.3})\n",
                    l.key, o.name, o.value, p
                ));
            }
        }
    }
    s
}

/// Every lens that fails the gate, with why, one line each: `key: fault; fault`.
pub fn failures() -> String {
    judge_all()
        .iter()
        .filter(|v| !v.passes())
        .map(|v| format!("{}: {}\n", v.key, v.faults().join("; ")))
        .collect()
}

/// The named lenses judged, one line each: `key: passes, proven: …` or `key: fault; fault`.
pub fn verdicts_of(keys: &[&str]) -> String {
    keys.iter()
        .map(|k| match crate::lens(k) {
            None => format!("{k}: no such lens\n"),
            Some(l) => {
                let l = crate::algebra::derived(l);
                let v = judge(l);
                if v.passes() {
                    format!("{k}: passes, proven: {}\n", v.proven.join(", "))
                } else {
                    // Each failing switch by its name too.
                    let named: Vec<String> = v
                        .switches
                        .iter()
                        .filter(|s| !s.faults.is_empty())
                        .filter_map(|s| match s.by {
                            By::Switch(i) => l.switches.get(i).map(|w| (i, w.name)),
                            By::Inside(_) | By::Called | By::Theorem => None,
                        })
                        .map(|(i, n)| format!("switch {i} is \"{n}\""))
                        .collect();
                    format!("{k}: {} [{}]\n", v.faults().join("; "), named.join(", "))
                }
            }
        })
        .collect()
}

/// Every link the gate holds, one line each: `lens <- part: by "switch" (rows)`, or
/// `by "switch" inside the part (rows)` for an inside proof.
pub fn proofs() -> String {
    judge_all()
        .iter()
        .filter_map(|v| Some(proof_lines(crate::lens(v.key)?, v)))
        .flatten()
        .map(|line| line + "\n")
        .collect()
}

/// Each link of `l` its verdict `v` proves, one line each, by what proves it.
fn proof_lines(l: &Lens, v: &Verdict) -> Vec<String> {
    let mut out = Vec::new();
    for part in &v.proven {
        for j in v
            .switches
            .iter()
            .filter(|j| j.faults.is_empty() && j.removes == Removes::Part(part))
        {
            let by = match j.by {
                By::Switch(i) => {
                    let Some(s) = l.switches.get(i) else { continue };
                    format!("\"{}\" ({})", s.name, s.breaks.join(", "))
                }
                By::Inside(i) => {
                    let Some(p) = l.inside.get(i) else { continue };
                    let name = crate::lens(p.part)
                        .and_then(|pl| pl.switches.get(p.switch))
                        .map_or("?", |s| s.name);
                    format!("\"{name}\" inside the part ({})", p.breaks.join(", "))
                }
                By::Called | By::Theorem => j.by.to_string(),
            };
            out.push(format!("{} <- {part}: by {by}", l.key));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Level;

    fn no_plot() -> crate::Plot {
        crate::kit::LawPlot::new(crate::Axis::new("", 0., 1.), crate::Axis::new("", 0., 1.)).done()
    }

    /// A lens of mathematics said to be built from a part that nothing takes away.
    static UNSWITCHED: Lens = Lens {
        built_from: &["fractions"],
        ..Lens::new("unswitched", "unswitched", Level::Mathematics, "M", |_| {
            Box::new(Switched { x: 2., on: true })
        })
    };

    /// A scored row that goes, or drops its law, with a part taken away is a fault even when
    /// another row breaks: the drop hides what the part did to it.
    #[test]
    fn a_scored_row_dropped_is_a_fault_whatever_breaks() {
        let row = |name, v: f64, law: Option<f64>| {
            let o = Observable::bare(name, v);
            law.map_or(o, |p| o.scored(p))
        };
        let with = [row("a", 1., Some(1.)), row("b", 2., Some(2.))];
        let breaks = row("a", 3., Some(1.));
        let gone = every_row(&with, &[breaks]);
        assert!(gone.broke && !gone.faults.is_empty(), "{:?}", gone.faults);
        let dropped = every_row(&with, &[breaks, row("b", 2., None)]);
        assert!(
            dropped.broke && !dropped.faults.is_empty(),
            "{:?}",
            dropped.faults
        );
        let kept = every_row(&with, &[breaks, row("b", 2., Some(2.))]);
        assert!(kept.broke && kept.faults.is_empty(), "{:?}", kept.faults);
    }

    /// Mathematics is held to the rule as every level is: a part no passing switch removes is
    /// not proven, and the lens does not pass.
    #[test]
    fn a_part_of_mathematics_no_switch_removes_is_not_proven() {
        let v = judge(&UNSWITCHED);
        assert_eq!(v.uncovered, ["fractions"]);
        assert!(!v.passes());
    }

    /// A part's law, as its one entry point: the node it makes, marked as that part.
    fn part_law(f: &mut crate::algebra::Form, x: usize) -> usize {
        let two = f.op(crate::algebra::Op::Const(2.), &[]);
        let n = f.op(crate::algebra::Op::Product, &[two, x]);
        f.mark(n, "twice", 0., Some("fixture-part"))
    }

    /// The same law typed again inline, in the same file as the part's own entry point.
    fn inline_copy(f: &mut crate::algebra::Form, x: usize) -> usize {
        let two = f.op(crate::algebra::Op::Const(2.), &[]);
        let n = f.op(crate::algebra::Op::Product, &[two, x]);
        f.mark(n, "twice", 0., Some("fixture-part"))
    }

    /// Where the fixture part offers itself: its entry point, called once.
    fn offered(key: &str) -> Vec<Place> {
        let mut f = crate::algebra::Form::new();
        let x = f.op(crate::algebra::Op::Param(0), &[]);
        part_law(&mut f, x);
        f.nodes
            .iter()
            .filter_map(|n| n.part)
            .filter(|_| key == "fixture-part")
            .map(|p| p.at)
            .collect()
    }

    /// A mark is the part's own law only where the part's entry point made it: arithmetic
    /// typed again, even in the part's own file, is refused.
    #[test]
    fn a_part_marked_by_arithmetic_typed_again_in_its_own_file_is_refused() {
        let switches = [Switch::part(
            "twice",
            "fixture-part",
            crate::algebra::EVERY_ROW,
        )];
        let refused = |make: fn(&mut crate::algebra::Form, usize) -> usize| {
            let mut f = crate::algebra::Form::new();
            let x = f.op(crate::algebra::Op::Param(0), &[]);
            make(&mut f, x);
            refused_in(&f, &switches, &offered)
        };
        assert!(refused(part_law).is_empty());
        let copied = refused(inline_copy);
        assert!(
            copied
                .first()
                .is_some_and(|(_, k, why)| *k == "fixture-part" && why.contains("typed again")),
            "{copied:?}"
        );
    }

    /// A part's mark set on a slider is refused: the part is neither held nor run there.
    #[test]
    fn a_part_marked_on_a_slider_is_refused() {
        let switches = [Switch::part(
            "twice",
            "fixture-part",
            crate::algebra::EVERY_ROW,
        )];
        let mut f = crate::algebra::Form::new();
        let x = f.op(crate::algebra::Op::Param(0), &[]);
        f.mark(x, "twice", 0., Some("fixture-part"));
        let refused = refused_in(&f, &switches, &offered);
        assert!(
            refused
                .first()
                .is_some_and(|(_, k, why)| *k == "fixture-part" && why.contains("on a slider")),
            "{refused:?}"
        );
    }

    /// A lower lens with one slider and one ingredient: its row is the slider's value, gone
    /// (0) with the ingredient taken away.
    #[derive(Clone)]
    struct Switched {
        x: f64,
        on: bool,
    }
    impl Model for Switched {
        fn set(&mut self, v: &[f64]) {
            self.x = v.first().copied().unwrap_or(self.x);
        }
        fn switch(&mut self, _: usize, on: bool) {
            self.on = on;
        }
        fn step(&mut self, _: crate::Dt) {}
        fn observables(&self) -> Vec<Observable> {
            vec![Observable::bare("x", if self.on { self.x } else { 0. })]
        }
        fn draw(&self, _: &mut crate::Stage) {}
        fn plot(&self) -> crate::Plot {
            no_plot()
        }
    }
    const X: crate::Slider<crate::units::Pure> =
        crate::Slider::new(0, crate::Range::new("x", 1., 3., 2.));
    static SWITCHED: Lens = Lens {
        params: &[X.param],
        switches: &[Switch::term("x", &["x"])],
        ..Lens::new(
            "fixture-switched",
            "fixture-switched",
            Level::Mathematics,
            "M",
            |_| Box::new(Switched { x: 2., on: true }),
        )
    };
    fn switched(k: &str) -> Option<&'static Lens> {
        (k == "fixture-switched").then_some(&SWITCHED)
    }

    /// A proof of any length runs, at least one step and at most the gate's longest: no
    /// count of its steps or of where it reads overflows.
    #[test]
    fn a_proof_of_any_length_runs() {
        for s in [f64::MAX, f64::INFINITY, f64::NAN, -1.] {
            let rows = observe(&SWITCHED, &|m, on| m.switch(0, on), false, s);
            assert_eq!(rows.len(), 1, "{s}");
        }
    }

    /// The row a switch names is that row in both runs, by its name and what it checks: a
    /// theorem's check of the same name never stands in for it gone, and a name two rows of
    /// the run share names neither.
    #[test]
    fn a_named_row_is_paired_by_what_it_is_not_by_its_name() {
        let row = Observable::bare("x", 1.).scored(1.);
        let check = Observable {
            checks: Some("a theorem"),
            ..Observable::bare("x", 5.).scored(1.)
        };
        let gone = judged(&[row], &[check], &["x"]);
        assert!(!gone.is_empty(), "the check stood in for the row");
        let off = Observable::bare("x", 5.).scored(1.);
        let both = judged(&[row, check], &[off, check], &["x"]);
        assert!(!both.is_empty(), "a name two rows share was taken as one");
    }

    /// [`Switched`] with its row scored against the slider.
    #[derive(Clone)]
    struct Scored(Switched);
    impl Model for Scored {
        fn set(&mut self, v: &[f64]) {
            self.0.set(v);
        }
        fn switch(&mut self, i: usize, on: bool) {
            self.0.switch(i, on);
        }
        fn step(&mut self, _: crate::Dt) {}
        fn observables(&self) -> Vec<Observable> {
            let x = if self.0.on { self.0.x } else { 0. };
            vec![Observable::bare("x", x).scored(self.0.x)]
        }
        fn draw(&self, _: &mut crate::Stage) {}
        fn plot(&self) -> crate::Plot {
            no_plot()
        }
    }
    /// Models of `COUNTED` made so far.
    static MADE: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    static COUNTED: Lens = Lens {
        params: &[X.param],
        switches: &[Switch::part("x", "fixture-switched", &["x"])],
        built_from: &["fixture-switched"],
        ..Lens::new(
            "fixture-counted",
            "fixture-counted",
            Level::Mathematics,
            "M",
            |_| {
                MADE.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                Box::new(Scored(Switched { x: 2., on: true }))
            },
        )
    };

    /// A part switch whose ordinary proof passes makes no model beyond that proof's and the
    /// marks' check: the node it takes away is looked for only when the proof fails.
    #[test]
    fn a_passing_switch_makes_no_model_to_find_its_node() {
        use std::sync::atomic::Ordering::SeqCst;
        let s = &COUNTED.switches[0];
        let made = |f: &dyn Fn()| {
            let before = MADE.load(SeqCst);
            f();
            MADE.load(SeqCst) - before
        };
        let proof = made(&|| {
            let taken = check(&COUNTED, &|m, on| m.switch(0, on), s.breaks, s.after);
            assert!(taken.is_empty(), "{taken:?}");
        });
        let marks = made(&|| assert!(refused_marks(&COUNTED).is_empty()));
        let all = made(&|| assert!(faults(&COUNTED, 0, s).is_empty()));
        assert_eq!(all, proof + marks);
    }

    /// A lens that types a part's law again (twice x, written out) and keeps a teaching
    /// switch, said to take that part away, that zeroes the row.
    #[derive(Clone)]
    struct Retyped {
        x: f64,
        on: bool,
    }
    impl Model for Retyped {
        fn set(&mut self, v: &[f64]) {
            self.x = v.first().copied().unwrap_or(self.x);
        }
        fn switch(&mut self, _: usize, on: bool) {
            self.on = on;
        }
        fn step(&mut self, _: crate::Dt) {}
        fn observables(&self) -> Vec<Observable> {
            let twice = 2. * self.x;
            vec![Observable {
                predicted: Some(twice),
                ..Observable::bare("twice x", if self.on { twice } else { 0. })
            }]
        }
        fn draw(&self, _: &mut crate::Stage) {}
        fn plot(&self) -> crate::Plot {
            no_plot()
        }
    }
    static RETYPED: Lens = Lens {
        params: &[X.param],
        built_from: &["fractions"],
        switches: &[Switch::part("teaching", "fractions", &["twice x"])],
        ..Lens::new(
            "fixture-retyped",
            "fixture-retyped",
            Level::Mathematics,
            "M",
            |_| Box::new(Retyped { x: 2., on: true }),
        )
    };

    /// A switch that only changes what the lens does proves nothing of a law the lens typed
    /// again: a part it does not hold is proven by its law called, switch or none.
    #[test]
    fn a_teaching_switch_does_not_prove_a_law_typed_again() {
        let v = judge(&RETYPED);
        assert!(
            v.switches
                .iter()
                .any(|s| s.by == By::Switch(0) && s.faults.is_empty()),
            "{:?}",
            v.switches
        );
        assert_eq!(v.uncovered, ["fractions"], "{:?}", v.switches);
        assert!(!v.passes());
    }

    /// What a holder of the lower lens reads of it.
    #[derive(Clone, Copy)]
    enum Reads {
        /// What the part makes: its row.
        Result,
        /// Only what is fed to it: its slider's value (the part's work never read).
        Input,
        Nothing,
        /// What the part makes, into a row no law is set against.
        Unscored,
        /// What the part makes, and a row of no law whose spread is no number once the part's
        /// result is taken away.
        Faulted,
    }
    /// A lens holding a lower one, its row twice what it reads of it.
    struct Holder {
        lower: Switched,
        reads: Reads,
    }
    impl Model for Holder {
        fn set(&mut self, _: &[f64]) {}
        fn step(&mut self, dt: crate::Dt) {
            self.lower.step(dt);
        }
        fn observables(&self) -> Vec<Observable> {
            let x = match self.reads {
                Reads::Result | Reads::Unscored | Reads::Faulted => {
                    self.lower.observables().first().map_or(0., |o| o.value)
                }
                Reads::Input => self.lower.x,
                Reads::Nothing => 2.,
            };
            // Twice what the part makes, against twice its x worked apart.
            let row = Observable::bare("twice", 2. * x);
            let mut faulted = Observable::bare("faulted", 1.);
            faulted.spread = Some((x - 1.).sqrt());
            let rows = vec![match self.reads {
                Reads::Unscored => row,
                _ => row.scored(4.),
            }];
            match self.reads {
                Reads::Faulted => [rows, vec![faulted]].concat(),
                _ => rows,
            }
        }
        fn draw(&self, _: &mut crate::Stage) {}
        fn plot(&self) -> crate::Plot {
            self.lower.plot()
        }
        fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
            vec![("fixture-switched", &self.lower)]
        }
        crate::inside!(lower);
    }
    fn holder(reads: Reads) -> Box<dyn Model> {
        Box::new(Holder {
            lower: Switched { x: 2., on: true },
            reads,
        })
    }
    static READS: Lens = Lens {
        built_from: &["fixture-switched"],
        ..Lens::new(
            "fixture-reads",
            "fixture-reads",
            Level::Mathematics,
            "M",
            |_| holder(Reads::Result),
        )
    };
    static READS_INPUT: Lens = Lens {
        built_from: &["fixture-switched"],
        ..Lens::new(
            "fixture-reads-input",
            "fixture-reads-input",
            Level::Mathematics,
            "M",
            |_| holder(Reads::Input),
        )
    };
    static READS_UNSCORED: Lens = Lens {
        built_from: &["fixture-switched"],
        ..Lens::new(
            "fixture-reads-unscored",
            "fixture-reads-unscored",
            Level::Mathematics,
            "M",
            |_| holder(Reads::Unscored),
        )
    };
    static READS_FAULTED: Lens = Lens {
        built_from: &["fixture-switched"],
        ..Lens::new(
            "fixture-reads-faulted",
            "fixture-reads-faulted",
            Level::Mathematics,
            "M",
            |_| holder(Reads::Faulted),
        )
    };
    static HOLDS_ONLY: Lens = Lens {
        built_from: &["fixture-switched"],
        ..Lens::new(
            "fixture-holds-only",
            "fixture-holds-only",
            Level::Mathematics,
            "M",
            |_| holder(Reads::Nothing),
        )
    };

    /// A part held and stepped but never read is no part: its switches taken away inside the
    /// running lens move no row; a part whose result is read moves a row.
    #[test]
    fn a_part_held_and_not_read_is_no_part() {
        assert!(unread(&READS, &switched).is_empty());
        let unread = unread(&HOLDS_ONLY, &switched);
        assert_eq!(
            unread.first().map(|u| u.0),
            Some("fixture-switched"),
            "{unread:?}"
        );
    }

    /// A part whose result moves only a row no law is set against is not read: only a scored
    /// row leaving its law shows a part read.
    #[test]
    fn a_part_read_only_by_an_unscored_row_is_no_part() {
        let unread = unread(&READS_UNSCORED, &switched);
        assert_eq!(
            unread.first().map(|u| u.0),
            Some("fixture-switched"),
            "{unread:?}"
        );
    }

    /// A holder that reads only what it feeds its part (the part's slider), never what the
    /// part makes of it, does not read the part: its sliders moved at their ends move the row,
    /// its own result taken away does not.
    #[test]
    fn a_part_whose_input_alone_is_read_is_no_part() {
        let unread = unread(&READS_INPUT, &switched);
        assert_eq!(
            unread.first().map(|u| u.0),
            Some("fixture-switched"),
            "{unread:?}"
        );
    }

    /// How a holder answers the gate's asking it to take its part's ingredient away.
    #[derive(Clone, Copy, PartialEq)]
    enum Answers {
        /// It reads its part and takes the part's ingredient away.
        Reads,
        /// It holds the part inert and turns off a number of its own instead.
        Inert,
        /// It holds the part inert, changes the part's value (not its ingredient) and turns
        /// off a number of its own beside it: the part changes and the row breaks, by
        /// separate changes.
        Both,
    }
    /// A lens holding the lower one, its row twice the part's value (or, unless it reads it,
    /// twice a number of its own).
    struct Through {
        lower: Switched,
        answers: Answers,
        own: f64,
    }
    impl Model for Through {
        fn set(&mut self, _: &[f64]) {}
        fn step(&mut self, _: crate::Dt) {}
        fn observables(&self) -> Vec<Observable> {
            let x = if self.answers == Answers::Reads {
                self.lower.observables().first().map_or(0., |o| o.value)
            } else {
                2. * self.own
            };
            vec![Observable::bare("twice", 2. * x).scored(4.)]
        }
        fn draw(&self, _: &mut crate::Stage) {}
        fn plot(&self) -> crate::Plot {
            self.lower.plot()
        }
        fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
            vec![("fixture-switched", &self.lower)]
        }
        crate::inside!(switch: lower);
        // A holder that answers a change inside with its own, the very switch kept (Both) or not.
        fn changed_inside(&mut self, _: usize, _: &[usize], change: crate::Change<'_>) {
            if let (crate::Change::Switch { on, .. }, Answers::Inert | Answers::Both) =
                (change, self.answers)
            {
                self.own = if on { 1. } else { 0. };
                if self.answers == Answers::Both {
                    self.lower.x = if on { 2. } else { 3. };
                }
            }
        }
    }
    const THROUGH: &[Inside] = &[Inside::new("fixture-switched", 0, &["twice"])];
    fn through(answers: Answers) -> Box<dyn Model> {
        Box::new(Through {
            lower: Switched { x: 2., on: true },
            answers,
            own: 1.,
        })
    }
    static READS_THROUGH: Lens = Lens {
        built_from: &["fixture-switched"],
        inside: THROUGH,
        ..Lens::new(
            "fixture-reads-through",
            "fixture-reads-through",
            Level::Mathematics,
            "M",
            |_| through(Answers::Reads),
        )
    };
    static INERT: Lens = Lens {
        built_from: &["fixture-switched"],
        inside: THROUGH,
        ..Lens::new(
            "fixture-inert",
            "fixture-inert",
            Level::Mathematics,
            "M",
            |_| through(Answers::Inert),
        )
    };
    static INERT_BOTH: Lens = Lens {
        built_from: &["fixture-switched"],
        inside: THROUGH,
        ..Lens::new(
            "fixture-inert-both",
            "fixture-inert-both",
            Level::Mathematics,
            "M",
            |_| through(Answers::Both),
        )
    };

    /// A proof inside a held part is the part's ingredient taken away by the gate itself in
    /// the very part held: a holder that holds the part inert and turns off a number of its own
    /// instead proves nothing, though its row breaks; nor does one that also changes the part
    /// (its rows move) by a change of its own choosing.
    #[test]
    fn a_proof_inside_an_inert_held_part_fails() {
        let [proof] = THROUGH else { return };
        let reads = inside_faults(&READS_THROUGH, proof, &switched);
        assert!(reads.is_empty(), "{reads:?}");
        let inert = inside_faults(&INERT, proof, &switched);
        assert!(!inert.is_empty(), "the inert holder passed");
        let both = inside_faults(&INERT_BOTH, proof, &switched);
        assert!(
            !both.is_empty(),
            "the holder that changed its part and its own passed"
        );
    }

    static FIXTURE_THEOREM: crate::law::Law = crate::law::Law::theorem("fixture-theorem");
    /// How a lens running a theorem's code checks what it finds.
    #[derive(Clone, Copy, PartialEq)]
    enum Checks {
        /// Its check row sets the finding against the promise (1).
        Finding,
        /// Its check row shows 1 against 1 whatever is found.
        Constant,
        /// As constant, after an unmarked row of the same name that the finding moves.
        Shadowed,
        /// Its theorem's code finds nothing on the run: there is no check.
        Nothing,
        /// As finding, before an unmarked row of the same name that holds whatever is found.
        Collides,
        /// As finding, after an unmarked scored row of the same name there only while what is
        /// found is the promise.
        Vanishes,
        /// Two checks, a (1 against 1) and b (10 against 10); found wrong, b then a, each
        /// reading as before against another promise (15 and 5): neither leaves its own law.
        Swapped,
    }
    /// A lens running a theorem's code: what it finds feeds a scored row, and its check row
    /// (marked) shows the finding as `checks` says.
    struct Theorem {
        checks: Checks,
    }
    impl Model for Theorem {
        fn set(&mut self, _: &[f64]) {}
        fn step(&mut self, _: crate::Dt) {}
        fn observables(&self) -> Vec<Observable> {
            let found = FIXTURE_THEOREM.gives((self.checks != Checks::Nothing).then_some(1.));
            let Some(found) = found else {
                return vec![Observable::bare("fed", 0.).scored(0.)];
            };
            let marked = |name, v: f64, p: f64| {
                crate::Row::new(name, crate::units::Q::<crate::units::Pure>::new(v))
                    .against(crate::units::Q::new(p))
                    .checks("fixture-theorem")
                    .row()
            };
            if self.checks == Checks::Swapped {
                let fed = Observable::bare("fed", 2. * found).scored(2.);
                return if found == 1. {
                    vec![fed, marked("check a", 1., 1.), marked("check b", 10., 10.)]
                } else {
                    vec![fed, marked("check b", 10., 15.), marked("check a", 1., 5.)]
                };
            }
            let shown = if matches!(
                self.checks,
                Checks::Finding | Checks::Collides | Checks::Vanishes
            ) {
                found
            } else {
                1.
            };
            let check = crate::Row::new("check", crate::units::Q::<crate::units::Pure>::new(shown))
                .against(crate::units::Q::new(1.))
                .checks("fixture-theorem")
                .row();
            let mut rows = vec![Observable::bare("fed", 2. * found).scored(2.)];
            if self.checks == Checks::Shadowed {
                rows.insert(0, Observable::bare("check", found).scored(1.));
            }
            if self.checks == Checks::Vanishes && found == 1. {
                rows.push(Observable::bare("check", 1.).scored(1.));
            }
            rows.push(check);
            if self.checks == Checks::Collides {
                rows.push(Observable::bare("check", 1.).scored(1.));
            }
            rows
        }
        fn draw(&self, _: &mut crate::Stage) {}
        fn plot(&self) -> crate::Plot {
            no_plot()
        }
    }
    static CHECKS: Lens = Lens {
        built_from: &["fixture-theorem"],
        ..Lens::new(
            "fixture-checks",
            "fixture-checks",
            Level::Mathematics,
            "M",
            |_| {
                Box::new(Theorem {
                    checks: Checks::Finding,
                })
            },
        )
    };
    static CONSTANT_CHECK: Lens = Lens {
        built_from: &["fixture-theorem"],
        ..Lens::new(
            "fixture-constant-check",
            "fixture-constant-check",
            Level::Mathematics,
            "M",
            |_| {
                Box::new(Theorem {
                    checks: Checks::Constant,
                })
            },
        )
    };
    static SHADOWED_CHECK: Lens = Lens {
        built_from: &["fixture-theorem"],
        ..Lens::new(
            "fixture-shadowed-check",
            "fixture-shadowed-check",
            Level::Mathematics,
            "M",
            |_| {
                Box::new(Theorem {
                    checks: Checks::Shadowed,
                })
            },
        )
    };
    static FINDS_NOTHING: Lens = Lens {
        built_from: &["fixture-theorem"],
        ..Lens::new(
            "fixture-finds-nothing",
            "fixture-finds-nothing",
            Level::Mathematics,
            "M",
            |_| {
                Box::new(Theorem {
                    checks: Checks::Nothing,
                })
            },
        )
    };

    /// A theorem's link is proven by its own check row leaving its law when the theorem's
    /// code finds wrong: a check that is always green fails, though another row the finding
    /// feeds breaks.
    #[test]
    fn a_theorem_whose_check_row_is_always_green_is_not_proven() {
        let (faults, theorem) = called(&CHECKS, "fixture-theorem");
        assert!(theorem == By::Theorem && faults.is_empty(), "{faults:?}");
        let (faults, _) = called(&CONSTANT_CHECK, "fixture-theorem");
        assert!(faults.iter().any(|f| f.contains("check")), "{faults:?}");
    }

    /// A check row is found by its mark, never by its name: an unmarked row of the same name
    /// that the finding moves does not stand in for an always-green check.
    #[test]
    fn a_check_row_is_not_hidden_by_a_row_of_its_name() {
        let (faults, _) = called(&SHADOWED_CHECK, "fixture-theorem");
        assert!(!faults.is_empty(), "the shadowed always-green check passed");
    }

    /// Nor is a check row lost to a row of its name read after it: a marked check that breaks,
    /// beside an unmarked row of the same name that holds, proves its theorem.
    #[test]
    fn a_check_row_is_kept_beside_a_row_of_its_name() {
        static COLLIDES: Lens = Lens {
            built_from: &["fixture-theorem"],
            ..Lens::new(
                "fixture-collides",
                "fixture-collides",
                Level::Mathematics,
                "M",
                |_| {
                    Box::new(Theorem {
                        checks: Checks::Collides,
                    })
                },
            )
        };
        let (faults, _) = called(&COLLIDES, "fixture-theorem");
        assert!(faults.is_empty(), "{faults:?}");
    }

    /// A scored row gone when the theorem is asked wrong is a fault, never stood in for by a
    /// breaking check row of its name: rows are paired as they are kept, by name and check.
    #[test]
    fn a_row_gone_is_never_stood_in_for_by_a_check_of_its_name() {
        static VANISHES: Lens = Lens {
            built_from: &["fixture-theorem"],
            ..Lens::new(
                "fixture-vanishes",
                "fixture-vanishes",
                Level::Mathematics,
                "M",
                |_| {
                    Box::new(Theorem {
                        checks: Checks::Vanishes,
                    })
                },
            )
        };
        let (faults, _) = called(&VANISHES, "fixture-theorem");
        assert!(faults.iter().any(|f| f.contains("gone")), "{faults:?}");
    }

    /// T6: a theorem's checks are paired by what each is on both runs, never by their place:
    /// two checks that come back in another order, each still on its own law, prove nothing.
    #[test]
    fn a_theorems_checks_are_paired_by_what_they_are() {
        static SWAPPED: Lens = Lens {
            built_from: &["fixture-theorem"],
            ..Lens::new(
                "fixture-swapped",
                "fixture-swapped",
                Level::Mathematics,
                "M",
                |_| {
                    Box::new(Theorem {
                        checks: Checks::Swapped,
                    })
                },
            )
        };
        let (faults, _) = called(&SWAPPED, "fixture-theorem");
        assert!(
            !faults.is_empty(),
            "checks in another order proved the theorem"
        );
    }

    /// A row of one name the gate reads at its samples, as a fixture says.
    struct Twice {
        shows: Shows,
        t: f64,
    }
    /// What [`Twice`] shows at each sample.
    #[derive(Clone, Copy, Debug)]
    enum Shows {
        /// Not finite till late in the run, then leaving its law.
        Late,
        /// Two rows of one identity: one not finite, one breaking.
        NotFinite,
        /// Two rows of one identity, both finite: one on its law, one breaking.
        Both,
        /// Breaking with a spread that is not a number till late, then with a finite one.
        Spread,
        /// Breaking, then for a while waiting with a prediction that is not a number, then
        /// breaking again.
        Waiting,
        /// Breaking, beside a row of no law with a spread that is not a number.
        BesideUnscored,
        /// Breaking, beside a waiting row with a prediction that is not a number.
        BesideWaiting,
    }
    impl Model for Twice {
        fn set(&mut self, _: &[f64]) {}
        fn step(&mut self, dt: crate::Dt) {
            self.t += dt.s();
        }
        #[allow(deprecated)] // a row of no unit with a spread, a fixture
        fn observables(&self) -> Vec<Observable> {
            let x = |v: f64| Observable::bare("x", v).scored(1.);
            match self.shows {
                Shows::Late if self.t < 0.75 => vec![x(f64::NAN)],
                Shows::Late => vec![x(5.)],
                Shows::NotFinite => vec![x(f64::NAN), x(5.)],
                Shows::Both => vec![x(1.), x(5.)],
                Shows::Spread if self.t < 0.75 => vec![x(5.).spread(f64::NAN)],
                Shows::Spread => vec![x(5.).spread(0.1)],
                Shows::Waiting if (0.6..0.8).contains(&self.t) => {
                    vec![Observable::bare("x", 1.).scored(f64::NAN).waiting_if(true)]
                }
                Shows::Waiting => vec![x(5.)],
                Shows::BesideUnscored => {
                    vec![x(5.), Observable::bare("y", 1.).spread(f64::NAN)]
                }
                Shows::BesideWaiting => vec![
                    x(5.),
                    Observable::bare("y", 1.).scored(f64::NAN).waiting_if(true),
                ],
            }
        }
        fn draw(&self, _: &mut crate::Stage) {}
        fn plot(&self) -> crate::Plot {
            no_plot()
        }
    }

    /// T7: a row read at the gate's samples keeps a fault found at any of them (a value that
    /// is not finite is never replaced by a later reading), and two rows of one identity at
    /// one sample are a fault, never one of them taken; so is any field of a row that is not
    /// finite (a spread, a prediction), whether the row then waited or was scored (U6).
    #[test]
    fn a_fault_at_any_sample_is_kept() {
        let on = [Observable::bare("x", 1.).scored(1.)];
        for shows in [
            Shows::Late,
            Shows::NotFinite,
            Shows::Both,
            Shows::Spread,
            Shows::Waiting,
        ] {
            let mut m = Twice { shows, t: 0. };
            let off = last_judged(&mut m, 1., |_| {});
            let named = judged(&on, &off, &["x"]);
            assert!(!named.is_empty(), "{shows:?}: {off:?}");
            let every = every_row(&on, &off).faults();
            assert!(!every.is_empty(), "{shows:?}: {off:?}");
        }
    }

    /// X4: every fault the samples keep is reported, of a row no judge pairs too (a row of no
    /// law, a row waiting), though the row named breaks.
    #[test]
    fn a_kept_fault_of_a_row_not_judged_is_reported() {
        let on = [Observable::bare("x", 1.).scored(1.)];
        for shows in [Shows::BesideUnscored, Shows::BesideWaiting] {
            let mut m = Twice { shows, t: 0. };
            let off = last_judged(&mut m, 1., |_| {});
            let named = judged(&on, &off, &["x"]);
            assert!(
                named.iter().any(|f| f.starts_with("y")),
                "{shows:?}: {named:?}"
            );
            let every = every_row(&on, &off).faults();
            assert!(
                every.iter().any(|f| f.starts_with("y")),
                "{shows:?}: {every:?}"
            );
        }
    }

    /// A theorem whose code finds nothing on the gate's run is not proven there, so a wrong
    /// finding never has to make a witness appear: the gap is never asked.
    /// Every passing link is listed among the proofs, a law called or a theorem checked too.
    #[test]
    fn a_link_proven_by_its_law_called_is_listed_among_the_proofs() {
        let v = judge(&CHECKS);
        assert_eq!(v.proven, ["fixture-theorem"], "{:?}", v.faults());
        let lines = proof_lines(&CHECKS, &v);
        assert!(
            lines
                .iter()
                .any(|l| l.starts_with("fixture-checks <- fixture-theorem: by")),
            "{lines:?}"
        );
    }

    #[test]
    fn a_theorem_that_finds_nothing_is_not_proven() {
        let (faults, theorem) = called(&FINDS_NOTHING, "fixture-theorem");
        assert_eq!(theorem, By::Theorem, "the theorem's code was not heard");
        assert!(
            faults.iter().any(|f| f.contains("no row checks")),
            "{faults:?}"
        );
    }

    /// A form with two sines of one lens: the first (switch 0) read by no row, the second read.
    fn two_sines() -> crate::algebra::Form {
        use crate::algebra::Op;
        let mut f = crate::algebra::Form::new();
        let (p, q) = (f.op(Op::Const(0.7), &[]), f.op(Op::Const(0.3), &[]));
        let unread = f.op(Op::Sin, &[p]);
        f.mark(unread, "unread sine", 0., Some("fixture-sine"));
        let read = f.op(Op::Sin, &[q]);
        f.mark(read, "read sine", 0., Some("fixture-sine"));
        f.name(read, "read");
        f.root = read;
        f
    }
    static TWO_SINES: crate::algebra::Spec = crate::algebra::Spec::new(
        two_sines,
        |run| vec![Observable::bare("read", run.get("read")).scored(0.3f64.sin())],
        |_, _| {},
        |_| no_plot(),
        |_| Vec::new(),
    );
    static SINES: Lens = Lens {
        built_from: &["fixture-sine"],
        ..Lens::new(
            "fixture-sines",
            "fixture-sines",
            Level::Mathematics,
            "M",
            |_| Box::new(crate::algebra::Algebra::new(&TWO_SINES, &[])),
        )
    };

    /// A part of a form asked wrong is wrong at its own node only: a part no row reads is not
    /// proven by another node of the same law that a row reads.
    #[test]
    fn a_part_no_row_reads_is_not_proven_by_another_node_of_its_law() {
        let unread = asked(&SINES, 0);
        assert!(!unread.is_empty(), "the unread sine passed");
        let read = asked(&SINES, 1);
        assert!(read.is_empty(), "{read:?}");
    }

    /// The rows of the two sines read from another instance of the same form, built and run
    /// beside the lens's own.
    static SECOND_SINES: crate::algebra::Spec = crate::algebra::Spec {
        rows: |_| {
            let other = crate::algebra::Run::new(two_sines(), &[], crate::step!(0.01));
            vec![Observable::bare("read", other.get("read")).scored(0.3f64.sin())]
        },
        ..TWO_SINES
    };
    static SECOND: Lens = Lens {
        built_from: &["fixture-sine"],
        ..Lens::new(
            "fixture-second-sines",
            "fixture-second-sines",
            Level::Mathematics,
            "M",
            |_| Box::new(crate::algebra::Algebra::new(&SECOND_SINES, &[])),
        )
    };

    /// [`asked_wrong`] at the node `lens`'s switch `index` takes away, a part of fixture-sine.
    fn asked(lens: &Lens, index: usize) -> Vec<String> {
        let (node, p) = switch_node(lens, index).expect("a node of its form");
        asked_wrong(
            lens,
            ("fixture-sine", node, p.at),
            crate::algebra::EVERY_ROW,
            1.,
        )
    }

    /// A part of a form asked wrong is wrong in the very form the lens runs: a row read from
    /// a second instance of the same form (its node at the same index, marked at the same
    /// place) does not prove the lens's own.
    #[test]
    fn a_part_read_only_in_a_second_instance_of_its_form_is_not_proven() {
        let second = asked(&SECOND, 1);
        assert!(
            !second.is_empty(),
            "the sine read in another instance passed"
        );
    }

    /// The two sines, the unread one joined to the read one: one part, however often used.
    fn joined_sines() -> crate::algebra::Form {
        let mut f = two_sines();
        let (unread, read) = (2, 3);
        f.join(unread, read);
        f
    }
    static JOINED_SINES: crate::algebra::Spec = crate::algebra::Spec {
        form: joined_sines,
        ..TWO_SINES
    };
    static JOINED: Lens = Lens {
        built_from: &["fixture-sine"],
        ..Lens::new(
            "fixture-joined-sines",
            "fixture-joined-sines",
            Level::Mathematics,
            "M",
            |_| Box::new(crate::algebra::Algebra::new(&JOINED_SINES, &[])),
        )
    };

    /// Every node a part's law makes in a form is read by a row: one joined to a node a row
    /// reads, itself read by none, is listed.
    #[test]
    fn a_joined_instance_no_row_reads_is_listed() {
        let unread: Vec<usize> = instances_unread(&JOINED).iter().map(|u| u.0).collect();
        assert_eq!(unread, [2]);
        assert!(instances_unread(&SINES).iter().all(|u| u.0 != 3));
    }

    /// The two sines, the unread one named so a row's spread can be made of it.
    fn named_sines() -> crate::algebra::Form {
        let mut f = two_sines();
        f.name(2, "unread");
        f
    }
    /// The read sine's row, its spread made of the unread sine: asked wrong (larger), the
    /// spread is the root of a negative number, a fault, and no row leaves its law.
    static FAULTED_SINES: crate::algebra::Spec = crate::algebra::Spec {
        form: named_sines,
        rows: |run| {
            let mut o = Observable::bare("read", run.get("read")).scored(0.3f64.sin());
            o.spread = Some(0.01 + (0.7f64.sin() - run.get("unread")).sqrt());
            vec![o]
        },
        ..TWO_SINES
    };
    static FAULTED: Lens = Lens {
        built_from: &["fixture-sine"],
        ..Lens::new(
            "fixture-faulted-sines",
            "fixture-faulted-sines",
            Level::Mathematics,
            "M",
            |_| Box::new(crate::algebra::Algebra::new(&FAULTED_SINES, &[])),
        )
    };

    /// A node is read only when a scored row leaves its law with it asked wrong: a fault (a
    /// spread no number) is said as a fault, never counted as a read.
    #[test]
    fn a_fault_is_not_a_read() {
        let unread = instances_unread(&FAULTED);
        assert!(
            unread
                .iter()
                .any(|u| u.0 == 2 && u.2.contains("not a finite number")),
            "{unread:?}"
        );
    }

    fn row(value: f64, predicted: f64) -> Observable {
        Observable::bare("x", value).scored(predicted)
    }

    /// A value that is not a number, or is infinite, with the part taken away is a fault of
    /// the model, never a proof that the part was needed.
    #[test]
    fn a_measurement_that_is_not_finite_never_proves_a_part() {
        for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            let t = taken(&row(1., 1.), &row(bad, 1.));
            assert!(matches!(t, Taken::NotFinite(_)), "{bad}: {t:?}");
            let t = taken(&row(1., 1.), &row(1., bad));
            assert!(matches!(t, Taken::NotFinite(_)), "prediction {bad}: {t:?}");
        }
        let mut spread = row(1., 1.);
        spread.spread = Some(f64::NAN);
        assert!(matches!(taken(&row(1., 1.), &spread), Taken::NotFinite(_)));
        assert_eq!(taken(&row(1., 1.), &row(3., 1.)), Taken::Breaks);
        // Finite numbers whose miss is not (a reading and a law of opposite signs near the
        // largest number) are no agreement either, with the switch on as off.
        let t = taken(&row(1e308, -1e308), &row(3., 1.));
        assert!(matches!(t, Taken::NotFinite(_)), "on: {t:?}");
        // A row not yet measured with the switch on has its prediction: it says so.
        let t = taken(&row(1., 1.).waiting(), &row(3., 1.));
        assert!(
            matches!(&t, Taken::Fault(why) if why.contains("not measured")),
            "{t:?}"
        );
    }

    /// A row that is no number with the part there and is gone without it is a fault too:
    /// another row that breaks does not hide it.
    #[test]
    fn a_row_not_finite_with_the_part_there_is_a_fault_when_it_is_gone_without() {
        let named = |name, value: f64| Observable::bare(name, value).scored(1.);
        let with = [named("a", f64::NAN), named("b", 1.)];
        let r = every_row(&with, &[named("b", 3.)]);
        assert!(
            r.faults.iter().any(|f| f.starts_with("a:")),
            "{:?}",
            r.faults
        );
    }

    /// A part taken away that breaks one row while another turns into no number (or an
    /// infinity), off or on, is a fault of the model: the row that breaks does not hide it.
    #[test]
    fn a_row_that_is_not_finite_is_a_fault_beside_a_row_that_breaks() {
        let named = |name, value: f64| Observable::bare(name, value).scored(1.);
        let with = [named("a", 1.), named("b", 1.)];
        for bad in [f64::NAN, f64::INFINITY] {
            let without = [named("a", bad), named("b", 3.)];
            assert!(!every_row(&with, &without).faults().is_empty(), "off {bad}");
            let on = [named("a", bad), named("b", 1.)];
            assert!(!every_row(&on, &without).faults().is_empty(), "on {bad}");
        }
        assert!(
            every_row(&with, &[named("a", 1.), named("b", 3.)])
                .faults()
                .is_empty()
        );
    }

    /// Z6: a miss across the two runs that is no number (a reading and its law at the largest
    /// number of one sign with the part there, of the other without) is a fault no judge may
    /// pass: the run is no read though another row broke, and the fault is said.
    #[test]
    fn a_miss_of_no_number_across_the_runs_is_no_read() {
        let named = |name, value: f64, law| Observable::bare(name, value).scored(law);
        let (most, least) = (f64::MAX, -f64::MAX);
        let with = [named("a", 1., 1.), named("b", least, least)];
        let without = [named("a", 3., 1.), named("b", most, most)];
        let r = every_row(&with, &without);
        assert!(r.broke && !r.read(), "{:?}", r.faults);
        let said = r
            .faults()
            .into_iter()
            .any(|f| f.contains("a miss that is not a finite"));
        assert!(said);
    }

    /// A5: a miss across the runs that is no number is said though the row also misses its law
    /// with the switch on, so the run is no read though another row broke.
    #[test]
    fn a_miss_of_no_number_across_the_runs_is_said_before_a_miss_on() {
        let named = |name, value: f64, law| Observable::bare(name, value).scored(law);
        let (most, least) = (f64::MAX, -f64::MAX);
        let with = [named("a", 1., 1.), named("c", least / 2., least)];
        let without = [named("a", 3., 1.), named("c", most, most)];
        let r = every_row(&with, &without);
        assert!(r.broke && !r.read(), "{:?}", r.faults);
    }

    /// Y6: a row's size and factor are fields a judge reads: one not finite is a fault, as a
    /// value or a spread not finite is.
    #[test]
    fn a_row_of_no_finite_size_or_factor_is_a_fault() {
        let sized = row(1., 2.).sized(f64::INFINITY);
        let mut factor = row(1., 2.);
        factor.factor = f64::INFINITY;
        for o in [sized, factor] {
            assert!(!unsound(&[o]).is_empty());
        }
    }

    /// The read sine's row, and a row of no law whose spread is made of the unread sine:
    /// asked wrong, the unread sine breaks its own scored row and makes the other's spread no
    /// number.
    static BROKEN_AND_FAULTED_SINES: crate::algebra::Spec = crate::algebra::Spec {
        form: named_sines,
        rows: |run| {
            let mut faulted = Observable::bare("faulted", 1.);
            faulted.spread = Some((0.7f64.sin() - run.get("unread")).sqrt());
            vec![
                Observable::bare("read", run.get("read")).scored(0.3f64.sin()),
                Observable::bare("unread", run.get("unread")).scored(0.7f64.sin()),
                faulted,
            ]
        },
        ..TWO_SINES
    };
    static BROKEN_AND_FAULTED: Lens = Lens {
        built_from: &["fixture-sine"],
        ..Lens::new(
            "fixture-broken-and-faulted-sines",
            "fixture-broken-and-faulted-sines",
            Level::Mathematics,
            "M",
            |_| Box::new(crate::algebra::Algebra::new(&BROKEN_AND_FAULTED_SINES, &[])),
        )
    };

    /// Y7: a run with a fault is no evidence of a read, though a scored row broke in it, and
    /// its fault is said: a node asked wrong, and a part held with its result taken away.
    #[test]
    fn a_faulted_run_is_no_read_and_its_fault_is_said() {
        let nodes = instances_unread(&BROKEN_AND_FAULTED);
        let said = |what: &str| nodes.iter().any(|u| u.0 == 2 && u.2.contains(what));
        assert!(said("is read by no row"), "{nodes:?}");
        assert!(said("not a finite number"), "{nodes:?}");
        let held = unread(&READS_FAULTED, &switched);
        let said = |what: &str| held.iter().any(|u| u.1.why().contains(what));
        assert!(said("reads nothing of it"), "{held:?}");
        assert!(said("not a finite number"), "{held:?}");
    }

    /// A lower lens with two ingredients, a row of each: 2, or 0 with it taken away.
    #[derive(Clone)]
    struct Two {
        on: [bool; 2],
    }
    impl Model for Two {
        fn set(&mut self, _: &[f64]) {}
        fn switch(&mut self, i: usize, on: bool) {
            if let Some(s) = self.on.get_mut(i) {
                *s = on;
            }
        }
        fn step(&mut self, _: crate::Dt) {}
        fn observables(&self) -> Vec<Observable> {
            let [x, y] = self.on.map(|on| if on { 2. } else { 0. });
            vec![Observable::bare("x", x), Observable::bare("y", y)]
        }
        fn draw(&self, _: &mut crate::Stage) {}
        fn plot(&self) -> crate::Plot {
            no_plot()
        }
    }
    static TWO: Lens = Lens {
        switches: &[Switch::term("x", &["x"]), Switch::term("y", &["y"])],
        ..Lens::new(
            "fixture-two",
            "fixture-two",
            Level::Mathematics,
            "M",
            |_| Box::new(Two { on: [true; 2] }),
        )
    };
    fn two(k: &str) -> Option<&'static Lens> {
        (k == "fixture-two").then_some(&TWO)
    }
    /// A lens holding [`Two`]: its scored row twice the part's first row; a row of no law
    /// whose spread is no number once the part's second row is gone.
    struct HoldsTwo {
        lower: Two,
    }
    impl Model for HoldsTwo {
        fn set(&mut self, _: &[f64]) {}
        fn step(&mut self, _: crate::Dt) {}
        fn observables(&self) -> Vec<Observable> {
            let rows = self.lower.observables();
            let at = |i: usize| rows.get(i).map_or(0., |o| o.value);
            let mut faulted = Observable::bare("faulted", 1.);
            faulted.spread = Some((at(1) - 1.).sqrt());
            vec![Observable::bare("twice", 2. * at(0)).scored(4.), faulted]
        }
        fn draw(&self, _: &mut crate::Stage) {}
        fn plot(&self) -> crate::Plot {
            no_plot()
        }
        fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
            vec![("fixture-two", &self.lower)]
        }
        crate::inside!(switch: lower);
    }
    static HOLDS_TWO: Lens = Lens {
        built_from: &["fixture-two"],
        inside: &[Inside::new("fixture-two", 0, &["twice"])],
        ..Lens::new(
            "fixture-holds-two",
            "fixture-holds-two",
            Level::Mathematics,
            "M",
            |_| {
                Box::new(HoldsTwo {
                    lower: Two { on: [true; 2] },
                })
            },
        )
    };

    /// B1: a run no judge may pass, the part's second ingredient taken away, is said in the
    /// verdict though a proof inside the part (its first ingredient taken away) passes.
    #[test]
    fn a_faulted_run_is_said_whatever_proof_of_its_part_passes() {
        let v = judge_by(&HOLDS_TWO, &two);
        assert!(
            v.switches
                .iter()
                .any(|s| s.by == By::Inside(0) && s.faults.is_empty()),
            "{:?}",
            v.switches
        );
        let said = v.faults().iter().any(|f| f.contains("not a finite number"));
        assert!(said && !v.passes(), "{:?}", v.faults());
    }
}
