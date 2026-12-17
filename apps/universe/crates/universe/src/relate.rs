//! The relations a student follows from a lens, each computed, each carrying what it was
//! computed from: how a row changes when one input is multiplied (the law at both settings,
//! and two settled runs), which row an ingredient's removal breaks (the gate's own rule),
//! each row measured against its law, the proven foundations (helpers apart, as machinery),
//! where a pinned quantity appears (through the pack's symbol concepts, never the letter),
//! and the family of a law's form (read by the symbolic core).

pub mod form;

pub use form::{Exponential, Member, form_family};

use crate::units::Measure;
use crate::{Lens, Level, Model, Observable, gate};
use atlas_format::{ConceptId, Pack};

/// One input or condition as it stood: its name, value and unit.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Setting {
    pub name: &'static str,
    pub value: f64,
    pub unit: Measure,
}

/// Where a law's two values were read: at the start of each run (the inputs exactly as
/// set, the runs at rest later near them), or over the stretch the runs are measured over
/// (where the law reads the run's own state, which has moved since).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LawRead {
    Start,
    Stretch,
}

/// Two runs of a lens, alike but for one input, measured over the same stretch.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Runs {
    /// Each run's row: its mean over the stretch, and the samples' standard deviation.
    pub means: (f64, f64),
    pub sds: (f64, f64),
    /// The stretch measured: seconds from, seconds to.
    pub stretch: (f64, f64),
    /// Whether both rows had come to rest (this stretch's means and the one before within the
    /// tolerance of [`changes_when`]); else they are read over the same stretch as they move,
    /// the stretch where the law's change is clearest.
    pub settled: bool,
    pub seed: u64,
}

/// One input multiplied, the others held: how a row with a law changes.
#[derive(Clone, Debug, PartialEq)]
pub struct Change {
    pub lens: &'static str,
    /// The input, by its place in the lens's sliders, and its two settings.
    pub input: usize,
    pub from: f64,
    pub to: f64,
    /// The row that changes, and its unit.
    pub row: &'static str,
    pub unit: Measure,
    /// The row's law at the two settings, and where it was read.
    pub law: (f64, f64),
    pub law_read: LawRead,
    /// The row measured in two runs.
    pub runs: Runs,
    /// The other inputs as they were held, and the conditions the model holds.
    pub held: Vec<Setting>,
}

impl Change {
    /// The law's change, signed.
    pub fn law_change(&self) -> f64 {
        self.law.1 - self.law.0
    }
    /// The runs' change, signed.
    pub fn run_change(&self) -> f64 {
        self.runs.means.1 - self.runs.means.0
    }
    /// Whether the runs' change agrees with the law's: within a tenth of it, or within the
    /// runs' own scatter (half the mean of their samples' deviations).
    pub fn agrees(&self) -> bool {
        let (l, r) = (self.law_change(), self.run_change());
        let scatter = 0.5 * (self.runs.sds.0 + self.runs.sds.1) / 2.;
        (r - l).abs() <= (0.1 * l.abs()).max(scatter) && (l.signum() == r.signum() || l == 0.)
    }
}

/// The step every run here takes (the gate's), a stretch measured, the longest run.
const DT: f64 = 1. / 60.;
const STRETCH: f64 = 5.;
const LONGEST: f64 = 120.;
/// A run that has not come to rest by this many seconds is read where its change is clearest.
const REST_BY: f64 = 60.;
/// Two stretches whose means are within this share of each other (or of the row's scatter)
/// are a row at rest.
const REST: f64 = 0.02;

/// The two settings of input `i` multiplied by `factor` from where it stands, or (where that
/// leaves its range) from where it ends inside its range; none if neither fits.
pub fn settings(lens: &Lens, values: &[f64], i: usize, factor: f64) -> Option<(f64, f64)> {
    let p = lens.params.get(i)?;
    let now = values.get(i).copied().unwrap_or(p.start());
    if factor <= 0. || p.is_whole() {
        return None;
    }
    let fits = |v: f64| v >= p.min() - 1e-12 && v <= p.max() + 1e-12;
    if fits(now * factor) && now != 0. {
        return Some((now, now * factor));
    }
    let (lo, hi) = if factor > 1. {
        (p.max() / factor, p.max())
    } else {
        (p.min() / factor, p.min())
    };
    (fits(lo) && fits(hi) && lo != 0.).then_some((lo, hi))
}

