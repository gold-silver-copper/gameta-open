//! The census of mathematics, physics and chemistry: every loose end of their lenses that can be found
//! mechanically, from the registry, the two spines, the link gate's helpers, the slider
//! measure's list and the pack. Nothing is judged by hand here: each kind is a rule, and each
//! entry names the lens (or the spine's concept) and what the rule found.
//!
//! `cargo xtask census` prints it and writes `reports/census.md` and `reports/census.tsv`
//! (`--hold` also writes the held list); the test in `census/tests.rs` holds its entries, one
//! by one, so they can only be taken away. Rows are read from a run sampled across its first
//! twenty seconds (the gate's time), so a row that comes late is read too. Some kinds read the
//! lens's source file (its state, its quantities, its numbers), found by the lens's key.

use std::collections::{BTreeMap, BTreeSet};

use atlas_format::Pack;

use crate::units::Measure;
use crate::{Lens, Level, Model, chem, gate, lenses, letters, math, phys, relate};

/// A kind of loose end, each with its rule.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Kind {
    /// A row (or a condition) the model makes from a bare number, not from a quantity of its
    /// unit's type ([`crate::Row`], [`crate::Count`], or a unit handed by a form or a holder).
    UntypedOutput,
    /// A parameter the model reads as a bare number, not through a typed [`crate::Slider`].
    UntypedInput,
    /// A slider with no letter: neither its own nor the form's name for it.
    SliderNoLetter,
    /// Two sliders of one lens written with the same letter.
    SliderLetterTwice,
    /// A slider's letter that its lens's pinned law does not have.
    SliderLetterNotInLaw,
    /// No pinned equation.
    NoEquation,
    /// The lens names an equation the pack does not hold.
    EquationNotInPack,
    /// A letter of the lens's pinned law the pack pins to no quantity.
    LetterNoQuantity,
    /// A letter of the lens's pinned law the law card leaves unnamed: no slider, no name given
    /// with the lens, no pinned quantity, no formula card.
    LetterUnnamed,
    /// A part of the lens's concept in the spine (whose lens exists) that the lens does not hold.
    LinkPlannedNotHeld,
    /// A part the lens holds (not a numerical helper) that its concept in the spine is not made of.
    LinkHeldNotPlanned,
    /// A lens neither spine places.
    NotInSpine,
    /// A concept of a spine with no lens yet (by the concept's key).
    ConceptNoLens,
    /// A law the physics spine plans for the concept that the pack does not hold.
    PlannedLawNotPinned,
    /// The lens's pinned law is none of the laws the physics spine plans for its concept.
    LawNotPlanned,
    /// Built only from numerical helpers ([`gate::HELPERS`]).
    HelpersOnly,
    /// A slider that changes nothing clearly ([`crate::sliders::UNCLEAR`]).
    SliderChangesNothing,
    /// The lens's title is not its concept's title in the spine.
    TitleNotSpine,
    /// A title or a key nearly another's.
    NearDuplicate,
    /// A name of a slider or row given to quantities of two dimensions (across lenses or on one).
    NameTwoQuantities,
    /// A name of a slider or row whose one unit is written two ways.
    UnitSpelledTwoWays,
    /// A quantity, by the name of a slider or row, shown in another unit (another scale) on
    /// another lens.
    NameInTwoUnits,
    /// A pinned quantity (a letter's concept in the pack) shown in another unit on another lens.
    QuantityInTwoUnits,
    /// No row measured against a law.
    NoRowAgainstLaw,
    /// A field of the lens's model holding a quantity as a bare `f64`, not a `Q<U>`.
    F64State,
    /// A quantity made from a computed bare number (`Q::new(x)` of anything but a literal or a
    /// named constant).
    BareQuantity,
    /// A row that agrees with its law exactly at every sample: scored against the formula that
    /// made it.
    TautologicalRow,
    /// A number of a constant of physics written in the lens's file, not read from
    /// `constants.rs`.
    DuplicatedConstant,
    /// A row of pure numbers (no unit, no counting word) that is a whole count at every sample.
    CountAsPure,
    /// A node of the lens's form, made in the lens's own file, whose operation is a lower
    /// concept's law ([`gate::owner`]): that law typed again, not called.
    InlineLaw,
    /// A call in the lens's file of a number's method that is a lower concept's law (`.sqrt()`
    /// is roots', `.sin()` the sine's): that law computed in place, not through its concept.
    InlineCall,
}

