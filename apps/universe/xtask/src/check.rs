//! `cargo xtask check [--strict]`: reads `content/atlas.pack` and fails
//! unless it holds the format's rules, every passage, equation and graph
//! quote is its pinned file's by `proof`'s own reading, a rebuild gives the
//! same bytes, the slice's path exists and every concept's identity is
//! accounted for. Prints a table for review.

use crate::build::{self, Crosswalk, runs};
use crate::lock::{Entry, Lock};
use crate::{Result, proof, xml};
use atlas_format::*;
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::path::Path;

/// The path that must exist: natural logarithm, Nernst equation, resting potential.
const PATH: [u64; 3] = [204037, 751124, 383566];

pub fn run(root: &Path, strict: bool) -> Result<()> {
    let bytes = std::fs::read(root.join(crate::PACK)).map_err(|e| format!("{}: {e}", crate::PACK))?;
    let pack = Pack::from_bytes(&bytes).map_err(|e| e.to_string())?;
    let lock = Lock::read(root)?;
    let pinned = proof::load(root, &lock)?;
    proof::passages(&pack, &pinned)?;
    proof::graph(&pack, &pinned)?;
    let why = proof::fields(&pack, &pinned)?;
    let mut texts: BTreeMap<String, String> = BTreeMap::new();
    for p in &pack.passages {
        let key = pack.source(p.source).map(|s| s.key.clone()).unwrap_or_default();
        if !texts.contains_key(&key) {
            let entry = lock.get(&key).ok_or_else(|| format!("{key}: not in sources.lock"))?;
            texts.insert(key.clone(), source_text(root, entry)?);
        }
        if let Some(body) = texts.get(&key) {
            verbatim(p, body).map_err(|e| format!("{}: {e}", p.key))?;
        }
    }

    let (again, _) = build::build(root)?;
    if again.to_bytes().map_err(|e| e.to_string())? != bytes {
        return Err("a rebuild does not give the same bytes".into());
    }

    let wd = |q: u64| {
        let i = pack.concepts.binary_search_by(|c| c.key.cmp(&ConceptKey::Wikidata(q)));
        i.map(|i| ConceptId(i as u32)).map_err(|_| format!("Q{q} is not in the pack"))
    };
    let mut hops = Vec::new();
    for pair in PATH.windows(2) {
        if let [a, b] = pair {
            let found = path(&pack, wd(*a)?, wd(*b)?);
            hops.extend(found.ok_or_else(|| format!("no path from Q{a} to Q{b}"))?);
        }
    }

    let crosswalk = Crosswalk::read(root)?;
    for c in &pack.concepts {
        let ok = match (&c.key, &c.identity) {
            (ConceptKey::Local(_), id) => *id == Identity::Local,
            (ConceptKey::Wikidata(_), Identity::Local) => false,
            (ConceptKey::Wikidata(_), Identity::Label) => pinned.labelled(&c.label) == 1,
            (ConceptKey::Wikidata(q), Identity::Crosswalk { .. }) => {
                crosswalk.lines.iter().any(|l| l.concept == format!("Q{q}"))
            }
            (ConceptKey::Wikidata(_), _) => true,
        };
        if !ok {
            return Err(format!("{}: identity {:?} does not hold for its key", c.label, c.identity));
        }
    }
    models(&pack)?;
    scenes(&pack)?;
    let unapproved: Vec<String> = crosswalk
        .lines
        .iter()
        .filter(|l| l.approved_by.trim().is_empty())
        .map(|l| format!("{} ({}, evidence: {})", l.term, l.source, l.evidence))
        .collect();

    table(&pack, &hops, &why);
    let (fragments, short_links) = short_quotes(&pack);
    println!("\nEdges with a quote shorter than six words (not counting titles): {fragments}");
    if strict && !unapproved.is_empty() {
        return Err(format!("crosswalk lines not approved: {}", unapproved.join("; ")));
    }
    if strict && let Some(e) = short_links.first() {
        return Err(format!("edge {e}: a body-link quote shorter than four words"));
    }
    println!("\ncheck passed{}", if strict { " (strict)" } else { "" });
    Ok(())
}

/// How many edges have a text quote (not the name of its target) shorter
/// than six words; the body-link edges with one shorter than four.
fn short_quotes(pack: &Pack) -> (usize, Vec<usize>) {
    let words = |e: &Edge, x: &Evidence| {
        let text =
            pack.source(x.source).is_some_and(|s| matches!(s.kind, SourceKind::Textbook | SourceKind::Encyclopedia));
        let title = pack.concept(e.to).is_some_and(|c| build::norm(&c.label) == build::norm(&x.quote));
        (text && !title).then(|| x.quote.split_whitespace().count())
    };
    let short = |e: &Edge, n: usize| e.evidence.iter().any(|x| words(e, x).is_some_and(|w| w < n));
    let links = pack.edges.iter().enumerate().filter(|(_, e)| e.kind == EdgeKind::AuthoredLink && short(e, 4));
    (pack.edges.iter().filter(|e| short(e, 6)).count(), links.map(|(i, _)| i).collect())
}

