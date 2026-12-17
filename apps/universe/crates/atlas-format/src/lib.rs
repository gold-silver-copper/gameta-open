//! The pack: everything the app shows, in one file the app reads whole.
//!
//! `cargo xtask build` writes it from the pinned sources; the app only reads it.
//! No HTML, XML or wikitext is in it: a document is a tree of [`Block`]s, an
//! equation a tree of [`Math`], a link the index of a [`Concept`].
//!
//! Three rules the builder upholds and [`Pack::check`] tests:
//! - every passage, edge and constant names the [`Source`] it came from;
//! - every [`Evidence`] quote is wording found in a passage of that source;
//! - every index points at something in the pack.
//!
//! Records are in a fixed order (the builder sorts by key), so one set of
//! sources gives one file, byte for byte.

use serde::{Deserialize, Serialize};

/// The first bytes of a pack file. The digit is the format's version.
pub const MAGIC: &[u8; 8] = b"ATLASPK1";

/// The index of a [`Source`] in [`Pack::sources`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct SourceId(pub u32);
/// The index of a [`Passage`] in [`Pack::passages`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct PassageId(pub u32);
/// The index of a [`Concept`] in [`Pack::concepts`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct ConceptId(pub u32);
/// The index of a [`Formula`] in [`Pack::formulas`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct FormulaId(pub u32);

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Pack {
    pub sources: Vec<Source>,
    pub passages: Vec<Passage>,
    pub concepts: Vec<Concept>,
    pub formulas: Vec<Formula>,
    pub edges: Vec<Edge>,
    pub constants: Vec<Constant>,
}

/// One pinned thing the pack was built from: a textbook module, one revision
/// of a Wikipedia article, a Wikidata item's file, a table of constants.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Source {
    /// `openstax:chemistry-2e:m68824`, `enwiki:Nernst_equation`, `wikidata:Q751124`, `nist:codata-2022`.
    pub key: String,
    /// What a student is shown: "Chemistry 2e, 17.4 Potential, Free Energy, and Equilibrium".
    pub title: String,
    /// The credit line the licence asks for (authors or publisher).
    pub credit: String,
    pub url: String,
    /// The commit, revision id or edition that was pinned.
    pub revision: String,
    /// The day it was fetched, `2026-11-28`.
    pub retrieved: String,
    /// SHA-256 of the pinned file, in hex.
    pub sha256: String,
    pub licence: Licence,
    pub kind: SourceKind,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Licence {
    /// `CC BY-NC-SA 4.0`, `CC BY-SA 4.0`, `CC0 1.0`, `Public domain (US Government work)`.
    pub name: String,
    /// The page the licence was read from when the source was pinned.
    pub url: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum SourceKind {
    Textbook,
    Encyclopedia,
    /// A graph or database of statements (Wikidata, an ontology).
    Graph,
    /// A table of measured or defined values (CODATA).
    Data,
}

/// A stretch of one source, word for word: a textbook section, an article's
/// section, a glossary entry.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Passage {
    /// `openstax:chemistry-2e:m68824#fs-idp1` : the source's key, `#`, the place in it.
    pub key: String,
    pub source: SourceId,
    /// The place in the source: an element's id, a section's anchor.
    pub locator: String,
    /// The heading it stands under in the source, if any.
    pub title: String,
    /// The concepts it is about (the card it is shown on).
    pub about: Vec<ConceptId>,
    pub blocks: Vec<Block>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Block {
    Heading {
        level: u8,
        text: Vec<Inline>,
    },
    Paragraph(Vec<Inline>),
    /// An equation on a line of its own.
    Equation(Equation),
    List {
        ordered: bool,
        items: Vec<Vec<Inline>>,
    },
    /// A glossary entry: the term and its meaning, as the source gives them.
    Definition {
        term: Vec<Inline>,
        meaning: Vec<Inline>,
    },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Inline {
    Text(String),
    Emphasis(Vec<Inline>),
    Strong(Vec<Inline>),
    Subscript(Vec<Inline>),
    Superscript(Vec<Inline>),
    /// A term the source marks as one it defines or names.
    Term(Vec<Inline>),
    /// An equation inside a line.
    Math(Equation),
    /// Words the source linked, resolved to a concept of the pack. A link the
    /// builder could not resolve is kept as its plain words, not as a `Link`.
    Link {
        text: Vec<Inline>,
        to: ConceptId,
    },
}

/// An equation as the source typeset it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Equation {
    pub math: Math,
    /// The equation on one line of plain text, for search and for reading
    /// aloud: the source's own (`alttext`, the TeX it was written in) where it
    /// gives one, else the tree written out.
    pub plain: String,
}

/// Presentation mathematics: the boxes of an equation, as in MathML Core.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Math {
    /// Things side by side.
    Row(Vec<Math>),
    /// A name: `E`, `T`, `ln`. One letter is set in italics, more upright.
    Ident(String),
    Number(String),
    /// An operator, relation or bracket: `=`, `−`, `(`.
    Operator(String),
    /// Words inside an equation.
    Text(String),
    Fraction {
        over: Box<Math>,
        under: Box<Math>,
    },
    Sup {
        base: Box<Math>,
        sup: Box<Math>,
    },
    Sub {
        base: Box<Math>,
        sub: Box<Math>,
    },
    SubSup {
        base: Box<Math>,
        sub: Box<Math>,
        sup: Box<Math>,
    },
    /// A square root, or the `index`-th root.
    Root {
        index: Option<Box<Math>>,
        body: Box<Math>,
    },
    /// Something set under and over a base: the limits of a sum.
    UnderOver {
        base: Box<Math>,
        under: Option<Box<Math>>,
        over: Option<Box<Math>>,
    },
    /// Rows of cells: aligned equations, a matrix.
    Table(Vec<Vec<Math>>),
    /// A gap, in ems.
    Space(f32),
}