impl Kind {
    pub const ALL: [Kind; 31] = [
        Kind::UntypedOutput,
        Kind::UntypedInput,
        Kind::SliderNoLetter,
        Kind::SliderLetterTwice,
        Kind::SliderLetterNotInLaw,
        Kind::NoEquation,
        Kind::EquationNotInPack,
        Kind::LetterNoQuantity,
        Kind::LetterUnnamed,
        Kind::LinkPlannedNotHeld,
        Kind::LinkHeldNotPlanned,
        Kind::NotInSpine,
        Kind::ConceptNoLens,
        Kind::PlannedLawNotPinned,
        Kind::LawNotPlanned,
        Kind::HelpersOnly,
        Kind::SliderChangesNothing,
        Kind::TitleNotSpine,
        Kind::NearDuplicate,
        Kind::NameTwoQuantities,
        Kind::UnitSpelledTwoWays,
        Kind::NameInTwoUnits,
        Kind::QuantityInTwoUnits,
        Kind::NoRowAgainstLaw,
        Kind::F64State,
        Kind::BareQuantity,
        Kind::TautologicalRow,
        Kind::DuplicatedConstant,
        Kind::CountAsPure,
        Kind::InlineLaw,
        Kind::InlineCall,
    ];
    /// Its key in the census's files.
    pub fn key(self) -> &'static str {
        match self {
            Kind::UntypedOutput => "untyped-output",
            Kind::UntypedInput => "untyped-input",
            Kind::SliderNoLetter => "slider-no-letter",
            Kind::SliderLetterTwice => "slider-letter-twice",
            Kind::SliderLetterNotInLaw => "slider-letter-not-in-law",
            Kind::NoEquation => "no-equation",
            Kind::EquationNotInPack => "equation-not-in-pack",
            Kind::LetterNoQuantity => "letter-no-quantity",
            Kind::LetterUnnamed => "letter-unnamed",
            Kind::LinkPlannedNotHeld => "link-planned-not-held",
            Kind::LinkHeldNotPlanned => "link-held-not-planned",
            Kind::NotInSpine => "not-in-spine",
            Kind::ConceptNoLens => "concept-no-lens",
            Kind::PlannedLawNotPinned => "planned-law-not-pinned",
            Kind::LawNotPlanned => "law-not-planned",
            Kind::HelpersOnly => "helpers-only",
            Kind::SliderChangesNothing => "slider-changes-nothing",
            Kind::TitleNotSpine => "title-not-spine",
            Kind::NearDuplicate => "near-duplicate",
            Kind::NameTwoQuantities => "name-two-quantities",
            Kind::UnitSpelledTwoWays => "unit-spelled-two-ways",
            Kind::NameInTwoUnits => "name-in-two-units",
            Kind::QuantityInTwoUnits => "quantity-in-two-units",
            Kind::NoRowAgainstLaw => "no-row-against-law",
            Kind::F64State => "f64-state",
            Kind::BareQuantity => "bare-quantity",
            Kind::TautologicalRow => "tautological-row",
            Kind::DuplicatedConstant => "duplicated-constant",
            Kind::CountAsPure => "count-as-pure",
            Kind::InlineLaw => "inline-law",
            Kind::InlineCall => "inline-call",
        }
    }
    /// Its rule, as the report states it.
    pub fn rule(self) -> &'static str {
        match self {
            Kind::UntypedOutput => {
                "a row or condition made from a bare number (`Observable::new`, with or without \
                 `.of`/`.word`), not a `Row<U>`, a `Count`, or a unit handed by a form or holder \
                 (`.unit`); read from a run sampled across its first 20 s"
            }
            Kind::UntypedInput => "a `Param` not made by a typed `Slider<U>`",
            Kind::SliderNoLetter => {
                "a slider with no letter: no `.sym`, and no form node of that parameter"
            }
            Kind::SliderLetterTwice => "two sliders of one lens with one letter",
            Kind::SliderLetterNotInLaw => {
                "a slider's letter that is not a letter of the lens's pinned law as the law card \
                 reads it (its letters in brackets; the reading leaves out d, e, π and function \
                 names, and writes a subscript as `a_1`)"
            }
            Kind::NoEquation => "the lens pins no equation (`formula: None`)",
            Kind::EquationNotInPack => "the lens names a formula key the pack does not hold",
            Kind::LetterNoQuantity => {
                "a letter of the pinned law (as the law card reads it) with no `Formula.symbols` \
                 entry: no pinned quantity"
            }
            Kind::LetterUnnamed => {
                "a letter of the pinned law the law card leaves unnamed (no slider, no \
                 `letters::NAMED`, no pinned quantity, no form node)"
            }
            Kind::LinkPlannedNotHeld => {
                "a part of the concept in the spine (`parts`, its lens existing) that `built_from` lacks"
            }
            Kind::LinkHeldNotPlanned => {
                "`built_from` holds this (not a `gate::HELPERS`), the concept's `parts` lack it"
            }
            Kind::NotInSpine => "the lens is placed in neither spine",
            Kind::ConceptNoLens => "a spine concept with no lens (keyed by the concept)",
            Kind::PlannedLawNotPinned => {
                "a law key in the physics spine's `laws` the pack does not hold"
            }
            Kind::LawNotPlanned => {
                "the lens's pinned formula is not among its physics concept's `laws`"
            }
            Kind::HelpersOnly => "`built_from` is not empty and every entry is a `gate::HELPERS`",
            Kind::SliderChangesNothing => "listed in `sliders::UNCLEAR`",
            Kind::TitleNotSpine => "the lens's title differs from its spine concept's title",
            Kind::NearDuplicate => {
                "two titles alike (the same meaning words, plurals as one, or the same words \
                 before a colon) or two keys alike (the same with hyphens and a final s dropped)"
            }
            Kind::NameTwoQuantities => {
                "a slider or row name (lowercase) given to quantities of different dimensions \
                 (on this lens or another; pure numbers left out)"
            }
            Kind::UnitSpelledTwoWays => {
                "a slider or row name (lowercase) whose unit is written two ways (the symbols \
                 alike but for spaces and dots)"
            }
            Kind::NameInTwoUnits => {
                "a slider or row name (lowercase) shown in another unit of the same dimension \
                 (another size, or K and °C) on another lens (pure numbers left out)"
            }
            Kind::QuantityInTwoUnits => {
                "a pinned quantity (a letter's `Formula.symbols` concept) shown in another unit on \
                 another lens: the slider's unit, else the form node's, else `letters::NAMED`'s"
            }
            Kind::NoRowAgainstLaw => {
                "no row has a prediction (`predicted`) in a run sampled across its first 20 s"
            }
            Kind::F64State => {
                "a field `name: f64` of a struct in the lens's file (its tests left out): a \
                 quantity held as a bare number"
            }
            Kind::BareQuantity => {
                "`Q::new(..)` or `Q::<U>::new(..)` of anything but a number written out or a \
                 constant's name, in the lens's file (its tests left out), by line"
            }
            Kind::TautologicalRow => {
                "a row with a law and no spread that equals its law to a part in a billion at \
                 every sample (at least two) of a run's first 20 s"
            }
            Kind::DuplicatedConstant => {
                "a number of a constant of physics (g, G, c, h, e, k, N_A, R, ε₀, μ₀, σ, the \
                 electron's and the proton's mass, Coulomb's constant, 273.15) written out in \
                 the lens's file (comments and tests left out)"
            }
            Kind::CountAsPure => {
                "a row of a pure number (no unit, no word) that is a whole number at every \
                 sample of a run's first 20 s, at least one of them 2 or more"
            }
            Kind::InlineLaw => {
                "a node of the lens's form made in its own file (`Node::made`) whose operation \
                 is another concept's law (`gate::owner`), by operation and concept, with how many"
            }
            Kind::InlineCall => {
                "a number's method that is another concept's law (`.sqrt()` roots, `.powi(` and \
                 `.powf(` power, `.exp()` exponential-function, `.ln()` log-function, `.sin()` \
                 sine, `.cos()` and `.tan()` cosine-tangent, `.atan2(` inverse-trig, `.hypot(` \
                 pythagoras) called in the lens's model code (the functions `step`, `set`, \
                 `poke`, `switch`, `restart` and a form's `after` reach, on down; predictions, \
                 worked apart, and pictures left out), with how many times"
            }
        }
    }
}

