//! What `check` proves against the pinned files by its own reading of them,
//! sharing nothing with the build's conversion but the XML parser: each
//! passage's title, words and equations, in order and in full, and that
//! every passage the selection rule gives is there; each equation's tree,
//! read from the MathML a second time; each graph quote, against the claim
//! it names. What is left out is written here a second time, so the build
//! dropping anything more or less makes a passage differ.

use crate::build::{FIELD_OF, FIELDS, IN_FORMULA, KINDS, REPRESENTS, STEPS, UP, norm};
use crate::lock::Lock;
use crate::xml::{El, Node};
use crate::{Result, xml};
use atlas_format::*;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// A Wikipedia article's reference sections, by heading.
const WIKI_SECTIONS: [&str; 11] = [
    "See also", "References", "Notes", "Further reading", "External links", "Sources", "Bibliography", "Citations",
    "Footnotes", "Notes and references", "Computational methods",
];
/// Parsoid HTML elements left out, by name and by class.
const WIKI_NAMES: [&str; 13] = [
    "table", "figure", "style", "script", "link", "meta", "img", "audio", "video", "noscript", "caption", "figcaption",
    "title",
];
const WIKI_CLASSES: [&str; 15] = [
    "hatnote", "navbox", "navbox-styles", "sidebar", "infobox", "metadata", "ambox", "reflist", "refbegin",
    "mw-references-wrap", "shortdescription", "thumb", "gallery", "noprint", "mw-ref",
];
/// CNXML elements left out, and a module's drill sections by class.
const CNX_NAMES: [&str; 10] =
    ["figure", "table", "media", "image", "footnote", "iframe", "label", "caption", "metadata", "abstract"];
const CNX_SECTIONS: [&str; 3] = ["coreq-skills", "practice-perfect", "section-exercises"];

/// What a Wikipedia passage leaves out: also notes, references and files.
pub fn wiki_skipped(el: &El) -> bool {
    let typeof_ = el.attr("typeof").unwrap_or_default();
    WIKI_NAMES.contains(&el.name.as_str())
        || WIKI_CLASSES.iter().any(|c| el.has_class(c))
        || el.attr("role") == Some("note")
        || typeof_.contains("mw:Extension/ref")
        || typeof_.contains("mw:File")
}

/// What a module's passage leaves out: also feature boxes (a note with a class other than an equation's callout).
pub fn cnx_skipped(el: &El) -> bool {
    CNX_NAMES.contains(&el.name.as_str())
        || (el.name == "note" && el.attr("class").is_some_and(|c| c != "equation-callout" && c != "theorem"))
        || (el.name == "section" && CNX_SECTIONS.iter().any(|c| el.has_class(c)))
}

/// The text of the first `title` element below, white space squeezed.
fn first_title(el: &El) -> String {
    let all = el.descendants();
    all.into_iter().find(|e| e.name == "title").map(|t| squeeze(&t.text())).unwrap_or_default()
}

/// The pinned files, parsed: documents by source key, Wikidata entities by
/// id, and which of those are pinned only as ancestors (never concepts).
pub struct Pinned {
    docs: BTreeMap<String, El>,
    entities: BTreeMap<String, Value>,
    ancestors: BTreeSet<String>,
}

pub fn load(root: &Path, lock: &Lock) -> Result<Pinned> {
    let (mut docs, mut entities, mut ancestors) = (BTreeMap::new(), BTreeMap::new(), BTreeSet::new());
    for e in &lock.sources {
        if e.key.starts_with("openstax:") || e.key.starts_with("enwiki:") {
            docs.insert(e.key.clone(), xml::parse(&e.text(root)?).map_err(|x| format!("{}: {x}", e.key))?);
        } else if let Some(id) = e.key.strip_prefix("wikidata:") {
            let v: Value = serde_json::from_str(&e.text(root)?).map_err(|x| format!("{}: {x}", e.key))?;
            entities.insert(id.to_string(), v.pointer(&format!("/entities/{id}")).cloned().unwrap_or_default());
            ancestors.extend(e.ancestor.then(|| id.to_string()));
        }
    }
    Ok(Pinned { docs, entities, ancestors })
}

impl Pinned {
    fn label(&self, id: &str) -> Option<&str> {
        self.entities.get(id)?.pointer("/labels/en/value")?.as_str()
    }
    /// Pinned items (not properties or ancestors) whose label is `label`, normalised.
    pub fn labelled(&self, label: &str) -> usize {
        let items = self.entities.keys().filter(|k| k.starts_with('Q') && !self.ancestors.contains(*k));
        items.filter(|k| self.label(k).is_some_and(|l| norm(l) == norm(label))).count()
    }
}

