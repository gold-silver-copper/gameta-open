//! OpenStax CNXML to passages: the module's sections, examples and glossary.

use crate::Result;
use crate::build::{Ctx, Part, finish, push_text};
use crate::math;
use crate::xml::{El, Node};
use atlas_format::{Block, Inline, squeeze};

/// Sections that are drills or another course's material, not the text.
const SKIP_SECTIONS: [&str; 3] = ["coreq-skills", "practice-perfect", "section-exercises"];
/// Not prose, or not representable: dropped and counted.
const DROP: [&str; 11] =
    ["figure", "table", "media", "image", "footnote", "iframe", "label", "caption", "metadata", "glossary", "abstract"];

/// The module's title.
pub fn title(doc: &El) -> String {
    doc.child("title").map(El::text).unwrap_or_default()
}

/// The glossary: `(definition id, term as plain text, meaning element)`.
pub fn glossary(doc: &El) -> Vec<(String, String, &El)> {
    let Some(g) = doc.child("glossary") else {
        return Vec::new();
    };
    g.elements()
        .filter(|d| d.name == "definition")
        .filter_map(|d| {
            let term = d.child("term")?;
            Some((d.attr("id")?.to_string(), squeeze(&term.text()), d))
        })
        .collect()
}

/// The module as passages: its opening, each top-level section, each
/// example on its own, each glossary entry.
pub fn parts(doc: &El, ctx: &mut Ctx) -> Result<Vec<Part>> {
    let mut parts = Vec::new();
    let Some(content) = doc.child("content") else {
        return Err("CNXML: no <content>".into());
    };
    let mut intro = Vec::new();
    for el in content.elements() {
        if el.name == "section" {
            section(el, ctx, &mut parts)?;
        } else if el.name == "example" {
            example(el, ctx, &mut parts)?;
        } else {
            flow(&[Node::El(el.clone())], ctx, &mut intro, 2, &mut parts)?;
        }
    }
    if !intro.is_empty() {
        parts.push(Part { locator: "intro".into(), title: title(doc), blocks: intro });
    }
    for (id, _, def) in glossary(doc) {
        let term = def.child("term").map(|t| inlines(&t.kids, ctx)).transpose()?;
        let meaning = def.child("meaning").map(|m| inlines(&m.kids, ctx)).transpose()?;
        if let (Some(term), Some(meaning)) = (term, meaning) {
            parts.push(Part { locator: id, title: String::new(), blocks: vec![Block::Definition { term, meaning }] });
        }
    }
    Ok(parts)
}

fn section(el: &El, ctx: &mut Ctx, parts: &mut Vec<Part>) -> Result<()> {
    if SKIP_SECTIONS.iter().any(|c| el.has_class(c)) {
        ctx.drop("section (exercises)");
        return Ok(());
    }
    let mut blocks = Vec::new();
    let body: Vec<Node> = el.kids.iter().filter(|k| !matches!(k, Node::El(e) if e.name == "title")).cloned().collect();
    flow(&body, ctx, &mut blocks, 2, parts)?;
    parts.push(Part {
        locator: el.attr("id").unwrap_or_default().to_string(),
        title: el.child("title").map(|t| squeeze(&t.text())).unwrap_or_default(),
        blocks,
    });
    Ok(())
}

fn example(el: &El, ctx: &mut Ctx, parts: &mut Vec<Part>) -> Result<()> {
    let mut blocks = Vec::new();
    flow(&el.kids, ctx, &mut blocks, 2, parts)?;
    let all = el.descendants();
    let title = all.iter().find(|e| e.name == "title").map(|t| squeeze(&t.text()));
    parts.push(Part {
        locator: el.attr("id").unwrap_or_default().to_string(),
        title: title.unwrap_or_default(),
        blocks,
    });
    Ok(())
}