/// One loose end: its kind, the lens (or the spine's concept) and what was found.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Entry {
    pub kind: Kind,
    pub lens: &'static str,
    pub what: String,
}

/// The census: every entry, by kind then lens.
#[derive(Clone, Debug, Default)]
pub struct Census {
    pub entries: Vec<Entry>,
    /// What the rules compared, where none found anything (so an empty kind is not mistaken
    /// for an unchecked one).
    pub notes: Vec<String>,
}

/// The lenses the census covers: mathematics, physics and chemistry, purest first.
pub fn covered() -> Vec<&'static Lens> {
    lenses()
        .into_iter()
        .filter(|l| {
            matches!(
                l.level,
                Level::Mathematics | Level::Physics | Level::Chemistry
            )
        })
        .collect()
}

/// A concept of any spine: its title, what it is made of, and the laws
/// planned for it (physics only).
struct Planned {
    title: &'static str,
    parts: &'static [&'static str],
    laws: &'static [&'static str],
}

fn planned(key: &str) -> Option<Planned> {
    if let Some(c) = math::spine::concept(key) {
        return Some(Planned {
            title: c.title,
            parts: c.parts,
            laws: &[],
        });
    }
    if let Some(c) = chem::spine::concept(key) {
        return Some(Planned {
            title: c.title,
            parts: c.parts,
            laws: &[],
        });
    }
    phys::spine::concept(key).map(|c| Planned {
        title: c.title,
        parts: c.parts,
        laws: c.laws,
    })
}