/// An element's `N` children as canonical strings: exactly `N`.
fn children<const N: usize>(el: &El) -> Result<[String; N]> {
    let k: Vec<String> = el.elements().map(mathml).collect::<Result<_>>()?;
    let n = k.len();
    <[String; N]>::try_from(k).map_err(|_| format!("MathML <{}>: {n} children", el.name))
}

/// A MathML element as a canonical string: leaves `i:x n:2 o:+ t:text`,
/// boxes `frac(over;under)`, `sup(base;sup)`, `sub(base;sub)`,
/// `subsup(base;sub;sup)`, `root(index;body)`, `uo(base;under;over)`,
/// `table([cell|cell][..])`; rows flattened, invisible elements nothing.
pub fn mathml(el: &El) -> Result<String> {
    let all = |el: &El| -> Result<Vec<String>> { el.elements().map(mathml).collect() };
    let row = |el: &El| all(el).map(|k| join(&k));
    let leaf = |tag: &str| format!("{tag}:{}", squeeze(&el.text()));
    let s = match el.name.as_str() {
        "math" | "mrow" | "mstyle" | "mpadded" | "menclose" => row(el)?,
        "semantics" => el.elements().next().map(mathml).transpose()?.unwrap_or_default(),
        "annotation" | "annotation-xml" | "mphantom" | "none" | "mprescripts" => String::new(),
        "mi" => leaf("i"),
        "mn" => leaf("n"),
        "mo" => leaf("o"),
        "mtext" | "ms" => leaf("t"),
        "mspace" => "_".into(),
        "msqrt" => format!("root(;{})", row(el)?),
        "mroot" => {
            let [body, index] = children(el)?;
            format!("root({index};{body})")
        }
        "mfrac" | "msup" | "msub" | "munder" | "mover" => {
            let [a, b] = children(el)?;
            match el.name.as_str() {
                "mfrac" => format!("frac({a};{b})"),
                "msup" => format!("sup({a};{b})"),
                "msub" => format!("sub({a};{b})"),
                "munder" => format!("uo({a};{b};)"),
                _ => format!("uo({a};;{b})"),
            }
        }
        "msubsup" | "munderover" => {
            let [a, b, c] = children(el)?;
            if el.name == "msubsup" { format!("subsup({a};{b};{c})") } else { format!("uo({a};{b};{c})") }
        }
        // base (sub sup)* [<mprescripts/> (sub sup)*]: each prescript pair on
        // an empty base before it, the base carrying the first pair after it.
        "mmultiscripts" => {
            let k: Vec<&El> = el.elements().collect();
            let cut = k.iter().position(|e| e.name == "mprescripts").unwrap_or(k.len());
            let (post, pre) = (k.get(..cut).unwrap_or_default(), k.get(cut + 1..).unwrap_or_default());
            let (base, post) = post.split_first().ok_or("MathML <mmultiscripts>: no base")?;
            let pairs = |list: &[&El], base: Option<String>| -> Result<Vec<String>> {
                let mut base = base;
                let mut out = Vec::new();
                for p in list.chunks(2) {
                    let [s, u] = p else { return Err("MathML <mmultiscripts>: odd scripts".into()) };
                    out.push(format!("subsup({};{};{})", base.take().unwrap_or_default(), mathml(s)?, mathml(u)?));
                }
                Ok(out)
            };
            let mut out = pairs(pre, None)?;
            match post.is_empty() {
                true => out.push(mathml(base)?),
                false => out.extend(pairs(post, Some(mathml(base)?))?),
            }
            join(&out)
        }
        "mtable" => {
            let rows = el.elements().filter(|r| r.name == "mtr" || r.name == "mlabeledtr");
            let cell = |r: &El| -> Result<String> { Ok(r.elements().map(row).collect::<Result<Vec<_>>>()?.join("|")) };
            let rows: Vec<String> = rows.map(|r| cell(r).map(|c| format!("[{c}]"))).collect::<Result<_>>()?;
            format!("table({})", rows.concat())
        }
        "mtr" | "mtd" => row(el)?,
        // open, the children with the separator between, close.
        "mfenced" => {
            let sep = squeeze(el.attr("separators").unwrap_or(","));
            let mut out = vec![format!("o:{}", squeeze(el.attr("open").unwrap_or("(")))];
            for (i, x) in all(el)?.into_iter().enumerate() {
                if i > 0 && !sep.is_empty() {
                    out.push(format!("o:{sep}"));
                }
                out.push(x);
            }
            out.push(format!("o:{}", squeeze(el.attr("close").unwrap_or(")"))));
            join(&out)
        }
        other => return Err(format!("MathML <{other}>: not read by check")),
    };
    Ok(s.split_whitespace().collect::<Vec<_>>().join(" "))
}