/// Block content: runs of inline content become paragraphs.
fn flow(nodes: &[Node], ctx: &mut Ctx, out: &mut Vec<Block>, level: u8, parts: &mut Vec<Part>) -> Result<()> {
    let mut run = Vec::new();
    let flush = |run: &mut Vec<Inline>, out: &mut Vec<Block>| {
        if let Some(p) = finish(std::mem::take(run)) {
            out.push(Block::Paragraph(p));
        }
    };
    for node in nodes {
        let el = match node {
            Node::Text(t) => {
                push_text(&mut run, t);
                continue;
            }
            Node::El(el) => el,
        };
        match el.name.as_str() {
            n if DROP.contains(&n) => {
                flush(&mut run, out);
                ctx.drop(n);
            }
            // A feature box is left out; an equation the text calls out, and a theorem, are
            // the text.
            "note" if el.attr("class").is_some_and(|c| c != "equation-callout" && c != "theorem") => {
                flush(&mut run, out);
                ctx.drop("note (feature box)");
            }
            "title" => {
                flush(&mut run, out);
                if let Some(text) = finish(inlines(&el.kids, ctx)?) {
                    out.push(Block::Heading { level, text });
                }
            }
            "para" | "newline" => {
                flush(&mut run, out);
                flow(&el.kids, ctx, out, level, parts)?;
            }
            "example" => {
                flush(&mut run, out);
                example(el, ctx, parts)?;
            }
            "section" | "note" | "exercise" | "problem" | "solution" | "commentary" | "content" | "div" => {
                flush(&mut run, out);
                flow(&el.kids, ctx, out, level.saturating_add(1).min(6), parts)?;
            }
            "equation" => {
                flush(&mut run, out);
                match el.elements().find(|m| m.is_math()) {
                    Some(m) => out.push(Block::Equation(math::equation(m)?)),
                    None => flow(&el.kids, ctx, out, level, parts)?,
                }
            }
            "list" => {
                flush(&mut run, out);
                // A list's own title, as the source prints it above the items.
                if let Some(t) = el.elements().find(|t| t.name == "title")
                    && let Some(text) = finish(inlines(&t.kids, ctx)?)
                {
                    out.push(Block::Heading { level: level.saturating_add(1).min(6), text });
                }
                let ordered = el.attr("list-type") == Some("enumerated");
                let mut items = Vec::new();
                list_items(el, ctx, &mut items)?;
                if !items.is_empty() {
                    out.push(Block::List { ordered, items });
                }
            }
            _ => run.extend(inline(el, ctx)?),
        }
    }
    flush(&mut run, out);
    Ok(())
}

/// A list's items, a nested list's among them where the source has them: what
/// an item says after a nested list is an item after it.
fn list_items(list: &El, ctx: &mut Ctx, items: &mut Vec<Vec<Inline>>) -> Result<()> {
    for item in list.elements().filter(|i| i.name == "item") {
        let mut own: Vec<Node> = Vec::new();
        for kid in &item.kids {
            match kid {
                Node::El(nested) if nested.name == "list" => {
                    if let Some(text) = finish(inlines(&std::mem::take(&mut own), ctx)?) {
                        items.push(text);
                    }
                    list_items(nested, ctx, items)?;
                }
                other => own.push(other.clone()),
            }
        }
        if let Some(text) = finish(inlines(&own, ctx)?) {
            items.push(text);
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
    if el.is_math() {
        return Ok(vec![Inline::Math(math::equation(el)?)]);
    }
    let name = el.name.as_str();
    if DROP.contains(&name) {
        ctx.drop(name);
        return Ok(Vec::new());
    }
    // A feature box inside a list's item or a sentence is left out as in a flow.
    if name == "note" && el.attr("class").is_some_and(|c| c != "equation-callout" && c != "theorem") {
        ctx.drop("note (feature box)");
        return Ok(Vec::new());
    }
    let kids = inlines(&el.kids, ctx)?;
    Ok(match name {
        "emphasis" if el.attr("effect") == Some("bold") => vec![Inline::Strong(kids)],
        "emphasis" => vec![Inline::Emphasis(kids)],
        "term" => vec![Inline::Term(kids)],
        "sub" => vec![Inline::Subscript(kids)],
        "sup" => vec![Inline::Superscript(kids)],
        // A link to another module or a figure names no concept: its words stay.
        _ => kids,
    })
}