/// Every formula's model is in `atlas-model`, cites the passage the pack
/// prints the formula in, passes its unit check, and gives a number from the
/// pack's own constants; and those constants are the SI's defining products
/// (R = N_A·k, F = N_A·e), which no table of ours typed in.
fn models(pack: &Pack) -> Result<()> {
    use crate::model::{F_NAME, FARADAY_CONSTANT, GAS_CONSTANT, Quantity, R_NAME};
    let (avogadro, boltzmann, charge) = (6.022_140_76e23, 1.380_649e-23, 1.602_176_634e-19);
    let mut constants = crate::model::Constants::new();
    for (name, dimension, si) in
        [(R_NAME, GAS_CONSTANT, avogadro * boltzmann), (F_NAME, FARADAY_CONSTANT, avogadro * charge)]
    {
        let c = pack
            .constants
            .iter()
            .find(|c| c.name == name)
            .ok_or_else(|| format!("{name}: not among the pack's constants"))?;
        if ((c.value - si) / si).abs() > 1e-9 {
            return Err(format!("{name}: the pack has {}, the SI's definition gives {si}", c.value));
        }
        constants.insert(name.to_owned(), Quantity::new(c.value, dimension).map_err(|e| format!("{name}: {e:?}"))?);
    }
    for f in &pack.formulas {
        let Some(key) = &f.model else { continue };
        let model = crate::model::model(key).ok_or_else(|| format!("{}: no model {key} in atlas-model", f.key))?;
        let printed = pack.passage(f.passage).map(|p| p.key.as_str()).unwrap_or_default();
        if model.source.passage_key != printed {
            return Err(format!(
                "{key}: the model cites {}, the pack prints it in {printed}",
                model.source.passage_key
            ));
        }
        model.check_units().map_err(|e| format!("{key}: units: {e:?}"))?;
        let inputs = model.defaults().map_err(|e| format!("{key}: defaults: {e:?}"))?;
        model.evaluate(&inputs, &constants).map_err(|e| format!("{key}: {e:?}"))?;
    }
    Ok(())
}

/// Every formula a lens of `universe` names is one the pack prints.
fn scenes(pack: &Pack) -> Result<()> {
    for lens in universe::lenses() {
        if let Some(key) = lens.formula
            && pack.formula_by_key(key).is_none()
        {
            return Err(format!("lens {}: the pack has no formula {key}", lens.key));
        }
    }
    Ok(())
}

/// A pinned file's text, white space squeezed: what passages may be cut
/// from (without what `proof` leaves out, an equation as a break).
fn source_text(root: &Path, entry: &Entry) -> Result<String> {
    let doc = xml::parse(&entry.text(root)?)?;
    let skip: fn(&xml::El) -> bool = match entry.key.starts_with("enwiki:") {
        true => proof::wiki_skipped,
        false => proof::cnx_skipped,
    };
    fn walk(el: &xml::El, skip: fn(&xml::El) -> bool, out: &mut String) {
        for k in &el.kids {
            match k {
                xml::Node::Text(t) => out.push_str(t),
                xml::Node::El(e) if e.is_math() => out.push('\u{1}'),
                xml::Node::El(e) if !skip(e) => walk(e, skip, out),
                xml::Node::El(_) => {}
            }
        }
    }
    let mut body = String::new();
    walk(&doc, skip, &mut body);
    Ok(squeeze(&body))
}

/// Every run of a passage's words between two equations must be found in
/// its source's text with its spacing (white space squeezed): `proof`
/// proves order and completeness without white space (and titles with it),
/// this proves no words were joined or split.
fn verbatim(p: &Passage, body: &str) -> Result<()> {
    fn cut(i: &[Inline], cur: &mut String, out: &mut Vec<String>) {
        for x in i {
            match x {
                Inline::Text(t) => cur.push_str(t),
                Inline::Math(_) => out.push(std::mem::take(cur)),
                Inline::Emphasis(t)
                | Inline::Strong(t)
                | Inline::Subscript(t)
                | Inline::Superscript(t)
                | Inline::Term(t) => cut(t, cur, out),
                Inline::Link { text, .. } => cut(text, cur, out),
            }
        }
    }
    let mut pieces = Vec::new();
    for b in &p.blocks {
        for r in runs(b) {
            let mut cur = String::new();
            cut(r, &mut cur, &mut pieces);
            pieces.push(cur);
        }
    }
    for piece in pieces {
        let s = squeeze(&piece);
        if !body.contains(&s) {
            return Err(format!("words not in the pinned source: {s:?}"));
        }
    }
    Ok(())
}