/// Every concept of both spines: key, branch and rung.
fn concepts() -> Vec<(&'static str, (Level, &'static str), u16)> {
    let m = math::spine::SPINE
        .iter()
        .map(|c| (c.key, (Level::Mathematics, c.branch.name()), c.rung()));
    let p = phys::spine::SPINE
        .iter()
        .map(|c| (c.key, (Level::Physics, c.branch.name()), c.rung()));
    let c = chem::spine::SPINE
        .iter()
        .map(|c| (c.key, (Level::Chemistry, c.branch.name()), c.rung()));
    m.chain(p).chain(c).collect()
}

/// The seconds of a run (the gate's time) the census reads its rows at.
const SAMPLES: [f64; 7] = [0., 1., 2.5, 5., 8., 12., 20.];

/// The rows and conditions of a run of `lens` at each of [`SAMPLES`], in tenths of a second.
fn samples(lens: &Lens) -> Vec<Vec<crate::Observable>> {
    let mut m = lens.start(1);
    let mut t = 0.;
    let mut out = Vec::new();
    for at in SAMPLES {
        while t + 1e-9 < at {
            m.step(crate::dt!(0.1));
            t += 0.1;
        }
        out.push(m.observables().into_iter().chain(m.conditions()).collect());
    }
    out
}

/// Whether a row has a prediction at any of the samples (a row may be scored only once its
/// reading has settled).
fn scored(samples: &[Vec<crate::Observable>]) -> bool {
    samples.iter().flatten().any(|o| o.predicted().is_some())
}

/// Each row once (by its name and what it checks), as first seen.
fn rows(samples: &[Vec<crate::Observable>]) -> Vec<crate::Observable> {
    let mut out: Vec<crate::Observable> = Vec::new();
    for o in samples.iter().flatten() {
        if !out.iter().any(|p| p.same_row(o)) {
            out.push(*o);
        }
    }
    out
}

/// Row `row` across the samples.
fn named<'a>(
    samples: &'a [Vec<crate::Observable>],
    row: &'a crate::Observable,
) -> impl Iterator<Item = &'a crate::Observable> {
    samples
        .iter()
        .filter_map(move |s| s.iter().find(|o| o.same_row(row)))
}

/// A row that equals its law exactly wherever it is read (twice or more), with no spread.
fn tautological(samples: &[Vec<crate::Observable>], row: &crate::Observable) -> bool {
    let read: Vec<_> = named(samples, row).collect();
    read.len() >= 2
        && read.iter().all(|o| {
            o.sd().is_none()
                && o.predicted().is_some_and(|p| {
                    (o.value() - p).abs() <= 1e-9 * p.abs().max(o.value().abs()).max(1e-300)
                })
        })
}

/// A row of pure numbers that is a whole count wherever it is read (twice or more, 2 or more
/// at least once).
fn counted(samples: &[Vec<crate::Observable>], row: &crate::Observable) -> bool {
    let read: Vec<_> = named(samples, row).collect();
    read.len() >= 2
        && read.iter().all(|o| {
            o.measure() == Measure::PURE
                && o.value() >= 0.
                && (o.value() - o.value().round()).abs() < 1e-9
        })
        && read.iter().any(|o| o.value() >= 2.)
}

/// A title's words that carry its meaning, lowercase.
fn words(s: &str) -> BTreeSet<String> {
    const SMALL: [&str; 12] = [
        "a", "an", "the", "of", "and", "its", "to", "in", "on", "at", "by", "one",
    ];
    s.split(|c: char| !c.is_alphanumeric())
        .map(str::to_lowercase)
        .filter(|w| !w.is_empty() && !SMALL.contains(&w.as_str()))
        .map(|w| match w.strip_suffix('s') {
            Some(stem) if stem.len() >= 3 => stem.to_owned(),
            _ => w,
        })
        .collect()
}

