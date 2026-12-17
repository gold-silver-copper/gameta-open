//! Parsoid HTML of one Wikipedia revision to passages: the lead and each
//! top-level section. Navboxes, hatnotes, infoboxes, references, figures and
//! tables are dropped, so none of their links ever reaches a passage.

use crate::Result;
use crate::build::{Ctx, Part, finish, push_text};
use crate::math;
use crate::xml::{El, Node};
use atlas_format::{Block, Inline};

/// Sections that are lists of links or references, not prose.
const SKIP_SECTIONS: [&str; 11] = [
    "See also", "References", "Notes", "Further reading", "External links", "Sources", "Bibliography", "Citations",
    "Footnotes", "Notes and references",
    // Algorithms set out as nested steps the passage builder cannot yet keep in order.
    "Computational methods",
];
const DROP: [&str; 13] = [
    "table", "figure", "style", "script", "link", "meta", "img", "audio", "video", "noscript", "caption", "figcaption",
    "title",
];
const DROP_CLASSES: [&str; 14] = [
    "hatnote", "navbox", "navbox-styles", "sidebar", "infobox", "metadata", "ambox", "reflist", "refbegin",
    "mw-references-wrap", "shortdescription", "thumb", "gallery", "noprint",
];

/// The article's title as its revision gives it.
pub fn title(doc: &El) -> String {
    let all = doc.descendants();
    all.iter().find(|e| e.name == "title").map(|t| t.text()).unwrap_or_default()
}

/// Every title the article's body links, as Parsoid writes it (`title=`).
pub fn link_titles(doc: &El) -> Vec<String> {
    let all = doc.descendants();
    all.iter()
        .filter(|e| e.name == "a" && e.attr("rel") == Some("mw:WikiLink"))
        .filter_map(|e| e.attr("title").map(str::to_string))
        .collect()
}

/// Why an element is dropped, if it is.
fn dropped(el: &El) -> Option<String> {
    if DROP.contains(&el.name.as_str()) {
        return Some(el.name.clone());
    }
    if let Some(c) = DROP_CLASSES.iter().find(|c| el.has_class(c)) {
        return Some(format!("{} ({c})", el.name));
    }
    if el.attr("role") == Some("note") {
        return Some("hatnote".into());
    }
    let typeof_ = el.attr("typeof").unwrap_or_default();
    if typeof_.contains("mw:Extension/ref") || typeof_.contains("mw:File") {
        return Some(typeof_.to_string());
    }
    el.has_class("mw-ref").then(|| "reference mark".into())
}

pub fn parts(doc: &El, ctx: &mut Ctx) -> Result<Vec<Part>> {
    let body = doc.child("body").ok_or("Parsoid HTML: no <body>")?;
    let mut parts = Vec::new();
    for sec in body.elements().filter(|e| e.name == "section") {
        let heading = sec.elements().find(|e| e.name.len() == 2 && e.name.starts_with('h'));
        let (locator, title) = match heading {
            Some(h) => (h.attr("id").unwrap_or_default().to_string(), atlas_format::squeeze(&h.text())),
            None => ("lead".to_string(), title(doc)),
        };
        if SKIP_SECTIONS.contains(&title.as_str()) {
            ctx.drop(&format!("section \"{title}\""));
            continue;
        }
        let mut blocks = Vec::new();
        let body: Vec<Node> =
            sec.kids.iter().filter(|k| !matches!(k, Node::El(e) if Some(e) == heading)).cloned().collect();
        flow(&body, ctx, &mut blocks)?;
        if !blocks.is_empty() {
            parts.push(Part { locator, title, blocks });
        }
    }
    Ok(parts)
}