/// The first input that can be multiplied by ten within its range, with its settings.
pub fn tenfold(lens: &Lens, values: &[f64]) -> Option<(usize, f64, f64)> {
    (0..lens.params.len()).find_map(|i| settings(lens, values, i, 10.).map(|(a, b)| (i, a, b)))
}

fn start_at(lens: &Lens, values: &[f64], seed: u64) -> Box<dyn Model> {
    let mut m = lens.start(seed);
    m.set(values);
    m
}

/// The mean and standard deviation of samples, none of none.
fn mean_sd(xs: &[f64]) -> Option<(f64, f64)> {
    if xs.is_empty() {
        return None;
    }
    let n = xs.len() as f64;
    let mean = xs.iter().sum::<f64>() / n;
    let var = xs.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / n;
    Some((mean, var.sqrt()))
}

/// How a row of `lens` changes when its input `input` is multiplied by `factor`, the other
/// inputs held at `values`: the law at both settings, and two runs (one seed) measured over
/// the same stretch once both rows rest (or at the longest run's end).
///
/// The row is the one with a law whose law moves most (as a share) between the settings.
/// The runs are read over the stretch where both rows came to rest within a minute, or
/// (where they do not) where the law's change is clearest. The law is read at each run's
/// start where the runs came to rest and the law at the start agrees with the law over the
/// stretch (within a twentieth: the run's own state has not moved it); else over the stretch.
/// A stretch's law is read only where every sample of both runs has a finite law; none when
/// no stretch has.
pub fn changes_when(
    lens: &'static Lens,
    values: &[f64],
    input: usize,
    factor: f64,
) -> Option<Change> {
    let (from, to) = settings(lens, values, input, factor)?;
    let seed = 1;
    // Every input given, those not given at their sliders' starts.
    let mut va = lens.defaults();
    va.iter_mut().zip(values).for_each(|(a, v)| *a = *v);
    let mut vb = va.clone();
    *va.get_mut(input)? = from;
    *vb.get_mut(input)? = to;
    let (mut a, mut b) = (start_at(lens, &va, seed), start_at(lens, &vb, seed));
    let (oa, ob) = (a.observables(), b.observables());
    // The row: with a law in both, the one the law moves most.
    let row = oa
        .iter()
        .filter_map(|r| {
            let s = ob.iter().find(|o| o.same_row(r))?;
            let (p, q) = (r.predicted()?, s.predicted()?);
            let moved = (q - p).abs() / p.abs().max(q.abs()).max(1e-300);
            moved.is_finite().then_some((*r, moved))
        })
        .rev()
        .max_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(r, _)| r)
        .or_else(|| oa.iter().find(|o| o.predicted().is_some()).copied())?;
    // The row in each run: by its name and what it checks.
    let find = |obs: &[Observable]| obs.iter().find(|o| o.same_row(&row)).copied();
    let law_start = (
        find(&oa).and_then(|o| o.predicted()),
        find(&ob).and_then(|o| o.predicted()),
    );
    let unit = find(&oa)?.measure();
    // Run both, stretch by stretch, till both rows rest.
    let per = (STRETCH / DT).round() as usize;
    // Each stretch: the runs over it and the law's means over it (none where a sample had
    // no finite law).
    let mut stretches: Vec<(Runs, Option<(f64, f64)>)> = Vec::new();
    let mut t = 0.;
    let mut after_gap = false;
    loop {
        let (mut xa, mut xb, mut la, mut lb) = (vec![], vec![], vec![], vec![]);
        let mut whole = true;
        for _ in 0..per {
            a.step(crate::dt!(DT));
            b.step(crate::dt!(DT));
            let (ra, rb) = (find(&a.observables())?, find(&b.observables())?);
            // Only a reading counts (a row waiting, a bound, none found read nothing), and
            // its law on the same frames.
            for (x, l, r) in [(&mut xa, &mut la, ra), (&mut xb, &mut lb, rb)] {
                let read = r.is_read();
                if read {
                    x.push(r.value());
                }
                match r.predicted() {
                    _ if !read => {}
                    Some(p) if p.is_finite() => l.push(p),
                    _ => whole = false,
                }
            }
        }
        t += STRETCH;
        let (Some((ma, sa)), Some((mb, sb))) = (mean_sd(&xa), mean_sd(&xb)) else {
            // A stretch either run measured nothing of is no stretch of the change, and the
            // stretches either side of it are not one after the other.
            after_gap = true;
            if t >= LONGEST {
                break;
            }
            continue;
        };
        let rests = |m: f64, l: f64, s: f64| (m - l).abs() <= (REST * m.abs()).max(0.5 * s);
        let settled = !after_gap
            && stretches
                .last()
                .is_some_and(|(r, _)| rests(ma, r.means.0, sa) && rests(mb, r.means.1, sb));
        let runs = Runs {
            means: (ma, mb),
            sds: (sa, sb),
            stretch: (t - STRETCH, t),
            settled,
            seed,
        };
        let laws = match (mean_sd(&la), mean_sd(&lb)) {
            (Some((p, _)), Some((q, _))) if whole => Some((p, q)),
            _ => None,
        };
        stretches.push((runs, laws));
        after_gap = false;
        if settled || t >= LONGEST {
            break;
        }
    }
    // The stretch read: where both rows came to rest within the first minute; else (a
    // model that runs on, or runs down and starts again) where the law's change is clearest,
    // as a share of the largest law over all stretches.
    let read: Vec<(Runs, (f64, f64))> = stretches
        .iter()
        .filter_map(|(r, l)| Some((*r, (*l)?)))
        .collect();
    let scale = read
        .iter()
        .map(|(_, l)| l.0.abs().max(l.1.abs()))
        .fold(1e-300, f64::max);
    let gap = |l: &(f64, f64)| {
        let d = (l.1 - l.0).abs() / scale;
        if d.is_finite() { d } else { 0. }
    };
    // The widest gap; of equals, the first.
    let clearest = read
        .iter()
        .copied()
        .rev()
        .max_by(|a, b| gap(&a.1).total_cmp(&gap(&b.1)))?;
    let (runs, laws) = match stretches.last().copied() {
        Some((last, Some(l))) if last.settled && last.stretch.1 <= REST_BY => (last, l),
        _ => clearest,
    };
    let near = |s: Option<f64>, l: f64| {
        s.is_some_and(|s| s.is_finite() && (s - l).abs() <= 0.05 * s.abs().max(l.abs()))
    };
    let (law, law_read) = match law_start {
        (Some(p), Some(q)) if runs.settled && near(Some(p), laws.0) && near(Some(q), laws.1) => {
            ((p, q), LawRead::Start)
        }
        _ => (laws, LawRead::Stretch),
    };
    let held = lens
        .params
        .iter()
        .enumerate()
        .filter(|(k, _)| *k != input)
        .map(|(k, p)| Setting {
            name: p.name(),
            value: va.get(k).copied().unwrap_or(p.start()),
            unit: p.measure(),
        })
        .chain(a.conditions().into_iter().map(|o| Setting {
            name: o.name(),
            value: o.value(),
            unit: o.measure(),
        }))
        .collect();
    Some(Change {
        lens: lens.key,
        input,
        from,
        to,
        row: row.name(),
        unit,
        law,
        law_read,
        runs,
        held,
    })
}