/// A unit's symbol with its spaces and dots dropped: `mPa s` and `mPa·s` are one.
fn spelled(u: Measure) -> String {
    u.symbol
        .chars()
        .filter(|c| !matches!(c, ' ' | '·' | '⋅' | '*'))
        .collect()
}

/// A key with its hyphens and a final s dropped.
fn bare(key: &str) -> String {
    let k: String = key.chars().filter(|c| *c != '-').collect();
    k.strip_suffix('s').map_or(k.clone(), str::to_owned)
}

/// Whether two lenses' titles or keys are nearly one: the same meaning words, or the same
/// before a colon; or keys alike but for hyphens and a final s.
fn near(a: &Lens, b: &Lens) -> Option<String> {
    let head = |t: &str| t.split(':').next().map(words).unwrap_or_default();
    let (wa, wb) = (words(a.title), words(b.title));
    if !wa.is_empty() && wa == wb {
        return Some(format!("titles alike: \"{}\" / \"{}\"", a.title, b.title));
    }
    let (ha, hb) = (head(a.title), head(b.title));
    if !ha.is_empty() && ha == hb {
        return Some(format!(
            "titles alike before a colon: \"{}\" / \"{}\"",
            a.title, b.title
        ));
    }
    if bare(a.key) == bare(b.key) {
        return Some(format!("keys alike: {} / {}", a.key, b.key));
    }
    None
}

/// The laws of other concepts a lens's form computes in its own file (`path`), typed again
/// rather than called: by operation and owner (`√ (roots)`), with how many nodes.
pub fn inline_laws(m: &dyn Model, key: &str, path: &str) -> BTreeMap<String, usize> {
    let mut out = BTreeMap::new();
    if let Some(a) = m.algebra() {
        for n in &a.run.form.nodes {
            if let Some(owner) = gate::owner(&n.op)
                && owner != key
                && n.made.0.file().ends_with(path)
            {
                *out.entry(format!("{} ({owner})", n.op.sign())).or_default() += 1;
            }
        }
    }
    out
}