/// Boxes side by side; an empty one is nothing.
fn join(parts: &[String]) -> String {
    let full: Vec<&str> = parts.iter().map(String::as_str).filter(|p| !p.is_empty()).collect();
    full.join(" ")
}

/// A pack's equation tree in the same canonical string.
pub fn tree(m: &Math) -> String {
    let t = |m: &Math| tree(m);
    let o = |m: &Option<Box<Math>>| m.as_deref().map(tree).unwrap_or_default();
    let s = match m {
        Math::Row(items) => join(&items.iter().map(t).collect::<Vec<_>>()),
        Math::Ident(x) => format!("i:{}", squeeze(x)),
        Math::Number(x) => format!("n:{}", squeeze(x)),
        Math::Operator(x) => format!("o:{}", squeeze(x)),
        Math::Text(x) => format!("t:{}", squeeze(x)),
        Math::Space(_) => "_".into(),
        Math::Fraction { over, under } => format!("frac({};{})", t(over), t(under)),
        Math::Sup { base, sup } => format!("sup({};{})", t(base), t(sup)),
        Math::Sub { base, sub } => format!("sub({};{})", t(base), t(sub)),
        Math::SubSup { base, sub, sup } => format!("subsup({};{};{})", t(base), t(sub), t(sup)),
        Math::Root { index, body } => format!("root({};{})", o(index), t(body)),
        Math::UnderOver { base, under, over } => format!("uo({};{};{})", t(base), o(under), o(over)),
        Math::Table(rows) => {
            let row = |r: &Vec<Math>| format!("[{}]", r.iter().map(t).collect::<Vec<_>>().join("|"));
            format!("table({})", rows.iter().map(row).collect::<String>())
        }
    };
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// A passage's or a source's content: its text without white space, each
/// equation as `⟦canonical⟧`, in order.
#[derive(Default, PartialEq)]
struct Seq(String);

impl Seq {
    fn text(&mut self, t: &str) {
        self.0.extend(t.chars().filter(|c| !c.is_whitespace()));
    }
    fn math(&mut self, canon: &str) {
        self.0.push_str(&format!("⟦{canon}⟧"));
    }
    /// The nodes, without what `skip` names, math read by [`mathml`].
    fn nodes(&mut self, nodes: &[Node], skip: &dyn Fn(&El) -> bool) -> Result<()> {
        for n in nodes {
            match n {
                Node::Text(t) => self.text(t),
                Node::El(e) if e.is_math() => self.math(&mathml(e)?),
                Node::El(e) if !skip(e) => self.nodes(&e.kids, skip)?,
                Node::El(_) => {}
            }
        }
        Ok(())
    }
    fn inlines(&mut self, i: &[Inline]) {
        for x in i {
            match x {
                Inline::Text(t) => self.text(t),
                Inline::Math(e) => self.math(&tree(&e.math)),
                Inline::Emphasis(t)
                | Inline::Strong(t)
                | Inline::Subscript(t)
                | Inline::Superscript(t)
                | Inline::Term(t)
                | Inline::Link { text: t, .. } => self.inlines(t),
            }
        }
    }
    fn passage(blocks: &[Block]) -> Seq {
        let mut s = Seq::default();
        for b in blocks {
            match b {
                Block::Paragraph(t) | Block::Heading { text: t, .. } => s.inlines(t),
                Block::List { items, .. } => items.iter().for_each(|i| s.inlines(i)),
                Block::Definition { term, meaning } => {
                    s.inlines(term);
                    s.inlines(meaning);
                }
                Block::Equation(e) => s.math(&tree(&e.math)),
            }
        }
        s
    }
    fn equations(&self) -> Vec<&str> {
        self.0.split('⟦').skip(1).filter_map(|p| p.split_once('⟧').map(|(m, _)| m)).collect()
    }
}

/// Every passage a pinned file gives under the selection rule, by locator,
/// with its title: a Wikipedia article's lead (the article's title) and
/// top-level sections but the reference sections (each its heading); a
/// module's top-level sections (each its `title`), its opening (the module's
/// title), every example on its own (the first `title` in it) and each
/// glossary entry (no title); a collection's chapters that hold a pinned
/// module, as their titles (no title).
fn expected(key: &str, doc: &El, p: &Pinned) -> Result<BTreeMap<String, (String, Seq)>> {
    let mut out = BTreeMap::new();
    if key.starts_with("enwiki:") {
        let body = doc.child("body").ok_or("no <body>")?;
        for sec in body.elements().filter(|e| e.name == "section") {
            let heading = sec.elements().find(|e| e.name.len() == 2 && e.name.starts_with('h'));
            let locator = heading.map_or("lead", |h| h.attr("id").unwrap_or_default());
            let title = heading.map_or_else(|| first_title(doc), |h| squeeze(&h.text()));
            if heading.is_some() && WIKI_SECTIONS.contains(&title.as_str()) {
                continue;
            }
            let mut s = Seq::default();
            let kids = sec.kids.iter().filter(|k| !matches!(k, Node::El(e) if Some(e) == heading));
            s.nodes(&kids.cloned().collect::<Vec<_>>(), &wiki_skipped)?;
            out.insert(locator.to_string(), (title, s));
        }
    } else if key.matches(':').count() == 2 {
        let skip = |e: &El| cnx_skipped(e) || e.name == "example";
        let content = doc.child("content").ok_or("no <content>")?;
        let mut intro = Seq::default();
        for el in content.elements() {
            match el.name.as_str() {
                "section" if cnx_skipped(el) => {}
                "section" => {
                    let mut s = Seq::default();
                    let kids = el.kids.iter().filter(|k| !matches!(k, Node::El(e) if e.name == "title"));
                    s.nodes(&kids.cloned().collect::<Vec<_>>(), &skip)?;
                    let title = el.child("title").map(|t| squeeze(&t.text())).unwrap_or_default();
                    out.insert(el.attr("id").unwrap_or_default().to_string(), (title, s));
                }
                _ => intro.nodes(std::slice::from_ref(&Node::El(el.clone())), &skip)?,
            }
        }
        out.insert("intro".into(), (doc.child("title").map(El::text).unwrap_or_default(), intro));
        fn examples<'a>(el: &'a El, out: &mut Vec<&'a El>) {
            for e in el.elements().filter(|e| !cnx_skipped(e)) {
                if e.name == "example" {
                    out.push(e);
                }
                examples(e, out);
            }
        }
        let mut found = Vec::new();
        examples(content, &mut found);
        for ex in found {
            let mut s = Seq::default();
            s.nodes(&ex.kids, &skip)?;
            out.insert(ex.attr("id").unwrap_or_default().to_string(), (first_title(ex), s));
        }
        let defs = doc.child("glossary").into_iter().flat_map(|g| g.elements()).filter(|d| d.name == "definition");
        for d in defs {
            let mut s = Seq::default();
            for part in ["term", "meaning"] {
                s.nodes(&d.child(part).map(|t| t.kids.clone()).unwrap_or_default(), &cnx_skipped)?;
            }
            out.insert(d.attr("id").unwrap_or_default().to_string(), (String::new(), s));
        }
    } else {
        // A chapter is a subcollection that holds modules itself.
        let all = doc.descendants();
        let held = |s: &El| -> Vec<String> {
            let m = s.child("content").into_iter().flat_map(|c| c.elements()).filter(|m| m.name == "module");
            m.filter_map(|m| m.attr("document").map(|d| format!("{key}:{d}"))).collect()
        };
        let chapters = all.into_iter().filter(|s| s.name == "subcollection" && !held(s).is_empty());
        for (i, ch) in chapters.enumerate() {
            if held(ch).iter().any(|m| p.docs.contains_key(m)) {
                let mut s = Seq::default();
                s.text(&ch.child("title").map(El::text).unwrap_or_default());
                out.insert(format!("chapter-{}", i + 1), (String::new(), s));
            }
        }
    }
    Ok(out)
}

