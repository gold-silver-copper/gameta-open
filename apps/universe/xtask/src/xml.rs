//! A small namespace-aware tree over `quick-xml`, for CNXML and Parsoid HTML.

use crate::Result;
use quick_xml::events::{BytesStart, Event};
use quick_xml::name::ResolveResult;
use quick_xml::reader::NsReader;

pub const MATHML: &str = "http://www.w3.org/1998/Math/MathML";

#[derive(Clone, Debug, PartialEq)]
pub enum Node {
    El(El),
    Text(String),
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct El {
    /// The namespace URI, empty if none.
    pub ns: String,
    /// The local name.
    pub name: String,
    pub attrs: Vec<(String, String)>,
    pub kids: Vec<Node>,
}

impl El {
    pub fn attr(&self, name: &str) -> Option<&str> {
        self.attrs.iter().find(|(k, _)| k == name).map(|(_, v)| v.as_str())
    }

    pub fn has_class(&self, class: &str) -> bool {
        self.attr("class").is_some_and(|c| c.split_whitespace().any(|w| w == class))
    }

    pub fn is_math(&self) -> bool {
        self.ns == MATHML
    }

    pub fn elements(&self) -> impl Iterator<Item = &El> {
        self.kids.iter().filter_map(|k| match k {
            Node::El(e) => Some(e),
            Node::Text(_) => None,
        })
    }

    pub fn child(&self, name: &str) -> Option<&El> {
        self.elements().find(|e| e.name == name)
    }

    /// Every element of the tree below, depth first.
    pub fn descendants(&self) -> Vec<&El> {
        self.elements().flat_map(|e| std::iter::once(e).chain(e.descendants())).collect()
    }

    /// The text of every text node below, in order, with nothing between.
    pub fn text(&self) -> String {
        let mut out = String::new();
        self.text_into(&mut out);
        out
    }

    fn text_into(&self, out: &mut String) {
        for k in &self.kids {
            match k {
                Node::Text(t) => out.push_str(t),
                Node::El(e) => e.text_into(out),
            }
        }
    }
}

/// Parses a document into its root element.
pub fn parse(text: &str) -> Result<El> {
    let mut reader = NsReader::from_str(text);
    let mut stack: Vec<El> = vec![El::default()];
    loop {
        let at = reader.buffer_position();
        let (ns, event) = reader.read_resolved_event().map_err(|e| format!("XML after byte {at}: {e}"))?;
        match event {
            Event::Start(start) => stack.push(element(&ns, &start)?),
            Event::Empty(start) => {
                let el = element(&ns, &start)?;
                push(&mut stack, Node::El(el));
            }
            Event::End(_) => {
                let done = stack.pop().ok_or("XML: unbalanced end tag")?;
                if stack.is_empty() {
                    return Err("XML: unbalanced end tag".into());
                }
                push(&mut stack, Node::El(done));
            }
            Event::Text(t) => {
                let t = t.unescape().map_err(|e| format!("XML text: {e}"))?;
                push(&mut stack, Node::Text(t.into_owned()));
            }
            Event::CData(t) => {
                let t = String::from_utf8_lossy(&t.into_inner()).into_owned();
                push(&mut stack, Node::Text(t));
            }
            Event::Eof => break,
            Event::Comment(_) | Event::Decl(_) | Event::PI(_) | Event::DocType(_) => {}
        }
    }
    let top = stack.pop().ok_or("XML: empty")?;
    if !stack.is_empty() {
        return Err("XML: unclosed element".into());
    }
    // One root element, nothing but white space beside it.
    let mut outside = top.kids.into_iter().filter(|k| !matches!(k, Node::Text(t) if t.trim().is_empty()));
    match (outside.next(), outside.next()) {
        (Some(Node::El(root)), None) => Ok(root),
        (None, _) => Err("XML: no root element".into()),
        _ => Err("XML: something beside the root element".into()),
    }
}

fn push(stack: &mut [El], node: Node) {
    if let Some(top) = stack.last_mut() {
        top.kids.push(node);
    }
}

fn element(ns: &ResolveResult, start: &BytesStart) -> Result<El> {
    let ns = match ns {
        ResolveResult::Bound(n) => String::from_utf8_lossy(n.as_ref()).into_owned(),
        _ => String::new(),
    };
    let name = String::from_utf8_lossy(start.local_name().as_ref()).into_owned();
    // Wikipedia's newer pages write `<math>` in HTML with no namespace: it is MathML all the same.
    let ns = if name == "math" { MATHML.to_string() } else { ns };
    let mut attrs = Vec::new();
    for a in start.attributes() {
        let a = a.map_err(|e| format!("XML attribute: {e}"))?;
        let key = String::from_utf8_lossy(a.key.local_name().as_ref()).into_owned();
        let value = a.unescape_value().map_err(|e| format!("XML attribute: {e}"))?.into_owned();
        attrs.push((key, value));
    }
    Ok(El { ns, name, attrs, kids: Vec::new() })
}