/// The census of mathematics, physics and chemistry, the pinned laws read from `pack`; an error when a
/// lens's source cannot be read or found.
pub fn take(pack: &Pack) -> Result<Census, String> {
    let all = covered();
    let mut out: Vec<Entry> = Vec::new();
    let mut push = |kind: Kind, lens: &'static str, what: String| {
        out.push(Entry { kind, lens, what });
    };
    let files = source::files()?;
    let paths = source::paths()?;
    // What each pinned quantity and each named thing is shown in: lens, name, unit symbol.
    let mut by_concept: BTreeMap<u32, Vec<(&'static str, String, &'static str)>> = BTreeMap::new();
    let mut by_name: BTreeMap<String, Vec<(&'static str, Measure)>> = BTreeMap::new();
    for l in &all {
        let model = l.start(1);
        let m: &dyn Model = model.as_ref();
        let samples = samples(l);
        let rows = rows(&samples);
        for o in &rows {
            if tautological(&samples, o) {
                push(Kind::TautologicalRow, l.key, o.name().to_owned());
            }
            if counted(&samples, o) {
                push(Kind::CountAsPure, l.key, o.name().to_owned());
            }
        }
        let text = source::of(&files, l.key)?;
        for (kind, what) in source::loose_ends(text) {
            push(kind, l.key, what);
        }
        // Typing.
        for o in rows.iter().filter(|o| !o.typed()) {
            push(Kind::UntypedOutput, l.key, o.name().to_owned());
        }
        for p in l.params.iter().filter(|p| !p.typed()) {
            push(Kind::UntypedInput, l.key, p.name().to_owned());
        }
        if !scored(&samples) {
            push(Kind::NoRowAgainstLaw, l.key, String::new());
        }
        // Letters of the sliders.
        let syms: Vec<&'static str> = (0..l.params.len())
            .map(|i| relate::slider_letter(l, m, i))
            .collect();
        for (p, s) in l.params.iter().zip(&syms) {
            if s.is_empty() {
                push(Kind::SliderNoLetter, l.key, p.name().to_owned());
            } else if syms.iter().filter(|t| *t == s).count() > 1 {
                push(Kind::SliderLetterTwice, l.key, format!("{s}: {}", p.name()));
            }
        }
        // The pinned law and its letters.
        match l.formula {
            None => push(Kind::NoEquation, l.key, String::new()),
            Some(k) => match pack.formula_by_key(k) {
                None => push(Kind::EquationNotInPack, l.key, k.to_owned()),
                Some(f) => {
                    let law = letters::of_law(f);
                    for (p, s) in l.params.iter().zip(&syms) {
                        if !s.is_empty() && !law.iter().any(|x| letters::same(s, x)) {
                            push(
                                Kind::SliderLetterNotInLaw,
                                l.key,
                                format!("{s} ({}) not in {k} [{}]", p.name(), law.join(" ")),
                            );
                        }
                    }
                    let node = |letter: &str| {
                        m.algebra().and_then(|a| {
                            a.run
                                .form
                                .nodes
                                .iter()
                                .find(|n| n.name == letter)
                                .map(|n| n.unit.symbol)
                        })
                    };
                    for letter in &law {
                        let pinned = f.symbols.iter().find(|s| &s.symbol == letter);
                        let slider = relate::slider_of(l, m, k, letter);
                        let named = letters::named(k, letter);
                        if pinned.is_none() {
                            push(Kind::LetterNoQuantity, l.key, format!("{k}: {letter}"));
                        }
                        if pinned.is_none()
                            && slider.is_none()
                            && named.is_none()
                            && node(letter).is_none()
                        {
                            push(Kind::LetterUnnamed, l.key, format!("{k}: {letter}"));
                        }
                        // The unit the law card shows beside it: the slider's, the name given
                        // with the law's letters (none on mathematics), the form node's.
                        if let Some(s) = pinned {
                            let given = |n: (&str, &'static str)| {
                                if l.level == Level::Mathematics {
                                    ""
                                } else {
                                    n.1
                                }
                            };
                            let unit = slider
                                .and_then(|i| l.params.get(i))
                                .map(|p| p.measure().symbol)
                                .or(named.map(given))
                                .or_else(|| node(letter))
                                .unwrap_or("");
                            if !unit.is_empty() {
                                by_concept.entry(s.concept.0).or_default().push((
                                    l.key,
                                    letter.clone(),
                                    unit,
                                ));
                            }
                        }
                    }
                }
            },
        }
        for (name, unit) in l
            .params
            .iter()
            .map(|p| (p.name(), p.measure()))
            .chain(rows.iter().map(|o| (o.name(), o.measure())))
        {
            if !unit.symbol.is_empty() {
                by_name
                    .entry(name.to_lowercase())
                    .or_default()
                    .push((l.key, unit));
            }
        }
        // The spine.
        match planned(l.key) {
            None => push(Kind::NotInSpine, l.key, String::new()),
            Some(c) => {
                for k in c.parts {
                    if crate::lens(k).is_some() && !l.built_from.contains(k) {
                        push(Kind::LinkPlannedNotHeld, l.key, (*k).to_owned());
                    }
                }
                for k in l.built_from {
                    if !c.parts.contains(k) && !gate::HELPERS.contains(k) {
                        push(Kind::LinkHeldNotPlanned, l.key, (*k).to_owned());
                    }
                }
                if l.title != c.title {
                    push(
                        Kind::TitleNotSpine,
                        l.key,
                        format!("\"{}\" / spine \"{}\"", l.title, c.title),
                    );
                }
                if l.level == Level::Physics
                    && let Some(k) = l.formula
                    && !c.laws.contains(&k)
                {
                    push(Kind::LawNotPlanned, l.key, k.to_owned());
                }
            }
        }
        // Laws typed again.
        let mut inline: BTreeMap<(Kind, String), usize> = BTreeMap::new();
        if let Some(path) = paths.get(l.key) {
            for (what, n) in inline_laws(m, l.key, path) {
                *inline.entry((Kind::InlineLaw, what)).or_default() += n;
            }
        }
        for (owner, what) in source::inline_calls(&source::model_code(text)) {
            if owner != l.key {
                *inline.entry((Kind::InlineCall, what)).or_default() += 1;
            }
        }
        for ((kind, what), n) in inline {
            push(kind, l.key, format!("{what} ×{n}"));
        }
        if !l.built_from.is_empty() && l.built_from.iter().all(|k| gate::HELPERS.contains(k)) {
            push(Kind::HelpersOnly, l.key, l.built_from.join(", "));
        }
        for (k, n) in crate::sliders::UNCLEAR {
            if *k == l.key {
                push(Kind::SliderChangesNothing, l.key, (*n).to_owned());
            }
        }
    }
    // Across lenses.
    for (i, a) in all.iter().enumerate() {
        for b in all.iter().skip(i + 1) {
            if let Some(why) = near(a, b) {
                push(Kind::NearDuplicate, a.key, why.clone());
                push(Kind::NearDuplicate, b.key, why);
            }
        }
    }
    for (name, shown) in &by_name {
        let list = |s: &BTreeSet<&str>| s.iter().copied().collect::<Vec<_>>().join(", ");
        let all: BTreeSet<&str> = shown.iter().map(|(_, u)| u.symbol).collect();
        let lenses: BTreeSet<&'static str> = shown.iter().map(|(k, _)| *k).collect();
        for k in lenses {
            let here: Vec<Measure> = shown
                .iter()
                .filter(|(l, _)| *l == k)
                .map(|(_, u)| *u)
                .collect();
            let symbols: BTreeSet<&str> = here.iter().map(|u| u.symbol).collect();
            let what = format!("{name}: {} here; {} across", list(&symbols), list(&all));
            let differ = |test: &dyn Fn(Measure, Measure) -> bool| {
                here.iter().any(|u| {
                    shown
                        .iter()
                        .any(|(_, v)| u.symbol != v.symbol && test(*u, *v))
                })
            };
            if differ(&|u, v| u.dim != v.dim) {
                push(Kind::NameTwoQuantities, k, what.clone());
            }
            if differ(&|u, v| spelled(u) == spelled(v)) {
                push(Kind::UnitSpelledTwoWays, k, what.clone());
            }
            if differ(&|u, v| u.dim == v.dim && spelled(u) != spelled(v)) {
                push(Kind::NameInTwoUnits, k, what);
            }
        }
    }
    for (concept, shown) in &by_concept {
        let units: BTreeSet<&str> = shown.iter().map(|(_, _, u)| *u).collect();
        if units.len() > 1 {
            let label = pack
                .concepts
                .get(*concept as usize)
                .map_or("?", |c| c.label.as_str());
            let list = units.iter().copied().collect::<Vec<_>>().join(", ");
            for (k, letter, unit) in shown {
                push(
                    Kind::QuantityInTwoUnits,
                    k,
                    format!("{label} ({letter}): {unit} here; {list} across"),
                );
            }
        }
    }
    let mut notes = vec![format!(
        "pinned quantities shown with a unit on two or more lenses, compared: {}",
        by_concept
            .values()
            .filter(|v| v.iter().map(|(k, _, _)| k).collect::<BTreeSet<_>>().len() > 1)
            .count()
    )];
    notes.push(format!(
        "slider and row names shown with a unit on two or more lenses, compared: {}",
        by_name
            .values()
            .filter(|v| v.iter().map(|(k, _)| k).collect::<BTreeSet<_>>().len() > 1)
            .count()
    ));
    // The spines themselves.
    for (key, _, _) in concepts() {
        if crate::lens(key).is_none() {
            push(Kind::ConceptNoLens, key, String::new());
        }
    }
    for c in phys::spine::SPINE {
        for k in c.laws {
            if pack.formula_by_key(k).is_none() {
                push(Kind::PlannedLawNotPinned, c.key, (*k).to_owned());
            }
        }
    }
    out.sort();
    out.dedup();
    Ok(Census {
        entries: out,
        notes,
    })
}