/// A row measured against its law in a run.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Measured {
    pub row: Observable,
    /// The law's value (the row's `predicted`).
    pub law: f64,
}

/// Every row of `model` with a law that is a reading ([`Observable::is_read`]), as it stands:
/// what a mean of measurements may take.
pub fn read_against(model: &dyn Model) -> Vec<Measured> {
    let mut rows = measured_against(model);
    rows.retain(|m| m.row.is_read());
    rows
}

/// Every row of `model` with a law, as it stands.
pub fn measured_against(model: &dyn Model) -> Vec<Measured> {
    model
        .observables()
        .into_iter()
        .filter_map(|row| {
            Some(Measured {
                law: row.predicted()?,
                row,
            })
        })
        .collect()
}

/// An ingredient taken away, judged by the gate's rule on the rows it names.
#[derive(Clone, Debug, PartialEq)]
pub struct Broken {
    /// Each named row with the ingredient there and taken away, and the gate's judgement.
    pub rows: Vec<(Observable, Observable, gate::Taken)>,
    /// Seconds each run ran (the switch's own time), from the gate's seed.
    pub seconds: f64,
}

impl Broken {
    /// Whether the gate finds a named row leaves its law.
    pub fn breaks(&self) -> bool {
        self.rows.iter().any(|(_, _, t)| *t == gate::Taken::Breaks)
    }
}