/// A shortest path between two concepts over the edges either way, never a
/// `Negative` one: the edges' indexes.
fn path(pack: &Pack, from: ConceptId, to: ConceptId) -> Option<Vec<usize>> {
    let mut back: BTreeMap<ConceptId, (ConceptId, usize)> = BTreeMap::new();
    let mut seen = BTreeSet::from([from]);
    let mut queue = VecDeque::from([from]);
    while let Some(at) = queue.pop_front() {
        if at == to {
            let mut hops = Vec::new();
            let mut cur = to;
            while let Some(&(prev, e)) = back.get(&cur) {
                hops.push(e);
                cur = prev;
            }
            hops.reverse();
            return Some(hops);
        }
        for (i, e) in pack.edges.iter().enumerate() {
            let next = match (e.from == at, e.to == at) {
                _ if e.kind == EdgeKind::Negative => continue,
                (true, _) => e.to,
                (_, true) => e.from,
                _ => continue,
            };
            if seen.insert(next) {
                back.insert(next, (at, i));
                queue.push_back(next);
            }
        }
    }
    None
}

fn kind_name(k: &EdgeKind) -> String {
    match k {
        EdgeKind::Ontology { relation } => format!("Ontology ({relation})"),
        other => format!("{other:?}"),
    }
}

fn table(pack: &Pack, hops: &[usize], why: &[String]) {
    let label = |c: ConceptId| pack.concept(c).map(|c| c.label.clone()).unwrap_or_default();
    let skey = |s: SourceId| pack.source(s).map(|s| s.key.clone()).unwrap_or_default();
    let cell = |t: &str| t.replace('|', "\\|").replace('\n', " ");
    let head = |title: &str, n: usize, cols: &str| {
        let line = cols.split(" | ").map(|_| "---").collect::<Vec<_>>().join("|");
        println!("\n## {title} ({n})\n\n| {cols} |\n|{line}|");
    };
    head("Sources", pack.sources.len(), "key | revision | retrieved | licence | credit");
    for s in &pack.sources {
        let rev: String = s.revision.chars().take(12).collect();
        let l = &s.licence;
        println!("| {} | {rev} | {} | [{}]({}) | {} |", s.key, s.retrieved, l.name, l.url, s.credit);
    }
    let mut per: BTreeMap<String, usize> = BTreeMap::new();
    pack.passages.iter().for_each(|p| *per.entry(skey(p.source)).or_default() += 1);
    head("Passages", pack.passages.len(), "source | passages");
    per.iter().for_each(|(k, n)| println!("| {k} | {n} |"));
    head("Concepts", pack.concepts.len(), "key | label | kind | field | why | identity");
    for (c, why) in pack.concepts.iter().zip(why) {
        let key = match &c.key {
            ConceptKey::Wikidata(q) => format!("Q{q}"),
            ConceptKey::Local(l) => l.clone(),
        };
        println!("| {key} | {} | {:?} | {:?} | {why} | {:?} |", c.label, c.kind, c.field, c.identity);
    }
    let mut counts: BTreeMap<(String, String), usize> = BTreeMap::new();
    pack.edges.iter().for_each(|e| *counts.entry((kind_name(&e.kind), format!("{:?}", e.status))).or_default() += 1);
    head("Edges by kind and status", pack.edges.len(), "kind | status | count");
    counts.iter().for_each(|((k, s), n)| println!("| {k} | {s} | {n} |"));
    println!("\n## Formulas\n");
    for f in &pack.formulas {
        let syms = f.symbols.iter().map(|s| format!("{} = {}", s.symbol, label(s.concept)));
        let syms: Vec<String> = syms.collect();
        println!("- `{}` ({}): `{}`; symbols: {}", f.key, label(f.concept), f.equation.plain, syms.join(", "));
        for c in &f.conditions {
            println!("  - condition ({} `{}`): {}", skey(c.source), c.locator, c.quote);
        }
    }
    println!("\n## Constants\n");
    for c in &pack.constants {
        println!("- {}: {} {} (exact: {})", c.name, c.printed, c.unit, c.exact);
    }
    let path = hops.iter().filter_map(|&i| pack.edges.get(i).map(|e| (i, e)));
    let path = path.map(|(i, e)| format!("#{i} {} → {} ({})", label(e.from), label(e.to), kind_name(&e.kind)));
    println!("\n## Path\n\n{}", path.collect::<Vec<_>>().join("; "));
    head("Every edge with its evidence", pack.edges.len(), "# | from | to | kind | status | evidence | right?");
    for (i, e) in pack.edges.iter().enumerate() {
        let quote = |x: &Evidence| format!("{} `{}`: “{}”", skey(x.source), x.locator, cell(&x.quote));
        let mut ev: Vec<String> = e.evidence.iter().map(quote).collect();
        ev.extend(e.conditions.iter().map(|x| format!("CONDITION {}", quote(x))));
        let (from, to, kind) = (label(e.from), label(e.to), kind_name(&e.kind));
        println!("| {i} | {from} | {to} | {kind} | {:?} | {} | |", e.status, ev.join("<br>"));
    }
}