/// Where two sequences first part, with a little of each.
fn differ(pack: &str, source: &str) -> String {
    let at = pack.chars().zip(source.chars()).take_while(|(a, b)| a == b).count();
    let near = |s: &str| s.chars().skip(at.saturating_sub(30)).take(70).collect::<String>();
    format!("the pack has «{}», the source «{}»", near(pack), near(source))
}

/// Each passage is its locator's words and equations, in order and in
/// full; each locator the selection rule gives is a passage; each formula's
/// equation is one its passage prints.
pub fn passages(pack: &Pack, p: &Pinned) -> Result<()> {
    for (si, src) in pack.sources.iter().enumerate() {
        let Some(doc) = p.docs.get(&src.key) else { continue };
        let mut want = expected(&src.key, doc, p).map_err(|e| format!("{}: {e}", src.key))?;
        for pass in pack.passages.iter().filter(|x| x.source.0 as usize == si) {
            let (title, source) = want.remove(&pass.locator).ok_or_else(|| {
                format!("passage {}: no locator {:?} in the pinned source selects it", pass.key, pass.locator)
            })?;
            if squeeze(&pass.title) != squeeze(&title) {
                return Err(format!("passage {}: title {:?}, the source's is {title:?}", pass.key, pass.title));
            }
            let have = Seq::passage(&pass.blocks);
            let (a, b) = (have.equations(), source.equations());
            if let Some(i) = (0..a.len().max(b.len())).find(|&i| a.get(i) != b.get(i)) {
                let (x, y) = (a.get(i).unwrap_or(&"nothing"), b.get(i).unwrap_or(&"nothing"));
                return Err(format!("passage {}: equation {}: the pack reads {x}, the source {y}", pass.key, i + 1));
            }
            if have != source {
                return Err(format!(
                    "passage {}: not its source in order and in full: {}",
                    pass.key,
                    differ(&have.0, &source.0)
                ));
            }
        }
        if let Some((missing, _)) = want.iter().find(|(_, (_, s))| !s.0.is_empty()) {
            return Err(format!("{}: locator {missing:?} has words but no passage", src.key));
        }
    }
    for f in &pack.formulas {
        let printed = pack.passage(f.passage).map(|x| Seq::passage(&x.blocks)).unwrap_or_default();
        let canon = tree(&f.equation.math);
        if !printed.equations().contains(&canon.as_str()) {
            return Err(format!("formula {}: its equation {canon} is not one its passage prints", f.key));
        }
    }
    Ok(())
}