/// Names that are no letter of an equation: functions, constants, a derivative's d, a sum's sign.
const NOT_LETTERS: [&str; 16] = [
    "sin", "cos", "tan", "ln", "log", "exp", "π", "e", "d", "Δ", "lim", "max", "min", "∑", "Σ", "∞",
];

impl Math {
    /// The names in the equation, each once, in reading order: a name with its subscript is
    /// one name (`K_m`, `v_0`); not the names of functions or constants (sin, ln, π), nor a d
    /// of a derivative, nor the running index of a sum. The app's law card and the build read
    /// an equation's letters by this one reading.
    pub fn letters(&self) -> Vec<String> {
        let mut out = Vec::new();
        self.letters_into(&mut out);
        out
    }

    fn letters_into(&self, out: &mut Vec<String>) {
        let mut push = |s: String| {
            let s = s.trim().to_owned();
            // A sign the source set as a name (a lone "-") is no letter.
            let letter = s.chars().any(char::is_alphanumeric);
            if letter && !NOT_LETTERS.contains(&s.as_str()) && !out.contains(&s) {
                out.push(s);
            }
        };
        match self {
            Math::Ident(s) => push(s.clone()),
            Math::Sub { base, sub } | Math::SubSup { base, sub, .. } if base.is_name() => {
                let b = base.flat();
                // A function's name with its base (log₁₀) is no letter; a d with a mark of its
                // own (an object's distance d_o) is one, not a differential.
                if b == "d" || !NOT_LETTERS.contains(&b.as_str()) {
                    push(format!("{b}_{}", sub.flat()));
                }
                if let Math::SubSup { sup, .. } = self {
                    sup.letters_into(out);
                }
            }
            Math::Row(v) => v.iter().for_each(|x| x.letters_into(out)),
            Math::Table(rows) => rows.iter().flatten().for_each(|x| x.letters_into(out)),
            Math::Fraction { over, under } => {
                over.letters_into(out);
                under.letters_into(out);
            }
            Math::Sup { base, sup } | Math::SubSup { base, sup, .. } => {
                base.letters_into(out);
                sup.letters_into(out);
            }
            // The subscript of what is no name ([A]₀, [Na⁺]ₒᵤₜ) labels it: no letter of its own.
            Math::Sub { base, .. } | Math::UnderOver { base, .. } => base.letters_into(out),
            Math::Root { index, body } => {
                if let Some(i) = index {
                    i.letters_into(out);
                }
                body.letters_into(out);
            }
            Math::Number(_) | Math::Operator(_) | Math::Text(_) | Math::Space(_) => {}
        }
    }