impl Census {
    /// Each kind's number of entries.
    pub fn totals(&self) -> Vec<(Kind, usize)> {
        Kind::ALL
            .iter()
            .map(|k| (*k, self.entries.iter().filter(|e| e.kind == *k).count()))
            .collect()
    }
    /// Each kind and lens with entries: how many, and what they are.
    pub fn by_lens(&self) -> Vec<(Kind, &'static str, Vec<&str>)> {
        let mut out: Vec<(Kind, &'static str, Vec<&str>)> = Vec::new();
        for e in &self.entries {
            match out.last_mut() {
                Some((k, l, v)) if *k == e.kind && *l == e.lens => v.push(&e.what),
                _ => out.push((e.kind, e.lens, vec![&e.what])),
            }
        }
        out
    }
    /// One line per kind and lens: kind, lens, level, count, what (each `; `-separated).
    pub fn tsv(&self) -> String {
        let mut s = String::from("kind\tlens\tlevel\tcount\twhat\n");
        for (k, l, what) in self.by_lens() {
            let level = crate::lens(l).map_or("spine", |x| x.level.name());
            let what: Vec<&str> = what.into_iter().filter(|w| !w.is_empty()).collect();
            s += &format!(
                "{}\t{l}\t{level}\t{}\t{}\n",
                k.key(),
                what.len().max(1),
                what.join("; ").replace(['\t', '\n'], " ")
            );
        }
        s
    }
    /// The held form: kind, lens and what, one entry a line.
    pub fn held(&self) -> String {
        self.entries
            .iter()
            .map(|e| {
                format!(
                    "{}\t{}\t{}\n",
                    e.kind.key(),
                    e.lens,
                    e.what.replace(['\t', '\n'], " ")
                )
            })
            .collect()
    }
    /// The report: the totals, then a table per kind.
    pub fn markdown(&self) -> String {
        use std::fmt::Write;
        let all = covered();
        let mut s = String::new();
        let _ = writeln!(s, "# Census of mathematics, physics and chemistry\n");
        let _ = writeln!(
            s,
            "Made by `cargo xtask census` from the code, the three spines and the pack; every \
             entry found by a rule, none by hand. Lenses covered: {} ({} mathematics, {} physics, \
             {} chemistry).\n",
            all.len(),
            all.iter().filter(|l| l.level == Level::Mathematics).count(),
            all.iter().filter(|l| l.level == Level::Physics).count(),
            all.iter().filter(|l| l.level == Level::Chemistry).count()
        );
        for n in &self.notes {
            let _ = writeln!(s, "- {n}");
        }
        let _ = writeln!(
            s,
            "\n## Totals\n\n| kind | entries | lenses | rule |\n|---|---|---|---|"
        );
        let groups = self.by_lens();
        for (k, n) in self.totals() {
            let lenses = groups.iter().filter(|(g, _, _)| *g == k).count();
            let _ = writeln!(s, "| `{}` | {n} | {lenses} | {} |", k.key(), k.rule());
        }
        for k in Kind::ALL {
            let rows: Vec<_> = groups.iter().filter(|(g, _, _)| *g == k).collect();
            let _ = writeln!(
                s,
                "\n## `{}` ({} lenses)\n\n{}\n",
                k.key(),
                rows.len(),
                k.rule()
            );
            if rows.is_empty() {
                let _ = writeln!(s, "None.");
                continue;
            }
            let _ = writeln!(
                s,
                "| lens | level | n | what | why it stays |\n|---|---|---|---|---|"
            );
            for (_, l, what) in rows {
                let level = crate::lens(l).map_or("spine", |x| x.level.name());
                let mut why: Vec<&str> = what
                    .iter()
                    .map(|w| honest(k.key(), l, w).unwrap_or("not yet said"))
                    .collect();
                why.dedup();
                let what: Vec<&str> = what.iter().copied().filter(|w| !w.is_empty()).collect();
                let _ = writeln!(
                    s,
                    "| `{l}` | {level} | {} | {} | {} |",
                    what.len().max(1),
                    what.join("; ").replace('|', "\\|"),
                    why.join(" / ").replace('|', "\\|")
                );
            }
        }
        s
    }
}

/// Why each loose end that stays stays: the rules of `census/honest.tsv`, kind, lens (a key,
/// `@mathematics`, `@physics` or `*`), what (or `*`), reason.
const HONEST: &str = include_str!("census/honest.tsv");

/// An honest rule: kind, lens, what, reason.
type Honest = (&'static str, &'static str, &'static str, &'static str);

/// The honest rules, in order (read once).
pub fn honest_rules() -> &'static [Honest] {
    static RULES: std::sync::LazyLock<Vec<Honest>> = std::sync::LazyLock::new(|| {
        HONEST
            .lines()
            .filter(|l| !l.starts_with('#') && !l.trim().is_empty())
            .filter_map(|l| {
                let mut f = l.splitn(4, '\t');
                Some((f.next()?, f.next()?, f.next()?, f.next()?))
            })
            .collect()
    });
    &RULES
}

/// Whether the rule's lens field covers lens `key`.
fn covers(rule: &str, key: &str) -> bool {
    match rule {
        "*" => true,
        "@mathematics" => crate::lens(key).is_some_and(|l| l.level == Level::Mathematics),
        "@physics" => crate::lens(key).is_some_and(|l| l.level == Level::Physics),
        "@chemistry" => crate::lens(key).is_some_and(|l| l.level == Level::Chemistry),
        k => k == key,
    }
}

/// The reason an entry (kind, lens, what) stays, if a rule gives one: the first that matches.
pub fn honest(kind: &str, lens: &str, what: &str) -> Option<&'static str> {
    honest_rules()
        .iter()
        .find(|(k, l, w, _)| *k == kind && covers(l, lens) && (*w == "*" || *w == what))
        .map(|r| r.3)
}

pub(crate) mod source;

#[cfg(test)]
mod tests;