fn flow(nodes: &[Node], ctx: &mut Ctx, out: &mut Vec<Block>) -> Result<()> {
    let mut run = Vec::new();
    for node in nodes {
        let el = match node {
            Node::Text(t) => {
                push_text(&mut run, t);
                continue;
            }
            Node::El(el) => el,
        };
        if let Some(why) = dropped(el) {
            ctx.drop(&why);
            continue;
        }
        let name = el.name.as_str();
        let block = matches!(
            name,
            "p" | "h2"
                | "h3"
                | "h4"
                | "h5"
                | "h6"
                | "ul"
                | "ol"
                | "dl"
                | "dd"
                | "dt"
                | "div"
                | "section"
                | "blockquote"
                | "center"
        );
        if !block {
            run.extend(inline(el, ctx)?);
            continue;
        }
        paragraph(std::mem::take(&mut run), out);
        match name {
            "p" | "dt" => paragraph(inlines(&el.kids, ctx)?, out),
            // An indented line: an equation, or an item (as of a symbol legend).
            "dd" => match finish(inlines(&el.kids, ctx)?) {
                Some(p) if !matches!(p.as_slice(), [Inline::Math(_)]) => {
                    out.push(Block::List { ordered: false, items: vec![p] })
                }
                p => paragraph(p.unwrap_or_default(), out),
            },
            "ul" | "ol" => {
                let mut items = Vec::new();
                list_items(el, ctx, &mut items)?;
                if !items.is_empty() {
                    out.push(Block::List { ordered: name == "ol", items });
                }
            }
            h if h.starts_with('h') => {
                let level = h.get(1..).and_then(|l| l.parse::<u8>().ok()).unwrap_or(2);
                if let Some(text) = finish(inlines(&el.kids, ctx)?) {
                    out.push(Block::Heading { level: level.saturating_sub(1), text });
                }
            }
            _ => flow(&el.kids, ctx, out)?,
        }
    }
    paragraph(run, out);
    Ok(())
}

/// A paragraph, or an equation if an equation is all it holds.
fn paragraph(run: Vec<Inline>, out: &mut Vec<Block>) {
    let Some(mut p) = finish(run) else { return };
    if let [Inline::Math(_)] = p.as_slice()
        && let Some(Inline::Math(e)) = p.pop()
    {
        out.push(Block::Equation(e));
        return;
    }
    out.push(Block::Paragraph(p));
}

fn list_items(list: &El, ctx: &mut Ctx, items: &mut Vec<Vec<Inline>>) -> Result<()> {
    for li in list.elements().filter(|i| i.name == "li") {
        if let Some(why) = dropped(li) {
            ctx.drop(&why);
            continue;
        }
        let nested = |e: &El| e.name == "ul" || e.name == "ol";
        let own: Vec<Node> = li.kids.iter().filter(|k| !matches!(k, Node::El(e) if nested(e))).cloned().collect();
        if let Some(text) = finish(inlines(&own, ctx)?) {
            items.push(text);
        }
        for n in li.elements().filter(|e| nested(e)) {
            list_items(n, ctx, items)?;
        }
    }
    Ok(())
}

pub fn inlines(nodes: &[Node], ctx: &mut Ctx) -> Result<Vec<Inline>> {
    let mut out = Vec::new();
    for n in nodes {
        match n {
            Node::Text(t) => push_text(&mut out, t),
            Node::El(el) => out.extend(inline(el, ctx)?),
        }
    }
    Ok(out)
}

fn inline(el: &El, ctx: &mut Ctx) -> Result<Vec<Inline>> {
    if let Some(why) = dropped(el) {
        ctx.drop(&why);
        return Ok(Vec::new());
    }
    if el.is_math() {
        return Ok(vec![Inline::Math(math::equation(el)?)]);
    }
    let kids = inlines(&el.kids, ctx)?;
    Ok(match el.name.as_str() {
        "i" | "em" | "var" => vec![Inline::Emphasis(kids)],
        "b" | "strong" => vec![Inline::Strong(kids)],
        "sub" => vec![Inline::Subscript(kids)],
        "sup" => vec![Inline::Superscript(kids)],
        "a" if el.attr("rel") == Some("mw:WikiLink") => match el.attr("title").and_then(|t| ctx.link(t, &kids)) {
            Some(to) => vec![Inline::Link { text: kids, to }],
            None => kids,
        },
        _ => kids,
    })
}