    /// Whether this piece is a plain name (one that a subscript belongs to).
    fn is_name(&self) -> bool {
        match self {
            Math::Ident(s) => !s.trim().is_empty(),
            Math::Row(v) => v.len() == 1 && v.iter().all(Math::is_name),
            _ => false,
        }
    }

    /// The piece written out flat on one line: `E_a`, `x^2`.
    pub fn flat(&self) -> String {
        match self {
            Math::Ident(s) | Math::Number(s) | Math::Operator(s) | Math::Text(s) => s.trim().into(),
            Math::Row(v) => v.iter().map(Math::flat).collect(),
            Math::Sub { base, sub } => format!("{}_{}", base.flat(), sub.flat()),
            Math::Sup { base, sup } => format!("{}^{}", base.flat(), sup.flat()),
            _ => String::new(),
        }
    }
}

/// A node of the web: an idea, a quantity, a law, a thing.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Concept {
    pub key: ConceptKey,
    pub label: String,
    pub aliases: Vec<String>,
    pub kind: ConceptKind,
    pub field: Field,
    /// Why it has that field, when a graph's statements say so: the chain of
    /// statements from the concept up to a discipline or a taught concept.
    pub field_evidence: Vec<Evidence>,
    /// How the builder knew which concept the sources' names mean.
    pub identity: Identity,
    /// The same thing under other databases' names: `("mesh", "D008564")`.
    pub ids: Vec<(String, String)>,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum ConceptKey {
    /// A Wikidata item, `Q751124` as `751124`.
    Wikidata(u64),
    /// No Wikidata item: the source's own name for it, `openstax:chemistry-2e:m68824#term-3`.
    Local(String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum ConceptKind {
    Idea,
    Quantity,
    Constant,
    Law,
    Operation,
    Unit,
    Thing,
    /// A field of study: electrochemistry.
    Field,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Field {
    Mathematics,
    Physics,
    Chemistry,
    Biology,
    /// The sources do not say.
    Unknown,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Identity {
    /// Two databases give it the same identifier.
    SharedId,
    /// A Wikipedia title, through its redirects, to the article's Wikidata item.
    Sitelink,
    /// The only item with exactly this label or alias.
    Label,
    /// A line of `crosswalk.toml`: one model proposed it, one of another
    /// family approved it. The app says so wherever it shows the concept.
    Crosswalk {
        proposed_by: String,
        approved_by: String,
    },
    /// A source's own term with no item elsewhere.
    Local,
}

/// An equation as a thing to compute with: which concept it states, where
/// its wording is, what its letters stand for.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Formula {
    /// `nernst-cell`, `nernst-membrane`.
    pub key: String,
    /// The law or relation it states.
    pub concept: ConceptId,
    /// The passage that prints it, and the equation as printed there.
    pub passage: PassageId,
    pub equation: Equation,
    /// What holds when it holds, in the source's words (each a quote).
    pub conditions: Vec<Evidence>,
    pub symbols: Vec<Symbol>,
    /// The name of its executable model in `atlas-model`, if it has one.
    pub model: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Symbol {
    /// The letter as printed: `E`, `R`, `n`.
    pub symbol: String,
    pub concept: ConceptId,
    pub evidence: Vec<Evidence>,
}

/// One link of the web, as some source states it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Edge {
    /// What the statement is about.
    pub from: ConceptId,
    pub to: ConceptId,
    pub kind: EdgeKind,
    /// What must hold for the link, in a source's words ("only one ion").
    pub conditions: Vec<Evidence>,
    /// Never empty. Every source that states the link is listed.
    pub evidence: Vec<Evidence>,
    pub status: Status,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum EdgeKind {
    /// A statement of a curated graph, under its own name for the relation:
    /// `subclass of`, `part of`, `studied by`, `calculated from`.
    Ontology { relation: String },
    /// `from` is a law or a quantity whose defining formula has a single
    /// symbol (a letter, with or without a subscript) standing for `to`.
    FormulaSymbol,
    /// `from` is a law whose formula applies the operation `to` (ln, exp).
    UsesOperation,
    /// The author of `from`'s text linked `to` in the body.
    AuthoredLink,
    /// `from` is taught in the chapter or field `to`.
    TaughtIn,
    /// Two forms of one law, each with its own conditions.
    Variant,
    /// The sources say these are not the same thing. Never drawn as a path.
    Negative,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Status {
    /// Two independent sources state it, or a curated graph does with a reference.
    Attested,
    /// One source states it.
    SingleSource,
}

/// Where a statement is written: the source, the place, the words.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Evidence {
    pub source: SourceId,
    /// The place in the source: an element's id, a section's anchor, a
    /// statement's id.
    pub locator: String,
    /// The source's own words, exactly. For a graph's statement, the statement
    /// as `subject — relation — object` in the graph's labels.
    pub quote: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Constant {
    pub concept: ConceptId,
    /// The name in the source's table: `molar gas constant`.
    pub name: String,
    pub value: f64,
    /// The value as the source prints it: `8.314 462 618...`.
    pub printed: String,
    pub unit: String,
    /// Defined, not measured.
    pub exact: bool,
    pub source: SourceId,
}

/// Why a file is not a pack, or a pack breaks its rules.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Error {
    NotAPack,
    Corrupt(String),
    /// A rule of [`Pack::check`], and the record that breaks it.
    Broken(String),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::NotAPack => write!(f, "not an atlas pack (or one of another version)"),
            Error::Corrupt(why) => write!(f, "the pack does not read: {why}"),
            Error::Broken(why) => write!(f, "the pack breaks a rule: {why}"),
        }
    }
}

impl std::error::Error for Error {}

/// The first of `items` whose key is not above the key of the one before it.
fn out_of_order<'a, T, K: PartialOrd + 'a>(
    items: &'a [T],
    key: impl Fn(&'a T) -> &'a K,
) -> Option<&'a T> {
    items.windows(2).find_map(|w| match w {
        [a, b] if key(b) <= key(a) => Some(b),
        _ => None,
    })
}

impl Pack {
    /// The pack as a file's bytes.
    pub fn to_bytes(&self) -> Result<Vec<u8>, Error> {
        let body = postcard::to_stdvec(self).map_err(|e| Error::Corrupt(e.to_string()))?;
        let mut out = MAGIC.to_vec();
        out.extend_from_slice(&body);
        Ok(out)
    }

    /// Reads a pack and checks it: a pack that reads holds its rules.
    pub fn from_bytes(bytes: &[u8]) -> Result<Pack, Error> {
        let body = bytes
            .strip_prefix(MAGIC.as_slice())
            .ok_or(Error::NotAPack)?;
        let pack: Pack = postcard::from_bytes(body).map_err(|e| Error::Corrupt(e.to_string()))?;
        pack.check()?;
        Ok(pack)
    }

    pub fn source(&self, id: SourceId) -> Option<&Source> {
        self.sources.get(id.0 as usize)
    }
    pub fn passage(&self, id: PassageId) -> Option<&Passage> {
        self.passages.get(id.0 as usize)
    }
    pub fn concept(&self, id: ConceptId) -> Option<&Concept> {
        self.concepts.get(id.0 as usize)
    }
    pub fn formula(&self, id: FormulaId) -> Option<&Formula> {
        self.formulas.get(id.0 as usize)
    }
    /// The formula of key `key` (the formulas are in key order: [`Pack::check`]).
    pub fn formula_by_key(&self, key: &str) -> Option<&Formula> {
        self.formula_index(key).map(|(_, f)| f)
    }

    /// The formula `key` with its place among the pack's formulas.
    pub fn formula_index(&self, key: &str) -> Option<(usize, &Formula)> {
        let at = self.formulas.binary_search_by(|f| f.key.as_str().cmp(key));
        at.ok().and_then(|i| Some((i, self.formulas.get(i)?)))
    }

    /// The rules every pack holds: indexes in range, no edge without
    /// evidence, every quote taken from a text source found in a passage of
    /// that source, records in key order.
    pub fn check(&self) -> Result<(), Error> {
        let broken = |why: String| Err(Error::Broken(why));
        let source = |id: SourceId, at: &str| match self.source(id) {
            Some(_) => Ok(()),
            None => Err(Error::Broken(format!("{at}: no source {}", id.0))),
        };
        let concept = |id: ConceptId, at: &str| match self.concept(id) {
            Some(_) => Ok(()),
            None => Err(Error::Broken(format!("{at}: no concept {}", id.0))),
        };
        // The wording of each text source, to find quotes in.
        let mut wording = vec![String::new(); self.sources.len()];
        for p in &self.passages {
            source(p.source, &p.key)?;
            for &c in &p.about {
                concept(c, &p.key)?;
            }
            let mut links = Vec::new();
            for b in &p.blocks {
                b.links(&mut links);
            }
            for c in links {
                concept(c, &p.key)?;
            }
            if let Some(w) = wording.get_mut(p.source.0 as usize) {
                w.push_str(&p.plain());
                w.push('\n');
            }
        }
        let quoted = |e: &Evidence, at: &str| -> Result<(), Error> {
            source(e.source, at)?;
            if e.quote.trim().is_empty() {
                return Err(Error::Broken(format!("{at}: evidence with no quote")));
            }
            let text = self
                .source(e.source)
                .is_some_and(|s| matches!(s.kind, SourceKind::Textbook | SourceKind::Encyclopedia));
            let found = wording
                .get(e.source.0 as usize)
                .is_some_and(|w| squeeze(w).contains(&squeeze(&e.quote)));
            if text && !found {
                return Err(Error::Broken(format!(
                    "{at}: quote not in any passage of its source: {:?}",
                    e.quote
                )));
            }
            Ok(())
        };
        for f in &self.formulas {
            concept(f.concept, &f.key)?;
            if self.passage(f.passage).is_none() {
                return broken(format!("{}: no passage {}", f.key, f.passage.0));
            }
            for e in &f.conditions {
                quoted(e, &f.key)?;
            }
            for s in &f.symbols {
                concept(s.concept, &f.key)?;
                if s.evidence.is_empty() {
                    return broken(format!("{}: symbol {} has no evidence", f.key, s.symbol));
                }
                for e in &s.evidence {
                    quoted(e, &f.key)?;
                }
            }
        }
        for (i, e) in self.edges.iter().enumerate() {
            let at = format!("edge {i}");
            concept(e.from, &at)?;
            concept(e.to, &at)?;
            if e.evidence.is_empty() {
                return broken(format!("{at}: no evidence"));
            }
            for ev in e.evidence.iter().chain(&e.conditions) {
                quoted(ev, &at)?;
            }
        }
        for c in &self.constants {
            concept(c.concept, &c.name)?;
            source(c.source, &c.name)?;
            if !c.value.is_finite() {
                return broken(format!("{}: value is not a number", c.name));
            }
        }
        for c in &self.concepts {
            for e in &c.field_evidence {
                quoted(e, &c.label)?;
            }
        }
        if let Some(f) = out_of_order(&self.formulas, |f| &f.key) {
            return broken(format!("{}: formulas out of key order", f.key));
        }
        if let Some(s) = out_of_order(&self.sources, |s| &s.key) {
            return broken(format!("{}: sources out of key order", s.key));
        }
        if let Some(p) = out_of_order(&self.passages, |p| &p.key) {
            return broken(format!("{}: passages out of key order", p.key));
        }
        if let Some(c) = out_of_order(&self.concepts, |c| &c.key) {
            return broken(format!("{}: concepts out of key order", c.label));
        }
        Ok(())
    }
}

/// Text with every run of white space as one blank: how a quote is compared
/// with a passage, whose line breaks are not the source's wording.
pub fn squeeze(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

impl Passage {
    /// The passage as plain text, a block a line: what search reads and what
    /// a quote is looked for in.
    pub fn plain(&self) -> String {
        let mut out = String::new();
        for b in &self.blocks {
            b.plain(&mut out);
            out.push('\n');
        }
        out
    }
}

impl Block {
    fn plain(&self, out: &mut String) {
        match self {
            Block::Heading { text, .. } | Block::Paragraph(text) => plain(text, out),
            Block::Equation(e) => out.push_str(&e.plain),
            Block::List { items, .. } => {
                for item in items {
                    plain(item, out);
                    out.push('\n');
                }
            }
            Block::Definition { term, meaning } => {
                plain(term, out);
                out.push_str(": ");
                plain(meaning, out);
            }
        }
    }

    fn links(&self, out: &mut Vec<ConceptId>) {
        match self {
            Block::Heading { text, .. } | Block::Paragraph(text) => links(text, out),
            Block::Equation(_) => {}
            Block::List { items, .. } => items.iter().for_each(|i| links(i, out)),
            Block::Definition { term, meaning } => {
                links(term, out);
                links(meaning, out);
            }
        }
    }
}

/// Inline text as plain text.
pub fn plain(inlines: &[Inline], out: &mut String) {
    for i in inlines {
        match i {
            Inline::Text(t) => out.push_str(t),
            Inline::Emphasis(x)
            | Inline::Strong(x)
            | Inline::Subscript(x)
            | Inline::Superscript(x)
            | Inline::Term(x) => {
                plain(x, out);
            }
            Inline::Math(e) => out.push_str(&e.plain),
            Inline::Link { text, .. } => plain(text, out),
        }
    }
}

fn links(inlines: &[Inline], out: &mut Vec<ConceptId>) {
    for i in inlines {
        match i {
            Inline::Text(_) | Inline::Math(_) => {}
            Inline::Emphasis(x)
            | Inline::Strong(x)
            | Inline::Subscript(x)
            | Inline::Superscript(x)
            | Inline::Term(x) => {
                links(x, out);
            }
            Inline::Link { text, to } => {
                out.push(*to);
                links(text, out);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn small() -> Pack {
        let cc = Licence {
            name: "CC BY-SA 4.0".into(),
            url: "https://creativecommons.org/licenses/by-sa/4.0/".into(),
        };
        let source = Source {
            key: "enwiki:Nernst_equation".into(),
            title: "Nernst equation".into(),
            credit: "Wikipedia contributors".into(),
            url: "https://en.wikipedia.org/wiki/Nernst_equation".into(),
            revision: "1".into(),
            retrieved: "2026-11-28".into(),
            sha256: "00".into(),
            licence: cc,
            kind: SourceKind::Encyclopedia,
        };
        let concept = |q, label: &str| Concept {
            key: ConceptKey::Wikidata(q),
            label: label.into(),
            aliases: vec![],
            kind: ConceptKind::Law,
            field: Field::Chemistry,
            field_evidence: vec![],
            identity: Identity::Sitelink,
            ids: vec![],
        };
        let passage = Passage {
            key: "enwiki:Nernst_equation#lead".into(),
            source: SourceId(0),
            locator: "lead".into(),
            title: String::new(),
            about: vec![ConceptId(1)],
            blocks: vec![Block::Paragraph(vec![
                Inline::Text("It uses the\nnatural ".into()),
                Inline::Link {
                    text: vec![Inline::Text("logarithm".into())],
                    to: ConceptId(0),
                },
                Inline::Text(".".into()),
            ])],
        };
        let edge = Edge {
            from: ConceptId(1),
            to: ConceptId(0),
            kind: EdgeKind::AuthoredLink,
            conditions: vec![],
            evidence: vec![Evidence {
                source: SourceId(0),
                locator: "lead".into(),
                quote: "uses the natural logarithm".into(),
            }],
            status: Status::SingleSource,
        };
        Pack {
            sources: vec![source],
            passages: vec![passage],
            concepts: vec![
                concept(11197, "logarithm"),
                concept(751124, "Nernst equation"),
            ],
            formulas: vec![],
            edges: vec![edge],
            constants: vec![],
        }
    }

    #[test]
    fn a_pack_reads_back_as_written() {
        let pack = small();
        let bytes = pack.to_bytes().unwrap();
        assert_eq!(Pack::from_bytes(&bytes).unwrap(), pack);
        assert_eq!(pack.to_bytes().unwrap(), bytes);
        assert_eq!(Pack::from_bytes(b"something else"), Err(Error::NotAPack));
    }

    #[test]
    fn an_edge_needs_evidence_found_in_its_source() {
        let mut none = small();
        none.edges[0].evidence.clear();
        assert!(matches!(none.check(), Err(Error::Broken(_))));
        let mut invented = small();
        invented.edges[0].evidence[0].quote = "is derived from the logarithm".into();
        assert!(matches!(invented.check(), Err(Error::Broken(_))));
        let mut dangling = small();
        dangling.edges[0].to = ConceptId(9);
        assert!(matches!(dangling.check(), Err(Error::Broken(_))));
    }
}