/// Each graph quote is a claim of its subject's pinned file, named by its
/// locator, with that claim's object: `subject — property — object` in their
/// pinned labels; an `Ontology` edge's relation is the property's label.
pub fn graph(pack: &Pack, p: &Pinned) -> Result<()> {
    let qid = |c: ConceptId| match pack.concept(c).map(|c| &c.key) {
        Some(ConceptKey::Wikidata(q)) => Some(format!("Q{q}")),
        _ => None,
    };
    let mut claims: Vec<(String, ConceptId, ConceptId, Option<&str>, &Evidence)> = Vec::new();
    for (i, e) in pack.edges.iter().enumerate() {
        let rel = match &e.kind {
            EdgeKind::Ontology { relation } => Some(relation.as_str()),
            _ => None,
        };
        e.evidence.iter().for_each(|x| claims.push((format!("edge {i}"), e.from, e.to, rel, x)));
    }
    // A symbol's evidence from the law's file names the symbol's item; from the symbol's own
    // file it is that item's defining formula, a claim whose object is the formula itself.
    let mut defined: Vec<(String, ConceptId, &Evidence)> = Vec::new();
    for f in &pack.formulas {
        for s in &f.symbols {
            for x in &s.evidence {
                let own = pack.source(x.source).and_then(|src| src.key.strip_prefix("wikidata:"));
                if own.is_some() && own == qid(s.concept).as_deref() {
                    defined.push((format!("formula {}", f.key), s.concept, x));
                } else {
                    claims.push((format!("formula {}", f.key), f.concept, s.concept, None, x));
                }
            }
        }
    }
    for (at, from, to, relation, ev) in claims {
        let Some(key) = pack.source(ev.source).and_then(|s| s.key.strip_prefix("wikidata:")) else { continue };
        let fail = |why: String| format!("{at}: graph quote {:?}: {why}", ev.quote);
        let (Some(subject), Some(object)) = (qid(from), qid(to)) else {
            return Err(fail("an end is not a pinned item".into()));
        };
        p.said(key, &subject, Some(&object), relation, ev).map_err(fail)?;
    }
    for (at, of, ev) in defined {
        let fail = |why: String| format!("{at}: graph quote {:?}: {why}", ev.quote);
        let subject = qid(of).ok_or_else(|| fail("not a pinned item".into()))?;
        p.said(&subject, &subject, None, None, ev).map_err(fail)?;
    }
    Ok(())
}