/// An ingredient a lens can lose: its name, the rows it breaks, the seconds it runs before
/// they are read, and for an inside proof the part and the switch inside it.
pub struct Ingredient {
    pub name: &'static str,
    pub breaks: &'static [&'static str],
    pub after: f64,
    inside: Option<(&'static str, usize)>,
}

/// Ingredient `index` of `lens`: its switch, or past its switches an inside proof.
pub fn ingredient(lens: &'static Lens, index: usize) -> Option<Ingredient> {
    let Some(s) = lens.switches.get(index) else {
        let p = lens.inside.get(index.checked_sub(lens.switches.len())?)?;
        return Some(Ingredient {
            name: crate::lens(p.part)?.switches.get(p.switch)?.name,
            breaks: p.breaks,
            after: p.after,
            inside: Some((p.part, p.switch)),
        });
    };
    Some(Ingredient {
        name: s.name,
        breaks: s.breaks,
        after: s.after,
        inside: None,
    })
}

/// How an ingredient is taken away from a running model (false: away).
type Take = Box<dyn Fn(&mut dyn Model, bool) + Sync>;

/// Ingredient `index` of `lens` taken away, run as the gate runs it.
pub fn breaks_without(lens: &'static Lens, index: usize) -> Option<Broken> {
    let Ingredient {
        breaks: names,
        after: seconds,
        inside,
        ..
    } = ingredient(lens, index)?;
    let take: Take = match inside {
        None => Box::new(move |m: &mut dyn Model, on| m.switch(index, on)),
        Some((part, sw)) => {
            let at = lens.start(9).parts().iter().position(|(k, _)| *k == part)?;
            Box::new(move |m: &mut dyn Model, on| {
                crate::change_inside(m, &[at], crate::Change::Switch { index: sw, on });
            })
        }
    };
    let with = gate::observe(lens, take.as_ref(), true, seconds);
    let without = gate::observe(lens, take.as_ref(), false, seconds);
    let every = names == crate::algebra::EVERY_ROW;
    let rows = with
        .iter()
        .filter(|a| {
            if every {
                a.predicted().is_some()
            } else {
                // A name the switch breaks is of one row, as the gate judges it: one two rows
                // share (a row and a theorem's check of its name) names neither.
                names.contains(&a.name())
                    && with.iter().filter(|o| o.name() == a.name()).count() == 1
            }
        })
        .filter_map(|a| {
            let b = without.iter().find(|o| o.same_row(a))?;
            Some((*a, *b, gate::taken(a, b)))
        })
        .collect();
    Some(Broken { rows, seconds })
}

/// What a lens is made of: its foundations a passing switch proves (with the switch), the
/// numerical helpers it runs on (machinery, not foundations), and the parts no switch
/// proves yet.
#[derive(Clone, Default)]
pub struct Foundations {
    pub proven: Vec<(&'static Lens, gate::By)>,
    pub machinery: Vec<&'static Lens>,
    pub unproven: Vec<&'static Lens>,
}

/// The gate's verdict on `lens`, as its foundations.
pub fn foundations(lens: &'static Lens) -> Foundations {
    let v = gate::judge(lens);
    let mut out = Foundations::default();
    for k in lens.built_from {
        let Some(l) = crate::lens(k) else { continue };
        if gate::HELPERS.contains(k) {
            out.machinery.push(l);
        } else if v.proven.contains(k) {
            let by = v
                .switches
                .iter()
                .find(|j| j.faults.is_empty() && j.removes == crate::Removes::Part(k))
                .map_or(gate::By::Called, |j| j.by);
            out.proven.push((l, by));
        } else {
            out.unproven.push(l);
        }
    }
    out
}

/// The chain from mathematics up to `lens`: from the deepest of its foundations, each built
/// from the one before (a lens's first part that is not a helper, else its helper), then the
/// lens. Each with whether it is a helper.
pub fn chain(lens: &'static Lens) -> Vec<(&'static Lens, bool)> {
    let mut out = vec![(lens, false)];
    let mut at = lens;
    while out.len() < 12 {
        let next = at
            .built_from
            .iter()
            .find(|k| !gate::HELPERS.contains(k))
            .or_else(|| at.built_from.first())
            .and_then(|k| crate::lens(k));
        let Some(n) = next else { break };
        if out.iter().any(|(l, _)| l.key == n.key) {
            break;
        }
        out.push((n, gate::HELPERS.contains(&n.key)));
        at = n;
    }
    out.reverse();
    out
}

/// The lenses built on `lens`, from mathematics up.
pub fn used_by(lens: &Lens) -> Vec<&'static Lens> {
    let mut v = crate::built_on(lens.key);
    v.sort_by_key(|l| l.level);
    v
}