impl Pinned {
    /// A graph quote against the claim its locator names in the file `key`,
    /// which must be `subject`'s: the claim's property and its object (the
    /// one given, or the claim's own).
    fn said(
        &self,
        key: &str,
        subject: &str,
        object: Option<&str>,
        relation: Option<&str>,
        ev: &Evidence,
    ) -> Result<(String, String)> {
        let (p, fail) = (self, |why: &str| Err(why.to_string()));
        if subject != key {
            return fail("cites another item's file than its subject's");
        }
        let entity = p.entities.get(key);
        let all = entity.and_then(|v| v.pointer("/claims")).and_then(Value::as_object);
        let claim = all.into_iter().flat_map(|m| m.values()).filter_map(Value::as_array).flatten();
        let Some(claim) = claim.into_iter().find(|c| c.pointer("/id").and_then(Value::as_str) == Some(&ev.locator))
        else {
            return fail("no such claim in the subject's pinned file");
        };
        let str_at = |v: &Value, ptr: &str| v.pointer(ptr).and_then(Value::as_str).unwrap_or_default().to_string();
        let prop = str_at(claim, "/mainsnak/property");
        let name = |id: &str| p.label(id).unwrap_or_default().to_string();
        let (rel, objects) = match prop == IN_FORMULA {
            true => {
                let q = claim.pointer(&format!("/qualifiers/{REPRESENTS}")).and_then(Value::as_array);
                let q: Vec<String> = q.into_iter().flatten().map(|s| str_at(s, "/datavalue/value/id")).collect();
                let sym = str_at(claim, "/mainsnak/datavalue/value");
                (format!("{}: {sym}, {}", name(IN_FORMULA), name(REPRESENTS)), q)
            }
            // A claim whose value is text (a defining formula): the text is its object.
            false if claim.pointer("/mainsnak/datavalue/value").is_some_and(Value::is_string) => {
                let text = str_at(claim, "/mainsnak/datavalue/value");
                let said = format!("{} — {} — {text}", name(subject), name(&prop));
                if object.is_some() || said != ev.quote || name(&prop).is_empty() {
                    return fail(&format!("the pinned claim {} says {said:?}", ev.locator));
                }
                return Ok((prop, text));
            }
            false => (name(&prop), vec![str_at(claim, "/mainsnak/datavalue/value/id")]),
        };
        if name(&prop).is_empty() || relation.is_some_and(|r| r != rel) {
            return fail(&format!("the relation is not the pinned label of {prop}, {rel:?}"));
        }
        let object = object.or(objects.first().map(String::as_str)).unwrap_or_default().to_string();
        let said = format!("{} — {rel} — {}", name(subject), name(&object));
        if !objects.contains(&object) || said != ev.quote {
            return fail(&format!("the pinned claim {} says {said:?}", ev.locator));
        }
        Ok((prop, object))
    }
}

/// The field an item ends a walk with: its book's subject, else the table's.
fn ends(taught: &BTreeMap<String, Field>, id: &str) -> Option<Field> {
    taught.get(id).copied().or_else(|| FIELD_OF.iter().find(|(q, _)| format!("Q{q}") == id).map(|(_, f)| *f))
}

/// The fields the statements `UP` of `id` reach in the fewest steps, through
/// pinned items and in at most `STEPS`; and how many steps that is. A class
/// of `KINDS` that is no end is not gone through.
fn reach(p: &Pinned, taught: &BTreeMap<String, Field>, id: &str) -> Result<(BTreeSet<Field>, usize)> {
    let mut level = vec![id.to_string()];
    let mut seen: BTreeSet<String> = level.iter().cloned().collect();
    for steps in 1..=STEPS {
        let (mut found, mut next) = (BTreeSet::new(), Vec::new());
        for q in &level {
            let e = p.entities.get(q).ok_or_else(|| format!("{q}: on {id}'s way to a field, not pinned"))?;
            let claims = UP.iter().filter_map(|prop| e.pointer(&format!("/claims/{prop}"))?.as_array()).flatten();
            for c in claims.filter(|c| c.pointer("/rank").and_then(Value::as_str) != Some("deprecated")) {
                let Some(o) = c.pointer("/mainsnak/datavalue/value/id").and_then(Value::as_str) else { continue };
                let kind = KINDS.iter().any(|(k, _)| format!("Q{k}") == o);
                match ends(taught, o) {
                    Some(f) => drop(found.insert(f)),
                    None if !kind && seen.insert(o.to_string()) => next.push(o.to_string()),
                    None => {}
                }
            }
        }
        if !found.is_empty() {
            return Ok((found, steps));
        }
        level = next;
    }
    Ok((BTreeSet::new(), 0))
}

/// Each concept's field, derived again from the pinned files: the subject of
/// its book (the book of its own key, or of the entries that teach it), else
/// the one field its statements reach in the fewest steps, by `reach`. The
/// pack's chain must be pinned claims of `UP`, each about the last one's
/// object, as long as that walk and ending where the field is. Gives each
/// concept's reason, for the table.
pub fn fields(pack: &Pack, p: &Pinned) -> Result<Vec<String>> {
    let book = |key: &str| Some(key.strip_prefix("openstax:")?.split([':', '#']).next()?.to_string());
    let mut books = vec![BTreeSet::new(); pack.concepts.len()];
    for (c, set) in pack.concepts.iter().zip(&mut books) {
        if let ConceptKey::Local(k) = &c.key {
            set.extend(book(k));
        }
    }
    for e in pack.edges.iter().filter(|e| e.kind == EdgeKind::TaughtIn) {
        let taught: Vec<String> = e.evidence.iter().filter_map(|x| book(&pack.source(x.source)?.key)).collect();
        for end in [e.from, e.to] {
            if let Some(set) = books.get_mut(end.0 as usize) {
                set.extend(taught.iter().cloned());
            }
        }
    }
    let subject = |set: &BTreeSet<String>| set.iter().find_map(|b| FIELDS.iter().find(|(k, _)| k == b));
    let qid = |c: &Concept| match &c.key {
        ConceptKey::Wikidata(q) => Some(format!("Q{q}")),
        ConceptKey::Local(_) => None,
    };
    let taught = pack.concepts.iter().zip(&books).filter_map(|(c, set)| Some((qid(c)?, subject(set)?.1)));
    let taught: BTreeMap<String, Field> = taught.collect();
    let mut out = Vec::new();
    for (c, set) in pack.concepts.iter().zip(&books) {
        let fail = |why: String| format!("{}: field {:?}: {why}", c.label, c.field);
        let (mut end, mut chain) = (qid(c).unwrap_or_default(), String::new());
        for ev in &c.field_evidence {
            let key = pack.source(ev.source).and_then(|s| s.key.strip_prefix("wikidata:")).unwrap_or_default();
            let (prop, object) = p.said(key, &end, None, None, ev).map_err(|e| fail(format!("{:?}: {e}", ev.quote)))?;
            if !UP.contains(&prop.as_str()) || p.label(&object).is_none() {
                return Err(fail(format!("{:?}: no statement a field is read from", ev.quote)));
            }
            let more = ev.quote.strip_prefix(p.label(&end).unwrap_or_default()).unwrap_or(&ev.quote);
            chain = if chain.is_empty() { ev.quote.clone() } else { chain + more };
            end = object;
        }
        let (field, steps, why) = match (subject(set), qid(c)) {
            (Some((b, f)), _) => (*f, 0, format!("openstax:{b} → {f:?}")),
            (None, None) => (Field::Unknown, 0, "its book has no subject".to_string()),
            (None, Some(q)) => {
                let (found, steps) = reach(p, &taught, &q)?;
                match (found.first(), found.len()) {
                    (Some(f), 1) if taught.contains_key(&end) => {
                        (*f, steps, format!("{chain} → {f:?}, its book's subject"))
                    }
                    (Some(f), 1) => (*f, steps, format!("{chain} → {f:?}")),
                    (None, _) => (Field::Unknown, 0, format!("its statements reach no field in {STEPS} steps")),
                    _ => (Field::Unknown, 0, format!("its statements reach {found:?}, each in {steps} steps")),
                }
            }
        };
        if c.field != field || c.field_evidence.len() != steps || (steps > 0 && ends(&taught, &end) != Some(field)) {
            return Err(fail(format!("the pinned files give {field:?} in {steps} statements ({why})")));
        }
        out.push(why);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    const MODULE: &str = r#"<document xmlns="http://cnx.rice.edu/cnxml" xmlns:m="http://www.w3.org/1998/Math/MathML">
        <title>Mod</title><content><section id="s1"><title>Head</title><para>One.</para>
        <equation><m:math><m:mfrac><m:mrow><m:mi>R</m:mi><m:mi>T</m:mi></m:mrow><m:mi>F</m:mi></m:mfrac></m:math></equation>
        <para>Two.</para><figure><caption>gone</caption></figure></section></content></document>"#;

    #[test]
    fn a_passage_must_be_its_locator_in_order_and_in_full() {
        let doc = xml::parse(MODULE).unwrap();
        let p = Pinned { docs: BTreeMap::new(), entities: BTreeMap::new(), ancestors: BTreeSet::new() };
        let want = expected("openstax:b:m1", &doc, &p).unwrap();
        let parts = crate::cnxml::parts(&doc, &mut Default::default()).unwrap();
        let blocks = &parts[0].blocks;
        let (title, s1) = want.get("s1").unwrap();
        assert_eq!((title.as_str(), parts[0].title.as_str()), ("Head", "Head"));
        assert!(*s1 == Seq::passage(blocks));
        let (mut dropped, mut swapped) = (blocks.clone(), blocks.clone());
        dropped.remove(0);
        swapped.swap(0, 2);
        assert!(*s1 != Seq::passage(&dropped));
        assert!(*s1 != Seq::passage(&swapped));
    }

    #[test]
    fn the_nearest_field_wins_a_tie_is_unknown_and_both_walks_agree() {
        // 1 is studied by 2 (no field) and an instance of 3, a subclass of physics; 4 is part of
        // 3 and a subclass of 5, a facet of chemistry; 6 is an instance of 7, which a book teaches;
        // 8 is an instance of equation, a kind of thing, which is studied by mathematics.
        let claim = |prop: &str, to: u64| serde_json::json!({"mainsnak": {"property": prop, "datavalue": {"value": {"id": format!("Q{to}")}}}});
        let item = |claims: &[(&str, u64)]| {
            let mut all = serde_json::Map::new();
            claims
                .iter()
                .for_each(|(p, to)| all.insert(p.to_string(), Value::Array(vec![claim(p, *to)])).map_or((), drop));
            serde_json::json!({"claims": all})
        };
        let up: BTreeMap<u64, Value> = BTreeMap::from([
            (1, item(&[("P2579", 2), ("P31", 3)])),
            (2, item(&[])),
            (3, item(&[("P279", 413)])),
            (4, item(&[("P361", 3), ("P279", 5)])),
            (5, item(&[("P1269", 2329)])),
            (6, item(&[("P31", 7)])),
            (8, item(&[("P31", 11345)])),
            (11345, item(&[("P2579", 395)])),
        ]);
        let entities = up.iter().map(|(q, v)| (format!("Q{q}"), v.clone())).collect();
        let p = Pinned { docs: BTreeMap::new(), entities, ancestors: BTreeSet::new() };
        let (taught, taught_ids) =
            (BTreeMap::from([(7, Field::Biology)]), BTreeMap::from([("Q7".to_string(), Field::Biology)]));
        let cases = [(1, Field::Physics, 2), (4, Field::Unknown, 0), (6, Field::Biology, 1), (2, Field::Unknown, 0)];
        for (q, field, steps) in cases.into_iter().chain([(8, Field::Unknown, 0), (11345, Field::Mathematics, 1)]) {
            let (found, chain) = crate::build::walk(&up, &taught, q).unwrap();
            assert_eq!((found, chain.len()), (field, steps), "Q{q}");
            let (reached, n) = reach(&p, &taught_ids, &format!("Q{q}")).unwrap();
            let one = if reached.len() == 1 { reached.first().copied() } else { None };
            assert_eq!((one.unwrap_or(Field::Unknown), if one.is_some() { n } else { 0 }), (field, steps), "Q{q}");
        }
    }

    #[test]
    fn the_second_reader_agrees_with_convert_and_sees_a_swapped_fraction() {
        let doc = xml::parse(MODULE).unwrap();
        let all = doc.descendants();
        let m = all.into_iter().find(|e| e.is_math()).unwrap();
        let read = mathml(m).unwrap();
        assert_eq!(read, "frac(i:R i:T;i:F)");
        let Math::Fraction { over, under } = crate::math::equation(m).unwrap().math else { panic!() };
        assert_eq!(tree(&Math::Fraction { over: over.clone(), under: under.clone() }), read);
        assert_ne!(tree(&Math::Fraction { over: under, under: over }), read);
    }
}