/// A place a pinned quantity appears: a pinned law, the letter that stands for it there, and
/// the lenses that state the law (with the slider each sets it by, if one does).
#[derive(Clone)]
pub struct Occurrence {
    pub formula: String,
    pub letter: String,
    pub lenses: Vec<(&'static Lens, Option<usize>)>,
}

impl Occurrence {
    /// The lowest level a lens states it at.
    pub fn level(&self) -> Option<Level> {
        self.lenses.iter().map(|(l, _)| l.level).min()
    }
}

/// The concept the pack pins for `letter` in the pinned law `formula`.
pub fn letter_concept(pack: &Pack, formula: &str, letter: &str) -> Option<ConceptId> {
    pack.formula_by_key(formula)?
        .symbols
        .iter()
        .find(|s| s.symbol == letter)
        .map(|s| s.concept)
}

/// The slider of `lens` (`model` a run of it) that sets `letter` of the law `formula`, by its
/// letter ([`slider_letter`]) and the card's rule ([`crate::letters::slider`]): a quantity's
/// page and the census find a slider here.
pub fn slider_of(lens: &Lens, model: &dyn Model, formula: &str, letter: &str) -> Option<usize> {
    let syms: Vec<&str> = (0..lens.params.len())
        .map(|i| slider_letter(lens, model, i))
        .collect();
    crate::letters::slider(&syms, formula, letter)
}

/// The letter slider `i` of `lens` is written with: its own, or, on a lens made of a form,
/// the form's name for that parameter (`model` is a run of `lens`). The law card and a
/// quantity's page both read a slider's letter here.
pub fn slider_letter(lens: &Lens, model: &dyn Model, i: usize) -> &'static str {
    if let Some(s) = lens
        .params
        .get(i)
        .map(|p| p.symbol())
        .filter(|s| !s.is_empty())
    {
        return s;
    }
    model
        .algebra()
        .and_then(|a| {
            a.run
                .form
                .nodes
                .iter()
                .find(|n| n.op == crate::algebra::Op::Param(i))
                .map(|n| n.name)
        })
        .unwrap_or("")
}

/// Every pinned law a lens states in which the pack pins a letter to `concept`, from
/// mathematics up.
pub fn quantity_occurrences(pack: &Pack, concept: ConceptId) -> Vec<Occurrence> {
    let all = crate::lenses();
    let mut out: Vec<(usize, Occurrence)> = pack
        .formulas
        .iter()
        .filter_map(|f| {
            let s = f.symbols.iter().find(|s| s.concept == concept)?;
            let first = all.iter().position(|l| l.formula == Some(f.key.as_str()))?;
            let lenses = all
                .iter()
                .filter(|l| l.formula == Some(f.key.as_str()))
                .map(|l| (*l, slider_of(l, l.start(1).as_ref(), &f.key, &s.symbol)))
                .collect();
            Some((
                first,
                Occurrence {
                    formula: f.key.clone(),
                    letter: s.symbol.clone(),
                    lenses,
                },
            ))
        })
        .collect();
    out.sort_by_key(|(first, o)| (o.level(), *first));
    out.into_iter().map(|(_, o)| o).collect()
}

/// Why a lens was found: what of it holds every word typed.
#[derive(Clone, Debug, PartialEq)]
pub enum Why {
    /// Its title or its key.
    Title,
    /// Its pinned law's key, label or another name of it (an eponym), the one matched.
    Law(String),
    /// It serves the AAMC content category typed, by its code.
    Code(&'static str),
    /// A pinned section of a book that prints its law or is about it, by its title.
    Section(String),
}

/// A lens found, and why.
#[derive(Clone)]
pub struct Found {
    pub lens: &'static Lens,
    pub why: Why,
}

/// The titles of the pinned sections of a lens's law: the one that prints it, then those
/// about what it states.
pub fn sections(pack: &Pack, lens: &Lens) -> Vec<String> {
    let Some(f) = lens.formula.and_then(|k| pack.formula_by_key(k)) else {
        return Vec::new();
    };
    let mut out: Vec<String> = Vec::new();
    let printed = pack.passage(f.passage);
    let about = pack
        .passages
        .iter()
        .filter(|p| p.about.contains(&f.concept));
    for p in printed.into_iter().chain(about) {
        if let Some(s) = pack.source(p.source)
            && !out.contains(&s.title)
        {
            out.push(s.title.clone());
        }
    }
    out
}

/// The names of a lens's pinned law: its key (as words), its concept's label and aliases.
fn law_names(pack: &Pack, lens: &Lens) -> Vec<String> {
    let Some(f) = lens.formula.and_then(|k| pack.formula_by_key(k)) else {
        return Vec::new();
    };
    let mut names = Vec::new();
    if let Some(c) = pack.concept(f.concept) {
        names.push(c.label.clone());
        names.extend(c.aliases.iter().cloned());
    }
    names.push(f.key.replace('-', " "));
    names
}

/// The lenses a query finds, best first. A query that is an AAMC category's code finds that
/// category's lenses from mathematics up. Otherwise a lens is found when every word typed is
/// in its title or key (its own key typed whole first, then those whose title starts with
/// the first word), then in its
/// pinned law's names, then in a pinned section's title; each says which.
pub fn find(pack: &Pack, query: &str) -> Vec<Found> {
    let q = query.trim();
    let all = crate::lenses();
    if q.is_empty() {
        return Vec::new();
    }
    if let Some((code, _)) = crate::TOPICS
        .iter()
        .find(|(c, _)| c.eq_ignore_ascii_case(q))
    {
        // From mathematics up: by level, and within a level by the registry's order (each
        // after what it is built from).
        let mut v: Vec<(usize, &'static Lens)> = all
            .iter()
            .enumerate()
            .filter(|(_, l)| l.topic == *code)
            .map(|(i, l)| (i, *l))
            .collect();
        v.sort_by_key(|(i, l)| (l.level, *i));
        return v
            .into_iter()
            .map(|(_, lens)| Found {
                lens,
                why: Why::Code(code),
            })
            .collect();
    }
    let words: Vec<String> = q.split_whitespace().map(str::to_lowercase).collect();
    let has = |t: &str| {
        let t = t.to_lowercase();
        words.iter().all(|w| t.contains(w.as_str()))
    };
    let first = words.first().cloned().unwrap_or_default();
    let mut titled: Vec<&'static Lens> = all
        .iter()
        .filter(|l| has(&format!("{} {}", l.title, l.key)))
        .copied()
        .collect();
    titled.sort_by_key(|l| {
        let t = l.title.to_lowercase();
        // A lens's own key typed whole comes first.
        let rank = if l.key == q {
            0
        } else if t.starts_with(&first) {
            1
        } else if t.contains(&format!(" {first}")) {
            2
        } else {
            3
        };
        (rank, t.len())
    });
    let mut out: Vec<Found> = titled
        .into_iter()
        .map(|lens| Found {
            lens,
            why: Why::Title,
        })
        .collect();
    let seen = |out: &[Found], l: &Lens| out.iter().any(|f| f.lens.key == l.key);
    for l in &all {
        if seen(&out, l) {
            continue;
        }
        if let Some(n) = law_names(pack, l).into_iter().find(|n| has(n)) {
            out.push(Found {
                lens: l,
                why: Why::Law(n),
            });
        }
    }
    for l in &all {
        if seen(&out, l) {
            continue;
        }
        if let Some(t) = sections(pack, l).into_iter().find(|t| has(t)) {
            out.push(Found {
                lens: l,
                why: Why::Section(t),
            });
        }
    }
    out
}

#[cfg(test)]
mod tests;
